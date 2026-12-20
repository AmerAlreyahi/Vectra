//! Windows click-through DirectComposition + Direct2D HUD overlay.

use std::fmt::Write as _;
use std::sync::Arc;

use aether_core::{OsdConfig, TelemetrySnapshot};
use arc_swap::ArcSwap;
use rtrb::Consumer;

/// Zero-allocation HUD text formatter driven by `ArcSwap<TelemetrySnapshot>`.
pub struct WinOverlayFormatter {
    bus: Arc<ArcSwap<TelemetrySnapshot>>,
    frametime_rx: Option<Consumer<f32>>,
    buf: String,
}

impl WinOverlayFormatter {
    pub fn new(bus: Arc<ArcSwap<TelemetrySnapshot>>, frametime_rx: Option<Consumer<f32>>) -> Self {
        Self {
            bus,
            frametime_rx,
            buf: String::with_capacity(512),
        }
    }

    /// Format the current HUD frame into the reused internal buffer (zero heap allocations).
    pub fn render_into_buffer(&mut self, cfg: &OsdConfig) -> &str {
        self.buf.clear();
        if !cfg.enabled {
            return &self.buf;
        }
        let mut latest_ft = None;
        if let Some(rx) = &mut self.frametime_rx {
            while let Ok(ms) = rx.pop() {
                latest_ft = Some(ms);
            }
        }
        let snap = self.bus.load();
        if let Some(gpu) = snap.gpus.first() {
            let _ = writeln!(
                &mut self.buf,
                "GPU0  {:.0} C  {:.0}%  {} MHz  {:.0} W",
                gpu.temperature_c, gpu.utilization_pct, gpu.core_clock_mhz, gpu.power_watts
            );
            let _ = writeln!(&mut self.buf, "MEM   {} MB", gpu.vram_used_mb);
        }
        if let Some(cpu_temp) = snap.cpu.package_temp_c {
            let _ = writeln!(&mut self.buf, "CPU   {cpu_temp:.0} C");
        }
        let fps = latest_ft
            .filter(|&ms| ms > 0.0)
            .map(|ms| 1000.0 / ms)
            .unwrap_or(snap.frames.fps);
        if fps > 0.0 {
            let _ = write!(&mut self.buf, "D3D12 {fps:.0} FPS");
        }
        &self.buf
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aether_core::GpuTelemetry;

    #[test]
    fn formatter_reuses_buffer_and_respects_enabled_flag() {
        let snap = TelemetrySnapshot {
            gpus: vec![GpuTelemetry {
                temperature_c: 61.0,
                utilization_pct: 84.0,
                core_clock_mhz: 1749,
                power_watts: 232.0,
                vram_used_mb: 8420,
                ..GpuTelemetry::default()
            }],
            ..TelemetrySnapshot::default()
        };
        let bus = Arc::new(ArcSwap::from_pointee(snap));
        let mut fmt = WinOverlayFormatter::new(bus, None);
        let mut cfg = OsdConfig::default();
        let text = fmt.render_into_buffer(&cfg);
        assert!(text.contains("GPU0"));
        assert!(text.contains("1749 MHz"));
        cfg.enabled = false;
        assert!(fmt.render_into_buffer(&cfg).is_empty());
    }
}
