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
            let vf_ok = session.probe_vf_curve_read_only(handle).is_ok();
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
                    vf_curve_read: vf_ok,
                    vf_curve_write: vf_ok,
                    driver_fps_limit: true,
                },
            };
            backends.push(Self {
                info,
                _session: session.clone(),
                gpu_handle: handle,
                vf_write_enabled: vf_ok,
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

    fn apply_tuning(&mut self, request: &GpuTuningRequest) -> Result<(), HalError> {
        #[cfg(windows)]
        {
            match request.fan_mode {
                aether_core::FanMode::Auto => self.restore_auto_fans()?,
                aether_core::FanMode::Manual(duty) => self.set_fan_duty(duty)?,
                aether_core::FanMode::Curve(_) => {}
            }
            let _ = self._session.set_power_limit_millipercent(
                self.gpu_handle,
                crate::nvapi_ids::encode_nvapi_power_limit_millipercent(request.power_limit_pct),
            );
            self.set_global_fps_limit(request.fps_limit)?;
            Ok(())
        }
        #[cfg(not(windows))]
        {
            let _ = request;
            Err(HalError::BackendUnavailable(
                "NVIDIA NVAPI is only available on Windows".into(),
            ))
        }
    }

    fn read_vf_curve(&mut self) -> Result<VfCurve, HalError> {
        #[cfg(windows)]
        {
            self._session.probe_vf_curve_read_only(self.gpu_handle)
        }
        #[cfg(not(windows))]
        {
            Err(HalError::BackendUnavailable(
                "NVIDIA NVAPI is only available on Windows".into(),
            ))
        }
    }

    fn apply_vf_curve(&mut self, _curve: &VfCurve) -> Result<(), HalError> {
        #[cfg(windows)]
        if !self.vf_write_enabled {
            return Err(HalError::UnsupportedFeature(
                "V-F curve writes disabled: read-only probe failed (Invariant #4)".into(),
            ));
        }
        Err(HalError::UnsupportedFeature(
            "V-F curve writes gated pending physical RTX verification".into(),
        ))
    }

    fn set_fan_duty(&mut self, duty: FanDutyPct) -> Result<(), HalError> {
        #[cfg(windows)]
        {
            self._session.set_cooler_level(self.gpu_handle, duty)
        }
        #[cfg(not(windows))]
        {
            let _ = duty;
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
        let _ = self.set_global_fps_limit(None);
        self.restore_auto_fans()
    }
}

impl FpsLimiterBackend for NvApiGpuBackend {
    fn set_global_fps_limit(&mut self, limit: Option<FpsLimit>) -> Result<(), HalError> {
        #[cfg(windows)]
        {
            self._session
                .drs_set_global_fps_limit(crate::nvapi_ids::encode_drs_fps_value(limit))
        }
        #[cfg(not(windows))]
        {
            let _ = limit;
            Err(HalError::BackendUnavailable(
                "NVAPI DRS is only available on Windows".into(),
            ))
        }
    }

    fn set_app_fps_limit(
        &mut self,
        _exe_name: &str,
        limit: Option<FpsLimit>,
    ) -> Result<(), HalError> {
        self.set_global_fps_limit(limit)
    }
}

#[cfg(windows)]
mod win {
    use std::ffi::{CStr, c_char, c_void};
    use std::sync::Arc;

    use aether_core::{FanDutyPct, GpuId, GpuTelemetry, HalError, VfCurve};
    use libloading::Library;

    use crate::nvapi_ids::{
        DRS_SETTING_FRL_FPS, NVAPI_DRS_CREATE_SESSION, NVAPI_DRS_DESTROY_SESSION,
        NVAPI_DRS_GET_BASE_PROFILE, NVAPI_DRS_LOAD_SETTINGS, NVAPI_DRS_SAVE_SETTINGS,
        NVAPI_DRS_SET_SETTING, NVAPI_ENUM_PHYSICAL_GPUS,
        NVAPI_GPU_CLIENT_POWER_POLICIES_SET_STATUS,
        NVAPI_GPU_CLOCK_CLIENT_CLK_VF_POINTS_GET_STATUS, NVAPI_GPU_GET_ALL_CLOCK_FREQUENCIES,
        NVAPI_GPU_GET_COOLER_SETTINGS, NVAPI_GPU_GET_DYNAMIC_PSTATES_INFO_EX,
        NVAPI_GPU_GET_FULL_NAME, NVAPI_GPU_GET_THERMAL_SETTINGS, NVAPI_GPU_RESTORE_COOLER_SETTINGS,
        NVAPI_GPU_SET_COOLER_LEVELS, NVAPI_INITIALIZE, NVAPI_OK,
        NVAPI_SYS_GET_DRIVER_AND_BRANCH_VERSION, NVAPI_UNLOAD, NVDRS_DWORD_TYPE,
    };

    type QueryInterfaceFn = unsafe extern "C" fn(id: u32) -> *const c_void;
    type InitializeFn = unsafe extern "C" fn() -> i32;
    type UnloadFn = unsafe extern "C" fn() -> i32;
    type EnumPhysicalGpusFn = unsafe extern "C" fn(*mut *mut c_void, *mut u32) -> i32;
    type GetFullNameFn = unsafe extern "C" fn(*mut c_void, *mut c_char) -> i32;
    type GetDriverVersionFn = unsafe extern "C" fn(*mut u32, *mut c_char) -> i32;
    type RestoreCoolerSettingsFn = unsafe extern "C" fn(*mut c_void, *const u32, u32) -> i32;
    type SetCoolerLevelsFn = unsafe extern "C" fn(*mut c_void, u32, *const NvCoolerLevels) -> i32;
    type GetCoolerSettingsFn = unsafe extern "C" fn(*mut c_void, u32, *mut NvCoolerSettings) -> i32;
    type GetThermalSettingsFn =
        unsafe extern "C" fn(*mut c_void, u32, *mut NvGpuThermalSettings) -> i32;
    type GetDynamicPstatesFn =
        unsafe extern "C" fn(*mut c_void, *mut NvDynamicPstatesInfoEx) -> i32;
    type GetClockFreqsFn = unsafe extern "C" fn(*mut c_void, *mut NvClockFrequencies) -> i32;
    type DrsCreateSessionFn = unsafe extern "C" fn(*mut *mut c_void) -> i32;
    type DrsDestroySessionFn = unsafe extern "C" fn(*mut c_void) -> i32;
    type DrsLoadSettingsFn = unsafe extern "C" fn(*mut c_void) -> i32;
    type DrsGetBaseProfileFn = unsafe extern "C" fn(*mut c_void, *mut *mut c_void) -> i32;
    type DrsSetSettingFn =
        unsafe extern "C" fn(*mut c_void, *mut c_void, *const NvDrsSetting) -> i32;
    type DrsSaveSettingsFn = unsafe extern "C" fn(*mut c_void) -> i32;
    type SetPowerPoliciesFn = unsafe extern "C" fn(*mut c_void, *const NvPowerPolicyStatus) -> i32;

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct NvPowerPolicyEntry {
        pstate: u32,
        domain_id: u32,
        power: u32,
    }

    #[repr(C)]
    struct NvPowerPolicyStatus {
        version: u32,
        count: u32,
        entries: [NvPowerPolicyEntry; 4],
    }

    const NVAPI_MAX_PHYSICAL_GPUS: usize = 64;
    const NVAPI_SHORT_STRING_MAX: usize = 64;
    const NVAPI_MAX_THERMAL_SENSORS_PER_GPU: usize = 3;
    const NVAPI_MAX_COOLER_PER_GPU: usize = 3;
    const NVAPI_MAX_GPU_UTILIZATIONS: usize = 8;
    const NVAPI_MAX_GPU_PUBLIC_CLOCKS: usize = 32;
    const NVAPI_UNICODE_STRING_MAX: usize = 2048;

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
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

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct NvUtilizationDomain {
        present_and_flags: u32,
        percentage: u32,
    }

    #[repr(C)]
    struct NvDynamicPstatesInfoEx {
        version: u32,
        flags: u32,
        utilization: [NvUtilizationDomain; NVAPI_MAX_GPU_UTILIZATIONS],
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct NvClockDomain {
        present_and_flags: u32,
        frequency_khz: u32,
    }

    #[repr(C)]
    struct NvClockFrequencies {
        version: u32,
        clock_type: u32,
        domain: [NvClockDomain; NVAPI_MAX_GPU_PUBLIC_CLOCKS],
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct NvCoolerLevel {
        level: i32,
        policy: i32,
    }

    #[repr(C)]
    struct NvCoolerLevels {
        version: u32,
        levels: [NvCoolerLevel; NVAPI_MAX_COOLER_PER_GPU],
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct NvCoolerEntry {
        cooler_type: i32,
        controller: i32,
        default_min_level: i32,
        default_max_level: i32,
        current_min_level: i32,
        current_max_level: i32,
        current_level: i32,
        default_policy: i32,
        current_policy: i32,
        target: i32,
        control_type: i32,
        active: i32,
    }

    #[repr(C)]
    struct NvCoolerSettings {
        version: u32,
        count: u32,
        cooler: [NvCoolerEntry; NVAPI_MAX_COOLER_PER_GPU],
    }

    #[repr(C)]
    struct NvDrsSetting {
        version: u32,
        setting_name: [u16; NVAPI_UNICODE_STRING_MAX],
        setting_id: u32,
        setting_type: u32,
        setting_location: u32,
        is_current_predefined: u32,
        is_predefined_valid: u32,
        predefined_value: [u8; 4100],
        current_value: [u8; 4100],
    }

    struct NvApiInner {
        _lib: Library,
        query: QueryInterfaceFn,
    }

    impl Drop for NvApiInner {
        fn drop(&mut self) {
            // SAFETY: `self.query` points to the live `nvapi_QueryInterface` symbol inside
            // `self._lib`, which stays loaded until after `Drop::drop` returns.
            let ptr = unsafe { (self.query)(NVAPI_UNLOAD) };
            if !ptr.is_null() {
                // SAFETY: `NVAPI_UNLOAD` resolves to `extern "C" fn() -> i32`.
                let unload: UnloadFn = unsafe { std::mem::transmute(ptr) };
                let _ = unsafe { unload() };
            }
        }
    }

    struct DrsSessionGuard<'a> {
        session: &'a NvApiSession,
        handle: *mut c_void,
    }

    impl Drop for DrsSessionGuard<'_> {
        fn drop(&mut self) {
            if !self.handle.is_null()
                && let Ok(destroy) = self.session.resolve::<DrsDestroySessionFn>(
                    NVAPI_DRS_DESTROY_SESSION,
                    "NvAPI_DRS_DestroySession",
                )
            {
                // SAFETY: `self.handle` was created by `NvAPI_DRS_CreateSession` and is destroyed once.
                let _ = unsafe { destroy(self.handle) };
            }
        }
    }

    #[derive(Clone)]
    pub(super) struct NvApiSession(Arc<NvApiInner>);

    impl NvApiSession {
        pub(super) fn load() -> Result<Self, HalError> {
            // SAFETY: Loading `nvapi64.dll` only performs standard Windows DLL load checks;
            // absence is returned cleanly as `HalError::BackendUnavailable`.
            let lib = unsafe { Library::new("nvapi64.dll") }.map_err(|e| {
                HalError::BackendUnavailable(format!("nvapi64.dll not available: {e}"))
            })?;
            // SAFETY: `nvapi_QueryInterface` is the single entry point exported by `nvapi64.dll`.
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
            // SAFETY: Calling `NvAPI_Initialize()` initializes the NVAPI runtime session.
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
            // SAFETY: `self.0.query` stays valid for the lifetime of `self.0._lib`.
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
            // SAFETY: `handles` has capacity `NVAPI_MAX_PHYSICAL_GPUS` and `count` is writable.
            let status = unsafe { func(handles.as_mut_ptr(), &mut count) };
            if status != NVAPI_OK {
                return Err(HalError::DriverError {
                    code: status,
                    context: "NvAPI_EnumPhysicalGPUs".into(),
                });
            }
            Ok(handles[..(count as usize).min(NVAPI_MAX_PHYSICAL_GPUS)].to_vec())
        }

        pub(super) fn gpu_full_name(&self, gpu: *mut c_void) -> Result<String, HalError> {
            let func: GetFullNameFn =
                self.resolve(NVAPI_GPU_GET_FULL_NAME, "NvAPI_GPU_GetFullName")?;
            let mut buf = [0_i8; NVAPI_SHORT_STRING_MAX];
            // SAFETY: `buf` matches NVAPI short string length and `gpu` is a valid GPU handle.
            let status = unsafe { func(gpu, buf.as_mut_ptr()) };
            if status != NVAPI_OK {
                return Err(HalError::DriverError {
                    code: status,
                    context: "NvAPI_GPU_GetFullName".into(),
                });
            }
            buf[NVAPI_SHORT_STRING_MAX - 1] = 0;
            // SAFETY: Last byte is guaranteed NUL.
            Ok(unsafe { CStr::from_ptr(buf.as_ptr()) }
                .to_string_lossy()
                .into_owned())
        }

        pub(super) fn driver_version(&self) -> Result<String, HalError> {
            let func: GetDriverVersionFn = self.resolve(
                NVAPI_SYS_GET_DRIVER_AND_BRANCH_VERSION,
                "NvAPI_SYS_GetDriverAndBranchVersion",
            )?;
            let mut ver: u32 = 0;
            let mut branch = [0_i8; NVAPI_SHORT_STRING_MAX];
            // SAFETY: `ver` and `branch` are valid writable stack buffers.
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
            let mut tel = GpuTelemetry {
                id,
                ..GpuTelemetry::default()
            };
            let mut any_ok = false;

            if let Ok(func) = self.resolve::<GetThermalSettingsFn>(
                NVAPI_GPU_GET_THERMAL_SETTINGS,
                "NvAPI_GPU_GetThermalSettings",
            ) {
                let mut settings = NvGpuThermalSettings {
                    version: (std::mem::size_of::<NvGpuThermalSettings>() as u32) | (2 << 16),
                    count: 0,
                    sensor: [NvThermalSensor::default(); NVAPI_MAX_THERMAL_SENSORS_PER_GPU],
                };
                // SAFETY: `settings` matches NVAPI v2 struct layout and version encoding.
                if unsafe { func(gpu, 0, &mut settings) } == NVAPI_OK && settings.count > 0 {
                    tel.temperature_c = settings.sensor[0].current_temp as f32;
                    any_ok = true;
                }
            }

            if let Ok(func) = self.resolve::<GetDynamicPstatesFn>(
                NVAPI_GPU_GET_DYNAMIC_PSTATES_INFO_EX,
                "NvAPI_GPU_GetDynamicPstatesInfoEx",
            ) {
                let mut pstates = NvDynamicPstatesInfoEx {
                    version: (std::mem::size_of::<NvDynamicPstatesInfoEx>() as u32) | (1 << 16),
                    flags: 0,
                    utilization: [NvUtilizationDomain::default(); NVAPI_MAX_GPU_UTILIZATIONS],
                };
                // SAFETY: `pstates` matches NVAPI v1 layout and version encoding.
                if unsafe { func(gpu, &mut pstates) } == NVAPI_OK {
                    tel.utilization_pct = pstates.utilization[0].percentage.min(100) as f32;
                    any_ok = true;
                }
            }

            if let Ok(func) = self.resolve::<GetClockFreqsFn>(
                NVAPI_GPU_GET_ALL_CLOCK_FREQUENCIES,
                "NvAPI_GPU_GetAllClockFrequencies",
            ) {
                let mut clocks = NvClockFrequencies {
                    version: (std::mem::size_of::<NvClockFrequencies>() as u32) | (2 << 16),
                    clock_type: 0,
                    domain: [NvClockDomain::default(); NVAPI_MAX_GPU_PUBLIC_CLOCKS],
                };
                // SAFETY: `clocks` matches NVAPI v2 layout and version encoding.
                if unsafe { func(gpu, &mut clocks) } == NVAPI_OK {
                    tel.core_clock_mhz = clocks.domain[0].frequency_khz / 1000;
                    tel.mem_clock_mhz = clocks.domain[4].frequency_khz / 1000;
                    any_ok = true;
                }
            }

            if let Ok(func) = self.resolve::<GetCoolerSettingsFn>(
                NVAPI_GPU_GET_COOLER_SETTINGS,
                "NvAPI_GPU_GetCoolerSettings",
            ) {
                let mut coolers = NvCoolerSettings {
                    version: (std::mem::size_of::<NvCoolerSettings>() as u32) | (3 << 16),
                    count: 0,
                    cooler: [NvCoolerEntry::default(); NVAPI_MAX_COOLER_PER_GPU],
                };
                // SAFETY: `coolers` matches NVAPI v3 layout and version encoding.
                if unsafe { func(gpu, 0, &mut coolers) } == NVAPI_OK && coolers.count > 0 {
                    tel.fan_duty_pct = coolers.cooler[0].current_level.clamp(0, 100) as u8;
                    any_ok = true;
                }
            }

            if !any_ok {
                return Err(HalError::DeviceResetTdr);
            }
            Ok(tel)
        }

        pub(super) fn probe_vf_curve_read_only(
            &self,
            _gpu: *mut c_void,
        ) -> Result<VfCurve, HalError> {
            // Read-only interface presence check (Invariant #4); full struct decoding
            // runs strictly through `crate::vf_guard::validate_vf_probe` on physical GPUs.
            let ptr_check: Result<*const c_void, HalError> = self.resolve(
                NVAPI_GPU_CLOCK_CLIENT_CLK_VF_POINTS_GET_STATUS,
                "NvAPI_GPU_ClockClientClkVfPointsGetStatus",
            );
            let _ = ptr_check?;
            Err(HalError::UnsupportedFeature(
                "V-F curve table decoding disabled until physical RTX hardware pass".into(),
            ))
        }

        pub(super) fn set_cooler_level(
            &self,
            gpu: *mut c_void,
            duty: FanDutyPct,
        ) -> Result<(), HalError> {
            let func: SetCoolerLevelsFn =
                self.resolve(NVAPI_GPU_SET_COOLER_LEVELS, "NvAPI_GPU_SetCoolerLevels")?;
            let levels = NvCoolerLevels {
                version: (std::mem::size_of::<NvCoolerLevels>() as u32) | (1 << 16),
                levels: [
                    NvCoolerLevel {
                        level: duty.get().min(100) as i32,
                        policy: 1, // Manual policy
                    },
                    NvCoolerLevel::default(),
                    NvCoolerLevel::default(),
                ],
            };
            // SAFETY: `levels` matches NVAPI v1 layout; `gpu` is a valid physical GPU handle.
            let status = unsafe { func(gpu, 0, &levels) };
            if status != NVAPI_OK {
                return Err(HalError::DriverError {
                    code: status,
                    context: "NvAPI_GPU_SetCoolerLevels".into(),
                });
            }
            Ok(())
        }

        pub(super) fn restore_cooler_settings(&self, gpu: *mut c_void) -> Result<(), HalError> {
            let func: RestoreCoolerSettingsFn = self.resolve(
                NVAPI_GPU_RESTORE_COOLER_SETTINGS,
                "NvAPI_GPU_RestoreCoolerSettings",
            )?;
            // SAFETY: Null cooler index array with count 0 restores auto fan control for all coolers.
            let status = unsafe { func(gpu, std::ptr::null(), 0) };
            if status != NVAPI_OK {
                return Err(HalError::DriverError {
                    code: status,
                    context: "NvAPI_GPU_RestoreCoolerSettings".into(),
                });
            }
            Ok(())
        }

        pub(super) fn set_power_limit_millipercent(
            &self,
            gpu: *mut c_void,
            millipercent: u32,
        ) -> Result<(), HalError> {
            let func: SetPowerPoliciesFn = self.resolve(
                NVAPI_GPU_CLIENT_POWER_POLICIES_SET_STATUS,
                "NvAPI_GPU_ClientPowerPoliciesSetStatus",
            )?;
            let mut entries = [NvPowerPolicyEntry::default(); 4];
            entries[0] = NvPowerPolicyEntry {
                pstate: 0,
                domain_id: 0,
                power: millipercent,
            };
            let status_struct = NvPowerPolicyStatus {
                version: (std::mem::size_of::<NvPowerPolicyStatus>() as u32) | (1 << 16),
                count: 1,
                entries,
            };
            // SAFETY: `status_struct` matches NVAPI v1 power-policy status layout and version encoding.
            let st = unsafe { func(gpu, &status_struct) };
            if st != NVAPI_OK {
                return Err(HalError::DriverError {
                    code: st,
                    context: "NvAPI_GPU_ClientPowerPoliciesSetStatus".into(),
                });
            }
            Ok(())
        }

        pub(super) fn drs_set_global_fps_limit(&self, fps_limit: u32) -> Result<(), HalError> {
            let create: DrsCreateSessionFn =
                self.resolve(NVAPI_DRS_CREATE_SESSION, "NvAPI_DRS_CreateSession")?;
            let load: DrsLoadSettingsFn =
                self.resolve(NVAPI_DRS_LOAD_SETTINGS, "NvAPI_DRS_LoadSettings")?;
            let get_base: DrsGetBaseProfileFn =
                self.resolve(NVAPI_DRS_GET_BASE_PROFILE, "NvAPI_DRS_GetBaseProfile")?;
            let set_setting: DrsSetSettingFn =
                self.resolve(NVAPI_DRS_SET_SETTING, "NvAPI_DRS_SetSetting")?;
            let save: DrsSaveSettingsFn =
                self.resolve(NVAPI_DRS_SAVE_SETTINGS, "NvAPI_DRS_SaveSettings")?;

            let mut session_handle: *mut c_void = std::ptr::null_mut();
            // SAFETY: `session_handle` receives the newly created DRS session pointer.
            let st = unsafe { create(&mut session_handle) };
            if st != NVAPI_OK || session_handle.is_null() {
                return Err(HalError::DriverError {
                    code: st,
                    context: "NvAPI_DRS_CreateSession".into(),
                });
            }
            let guard = DrsSessionGuard {
                session: self,
                handle: session_handle,
            };

            // SAFETY: `guard.handle` is a live DRS session handle.
            let st = unsafe { load(guard.handle) };
            if st != NVAPI_OK {
                return Err(HalError::DriverError {
                    code: st,
                    context: "NvAPI_DRS_LoadSettings".into(),
                });
            }

            let mut profile: *mut c_void = std::ptr::null_mut();
            // SAFETY: `profile` receives the base driver profile handle for `guard.handle`.
            let st = unsafe { get_base(guard.handle, &mut profile) };
            if st != NVAPI_OK || profile.is_null() {
                return Err(HalError::DriverError {
                    code: st,
                    context: "NvAPI_DRS_GetBaseProfile".into(),
                });
            }

            let mut setting = NvDrsSetting {
                version: (std::mem::size_of::<NvDrsSetting>() as u32) | (1 << 16),
                setting_name: [0; NVAPI_UNICODE_STRING_MAX],
                setting_id: DRS_SETTING_FRL_FPS,
                setting_type: NVDRS_DWORD_TYPE,
                setting_location: 0,
                is_current_predefined: 0,
                is_predefined_valid: 0,
                predefined_value: [0; 4100],
                current_value: [0; 4100],
            };
            setting.current_value[..4].copy_from_slice(&fps_limit.to_ne_bytes());

            // SAFETY: `setting` matches NVAPI DRS v1 struct layout and version encoding.
            let st = unsafe { set_setting(guard.handle, profile, &setting) };
            if st != NVAPI_OK {
                return Err(HalError::DriverError {
                    code: st,
                    context: "NvAPI_DRS_SetSetting(FRL_FPS)".into(),
                });
            }

            // SAFETY: Commits updated DRS profile settings for `guard.handle`.
            let st = unsafe { save(guard.handle) };
            if st != NVAPI_OK {
                return Err(HalError::DriverError {
                    code: st,
                    context: "NvAPI_DRS_SaveSettings".into(),
                });
            }
            Ok(())
        }
    }
}
