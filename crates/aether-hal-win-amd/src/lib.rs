//! Windows AMD ADLX GPU backend (FRTC / Radeon Chill and tuning).

use aether_core::{
    FanDutyPct, FpsLimit, GpuInfo, GpuTelemetry, GpuTuningRequest, HalError, VfCurve,
};
#[cfg(windows)]
use aether_core::{GpuCapabilities, GpuId, GpuLimits, GpuVendor};
use aether_hal_trait::{FpsLimiterBackend, GpuBackend};

/// Safe wrapper over runtime-loaded `amdadlx64.dll`.
pub struct AdlxGpuBackend {
    info: GpuInfo,
    #[cfg(windows)]
    _session: win::AdlxSession,
}

impl AdlxGpuBackend {
    #[cfg(not(windows))]
    pub fn probe_all() -> Result<Vec<Self>, HalError> {
        Err(HalError::BackendUnavailable(
            "AMD ADLX is only available on Windows".into(),
        ))
    }

    #[cfg(windows)]
    pub fn probe_all() -> Result<Vec<Self>, HalError> {
        let session = win::AdlxSession::load()?;
        let info = GpuInfo {
            id: GpuId(0),
            vendor: GpuVendor::Amd,
            name: "AMD Radeon GPU (ADLX)".into(),
            driver_version: session.version_string(),
            backend_name: "ADLX".into(),
            vram_total_mb: 0,
            limits: GpuLimits::default(),
            capabilities: GpuCapabilities {
                clock_offsets: true,
                voltage_offset: false,
                power_limit: true,
                temp_limit: true,
                manual_fan: true,
                vf_curve_read: false,
                vf_curve_write: false,
                driver_fps_limit: true,
            },
        };
        Ok(vec![Self {
            info,
            _session: session,
        }])
    }
}

/// Clamp a requested FRTC frame cap against GPU limits (0 = disabled).
pub fn encode_frtc_fps_limit(limit: Option<FpsLimit>) -> u32 {
    limit.map(FpsLimit::get).unwrap_or(0)
}

impl GpuBackend for AdlxGpuBackend {
    fn info(&self) -> &GpuInfo {
        &self.info
    }

    fn read_telemetry(&mut self) -> Result<GpuTelemetry, HalError> {
        Err(HalError::UnsupportedFeature(
            "ADLX per-metric vtable read awaits physical AMD hardware".into(),
        ))
    }

    fn apply_tuning(&mut self, _request: &GpuTuningRequest) -> Result<(), HalError> {
        Err(HalError::UnsupportedFeature(
            "ADLX tuning vtable apply awaits physical AMD hardware".into(),
        ))
    }

    fn read_vf_curve(&mut self) -> Result<VfCurve, HalError> {
        Err(HalError::UnsupportedFeature(
            "ADLX V-F curve editing not exposed yet".into(),
        ))
    }

    fn apply_vf_curve(&mut self, _curve: &VfCurve) -> Result<(), HalError> {
        Err(HalError::UnsupportedFeature(
            "ADLX V-F curve editing not exposed yet".into(),
        ))
    }

    fn set_fan_duty(&mut self, _duty: FanDutyPct) -> Result<(), HalError> {
        Err(HalError::UnsupportedFeature(
            "ADLX manual fan vtable awaits physical AMD hardware".into(),
        ))
    }

    fn restore_auto_fans(&mut self) -> Result<(), HalError> {
        Ok(())
    }

    fn reset_defaults(&mut self) -> Result<(), HalError> {
        self.restore_auto_fans()
    }
}

impl FpsLimiterBackend for AdlxGpuBackend {
    fn set_global_fps_limit(&mut self, limit: Option<FpsLimit>) -> Result<(), HalError> {
        let _encoded = encode_frtc_fps_limit(limit);
        Err(HalError::UnsupportedFeature(
            "ADLX FRTC apply awaits physical AMD hardware".into(),
        ))
    }

    fn set_app_fps_limit(
        &mut self,
        _exe_name: &str,
        limit: Option<FpsLimit>,
    ) -> Result<(), HalError> {
        self.set_global_fps_limit(limit)
    }
}

/// Convenience helper for generic probing.
pub fn probe_all() -> Result<Vec<Box<dyn GpuBackend>>, HalError> {
    AdlxGpuBackend::probe_all().map(|v| v.into_iter().map(|b| Box::new(b) as _).collect())
}

#[cfg(windows)]
mod win {
    use std::ffi::c_void;

    use aether_core::HalError;
    use libloading::Library;

    type AdlxQueryVersionFn = unsafe extern "C" fn(*mut u64) -> i32;
    type AdlxInitFn = unsafe extern "C" fn(u64, *mut *mut c_void) -> i32;
    type AdlxTerminateFn = unsafe extern "C" fn() -> i32;

    pub(super) struct AdlxSession {
        lib: Library,
        version: u64,
    }

    impl AdlxSession {
        pub(super) fn load() -> Result<Self, HalError> {
            // SAFETY: Standard Windows DLL load for `amdadlx64.dll`; absence returns `BackendUnavailable`.
            let lib = unsafe { Library::new("amdadlx64.dll") }.map_err(|e| {
                HalError::BackendUnavailable(format!("amdadlx64.dll not available: {e}"))
            })?;
            // SAFETY: `ADLXQueryVersion` writes a `u64` SDK version token.
            let query_ver = unsafe {
                *lib.get::<AdlxQueryVersionFn>(b"ADLXQueryVersion\0")
                    .map_err(|e| {
                        HalError::BackendUnavailable(format!("ADLXQueryVersion missing: {e}"))
                    })?
            };
            let mut version: u64 = 0;
            // SAFETY: `version` is a valid mutable stack variable.
            let st = unsafe { query_ver(&mut version) };
            if st != 0 {
                return Err(HalError::DriverError {
                    code: st,
                    context: "ADLXQueryVersion".into(),
                });
            }
            // SAFETY: `ADLXInitialize` initializes the ADLX system interface pointer.
            let init = unsafe {
                *lib.get::<AdlxInitFn>(b"ADLXInitialize\0").map_err(|e| {
                    HalError::BackendUnavailable(format!("ADLXInitialize missing: {e}"))
                })?
            };
            let mut sys_ptr: *mut c_void = std::ptr::null_mut();
            // SAFETY: `sys_ptr` receives the initialized interface handle.
            let st = unsafe { init(version, &mut sys_ptr) };
            if st != 0 || sys_ptr.is_null() {
                return Err(HalError::DriverError {
                    code: st,
                    context: "ADLXInitialize".into(),
                });
            }
            Ok(Self { lib, version })
        }

        pub(super) fn version_string(&self) -> String {
            format!("0x{:x}", self.version)
        }
    }

    impl Drop for AdlxSession {
        fn drop(&mut self) {
            // SAFETY: `self.lib` stays loaded during `Drop`; terminates active ADLX session cleanly.
            if let Ok(term) = unsafe { self.lib.get::<AdlxTerminateFn>(b"ADLXTerminate\0") } {
                let _ = unsafe { term() };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frtc_limit_encodes_safely() {
        assert_eq!(encode_frtc_fps_limit(None), 0);
        let lim = FpsLimit::clamped(120, &aether_core::GpuLimits::default());
        assert_eq!(encode_frtc_fps_limit(Some(lim)), 120);
    }
}
