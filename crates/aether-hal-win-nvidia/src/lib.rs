//! Windows NVIDIA GPU backend using runtime-loaded `nvapi64.dll`.

pub mod backend;
pub mod nvapi_ids;
pub mod vf_guard;

pub use backend::NvApiGpuBackend;
pub use vf_guard::validate_vf_probe;
