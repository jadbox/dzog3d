//! One contact/order field compiled from the measured seed biome (§15.10).
//!
//! Regions are extended p-set carriers of measured invariants (extents,
//! aperture, plane family, materials, light, features); contacts carry the
//! measured adjacency/portal weights. This is the shared pre-space record for
//! observed and inferred projections, not two separate world descriptions.

use rheo_holomovement::{
    BoundaryLink, Complex, ContactMatrix, OrderHierarchy, PSet, PreSpaceComplex, Provenance,
    RegionChart, RegionId,
};

use crate::implicate::{BiomeContact, BiomeRegion, ImplicateSeed};
use crate::provenance::Origin;

pub const CONTACT_FIELD_CHANNELS: usize = 16;
pub const CONTACT_FIELD_MAX_NEIGHBORS: usize = 8;

#[derive(Clone, Debug)]
pub struct ContactField {
    pub complex: PreSpaceComplex,
    pub regions: Vec<BiomeRegion>,
    pub contacts: Vec<BiomeContact>,
    /// Directed measured contact motors `(from, to, translation, yaw, scale)`.
    pub measured_motors: Vec<(u16, u16, [f32; 3], f32, f32)>,
    /// Measured region-level recurrent motors carried by the seed.
    pub seed_motors: usize,
    /// Contacts carrying a measured transition motor (if any).
    pub contact_motors: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MeasuredUnfold {
    pub poses: std::collections::BTreeMap<u16, ([f32; 3], f32)>,
    pub horizon_edges: usize,
    pub reached_regions: usize,
    pub total_regions: usize,
}

fn rotor_yaw(rotor: [f32; 4]) -> f32 {
    let (x, y, z, w) = (rotor[0], rotor[1], rotor[2], rotor[3]);
    (2.0 * (w * y + x * z)).atan2(1.0 - 2.0 * (y * y + z * z))
}

impl ContactField {
    /// Unfold only through measured contact motors; every unmeasured edge is a
    /// labelled implicate horizon, never an invented room transform.
    pub fn unfold_measured_geometry(&self, start: u16) -> MeasuredUnfold {
        let total_regions = self.regions.len();
        let mut poses = std::collections::BTreeMap::new();
        if start as usize >= total_regions {
            return MeasuredUnfold { poses, horizon_edges: 0, reached_regions: 0, total_regions };
        }
        let mut motors = std::collections::BTreeMap::new();
        for &(from, to, translation, yaw, scale) in &self.measured_motors {
            motors.insert((from, to), (translation, yaw, scale));
        }
        poses.insert(start, ([0.0; 3], 0.0));
        let mut queue = std::collections::VecDeque::from([start]);
        let mut horizon_edges = 0usize;
        let mut visited_edges = std::collections::BTreeSet::new();
        while let Some(region) = queue.pop_front() {
            let (center, yaw) = poses[&region];
            if let Some(entry) = self.regions.get(region as usize) {
                for &neighbor in &entry.contact {
                    if neighbor == u16::MAX || neighbor as usize >= total_regions || neighbor == region {
                        continue;
                    }
                    if !visited_edges.insert((region, neighbor)) {
                        continue;
                    }
                    let Some(&(translation, motor_yaw, scale)) = motors.get(&(region, neighbor)) else {
                        horizon_edges += 1;
                        continue;
                    };
                    let (s, c) = yaw.sin_cos();
                    let tx = translation[0] * scale;
                    let ty = translation[1] * scale;
                    let tz = translation[2] * scale;
                    let delta = [c * tx + s * tz, ty, -s * tx + c * tz];
                    let next_yaw = yaw + motor_yaw;
                    if !poses.contains_key(&neighbor) {
                        poses.insert(
                            neighbor,
                            ([center[0] + delta[0], center[1] + delta[1], center[2] + delta[2]], next_yaw),
                        );
                        queue.push_back(neighbor);
                    }
                }
            }
        }
        MeasuredUnfold {
            reached_regions: poses.len(),
            poses,
            horizon_edges,
            total_regions,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ContactFieldSummary {
    pub regions: usize,
    pub contacts: usize,
    pub max_degree: usize,
    pub locally_connected: bool,
    pub observed_regions: usize,
    pub inferred_regions: usize,
    pub contact_motors: usize,
    pub seed_motors: usize,
    pub channels: usize,
}

impl ContactField {
    pub fn summary(&self) -> ContactFieldSummary {
        let observed_regions = self
            .complex
            .regions
            .values()
            .filter(|region| region.provenance == Provenance::Observed)
            .count();
        ContactFieldSummary {
            regions: self.regions.len(),
            contacts: self.contacts.len(),
            max_degree: self.complex.contact.max_degree(),
            locally_connected: self
                .complex
                .contact
                .locally_connected(CONTACT_FIELD_MAX_NEIGHBORS),
            observed_regions,
            inferred_regions: self.regions.len().saturating_sub(observed_regions),
            contact_motors: self.contact_motors,
            seed_motors: self.seed_motors,
            channels: CONTACT_FIELD_CHANNELS,
        }
    }
}

fn region_channels(seed: &ImplicateSeed, region: &BiomeRegion) -> [f32; CONTACT_FIELD_CHANNELS] {
    let detail = region.detail.as_ref();
    let mat = |index: u16| {
        seed.materials
            .get(index as usize)
            .map(|material| material.albedo)
            .unwrap_or([0.0; 3])
    };
    let wall = mat(region.materials[0]);
    let floor = mat(region.materials[2]);
    let accent = mat(region.materials[1]);
    let luma = |rgb: [f32; 3]| 0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2];
    let chroma = |rgb: [f32; 3]| {
        let hi = rgb[0].max(rgb[1]).max(rgb[2]);
        let lo = rgb[0].min(rgb[1]).min(rgb[2]);
        if hi > 1.0e-6 { (hi - lo) / hi } else { 0.0 }
    };
    let openness = detail.map_or(region.aperture, |d| d.openness);
    let ceiling_openness = detail.map_or(0.0, |d| d.ceiling_openness);
    let sky_openness = detail.map_or(0.0, |d| d.sky_openness);
    let portal_width = detail.map_or(0.0, |d| d.portal_width);
    let portal_height = detail.map_or(0.0, |d| d.portal_height);
    let portal_offset = detail.map_or(0.0, |d| d.portal_offset);
    let light = detail.map_or(region.light, |d| d.measured_light);
    let feature_emission = detail.map_or(region.light[0], |d| d.max_feature_emission);
    [
        region.extent[0],
        region.extent[1],
        region.extent[2],
        region.aperture,
        openness,
        ceiling_openness,
        sky_openness,
        portal_width,
        portal_height,
        portal_offset,
        light[0],
        light[1],
        luma(wall),
        luma(floor),
        chroma(accent),
        feature_emission,
    ]
}

fn region_provenance(region: &BiomeRegion) -> Provenance {
    match region.provenance {
        Origin::Observed => Provenance::Observed,
        Origin::Unknown | Origin::Unsupported => Provenance::Unknown,
        _ => Provenance::Inferred,
    }
}

/// Compile the measured seed biome into one p-set/contact field.
pub fn compile_contact_field(seed: &ImplicateSeed) -> Result<ContactField, String> {
    let biome = seed
        .biome
        .as_ref()
        .filter(|biome| !biome.regions.is_empty())
        .ok_or("contact field requires a measured biome")?;
    let count = biome.regions.len();
    if count > 4096 {
        return Err("contact field region count exceeds bound".into());
    }
    let mut charts = Vec::with_capacity(count);
    let mut p_sets = PSet::new(CONTACT_FIELD_CHANNELS)?;
    let mut contacts = ContactMatrix::new();
    let mut measured_motors = Vec::new();
    let mut seen_measured = std::collections::BTreeSet::new();
    let mut seen_pairs = std::collections::BTreeSet::new();
    let measured_contact = |a: u16, b: u16| -> Option<BiomeContact> {
        biome
            .contacts
            .iter()
            .copied()
            .find(|c| (c.a == a && c.b == b) || (c.a == b && c.b == a))
    };
    let mut contact_motors = 0usize;
    for (index, region) in biome.regions.iter().enumerate() {
        let id = RegionId(index as u64);
        let channels = region_channels(seed, region);
        if channels.iter().any(|value| !value.is_finite()) {
            return Err(format!("contact field region {index} channel is not finite"));
        }
        p_sets.set(
            id,
            channels
                .iter()
                .map(|value| Complex::new(*value as f64, 0.0))
                .collect(),
        )?;
        let measure = (region.extent[0] * region.extent[1] * region.extent[2]).max(1.0e-6) as f64;
        let mut boundary = Vec::new();
        let detail = region.detail.as_ref();
        for (slot, neighbor) in region.contact.iter().enumerate() {
            if *neighbor == u16::MAX || *neighbor as usize >= count || *neighbor as usize == index {
                continue;
            }
            let pair = (index as u16, *neighbor);
            if !seen_pairs.insert((index, *neighbor as usize)) {
                continue;
            }
            let measured = measured_contact(pair.0, pair.1);
            if let Some(detail) = measured.and_then(|contact| contact.detail) {
                if let Some(motor) = detail.motor {
                    let key = if pair.0 < pair.1 { (pair.0, pair.1) } else { (pair.1, pair.0) };
                    if seen_measured.insert(key) {
                        contact_motors += 1;
                        let yaw = rotor_yaw(motor.rotor);
                        let (s, c) = yaw.sin_cos();
                        let t = motor.translation;
                        let inverse = [-c * t[0] - s * t[2], -t[1], s * t[0] - c * t[2]];
                        measured_motors.push((pair.0, pair.1, t, yaw, motor.scale));
                        measured_motors.push((pair.1, pair.0, inverse, -yaw, motor.scale));
                    }
                }
            }
            let measured = measured_contact(pair.0, pair.1);
            let transmission = measured
                .map(|c| c.transmission.clamp(0.0, 1.0))
                .or_else(|| {
                    detail
                        .and_then(|d| d.contact_weights.get(slot).copied())
                        .filter(|w| w.is_finite() && *w > 0.0)
                        .map(|w| w.clamp(0.0, 1.0))
                })
                .unwrap_or(0.25);
            let aperture = measured
                .map(|c| c.aperture.clamp(0.0, 1.0) as f64)
                .unwrap_or_else(|| region.aperture.clamp(0.0, 1.0) as f64);
            let weight = Complex::new(transmission as f64, aperture);
            contacts.set(id, RegionId(*neighbor as u64), weight)?;
            boundary.push(BoundaryLink {
                neighbor: RegionId(*neighbor as u64),
                orientation: 1,
                measure: f64::from(transmission.max(1.0e-4)),
            });
        }
        charts.push(RegionChart {
            id,
            scale: 0,
            rank: 3,
            measure,
            boundary,
            provenance: region_provenance(region),
            uncertainty: detail.map_or(1.0, |d| (1.0 - d.confidence.clamp(0.0, 1.0)) as f64),
        });
    }
    let orders = vec![OrderHierarchy::from_samples(&[0.0, 1.0, 2.0, 3.0], 2)?];
    let complex = PreSpaceComplex::new(charts, p_sets, contacts, orders)?;
    complex.validate()?;
    Ok(ContactField {
        complex,
        regions: biome.regions.clone(),
        contacts: biome.contacts.clone(),
        measured_motors,
        seed_motors: seed.motors.len(),
        contact_motors,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::implicate::{
        BiomeContact, BiomeContactDetail, BiomeTransitionMotor, SeedBiome, SeedBiomeMethods,
        SeedBounds, SeedMaterial, SeedMotor, SeedRoom,
    };

    fn synthetic_seed() -> ImplicateSeed {
        let bounds = SeedBounds::new([-2.0; 3], [2.0; 3]).unwrap();
        let mut seed = ImplicateSeed::new(0.25, bounds, 2, [7u8; 32]).unwrap();
        let material = seed
            .push_material(SeedMaterial {
                albedo: [0.4, 0.35, 0.3],
                roughness: 0.6,
                form: 0,
                weight: 1.0,
            })
            .unwrap();
        for _ in 0..2 {
            seed.rooms.push(SeedRoom {
                wall: material,
                accent: material,
                floor: material,
                ceiling: material,
                weight: 1.0,
                width_scale: 1.0,
                depth_scale: 1.0,
                height_scale: 1.0,
                opening_share: 0.2,
                neighbors: [u16::MAX; 4],
            });
        }
        let mut biome = SeedBiome::from_implicate(&seed, [3u8; 32]).unwrap();
        biome.regions[0].extent = [1.5, 1.25, 2.0];
        biome.regions[1].extent = [2.0, 1.5, 2.5];
        biome.regions[0].contact = [1, u16::MAX, u16::MAX, u16::MAX];
        biome.regions[1].contact = [0, u16::MAX, u16::MAX, u16::MAX];
        biome.contacts = vec![BiomeContact {
            a: 0,
            b: 1,
            aperture: 0.25,
            transmission: 0.8,
            weight: 1.0,
            provenance: Origin::Observed,
            detail: Some(BiomeContactDetail {
                transitions: 1,
                measured_weight: 1.0,
                confidence: 1.0,
                portal_width: 0.3,
                portal_height: 0.4,
                portal_offset: 0.0,
                open_sky_share: 0.0,
                dihedral: Some(0.0),
                level_delta: Some(0.0),
                motor: Some(BiomeTransitionMotor {
                    rotor: [0.0, 0.0, 0.0, 1.0],
                    translation: [2.0, 0.0, 0.0],
                    scale: 1.0,
                }),
                provenance: crate::provenance::ProvenanceRecord::new(
                    Origin::Observed,
                    crate::provenance::ProducerRelation::ObservedEvidence,
                    0,
                ),
            }),
        }];
        seed.biome = Some(biome);
        seed.push_motor(SeedMotor::new([1.0, 0.0, 0.0], [0.0, 0.0, 0.0, 1.0], 1.0, 1).unwrap())
            .unwrap();
        seed
    }

    #[test]
    fn synthetic_contact_field_preserves_region_psets_and_contacts() {
        let seed = synthetic_seed();
        let field = compile_contact_field(&seed).expect("contact field");
        let summary = field.summary();
        assert_eq!(summary.regions, 2);
        assert_eq!(summary.channels, CONTACT_FIELD_CHANNELS);
        assert!(summary.locally_connected);
        assert_eq!(summary.seed_motors, 1);
        let region0 = field
            .complex
            .p_sets
            .values(RegionId(0))
            .expect("region 0 p-set");
        assert_eq!(region0[0], Complex::new(1.5, 0.0));
        assert_eq!(region0[1], Complex::new(1.25, 0.0));
        assert_eq!(region0[2], Complex::new(2.0, 0.0));
        assert!(field.complex.contact.get(RegionId(0), RegionId(1)).norm() > 0.0);
        assert_eq!(summary.contact_motors, 1);
        let unfolded = field.unfold_measured_geometry(0);
        assert_eq!(unfolded.reached_regions, 2);
        assert_eq!(unfolded.horizon_edges, 0);
        assert_eq!(unfolded.poses[&1].0, [2.0, 0.0, 0.0]);
        let mut missing = field.clone();
        missing.measured_motors.clear();
        let horizon = missing.unfold_measured_geometry(0);
        assert_eq!(horizon.reached_regions, 1);
        assert!(horizon.horizon_edges > 0);
        assert!(compile_contact_field(&ImplicateSeed::new(
            0.25,
            SeedBounds::new([-1.0; 3], [1.0; 3]).unwrap(),
            1,
            [0u8; 32],
        )
        .unwrap())
        .is_err());
    }

    #[test]
    fn canonical_seed_contact_fields_compile_with_aperture_contacts() {
        for (name, path) in [
            ("q2", "/mnt/storage/opencode/e3t_rebuild/q2_clean3/seed.seed"),
            ("pac", "/mnt/storage/opencode/e3t_rebuild/pacman_30/seed.seed"),
        ] {
            let Ok(bytes) = std::fs::read(path) else {
                continue;
            };
            let seed = ImplicateSeed::decode(&bytes).expect("seed decode");
            let field = compile_contact_field(&seed).expect("contact field");
            let summary = field.summary();
            assert!(summary.regions >= 3, "{name}: regions {}", summary.regions);
            assert!(summary.contacts > 0, "{name}: contacts {}", summary.contacts);
            assert!(summary.locally_connected, "{name}: degree {}", summary.max_degree);
            assert!(
                field.complex.contact.entries().len() >= 2,
                "{name}: contact matrix empty"
            );
            assert_eq!(summary.channels, CONTACT_FIELD_CHANNELS);
            assert!(field.complex.validate().is_ok());
            for region in field.complex.regions.values() {
                let values = field.complex.p_sets.values(region.id).expect("region p-set");
                assert_eq!(values.len(), CONTACT_FIELD_CHANNELS);
                assert!(values.iter().all(|value| value.is_finite()));
            }
            assert_eq!(
                field.complex.regions.len(),
                summary.observed_regions + summary.inferred_regions
            );
        }
    }
}
