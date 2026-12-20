//! Windows Intel IGCL and Level Zero Sysman GPU backend.

use aether_core::{FanDutyPct, GpuInfo, GpuTelemetry, GpuTuningRequest, HalError, VfCurve};
#[cfg(windows)]
use aether_core::{GpuCapabilities, GpuId, GpuLimits, GpuVendor};
use aether_hal_trait::GpuBackend;

/// Safe wrapper over runtime-loaded Intel `ControlLib.dll`.
pub struct IgclGpuBackend {
    info: GpuInfo,
    #[cfg(windows)]
    _session: win::IgclSession,
}

impl IgclGpuBackend {
    #[cfg(not(windows))]
    pub fn probe_all() -> Result<Vec<Self>, HalError> {
        Err(HalError::BackendUnavailable(
            "Intel IGCL is only available on Windows".into(),
        ))
    }

    #[cfg(windows)]
    pub fn probe_all() -> Result<Vec<Self>, HalError> {
        let session = win::IgclSession::load()?;
        let info = GpuInfo {
            id: GpuId(0),
            vendor: GpuVendor::Intel,
            name: "Intel Graphics GPU (IGCL)".into(),
            driver_version: "IGCL".into(),
            backend_name: "IGCL".into(),
            vram_total_mb: 0,
            limits: GpuLimits::default(),
            capabilities: GpuCapabilities::default(),
        };
        Ok(vec![Self {
            info,
            _session: session,
        }])
    }
}

impl GpuBackend for IgclGpuBackend {
    fn info(&self) -> &GpuInfo {
        &self.info
    }

    fn read_telemetry(&mut self) -> Result<GpuTelemetry, HalError> {
        Err(HalError::UnsupportedFeature(
            "IGCL telemetry struct decoding awaits physical Intel Arc hardware".into(),
        ))
    }

    fn apply_tuning(&mut self, _request: &GpuTuningRequest) -> Result<(), HalError> {
        Err(HalError::UnsupportedFeature(
            "IGCL tuning apply awaits physical Intel Arc hardware".into(),
        ))
    }

    fn read_vf_curve(&mut self) -> Result<VfCurve, HalError> {
        Err(HalError::UnsupportedFeature(
            "IGCL V-F curve editing unavailable".into(),
        ))
    }

    fn apply_vf_curve(&mut self, _curve: &VfCurve) -> Result<(), HalError> {
        Err(HalError::UnsupportedFeature(
            "IGCL V-F curve editing unavailable".into(),
        ))
    }

    fn set_fan_duty(&mut self, _duty: FanDutyPct) -> Result<(), HalError> {
        Err(HalError::UnsupportedFeature(
            "IGCL manual fan control awaits physical Intel Arc hardware".into(),
        ))
    }

    fn restore_auto_fans(&mut self) -> Result<(), HalError> {
        Ok(())
    }

    fn reset_defaults(&mut self) -> Result<(), HalError> {
        self.restore_auto_fans()
    }
}

pub fn probe_all() -> Result<Vec<Box<dyn GpuBackend>>, HalError> {
    IgclGpuBackend::probe_all().map(|v| v.into_iter().map(|b| Box::new(b) as _).collect())
}

#[cfg(windows)]
mod win {
    use std::ffi::c_void;

    use aether_core::HalError;
    use libloading::Library;

    #[repr(C)]
    struct CtlInitArgs {
        size: u32,
        version: u8,
        pad: [u8; 3],
        app_version: u32,
        flags: u32,
        supported_version: u32,
        app_uid: [u8; 16],
    }

    type CtlInitFn = unsafe extern "C" fn(*mut CtlInitArgs, *mut *mut c_void) -> i32;
    type CtlCloseFn = unsafe extern "C" fn(*mut c_void) -> i32;

    pub(super) struct IgclSession {
        lib: Library,
        handle: *mut c_void,
    }

    // SAFETY: IGCL API handle is exclusively owned by `IgclSession` and only used on one thread.
    unsafe impl Send for IgclSession {}

    impl IgclSession {
        pub(super) fn load() -> Result<Self, HalError> {
            // SAFETY: Standard Windows DLL load for `ControlLib.dll`.
            let lib = unsafe { Library::new("ControlLib.dll") }.map_err(|e| {
                HalError::BackendUnavailable(format!("ControlLib.dll not available: {e}"))
            })?;
            // SAFETY: `ctlInit` follows the documented IGCL C ABI.
            let init = unsafe {
                *lib.get::<CtlInitFn>(b"ctlInit\0")
                    .map_err(|e| HalError::BackendUnavailable(format!("ctlInit missing: {e}")))?
            };
            let mut args = CtlInitArgs {
                size: std::mem::size_of::<CtlInitArgs>() as u32,
                version: 0,
                pad: [0; 3],
                app_version: 1 << 16,
                flags: 0,
                supported_version: 0,
                app_uid: [0; 16],
            };
            let mut handle: *mut c_void = std::ptr::null_mut();
            // SAFETY: `args` and `handle` are valid writable stack locations.
            let st = unsafe { init(&mut args, &mut handle) };
            if st != 0 || handle.is_null() {
                return Err(HalError::DriverError {
                    code: st,
                    context: "ctlInit".into(),
                });
            }
            Ok(Self { lib, handle })
        }
    }

    impl Drop for IgclSession {
        fn drop(&mut self) {
            if !self.handle.is_null()
                // SAFETY: `self.lib` stays loaded while closing `self.handle` once.
                && let Ok(close) = unsafe { self.lib.get::<CtlCloseFn>(b"ctlClose\0") }
            {
                let _ = unsafe { close(self.handle) };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn non_windows_probe_fails_cleanly() {
        #[cfg(not(windows))]
        assert!(matches!(
            IgclGpuBackend::probe_all(),
            Err(HalError::BackendUnavailable(_))
        ));
    }
}
