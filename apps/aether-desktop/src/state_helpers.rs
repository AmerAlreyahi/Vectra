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
