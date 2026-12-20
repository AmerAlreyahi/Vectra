//! Windows Intel IGCL and Level Zero Sysman GPU backend.

use aether_core::HalError;
use aether_hal_trait::GpuBackend;

/// Probe for Intel GPUs via IGCL / Level Zero Sysman (M4 hardware integration).
pub fn probe_all() -> Result<Vec<Box<dyn GpuBackend>>, HalError> {
    Err(HalError::BackendUnavailable(
        "Intel IGCL backend scheduled for M4 multi-vendor pass".into(),
    ))
}
