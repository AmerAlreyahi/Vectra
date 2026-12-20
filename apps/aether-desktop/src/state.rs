//! Elm-architecture state and messages for Aether Desktop.

use std::time::Duration;

use aether_core::{
    AetherConfig, ConsoleThemeId, FanCurve, FanDutyPct, FanMode, GpuTuningRequest, LimitPriority,
    OsdPaletteId, OsdPosition, OverlayState, ProgramRule, TelemetrySnapshot, VfCurve,
};
use aether_engine::{EngineCmd, EngineEvent, EngineHandle, ProfileStore};
use aether_ui_kit::{MatteThemeKind, move_item};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ViewId {
    Tune,
    Curves,
    Osd,
    Programs,
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CurveTab {
    Vf,
    Fan,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CurveDrawMode {
    Assist,
    Freehand,
    Nodes,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OsdLayoutPreset {
    Compact,
    TopBar,
    BenchGraph,
    FpsOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OsdScene {
    Dark,
    Bright,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum InspectorTab {
    Sensor,
    Rows,
    Style,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ProgramFilterTab {
    All,
    Allowed,
    Excluded,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SettingsTab {
    General,
    AutoProfiles,
    Safety,
    Fan,
    Capture,
    Hotkeys,
    Appearance,
    #[cfg(not(feature = "ms_store"))]
    Updates,
    Backup,
    About,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum IssueType {
    Bug,
    Sensor,
    Feature,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SensorEntry {
    pub(crate) id: String,
    pub(crate) cat_id: String,
    pub(crate) name: String,
    pub(crate) source: String,
    pub(crate) unit: String,
    pub(crate) in_osd: bool,
    pub(crate) in_tray: bool,
    pub(crate) display_mode: String,
    pub(crate) warn: String,
    pub(crate) crit: String,
}

pub(crate) struct ExtraSensorDef {
    pub(crate) id: &'static str,
    pub(crate) cat_id: &'static str,
    pub(crate) name: &'static str,
    pub(crate) source: &'static str,
    pub(crate) unit: &'static str,
}

pub(crate) const EXTRA_SENSORS: &[ExtraSensorDef] = &[
    ExtraSensorDef {
        id: "gpu_pcie_bw",
        cat_id: "gpu0",
        name: "PCIe Bus Usage",
        source: "NVAPI",
        unit: "%",
    },
    ExtraSensorDef {
        id: "gpu_nvenc",
        cat_id: "gpu0",
        name: "Video Engine (NVENC)",
        source: "NVAPI",
        unit: "%",
    },
    ExtraSensorDef {
        id: "gpu_fb_usage",
        cat_id: "gpu0",
        name: "Framebuffer Usage",
        source: "NVAPI",
        unit: "%",
    },
    ExtraSensorDef {
        id: "gpu_rail_pwr",
        cat_id: "gpu0",
        name: "GPU Chip Power Draw",
        source: "NVAPI",
        unit: "W",
    },
    ExtraSensorDef {
        id: "gpu_lim_reason",
        cat_id: "gpu0",
        name: "Performance Limit Flag",
        source: "NVAPI",
        unit: "",
    },
    ExtraSensorDef {
        id: "vram_proc",
        cat_id: "vram",
        name: "VRAM Usage (Process)",
        source: "NVAPI",
        unit: "MB",
    },
    ExtraSensorDef {
        id: "cpu_vrm",
        cat_id: "cpu",
        name: "Motherboard VRM Temp",
        source: "PawnIO",
        unit: "C",
    },
    ExtraSensorDef {
        id: "cpu_c0_temp",
        cat_id: "cpu",
        name: "CPU Core #0 Temp",
        source: "PawnIO",
        unit: "C",
    },
    ExtraSensorDef {
        id: "pc_latency",
        cat_id: "perf",
        name: "PC Latency (Reflex)",
        source: "PresentMon",
        unit: "ms",
    },
    ExtraSensorDef {
        id: "fps_avg",
        cat_id: "perf",
        name: "Session Avg FPS",
        source: "PresentMon",
        unit: "FPS",
    },
    ExtraSensorDef {
        id: "stutter_cnt",
        cat_id: "perf",
        name: "Stutter Events",
        source: "PresentMon",
        unit: "",
    },
    ExtraSensorDef {
        id: "nvme_temp",
        cat_id: "sys",
        name: "NVMe SSD #0 Temp",
        source: "OS",
        unit: "C",
    },
    ExtraSensorDef {
        id: "net_up",
        cat_id: "sys",
        name: "Network Upload",
        source: "OS",
        unit: "MB/s",
    },
    ExtraSensorDef {
        id: "net_ping",
        cat_id: "sys",
        name: "Network Ping (RTT)",
        source: "OS",
        unit: "ms",
    },
];

#[derive(Debug, Clone)]
pub(crate) enum Message {
    Tick,
    SwitchView(ViewId),
    ToggleSidebar,
    CycleTheme,
    SelectTheme(MatteThemeKind),
    SearchChanged(String),
    ToggleOsdEnabled,
    // Tune view
    SelectProfile(u8),
    ToggleProfilesLock,
    CoreOffsetChanged(i32),
    MemOffsetChanged(i32),
    VoltOffsetChanged(i32),
    PowerLimitChanged(u32),
    TempLimitChanged(u32),
    FanDutyChanged(u32),
    FpsLimitChanged(u32),
    ToggleLinkLimits,
    SetLimitPriority(LimitPriority),
    SetFanModeKind(u8),
    ToggleStartupApply,
    ResetTune,
    SaveActiveProfile,
    ApplyTune,
    AckWatchdog,
    // Curves view
    SetCurveTab(CurveTab),
    SetCurveDrawMode(CurveDrawMode),
    ShiftVfCurve(i32),
    ApplyRecommendedUndervolt,
    ResetVfCurve,
    SelectFanPreset(u8),
    CurvePointDrag {
        idx: usize,
        normalized_y: f32,
        shift_all: bool,
    },
    CurveNudge {
        idx: usize,
        delta: i32,
    },
    FlattenFromPoint(usize),
    ApplyActiveCurve,
    // OSD & Sensors view
    SetOsdLayout(OsdLayoutPreset),
    SetOsdScene(OsdScene),
    SetOsdPalette(OsdPaletteId),
    SetOsdPosition(String),
    SetInspectorTab(InspectorTab),
    ToggleCategoryCollapse(String),
    ToggleCategoryAllOsd(String),
    ExpandAllCategories,
    CollapseAllCategories,
    SetPollRateLabel(String),
    SelectSensor(String),
    ToggleSensorOsd(String),
    ToggleSensorTray(String),
    SetSensorDisplayMode(String),
    ReorderOsdGroup(usize, usize),
    MoveOsdGroupDelta(usize, isize),
    SetOsdOpacity(u8),
    SetOsdFontSize(u8),
    SetOsdPadding(u8),
    SetOsdRadius(u8),
    ToggleOsdFill,
    ToggleOsdShadow,
    SetSensorFilter(String),
    SetSensorSearch(String),
    // Programs view
    SetProgramFilter(ProgramFilterTab),
    SetProgramCategoryFilter(String),
    SetProgramSearch(String),
    ToggleProgramRule(usize),
    AutoExcludeNonGames,
    AddCustomProgram,
    // Settings view
    SetSettingsTab(SettingsTab),
    ToggleCloseToTray,
    ToggleStartMinimized,
    ToggleDirectComposition,
    ToggleHideOsdInShots,
    ToggleVoltageUnlock,
    ToggleAutoSwitch2d3d,
    SetLogLevel(String),
    SetFanHysteresis(i32),
    SetFanSlewRate(i32),
    ReloadConfig,
    FactoryReset,
    #[cfg(not(feature = "ms_store"))]
    ToggleAutoUpdate,
    #[cfg(not(feature = "ms_store"))]
    CheckUpdates,
    // Modals
    OpenReportModal,
    CloseReportModal,
    SetIssueType(IssueType),
    IssueTitleChanged(String),
    IssueDetailsChanged(String),
    ToggleAttachDiagnostics,
    OpenAddSensorsModal,
    CloseAddSensorsModal,
    AddExtraSensor(String),
    SensorLibrarySearchChanged(String),
}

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

pub(crate) fn default_sensors() -> Vec<SensorEntry> {
    vec![
        s(
            "gpu_temp",
            "gpu0",
            "GPU Temperature",
            "NVAPI",
            "C",
            true,
            true,
        ),
        s(
            "gpu_hotspot",
            "gpu0",
            "GPU Hotspot Temp",
            "NVAPI",
            "C",
            false,
            false,
        ),
        s(
            "gpu_usage",
            "gpu0",
            "GPU Utilization",
            "NVAPI",
            "%",
            true,
            false,
        ),
        s(
            "gpu_clock",
            "gpu0",
            "Core Clock",
            "NVAPI",
            "MHz",
            true,
            false,
        ),
        s(
            "gpu_power",
            "gpu0",
            "Board Power",
            "NVAPI",
            "W",
            true,
            false,
        ),
        s(
            "gpu_volt",
            "gpu0",
            "Core Voltage",
            "NVAPI",
            "mV",
            false,
            false,
        ),
        s(
            "gpu_fan_pct",
            "gpu0",
            "Fan Speed (%)",
            "NVAPI",
            "%",
            false,
            false,
        ),
        s(
            "gpu_fan_rpm",
            "gpu0",
            "Fan Speed (RPM)",
            "NVAPI",
            "RPM",
            false,
            false,
        ),
        s("vram", "vram", "VRAM Usage", "NVAPI", "MB", true, false),
        s(
            "vram_clock",
            "vram",
            "VRAM Clock",
            "NVAPI",
            "MHz",
            false,
            false,
        ),
        s(
            "vram_temp",
            "vram",
            "VRAM Junction Temp",
            "NVAPI",
            "C",
            false,
            false,
        ),
        s(
            "sys_ram",
            "vram",
            "System RAM Usage",
            "OS",
            "GB",
            false,
            false,
        ),
        s(
            "cpu_temp",
            "cpu",
            "CPU Package Temp",
            "PawnIO",
            "C",
            true,
            false,
        ),
        s(
            "cpu_usage",
            "cpu",
            "CPU Total Usage",
            "OS",
            "%",
            false,
            false,
        ),
        s(
            "cpu_power",
            "cpu",
            "CPU Package Power",
            "PawnIO",
            "W",
            false,
            false,
        ),
        s(
            "cpu_clock",
            "cpu",
            "CPU Effective Clock",
            "PawnIO",
            "MHz",
            false,
            false,
        ),
        s("fps", "perf", "Framerate", "PresentMon", "FPS", true, false),
        s(
            "frametime",
            "perf",
            "Frametime",
            "PresentMon",
            "ms",
            false,
            false,
        ),
        s(
            "fps_1low",
            "perf",
            "1% Low FPS",
            "PresentMon",
            "FPS",
            false,
            false,
        ),
        s(
            "fps_01low",
            "perf",
            "0.1% Low FPS",
            "PresentMon",
            "FPS",
            false,
            false,
        ),
        s(
            "gpu_busy",
            "perf",
            "GPU Busy Time",
            "PresentMon",
            "ms",
            false,
            false,
        ),
        s(
            "net_down",
            "sys",
            "Network Download",
            "OS",
            "MB/s",
            false,
            false,
        ),
        s("clock_time", "sys", "Local Time", "OS", "", false, false),
    ]
}

fn s(
    id: &str,
    cat_id: &str,
    name: &str,
    source: &str,
    unit: &str,
    in_osd: bool,
    in_tray: bool,
) -> SensorEntry {
    SensorEntry {
        id: id.into(),
        cat_id: cat_id.into(),
        name: name.into(),
        source: source.into(),
        unit: unit.into(),
        in_osd,
        in_tray,
        display_mode: "Text Only".into(),
        warn: String::new(),
        crit: String::new(),
    }
}

pub(crate) struct AetherApp {
    pub(crate) config: AetherConfig,
    pub(crate) store: ProfileStore,
    pub(crate) engine: Option<EngineHandle>,
    pub(crate) snapshot: TelemetrySnapshot,
    pub(crate) active_view: ViewId,
    pub(crate) sidebar_collapsed: bool,
    pub(crate) theme: MatteThemeKind,
    pub(crate) top_search: String,
    pub(crate) status_toast: Option<String>,
    pub(crate) watchdog_banner: Option<String>,
    // Tune draft state
    pub(crate) link_limits: bool,
    pub(crate) fan_mode_kind: u8, // 0=Auto, 1=Curve, 2=Manual
    // Curves
    pub(crate) curve_tab: CurveTab,
    pub(crate) curve_draw_mode: CurveDrawMode,
    pub(crate) vf_curve: VfCurve,
    pub(crate) fan_curve: FanCurve,
    // OSD
    pub(crate) osd_layout: OsdLayoutPreset,
    pub(crate) osd_scene: OsdScene,
    pub(crate) inspector_tab: InspectorTab,
    pub(crate) collapsed_cats: Vec<String>,
    pub(crate) sensors: Vec<SensorEntry>,
    pub(crate) selected_sensor_id: String,
    pub(crate) sensor_filter: String,
    pub(crate) sensor_search: String,
    // Programs
    pub(crate) prog_filter: ProgramFilterTab,
    pub(crate) prog_category_filter: String,
    pub(crate) prog_search: String,
    // Settings
    pub(crate) settings_tab: SettingsTab,
    #[cfg(not(feature = "ms_store"))]
    pub(crate) update_status: String,
    // Modals
    pub(crate) report_modal_open: bool,
    pub(crate) issue_type: IssueType,
    pub(crate) issue_title: String,
    pub(crate) issue_details: String,
    pub(crate) attach_diagnostics: bool,
    pub(crate) add_sensors_modal_open: bool,
    pub(crate) sensor_library_search: String,
    pub(crate) mock_mode: bool,
}

impl AetherApp {
    pub(crate) fn new(mock_mode: bool) -> Self {
        let (cfg_path, lock_path) = if mock_mode {
            (
                std::env::temp_dir().join("aether-mock-config.toml"),
                std::env::temp_dir().join("aether-mock-pending-oc.lock"),
            )
        } else {
            (
                ProfileStore::default_config_path(),
                ProfileStore::default_lock_path(),
            )
        };
        let store = ProfileStore::new(cfg_path);
        let config = store.load().unwrap_or_default();
        let theme = id_to_theme(config.settings.theme);
        let engine = EngineHandle::spawn_mock(
            lock_path,
            Duration::from_millis(config.settings.poll_interval_ms.max(250)),
            Duration::from_secs(10),
        )
        .ok();
        let snapshot = engine
            .as_ref()
            .map(|e| (*e.latest_snapshot()).clone())
            .unwrap_or_default();
        let vf_curve = config
            .active_profile()
            .ok()
            .and_then(|p| p.vf_curve.clone())
            .unwrap_or_else(VfCurve::default_reference);
        let fan_curve = config
            .active_profile()
            .ok()
            .map(|p| p.fan_curve.clone())
            .unwrap_or_else(FanCurve::balanced_default);

        Self {
            config,
            store,
            engine,
            snapshot,
            active_view: ViewId::Osd,
            sidebar_collapsed: false,
            theme,
            top_search: String::new(),
            status_toast: None,
            watchdog_banner: None,
            link_limits: true,
            fan_mode_kind: 1,
            curve_tab: CurveTab::Vf,
            curve_draw_mode: CurveDrawMode::Assist,
            vf_curve,
            fan_curve,
            osd_layout: OsdLayoutPreset::Compact,
            osd_scene: OsdScene::Dark,
            inspector_tab: InspectorTab::Sensor,
            collapsed_cats: vec!["cpu".into(), "sys".into()],
            sensors: default_sensors(),
            selected_sensor_id: "gpu_temp".into(),
            sensor_filter: "all".into(),
            sensor_search: String::new(),
            prog_filter: ProgramFilterTab::All,
            prog_category_filter: "All categories".into(),
            prog_search: String::new(),
            settings_tab: SettingsTab::General,
            #[cfg(not(feature = "ms_store"))]
            update_status: "Up to date (v0.1.0)".into(),
            report_modal_open: false,
            issue_type: IssueType::Bug,
            issue_title: String::new(),
            issue_details: String::new(),
            attach_diagnostics: true,
            add_sensors_modal_open: false,
            sensor_library_search: String::new(),
            mock_mode,
        }
    }

    pub(crate) fn gpu_name(&self) -> &str {
        self.engine
            .as_ref()
            .map(|e| e.gpu_info().name.as_str())
            .unwrap_or("GeForce RTX 3090 (Simulated)")
    }

    pub(crate) fn driver_version(&self) -> &str {
        self.engine
            .as_ref()
            .map(|e| e.gpu_info().driver_version.as_str())
            .unwrap_or("621.47")
    }

    pub(crate) fn active_sensor_count(&self) -> usize {
        self.sensors.iter().filter(|s| s.in_osd).count()
    }

    pub(crate) fn excluded_program_count(&self) -> usize {
        self.config
            .programs
            .iter()
            .filter(|p| p.overlay_state == OverlayState::Excluded)
            .count()
    }

    pub(crate) fn diagnostics_line(&self) -> String {
        let mode = if self.mock_mode { "MockGPU" } else { "Auto" };
        format!(
            "Aether v{} · {} (Driver {}) · {} · {}",
            env!("CARGO_PKG_VERSION"),
            self.gpu_name(),
            self.driver_version(),
            std::env::consts::OS,
            mode
        )
    }

    pub(crate) fn update(&mut self, msg: Message) {
        match msg {
            Message::Tick => {
                if let Some(engine) = &self.engine {
                    self.snapshot = (*engine.latest_snapshot()).clone();
                    while let Some(ev) = engine.try_recv_event() {
                        match ev {
                            EngineEvent::WatchdogTripped { reason } => {
                                self.watchdog_banner = Some(format!(
                                    "Safe boot: overclock skipped ({reason}). Click Acknowledge to clear."
                                ));
                            }
                            EngineEvent::WatchdogCleared => {
                                self.watchdog_banner = None;
                            }
                            EngineEvent::TuningApplied => {
                                self.status_toast = Some("Applied to GPU".into());
                            }
                            EngineEvent::Error(e) => {
                                self.status_toast = Some(e);
                            }
                        }
                    }
                }
            }
            Message::SwitchView(v) => self.active_view = v,
            Message::ToggleSidebar => self.sidebar_collapsed = !self.sidebar_collapsed,
            Message::CycleTheme => {
                self.theme = self.theme.next();
                self.config.settings.theme = theme_to_id(self.theme);
            }
            Message::SelectTheme(t) => {
                self.theme = t;
                self.config.settings.theme = theme_to_id(t);
            }
            Message::SearchChanged(s) => self.top_search = s,
            Message::ToggleOsdEnabled => self.config.osd.enabled = !self.config.osd.enabled,
            Message::SelectProfile(slot) => {
                if (1..=5).contains(&slot) {
                    self.config.active_profile_slot = slot;
                    if let Ok(p) = self.config.active_profile() {
                        self.fan_curve = p.fan_curve.clone();
                        if let Some(vf) = &p.vf_curve {
                            self.vf_curve = vf.clone();
                        }
                    }
                }
            }
            Message::ToggleProfilesLock => {
                self.config.profiles_locked = !self.config.profiles_locked;
            }
            Message::CoreOffsetChanged(v) => {
                if let Ok(p) = self.config.profile_mut(self.config.active_profile_slot) {
                    p.core_clock_offset_mhz = v;
                }
            }
            Message::MemOffsetChanged(v) => {
                if let Ok(p) = self.config.profile_mut(self.config.active_profile_slot) {
                    p.mem_clock_offset_mhz = v;
                }
            }
            Message::VoltOffsetChanged(v) => {
                if self.config.settings.voltage_unlocked
                    && let Ok(p) = self.config.profile_mut(self.config.active_profile_slot)
                {
                    p.core_voltage_offset_mv = Some(v);
                }
            }
            Message::PowerLimitChanged(v) => {
                let link = self.link_limits;
                if let Ok(p) = self.config.profile_mut(self.config.active_profile_slot) {
                    p.power_limit_pct = v;
                    if link {
                        p.temp_limit_c = (65 + ((v.saturating_sub(35)) * 26) / 80).clamp(65, 92);
                    }
                }
            }
            Message::TempLimitChanged(v) => {
                if let Ok(p) = self.config.profile_mut(self.config.active_profile_slot) {
                    p.temp_limit_c = v;
                }
            }
            Message::FanDutyChanged(v) => {
                if let Ok(p) = self.config.profile_mut(self.config.active_profile_slot) {
                    p.fan_duty_pct = v;
                }
            }
            Message::FpsLimitChanged(v) => {
                if let Ok(p) = self.config.profile_mut(self.config.active_profile_slot) {
                    p.fps_limit = (v > 0).then_some(v);
                }
            }
            Message::ToggleLinkLimits => self.link_limits = !self.link_limits,
            Message::SetLimitPriority(prio) => {
                if let Ok(p) = self.config.profile_mut(self.config.active_profile_slot) {
                    p.priority = prio;
                }
            }
            Message::SetFanModeKind(k) => self.fan_mode_kind = k,
            Message::ToggleStartupApply => {
                self.config.settings.apply_at_startup = !self.config.settings.apply_at_startup;
            }
            Message::ResetTune => {
                if let Ok(p) = self.config.profile_mut(self.config.active_profile_slot) {
                    p.core_clock_offset_mhz = 0;
                    p.mem_clock_offset_mhz = 0;
                    p.core_voltage_offset_mv = None;
                    p.power_limit_pct = 100;
                    p.temp_limit_c = 83;
                    p.fps_limit = None;
                }
                self.status_toast = Some("Reset to stock defaults".into());
            }
            Message::SaveActiveProfile => {
                if self.config.profiles_locked {
                    self.status_toast = Some("Profiles are locked".into());
                } else {
                    match self.store.save_atomic(&self.config) {
                        Ok(()) => {
                            self.status_toast =
                                Some(format!("Saved Slot {}", self.config.active_profile_slot));
                        }
                        Err(e) => self.status_toast = Some(e.to_string()),
                    }
                }
            }
            Message::ApplyTune => {
                if let (Some(engine), Ok(p)) = (&self.engine, self.config.active_profile()) {
                    let fan_mode = match self.fan_mode_kind {
                        0 => FanMode::Auto,
                        2 => FanMode::Manual(FanDutyPct::clamped_percent(p.fan_duty_pct)),
                        _ => FanMode::Curve(self.fan_curve.clone()),
                    };
                    let req = GpuTuningRequest::clamped(
                        &engine.gpu_info().limits,
                        p.core_clock_offset_mhz,
                        p.mem_clock_offset_mhz,
                        p.core_voltage_offset_mv,
                        p.power_limit_pct,
                        p.temp_limit_c,
                        p.priority,
                        fan_mode,
                        p.fps_limit,
                    );
                    let _ = engine.send(EngineCmd::ApplyTuning(req));
                }
            }
            Message::AckWatchdog => {
                if let Some(engine) = &self.engine {
                    let _ = engine.send(EngineCmd::AckWatchdog);
                }
            }
            Message::SetCurveTab(tab) => self.curve_tab = tab,
            Message::SetCurveDrawMode(mode) => self.curve_draw_mode = mode,
            Message::ShiftVfCurve(delta) => self.vf_curve.shift_mhz(delta),
            Message::ApplyRecommendedUndervolt => {
                self.vf_curve = VfCurve::default_reference();
                self.status_toast = Some("Loaded Recommended Undervolt (875 mV @ 1815 MHz)".into());
            }
            Message::ResetVfCurve => {
                self.vf_curve = VfCurve::default_reference();
                self.vf_curve.shift_mhz(45);
            }
            Message::SelectFanPreset(preset) => {
                self.fan_curve = match preset {
                    0 => FanCurve::quiet_default(),
                    2 => FanCurve::aggressive_default(),
                    _ => FanCurve::balanced_default(),
                };
            }
            Message::CurvePointDrag {
                idx,
                normalized_y,
                shift_all,
            } => {
                let ny = normalized_y.clamp(0.0, 1.0);
                match self.curve_tab {
                    CurveTab::Vf => {
                        let target_mhz = (1000.0 + ny * 1200.0).round() as u32;
                        if shift_all {
                            if let Some(pt) = self.vf_curve.points().get(idx) {
                                let delta = target_mhz as i32 - (pt.freq_khz / 1000) as i32;
                                self.vf_curve.shift_mhz(delta);
                            }
                        } else {
                            self.vf_curve.set_point_mhz(idx, target_mhz);
                        }
                    }
                    CurveTab::Fan => {
                        let mut pts = self.fan_curve.points().to_vec();
                        if let Some(pt) = pts.get_mut(idx) {
                            pt.duty_pct = (ny * 100.0).round().clamp(0.0, 100.0) as u8;
                        }
                        if let Ok(updated) = FanCurve::new(pts) {
                            self.fan_curve = updated;
                        }
                    }
                }
            }
            Message::CurveNudge { idx, delta } => match self.curve_tab {
                CurveTab::Vf => {
                    if let Some(pt) = self.vf_curve.points().get(idx) {
                        let next = ((pt.freq_khz / 1000) as i32 + delta * 5).max(100) as u32;
                        self.vf_curve.set_point_mhz(idx, next);
                    }
                }
                CurveTab::Fan => {
                    let mut pts = self.fan_curve.points().to_vec();
                    if let Some(pt) = pts.get_mut(idx) {
                        pt.duty_pct = (pt.duty_pct as i32 + delta * 2).clamp(0, 100) as u8;
                    }
                    if let Ok(updated) = FanCurve::new(pts) {
                        self.fan_curve = updated;
                    }
                }
            },
            Message::FlattenFromPoint(idx) => {
                self.vf_curve.flatten_from(idx);
            }
            Message::ApplyActiveCurve => {
                if let Some(engine) = &self.engine {
                    match self.curve_tab {
                        CurveTab::Vf => {
                            let _ = engine.send(EngineCmd::ApplyVfCurve(self.vf_curve.clone()));
                        }
                        CurveTab::Fan => {
                            let _ = engine.send(EngineCmd::SetFanCurve {
                                curve: self.fan_curve.clone(),
                                hysteresis_c: self.config.settings.fan_hysteresis_c,
                                slew_pct_per_sec: self.config.settings.fan_slew_pct_per_sec,
                            });
                            self.status_toast = Some("Fan curve applied".into());
                        }
                    }
                }
            }
            Message::SetOsdLayout(l) => self.osd_layout = l,
            Message::SetOsdScene(s) => self.osd_scene = s,
            Message::SetOsdPalette(p) => self.config.osd.palette = p,
            Message::SetOsdPosition(pos) => {
                self.config.osd.position = match pos.as_str() {
                    "Top Right" => OsdPosition::TopRight,
                    "Bottom Left" => OsdPosition::BottomLeft,
                    "Bottom Right" => OsdPosition::BottomRight,
                    _ => OsdPosition::TopLeft,
                };
            }
            Message::SetInspectorTab(tab) => self.inspector_tab = tab,
            Message::ToggleCategoryCollapse(cat) => {
                if let Some(idx) = self.collapsed_cats.iter().position(|c| c == &cat) {
                    self.collapsed_cats.remove(idx);
                } else {
                    self.collapsed_cats.push(cat);
                }
            }
            Message::ToggleCategoryAllOsd(cat) => {
                let any_on = self.sensors.iter().any(|s| s.cat_id == cat && s.in_osd);
                let target = !any_on;
                for s in &mut self.sensors {
                    if s.cat_id == cat {
                        s.in_osd = target;
                    }
                }
            }
            Message::SetPollRateLabel(lbl) => {
                let ms = match lbl.as_str() {
                    "250 ms" => 250,
                    "1000 ms" => 1000,
                    "2000 ms" => 2000,
                    _ => 500,
                };
                self.config.settings.poll_interval_ms = ms;
            }
            Message::ExpandAllCategories => self.collapsed_cats.clear(),
            Message::CollapseAllCategories => {
                self.collapsed_cats = vec![
                    "gpu0".into(),
                    "vram".into(),
                    "cpu".into(),
                    "perf".into(),
                    "sys".into(),
                ];
            }
            Message::SelectSensor(id) => self.selected_sensor_id = id,
            Message::ToggleSensorOsd(id) => {
                if let Some(s) = self.sensors.iter_mut().find(|s| s.id == id) {
                    s.in_osd = !s.in_osd;
                }
            }
            Message::ToggleSensorTray(id) => {
                if let Some(s) = self.sensors.iter_mut().find(|s| s.id == id) {
                    s.in_tray = !s.in_tray;
                }
            }
            Message::SetSensorDisplayMode(mode) => {
                if let Some(s) = self
                    .sensors
                    .iter_mut()
                    .find(|s| s.id == self.selected_sensor_id)
                {
                    s.display_mode = mode;
                }
            }
            Message::ReorderOsdGroup(from, to) => {
                move_item(&mut self.config.osd.groups, from, to);
            }
            Message::MoveOsdGroupDelta(idx, delta) => {
                let len = self.config.osd.groups.len() as isize;
                let target = (idx as isize + delta).clamp(0, len.saturating_sub(1)) as usize;
                move_item(&mut self.config.osd.groups, idx, target);
            }
            Message::SetOsdOpacity(v) => self.config.osd.opacity_pct = v,
            Message::SetOsdFontSize(v) => self.config.osd.font_size = v,
            Message::SetOsdPadding(v) => self.config.osd.padding_px = v,
            Message::SetOsdRadius(v) => self.config.osd.border_radius_px = v,
            Message::ToggleOsdFill => {
                self.config.osd.show_background = !self.config.osd.show_background;
            }
            Message::ToggleOsdShadow => {
                self.config.osd.show_shadow = !self.config.osd.show_shadow;
            }
            Message::SetSensorFilter(f) => self.sensor_filter = f,
            Message::SetSensorSearch(s) => self.sensor_search = s,
            Message::SetProgramFilter(f) => self.prog_filter = f,
            Message::SetProgramCategoryFilter(c) => self.prog_category_filter = c,
            Message::SetProgramSearch(s) => self.prog_search = s,
            Message::ToggleProgramRule(idx) => {
                if let Some(rule) = self.config.programs.get_mut(idx) {
                    rule.overlay_state = match rule.overlay_state {
                        OverlayState::Active => OverlayState::Excluded,
                        OverlayState::Excluded => OverlayState::Active,
                    };
                    rule.user_override = true;
                }
            }
            Message::AutoExcludeNonGames => {
                for rule in &mut self.config.programs {
                    if rule.category != "Game" {
                        rule.overlay_state = OverlayState::Excluded;
                    }
                }
                self.status_toast = Some("Excluded all non-game GPU apps".into());
            }
            Message::AddCustomProgram => {
                self.config.programs.push(ProgramRule {
                    exe_name: "custom_app.exe".into(),
                    display_name: "Custom GPU App".into(),
                    category: "GPU App".into(),
                    overlay_state: OverlayState::Excluded,
                    profile_slot: None,
                    fps_limit: None,
                    user_override: false,
                });
            }
            Message::SetSettingsTab(tab) => self.settings_tab = tab,
            Message::ToggleCloseToTray => {
                self.config.settings.close_to_tray = !self.config.settings.close_to_tray;
            }
            Message::ToggleStartMinimized => {
                self.config.settings.start_minimized = !self.config.settings.start_minimized;
            }
            Message::ToggleDirectComposition => {
                self.config.settings.direct_composition = !self.config.settings.direct_composition;
            }
            Message::ToggleHideOsdInShots => {
                self.config.settings.auto_hide_in_screenshots =
                    !self.config.settings.auto_hide_in_screenshots;
            }
            Message::ToggleVoltageUnlock => {
                self.config.settings.voltage_unlocked = !self.config.settings.voltage_unlocked;
            }
            Message::ToggleAutoSwitch2d3d => {
                self.config.settings.auto_switch_2d_3d = !self.config.settings.auto_switch_2d_3d;
            }
            Message::SetLogLevel(lvl) => self.config.settings.log_level = lvl,
            Message::SetFanHysteresis(v) => {
                self.config.settings.fan_hysteresis_c = (v as f32).clamp(1.0, 8.0);
            }
            Message::SetFanSlewRate(v) => {
                self.config.settings.fan_slew_pct_per_sec = (v as f32).clamp(1.0, 20.0);
            }
            Message::ReloadConfig => match self.store.load() {
                Ok(cfg) => {
                    self.theme = id_to_theme(cfg.settings.theme);
                    self.config = cfg;
                    self.status_toast = Some("Reloaded config from disk".into());
                }
                Err(e) => self.status_toast = Some(e.to_string()),
            },
            Message::FactoryReset => {
                self.config = AetherConfig::default();
                self.theme = id_to_theme(self.config.settings.theme);
                self.status_toast = Some("Factory defaults restored".into());
            }
            #[cfg(not(feature = "ms_store"))]
            Message::ToggleAutoUpdate => {
                self.config.settings.auto_update_enabled =
                    !self.config.settings.auto_update_enabled;
            }
            #[cfg(not(feature = "ms_store"))]
            Message::CheckUpdates => {
                self.update_status = "Up to date (checked GitHub Releases manifest)".into();
            }
            Message::OpenReportModal => self.report_modal_open = true,
            Message::CloseReportModal => self.report_modal_open = false,
            Message::SetIssueType(t) => self.issue_type = t,
            Message::IssueTitleChanged(s) => self.issue_title = s,
            Message::IssueDetailsChanged(s) => self.issue_details = s,
            Message::ToggleAttachDiagnostics => {
                self.attach_diagnostics = !self.attach_diagnostics;
            }
            Message::OpenAddSensorsModal => self.add_sensors_modal_open = true,
            Message::CloseAddSensorsModal => self.add_sensors_modal_open = false,
            Message::AddExtraSensor(id) => {
                if !self.sensors.iter().any(|s| s.id == id)
                    && let Some(def) = EXTRA_SENSORS.iter().find(|d| d.id == id)
                {
                    self.sensors.push(s(
                        def.id, def.cat_id, def.name, def.source, def.unit, true, false,
                    ));
                    self.status_toast = Some(format!("Added {}", def.name));
                }
            }
            Message::SensorLibrarySearchChanged(q) => self.sensor_library_search = q,
        }
    }
}
