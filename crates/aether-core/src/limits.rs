use serde::{Deserialize, Serialize};

/// Inclusive signed integer bounds reported by a GPU driver.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RangeI32 {
    pub min: i32,
    pub max: i32,
}

impl RangeI32 {
    pub const fn new(min: i32, max: i32) -> Self {
        Self { min, max }
    }

    pub fn clamp(self, value: i32) -> i32 {
        let (lo, hi) = if self.min <= self.max {
            (self.min, self.max)
        } else {
            (self.max, self.min)
        };
        value.clamp(lo, hi)
    }

    pub const fn contains(self, value: i32) -> bool {
        value >= self.min && value <= self.max
    }
}

/// Inclusive unsigned integer bounds reported by a GPU driver.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RangeU32 {
    pub min: u32,
    pub max: u32,
}

impl RangeU32 {
    pub const fn new(min: u32, max: u32) -> Self {
        Self { min, max }
    }

    pub fn clamp(self, value: u32) -> u32 {
        let (lo, hi) = if self.min <= self.max {
            (self.min, self.max)
        } else {
            (self.max, self.min)
        };
        value.clamp(lo, hi)
    }

    pub const fn contains(self, value: u32) -> bool {
        value >= self.min && value <= self.max
    }
}

/// Physical sanity bounds for undocumented V-F curve reads/writes (Invariant #4).
pub const VF_VOLTAGE_UV_MIN: u32 = 500_000;
pub const VF_VOLTAGE_UV_MAX: u32 = 1_400_000;
pub const VF_FREQ_KHZ_MIN: u32 = 100_000;
pub const VF_FREQ_KHZ_MAX: u32 = 4_500_000;

/// Driver-reported safe operating limits for a GPU.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct GpuLimits {
    pub core_clock_offset_mhz: RangeI32,
    pub mem_clock_offset_mhz: RangeI32,
    pub core_voltage_offset_mv: RangeI32,
    pub power_limit_pct: RangeU32,
    pub temp_limit_c: RangeU32,
    pub fan_duty_pct: RangeU32,
    pub fps_limit: RangeU32,
    pub vf_voltage_uv: RangeU32,
    pub vf_freq_khz: RangeU32,
}

impl Default for GpuLimits {
    fn default() -> Self {
        Self {
            core_clock_offset_mhz: RangeI32::new(-500, 300),
            mem_clock_offset_mhz: RangeI32::new(-500, 1500),
            core_voltage_offset_mv: RangeI32::new(0, 100),
            power_limit_pct: RangeU32::new(35, 115),
            temp_limit_c: RangeU32::new(65, 92),
            fan_duty_pct: RangeU32::new(0, 100),
            fps_limit: RangeU32::new(20, 1000),
            vf_voltage_uv: RangeU32::new(VF_VOLTAGE_UV_MIN, VF_VOLTAGE_UV_MAX),
            vf_freq_khz: RangeU32::new(VF_FREQ_KHZ_MIN, VF_FREQ_KHZ_MAX),
        }
    }
}

/// Optional feature capabilities reported by a GPU backend.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct GpuCapabilities {
    pub clock_offsets: bool,
    pub voltage_offset: bool,
    pub power_limit: bool,
    pub temp_limit: bool,
    pub manual_fan: bool,
    pub vf_curve_read: bool,
    pub vf_curve_write: bool,
    pub driver_fps_limit: bool,
}
