use serde::{Deserialize, Serialize};

use crate::limits::{GpuCapabilities, GpuLimits};

/// Supported GPU vendors.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GpuVendor {
    Nvidia,
    Amd,
    Intel,
    Mock,
    Unknown,
}

/// Stable runtime index for a detected GPU.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct GpuId(pub usize);

/// Static identity and capability metadata for a detected GPU.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GpuInfo {
    pub id: GpuId,
    pub vendor: GpuVendor,
    pub name: String,
    pub driver_version: String,
    pub backend_name: String,
    pub vram_total_mb: u64,
    pub limits: GpuLimits,
    pub capabilities: GpuCapabilities,
}

/// Live telemetry sample for a single GPU.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct GpuTelemetry {
    pub id: GpuId,
    pub core_clock_mhz: u32,
    pub mem_clock_mhz: u32,
    pub voltage_mv: u32,
    pub temperature_c: f32,
    pub hotspot_temp_c: Option<f32>,
    pub vram_temp_c: Option<f32>,
    pub utilization_pct: f32,
    pub vram_used_mb: u64,
    pub power_watts: f32,
    pub fan_duty_pct: u8,
    pub fan_rpm: Option<u32>,
}

/// Live CPU and system memory telemetry.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct CpuTelemetry {
    pub name: String,
    pub source: String,
    pub package_temp_c: Option<f32>,
    pub utilization_pct: f32,
    pub power_watts: Option<f32>,
    pub clock_mhz: Option<u32>,
    pub ram_used_gb: f32,
    pub ram_total_gb: f32,
}

/// Lock-free frametime statistics snapshot.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct FrameTelemetry {
    pub fps: f32,
    pub frametime_ms: f32,
    pub p1_low_fps: f32,
    pub p01_low_fps: f32,
    pub gpu_busy_ms: Option<f32>,
    pub pc_latency_ms: Option<f32>,
}

/// Immutable telemetry snapshot published over `ArcSwap`.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct TelemetrySnapshot {
    pub timestamp_ms: u64,
    pub gpus: Vec<GpuTelemetry>,
    pub cpu: CpuTelemetry,
    pub frames: FrameTelemetry,
    pub watchdog_tripped: bool,
    pub active_app: Option<String>,
}
