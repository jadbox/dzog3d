//! Structured world/seed diagnostics (`dzog-gen world report`).
//!
//! One serializable report for the observed-room section, the enfolded seed
//! biome, material/form distribution and feature supports. Gates and scripts
//! read this report instead of parsing stderr log lines; the warning list is
//! the first regression detector for single-theme/single-screenshot seeds.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::implicate::{ImplicateSeed, SeedBiome};
use crate::observed_level::ObservedRoomSet;

pub const WORLD_REPORT_SCHEMA: &str = "rheo-world-report/1";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SeedSummary {
    pub rooms: usize,
    pub materials: usize,
    pub features: usize,
    pub atoms: usize,
    pub motors: usize,
    pub levels: u8,
    pub support_cell: f32,
    pub bounds_min: [f32; 3],
    pub bounds_max: [f32; 3],
    pub source_digest: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RegionReport {
    pub id: u16,
    pub weight: f32,
    pub normalized_weight: f32,
    pub materials: [u16; 4],
    pub form: u32,
    pub form_label: String,
    pub extent: [f32; 3],
    pub aperture: f32,
    pub light: [f32; 2],
    pub contacts: Vec<u16>,
    pub feature_count: usize,
    pub features_by_support: [usize; 3],
    pub max_feature_emission: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BiomeReport {
    pub region_count: usize,
    pub contact_count: usize,
    pub motor_count: usize,
    pub source_digest: String,
    pub observer_digest: String,
    pub theme_entropy_bits: f32,
    pub effective_themes: f32,
    pub dominant_theme_weight: f32,
    pub form_weights: BTreeMap<String, f32>,
    pub contacts_symmetric: bool,
    pub regions: Vec<RegionReport>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ObservedRoomsReport {
    pub rooms: usize,
    pub materials: usize,
    pub features: usize,
    pub wall_form_weights: BTreeMap<String, f32>,
    pub dominant_room_weight: f32,
    pub room_entropy_bits: f32,
    pub features_by_support: [usize; 3],
    pub max_feature_emission: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WorldReport {
    pub schema: String,
    pub source: Option<String>,
    pub seed: Option<SeedSummary>,
    pub biome: Option<BiomeReport>,
    pub observed_rooms: Option<ObservedRoomsReport>,
    pub warnings: Vec<String>,
}

pub fn form_label(form: u32) -> String {
    match form {
        0 => "default".to_string(),
        1 => "wood".to_string(),
        9 => "panel".to_string(),
        other => format!("form-{other}"),
    }
}

pub fn digest_hex(bytes: &[u8; 32]) -> String {
    let mut out = String::with_capacity(64);
    for byte in bytes {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

fn entropy_bits(weights: &[f32]) -> (f32, f32, f32) {
    let total: f32 = weights.iter().map(|w| w.max(0.0)).sum();
    if total <= 1.0e-12 {
        return (0.0, 0.0, 0.0);
    }
    let mut entropy = 0.0f32;
    let mut dominant = 0.0f32;
    for w in weights {
        let p = w.max(0.0) / total;
        if p > 0.0 {
            entropy -= p * p.log2();
        }
        dominant = dominant.max(p);
    }
    (entropy, entropy.exp2(), dominant)
}

fn feature_stats(seed: &ImplicateSeed, room: Option<u16>) -> (usize, [usize; 3], f32) {
    let mut count = 0usize;
    let mut by_support = [0usize; 3];
    let mut max_emission = 0.0f32;
    for feature in &seed.features {
        if room.is_some_and(|r| feature.room != r) {
            continue;
        }
        count += 1;
        let slot = (feature.support as usize).min(2);
        by_support[slot] += 1;
        max_emission = max_emission.max(feature.emission.max(0.0));
    }
    (count, by_support, max_emission)
}

fn biome_report(seed: &ImplicateSeed, biome: &SeedBiome) -> BiomeReport {
    let weights: Vec<f32> = biome.regions.iter().map(|r| r.weight.max(0.0)).collect();
    let total: f32 = weights.iter().sum();
    let (theme_entropy_bits, effective_themes, dominant_theme_weight) = entropy_bits(&weights);
    let mut form_weights: BTreeMap<String, f32> = BTreeMap::new();
    let mut regions = Vec::with_capacity(biome.regions.len());
    for region in &biome.regions {
        *form_weights
            .entry(form_label(region.form))
            .or_insert(0.0) += region.weight.max(0.0);
        let (feature_count, features_by_support, max_feature_emission) =
            feature_stats(seed, Some(region.id));
        regions.push(RegionReport {
            id: region.id,
            weight: region.weight,
            normalized_weight: if total > 1.0e-12 {
                region.weight.max(0.0) / total
            } else {
                0.0
            },
            materials: region.materials,
            form: region.form,
            form_label: form_label(region.form),
            extent: region.extent,
            aperture: region.aperture,
            light: region.light,
            contacts: region
                .contact
                .into_iter()
                .filter(|c| *c != u16::MAX)
                .collect(),
            feature_count,
            features_by_support,
            max_feature_emission,
        });
    }
    if total > 1.0e-12 {
        for weight in form_weights.values_mut() {
            *weight /= total;
        }
    }
    // `biome.contacts` stores undirected transition edges once; the region
    // adjacency lists must be reciprocal on both sides.
    let mut contacts_symmetric = true;
    for contact in &biome.contacts {
        let covered = biome.regions.iter().any(|region| {
            region.id == contact.a && region.contact.contains(&contact.b)
                || region.id == contact.b && region.contact.contains(&contact.a)
        });
        if !covered {
            contacts_symmetric = false;
        }
    }
    for region in &biome.regions {
        for neighbor in region.contact {
            if neighbor == u16::MAX {
                continue;
            }
            if !biome.regions.iter().any(|other| {
                other.id == neighbor && other.contact.contains(&region.id)
            }) {
                contacts_symmetric = false;
            }
        }
    }
    BiomeReport {
        region_count: biome.regions.len(),
        contact_count: biome.contacts.len(),
        motor_count: biome.motors.len(),
        source_digest: digest_hex(&biome.source_digest),
        observer_digest: digest_hex(&biome.observer_digest),
        theme_entropy_bits,
        effective_themes,
        dominant_theme_weight,
        form_weights,
        contacts_symmetric,
        regions,
    }
}

fn observed_rooms_report(rooms: &ObservedRoomSet) -> ObservedRoomsReport {
    let weights: Vec<f32> = rooms.rooms.iter().map(|r| r.weight.max(0.0)).collect();
    let (room_entropy_bits, _, dominant_room_weight) = entropy_bits(&weights);
    let total: f32 = weights.iter().sum();
    let mut wall_form_weights: BTreeMap<String, f32> = BTreeMap::new();
    for room in &rooms.rooms {
        let form = rooms
            .materials
            .get(room.wall as usize)
            .map(|m| m.form)
            .unwrap_or(0);
        *wall_form_weights.entry(form_label(form)).or_insert(0.0) += room.weight.max(0.0);
    }
    if total > 1.0e-12 {
        for weight in wall_form_weights.values_mut() {
            *weight /= total;
        }
    }
    let mut features_by_support = [0usize; 3];
    let mut max_feature_emission = 0.0f32;
    for feature in &rooms.features {
        let slot = (feature.support as usize).min(2);
        features_by_support[slot] += 1;
        max_feature_emission = max_feature_emission.max(feature.emission.max(0.0));
    }
    ObservedRoomsReport {
        rooms: rooms.rooms.len(),
        materials: rooms.materials.len(),
        features: rooms.features.len(),
        wall_form_weights,
        dominant_room_weight,
        room_entropy_bits,
        features_by_support,
        max_feature_emission,
    }
}

pub fn build_world_report(
    seed: Option<&ImplicateSeed>,
    rooms: Option<&ObservedRoomSet>,
    source: Option<String>,
) -> WorldReport {
    let mut warnings = Vec::new();
    let seed_summary = seed.map(|seed| SeedSummary {
        rooms: seed.rooms.len(),
        materials: seed.materials.len(),
        features: seed.features.len(),
        atoms: seed.atoms.len(),
        motors: seed.motors.len(),
        levels: seed.levels,
        support_cell: seed.support_cell,
        bounds_min: seed.bounds.min,
        bounds_max: seed.bounds.max,
        source_digest: digest_hex(&seed.source_digest),
    });
    let biome = seed.and_then(|seed| seed.biome.as_ref().map(|biome| biome_report(seed, biome)));
    let observed = rooms.map(observed_rooms_report);
    if seed.is_none() && rooms.is_none() {
        warnings.push("no seed or observed-rooms record found".to_string());
    }
    if let Some(report) = &biome {
        if report.region_count <= 1 {
            warnings.push(format!(
                "single observed biome theme (regions={})",
                report.region_count
            ));
        }
        if report.dominant_theme_weight > 0.50 {
            warnings.push(format!(
                "dominant observed theme weight {:.2} exceeds 0.50",
                report.dominant_theme_weight
            ));
        }
        if report.effective_themes < 2.5 && report.region_count > 1 {
            warnings.push(format!(
                "effective theme diversity {:.2} is low for {} regions",
                report.effective_themes, report.region_count
            ));
        }
        if !report.contacts_symmetric {
            warnings.push("biome contact adjacency is not reciprocal".to_string());
        }
        if let Some((label, weight)) = report.form_weights.iter().max_by(|a, b| a.1.total_cmp(b.1))
            && *weight > 0.95
            && report.region_count > 1
        {
            warnings.push(format!(
                "single material-form family '{label}' covers {:.0}% of theme weight",
                weight * 100.0
            ));
        }
        let features_per_region = if report.region_count > 0 {
            report.regions.iter().map(|r| r.feature_count).sum::<usize>() as f32
                / report.region_count as f32
        } else {
            0.0
        };
        if report.region_count > 0 && features_per_region < 1.5 {
            warnings.push(format!(
                "low observed feature support ({features_per_region:.2} features/region)"
            ));
        }
        if report.region_count > 1 {
            let (lo, hi) = report
                .regions
                .iter()
                .flat_map(|r| r.extent)
                .fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), v| {
                    (lo.min(v), hi.max(v))
                });
            if lo.is_finite() && hi > 0.0 && (hi - lo) / hi < 0.12 {
                warnings.push(format!(
                    "observed room extents are nearly uniform ({lo:.2}..{hi:.2})"
                ));
            }
        }
    }
    if let Some(report) = &observed {
        if report.rooms > 1 && report.dominant_room_weight > 0.50 {
            warnings.push(format!(
                "observed-room scan dominant cluster weight {:.2} exceeds 0.50",
                report.dominant_room_weight
            ));
        }
    }
    WorldReport {
        schema: WORLD_REPORT_SCHEMA.to_string(),
        source,
        seed: seed_summary,
        biome,
        observed_rooms: observed,
        warnings,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::implicate::{
        BiomeContact, BiomeMotor, BiomeRegion, SeedBounds, SeedMaterial, SeedRoom,
    };
    use crate::implicate::SeedFeature;
    use crate::observed_level::ObservedRoomSet;
    use crate::provenance::{Origin, ProvenanceRecord};

    fn test_seed() -> ImplicateSeed {
        let mut seed = ImplicateSeed::new(
            0.25,
            SeedBounds::new([-2.0; 3], [4.0; 3]).unwrap(),
            3,
            [7u8; 32],
        )
        .unwrap();
        seed.materials.push(SeedMaterial {
            albedo: [0.2, 0.2, 0.25],
            roughness: 0.7,
            form: 9,
            weight: 0.6,
        });
        seed.materials.push(SeedMaterial {
            albedo: [0.4, 0.35, 0.3],
            roughness: 0.8,
            form: 0,
            weight: 0.4,
        });
        seed.rooms.push(SeedRoom {
            wall: 0,
            accent: 1,
            floor: 0,
            ceiling: 1,
            weight: 0.6,
            width_scale: 1.1,
            depth_scale: 0.9,
            height_scale: 1.0,
            opening_share: 0.15,
            neighbors: [1, u16::MAX, u16::MAX, u16::MAX],
        });
        seed.rooms.push(SeedRoom {
            wall: 1,
            accent: 0,
            floor: 1,
            ceiling: 0,
            weight: 0.4,
            width_scale: 0.9,
            depth_scale: 1.1,
            height_scale: 1.0,
            opening_share: 0.12,
            neighbors: [0, u16::MAX, u16::MAX, u16::MAX],
        });
        seed.features.push(SeedFeature {
            room: 0,
            support: 1,
            material: 1,
            anchor: [0.1, 0.5],
            half_extent: [0.05, 0.05],
            emission: 0.0,
            weight: 0.1,
            provenance: ProvenanceRecord::inferred_closure(0),
        });
        seed.biome = Some(SeedBiome {
            source_digest: [1u8; 32],
            observer_digest: [2u8; 32],
            regions: vec![
                BiomeRegion {
                    id: 0,
                    materials: [0, 1, 0, 1],
                    plane_family: [0.0, 1.0, 0.0],
                    extent: [1.0, 0.9, 1.0],
                    contact: [1, u16::MAX, u16::MAX, u16::MAX],
                    form: 9,
                    aperture: 0.15,
                    light: [0.1, 0.2],
                    weight: 0.65,
                    provenance: Origin::Inferred,
                },
                BiomeRegion {
                    id: 1,
                    materials: [1, 0, 1, 0],
                    plane_family: [0.0, 1.0, 0.0],
                    extent: [1.3, 1.1, 1.0],
                    contact: [0, u16::MAX, u16::MAX, u16::MAX],
                    form: 0,
                    aperture: 0.12,
                    light: [0.05, 0.1],
                    weight: 0.35,
                    provenance: Origin::Inferred,
                },
            ],
            contacts: vec![
                BiomeContact {
                    a: 0,
                    b: 1,
                    aperture: 0.12,
                    transmission: 1.0,
                    weight: 0.5,
                    provenance: Origin::Inferred,
                },
                BiomeContact {
                    a: 1,
                    b: 0,
                    aperture: 0.12,
                    transmission: 1.0,
                    weight: 0.5,
                    provenance: Origin::Inferred,
                },
            ],
            motors: vec![BiomeMotor {
                region: 0,
                rotor: [1.0, 0.0, 0.0, 0.0],
                translation: [1.0, 0.0, 0.0],
                weight: 1.0,
                scale: 0,
                provenance: Origin::Inferred,
            }],
        });
        seed
    }

    #[test]
    fn world_report_measures_theme_diversity_and_warns_on_dominance() {
        let seed = test_seed();
        let report = build_world_report(Some(&seed), None, Some("fixture".into()));
        assert_eq!(report.schema, WORLD_REPORT_SCHEMA);
        let biome = report.biome.as_ref().expect("biome");
        assert_eq!(biome.region_count, 2);
        assert_eq!(biome.contact_count, 2);
        assert!(biome.contacts_symmetric);
        assert!((biome.dominant_theme_weight - 0.65).abs() < 1.0e-4);
        assert!(biome.theme_entropy_bits > 0.9 && biome.theme_entropy_bits < 1.0);
        assert!((biome.form_weights["panel"] - 0.65).abs() < 1.0e-4);
        assert_eq!(biome.regions[0].feature_count, 1);
        assert!(report
            .warnings
            .iter()
            .any(|w| w.contains("dominant observed theme weight")));
        assert!(!report.warnings.iter().any(|w| w.contains("single observed")));
    }

    #[test]
    fn world_report_accepts_observed_room_section() {
        let rooms = ObservedRoomSet {
            materials: vec![SeedMaterial {
                albedo: [0.4, 0.4, 0.4],
                roughness: 0.7,
                form: 9,
                weight: 1.0,
            }],
            rooms: vec![SeedRoom {
                wall: 0,
                accent: 0,
                floor: 0,
                ceiling: 0,
                weight: 1.0,
                width_scale: 1.0,
                depth_scale: 1.0,
                height_scale: 1.0,
                opening_share: 0.1,
                neighbors: [u16::MAX; 4],
            }],
            features: Vec::new(),
        };
        let report = build_world_report(None, Some(&rooms), Some("rooms.bin".into()));
        let observed = report.observed_rooms.as_ref().expect("observed rooms");
        assert_eq!(observed.rooms, 1);
        assert_eq!(observed.materials, 1);
        assert!((observed.wall_form_weights["panel"] - 1.0).abs() < 1.0e-6);
        assert!(report.warnings.is_empty());
    }
}
