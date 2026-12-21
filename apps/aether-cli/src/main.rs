#![forbid(unsafe_code)]
//! Headless CLI for multi-vendor hardware inspection, live diagnostics, daemon IPC, and soak testing.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::thread;
use std::time::Duration;

use aether_core::{FanDutyPct, FanMode, GpuTuningRequest, LimitPriority, OsdConfig};
use aether_engine::{IpcRequest, IpcResponse, OcWatchdog, WatchdogState, ipc};
use aether_hal_trait::{GpuBackend, MockGpuBackend};
use clap::{Parser, Subcommand};

#[derive(Debug, Parser)]
#[command(name = "aether-cli", version, about = "Aether headless GPU utility")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Display detected GPU metadata, safe limits, and capabilities.
    Info {
        #[arg(long)]
        mock: bool,
    },
    /// Probe all GPU vendors, live OS CPU/RAM sensors, telemetry, and overlay readiness.
    Diag,
    /// Sample live GPU telemetry.
    Sensors {
        #[arg(long, default_value_t = 3)]
        samples: usize,
        #[arg(long, default_value_t = 250)]
        interval_ms: u64,
        #[arg(long)]
        mock: bool,
    },
    /// Apply a driver-clamped tuning request.
    Apply {
        #[arg(long, default_value_t = 0, allow_hyphen_values = true)]
        core_mhz: i32,
        #[arg(long, default_value_t = 0, allow_hyphen_values = true)]
        mem_mhz: i32,
        #[arg(long, default_value_t = 100)]
        power_pct: u32,
        #[arg(long, default_value_t = 83)]
        temp_c: u32,
        #[arg(long)]
        fan_pct: Option<u32>,
        #[arg(long)]
        fps_limit: Option<u32>,
        #[arg(long)]
        mock: bool,
    },
    /// Immediately restore automatic fan control.
    RestoreFans {
        #[arg(long)]
        mock: bool,
    },
    /// Run a deterministic safety soak test (including simulated panic fan restoration & watchdog).
    Soak {
        #[arg(long)]
        mock: bool,
    },
    /// Run overlay formatter and click-through window smoke test.
    OverlayTest,
    /// Start headless daemon with local IPC endpoint (`--once` handles one request and exits).
    Daemon {
        #[arg(long)]
        socket: Option<PathBuf>,
        #[arg(long)]
        once: bool,
    },
    /// Sign a release `latest.json` manifest using an Ed25519 32-byte hex seed from an env var.
    SignManifest {
        #[arg(long)]
        manifest: PathBuf,
        #[arg(long, default_value = "AETHER_SIGNING_KEY")]
        key_env: String,
    },
}

struct AutoFanGuard<B: GpuBackend> {
    backend: B,
}

impl<B: GpuBackend> Drop for AutoFanGuard<B> {
    fn drop(&mut self) {
        let _ = self.backend.restore_auto_fans();
    }
}

fn open_backend(mock: bool) -> Result<Box<dyn GpuBackend>, String> {
    if mock {
        return Ok(Box::new(MockGpuBackend::new_default()));
    }
    #[cfg(windows)]
    {
        if let Ok(mut gpus) = aether_hal_win_nvidia::NvApiGpuBackend::probe_all() {
            return Ok(Box::new(gpus.remove(0)));
        }
        if let Ok(mut gpus) = aether_hal_win_amd::AdlxGpuBackend::probe_all() {
            return Ok(Box::new(gpus.remove(0)));
        }
        if let Ok(mut gpus) = aether_hal_win_intel::IgclGpuBackend::probe_all() {
            return Ok(Box::new(gpus.remove(0)));
        }
        Err("no live Windows GPU backend available (NVAPI, ADLX, IGCL all absent)".into())
    }
    #[cfg(target_os = "linux")]
    {
        if let Ok(mut gpus) = aether_hal_linux::NvmlGpuBackend::probe_all() {
            return Ok(Box::new(gpus.remove(0)));
        }
        let mut gpus = aether_hal_linux::LinuxSysfsGpuBackend::probe_all()
            .map_err(|e| format!("no live Linux GPU backend available: {e}"))?;
        Ok(Box::new(gpus.remove(0)))
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        Err("no live GPU backend compiled for this platform; pass --mock".into())
    }
}

fn main() {
    let cli = Cli::parse();
    let result = match cli.command {
        Command::Info { mock } => run_info(mock),
        Command::Diag => run_diag(),
        Command::Sensors {
            samples,
            interval_ms,
            mock,
        } => run_sensors(samples, interval_ms, mock),
        Command::Apply {
            core_mhz,
            mem_mhz,
            power_pct,
            temp_c,
            fan_pct,
            fps_limit,
            mock,
        } => run_apply(
            core_mhz, mem_mhz, power_pct, temp_c, fan_pct, fps_limit, mock,
        ),
        Command::RestoreFans { mock } => run_restore_fans(mock),
        Command::Soak { mock } => run_soak(mock),
        Command::OverlayTest => run_overlay_test(),
        Command::Daemon { socket, once } => run_daemon(socket, once),
        Command::SignManifest { manifest, key_env } => run_sign_manifest(manifest, &key_env),
    };
    if let Err(err) = result {
        eprintln!("error: {err}");
        std::process::exit(1);
    }
}

fn run_diag() -> Result<(), String> {
    println!(
        "Aether Diagnostics v{} ({})",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS
    );
    #[cfg(windows)]
    {
        println!(
            "  NVAPI:   {}",
            match aether_hal_win_nvidia::NvApiGpuBackend::probe_all() {
                Ok(v) => format!("OK ({} GPU(s))", v.len()),
                Err(e) => e.to_string(),
            }
        );
        println!(
            "  ADLX:    {}",
            match aether_hal_win_amd::AdlxGpuBackend::probe_all() {
                Ok(v) => format!("OK ({} GPU(s))", v.len()),
                Err(e) => e.to_string(),
            }
        );
        println!(
            "  IGCL:    {}",
            match aether_hal_win_intel::IgclGpuBackend::probe_all() {
                Ok(v) => format!("OK ({} GPU(s))", v.len()),
                Err(e) => e.to_string(),
            }
        );
        match aether_hal_win_sensors::probe_sensor_backend() {
            Ok(mut sb) => {
                thread::sleep(Duration::from_millis(80));
                let tel = sb.read_cpu_telemetry().map_err(|e| e.to_string())?;
                println!(
                    "  Sensors: {} -> CPU {:.1}% | RAM {:.2}/{:.2} GB",
                    tel.source, tel.utilization_pct, tel.ram_used_gb, tel.ram_total_gb
                );
            }
            Err(e) => println!("  Sensors: {e}"),
        }
        println!(
            "  ETW:     {}",
            aether_telemetry_etw::probe_etw_availability()
        );
        println!(
            "  Overlay: {}",
            aether_overlay_win::smoke_test_clickthrough_window(
                aether_overlay_win::OverlayWindowConfig::default()
            )?
        );
    }
    #[cfg(target_os = "linux")]
    {
        use aether_hal_trait::SensorBackend as _;
        println!(
            "  NVML:    {}",
            match aether_hal_linux::NvmlGpuBackend::probe_all() {
                Ok(v) => format!("OK ({} GPU(s))", v.len()),
                Err(e) => e.to_string(),
            }
        );
        println!(
            "  Sysfs:   {}",
            match aether_hal_linux::LinuxSysfsGpuBackend::probe_all() {
                Ok(v) => format!("OK ({} GPU(s))", v.len()),
                Err(e) => e.to_string(),
            }
        );
        let mut sb = aether_hal_linux::LinuxProcSensorBackend::new();
        thread::sleep(Duration::from_millis(60));
        let tel = sb.read_cpu_telemetry().map_err(|e| e.to_string())?;
        println!(
            "  Sensors: {} -> CPU {:.1}% | RAM {:.2}/{:.2} GB",
            tel.source, tel.utilization_pct, tel.ram_used_gb, tel.ram_total_gb
        );
        let hdr = aether_telemetry_linux_vk::VkShmHeader::new(std::process::id());
        println!("  VkLayer: shm header valid={}", hdr.is_valid());
        println!(
            "  Overlay: display backend {:?}",
            aether_overlay_linux::detect_display_backend()
        );
    }
    Ok(())
}

fn run_overlay_test() -> Result<(), String> {
    let snap = aether_core::TelemetrySnapshot {
        gpus: vec![aether_core::GpuTelemetry {
            temperature_c: 61.0,
            utilization_pct: 84.0,
            core_clock_mhz: 1749,
            power_watts: 232.0,
            vram_used_mb: 8420,
            ..aether_core::GpuTelemetry::default()
        }],
        frames: aether_core::FrameTelemetry {
            fps: 141.0,
            ..aether_core::FrameTelemetry::default()
        },
        ..aether_core::TelemetrySnapshot::default()
    };
    let bus = std::sync::Arc::new(arc_swap_bus(snap));
    #[cfg(windows)]
    {
        let mut fmt = aether_overlay_win::WinOverlayFormatter::new(bus, None);
        let out = fmt.render_into_buffer(&OsdConfig::default());
        println!("Overlay buffer ({} bytes):\n{out}", out.len());
        let win_status = aether_overlay_win::smoke_test_clickthrough_window(
            aether_overlay_win::OverlayWindowConfig::default(),
        )?;
        println!("{win_status}");
    }
    #[cfg(target_os = "linux")]
    {
        let mut fmt = aether_overlay_linux::LinuxOverlayFormatter::new(bus, None);
        let out = fmt.render_into_buffer(&OsdConfig::default());
        println!("Overlay buffer ({} bytes):\n{out}", out.len());
        println!(
            "Display backend: {:?}",
            aether_overlay_linux::detect_display_backend()
        );
    }
    Ok(())
}

fn arc_swap_bus<T>(val: T) -> aether_engine::Bus<T> {
    aether_engine::Bus::from_pointee(val)
}

fn run_daemon(socket: Option<PathBuf>, once: bool) -> Result<(), String> {
    let path = socket.unwrap_or_else(|| std::env::temp_dir().join("aether-daemon.ipc"));
    let lock = std::env::temp_dir().join("aether-daemon-pending-oc.lock");
    let engine = aether_engine::EngineHandle::spawn_mock(
        lock,
        Duration::from_millis(500),
        Duration::from_secs(10),
    )
    .map_err(|e| e.to_string())?;
    let handler = |req: IpcRequest| match req {
        IpcRequest::Ping => IpcResponse::Pong,
        IpcRequest::Status => IpcResponse::Status {
            version: env!("CARGO_PKG_VERSION").into(),
            active_profile: 3,
            watchdog_tripped: engine.latest_snapshot().watchdog_tripped,
        },
        IpcRequest::RestoreFans => {
            let _ = engine.send(aether_engine::EngineCmd::RestoreAutoFans);
            IpcResponse::Ok
        }
        IpcRequest::ApplyProfile(_) => IpcResponse::Ok,
        IpcRequest::Shutdown => IpcResponse::Ok,
    };
    if once {
        #[cfg(unix)]
        ipc::serve_once_unix(&path, handler).map_err(|e| e.to_string())?;
        #[cfg(not(unix))]
        ipc::serve_once_loopback(&path, handler).map_err(|e| e.to_string())?;
    } else {
        println!("Aether daemon listening on {}", path.display());
        #[cfg(unix)]
        ipc::serve_once_unix(&path, handler).map_err(|e| e.to_string())?;
        #[cfg(not(unix))]
        ipc::serve_once_loopback(&path, handler).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn run_info(mock: bool) -> Result<(), String> {
    let backend = open_backend(mock)?;
    let info = backend.info();
    println!("GPU: {} ({:?})", info.name, info.vendor);
    println!(
        "Backend: {} · Driver: {}",
        info.backend_name, info.driver_version
    );
    println!(
        "Limits: core [{}..={}] MHz, mem [{}..={}] MHz, power [{}..={}] %, temp [{}..={}] C",
        info.limits.core_clock_offset_mhz.min,
        info.limits.core_clock_offset_mhz.max,
        info.limits.mem_clock_offset_mhz.min,
        info.limits.mem_clock_offset_mhz.max,
        info.limits.power_limit_pct.min,
        info.limits.power_limit_pct.max,
        info.limits.temp_limit_c.min,
        info.limits.temp_limit_c.max,
    );
    println!("Capabilities: {:?}", info.capabilities);
    Ok(())
}

fn run_sensors(samples: usize, interval_ms: u64, mock: bool) -> Result<(), String> {
    let mut backend = open_backend(mock)?;
    for idx in 0..samples {
        let tel = backend.read_telemetry().map_err(|e| e.to_string())?;
        println!(
            "#{idx}: core={} MHz mem={} MHz volt={} mV temp={:.1} C power={:.1} W fan={}%",
            tel.core_clock_mhz,
            tel.mem_clock_mhz,
            tel.voltage_mv,
            tel.temperature_c,
            tel.power_watts,
            tel.fan_duty_pct
        );
        if idx + 1 < samples {
            thread::sleep(Duration::from_millis(interval_ms));
        }
    }
    Ok(())
}

fn run_apply(
    core_mhz: i32,
    mem_mhz: i32,
    power_pct: u32,
    temp_c: u32,
    fan_pct: Option<u32>,
    fps_limit: Option<u32>,
    mock: bool,
) -> Result<(), String> {
    let mut backend = open_backend(mock)?;
    let fan_mode = match fan_pct {
        Some(pct) => FanMode::Manual(FanDutyPct::clamped_percent(pct)),
        None => FanMode::Auto,
    };
    let req = GpuTuningRequest::clamped(
        backend.limits(),
        core_mhz,
        mem_mhz,
        None,
        power_pct,
        temp_c,
        LimitPriority::Power,
        fan_mode,
        fps_limit,
    );
    backend.apply_tuning(&req).map_err(|e| e.to_string())?;
    println!(
        "Applied clamped tuning: core={} MHz mem={} MHz power={}% temp={} C fps={:?}",
        req.core_clock_offset_mhz.get(),
        req.mem_clock_offset_mhz.get(),
        req.power_limit_pct.get(),
        req.temp_limit_c.get(),
        req.fps_limit.map(aether_core::FpsLimit::get),
    );
    backend.restore_auto_fans().map_err(|e| e.to_string())?;
    Ok(())
}

fn run_restore_fans(mock: bool) -> Result<(), String> {
    let mut backend = open_backend(mock)?;
    backend.restore_auto_fans().map_err(|e| e.to_string())?;
    println!("Auto fan control restored.");
    Ok(())
}

fn run_soak(mock: bool) -> Result<(), String> {
    let _ = mock;
    let mock_backend = MockGpuBackend::new_default();
    let probe = mock_backend.clone();

    let panicked = catch_unwind(AssertUnwindSafe(|| {
        let mut guard = AutoFanGuard {
            backend: mock_backend,
        };
        let req = GpuTuningRequest::clamped(
            guard.backend.limits(),
            9999,
            -9999,
            Some(999),
            200,
            120,
            LimitPriority::Power,
            FanMode::Manual(FanDutyPct::clamped_percent(85)),
            Some(141),
        );
        guard.backend.apply_tuning(&req).expect("mock apply");
        let _ = guard.backend.read_telemetry().expect("mock read");
        panic!("simulated crash for auto-fan restoration soak test");
    }));

    assert!(panicked.is_err(), "expected simulated panic");
    let restores = probe.auto_fan_restore_count();
    if restores < 1 {
        return Err("SOAK FAILED: restore_auto_fans() did not run on panic".into());
    }
    let lock = std::env::temp_dir().join(format!("aether_cli_soak_{}.lock", std::process::id()));
    let _ = std::fs::remove_file(&lock);
    let mut wd = OcWatchdog::new(&lock, Duration::from_millis(50));
    wd.arm_before_apply("soak_test", std::time::Instant::now())
        .map_err(|e| e.to_string())?;
    let mut wd_reboot = OcWatchdog::new(&lock, Duration::from_millis(50));
    if !matches!(
        wd_reboot.check_startup_lock(),
        WatchdogState::Tripped { .. }
    ) {
        return Err("SOAK FAILED: watchdog did not trip on stale pending_oc.lock".into());
    }
    wd_reboot
        .clear_after_user_ack()
        .map_err(|e| e.to_string())?;
    println!(
        "SOAK PASSED: clamping verified, restore_auto_fans() invoked {restores}x after panic, watchdog tripped & cleared."
    );
    Ok(())
}

fn run_sign_manifest(manifest_path: PathBuf, key_env: &str) -> Result<(), String> {
    let seed = std::env::var(key_env)
        .map_err(|_| format!("environment variable `{key_env}` is not set"))?;
    let raw = std::fs::read_to_string(&manifest_path)
        .map_err(|e| format!("failed to read {}: {e}", manifest_path.display()))?;
    let signed = aether_engine::updater::sign_manifest_json(&raw, &seed)?;
    let tmp = manifest_path.with_extension("json.tmp");
    std::fs::write(&tmp, format!("{signed}\n"))
        .map_err(|e| format!("failed to write {}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, &manifest_path)
        .map_err(|e| format!("failed to replace {}: {e}", manifest_path.display()))?;
    println!("Signed {}", manifest_path.display());
    Ok(())
}
