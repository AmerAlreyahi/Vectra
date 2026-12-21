//! Topbar, sidebar, and view dispatcher composing the locked v9 shell.

pub(crate) mod curves;
pub(crate) mod modals;
pub(crate) mod osd;
pub(crate) mod programs;
pub(crate) mod settings;
pub(crate) mod tune;

use aether_ui_kit::{
    MONO_FONT, NavItem, PaletteTokens, RADIUS_PILL, btn_secondary, matte_input, modal_overlay,
    shell, status_pill,
};
use iced::border::Radius;
use iced::widget::{button, canvas, column, container, row, text};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding};

use crate::state::{AetherApp, Message, ViewId};

struct BrandMark;

impl<Message> canvas::Program<Message> for BrandMark {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &iced::Renderer,
        _theme: &iced::Theme,
        bounds: iced::Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry<iced::Renderer>> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let scale = bounds.width.min(bounds.height) / 24.0;
        let pt = |x: f32, y: f32| iced::Point::new(x * scale, y * scale);
        let stroke = canvas::Stroke::default()
            .with_color(Color::WHITE)
            .with_width((2.2 * scale).max(1.2))
            .with_line_cap(canvas::LineCap::Round)
            .with_line_join(canvas::LineJoin::Round);

        let top = canvas::Path::new(|b| {
            b.move_to(pt(12.0, 2.0));
            b.line_to(pt(2.0, 7.0));
            b.line_to(pt(12.0, 12.0));
            b.line_to(pt(22.0, 7.0));
            b.close();
        });
        let mid = canvas::Path::new(|b| {
            b.move_to(pt(2.0, 12.0));
            b.line_to(pt(12.0, 17.0));
            b.line_to(pt(22.0, 12.0));
        });
        let bot = canvas::Path::new(|b| {
            b.move_to(pt(2.0, 17.0));
            b.line_to(pt(12.0, 22.0));
            b.line_to(pt(22.0, 17.0));
        });

        frame.stroke(&top, stroke);
        frame.stroke(&mid, stroke);
        frame.stroke(&bot, stroke);
        vec![frame.into_geometry()]
    }
}

pub(crate) fn render<'a>(app: &'a AetherApp) -> Element<'a, Message> {
    let t: PaletteTokens = app.theme.tokens();

    let brand_icon = container(
        canvas(BrandMark)
            .width(Length::Fixed(16.0))
            .height(Length::Fixed(16.0)),
    )
    .width(Length::Fixed(28.0))
    .height(Length::Fixed(28.0))
    .align_x(Alignment::Center)
    .align_y(Alignment::Center)
    .style(move |_| container::Style {
        background: Some(Background::Color(t.accent_solid)),
        border: Border {
            radius: Radius::from(8.0),
            ..Default::default()
        },
        ..Default::default()
    });

    let ver_pill = container(
        text(format!("v{}", env!("CARGO_PKG_VERSION")))
            .size(11)
            .font(MONO_FONT)
            .color(t.text_secondary),
    )
    .padding(Padding::from([2, 8]))
    .style(move |_| container::Style {
        background: Some(Background::Color(t.pill_bg)),
        border: Border {
            radius: Radius::from(RADIUS_PILL),
            ..Default::default()
        },
        ..Default::default()
    });

    let gpu_chip = container(text(app.gpu_name()).size(11).color(t.text_secondary))
        .padding(Padding::from([3, 10]))
        .style(move |_| container::Style {
            background: Some(Background::Color(t.bg_hover)),
            border: Border {
                radius: Radius::from(RADIUS_PILL),
                ..Default::default()
            },
            ..Default::default()
        });

    let osd_pill = button(status_pill(
        if app.config.osd.enabled {
            "OSD active"
        } else {
            "OSD paused"
        },
        if app.config.osd.enabled {
            t.success_dot
        } else {
            t.text_muted
        },
        if app.config.osd.enabled {
            t.success_bg
        } else {
            t.pill_bg
        },
        if app.config.osd.enabled {
            t.success_text
        } else {
            t.text_secondary
        },
    ))
    .padding(0)
    .on_press(Message::ToggleOsdEnabled)
    .style(|_, _| button::Style::default());

    let topbar = row![
        brand_icon,
        text("Aether").size(14).color(t.text_primary),
        ver_pill,
        gpu_chip,
        container(text("")).width(Length::Fill),
        container(matte_input(
            "Search sensors, programs, settings...",
            &app.top_search,
            Message::SearchChanged,
            t,
        ))
        .width(Length::Fixed(240.0)),
        container(text("")).width(Length::Fill),
        osd_pill,
        btn_secondary("Theme", Message::CycleTheme, t),
        btn_secondary("Report issue", Message::OpenReportModal, t),
    ]
    .spacing(10)
    .align_y(Alignment::Center)
    .width(Length::Fill);

    let nav_items = vec![
        NavItem {
            label: "Tune",
            short_glyph: "tune",
            badge: None,
            active: app.active_view == ViewId::Tune,
            on_press: Message::SwitchView(ViewId::Tune),
        },
        NavItem {
            label: "Curves",
            short_glyph: "curves",
            badge: None,
            active: app.active_view == ViewId::Curves,
            on_press: Message::SwitchView(ViewId::Curves),
        },
        NavItem {
            label: "OSD & Sensors",
            short_glyph: "osd",
            badge: Some(app.active_sensor_count().to_string()),
            active: app.active_view == ViewId::Osd,
            on_press: Message::SwitchView(ViewId::Osd),
        },
        NavItem {
            label: "Programs",
            short_glyph: "programs",
            badge: Some(app.excluded_program_count().to_string()),
            active: app.active_view == ViewId::Programs,
            on_press: Message::SwitchView(ViewId::Programs),
        },
        NavItem {
            label: "Settings",
            short_glyph: "settings",
            badge: None,
            active: app.active_view == ViewId::Settings,
            on_press: Message::SwitchView(ViewId::Settings),
        },
    ];

    let footer_items = vec![
        NavItem {
            label: "Report issue",
            short_glyph: "report",
            badge: None,
            active: false,
            on_press: Message::OpenReportModal,
        },
        NavItem {
            label: "Collapse",
            short_glyph: if app.sidebar_collapsed {
                "expand"
            } else {
                "collapse"
            },
            badge: None,
            active: false,
            on_press: Message::ToggleSidebar,
        },
    ];

    let main_view: Element<'a, Message> = match app.active_view {
        ViewId::Tune => tune::view(app, t),
        ViewId::Curves => curves::view(app, t),
        ViewId::Osd => osd::view(app, t),
        ViewId::Programs => programs::view(app, t),
        ViewId::Settings => settings::view(app, t),
    };

    let mut body_col = column![].spacing(12).width(Length::Fill);
    if let Some(warn) = &app.watchdog_banner {
        body_col = body_col.push(
            container(
                row![
                    text(warn).size(12).color(t.warn_text),
                    container(text("")).width(Length::Fill),
                    btn_secondary("Acknowledge", Message::AckWatchdog, t),
                ]
                .align_y(Alignment::Center)
                .width(Length::Fill),
            )
            .padding(10)
            .style(move |_| container::Style {
                background: Some(Background::Color(t.danger_bg)),
                border: Border {
                    color: t.danger_text,
                    width: 1.0,
                    radius: Radius::from(8.0),
                },
                ..Default::default()
            }),
        );
    }
    if let Some(toast) = &app.status_toast {
        body_col = body_col.push(
            container(
                row![
                    text(toast).size(12).color(t.text_primary),
                    container(text("")).width(Length::Fill),
                    btn_secondary("Dismiss", Message::DismissToast, t),
                ]
                .align_y(Alignment::Center)
                .width(Length::Fill),
            )
            .padding(Padding::from([8, 12]))
            .style(move |_| container::Style {
                background: Some(Background::Color(t.bg_active_row)),
                border: Border {
                    color: t.border_card,
                    width: 1.0,
                    radius: Radius::from(8.0),
                },
                ..Default::default()
            }),
        );
    }
    body_col = body_col.push(main_view);

    let base = shell(
        topbar.into(),
        nav_items,
        footer_items,
        app.sidebar_collapsed,
        body_col.into(),
        t,
    );

    if app.report_modal_open {
        modal_overlay(
            base,
            modals::report_issue_dialog(app, t),
            Message::CloseReportModal,
            t,
        )
    } else if app.add_sensors_modal_open {
        modal_overlay(
            base,
            modals::add_sensors_dialog(app, t),
            Message::CloseAddSensorsModal,
            t,
        )
    } else {
        base
    }
}
