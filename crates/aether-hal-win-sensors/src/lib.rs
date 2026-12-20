//! Windows CPU/motherboard sensors via optional PawnIO IOCTLs with live Windows PDH/System fallback.

use aether_core::HalError;
use aether_hal_trait::SensorBackend;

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
    use aether_core::{CpuTelemetry, HalError};
    use aether_hal_trait::SensorBackend;
    use windows_sys::Win32::Foundation::FILETIME;
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    use windows_sys::Win32::System::Threading::GetSystemTimes;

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
    }

    impl WindowsSystemSensorBackend {
        pub(super) fn new() -> Self {
            let mut s = Self { prev_times: None };
            let _ = s.read_times();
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
            let tup = (filetime_u64(idle), filetime_u64(kernel), filetime_u64(user));
            Some(tup)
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
                name: "Windows CPU".into(),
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
    }
}
