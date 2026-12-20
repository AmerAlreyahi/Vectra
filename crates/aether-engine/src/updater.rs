//! Self-update manifest parsing, SHA-256 & Ed25519 verification.
//! Compiled out entirely when `--features ms_store` is enabled.

use std::collections::BTreeMap;

use ed25519_dalek::{Signature, Verifier, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Single downloadable target inside `latest.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReleaseAsset {
    pub url: String,
    pub sha256: String,
}

/// GitHub Releases `latest.json` auto-update manifest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReleaseManifest {
    pub version: String,
    pub notes_url: String,
    pub assets: BTreeMap<String, ReleaseAsset>,
    #[serde(default)]
    pub signature: String,
}

/// Packaging/installation strategy controlling how an update is applied.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallMethod {
    WindowsInno,
    WindowsMsi,
    WindowsPortable,
    LinuxAppImage,
    LinuxDeb,
    LinuxRpm,
    LinuxAur,
}

impl InstallMethod {
    /// Return either silent installer args or the package-manager upgrade command.
    pub fn update_instruction(self, version: &str) -> &'static str {
        let _ = version;
        match self {
            Self::WindowsInno => "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART",
            Self::WindowsMsi => "/passive /norestart",
            Self::WindowsPortable => "replace portable binary after SHA-256 verification",
            Self::LinuxAppImage => "in-place AppImage swap after SHA-256 verification",
            Self::LinuxDeb => "sudo apt update && sudo apt install --only-upgrade aether-desktop",
            Self::LinuxRpm => "sudo dnf upgrade aether-desktop",
            Self::LinuxAur => "yay -Syu aether-bin",
        }
    }
}

/// Parse semantic `MAJOR.MINOR.PATCH` string (ignoring optional leading `v`).
fn parse_semver(input: &str) -> Option<(u64, u64, u64)> {
    let clean = input.trim().strip_prefix('v').unwrap_or(input.trim());
    let base = clean.split('-').next()?;
    let mut parts = base.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    let patch = parts.next()?.parse().ok()?;
    Some((major, minor, patch))
}

/// Parse `latest.json` and return `Ok(Some(manifest))` if strictly newer than `current_version`.
pub fn parse_and_compare(
    current_version: &str,
    json: &str,
) -> Result<Option<ReleaseManifest>, String> {
    let manifest: ReleaseManifest =
        serde_json::from_str(json).map_err(|e| format!("invalid release manifest JSON: {e}"))?;
    let current = parse_semver(current_version)
        .ok_or_else(|| format!("invalid current version: {current_version}"))?;
    let latest = parse_semver(&manifest.version)
        .ok_or_else(|| format!("invalid manifest version: {}", manifest.version))?;
    if latest > current {
        Ok(Some(manifest))
    } else {
        Ok(None)
    }
}

/// Compute lowercase hexadecimal SHA-256 digest and compare strictly against `expected_hex`.
pub fn verify_sha256(bytes: &[u8], expected_hex: &str) -> bool {
    let digest = Sha256::digest(bytes);
    let mut hex = String::with_capacity(64);
    for byte in digest {
        use std::fmt::Write;
        let _ = write!(&mut hex, "{byte:02x}");
    }
    hex.eq_ignore_ascii_case(expected_hex.trim())
}

/// Verify an Ed25519 signature over `payload`.
pub fn verify_manifest_signature(
    payload: &[u8],
    sig_bytes: &[u8; 64],
    public_key_bytes: &[u8; 32],
) -> bool {
    let Ok(key) = VerifyingKey::from_bytes(public_key_bytes) else {
        return false;
    };
    let sig = Signature::from_bytes(sig_bytes);
    key.verify(payload, &sig).is_ok()
}

/// Fetch and compare GitHub Releases `latest.json` using system `curl` (no shell, 6 s timeout).
pub fn fetch_github_latest(
    current_version: &str,
    repo: &str,
) -> Result<Option<ReleaseManifest>, String> {
    let url = format!("https://github.com/{repo}/releases/latest/download/latest.json");
    let output = std::process::Command::new("curl")
        .args([
            "--max-time",
            "6",
            "--silent",
            "--show-error",
            "--fail",
            "--location",
        ])
        .arg(&url)
        .output()
        .map_err(|e| format!("failed to run curl: {e}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let msg = stderr.trim();
        return Err(if msg.is_empty() {
            format!("update check failed (exit {:?})", output.status.code())
        } else {
            format!("update check failed: {msg}")
        });
    }
    let body =
        String::from_utf8(output.stdout).map_err(|e| format!("invalid UTF-8 manifest: {e}"))?;
    parse_and_compare(current_version, &body)
}

/// Verify both Ed25519 signature and SHA-256 digest before atomically staging an update binary.
pub fn stage_verified_update(
    bytes: &[u8],
    expected_sha256: &str,
    sig_bytes: &[u8; 64],
    public_key_bytes: &[u8; 32],
    dest_path: &std::path::Path,
) -> Result<(), String> {
    if !verify_sha256(bytes, expected_sha256) {
        return Err("update SHA-256 verification failed".into());
    }
    if !verify_manifest_signature(bytes, sig_bytes, public_key_bytes) {
        return Err("update Ed25519 signature verification failed".into());
    }
    if let Some(parent) = dest_path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("failed to create staging dir: {e}"))?;
    }
    let tmp = dest_path.with_extension("update.tmp");
    {
        use std::io::Write;
        let mut f =
            std::fs::File::create(&tmp).map_err(|e| format!("failed to create tmp file: {e}"))?;
        f.write_all(bytes)
            .map_err(|e| format!("failed to write update: {e}"))?;
        f.sync_all()
            .map_err(|e| format!("failed to fsync update: {e}"))?;
    }
    std::fs::rename(&tmp, dest_path).map_err(|e| format!("failed to rename staged update: {e}"))
}
