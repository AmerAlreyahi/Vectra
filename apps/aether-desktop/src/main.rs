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
        // Minimal headless daemon mode: keeps engine alive until terminated.
        let lock_path = std::path::PathBuf::from("pending_oc.lock");
        let _engine = aether_engine::EngineHandle::spawn_mock(
            lock_path,
            Duration::from_millis(500),
            Duration::from_secs(10),
        );
        eprintln!("Aether daemon started (mock={mock_mode}).");
        std::thread::sleep(Duration::from_millis(50));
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
