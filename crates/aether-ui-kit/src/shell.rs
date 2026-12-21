//! Seamless matte frameless header + collapsible sidebar + full-width rounded inset canvas.

use iced::border::Radius;
use iced::widget::{button, column, container, mouse_area, row, stack, text};
use iced::window::Direction;
use iced::{Alignment, Background, Border, Color, Element, Length, Padding, mouse};

use crate::icons::{Icon, icon};
use crate::theme::{PaletteTokens, RADIUS_CANVAS_TOP_LEFT, RADIUS_CONTROL, RADIUS_PILL};
use crate::widgets::styled_scrollable;

/// Controls whether the main canvas scrolls as one document (`Outer`) or lets the view manage
/// its own height and internal scroll containers (`ViewManaged`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CanvasScroll {
    #[default]
    Outer,
    ViewManaged,
}

/// Navigation item rendered in the collapsible sidebar.
pub struct NavItem<'a, M> {
    pub label: &'a str,
    pub glyph: Icon,
    pub badge: Option<String>,
    pub active: bool,
    pub on_press: M,
}

/// Caption button for frameless window controls (`minimise`, `maximise`, `close`).
pub fn caption_button<'a, M: Clone + 'a>(
    glyph: Icon,
    close: bool,
    on_press: M,
    t: PaletteTokens,
) -> Element<'a, M> {
    button(
        container(icon(glyph, 12.0))
            .width(Length::Fixed(46.0))
            .height(Length::Fixed(46.0))
            .align_x(Alignment::Center)
            .align_y(Alignment::Center),
    )
    .padding(0)
    .on_press(on_press)
    .style(move |_, status| {
        let hot = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let (bg, fg) = match (hot, close) {
            (false, _) => (Color::TRANSPARENT, t.text_secondary),
            (true, false) => (t.bg_hover, t.text_primary),
            (true, true) => (t.close_hover_bg, Color::WHITE),
        };
        button::Style {
            background: Some(Background::Color(bg)),
            border: Border {
                radius: Radius::from(0.0),
                ..Default::default()
            },
            text_color: fg,
            ..Default::default()
        }
    })
    .into()
}

pub fn shell<'a, M: Clone + 'a>(
    topbar: Element<'a, M>,
    nav_items: Vec<NavItem<'a, M>>,
    footer_items: Vec<NavItem<'a, M>>,
    collapsed: bool,
    body: Element<'a, M>,
    canvas_scroll: CanvasScroll,
    t: PaletteTokens,
) -> Element<'a, M> {
    let sidebar_width = if collapsed { 60.0 } else { 206.0 };

    let render_item = |item: NavItem<'a, M>| -> Element<'a, M> {
        let active = item.active;
        let icon_color = if active {
            t.accent_text
        } else {
            t.text_secondary
        };
        let indicator = container(text(""))
            .width(Length::Fixed(3.0))
            .height(Length::Fixed(16.0))
            .style(move |_| container::Style {
                background: Some(Background::Color(if active {
                    t.accent
                } else {
                    Color::TRANSPARENT
                })),
                border: Border {
                    radius: Radius::from(RADIUS_PILL),
                    ..Default::default()
                },
                ..Default::default()
            });

        let content: Element<'a, M> = if collapsed {
            container(icon(item.glyph, 16.0).color(icon_color))
                .width(Length::Fill)
                .align_x(Alignment::Center)
                .into()
        } else {
            let mut r = row![
                indicator,
                icon(item.glyph, 15.0).color(icon_color),
                text(item.label).size(13).color(if active {
                    t.text_primary
                } else {
                    t.text_secondary
                }),
            ]
            .spacing(10)
            .align_y(Alignment::Center)
            .width(Length::Fill);

            if let Some(badge) = item.badge {
                r = r.push(
                    container(text(badge).size(11).color(t.text_secondary))
                        .padding(Padding::from([1, 7]))
                        .style(move |_| container::Style {
                            background: Some(Background::Color(t.pill_bg)),
                            border: Border {
                                radius: Radius::from(RADIUS_PILL),
                                ..Default::default()
                            },
                            ..Default::default()
                        }),
                );
            }
            r.into()
        };

        button(content)
            .width(Length::Fill)
            .padding(Padding::from([8, 10]))
            .on_press(item.on_press)
            .style(move |_, status| button::Style {
                background: Some(Background::Color(if active {
                    t.bg_active_nav
                } else if matches!(status, button::Status::Hovered) {
                    t.bg_hover
                } else {
                    Color::TRANSPARENT
                })),
                border: Border {
                    radius: Radius::from(RADIUS_CONTROL),
                    ..Default::default()
                },
                text_color: if active {
                    t.text_primary
                } else {
                    t.text_secondary
                },
                ..Default::default()
            })
            .into()
    };

    let nav_col = column(nav_items.into_iter().map(render_item))
        .spacing(4)
        .width(Length::Fill);
    let foot_col = column(footer_items.into_iter().map(render_item))
        .spacing(4)
        .width(Length::Fill);

    let sidebar = container(
        column![nav_col, container(text("")).height(Length::Fill), foot_col]
            .width(Length::Fill)
            .height(Length::Fill),
    )
    .width(Length::Fixed(sidebar_width))
    .height(Length::Fill)
    .padding(Padding {
        top: 10.0,
        right: if collapsed { 8.0 } else { 12.0 },
        bottom: 14.0,
        left: if collapsed { 8.0 } else { 12.0 },
    });

    let topbar_wrap = container(topbar)
        .width(Length::Fill)
        .height(Length::Fixed(46.0))
        .padding(Padding {
            top: 0.0,
            right: 0.0,
            bottom: 0.0,
            left: 16.0,
        })
        .align_y(Alignment::Center);

    let canvas_body: Element<'a, M> = match canvas_scroll {
        CanvasScroll::Outer => styled_scrollable(
            container(body).width(Length::Fill).padding(Padding {
                top: 20.0,
                right: 24.0,
                bottom: 24.0,
                left: 24.0,
            }),
            t,
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .into(),
        CanvasScroll::ViewManaged => container(body)
            .width(Length::Fill)
            .height(Length::Fill)
            .padding(Padding {
                top: 20.0,
                right: 24.0,
                bottom: 18.0,
                left: 24.0,
            })
            .into(),
    };

    let canvas_inner = container(canvas_body)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(t.bg_canvas)),
            border: Border {
                radius: Radius {
                    top_left: RADIUS_CANVAS_TOP_LEFT,
                    top_right: 0.0,
                    bottom_right: 0.0,
                    bottom_left: 0.0,
                },
                ..Default::default()
            },
            text_color: Some(t.text_primary),
            ..Default::default()
        });

    // Top-left only 1px seam avoids redundant double right/bottom inset borders against `base`.
    let canvas = container(canvas_inner)
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(Padding {
            top: 1.0,
            right: 0.0,
            bottom: 0.0,
            left: 1.0,
        })
        .style(move |_| container::Style {
            background: Some(Background::Color(t.border_canvas)),
            border: Border {
                radius: Radius {
                    top_left: RADIUS_CANVAS_TOP_LEFT + 1.0,
                    top_right: 0.0,
                    bottom_right: 0.0,
                    bottom_left: 0.0,
                },
                ..Default::default()
            },
            ..Default::default()
        });

    let base = container(
        column![topbar_wrap, row![sidebar, canvas].height(Length::Fill)]
            .width(Length::Fill)
            .height(Length::Fill),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .style(move |_| container::Style {
        background: Some(Background::Color(t.bg_frame)),
        border: Border {
            color: t.border_canvas,
            width: 1.0,
            ..Default::default()
        },
        text_color: Some(t.text_primary),
        ..Default::default()
    });
    base.into()
}

/// Wrap any frameless shell with invisible 5 px edge and corner resize strips.
pub fn resizable_frame<'a, M: Clone + 'a>(
    inner: Element<'a, M>,
    on_resize: impl Fn(Direction) -> M + 'a,
) -> Element<'a, M> {
    const E: f32 = 5.0;
    let strip = |w: Length, h: Length, dir: Direction, cur: mouse::Interaction| -> Element<'a, M> {
        mouse_area(container(text("")).width(w).height(h))
            .on_press(on_resize(dir))
            .interaction(cur)
            .into()
    };

    // Leave top-right 140x46 caption-button zone clear so Close/Max/Min never lose clicks.
    const CAPTION_ZONE_W: f32 = 140.0;
    const TOPBAR_H: f32 = 46.0;
    let top = row![
        strip(
            Length::Fixed(E * 2.0),
            Length::Fixed(E),
            Direction::NorthWest,
            mouse::Interaction::ResizingDiagonallyDown
        ),
        strip(
            Length::Fill,
            Length::Fixed(E),
            Direction::North,
            mouse::Interaction::ResizingVertically
        ),
        container(text(""))
            .width(Length::Fixed(CAPTION_ZONE_W))
            .height(Length::Fixed(E)),
    ]
    .width(Length::Fill);

    let mid = row![
        strip(
            Length::Fixed(E),
            Length::Fill,
            Direction::West,
            mouse::Interaction::ResizingHorizontally
        ),
        container(text("")).width(Length::Fill).height(Length::Fill),
        column![
            container(text(""))
                .width(Length::Fixed(E))
                .height(Length::Fixed(TOPBAR_H - E)),
            strip(
                Length::Fixed(E),
                Length::Fill,
                Direction::East,
                mouse::Interaction::ResizingHorizontally
            ),
        ]
        .height(Length::Fill),
    ]
    .width(Length::Fill)
    .height(Length::Fill);

    let bot = row![
        strip(
            Length::Fixed(E * 2.0),
            Length::Fixed(E),
            Direction::SouthWest,
            mouse::Interaction::ResizingDiagonallyUp
        ),
        strip(
            Length::Fill,
            Length::Fixed(E),
            Direction::South,
            mouse::Interaction::ResizingVertically
        ),
        strip(
            Length::Fixed(E * 2.0),
            Length::Fixed(E),
            Direction::SouthEast,
            mouse::Interaction::ResizingDiagonallyDown
        ),
    ]
    .width(Length::Fill);

    stack![
        inner,
        column![top, mid, bot]
            .width(Length::Fill)
            .height(Length::Fill),
    ]
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}
