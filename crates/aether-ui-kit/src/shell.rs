//! Seamless matte topbar + collapsible sidebar + rounded inset canvas shell.

use iced::border::Radius;
use iced::widget::{button, column, container, row, scrollable, text};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding};

use crate::theme::{PaletteTokens, RADIUS_CANVAS_TOP_LEFT, RADIUS_CONTROL, RADIUS_PILL};

/// Navigation item rendered in the collapsible sidebar.
pub struct NavItem<'a, M> {
    pub label: &'a str,
    pub short_glyph: &'a str,
    pub badge: Option<String>,
    pub active: bool,
    pub on_press: M,
}

pub fn shell<'a, M: Clone + 'a>(
    topbar: Element<'a, M>,
    nav_items: Vec<NavItem<'a, M>>,
    footer_items: Vec<NavItem<'a, M>>,
    collapsed: bool,
    body: Element<'a, M>,
    t: PaletteTokens,
) -> Element<'a, M> {
    let sidebar_width = if collapsed { 62.0 } else { 212.0 };

    let render_item = |item: NavItem<'a, M>| -> Element<'a, M> {
        let active = item.active;
        let indicator = container(text(""))
            .width(Length::Fixed(3.0))
            .height(Length::Fixed(18.0))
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
            row![text(item.short_glyph).size(14)]
                .align_y(Alignment::Center)
                .width(Length::Fill)
                .into()
        } else {
            let mut r = row![
                indicator,
                text(item.short_glyph).size(14).color(if active {
                    t.accent_text
                } else {
                    t.text_secondary
                }),
                text(item.label).size(13).color(if active {
                    t.text_primary
                } else {
                    t.text_secondary
                }),
            ]
            .spacing(8)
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
        .spacing(3)
        .width(Length::Fill);
    let foot_col = column(footer_items.into_iter().map(render_item))
        .spacing(3)
        .width(Length::Fill);

    let sidebar = container(
        column![nav_col, container(text("")).height(Length::Fill), foot_col]
            .width(Length::Fill)
            .height(Length::Fill),
    )
    .width(Length::Fixed(sidebar_width))
    .height(Length::Fill)
    .padding(Padding {
        top: 6.0,
        right: if collapsed { 8.0 } else { 12.0 },
        bottom: 14.0,
        left: if collapsed { 8.0 } else { 12.0 },
    });

    let topbar_wrap = container(topbar)
        .width(Length::Fill)
        .height(Length::Fixed(52.0))
        .padding(Padding::from([0, 18]))
        .align_y(Alignment::Center);

    let canvas = container(
        scrollable(
            container(body)
                .width(Length::Fill)
                .max_width(1140.0)
                .padding(Padding {
                    top: 24.0,
                    right: 30.0,
                    bottom: 36.0,
                    left: 30.0,
                }),
        )
        .width(Length::Fill)
        .height(Length::Fill),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .style(move |_| container::Style {
        background: Some(Background::Color(t.bg_canvas)),
        border: Border {
            color: t.border_canvas,
            width: 1.0,
            radius: Radius {
                top_left: RADIUS_CANVAS_TOP_LEFT,
                top_right: 0.0,
                bottom_right: 0.0,
                bottom_left: 0.0,
            },
        },
        text_color: Some(t.text_primary),
        ..Default::default()
    });

    container(
        column![topbar_wrap, row![sidebar, canvas].height(Length::Fill)]
            .width(Length::Fill)
            .height(Length::Fill),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .style(move |_| container::Style {
        background: Some(Background::Color(t.bg_frame)),
        text_color: Some(t.text_primary),
        ..Default::default()
    })
    .into()
}
