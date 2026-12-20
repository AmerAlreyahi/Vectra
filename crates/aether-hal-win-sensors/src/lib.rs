//! Windows CPU/motherboard sensors via optional PawnIO IOCTLs with PDH fallback.

use aether_core::HalError;
use aether_hal_trait::SensorBackend;

/// Probe for PawnIO IOCTL device or fall back to Windows PDH (M4 hardware integration).
pub fn probe_sensor_backend() -> Result<Box<dyn SensorBackend>, HalError> {
    Err(HalError::BackendUnavailable(
        "PawnIO / Windows PDH sensor backend scheduled for M4".into(),
    ))
}
