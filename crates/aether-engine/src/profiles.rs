//! Atomic TOML configuration and Slots 1–5 profile store (`ARC-16`).

use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

use aether_core::{AetherConfig, CoreError, ProfileSlot};

/// Atomic persistence wrapper for `aether.toml`.
#[derive(Debug, Clone)]
pub struct ProfileStore {
    path: PathBuf,
}

impl ProfileStore {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    /// Resolve standard OS-local configuration directory (`%APPDATA%\Aether` or `$XDG_CONFIG_HOME/aether`).
    pub fn default_config_dir() -> PathBuf {
        #[cfg(windows)]
        if let Some(appdata) = std::env::var_os("APPDATA") {
            return PathBuf::from(appdata).join("Aether");
        }
        #[cfg(not(windows))]
        {
            if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME") {
                return PathBuf::from(xdg).join("aether");
            }
            if let Some(home) = std::env::var_os("HOME") {
                return PathBuf::from(home).join(".config").join("aether");
            }
        }
        std::env::temp_dir().join("aether")
    }

    pub fn default_config_path() -> PathBuf {
        Self::default_config_dir().join("aether.toml")
    }

    pub fn default_lock_path() -> PathBuf {
        Self::default_config_dir().join("pending_oc.lock")
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Load configuration from disk, returning defaults if the file does not exist.
    pub fn load(&self) -> Result<AetherConfig, CoreError> {
        if !self.path.exists() {
            return Ok(AetherConfig::default());
        }
        let text = fs::read_to_string(&self.path)
            .map_err(|e| CoreError::Serialization(format!("failed to read config: {e}")))?;
        toml::from_str(&text)
            .map_err(|e| CoreError::Serialization(format!("failed to parse TOML config: {e}")))
    }

    /// Persist atomically via sibling `.tmp` write + `sync_all()` + rename.
    pub fn save_atomic(&self, config: &AetherConfig) -> Result<(), CoreError> {
        let encoded = toml::to_string_pretty(config)
            .map_err(|e| CoreError::Serialization(format!("failed to serialize TOML: {e}")))?;
        if let Some(parent) = self.path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)
                .map_err(|e| CoreError::Serialization(format!("failed to create dir: {e}")))?;
        }
        let tmp_path = self.path.with_extension("toml.tmp");
        {
            let mut file = File::create(&tmp_path)
                .map_err(|e| CoreError::Serialization(format!("failed to create tmp file: {e}")))?;
            file.write_all(encoded.as_bytes())
                .map_err(|e| CoreError::Serialization(format!("failed to write tmp file: {e}")))?;
            file.sync_all()
                .map_err(|e| CoreError::Serialization(format!("failed to fsync tmp file: {e}")))?;
        }
        fs::rename(&tmp_path, &self.path)
            .map_err(|e| CoreError::Serialization(format!("failed to rename tmp file: {e}")))?;
        Ok(())
    }

    /// Update a profile slot only when profiles are unlocked.
    pub fn save_slot(config: &mut AetherConfig, slot: ProfileSlot) -> Result<(), CoreError> {
        if config.profiles_locked {
            return Err(CoreError::InvalidRange {
                field: "profiles_locked",
                min: 0,
                max: 0,
            });
        }
        let target = config.profile_mut(slot.slot)?;
        *target = slot;
        Ok(())
    }
}
