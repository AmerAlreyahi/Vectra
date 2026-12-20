//! Pure `sysfs`/`hwmon` and `/proc` parsers (unit-testable against fixture files).

use std::fs;
use std::path::Path;

use aether_core::{CpuTelemetry, GpuId, GpuTelemetry, HalError};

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

/// Write `2` (automatic firmware control) to `pwm1_enable` inside `hwmon_dir` (Invariant #3).
pub fn restore_pwm_auto(hwmon_dir: &Path) -> Result<(), HalError> {
    let pwm_enable = hwmon_dir.join("pwm1_enable");
    if !pwm_enable.exists() {
        return Ok(());
    }
    fs::write(&pwm_enable, "2\n").map_err(|e| {
        if e.kind() == std::io::ErrorKind::PermissionDenied {
            HalError::PermissionDenied(format!(
                "cannot restore auto fan {}: {e}",
                pwm_enable.display()
            ))
        } else {
            HalError::InvalidState(format!("failed to write {}: {e}", pwm_enable.display()))
        }
    })
}

/// Parse `/proc/meminfo` returning `(used_gb, total_gb)`.
pub fn parse_proc_meminfo(text: &str) -> (f32, f32) {
    let mut total_kb: u64 = 0;
    let mut avail_kb: u64 = 0;
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        let Some(key) = parts.next() else { continue };
        let Some(val) = parts.next().and_then(|v| v.parse::<u64>().ok()) else {
            continue;
        };
        match key {
            "MemTotal:" => total_kb = val,
            "MemAvailable:" => avail_kb = val,
            _ => {}
        }
    }
    let total_gb = (total_kb as f64 / (1024.0 * 1024.0)) as f32;
    let used_gb = ((total_kb.saturating_sub(avail_kb)) as f64 / (1024.0 * 1024.0)) as f32;
    (used_gb, total_gb)
}

/// Parse aggregate `cpu ` line from `/proc/stat` returning `(idle_plus_iowait, total)`.
pub fn parse_proc_stat_cpu(text: &str) -> Option<(u64, u64)> {
    let line = text.lines().find(|l| l.starts_with("cpu "))?;
    let vals: Vec<u64> = line
        .split_whitespace()
        .skip(1)
        .filter_map(|s| s.parse::<u64>().ok())
        .collect();
    if vals.len() < 4 {
        return None;
    }
    let idle = vals[3].saturating_add(*vals.get(4).unwrap_or(&0));
    let total: u64 = vals.iter().sum();
    Some((idle, total))
}

/// Compute live Linux CPU/RAM telemetry from `/proc`.
pub fn read_proc_cpu_telemetry(
    prev_stat: Option<(u64, u64)>,
) -> (CpuTelemetry, Option<(u64, u64)>) {
    let mem_txt = fs::read_to_string("/proc/meminfo").unwrap_or_default();
    let (ram_used_gb, ram_total_gb) = parse_proc_meminfo(&mem_txt);

    let stat_txt = fs::read_to_string("/proc/stat").unwrap_or_default();
    let curr_stat = parse_proc_stat_cpu(&stat_txt);
    let util = match (prev_stat, curr_stat) {
        (Some((p_idle, p_tot)), Some((c_idle, c_tot))) => {
            let d_tot = c_tot.saturating_sub(p_tot);
            let d_idle = c_idle.saturating_sub(p_idle);
            if d_tot == 0 {
                0.0
            } else {
                (((d_tot.saturating_sub(d_idle)) as f64 / d_tot as f64) * 100.0).clamp(0.0, 100.0)
                    as f32
            }
        }
        _ => 0.0,
    };

    (
        CpuTelemetry {
            name: "Linux CPU".into(),
            source: "procfs/sysfs".into(),
            package_temp_c: None,
            utilization_pct: util,
            power_watts: None,
            clock_mhz: None,
            ram_used_gb,
            ram_total_gb,
        },
        curr_stat,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_hwmon_fixture_directory_and_restores_auto_pwm() {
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
        fs::write(dir.join("pwm1_enable"), "1\n").unwrap();
        fs::write(dir.join("freq1_input"), "1815000000\n").unwrap();
        fs::write(dir.join("freq2_input"), "9750000000\n").unwrap();

        let tel = read_hwmon_telemetry(GpuId(0), &dir).unwrap();
        restore_pwm_auto(&dir).unwrap();
        let enabled = read_trimmed(dir.join("pwm1_enable")).unwrap();
        let _ = fs::remove_dir_all(&dir);

        assert!((tel.temperature_c - 62.5).abs() < 0.01);
        assert!((tel.hotspot_temp_c.unwrap() - 76.0).abs() < 0.01);
        assert!((tel.power_watts - 235.0).abs() < 0.01);
        assert_eq!(tel.fan_rpm, Some(1450));
        assert_eq!(tel.fan_duty_pct, 50);
        assert_eq!(tel.core_clock_mhz, 1815);
        assert_eq!(tel.mem_clock_mhz, 9750);
        assert_eq!(enabled, "2");
    }

    #[test]
    fn parses_proc_meminfo_and_stat() {
        let mem = "MemTotal:       33554432 kB\nMemAvailable:   16777216 kB\n";
        let (used, total) = parse_proc_meminfo(mem);
        assert!((total - 32.0).abs() < 0.01);
        assert!((used - 16.0).abs() < 0.01);

        let stat = "cpu  100 20 30 400 10 0 0 0\n";
        assert_eq!(parse_proc_stat_cpu(stat), Some((410, 560)));
    }
}
