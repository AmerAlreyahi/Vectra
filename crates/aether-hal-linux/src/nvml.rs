//! Dynamic `libnvidia-ml.so.1` loader for NVIDIA GPUs on Linux.

use aether_core::{FanDutyPct, GpuInfo, GpuTelemetry, GpuTuningRequest, HalError, VfCurve};
use aether_hal_trait::GpuBackend;

/// Runtime-loaded NVML GPU backend (never links `libnvidia-ml.so` at compile time).
pub struct NvmlGpuBackend {
    info: GpuInfo,
    #[cfg(target_os = "linux")]
    session: linux::NvmlSession,
    #[cfg(target_os = "linux")]
    device: *mut std::ffi::c_void,
}

// SAFETY: NVML device handle is owned exclusively by this backend instance on one polling thread.
#[cfg(target_os = "linux")]
unsafe impl Send for NvmlGpuBackend {}

impl NvmlGpuBackend {
    #[cfg(not(target_os = "linux"))]
    pub fn probe_all() -> Result<Vec<Self>, HalError> {
        Err(HalError::BackendUnavailable(
            "Linux NVML is only available on Linux".into(),
        ))
    }

    #[cfg(target_os = "linux")]
    pub fn probe_all() -> Result<Vec<Self>, HalError> {
        let session = linux::NvmlSession::load()?;
        let count = session.device_count()?;
        let mut out = Vec::with_capacity(count as usize);
        for idx in 0..count {
            let dev = session.device_by_index(idx)?;
            let name = session
                .device_name(dev)
                .unwrap_or_else(|_| format!("NVIDIA GPU {idx}"));
            let info = GpuInfo {
                id: aether_core::GpuId(idx as usize),
                vendor: aether_core::GpuVendor::Nvidia,
                name,
                driver_version: "NVML".into(),
                backend_name: "NVML".into(),
                vram_total_mb: 0,
                limits: aether_core::GpuLimits::default(),
                capabilities: aether_core::GpuCapabilities::default(),
            };
            out.push(Self {
                info,
                session: session.clone(),
                device: dev,
            });
        }
        if out.is_empty() {
            return Err(HalError::BackendUnavailable(
                "NVML loaded but reported 0 devices".into(),
            ));
        }
        Ok(out)
    }
}

impl GpuBackend for NvmlGpuBackend {
    fn info(&self) -> &GpuInfo {
        &self.info
    }

    fn read_telemetry(&mut self) -> Result<GpuTelemetry, HalError> {
        #[cfg(target_os = "linux")]
        {
            self.session.read_telemetry(self.info.id, self.device)
        }
        #[cfg(not(target_os = "linux"))]
        {
            Err(HalError::BackendUnavailable(
                "Linux NVML is only available on Linux".into(),
            ))
        }
    }

    fn apply_tuning(&mut self, _request: &GpuTuningRequest) -> Result<(), HalError> {
        Err(HalError::UnsupportedFeature(
            "NVML tuning writes require root/nvidia-settings".into(),
        ))
    }

    fn read_vf_curve(&mut self) -> Result<VfCurve, HalError> {
        Err(HalError::UnsupportedFeature(
            "NVML V-F curve reads not supported".into(),
        ))
    }

    fn apply_vf_curve(&mut self, _curve: &VfCurve) -> Result<(), HalError> {
        Err(HalError::UnsupportedFeature(
            "NVML V-F curve writes not supported".into(),
        ))
    }

    fn set_fan_duty(&mut self, _duty: FanDutyPct) -> Result<(), HalError> {
        Err(HalError::PermissionDenied(
            "NVML manual fan control requires elevated privileges".into(),
        ))
    }

    fn restore_auto_fans(&mut self) -> Result<(), HalError> {
        Ok(())
    }

    fn reset_defaults(&mut self) -> Result<(), HalError> {
        Ok(())
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use std::ffi::{CStr, c_char, c_void};
    use std::sync::Arc;

    use aether_core::{GpuId, GpuTelemetry, HalError};
    use libloading::Library;

    type NvmlInitFn = unsafe extern "C" fn() -> i32;
    type NvmlShutdownFn = unsafe extern "C" fn() -> i32;
    type NvmlGetCountFn = unsafe extern "C" fn(*mut u32) -> i32;
    type NvmlGetHandleFn = unsafe extern "C" fn(u32, *mut *mut c_void) -> i32;
    type NvmlGetNameFn = unsafe extern "C" fn(*mut c_void, *mut c_char, u32) -> i32;
    type NvmlGetTempFn = unsafe extern "C" fn(*mut c_void, u32, *mut u32) -> i32;
    type NvmlGetClockFn = unsafe extern "C" fn(*mut c_void, u32, *mut u32) -> i32;
    type NvmlGetPowerFn = unsafe extern "C" fn(*mut c_void, *mut u32) -> i32;
    type NvmlGetFanFn = unsafe extern "C" fn(*mut c_void, *mut u32) -> i32;

    struct NvmlInner {
        lib: Library,
    }

    impl Drop for NvmlInner {
        fn drop(&mut self) {
            // SAFETY: `self.lib` stays loaded while calling `nvmlShutdown()`.
            if let Ok(shutdown) = unsafe { self.lib.get::<NvmlShutdownFn>(b"nvmlShutdown\0") } {
                let _ = unsafe { shutdown() };
            }
        }
    }

    #[derive(Clone)]
    pub(super) struct NvmlSession(Arc<NvmlInner>);

    impl NvmlSession {
        pub(super) fn load() -> Result<Self, HalError> {
            // SAFETY: Dynamically loads `libnvidia-ml.so.1`; absence is non-fatal.
            let lib = unsafe { Library::new("libnvidia-ml.so.1") }.map_err(|e| {
                HalError::BackendUnavailable(format!("libnvidia-ml.so.1 not available: {e}"))
            })?;
            // SAFETY: `nvmlInit_v2` takes no args and returns an `nvmlReturn_t` status code.
            let init = unsafe {
                *lib.get::<NvmlInitFn>(b"nvmlInit_v2\0").map_err(|e| {
                    HalError::BackendUnavailable(format!("nvmlInit_v2 missing: {e}"))
                })?
            };
            // SAFETY: Initializes the NVML runtime session.
            let st = unsafe { init() };
            if st != 0 {
                return Err(HalError::DriverError {
                    code: st,
                    context: "nvmlInit_v2".into(),
                });
            }
            Ok(Self(Arc::new(NvmlInner { lib })))
        }

        pub(super) fn device_count(&self) -> Result<u32, HalError> {
            // SAFETY: Symbol matches documented NVML signature.
            let func = unsafe {
                *self
                    .0
                    .lib
                    .get::<NvmlGetCountFn>(b"nvmlDeviceGetCount_v2\0")
                    .map_err(|e| HalError::UnsupportedFeature(e.to_string()))?
            };
            let mut count = 0u32;
            // SAFETY: `count` is a valid mutable stack integer.
            let st = unsafe { func(&mut count) };
            if st != 0 {
                return Err(HalError::DriverError {
                    code: st,
                    context: "nvmlDeviceGetCount_v2".into(),
                });
            }
            Ok(count)
        }

        pub(super) fn device_by_index(&self, idx: u32) -> Result<*mut c_void, HalError> {
            // SAFETY: Symbol matches documented NVML signature.
            let func = unsafe {
                *self
                    .0
                    .lib
                    .get::<NvmlGetHandleFn>(b"nvmlDeviceGetHandleByIndex_v2\0")
                    .map_err(|e| HalError::UnsupportedFeature(e.to_string()))?
            };
            let mut handle: *mut c_void = std::ptr::null_mut();
            // SAFETY: `handle` receives the NVML device handle pointer.
            let st = unsafe { func(idx, &mut handle) };
            if st != 0 || handle.is_null() {
                return Err(HalError::DriverError {
                    code: st,
                    context: "nvmlDeviceGetHandleByIndex_v2".into(),
                });
            }
            Ok(handle)
        }

        pub(super) fn device_name(&self, dev: *mut c_void) -> Result<String, HalError> {
            // SAFETY: Symbol matches documented NVML signature.
            let func = unsafe {
                *self
                    .0
                    .lib
                    .get::<NvmlGetNameFn>(b"nvmlDeviceGetName\0")
                    .map_err(|e| HalError::UnsupportedFeature(e.to_string()))?
            };
            let mut buf = [0_i8; 96];
            // SAFETY: `buf` holds 96 bytes matching the length passed to NVML.
            let st = unsafe { func(dev, buf.as_mut_ptr(), buf.len() as u32) };
            if st != 0 {
                return Err(HalError::DriverError {
                    code: st,
                    context: "nvmlDeviceGetName".into(),
                });
            }
            buf[95] = 0;
            // SAFETY: Last byte is guaranteed NUL.
            Ok(unsafe { CStr::from_ptr(buf.as_ptr()) }
                .to_string_lossy()
                .into_owned())
        }

        pub(super) fn read_telemetry(
            &self,
            id: GpuId,
            dev: *mut c_void,
        ) -> Result<GpuTelemetry, HalError> {
            let mut tel = GpuTelemetry {
                id,
                ..GpuTelemetry::default()
            };
            // SAFETY: Each NVML getter takes a valid `dev` handle and writable stack `u32`.
            unsafe {
                if let Ok(f) = self
                    .0
                    .lib
                    .get::<NvmlGetTempFn>(b"nvmlDeviceGetTemperature\0")
                {
                    let mut v = 0u32;
                    if f(dev, 0, &mut v) == 0 {
                        tel.temperature_c = v as f32;
                    }
                }
                if let Ok(f) = self
                    .0
                    .lib
                    .get::<NvmlGetClockFn>(b"nvmlDeviceGetClockInfo\0")
                {
                    let mut core = 0u32;
                    let mut mem = 0u32;
                    if f(dev, 0, &mut core) == 0 {
                        tel.core_clock_mhz = core;
                    }
                    if f(dev, 2, &mut mem) == 0 {
                        tel.mem_clock_mhz = mem;
                    }
                }
                if let Ok(f) = self
                    .0
                    .lib
                    .get::<NvmlGetPowerFn>(b"nvmlDeviceGetPowerUsage\0")
                {
                    let mut mw = 0u32;
                    if f(dev, &mut mw) == 0 {
                        tel.power_watts = (mw as f32) / 1000.0;
                    }
                }
                if let Ok(f) = self.0.lib.get::<NvmlGetFanFn>(b"nvmlDeviceGetFanSpeed\0") {
                    let mut pct = 0u32;
                    if f(dev, &mut pct) == 0 {
                        tel.fan_duty_pct = pct.min(100) as u8;
                    }
                }
            }
            Ok(tel)
        }
    }
}
