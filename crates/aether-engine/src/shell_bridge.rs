//! Safe cross-platform bridge for system tray & global hotkeys (zero `unsafe` in `aether-engine`).

#[cfg(windows)]
pub use aether_overlay_win::{ShellEvent, ShellIntegrationHandle};

#[cfg(not(windows))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShellEvent {
    ShowWindow,
    ToggleOsd,
    ToggleBenchmark,
    CaptureScreenshot,
    CycleProfile,
    Quit,
}

/// Owned handle to the OS notification-area tray icon and global hotkey listener.
pub struct ShellBridge {
    #[cfg(windows)]
    inner: ShellIntegrationHandle,
}

impl ShellBridge {
    /// Start the OS tray icon and global hotkey thread when supported.
    pub fn start() -> Result<Self, String> {
        #[cfg(windows)]
        {
            Ok(Self {
                inner: ShellIntegrationHandle::start()?,
            })
        }
        #[cfg(not(windows))]
        {
            Ok(Self {})
        }
    }

    /// Non-blocking poll for tray menu or global hotkey events.
    pub fn try_recv(&self) -> Option<ShellEvent> {
        #[cfg(windows)]
        {
            self.inner.try_recv()
        }
        #[cfg(not(windows))]
        {
            None
        }
    }

    /// Number of global hotkeys successfully registered with the OS.
    pub fn registered_hotkeys(&self) -> usize {
        #[cfg(windows)]
        {
            self.inner.registered_hotkeys()
        }
        #[cfg(not(windows))]
        {
            0
        }
    }

    /// Whether the notification-area tray icon is currently active.
    pub fn tray_active(&self) -> bool {
        #[cfg(windows)]
        {
            self.inner.tray_active()
        }
        #[cfg(not(windows))]
        {
            false
        }
    }
}
