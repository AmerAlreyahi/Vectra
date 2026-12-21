//! Allowlist-first Smart App Filter, mandatory denylist, and game library discovery.

use std::fs;
use std::path::{Path, PathBuf};

use aether_core::{OverlayState, ProgramRule};

/// Mandatory built-in non-game denylist (`AGENTS.md` §7).
pub const BUILTIN_DENYLIST: &[&str] = &[
    "chrome.exe",
    "msedge.exe",
    "firefox.exe",
    "brave.exe",
    "code.exe",
    "discord.exe",
    "spotify.exe",
    "vlc.exe",
    "obs64.exe",
    "explorer.exe",
    "msedgewebview2.exe",
    "electron.exe",
    "slack.exe",
    "teams.exe",
];

/// Decision returned by `SmartAppFilter::evaluate_process`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppFilterDecision {
    pub overlay_state: OverlayState,
    pub profile_slot: Option<u8>,
    pub fps_limit: Option<u32>,
    pub reason: &'static str,
}

/// Discovered game entry from Steam/Epic/GOG/Lutris/Heroic manifests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveredGame {
    pub title: String,
    pub install_dir: String,
    pub source: &'static str,
}

/// Allowlist-first overlay & profile filter.
#[derive(Debug, Clone)]
pub struct SmartAppFilter {
    rules: Vec<ProgramRule>,
    auto_exclude_non_games: bool,
}

impl SmartAppFilter {
    pub fn new(rules: Vec<ProgramRule>, auto_exclude_non_games: bool) -> Self {
        Self {
            rules,
            auto_exclude_non_games,
        }
    }

    pub fn rules(&self) -> &[ProgramRule] {
        &self.rules
    }

    pub fn set_auto_exclude(&mut self, enabled: bool) {
        self.auto_exclude_non_games = enabled;
    }

    pub fn upsert_rule(&mut self, rule: ProgramRule) {
        let key = rule.exe_name.to_ascii_lowercase();
        if let Some(existing) = self
            .rules
            .iter_mut()
            .find(|r| r.exe_name.to_ascii_lowercase() == key)
        {
            *existing = rule;
        } else {
            self.rules.push(rule);
        }
    }

    pub fn is_builtin_denied(exe_name: &str, exe_path: Option<&str>) -> bool {
        let lower = exe_name.to_ascii_lowercase();
        if BUILTIN_DENYLIST.contains(&lower.as_str()) {
            return true;
        }
        if lower.contains("webview2") || lower.contains("electron") || lower.contains("cefsharp") {
            return true;
        }
        if let Some(path) = exe_path {
            let path_l = path.to_ascii_lowercase();
            if path_l.contains("webview2") || path_l.contains("\\electron\\") {
                return true;
            }
        }
        false
    }

    /// Evaluate whether the overlay should attach to a foreground executable.
    pub fn evaluate_process(&self, exe_name: &str, exe_path: Option<&str>) -> AppFilterDecision {
        let key = exe_name.to_ascii_lowercase();
        if let Some(rule) = self
            .rules
            .iter()
            .find(|r| r.exe_name.to_ascii_lowercase() == key)
        {
            if rule.user_override {
                return AppFilterDecision {
                    overlay_state: rule.overlay_state,
                    profile_slot: rule.profile_slot,
                    fps_limit: rule.fps_limit,
                    reason: "user_override",
                };
            }
            if self.auto_exclude_non_games && Self::is_builtin_denied(exe_name, exe_path) {
                return AppFilterDecision {
                    overlay_state: OverlayState::Excluded,
                    profile_slot: None,
                    fps_limit: None,
                    reason: "builtin_denylist",
                };
            }
            return AppFilterDecision {
                overlay_state: rule.overlay_state,
                profile_slot: rule.profile_slot,
                fps_limit: rule.fps_limit,
                reason: "configured_rule",
            };
        }

        if Self::is_builtin_denied(exe_name, exe_path) {
            return AppFilterDecision {
                overlay_state: OverlayState::Excluded,
                profile_slot: None,
                fps_limit: None,
                reason: "builtin_denylist",
            };
        }

        // Allowlist-first default: unknown GPU apps remain suppressed until added.
        AppFilterDecision {
            overlay_state: OverlayState::Excluded,
            profile_slot: None,
            fps_limit: None,
            reason: "allowlist_default",
        }
    }
}

/// Extract all quoted string tokens from a VDF/ACF document (single-line or multi-line).
fn vdf_tokens(input: &str) -> Vec<&str> {
    input
        .split('"')
        .enumerate()
        .filter_map(|(idx, part)| (idx % 2 == 1).then_some(part))
        .collect()
}

/// Parse Steam `libraryfolders.vdf` to extract library root paths.
pub fn parse_steam_library_folders(vdf: &str) -> Vec<PathBuf> {
    let tokens = vdf_tokens(vdf);
    let mut paths = Vec::new();
    for pair in tokens.windows(2) {
        if pair[0].eq_ignore_ascii_case("path") {
            let normalized = pair[1].replace("\\\\", "\\");
            if !normalized.is_empty() {
                paths.push(PathBuf::from(normalized));
            }
        }
    }
    paths
}

/// Parse a Steam `appmanifest_*.acf` file for game name and install directory.
pub fn parse_steam_appmanifest(acf: &str) -> Option<DiscoveredGame> {
    let tokens = vdf_tokens(acf);
    let mut name = None;
    let mut install_dir = None;
    for pair in tokens.windows(2) {
        match pair[0] {
            "name" => name = Some(pair[1].to_string()),
            "installdir" => install_dir = Some(pair[1].to_string()),
            _ => {}
        }
    }
    Some(DiscoveredGame {
        title: name?,
        install_dir: install_dir?,
        source: "Steam",
    })
}

/// Scan a Steam root (`steamapps/`) directory for installed games.
pub fn scan_steam_root(steam_root: &Path) -> Vec<DiscoveredGame> {
    let vdf_path = steam_root.join("steamapps").join("libraryfolders.vdf");
    let mut roots = vec![steam_root.to_path_buf()];
    if let Ok(content) = fs::read_to_string(&vdf_path) {
        for extra in parse_steam_library_folders(&content) {
            if !roots.contains(&extra) {
                roots.push(extra);
            }
        }
    }
    let mut games = Vec::new();
    for root in roots {
        let Ok(entries) = fs::read_dir(root.join("steamapps")) else {
            continue;
        };
        for entry in entries.flatten() {
            let fname = entry.file_name().to_string_lossy().into_owned();
            if fname.starts_with("appmanifest_")
                && fname.ends_with(".acf")
                && let Ok(text) = fs::read_to_string(entry.path())
                && let Some(game) = parse_steam_appmanifest(&text)
            {
                games.push(game);
            }
        }
    }
    games
}

/// Parse an Epic Games Launcher `.item` JSON manifest file.
pub fn parse_epic_manifest(json: &str) -> Option<DiscoveredGame> {
    let val: serde_json::Value = serde_json::from_str(json).ok()?;
    let title = val.get("DisplayName")?.as_str()?.to_string();
    let install_dir = val.get("InstallLocation")?.as_str()?.to_string();
    if title.is_empty() || install_dir.is_empty() {
        return None;
    }
    Some(DiscoveredGame {
        title,
        install_dir,
        source: "Epic",
    })
}

/// Scan an Epic Games `Manifests/` directory for `.item` game entries.
pub fn scan_epic_manifests_dir(dir: &Path) -> Vec<DiscoveredGame> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut games = Vec::new();
    for entry in entries.flatten() {
        if entry.path().extension().and_then(|e| e.to_str()) == Some("item")
            && let Ok(text) = fs::read_to_string(entry.path())
            && let Some(game) = parse_epic_manifest(&text)
        {
            games.push(game);
        }
    }
    games
}

/// Scan standard Steam, Epic, GOG, and Linux Lutris/Heroic locations for installed games.
/// Returns `ProgramRule` entries seeded as `OverlayState::Active` (category `"Game"`).
pub fn discover_installed_games() -> Vec<ProgramRule> {
    let mut found: Vec<DiscoveredGame> = Vec::new();
    let mut steam_roots: Vec<PathBuf> = Vec::new();
    let mut epic_dirs: Vec<PathBuf> = Vec::new();

    #[cfg(windows)]
    {
        if let Ok(pf86) = std::env::var("ProgramFiles(x86)") {
            steam_roots.push(PathBuf::from(pf86).join("Steam"));
        }
        if let Ok(pd) = std::env::var("ProgramData") {
            epic_dirs.push(
                PathBuf::from(pd)
                    .join("Epic")
                    .join("EpicGamesLauncher")
                    .join("Data")
                    .join("Manifests"),
            );
        }
    }
    #[cfg(target_os = "linux")]
    {
        if let Ok(home) = std::env::var("HOME") {
            let h = PathBuf::from(home);
            steam_roots.push(h.join(".local/share/Steam"));
            steam_roots.push(h.join(".steam/steam"));
            epic_dirs.push(h.join(".config/heroic/legendaryConfig/legendary"));
            let lutris_dir = h.join(".local/share/lutris/games");
            if let Ok(entries) = fs::read_dir(&lutris_dir) {
                for entry in entries.flatten() {
                    if let Some(stem) = entry.path().file_stem().and_then(|s| s.to_str()) {
                        found.push(DiscoveredGame {
                            title: stem.replace('-', " "),
                            install_dir: stem.to_string(),
                            source: "Lutris",
                        });
                    }
                }
            }
        }
    }

    for root in steam_roots {
        if root.exists() {
            found.extend(scan_steam_root(&root));
        }
    }
    for dir in epic_dirs {
        if dir.exists() {
            found.extend(scan_epic_manifests_dir(&dir));
        }
    }

    let mut rules = Vec::new();
    for game in found {
        let exe_slug: String = game
            .install_dir
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
            .collect();
        if exe_slug.is_empty() {
            continue;
        }
        let exe_name = if exe_slug.to_ascii_lowercase().ends_with(".exe") {
            exe_slug.to_ascii_lowercase()
        } else {
            format!("{}.exe", exe_slug.to_ascii_lowercase())
        };
        if rules
            .iter()
            .any(|r: &ProgramRule| r.exe_name.eq_ignore_ascii_case(&exe_name))
        {
            continue;
        }
        rules.push(ProgramRule {
            exe_name,
            exe_path: None,
            display_name: game.title,
            category: "Game".into(),
            overlay_state: OverlayState::Active,
            profile_slot: None,
            fps_limit: None,
            user_override: false,
        });
    }
    rules
}

/// Discovered application paired with optional extracted RGBA icon `(width, height, bytes)`.
#[derive(Debug, Clone)]
pub struct DiscoveredAppWithIcon {
    pub rule: ProgramRule,
    pub icon_rgba: Option<(u32, u32, Vec<u8>)>,
}

/// Non-game Windows/system executables suppressed by default during live discovery.
const SYSTEM_APP_NAMES: &[&str] = &[
    "powershell.exe",
    "pwsh.exe",
    "cmd.exe",
    "conhost.exe",
    "windowsterminal.exe",
    "notepad.exe",
    "taskmgr.exe",
    "applicationframehost.exe",
    "searchhost.exe",
    "searchapp.exe",
    "startmenuexperiencehost.exe",
    "shellexperiencehost.exe",
    "systemsettings.exe",
    "textinputhost.exe",
    "lockapp.exe",
    "dwm.exe",
    "svchost.exe",
    "explorer.exe",
    "aether-desktop.exe",
    "wscript.exe",
    "cscript.exe",
    "mmc.exe",
    "regedit.exe",
];

fn is_system_non_game(exe_name: &str, exe_path: Option<&str>) -> bool {
    let lower = exe_name.to_ascii_lowercase();
    SmartAppFilter::is_builtin_denied(&lower, exe_path)
        || SYSTEM_APP_NAMES.iter().any(|&n| n == lower)
}

/// Extract an executable's native icon as `(width, height, rgba_bytes)` when supported.
pub fn extract_app_icon(exe_path: &str) -> Option<(u32, u32, Vec<u8>)> {
    #[cfg(windows)]
    {
        aether_overlay_win::extract_exe_icon_rgba(exe_path)
    }
    #[cfg(not(windows))]
    {
        let _ = exe_path;
        None
    }
}

/// Discover real running desktop apps (with native `.exe` icons) and installed Steam/Epic/Lutris games.
pub fn discover_system_apps() -> Vec<DiscoveredAppWithIcon> {
    let mut out: Vec<DiscoveredAppWithIcon> = Vec::new();

    #[cfg(windows)]
    {
        for app in aether_overlay_win::discover_windows_apps() {
            if out
                .iter()
                .any(|existing| existing.rule.exe_name.eq_ignore_ascii_case(&app.exe_name))
            {
                continue;
            }
            let lower = app.exe_name.to_ascii_lowercase();
            let is_os_shell = matches!(
                lower.as_str(),
                "explorer.exe"
                    | "systemsettings.exe"
                    | "applicationframehost.exe"
                    | "textinputhost.exe"
                    | "shellexperiencehost.exe"
                    | "searchhost.exe"
                    | "startmenuexperiencehost.exe"
                    | "dwm.exe"
                    | "lockapp.exe"
                    | "taskhostw.exe"
                    | "runtimebroker.exe"
                    | "conhost.exe"
                    | "aether-desktop.exe"
            );
            if is_os_shell {
                continue;
            }
            let non_game = is_system_non_game(&app.exe_name, Some(&app.exe_path));
            out.push(DiscoveredAppWithIcon {
                rule: ProgramRule {
                    exe_name: app.exe_name,
                    exe_path: Some(app.exe_path),
                    display_name: app.display_name,
                    category: if non_game {
                        "GPU App".into()
                    } else {
                        "App".into()
                    },
                    overlay_state: OverlayState::Excluded,
                    profile_slot: None,
                    fps_limit: None,
                    user_override: false,
                },
                icon_rgba: app.icon_rgba,
            });
        }
    }

    #[cfg(target_os = "linux")]
    {
        if let Ok(entries) = fs::read_dir("/proc") {
            for entry in entries.flatten() {
                if !entry
                    .file_name()
                    .to_string_lossy()
                    .bytes()
                    .all(|b| b.is_ascii_digit())
                {
                    continue;
                }
                let Ok(exe_path) = fs::read_link(entry.path().join("exe")) else {
                    continue;
                };
                let path_str = exe_path.to_string_lossy().into_owned();
                if path_str.starts_with("/usr/lib")
                    || path_str.starts_with("/usr/libexec")
                    || path_str.starts_with("/lib/")
                {
                    continue;
                }
                let Some(exe_name) = exe_path.file_name().and_then(|n| n.to_str()) else {
                    continue;
                };
                let exe_lower = exe_name.to_ascii_lowercase();
                if exe_lower == "aether-desktop"
                    || out
                        .iter()
                        .any(|r| r.rule.exe_name.eq_ignore_ascii_case(&exe_lower))
                {
                    continue;
                }
                let non_game = is_system_non_game(&exe_lower, Some(&path_str));
                out.push(DiscoveredAppWithIcon {
                    rule: ProgramRule {
                        exe_name: exe_lower,
                        exe_path: Some(path_str),
                        display_name: exe_name.to_string(),
                        category: if non_game {
                            "GPU App".into()
                        } else {
                            "App".into()
                        },
                        overlay_state: OverlayState::Excluded,
                        profile_slot: None,
                        fps_limit: None,
                        user_override: false,
                    },
                    icon_rgba: None,
                });
                if out.len() >= 24 {
                    break;
                }
            }
        }
    }

    for game in discover_installed_games() {
        if out
            .iter()
            .any(|existing| existing.rule.exe_name.eq_ignore_ascii_case(&game.exe_name))
        {
            continue;
        }
        out.push(DiscoveredAppWithIcon {
            rule: game,
            icon_rgba: None,
        });
    }

    out
}

/// Stateful 2D/3D foreground auto-profile switcher built on `SmartAppFilter`.
#[derive(Debug, Clone)]
pub struct AutoProfileSwitcher {
    slot_2d: u8,
    slot_3d: u8,
    active_slot: u8,
}

impl AutoProfileSwitcher {
    pub fn new(slot_2d: u8, slot_3d: u8) -> Self {
        Self {
            slot_2d,
            slot_3d,
            active_slot: slot_2d,
        }
    }

    /// Evaluate a newly focused process and return `Some(target_slot)` only when switching.
    pub fn on_foreground(
        &mut self,
        filter: &SmartAppFilter,
        exe_name: &str,
        exe_path: Option<&str>,
    ) -> Option<u8> {
        let decision = filter.evaluate_process(exe_name, exe_path);
        let desired = match decision.overlay_state {
            OverlayState::Active => decision.profile_slot.unwrap_or(self.slot_3d),
            OverlayState::Excluded => self.slot_2d,
        };
        if desired != self.active_slot {
            self.active_slot = desired;
            Some(desired)
        } else {
            None
        }
    }
}
