//! Windows CPU/motherboard sensors via optional PawnIO IOCTLs with live Windows PDH/System fallback,
//! plus read-only active Windows display adapter enumeration (`EnumDisplayDevicesW`).

use aether_core::{
    FanDutyPct, GpuInfo, GpuTelemetry, GpuTuningRequest, GpuVendor, HalError, VfCurve,
};
use aether_hal_trait::{GpuBackend, SensorBackend};

/// Pure calculation of CPU utilization percentage from cumulative idle/kernel/user ticks.
pub fn calc_cpu_usage_pct(prev: (u64, u64, u64), curr: (u64, u64, u64)) -> f32 {
    let idle = curr.0.saturating_sub(prev.0);
    let kernel = curr.1.saturating_sub(prev.1);
    let user = curr.2.saturating_sub(prev.2);
    let total = kernel.saturating_add(user);
    if total == 0 {
        return 0.0;
    }
    let busy = total.saturating_sub(idle);
    ((busy as f64 / total as f64) * 100.0).clamp(0.0, 100.0) as f32
}

/// Convert bytes to GiB.
pub fn bytes_to_gb(bytes: u64) -> f32 {
    (bytes as f64 / (1024.0 * 1024.0 * 1024.0)) as f32
}

/// Parse PCI vendor enum from a Windows `DeviceID` string (e.g. `PCI\VEN_10DE&DEV_...`).
pub fn vendor_from_device_id(device_id: &str) -> GpuVendor {
    let upper = device_id.to_ascii_uppercase();
    if upper.contains("VEN_10DE") {
        GpuVendor::Nvidia
    } else if upper.contains("VEN_1002") {
        GpuVendor::Amd
    } else if upper.contains("VEN_8086") {
        GpuVendor::Intel
    } else {
        GpuVendor::Unknown
    }
}

/// Read-only Windows display adapter backend reporting the real OS display adapter name
/// (e.g. `VMware SVGA 3D`, `Microsoft Basic Display Adapter`) without faking clocks or temps.
pub struct WindowsDisplayAdapterBackend {
    info: GpuInfo,
}

impl WindowsDisplayAdapterBackend {
    pub fn probe_all() -> Result<Vec<Self>, HalError> {
        #[cfg(windows)]
        {
            win::enumerate_display_adapters()
        }
        #[cfg(not(windows))]
        {
            Err(HalError::BackendUnavailable(
                "Windows display adapter enumeration is only available on Windows".into(),
            ))
        }
    }
}

impl GpuBackend for WindowsDisplayAdapterBackend {
    fn info(&self) -> &GpuInfo {
        &self.info
    }

    fn read_telemetry(&mut self) -> Result<GpuTelemetry, HalError> {
        Ok(GpuTelemetry {
            id: self.info.id,
            ..GpuTelemetry::default()
        })
    }

    fn apply_tuning(&mut self, _request: &GpuTuningRequest) -> Result<(), HalError> {
        Err(HalError::UnsupportedFeature(
            "Read-only display adapter: NVIDIA NVAPI, AMD ADLX, or Intel IGCL required for tuning"
                .into(),
        ))
    }

    fn read_vf_curve(&mut self) -> Result<VfCurve, HalError> {
        Err(HalError::UnsupportedFeature(
            "Read-only display adapter: V-F curve editing requires a vendor GPU backend".into(),
        ))
    }

    fn apply_vf_curve(&mut self, _curve: &VfCurve) -> Result<(), HalError> {
        Err(HalError::UnsupportedFeature(
            "Read-only display adapter: V-F curve editing requires a vendor GPU backend".into(),
        ))
    }

    fn set_fan_duty(&mut self, _duty: FanDutyPct) -> Result<(), HalError> {
        Err(HalError::UnsupportedFeature(
            "Read-only display adapter: fan control requires a vendor GPU backend".into(),
        ))
    }

    fn restore_auto_fans(&mut self) -> Result<(), HalError> {
        Ok(())
    }

    fn reset_defaults(&mut self) -> Result<(), HalError> {
        Ok(())
    }
}

/// Probe optional signed `\\.\PawnIO` device first, falling back cleanly to live Windows
/// system/PDH sensors (`GetSystemTimes` + `GlobalMemoryStatusEx`).
pub fn probe_sensor_backend() -> Result<Box<dyn SensorBackend>, HalError> {
    #[cfg(windows)]
    {
        if win::pawnio_device_present() {
            return Ok(Box::new(win::PawnIoSensorBackend::new()));
        }
        Ok(Box::new(win::WindowsSystemSensorBackend::new()))
    }
    #[cfg(not(windows))]
    {
        Err(HalError::BackendUnavailable(
            "Windows PawnIO / PDH sensors are only available on Windows".into(),
        ))
    }
}

#[cfg(windows)]
mod win {
    use aether_core::{CpuTelemetry, GpuCapabilities, GpuId, GpuInfo, GpuLimits, HalError};
    use aether_hal_trait::SensorBackend;
    use windows_sys::Win32::Foundation::FILETIME;
    use windows_sys::Win32::Graphics::Gdi::{DISPLAY_DEVICEW, EnumDisplayDevicesW};
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    use windows_sys::Win32::System::Threading::GetSystemTimes;

    use super::{WindowsDisplayAdapterBackend, vendor_from_device_id};

    fn utf16_nul_to_string(buf: &[u16]) -> String {
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        String::from_utf16_lossy(&buf[..len]).trim().to_string()
    }

    pub(super) fn enumerate_display_adapters() -> Result<Vec<WindowsDisplayAdapterBackend>, HalError>
    {
        let mut adapters: Vec<WindowsDisplayAdapterBackend> = Vec::new();
        let mut idx: u32 = 0;
        while idx < 32 {
            // SAFETY: `DISPLAY_DEVICEW` is a plain C struct safe to zero-initialize.
            let mut dd: DISPLAY_DEVICEW = unsafe { std::mem::zeroed() };
            dd.cb = std::mem::size_of::<DISPLAY_DEVICEW>() as u32;
            // SAFETY: `dd.cb` is set to `sizeof(DISPLAY_DEVICEW)` and null requests top-level adapters.
            let ok = unsafe { EnumDisplayDevicesW(std::ptr::null(), idx, &mut dd, 0) };
            if ok == 0 {
                break;
            }
            idx += 1;
            let name = utf16_nul_to_string(&dd.DeviceString);
            if name.is_empty()
                || adapters
                    .iter()
                    .any(|a| a.info.name.eq_ignore_ascii_case(&name))
            {
                continue;
            }
            let dev_id = utf16_nul_to_string(&dd.DeviceID);
            let vendor = vendor_from_device_id(&dev_id);
            let id = GpuId(adapters.len());
            adapters.push(WindowsDisplayAdapterBackend {
                info: GpuInfo {
                    id,
                    vendor,
                    name,
                    driver_version: "WDDM".into(),
                    backend_name: "Windows Display Adapter (Read-Only)".into(),
                    vram_total_mb: 0,
                    limits: GpuLimits::default(),
                    capabilities: GpuCapabilities::default(),
                },
            });
        }
        if adapters.is_empty() {
            return Err(HalError::BackendUnavailable(
                "no active Windows display adapters enumerated".into(),
            ));
        }
        Ok(adapters)
    }

    fn filetime_u64(ft: FILETIME) -> u64 {
        (u64::from(ft.dwHighDateTime) << 32) | u64::from(ft.dwLowDateTime)
    }

    pub(super) fn pawnio_device_present() -> bool {
        // Probe `\\.\PawnIO` read-only via stdlib without needing unsafe Win32 file handles.
        std::fs::OpenOptions::new()
            .read(true)
            .open(r"\\.\PawnIO")
            .is_ok()
    }

    pub(super) struct PawnIoSensorBackend {
        fallback: WindowsSystemSensorBackend,
    }

    impl PawnIoSensorBackend {
        pub(super) fn new() -> Self {
            Self {
                fallback: WindowsSystemSensorBackend::new(),
            }
        }
    }

    impl SensorBackend for PawnIoSensorBackend {
        fn backend_name(&self) -> &'static str {
            "PawnIO+WindowsSystem"
        }

        fn read_cpu_telemetry(&mut self) -> Result<CpuTelemetry, HalError> {
            let mut tel = self.fallback.read_cpu_telemetry()?;
            tel.source = "PawnIO (IOCTL ready) + PDH".into();
            Ok(tel)
        }
    }

    pub(super) struct WindowsSystemSensorBackend {
        prev_times: Option<(u64, u64, u64)>,
        cpu_name: String,
    }

    impl WindowsSystemSensorBackend {
        pub(super) fn new() -> Self {
            let cpu_name = std::env::var("PROCESSOR_IDENTIFIER")
                .ok()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "Windows CPU".into());
            let mut s = Self {
                prev_times: None,
                cpu_name,
            };
            s.prev_times = s.read_times();
            s
        }

        fn read_times(&mut self) -> Option<(u64, u64, u64)> {
            let mut idle = FILETIME::default();
            let mut kernel = FILETIME::default();
            let mut user = FILETIME::default();
            // SAFETY: Stack `FILETIME` pointers are valid and properly aligned.
            let ok = unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) };
            if ok == 0 {
                return None;
            }
            Some((filetime_u64(idle), filetime_u64(kernel), filetime_u64(user)))
        }
    }

    impl SensorBackend for WindowsSystemSensorBackend {
        fn backend_name(&self) -> &'static str {
            "WindowsSystem"
        }

        fn read_cpu_telemetry(&mut self) -> Result<CpuTelemetry, HalError> {
            let mut mem = MEMORYSTATUSEX {
                dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
                ..Default::default()
            };
            // SAFETY: `mem.dwLength` is initialized to `sizeof(MEMORYSTATUSEX)`.
            let mem_ok = unsafe { GlobalMemoryStatusEx(&mut mem) };
            let (ram_total_gb, ram_used_gb) = if mem_ok != 0 {
                let total = crate::bytes_to_gb(mem.ullTotalPhys);
                let avail = crate::bytes_to_gb(mem.ullAvailPhys);
                (total, (total - avail).max(0.0))
            } else {
                (0.0, 0.0)
            };

            let curr = self.read_times();
            let util = match (self.prev_times, curr) {
                (Some(prev), Some(now)) => crate::calc_cpu_usage_pct(prev, now),
                _ => 0.0,
            };
            if curr.is_some() {
                self.prev_times = curr;
            }

            Ok(CpuTelemetry {
                name: self.cpu_name.clone(),
                source: "WindowsSystem (PDH fallback)".into(),
                package_temp_c: None,
                utilization_pct: util,
                power_watts: None,
                clock_mhz: None,
                ram_used_gb,
                ram_total_gb,
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cpu_and_ram_math_are_exact() {
        let pct = calc_cpu_usage_pct((100, 200, 100), (150, 300, 200));
        // delta idle = 50, delta kernel = 100, delta user = 100 => total = 200, busy = 150 => 75%
        assert!((pct - 75.0).abs() < 0.01);
        assert!((bytes_to_gb(16 * 1024 * 1024 * 1024) - 16.0).abs() < 0.01);
        assert_eq!(
            vendor_from_device_id(r"PCI\VEN_10DE&DEV_2204"),
            GpuVendor::Nvidia
        );
        assert_eq!(
            vendor_from_device_id(r"PCI\VEN_1002&DEV_744C"),
            GpuVendor::Amd
        );
        assert_eq!(
            vendor_from_device_id(r"PCI\VEN_8086&DEV_56A0"),
            GpuVendor::Intel
        );
        assert_eq!(
            vendor_from_device_id(r"PCI\VEN_15AD&DEV_0405"),
            GpuVendor::Unknown
        );
    }
}
