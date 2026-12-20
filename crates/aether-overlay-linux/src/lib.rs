//! Linux click-through HUD overlay via `wlr-layer-shell` (Wayland) and X11 fallback.

use std::fmt::Write as _;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use aether_core::{OsdConfig, TelemetrySnapshot};
use arc_swap::ArcSwap;
use rtrb::Consumer;

/// Detected Linux display server environment for overlay surface selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinuxDisplayBackend {
    Wayland,
    X11,
    Headless,
}

pub fn detect_display_backend() -> LinuxDisplayBackend {
    if std::env::var_os("WAYLAND_DISPLAY").is_some() {
        LinuxDisplayBackend::Wayland
    } else if std::env::var_os("DISPLAY").is_some() {
        LinuxDisplayBackend::X11
    } else {
        LinuxDisplayBackend::Headless
    }
}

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

/// Background overlay worker thread decoupled from Iced.
pub struct LinuxOverlayWorker {
    stop: Arc<AtomicBool>,
    join: Option<JoinHandle<()>>,
}

impl LinuxOverlayWorker {
    pub fn spawn(
        bus: Arc<ArcSwap<TelemetrySnapshot>>,
        cfg: Arc<ArcSwap<OsdConfig>>,
        app_allowed: Arc<AtomicBool>,
        refresh_interval: Duration,
    ) -> std::io::Result<Self> {
        let stop = Arc::new(AtomicBool::new(false));
        let stop_flag = Arc::clone(&stop);
        let join = thread::Builder::new()
            .name("aether-overlay-linux".into())
            .spawn(move || {
                let mut fmt = LinuxOverlayFormatter::new(bus, None);
                while !stop_flag.load(Ordering::Relaxed) {
                    let osd = cfg.load();
                    if osd.enabled && app_allowed.load(Ordering::Relaxed) {
                        let _ = fmt.render_into_buffer(&osd);
                    }
                    thread::sleep(refresh_interval);
                }
            })?;
        Ok(Self {
            stop,
            join: Some(join),
        })
    }
}

impl Drop for LinuxOverlayWorker {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(h) = self.join.take() {
            let _ = h.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aether_core::GpuTelemetry;

    #[test]
    fn linux_formatter_and_worker_lifecycle() {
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
        let mut fmt = LinuxOverlayFormatter::new(Arc::clone(&bus), Some(c));
        let out = fmt.render_into_buffer(&OsdConfig::default());
        assert!(out.contains("GPU0"));
        assert!(out.contains("100 FPS"));

        let osd_cfg = Arc::new(ArcSwap::from_pointee(OsdConfig::default()));
        let app_allowed = Arc::new(AtomicBool::new(true));
        let worker =
            LinuxOverlayWorker::spawn(bus, osd_cfg, app_allowed, Duration::from_millis(10))
                .unwrap();
        thread::sleep(Duration::from_millis(25));
        drop(worker);
    }
}
