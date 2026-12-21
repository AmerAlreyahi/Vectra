//! Two-phase overclock crash watchdog (Invariant #2).
//!
//! Writes `pending_oc.lock` and calls `File::sync_all()` before any overclock
//! or V-F curve apply. Clears the lock only after `stability_window`
//! consecutive seconds (default: 10 s) of healthy telemetry without TDR resets.

use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Startup status reported when checking for an existing `pending_oc.lock`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WatchdogState {
    Clean,
    Armed { since: Instant },
    Tripped { reason: String },
}

/// Manages `pending_oc.lock` across GPU tuning applies and telemetry ticks.
#[derive(Debug)]
pub struct OcWatchdog {
    lock_path: PathBuf,
    stability_window: Duration,
    armed_since: Option<Instant>,
    healthy_since: Option<Instant>,
    tripped: bool,
}

impl OcWatchdog {
    pub const DEFAULT_STABILITY_WINDOW: Duration = Duration::from_secs(10);

    pub fn new(lock_path: impl Into<PathBuf>, stability_window: Duration) -> Self {
        Self {
            lock_path: lock_path.into(),
            stability_window,
            armed_since: None,
            healthy_since: None,
            tripped: false,
        }
    }

    pub fn lock_path(&self) -> &Path {
        &self.lock_path
    }

    pub fn is_tripped(&self) -> bool {
        self.tripped
    }

    pub fn is_armed(&self) -> bool {
        self.armed_since.is_some() || self.lock_path.exists()
    }

    /// Inspect startup state. If `pending_oc.lock` already exists, refuse
    /// automatic overclock replay and transition to `Tripped`.
    pub fn check_startup_lock(&mut self) -> WatchdogState {
        if self.lock_path.exists() {
            let reason = fs::read_to_string(&self.lock_path)
                .unwrap_or_else(|_| "previous session ended before stability window".into());
            self.tripped = true;
            return WatchdogState::Tripped {
                reason: reason.trim().to_string(),
            };
        }
        self.tripped = false;
        WatchdogState::Clean
    }

    /// Phase 1: Durably write and fsync `pending_oc.lock` before invoking the HAL.
    /// Refuses to arm while a previous crash lock is still tripped and unacknowledged.
    pub fn arm_before_apply(&mut self, summary: &str, now: Instant) -> std::io::Result<()> {
        if self.tripped {
            return Err(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                "watchdog tripped: acknowledge safe-mode alert before applying tuning",
            ));
        }
        if let Some(parent) = self.lock_path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)?;
        }
        let mut file = File::create(&self.lock_path)?;
        writeln!(file, "{summary}")?;
        file.sync_all()?;
        self.armed_since = Some(now);
        self.healthy_since = None;
        Ok(())
    }

    /// Phase 2: Record a healthy telemetry tick. Returns `true` when the lock
    /// is cleared after `stability_window` consecutive healthy seconds.
    pub fn record_healthy_tick(&mut self, now: Instant) -> bool {
        if self.armed_since.is_none() {
            return false;
        }
        let start = *self.healthy_since.get_or_insert(now);
        if now.duration_since(start) >= self.stability_window {
            let _ = fs::remove_file(&self.lock_path);
            self.armed_since = None;
            self.healthy_since = None;
            return true;
        }
        false
    }

    /// Any GPU fault / TDR reset clears consecutive healthy progress while keeping the lock armed.
    pub fn record_fault(&mut self) {
        self.healthy_since = None;
    }

    /// Clear a tripped lock only after explicit user acknowledgement.
    pub fn clear_after_user_ack(&mut self) -> std::io::Result<()> {
        if self.lock_path.exists() {
            fs::remove_file(&self.lock_path)?;
        }
        self.armed_since = None;
        self.healthy_since = None;
        self.tripped = false;
        Ok(())
    }
}
