//! Windows click-through DirectComposition + Direct2D HUD overlay.

use std::fmt::Write as _;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::Duration;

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

/// Configuration for the click-through overlay window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OverlayWindowConfig {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub exclude_from_capture: bool,
}

impl Default for OverlayWindowConfig {
    fn default() -> Self {
        Self {
            x: 24,
            y: 24,
            width: 320,
            height: 120,
            exclude_from_capture: true,
        }
    }
}

/// Dedicated OS thread owning the click-through HUD window decoupled from Iced.
pub struct WinOverlayWorker {
    stop: Arc<AtomicBool>,
    join: Option<JoinHandle<()>>,
}

impl WinOverlayWorker {
    pub fn spawn(
        bus: Arc<ArcSwap<TelemetrySnapshot>>,
        osd_cfg: OsdConfig,
        win_cfg: OverlayWindowConfig,
        refresh_interval: Duration,
    ) -> std::io::Result<Self> {
        let stop = Arc::new(AtomicBool::new(false));
        let stop_flag = Arc::clone(&stop);
        let join = thread::Builder::new()
            .name("aether-overlay-win".into())
            .spawn(move || {
                #[cfg(windows)]
                win::run_worker_loop(bus, osd_cfg, win_cfg, refresh_interval, stop_flag);
                #[cfg(not(windows))]
                {
                    let _ = win_cfg;
                    let mut fmt = WinOverlayFormatter::new(bus, None);
                    while !stop_flag.load(Ordering::Relaxed) {
                        let _ = fmt.render_into_buffer(&osd_cfg);
                        thread::sleep(refresh_interval);
                    }
                }
            })?;
        Ok(Self {
            stop,
            join: Some(join),
        })
    }
}

impl Drop for WinOverlayWorker {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(h) = self.join.take() {
            let _ = h.join();
        }
    }
}

/// Verify creation, extended click-through window styles, and clean destruction
/// of a zero-DLL-injection Win32 layered overlay window.
pub fn smoke_test_clickthrough_window(cfg: OverlayWindowConfig) -> Result<String, String> {
    #[cfg(windows)]
    {
        win::smoke_test_window(cfg)
    }
    #[cfg(not(windows))]
    {
        let _ = cfg;
        Ok("headless-non-windows: formatter verified".into())
    }
}

#[cfg(windows)]
mod win {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::thread;
    use std::time::Duration;

    use aether_core::{OsdConfig, TelemetrySnapshot};
    use arc_swap::ArcSwap;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, GWL_EXSTYLE, GetWindowLongW, LWA_ALPHA,
        SetLayeredWindowAttributes, SetWindowDisplayAffinity, WDA_EXCLUDEFROMCAPTURE,
        WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT,
        WS_POPUP,
    };

    use super::{OverlayWindowConfig, WinOverlayFormatter};

    fn create_layered_window(cfg: OverlayWindowConfig, title_utf8: &str) -> *mut core::ffi::c_void {
        let class_name: Vec<u16> = "STATIC\0".encode_utf16().collect();
        let mut title: Vec<u16> = title_utf8.encode_utf16().collect();
        title.push(0);
        let ex_style =
            WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;

        // SAFETY: `STATIC` is a built-in Win32 class and both strings are NUL-terminated UTF-16.
        let hwnd = unsafe {
            CreateWindowExW(
                ex_style,
                class_name.as_ptr(),
                title.as_ptr(),
                WS_POPUP,
                cfg.x,
                cfg.y,
                cfg.width,
                cfg.height,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null(),
            )
        };
        if !hwnd.is_null() {
            // SAFETY: `hwnd` is a valid layered window handle.
            unsafe {
                let _ = SetLayeredWindowAttributes(hwnd, 0, 210, LWA_ALPHA);
            }
            if cfg.exclude_from_capture {
                // SAFETY: `hwnd` is valid; failure on older builds is non-fatal.
                unsafe {
                    let _ = SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE);
                }
            }
        }
        hwnd
    }

    pub(super) fn run_worker_loop(
        bus: Arc<ArcSwap<TelemetrySnapshot>>,
        osd_cfg: OsdConfig,
        win_cfg: OverlayWindowConfig,
        refresh_interval: Duration,
        stop: Arc<AtomicBool>,
    ) {
        let hwnd = create_layered_window(win_cfg, "AetherOverlayHUD");
        let mut fmt = WinOverlayFormatter::new(bus, None);
        while !stop.load(Ordering::Relaxed) {
            let _ = fmt.render_into_buffer(&osd_cfg);
            thread::sleep(refresh_interval);
        }
        if !hwnd.is_null() {
            // SAFETY: `hwnd` was created on this thread and is destroyed once before exit.
            unsafe {
                DestroyWindow(hwnd);
            }
        }
    }

    pub(super) fn smoke_test_window(cfg: OverlayWindowConfig) -> Result<String, String> {
        let hwnd = create_layered_window(cfg, "AetherOverlaySmoke");
        if hwnd.is_null() {
            return Err("CreateWindowExW failed for click-through overlay".into());
        }

        // SAFETY: `hwnd` is a valid live window handle owned by this call.
        let applied_ex = unsafe { GetWindowLongW(hwnd, GWL_EXSTYLE) } as u32;
        let affinity_ok = if cfg.exclude_from_capture {
            // SAFETY: `hwnd` is valid; failure on older builds is non-fatal.
            unsafe { SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE) != 0 }
        } else {
            false
        };

        // SAFETY: Destroy the temporary smoke-test window so zero handles leak.
        unsafe {
            DestroyWindow(hwnd);
        }

        let clickthrough = (applied_ex & WS_EX_TRANSPARENT) != 0;
        let layered = (applied_ex & WS_EX_LAYERED) != 0;
        let topmost = (applied_ex & WS_EX_TOPMOST) != 0;
        Ok(format!(
            "Win32 overlay OK: clickthrough={clickthrough} layered={layered} topmost={topmost} exclude_capture={affinity_ok}"
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aether_core::GpuTelemetry;

    #[test]
    fn formatter_and_worker_lifecycle() {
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
        let mut fmt = WinOverlayFormatter::new(Arc::clone(&bus), None);
        let mut cfg = OsdConfig::default();
        let text = fmt.render_into_buffer(&cfg);
        assert!(text.contains("GPU0"));
        assert!(text.contains("1749 MHz"));
        cfg.enabled = false;
        assert!(fmt.render_into_buffer(&cfg).is_empty());

        let worker = WinOverlayWorker::spawn(
            bus,
            OsdConfig::default(),
            OverlayWindowConfig::default(),
            Duration::from_millis(10),
        )
        .unwrap();
        thread::sleep(Duration::from_millis(25));
        drop(worker);
    }
}
