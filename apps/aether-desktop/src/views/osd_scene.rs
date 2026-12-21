//! Compositor luminance test stage, frametime sparkline, and preview helpers for OSD & Sensors.

use aether_core::{OsdPaletteId, OsdPosition, TelemetrySnapshot};
use aether_ui_kit::MONO_FONT;
use iced::widget::canvas::{self, Frame, LineDash, Path, Stroke, gradient};
use iced::{Color, Point, Rectangle, Size};

pub(crate) fn category_badge(cat_id: &str) -> &'static str {
    match cat_id {
        "gpu0" => "GPU",
        "vram" => "VRAM",
        "cpu" => "CPU",
        "perf" => "FPS",
        "sys" => "SYS",
        _ => "SENSOR",
    }
}

pub(crate) fn metric_label(id: &str) -> &'static str {
    match id {
        "gpu_temp" => "Temp",
        "gpu_hotspot" => "Hotspot",
        "gpu_usage" => "Usage",
        "gpu_clock" => "Core Clock",
        "gpu_power" => "Power",
        "gpu_volt" => "Voltage",
        "gpu_fan_pct" => "Fan %",
        "gpu_fan_rpm" => "Fan RPM",
        "vram" => "VRAM Usage",
        "vram_clock" => "VRAM Clock",
        "vram_temp" => "VRAM Temp",
        "sys_ram" => "System RAM",
        "cpu_temp" => "Package Temp",
        "cpu_usage" => "Usage",
        "cpu_power" => "Power",
        "cpu_clock" => "Clock",
        "fps" => "Framerate",
        "frametime" => "Frametime",
        "fps_1low" => "1% Low",
        "fps_01low" => "0.1% Low",
        "gpu_busy" => "GPU Busy",
        "net_down" => "Download",
        "clock_time" => "Time",
        _ => "Metric",
    }
}

/// Color roles for each built-in OSD preset (`label, group, value, fps, background`).
pub(crate) fn palette_colors(p: OsdPaletteId) -> (&'static str, Color, Color, Color, Color) {
    match p {
        OsdPaletteId::Aether => (
            "Aether",
            Color::from_rgb8(0x60, 0xA5, 0xFA),
            Color::from_rgb8(0xF8, 0xFA, 0xFC),
            Color::from_rgb8(0x4A, 0xDE, 0x80),
            Color::from_rgba8(0x0A, 0x0D, 0x14, 0.78),
        ),
        OsdPaletteId::ClassicRtss => (
            "Classic RTSS",
            Color::from_rgb8(0xFF, 0x9F, 0x43),
            Color::from_rgb8(0xFD, 0xE0, 0x47),
            Color::from_rgb8(0x38, 0xBD, 0xF8),
            Color::from_rgba8(0x09, 0x09, 0x0B, 0.78),
        ),
        OsdPaletteId::Monochrome => (
            "Monochrome",
            Color::from_rgb8(0x94, 0xA3, 0xB8),
            Color::WHITE,
            Color::WHITE,
            Color::from_rgba8(0x09, 0x09, 0x0B, 0.76),
        ),
        OsdPaletteId::Tactical => (
            "Tactical",
            Color::from_rgb8(0x34, 0xD3, 0x99),
            Color::from_rgb8(0xEC, 0xFD, 0xF5),
            Color::from_rgb8(0x4A, 0xDE, 0x80),
            Color::from_rgba8(0x05, 0x0C, 0x0A, 0.80),
        ),
        OsdPaletteId::AmberPro => (
            "Amber Pro",
            Color::from_rgb8(0xFB, 0xBF, 0x24),
            Color::from_rgb8(0xFE, 0xF3, 0xC7),
            Color::from_rgb8(0xFB, 0x92, 0x3C),
            Color::from_rgba8(0x12, 0x0F, 0x0A, 0.80),
        ),
    }
}

/// Formatted HUD preview strings with explicit sample-data fallback tracking.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PreviewMetrics {
    pub(crate) gpu_line: String,
    pub(crate) vram_line: String,
    pub(crate) cpu_line: String,
    pub(crate) fps_num: String,
    pub(crate) perf_line: String,
    pub(crate) ft_ms_label: String,
    pub(crate) using_sample: bool,
}

/// Build preview HUD values from live telemetry, substituting realistic sample readouts when
/// hardware sensors or frame telemetry are unavailable (e.g. virtual display adapter or idle).
pub(crate) fn preview_metric_values(snapshot: &TelemetrySnapshot) -> PreviewMetrics {
    let gpu = snapshot.gpus.first();
    let temp = gpu.map(|g| g.temperature_c).filter(|&v| v > 0.0);
    let util = gpu.map(|g| g.utilization_pct).filter(|&v| v > 0.0);
    let clk = gpu.map(|g| g.core_clock_mhz).filter(|&v| v > 0);
    let pwr = gpu.map(|g| g.power_watts).filter(|&v| v > 0.0);
    let vram = gpu.map(|g| g.vram_used_mb).filter(|&v| v > 0);
    let cpu_t = snapshot.cpu.package_temp_c.filter(|&v| v > 0.0);
    let cpu_util = (snapshot.cpu.utilization_pct > 0.0).then_some(snapshot.cpu.utilization_pct);
    let ram_used = (snapshot.cpu.ram_used_gb > 0.0).then_some(snapshot.cpu.ram_used_gb);
    let fps = (snapshot.frames.fps > 0.0).then_some(snapshot.frames.fps);
    let ft_ms = (snapshot.frames.frametime_ms > 0.0).then_some(snapshot.frames.frametime_ms);

    let using_sample = temp.is_none()
        || util.is_none()
        || clk.is_none()
        || pwr.is_none()
        || vram.is_none()
        || fps.is_none()
        || ft_ms.is_none();

    let gpu_line = format!(
        "{:.0} °C   {:.0}%   {} MHz   {:.0} W",
        temp.unwrap_or(62.0),
        util.unwrap_or(82.0),
        clk.unwrap_or(2415),
        pwr.unwrap_or(218.0),
    );
    let vram_line = format!("{} MB", vram.unwrap_or(7420));
    let cpu_line = match (cpu_t, cpu_util, ram_used) {
        (Some(ct), Some(cu), _) => format!("{ct:.0} °C   {cu:.0}%"),
        (None, Some(cu), Some(ru)) => format!("{cu:.0}%   {ru:.1} GB RAM"),
        (None, Some(cu), None) => format!("{cu:.0}%"),
        _ => "58 °C   34%".to_string(),
    };
    let fps_val = fps.unwrap_or(144.0);
    let ft_val = ft_ms.unwrap_or(6.9);
    let fps_num = format!("{fps_val:.0}");
    let perf_line = format!("{fps_val:.0} FPS   {ft_val:.1} ms");
    let ft_ms_label = format!("{ft_val:.1} ms");

    PreviewMetrics {
        gpu_line,
        vram_line,
        cpu_line,
        fps_num,
        perf_line,
        ft_ms_label,
        using_sample,
    }
}

/// Clean compositor luminance test stage replacing decorative artwork.
pub(crate) struct SceneBackdrop {
    pub(crate) bright: bool,
    pub(crate) position: OsdPosition,
}

impl<M> canvas::Program<M> for SceneBackdrop {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &iced::Renderer,
        _theme: &iced::Theme,
        bounds: Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry<iced::Renderer>> {
        let mut frame = Frame::new(renderer, bounds.size());
        let w = bounds.width;
        let h = bounds.height;

        let (top_col, bot_col, grid_col, guide_col, reticle_col, caption_col) = if self.bright {
            (
                Color::from_rgb8(0xD7, 0xE0, 0xEC),
                Color::from_rgb8(0xE8, 0xEE, 0xF5),
                Color::from_rgba(0.09, 0.14, 0.22, 0.07),
                Color::from_rgba(0.09, 0.14, 0.22, 0.22),
                Color::from_rgba(0.09, 0.14, 0.22, 0.48),
                Color::from_rgba(0.11, 0.16, 0.24, 0.56),
            )
        } else {
            (
                Color::from_rgb8(0x0B, 0x10, 0x18),
                Color::from_rgb8(0x13, 0x1B, 0x26),
                Color::from_rgba(0.88, 0.93, 1.0, 0.045),
                Color::from_rgba(0.88, 0.93, 1.0, 0.14),
                Color::from_rgba(0.62, 0.72, 0.86, 0.42),
                Color::from_rgba(0.62, 0.72, 0.86, 0.52),
            )
        };

        let bg_grad = gradient::Linear::new(Point::new(0.0, 0.0), Point::new(0.0, h))
            .add_stop(0.0, top_col)
            .add_stop(1.0, bot_col);
        frame.fill_rectangle(Point::ORIGIN, Size::new(w, h), bg_grad);

        // Subtle 24 px calibration grid.
        let grid_stroke = Stroke::default().with_color(grid_col).with_width(1.0);
        let mut x = 24.0;
        while x < w {
            frame.stroke(
                &Path::line(Point::new(x, 0.0), Point::new(x, h)),
                grid_stroke,
            );
            x += 24.0;
        }
        let mut y = 24.0;
        while y < h {
            frame.stroke(
                &Path::line(Point::new(0.0, y), Point::new(w, y)),
                grid_stroke,
            );
            y += 24.0;
        }

        // Dashed 12 px safe-area rectangle.
        let inset = 12.0_f32;
        if w > inset * 2.0 + 4.0 && h > inset * 2.0 + 4.0 {
            let safe_rect = Path::rectangle(
                Point::new(inset, inset),
                Size::new(w - inset * 2.0, h - inset * 2.0),
            );
            frame.stroke(
                &safe_rect,
                Stroke {
                    line_dash: LineDash {
                        segments: &[4.0, 4.0],
                        offset: 0,
                    },
                    ..Stroke::default().with_color(guide_col).with_width(1.0)
                },
            );

            // Crisp 10 px L-shaped corner reticles at all 4 safe-area corners.
            let arm = 10.0_f32;
            let ret = Stroke::default().with_color(reticle_col).with_width(1.2);
            let l = inset;
            let r = w - inset;
            let t = inset;
            let b = h - inset;

            let corners = Path::new(|p| {
                // Top-left
                p.move_to(Point::new(l, t + arm));
                p.line_to(Point::new(l, t));
                p.line_to(Point::new(l + arm, t));
                // Top-right
                p.move_to(Point::new(r - arm, t));
                p.line_to(Point::new(r, t));
                p.line_to(Point::new(r, t + arm));
                // Bottom-left
                p.move_to(Point::new(l, b - arm));
                p.line_to(Point::new(l, b));
                p.line_to(Point::new(l + arm, b));
                // Bottom-right
                p.move_to(Point::new(r - arm, b));
                p.line_to(Point::new(r, b));
                p.line_to(Point::new(r, b - arm));
            });
            frame.stroke(&corners, ret);

            // Safe-area caption placed in the corner opposite the active OSD anchor.
            let (cap_pos, ax, ay) = match self.position {
                OsdPosition::BottomRight => (
                    Point::new(l + 8.0, t + 6.0),
                    iced::widget::text::Alignment::Left,
                    iced::alignment::Vertical::Top,
                ),
                OsdPosition::BottomLeft => (
                    Point::new(r - 8.0, t + 6.0),
                    iced::widget::text::Alignment::Right,
                    iced::alignment::Vertical::Top,
                ),
                OsdPosition::TopRight => (
                    Point::new(l + 8.0, b - 6.0),
                    iced::widget::text::Alignment::Left,
                    iced::alignment::Vertical::Bottom,
                ),
                _ => (
                    Point::new(r - 8.0, b - 6.0),
                    iced::widget::text::Alignment::Right,
                    iced::alignment::Vertical::Bottom,
                ),
            };
            frame.fill_text(canvas::Text {
                content: "SAFE AREA · 12 PX".into(),
                position: cap_pos,
                color: caption_col,
                size: 9.5.into(),
                font: MONO_FONT,
                align_x: ax,
                align_y: ay,
                ..Default::default()
            });
        }

        vec![frame.into_geometry()]
    }
}

/// Compact 148×28 frametime polyline rendered inside the `Bench + Graph` OSD preview.
pub(crate) struct FrametimePreviewCanvas {
    pub(crate) line_color: Color,
}

impl<M> canvas::Program<M> for FrametimePreviewCanvas {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &iced::Renderer,
        _theme: &iced::Theme,
        bounds: Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry<iced::Renderer>> {
        let mut frame = Frame::new(renderer, bounds.size());
        let w = bounds.width;
        let h = bounds.height;
        const SAMPLES: [f32; 22] = [
            0.52, 0.48, 0.50, 0.56, 0.45, 0.46, 0.53, 0.62, 0.47, 0.44, 0.49, 0.46, 0.51, 0.58,
            0.46, 0.43, 0.48, 0.45, 0.50, 0.47, 0.44, 0.46,
        ];

        let baseline = Path::line(Point::new(0.0, h - 1.0), Point::new(w, h - 1.0));
        frame.stroke(
            &baseline,
            Stroke::default()
                .with_color(Color {
                    a: 0.20,
                    ..self.line_color
                })
                .with_width(1.0),
        );

        let step = w / ((SAMPLES.len() - 1) as f32);
        let pts: Vec<Point> = SAMPLES
            .iter()
            .enumerate()
            .map(|(i, &s)| Point::new(i as f32 * step, (1.0 - s) * (h - 4.0) + 2.0))
            .collect();

        let area = Path::new(|b| {
            b.move_to(Point::new(0.0, h - 1.0));
            for &p in &pts {
                b.line_to(p);
            }
            b.line_to(Point::new(w, h - 1.0));
            b.close();
        });
        frame.fill(
            &area,
            Color {
                a: 0.16,
                ..self.line_color
            },
        );

        let line = Path::new(|b| {
            b.move_to(pts[0]);
            for &p in &pts[1..] {
                b.line_to(p);
            }
        });
        frame.stroke(
            &line,
            Stroke::default()
                .with_color(self.line_color)
                .with_width(1.6)
                .with_line_join(canvas::LineJoin::Round),
        );

        vec![frame.into_geometry()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aether_core::GpuTelemetry;

    #[test]
    fn preview_metric_values_falls_back_to_sample_when_missing() {
        let snap = TelemetrySnapshot::default();
        let pm = preview_metric_values(&snap);
        assert!(pm.using_sample);
        assert_eq!(pm.fps_num, "144");
        assert_eq!(pm.ft_ms_label, "6.9 ms");
        assert!(pm.gpu_line.contains("62 °C"));
        assert!(pm.vram_line.contains("7420 MB"));
        assert!(pm.perf_line.contains("144 FPS"));
    }

    #[test]
    fn preview_metric_values_uses_live_telemetry_when_present() {
        let mut snap = TelemetrySnapshot::default();
        snap.gpus.push(GpuTelemetry {
            temperature_c: 58.0,
            utilization_pct: 94.0,
            core_clock_mhz: 2745,
            power_watts: 265.0,
            vram_used_mb: 9812,
            ..Default::default()
        });
        snap.cpu.package_temp_c = Some(61.0);
        snap.cpu.utilization_pct = 27.0;
        snap.frames.fps = 165.0;
        snap.frames.frametime_ms = 6.1;

        let pm = preview_metric_values(&snap);
        assert!(!pm.using_sample);
        assert_eq!(pm.fps_num, "165");
        assert_eq!(pm.ft_ms_label, "6.1 ms");
        assert_eq!(pm.vram_line, "9812 MB");
        assert!(pm.gpu_line.contains("58 °C"));
        assert!(pm.gpu_line.contains("2745 MHz"));
        assert!(pm.cpu_line.contains("61 °C"));
    }
}
