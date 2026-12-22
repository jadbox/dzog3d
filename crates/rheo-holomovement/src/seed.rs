//! Holomovement seed record and observer projection operators (HM6 core).
//!
//! The seed is the invertible/canonical record of the pre-space complex, its
//! observation boundary data and any active whole/field sectors. A generator
//! writes it; observers project measured channels from the same p-set state.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::closure::ObservedSpanChart;
use crate::complex::Complex;
use crate::field_functional::ModeFieldFunctional;
use crate::motif::MotifChartExtraction;
use crate::prespace::{PSet, PreSpaceComplex, Provenance, RegionId};
use crate::whole::WholeChart;

pub const HOLOMOVEMENT_SEED_SCHEMA: &str = "rheo-holomovement-seed/1";
/// Content-addressed binary seed envelope: 8-byte magic+version, little-endian
/// payload length, canonical JSON seed payload, and SHA-256 checksum.
pub const HSEED4_MAGIC: &[u8; 8] = b"HSEED4\x00\x01";
const HSEED4_HEADER_BYTES: usize = 12;
const HSEED4_CHECKSUM_BYTES: usize = 32;

/// Diagonal observation uncertainty contract: pose (position/rotation),
/// mask, depth, appearance RGB and per-p-set-channel variances. All values
/// are finite non-negative variances; absent covariance preserves legacy seed
/// bytes and means "not reported".
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ObservationCovariance {
    pub pose: [f64; 6],
    pub mask_variance: f64,
    pub depth_variance: f64,
    pub appearance_variance: [f64; 3],
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub channel_variance: Vec<f64>,
}

impl ObservationCovariance {
    pub fn validate(&self) -> Result<(), String> {
        if self.pose.iter().any(|value| !value.is_finite() || *value < 0.0)
            || !self.mask_variance.is_finite()
            || self.mask_variance < 0.0
            || !self.depth_variance.is_finite()
            || self.depth_variance < 0.0
            || self
                .appearance_variance
                .iter()
                .any(|value| !value.is_finite() || *value < 0.0)
            || self
                .channel_variance
                .iter()
                .any(|value| !value.is_finite() || *value < 0.0)
        {
            return Err("observation covariance contains negative or non-finite variance".into());
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ObservationOperator {
    pub id: u64,
    pub frame_index: u64,
    /// Region measurement weights (dual pairing coefficients).
    pub region_weights: Vec<(RegionId, Complex)>,
    pub mask_fraction: f64,
    pub provenance: Provenance,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub covariance: Option<ObservationCovariance>,
}

impl ObservationOperator {
    pub fn new(
        id: u64,
        frame_index: u64,
        region_weights: Vec<(RegionId, Complex)>,
        mask_fraction: f64,
        provenance: Provenance,
    ) -> Result<Self, String> {
        if region_weights.is_empty() {
            return Err("observation operator needs at least one region weight".into());
        }
        if region_weights
            .iter()
            .any(|(_, weight)| !weight.is_finite())
        {
            return Err("observation region weight is not finite".into());
        }
        if !mask_fraction.is_finite() || !(0.0..=1.0).contains(&mask_fraction) {
            return Err("observation mask fraction is outside [0, 1]".into());
        }
        Ok(Self {
            id,
            frame_index,
            region_weights,
            mask_fraction,
            provenance,
            covariance: None,
        })
    }

    pub fn with_covariance(mut self, covariance: ObservationCovariance) -> Result<Self, String> {
        covariance.validate()?;
        self.covariance = Some(covariance);
        Ok(self)
    }

    /// Diagonal variance of the dual-pairing projected channel estimate.
    /// Uses the normalized observation weights and the reported per-channel
    /// variance; returns `None` when no channel covariance was supplied.
    pub fn projected_variance(&self, channel: usize) -> Result<Option<f64>, String> {
        let Some(covariance) = &self.covariance else {
            return Ok(None);
        };
        covariance.validate()?;
        if covariance.channel_variance.is_empty() {
            return Ok(Some(0.0));
        }
        if channel >= covariance.channel_variance.len() {
            return Err(format!(
                "observation covariance channel {channel} is outside {} channels",
                covariance.channel_variance.len()
            ));
        }
        let weight_sum: f64 = self.region_weights.iter().map(|(_, weight)| weight.norm()).sum();
        if weight_sum <= 1.0e-15 {
            return Err("observation operator has zero weight norm".into());
        }
        let normalized_sq: f64 = self
            .region_weights
            .iter()
            .map(|(_, weight)| (weight.norm() / weight_sum).powi(2))
            .sum();
        Ok(Some(covariance.channel_variance[channel] * normalized_sq))
    }

    /// Dual-pairing projection of one p-set channel: `Σ_i w_i e_i^p`.
    pub fn project_channel(&self, pset: &PSet, channel: usize) -> Result<Complex, String> {
        if channel >= pset.channels {
            return Err(format!(
                "p-set channel {channel} is outside {} channels",
                pset.channels
            ));
        }
        let mut sum = Complex::ZERO;
        for (region, weight) in &self.region_weights {
            let values = pset
                .values(*region)
                .ok_or_else(|| format!("observation references unknown region {region:?}"))?;
            sum += *weight * values[channel];
        }
        Ok(sum)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HolomovementSeed {
    pub schema: String,
    pub pre_space: PreSpaceComplex,
    pub observations: Vec<ObservationOperator>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub whole: Option<WholeChart>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub field: Option<ModeFieldFunctional>,
    /// Fit-only observed local chart plus its order/motif-closed inferred
    /// slices (optional; absent seeds keep canonical bytes unchanged).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub local_chart: Option<ObservedSpanChart>,
    /// Fit-only observed motif-mode charts (deterministic motif dictionary +
    /// one-hot contact chart + inferred ordered bands); empty seeds stay
    /// byte-identical.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub motif_charts: Vec<MotifChartExtraction>,
    /// Fit-only observed support-plane regions (contact support projection);
    /// empty seeds stay byte-identical.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub support_plane_charts: Vec<crate::tangent::SupportPlaneChart>,
    /// Fit-only oriented contact-splat support charts (visibility-aware
    /// geometry field); empty seeds stay byte-identical.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub support_splat_charts: Vec<crate::tangent::SupportSplatChart>,
}

impl HolomovementSeed {
    pub fn new(
        pre_space: PreSpaceComplex,
        observations: Vec<ObservationOperator>,
        whole: Option<WholeChart>,
        field: Option<ModeFieldFunctional>,
    ) -> Result<Self, String> {
        let seed = Self {
            schema: HOLOMOVEMENT_SEED_SCHEMA.to_string(),
            pre_space,
            observations,
            whole,
            field,
            local_chart: None,
            motif_charts: Vec::new(),
            support_plane_charts: Vec::new(),
            support_splat_charts: Vec::new(),
        };
        seed.validate()?;
        Ok(seed)
    }

    /// Attach a validated fit-only observed span chart with its inferred
    /// slices; absent charts keep seed bytes unchanged.
    pub fn with_local_chart(mut self, chart: ObservedSpanChart) -> Result<Self, String> {
        chart.validate()?;
        self.local_chart = Some(chart);
        self.validate()?;
        Ok(self)
    }

    /// Attach validated fit-only motif-mode charts with their inferred bands.
    pub fn with_motif_charts(
        mut self,
        charts: Vec<MotifChartExtraction>,
    ) -> Result<Self, String> {
        for chart in &charts {
            chart.validate()?;
        }
        self.motif_charts = charts;
        self.validate()?;
        Ok(self)
    }

    /// Attach validated fit-only oriented support-splat charts; absent charts
    /// keep seed bytes unchanged.
    pub fn with_support_splat_charts(
        mut self,
        charts: Vec<crate::tangent::SupportSplatChart>,
    ) -> Result<Self, String> {
        for chart in &charts {
            chart.validate()?;
        }
        self.support_splat_charts = charts;
        self.validate()?;
        Ok(self)
    }

    /// Attach validated fit-only support-plane charts; absent charts keep seed
    /// bytes unchanged.
    pub fn with_support_plane_charts(
        mut self,
        charts: Vec<crate::tangent::SupportPlaneChart>,
    ) -> Result<Self, String> {
        for chart in &charts {
            chart.validate()?;
        }
        self.support_plane_charts = charts;
        self.validate()?;
        Ok(self)
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.schema != HOLOMOVEMENT_SEED_SCHEMA {
            return Err(format!(
                "holomovement seed schema {:?} is not {HOLOMOVEMENT_SEED_SCHEMA}",
                self.schema
            ));
        }
        self.pre_space.validate()?;
        let regions: BTreeSet<RegionId> = self.pre_space.regions.keys().copied().collect();
        let mut ids = BTreeSet::new();
        for observation in &self.observations {
            let mut seen = BTreeSet::new();
            for (region, weight) in &observation.region_weights {
                if !regions.contains(region) {
                    return Err("observation references a region outside pre-space".into());
                }
                if !weight.is_finite() {
                    return Err("observation weight is not finite".into());
                }
                if !seen.insert(*region) {
                    return Err("observation has duplicate region weights".into());
                }
            }
            if !observation.mask_fraction.is_finite()
                || !(0.0..=1.0).contains(&observation.mask_fraction)
                || observation.region_weights.is_empty()
            {
                return Err("observation operator is invalid".into());
            }
            if let Some(covariance) = &observation.covariance {
                covariance.validate()?;
            }
            if !ids.insert(observation.id) {
                return Err("duplicate observation id".into());
            }
        }
        if let Some(whole) = &self.whole {
            if whole.norm_sq() <= 1.0e-15 {
                return Err("whole state in seed is zero".into());
            }
        }
        if let Some(field) = &self.field {
            // ModeFieldFunctional is validated on construction; check finite.
            if field.modes.is_empty()
                || field
                    .modes
                    .iter()
                    .any(|mode| !mode.frequency.is_finite() || !mode.alpha.is_finite())
            {
                return Err("field sector in seed is invalid".into());
            }
        }
        if let Some(chart) = &self.local_chart {
            chart.validate()?;
        }
        for chart in &self.motif_charts {
            chart.validate()?;
        }
        for chart in &self.support_plane_charts {
            chart.validate()?;
        }
        for chart in &self.support_splat_charts {
            chart.validate()?;
        }
        Ok(())
    }

    pub fn observation(&self, id: u64) -> Option<&ObservationOperator> {
        self.observations
            .iter()
            .find(|observation| observation.id == id)
    }

    pub fn project_channel(&self, observation_id: u64, channel: usize) -> Result<Complex, String> {
        let observation = self
            .observation(observation_id)
            .ok_or_else(|| format!("observation id {observation_id} not found"))?;
        observation.project_channel(&self.pre_space.p_sets, channel)
    }

    pub fn encode_json(&self) -> Result<String, String> {
        self.validate()?;
        serde_json::to_string(self).map_err(|error| error.to_string())
    }

    pub fn decode_json(text: &str) -> Result<Self, String> {
        let seed: Self = serde_json::from_str(text).map_err(|error| error.to_string())?;
        seed.validate()?;
        Ok(seed)
    }

    pub fn digest(&self) -> Result<String, String> {
        self.validate()?;
        let bytes = serde_json::to_vec(self).map_err(|error| error.to_string())?;
        let mut hasher = Sha256::new();
        hasher.update(bytes);
        Ok(format!("{:x}", hasher.finalize()))
    }

    /// Canonical `HSEED4` binary envelope with embedded SHA-256 payload
    /// checksum. Deterministic for equal seed content; decode rejects any
    /// truncated, re-ordered, corrupted or wrong-version record.
    pub fn encode_hseed4(&self) -> Result<Vec<u8>, String> {
        self.validate()?;
        let payload = serde_json::to_vec(self).map_err(|error| error.to_string())?;
        let length = u32::try_from(payload.len())
            .map_err(|_| "holomovement seed exceeds HSEED4 length limit".to_string())?;
        let checksum = Sha256::digest(&payload);
        let mut out = Vec::with_capacity(
            HSEED4_HEADER_BYTES + payload.len() + HSEED4_CHECKSUM_BYTES,
        );
        out.extend_from_slice(HSEED4_MAGIC);
        out.extend_from_slice(&length.to_le_bytes());
        out.extend_from_slice(&payload);
        out.extend_from_slice(&checksum);
        Ok(out)
    }

    pub fn decode_hseed4(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() < HSEED4_HEADER_BYTES + HSEED4_CHECKSUM_BYTES {
            return Err("HSEED4 seed is truncated before header/checksum".into());
        }
        if &bytes[..HSEED4_MAGIC.len()] != HSEED4_MAGIC {
            return Err("HSEED4 magic/version mismatch".into());
        }
        let length = u32::from_le_bytes(
            bytes[8..12]
                .try_into()
                .map_err(|_| "HSEED4 payload length is malformed".to_string())?,
        ) as usize;
        let payload_end = HSEED4_HEADER_BYTES
            .checked_add(length)
            .ok_or_else(|| "HSEED4 payload length overflow".to_string())?;
        if payload_end + HSEED4_CHECKSUM_BYTES != bytes.len() {
            return Err("HSEED4 payload length does not match record length".into());
        }
        let payload = &bytes[HSEED4_HEADER_BYTES..payload_end];
        let stored = &bytes[payload_end..];
        let computed = Sha256::digest(payload);
        if stored != computed.as_slice() {
            return Err("HSEED4 checksum mismatch".into());
        }
        let seed: Self = serde_json::from_slice(payload).map_err(|error| error.to_string())?;
        seed.validate()?;
        Ok(seed)
    }

    /// Content address of the `HSEED4` payload (hex SHA-256), identical to
    /// the envelope checksum and invariant to transport framing.
    pub fn digest_hseed4(&self) -> Result<String, String> {
        self.validate()?;
        let payload = serde_json::to_vec(self).map_err(|error| error.to_string())?;
        Ok(format!("{:x}", Sha256::digest(&payload)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::complex::Complex;
    use crate::order::OrderHierarchy;
    use crate::prespace::{
        ContactMatrix, PSet, PreSpaceComplex, Provenance, RegionChart, RegionId,
    };

    fn mini_complex() -> PreSpaceComplex {
        let regions = vec![
            RegionChart {
                id: RegionId(0),
                scale: 0,
                rank: 2,
                measure: 1.0,
                boundary: vec![crate::prespace::BoundaryLink {
                    neighbor: RegionId(1),
                    orientation: 1,
                    measure: 1.0,
                }],
                provenance: Provenance::Observed,
                uncertainty: 0.0,
            },
            RegionChart {
                id: RegionId(1),
                scale: 0,
                rank: 2,
                measure: 1.0,
                boundary: vec![crate::prespace::BoundaryLink {
                    neighbor: RegionId(0),
                    orientation: 1,
                    measure: 1.0,
                }],
                provenance: Provenance::Inferred,
                uncertainty: 0.1,
            },
        ];
        let mut pset = PSet::new(2).unwrap();
        pset.set(RegionId(0), vec![Complex::new(1.0, 0.0), Complex::new(2.0, -1.0)])
            .unwrap();
        pset.set(RegionId(1), vec![Complex::new(0.5, 0.0), Complex::new(-1.0, 0.5)])
            .unwrap();
        let mut contact = ContactMatrix::new();
        contact.set(RegionId(0), RegionId(1), Complex::ONE).unwrap();
        contact.set(RegionId(1), RegionId(0), Complex::ONE).unwrap();
        let orders = vec![OrderHierarchy::from_samples(&[0.0, 1.0, 2.0], 2).unwrap()];
        PreSpaceComplex::new(regions, pset, contact, orders).unwrap()
    }

    #[test]
    fn observation_projects_dual_pairing_channel() {
        let complex = mini_complex();
        let observation = ObservationOperator::new(
            7,
            42,
            vec![
                (RegionId(0), Complex::new(0.5, 0.0)),
                (RegionId(1), Complex::new(0.25, 0.0)),
            ],
            0.8,
            Provenance::Observed,
        )
        .unwrap();
        let projected = observation.project_channel(&complex.p_sets, 0).unwrap();
        assert!((projected - Complex::new(0.625, 0.0)).norm() < 1.0e-12);
        let seed = HolomovementSeed::new(complex, vec![observation], None, None).unwrap();
        assert_eq!(seed.project_channel(7, 0).unwrap(), projected);
        let text = seed.encode_json().unwrap();
        let decoded = HolomovementSeed::decode_json(&text).unwrap();
        assert_eq!(seed.digest().unwrap(), decoded.digest().unwrap());
        let encoded = seed.encode_hseed4().unwrap();
        assert_eq!(&encoded[..8], HSEED4_MAGIC);
        let decoded_hseed = HolomovementSeed::decode_hseed4(&encoded).unwrap();
        assert_eq!(seed.encode_hseed4().unwrap(), decoded_hseed.encode_hseed4().unwrap());
        assert_eq!(seed.digest_hseed4().unwrap(), decoded_hseed.digest_hseed4().unwrap());
        let mut corrupt = encoded.clone();
        let last_payload = corrupt.len() - HSEED4_CHECKSUM_BYTES - 1;
        corrupt[last_payload] ^= 0x01;
        assert!(HolomovementSeed::decode_hseed4(&corrupt).is_err());
        let mut wrong_magic = encoded.clone();
        wrong_magic[0] = b'X';
        assert!(HolomovementSeed::decode_hseed4(&wrong_magic).is_err());
        assert!(HolomovementSeed::decode_hseed4(&encoded[..encoded.len() - 1]).is_err());
        assert!(seed.project_channel(99, 0).is_err());
    }

    #[test]
    fn unknown_region_or_duplicate_observation_is_rejected() {
        let complex = mini_complex();
        let bad = ObservationOperator::new(
            1,
            0,
            vec![(RegionId(9), Complex::ONE)],
            0.5,
            Provenance::Observed,
        )
        .unwrap();
        assert!(HolomovementSeed::new(complex.clone(), vec![bad], None, None).is_err());
        let obs = ObservationOperator::new(
            2,
            0,
            vec![(RegionId(0), Complex::ONE)],
            0.5,
            Provenance::Observed,
        )
        .unwrap();
        assert!(HolomovementSeed::new(complex, vec![obs.clone(), obs], None, None).is_err());
    }
    #[test]
    fn hseed4_codec_is_content_addressed_deterministic_and_rejects_corruption() {
        let complex = mini_complex();
        let observation = ObservationOperator::new(
            1,
            0,
            vec![(RegionId(0), Complex::ONE)],
            1.0,
            Provenance::Observed,
        )
        .unwrap();
        let seed = HolomovementSeed::new(complex, vec![observation], None, None).unwrap();
        let first = seed.encode_hseed4().unwrap();
        let second = seed.encode_hseed4().unwrap();
        assert_eq!(first, second);
        assert_eq!(&first[..8], HSEED4_MAGIC);
        let digest = seed.digest_hseed4().unwrap();
        assert_eq!(digest.len(), 64);
        let decoded = HolomovementSeed::decode_hseed4(&first).unwrap();
        assert_eq!(decoded.digest_hseed4().unwrap(), digest);
        let mut corrupted = first.clone();
        corrupted[first.len() - 40] ^= 0x80;
        assert!(HolomovementSeed::decode_hseed4(&corrupted).is_err());
        assert!(HolomovementSeed::decode_hseed4(&first[..first.len() - 1]).is_err());
        let mut wrong_version = first.clone();
        wrong_version[7] = 0x02;
        assert!(HolomovementSeed::decode_hseed4(&wrong_version).is_err());
    }

    #[test]
    fn seed_carries_fit_only_local_chart_and_rejects_tampering() {
        use crate::closure::{ChartRegionPosition, ClosureConfig, ObservedChartPatch};
        use crate::prespace::BoundaryLink;

        let mut regions = Vec::new();
        let mut positions = Vec::new();
        let mut p_sets = PSet::new(2).unwrap();
        let mut contact = ContactMatrix::new();
        for index in 0..4u64 {
            let id = RegionId(index);
            let mut boundary = Vec::new();
            if index > 0 {
                boundary.push(BoundaryLink {
                    neighbor: RegionId(index - 1),
                    orientation: -1,
                    measure: 1.0,
                });
            }
            if index < 3 {
                boundary.push(BoundaryLink {
                    neighbor: RegionId(index + 1),
                    orientation: 1,
                    measure: 1.0,
                });
            }
            regions.push(RegionChart {
                id,
                scale: 0,
                rank: 1,
                measure: 1.0 + index as f64,
                boundary,
                provenance: Provenance::Observed,
                uncertainty: 0.0,
            });
            positions.push(ChartRegionPosition {
                region: id,
                coordinate: [index as i32, 0, 0],
            });
            p_sets
                .set(
                    id,
                    vec![
                        Complex::new(1.0 + 2.0 * index as f64, 0.0),
                        Complex::new(0.5, index as f64),
                    ],
                )
                .unwrap();
            if index > 0 {
                let previous = RegionId(index - 1);
                contact.set(previous, id, Complex::ONE).unwrap();
                contact.set(id, previous, Complex::ONE).unwrap();
            }
        }
        let patch = ObservedChartPatch::new(
            1,
            PreSpaceComplex::new(regions, p_sets, contact, Vec::new()).unwrap(),
            positions,
        )
        .unwrap();
        let chart = ObservedSpanChart::fit(patch, 0, 2, &ClosureConfig::default()).unwrap();
        chart.validate().unwrap();
        assert_eq!(chart.extension.generated.len(), 2);
        assert!(chart
            .extension
            .generated
            .iter()
            .all(|generated| generated.provenance == Provenance::Inferred));

        let complex = mini_complex();
        let observation = ObservationOperator::new(
            1,
            0,
            vec![(RegionId(0), Complex::ONE)],
            1.0,
            Provenance::Observed,
        )
        .unwrap();
        let base = HolomovementSeed::new(complex, vec![observation], None, None).unwrap();
        assert!(base.local_chart.is_none());
        assert!(!base.encode_json().unwrap().contains("local_chart"));
        let with_chart = base.clone().with_local_chart(chart.clone()).unwrap();
        assert_eq!(with_chart.local_chart.as_ref(), Some(&chart));
        assert_ne!(
            base.digest_hseed4().unwrap(),
            with_chart.digest_hseed4().unwrap()
        );
        let bytes = with_chart.encode_hseed4().unwrap();
        let decoded = HolomovementSeed::decode_hseed4(&bytes).unwrap();
        assert_eq!(decoded.local_chart.as_ref(), Some(&chart));
        assert_eq!(
            decoded.digest_hseed4().unwrap(),
            with_chart.digest_hseed4().unwrap()
        );
        let mut tampered = with_chart.clone();
        tampered
            .local_chart
            .as_mut()
            .unwrap()
            .extension
            .generated[0]
            .provenance = Provenance::Observed;
        assert!(tampered.validate().is_err());
    }

    #[test]
    fn seed_carries_motif_charts_without_changing_legacy_bytes() {
        use crate::closure::ClosureConfig;
        use crate::motif::extract_motif_charts;

        let complex = mini_complex();
        let observation = ObservationOperator::new(
            1,
            0,
            vec![(RegionId(0), Complex::ONE)],
            1.0,
            Provenance::Observed,
        )
        .unwrap();
        let base = HolomovementSeed::new(complex, vec![observation], None, None).unwrap();
        assert!(base.motif_charts.is_empty());
        assert!(!base.encode_json().unwrap().contains("motif_charts"));
        let features = vec![
            vec![0.0, 0.0],
            vec![1.0, 0.0],
            vec![0.0, 0.0],
            vec![1.0, 0.0],
        ];
        let chart = extract_motif_charts(
            1,
            [4, 1, 1],
            &features,
            0,
            2,
            2,
            &ClosureConfig::default(),
        )
        .unwrap();
        chart.validate().unwrap();
        assert_eq!(chart.closed_lines, 1);
        assert_eq!(chart.bands.len(), 1);
        let with_chart = base.clone().with_motif_charts(vec![chart.clone()]).unwrap();
        assert_ne!(
            base.digest_hseed4().unwrap(),
            with_chart.digest_hseed4().unwrap()
        );
        let encoded = with_chart.encode_hseed4().unwrap();
        let decoded = HolomovementSeed::decode_hseed4(&encoded).unwrap();
        assert_eq!(decoded.motif_charts, vec![chart]);
        let mut tampered = with_chart.clone();
        tampered.motif_charts[0].cell_modes[0] = 99;
        assert!(tampered.validate().is_err());
    }

    #[test]
    fn seed_carries_support_plane_charts_without_changing_legacy_bytes() {
        use crate::tangent::{SupportPlane, SupportPlaneChart};

        let complex = mini_complex();
        let observation = ObservationOperator::new(
            1,
            0,
            vec![(RegionId(0), Complex::ONE)],
            1.0,
            Provenance::Observed,
        )
        .unwrap();
        let base = HolomovementSeed::new(complex, vec![observation], None, None).unwrap();
        assert!(base.support_plane_charts.is_empty());
        assert!(!base.encode_json().unwrap().contains("support_plane_charts"));
        let chart = SupportPlaneChart {
            rank: 3,
            fit_views: 4,
            tolerance: 0.01,
            assigned_fit_fraction: 0.75,
            planes: vec![SupportPlane {
                origin: [0.0, 0.0, 0.0],
                normal: [0.0, 0.0, 1.0],
                offset: 0.0,
                inliers: 12,
                support_radius: 2.0,
            }],
        };
        let with_chart = base
            .clone()
            .with_support_plane_charts(vec![chart.clone()])
            .unwrap();
        assert_ne!(
            base.digest_hseed4().unwrap(),
            with_chart.digest_hseed4().unwrap()
        );
        let encoded = with_chart.encode_hseed4().unwrap();
        let decoded = HolomovementSeed::decode_hseed4(&encoded).unwrap();
        assert_eq!(decoded.support_plane_charts, vec![chart]);
        let mut tampered = with_chart.clone();
        tampered.support_plane_charts[0].planes[0].normal[0] = f64::NAN;
        assert!(tampered.validate().is_err());
    }

    #[test]
    fn observation_covariance_validates_and_projects_variance() {
        let complex = mini_complex();
        let operator = ObservationOperator::new(
            9,
            0,
            vec![
                (RegionId(0), Complex::new(3.0, 0.0)),
                (RegionId(1), Complex::new(1.0, 0.0)),
            ],
            1.0,
            Provenance::Observed,
        )
        .unwrap();
        assert_eq!(operator.projected_variance(0).unwrap(), None);
        let covariance = ObservationCovariance {
            pose: [0.01, 0.02, 0.03, 0.001, 0.001, 0.001],
            mask_variance: 0.02,
            depth_variance: 0.04,
            appearance_variance: [0.01, 0.02, 0.03],
            channel_variance: vec![4.0, 9.0],
        };
        let operator = operator.with_covariance(covariance).unwrap();
        let variance = operator.projected_variance(0).unwrap().unwrap();
        let expected = 4.0 * ((3.0f64 / 4.0).powi(2) + (1.0f64 / 4.0).powi(2));
        assert!((variance - expected).abs() < 1.0e-12);
        assert!(operator.projected_variance(2).is_err());
        let bad = ObservationCovariance {
            pose: [-0.01, 0.0, 0.0, 0.0, 0.0, 0.0],
            ..operator.covariance.clone().unwrap()
        };
        assert!(operator.clone().with_covariance(bad).is_err());
        let seed = HolomovementSeed::new(complex, vec![operator], None, None).unwrap();
        let text = seed.encode_json().unwrap();
        let decoded = HolomovementSeed::decode_json(&text).unwrap();
        assert_eq!(seed.digest().unwrap(), decoded.digest().unwrap());
    }

}
