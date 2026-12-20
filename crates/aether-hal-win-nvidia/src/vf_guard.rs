//! Guardrails for undocumented NVAPI V-F curve probing (Invariant #4).

use aether_core::{
    HalError, VF_FREQ_KHZ_MAX, VF_FREQ_KHZ_MIN, VF_VOLTAGE_UV_MAX, VF_VOLTAGE_UV_MIN, VfCurve,
    VfPoint,
};

use crate::nvapi_ids::NVAPI_OK;

/// Verify that a read-only NVAPI V-F probe returned `NVAPI_OK` and every point
/// lies inside physical sanity bounds (`500_000..=1_400_000` uV, `100_000..=4_500_000` kHz).
pub fn validate_vf_probe(
    nvapi_status: i32,
    raw_points: &[(u32, u32)],
) -> Result<VfCurve, HalError> {
    if nvapi_status != NVAPI_OK {
        return Err(HalError::DriverError {
            code: nvapi_status,
            context: "NVAPI V-F curve read-only probe".into(),
        });
    }
    if raw_points.len() < 2 {
        return Err(HalError::UnsupportedFeature(
            "V-F probe returned fewer than 2 control points".into(),
        ));
    }
    let mut points = Vec::with_capacity(raw_points.len());
    for &(voltage_uv, freq_khz) in raw_points {
        if !(VF_VOLTAGE_UV_MIN..=VF_VOLTAGE_UV_MAX).contains(&voltage_uv) {
            return Err(HalError::InvalidState(format!(
                "V-F probe voltage {voltage_uv} uV outside [{VF_VOLTAGE_UV_MIN}, {VF_VOLTAGE_UV_MAX}]"
            )));
        }
        if !(VF_FREQ_KHZ_MIN..=VF_FREQ_KHZ_MAX).contains(&freq_khz) {
            return Err(HalError::InvalidState(format!(
                "V-F probe frequency {freq_khz} kHz outside [{VF_FREQ_KHZ_MIN}, {VF_FREQ_KHZ_MAX}]"
            )));
        }
        points.push(VfPoint {
            voltage_uv,
            freq_khz,
        });
    }
    VfCurve::new(points).map_err(|e| HalError::InvalidState(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn probe_accepts_sane_curve() {
        let pts = [
            (750_000, 1_350_000),
            (875_000, 1_815_000),
            (1_050_000, 1_950_000),
        ];
        assert!(validate_vf_probe(NVAPI_OK, &pts).is_ok());
    }

    #[test]
    fn probe_rejects_bad_status_or_physical_outliers() {
        let pts = [(750_000, 1_350_000), (875_000, 1_815_000)];
        assert!(validate_vf_probe(-1, &pts).is_err());
        assert!(
            validate_vf_probe(NVAPI_OK, &[(400_000, 1_350_000), (875_000, 1_815_000)]).is_err()
        );
        assert!(
            validate_vf_probe(NVAPI_OK, &[(750_000, 5_000_000), (875_000, 1_815_000)]).is_err()
        );
        assert!(validate_vf_probe(NVAPI_OK, &[(750_000, 1_350_000)]).is_err());
    }
}
