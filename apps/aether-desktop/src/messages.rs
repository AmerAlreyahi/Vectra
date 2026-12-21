//! UI view/tab enums and Elm `Message` definitions for Aether Desktop.

use aether_core::{LimitPriority, OsdPaletteId};
use aether_ui_kit::MatteThemeKind;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ViewId {
    Tune,
    Curves,
    Osd,
    Programs,
    Settings,
}

impl ViewId {
    pub(crate) fn from_cli(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "tune" => Some(Self::Tune),
            "curves" => Some(Self::Curves),
            "osd" | "sensors" => Some(Self::Osd),
            "programs" | "apps" => Some(Self::Programs),
            "settings" => Some(Self::Settings),
            _ => None,
        }
    }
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

#[derive(Debug, Clone)]
pub(crate) enum Message {
    Tick,
    DismissToast,
    SwitchView(ViewId),
    ToggleSidebar,
    SelectTheme(MatteThemeKind),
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
    ToggleOsdGroupDivider(usize),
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
    NewProgramExeChanged(String),
    NewProgramNameChanged(String),
    ToggleProgramRule(usize),
    AutoExcludeNonGames,
    RefreshPrograms,
    AddCustomProgram,
    // Settings view
    SetSettingsTab(SettingsTab),
    ToggleCloseToTray,
    ToggleStartMinimized,
    ToggleDirectComposition,
    ToggleHideOsdInShots,
    ToggleVoltageUnlock,
    ToggleAutoSwitch2d3d,
    SetProfile2dSlot(u8),
    SetProfile3dSlot(u8),
    SetLogLevel(String),
    SetFanHysteresis(i32),
    SetFanSlewRate(i32),
    ReloadConfig,
    RequestFactoryReset,
    CancelFactoryReset,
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
    ExportReport,
    OpenGithubIssue,
    OpenAddSensorsModal,
    CloseAddSensorsModal,
    AddExtraSensor(String),
    SensorLibrarySearchChanged(String),
    // Frameless window & links
    WindowDrag,
    WindowMinimize,
    WindowToggleMaximize,
    WindowDragResize(iced::window::Direction),
    WindowClose,
    OpenExternalUrl(String),
}
