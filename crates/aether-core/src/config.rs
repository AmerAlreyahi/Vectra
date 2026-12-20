use serde::{Deserialize, Serialize};

use crate::error::CoreError;
use crate::limits::GpuLimits;
use crate::tuning::{FanCurve, GpuTuningRequest, LimitPriority, VfCurve};

/// Console theme identifiers (matching the locked v9 prototype).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ConsoleThemeId {
    #[default]
    Obsidian,
    CaLight,
    Graphite,
    Nordic,
    Emerald,
    Amber,
}

/// In-game OSD color palette identifiers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum OsdPaletteId {
    #[default]
    Aether,
    ClassicRtss,
    Monochrome,
    Tactical,
    AmberPro,
}

/// Pre-defined corner placement presets for the HUD overlay.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum OsdPosition {
    #[default]
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    Custom {
        x: i32,
        y: i32,
    },
}

/// Overlay participation state for a detected executable.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum OverlayState {
    Active,
    #[default]
    Excluded,
}

/// Saved GPU profile slot (1..=5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfileSlot {
    pub slot: u8,
    pub name: String,
    pub core_clock_offset_mhz: i32,
    pub mem_clock_offset_mhz: i32,
    pub core_voltage_offset_mv: Option<i32>,
    pub power_limit_pct: u32,
    pub temp_limit_c: u32,
    pub priority: LimitPriority,
    pub fan_duty_pct: u32,
    pub fps_limit: Option<u32>,
    pub vf_curve: Option<VfCurve>,
    pub fan_curve: FanCurve,
}

impl ProfileSlot {
    pub fn to_tuning_request(&self, limits: &GpuLimits) -> GpuTuningRequest {
        GpuTuningRequest::clamped(
            limits,
            self.core_clock_offset_mhz,
            self.mem_clock_offset_mhz,
            self.core_voltage_offset_mv,
            self.power_limit_pct,
            self.temp_limit_c,
            self.priority,
            crate::tuning::FanMode::Curve(self.fan_curve.clone()),
            self.fps_limit,
        )
    }

    pub fn default_slots() -> Vec<Self> {
        vec![
            Self {
                slot: 1,
                name: "Stock".into(),
                core_clock_offset_mhz: 0,
                mem_clock_offset_mhz: 0,
                core_voltage_offset_mv: None,
                power_limit_pct: 100,
                temp_limit_c: 83,
                priority: LimitPriority::Power,
                fan_duty_pct: 45,
                fps_limit: None,
                vf_curve: None,
                fan_curve: FanCurve::balanced_default(),
            },
            Self {
                slot: 2,
                name: "Balanced OC".into(),
                core_clock_offset_mhz: 105,
                mem_clock_offset_mhz: 450,
                core_voltage_offset_mv: None,
                power_limit_pct: 100,
                temp_limit_c: 83,
                priority: LimitPriority::Power,
                fan_duty_pct: 58,
                fps_limit: None,
                vf_curve: None,
                fan_curve: FanCurve::balanced_default(),
            },
            Self {
                slot: 3,
                name: "Quiet Undervolt".into(),
                core_clock_offset_mhz: -200,
                mem_clock_offset_mhz: -65,
                core_voltage_offset_mv: None,
                power_limit_pct: 65,
                temp_limit_c: 75,
                priority: LimitPriority::Power,
                fan_duty_pct: 49,
                fps_limit: Some(141),
                vf_curve: Some(VfCurve::default_reference()),
                fan_curve: FanCurve::quiet_default(),
            },
            Self {
                slot: 4,
                name: "Competitive".into(),
                core_clock_offset_mhz: 75,
                mem_clock_offset_mhz: 300,
                core_voltage_offset_mv: None,
                power_limit_pct: 85,
                temp_limit_c: 79,
                priority: LimitPriority::Power,
                fan_duty_pct: 68,
                fps_limit: Some(240),
                vf_curve: None,
                fan_curve: FanCurve::aggressive_default(),
            },
            Self {
                slot: 5,
                name: "Max Performance".into(),
                core_clock_offset_mhz: 135,
                mem_clock_offset_mhz: 750,
                core_voltage_offset_mv: Some(20),
                power_limit_pct: 112,
                temp_limit_c: 88,
                priority: LimitPriority::Temp,
                fan_duty_pct: 82,
                fps_limit: None,
                vf_curve: None,
                fan_curve: FanCurve::aggressive_default(),
            },
        ]
    }
}

/// Ordered group row shown in the in-game OSD.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OsdRowGroup {
    pub id: String,
    pub label: String,
    pub metrics: Vec<String>,
    pub divider_after: bool,
}

fn default_true() -> bool {
    true
}

/// Complete OSD visual and metric layout configuration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OsdConfig {
    pub enabled: bool,
    pub palette: OsdPaletteId,
    pub position: OsdPosition,
    pub scale_pct: u8,
    pub opacity_pct: u8,
    pub font_size: u8,
    pub padding_px: u8,
    pub border_radius_px: u8,
    pub show_background: bool,
    pub show_shadow: bool,
    #[serde(default = "default_true")]
    pub exclude_from_capture: bool,
    pub groups: Vec<OsdRowGroup>,
}

impl Default for OsdConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            palette: OsdPaletteId::Aether,
            position: OsdPosition::TopLeft,
            scale_pct: 100,
            opacity_pct: 76,
            font_size: 12,
            padding_px: 9,
            border_radius_px: 7,
            show_background: true,
            show_shadow: true,
            exclude_from_capture: true,
            groups: vec![
                OsdRowGroup {
                    id: "gpu0".into(),
                    label: "GPU0".into(),
                    metrics: vec![
                        "gpu_temp".into(),
                        "gpu_usage".into(),
                        "gpu_clock".into(),
                        "gpu_power".into(),
                    ],
                    divider_after: false,
                },
                OsdRowGroup {
                    id: "vram".into(),
                    label: "MEM".into(),
                    metrics: vec!["vram".into()],
                    divider_after: false,
                },
                OsdRowGroup {
                    id: "cpu".into(),
                    label: "CPU".into(),
                    metrics: vec!["cpu_temp".into()],
                    divider_after: true,
                },
                OsdRowGroup {
                    id: "perf".into(),
                    label: "D3D12".into(),
                    metrics: vec!["fps".into()],
                    divider_after: false,
                },
            ],
        }
    }
}

/// Per-program Smart App Filter rule.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProgramRule {
    pub exe_name: String,
    pub display_name: String,
    pub category: String,
    pub overlay_state: OverlayState,
    pub profile_slot: Option<u8>,
    pub fps_limit: Option<u32>,
    pub user_override: bool,
}

/// Application-wide settings persisted in `aether.toml`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AppSettings {
    pub theme: ConsoleThemeId,
    pub poll_interval_ms: u64,
    pub fan_hysteresis_c: f32,
    pub fan_slew_pct_per_sec: f32,
    pub close_to_tray: bool,
    pub start_minimized: bool,
    pub apply_at_startup: bool,
    pub auto_exclude_non_games: bool,
    pub direct_composition: bool,
    pub auto_hide_in_screenshots: bool,
    pub voltage_unlocked: bool,
    pub log_level: String,
    pub auto_update_enabled: bool,
    pub profile_2d_slot: u8,
    pub profile_3d_slot: u8,
    pub auto_switch_2d_3d: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: ConsoleThemeId::Obsidian,
            poll_interval_ms: 500,
            fan_hysteresis_c: 2.5,
            fan_slew_pct_per_sec: 5.0,
            close_to_tray: true,
            start_minimized: false,
            apply_at_startup: true,
            auto_exclude_non_games: true,
            direct_composition: true,
            auto_hide_in_screenshots: true,
            voltage_unlocked: false,
            log_level: "info".into(),
            auto_update_enabled: true,
            profile_2d_slot: 1,
            profile_3d_slot: 3,
            auto_switch_2d_3d: true,
        }
    }
}

/// Root configuration document stored atomically as TOML.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AetherConfig {
    pub schema_version: u32,
    pub active_profile_slot: u8,
    pub profiles_locked: bool,
    pub profiles: Vec<ProfileSlot>,
    pub osd: OsdConfig,
    pub programs: Vec<ProgramRule>,
    pub settings: AppSettings,
}

impl Default for AetherConfig {
    fn default() -> Self {
        Self {
            schema_version: 1,
            active_profile_slot: 3,
            profiles_locked: false,
            profiles: ProfileSlot::default_slots(),
            osd: OsdConfig::default(),
            programs: vec![
                ProgramRule {
                    exe_name: "Client-Win64-Shipping.exe".into(),
                    display_name: "Wuthering Waves".into(),
                    category: "Game".into(),
                    overlay_state: OverlayState::Active,
                    profile_slot: Some(3),
                    fps_limit: Some(120),
                    user_override: false,
                },
                ProgramRule {
                    exe_name: "chrome.exe".into(),
                    display_name: "Google Chrome".into(),
                    category: "GPU App".into(),
                    overlay_state: OverlayState::Excluded,
                    profile_slot: None,
                    fps_limit: None,
                    user_override: false,
                },
                ProgramRule {
                    exe_name: "Discord.exe".into(),
                    display_name: "Discord".into(),
                    category: "GPU App".into(),
                    overlay_state: OverlayState::Excluded,
                    profile_slot: None,
                    fps_limit: None,
                    user_override: false,
                },
                ProgramRule {
                    exe_name: "Code.exe".into(),
                    display_name: "Visual Studio Code".into(),
                    category: "GPU App".into(),
                    overlay_state: OverlayState::Excluded,
                    profile_slot: None,
                    fps_limit: None,
                    user_override: false,
                },
            ],
            settings: AppSettings::default(),
        }
    }
}

impl AetherConfig {
    pub fn active_profile(&self) -> Result<&ProfileSlot, CoreError> {
        self.profiles
            .iter()
            .find(|p| p.slot == self.active_profile_slot)
            .ok_or(CoreError::InvalidProfileSlot(self.active_profile_slot))
    }

    pub fn profile_mut(&mut self, slot: u8) -> Result<&mut ProfileSlot, CoreError> {
        if !(1..=5).contains(&slot) {
            return Err(CoreError::InvalidProfileSlot(slot));
        }
        self.profiles
            .iter_mut()
            .find(|p| p.slot == slot)
            .ok_or(CoreError::InvalidProfileSlot(slot))
    }
}
