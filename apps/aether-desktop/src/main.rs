#![forbid(unsafe_code)]
//! Aether Desktop — Iced UI + `--daemon` background mode.

mod state;
mod views;

use std::time::Duration;

use iced::futures::SinkExt as _;
use iced::{Element, Size, Subscription, Theme, stream};
use state::{AetherApp, Message};

fn main() -> iced::Result {
    let args: Vec<String> = std::env::args().collect();
    let mock_mode = args.iter().any(|a| a == "--mock");
    let daemon_mode = args.iter().any(|a| a == "--daemon");

    if daemon_mode {
        let lock_path = aether_engine::ProfileStore::default_lock_path();
        let sock_path = std::env::temp_dir().join("aether-desktop-daemon.ipc");
        let engine = aether_engine::EngineHandle::spawn_mock(
            lock_path,
            Duration::from_millis(500),
            Duration::from_secs(10),
        );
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
                active_profile: 3,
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

    iced::application(move || AetherApp::new(mock_mode), update, view)
        .title("Aether — GPU Control & Overlay")
        .theme(theme)
        .subscription(subscription)
        .window_size(Size::new(1280.0, 820.0))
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
    use state::ViewId;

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
}
