#![forbid(unsafe_code)]
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! Aether Desktop — Iced UI + `--daemon` background mode.

mod messages;
mod sensors;
mod state;
mod state_helpers;
mod views;

use std::time::Duration;

use aether_ui_kit::{INTER_FONT, INTER_FONT_BYTES, JETBRAINS_MONO_BYTES, LUCIDE_FONT_BYTES};
use iced::futures::SinkExt as _;
use iced::{Element, Size, Subscription, Task, Theme, stream};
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
    let initial_theme = args.windows(2).find_map(|p| {
        (p[0] == "--theme").then_some(match p[1].to_ascii_lowercase().as_str() {
            "light" => aether_ui_kit::MatteThemeKind::CaLight,
            "graphite" => aether_ui_kit::MatteThemeKind::Graphite,
            "nordic" => aether_ui_kit::MatteThemeKind::Nordic,
            "emerald" => aether_ui_kit::MatteThemeKind::Emerald,
            "amber" => aether_ui_kit::MatteThemeKind::Amber,
            _ => aether_ui_kit::MatteThemeKind::Obsidian,
        })
    });
    let win_w = args
        .windows(2)
        .find_map(|p| {
            (p[0] == "--width")
                .then(|| p[1].parse::<f32>().ok())
                .flatten()
        })
        .filter(|v| v.is_finite())
        .unwrap_or(1220.0)
        .clamp(980.0, 7680.0);
    let win_h = args
        .windows(2)
        .find_map(|p| {
            (p[0] == "--height")
                .then(|| p[1].parse::<f32>().ok())
                .flatten()
        })
        .filter(|v| v.is_finite())
        .unwrap_or(730.0)
        .clamp(620.0, 4320.0);
    let initial_settings_tab = args.windows(2).find_map(|p| {
        (p[0] == "--settings-tab").then_some(match p[1].as_str() {
            "about" => messages::SettingsTab::About,
            "themes" | "appearance" => messages::SettingsTab::Appearance,
            "autoprofiles" => messages::SettingsTab::AutoProfiles,
            _ => messages::SettingsTab::General,
        })
    });
    let initial_inspector_tab = args.windows(2).find_map(|p| {
        (p[0] == "--inspector-tab").then_some(match p[1].as_str() {
            "rows" => messages::InspectorTab::Rows,
            "style" => messages::InspectorTab::Style,
            _ => messages::InspectorTab::Sensor,
        })
    });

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
        move || {
            let mut app = AetherApp::new_with_options(mock_mode, live_overlay, initial_view);
            if let Some(tab) = initial_settings_tab {
                app.settings_tab = tab;
            }
            if let Some(tab) = initial_inspector_tab {
                app.inspector_tab = tab;
            }
            if let Some(th) = initial_theme {
                app.theme = th;
            }
            app
        },
        update,
        view,
    )
    .title("Aether — GPU Control & Overlay")
    .default_font(INTER_FONT)
    .font(INTER_FONT_BYTES)
    .font(JETBRAINS_MONO_BYTES)
    .font(LUCIDE_FONT_BYTES)
    .theme(theme)
    .subscription(subscription)
    .window(iced::window::Settings {
        size: Size::new(win_w, win_h),
        min_size: Some(Size::new(980.0, 620.0)),
        position: iced::window::Position::Centered,
        decorations: false,
        icon: iced::window::icon::from_rgba(APP_ICON_RGBA.to_vec(), 64, 64).ok(),
        ..Default::default()
    })
    .run()
}

fn update(app: &mut AetherApp, msg: Message) -> Task<Message> {
    match msg {
        Message::WindowDrag => iced::window::latest().and_then(iced::window::drag),
        Message::WindowMinimize => {
            iced::window::latest().and_then(|id| iced::window::minimize(id, true))
        }
        Message::WindowToggleMaximize => {
            app.window_maximized = !app.window_maximized;
            iced::window::latest().and_then(iced::window::toggle_maximize)
        }
        Message::WindowDragResize(dir) => {
            iced::window::latest().and_then(move |id| iced::window::drag_resize(id, dir))
        }
        Message::WindowClose => {
            if app.config.settings.close_to_tray
                && app
                    .shell_bridge
                    .as_ref()
                    .is_some_and(aether_engine::ShellBridge::tray_active)
            {
                iced::window::latest()
                    .and_then(|id| iced::window::set_mode(id, iced::window::Mode::Hidden))
            } else {
                iced::window::latest().and_then(iced::window::close)
            }
        }
        Message::Tick => {
            app.update(Message::Tick);
            match app.drain_shell_events() {
                Some(aether_engine::ShellEvent::ShowWindow) => {
                    iced::window::latest().and_then(|id| {
                        Task::batch([
                            iced::window::set_mode(id, iced::window::Mode::Windowed),
                            iced::window::gain_focus(id),
                        ])
                    })
                }
                Some(aether_engine::ShellEvent::Quit) => iced::exit(),
                _ => Task::none(),
            }
        }
        Message::OpenExternalUrl(url) => {
            app.open_url(&url);
            Task::none()
        }
        other => {
            app.update(other);
            Task::none()
        }
    }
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
                            std::thread::sleep(Duration::from_millis(1000));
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

        app.update(Message::SelectTheme(MatteThemeKind::CaLight));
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

    #[test]
    fn shell_events_toggle_osd_cycle_profiles_and_request_window_actions() {
        let mut app = AetherApp::new(true);
        let was_osd = app.config.osd.enabled;
        assert_eq!(
            app.apply_shell_event(aether_engine::ShellEvent::ToggleOsd),
            None
        );
        assert_eq!(app.config.osd.enabled, !was_osd);

        app.config.active_profile_slot = 5;
        assert_eq!(
            app.apply_shell_event(aether_engine::ShellEvent::CycleProfile),
            None
        );
        assert_eq!(app.config.active_profile_slot, 1);

        assert_eq!(
            app.apply_shell_event(aether_engine::ShellEvent::ToggleBenchmark),
            None
        );
        assert!(app.benchmark_active);
        assert_eq!(
            app.apply_shell_event(aether_engine::ShellEvent::ShowWindow),
            Some(aether_engine::ShellEvent::ShowWindow)
        );
        assert_eq!(
            app.apply_shell_event(aether_engine::ShellEvent::Quit),
            Some(aether_engine::ShellEvent::Quit)
        );
    }
}
