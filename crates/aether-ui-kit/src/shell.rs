//! Seamless matte topbar + collapsible sidebar + rounded inset canvas shell.

use iced::border::Radius;
use iced::mouse;
use iced::widget::canvas::{self, Canvas, Geometry, Path, Stroke};
use iced::widget::{button, column, container, row, scrollable, text};
use iced::{
    Alignment, Background, Border, Color, Element, Length, Padding, Point, Rectangle, Renderer,
    Size, Theme,
};

use crate::theme::{PaletteTokens, RADIUS_CANVAS_TOP_LEFT, RADIUS_CONTROL, RADIUS_PILL};

/// Navigation item rendered in the collapsible sidebar.
pub struct NavItem<'a, M> {
    pub label: &'a str,
    pub short_glyph: &'a str,
    pub badge: Option<String>,
    pub active: bool,
    pub on_press: M,
}

struct NavIconCanvas {
    kind: &'static str,
    color: Color,
}

impl<M> canvas::Program<M> for NavIconCanvas {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let stroke = Stroke::default()
            .with_color(self.color)
            .with_width(1.5)
            .with_line_cap(canvas::LineCap::Round)
            .with_line_join(canvas::LineJoin::Round);

        match self.kind {
            "tune" => {
                // Three horizontal sliders with circular knobs.
                for (y, kx) in [(4.0, 6.0), (8.5, 11.5), (13.0, 8.0)] {
                    frame.stroke(&Path::line(Point::new(2.0, y), Point::new(15.0, y)), stroke);
                    frame.fill(&Path::circle(Point::new(kx, y), 2.1), self.color);
                }
            }
            "curves" => {
                let path = Path::new(|b| {
                    b.move_to(Point::new(2.0, 13.5));
                    b.line_to(Point::new(6.0, 9.5));
                    b.line_to(Point::new(10.0, 6.0));
                    b.line_to(Point::new(15.0, 5.5));
                });
                frame.stroke(&path, stroke);
                frame.fill(&Path::circle(Point::new(6.0, 9.5), 1.6), self.color);
                frame.fill(&Path::circle(Point::new(10.0, 6.0), 1.6), self.color);
            }
            "osd" => {
                frame.stroke(
                    &Path::rounded_rectangle(
                        Point::new(2.0, 3.0),
                        Size::new(13.0, 9.5),
                        Radius::from(2.0),
                    ),
                    stroke,
                );
                frame.stroke(
                    &Path::line(Point::new(5.5, 14.5), Point::new(11.5, 14.5)),
                    stroke,
                );
                frame.stroke(
                    &Path::line(Point::new(4.5, 7.0), Point::new(8.5, 7.0)),
                    stroke,
                );
                frame.stroke(
                    &Path::line(Point::new(4.5, 9.5), Point::new(10.5, 9.5)),
                    stroke,
                );
            }
            "programs" => {
                for (x, y) in [(2.5, 3.0), (9.5, 3.0), (2.5, 10.0), (9.5, 10.0)] {
                    frame.stroke(
                        &Path::rounded_rectangle(
                            Point::new(x, y),
                            Size::new(5.0, 5.0),
                            Radius::from(1.2),
                        ),
                        stroke,
                    );
                }
            }
            "settings" => {
                frame.stroke(&Path::circle(Point::new(8.5, 8.5), 4.5), stroke);
                frame.stroke(&Path::circle(Point::new(8.5, 8.5), 1.7), stroke);
                for (x1, y1, x2, y2) in [
                    (8.5, 2.0, 8.5, 4.0),
                    (8.5, 13.0, 8.5, 15.0),
                    (2.0, 8.5, 4.0, 8.5),
                    (13.0, 8.5, 15.0, 8.5),
                ] {
                    frame.stroke(&Path::line(Point::new(x1, y1), Point::new(x2, y2)), stroke);
                }
            }
            "report" => {
                frame.stroke(&Path::circle(Point::new(8.5, 8.5), 6.0), stroke);
                frame.stroke(
                    &Path::line(Point::new(8.5, 5.2), Point::new(8.5, 9.0)),
                    stroke,
                );
                frame.fill(&Path::circle(Point::new(8.5, 11.7), 1.0), self.color);
            }
            "collapse" => {
                let p = Path::new(|b| {
                    b.move_to(Point::new(10.5, 4.0));
                    b.line_to(Point::new(6.0, 8.5));
                    b.line_to(Point::new(10.5, 13.0));
                });
                frame.stroke(&p, stroke);
            }
            "expand" => {
                let p = Path::new(|b| {
                    b.move_to(Point::new(6.5, 4.0));
                    b.line_to(Point::new(11.0, 8.5));
                    b.line_to(Point::new(6.5, 13.0));
                });
                frame.stroke(&p, stroke);
            }
            _ => {
                frame.stroke(&Path::circle(Point::new(8.5, 8.5), 4.0), stroke);
            }
        }
        vec![frame.into_geometry()]
    }
}

fn nav_icon<'a, M: 'a>(glyph: &'a str, color: Color) -> Element<'a, M> {
    let kind = match glyph {
        "tune" | "T" => "tune",
        "curves" | "C" => "curves",
        "osd" | "O" => "osd",
        "programs" | "P" => "programs",
        "settings" | "S" => "settings",
        "report" | "!" => "report",
        "collapse" | "<" => "collapse",
        "expand" | ">" => "expand",
        _ => "dot",
    };
    Canvas::new(NavIconCanvas { kind, color })
        .width(Length::Fixed(17.0))
        .height(Length::Fixed(17.0))
        .into()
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
        let icon_color = if active {
            t.accent_text
        } else {
            t.text_secondary
        };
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
            container(nav_icon(item.short_glyph, icon_color))
                .width(Length::Fill)
                .align_x(Alignment::Center)
                .into()
        } else {
            let mut r = row![
                indicator,
                nav_icon(item.short_glyph, icon_color),
                text(item.label).size(13).color(if active {
                    t.text_primary
                } else {
                    t.text_secondary
                }),
            ]
            .spacing(9)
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
