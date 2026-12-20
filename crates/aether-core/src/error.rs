use thiserror::Error;

/// Pure domain validation and serialization errors.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum CoreError {
    #[error("value {value} for {field} is outside allowed range [{min}, {max}]")]
    OutOfRange {
        field: &'static str,
        value: i64,
        min: i64,
        max: i64,
    },
    #[error("invalid range for {field}: min {min} > max {max}")]
    InvalidRange {
        field: &'static str,
        min: i64,
        max: i64,
    },
    #[error("invalid curve: {0}")]
    InvalidCurve(String),
    #[error("invalid profile slot {0}; valid slots are 1..=5")]
    InvalidProfileSlot(u8),
    #[error("serialization error: {0}")]
    Serialization(String),
}

/// Hardware abstraction errors returned across FFI boundaries (never panic).
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum HalError {
    #[error("backend unavailable: {0}")]
    BackendUnavailable(String),
    #[error("permission denied: {0}")]
    PermissionDenied(String),
    #[error("unsupported feature: {0}")]
    UnsupportedFeature(String),
    #[error("driver error {code} during {context}")]
    DriverError { code: i32, context: String },
    #[error("GPU device reset (TDR) detected")]
    DeviceResetTdr,
    #[error("invalid hardware state: {0}")]
    InvalidState(String),
}
