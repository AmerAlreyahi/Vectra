//! NVAPI Query-Interface IDs referenced in `docs/internal/hardware/nvapi-ids.md`.

#![allow(dead_code)]

pub const NVAPI_OK: i32 = 0;

pub const NVAPI_INITIALIZE: u32 = 0x0150_E828;
pub const NVAPI_UNLOAD: u32 = 0xD22B_DD7E;
pub const NVAPI_ENUM_PHYSICAL_GPUS: u32 = 0xE5AC_921F;
pub const NVAPI_GPU_GET_FULL_NAME: u32 = 0xCEEE_8E9F;
pub const NVAPI_SYS_GET_DRIVER_AND_BRANCH_VERSION: u32 = 0x2926_AAAD;
pub const NVAPI_GPU_GET_THERMAL_SETTINGS: u32 = 0xE364_0A56;
pub const NVAPI_GPU_GET_DYNAMIC_PSTATES_INFO_EX: u32 = 0x60DE_D2ED;
pub const NVAPI_GPU_GET_ALL_CLOCK_FREQUENCIES: u32 = 0xDCB6_16C3;
pub const NVAPI_GPU_GET_COOLER_SETTINGS: u32 = 0xDA14_1340;
pub const NVAPI_GPU_SET_COOLER_LEVELS: u32 = 0x891F_A0AE;
pub const NVAPI_GPU_RESTORE_COOLER_SETTINGS: u32 = 0x8F6E_D0FB;
pub const NVAPI_GPU_CLIENT_POWER_POLICIES_GET_INFO: u32 = 0x3420_6D86;
pub const NVAPI_GPU_CLIENT_POWER_POLICIES_SET_STATUS: u32 = 0xAD95_F5ED;

// Driver Settings (DRS) for anti-cheat-safe native FPS limiting.
pub const NVAPI_DRS_CREATE_SESSION: u32 = 0x0694_D52E;
pub const NVAPI_DRS_DESTROY_SESSION: u32 = 0xDAD9_CFF8;
pub const NVAPI_DRS_LOAD_SETTINGS: u32 = 0x375D_BD6B;
pub const NVAPI_DRS_GET_BASE_PROFILE: u32 = 0xDA84_66A0;
pub const NVAPI_DRS_SET_SETTING: u32 = 0x577D_D202;
pub const NVAPI_DRS_SAVE_SETTINGS: u32 = 0xFCBC_7E14;

/// NVAPI DRS setting ID for Max Frame Rate (`FRL_FPS`).
pub const DRS_SETTING_FRL_FPS: u32 = 0x1083_5002;
/// `NVDRS_DWORD_TYPE` discriminator.
pub const NVDRS_DWORD_TYPE: u32 = 0;

// Undocumented V-F curve probe IDs (guarded by `vf_guard`).
pub const NVAPI_GPU_CLOCK_CLIENT_CLK_VF_POINTS_GET_STATUS: u32 = 0x23F1_B133;
pub const NVAPI_GPU_CLOCK_CLIENT_CLK_VF_POINTS_SET_CONTROL: u32 = 0x073C_EBA2;

/// Encode a validated DRS Max Frame Rate setting value (0 = off/uncapped).
pub fn encode_drs_fps_value(limit: Option<aether_core::FpsLimit>) -> u32 {
    limit.map(aether_core::FpsLimit::get).unwrap_or(0)
}

/// Encode a validated power limit percentage into NVAPI millipercent (e.g. 65% -> 65_000).
pub fn encode_nvapi_power_limit_millipercent(limit: aether_core::PowerLimitPct) -> u32 {
    limit.get().saturating_mul(1000)
}

#[cfg(test)]
mod tests {
    use super::*;
    use aether_core::{FpsLimit, GpuLimits, PowerLimitPct};

    #[test]
    fn drs_fps_and_power_encoding_clamp_safely() {
        assert_eq!(encode_drs_fps_value(None), 0);
        let lim = FpsLimit::clamped(141, &GpuLimits::default());
        assert_eq!(encode_drs_fps_value(Some(lim)), 141);
        let pwr = PowerLimitPct::clamped(65, &GpuLimits::default());
        assert_eq!(encode_nvapi_power_limit_millipercent(pwr), 65_000);
    }
}
