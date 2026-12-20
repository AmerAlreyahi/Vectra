//! Windows AMD ADLX GPU backend (FRTC / Radeon Chill and tuning).

use aether_core::HalError;
use aether_hal_trait::GpuBackend;

/// Probe for AMD GPUs via ADLX (M4 hardware integration).
pub fn probe_all() -> Result<Vec<Box<dyn GpuBackend>>, HalError> {
    Err(HalError::BackendUnavailable(
        "AMD ADLX backend scheduled for M4 multi-vendor pass".into(),
    ))
}
