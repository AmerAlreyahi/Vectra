//! Elm-architecture application state and transitions for Aether Desktop.

use std::collections::HashMap;
use std::time::Duration;

use aether_core::{
    AetherConfig, FanCurve, FanDutyPct, FanMode, GpuTuningRequest, OsdPosition, OverlayState,
    ProgramRule, TelemetrySnapshot, VfCurve,
};
use aether_engine::{
    EngineBackendMode, EngineCmd, EngineEvent, EngineHandle, ProfileStore, discover_system_apps,
    extract_app_icon,
};
use aether_ui_kit::{MatteThemeKind, move_item};
use iced::widget::image;

pub(crate) use crate::messages::{
    CurveDrawMode, CurveTab, InspectorTab, IssueType, Message, OsdLayoutPreset, OsdScene,
    ProgramFilterTab, SettingsTab, ViewId,
};
pub(crate) use crate::sensors::{EXTRA_SENSORS, SensorEntry, default_sensors, make_sensor};
pub(crate) use crate::state_helpers::{
    apply_osd_groups_to_sensors, build_github_issue_url, id_to_theme, open_external_url,
    sync_sensors_to_osd_groups, theme_to_id, write_issue_report,
};

pub(crate) struct AetherApp {
    pub(crate) config: AetherConfig,
    pub(crate) store: ProfileStore,
    pub(crate) engine: Option<EngineHandle>,
    pub(crate) snapshot: TelemetrySnapshot,
    pub(crate) active_view: ViewId,
    pub(crate) sidebar_collapsed: bool,
    pub(crate) window_maximized: bool,
    pub(crate) theme: MatteThemeKind,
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
    pub(crate) new_program_exe: String,
    pub(crate) new_program_name: String,
    pub(crate) app_icons: HashMap<String, image::Handle>,
    // Settings
    pub(crate) settings_tab: SettingsTab,
    pub(crate) factory_reset_confirm: bool,
    #[cfg(not(feature = "ms_store"))]
    pub(crate) update_status: String,
    #[cfg(not(feature = "ms_store"))]
    pub(crate) update_rx: Option<std::sync::mpsc::Receiver<String>>,
    // Modals
    pub(crate) report_modal_open: bool,
    pub(crate) issue_type: IssueType,
    pub(crate) issue_title: String,
    pub(crate) issue_details: String,
    pub(crate) attach_diagnostics: bool,
    pub(crate) add_sensors_modal_open: bool,
    pub(crate) sensor_library_search: String,
}

impl AetherApp {
    #[allow(dead_code)]
    pub(crate) fn new(mock_mode: bool) -> Self {
        Self::new_with_options(mock_mode, false, ViewId::Osd)
    }

    pub(crate) fn new_with_options(
        mock_mode: bool,
        live_overlay: bool,
        initial_view: ViewId,
    ) -> Self {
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
        let mut config = if mock_mode {
            AetherConfig::default()
        } else {
            store.load().unwrap_or_default()
        };
        let mut app_icons: HashMap<String, image::Handle> = HashMap::new();
        if !mock_mode {
            for existing in &config.programs {
                if let Some(ref path) = existing.exe_path
                    && let Some((w, h, rgba)) = extract_app_icon(path)
                {
                    app_icons.insert(
                        existing.exe_name.to_ascii_lowercase(),
                        image::Handle::from_rgba(w, h, rgba),
                    );
                }
            }
            for item in discover_system_apps() {
                let key = item.rule.exe_name.to_ascii_lowercase();
                if let Some((w, h, rgba)) = item.icon_rgba {
                    app_icons
                        .entry(key)
                        .or_insert_with(|| image::Handle::from_rgba(w, h, rgba));
                }
                if !config
                    .programs
                    .iter()
                    .any(|p| p.exe_name.eq_ignore_ascii_case(&item.rule.exe_name))
                {
                    config.programs.push(item.rule);
                }
            }
        }
        let theme = id_to_theme(config.settings.theme);
        config.osd.exclude_from_capture = if live_overlay {
            false
        } else {
            config.settings.auto_hide_in_screenshots
        };
        let poll = Duration::from_millis(config.settings.poll_interval_ms.max(250));
        let engine = if mock_mode {
            EngineHandle::spawn_mock_with_options(
                lock_path,
                poll,
                Duration::from_secs(10),
                config.osd.clone(),
                config.programs.clone(),
                live_overlay,
            )
            .ok()
        } else {
            EngineHandle::spawn_live(
                lock_path,
                poll,
                Duration::from_secs(10),
                config.osd.clone(),
                config.programs.clone(),
                false,
            )
            .ok()
        };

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

        let mut sensors = default_sensors();
        apply_osd_groups_to_sensors(&config.osd.groups, &mut sensors);

        let mut app = Self {
            config,
            store,
            engine,
            snapshot,
            active_view: initial_view,
            sidebar_collapsed: false,
            window_maximized: false,
            theme,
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
            sensors,
            selected_sensor_id: "gpu_temp".into(),
            sensor_filter: "all".into(),
            sensor_search: String::new(),
            prog_filter: ProgramFilterTab::All,
            prog_category_filter: "All categories".into(),
            prog_search: String::new(),
            new_program_exe: String::new(),
            new_program_name: String::new(),
            app_icons,
            settings_tab: SettingsTab::General,
            factory_reset_confirm: false,
            #[cfg(not(feature = "ms_store"))]
            update_status: "Up to date (v0.1.0)".into(),
            #[cfg(not(feature = "ms_store"))]
            update_rx: None,
            report_modal_open: false,
            issue_type: IssueType::Bug,
            issue_title: String::new(),
            issue_details: String::new(),
            attach_diagnostics: true,
            add_sensors_modal_open: false,
            sensor_library_search: String::new(),
        };
        if !mock_mode
            && !app.is_read_only_gpu()
            && app.config.settings.apply_at_startup
            && !app.snapshot.watchdog_tripped
        {
            app.apply_active_profile_to_engine();
        }
        app
    }

    pub(crate) fn is_read_only_gpu(&self) -> bool {
        matches!(
            self.engine.as_ref().map(|e| e.backend_mode()),
            Some(EngineBackendMode::LiveReadOnly)
        )
    }

    pub(crate) fn gpu_name(&self) -> &str {
        self.engine
            .as_ref()
            .map(|e| e.gpu_info().name.as_str())
            .unwrap_or("No GPU Detected")
    }

    pub(crate) fn driver_version(&self) -> &str {
        self.engine
            .as_ref()
            .map(|e| e.gpu_info().driver_version.as_str())
            .unwrap_or("—")
    }

    pub(crate) fn backend_label(&self) -> &'static str {
        match self.engine.as_ref().map(|e| e.backend_mode()) {
            Some(EngineBackendMode::Live) => "Live",
            Some(EngineBackendMode::LiveReadOnly) => "Read-Only",
            _ => "MockGPU",
        }
    }

    pub(crate) fn gpu_source_label(&self) -> &'static str {
        let name = self.gpu_name().to_ascii_lowercase();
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

    fn save_config_best_effort(&self) {
        let _ = self.store.save_atomic(&self.config);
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

    pub(crate) fn allowed_program_count(&self) -> usize {
        self.config
            .programs
            .iter()
            .filter(|p| p.overlay_state == OverlayState::Active)
            .count()
    }

    pub(crate) fn open_url(&self, url: &str) {
        open_external_url(url);
    }

    pub(crate) fn diagnostics_line(&self) -> String {
        format!(
            "Aether v{} · {} (Driver {}) · {} · {}",
            env!("CARGO_PKG_VERSION"),
            self.gpu_name(),
            self.driver_version(),
            std::env::consts::OS,
            self.backend_label()
        )
    }

    fn sync_osd(&self) {
        if let Some(engine) = &self.engine {
            let _ = engine.send(EngineCmd::UpdateOsdConfig(self.config.osd.clone()));
        }
    }

    fn sync_programs(&self) {
        if let Some(engine) = &self.engine {
            let _ = engine.send(EngineCmd::UpdateProgramRules(self.config.programs.clone()));
        }
    }

    fn apply_active_profile_to_engine(&mut self) {
        if self.is_read_only_gpu() {
            self.status_toast = Some(
                "Read-only display adapter: vendor GPU driver required to apply tuning".into(),
            );
            return;
        }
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

    pub(crate) fn export_issue_report(&self) -> Result<std::path::PathBuf, String> {
        write_issue_report(
            self.store.path(),
            self.issue_type,
            &self.issue_title,
            &self.issue_details,
            self.attach_diagnostics,
            &self.diagnostics_line(),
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
                            EngineEvent::ActiveAppChanged { .. } => {}
                            EngineEvent::Error(e) => {
                                self.status_toast = Some(e);
                            }
                        }
                    }
                }
                #[cfg(not(feature = "ms_store"))]
                if let Some(rx) = &self.update_rx
                    && let Ok(status) = rx.try_recv()
                {
                    self.update_status = status;
                    self.update_rx = None;
                }
            }
            Message::DismissToast => self.status_toast = None,
            Message::SwitchView(v) => self.active_view = v,
            Message::ToggleSidebar => self.sidebar_collapsed = !self.sidebar_collapsed,
            Message::SelectTheme(t) => {
                self.theme = t;
                self.config.settings.theme = theme_to_id(t);
                self.save_config_best_effort();
            }
            Message::ToggleOsdEnabled => {
                self.config.osd.enabled = !self.config.osd.enabled;
                self.sync_osd();
                self.save_config_best_effort();
            }
            Message::SelectProfile(slot) => {
                if (1..=5).contains(&slot) {
                    self.config.active_profile_slot = slot;
                    if let Ok(p) = self.config.active_profile() {
                        self.fan_curve = p.fan_curve.clone();
                        if let Some(vf) = &p.vf_curve {
                            self.vf_curve = vf.clone();
                        }
                    }
                    self.save_config_best_effort();
                }
            }
            Message::ToggleProfilesLock => {
                self.config.profiles_locked = !self.config.profiles_locked;
                self.save_config_best_effort();
            }
            Message::CoreOffsetChanged(v) => {
                if !self.config.profiles_locked
                    && let Ok(p) = self.config.profile_mut(self.config.active_profile_slot)
                {
                    p.core_clock_offset_mhz = v;
                }
            }
            Message::MemOffsetChanged(v) => {
                if !self.config.profiles_locked
                    && let Ok(p) = self.config.profile_mut(self.config.active_profile_slot)
                {
                    p.mem_clock_offset_mhz = v;
                }
            }
            Message::VoltOffsetChanged(v) => {
                if !self.config.profiles_locked
                    && self.config.settings.voltage_unlocked
                    && let Ok(p) = self.config.profile_mut(self.config.active_profile_slot)
                {
                    p.core_voltage_offset_mv = Some(v);
                }
            }
            Message::PowerLimitChanged(v) => {
                let link = self.link_limits;
                if !self.config.profiles_locked
                    && let Ok(p) = self.config.profile_mut(self.config.active_profile_slot)
                {
                    p.power_limit_pct = v;
                    if link {
                        p.temp_limit_c = (65 + ((v.saturating_sub(35)) * 26) / 80).clamp(65, 92);
                    }
                }
            }
            Message::TempLimitChanged(v) => {
                let link = self.link_limits;
                if !self.config.profiles_locked
                    && let Ok(p) = self.config.profile_mut(self.config.active_profile_slot)
                {
                    p.temp_limit_c = v;
                    if link {
                        p.power_limit_pct =
                            (35 + ((v.saturating_sub(65)) * 80) / 26).clamp(35, 115);
                    }
                }
            }
            Message::FanDutyChanged(v) => {
                if !self.config.profiles_locked
                    && let Ok(p) = self.config.profile_mut(self.config.active_profile_slot)
                {
                    p.fan_duty_pct = v;
                }
            }
            Message::FpsLimitChanged(v) => {
                if !self.config.profiles_locked
                    && let Ok(p) = self.config.profile_mut(self.config.active_profile_slot)
                {
                    p.fps_limit = (v > 0).then_some(v);
                }
            }
            Message::ToggleLinkLimits => self.link_limits = !self.link_limits,
            Message::SetLimitPriority(prio) => {
                if !self.config.profiles_locked
                    && let Ok(p) = self.config.profile_mut(self.config.active_profile_slot)
                {
                    p.priority = prio;
                }
            }
            Message::SetFanModeKind(k) => self.fan_mode_kind = k,
            Message::ToggleStartupApply => {
                self.config.settings.apply_at_startup = !self.config.settings.apply_at_startup;
                self.save_config_best_effort();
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
            Message::ApplyTune => self.apply_active_profile_to_engine(),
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
                self.vf_curve = VfCurve::stock_default();
                self.status_toast = Some("Reset V/F curve to unmodified stock ramp".into());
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
            Message::FlattenFromPoint(idx) => self.vf_curve.flatten_from(idx),
            Message::ApplyActiveCurve => {
                if self.is_read_only_gpu() {
                    self.status_toast = Some(
                        "Read-only display adapter: vendor GPU driver required to apply curve"
                            .into(),
                    );
                    return;
                }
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
            Message::SetOsdPalette(p) => {
                self.config.osd.palette = p;
                self.sync_osd();
                self.save_config_best_effort();
            }
            Message::SetOsdPosition(pos) => {
                self.config.osd.position = match pos.as_str() {
                    "Top Right" => OsdPosition::TopRight,
                    "Bottom Left" => OsdPosition::BottomLeft,
                    "Bottom Right" => OsdPosition::BottomRight,
                    _ => OsdPosition::TopLeft,
                };
                self.sync_osd();
                self.save_config_best_effort();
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
                sync_sensors_to_osd_groups(&self.sensors, &mut self.config.osd.groups);
                self.sync_osd();
                self.save_config_best_effort();
            }
            Message::SetPollRateLabel(lbl) => {
                let ms = match lbl.as_str() {
                    "250 ms" => 250,
                    "1000 ms" => 1000,
                    "2000 ms" => 2000,
                    _ => 500,
                };
                self.config.settings.poll_interval_ms = ms;
                if let Some(engine) = &self.engine {
                    let _ = engine.send(EngineCmd::SetPollInterval(Duration::from_millis(ms)));
                }
                self.save_config_best_effort();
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
                sync_sensors_to_osd_groups(&self.sensors, &mut self.config.osd.groups);
                self.sync_osd();
                self.save_config_best_effort();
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
                self.sync_osd();
                self.save_config_best_effort();
            }
            Message::MoveOsdGroupDelta(idx, delta) => {
                let len = self.config.osd.groups.len() as isize;
                let target = (idx as isize + delta).clamp(0, len.saturating_sub(1)) as usize;
                move_item(&mut self.config.osd.groups, idx, target);
                self.sync_osd();
                self.save_config_best_effort();
            }
            Message::ToggleOsdGroupDivider(idx) => {
                if let Some(g) = self.config.osd.groups.get_mut(idx) {
                    g.divider_after = !g.divider_after;
                    self.sync_osd();
                    self.save_config_best_effort();
                }
            }
            Message::SetOsdOpacity(v) => {
                self.config.osd.opacity_pct = v;
                self.sync_osd();
                self.save_config_best_effort();
            }
            Message::SetOsdFontSize(v) => {
                self.config.osd.font_size = v;
                self.sync_osd();
                self.save_config_best_effort();
            }
            Message::SetOsdPadding(v) => {
                self.config.osd.padding_px = v;
                self.sync_osd();
                self.save_config_best_effort();
            }
            Message::SetOsdRadius(v) => {
                self.config.osd.border_radius_px = v;
                self.sync_osd();
                self.save_config_best_effort();
            }
            Message::ToggleOsdFill => {
                self.config.osd.show_background = !self.config.osd.show_background;
                self.sync_osd();
                self.save_config_best_effort();
            }
            Message::ToggleOsdShadow => {
                self.config.osd.show_shadow = !self.config.osd.show_shadow;
                self.sync_osd();
                self.save_config_best_effort();
            }
            Message::SetSensorFilter(f) => self.sensor_filter = f,
            Message::SetSensorSearch(s) => self.sensor_search = s,
            Message::SetProgramFilter(f) => self.prog_filter = f,
            Message::SetProgramCategoryFilter(c) => self.prog_category_filter = c,
            Message::SetProgramSearch(s) => self.prog_search = s,
            Message::NewProgramExeChanged(s) => self.new_program_exe = s,
            Message::NewProgramNameChanged(s) => self.new_program_name = s,
            Message::ToggleProgramRule(idx) => {
                if let Some(rule) = self.config.programs.get_mut(idx) {
                    rule.overlay_state = match rule.overlay_state {
                        OverlayState::Active => OverlayState::Excluded,
                        OverlayState::Excluded => OverlayState::Active,
                    };
                    rule.user_override = true;
                    self.sync_programs();
                }
            }
            Message::AutoExcludeNonGames => {
                for rule in &mut self.config.programs {
                    if rule.category != "Game" {
                        rule.overlay_state = OverlayState::Excluded;
                    }
                }
                self.sync_programs();
                self.status_toast = Some("Excluded all non-game GPU apps".into());
            }
            Message::RefreshPrograms => {
                let discovered = discover_system_apps();
                let count = discovered.len();
                for item in discovered {
                    let key = item.rule.exe_name.to_ascii_lowercase();
                    if let Some((w, h, rgba)) = item.icon_rgba {
                        self.app_icons
                            .insert(key, image::Handle::from_rgba(w, h, rgba));
                    }
                    if !self
                        .config
                        .programs
                        .iter()
                        .any(|p| p.exe_name.eq_ignore_ascii_case(&item.rule.exe_name))
                    {
                        self.config.programs.push(item.rule);
                    }
                }
                self.sync_programs();
                self.status_toast = Some(format!("Detected {count} apps on this machine"));
            }
            Message::AddCustomProgram => {
                let raw_exe = self.new_program_exe.trim();
                if raw_exe.is_empty() {
                    self.status_toast = Some("Enter an executable filename first".into());
                    return;
                }
                let exe_name = raw_exe.to_ascii_lowercase();
                if self
                    .config
                    .programs
                    .iter()
                    .any(|p| p.exe_name.eq_ignore_ascii_case(&exe_name))
                {
                    self.status_toast = Some(format!("{exe_name} is already listed"));
                    return;
                }
                let display_name = if self.new_program_name.trim().is_empty() {
                    exe_name
                        .strip_suffix(".exe")
                        .unwrap_or(&exe_name)
                        .to_string()
                } else {
                    self.new_program_name.trim().to_string()
                };
                self.config.programs.push(ProgramRule {
                    exe_name: exe_name.clone(),
                    exe_path: None,
                    display_name,
                    category: "Game".into(),
                    overlay_state: OverlayState::Active,
                    profile_slot: None,
                    fps_limit: None,
                    user_override: true,
                });
                self.new_program_exe.clear();
                self.new_program_name.clear();
                self.sync_programs();
                self.status_toast = Some(format!("Added {exe_name} to allowlist"));
            }
            Message::SetSettingsTab(tab) => {
                self.settings_tab = tab;
                self.active_view = ViewId::Settings;
            }
            Message::ToggleCloseToTray => {
                self.config.settings.close_to_tray = !self.config.settings.close_to_tray;
                self.save_config_best_effort();
            }
            Message::ToggleStartMinimized => {
                self.config.settings.start_minimized = !self.config.settings.start_minimized;
                self.save_config_best_effort();
            }
            Message::ToggleDirectComposition => {
                self.config.settings.direct_composition = !self.config.settings.direct_composition;
                self.save_config_best_effort();
            }
            Message::ToggleHideOsdInShots => {
                self.config.settings.auto_hide_in_screenshots =
                    !self.config.settings.auto_hide_in_screenshots;
                self.config.osd.exclude_from_capture =
                    self.config.settings.auto_hide_in_screenshots;
                self.sync_osd();
                self.save_config_best_effort();
            }
            Message::ToggleVoltageUnlock => {
                self.config.settings.voltage_unlocked = !self.config.settings.voltage_unlocked;
                self.save_config_best_effort();
            }
            Message::ToggleAutoSwitch2d3d => {
                self.config.settings.auto_switch_2d_3d = !self.config.settings.auto_switch_2d_3d;
                self.save_config_best_effort();
            }
            Message::SetProfile2dSlot(slot) => {
                self.config.settings.profile_2d_slot = slot.clamp(1, 5);
                self.save_config_best_effort();
            }
            Message::SetProfile3dSlot(slot) => {
                self.config.settings.profile_3d_slot = slot.clamp(1, 5);
                self.save_config_best_effort();
            }
            Message::SetLogLevel(lvl) => {
                self.config.settings.log_level = lvl;
                self.save_config_best_effort();
            }
            Message::SetFanHysteresis(v) => {
                self.config.settings.fan_hysteresis_c = ((v as f32) * 0.5).clamp(1.0, 8.0);
                self.save_config_best_effort();
            }
            Message::SetFanSlewRate(v) => {
                self.config.settings.fan_slew_pct_per_sec = (v as f32).clamp(1.0, 20.0);
                self.save_config_best_effort();
            }
            Message::ReloadConfig => match self.store.load() {
                Ok(cfg) => {
                    self.theme = id_to_theme(cfg.settings.theme);
                    self.config = cfg;
                    self.sync_osd();
                    self.sync_programs();
                    self.status_toast = Some("Reloaded config from disk".into());
                }
                Err(e) => self.status_toast = Some(e.to_string()),
            },
            Message::RequestFactoryReset => self.factory_reset_confirm = true,
            Message::CancelFactoryReset => self.factory_reset_confirm = false,
            Message::FactoryReset => {
                self.factory_reset_confirm = false;
                self.config = AetherConfig::default();
                self.theme = id_to_theme(self.config.settings.theme);
                self.sensors = default_sensors();
                self.vf_curve = VfCurve::default_reference();
                self.fan_curve = FanCurve::balanced_default();
                self.fan_mode_kind = 1;
                self.save_config_best_effort();
                self.sync_osd();
                self.sync_programs();
                self.status_toast = Some("Factory defaults restored and saved".into());
            }
            #[cfg(not(feature = "ms_store"))]
            Message::ToggleAutoUpdate => {
                self.config.settings.auto_update_enabled =
                    !self.config.settings.auto_update_enabled;
            }
            #[cfg(not(feature = "ms_store"))]
            Message::CheckUpdates => {
                self.update_status = "Checking GitHub Releases...".into();
                let (tx, rx) = std::sync::mpsc::channel();
                self.update_rx = Some(rx);
                let _ = std::thread::Builder::new()
                    .name("aether-updater".into())
                    .spawn(move || {
                        let status = match aether_engine::updater::fetch_github_latest(
                            env!("CARGO_PKG_VERSION"),
                            "AmerAlreyahi/Vectra",
                        ) {
                            Ok(Some(m)) => format!("Update available: v{}", m.version),
                            Ok(None) => format!("Up to date (v{})", env!("CARGO_PKG_VERSION")),
                            Err(e) => format!("Update check unavailable: {e}"),
                        };
                        let _ = tx.send(status);
                    });
            }
            Message::OpenReportModal => self.report_modal_open = true,
            Message::CloseReportModal => self.report_modal_open = false,
            Message::SetIssueType(t) => self.issue_type = t,
            Message::IssueTitleChanged(s) => self.issue_title = s,
            Message::IssueDetailsChanged(s) => self.issue_details = s,
            Message::ToggleAttachDiagnostics => {
                self.attach_diagnostics = !self.attach_diagnostics;
            }
            Message::ExportReport => match self.export_issue_report() {
                Ok(path) => {
                    self.status_toast = Some(format!(
                        "Saved report to {}",
                        path.file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("report")
                    ));
                    self.report_modal_open = false;
                }
                Err(e) => self.status_toast = Some(e),
            },
            Message::OpenGithubIssue => {
                let url = build_github_issue_url(
                    self.issue_type,
                    &self.issue_title,
                    &self.issue_details,
                    self.attach_diagnostics,
                    &self.diagnostics_line(),
                );
                self.open_url(&url);
                self.status_toast = Some("Opening GitHub issue page in your browser".into());
                self.report_modal_open = false;
            }
            Message::OpenAddSensorsModal => self.add_sensors_modal_open = true,
            Message::CloseAddSensorsModal => self.add_sensors_modal_open = false,
            Message::AddExtraSensor(id) => {
                if !self.sensors.iter().any(|s| s.id == id)
                    && let Some(def) = EXTRA_SENSORS.iter().find(|d| d.id == id)
                {
                    self.sensors.push(make_sensor(
                        def.id, def.cat_id, def.name, def.source, def.unit, true, false,
                    ));
                    sync_sensors_to_osd_groups(&self.sensors, &mut self.config.osd.groups);
                    self.sync_osd();
                    self.save_config_best_effort();
                    self.status_toast = Some(format!("Added {}", def.name));
                }
            }
            Message::SensorLibrarySearchChanged(q) => self.sensor_library_search = q,
            Message::WindowDrag
            | Message::WindowMinimize
            | Message::WindowToggleMaximize
            | Message::WindowDragResize(_)
            | Message::WindowClose
            | Message::OpenExternalUrl(_) => {}
        }
    }
}
