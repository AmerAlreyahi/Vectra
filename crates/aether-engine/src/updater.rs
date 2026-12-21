//! Self-update manifest parsing, SHA-256 & Ed25519 verification.
//! Compiled out entirely when `--features ms_store` is enabled.

use std::collections::BTreeMap;

use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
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
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub public_key: String,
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

/// Decode a fixed-length lowercase/uppercase hex string into `[u8; N]`.
fn decode_hex_array<const N: usize>(hex: &str) -> Result<[u8; N], String> {
    let clean = hex.trim();
    if clean.len() != N * 2 {
        return Err(format!("expected {} hex chars, got {}", N * 2, clean.len()));
    }
    let mut out = [0u8; N];
    let bytes = clean.as_bytes();
    for (i, slot) in out.iter_mut().enumerate() {
        let hi = (bytes[i * 2] as char)
            .to_digit(16)
            .ok_or_else(|| "invalid hex digit".to_string())?;
        let lo = (bytes[i * 2 + 1] as char)
            .to_digit(16)
            .ok_or_else(|| "invalid hex digit".to_string())?;
        *slot = ((hi << 4) | lo) as u8;
    }
    Ok(out)
}

fn encode_hex(bytes: &[u8]) -> String {
    let mut hex = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write;
        let _ = write!(&mut hex, "{b:02x}");
    }
    hex
}

/// Sign `payload` with a 32-byte Ed25519 secret seed (hex), returning `(signature_hex, public_key_hex)`.
pub fn sign_payload_hex(payload: &[u8], secret_seed_hex: &str) -> Result<(String, String), String> {
    let seed = decode_hex_array::<32>(secret_seed_hex)?;
    let signing = SigningKey::from_bytes(&seed);
    let sig = signing.sign(payload);
    let pub_key = signing.verifying_key().to_bytes();
    Ok((encode_hex(&sig.to_bytes()), encode_hex(&pub_key)))
}

/// Sign a `latest.json` manifest's canonical `(version, notes_url, assets)` payload in place.
pub fn sign_manifest_json(json: &str, secret_seed_hex: &str) -> Result<String, String> {
    let mut manifest: ReleaseManifest =
        serde_json::from_str(json).map_err(|e| format!("invalid manifest JSON: {e}"))?;
    let canonical = serde_json::to_vec(&serde_json::json!({
        "version": manifest.version,
        "notes_url": manifest.notes_url,
        "assets": manifest.assets,
    }))
    .map_err(|e| format!("failed to canonicalize manifest: {e}"))?;
    let (sig_hex, pub_hex) = sign_payload_hex(&canonical, secret_seed_hex)?;
    manifest.signature = sig_hex;
    manifest.public_key = pub_hex;
    serde_json::to_string_pretty(&manifest)
        .map_err(|e| format!("failed to serialize manifest: {e}"))
}

/// Verify a signed `latest.json` manifest JSON string against its embedded or provided public key.
pub fn verify_manifest_json(json: &str, expected_pubkey_hex: &str) -> Result<bool, String> {
    let manifest: ReleaseManifest =
        serde_json::from_str(json).map_err(|e| format!("invalid manifest JSON: {e}"))?;
    let sig = decode_hex_array::<64>(&manifest.signature)?;
    let pub_key = decode_hex_array::<32>(expected_pubkey_hex)?;
    let canonical = serde_json::to_vec(&serde_json::json!({
        "version": manifest.version,
        "notes_url": manifest.notes_url,
        "assets": manifest.assets,
    }))
    .map_err(|e| format!("failed to canonicalize manifest: {e}"))?;
    Ok(verify_manifest_signature(&canonical, &sig, &pub_key))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sign_and_verify_manifest_roundtrip_and_tamper_rejection() {
        let seed_hex = "0102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f20";
        let unsigned = r#"{
            "version": "0.1.0",
            "notes_url": "https://example.com/v0.1.0",
            "assets": {
                "a.zip": { "url": "https://example.com/a.zip", "sha256": "deadbeef" }
            },
            "signature": ""
        }"#;
        let signed = sign_manifest_json(unsigned, seed_hex).unwrap();
        let parsed: ReleaseManifest = serde_json::from_str(&signed).unwrap();
        assert_eq!(parsed.signature.len(), 128);
        assert_eq!(parsed.public_key.len(), 64);
        assert!(verify_manifest_json(&signed, &parsed.public_key).unwrap());

        let tampered = signed.replace("deadbeef", "cafebabe");
        assert!(!verify_manifest_json(&tampered, &parsed.public_key).unwrap());
    }
}
