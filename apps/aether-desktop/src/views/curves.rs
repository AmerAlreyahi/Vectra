//! Curves view: interactive iced `canvas::Program` for V/F and Fan curves.

use aether_ui_kit::{
    MONO_FONT, PaletteTokens, RADIUS_CONTROL, btn_primary_state, btn_secondary, card, inter_weight,
    pill_tab, seg_btn, segmented_bar, subtle_card,
};
use iced::font::Weight;
use iced::widget::canvas::{self, Action, Canvas, Event, Geometry, Path, Stroke};
use iced::widget::{column, container, row, text};
use iced::{
    Alignment, Background, Border, Color, Element, Length, Padding, Point, Rectangle, Renderer,
    keyboard, mouse,
};

use crate::state::{AetherApp, CurveDrawMode, CurveTab, Message};

const PAD_L: f32 = 62.0;
const PAD_R: f32 = 22.0;
const PAD_T: f32 = 20.0;
const PAD_B: f32 = 44.0;

#[derive(Debug, Default)]
struct CurveCanvasState {
    dragging_idx: Option<usize>,
    last_press: Option<(usize, std::time::Instant)>,
    modifiers: keyboard::Modifiers,
}

/// Pure nearest-X node lookup used by `Freehand Draw` mode.
pub(crate) fn nearest_x_node(
    cursor_x: f32,
    bounds: Rectangle,
    points: &[(f32, f32)],
) -> Option<usize> {
    let plot_w = (bounds.width - PAD_L - PAD_R).max(10.0);
    points
        .iter()
        .enumerate()
        .map(|(i, &(nx, _))| {
            let px = PAD_L + nx.clamp(0.0, 1.0) * plot_w;
            (i, (cursor_x - px).abs())
        })
        .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
        .map(|(i, _)| i)
}

/// Pure hit-test returning the nearest curve node index within `max_dist_px`.
pub(crate) fn hit_test_node(
    cursor: Point,
    bounds: Rectangle,
    points: &[(f32, f32)],
    max_dist_px: f32,
) -> Option<usize> {
    let plot_w = (bounds.width - PAD_L - PAD_R).max(10.0);
    let plot_h = (bounds.height - PAD_T - PAD_B).max(10.0);
    points
        .iter()
        .enumerate()
        .map(|(i, &(nx, ny))| {
            let px = PAD_L + nx.clamp(0.0, 1.0) * plot_w;
            let py = PAD_T + (1.0 - ny.clamp(0.0, 1.0)) * plot_h;
            let dx = cursor.x - px;
            let dy = cursor.y - py;
            (i, (dx * dx + dy * dy).sqrt())
        })
        .filter(|&(_, d)| d <= max_dist_px)
        .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
        .map(|(i, _)| i)
}

/// Pure hit-test checking whether a cursor position lies inside the interactive plot rectangle.
pub(crate) fn is_inside_plot(local: Point, bounds: Rectangle) -> bool {
    local.x >= PAD_L
        && local.x <= bounds.width - PAD_R
        && local.y >= PAD_T
        && local.y <= bounds.height - PAD_B
}

/// Pure coordinate mapper converting a canvas Y coordinate into normalized `0..=1` curve height.
pub(crate) fn cursor_y_to_normalized(cursor_y: f32, bounds: Rectangle) -> f32 {
    let plot_h = (bounds.height - PAD_T - PAD_B).max(10.0);
    (1.0 - ((cursor_y - PAD_T) / plot_h)).clamp(0.0, 1.0)
}

struct CurveCanvasProgram {
    tab: CurveTab,
    draw_mode: CurveDrawMode,
    points: Vec<(f32, f32)>,
    locked: bool,
    tokens: PaletteTokens,
}

impl canvas::Program<Message> for CurveCanvasProgram {
    type State = CurveCanvasState;

    fn update(
        &self,
        state: &mut Self::State,
        event: &Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<Action<Message>> {
        if let Event::Keyboard(keyboard::Event::ModifiersChanged(m)) = event {
            state.modifiers = *m;
            return None;
        }
        if self.locked {
            state.dragging_idx = None;
            return None;
        }
        let local = cursor.position_in(bounds)?;
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let hit = if matches!(self.draw_mode, CurveDrawMode::Freehand) {
                    nearest_x_node(local.x, bounds, &self.points)?
                } else {
                    hit_test_node(local, bounds, &self.points, 22.0)?
                };
                let now = std::time::Instant::now();
                let is_double = state.last_press.is_some_and(|(prev, t)| {
                    prev == hit && now.duration_since(t).as_millis() < 380
                });
                state.last_press = Some((hit, now));
                if is_double && self.tab == CurveTab::Vf {
                    state.dragging_idx = None;
                    return Some(Action::publish(Message::FlattenFromPoint(hit)).and_capture());
                }
                state.dragging_idx = Some(hit);
                Some(Action::request_redraw().and_capture())
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                let mut idx = state.dragging_idx?;
                if matches!(self.draw_mode, CurveDrawMode::Freehand)
                    && let Some(nearest) = nearest_x_node(local.x, bounds, &self.points)
                {
                    idx = nearest;
                    state.dragging_idx = Some(nearest);
                }
                let ny = cursor_y_to_normalized(local.y, bounds);
                let shift_all = state.modifiers.shift()
                    || (matches!(self.draw_mode, CurveDrawMode::Assist)
                        && idx == 4
                        && !state.modifiers.control());
                Some(
                    Action::publish(Message::CurvePointDrag {
                        idx,
                        normalized_y: ny,
                        shift_all,
                    })
                    .and_capture(),
                )
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                if state.dragging_idx.take().is_some() {
                    Some(Action::request_redraw().and_capture())
                } else {
                    None
                }
            }
            Event::Mouse(mouse::Event::WheelScrolled { delta }) => {
                let idx = hit_test_node(local, bounds, &self.points, 36.0)?;
                let dy = match *delta {
                    mouse::ScrollDelta::Lines { y, .. } => y,
                    mouse::ScrollDelta::Pixels { y, .. } => y / 24.0,
                };
                if dy.abs() < 0.01 {
                    return None;
                }
                let step = if dy > 0.0 { 1 } else { -1 };
                Some(Action::publish(Message::CurveNudge { idx, delta: step }).and_capture())
            }
            _ => None,
        }
    }

    fn mouse_interaction(
        &self,
        state: &Self::State,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        if state.dragging_idx.is_some() {
            return mouse::Interaction::Grabbing;
        }
        let Some(local) = cursor.position_in(bounds) else {
            return mouse::Interaction::default();
        };
        if self.locked {
            return mouse::Interaction::default();
        }
        if hit_test_node(local, bounds, &self.points, 22.0).is_some() {
            return mouse::Interaction::Grab;
        }
        if is_inside_plot(local, bounds) {
            return mouse::Interaction::Crosshair;
        }
        mouse::Interaction::default()
    }

    fn draw(
        &self,
        state: &Self::State,
        renderer: &Renderer,
        _theme: &iced::Theme,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let plot_w = (bounds.width - PAD_L - PAD_R).max(10.0);
        let plot_h = (bounds.height - PAD_T - PAD_B).max(10.0);

        frame.fill(
            &Path::rounded_rectangle(
                Point::ORIGIN,
                bounds.size(),
                iced::border::Radius::from(RADIUS_CONTROL),
            ),
            self.tokens.bg_input,
        );

        for i in 0..=5 {
            let frac = (i as f32) / 5.0;
            let y = PAD_T + plot_h * frac;
            let x = PAD_L + plot_w * frac;
            frame.stroke(
                &Path::line(Point::new(PAD_L, y), Point::new(PAD_L + plot_w, y)),
                Stroke::default()
                    .with_color(self.tokens.border_subtle)
                    .with_width(1.0),
            );
            frame.stroke(
                &Path::line(Point::new(x, PAD_T), Point::new(x, PAD_T + plot_h)),
                Stroke::default()
                    .with_color(self.tokens.border_subtle)
                    .with_width(1.0),
            );

            // Y-axis tick labels (right-aligned snug to plot edge)
            let y_val = match self.tab {
                CurveTab::Vf => format!("{}", (2200.0 - frac * 1200.0).round() as i32),
                CurveTab::Fan => format!("{}%", (100.0 - frac * 100.0).round() as i32),
            };
            frame.fill_text(canvas::Text {
                content: y_val,
                position: Point::new(PAD_L - 8.0, y),
                color: self.tokens.text_muted,
                size: 10.5.into(),
                font: MONO_FONT,
                align_x: iced::widget::text::Alignment::Right,
                align_y: iced::alignment::Vertical::Center,
                ..Default::default()
            });

            // X-axis tick labels (centered cleanly under each gridline)
            let x_val = match self.tab {
                CurveTab::Vf => format!("{}", (700.0 + frac * 500.0).round() as i32),
                CurveTab::Fan => format!("{}°", (20.0 + frac * 80.0).round() as i32),
            };
            frame.fill_text(canvas::Text {
                content: x_val,
                position: Point::new(x, PAD_T + plot_h + 14.0),
                color: self.tokens.text_muted,
                size: 10.5.into(),
                font: MONO_FONT,
                align_x: iced::widget::text::Alignment::Center,
                align_y: iced::alignment::Vertical::Center,
                ..Default::default()
            });
        }

        let line_color = match self.tab {
            CurveTab::Vf => self.tokens.accent,
            CurveTab::Fan => self.tokens.success_dot,
        };
        let fill_color = Color {
            a: 0.11,
            ..line_color
        };

        if self.points.len() >= 2 {
            let mapped: Vec<Point> = self
                .points
                .iter()
                .map(|&(nx, ny)| {
                    Point::new(
                        PAD_L + nx.clamp(0.0, 1.0) * plot_w,
                        PAD_T + (1.0 - ny.clamp(0.0, 1.0)) * plot_h,
                    )
                })
                .collect();

            // Subtle translucent area fill under curve
            let baseline_y = PAD_T + plot_h;
            let area = Path::new(|b| {
                b.move_to(Point::new(mapped[0].x, baseline_y));
                for &pt in &mapped {
                    b.line_to(pt);
                }
                b.line_to(Point::new(mapped[mapped.len() - 1].x, baseline_y));
                b.close();
            });
            frame.fill(&area, fill_color);

            let path = Path::new(|b| {
                b.move_to(mapped[0]);
                for &pt in &mapped[1..] {
                    b.line_to(pt);
                }
            });
            frame.stroke(
                &path,
                Stroke::default().with_color(line_color).with_width(2.5),
            );

            for (i, &pt) in mapped.iter().enumerate() {
                let is_target = self.tab == CurveTab::Vf
                    && matches!(self.draw_mode, CurveDrawMode::Assist)
                    && i == 4;
                let radius = if state.dragging_idx == Some(i) {
                    8.0
                } else if is_target {
                    7.0
                } else {
                    5.5
                };
                let stroke_col = if is_target {
                    self.tokens.success_dot
                } else {
                    line_color
                };
                frame.fill(&Path::circle(pt, radius), self.tokens.bg_card);
                frame.stroke(
                    &Path::circle(pt, radius),
                    Stroke::default().with_color(stroke_col).with_width(2.2),
                );
            }
        }

        // Hover / drag crosshair + live coordinate readout (only when cursor is inside the plot)
        if let Some(local) = cursor.position_in(bounds)
            && is_inside_plot(local, bounds)
        {
            let cross = Stroke::default()
                .with_color(Color {
                    a: 0.25,
                    ..self.tokens.text_secondary
                })
                .with_width(1.0);
            frame.stroke(
                &Path::line(
                    Point::new(local.x, PAD_T),
                    Point::new(local.x, PAD_T + plot_h),
                ),
                cross,
            );
            frame.stroke(
                &Path::line(
                    Point::new(PAD_L, local.y),
                    Point::new(PAD_L + plot_w, local.y),
                ),
                cross,
            );
            let nx = ((local.x - PAD_L) / plot_w).clamp(0.0, 1.0);
            let ny = (1.0 - (local.y - PAD_T) / plot_h).clamp(0.0, 1.0);
            let readout = match self.tab {
                CurveTab::Vf => format!(
                    "{:.0} mV · {:.0} MHz",
                    700.0 + nx * 500.0,
                    1000.0 + ny * 1200.0
                ),
                CurveTab::Fan => format!("{:.0} °C · {:.0}%", 20.0 + nx * 80.0, ny * 100.0),
            };
            let badge_w = 132.0;
            let bx = (PAD_L + plot_w - badge_w - 6.0).max(PAD_L + 6.0);
            frame.fill_rectangle(
                Point::new(bx, PAD_T + 4.0),
                iced::Size::new(badge_w, 20.0),
                self.tokens.bg_card,
            );
            frame.fill_text(canvas::Text {
                content: readout,
                position: Point::new(bx + 8.0, PAD_T + 8.0),
                color: self.tokens.text_primary,
                size: 10.5.into(),
                font: MONO_FONT,
                ..Default::default()
            });
        }

        let label = match self.tab {
            CurveTab::Vf => "X: Voltage (mV)  ·  Y: Core Frequency (MHz)",
            CurveTab::Fan => "X: GPU Temperature (°C)  ·  Y: Fan Duty (%)",
        };
        frame.fill_text(canvas::Text {
            content: label.into(),
            position: Point::new(PAD_L, bounds.height - 13.0),
            color: self.tokens.text_muted,
            size: 10.5.into(),
            ..Default::default()
        });

        vec![frame.into_geometry()]
    }
}

pub(crate) fn view<'a>(app: &'a AetherApp, t: PaletteTokens) -> Element<'a, Message> {
    let mut mode_items = Vec::new();
    if app.curve_tab == CurveTab::Vf {
        mode_items.push(seg_btn(
            "Undervolt Assist",
            app.curve_draw_mode == CurveDrawMode::Assist,
            Message::SetCurveDrawMode(CurveDrawMode::Assist),
            t,
        ));
    }
    mode_items.push(seg_btn(
        "Freehand Draw",
        app.curve_draw_mode == CurveDrawMode::Freehand,
        Message::SetCurveDrawMode(CurveDrawMode::Freehand),
        t,
    ));
    mode_items.push(seg_btn(
        "Node Drag",
        app.curve_draw_mode == CurveDrawMode::Nodes,
        Message::SetCurveDrawMode(CurveDrawMode::Nodes),
        t,
    ));

    let header = row![
        column![
            text("Curves")
                .size(24)
                .font(inter_weight(Weight::Semibold))
                .color(t.text_primary),
            text("Draw curves with Undervolt Assist, Freehand Brush, or Node Drag.")
                .size(13)
                .color(t.text_secondary),
        ]
        .spacing(4)
        .width(Length::Fill),
        segmented_bar(mode_items, t),
    ]
    .align_y(Alignment::Center)
    .width(Length::Fill);

    let tabs = row![
        pill_tab(
            "Voltage / Frequency",
            app.curve_tab == CurveTab::Vf,
            Message::SetCurveTab(CurveTab::Vf),
            t,
        ),
        pill_tab(
            "Fan Speed Curve",
            app.curve_tab == CurveTab::Fan,
            Message::SetCurveTab(CurveTab::Fan),
            t,
        ),
    ]
    .spacing(8);

    let tools: Element<'a, Message> = match app.curve_tab {
        CurveTab::Vf => row![
            btn_secondary(
                "Recommended Undervolt (875 mV @ 1815 MHz)",
                Message::ApplyRecommendedUndervolt,
                t,
            ),
            btn_secondary("-25 MHz", Message::ShiftVfCurve(-25), t),
            btn_secondary("+25 MHz", Message::ShiftVfCurve(25), t),
            btn_secondary("Flatten Ceiling", Message::FlattenFromPoint(4), t),
            btn_secondary("Stock", Message::ResetVfCurve, t),
        ]
        .spacing(8)
        .into(),
        CurveTab::Fan => row![
            btn_secondary("Quiet Preset", Message::SelectFanPreset(0), t),
            btn_secondary("Recommended Balanced", Message::SelectFanPreset(1), t),
            btn_secondary("Aggressive", Message::SelectFanPreset(2), t),
        ]
        .spacing(8)
        .into(),
    };

    let points: Vec<(f32, f32)> = match app.curve_tab {
        CurveTab::Vf => app
            .vf_curve
            .points()
            .iter()
            .map(|p| {
                let x = ((p.voltage_uv as f32) - 700_000.0) / 500_000.0;
                let y = ((p.freq_khz as f32) - 1_000_000.0) / 1_200_000.0;
                (x, y)
            })
            .collect(),
        CurveTab::Fan => app
            .fan_curve
            .points()
            .iter()
            .map(|p| {
                let x = ((p.temp_c as f32) - 20.0) / 80.0;
                let y = (p.duty_pct as f32) / 100.0;
                (x, y)
            })
            .collect(),
    };

    let ro = app.is_read_only_gpu();
    let locked = app.config.profiles_locked;
    let canvas = Canvas::new(CurveCanvasProgram {
        tab: app.curve_tab,
        draw_mode: app.curve_draw_mode,
        points,
        locked,
        tokens: t,
    })
    .width(Length::Fill)
    .height(Length::Fixed(340.0));
    let keycap = |k: &'static str, desc: &'static str| -> Element<'a, Message> {
        row![
            container(text(k).size(10.5).font(MONO_FONT).color(t.text_primary))
                .padding(Padding::from([2, 6]))
                .style(move |_| container::Style {
                    background: Some(Background::Color(t.bg_input)),
                    border: Border {
                        color: t.border_input,
                        width: 1.0,
                        radius: iced::border::Radius::from(RADIUS_CONTROL - 3.0),
                    },
                    ..Default::default()
                }),
            text(desc).size(11).color(t.text_secondary),
        ]
        .spacing(5)
        .align_y(Alignment::Center)
        .into()
    };
    let tip_row = match app.curve_tab {
        CurveTab::Vf => row![
            keycap("Drag", "Move"),
            keycap("Shift+Drag", "Shift all"),
            keycap("Ctrl+Drag", "Single"),
            keycap("Scroll", "±5 MHz"),
            keycap("Dbl-click", "Flatten"),
        ]
        .spacing(10),
        CurveTab::Fan => row![
            keycap("Drag", "Move node"),
            keycap("Scroll", "±2% duty"),
            keycap("Hysteresis", "Engine active"),
        ]
        .spacing(10),
    };

    let tips = subtle_card(
        row![
            tip_row,
            container(text("")).width(Length::Fill),
            btn_primary_state(
                if ro { "Read-only" } else { "Apply Curve" },
                (!ro).then_some(Message::ApplyActiveCurve),
                t,
            ),
        ]
        .spacing(12)
        .align_y(Alignment::Center)
        .width(Length::Fill),
        t,
    );

    column![
        header,
        tabs,
        card(
            column![tools, canvas, tips].spacing(14).width(Length::Fill),
            t
        )
        .width(Length::Fill),
    ]
    .spacing(16)
    .width(Length::Fill)
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curve_hit_test_and_y_mapping_work() {
        let bounds = Rectangle::new(Point::ORIGIN, iced::Size::new(600.0, 340.0));
        let pts = [(0.0, 0.0), (0.5, 0.5), (1.0, 1.0)];
        let plot_w = 600.0 - PAD_L - PAD_R;
        let plot_h = 340.0 - PAD_T - PAD_B;
        let mid = Point::new(PAD_L + plot_w * 0.5, PAD_T + plot_h * 0.5);
        assert_eq!(hit_test_node(mid, bounds, &pts, 20.0), Some(1));
        assert_eq!(
            hit_test_node(Point::new(0.0, 0.0), bounds, &pts, 10.0),
            None
        );
        assert!((cursor_y_to_normalized(mid.y, bounds) - 0.5).abs() < 0.01);
        assert_eq!(cursor_y_to_normalized(-100.0, bounds), 1.0);
        assert_eq!(cursor_y_to_normalized(999.0, bounds), 0.0);
        assert_eq!(nearest_x_node(mid.x, bounds, &pts), Some(1));
        assert_eq!(nearest_x_node(bounds.width, bounds, &pts), Some(2));
        assert!(is_inside_plot(mid, bounds));
        assert!(!is_inside_plot(Point::new(10.0, 10.0), bounds));
        assert!(!is_inside_plot(
            Point::new(mid.x, bounds.height - 5.0),
            bounds
        ));
        assert!(!is_inside_plot(
            Point::new(bounds.width - 2.0, mid.y),
            bounds
        ));
    }
}
