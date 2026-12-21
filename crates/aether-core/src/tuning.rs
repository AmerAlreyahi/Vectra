use serde::{Deserialize, Serialize};

use crate::error::CoreError;
use crate::limits::{
    GpuLimits, VF_FREQ_KHZ_MAX, VF_FREQ_KHZ_MIN, VF_VOLTAGE_UV_MAX, VF_VOLTAGE_UV_MIN,
};

macro_rules! clamped_i32 {
    ($name:ident, $field:ident) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $name(i32);

        impl $name {
            pub fn clamped(value: i32, limits: &GpuLimits) -> Self {
                Self(limits.$field.clamp(value))
            }

            pub const fn get(self) -> i32 {
                self.0
            }
        }
    };
}

macro_rules! clamped_u32 {
    ($name:ident, $field:ident) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $name(u32);

        impl $name {
            pub fn clamped(value: u32, limits: &GpuLimits) -> Self {
                Self(limits.$field.clamp(value))
            }

            pub const fn get(self) -> u32 {
                self.0
            }
        }
    };
}

clamped_i32!(CoreClockOffsetMhz, core_clock_offset_mhz);
clamped_i32!(MemClockOffsetMhz, mem_clock_offset_mhz);
clamped_i32!(CoreVoltageOffsetMv, core_voltage_offset_mv);
clamped_u32!(PowerLimitPct, power_limit_pct);
clamped_u32!(TempLimitC, temp_limit_c);
clamped_u32!(FanDutyPct, fan_duty_pct);
clamped_u32!(FpsLimit, fps_limit);

impl FanDutyPct {
    pub fn clamped_percent(value: u32) -> Self {
        Self(value.min(100))
    }
}

/// Thermal/power target priority.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum LimitPriority {
    #[default]
    Power,
    Temp,
}

/// Single control point on a GPU voltage-frequency curve.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct VfPoint {
    pub voltage_uv: u32,
    pub freq_khz: u32,
}

impl VfPoint {
    pub fn new_checked(voltage_uv: u32, freq_khz: u32) -> Result<Self, CoreError> {
        if !(VF_VOLTAGE_UV_MIN..=VF_VOLTAGE_UV_MAX).contains(&voltage_uv) {
            return Err(CoreError::OutOfRange {
                field: "voltage_uv",
                value: i64::from(voltage_uv),
                min: i64::from(VF_VOLTAGE_UV_MIN),
                max: i64::from(VF_VOLTAGE_UV_MAX),
            });
        }
        if !(VF_FREQ_KHZ_MIN..=VF_FREQ_KHZ_MAX).contains(&freq_khz) {
            return Err(CoreError::OutOfRange {
                field: "freq_khz",
                value: i64::from(freq_khz),
                min: i64::from(VF_FREQ_KHZ_MIN),
                max: i64::from(VF_FREQ_KHZ_MAX),
            });
        }
        Ok(Self {
            voltage_uv,
            freq_khz,
        })
    }

    pub fn is_physically_sane(self) -> bool {
        (VF_VOLTAGE_UV_MIN..=VF_VOLTAGE_UV_MAX).contains(&self.voltage_uv)
            && (VF_FREQ_KHZ_MIN..=VF_FREQ_KHZ_MAX).contains(&self.freq_khz)
    }
}

/// Validated, voltage-sorted V-F curve.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct VfCurve {
    points: Vec<VfPoint>,
}

impl<'de> Deserialize<'de> for VfCurve {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        #[derive(Deserialize)]
        struct Raw {
            points: Vec<VfPoint>,
        }
        let raw = Raw::deserialize(deserializer)?;
        VfCurve::new(raw.points).map_err(serde::de::Error::custom)
    }
}

/// Maximum number of control points permitted in a V-F or fan curve.
pub const MAX_CURVE_POINTS: usize = 64;

impl VfCurve {
    pub fn new(mut points: Vec<VfPoint>) -> Result<Self, CoreError> {
        if points.len() < 2 {
            return Err(CoreError::InvalidCurve(
                "V-F curve requires at least 2 points".into(),
            ));
        }
        if points.len() > MAX_CURVE_POINTS {
            return Err(CoreError::InvalidCurve(format!(
                "V-F curve exceeds maximum of {MAX_CURVE_POINTS} points"
            )));
        }
        for pt in &points {
            if !pt.is_physically_sane() {
                return Err(CoreError::InvalidCurve(format!(
                    "point ({} uV, {} kHz) is outside physical sanity bounds",
                    pt.voltage_uv, pt.freq_khz
                )));
            }
        }
        points.sort_by_key(|p| p.voltage_uv);
        if points
            .windows(2)
            .any(|w| w[0].voltage_uv == w[1].voltage_uv)
        {
            return Err(CoreError::InvalidCurve(
                "V-F curve contains duplicate voltage points".into(),
            ));
        }
        Ok(Self { points })
    }

    pub fn points(&self) -> &[VfPoint] {
        &self.points
    }

    /// Shift all frequencies by `delta_mhz`, clamped to physical bounds.
    pub fn shift_mhz(&mut self, delta_mhz: i32) {
        let delta_khz = i64::from(delta_mhz) * 1000;
        for pt in &mut self.points {
            let next = (i64::from(pt.freq_khz) + delta_khz)
                .clamp(i64::from(VF_FREQ_KHZ_MIN), i64::from(VF_FREQ_KHZ_MAX));
            pt.freq_khz = next as u32;
        }
    }

    /// Flatten every point at or above `target_idx` to that point's frequency (undervolt cap).
    pub fn flatten_from(&mut self, target_idx: usize) {
        if let Some(target) = self.points.get(target_idx).copied() {
            for pt in &mut self.points[target_idx..] {
                pt.freq_khz = target.freq_khz;
            }
        }
    }

    /// Adjust one point's frequency with bounds checking.
    pub fn set_point_mhz(&mut self, idx: usize, freq_mhz: u32) {
        if let Some(pt) = self.points.get_mut(idx) {
            let khz = freq_mhz.saturating_mul(1000);
            pt.freq_khz = khz.clamp(VF_FREQ_KHZ_MIN, VF_FREQ_KHZ_MAX);
        }
    }

    /// Unmodified stock reference ramp curve (distinct from the flattened undervolt curve).
    pub fn stock_default() -> Self {
        let pts = [
            (700_000, 1_140_000),
            (750_000, 1_290_000),
            (800_000, 1_440_000),
            (850_000, 1_590_000),
            (875_000, 1_665_000),
            (925_000, 1_785_000),
            (1_000_000, 1_890_000),
            (1_100_000, 1_965_000),
            (1_200_000, 2_010_000),
        ]
        .into_iter()
        .map(|(voltage_uv, freq_khz)| VfPoint {
            voltage_uv,
            freq_khz,
        })
        .collect();
        Self { points: pts }
    }

    /// Recommended undervolt reference curve matching the locked v9 UI prototype.
    pub fn default_reference() -> Self {
        let pts = [
            (700_000, 1_200_000),
            (750_000, 1_365_000),
            (800_000, 1_530_000),
            (850_000, 1_710_000),
            (875_000, 1_815_000),
            (925_000, 1_815_000),
            (1_000_000, 1_815_000),
            (1_100_000, 1_815_000),
            (1_200_000, 1_815_000),
        ]
        .into_iter()
        .map(|(voltage_uv, freq_khz)| VfPoint {
            voltage_uv,
            freq_khz,
        })
        .collect();
        Self { points: pts }
    }
}

/// Single control point on a fan curve.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct FanCurvePoint {
    pub temp_c: u8,
    pub duty_pct: u8,
}

/// Monotonically sorted fan curve with piecewise linear interpolation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FanCurve {
    points: Vec<FanCurvePoint>,
}

impl<'de> Deserialize<'de> for FanCurve {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        #[derive(Deserialize)]
        struct Raw {
            points: Vec<FanCurvePoint>,
        }
        let raw = Raw::deserialize(deserializer)?;
        FanCurve::new(raw.points).map_err(serde::de::Error::custom)
    }
}

impl FanCurve {
    pub fn new(mut points: Vec<FanCurvePoint>) -> Result<Self, CoreError> {
        if points.len() < 2 {
            return Err(CoreError::InvalidCurve(
                "fan curve requires at least 2 points".into(),
            ));
        }
        if points.len() > MAX_CURVE_POINTS {
            return Err(CoreError::InvalidCurve(format!(
                "fan curve exceeds maximum of {MAX_CURVE_POINTS} points"
            )));
        }
        for pt in &mut points {
            pt.temp_c = pt.temp_c.clamp(0, 110);
            pt.duty_pct = pt.duty_pct.clamp(0, 100);
        }
        points.sort_by_key(|p| p.temp_c);
        if points.windows(2).any(|w| w[0].temp_c == w[1].temp_c) {
            return Err(CoreError::InvalidCurve(
                "fan curve contains duplicate temperature points".into(),
            ));
        }
        Ok(Self { points })
    }

    pub fn points(&self) -> &[FanCurvePoint] {
        &self.points
    }

    /// Interpolate raw target duty percentage for a given temperature in °C.
    pub fn target_duty(&self, temp_c: f32) -> f32 {
        let Some(&first) = self.points.first() else {
            return 0.0;
        };
        if temp_c <= f32::from(first.temp_c) {
            return f32::from(first.duty_pct);
        }
        for window in self.points.windows(2) {
            let a = window[0];
            let b = window[1];
            let ta = f32::from(a.temp_c);
            let tb = f32::from(b.temp_c);
            if temp_c <= tb {
                let span = (tb - ta).max(f32::EPSILON);
                let t = ((temp_c - ta) / span).clamp(0.0, 1.0);
                return f32::from(a.duty_pct) + t * (f32::from(b.duty_pct) - f32::from(a.duty_pct));
            }
        }
        f32::from(self.points[self.points.len() - 1].duty_pct)
    }

    pub fn balanced_default() -> Self {
        Self {
            points: vec![
                FanCurvePoint {
                    temp_c: 30,
                    duty_pct: 0,
                },
                FanCurvePoint {
                    temp_c: 45,
                    duty_pct: 35,
                },
                FanCurvePoint {
                    temp_c: 60,
                    duty_pct: 50,
                },
                FanCurvePoint {
                    temp_c: 72,
                    duty_pct: 70,
                },
                FanCurvePoint {
                    temp_c: 82,
                    duty_pct: 90,
                },
                FanCurvePoint {
                    temp_c: 90,
                    duty_pct: 100,
                },
            ],
        }
    }

    pub fn quiet_default() -> Self {
        Self {
            points: vec![
                FanCurvePoint {
                    temp_c: 35,
                    duty_pct: 0,
                },
                FanCurvePoint {
                    temp_c: 55,
                    duty_pct: 28,
                },
                FanCurvePoint {
                    temp_c: 70,
                    duty_pct: 45,
                },
                FanCurvePoint {
                    temp_c: 82,
                    duty_pct: 68,
                },
                FanCurvePoint {
                    temp_c: 90,
                    duty_pct: 90,
                },
            ],
        }
    }

    pub fn aggressive_default() -> Self {
        Self {
            points: vec![
                FanCurvePoint {
                    temp_c: 30,
                    duty_pct: 30,
                },
                FanCurvePoint {
                    temp_c: 50,
                    duty_pct: 55,
                },
                FanCurvePoint {
                    temp_c: 65,
                    duty_pct: 78,
                },
                FanCurvePoint {
                    temp_c: 78,
                    duty_pct: 100,
                },
            ],
        }
    }
}

/// Fan control mode applied to a GPU.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum FanMode {
    #[default]
    Auto,
    Manual(FanDutyPct),
    Curve(FanCurve),
}

/// Validated, driver-clamped tuning request passed into `GpuBackend::apply_tuning`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GpuTuningRequest {
    pub core_clock_offset_mhz: CoreClockOffsetMhz,
    pub mem_clock_offset_mhz: MemClockOffsetMhz,
    pub core_voltage_offset_mv: Option<CoreVoltageOffsetMv>,
    pub power_limit_pct: PowerLimitPct,
    pub temp_limit_c: TempLimitC,
    pub priority: LimitPriority,
    pub fan_mode: FanMode,
    pub fps_limit: Option<FpsLimit>,
}

impl GpuTuningRequest {
    #[allow(clippy::too_many_arguments)]
    pub fn clamped(
        limits: &GpuLimits,
        core_mhz: i32,
        mem_mhz: i32,
        voltage_mv: Option<i32>,
        power_pct: u32,
        temp_c: u32,
        priority: LimitPriority,
        fan_mode: FanMode,
        fps_limit: Option<u32>,
    ) -> Self {
        Self {
            core_clock_offset_mhz: CoreClockOffsetMhz::clamped(core_mhz, limits),
            mem_clock_offset_mhz: MemClockOffsetMhz::clamped(mem_mhz, limits),
            core_voltage_offset_mv: voltage_mv.map(|mv| CoreVoltageOffsetMv::clamped(mv, limits)),
            power_limit_pct: PowerLimitPct::clamped(power_pct, limits),
            temp_limit_c: TempLimitC::clamped(temp_c, limits),
            priority,
            fan_mode,
            fps_limit: fps_limit
                .filter(|&v| v > 0)
                .map(|v| FpsLimit::clamped(v, limits)),
        }
    }

    pub fn stock(limits: &GpuLimits) -> Self {
        Self::clamped(
            limits,
            0,
            0,
            None,
            100,
            83,
            LimitPriority::Power,
            FanMode::Auto,
            None,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fan_curve_and_vf_curve_validate_bounds() {
        assert!(FanCurve::new(vec![]).is_err());
        assert!(
            FanCurve::new(vec![FanCurvePoint {
                temp_c: 40,
                duty_pct: 50,
            }])
            .is_err()
        );
        assert!(VfCurve::new(vec![]).is_err());
        assert!(
            VfCurve::new(vec![
                VfPoint {
                    voltage_uv: 100,
                    freq_khz: 1_000_000,
                },
                VfPoint {
                    voltage_uv: 800_000,
                    freq_khz: 1_500_000,
                },
            ])
            .is_err()
        );
        assert_eq!(FanCurve::balanced_default().target_duty(45.0), 35.0);
        assert!(
            FanCurve::new(vec![
                FanCurvePoint {
                    temp_c: 50,
                    duty_pct: 40,
                },
                FanCurvePoint {
                    temp_c: 50,
                    duty_pct: 60,
                },
            ])
            .is_err()
        );
        let too_many_fan: Vec<FanCurvePoint> = (0..=MAX_CURVE_POINTS as u8)
            .map(|i| FanCurvePoint {
                temp_c: i,
                duty_pct: 50,
            })
            .collect();
        assert!(FanCurve::new(too_many_fan).is_err());
        assert!(
            VfCurve::new(vec![
                VfPoint {
                    voltage_uv: 800_000,
                    freq_khz: 1_500_000,
                },
                VfPoint {
                    voltage_uv: 800_000,
                    freq_khz: 1_600_000,
                },
            ])
            .is_err()
        );
    }
}
