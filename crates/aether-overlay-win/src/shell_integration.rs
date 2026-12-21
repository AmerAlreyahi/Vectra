//! Windows notification-area system tray icon and global hotkeys on a blocking `GetMessageW` thread.

/// Events delivered from the system tray menu or global hotkeys to the desktop UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShellEvent {
    ShowWindow,
    ToggleOsd,
    ToggleBenchmark,
    CaptureScreenshot,
    CycleProfile,
    Quit,
}

/// Global hotkey descriptor (`id`, `vk`, `event`).
pub const HOTKEY_SPECS: [(i32, u32, ShellEvent); 4] = [
    (1, 0x4F, ShellEvent::ToggleOsd),         // Ctrl + Shift + O
    (2, 0x42, ShellEvent::ToggleBenchmark),   // Ctrl + Shift + B
    (3, 0x53, ShellEvent::CaptureScreenshot), // Ctrl + Shift + S
    (4, 0x50, ShellEvent::CycleProfile),      // Ctrl + Alt + P
];

/// Map a hotkey ID back to its `ShellEvent`.
pub fn hotkey_event(id: i32) -> Option<ShellEvent> {
    HOTKEY_SPECS.iter().find(|(k, _, _)| *k == id).map(|s| s.2)
}

#[cfg(windows)]
mod imp {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicIsize, Ordering};
    use std::thread::{self, JoinHandle};

    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, RegisterHotKey, UnregisterHotKey,
    };
    use windows_sys::Win32::UI::Shell::{
        NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW, Shell_NotifyIconW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DestroyWindow,
        DispatchMessageW, GWLP_USERDATA, GetCursorPos, GetMessageW, GetWindowLongPtrW,
        IDI_APPLICATION, LoadIconW, MF_SEPARATOR, MF_STRING, MSG, PostMessageW, PostQuitMessage,
        RegisterClassW, SetForegroundWindow, SetWindowLongPtrW, TPM_BOTTOMALIGN, TPM_LEFTALIGN,
        TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenu, TranslateMessage, WM_APP, WM_CLOSE,
        WM_DESTROY, WM_HOTKEY, WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_RBUTTONUP, WNDCLASSW,
    };

    use super::{HOTKEY_SPECS, ShellEvent, hotkey_event};
    use std::sync::mpsc::{Receiver, SyncSender, sync_channel};

    const WM_TRAY_CALLBACK: u32 = WM_APP + 17;
    const TRAY_ICON_ID: u32 = 1;
    const CMD_OPEN: u32 = 101;
    const CMD_TOGGLE_OSD: u32 = 102;
    const CMD_QUIT: u32 = 103;

    fn wide_z(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn copy_tip(dst: &mut [u16; 128], text: &str) {
        for (slot, ch) in dst.iter_mut().zip(text.encode_utf16()) {
            *slot = ch;
        }
        dst[dst.len() - 1] = 0;
    }

    struct Ctx {
        tx: SyncSender<ShellEvent>,
        nid: NOTIFYICONDATAW,
        tray_added: bool,
        registered_ids: Vec<i32>,
    }

    fn show_tray_menu(hwnd: HWND, tx: &SyncSender<ShellEvent>) {
        // SAFETY: Win32 popup menu handle is created, populated with static UTF-16 labels, tracked, and destroyed on this thread.
        unsafe {
            let menu = CreatePopupMenu();
            if menu.is_null() {
                return;
            }
            let open_lbl = wide_z("Open Aether");
            let osd_lbl = wide_z("Toggle OSD");
            let quit_lbl = wide_z("Quit Aether");
            AppendMenuW(menu, MF_STRING, CMD_OPEN as usize, open_lbl.as_ptr());
            AppendMenuW(menu, MF_STRING, CMD_TOGGLE_OSD as usize, osd_lbl.as_ptr());
            AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
            AppendMenuW(menu, MF_STRING, CMD_QUIT as usize, quit_lbl.as_ptr());

            let mut pt = POINT { x: 0, y: 0 };
            GetCursorPos(&mut pt);
            SetForegroundWindow(hwnd);
            let cmd = TrackPopupMenu(
                menu,
                TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_RIGHTBUTTON | TPM_RETURNCMD,
                pt.x,
                pt.y,
                0,
                hwnd,
                std::ptr::null(),
            );
            DestroyMenu(menu);

            match cmd as u32 {
                CMD_OPEN => {
                    let _ = tx.try_send(ShellEvent::ShowWindow);
                }
                CMD_TOGGLE_OSD => {
                    let _ = tx.try_send(ShellEvent::ToggleOsd);
                }
                CMD_QUIT => {
                    let _ = tx.try_send(ShellEvent::Quit);
                }
                _ => {}
            }
        }
    }

    extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        // SAFETY: `GWLP_USERDATA` is either null or points to the thread-owned `Ctx` alive until after `DestroyWindow`.
        unsafe {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut Ctx;
            match msg {
                WM_HOTKEY => {
                    if !ptr.is_null()
                        && let Some(ev) = hotkey_event(wparam as i32)
                    {
                        let _ = (*ptr).tx.try_send(ev);
                    }
                    0
                }
                WM_TRAY_CALLBACK => {
                    if !ptr.is_null() {
                        let ev_msg = lparam as u32;
                        if ev_msg == WM_LBUTTONUP || ev_msg == WM_LBUTTONDBLCLK {
                            let _ = (*ptr).tx.try_send(ShellEvent::ShowWindow);
                        } else if ev_msg == WM_RBUTTONUP {
                            show_tray_menu(hwnd, &(*ptr).tx);
                        }
                    }
                    0
                }
                WM_CLOSE => {
                    if !ptr.is_null() {
                        let ctx = &mut *ptr;
                        for id in ctx.registered_ids.drain(..) {
                            UnregisterHotKey(hwnd, id);
                        }
                        if ctx.tray_added {
                            Shell_NotifyIconW(NIM_DELETE, &ctx.nid);
                            ctx.tray_added = false;
                        }
                    }
                    DestroyWindow(hwnd);
                    0
                }
                WM_DESTROY => {
                    PostQuitMessage(0);
                    0
                }
                _ => DefWindowProcW(hwnd, msg, wparam, lparam),
            }
        }
    }

    pub struct ShellIntegrationHandle {
        rx: Receiver<ShellEvent>,
        hwnd: Arc<AtomicIsize>,
        thread: Option<JoinHandle<()>>,
        hotkey_count: usize,
        tray_active: bool,
    }

    impl ShellIntegrationHandle {
        pub fn start() -> Result<Self, String> {
            let (tx, rx) = sync_channel::<ShellEvent>(32);
            let (ready_tx, ready_rx) = sync_channel::<Result<(isize, usize, bool), String>>(1);
            let hwnd_shared = Arc::new(AtomicIsize::new(0));
            let hwnd_for_thread = Arc::clone(&hwnd_shared);

            let thread = thread::Builder::new()
                .name("aether-shell-tray".into())
                .spawn(move || {
                    let class_name = wide_z("AetherTrayMessageWindow");
                    let win_title = wide_z("AetherTray");
                    // SAFETY: Registers a window class and creates a hidden message-only window owned by this thread.
                    let (hinst, hwnd) = unsafe {
                        let hinst = GetModuleHandleW(std::ptr::null());
                        let wc = WNDCLASSW {
                            lpfnWndProc: Some(wnd_proc),
                            hInstance: hinst,
                            lpszClassName: class_name.as_ptr(),
                            ..std::mem::zeroed()
                        };
                        RegisterClassW(&wc);
                        let hwnd = CreateWindowExW(
                            0,
                            class_name.as_ptr(),
                            win_title.as_ptr(),
                            0,
                            0,
                            0,
                            0,
                            0,
                            std::ptr::null_mut(),
                            std::ptr::null_mut(),
                            hinst,
                            std::ptr::null(),
                        );
                        (hinst, hwnd)
                    };
                    if hwnd.is_null() {
                        let _ = ready_tx.send(Err("failed to create tray message window".into()));
                        return;
                    }

                    // SAFETY: Load embedded app icon resource #1 when present, else standard application icon.
                    let icon = unsafe {
                        let app_ico = LoadIconW(hinst, std::ptr::without_provenance::<u16>(1));
                        if app_ico.is_null() {
                            LoadIconW(std::ptr::null_mut(), IDI_APPLICATION)
                        } else {
                            app_ico
                        }
                    };

                    // SAFETY: Zero-initializing `NOTIFYICONDATAW` is valid for all fields.
                    let mut nid: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
                    nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
                    nid.hWnd = hwnd;
                    nid.uID = TRAY_ICON_ID;
                    nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
                    nid.uCallbackMessage = WM_TRAY_CALLBACK;
                    nid.hIcon = icon;
                    copy_tip(&mut nid.szTip, "Aether — GPU Control & Overlay");

                    // SAFETY: `nid` is fully initialized with valid `hwnd` and `icon` handles.
                    let tray_added = unsafe { Shell_NotifyIconW(NIM_ADD, &nid) != 0 };

                    let mut registered_ids = Vec::with_capacity(HOTKEY_SPECS.len());
                    for &(id, vk, ev) in &HOTKEY_SPECS {
                        let mods = if ev == ShellEvent::CycleProfile {
                            MOD_CONTROL | MOD_ALT | MOD_NOREPEAT
                        } else {
                            MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT
                        };
                        // SAFETY: `hwnd` is valid and owned by this thread; IDs are unique 1..=4.
                        if unsafe { RegisterHotKey(hwnd, id, mods, vk) != 0 } {
                            registered_ids.push(id);
                        }
                    }

                    let mut ctx = Ctx {
                        tx,
                        nid,
                        tray_added,
                        registered_ids,
                    };
                    let hotkey_count = ctx.registered_ids.len();

                    // SAFETY: `ctx` lives on this thread's stack until after `GetMessageW` exits (post-`DestroyWindow`).
                    unsafe {
                        SetWindowLongPtrW(hwnd, GWLP_USERDATA, (&mut ctx as *mut Ctx) as isize);
                    }
                    hwnd_for_thread.store(hwnd as isize, Ordering::Release);
                    let _ = ready_tx.send(Ok((hwnd as isize, hotkey_count, tray_added)));

                    // SAFETY: Standard blocking Win32 message loop for this thread's hidden window.
                    unsafe {
                        let mut msg: MSG = std::mem::zeroed();
                        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                            TranslateMessage(&msg);
                            DispatchMessageW(&msg);
                        }
                        // Ensure cleanup ran even if loop ended without WM_CLOSE.
                        for id in ctx.registered_ids.drain(..) {
                            UnregisterHotKey(hwnd, id);
                        }
                        if ctx.tray_added {
                            Shell_NotifyIconW(NIM_DELETE, &ctx.nid);
                            ctx.tray_added = false;
                        }
                        SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                    }
                    hwnd_for_thread.store(0, Ordering::Release);
                })
                .map_err(|e| format!("failed to spawn tray thread: {e}"))?;

            match ready_rx.recv() {
                Ok(Ok((_h, hotkey_count, tray_active))) => Ok(Self {
                    rx,
                    hwnd: hwnd_shared,
                    thread: Some(thread),
                    hotkey_count,
                    tray_active,
                }),
                Ok(Err(e)) => {
                    let _ = thread.join();
                    Err(e)
                }
                Err(_) => {
                    let _ = thread.join();
                    Err("tray thread exited before reporting readiness".into())
                }
            }
        }

        pub fn try_recv(&self) -> Option<ShellEvent> {
            self.rx.try_recv().ok()
        }

        pub fn registered_hotkeys(&self) -> usize {
            self.hotkey_count
        }

        pub fn tray_active(&self) -> bool {
            self.tray_active
        }
    }

    impl Drop for ShellIntegrationHandle {
        fn drop(&mut self) {
            let h = self.hwnd.load(Ordering::Acquire);
            if h != 0 {
                // SAFETY: Posting `WM_CLOSE` to a valid `HWND` is thread-safe; if destroyed meanwhile Win32 ignores it.
                unsafe {
                    PostMessageW(h as HWND, WM_CLOSE, 0, 0);
                }
            }
            if let Some(handle) = self.thread.take() {
                let _ = handle.join();
            }
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::ShellEvent;

    pub struct ShellIntegrationHandle;

    impl ShellIntegrationHandle {
        pub fn start() -> Result<Self, String> {
            Ok(Self)
        }

        pub fn try_recv(&self) -> Option<ShellEvent> {
            None
        }

        pub fn registered_hotkeys(&self) -> usize {
            0
        }

        pub fn tray_active(&self) -> bool {
            false
        }
    }
}

pub use imp::ShellIntegrationHandle;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hotkey_specs_map_all_four_shortcuts() {
        assert_eq!(HOTKEY_SPECS.len(), 4);
        assert_eq!(hotkey_event(1), Some(ShellEvent::ToggleOsd));
        assert_eq!(hotkey_event(2), Some(ShellEvent::ToggleBenchmark));
        assert_eq!(hotkey_event(3), Some(ShellEvent::CaptureScreenshot));
        assert_eq!(hotkey_event(4), Some(ShellEvent::CycleProfile));
        assert_eq!(hotkey_event(99), None);
    }
}
