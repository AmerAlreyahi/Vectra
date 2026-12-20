//! Linux click-through HUD overlay via `wlr-layer-shell` (Wayland) and X11 fallback.

use std::fmt::Write as _;
use std::sync::Arc;

use aether_core::{OsdConfig, TelemetrySnapshot};
use arc_swap::ArcSwap;
use rtrb::Consumer;

/// Zero-allocation HUD text formatter for Wayland `wlr-layer-shell` / X11 overlay threads.
pub struct LinuxOverlayFormatter {
    bus: Arc<ArcSwap<TelemetrySnapshot>>,
    frametime_rx: Option<Consumer<u32>>,
    buf: String,
}

impl LinuxOverlayFormatter {
    pub fn new(bus: Arc<ArcSwap<TelemetrySnapshot>>, frametime_rx: Option<Consumer<u32>>) -> Self {
        Self {
            bus,
            frametime_rx,
            buf: String::with_capacity(512),
        }
    }

    pub fn render_into_buffer(&mut self, cfg: &OsdConfig) -> &str {
        self.buf.clear();
        if !cfg.enabled {
            return &self.buf;
        }
        let mut latest_us = None;
        if let Some(rx) = &mut self.frametime_rx {
            while let Ok(us) = rx.pop() {
                latest_us = Some(us);
            }
        }
        let snap = self.bus.load();
        if let Some(gpu) = snap.gpus.first() {
            let _ = writeln!(
                &mut self.buf,
                "GPU0  {:.0} C  {:.0}%  {} MHz  {:.0} W",
                gpu.temperature_c, gpu.utilization_pct, gpu.core_clock_mhz, gpu.power_watts
            );
        }
        let fps = latest_us
            .filter(|&us| us > 0)
            .map(|us| 1_000_000.0 / (us as f32))
            .unwrap_or(snap.frames.fps);
        if fps > 0.0 {
            let _ = write!(&mut self.buf, "VK    {fps:.0} FPS");
        }
        &self.buf
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aether_core::GpuTelemetry;

    #[test]
    fn linux_formatter_renders_gpu_and_vk_fps() {
        let snap = TelemetrySnapshot {
            gpus: vec![GpuTelemetry {
                temperature_c: 55.0,
                utilization_pct: 70.0,
                core_clock_mhz: 1900,
                power_watts: 180.0,
                ..GpuTelemetry::default()
            }],
            ..TelemetrySnapshot::default()
        };
        let (mut p, c) = rtrb::RingBuffer::new(16);
        p.push(10_000).unwrap();
        let bus = Arc::new(ArcSwap::from_pointee(snap));
        let mut fmt = LinuxOverlayFormatter::new(bus, Some(c));
        let out = fmt.render_into_buffer(&OsdConfig::default());
        assert!(out.contains("GPU0"));
        assert!(out.contains("100 FPS"));
    }
}
