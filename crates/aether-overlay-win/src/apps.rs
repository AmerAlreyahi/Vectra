//! Windows desktop application discovery (`EnumWindows`) and native `.exe` icon extraction.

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
        win_apps::extract_icon_rgba(exe_path)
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
        win_apps::enumerate_visible_apps()
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

#[cfg(windows)]
mod win_apps {
    use std::ffi::c_void;

    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE, LPARAM};
    use windows_sys::Win32::Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC,
        DeleteObject, GetDIBits,
    };
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, MODULEENTRY32W, Module32FirstW, Module32NextW, TH32CS_SNAPMODULE,
        TH32CS_SNAPMODULE32,
    };
    use windows_sys::Win32::System::Threading::{
        OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
    };
    use windows_sys::Win32::UI::Shell::ExtractIconExW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        DestroyIcon, EnumWindows, GetIconInfo, GetWindowTextLengthW, GetWindowTextW,
        GetWindowThreadProcessId, ICONINFO, IsWindowVisible,
    };

    use super::DiscoveredWinApp;

    pub(super) fn extract_icon_rgba(exe_path: &str) -> Option<(u32, u32, Vec<u8>)> {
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

    pub(super) fn enumerate_visible_apps() -> Vec<DiscoveredWinApp> {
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

        fn process_uses_gpu_api(pid: u32) -> bool {
            // SAFETY: `CreateToolhelp32Snapshot` returns a snapshot handle or `INVALID_HANDLE_VALUE`.
            let snap =
                unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPMODULE | TH32CS_SNAPMODULE32, pid) };
            if snap == INVALID_HANDLE_VALUE || snap.is_null() {
                return false;
            }
            // SAFETY: `MODULEENTRY32W` is a plain C struct safe to zero-initialize.
            let mut me: MODULEENTRY32W = unsafe { std::mem::zeroed() };
            me.dwSize = std::mem::size_of::<MODULEENTRY32W>() as u32;
            let mut uses_gpu = false;
            // SAFETY: `snap` is valid and `me.dwSize` is initialized before calling `Module32FirstW`.
            if unsafe { Module32FirstW(snap, &mut me) } != 0 {
                loop {
                    let end = me
                        .szModule
                        .iter()
                        .position(|&c| c == 0)
                        .unwrap_or(me.szModule.len());
                    let name = String::from_utf16_lossy(&me.szModule[..end]).to_ascii_lowercase();
                    if matches!(
                        name.as_str(),
                        "d3d9.dll"
                            | "d3d10.dll"
                            | "d3d11.dll"
                            | "d3d12.dll"
                            | "dxgi.dll"
                            | "vulkan-1.dll"
                            | "opengl32.dll"
                            | "d2d1.dll"
                            | "dcomp.dll"
                    ) {
                        uses_gpu = true;
                        break;
                    }
                    // SAFETY: `snap` is valid and `me` retains initialized `dwSize`.
                    if unsafe { Module32NextW(snap, &mut me) } == 0 {
                        break;
                    }
                }
            }
            // SAFETY: `snap` is owned by this function and closed once.
            unsafe {
                CloseHandle(snap);
            }
            uses_gpu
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
                || !process_uses_gpu_api(pid)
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
            let list = unsafe { &mut *(lparam as *mut Vec<DiscoveredWinApp>) };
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
            list.push(DiscoveredWinApp {
                exe_name,
                exe_path,
                display_name,
                icon_rgba,
            });
            1
        }

        let mut results: Vec<DiscoveredWinApp> = Vec::new();
        // SAFETY: `results` stays pinned on stack until `EnumWindows` returns synchronously.
        unsafe {
            EnumWindows(
                Some(enum_cb),
                (&mut results as *mut Vec<DiscoveredWinApp>) as LPARAM,
            );
        }
        results
    }
}
