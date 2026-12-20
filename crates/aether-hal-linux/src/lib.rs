//! Linux GPU and sensor backend via `sysfs`/`hwmon`, `/proc`, and dynamic NVML.

pub mod nvml;
pub mod sysfs;

use aether_core::{
    CpuTelemetry, FanDutyPct, GpuInfo, GpuTelemetry, GpuTuningRequest, HalError, VfCurve,
};
#[cfg(target_os = "linux")]
use aether_core::{GpuCapabilities, GpuId, GpuLimits, GpuVendor};
use aether_hal_trait::{GpuBackend, SensorBackend};

pub use nvml::NvmlGpuBackend;

/// Live Linux CPU & system memory sensor backend reading `/proc/meminfo` and `/proc/stat`.
#[derive(Debug, Default)]
pub struct LinuxProcSensorBackend {
    prev_stat: Option<(u64, u64)>,
}

impl LinuxProcSensorBackend {
    pub fn new() -> Self {
        let (_, prev_stat) = sysfs::read_proc_cpu_telemetry(None);
        Self { prev_stat }
    }
}

impl SensorBackend for LinuxProcSensorBackend {
    fn backend_name(&self) -> &'static str {
        "LinuxProcSysfs"
    }

    fn read_cpu_telemetry(&mut self) -> Result<CpuTelemetry, HalError> {
        let (tel, next) = sysfs::read_proc_cpu_telemetry(self.prev_stat);
        self.prev_stat = next;
        Ok(tel)
    }
}

/// Read-only Linux `sysfs`/`hwmon` GPU backend with automatic PWM fan restore.
pub struct LinuxSysfsGpuBackend {
    info: GpuInfo,
    #[cfg(target_os = "linux")]
    hwmon_dir: std::path::PathBuf,
}

impl LinuxSysfsGpuBackend {
    #[cfg(not(target_os = "linux"))]
    pub fn probe_all() -> Result<Vec<Self>, HalError> {
        Err(HalError::BackendUnavailable(
            "Linux sysfs/hwmon backend is only available on Linux".into(),
        ))
    }

    #[cfg(target_os = "linux")]
    pub fn probe_all() -> Result<Vec<Self>, HalError> {
        let drm = std::path::Path::new("/sys/class/drm");
        let entries = std::fs::read_dir(drm).map_err(|e| {
            HalError::BackendUnavailable(format!("cannot read /sys/class/drm: {e}"))
        })?;
        let mut backends = Vec::new();
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if !name.starts_with("card") || name.contains('-') {
                continue;
            }
            let device_dir = entry.path().join("device");
            let hwmon_root = device_dir.join("hwmon");
            let Ok(hwmons) = std::fs::read_dir(&hwmon_root) else {
                continue;
            };
            let Some(hwmon_dir) = hwmons.flatten().map(|e| e.path()).next() else {
                continue;
            };
            let vendor_hex = sysfs::read_trimmed(device_dir.join("vendor")).unwrap_or_default();
            let vendor = match vendor_hex.as_str() {
                "0x1002" => GpuVendor::Amd,
                "0x10de" => GpuVendor::Nvidia,
                "0x8086" => GpuVendor::Intel,
                _ => GpuVendor::Unknown,
            };
            let id = GpuId(backends.len());
            let info = GpuInfo {
                id,
                vendor,
                name: format!("Linux DRM GPU ({name})"),
                driver_version: "sysfs".into(),
                backend_name: "Linux sysfs/hwmon".into(),
                vram_total_mb: sysfs::read_u64(device_dir.join("mem_info_vram_total"))
                    .map(|b| b / (1024 * 1024))
                    .unwrap_or(0),
                limits: GpuLimits::default(),
                capabilities: GpuCapabilities::default(),
            };
            backends.push(Self { info, hwmon_dir });
        }
        if backends.is_empty() {
            return Err(HalError::BackendUnavailable(
                "no /sys/class/drm/card*/device/hwmon entries found".into(),
            ));
        }
        Ok(backends)
    }
}

impl GpuBackend for LinuxSysfsGpuBackend {
    fn info(&self) -> &GpuInfo {
        &self.info
    }

    fn read_telemetry(&mut self) -> Result<GpuTelemetry, HalError> {
        #[cfg(target_os = "linux")]
        {
            sysfs::read_hwmon_telemetry(self.info.id, &self.hwmon_dir)
        }
        #[cfg(not(target_os = "linux"))]
        {
            Err(HalError::BackendUnavailable(
                "Linux sysfs/hwmon backend is only available on Linux".into(),
            ))
        }
    }

    fn apply_tuning(&mut self, _request: &GpuTuningRequest) -> Result<(), HalError> {
        Err(HalError::UnsupportedFeature(
            "sysfs tuning writes require amdgpu/od permissions".into(),
        ))
    }

    fn read_vf_curve(&mut self) -> Result<VfCurve, HalError> {
        Err(HalError::UnsupportedFeature(
            "V-F curve reads not available via generic hwmon".into(),
        ))
    }

    fn apply_vf_curve(&mut self, _curve: &VfCurve) -> Result<(), HalError> {
        Err(HalError::UnsupportedFeature(
            "V-F curve writes not available via generic hwmon".into(),
        ))
    }

    fn set_fan_duty(&mut self, _duty: FanDutyPct) -> Result<(), HalError> {
        Err(HalError::PermissionDenied(
            "manual hwmon PWM write requires root or daemon service".into(),
        ))
    }

    fn restore_auto_fans(&mut self) -> Result<(), HalError> {
        #[cfg(target_os = "linux")]
        {
            sysfs::restore_pwm_auto(&self.hwmon_dir)
        }
        #[cfg(not(target_os = "linux"))]
        {
            Ok(())
        }
    }

    fn reset_defaults(&mut self) -> Result<(), HalError> {
        self.restore_auto_fans()
    }
}

/// Match a running Linux process from `/proc/*/comm` against known game executable basenames.
pub fn detect_active_game_process(known_exes: &[String]) -> Option<String> {
    if known_exes.is_empty() {
        return None;
    }
    let lowered: Vec<String> = known_exes.iter().map(|s| s.to_ascii_lowercase()).collect();
    #[cfg(target_os = "linux")]
    {
        let Ok(entries) = std::fs::read_dir("/proc") else {
            return None;
        };
        for entry in entries.flatten() {
            let fname = entry.file_name();
            if !fname.to_string_lossy().bytes().all(|b| b.is_ascii_digit()) {
                continue;
            }
            if let Ok(comm) = std::fs::read_to_string(entry.path().join("comm")) {
                let proc_name = comm.trim().to_ascii_lowercase();
                if let Some(matched) = lowered
                    .iter()
                    .find(|exe| *exe == &proc_name || exe.strip_suffix(".exe") == Some(&proc_name))
                {
                    return Some(matched.clone());
                }
            }
        }
    }
    #[cfg(not(target_os = "linux"))]
    let _ = lowered;
    None
}

#[cfg(test)]
mod proc_detect_tests {
    use super::*;

    #[test]
    fn empty_known_exes_returns_none() {
        assert_eq!(detect_active_game_process(&[]), None);
    }
}
