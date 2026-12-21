#![forbid(unsafe_code)]
//! Pure domain types, clamped newtypes, TOML schema, and error enums for Aether.

pub mod config;
pub mod error;
pub mod limits;
pub mod telemetry;
pub mod tuning;

pub use config::{
    AetherConfig, AppSettings, ConsoleThemeId, OsdConfig, OsdPaletteId, OsdPosition, OsdRowGroup,
    OverlayState, ProfileSlot, ProgramRule,
};
pub use error::{CoreError, HalError};
pub use limits::{
    GpuCapabilities, GpuLimits, RangeI32, RangeU32, VF_FREQ_KHZ_MAX, VF_FREQ_KHZ_MIN,
    VF_VOLTAGE_UV_MAX, VF_VOLTAGE_UV_MIN,
};
pub use telemetry::{
    CpuTelemetry, FrameTelemetry, GpuId, GpuInfo, GpuTelemetry, GpuVendor, TelemetrySnapshot,
};
pub use tuning::{
    CoreClockOffsetMhz, CoreVoltageOffsetMv, FanCurve, FanCurvePoint, FanDutyPct, FanMode,
    FpsLimit, GpuTuningRequest, LimitPriority, MemClockOffsetMhz, PowerLimitPct, TempLimitC,
    VfCurve, VfPoint,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tuning_request_clamps_to_driver_limits() {
        let limits = GpuLimits::default();
        let req = GpuTuningRequest::clamped(
            &limits,
            9_999,
            -9_999,
            Some(500),
            250,
            120,
            LimitPriority::Temp,
            FanMode::Manual(FanDutyPct::clamped_percent(180)),
            Some(9_999),
        );
        assert_eq!(
            req.core_clock_offset_mhz.get(),
            limits.core_clock_offset_mhz.max
        );
        assert_eq!(
            req.mem_clock_offset_mhz.get(),
            limits.mem_clock_offset_mhz.min
        );
        assert_eq!(
            req.core_voltage_offset_mv.unwrap().get(),
            limits.core_voltage_offset_mv.max
        );
        assert_eq!(req.power_limit_pct.get(), limits.power_limit_pct.max);
        assert_eq!(req.temp_limit_c.get(), limits.temp_limit_c.max);
        assert_eq!(req.fps_limit.unwrap().get(), limits.fps_limit.max);
        assert!(matches!(req.fan_mode, FanMode::Manual(d) if d.get() == 100));
    }

    #[test]
    fn vf_point_rejects_out_of_bounds_values() {
        assert!(VfPoint::new_checked(499_999, 1_500_000).is_err());
        assert!(VfPoint::new_checked(1_400_001, 1_500_000).is_err());
        assert!(VfPoint::new_checked(900_000, 99_999).is_err());
        assert!(VfPoint::new_checked(900_000, 4_500_001).is_err());
        assert!(VfPoint::new_checked(875_000, 1_815_000).is_ok());
    }

    #[test]
    fn vf_curve_flatten_and_shift() {
        let mut curve = VfCurve::default_reference();
        curve.flatten_from(3);
        assert_eq!(curve.points()[3].freq_khz, 1_710_000);
        assert_eq!(curve.points()[8].freq_khz, 1_710_000);
        curve.shift_mhz(-50);
        assert_eq!(curve.points()[3].freq_khz, 1_660_000);
    }

    #[test]
    fn fan_curve_interpolates_linearly() {
        let curve = FanCurve::balanced_default();
        assert_eq!(curve.target_duty(20.0), 0.0);
        assert!((curve.target_duty(52.5) - 42.5).abs() < 0.01);
        assert_eq!(curve.target_duty(99.0), 100.0);
    }

    #[test]
    fn config_default_has_five_valid_slots() {
        let cfg = AetherConfig::default();
        assert_eq!(cfg.profiles.len(), 5);
        assert_eq!(cfg.active_profile().unwrap().slot, 1);
        assert_eq!(cfg.active_profile().unwrap().name, "Stock");
        assert!(!cfg.settings.apply_at_startup);
    }
}
