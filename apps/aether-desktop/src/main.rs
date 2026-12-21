#![forbid(unsafe_code)]
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! Aether Desktop — Iced UI + `--daemon` background mode.

mod messages;
mod sensors;
mod state;
mod state_helpers;
mod views;

use std::time::Duration;

use iced::futures::SinkExt as _;
use iced::{Element, Size, Subscription, Theme, stream};
use state::{AetherApp, Message, ViewId};

const APP_ICON_RGBA: &[u8] = include_bytes!("../../../assets/icons/aether-64.rgba");

fn parse_initial_view(args: &[String]) -> ViewId {
    for pair in args.windows(2) {
        if pair[0] == "--view"
            && let Some(v) = ViewId::from_cli(&pair[1])
        {
            return v;
        }
    }
    ViewId::Osd
}

fn main() -> iced::Result {
    let args: Vec<String> = std::env::args().collect();
    let mock_mode = args.iter().any(|a| a == "--mock");
    let daemon_mode = args.iter().any(|a| a == "--daemon");
    let live_overlay = args.iter().any(|a| a == "--live-overlay");
    let initial_view = parse_initial_view(&args);

    if daemon_mode {
        let cfg =
            aether_engine::ProfileStore::new(aether_engine::ProfileStore::default_config_path())
                .load()
                .unwrap_or_default();
        let lock_path = aether_engine::ProfileStore::default_lock_path();
        let sock_path = std::env::temp_dir().join("aether-desktop-daemon.ipc");
        let engine = if mock_mode {
            aether_engine::EngineHandle::spawn_mock_with_options(
                lock_path,
                Duration::from_millis(500),
                Duration::from_secs(10),
                cfg.osd,
                cfg.programs,
                live_overlay,
            )
        } else {
            aether_engine::EngineHandle::spawn_live(
                lock_path,
                Duration::from_millis(cfg.settings.poll_interval_ms.max(250)),
                Duration::from_secs(10),
                cfg.osd,
                cfg.programs,
                true,
            )
        };
        if args.iter().any(|a| a == "--smoke") {
            eprintln!("Aether daemon started (mock={mock_mode}, smoke=true).");
            std::thread::sleep(Duration::from_millis(50));
            return Ok(());
        }
        eprintln!(
            "Aether daemon listening on {} (mock={mock_mode}).",
            sock_path.display()
        );
        let handler = |req: aether_engine::IpcRequest| match req {
            aether_engine::IpcRequest::Ping => aether_engine::IpcResponse::Pong,
            aether_engine::IpcRequest::Status => aether_engine::IpcResponse::Status {
                version: env!("CARGO_PKG_VERSION").into(),
                active_profile: cfg.active_profile_slot,
                watchdog_tripped: engine
                    .as_ref()
                    .map(|e| e.latest_snapshot().watchdog_tripped)
                    .unwrap_or(false),
            },
            aether_engine::IpcRequest::RestoreFans => {
                if let Ok(e) = &engine {
                    let _ = e.send(aether_engine::EngineCmd::RestoreAutoFans);
                }
                aether_engine::IpcResponse::Ok
            }
            _ => aether_engine::IpcResponse::Ok,
        };
        #[cfg(unix)]
        let _ = aether_engine::ipc::serve_loop_unix(&sock_path, handler);
        #[cfg(not(unix))]
        let _ = aether_engine::ipc::serve_loop_loopback(&sock_path, handler);
        return Ok(());
    }

    iced::application(
        move || AetherApp::new_with_options(mock_mode, live_overlay, initial_view),
        update,
        view,
    )
    .title("Aether — GPU Control & Overlay")
    .theme(theme)
    .subscription(subscription)
    .window(iced::window::Settings {
        size: Size::new(1180.0, 725.0),
        min_size: Some(Size::new(980.0, 620.0)),
        position: iced::window::Position::Centered,
        icon: iced::window::icon::from_rgba(APP_ICON_RGBA.to_vec(), 64, 64).ok(),
        ..Default::default()
    })
    .run()
}

fn update(app: &mut AetherApp, msg: Message) {
    app.update(msg);
}

fn view(app: &AetherApp) -> Element<'_, Message> {
    views::render(app)
}

fn theme(app: &AetherApp) -> Theme {
    app.theme.tokens().to_iced_theme()
}

fn subscription(_app: &AetherApp) -> Subscription<Message> {
    Subscription::run(|| {
        stream::channel(
            4,
            |mut output: iced::futures::channel::mpsc::Sender<Message>| async move {
                let (tx, rx) = std::sync::mpsc::channel::<()>();
                std::thread::Builder::new()
                    .name("aether-ui-tick".into())
                    .spawn(move || {
                        while tx.send(()).is_ok() {
                            std::thread::sleep(Duration::from_millis(500));
                        }
                    })
                    .ok();
                while rx.recv().is_ok() {
                    if output.send(Message::Tick).await.is_err() {
                        break;
                    }
                }
            },
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use aether_ui_kit::MatteThemeKind;

    #[test]
    fn app_state_transitions_work_cleanly() {
        let mut app = AetherApp::new(true);
        let initial_groups = app.config.osd.groups.clone();
        app.update(Message::SwitchView(ViewId::Tune));
        assert_eq!(app.active_view, ViewId::Tune);

        app.update(Message::CycleTheme);
        assert_eq!(app.theme, MatteThemeKind::CaLight);

        app.update(Message::ReorderOsdGroup(0, 2));
        assert_eq!(app.config.osd.groups[2].id, initial_groups[0].id);

        let before = app.sensors.len();
        app.update(Message::AddExtraSensor("pc_latency".into()));
        assert_eq!(app.sensors.len(), before + 1);
    }

    #[test]
    fn custom_program_report_export_and_live_sync_work() {
        let mut app = AetherApp::new(true);
        let before_progs = app.config.programs.len();
        app.update(Message::NewProgramExeChanged("cyberpunk2077.exe".into()));
        app.update(Message::NewProgramNameChanged("Cyberpunk 2077".into()));
        app.update(Message::AddCustomProgram);
        assert_eq!(app.config.programs.len(), before_progs + 1);
        assert_eq!(
            app.config.programs.last().unwrap().display_name,
            "Cyberpunk 2077"
        );

        app.update(Message::SetPollRateLabel("1000 ms".into()));
        assert_eq!(app.config.settings.poll_interval_ms, 1000);

        app.update(Message::SetSettingsTab(
            crate::messages::SettingsTab::AutoProfiles,
        ));
        assert_eq!(app.active_view, ViewId::Settings);
        assert_eq!(app.settings_tab, crate::messages::SettingsTab::AutoProfiles);

        app.update(Message::IssueTitleChanged("Test report".into()));
        app.update(Message::IssueDetailsChanged("Repro steps".into()));
        let report_path = app.export_issue_report().unwrap();
        let text = std::fs::read_to_string(&report_path).unwrap();
        assert!(text.contains("Test report"));
        assert!(text.contains("Aether v"));
        let _ = std::fs::remove_file(&report_path);

        assert_eq!(
            parse_initial_view(&["aether".into(), "--view".into(), "tune".into()]),
            ViewId::Tune
        );
    }

    #[test]
    fn embedded_app_icon_is_valid_rgba() {
        assert_eq!(APP_ICON_RGBA.len(), 64 * 64 * 4);
        assert!(iced::window::icon::from_rgba(APP_ICON_RGBA.to_vec(), 64, 64).is_ok());
    }
}
