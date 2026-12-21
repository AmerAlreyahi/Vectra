//! Dedicated hardware polling OS thread, lock-free `ArcSwap` bus, live overlay orchestration,
//! foreground smart app filtering, and exit safety guards.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use aether_core::{
    FanCurve, FanMode, FrameTelemetry, GpuInfo, GpuTuningRequest, HalError, OsdConfig,
    OverlayState, ProgramRule, TelemetrySnapshot, VfCurve,
};
use aether_hal_trait::{GpuBackend, MockGpuBackend, SensorBackend};
use arc_swap::ArcSwap;
use crossbeam_channel::{Receiver, Sender, bounded};

use crate::app_filter::{AutoProfileSwitcher, SmartAppFilter};
use crate::fan_controller::FanController;
use crate::frametime::FrametimeTracker;
use crate::watchdog::{OcWatchdog, WatchdogState};

/// Indicates whether the running engine uses full live GPU tuning, read-only adapter telemetry, or explicit `--mock`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EngineBackendMode {
    Live,
    LiveReadOnly,
    Mock,
}

struct ReadOnlyNoGpuBackend {
    info: GpuInfo,
}

impl ReadOnlyNoGpuBackend {
    fn new(name: impl Into<String>) -> Self {
        Self {
            info: GpuInfo {
                id: aether_core::GpuId(0),
                vendor: aether_core::GpuVendor::Unknown,
                name: name.into(),
                driver_version: "—".into(),
                backend_name: "Read-Only (No Supported GPU)".into(),
                vram_total_mb: 0,
                limits: aether_core::GpuLimits::default(),
                capabilities: aether_core::GpuCapabilities::default(),
            },
        }
    }
}

impl GpuBackend for ReadOnlyNoGpuBackend {
    fn info(&self) -> &GpuInfo {
        &self.info
    }

    fn read_telemetry(&mut self) -> Result<aether_core::GpuTelemetry, HalError> {
        Ok(aether_core::GpuTelemetry::default())
    }

    fn apply_tuning(&mut self, _request: &GpuTuningRequest) -> Result<(), HalError> {
        Err(HalError::UnsupportedFeature(
            "No supported GPU backend available for tuning".into(),
        ))
    }

    fn read_vf_curve(&mut self) -> Result<VfCurve, HalError> {
        Err(HalError::UnsupportedFeature(
            "No supported GPU backend available".into(),
        ))
    }

    fn apply_vf_curve(&mut self, _curve: &VfCurve) -> Result<(), HalError> {
        Err(HalError::UnsupportedFeature(
            "No supported GPU backend available".into(),
        ))
    }

    fn set_fan_duty(&mut self, _duty: aether_core::FanDutyPct) -> Result<(), HalError> {
        Err(HalError::UnsupportedFeature(
            "No supported GPU backend available".into(),
        ))
    }

    fn restore_auto_fans(&mut self) -> Result<(), HalError> {
        Ok(())
    }

    fn reset_defaults(&mut self) -> Result<(), HalError> {
        Ok(())
    }
}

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
    UpdateOsdConfig(OsdConfig),
    UpdateProgramRules(Vec<ProgramRule>),
    SetPollInterval(Duration),
    RestoreAutoFans,
    ResetDefaults,
    AckWatchdog,
    Shutdown,
}

/// Asynchronous lifecycle and safety events emitted by the engine thread.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineEvent {
    WatchdogTripped {
        reason: String,
    },
    WatchdogCleared,
    TuningApplied,
    ActiveAppChanged {
        exe: Option<String>,
        overlay_allowed: bool,
    },
    Error(String),
}

static PANIC_SHUTDOWN: AtomicBool = AtomicBool::new(false);
static PANIC_HOOK_ONCE: std::sync::Once = std::sync::Once::new();

fn install_panic_restore_hook() {
    PANIC_HOOK_ONCE.call_once(|| {
        let prev = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            PANIC_SHUTDOWN.store(true, Ordering::SeqCst);
            prev(info);
        }));
    });
}

struct FanRestoreGuard {
    gpu: Box<dyn GpuBackend>,
}

impl Drop for FanRestoreGuard {
    fn drop(&mut self) {
        let _ = self.gpu.restore_auto_fans();
    }
}

struct OverlayGuard {
    #[cfg(windows)]
    _win: aether_overlay_win::WinOverlayWorker,
    #[cfg(target_os = "linux")]
    _linux: aether_overlay_linux::LinuxOverlayWorker,
}

struct TelemetryGuard {
    #[cfg(windows)]
    _etw: Option<aether_telemetry_etw::EtwSessionWorker>,
}

/// Handle to the background hardware control, telemetry, and overlay orchestration threads.
pub struct EngineHandle {
    backend_mode: EngineBackendMode,
    gpu_info: GpuInfo,
    all_gpus: Vec<GpuInfo>,
    snapshot: Arc<ArcSwap<TelemetrySnapshot>>,
    osd_cfg: Arc<ArcSwap<OsdConfig>>,
    overlay_allowed: Arc<AtomicBool>,
    cmd_tx: Sender<EngineCmd>,
    event_rx: Receiver<EngineEvent>,
    worker: Option<JoinHandle<()>>,
    _overlay: Option<OverlayGuard>,
    _telemetry: Option<TelemetryGuard>,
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
        Self::spawn_inner(
            EngineBackendMode::Mock,
            gpu,
            vec![gpu_info],
            sensor,
            lock_path,
            poll_interval,
            stability_window,
            OsdConfig::default(),
            Vec::new(),
            false,
            false,
        )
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

    /// Launch mock hardware backend with explicit OSD/program rules and optional live overlay window.
    pub fn spawn_mock_with_options(
        lock_path: PathBuf,
        poll_interval: Duration,
        stability_window: Duration,
        initial_osd: OsdConfig,
        initial_programs: Vec<ProgramRule>,
        spawn_overlay: bool,
    ) -> std::io::Result<Self> {
        let mock = MockGpuBackend::new_default();
        let info = mock.info().clone();
        Self::spawn_inner(
            EngineBackendMode::Mock,
            Box::new(mock.clone()),
            vec![info],
            Some(Box::new(mock)),
            lock_path,
            poll_interval,
            stability_window,
            initial_osd,
            initial_programs,
            spawn_overlay,
            spawn_overlay,
        )
    }

    /// Probe native platform GPU & sensor backends, falling back to `MockGpuBackend` only when allowed.
    pub fn spawn_live(
        lock_path: PathBuf,
        poll_interval: Duration,
        stability_window: Duration,
        initial_osd: OsdConfig,
        initial_programs: Vec<ProgramRule>,
        allow_mock_fallback: bool,
    ) -> std::io::Result<Self> {
        let (mode, gpu, all_gpus, sensor) = probe_platform_hardware(allow_mock_fallback)?;
        Self::spawn_inner(
            mode,
            gpu,
            all_gpus,
            sensor,
            lock_path,
            poll_interval,
            stability_window,
            initial_osd,
            initial_programs,
            true,
            false,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn spawn_inner(
        backend_mode: EngineBackendMode,
        gpu: Box<dyn GpuBackend>,
        all_gpus: Vec<GpuInfo>,
        sensor: Option<Box<dyn SensorBackend>>,
        lock_path: PathBuf,
        poll_interval: Duration,
        stability_window: Duration,
        initial_osd: OsdConfig,
        initial_programs: Vec<ProgramRule>,
        spawn_overlay: bool,
        show_overlay_in_demo: bool,
    ) -> std::io::Result<Self> {
        let gpu_info = gpu.info().clone();
        let snapshot = Arc::new(ArcSwap::from_pointee(TelemetrySnapshot::default()));
        let osd_cfg = Arc::new(ArcSwap::from_pointee(initial_osd));
        let overlay_allowed = Arc::new(AtomicBool::new(show_overlay_in_demo));
        let (cmd_tx, cmd_rx) = bounded::<EngineCmd>(64);
        let (event_tx, event_rx) = bounded::<EngineEvent>(64);

        let (ft_tx, ft_rx) = rtrb::RingBuffer::<f32>::new(512);
        #[cfg(windows)]
        let telemetry_guard = if spawn_overlay && backend_mode == EngineBackendMode::Live {
            Some(TelemetryGuard {
                _etw: aether_telemetry_etw::EtwSessionWorker::spawn(ft_tx).ok(),
            })
        } else {
            drop(ft_tx);
            None
        };
        #[cfg(not(windows))]
        let telemetry_guard = {
            drop(ft_tx);
            Some(TelemetryGuard {})
        };

        let overlay_guard = if spawn_overlay {
            #[cfg(windows)]
            {
                aether_overlay_win::WinOverlayWorker::spawn(
                    Arc::clone(&snapshot),
                    Arc::clone(&osd_cfg),
                    Arc::clone(&overlay_allowed),
                    aether_overlay_win::OverlayWindowConfig::default(),
                    Duration::from_millis(250),
                    None,
                )
                .ok()
                .map(|w| OverlayGuard { _win: w })
            }
            #[cfg(target_os = "linux")]
            {
                aether_overlay_linux::LinuxOverlayWorker::spawn(
                    Arc::clone(&snapshot),
                    Arc::clone(&osd_cfg),
                    Arc::clone(&overlay_allowed),
                    Duration::from_millis(250),
                )
                .ok()
                .map(|w| OverlayGuard { _linux: w })
            }
            #[cfg(not(any(windows, target_os = "linux")))]
            {
                None
            }
        } else {
            None
        };

        let snap_clone = Arc::clone(&snapshot);
        let osd_clone = Arc::clone(&osd_cfg);
        let allowed_clone = Arc::clone(&overlay_allowed);
        let worker = thread::Builder::new()
            .name("aether-hw-poll".into())
            .spawn(move || {
                run_worker(
                    gpu,
                    sensor,
                    snap_clone,
                    osd_clone,
                    allowed_clone,
                    cmd_rx,
                    event_tx,
                    lock_path,
                    poll_interval,
                    stability_window,
                    initial_programs,
                    ft_rx,
                    show_overlay_in_demo,
                );
            })?;

        Ok(Self {
            backend_mode,
            gpu_info,
            all_gpus,
            snapshot,
            osd_cfg,
            overlay_allowed,
            cmd_tx,
            event_rx,
            worker: Some(worker),
            _overlay: overlay_guard,
            _telemetry: telemetry_guard,
        })
    }

    pub fn backend_mode(&self) -> EngineBackendMode {
        self.backend_mode
    }

    pub fn gpu_info(&self) -> &GpuInfo {
        &self.gpu_info
    }

    pub fn all_gpus(&self) -> &[GpuInfo] {
        &self.all_gpus
    }

    pub fn latest_snapshot(&self) -> Arc<TelemetrySnapshot> {
        self.snapshot.load_full()
    }

    pub fn snapshot_bus(&self) -> Arc<ArcSwap<TelemetrySnapshot>> {
        Arc::clone(&self.snapshot)
    }

    pub fn osd_config_bus(&self) -> Arc<ArcSwap<OsdConfig>> {
        Arc::clone(&self.osd_cfg)
    }

    pub fn overlay_allowed(&self) -> bool {
        self.overlay_allowed.load(Ordering::Relaxed)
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
        self._overlay = None;
        self._telemetry = None;
    }
}

impl Drop for EngineHandle {
    fn drop(&mut self) {
        self.shutdown();
    }
}

type ProbedHardware = (
    EngineBackendMode,
    Box<dyn GpuBackend>,
    Vec<GpuInfo>,
    Option<Box<dyn SensorBackend>>,
);

fn probe_platform_hardware(allow_mock_fallback: bool) -> std::io::Result<ProbedHardware> {
    #[cfg(windows)]
    {
        let sensor: Option<Box<dyn SensorBackend>> =
            aether_hal_win_sensors::probe_sensor_backend().ok();
        if let Ok(mut gpus) = aether_hal_win_nvidia::NvApiGpuBackend::probe_all() {
            let infos: Vec<GpuInfo> = gpus.iter().map(|g| g.info().clone()).collect();
            return Ok((
                EngineBackendMode::Live,
                Box::new(gpus.remove(0)),
                infos,
                sensor,
            ));
        }
        if let Ok(mut gpus) = aether_hal_win_amd::AdlxGpuBackend::probe_all() {
            let infos: Vec<GpuInfo> = gpus.iter().map(|g| g.info().clone()).collect();
            return Ok((
                EngineBackendMode::LiveReadOnly,
                Box::new(gpus.remove(0)),
                infos,
                sensor,
            ));
        }
        if let Ok(mut gpus) = aether_hal_win_intel::IgclGpuBackend::probe_all() {
            let infos: Vec<GpuInfo> = gpus.iter().map(|g| g.info().clone()).collect();
            return Ok((
                EngineBackendMode::LiveReadOnly,
                Box::new(gpus.remove(0)),
                infos,
                sensor,
            ));
        }
        if let Ok(mut gpus) = aether_hal_win_sensors::WindowsDisplayAdapterBackend::probe_all() {
            let infos: Vec<GpuInfo> = gpus.iter().map(|g| g.info().clone()).collect();
            return Ok((
                EngineBackendMode::LiveReadOnly,
                Box::new(gpus.remove(0)),
                infos,
                sensor,
            ));
        }
        if allow_mock_fallback {
            let mock = MockGpuBackend::new_default();
            let info = mock.info().clone();
            return Ok((EngineBackendMode::Mock, Box::new(mock), vec![info], sensor));
        }
        let ro = ReadOnlyNoGpuBackend::new("No Supported GPU Detected");
        let info = ro.info().clone();
        Ok((
            EngineBackendMode::LiveReadOnly,
            Box::new(ro),
            vec![info],
            sensor,
        ))
    }
    #[cfg(target_os = "linux")]
    {
        let sensor: Option<Box<dyn SensorBackend>> =
            Some(Box::new(aether_hal_linux::LinuxProcSensorBackend::new()));
        if let Ok(mut gpus) = aether_hal_linux::NvmlGpuBackend::probe_all() {
            let infos: Vec<GpuInfo> = gpus.iter().map(|g| g.info().clone()).collect();
            return Ok((
                EngineBackendMode::LiveReadOnly,
                Box::new(gpus.remove(0)),
                infos,
                sensor,
            ));
        }
        if let Ok(mut gpus) = aether_hal_linux::LinuxSysfsGpuBackend::probe_all() {
            let infos: Vec<GpuInfo> = gpus.iter().map(|g| g.info().clone()).collect();
            return Ok((
                EngineBackendMode::LiveReadOnly,
                Box::new(gpus.remove(0)),
                infos,
                sensor,
            ));
        }
        if allow_mock_fallback {
            let mock = MockGpuBackend::new_default();
            let info = mock.info().clone();
            return Ok((EngineBackendMode::Mock, Box::new(mock), vec![info], sensor));
        }
        let ro = ReadOnlyNoGpuBackend::new("No Supported GPU Detected");
        let info = ro.info().clone();
        Ok((
            EngineBackendMode::LiveReadOnly,
            Box::new(ro),
            vec![info],
            sensor,
        ))
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        if allow_mock_fallback {
            let mock = MockGpuBackend::new_default();
            let info = mock.info().clone();
            Ok((
                EngineBackendMode::Mock,
                Box::new(mock.clone()),
                vec![info],
                Some(Box::new(mock)),
            ))
        } else {
            let ro = ReadOnlyNoGpuBackend::new("No Supported GPU Detected");
            let info = ro.info().clone();
            Ok((
                EngineBackendMode::LiveReadOnly,
                Box::new(ro),
                vec![info],
                None,
            ))
        }
    }
}

fn detect_foreground_app(rules: &[ProgramRule]) -> Option<String> {
    #[cfg(windows)]
    {
        let _ = rules;
        aether_overlay_win::foreground_process_name()
    }
    #[cfg(target_os = "linux")]
    {
        let active_exes: Vec<String> = rules
            .iter()
            .filter(|r| r.overlay_state == OverlayState::Active)
            .map(|r| r.exe_name.clone())
            .collect();
        aether_hal_linux::detect_active_game_process(&active_exes)
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let _ = rules;
        None
    }
}

#[allow(clippy::too_many_arguments)]
fn run_worker(
    gpu: Box<dyn GpuBackend>,
    mut sensor: Option<Box<dyn SensorBackend>>,
    snapshot: Arc<ArcSwap<TelemetrySnapshot>>,
    osd_cfg: Arc<ArcSwap<OsdConfig>>,
    overlay_allowed: Arc<AtomicBool>,
    cmd_rx: Receiver<EngineCmd>,
    event_tx: Sender<EngineEvent>,
    lock_path: PathBuf,
    mut poll_interval: Duration,
    stability_window: Duration,
    initial_programs: Vec<ProgramRule>,
    mut ft_rx: rtrb::Consumer<f32>,
    show_overlay_in_demo: bool,
) {
    install_panic_restore_hook();
    let mut guard = FanRestoreGuard { gpu };
    let mut watchdog = OcWatchdog::new(lock_path, stability_window);
    if let WatchdogState::Tripped { reason } = watchdog.check_startup_lock() {
        snapshot.store(Arc::new(TelemetrySnapshot {
            watchdog_tripped: true,
            ..TelemetrySnapshot::default()
        }));
        let _ = event_tx.try_send(EngineEvent::WatchdogTripped { reason });
    }

    let mut active_fan_curve: Option<FanCurve> = None;
    let mut fan_err_reported = false;
    let mut fan_ctrl = FanController::new(
        FanController::DEFAULT_HYSTERESIS_C,
        FanController::DEFAULT_SLEW_PCT_PER_SEC,
    );
    let mut last_fan_duty: Option<u8> = None;
    let mut filter = SmartAppFilter::new(initial_programs, true);
    let mut _switcher = AutoProfileSwitcher::new(1, 3);
    let mut ft_tracker = FrametimeTracker::new(256);
    #[cfg(target_os = "linux")]
    let mut last_vk_seq: u64 = 0;
    let mut last_active_app: Option<String> = None;
    let mut last_tick = Instant::now();

    loop {
        if PANIC_SHUTDOWN.load(Ordering::Relaxed) {
            break;
        }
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
                            FanMode::Curve(curve) => {
                                if let Some(duty) = last_fan_duty {
                                    fan_ctrl.reset(duty.into());
                                }
                                Some(curve)
                            }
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
                if watchdog.is_tripped() {
                    let _ = event_tx.try_send(EngineEvent::Error(
                        "Cannot apply fan curve while watchdog is tripped; acknowledge first."
                            .into(),
                    ));
                    continue;
                }
                if let Err(err) = watchdog.arm_before_apply("fan_curve_apply", Instant::now()) {
                    let _ = event_tx.try_send(EngineEvent::Error(format!(
                        "watchdog lock write failed: {err}"
                    )));
                    continue;
                }
                fan_ctrl = FanController::new(hysteresis_c, slew_pct_per_sec);
                if let Some(duty) = last_fan_duty {
                    fan_ctrl.reset(duty.into());
                }
                fan_err_reported = false;
                active_fan_curve = Some(curve);
                let _ = event_tx.try_send(EngineEvent::TuningApplied);
            }
            Ok(EngineCmd::UpdateOsdConfig(cfg)) => {
                osd_cfg.store(Arc::new(cfg));
            }
            Ok(EngineCmd::UpdateProgramRules(rules)) => {
                filter = SmartAppFilter::new(rules, true);
            }
            Ok(EngineCmd::SetPollInterval(interval)) => {
                poll_interval = interval.clamp(Duration::from_millis(100), Duration::from_secs(5));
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

        let fg_app = detect_foreground_app(filter.rules());
        let allowed = match fg_app.as_deref() {
            Some(exe) => {
                let decision = filter.evaluate_process(exe, None);
                let _ = _switcher.on_foreground(&filter, exe, None);
                decision.overlay_state == OverlayState::Active || show_overlay_in_demo
            }
            None => show_overlay_in_demo,
        };
        overlay_allowed.store(allowed, Ordering::Relaxed);
        if fg_app != last_active_app {
            last_active_app = fg_app.clone();
            let _ = event_tx.try_send(EngineEvent::ActiveAppChanged {
                exe: fg_app.clone(),
                overlay_allowed: allowed,
            });
        }

        let _ = ft_tracker.drain_from(&mut ft_rx);
        #[cfg(target_os = "linux")]
        if let Some(hdr) = aether_telemetry_linux_vk::read_shm_file(std::path::Path::new(
            aether_telemetry_linux_vk::DEFAULT_SHM_PATH,
        )) && hdr.write_seq != last_vk_seq
            && hdr.last_frametime_us > 0
        {
            last_vk_seq = hdr.write_seq;
            ft_tracker.push_ms((hdr.last_frametime_us as f32) / 1000.0);
        }
        let frames: FrameTelemetry = ft_tracker.snapshot();

        match guard.gpu.read_telemetry() {
            Ok(gpu_tel) => {
                if gpu_tel.fan_duty_pct > 0 {
                    last_fan_duty = Some(gpu_tel.fan_duty_pct);
                }
                if let Some(curve) = &active_fan_curve
                    && gpu_tel.temperature_c > 0.0
                {
                    let target = fan_ctrl.step(gpu_tel.temperature_c, dt, curve);
                    match guard.gpu.set_fan_duty(target) {
                        Ok(()) => {
                            fan_err_reported = false;
                        }
                        Err(err) => {
                            if !fan_err_reported {
                                fan_err_reported = true;
                                let _ = event_tx.try_send(EngineEvent::Error(format!(
                                    "fan duty write failed: {err}"
                                )));
                            }
                        }
                    }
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
                    frames,
                    watchdog_tripped: watchdog.is_tripped(),
                    active_app: fg_app,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toml_deserialize_rejects_empty_or_invalid_curves() {
        assert!(toml::from_str::<FanCurve>("points = []").is_err());
        assert!(toml::from_str::<FanCurve>("points = [{ temp_c = 40, duty_pct = 50 }]").is_err());
        assert!(toml::from_str::<VfCurve>("points = []").is_err());
        assert!(
            toml::from_str::<VfCurve>(
                "points = [{ voltage_uv = 100, freq_khz = 1000000 }, { voltage_uv = 800000, freq_khz = 1500000 }]"
            )
            .is_err()
        );
        let ok = FanCurve::balanced_default();
        let encoded = toml::to_string(&ok).expect("serialize");
        let decoded: FanCurve = toml::from_str(&encoded).expect("deserialize");
        assert_eq!(decoded, ok);
    }

    #[test]
    fn set_fan_curve_is_blocked_while_watchdog_tripped() {
        struct LockCleanup(PathBuf);
        impl Drop for LockCleanup {
            fn drop(&mut self) {
                let _ = std::fs::remove_file(&self.0);
            }
        }
        let lock = std::env::temp_dir().join(format!(
            "aether-fan-watchdog-test-{}.lock",
            std::process::id()
        ));
        let _cleanup = LockCleanup(lock.clone());
        let _ = std::fs::remove_file(&lock);
        std::fs::write(&lock, "simulated-crash").expect("write lock");

        let engine = EngineHandle::spawn_mock_with_options(
            lock.clone(),
            Duration::from_millis(50),
            Duration::from_secs(10),
            OsdConfig::default(),
            Vec::new(),
            false,
        )
        .expect("spawn mock engine");

        // Wait briefly for worker startup to inspect lock and emit WatchdogTripped.
        let mut saw_startup_trip = false;
        let deadline = Instant::now() + Duration::from_secs(2);
        while Instant::now() < deadline {
            if let Some(EngineEvent::WatchdogTripped { .. }) = engine.try_recv_event() {
                saw_startup_trip = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(15));
        }
        assert!(saw_startup_trip, "expected startup WatchdogTripped event");
        assert!(engine.latest_snapshot().watchdog_tripped);

        engine
            .send(EngineCmd::SetFanCurve {
                curve: FanCurve::balanced_default(),
                hysteresis_c: 2.5,
                slew_pct_per_sec: 5.0,
            })
            .expect("send SetFanCurve");

        let mut saw_fan_blocked = false;
        let deadline2 = Instant::now() + Duration::from_secs(2);
        while Instant::now() < deadline2 {
            if let Some(EngineEvent::Error(reason)) = engine.try_recv_event()
                && reason.contains("fan curve")
            {
                saw_fan_blocked = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(15));
        }
        assert!(
            saw_fan_blocked,
            "expected SetFanCurve to emit Error while watchdog is tripped"
        );
    }
}
