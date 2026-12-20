//! Pure `sysfs`/`hwmon` file parsers (unit-testable against fixture directories).

use std::fs;
use std::path::Path;

use aether_core::{GpuId, GpuTelemetry, HalError};

pub fn read_trimmed(path: impl AsRef<Path>) -> Option<String> {
    fs::read_to_string(path)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

pub fn read_u64(path: impl AsRef<Path>) -> Option<u64> {
    read_trimmed(path)?.parse::<u64>().ok()
}

/// Read common GPU telemetry values from a Linux `hwmon*` directory.
pub fn read_hwmon_telemetry(id: GpuId, hwmon_dir: &Path) -> Result<GpuTelemetry, HalError> {
    if !hwmon_dir.is_dir() {
        return Err(HalError::BackendUnavailable(format!(
            "hwmon directory missing: {}",
            hwmon_dir.display()
        )));
    }
    let temp_c = read_u64(hwmon_dir.join("temp1_input"))
        .map(|milli| (milli as f32) / 1000.0)
        .unwrap_or(0.0);
    let hotspot_c = read_u64(hwmon_dir.join("temp2_input")).map(|milli| (milli as f32) / 1000.0);
    let power_watts = read_u64(hwmon_dir.join("power1_average"))
        .or_else(|| read_u64(hwmon_dir.join("power1_input")))
        .map(|micro| (micro as f32) / 1_000_000.0)
        .unwrap_or(0.0);
    let fan_rpm = read_u64(hwmon_dir.join("fan1_input")).map(|v| v as u32);
    let fan_duty_pct = read_u64(hwmon_dir.join("pwm1"))
        .map(|pwm| ((pwm.min(255) * 100) / 255) as u8)
        .unwrap_or(0);
    let core_clock_mhz = read_u64(hwmon_dir.join("freq1_input"))
        .map(|hz| (hz / 1_000_000) as u32)
        .unwrap_or(0);
    let mem_clock_mhz = read_u64(hwmon_dir.join("freq2_input"))
        .map(|hz| (hz / 1_000_000) as u32)
        .unwrap_or(0);

    Ok(GpuTelemetry {
        id,
        core_clock_mhz,
        mem_clock_mhz,
        temperature_c: temp_c,
        hotspot_temp_c: hotspot_c,
        power_watts,
        fan_duty_pct,
        fan_rpm,
        ..GpuTelemetry::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_hwmon_fixture_directory() {
        let dir = std::env::temp_dir().join(format!(
            "aether_hwmon_test_{}_{}",
            std::process::id(),
            "parse"
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("temp1_input"), "62500\n").unwrap();
        fs::write(dir.join("temp2_input"), "76000\n").unwrap();
        fs::write(dir.join("power1_average"), "235000000\n").unwrap();
        fs::write(dir.join("fan1_input"), "1450\n").unwrap();
        fs::write(dir.join("pwm1"), "128\n").unwrap();
        fs::write(dir.join("freq1_input"), "1815000000\n").unwrap();
        fs::write(dir.join("freq2_input"), "9750000000\n").unwrap();

        let tel = read_hwmon_telemetry(GpuId(0), &dir).unwrap();
        let _ = fs::remove_dir_all(&dir);

        assert!((tel.temperature_c - 62.5).abs() < 0.01);
        assert!((tel.hotspot_temp_c.unwrap() - 76.0).abs() < 0.01);
        assert!((tel.power_watts - 235.0).abs() < 0.01);
        assert_eq!(tel.fan_rpm, Some(1450));
        assert_eq!(tel.fan_duty_pct, 50);
        assert_eq!(tel.core_clock_mhz, 1815);
        assert_eq!(tel.mem_clock_mhz, 9750);
    }
}
