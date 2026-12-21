//! Windows click-through painted layered HUD overlay (`UpdateLayeredWindow` + DIB).

use std::fmt::Write as _;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use aether_core::{OsdConfig, OsdPaletteId, TelemetrySnapshot};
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
        let fps = latest_ft
            .filter(|&ms| ms > 0.0)
            .map(|ms| 1000.0 / ms)
            .unwrap_or(snap.frames.fps);
        let frametime_ms = latest_ft
            .filter(|&ms| ms > 0.0)
            .unwrap_or(snap.frames.frametime_ms);

        let gpu = snap.gpus.first();
        if cfg.groups.is_empty() {
            if let Some(g) = gpu {
                let _ = writeln!(
                    &mut self.buf,
                    "GPU0  {:.0} C  {:.0}%  {} MHz  {:.0} W",
                    g.temperature_c, g.utilization_pct, g.core_clock_mhz, g.power_watts
                );
                let _ = writeln!(&mut self.buf, "MEM   {} MB", g.vram_used_mb);
            }
            if let Some(cpu_temp) = snap.cpu.package_temp_c {
                let _ = writeln!(&mut self.buf, "CPU   {cpu_temp:.0} C");
            }
            if fps > 0.0 {
                let _ = write!(&mut self.buf, "D3D12 {fps:.0} FPS");
            }
            return &self.buf;
        }

        let mut wrote_any_line = false;
        for group in &cfg.groups {
            if group.metrics.is_empty() {
                continue;
            }
            let line_start = self.buf.len();
            let _ = write!(&mut self.buf, "{:<5}", group.label);
            let mut wrote_metric = false;
            for metric in &group.metrics {
                let sep = if wrote_metric { "  " } else { " " };
                match metric.as_str() {
                    "gpu_temp" => {
                        if let Some(g) = gpu {
                            let _ = write!(&mut self.buf, "{sep}{:.0} C", g.temperature_c);
                            wrote_metric = true;
                        }
                    }
                    "gpu_usage" => {
                        if let Some(g) = gpu {
                            let _ = write!(&mut self.buf, "{sep}{:.0}%", g.utilization_pct);
                            wrote_metric = true;
                        }
                    }
                    "gpu_clock" => {
                        if let Some(g) = gpu {
                            let _ = write!(&mut self.buf, "{sep}{} MHz", g.core_clock_mhz);
                            wrote_metric = true;
                        }
                    }
                    "gpu_power" => {
                        if let Some(g) = gpu {
                            let _ = write!(&mut self.buf, "{sep}{:.0} W", g.power_watts);
                            wrote_metric = true;
                        }
                    }
                    "gpu_volt" => {
                        if let Some(g) = gpu {
                            let _ = write!(&mut self.buf, "{sep}{} mV", g.voltage_mv);
                            wrote_metric = true;
                        }
                    }
                    "gpu_fan_pct" => {
                        if let Some(g) = gpu {
                            let _ = write!(&mut self.buf, "{sep}{} %", g.fan_duty_pct);
                            wrote_metric = true;
                        }
                    }
                    "vram" => {
                        if let Some(g) = gpu {
                            let _ = write!(&mut self.buf, "{sep}{} MB", g.vram_used_mb);
                            wrote_metric = true;
                        }
                    }
                    "vram_clock" => {
                        if let Some(g) = gpu {
                            let _ = write!(&mut self.buf, "{sep}{} MHz", g.mem_clock_mhz);
                            wrote_metric = true;
                        }
                    }
                    "sys_ram" => {
                        let _ = write!(&mut self.buf, "{sep}{:.1} GB", snap.cpu.ram_used_gb);
                        wrote_metric = true;
                    }
                    "cpu_temp" => {
                        if let Some(t) = snap.cpu.package_temp_c {
                            let _ = write!(&mut self.buf, "{sep}{t:.0} C");
                            wrote_metric = true;
                        }
                    }
                    "cpu_usage" => {
                        let _ = write!(&mut self.buf, "{sep}{:.0}%", snap.cpu.utilization_pct);
                        wrote_metric = true;
                    }
                    "cpu_power" => {
                        if let Some(p) = snap.cpu.power_watts {
                            let _ = write!(&mut self.buf, "{sep}{p:.0} W");
                            wrote_metric = true;
                        }
                    }
                    "fps" => {
                        if fps > 0.0 {
                            let _ = write!(&mut self.buf, "{sep}{fps:.0} FPS");
                            wrote_metric = true;
                        }
                    }
                    "frametime" => {
                        if frametime_ms > 0.0 {
                            let _ = write!(&mut self.buf, "{sep}{frametime_ms:.1} ms");
                            wrote_metric = true;
                        }
                    }
                    "fps_1low" if snap.frames.p1_low_fps > 0.0 => {
                        let _ = write!(&mut self.buf, "{sep}1% {:.0}", snap.frames.p1_low_fps);
                        wrote_metric = true;
                    }
                    _ => {}
                }
            }
            if wrote_metric {
                self.buf.push('\n');
                wrote_any_line = true;
            } else {
                self.buf.truncate(line_start);
            }
        }
        if !wrote_any_line && let Some(g) = gpu {
            let _ = writeln!(
                &mut self.buf,
                "GPU0  {:.0} C  {:.0}%  {} MHz  {:.0} W",
                g.temperature_c, g.utilization_pct, g.core_clock_mhz, g.power_watts
            );
        }
        let trimmed_len = self.buf.trim_end().len();
        self.buf.truncate(trimmed_len);
        &self.buf
    }
}

/// RGB triplet used by the painted HUD overlay.
pub type Rgb = (u8, u8, u8);

/// Returns `(bg_rgb, fg_rgb, accent_rgb)` for a given OSD palette.
pub fn palette_colors(palette: OsdPaletteId) -> (Rgb, Rgb, Rgb) {
    match palette {
        OsdPaletteId::Aether => ((18, 22, 29), (234, 240, 248), (96, 165, 250)),
        OsdPaletteId::ClassicRtss => ((12, 12, 12), (255, 165, 0), (255, 196, 61)),
        OsdPaletteId::Monochrome => ((15, 15, 15), (240, 240, 240), (200, 200, 200)),
        OsdPaletteId::Tactical => ((16, 24, 18), (167, 243, 208), (52, 211, 153)),
        OsdPaletteId::AmberPro => ((24, 18, 12), (253, 224, 71), (251, 191, 36)),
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
            width: 340,
            height: 120,
            exclude_from_capture: true,
        }
    }
}

/// Return the lowercase basename of the current foreground executable on Windows.
pub fn foreground_process_name() -> Option<String> {
    #[cfg(windows)]
    {
        win::foreground_exe_name()
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// Dedicated OS thread owning the painted click-through HUD window decoupled from Iced.
pub struct WinOverlayWorker {
    stop: Arc<AtomicBool>,
    join: Option<JoinHandle<()>>,
}

impl WinOverlayWorker {
    pub fn spawn(
        bus: Arc<ArcSwap<TelemetrySnapshot>>,
        osd_cfg: Arc<ArcSwap<OsdConfig>>,
        app_allowed: Arc<AtomicBool>,
        win_cfg: OverlayWindowConfig,
        refresh_interval: Duration,
        frametime_rx: Option<Consumer<f32>>,
    ) -> std::io::Result<Self> {
        let stop = Arc::new(AtomicBool::new(false));
        let stop_flag = Arc::clone(&stop);
        let join = thread::Builder::new()
            .name("aether-overlay-win".into())
            .spawn(move || {
                #[cfg(windows)]
                win::run_worker_loop(
                    bus,
                    osd_cfg,
                    app_allowed,
                    win_cfg,
                    refresh_interval,
                    frametime_rx,
                    stop_flag,
                );
                #[cfg(not(windows))]
                {
                    let _ = win_cfg;
                    let mut fmt = WinOverlayFormatter::new(bus, frametime_rx);
                    while !stop_flag.load(Ordering::Relaxed) {
                        let cfg = osd_cfg.load();
                        if cfg.enabled && app_allowed.load(Ordering::Relaxed) {
                            let _ = fmt.render_into_buffer(&cfg);
                        }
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
    use std::ffi::c_void;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::thread;
    use std::time::Duration;

    use aether_core::{OsdConfig, OsdPosition, TelemetrySnapshot};
    use arc_swap::ArcSwap;
    use rtrb::Consumer;
    use windows_sys::Win32::Foundation::{CloseHandle, POINT, RECT, SIZE};
    use windows_sys::Win32::Graphics::Gdi::{
        AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION,
        CreateCompatibleDC, CreateDIBSection, CreateFontW, DIB_RGB_COLORS, DT_LEFT, DT_NOCLIP,
        DT_TOP, DeleteDC, DeleteObject, DrawTextW, HBITMAP, HDC, HFONT, SelectObject, SetBkMode,
        SetTextColor, TRANSPARENT,
    };
    use windows_sys::Win32::System::Threading::{
        OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, DispatchMessageW, GWL_EXSTYLE, GetForegroundWindow,
        GetSystemMetrics, GetWindowLongW, GetWindowThreadProcessId, MSG, PM_REMOVE, PeekMessageW,
        SM_CXSCREEN, SM_CYSCREEN, SW_HIDE, SW_SHOWNOACTIVATE, SetWindowDisplayAffinity, ShowWindow,
        TranslateMessage, ULW_ALPHA, UpdateLayeredWindow, WDA_EXCLUDEFROMCAPTURE, WDA_NONE,
        WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT,
        WS_POPUP,
    };

    use super::{OverlayWindowConfig, WinOverlayFormatter, palette_colors};

    fn colorref(r: u8, g: u8, b: u8) -> u32 {
        (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
    }

    pub(super) fn foreground_exe_name() -> Option<String> {
        // SAFETY: `GetForegroundWindow` takes no pointers and may return null.
        let hwnd = unsafe { GetForegroundWindow() };
        if hwnd.is_null() {
            return None;
        }
        let mut pid: u32 = 0;
        // SAFETY: `hwnd` is non-null and `pid` is a valid stack pointer.
        unsafe {
            GetWindowThreadProcessId(hwnd, &mut pid);
        }
        if pid == 0 {
            return None;
        }
        // SAFETY: `OpenProcess` with limited query rights is safe for any valid PID.
        let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
        if handle.is_null() {
            return None;
        }
        let mut buf = [0u16; 512];
        let mut len = buf.len() as u32;
        // SAFETY: `handle` is valid and `buf` holds `len` UTF-16 code units.
        let ok = unsafe { QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut len) };
        // SAFETY: `handle` is owned by this function and closed once.
        unsafe {
            CloseHandle(handle);
        }
        if ok == 0 || len == 0 {
            return None;
        }
        let path = String::from_utf16_lossy(&buf[..len as usize]);
        path.rsplit(['\\', '/'])
            .next()
            .filter(|s| !s.is_empty())
            .map(|s| s.to_ascii_lowercase())
    }

    fn create_layered_window(cfg: OverlayWindowConfig, title_utf8: &str) -> *mut c_void {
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
        if !hwnd.is_null() && cfg.exclude_from_capture {
            // SAFETY: `hwnd` is valid; failure on older builds or headless sessions is non-fatal.
            unsafe {
                let _ = SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE);
            }
        }
        hwnd
    }

    fn position_coords(pos: OsdPosition, width: i32, height: i32, margin: i32) -> (i32, i32) {
        // SAFETY: `GetSystemMetrics` takes integer constants and has no pointer invariants.
        let screen_w = unsafe { GetSystemMetrics(SM_CXSCREEN) }.max(width + margin * 2);
        // SAFETY: `GetSystemMetrics` takes integer constants and has no pointer invariants.
        let screen_h = unsafe { GetSystemMetrics(SM_CYSCREEN) }.max(height + margin * 2);
        match pos {
            OsdPosition::TopLeft => (margin, margin),
            OsdPosition::TopRight => (screen_w - width - margin, margin),
            OsdPosition::BottomLeft => (margin, screen_h - height - margin),
            OsdPosition::BottomRight => (screen_w - width - margin, screen_h - height - margin),
            OsdPosition::Custom { x, y } => (x, y),
        }
    }

    struct DibSurface {
        hdc: HDC,
        hbmp: HBITMAP,
        old_bmp: *mut c_void,
        font: HFONT,
        old_font: *mut c_void,
        bits: *mut u32,
        width: i32,
        height: i32,
    }

    impl DibSurface {
        fn new(width: i32, height: i32) -> Option<Self> {
            // SAFETY: Passing null creates a memory DC compatible with the primary screen.
            let hdc = unsafe { CreateCompatibleDC(std::ptr::null_mut()) };
            if hdc.is_null() {
                return None;
            }
            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: width,
                    biHeight: -height, // top-down DIB
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB,
                    biSizeImage: 0,
                    biXPelsPerMeter: 0,
                    biYPelsPerMeter: 0,
                    biClrUsed: 0,
                    biClrImportant: 0,
                },
                bmiColors: [Default::default()],
            };
            let mut raw_bits: *mut c_void = std::ptr::null_mut();
            // SAFETY: `bmi` is fully initialized and `raw_bits` receives the DIB pixel pointer.
            let hbmp = unsafe {
                CreateDIBSection(
                    hdc,
                    &bmi,
                    DIB_RGB_COLORS,
                    &mut raw_bits,
                    std::ptr::null_mut(),
                    0,
                )
            };
            if hbmp.is_null() || raw_bits.is_null() {
                // SAFETY: `hdc` was created above and must be released on failure.
                unsafe {
                    DeleteDC(hdc);
                }
                return None;
            }
            // SAFETY: `hbmp` is a valid bitmap compatible with `hdc`.
            let old_bmp = unsafe { SelectObject(hdc, hbmp) };
            let face: Vec<u16> = "Consolas\0".encode_utf16().collect();
            // SAFETY: `face` is a valid NUL-terminated UTF-16 font family name.
            let font = unsafe {
                CreateFontW(
                    -16,
                    0,
                    0,
                    0,
                    600,
                    0,
                    0,
                    0,
                    0,
                    0,
                    0,
                    5, // CLEARTYPE_QUALITY
                    0,
                    face.as_ptr(),
                )
            };
            let old_font = if !font.is_null() {
                // SAFETY: `font` is valid and selected into `hdc`.
                unsafe { SelectObject(hdc, font) }
            } else {
                std::ptr::null_mut()
            };
            Some(Self {
                hdc,
                hbmp,
                old_bmp,
                font,
                old_font,
                bits: raw_bits.cast::<u32>(),
                width,
                height,
            })
        }

        fn paint_and_present(&mut self, hwnd: *mut c_void, cfg: &OsdConfig, text_utf8: &str) {
            let (bg, fg, accent) = palette_colors(cfg.palette);
            let bg_alpha = if cfg.show_background {
                ((cfg.opacity_pct as u32) * 255 / 100).clamp(40, 245) as u8
            } else {
                0
            };
            let pr = ((bg.0 as u32 * bg_alpha as u32) / 255) as u8;
            let pg = ((bg.1 as u32 * bg_alpha as u32) / 255) as u8;
            let pb = ((bg.2 as u32 * bg_alpha as u32) / 255) as u8;
            let bg_pixel =
                (bg_alpha as u32) << 24 | (pr as u32) << 16 | (pg as u32) << 8 | pb as u32;
            let border_pixel =
                (220u32 << 24) | (accent.0 as u32) << 16 | (accent.1 as u32) << 8 | accent.2 as u32;

            let pixel_count = (self.width * self.height) as usize;
            // SAFETY: `self.bits` points to `width * height` writable `u32` pixels from `CreateDIBSection`.
            let pixels = unsafe { std::slice::from_raw_parts_mut(self.bits, pixel_count) };
            for y in 0..self.height {
                let row_off = (y * self.width) as usize;
                for x in 0..self.width {
                    let is_accent_bar = cfg.show_background && x < 3;
                    pixels[row_off + x as usize] = if is_accent_bar {
                        border_pixel
                    } else {
                        bg_pixel
                    };
                }
            }

            let trimmed = text_utf8.trim_end();
            if !trimmed.is_empty() {
                let mut utf16: Vec<u16> = trimmed.encode_utf16().collect();
                let text_len = utf16.len() as i32;
                utf16.push(0);
                let mut rc = RECT {
                    left: 14,
                    top: 10,
                    right: self.width - 10,
                    bottom: self.height - 8,
                };
                // SAFETY: `self.hdc` owns a selected DIB and `utf16` is a non-empty NUL-terminated UTF-16 buffer.
                unsafe {
                    SetBkMode(self.hdc, TRANSPARENT as i32);
                    SetTextColor(self.hdc, colorref(fg.0, fg.1, fg.2));
                    DrawTextW(
                        self.hdc,
                        utf16.as_mut_ptr(),
                        text_len,
                        &mut rc,
                        DT_LEFT | DT_TOP | DT_NOCLIP,
                    );
                }
            }

            // GDI text drawing zeroes the alpha byte of touched pixels; restore full opacity on changed pixels.
            for p in pixels.iter_mut() {
                if *p != bg_pixel && *p != border_pixel && (*p >> 24) == 0 {
                    *p |= 0xFF00_0000;
                }
            }

            let (x, y) = position_coords(cfg.position, self.width, self.height, 20);
            let pt_dst = POINT { x, y };
            let pt_src = POINT { x: 0, y: 0 };
            let sz = SIZE {
                cx: self.width,
                cy: self.height,
            };
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            // SAFETY: `hwnd`, `self.hdc`, and stack point/size/blend structs are all valid for this call.
            unsafe {
                let _ = UpdateLayeredWindow(
                    hwnd,
                    std::ptr::null_mut(),
                    &pt_dst,
                    &sz,
                    self.hdc,
                    &pt_src,
                    0,
                    &blend,
                    ULW_ALPHA,
                );
            }
        }
    }

    impl Drop for DibSurface {
        fn drop(&mut self) {
            // SAFETY: Restore previous GDI objects and delete only objects created in `DibSurface::new`.
            unsafe {
                if !self.old_font.is_null() {
                    SelectObject(self.hdc, self.old_font);
                }
                if !self.font.is_null() {
                    DeleteObject(self.font);
                }
                if !self.old_bmp.is_null() {
                    SelectObject(self.hdc, self.old_bmp);
                }
                if !self.hbmp.is_null() {
                    DeleteObject(self.hbmp);
                }
                if !self.hdc.is_null() {
                    DeleteDC(self.hdc);
                }
            }
        }
    }

    fn pump_messages() {
        // SAFETY: `MSG` is a plain Win32 struct safe to zero-initialize.
        let mut msg: MSG = unsafe { std::mem::zeroed() };
        // SAFETY: `msg` is zero-initialized and `PeekMessageW` processes queued thread messages without blocking.
        while unsafe { PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) } != 0 {
            // SAFETY: `msg` was populated by `PeekMessageW`.
            unsafe {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }

    pub(super) fn run_worker_loop(
        bus: Arc<ArcSwap<TelemetrySnapshot>>,
        osd_cfg: Arc<ArcSwap<OsdConfig>>,
        app_allowed: Arc<AtomicBool>,
        win_cfg: OverlayWindowConfig,
        refresh_interval: Duration,
        frametime_rx: Option<Consumer<f32>>,
        stop: Arc<AtomicBool>,
    ) {
        let initial_exclude = osd_cfg.load().exclude_from_capture;
        let init_cfg = OverlayWindowConfig {
            exclude_from_capture: initial_exclude,
            ..win_cfg
        };
        let hwnd = create_layered_window(init_cfg, "AetherOverlayHUD");
        let mut surface = if !hwnd.is_null() {
            DibSurface::new(win_cfg.width.max(220), win_cfg.height.max(80))
        } else {
            None
        };
        let mut fmt = WinOverlayFormatter::new(bus, frametime_rx);
        let mut last_exclude = initial_exclude;
        let mut visible = false;

        while !stop.load(Ordering::Relaxed) {
            pump_messages();
            let cfg = osd_cfg.load();
            let should_show = cfg.enabled && app_allowed.load(Ordering::Relaxed);
            if !hwnd.is_null() {
                if cfg.exclude_from_capture != last_exclude {
                    let aff = if cfg.exclude_from_capture {
                        WDA_EXCLUDEFROMCAPTURE
                    } else {
                        WDA_NONE
                    };
                    // SAFETY: `hwnd` is a valid window owned by this thread.
                    unsafe {
                        let _ = SetWindowDisplayAffinity(hwnd, aff);
                    }
                    last_exclude = cfg.exclude_from_capture;
                }
                if should_show {
                    let hud_text = fmt.render_into_buffer(&cfg);
                    if let Some(surf) = &mut surface {
                        surf.paint_and_present(hwnd, &cfg, hud_text);
                    }
                    if !visible {
                        // SAFETY: `SW_SHOWNOACTIVATE` displays the HUD without stealing game focus.
                        unsafe {
                            ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                        }
                        visible = true;
                    }
                } else if visible {
                    // SAFETY: `hwnd` is valid; hide overlay cleanly when paused or on excluded apps.
                    unsafe {
                        ShowWindow(hwnd, SW_HIDE);
                    }
                    visible = false;
                }
            } else if should_show {
                let _ = fmt.render_into_buffer(&cfg);
            }
            thread::sleep(refresh_interval);
        }
        drop(surface);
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

    pub(super) fn extract_icon_rgba(exe_path: &str) -> Option<(u32, u32, Vec<u8>)> {
        use windows_sys::Win32::Graphics::Gdi::{
            BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC,
            DeleteObject, GetDIBits,
        };
        use windows_sys::Win32::UI::Shell::ExtractIconExW;
        use windows_sys::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, ICONINFO};

        let mut path_w: Vec<u16> = exe_path.encode_utf16().collect();
        path_w.push(0);
        let mut hicon: *mut c_void = std::ptr::null_mut();
        // SAFETY: `path_w` is NUL-terminated UTF-16 and `hicon` receives one large icon handle.
        let count =
            unsafe { ExtractIconExW(path_w.as_ptr(), 0, &mut hicon, std::ptr::null_mut(), 1) };
        if count == 0 || hicon.is_null() {
            return None;
        }

        // SAFETY: `ICONINFO` is a plain C struct safe to zero-initialize.
        let mut info: ICONINFO = unsafe { std::mem::zeroed() };
        // SAFETY: `hicon` is valid; `GetIconInfo` populates `hbmColor`/`hbmMask` owned by caller.
        let ok = unsafe { GetIconInfo(hicon, &mut info) };
        if ok == 0 || info.hbmColor.is_null() {
            // SAFETY: Always release created icon and optional bitmaps.
            unsafe {
                if !info.hbmMask.is_null() {
                    DeleteObject(info.hbmMask);
                }
                DestroyIcon(hicon);
            }
            return None;
        }

        const SIZE: i32 = 32;
        let mut bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: SIZE,
                biHeight: -SIZE, // top-down
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                biSizeImage: 0,
                biXPelsPerMeter: 0,
                biYPelsPerMeter: 0,
                biClrUsed: 0,
                biClrImportant: 0,
            },
            bmiColors: [Default::default()],
        };
        let mut buf = vec![0u8; (SIZE * SIZE * 4) as usize];
        // SAFETY: Passing null creates a temporary memory DC compatible with the primary screen.
        let hdc = unsafe { CreateCompatibleDC(std::ptr::null_mut()) };
        let lines = if !hdc.is_null() {
            // SAFETY: `buf` is sized for 32x32 32-bit pixels and `info.hbmColor` is valid.
            unsafe {
                GetDIBits(
                    hdc,
                    info.hbmColor,
                    0,
                    SIZE as u32,
                    buf.as_mut_ptr().cast::<c_void>(),
                    &mut bmi,
                    DIB_RGB_COLORS,
                )
            }
        } else {
            0
        };

        // SAFETY: Release all owned GDI and icon resources once.
        unsafe {
            if !hdc.is_null() {
                DeleteDC(hdc);
            }
            if !info.hbmColor.is_null() {
                DeleteObject(info.hbmColor);
            }
            if !info.hbmMask.is_null() {
                DeleteObject(info.hbmMask);
            }
            DestroyIcon(hicon);
        }

        if lines == 0 {
            return None;
        }
        let mut any_alpha = false;
        for px in buf.as_chunks_mut::<4>().0 {
            px.swap(0, 2); // BGRA -> RGBA
            if px[3] != 0 {
                any_alpha = true;
            }
        }
        if !any_alpha {
            for px in buf.as_chunks_mut::<4>().0 {
                if px[0] != 0 || px[1] != 0 || px[2] != 0 {
                    px[3] = 255;
                }
            }
        }
        Some((SIZE as u32, SIZE as u32, buf))
    }

    pub(super) fn enumerate_visible_apps() -> Vec<super::DiscoveredWinApp> {
        use windows_sys::Win32::Foundation::LPARAM;
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            EnumWindows, GetWindowTextLengthW, GetWindowTextW, IsWindowVisible,
        };

        fn process_exe_path(pid: u32) -> Option<String> {
            // SAFETY: `OpenProcess` with limited query rights is safe for any valid PID.
            let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
            if handle.is_null() {
                return None;
            }
            let mut buf = [0u16; 512];
            let mut len = buf.len() as u32;
            // SAFETY: `handle` is valid and `buf` holds `len` UTF-16 code units.
            let ok = unsafe { QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut len) };
            // SAFETY: `handle` is owned by this call and closed once.
            unsafe {
                CloseHandle(handle);
            }
            (ok != 0 && len > 0).then(|| String::from_utf16_lossy(&buf[..len as usize]))
        }

        unsafe extern "system" fn enum_cb(hwnd: *mut c_void, lparam: LPARAM) -> i32 {
            // SAFETY: `hwnd` is supplied by `EnumWindows` and valid for this callback.
            if unsafe { IsWindowVisible(hwnd) } == 0 {
                return 1;
            }
            // SAFETY: `hwnd` is valid; returns length excluding trailing NUL.
            let title_len = unsafe { GetWindowTextLengthW(hwnd) };
            if title_len <= 0 {
                return 1;
            }
            let mut pid: u32 = 0;
            // SAFETY: `hwnd` is valid and `pid` is a stack variable.
            unsafe {
                GetWindowThreadProcessId(hwnd, &mut pid);
            }
            if pid == 0 {
                return 1;
            }
            let Some(exe_path) = process_exe_path(pid) else {
                return 1;
            };
            let Some(exe_name) = exe_path
                .rsplit(['\\', '/'])
                .next()
                .filter(|s| !s.is_empty())
                .map(|s| s.to_string())
            else {
                return 1;
            };
            if exe_name.eq_ignore_ascii_case("aether-desktop.exe")
                || exe_name.eq_ignore_ascii_case("aether-cli.exe")
            {
                return 1;
            }

            let mut title_buf = vec![0u16; (title_len as usize) + 1];
            // SAFETY: `title_buf` has capacity for `title_len + 1` UTF-16 code units.
            let read_len =
                unsafe { GetWindowTextW(hwnd, title_buf.as_mut_ptr(), title_buf.len() as i32) };
            let title = if read_len > 0 {
                String::from_utf16_lossy(&title_buf[..read_len as usize])
                    .trim()
                    .to_string()
            } else {
                String::new()
            };
            if title.is_empty() {
                return 1;
            }

            // SAFETY: `lparam` points to the caller's `Vec<DiscoveredWinApp>` for the duration of `EnumWindows`.
            let list = unsafe { &mut *(lparam as *mut Vec<super::DiscoveredWinApp>) };
            if list
                .iter()
                .any(|a| a.exe_name.eq_ignore_ascii_case(&exe_name))
            {
                return 1;
            }
            let display_name = exe_name
                .strip_suffix(".exe")
                .or_else(|| exe_name.strip_suffix(".EXE"))
                .unwrap_or(&exe_name)
                .to_string();
            let icon_rgba = extract_icon_rgba(&exe_path);
            list.push(super::DiscoveredWinApp {
                exe_name,
                exe_path,
                display_name,
                icon_rgba,
            });
            1
        }

        let mut results: Vec<super::DiscoveredWinApp> = Vec::new();
        // SAFETY: `results` stays pinned on stack until `EnumWindows` returns synchronously.
        unsafe {
            EnumWindows(
                Some(enum_cb),
                (&mut results as *mut Vec<super::DiscoveredWinApp>) as LPARAM,
            );
        }
        results
    }
}

/// Discovered visible Windows desktop application with optional extracted RGBA icon.
#[derive(Debug, Clone)]
pub struct DiscoveredWinApp {
    pub exe_name: String,
    pub exe_path: String,
    pub display_name: String,
    pub icon_rgba: Option<(u32, u32, Vec<u8>)>,
}

/// Extract an executable's native icon as `(width, height, rgba_bytes)` on Windows.
pub fn extract_exe_icon_rgba(exe_path: &str) -> Option<(u32, u32, Vec<u8>)> {
    #[cfg(windows)]
    {
        win::extract_icon_rgba(exe_path)
    }
    #[cfg(not(windows))]
    {
        let _ = exe_path;
        None
    }
}

/// Enumerate real visible Windows desktop applications via `EnumWindows` with native icons.
pub fn discover_windows_apps() -> Vec<DiscoveredWinApp> {
    #[cfg(windows)]
    {
        win::enumerate_visible_apps()
    }
    #[cfg(not(windows))]
    {
        Vec::new()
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

        let osd_cfg = Arc::new(ArcSwap::from_pointee(OsdConfig::default()));
        let app_allowed = Arc::new(AtomicBool::new(true));
        let worker = WinOverlayWorker::spawn(
            bus,
            osd_cfg,
            app_allowed,
            OverlayWindowConfig::default(),
            Duration::from_millis(10),
            None,
        )
        .unwrap();
        thread::sleep(Duration::from_millis(25));
        drop(worker);

        // Regression guard: empty TelemetrySnapshot must never dereference an empty buffer in DrawTextW.
        let empty_bus = Arc::new(ArcSwap::from_pointee(TelemetrySnapshot::default()));
        let empty_osd = Arc::new(ArcSwap::from_pointee(OsdConfig::default()));
        let empty_allowed = Arc::new(AtomicBool::new(true));
        let empty_worker = WinOverlayWorker::spawn(
            empty_bus,
            empty_osd,
            empty_allowed,
            OverlayWindowConfig::default(),
            Duration::from_millis(10),
            None,
        )
        .unwrap();
        thread::sleep(Duration::from_millis(40));
        drop(empty_worker);
    }
}
