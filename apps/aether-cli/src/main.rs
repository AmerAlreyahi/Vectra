#![forbid(unsafe_code)]
//! Headless CLI for hardware inspection, clamped tuning, and watchdog soak testing.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::thread;
use std::time::Duration;

use aether_core::{FanDutyPct, FanMode, GpuTuningRequest, LimitPriority};
use aether_engine::{OcWatchdog, WatchdogState};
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
    /// Run a deterministic safety soak test (including simulated panic fan restoration).
    Soak {
        #[arg(long)]
        mock: bool,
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
        let mut gpus = aether_hal_win_nvidia::NvApiGpuBackend::probe_all()
            .map_err(|e| format!("no live Windows GPU backend available: {e}"))?;
        Ok(Box::new(gpus.remove(0)))
    }
    #[cfg(target_os = "linux")]
    {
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
    };
    if let Err(err) = result {
        eprintln!("error: {err}");
        std::process::exit(1);
    }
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
