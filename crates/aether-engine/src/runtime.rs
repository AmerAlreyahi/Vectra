//! Dedicated hardware polling OS thread, lock-free `ArcSwap` bus, and exit safety guards.

use std::path::PathBuf;
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use aether_core::{
    FanCurve, FanMode, GpuInfo, GpuTuningRequest, HalError, TelemetrySnapshot, VfCurve,
};
use aether_hal_trait::{GpuBackend, MockGpuBackend, SensorBackend};
use arc_swap::ArcSwap;
use crossbeam_channel::{Receiver, Sender, bounded};

use crate::fan_controller::FanController;
use crate::watchdog::{OcWatchdog, WatchdogState};

/// Commands dispatched from UI or CLI to the dedicated hardware thread.
#[derive(Debug, Clone)]
pub enum EngineCmd {
    ApplyTuning(GpuTuningRequest),
    ApplyVfCurve(VfCurve),
    SetFanCurve {
        curve: FanCurve,
        hysteresis_c: f32,
        slew_pct_per_sec: f32,
    },
    RestoreAutoFans,
    ResetDefaults,
    AckWatchdog,
    Shutdown,
}

/// Asynchronous lifecycle and safety events emitted by the engine thread.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineEvent {
    WatchdogTripped { reason: String },
    WatchdogCleared,
    TuningApplied,
    Error(String),
}

struct FanRestoreGuard {
    gpu: Box<dyn GpuBackend>,
}

impl Drop for FanRestoreGuard {
    fn drop(&mut self) {
        let _ = self.gpu.restore_auto_fans();
    }
}

/// Handle to the background hardware control & telemetry thread.
pub struct EngineHandle {
    gpu_info: GpuInfo,
    snapshot: Arc<ArcSwap<TelemetrySnapshot>>,
    cmd_tx: Sender<EngineCmd>,
    event_rx: Receiver<EngineEvent>,
    worker: Option<JoinHandle<()>>,
}

impl EngineHandle {
    pub fn spawn(
        gpu: Box<dyn GpuBackend>,
        sensor: Option<Box<dyn SensorBackend>>,
        lock_path: PathBuf,
        poll_interval: Duration,
        stability_window: Duration,
    ) -> std::io::Result<Self> {
        let gpu_info = gpu.info().clone();
        let snapshot = Arc::new(ArcSwap::from_pointee(TelemetrySnapshot::default()));
        let (cmd_tx, cmd_rx) = bounded::<EngineCmd>(64);
        let (event_tx, event_rx) = bounded::<EngineEvent>(64);

        let snap_clone = Arc::clone(&snapshot);
        let worker = thread::Builder::new()
            .name("aether-hw-poll".into())
            .spawn(move || {
                run_worker(
                    gpu,
                    sensor,
                    snap_clone,
                    cmd_rx,
                    event_tx,
                    lock_path,
                    poll_interval,
                    stability_window,
                );
            })?;

        Ok(Self {
            gpu_info,
            snapshot,
            cmd_tx,
            event_rx,
            worker: Some(worker),
        })
    }

    /// Convenience launcher backed by `MockGpuBackend` so UI crates never import `aether-hal-trait`.
    pub fn spawn_mock(
        lock_path: PathBuf,
        poll_interval: Duration,
        stability_window: Duration,
    ) -> std::io::Result<Self> {
        let mock = MockGpuBackend::new_default();
        Self::spawn(
            Box::new(mock.clone()),
            Some(Box::new(mock)),
            lock_path,
            poll_interval,
            stability_window,
        )
    }

    pub fn gpu_info(&self) -> &GpuInfo {
        &self.gpu_info
    }

    pub fn latest_snapshot(&self) -> Arc<TelemetrySnapshot> {
        self.snapshot.load_full()
    }

    pub fn snapshot_bus(&self) -> Arc<ArcSwap<TelemetrySnapshot>> {
        Arc::clone(&self.snapshot)
    }

    pub fn send(&self, cmd: EngineCmd) -> Result<(), String> {
        self.cmd_tx
            .try_send(cmd)
            .map_err(|e| format!("engine command queue unavailable: {e}"))
    }

    pub fn try_recv_event(&self) -> Option<EngineEvent> {
        self.event_rx.try_recv().ok()
    }

    pub fn shutdown(&mut self) {
        let _ = self.cmd_tx.send(EngineCmd::Shutdown);
        if let Some(handle) = self.worker.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for EngineHandle {
    fn drop(&mut self) {
        self.shutdown();
    }
}

#[allow(clippy::too_many_arguments)]
fn run_worker(
    gpu: Box<dyn GpuBackend>,
    mut sensor: Option<Box<dyn SensorBackend>>,
    snapshot: Arc<ArcSwap<TelemetrySnapshot>>,
    cmd_rx: Receiver<EngineCmd>,
    event_tx: Sender<EngineEvent>,
    lock_path: PathBuf,
    poll_interval: Duration,
    stability_window: Duration,
) {
    let mut guard = FanRestoreGuard { gpu };
    let mut watchdog = OcWatchdog::new(lock_path, stability_window);
    if let WatchdogState::Tripped { reason } = watchdog.check_startup_lock() {
        let _ = event_tx.try_send(EngineEvent::WatchdogTripped { reason });
    }

    let mut active_fan_curve: Option<FanCurve> = None;
    let mut fan_ctrl = FanController::new(
        FanController::DEFAULT_HYSTERESIS_C,
        FanController::DEFAULT_SLEW_PCT_PER_SEC,
    );
    let mut last_tick = Instant::now();

    loop {
        match cmd_rx.recv_timeout(poll_interval) {
            Ok(EngineCmd::Shutdown) => break,
            Ok(EngineCmd::ApplyTuning(req)) => {
                if let Err(err) = watchdog.arm_before_apply("tuning_apply", Instant::now()) {
                    let _ = event_tx.try_send(EngineEvent::Error(format!(
                        "watchdog lock write failed: {err}"
                    )));
                    continue;
                }
                match guard.gpu.apply_tuning(&req) {
                    Ok(()) => {
                        active_fan_curve = match req.fan_mode {
                            FanMode::Curve(curve) => Some(curve),
                            _ => None,
                        };
                        let _ = event_tx.try_send(EngineEvent::TuningApplied);
                    }
                    Err(err) => {
                        watchdog.record_fault();
                        let _ = event_tx.try_send(EngineEvent::Error(err.to_string()));
                    }
                }
            }
            Ok(EngineCmd::ApplyVfCurve(curve)) => {
                if let Err(err) = watchdog.arm_before_apply("vf_curve_apply", Instant::now()) {
                    let _ = event_tx.try_send(EngineEvent::Error(format!(
                        "watchdog lock write failed: {err}"
                    )));
                    continue;
                }
                if let Err(err) = guard.gpu.apply_vf_curve(&curve) {
                    watchdog.record_fault();
                    let _ = event_tx.try_send(EngineEvent::Error(err.to_string()));
                } else {
                    let _ = event_tx.try_send(EngineEvent::TuningApplied);
                }
            }
            Ok(EngineCmd::SetFanCurve {
                curve,
                hysteresis_c,
                slew_pct_per_sec,
            }) => {
                fan_ctrl = FanController::new(hysteresis_c, slew_pct_per_sec);
                active_fan_curve = Some(curve);
            }
            Ok(EngineCmd::RestoreAutoFans) => {
                active_fan_curve = None;
                if let Err(err) = guard.gpu.restore_auto_fans() {
                    let _ = event_tx.try_send(EngineEvent::Error(err.to_string()));
                }
            }
            Ok(EngineCmd::ResetDefaults) => {
                active_fan_curve = None;
                if let Err(err) = guard.gpu.reset_defaults() {
                    let _ = event_tx.try_send(EngineEvent::Error(err.to_string()));
                }
            }
            Ok(EngineCmd::AckWatchdog) => {
                if let Err(err) = watchdog.clear_after_user_ack() {
                    let _ = event_tx.try_send(EngineEvent::Error(err.to_string()));
                } else {
                    let _ = event_tx.try_send(EngineEvent::WatchdogCleared);
                }
            }
            Err(crossbeam_channel::RecvTimeoutError::Timeout) => {}
            Err(crossbeam_channel::RecvTimeoutError::Disconnected) => break,
        }

        let now = Instant::now();
        let dt = now.duration_since(last_tick).as_secs_f32().max(0.05);
        last_tick = now;

        match guard.gpu.read_telemetry() {
            Ok(gpu_tel) => {
                if let Some(curve) = &active_fan_curve {
                    let target = fan_ctrl.step(gpu_tel.temperature_c, dt, curve);
                    let _ = guard.gpu.set_fan_duty(target);
                }
                if watchdog.record_healthy_tick(now) {
                    let _ = event_tx.try_send(EngineEvent::WatchdogCleared);
                }
                let cpu = sensor
                    .as_mut()
                    .and_then(|s| s.read_cpu_telemetry().ok())
                    .unwrap_or_default();
                let ts = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|d| d.as_millis() as u64)
                    .unwrap_or(0);
                snapshot.store(Arc::new(TelemetrySnapshot {
                    timestamp_ms: ts,
                    gpus: vec![gpu_tel],
                    cpu,
                    frames: aether_core::FrameTelemetry::default(),
                    watchdog_tripped: watchdog.is_tripped(),
                    active_app: None,
                }));
            }
            Err(HalError::DeviceResetTdr) => {
                watchdog.record_fault();
                let _ = event_tx.try_send(EngineEvent::Error("GPU TDR reset detected".into()));
            }
            Err(err) => {
                watchdog.record_fault();
                let _ = event_tx.try_send(EngineEvent::Error(err.to_string()));
            }
        }
    }
    // `guard` drops here, guaranteeing `restore_auto_fans()`.
}
