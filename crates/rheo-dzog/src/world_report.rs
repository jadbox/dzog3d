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
use crate::observed_world::{
    ContactGraphMetrics, MaterialMergePolicy, ObservedWorld, RegionSupport,
};
use crate::residual_refine::ResidualReport;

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
    /// Additive count of tracked actor/process records carried by the biome.
    #[serde(default)]
    pub process_track_count: usize,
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
pub struct ObservedWorldRegionReport {
    pub id: u16,
    pub weight: f32,
    pub support_count: u32,
    pub confidence: f32,
    pub materials: [u16; 4],
    pub forms: [u32; 4],
    pub form: u32,
    pub form_label: String,
    pub extent: [f32; 3],
    pub aspect: f32,
    pub openness: f32,
    pub ceiling_openness: f32,
    pub aperture: f32,
    pub portal_width: f32,
    pub light: [f32; 2],
    pub contacts: Vec<u16>,
    pub contact_weights: Vec<f32>,
    pub feature_count: usize,
    pub features_by_support: [usize; 3],
    pub max_feature_emission: f32,
    /// v2 world-support/portal/level detail (absent for legacy v1 records).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub support: Option<RegionSupport>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ObservedWorldReport {
    pub schema: String,
    pub world_digest: String,
    pub frame_count: usize,
    pub valid_frames: usize,
    pub unknown_frames: usize,
    pub unknown_fraction: f32,
    pub dropped_frames: [usize; 4],
    pub region_count: usize,
    pub material_count: usize,
    pub features: usize,
    /// World-surface features projected into rooms/closure (observer/free
    /// processes are counted in `features` but excluded here).
    #[serde(default)]
    pub surface_feature_count: usize,
    pub contacts: usize,
    pub merge: MaterialMergePolicy,
    pub region_entropy_bits: f32,
    pub dominant_region_weight: f32,
    /// v2 detail coverage counts (0 for legacy v1 records).
    pub region_support_count: usize,
    pub material_appearance_count: usize,
    pub object_detail_count: usize,
    pub contact_relation_count: usize,
    pub graph: ContactGraphMetrics,
    pub regions: Vec<ObservedWorldRegionReport>,
    pub chronology: Vec<u16>,
    /// Additive observed-support residual summary (absent for legacy/older
    /// observed worlds that carry no residual pass).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub residual: Option<ResidualReport>,
    /// Additive process track evidence counts (0 for legacy/untracked worlds).
    #[serde(default)]
    pub process_track_count: usize,
    #[serde(default)]
    pub process_track_sample_count: usize,
    #[serde(default)]
    pub process_event_count: usize,
    #[serde(default)]
    pub process_appearance_count: usize,
    #[serde(default)]
    pub process_disappearance_count: usize,
    #[serde(default)]
    pub process_fission_count: usize,
    #[serde(default)]
    pub process_fusion_count: usize,
    #[serde(default)]
    pub process_track_confidence_mean: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WorldReport {
    pub schema: String,
    pub source: Option<String>,
    pub seed: Option<SeedSummary>,
    pub biome: Option<BiomeReport>,
    pub observed_rooms: Option<ObservedRoomsReport>,
    pub observed_world: Option<ObservedWorldReport>,
    pub warnings: Vec<String>,
}

pub fn form_label(form: u32) -> String {
    use crate::surface_form::{
        SURFACE_FORM_DESCRIPTOR_ACCENT, SURFACE_FORM_DESCRIPTOR_CROWN_TRIM,
        SURFACE_FORM_DESCRIPTOR_DARK_REVEAL, SURFACE_FORM_DESCRIPTOR_DECAL,
        SURFACE_FORM_DESCRIPTOR_DOOR, SURFACE_FORM_DESCRIPTOR_MACHINE, SURFACE_FORM_DESCRIPTOR_RIB,
        SURFACE_FORM_DESCRIPTOR_SCREEN, SURFACE_FORM_DESCRIPTOR_VENT,
        SURFACE_FORM_DESCRIPTOR_WALL_MASONRY, SURFACE_FORM_DESCRIPTOR_WALL_PANEL,
        SURFACE_FORM_DESCRIPTOR_WALL_TIMBER,
    };
    match form {
        0 => "default".to_string(),
        1 => "wood".to_string(),
        9 => "panel".to_string(),
        10 => "door".to_string(),
        SURFACE_FORM_DESCRIPTOR_WALL_MASONRY => "masonry".to_string(),
        SURFACE_FORM_DESCRIPTOR_WALL_TIMBER => "timber".to_string(),
        SURFACE_FORM_DESCRIPTOR_CROWN_TRIM => "crown-trim".to_string(),
        SURFACE_FORM_DESCRIPTOR_DARK_REVEAL => "dark-reveal".to_string(),
        SURFACE_FORM_DESCRIPTOR_DECAL => "decal".to_string(),
        SURFACE_FORM_DESCRIPTOR_WALL_PANEL => "wall-panel".to_string(),
        SURFACE_FORM_DESCRIPTOR_SCREEN => "screen".to_string(),
        SURFACE_FORM_DESCRIPTOR_RIB => "rib".to_string(),
        SURFACE_FORM_DESCRIPTOR_ACCENT => "accent".to_string(),
        SURFACE_FORM_DESCRIPTOR_VENT => "vent".to_string(),
        SURFACE_FORM_DESCRIPTOR_MACHINE => "machine".to_string(),
        SURFACE_FORM_DESCRIPTOR_DOOR => "door".to_string(),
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
        process_track_count: biome
            .world_merge
            .as_ref()
            .map_or(0, |meta| meta.process_tracks.len()),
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

fn observed_world_report(world: &ObservedWorld) -> ObservedWorldReport {
    let weights: Vec<f32> = world.regions.iter().map(|r| r.weight.max(0.0)).collect();
    let (region_entropy_bits, _, dominant_region_weight) = entropy_bits(&weights);
    let regions = world
        .regions
        .iter()
        .map(|region| {
            let mut features_by_support = [0usize; 3];
            let mut feature_count = 0usize;
            let mut max_feature_emission = 0.0f32;
            for feature in world
                .features
                .iter()
                .filter(|feature| feature.region == region.id)
            {
                feature_count += 1;
                features_by_support[(feature.support as usize).min(2)] += 1;
                max_feature_emission = max_feature_emission.max(feature.emission.max(0.0));
            }
            ObservedWorldRegionReport {
                id: region.id,
                weight: region.weight,
                support_count: region.support_count,
                confidence: region.confidence,
                materials: region.materials,
                forms: region.forms,
                form: region.wall_form,
                form_label: form_label(region.wall_form),
                extent: region.extent,
                aspect: region.aspect,
                openness: region.openness,
                ceiling_openness: region.ceiling_openness,
                aperture: region.aperture,
                portal_width: region.portal_width,
                light: region.light,
                contacts: region
                    .contact
                    .into_iter()
                    .filter(|c| *c != u16::MAX)
                    .collect(),
                contact_weights: region
                    .contact
                    .iter()
                    .zip(region.contact_weights)
                    .filter(|(neighbor, _)| **neighbor != u16::MAX)
                    .map(|(_, weight)| weight)
                    .collect(),
                feature_count,
                features_by_support,
                max_feature_emission,
                support: region.support.clone(),
            }
        })
        .collect();
    let mut process_track_count = 0usize;
    let mut process_track_sample_count = 0usize;
    let mut process_event_count = 0usize;
    let mut process_appearance_count = 0usize;
    let mut process_disappearance_count = 0usize;
    let mut process_fission_count = 0usize;
    let mut process_fusion_count = 0usize;
    let mut process_track_confidence_sum = 0.0f32;
    for feature in &world.features {
        let Some(track) = feature.track.as_ref() else {
            continue;
        };
        process_track_count += 1;
        process_track_sample_count += track.samples.len();
        process_event_count += track.events.len();
        process_appearance_count += track.event_count(crate::observed_world::TrackEventKind::Appearance);
        process_disappearance_count +=
            track.event_count(crate::observed_world::TrackEventKind::Disappearance);
        process_fission_count += track.event_count(crate::observed_world::TrackEventKind::Fission);
        process_fusion_count += track.event_count(crate::observed_world::TrackEventKind::Fusion);
        process_track_confidence_sum += track.iou_confidence;
    }
    let process_track_confidence_mean = if process_track_count > 0 {
        process_track_confidence_sum / process_track_count as f32
    } else {
        0.0
    };
    ObservedWorldReport {
        schema: world.schema.clone(),
        world_digest: world
            .digest()
            .map(|digest| digest_hex(&digest))
            .unwrap_or_default(),
        frame_count: world.frame_count,
        valid_frames: world.valid_frames,
        unknown_frames: world.unknown_frames,
        unknown_fraction: world.unknown_fraction,
        dropped_frames: world.dropped_frames,
        region_count: world.regions.len(),
        material_count: world.materials.len(),
        features: world.features.len(),
        surface_feature_count: world
            .features
            .iter()
            .filter(|feature| crate::observed_world::feature_is_world_surface(feature))
            .count(),
        contacts: world.contacts.len(),
        merge: world.merge_policy.clone(),
        region_entropy_bits,
        dominant_region_weight,
        region_support_count: world.regions.iter().filter(|r| r.support.is_some()).count(),
        material_appearance_count: world
            .materials
            .iter()
            .filter(|m| m.appearance.is_some())
            .count(),
        object_detail_count: world.features.iter().filter(|f| f.object.is_some()).count(),
        contact_relation_count: world
            .contacts
            .iter()
            .filter(|c| c.relation.is_some())
            .count(),
        graph: world.contact_graph_metrics(),
        regions,
        chronology: world.chronology.clone(),
        residual: world.residual.clone(),
        process_track_count,
        process_track_sample_count,
        process_event_count,
        process_appearance_count,
        process_disappearance_count,
        process_fission_count,
        process_fusion_count,
        process_track_confidence_mean,
    }
}

pub fn build_world_report(
    seed: Option<&ImplicateSeed>,
    rooms: Option<&ObservedRoomSet>,
    source: Option<String>,
) -> WorldReport {
    build_world_report_with_observed_world(seed, rooms, None, source)
}

pub fn build_world_report_with_observed_world(
    seed: Option<&ImplicateSeed>,
    rooms: Option<&ObservedRoomSet>,
    world: Option<&ObservedWorld>,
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
    let observed_world = world.map(observed_world_report);
    if seed.is_none() && rooms.is_none() && world.is_none() {
        warnings.push("no seed, observed-world or observed-rooms record found".to_string());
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
    if let Some(report) = &observed_world {
        if report.region_count > 1 && report.dominant_region_weight > 0.50 {
            warnings.push(format!(
                "observed-world dominant region weight {:.2} exceeds 0.50",
                report.dominant_region_weight
            ));
        }
        if report.unknown_fraction > 0.50 {
            warnings.push(format!(
                "observed world refused {:.0}% of sampled frames",
                report.unknown_fraction * 100.0
            ));
        }
    }
    WorldReport {
        schema: WORLD_REPORT_SCHEMA.to_string(),
        source,
        seed: seed_summary,
        biome,
        observed_rooms: observed,
        observed_world,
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
    use crate::observed_world::{
        AppearanceRecord, MaterialAppearance, MaterialMergePolicy, OBSERVED_WORLD_SCHEMA,
        ObservedMaterial, ObservedRegion, RegionSupport, SpatialFormStats, SupportSpace,
        observed_evidence_provenance,
    };
    use crate::provenance::{Origin, ProvenanceRecord};
    use crate::residual_refine::{RESIDUAL_SCHEMA, ResidualReport};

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
                    detail: None,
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
                    detail: None,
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
                    detail: None,
                },
                BiomeContact {
                    a: 1,
                    b: 0,
                    aperture: 0.12,
                    transmission: 1.0,
                    weight: 0.5,
                    provenance: Origin::Inferred,
                    detail: None,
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
            objects: Vec::new(),
            world_merge: None,
            frame: None,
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
    fn world_report_exposes_residual_summary_additively() {
        let residual = ResidualReport {
            schema: RESIDUAL_SCHEMA.into(),
            steps: 4,
            updated_materials: 2,
            mean_delta_before: 0.08,
            mean_delta_after: 0.002,
            converged: true,
            skipped_inferred: 1,
            skipped_radiance: 1,
            updated_objects: 0,
            skipped_object_inferred: 0,
            skipped_object_radiance: 0,
            skipped_object_process: 0,
            object_mean_delta_before: 0.0,
            object_mean_delta_after: 0.0,
            acceptance: None,
        };
        let world = ObservedWorld {
            schema: OBSERVED_WORLD_SCHEMA.into(),
            frame_count: 1,
            valid_frames: 1,
            unknown_frames: 0,
            unknown_fraction: 0.0,
            dropped_frames: [0; 4],
            chronology: vec![0],
            regions: vec![ObservedRegion {
                id: 0,
                materials: [0, 0, 0, 0],
                forms: [9; 4],
                wall_form: 9,
                weight: 1.0,
                support_count: 1,
                confidence: 0.5,
                extent: [1.0; 3],
                aspect: 1.0,
                openness: 0.1,
                ceiling_openness: 0.1,
                aperture: 0.1,
                portal_width: 0.1,
                light: [0.4, 0.2],
                features_by_support: [0; 3],
                max_feature_emission: 0.0,
                contact: [u16::MAX; 4],
                contact_weights: [0.0; 4],
                support: Some(RegionSupport {
                    support_space: SupportSpace::Planar,
                    surface_patches: Vec::new(),
                    support_materials: [0, 0, 0],
                    feature_refs: Vec::new(),
                    floor_level: None,
                    ceiling_level: None,
                    sky_openness: 0.1,
                    portal: None,
                    plane_family: [0.0, 0.0, 1.0],
                    provenance: observed_evidence_provenance(),
                }),
            }],
            materials: vec![ObservedMaterial {
                albedo: [0.4, 0.4, 0.4],
                roughness: 0.5,
                form: 9,
                weight: 1.0,
                support_count: 1,
                merged_from: 0,
                appearance: Some(MaterialAppearance {
                    metallic: 0.0,
                    emission: 0.0,
                    spatial_form: SpatialFormStats {
                        roughness: 0.5,
                        ..SpatialFormStats::default()
                    },
                    coverage: 1.0,
                    confidence: 0.5,
                    provenance: observed_evidence_provenance(),
                    appearance: AppearanceRecord::observed_reflectance(1.0, 0),
                    prior_spatial_form: None,
                    order: Default::default(),
                }),
            }],
            features: Vec::new(),
            contacts: Vec::new(),
            merge_policy: MaterialMergePolicy {
                budget: crate::implicate::MAX_SEED_MATERIALS,
                requested: 1,
                retained: 1,
                merged: 0,
                strategy: "test".into(),
            },
            provenance: Origin::Observed,
            residual: Some(residual.clone()),
        };
        world.validate().unwrap();
        let report = build_world_report_with_observed_world(None, None, Some(&world), None);
        let observed = report.observed_world.expect("observed world report");
        assert_eq!(observed.residual, Some(residual));
        let json = serde_json::to_string(&observed).unwrap();
        assert!(json.contains("\"residual\""));
        assert!(json.contains("\"updated_materials\":2"));
        // A world without a residual pass keeps the report field omitted.
        let mut plain = world.clone();
        plain.residual = None;
        let report = build_world_report_with_observed_world(None, None, Some(&plain), None);
        let json = serde_json::to_string(&report.observed_world.unwrap()).unwrap();
        assert!(!json.contains("\"residual\""));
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
