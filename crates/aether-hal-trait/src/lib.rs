#![forbid(unsafe_code)]
//! Safe hardware abstraction traits and deterministic `MockGpuBackend`.

use std::sync::{Arc, Mutex};

use aether_core::{
    CpuTelemetry, FanDutyPct, FpsLimit, GpuCapabilities, GpuId, GpuInfo, GpuLimits, GpuTelemetry,
    GpuTuningRequest, GpuVendor, HalError, VfCurve,
};

/// Safe vendor-agnostic GPU control and telemetry interface.
pub trait GpuBackend: Send {
    fn info(&self) -> &GpuInfo;
    fn limits(&self) -> &GpuLimits {
        &self.info().limits
    }
    fn capabilities(&self) -> GpuCapabilities {
        self.info().capabilities
    }
    fn read_telemetry(&mut self) -> Result<GpuTelemetry, HalError>;
    fn apply_tuning(&mut self, request: &GpuTuningRequest) -> Result<(), HalError>;
    fn read_vf_curve(&mut self) -> Result<VfCurve, HalError>;
    fn apply_vf_curve(&mut self, curve: &VfCurve) -> Result<(), HalError>;
    fn set_fan_duty(&mut self, duty: FanDutyPct) -> Result<(), HalError>;
    /// Guaranteed auto-fan restoration hook (Invariant #3).
    fn restore_auto_fans(&mut self) -> Result<(), HalError>;
    fn reset_defaults(&mut self) -> Result<(), HalError>;
}

/// Safe CPU / motherboard sensor interface (PawnIO IOCTL, PDH, or Linux hwmon).
pub trait SensorBackend: Send {
    fn backend_name(&self) -> &'static str;
    fn read_cpu_telemetry(&mut self) -> Result<CpuTelemetry, HalError>;
}

/// Native driver FPS limiter interface (NVAPI DRS / AMD ADLX).
pub trait FpsLimiterBackend: Send {
    fn set_global_fps_limit(&mut self, limit: Option<FpsLimit>) -> Result<(), HalError>;
    fn set_app_fps_limit(
        &mut self,
        exe_name: &str,
        limit: Option<FpsLimit>,
    ) -> Result<(), HalError>;
}

/// Shared inspectable state for deterministic testing with `MockGpuBackend`.
#[derive(Debug, Default)]
pub struct MockGpuState {
    pub temperature_c: f32,
    pub fan_duty_pct: u8,
    pub auto_fan_active: bool,
    pub auto_fan_restore_count: usize,
    pub inject_tdr_once: bool,
    pub fail_next_apply: Option<HalError>,
    pub applied_tuning: Vec<GpuTuningRequest>,
    pub applied_vf_curves: Vec<VfCurve>,
    pub global_fps_limit: Option<FpsLimit>,
    pub app_fps_limits: Vec<(String, Option<FpsLimit>)>,
    pub vf_curve: Option<VfCurve>,
    pub tick: u64,
}

/// Deterministic mock GPU, CPU sensor, and FPS limiter backend.
#[derive(Debug, Clone)]
pub struct MockGpuBackend {
    info: GpuInfo,
    state: Arc<Mutex<MockGpuState>>,
}

impl MockGpuBackend {
    pub fn new_default() -> Self {
        let info = GpuInfo {
            id: GpuId(0),
            vendor: GpuVendor::Mock,
            name: "GeForce RTX 3090 (Simulated)".into(),
            driver_version: "621.47".into(),
            backend_name: "MockGPU".into(),
            vram_total_mb: 24_576,
            limits: GpuLimits::default(),
            capabilities: GpuCapabilities {
                clock_offsets: true,
                voltage_offset: true,
                power_limit: true,
                temp_limit: true,
                manual_fan: true,
                vf_curve_read: true,
                vf_curve_write: true,
                driver_fps_limit: true,
            },
        };
        let state = MockGpuState {
            temperature_c: 61.0,
            fan_duty_pct: 49,
            auto_fan_active: true,
            vf_curve: Some(VfCurve::default_reference()),
            ..MockGpuState::default()
        };
        Self {
            info,
            state: Arc::new(Mutex::new(state)),
        }
    }

    pub fn state_handle(&self) -> Arc<Mutex<MockGpuState>> {
        Arc::clone(&self.state)
    }

    pub fn set_temperature(&self, temp_c: f32) {
        if let Ok(mut s) = self.state.lock() {
            s.temperature_c = temp_c;
        }
    }

    pub fn inject_tdr(&self) {
        if let Ok(mut s) = self.state.lock() {
            s.inject_tdr_once = true;
        }
    }

    pub fn fail_next_apply(&self, err: HalError) {
        if let Ok(mut s) = self.state.lock() {
            s.fail_next_apply = Some(err);
        }
    }

    pub fn auto_fan_restore_count(&self) -> usize {
        self.state
            .lock()
            .map(|s| s.auto_fan_restore_count)
            .unwrap_or(0)
    }

    pub fn applied_tuning_history(&self) -> Vec<GpuTuningRequest> {
        self.state
            .lock()
            .map(|s| s.applied_tuning.clone())
            .unwrap_or_default()
    }
}

impl GpuBackend for MockGpuBackend {
    fn info(&self) -> &GpuInfo {
        &self.info
    }

    fn read_telemetry(&mut self) -> Result<GpuTelemetry, HalError> {
        let mut s = self
            .state
            .lock()
            .map_err(|_| HalError::InvalidState("mock state lock poisoned".into()))?;
        if s.inject_tdr_once {
            s.inject_tdr_once = false;
            return Err(HalError::DeviceResetTdr);
        }
        s.tick = s.tick.wrapping_add(1);
        let wave = ((s.tick as f32) * 0.45).sin();
        let last_core = s
            .applied_tuning
            .last()
            .map(|t| t.core_clock_offset_mhz.get())
            .unwrap_or(0);
        let last_mem = s
            .applied_tuning
            .last()
            .map(|t| t.mem_clock_offset_mhz.get())
            .unwrap_or(0);
        Ok(GpuTelemetry {
            id: self.info.id,
            core_clock_mhz: (1949_i32 + last_core + (wave * 18.0) as i32).max(210) as u32,
            mem_clock_mhz: (9750_i32 + last_mem).max(405) as u32,
            voltage_mv: (875.0 + wave * 10.0) as u32,
            temperature_c: s.temperature_c + wave * 0.8,
            hotspot_temp_c: Some(s.temperature_c + 13.0 + wave * 0.9),
            vram_temp_c: Some(s.temperature_c + 17.0),
            utilization_pct: (84.0 + wave * 4.0).clamp(0.0, 100.0),
            vram_used_mb: 8_420,
            power_watts: (232.0 + wave * 9.0).max(15.0),
            fan_duty_pct: s.fan_duty_pct,
            fan_rpm: Some(900 + u32::from(s.fan_duty_pct) * 11),
        })
    }

    fn apply_tuning(&mut self, request: &GpuTuningRequest) -> Result<(), HalError> {
        let mut s = self
            .state
            .lock()
            .map_err(|_| HalError::InvalidState("mock state lock poisoned".into()))?;
        if let Some(err) = s.fail_next_apply.take() {
            return Err(err);
        }
        s.applied_tuning.push(request.clone());
        match &request.fan_mode {
            aether_core::FanMode::Auto => {
                s.auto_fan_active = true;
            }
            aether_core::FanMode::Manual(duty) => {
                s.auto_fan_active = false;
                s.fan_duty_pct = duty.get() as u8;
            }
            aether_core::FanMode::Curve(_) => {
                s.auto_fan_active = false;
            }
        }
        s.global_fps_limit = request.fps_limit;
        Ok(())
    }

    fn read_vf_curve(&mut self) -> Result<VfCurve, HalError> {
        let s = self
            .state
            .lock()
            .map_err(|_| HalError::InvalidState("mock state lock poisoned".into()))?;
        s.vf_curve
            .clone()
            .ok_or_else(|| HalError::UnsupportedFeature("V-F curve disabled".into()))
    }

    fn apply_vf_curve(&mut self, curve: &VfCurve) -> Result<(), HalError> {
        let mut s = self
            .state
            .lock()
            .map_err(|_| HalError::InvalidState("mock state lock poisoned".into()))?;
        if let Some(err) = s.fail_next_apply.take() {
            return Err(err);
        }
        s.vf_curve = Some(curve.clone());
        s.applied_vf_curves.push(curve.clone());
        Ok(())
    }

    fn set_fan_duty(&mut self, duty: FanDutyPct) -> Result<(), HalError> {
        let mut s = self
            .state
            .lock()
            .map_err(|_| HalError::InvalidState("mock state lock poisoned".into()))?;
        s.auto_fan_active = false;
        s.fan_duty_pct = duty.get().min(100) as u8;
        Ok(())
    }

    fn restore_auto_fans(&mut self) -> Result<(), HalError> {
        let mut s = self
            .state
            .lock()
            .map_err(|_| HalError::InvalidState("mock state lock poisoned".into()))?;
        s.auto_fan_active = true;
        s.auto_fan_restore_count += 1;
        Ok(())
    }

    fn reset_defaults(&mut self) -> Result<(), HalError> {
        let stock = GpuTuningRequest::stock(&self.info.limits);
        self.apply_tuning(&stock)?;
        self.restore_auto_fans()
    }
}

impl SensorBackend for MockGpuBackend {
    fn backend_name(&self) -> &'static str {
        "MockSensors"
    }

    fn read_cpu_telemetry(&mut self) -> Result<CpuTelemetry, HalError> {
        Ok(CpuTelemetry {
            name: "Ryzen 9 7950X (Simulated)".into(),
            source: "MockSensors".into(),
            package_temp_c: Some(58.0),
            utilization_pct: 34.0,
            power_watts: Some(68.0),
            clock_mhz: Some(4850),
            ram_used_gb: 14.2,
            ram_total_gb: 32.0,
        })
    }
}

impl FpsLimiterBackend for MockGpuBackend {
    fn set_global_fps_limit(&mut self, limit: Option<FpsLimit>) -> Result<(), HalError> {
        let mut s = self
            .state
            .lock()
            .map_err(|_| HalError::InvalidState("mock state lock poisoned".into()))?;
        s.global_fps_limit = limit;
        Ok(())
    }

    fn set_app_fps_limit(
        &mut self,
        exe_name: &str,
        limit: Option<FpsLimit>,
    ) -> Result<(), HalError> {
        let mut s = self
            .state
            .lock()
            .map_err(|_| HalError::InvalidState("mock state lock poisoned".into()))?;
        s.app_fps_limits.push((exe_name.to_string(), limit));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mock_backend_tracks_fan_restore_and_tdr() {
        let mut mock = MockGpuBackend::new_default();
        mock.set_fan_duty(FanDutyPct::clamped_percent(80)).unwrap();
        assert_eq!(mock.read_telemetry().unwrap().fan_duty_pct, 80);

        mock.inject_tdr();
        assert_eq!(mock.read_telemetry(), Err(HalError::DeviceResetTdr));
        assert!(mock.read_telemetry().is_ok());

        mock.restore_auto_fans().unwrap();
        assert_eq!(mock.auto_fan_restore_count(), 1);
    }
}
