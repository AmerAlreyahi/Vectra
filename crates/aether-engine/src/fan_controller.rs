//! Fan curve hysteresis deadband and slew-rate limiter (Invariant #5).

use aether_core::{FanCurve, FanDutyPct};

/// Stateful fan controller preventing audible oscillation and sudden spikes.
#[derive(Debug, Clone)]
pub struct FanController {
    hysteresis_c: f32,
    slew_pct_per_sec: f32,
    latched_temp_c: Option<f32>,
    current_duty_pct: f32,
}

impl FanController {
    pub const DEFAULT_HYSTERESIS_C: f32 = 2.5;
    pub const DEFAULT_SLEW_PCT_PER_SEC: f32 = 5.0;

    pub fn new(hysteresis_c: f32, slew_pct_per_sec: f32) -> Self {
        Self {
            hysteresis_c: hysteresis_c.max(0.0),
            slew_pct_per_sec: slew_pct_per_sec.max(0.5),
            latched_temp_c: None,
            current_duty_pct: 0.0,
        }
    }

    pub fn current_duty(&self) -> FanDutyPct {
        FanDutyPct::clamped_percent(self.current_duty_pct.round() as u32)
    }

    /// Seed initial duty (e.g., when switching from Auto to Curve).
    pub fn reset(&mut self, initial_duty_pct: f32) {
        self.latched_temp_c = None;
        self.current_duty_pct = initial_duty_pct.clamp(0.0, 100.0);
    }

    /// Advance the fan controller by `dt_secs` at `temp_c` along `curve`.
    pub fn step(&mut self, temp_c: f32, dt_secs: f32, curve: &FanCurve) -> FanDutyPct {
        let eval_temp = match self.latched_temp_c {
            None => {
                self.latched_temp_c = Some(temp_c);
                temp_c
            }
            Some(prev) => {
                if (temp_c - prev).abs() >= self.hysteresis_c {
                    self.latched_temp_c = Some(temp_c);
                    temp_c
                } else {
                    prev
                }
            }
        };

        let target = curve.target_duty(eval_temp).clamp(0.0, 100.0);
        let max_delta = self.slew_pct_per_sec * dt_secs.max(0.0);
        let delta = target - self.current_duty_pct;
        if delta.abs() <= max_delta {
            self.current_duty_pct = target;
        } else {
            self.current_duty_pct += max_delta * delta.signum();
        }
        self.current_duty_pct = self.current_duty_pct.clamp(0.0, 100.0);
        self.current_duty()
    }
}
