//! Curves view: interactive iced `canvas::Program` for V/F and Fan curves.

use aether_ui_kit::{
    MONO_FONT, PaletteTokens, btn_primary, btn_secondary, card, pill_tab, seg_btn, segmented_bar,
    subtle_card,
};
use iced::widget::canvas::{self, Canvas, Geometry, Path, Stroke};
use iced::widget::{column, container, row, text};
use iced::{Alignment, Color, Element, Length, Point, Rectangle, Renderer, Size};

use crate::state::{AetherApp, CurveDrawMode, CurveTab, Message};

struct CurveCanvasProgram<'a> {
    tab: CurveTab,
    points: Vec<(f32, f32)>, // normalized 0..=1 (x, y)
    tokens: PaletteTokens,
    _marker: std::marker::PhantomData<&'a ()>,
}

impl canvas::Program<Message> for CurveCanvasProgram<'_> {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &iced::Theme,
        bounds: Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let pad_l = 44.0_f32;
        let pad_r = 22.0_f32;
        let pad_t = 22.0_f32;
        let pad_b = 34.0_f32;
        let plot_w = (bounds.width - pad_l - pad_r).max(10.0);
        let plot_h = (bounds.height - pad_t - pad_b).max(10.0);

        frame.fill_rectangle(Point::ORIGIN, bounds.size(), self.tokens.bg_input);

        // Grid lines
        for i in 0..=5 {
            let frac = (i as f32) / 5.0;
            let y = pad_t + plot_h * frac;
            let x = pad_l + plot_w * frac;
            frame.stroke(
                &Path::line(Point::new(pad_l, y), Point::new(pad_l + plot_w, y)),
                Stroke::default()
                    .with_color(self.tokens.border_subtle)
                    .with_width(1.0),
            );
            frame.stroke(
                &Path::line(Point::new(x, pad_t), Point::new(x, pad_t + plot_h)),
                Stroke::default()
                    .with_color(self.tokens.border_subtle)
                    .with_width(1.0),
            );
        }

        let line_color = match self.tab {
            CurveTab::Vf => self.tokens.accent,
            CurveTab::Fan => self.tokens.success_dot,
        };

        if self.points.len() >= 2 {
            let mapped: Vec<Point> = self
                .points
                .iter()
                .map(|&(nx, ny)| {
                    Point::new(
                        pad_l + nx.clamp(0.0, 1.0) * plot_w,
                        pad_t + (1.0 - ny.clamp(0.0, 1.0)) * plot_h,
                    )
                })
                .collect();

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

            for &pt in &mapped {
                frame.fill(&Path::circle(pt, 5.5), self.tokens.bg_card);
                frame.stroke(
                    &Path::circle(pt, 5.5),
                    Stroke::default().with_color(line_color).with_width(2.0),
                );
            }
        }

        // Subtle origin marker
        let label = match self.tab {
            CurveTab::Vf => "Voltage (700–1200 mV)  ·  Frequency (1000–2200 MHz)",
            CurveTab::Fan => "Temperature (20–100 C)  ·  Fan Duty (0–100%)",
        };
        frame.fill_text(canvas::Text {
            content: label.into(),
            position: Point::new(pad_l, bounds.height - 20.0),
            color: self.tokens.text_muted,
            size: 11.0.into(),
            ..Default::default()
        });

        let _ = (Color::WHITE, Size::ZERO);
        vec![frame.into_geometry()]
    }
}

pub(crate) fn view<'a>(app: &'a AetherApp, t: PaletteTokens) -> Element<'a, Message> {
    let header = row![
        column![
            text("Curves").size(24).color(t.text_primary),
            text("Draw curves with Undervolt Assist, Freehand Brush, or Node Drag.")
                .size(13)
                .color(t.text_secondary),
        ]
        .spacing(4)
        .width(Length::Fill),
        segmented_bar(
            vec![
                seg_btn(
                    "Undervolt Assist",
                    app.curve_draw_mode == CurveDrawMode::Assist,
                    Message::SetCurveDrawMode(CurveDrawMode::Assist),
                    t
                ),
                seg_btn(
                    "Freehand Draw",
                    app.curve_draw_mode == CurveDrawMode::Freehand,
                    Message::SetCurveDrawMode(CurveDrawMode::Freehand),
                    t
                ),
                seg_btn(
                    "Node Drag",
                    app.curve_draw_mode == CurveDrawMode::Nodes,
                    Message::SetCurveDrawMode(CurveDrawMode::Nodes),
                    t
                ),
            ],
            t,
        ),
    ]
    .align_y(Alignment::Center)
    .width(Length::Fill);

    let tabs = row![
        pill_tab(
            "Voltage / Frequency",
            app.curve_tab == CurveTab::Vf,
            Message::SetCurveTab(CurveTab::Vf),
            t
        ),
        pill_tab(
            "Fan Speed Curve",
            app.curve_tab == CurveTab::Fan,
            Message::SetCurveTab(CurveTab::Fan),
            t
        ),
    ]
    .spacing(8);

    let tools: Element<'a, Message> = match app.curve_tab {
        CurveTab::Vf => row![
            btn_primary(
                "Recommended Undervolt (875mV @ 1815MHz)",
                Message::ApplyRecommendedUndervolt,
                t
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
            btn_primary("Recommended Balanced", Message::SelectFanPreset(1), t),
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

    let canvas = Canvas::new(CurveCanvasProgram {
        tab: app.curve_tab,
        points,
        tokens: t,
        _marker: std::marker::PhantomData,
    })
    .width(Length::Fill)
    .height(Length::Fixed(340.0));

    let tips = subtle_card(
        row![
            text("Drag  Move point")
                .size(11)
                .font(MONO_FONT)
                .color(t.text_secondary),
            text("Shift+Drag  Shift curve")
                .size(11)
                .font(MONO_FONT)
                .color(t.text_secondary),
            text("Ctrl+Drag  Lock voltage")
                .size(11)
                .font(MONO_FONT)
                .color(t.text_secondary),
            text("Scroll  +/-5 MHz")
                .size(11)
                .font(MONO_FONT)
                .color(t.text_secondary),
            text("Double-click  Flatten")
                .size(11)
                .font(MONO_FONT)
                .color(t.text_secondary),
            container(text("")).width(Length::Fill),
            btn_primary("Apply Curve", Message::ApplyActiveCurve, t),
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
