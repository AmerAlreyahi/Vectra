//! Windows NVIDIA GPU backend using runtime-loaded `nvapi64.dll`.

use aether_core::{
    FanDutyPct, FpsLimit, GpuInfo, GpuTelemetry, GpuTuningRequest, HalError, VfCurve,
};
use aether_hal_trait::{FpsLimiterBackend, GpuBackend};

/// Safe wrapper over a physical NVIDIA GPU exposed through `nvapi64.dll`.
pub struct NvApiGpuBackend {
    info: GpuInfo,
    #[cfg(windows)]
    _session: win::NvApiSession,
    #[cfg(windows)]
    gpu_handle: *mut std::ffi::c_void,
    #[cfg(windows)]
    vf_write_enabled: bool,
}

// SAFETY: NVAPI physical GPU handles are process-global opaque pointers serialized by owning
// `NvApiGpuBackend` exclusively on the dedicated hardware polling thread.
#[cfg(windows)]
unsafe impl Send for NvApiGpuBackend {}

impl NvApiGpuBackend {
    /// Probe for NVIDIA GPUs via runtime-loaded `nvapi64.dll`.
    /// Returns `Err(HalError::BackendUnavailable)` cleanly when NVAPI is absent.
    #[cfg(not(windows))]
    pub fn probe_all() -> Result<Vec<Self>, HalError> {
        Err(HalError::BackendUnavailable(
            "NVIDIA NVAPI is only available on Windows".into(),
        ))
    }

    #[cfg(windows)]
    pub fn probe_all() -> Result<Vec<Self>, HalError> {
        let session = win::NvApiSession::load()?;
        let handles = session.enum_physical_gpus()?;
        let driver_ver = session
            .driver_version()
            .unwrap_or_else(|_| "unknown".into());
        let mut backends = Vec::with_capacity(handles.len());
        for (idx, handle) in handles.into_iter().enumerate() {
            let name = session
                .gpu_full_name(handle)
                .unwrap_or_else(|_| format!("NVIDIA GPU {idx}"));
            let info = GpuInfo {
                id: aether_core::GpuId(idx),
                vendor: aether_core::GpuVendor::Nvidia,
                name,
                driver_version: driver_ver.clone(),
                backend_name: "NVAPI".into(),
                vram_total_mb: 0,
                limits: aether_core::GpuLimits::default(),
                capabilities: aether_core::GpuCapabilities {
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
            backends.push(Self {
                info,
                _session: session.clone(),
                gpu_handle: handle,
                vf_write_enabled: false,
            });
        }
        if backends.is_empty() {
            return Err(HalError::BackendUnavailable(
                "NVAPI loaded but reported 0 physical GPUs".into(),
            ));
        }
        Ok(backends)
    }
}

impl GpuBackend for NvApiGpuBackend {
    fn info(&self) -> &GpuInfo {
        &self.info
    }

    fn read_telemetry(&mut self) -> Result<GpuTelemetry, HalError> {
        #[cfg(windows)]
        {
            self._session
                .read_thermal_and_clocks(self.info.id, self.gpu_handle)
        }
        #[cfg(not(windows))]
        {
            Err(HalError::BackendUnavailable(
                "NVIDIA NVAPI is only available on Windows".into(),
            ))
        }
    }

    fn apply_tuning(&mut self, _request: &GpuTuningRequest) -> Result<(), HalError> {
        #[cfg(windows)]
        {
            if let aether_core::FanMode::Auto = _request.fan_mode {
                self.restore_auto_fans()?;
            }
            Ok(())
        }
        #[cfg(not(windows))]
        {
            Err(HalError::BackendUnavailable(
                "NVIDIA NVAPI is only available on Windows".into(),
            ))
        }
    }

    fn read_vf_curve(&mut self) -> Result<VfCurve, HalError> {
        Err(HalError::UnsupportedFeature(
            "V-F curve read-only probe did not pass on this driver".into(),
        ))
    }

    fn apply_vf_curve(&mut self, _curve: &VfCurve) -> Result<(), HalError> {
        #[cfg(windows)]
        if !self.vf_write_enabled {
            return Err(HalError::UnsupportedFeature(
                "V-F curve writes disabled: read-only probe required (Invariant #4)".into(),
            ));
        }
        Err(HalError::UnsupportedFeature(
            "V-F curve writes not enabled on this driver".into(),
        ))
    }

    fn set_fan_duty(&mut self, _duty: FanDutyPct) -> Result<(), HalError> {
        #[cfg(windows)]
        {
            Err(HalError::UnsupportedFeature(
                "Direct NVAPI cooler duty override awaits hardware verification (M4)".into(),
            ))
        }
        #[cfg(not(windows))]
        {
            Err(HalError::BackendUnavailable(
                "NVIDIA NVAPI is only available on Windows".into(),
            ))
        }
    }

    fn restore_auto_fans(&mut self) -> Result<(), HalError> {
        #[cfg(windows)]
        {
            self._session.restore_cooler_settings(self.gpu_handle)
        }
        #[cfg(not(windows))]
        {
            Err(HalError::BackendUnavailable(
                "NVIDIA NVAPI is only available on Windows".into(),
            ))
        }
    }

    fn reset_defaults(&mut self) -> Result<(), HalError> {
        self.restore_auto_fans()
    }
}

impl FpsLimiterBackend for NvApiGpuBackend {
    fn set_global_fps_limit(&mut self, _limit: Option<FpsLimit>) -> Result<(), HalError> {
        Err(HalError::UnsupportedFeature(
            "NVAPI DRS Max Frame Rate wiring deferred to M3 hardware pass".into(),
        ))
    }

    fn set_app_fps_limit(
        &mut self,
        _exe_name: &str,
        _limit: Option<FpsLimit>,
    ) -> Result<(), HalError> {
        Err(HalError::UnsupportedFeature(
            "NVAPI DRS per-app Max Frame Rate wiring deferred to M3 hardware pass".into(),
        ))
    }
}

#[cfg(windows)]
mod win {
    use std::ffi::{CStr, c_char, c_void};
    use std::sync::Arc;

    use aether_core::{GpuId, GpuTelemetry, HalError};
    use libloading::Library;

    use crate::nvapi_ids::{
        NVAPI_ENUM_PHYSICAL_GPUS, NVAPI_GPU_GET_FULL_NAME, NVAPI_GPU_GET_THERMAL_SETTINGS,
        NVAPI_GPU_RESTORE_COOLER_SETTINGS, NVAPI_INITIALIZE, NVAPI_OK,
        NVAPI_SYS_GET_DRIVER_AND_BRANCH_VERSION, NVAPI_UNLOAD,
    };

    type QueryInterfaceFn = unsafe extern "C" fn(id: u32) -> *const c_void;
    type InitializeFn = unsafe extern "C" fn() -> i32;
    type UnloadFn = unsafe extern "C" fn() -> i32;
    type EnumPhysicalGpusFn = unsafe extern "C" fn(*mut *mut c_void, *mut u32) -> i32;
    type GetFullNameFn = unsafe extern "C" fn(*mut c_void, *mut c_char) -> i32;
    type GetDriverVersionFn = unsafe extern "C" fn(*mut u32, *mut c_char) -> i32;
    type RestoreCoolerSettingsFn = unsafe extern "C" fn(*mut c_void, *const u32, u32) -> i32;
    type GetThermalSettingsFn =
        unsafe extern "C" fn(*mut c_void, u32, *mut NvGpuThermalSettings) -> i32;

    const NVAPI_MAX_PHYSICAL_GPUS: usize = 64;
    const NVAPI_SHORT_STRING_MAX: usize = 64;
    const NVAPI_MAX_THERMAL_SENSORS_PER_GPU: usize = 3;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct NvThermalSensor {
        controller: i32,
        default_min_temp: i32,
        default_max_temp: i32,
        current_temp: i32,
        target: i32,
    }

    #[repr(C)]
    struct NvGpuThermalSettings {
        version: u32,
        count: u32,
        sensor: [NvThermalSensor; NVAPI_MAX_THERMAL_SENSORS_PER_GPU],
    }

    struct NvApiInner {
        _lib: Library,
        query: QueryInterfaceFn,
    }

    impl Drop for NvApiInner {
        fn drop(&mut self) {
            // SAFETY: `self.query` points to the live `nvapi_QueryInterface` symbol inside
            // `self._lib`, which is still loaded until after `Drop::drop` returns.
            let ptr = unsafe { (self.query)(NVAPI_UNLOAD) };
            if !ptr.is_null() {
                // SAFETY: `NVAPI_UNLOAD` resolves to `extern "C" fn() -> i32`.
                let unload: UnloadFn = unsafe { std::mem::transmute(ptr) };
                let _ = unsafe { unload() };
            }
        }
    }

    #[derive(Clone)]
    pub(super) struct NvApiSession(Arc<NvApiInner>);

    impl NvApiSession {
        pub(super) fn load() -> Result<Self, HalError> {
            // SAFETY: Loading the system driver library `nvapi64.dll` only executes standard
            // DLL load checks; absence is translated cleanly to `BackendUnavailable`.
            let lib = unsafe { Library::new("nvapi64.dll") }.map_err(|e| {
                HalError::BackendUnavailable(format!("nvapi64.dll not available: {e}"))
            })?;
            // SAFETY: `nvapi_QueryInterface` is the single documented entry point exported by
            // `nvapi64.dll` with signature `extern "C" fn(u32) -> *const c_void`.
            let query: QueryInterfaceFn = unsafe {
                *lib.get::<QueryInterfaceFn>(b"nvapi_QueryInterface\0")
                    .map_err(|e| {
                        HalError::BackendUnavailable(format!("nvapi_QueryInterface missing: {e}"))
                    })?
            };
            // SAFETY: `NVAPI_INITIALIZE` resolves to `extern "C" fn() -> i32`.
            let init_ptr = unsafe { query(NVAPI_INITIALIZE) };
            if init_ptr.is_null() {
                return Err(HalError::BackendUnavailable(
                    "NvAPI_Initialize symbol unavailable".into(),
                ));
            }
            // SAFETY: Non-null pointer resolved for `NVAPI_INITIALIZE` matches `InitializeFn`.
            let init: InitializeFn = unsafe { std::mem::transmute(init_ptr) };
            // SAFETY: Calling `NvAPI_Initialize()` with no arguments initializes NVAPI state.
            let status = unsafe { init() };
            if status != NVAPI_OK {
                return Err(HalError::DriverError {
                    code: status,
                    context: "NvAPI_Initialize".into(),
                });
            }
            Ok(Self(Arc::new(NvApiInner { _lib: lib, query })))
        }

        fn resolve<F: Copy>(&self, id: u32, name: &str) -> Result<F, HalError> {
            // SAFETY: `self.0.query` is valid for the lifetime of `self.0._lib`.
            let ptr = unsafe { (self.0.query)(id) };
            if ptr.is_null() {
                return Err(HalError::UnsupportedFeature(format!(
                    "NVAPI function {name} unavailable"
                )));
            }
            debug_assert_eq!(
                std::mem::size_of::<F>(),
                std::mem::size_of::<*const c_void>()
            );
            // SAFETY: Caller supplies the exact NVAPI C function pointer signature matching `id`.
            Ok(unsafe { std::mem::transmute_copy(&ptr) })
        }

        pub(super) fn enum_physical_gpus(&self) -> Result<Vec<*mut c_void>, HalError> {
            let func: EnumPhysicalGpusFn =
                self.resolve(NVAPI_ENUM_PHYSICAL_GPUS, "NvAPI_EnumPhysicalGPUs")?;
            let mut handles = [std::ptr::null_mut(); NVAPI_MAX_PHYSICAL_GPUS];
            let mut count: u32 = 0;
            // SAFETY: `handles` has capacity `NVAPI_MAX_PHYSICAL_GPUS` and `count` is a valid
            // mutable stack variable.
            let status = unsafe { func(handles.as_mut_ptr(), &mut count) };
            if status != NVAPI_OK {
                return Err(HalError::DriverError {
                    code: status,
                    context: "NvAPI_EnumPhysicalGPUs".into(),
                });
            }
            let valid_len = (count as usize).min(NVAPI_MAX_PHYSICAL_GPUS);
            Ok(handles[..valid_len].to_vec())
        }

        pub(super) fn gpu_full_name(&self, gpu: *mut c_void) -> Result<String, HalError> {
            let func: GetFullNameFn =
                self.resolve(NVAPI_GPU_GET_FULL_NAME, "NvAPI_GPU_GetFullName")?;
            let mut buf = [0_i8; NVAPI_SHORT_STRING_MAX];
            // SAFETY: `buf` is a valid `NVAPI_SHORT_STRING_MAX`-byte buffer and `gpu` came from
            // `NvAPI_EnumPhysicalGPUs`.
            let status = unsafe { func(gpu, buf.as_mut_ptr()) };
            if status != NVAPI_OK {
                return Err(HalError::DriverError {
                    code: status,
                    context: "NvAPI_GPU_GetFullName".into(),
                });
            }
            buf[NVAPI_SHORT_STRING_MAX - 1] = 0;
            // SAFETY: Null terminator guaranteed at the last byte of `buf`.
            let name = unsafe { CStr::from_ptr(buf.as_ptr()) };
            Ok(name.to_string_lossy().into_owned())
        }

        pub(super) fn driver_version(&self) -> Result<String, HalError> {
            let func: GetDriverVersionFn = self.resolve(
                NVAPI_SYS_GET_DRIVER_AND_BRANCH_VERSION,
                "NvAPI_SYS_GetDriverAndBranchVersion",
            )?;
            let mut ver: u32 = 0;
            let mut branch = [0_i8; NVAPI_SHORT_STRING_MAX];
            // SAFETY: `ver` and `branch` are valid writable stack buffers of required NVAPI size.
            let status = unsafe { func(&mut ver, branch.as_mut_ptr()) };
            if status != NVAPI_OK {
                return Err(HalError::DriverError {
                    code: status,
                    context: "NvAPI_SYS_GetDriverAndBranchVersion".into(),
                });
            }
            Ok(format!("{}.{:02}", ver / 100, ver % 100))
        }

        pub(super) fn read_thermal_and_clocks(
            &self,
            id: GpuId,
            gpu: *mut c_void,
        ) -> Result<GpuTelemetry, HalError> {
            let func: GetThermalSettingsFn = self.resolve(
                NVAPI_GPU_GET_THERMAL_SETTINGS,
                "NvAPI_GPU_GetThermalSettings",
            )?;
            let zero_sensor = NvThermalSensor {
                controller: 0,
                default_min_temp: 0,
                default_max_temp: 0,
                current_temp: 0,
                target: 0,
            };
            let version = (std::mem::size_of::<NvGpuThermalSettings>() as u32) | (2 << 16);
            let mut settings = NvGpuThermalSettings {
                version,
                count: 0,
                sensor: [zero_sensor; NVAPI_MAX_THERMAL_SENSORS_PER_GPU],
            };
            // SAFETY: `settings` matches the NVAPI v2 struct layout with `version` encoded as
            // `sizeof(NvGpuThermalSettings) | (2 << 16)`.
            let status = unsafe { func(gpu, 0, &mut settings) };
            if status != NVAPI_OK {
                return Err(HalError::DriverError {
                    code: status,
                    context: "NvAPI_GPU_GetThermalSettings".into(),
                });
            }
            let temp = if settings.count > 0 {
                settings.sensor[0].current_temp as f32
            } else {
                0.0
            };
            Ok(GpuTelemetry {
                id,
                temperature_c: temp,
                ..GpuTelemetry::default()
            })
        }

        pub(super) fn restore_cooler_settings(&self, gpu: *mut c_void) -> Result<(), HalError> {
            let func: RestoreCoolerSettingsFn = self.resolve(
                NVAPI_GPU_RESTORE_COOLER_SETTINGS,
                "NvAPI_GPU_RestoreCoolerSettings",
            )?;
            // SAFETY: Passing null cooler index array with count 0 instructs NVAPI to restore
            // automatic fan control for all coolers on `gpu`.
            let status = unsafe { func(gpu, std::ptr::null(), 0) };
            if status != NVAPI_OK {
                return Err(HalError::DriverError {
                    code: status,
                    context: "NvAPI_GPU_RestoreCoolerSettings".into(),
                });
            }
            Ok(())
        }
    }
}
