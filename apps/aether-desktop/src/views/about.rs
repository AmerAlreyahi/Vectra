//! Centered studio About page modeled after Nyra's layout (100% original MIT/Apache-2.0 code).

use aether_ui_kit::{Icon, MONO_FONT, PaletteTokens, RADIUS_PILL, icon, inter_weight};
use iced::border::Radius;
use iced::font::Weight;
use iced::widget::{button, canvas, column, container, row, text};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding, Point, Rectangle};

use crate::state::{AetherApp, Message};

const REPO_URL: &str = "https://github.com/AmerAlreyahi/Vectra";
const LICENSE_URL: &str = "https://github.com/AmerAlreyahi/Vectra/blob/main/LICENSE-MIT";
const NOTICES_URL: &str = "https://github.com/AmerAlreyahi/Vectra/blob/main/THIRD_PARTY_NOTICES.md";
const PROFILE_URL: &str = "https://github.com/AmerAlreyahi";

struct AboutEmblem {
    accent: Color,
    accent_solid: Color,
    accent_fg: Color,
}

impl<M> canvas::Program<M> for AboutEmblem {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &iced::Renderer,
        _theme: &iced::Theme,
        bounds: Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry<iced::Renderer>> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let cx = bounds.width * 0.5;
        let cy = bounds.height * 0.5;

        // Soft concentric ambient glow (matte-friendly, no harsh ring edges).
        for (r, a) in [(74.0, 0.035), (58.0, 0.055), (44.0, 0.08)] {
            frame.fill(
                &canvas::Path::circle(Point::new(cx, cy), r),
                Color { a, ..self.accent },
            );
        }

        // Rounded Cobalt Blue tile (72x72)
        let tile = 72.0;
        let origin = Point::new(cx - tile * 0.5, cy - tile * 0.5);
        frame.fill(
            &canvas::Path::rounded_rectangle(
                origin,
                iced::Size::new(tile, tile),
                Radius::from(18.0),
            ),
            self.accent_solid,
        );

        // Crisp white 3-layer isometric prism mark centered inside the tile
        let mark_size = 42.0;
        let ox = cx - mark_size * 0.5;
        let oy = cy - mark_size * 0.5;
        let s = mark_size / 24.0;
        let pt = |x: f32, y: f32| Point::new(ox + x * s, oy + y * s);
        let stroke = canvas::Stroke::default()
            .with_color(self.accent_fg)
            .with_width(2.2 * s)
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

fn info_pill<'a>(label: String, t: PaletteTokens) -> Element<'a, Message> {
    container(text(label).size(12).font(MONO_FONT).color(t.text_secondary))
        .padding(Padding::from([4, 12]))
        .style(move |_| container::Style {
            background: Some(Background::Color(t.bg_hover)),
            border: Border {
                color: t.border_input,
                width: 1.0,
                radius: Radius::from(RADIUS_PILL),
            },
            ..Default::default()
        })
        .into()
}

fn accent_link<'a>(
    glyph: Icon,
    label: &'a str,
    url: &'static str,
    t: PaletteTokens,
) -> Element<'a, Message> {
    button(
        row![
            icon(glyph, 14.0).color(t.accent_text),
            text(label).size(13).color(t.accent_text)
        ]
        .spacing(6)
        .align_y(Alignment::Center),
    )
    .padding(Padding::from([5, 10]))
    .on_press(Message::OpenExternalUrl(url.into()))
    .style(move |_, status| button::Style {
        background: Some(Background::Color(
            if matches!(status, button::Status::Hovered) {
                t.accent_soft
            } else {
                Color::TRANSPARENT
            },
        )),
        border: Border {
            radius: Radius::from(8.0),
            ..Default::default()
        },
        text_color: t.accent_text,
        ..Default::default()
    })
    .into()
}

pub(crate) fn view<'a>(app: &'a AetherApp, t: PaletteTokens) -> Element<'a, Message> {
    let emblem = canvas(AboutEmblem {
        accent: t.accent,
        accent_solid: t.accent_solid,
        accent_fg: t.accent_fg,
    })
    .width(Length::Fixed(160.0))
    .height(Length::Fixed(140.0));

    let os_label = crate::state_helpers::os_display_label();
    let pills = row![
        info_pill(format!("v{}", env!("CARGO_PKG_VERSION")), t),
        info_pill("MIT OR Apache-2.0".into(), t),
        info_pill(format!("{os_label} · {}", app.backend_label()), t),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let links = row![
        accent_link(Icon::Code, "Source Code", REPO_URL, t),
        accent_link(Icon::FileText, "License", LICENSE_URL, t),
        accent_link(Icon::Heart, "Credits", NOTICES_URL, t),
    ]
    .spacing(12)
    .align_y(Alignment::Center);

    let avatar = container(text("A").size(14).color(t.accent_fg))
        .width(Length::Fixed(34.0))
        .height(Length::Fixed(34.0))
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .style(move |_| container::Style {
            background: Some(Background::Color(t.accent_solid)),
            border: Border {
                color: t.accent,
                width: 1.5,
                radius: Radius::from(RADIUS_PILL),
            },
            ..Default::default()
        });

    let chip_div = container(text(""))
        .width(Length::Fixed(1.0))
        .height(Length::Fixed(24.0))
        .style(move |_| container::Style {
            background: Some(Background::Color(t.border_input)),
            ..Default::default()
        });

    let creator = container(
        row![
            avatar,
            column![
                text("Amer Alreyahi").size(13).color(t.text_primary),
                text("Creator · Solution Architect")
                    .size(11)
                    .color(t.text_muted),
            ]
            .spacing(1),
            chip_div,
            button(
                row![
                    text("GitHub").size(12).color(t.accent_text),
                    icon(Icon::External, 12.0).color(t.accent_text),
                ]
                .spacing(5)
                .align_y(Alignment::Center),
            )
            .padding(Padding::from([4, 8]))
            .on_press(Message::OpenExternalUrl(PROFILE_URL.into()))
            .style(move |_, status| button::Style {
                background: Some(Background::Color(
                    if matches!(status, button::Status::Hovered) {
                        t.accent_soft
                    } else {
                        Color::TRANSPARENT
                    }
                )),
                border: Border {
                    radius: Radius::from(8.0),
                    ..Default::default()
                },
                text_color: t.accent_text,
                ..Default::default()
            }),
        ]
        .spacing(12)
        .align_y(Alignment::Center),
    )
    .padding(Padding::from([10, 16]))
    .style(move |_| container::Style {
        background: Some(Background::Color(t.bg_hover)),
        border: Border {
            color: t.border_input,
            width: 1.0,
            radius: Radius::from(RADIUS_PILL),
        },
        ..Default::default()
    });

    container(
        column![
            emblem,
            text("Aether")
                .size(32)
                .font(inter_weight(Weight::Bold))
                .color(t.text_primary),
            text("Open-source GPU tuning, curves, telemetry, and game-only HUD overlay.")
                .size(14)
                .color(t.text_secondary),
            pills,
            links,
            creator,
            text(format!("Adapter: {}", app.gpu_name()))
                .size(10.5)
                .font(MONO_FONT)
                .wrapping(iced::widget::text::Wrapping::None)
                .color(t.text_muted),
        ]
        .spacing(14)
        .align_x(Alignment::Center),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .align_x(Alignment::Center)
    .align_y(Alignment::Center)
    .padding(Padding::from([18, 24]))
    .into()
}
