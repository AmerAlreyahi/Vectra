//! Reusable solid matte widgets with always-rounded corners.

use iced::border::Radius;
use iced::font::Weight;
use iced::widget::{
    button, column, container, pick_list, row, scrollable, slider, stack, text, text_input,
};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding};

use crate::theme::{
    MONO_FONT, PaletteTokens, RADIUS_CARD, RADIUS_CONTROL, RADIUS_PILL, inter_weight, mono_weight,
};

pub fn section_kicker<'a, M: 'a>(label: &'a str, t: PaletteTokens) -> Element<'a, M> {
    text(label.to_ascii_uppercase())
        .size(10.5)
        .font(inter_weight(Weight::Semibold))
        .color(t.text_muted)
        .into()
}

pub fn card<'a, M: 'a>(
    content: impl Into<Element<'a, M>>,
    t: PaletteTokens,
) -> container::Container<'a, M> {
    container(content)
        .padding(16)
        .style(move |_| container::Style {
            background: Some(Background::Color(t.bg_card)),
            border: Border {
                color: t.border_card,
                width: 1.0,
                radius: Radius::from(RADIUS_CARD),
            },
            text_color: Some(t.text_primary),
            ..Default::default()
        })
}

pub fn subtle_card<'a, M: 'a>(
    content: impl Into<Element<'a, M>>,
    t: PaletteTokens,
) -> container::Container<'a, M> {
    container(content)
        .padding(12)
        .style(move |_| container::Style {
            background: Some(Background::Color(t.bg_card_subtle)),
            border: Border {
                color: t.border_subtle,
                width: 1.0,
                radius: Radius::from(10.0),
            },
            text_color: Some(t.text_primary),
            ..Default::default()
        })
}

pub fn kpi_card<'a, M: 'a>(
    title: &'a str,
    meta: String,
    value: String,
    ratio: f32,
    bar_color: Color,
    value_color: Color,
    t: PaletteTokens,
) -> Element<'a, M> {
    let pct = (ratio.clamp(0.0, 1.0) * 100.0).round() as u16;
    let bar: Element<'a, M> = if pct == 0 {
        container(text(""))
            .width(Length::Fill)
            .height(Length::Fixed(4.0))
            .style(move |_| container::Style {
                background: Some(Background::Color(t.pill_bg)),
                border: Border {
                    radius: Radius::from(RADIUS_PILL),
                    ..Default::default()
                },
                ..Default::default()
            })
            .into()
    } else {
        let empty_parts = 100_u16.saturating_sub(pct);
        container(
            row![
                container(text(""))
                    .width(Length::FillPortion(pct))
                    .height(Length::Fixed(4.0))
                    .style(move |_| container::Style {
                        background: Some(Background::Color(bar_color)),
                        border: Border {
                            radius: Radius::from(RADIUS_PILL),
                            ..Default::default()
                        },
                        ..Default::default()
                    }),
                container(text(""))
                    .width(Length::FillPortion(empty_parts.max(1)))
                    .height(Length::Fixed(4.0)),
            ]
            .width(Length::Fill),
        )
        .width(Length::Fill)
        .height(Length::Fixed(4.0))
        .style(move |_| container::Style {
            background: Some(Background::Color(t.pill_bg)),
            border: Border {
                radius: Radius::from(RADIUS_PILL),
                ..Default::default()
            },
            ..Default::default()
        })
        .into()
    };

    let k_dot = container(text(""))
        .width(Length::Fixed(6.0))
        .height(Length::Fixed(6.0))
        .style(move |_| container::Style {
            background: Some(Background::Color(if pct == 0 {
                t.text_muted
            } else {
                bar_color
            })),
            border: Border {
                radius: Radius::from(RADIUS_PILL),
                ..Default::default()
            },
            ..Default::default()
        });

    card(
        column![
            row![
                row![k_dot, section_kicker(title, t)]
                    .spacing(6)
                    .align_y(Alignment::Center),
                container(text("")).width(Length::Fill),
                text(meta)
                    .size(11)
                    .font(MONO_FONT)
                    .wrapping(iced::widget::text::Wrapping::None)
                    .color(t.text_muted),
            ]
            .align_y(Alignment::Center)
            .spacing(6)
            .width(Length::Fill),
            text(value)
                .size(24)
                .font(mono_weight(Weight::Semibold))
                .color(value_color),
            bar,
        ]
        .spacing(10)
        .width(Length::Fill),
        t,
    )
    .width(Length::Fill)
    .into()
}

pub fn status_pill<'a, M: 'a>(
    label: impl iced::widget::text::IntoFragment<'a>,
    dot_color: Color,
    bg: Color,
    fg: Color,
) -> Element<'a, M> {
    let dot = container(text(""))
        .width(Length::Fixed(7.0))
        .height(Length::Fixed(7.0))
        .style(move |_| container::Style {
            background: Some(Background::Color(dot_color)),
            border: Border {
                radius: Radius::from(RADIUS_PILL),
                ..Default::default()
            },
            ..Default::default()
        });
    container(
        row![dot, text(label).size(12).color(fg)]
            .spacing(6)
            .align_y(Alignment::Center),
    )
    .padding(Padding::from([4, 10]))
    .style(move |_| container::Style {
        background: Some(Background::Color(bg)),
        border: Border {
            radius: Radius::from(RADIUS_PILL),
            ..Default::default()
        },
        ..Default::default()
    })
    .into()
}

pub fn color_pill<'a, M: Clone + 'a>(
    hex: &'a str,
    swatch: Color,
    on_press: M,
    t: PaletteTokens,
) -> Element<'a, M> {
    color_pill_state(hex, swatch, false, on_press, t)
}

pub fn color_pill_state<'a, M: Clone + 'a>(
    hex: &'a str,
    swatch: Color,
    active: bool,
    on_press: M,
    t: PaletteTokens,
) -> Element<'a, M> {
    let dot = container(text(""))
        .width(Length::Fixed(10.0))
        .height(Length::Fixed(10.0))
        .style(move |_| container::Style {
            background: Some(Background::Color(swatch)),
            border: Border {
                color: Color::from_rgba(1.0, 1.0, 1.0, 0.28),
                width: 1.0,
                radius: Radius::from(RADIUS_PILL),
            },
            ..Default::default()
        });
    button(
        row![
            dot,
            text(hex).size(11).font(MONO_FONT).color(if active {
                t.text_primary
            } else {
                t.text_secondary
            })
        ]
        .spacing(6)
        .align_y(Alignment::Center),
    )
    .padding(Padding::from([4, 9]))
    .on_press(on_press)
    .style(move |_, status| button::Style {
        background: Some(Background::Color(if active {
            t.accent_soft
        } else if matches!(status, button::Status::Hovered) {
            t.bg_hover
        } else {
            t.bg_input
        })),
        border: Border {
            color: if active { t.accent } else { t.border_input },
            width: if active { 1.5 } else { 1.0 },
            radius: Radius::from(RADIUS_PILL),
        },
        text_color: t.text_primary,
        ..Default::default()
    })
    .into()
}

/// Thin rounded vertical scrollable with a guaranteed right gutter so thumbs never overlap toggles.
pub fn styled_scrollable<'a, M: 'a>(
    content: impl Into<Element<'a, M>>,
    t: PaletteTokens,
) -> scrollable::Scrollable<'a, M> {
    scrollable(container(content).width(Length::Fill).padding(Padding {
        top: 0.0,
        right: 10.0,
        bottom: 0.0,
        left: 0.0,
    }))
    .direction(scrollable::Direction::Vertical(
        scrollable::Scrollbar::new()
            .width(5)
            .margin(2)
            .scroller_width(5),
    ))
    .style(move |_, status| {
        let scroller_color = match status {
            scrollable::Status::Dragged { .. } => Color {
                a: 0.65,
                ..t.text_secondary
            },
            scrollable::Status::Hovered { .. } => Color {
                a: 0.48,
                ..t.text_muted
            },
            _ => Color {
                a: 0.28,
                ..t.text_muted
            },
        };
        scrollable::Style {
            container: container::Style::default(),
            vertical_rail: scrollable::Rail {
                background: None,
                border: Border::default(),
                scroller: scrollable::Scroller {
                    background: Background::Color(scroller_color),
                    border: Border {
                        radius: Radius::from(RADIUS_PILL),
                        ..Default::default()
                    },
                },
            },
            horizontal_rail: scrollable::Rail {
                background: None,
                border: Border::default(),
                scroller: scrollable::Scroller {
                    background: Background::Color(scroller_color),
                    border: Border {
                        radius: Radius::from(RADIUS_PILL),
                        ..Default::default()
                    },
                },
            },
            gap: None,
            auto_scroll: scrollable::AutoScroll {
                background: Background::Color(t.bg_card),
                border: Border::default(),
                shadow: iced::Shadow::default(),
                icon: t.text_primary,
            },
        }
    })
}

/// Always-rounded toggle switch.
pub fn rounded_switch<'a, M: Clone + 'a>(
    is_on: bool,
    on_toggle: M,
    t: PaletteTokens,
) -> Element<'a, M> {
    rounded_switch_state(is_on, Some(on_toggle), t)
}

pub fn rounded_switch_state<'a, M: Clone + 'a>(
    is_on: bool,
    on_toggle: Option<M>,
    t: PaletteTokens,
) -> Element<'a, M> {
    let enabled = on_toggle.is_some();
    let knob = container(text(""))
        .width(Length::Fixed(16.0))
        .height(Length::Fixed(16.0))
        .style(move |_| container::Style {
            background: Some(Background::Color(if !enabled {
                t.text_muted
            } else if is_on {
                t.accent_fg
            } else {
                t.text_secondary
            })),
            border: Border {
                radius: Radius::from(RADIUS_PILL),
                ..Default::default()
            },
            ..Default::default()
        });
    let track_inner = if is_on {
        row![container(text("")).width(Length::Fill), knob].align_y(Alignment::Center)
    } else {
        row![knob, container(text("")).width(Length::Fill)].align_y(Alignment::Center)
    };

    let mut btn = button(
        container(track_inner)
            .width(Length::Fixed(40.0))
            .height(Length::Fixed(22.0))
            .padding(3)
            .align_y(Alignment::Center)
            .style(move |_| container::Style {
                background: Some(Background::Color(if !enabled {
                    t.bg_card_subtle
                } else if is_on {
                    t.accent_solid
                } else {
                    t.pill_bg
                })),
                border: Border {
                    color: if !enabled {
                        t.border_subtle
                    } else if is_on {
                        t.accent_solid
                    } else {
                        t.border_input
                    },
                    width: 1.0,
                    radius: Radius::from(RADIUS_PILL),
                },
                ..Default::default()
            }),
    )
    .padding(0)
    .style(move |_, status| button::Style {
        background: if enabled && matches!(status, button::Status::Hovered) {
            Some(Background::Color(t.bg_hover))
        } else {
            None
        },
        border: Border {
            radius: Radius::from(RADIUS_PILL),
            ..Default::default()
        },
        ..Default::default()
    });
    if let Some(msg) = on_toggle {
        btn = btn.on_press(msg);
    }
    btn.into()
}

/// Custom rounded dropdown menu replacing raw square picklists.
pub fn rounded_dropdown<'a, T, L, V, M>(
    options: L,
    selected: Option<V>,
    on_selected: impl Fn(T) -> M + 'a,
    t: PaletteTokens,
) -> Element<'a, M>
where
    T: std::fmt::Display + PartialEq + Clone + 'a,
    L: std::borrow::Borrow<[T]> + 'a,
    V: std::borrow::Borrow<T> + 'a,
    M: Clone + 'a,
{
    pick_list(options, selected, on_selected)
        .padding(Padding::from([8, 13]))
        .text_size(13)
        .style(move |_, status| pick_list::Style {
            text_color: t.text_primary,
            placeholder_color: t.text_muted,
            handle_color: t.text_secondary,
            background: Background::Color(t.bg_input),
            border: Border {
                color: match status {
                    pick_list::Status::Hovered | pick_list::Status::Opened { .. } => t.accent,
                    _ => t.border_input,
                },
                width: 1.0,
                radius: Radius::from(RADIUS_CONTROL),
            },
        })
        .menu_style(move |_| iced::overlay::menu::Style {
            background: Background::Color(t.bg_card),
            border: Border {
                color: t.border_input,
                width: 1.0,
                radius: Radius::from(10.0),
            },
            text_color: t.text_primary,
            selected_text_color: t.accent_text,
            selected_background: Background::Color(t.accent_soft),
            shadow: iced::Shadow::default(),
        })
        .into()
}

pub fn divider<'a, M: 'a>(t: PaletteTokens) -> Element<'a, M> {
    container(text(""))
        .width(Length::Fill)
        .height(Length::Fixed(1.0))
        .style(move |_| container::Style {
            background: Some(Background::Color(t.border_subtle)),
            ..Default::default()
        })
        .into()
}

pub fn btn_primary<'a, M: Clone + 'a>(
    label: &'a str,
    on_press: M,
    t: PaletteTokens,
) -> Element<'a, M> {
    btn_primary_state(label, Some(on_press), t)
}

pub fn btn_primary_state<'a, M: Clone + 'a>(
    label: &'a str,
    on_press: Option<M>,
    t: PaletteTokens,
) -> Element<'a, M> {
    let enabled = on_press.is_some();
    let mut btn =
        button(
            text(label)
                .size(13.5)
                .color(if enabled { t.accent_fg } else { t.text_muted }),
        )
        .padding(Padding::from([9, 16]))
        .style(move |_, status| button::Style {
            background: Some(Background::Color(if !enabled {
                t.pill_bg
            } else if matches!(status, button::Status::Hovered) {
                t.accent_hover
            } else {
                t.accent_solid
            })),
            border: Border {
                color: if enabled {
                    t.accent_solid
                } else {
                    t.border_subtle
                },
                width: 1.0,
                radius: Radius::from(RADIUS_CONTROL),
            },
            text_color: if enabled { t.accent_fg } else { t.text_muted },
            ..Default::default()
        });
    if let Some(msg) = on_press {
        btn = btn.on_press(msg);
    }
    btn.into()
}

pub fn btn_danger<'a, M: Clone + 'a>(
    label: &'a str,
    on_press: M,
    t: PaletteTokens,
) -> Element<'a, M> {
    button(text(label).size(13.5).color(Color::WHITE))
        .padding(Padding::from([9, 16]))
        .on_press(on_press)
        .style(move |_, status| button::Style {
            background: Some(Background::Color(
                if matches!(status, button::Status::Hovered) {
                    Color::from_rgb8(0xA6, 0x22, 0x15)
                } else {
                    t.close_hover_bg
                },
            )),
            border: Border {
                color: t.close_hover_bg,
                width: 1.0,
                radius: Radius::from(RADIUS_CONTROL),
            },
            text_color: Color::WHITE,
            ..Default::default()
        })
        .into()
}

pub fn btn_secondary<'a, M: Clone + 'a>(
    label: impl iced::widget::text::IntoFragment<'a>,
    on_press: M,
    t: PaletteTokens,
) -> Element<'a, M> {
    button(text(label).size(13.5).color(t.text_primary))
        .padding(Padding::from([9, 16]))
        .on_press(on_press)
        .style(move |_, status| button::Style {
            background: Some(Background::Color(match status {
                button::Status::Hovered => t.bg_hover,
                _ => t.bg_card,
            })),
            border: Border {
                color: t.border_input,
                width: 1.0,
                radius: Radius::from(RADIUS_CONTROL),
            },
            text_color: t.text_primary,
            ..Default::default()
        })
        .into()
}

pub fn pill_tab<'a, M: Clone + 'a>(
    label: impl iced::widget::text::IntoFragment<'a>,
    active: bool,
    on_press: M,
    t: PaletteTokens,
) -> Element<'a, M> {
    button(text(label).size(13).color(if active {
        t.accent_text
    } else {
        t.text_secondary
    }))
    .padding(Padding::from([7, 14]))
    .on_press(on_press)
    .style(move |_, status| button::Style {
        background: Some(Background::Color(if active {
            t.accent_soft
        } else if matches!(status, button::Status::Hovered) {
            t.bg_hover
        } else {
            Color::TRANSPARENT
        })),
        border: Border {
            color: if active { t.accent } else { t.border_subtle },
            width: 1.0,
            radius: Radius::from(RADIUS_PILL),
        },
        text_color: if active {
            t.accent_text
        } else {
            t.text_secondary
        },
        ..Default::default()
    })
    .into()
}

pub fn seg_btn<'a, M: Clone + 'a>(
    label: &'a str,
    active: bool,
    on_press: M,
    t: PaletteTokens,
) -> Element<'a, M> {
    seg_btn_state(label, active, Some(on_press), t)
}

pub fn seg_btn_state<'a, M: Clone + 'a>(
    label: &'a str,
    active: bool,
    on_press: Option<M>,
    t: PaletteTokens,
) -> Element<'a, M> {
    let enabled = on_press.is_some();
    let fg = if !enabled {
        t.text_muted
    } else if active {
        t.accent_text
    } else {
        t.text_secondary
    };
    let mut btn = button(text(label).size(13).color(fg))
        .padding(Padding::from([7, 14]))
        .style(move |_, status| button::Style {
            background: Some(Background::Color(if active && enabled {
                t.accent_soft
            } else if active && !enabled {
                t.pill_bg
            } else if enabled && matches!(status, button::Status::Hovered) {
                t.bg_hover
            } else {
                Color::TRANSPARENT
            })),
            border: Border {
                radius: Radius::from(6.0),
                ..Default::default()
            },
            text_color: fg,
            ..Default::default()
        });
    if let Some(msg) = on_press {
        btn = btn.on_press(msg);
    }
    btn.into()
}

pub fn segmented_bar<'a, M: 'a>(items: Vec<Element<'a, M>>, t: PaletteTokens) -> Element<'a, M> {
    container(row(items).spacing(3).align_y(Alignment::Center))
        .padding(3)
        .style(move |_| container::Style {
            background: Some(Background::Color(t.bg_input)),
            border: Border {
                color: t.border_card,
                width: 1.0,
                radius: Radius::from(RADIUS_CONTROL),
            },
            ..Default::default()
        })
        .into()
}

pub fn matte_slider<'a, M>(
    range: std::ops::RangeInclusive<i32>,
    value: i32,
    step: i32,
    on_change: impl Fn(i32) -> M + 'a,
    t: PaletteTokens,
) -> Element<'a, M>
where
    M: Clone + 'a,
{
    matte_slider_state(range, value, step, on_change, true, t)
}

pub fn matte_slider_state<'a, M>(
    range: std::ops::RangeInclusive<i32>,
    value: i32,
    step: i32,
    on_change: impl Fn(i32) -> M + 'a,
    enabled: bool,
    t: PaletteTokens,
) -> Element<'a, M>
where
    M: Clone + 'a,
{
    if !enabled {
        let min = *range.start() as f32;
        let max = *range.end() as f32;
        let frac = if (max - min).abs() > f32::EPSILON {
            ((value as f32 - min) / (max - min)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let left_p = (frac * 100.0).round() as u16;
        let right_p = 100_u16.saturating_sub(left_p);
        let handle = container(text(""))
            .width(Length::Fixed(13.0))
            .height(Length::Fixed(13.0))
            .style(move |_| container::Style {
                background: Some(Background::Color(t.text_muted)),
                border: Border {
                    color: t.bg_card,
                    width: 2.0,
                    radius: Radius::from(RADIUS_PILL),
                },
                ..Default::default()
            });
        let left_track = container(text(""))
            .width(if left_p == 0 {
                Length::Fixed(0.0)
            } else {
                Length::FillPortion(left_p)
            })
            .height(Length::Fixed(4.0))
            .style(move |_| container::Style {
                background: Some(Background::Color(t.border_input)),
                border: Border {
                    radius: Radius::from(RADIUS_PILL),
                    ..Default::default()
                },
                ..Default::default()
            });
        let right_track = container(text(""))
            .width(if right_p == 0 {
                Length::Fixed(0.0)
            } else {
                Length::FillPortion(right_p)
            })
            .height(Length::Fixed(4.0))
            .style(move |_| container::Style {
                background: Some(Background::Color(t.pill_bg)),
                border: Border {
                    radius: Radius::from(RADIUS_PILL),
                    ..Default::default()
                },
                ..Default::default()
            });
        return container(
            row![left_track, handle, right_track]
                .align_y(Alignment::Center)
                .width(Length::Fill),
        )
        .height(Length::Fixed(18.0))
        .align_y(Alignment::Center)
        .width(Length::Fill)
        .into();
    }

    slider(range, value, on_change)
        .step(step)
        .height(18)
        .style(move |_, _| slider::Style {
            rail: slider::Rail {
                backgrounds: (Background::Color(t.accent), Background::Color(t.pill_bg)),
                width: 4.0,
                border: Border {
                    radius: Radius::from(RADIUS_PILL),
                    ..Default::default()
                },
            },
            handle: slider::Handle {
                shape: slider::HandleShape::Circle { radius: 7.0 },
                background: Background::Color(t.accent),
                border_width: 2.0,
                border_color: t.bg_card,
            },
        })
        .into()
}

pub fn matte_input<'a, M: Clone + 'a>(
    placeholder: &'a str,
    value: &'a str,
    on_input: impl Fn(String) -> M + 'a,
    t: PaletteTokens,
) -> Element<'a, M> {
    text_input(placeholder, value)
        .on_input(on_input)
        .padding(Padding::from([9, 13]))
        .size(13.5)
        .style(move |_, status| text_input::Style {
            background: Background::Color(t.bg_input),
            border: Border {
                color: match status {
                    text_input::Status::Focused { .. } => t.accent,
                    _ => t.border_input,
                },
                width: 1.0,
                radius: Radius::from(RADIUS_CONTROL),
            },
            icon: t.text_muted,
            placeholder: t.text_muted,
            value: t.text_primary,
            selection: t.accent_soft,
        })
        .into()
}

/// Centered matte modal overlay with scrim backdrop.
pub fn modal_overlay<'a, M: Clone + 'a>(
    base: Element<'a, M>,
    dialog: Element<'a, M>,
    on_dismiss: M,
    t: PaletteTokens,
) -> Element<'a, M> {
    let backdrop = button(
        container(text(""))
            .width(Length::Fill)
            .height(Length::Fill)
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgba(0.0, 0.0, 0.0, 0.58))),
                ..Default::default()
            }),
    )
    .padding(0)
    .width(Length::Fill)
    .height(Length::Fill)
    .on_press(on_dismiss)
    .style(|_, _| button::Style::default());

    let centered_dialog = container(
        container(dialog)
            .max_width(580.0)
            .width(Length::Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(t.bg_card)),
                border: Border {
                    color: t.border_input,
                    width: 1.0,
                    radius: Radius::from(RADIUS_CARD),
                },
                text_color: Some(t.text_primary),
                ..Default::default()
            }),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .center_x(Length::Fill)
    .padding(Padding::from([56, 24]));

    stack![base, backdrop, centered_dialog].into()
}
