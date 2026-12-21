//! Small pure helper functions factored out of `state.rs` to keep modules concise.

use aether_core::{ConsoleThemeId, OsdRowGroup};
use aether_ui_kit::MatteThemeKind;

use crate::sensors::SensorEntry;

pub(crate) fn theme_to_id(t: MatteThemeKind) -> ConsoleThemeId {
    match t {
        MatteThemeKind::Obsidian => ConsoleThemeId::Obsidian,
        MatteThemeKind::CaLight => ConsoleThemeId::CaLight,
        MatteThemeKind::Graphite => ConsoleThemeId::Graphite,
        MatteThemeKind::Nordic => ConsoleThemeId::Nordic,
        MatteThemeKind::Emerald => ConsoleThemeId::Emerald,
        MatteThemeKind::Amber => ConsoleThemeId::Amber,
    }
}

pub(crate) fn id_to_theme(id: ConsoleThemeId) -> MatteThemeKind {
    match id {
        ConsoleThemeId::Obsidian => MatteThemeKind::Obsidian,
        ConsoleThemeId::CaLight => MatteThemeKind::CaLight,
        ConsoleThemeId::Graphite => MatteThemeKind::Graphite,
        ConsoleThemeId::Nordic => MatteThemeKind::Nordic,
        ConsoleThemeId::Emerald => MatteThemeKind::Emerald,
        ConsoleThemeId::Amber => MatteThemeKind::Amber,
    }
}

pub(crate) fn os_display_label() -> &'static str {
    match std::env::consts::OS {
        "windows" => "Windows",
        "linux" => "Linux",
        "macos" => "macOS",
        other => other,
    }
}

/// Apply anti-aliased rounded-rectangle corner alpha masking to an RGBA image buffer.
pub(crate) fn round_rgba_corners(w: u32, h: u32, rgba: &mut [u8], radius_px: f32) {
    if w == 0 || h == 0 || radius_px <= 0.0 || rgba.len() < (w as usize) * (h as usize) * 4 {
        return;
    }
    let wf = w as f32;
    let hf = h as f32;
    let r = radius_px.min(wf * 0.5).min(hf * 0.5);
    let half_w = wf * 0.5;
    let half_h = hf * 0.5;
    for y in 0..h {
        let py = (y as f32 + 0.5 - half_h).abs();
        let dy = (py - (half_h - r)).max(0.0);
        for x in 0..w {
            let px = (x as f32 + 0.5 - half_w).abs();
            let dx = (px - (half_w - r)).max(0.0);
            if dx == 0.0 && dy == 0.0 {
                continue;
            }
            let dist = (dx * dx + dy * dy).sqrt() - r;
            let cov = (0.5 - dist).clamp(0.0, 1.0);
            if cov < 1.0 {
                let idx = ((y * w + x) * 4 + 3) as usize;
                rgba[idx] = ((rgba[idx] as f32) * cov).round() as u8;
            }
        }
    }
}

pub(crate) fn gpu_source_label_for(gpu_name: &str) -> &'static str {
    let name = gpu_name.to_ascii_lowercase();
    if name.contains("nvidia")
        || name.contains("geforce")
        || name.contains("rtx")
        || name.contains("gtx")
    {
        "NVAPI"
    } else if name.contains("amd") || name.contains("radeon") {
        "ADLX"
    } else if name.contains("intel") || name.contains("arc") || name.contains("iris") {
        "IGCL"
    } else if cfg!(target_os = "linux") {
        "sysfs"
    } else {
        "Display"
    }
}

pub(crate) fn percent_encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

pub(crate) fn apply_curve_drag(
    tab: crate::messages::CurveTab,
    vf_curve: &mut aether_core::VfCurve,
    fan_curve: &mut aether_core::FanCurve,
    idx: usize,
    normalized_y: f32,
    shift_all: bool,
) {
    let ny = normalized_y.clamp(0.0, 1.0);
    match tab {
        crate::messages::CurveTab::Vf => {
            let target_mhz = (1000.0 + ny * 1200.0).round() as u32;
            if shift_all {
                if let Some(pt) = vf_curve.points().get(idx) {
                    let delta = target_mhz as i32 - (pt.freq_khz / 1000) as i32;
                    vf_curve.shift_mhz(delta);
                }
            } else {
                vf_curve.set_point_mhz(idx, target_mhz);
            }
        }
        crate::messages::CurveTab::Fan => {
            let mut pts = fan_curve.points().to_vec();
            if let Some(pt) = pts.get_mut(idx) {
                pt.duty_pct = (ny * 100.0).round().clamp(0.0, 100.0) as u8;
            }
            if let Ok(updated) = aether_core::FanCurve::new(pts) {
                *fan_curve = updated;
            }
        }
    }
}

pub(crate) fn apply_curve_nudge(
    tab: crate::messages::CurveTab,
    vf_curve: &mut aether_core::VfCurve,
    fan_curve: &mut aether_core::FanCurve,
    idx: usize,
    delta: i32,
) {
    match tab {
        crate::messages::CurveTab::Vf => {
            if let Some(pt) = vf_curve.points().get(idx) {
                let next = ((pt.freq_khz / 1000) as i32 + delta * 5).max(100) as u32;
                vf_curve.set_point_mhz(idx, next);
            }
        }
        crate::messages::CurveTab::Fan => {
            let mut pts = fan_curve.points().to_vec();
            if let Some(pt) = pts.get_mut(idx) {
                pt.duty_pct = (pt.duty_pct as i32 + delta * 2).clamp(0, 100) as u8;
            }
            if let Ok(updated) = aether_core::FanCurve::new(pts) {
                *fan_curve = updated;
            }
        }
    }
}

pub(crate) fn open_external_url(url: &str) {
    let owned = url.to_string();
    std::thread::Builder::new()
        .name("aether-open-url".into())
        .spawn(move || {
            #[cfg(windows)]
            let _ = std::process::Command::new("rundll32")
                .args(["url.dll,FileProtocolHandler", &owned])
                .spawn();
            #[cfg(target_os = "linux")]
            let _ = std::process::Command::new("xdg-open").arg(&owned).spawn();
        })
        .ok();
}

/// Synchronize enabled `sensors` back into `groups` (preserving group order and dividers).
pub(crate) fn sync_sensors_to_osd_groups(sensors: &[SensorEntry], groups: &mut Vec<OsdRowGroup>) {
    let cats = [
        ("gpu0", "GPU0"),
        ("vram", "MEM"),
        ("cpu", "CPU"),
        ("perf", "FPS"),
        ("sys", "SYS"),
    ];
    for g in groups.iter_mut() {
        g.metrics = sensors
            .iter()
            .filter(|s| s.cat_id == g.id && s.in_osd)
            .map(|s| s.id.clone())
            .collect();
    }
    groups.retain(|g| !g.metrics.is_empty());
    for (cat_id, label) in cats {
        if groups.iter().any(|g| g.id == cat_id) {
            continue;
        }
        let metrics: Vec<String> = sensors
            .iter()
            .filter(|s| s.cat_id == cat_id && s.in_osd)
            .map(|s| s.id.clone())
            .collect();
        if !metrics.is_empty() {
            groups.push(OsdRowGroup {
                id: cat_id.into(),
                label: label.into(),
                metrics,
                divider_after: false,
            });
        }
    }
}

/// Hydrate `sensors[].in_osd` flags from saved `OsdRowGroup` definitions on startup.
pub(crate) fn apply_osd_groups_to_sensors(groups: &[OsdRowGroup], sensors: &mut [SensorEntry]) {
    if groups.is_empty() {
        return;
    }
    for s in sensors.iter_mut() {
        s.in_osd = groups.iter().any(|g| g.metrics.iter().any(|m| m == &s.id));
    }
}

pub(crate) fn write_issue_report(
    cfg_path: &std::path::Path,
    issue_type: crate::messages::IssueType,
    raw_title: &str,
    raw_details: &str,
    attach_diagnostics: bool,
    diag_line: &str,
) -> Result<std::path::PathBuf, String> {
    let dir = cfg_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .map(|p| p.to_path_buf())
        .unwrap_or_else(std::env::temp_dir);
    std::fs::create_dir_all(&dir).map_err(|e| format!("cannot create report dir: {e}"))?;
    let out_path = dir.join("aether-issue-report.md");
    let kind = match issue_type {
        crate::messages::IssueType::Bug => "Bug Report",
        crate::messages::IssueType::Sensor => "GPU / Sensor",
        crate::messages::IssueType::Feature => "Feature Request",
    };
    let title = if raw_title.trim().is_empty() {
        "Untitled report"
    } else {
        raw_title.trim()
    };
    let diag = if attach_diagnostics {
        format!("\n## Diagnostics\n- {diag_line}\n")
    } else {
        String::new()
    };
    let body = format!(
        "# {title}\n\n**Type:** {kind}\n\n## Details\n{}\n{diag}",
        raw_details.trim()
    );
    std::fs::write(&out_path, body).map_err(|e| format!("cannot write report: {e}"))?;
    Ok(out_path)
}

pub(crate) fn build_github_issue_url(
    issue_type: crate::messages::IssueType,
    raw_title: &str,
    raw_details: &str,
    attach_diagnostics: bool,
    diag_line: &str,
) -> String {
    let kind = match issue_type {
        crate::messages::IssueType::Bug => "Bug",
        crate::messages::IssueType::Sensor => "GPU/Sensor",
        crate::messages::IssueType::Feature => "Feature",
    };
    let title = if raw_title.trim().is_empty() {
        format!("[{kind}] ")
    } else {
        format!("[{kind}] {}", raw_title.trim())
    };
    let diag = if attach_diagnostics {
        format!("\n\nDiagnostics:\n{diag_line}")
    } else {
        String::new()
    };
    let body = format!(
        "Aether v{}\nOS: {}\n\n{}{diag}",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,
        raw_details.trim()
    );
    format!(
        "https://github.com/AmerAlreyahi/Vectra/issues/new?title={}&body={}",
        percent_encode(&title),
        percent_encode(&body)
    )
}

impl crate::state::AetherApp {
    /// Apply a tray/hotkey event and report whether the shell should unhide or quit the window.
    pub(crate) fn apply_shell_event(
        &mut self,
        ev: aether_engine::ShellEvent,
    ) -> Option<aether_engine::ShellEvent> {
        use aether_engine::ShellEvent;
        match ev {
            ShellEvent::ShowWindow => Some(ShellEvent::ShowWindow),
            ShellEvent::Quit => Some(ShellEvent::Quit),
            ShellEvent::ToggleOsd => {
                self.config.osd.enabled = !self.config.osd.enabled;
                self.sync_osd();
                self.save_config_best_effort();
                self.status_toast = Some(if self.config.osd.enabled {
                    "OSD enabled".into()
                } else {
                    "OSD paused".into()
                });
                None
            }
            ShellEvent::CycleProfile => {
                let next = (self.config.active_profile_slot % 5) + 1;
                self.config.active_profile_slot = next;
                self.save_config_best_effort();
                self.status_toast = Some(format!("Switched to Slot {next}"));
                None
            }
            ShellEvent::ToggleBenchmark => {
                self.benchmark_active = !self.benchmark_active;
                self.status_toast = Some(if self.benchmark_active {
                    "Benchmark recording started".into()
                } else {
                    "Benchmark recording stopped".into()
                });
                None
            }
            ShellEvent::CaptureScreenshot => {
                self.status_toast = Some("Screenshot shortcut triggered".into());
                None
            }
        }
    }

    /// Drain all queued tray/hotkey events, returning the highest-priority window action if any.
    pub(crate) fn drain_shell_events(&mut self) -> Option<aether_engine::ShellEvent> {
        let mut pending = Vec::new();
        if let Some(bridge) = &self.shell_bridge {
            while let Some(ev) = bridge.try_recv() {
                pending.push(ev);
            }
        }
        let mut action = None;
        for ev in pending {
            if let Some(act) = self.apply_shell_event(ev) {
                action = Some(act);
            }
        }
        action
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_rgba_corners_masks_corners_and_keeps_center() {
        let w = 32u32;
        let h = 32u32;
        let mut rgba = vec![255u8; (w * h * 4) as usize];
        round_rgba_corners(w, h, &mut rgba, 7.0);
        assert_eq!(rgba[3], 0, "top-left corner must be transparent");
        let center_a = rgba[((16 * w + 16) * 4 + 3) as usize];
        assert_eq!(center_a, 255, "center pixel must remain opaque");
    }
}
