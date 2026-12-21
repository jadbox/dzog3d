//! Wholeness observation channels: fuse geometry/contacts, motion/parallax,
//! appearance/material, observer separation, persistent events and temporal
//! recurrence onto one observer support before projecting a biome seed.
//! Observer-attached supports never enter the world biome (leakage gate).

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::implicate::{
    BiomeContact, BiomeMotor, BiomeRegion, ImplicateSeed, SeedBiome,
};
use crate::observed_level::ObservedRoomSet;
use crate::observed_world::{ObservedWorld, ObservedWorldBinding, append_observed_world};
use crate::observer::ObserverRecord;
use crate::provenance::Origin;
use crate::implicate::SeedBiomeMethods as _;
use rheo_holomovement::biome::BiomeFrame;

pub const WHOLENESS_SCHEMA: &str = "dzog.wholeness/1";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChannelAblation {
    None,
    GeometryContacts,
    MotionParallax,
    AppearanceMaterial,
    ObserverSeparation,
    PersistentEvents,
    TemporalRecurrence,
}

impl ChannelAblation {
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "none" => Some(Self::None),
            "geometry" | "geometry_contacts" => Some(Self::GeometryContacts),
            "motion" | "motion_parallax" => Some(Self::MotionParallax),
            "appearance" | "appearance_material" => Some(Self::AppearanceMaterial),
            "observer" | "observer_separation" => Some(Self::ObserverSeparation),
            "events" | "persistent_events" => Some(Self::PersistentEvents),
            "temporal" | "temporal_recurrence" => Some(Self::TemporalRecurrence),
            _ => None,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::GeometryContacts => "geometry_contacts",
            Self::MotionParallax => "motion_parallax",
            Self::AppearanceMaterial => "appearance_material",
            Self::ObserverSeparation => "observer_separation",
            Self::PersistentEvents => "persistent_events",
            Self::TemporalRecurrence => "temporal_recurrence",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
pub struct GeometryContactsChannel {
    pub plane_rank: usize,
    pub geometry_rank: usize,
    pub contact_edges: usize,
    pub mean_aperture: f32,
    pub plane_normal: [f32; 3],
    /// v2 world-region support invariants consumed from `ObservedWorld`.
    pub mean_openness: f32,
    pub mean_ceiling_openness: f32,
    pub portal_width_sum: f32,
    pub measured_contact_weight: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
pub struct MotionParallaxChannel {
    pub motion_rank: usize,
    pub route_closure: f32,
    pub cycle_detected: bool,
    pub mean_flow_magnitude: f32,
    pub mean_residual: f32,
    pub mean_dynamic_fraction: f32,
    pub continuous_intervals: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
pub struct AppearanceMaterialChannel {
    pub materials: usize,
    pub rooms: usize,
    pub appearance_bands: usize,
    pub mean_luma: f32,
    pub mean_chroma: f32,
    pub panel_forms: usize,
    pub wood_forms: usize,
    pub masonry_forms: usize,
    /// v2 world material p-set invariants consumed from `ObservedWorld`.
    pub mean_roughness: f32,
    pub spatial_form_materials: usize,
    pub observed_appearance_materials: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
pub struct ObserverSeparationChannel {
    pub mask_coverage: Option<f32>,
    pub attachments: usize,
    pub viewport_pages: f32,
    pub held_pages: f32,
    pub layer_world_fraction: f32,
    pub layer_attachment_fraction: f32,
    pub layer_dynamic_fraction: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
pub struct PersistentEventsChannel {
    pub frame_count: usize,
    pub intervals: usize,
    pub observed_page_refs: usize,
    pub page_coverage_sum: f32,
    pub attention_frames: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
pub struct TemporalRecurrenceChannel {
    pub time_span_s: f32,
    pub mean_step_s: f32,
    pub room_neighbor_edges: usize,
    pub biome_contacts: usize,
    pub biome_motors: usize,
    pub cycle_detected: bool,
    /// v2 chronology/contact-weight invariants consumed from `ObservedWorld`.
    pub unknown_fraction: f32,
    pub contact_weight_sum: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WholenessChannels {
    pub geometry_contacts: GeometryContactsChannel,
    pub motion_parallax: MotionParallaxChannel,
    pub appearance_material: AppearanceMaterialChannel,
    pub observer_separation: ObserverSeparationChannel,
    pub persistent_events: PersistentEventsChannel,
    pub temporal_recurrence: TemporalRecurrenceChannel,
    pub provenance: Origin,
}

impl WholenessChannels {
    pub fn ablate(&mut self, ablation: ChannelAblation) {
        match ablation {
            ChannelAblation::None => {}
            ChannelAblation::GeometryContacts => {
                self.geometry_contacts = GeometryContactsChannel::default();
                self.geometry_contacts.plane_normal = [0.0, 0.0, 1.0];
            }
            ChannelAblation::MotionParallax => {
                self.motion_parallax = MotionParallaxChannel::default();
            }
            ChannelAblation::AppearanceMaterial => {
                self.appearance_material = AppearanceMaterialChannel::default();
            }
            ChannelAblation::ObserverSeparation => {
                self.observer_separation = ObserverSeparationChannel::default();
            }
            ChannelAblation::PersistentEvents => {
                self.persistent_events = PersistentEventsChannel::default();
            }
            ChannelAblation::TemporalRecurrence => {
                self.temporal_recurrence = TemporalRecurrenceChannel::default();
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WholenessBiome {
    pub schema: String,
    pub seed_biome: SeedBiome,
    pub channels: WholenessChannels,
    pub observer_digest: [u8; 32],
    pub channel_digest: [u8; 32],
    pub biome_digest: [u8; 32],
    pub combined_digest: [u8; 32],
    pub ablation: ChannelAblation,
    pub provenance: Origin,
}

fn sha256_json<T: Serialize>(value: &T) -> Result<[u8; 32], String> {
    let bytes = serde_json::to_vec(value).map_err(|error| format!("wholeness digest: {error}"))?;
    Ok(Sha256::digest(&bytes).into())
}

fn observer_digest(rooms: &ObservedRoomSet) -> Result<[u8; 32], String> {
    let bytes = rooms.encode()?;
    Ok(Sha256::digest(&bytes).into())
}

/// Validate that the observer frames are a causal sequence (frame indices and
/// time increase, and layers match the frame count when present). A shuffled
/// frame order is not a lawful observation of the holomovement.
pub fn validate_causal_record(record: &ObserverRecord) -> Result<(), String> {
    if record.frames.is_empty() {
        return Err("wholeness: observer record has no frames".into());
    }
    if record.refusal.is_some() {
        return Err(format!(
            "wholeness: observer refused: {}",
            record.refusal.clone().unwrap_or_default()
        ));
    }
    for (position, frame) in record.frames.iter().enumerate() {
        if frame.index != position {
            return Err(format!(
                "wholeness: observer frame order is not causal at {position} (index {})",
                frame.index
            ));
        }
        if position > 0 {
            let previous = &record.frames[position - 1];
            if !(frame.time_s > previous.time_s) {
                return Err("wholeness: observer frame times are not increasing".into());
            }
        }
    }
    if !record.layers.is_empty() {
        if record.layers.len() != record.frames.len() {
            return Err("wholeness: layer count does not match frame count".into());
        }
        for layer in &record.layers {
            layer.validate()?;
        }
    }
    Ok(())
}

/// Deterministic frame-order shuffle control: swap the first two frames of
/// the record (and their layers). The result is not causal and must refuse.
pub fn shuffle_observer_frames(record: &ObserverRecord) -> Result<ObserverRecord, String> {
    if record.frames.len() < 2 {
        return Err("wholeness shuffle: need at least two frames".into());
    }
    let mut shuffled = record.clone();
    shuffled.frames.swap(0, 1);
    if shuffled.layers.len() == shuffled.frames.len() {
        shuffled.layers.swap(0, 1);
    }
    Ok(shuffled)
}

/// Extract the six wholeness channels on one observer support.
pub fn extract_wholeness_channels(
    record: &ObserverRecord,
    seed: &ImplicateSeed,
    rooms: &ObservedRoomSet,
    biome: &SeedBiome,
) -> Result<WholenessChannels, String> {
    validate_causal_record(record)?;
    let room_neighbor_edges = rooms
        .rooms
        .iter()
        .enumerate()
        .map(|(index, room)| {
            room.neighbors
                .iter()
                .filter(|neighbor| {
                    **neighbor != u16::MAX
                        && (**neighbor as usize) < rooms.rooms.len()
                        && **neighbor as usize > index
                })
                .count()
        })
        .sum();
    extract_wholeness_channels_core(
        record,
        seed,
        None,
        rooms.materials.len(),
        rooms.rooms.len(),
        room_neighbor_edges,
        biome,
    )
}

/// Wholeness channels over the production observed-world contract.
pub fn extract_observed_world_channels(
    record: &ObserverRecord,
    seed: &ImplicateSeed,
    world: &ObservedWorld,
    biome: &SeedBiome,
) -> Result<WholenessChannels, String> {
    validate_causal_record(record)?;
    extract_wholeness_channels_core(
        record,
        seed,
        Some(world),
        world.materials.len(),
        world.regions.len(),
        world.neighbor_edges(),
        biome,
    )
}

fn extract_wholeness_channels_core(
    record: &ObserverRecord,
    seed: &ImplicateSeed,
    world: Option<&ObservedWorld>,
    materials_count: usize,
    rooms_count: usize,
    room_neighbor_edges: usize,
    biome: &SeedBiome,
) -> Result<WholenessChannels, String> {
    validate_causal_record(record)?;
    let capture = &record.capture;
    let mut contact_edges = 0usize;
    let mut aperture_sum = 0.0f32;
    for region in &biome.regions {
        aperture_sum += region.aperture;
        for neighbor in region.contact {
            if neighbor != u16::MAX && region.id < neighbor {
                contact_edges += 1;
            }
        }
    }
    let mean_aperture = if biome.regions.is_empty() {
        0.0
    } else {
        aperture_sum / biome.regions.len() as f32
    };
    let (
        mean_openness,
        mean_ceiling_openness,
        portal_width_sum,
        measured_contact_weight,
        unknown_fraction,
        contact_weight_sum,
    ) = if let Some(world) = world {
        let n = world.regions.len().max(1) as f32;
        let openness = world.regions.iter().map(|r| r.openness).sum::<f32>() / n;
        let ceiling_openness = world.regions.iter().map(|r| r.ceiling_openness).sum::<f32>() / n;
        let portal_width = world.regions.iter().map(|r| r.portal_width).sum::<f32>();
        let contact_weight = world.contacts.iter().map(|c| c.weight.max(0.0)).sum();
        let region_contact_weight = world
            .regions
            .iter()
            .flat_map(|r| r.contact_weights)
            .sum::<f32>();
        (
            openness,
            ceiling_openness,
            portal_width,
            contact_weight,
            world.unknown_fraction.clamp(0.0, 1.0),
            region_contact_weight.max(contact_weight),
        )
    } else {
        (
            biome.regions.iter().map(|r| 1.0 - r.aperture).sum::<f32>()
                / biome.regions.len().max(1) as f32,
            0.0,
            biome.regions.iter().map(|r| r.aperture).sum::<f32>(),
            biome.contacts.iter().map(|c| c.weight.max(0.0)).sum(),
            0.0,
            biome
                .regions
                .iter()
                .flat_map(|r| r.detail.map(|d| d.contact_weights).unwrap_or([0.0; 4]))
                .sum::<f32>(),
        )
    };
    let flows: Vec<&crate::observer::ObserverMotionSummary> =
        record.frames.iter().filter_map(|frame| frame.flow.as_ref()).collect();
    let mean_flow_magnitude = if flows.is_empty() {
        0.0
    } else {
        flows
            .iter()
            .map(|flow| flow.mean_flow[0].hypot(flow.mean_flow[1]))
            .sum::<f32>()
            / flows.len() as f32
    };
    let mean_residual = if flows.is_empty() {
        0.0
    } else {
        flows.iter().map(|flow| flow.residual).sum::<f32>() / flows.len() as f32
    };
    let mean_dynamic_fraction = if flows.is_empty() {
        0.0
    } else {
        flows.iter().map(|flow| flow.dynamic_fraction).sum::<f32>() / flows.len() as f32
    };
    let continuous_intervals = record.intervals.iter().filter(|i| i.continuous).count();
    let weight_sum: f32 = if let Some(world) = world {
        world.materials.iter().map(|m| m.weight.max(0.0)).sum()
    } else {
        seed.materials.iter().map(|m| m.weight.max(0.0)).sum()
    };
    let (mut luma_sum, mut chroma_sum, mut roughness_sum) = (0.0f32, 0.0f32, 0.0f32);
    let mut panel_forms = 0usize;
    let mut wood_forms = 0usize;
    let mut masonry_forms = 0usize;
    let mut spatial_form_materials = 0usize;
    let mut observed_appearance_materials = 0usize;
    if let Some(world) = world {
        for material in &world.materials {
            let w = material.weight.max(0.0);
            let l = 0.2126 * material.albedo[0]
                + 0.7152 * material.albedo[1]
                + 0.0722 * material.albedo[2];
            let chroma = material.albedo[0].max(material.albedo[1]).max(material.albedo[2])
                - material.albedo[0].min(material.albedo[1]).min(material.albedo[2]);
            luma_sum += l * w;
            chroma_sum += chroma * w;
            roughness_sum += material.roughness.max(0.0) * w;
            match material.form {
                crate::material::MaterialForm::WOOD => wood_forms += 1,
                crate::observed_level::MATERIAL_FORM_PANEL => panel_forms += 1,
                0 => masonry_forms += 1,
                _ => {}
            }
            if material.appearance.is_some() {
                spatial_form_materials += 1;
                if material
                    .appearance
                    .as_ref()
                    .is_some_and(|a| a.coverage > 0.0)
                {
                    observed_appearance_materials += 1;
                }
            }
        }
    } else {
        for material in &seed.materials {
            let w = material.weight.max(0.0);
            let l = 0.2126 * material.albedo[0]
                + 0.7152 * material.albedo[1]
                + 0.0722 * material.albedo[2];
            let chroma = material.albedo[0].max(material.albedo[1]).max(material.albedo[2])
                - material.albedo[0].min(material.albedo[1]).min(material.albedo[2]);
            luma_sum += l * w;
            chroma_sum += chroma * w;
            roughness_sum += material.roughness.max(0.0) * w;
            match material.form {
                crate::material::MaterialForm::WOOD => wood_forms += 1,
                crate::observed_level::MATERIAL_FORM_PANEL => panel_forms += 1,
                0 => masonry_forms += 1,
                _ => {}
            }
        }
    }
    let (mean_luma, mean_chroma, mean_roughness) = if weight_sum > 1.0e-6 {
        (
            luma_sum / weight_sum,
            chroma_sum / weight_sum,
            roughness_sum / weight_sum,
        )
    } else {
        (0.0, 0.0, 0.0)
    };
    let mut viewport_pages = 0.0f32;
    let mut held_pages = 0.0f32;
    let mut observed_page_refs = 0usize;
    let mut page_coverage_sum = 0.0f32;
    for attachment in &record.attachments {
        for page in &attachment.pages {
            page_coverage_sum += page.coverage;
            if attachment.id == crate::observer::VIEWPORT_ATTACHMENT_ID {
                viewport_pages += page.coverage;
            } else {
                held_pages += page.coverage;
            }
            if page.observed_page.is_some() {
                observed_page_refs += 1;
            }
        }
    }
    let (mut layer_world, mut layer_attachment, mut layer_dynamic) = (0.0f32, 0.0f32, 0.0f32);
    if !record.layers.is_empty() {
        for layer in &record.layers {
            layer_world += layer.coverage[crate::observer::LAYER_WORLD_STATIC as usize];
            layer_attachment += layer.coverage[crate::observer::LAYER_VIEWPORT as usize]
                + layer.coverage[crate::observer::LAYER_HELD as usize];
            layer_dynamic += layer.coverage[crate::observer::LAYER_DYNAMIC_WORLD as usize];
        }
        let inv = 1.0 / record.layers.len() as f32;
        layer_world *= inv;
        layer_attachment *= inv;
        layer_dynamic *= inv;
    }
    let attention_frames = record.frames.iter().filter(|f| f.attention.is_some()).count();
    let time_span_s = record
        .frames
        .last()
        .zip(record.frames.first())
        .map_or(0.0, |(last, first)| (last.time_s - first.time_s).max(0.0));
    let mean_step_s = if record.frames.len() > 1 {
        time_span_s / (record.frames.len() - 1) as f32
    } else {
        0.0
    };
    Ok(WholenessChannels {
        geometry_contacts: GeometryContactsChannel {
            plane_rank: capture.plane_rank,
            geometry_rank: capture.geometry_rank,
            contact_edges,
            mean_aperture,
            plane_normal: capture.plane_normal,
            mean_openness,
            mean_ceiling_openness,
            portal_width_sum,
            measured_contact_weight,
        },
        motion_parallax: MotionParallaxChannel {
            motion_rank: capture.motion_rank,
            route_closure: capture.route_closure,
            cycle_detected: record.cycle_detected,
            mean_flow_magnitude,
            mean_residual,
            mean_dynamic_fraction,
            continuous_intervals,
        },
        appearance_material: AppearanceMaterialChannel {
            materials: materials_count,
            rooms: rooms_count,
            appearance_bands: seed.appearance.len(),
            mean_luma,
            mean_chroma,
            panel_forms,
            wood_forms,
            masonry_forms,
            mean_roughness,
            spatial_form_materials,
            observed_appearance_materials,
        },
        observer_separation: ObserverSeparationChannel {
            mask_coverage: record.mask_coverage,
            attachments: record.attachments.len(),
            viewport_pages,
            held_pages,
            layer_world_fraction: layer_world,
            layer_attachment_fraction: layer_attachment,
            layer_dynamic_fraction: layer_dynamic,
        },
        persistent_events: PersistentEventsChannel {
            frame_count: record.frames.len(),
            intervals: record.intervals.len(),
            observed_page_refs,
            page_coverage_sum,
            attention_frames,
        },
        temporal_recurrence: TemporalRecurrenceChannel {
            time_span_s,
            mean_step_s,
            room_neighbor_edges,
            biome_contacts: biome.contacts.len(),
            biome_motors: biome.motors.len(),
            cycle_detected: record.cycle_detected,
            unknown_fraction,
            contact_weight_sum,
        },
        provenance: Origin::Inferred,
    })
}

/// Deterministic digest of the observer record JSON. Used when the biome is
/// extracted directly from the raw observer record without an observed-room
/// section.
pub fn observer_record_digest(record: &ObserverRecord) -> Result<[u8; 32], String> {
    let bytes = serde_json::to_vec(record)
        .map_err(|error| format!("observer record digest: {error}"))?;
    Ok(Sha256::digest(&bytes).into())
}

fn first_visible_frame(record: &ObserverRecord, point: [f32; 3]) -> usize {
    for frame in &record.frames {
        let v = &frame.view;
        let d = [
            point[0] - v.center[0],
            point[1] - v.center[1],
            point[2] - v.center[2],
        ];
        let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        if len <= 1.0e-6 {
            return frame.index;
        }
        let f = v.forward;
        let flen = (f[0] * f[0] + f[1] * f[1] + f[2] * f[2]).sqrt();
        if flen <= 1.0e-6 || !v.fov_y.is_finite() || v.fov_y <= 0.0 {
            continue;
        }
        let cos_angle = (d[0] * f[0] + d[1] * f[1] + d[2] * f[2]) / (len * flen);
        let max_angle = (v.fov_y * 0.75).max(0.25).min(std::f32::consts::PI * 0.48);
        if cos_angle >= max_angle.cos() {
            return frame.index;
        }
    }
    record.frames.len()
}

/// C3 raw observer-record p-set extraction: derive the compact `SeedBiome`
/// directly from observed seed atoms grouped by spatial material p-sets,
/// ordered by the causal observer route (first frame seeing each p-set
/// centroid). This replaces the legacy observed-room heuristic fallback when
/// a bundle carries no `observed/rooms` section; it uses only observed atoms
/// and the observer record, labels every region/contact/motor `Observed`,
/// and never consults frame-local colors or a game profile. When the seed
/// already carries ordered observed rooms it delegates to
/// `SeedBiome::from_implicate` so existing observed-room material roles stay
/// lossless.
pub fn extract_biome_from_observer(
    seed: &ImplicateSeed,
    record: &ObserverRecord,
) -> Result<SeedBiome, String> {
    validate_causal_record(record)?;
    for attachment in &record.attachments {
        attachment.validate()?;
    }
    let digest = observer_record_digest(record)?;
    if !seed.rooms.is_empty() {
        return SeedBiome::from_implicate(seed, digest);
    }
    // Group spatially observed p-set atoms by material index.
    let mut groups: std::collections::BTreeMap<u16, Vec<&crate::implicate::SeedAtom>> =
        std::collections::BTreeMap::new();
    for atom in &seed.atoms {
        if atom.provenance != Origin::Observed
            || atom.observations == 0
            || atom.plane.is_free_space()
            || atom.material as usize >= seed.materials.len()
        {
            continue;
        }
        groups.entry(atom.material).or_default().push(atom);
    }
    if groups.is_empty() {
        // Honest empty biome for a seed with no observed material p-sets.
        let biome = SeedBiome::from_implicate(seed, digest)?;
        return Ok(biome);
    }
    let total_atoms: usize = groups.values().map(Vec::len).sum();
    // Global support roles: dominant observed floor (normal +y) and ceiling
    // (normal -y) materials, if present.
    let mut floor_counts = vec![0usize; seed.materials.len()];
    let mut ceil_counts = vec![0usize; seed.materials.len()];
    for atom in seed.atoms.iter().filter(|a| {
        a.provenance == Origin::Observed
            && a.observations > 0
            && !a.plane.is_free_space()
            && (a.material as usize) < seed.materials.len()
    }) {
        let ny = atom.plane.normal[1];
        if ny > 0.65 {
            floor_counts[atom.material as usize] += 1;
        } else if ny < -0.65 {
            ceil_counts[atom.material as usize] += 1;
        }
    }
    let dominant = |counts: &[usize]| -> u16 {
        counts
            .iter()
            .enumerate()
            .max_by(|(ia, a), (ib, b)| a.cmp(b).then_with(|| ib.cmp(ia)))
            .map(|(index, _)| index as u16)
            .unwrap_or(0)
    };
    let floor_material = dominant(&floor_counts);
    let ceil_material = dominant(&ceil_counts);
    struct GroupStat {
        material: u16,
        atoms: usize,
        centroid: [f32; 3],
        size: [f32; 3],
        normal: [f32; 3],
        aperture: f32,
        order: usize,
    }
    let mut stats: Vec<GroupStat> = Vec::with_capacity(groups.len());
    for (&material, atoms) in &groups {
        let mut min = [f32::INFINITY; 3];
        let mut max = [f32::NEG_INFINITY; 3];
        let mut center = [0.0f64; 3];
        let mut normal_sum = [0.0f64; 3];
        let mut aperture_sum = 0.0f32;
        for atom in atoms {
            for axis in 0..3 {
                min[axis] = min[axis].min(atom.position[axis]);
                max[axis] = max[axis].max(atom.position[axis]);
                center[axis] += atom.position[axis] as f64;
            }
            let n = atom.plane.normal;
            let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            if len > 1.0e-6 && n[1].abs() <= 0.75 {
                for axis in 0..3 {
                    normal_sum[axis] += (n[axis] / len) as f64;
                }
            }
            aperture_sum += atom.plane.aperture.clamp(0.0, 1.0);
        }
        let inv = 1.0 / atoms.len() as f64;
        let centroid = [
            (center[0] * inv) as f32,
            (center[1] * inv) as f32,
            (center[2] * inv) as f32,
        ];
        let nlen = (normal_sum[0] * normal_sum[0]
            + normal_sum[1] * normal_sum[1]
            + normal_sum[2] * normal_sum[2])
            .sqrt();
        let normal = if nlen > 1.0e-5 {
            [
                (normal_sum[0] / nlen) as f32,
                (normal_sum[1] / nlen) as f32,
                (normal_sum[2] / nlen) as f32,
            ]
        } else {
            [0.0, 0.0, 1.0]
        };
        stats.push(GroupStat {
            material,
            atoms: atoms.len(),
            centroid,
            size: [
                (max[0] - min[0]).max(0.0),
                (max[1] - min[1]).max(0.0),
                (max[2] - min[2]).max(0.0),
            ],
            normal,
            aperture: (aperture_sum / atoms.len() as f32).clamp(0.0, 1.0),
            order: first_visible_frame(record, centroid),
        });
    }
    // Order regions by the causal observer route (first seeing frame), then
    // material index. The order is a whole-video invariant.
    stats.sort_by(|a, b| {
        a.order
            .cmp(&b.order)
            .then_with(|| a.material.cmp(&b.material))
    });
    let axis_median = |axis: usize| -> f32 {
        let mut values: Vec<f32> = stats.iter().map(|g| g.size[axis]).collect();
        values.sort_by(f32::total_cmp);
        let median = values[values.len() / 2];
        if median.is_finite() && median > 1.0e-4 {
            median
        } else {
            seed.support_cell.max(1.0e-4)
        }
    };
    let medians = [axis_median(0), axis_median(2), axis_median(1)];
    // Spatial nearest-neighbour contact graph from region centroids.
    let n = stats.len();
    let mut adjacency: Vec<Vec<(f32, usize)>> = vec![Vec::new(); n];
    for i in 0..n {
        for j in i + 1..n {
            let d = closure_dist(stats[i].centroid, stats[j].centroid);
            adjacency[i].push((d, j));
            adjacency[j].push((d, i));
        }
    }
    for edges in &mut adjacency {
        edges.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    }
    let mut contact_sets: Vec<std::collections::BTreeSet<usize>> =
        vec![std::collections::BTreeSet::new(); n];
    for i in 0..n {
        if let Some((_, nearest)) = adjacency[i].first().copied() {
            contact_sets[i].insert(nearest);
            contact_sets[nearest].insert(i);
        }
    }
    let mut pairs: Vec<(f32, usize, usize)> = Vec::new();
    for i in 0..n {
        for &(d, j) in &adjacency[i] {
            if i < j {
                pairs.push((d, i, j));
            }
        }
    }
    pairs.sort_by(|a, b| {
        a.0.total_cmp(&b.0)
            .then_with(|| a.1.cmp(&b.1))
            .then_with(|| a.2.cmp(&b.2))
    });
    for (_, i, j) in pairs {
        if contact_sets[i].len() < 4 && contact_sets[j].len() < 4 {
            contact_sets[i].insert(j);
            contact_sets[j].insert(i);
        }
    }
    let mut regions = Vec::with_capacity(n);
    let mut slot_neighbors = vec![[u16::MAX; 4]; n];
    for i in 0..n {
        let mut ordered: Vec<usize> = contact_sets[i].iter().copied().collect();
        ordered.sort_by(|a, b| {
            let da = closure_dist(stats[i].centroid, stats[*a].centroid);
            let db = closure_dist(stats[i].centroid, stats[*b].centroid);
            da.total_cmp(&db).then_with(|| a.cmp(b))
        });
        for (slot, neighbor) in ordered.iter().take(4).enumerate() {
            slot_neighbors[i][slot] = *neighbor as u16;
        }
    }
    for (index, stat) in stats.iter().enumerate() {
        let extent = [
            (stat.size[0] / medians[0]).clamp(0.82, 1.30),
            (stat.size[2] / medians[2]).clamp(0.82, 1.30),
            (stat.size[1] / medians[1]).clamp(0.82, 1.30),
        ];
        let extent = extent.map(|v| if v.is_finite() && v > 0.0 { v } else { 1.0 });
        let form = seed
            .materials
            .get(stat.material as usize)
            .map(|m| m.form)
            .unwrap_or(0);
        regions.push(BiomeRegion {
            id: index as u16,
            materials: [stat.material, stat.material, floor_material, ceil_material],
            plane_family: stat.normal,
            extent,
            contact: slot_neighbors[index],
            form,
            aperture: stat.aperture,
            light: [0.0, 0.0],
            weight: stat.atoms as f32 / total_atoms.max(1) as f32,
            provenance: Origin::Observed,
            detail: None,
        });
    }
    let mut contacts = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for (index, region) in regions.iter().enumerate() {
        for neighbor in region.contact {
            if neighbor == u16::MAX || neighbor as usize >= regions.len() {
                continue;
            }
            if neighbor as usize == index {
                continue;
            }
            let pair = if index < neighbor as usize {
                (index as u16, neighbor)
            } else {
                (neighbor, index as u16)
            };
            if !seen.insert(pair) {
                continue;
            }
            let other = &regions[pair.1 as usize];
            let aperture = 0.5 * (region.aperture + other.aperture);
            contacts.push(BiomeContact {
                a: pair.0,
                b: pair.1,
                aperture,
                transmission: (1.0 - aperture).clamp(0.0, 1.0),
                weight: region.weight.min(other.weight),
                provenance: Origin::Observed,
                detail: None,
            });
        }
    }
    let motors = if regions.is_empty() {
        Vec::new()
    } else {
        seed.motors
            .iter()
            .map(|motor| BiomeMotor {
                region: 0,
                rotor: motor.rotor,
                translation: motor.translation,
                weight: motor.weight,
                scale: motor.scale,
                provenance: Origin::Observed,
            })
            .collect()
    };
    let biome = SeedBiome {
        source_digest: seed.source_digest,
        observer_digest: digest,
        regions,
        contacts,
        motors,
        objects: Vec::new(),
        world_merge: None,
        frame: None,
    };
    biome.validate(seed.materials.len(), seed.levels)?;
    Ok(biome)
}

fn closure_dist(a: [f32; 3], b: [f32; 3]) -> f32 {
    let d = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
}

/// Fuse observer channels with the enfolded seed/observed room support into
/// one `WholenessBiome`. World-channel ablations change the projected seed
/// biome; observer/persistent-event ablations leave the world seed unchanged
/// (observer supports never leak into the world seed).
pub fn fuse_wholeness_biome(
    seed: &ImplicateSeed,
    rooms: &ObservedRoomSet,
    record: &ObserverRecord,
    ablation: ChannelAblation,
) -> Result<WholenessBiome, String> {
    validate_causal_record(record)?;
    let digest = observer_digest(rooms)?;
    let biome = SeedBiome::from_implicate(seed, digest)?;
    let channels = extract_wholeness_channels(record, seed, rooms, &biome)?;
    finish_wholeness_biome(seed, biome, channels, digest, ablation)
}

/// Fuse the production `ObservedWorld` contract through the wholeness
/// channels; the observer digest binds the exact encoded world contract.
pub fn fuse_wholeness_observed_world(
    seed: &ImplicateSeed,
    world: &ObservedWorld,
    record: &ObserverRecord,
    ablation: ChannelAblation,
) -> Result<WholenessBiome, String> {
    fuse_wholeness_observed_world_in_frame(seed, world, record, ablation, None)
}

/// As [`fuse_wholeness_observed_world`] with the measured evidence-to-scene
/// gauge similarity carried on the biome so frames/motors/atoms share one
/// scene gauge.
pub fn fuse_wholeness_observed_world_in_frame(
    seed: &ImplicateSeed,
    world: &ObservedWorld,
    record: &ObserverRecord,
    ablation: ChannelAblation,
    frame: Option<BiomeFrame>,
) -> Result<WholenessBiome, String> {
    validate_causal_record(record)?;
    let digest = world.digest()?;
    let mut biome = match crate::observed_world::bound_material_map(seed, world) {
        Ok(material_map) => {
            SeedBiome::from_observed_world(seed, world, &material_map, digest)?
        }
        Err(_) => SeedBiome::from_implicate(seed, digest)?,
    };
    biome.frame = frame;
    let channels = extract_observed_world_channels(record, seed, world, &biome)?;
    finish_wholeness_biome(seed, biome, channels, digest, ablation)
}

/// Single production seed builder: bind the observed-world contract onto the
/// enfolded seed (explicit material merge policy, one provenance law) and fuse
/// the result through the wholeness channels into one biome seed.
pub fn bind_observed_world_seed(
    seed: &mut ImplicateSeed,
    world: &ObservedWorld,
    record: &ObserverRecord,
    ablation: ChannelAblation,
) -> Result<(ObservedWorldBinding, WholenessBiome), String> {
    bind_observed_world_seed_in_frame(seed, world, record, ablation, None)
}

/// As [`bind_observed_world_seed`] with the measured evidence-to-scene frame.
pub fn bind_observed_world_seed_in_frame(
    seed: &mut ImplicateSeed,
    world: &ObservedWorld,
    record: &ObserverRecord,
    ablation: ChannelAblation,
    frame: Option<BiomeFrame>,
) -> Result<(ObservedWorldBinding, WholenessBiome), String> {
    validate_causal_record(record)?;
    let binding = append_observed_world(seed, world)?;
    let wholeness =
        fuse_wholeness_observed_world_in_frame(seed, world, record, ablation, frame)?;
    Ok((binding, wholeness))
}

fn finish_wholeness_biome(
    seed: &ImplicateSeed,
    mut biome: SeedBiome,
    mut channels: WholenessChannels,
    digest: [u8; 32],
    ablation: ChannelAblation,
) -> Result<WholenessBiome, String> {
    match ablation {
        ChannelAblation::GeometryContacts => {
            for region in &mut biome.regions {
                region.plane_family = [0.0, 0.0, 1.0];
                region.contact = [u16::MAX; 4];
            }
            biome.contacts.clear();
        }
        ChannelAblation::MotionParallax => {
            biome.motors.clear();
        }
        ChannelAblation::AppearanceMaterial => {
            for region in &mut biome.regions {
                region.light = [0.0, 0.0];
            }
        }
        ChannelAblation::TemporalRecurrence => {
            for region in &mut biome.regions {
                region.contact = [u16::MAX; 4];
            }
            biome.contacts.clear();
        }
        ChannelAblation::ObserverSeparation | ChannelAblation::PersistentEvents | ChannelAblation::None => {}
    }
    channels.ablate(ablation);
    biome.validate(seed.materials.len(), seed.levels)?;
    let channel_digest = sha256_json(&channels)?;
    let biome_digest = sha256_json(&biome)?;
    let mut combined = Sha256::new();
    combined.update(channel_digest);
    combined.update(biome_digest);
    combined.update(digest);
    let combined_digest: [u8; 32] = combined.finalize().into();
    Ok(WholenessBiome {
        schema: WHOLENESS_SCHEMA.into(),
        seed_biome: biome,
        channels,
        observer_digest: digest,
        channel_digest,
        biome_digest,
        combined_digest,
        ablation,
        provenance: Origin::Inferred,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capture::CaptureModel;
    use crate::implicate::{
        SeedAtom, SeedBounds, SeedFeature, SeedHeat, SeedMaterial, SeedMotor, SeedPlane, SeedRoom,
    };
    use crate::observer::{
        ObserverFrameInput, ObserverMaskSummary, ObserverMotionSummary, build_observer_record,
    };
    use crate::provenance::ProvenanceRecord;

    fn capture() -> CaptureModel {
        CaptureModel {
            views: 3,
            points: 12,
            observations: 36,
            center_w: 1.0,
            perspective_rms_px: 0.0,
            affine_rms_px: 1.0,
            incidence_rms_m: 0.0,
            plane_rank: 2,
            normal_span: [0.5, 0.3, 0.2],
            plane_normal: [0.1, 0.0, 0.995],
            geometry_rank: 3,
            geometry_span: [1.0, 0.5, 0.25],
            motion_rank: 2,
            motion_span: [1.0, 0.5, 0.0],
            motion_axis: [1.0, 0.0, 0.0],
            motor_closure: 0.0,
            route_closure: 0.25,
            route_translation_m: 0.25,
            route_rotation_rad: 0.0,
            depth_spread_ratio: 0.5,
            baseline_ratio: 0.5,
            multi_view_tracks: 6,
            full3d_observable: true,
            pose_observability_rank: 6,
            pose_min_singular_value: 1.0,
            pose_condition_number: 1.0,
            depth_observability: 1.0,
            whitened_observability: None,
            projection_hypotheses: Vec::new(),
            projection_hypothesis_bootstrap: Vec::new(),
            estimated_focal_px: None,
            confidence: 0.9,
            provenance: Origin::Inferred,
            refusal: None,
        }
    }

    fn seed() -> ImplicateSeed {
        let mut seed = ImplicateSeed::new(
            0.25,
            SeedBounds::new([-2.0; 3], [2.0; 3]).unwrap(),
            1,
            [3u8; 32],
        )
        .unwrap();
        for albedo in [[0.4, 0.2, 0.1], [0.2, 0.3, 0.4], [0.3, 0.3, 0.3], [0.1, 0.1, 0.1]] {
            seed.push_material(SeedMaterial { albedo, roughness: 0.7, form: 0, weight: 0.5 }).unwrap();
        }
        seed.rooms.push(SeedRoom {
            wall: 0, accent: 1, floor: 2, ceiling: 3, weight: 0.6,
            width_scale: 1.0, depth_scale: 1.0, height_scale: 1.0,
            opening_share: 0.2, neighbors: [1, u16::MAX, u16::MAX, u16::MAX],
        });
        seed.rooms.push(SeedRoom {
            wall: 1, accent: 0, floor: 2, ceiling: 3, weight: 0.4,
            width_scale: 1.1, depth_scale: 0.9, height_scale: 1.0,
            opening_share: 0.3, neighbors: [0, u16::MAX, u16::MAX, u16::MAX],
        });
        let plane = SeedPlane::new([1.0, 0.0, 0.0], 0.0, 1.0, 0.0).unwrap();
        let atom = SeedAtom {
            position: [0.0, 1.0, 0.0], plane,
            distinction: [0.8, 0.4, 0.2, 0.8],
            heat: SeedHeat::new(0.7, 0.5, 0.2, 0.4).unwrap(),
            scale: 0, material: 0, provenance: Origin::Observed,
            observations: 3, residual: 0.01,
        };
        seed.push_atom(atom).unwrap();
        seed.motors.push(SeedMotor {
            translation: [1.0, 0.0, 0.0], rotor: [1.0, 0.0, 0.0, 0.0],
            weight: 1.0, scale: 0,
        });
        seed.features.push(SeedFeature {
            room: 0, support: 2, material: 1, anchor: [0.0, 0.5],
            half_extent: [0.1, 0.1], emission: 0.5, weight: 0.8,
            provenance: ProvenanceRecord::inferred_closure(0),
        });
        seed
    }

    fn rooms() -> ObservedRoomSet {
        ObservedRoomSet {
            materials: vec![
                SeedMaterial { albedo: [0.4, 0.2, 0.1], roughness: 0.7, form: 0, weight: 0.5 },
                SeedMaterial { albedo: [0.2, 0.3, 0.4], roughness: 0.7, form: 0, weight: 0.5 },
                SeedMaterial { albedo: [0.3, 0.3, 0.3], roughness: 0.7, form: 0, weight: 0.5 },
                SeedMaterial { albedo: [0.1, 0.1, 0.1], roughness: 0.7, form: 0, weight: 0.5 },
            ],
            rooms: vec![
                SeedRoom {
                    wall: 0, accent: 1, floor: 2, ceiling: 3, weight: 0.6,
                    width_scale: 1.0, depth_scale: 1.0, height_scale: 1.0,
                    opening_share: 0.2, neighbors: [1, u16::MAX, u16::MAX, u16::MAX],
                },
                SeedRoom {
                    wall: 1, accent: 0, floor: 2, ceiling: 3, weight: 0.4,
                    width_scale: 1.1, depth_scale: 0.9, height_scale: 1.0,
                    opening_share: 0.3, neighbors: [0, u16::MAX, u16::MAX, u16::MAX],
                },
            ],
            features: vec![],
        }
    }

    fn record() -> ObserverRecord {
        let inputs: Vec<ObserverFrameInput> = (0..3)
            .map(|index| ObserverFrameInput {
                time_s: index as f32 * 0.2,
                step_s: 0.2,
                view: crate::capture::CaptureView {
                    center: [index as f32 * 0.2, 1.6, 0.0],
                    right: [1.0, 0.0, 0.0],
                    up: [0.0, 1.0, 0.0],
                    forward: [0.0, 0.0, 1.0],
                    fov_y: 70.0f32.to_radians(),
                    width: 64,
                    height: 48,
                },
                coverage: 0.9,
                mask: Some(ObserverMaskSummary {
                    coverage: 0.1,
                    bottom_share: 0.5,
                    center_share: 0.1,
                    bbox: Some([0.0, 0.8, 1.0, 1.0]),
                    provenance: Origin::Inferred,
                }),
                attention: Some([0.5, 0.5]),
                flow: (index > 0).then_some(ObserverMotionSummary {
                    mean_flow: [0.5, 0.0],
                    residual: 0.2,
                    dynamic_fraction: 0.1,
                    confidence: 0.7,
                }),
                pose_sigma: None,
            })
            .collect();
        build_observer_record(&inputs, capture()).unwrap()
    }

    #[test]
    fn channel_ablations_change_world_biome_and_separation_channels_do_not_leak() {
        let seed = seed();
        let rooms = rooms();
        let record = record();
        let base = fuse_wholeness_biome(&seed, &rooms, &record, ChannelAblation::None).unwrap();
        let again = fuse_wholeness_biome(&seed, &rooms, &record, ChannelAblation::None).unwrap();
        assert_eq!(base, again, "fusion is deterministic");
        assert!(base.seed_biome.contacts.len() >= 1);
        assert_eq!(base.seed_biome.motors.len(), 1);
        for world_channel in [
            ChannelAblation::GeometryContacts,
            ChannelAblation::MotionParallax,
            ChannelAblation::AppearanceMaterial,
            ChannelAblation::TemporalRecurrence,
        ] {
            let ablated = fuse_wholeness_biome(&seed, &rooms, &record, world_channel).unwrap();
            assert_ne!(
                ablated.biome_digest, base.biome_digest,
                "{} must change world biome",
                world_channel.name()
            );
            assert_ne!(ablated.combined_digest, base.combined_digest);
        }
        for observer_channel in [ChannelAblation::ObserverSeparation, ChannelAblation::PersistentEvents] {
            let ablated = fuse_wholeness_biome(&seed, &rooms, &record, observer_channel).unwrap();
            assert_eq!(
                ablated.biome_digest, base.biome_digest,
                "{} must not leak into world biome",
                observer_channel.name()
            );
            assert_ne!(ablated.channel_digest, base.channel_digest);
        }
    }

    #[test]
    fn frame_shuffle_breaks_the_biome_seed() {
        let seed = seed();
        let rooms = rooms();
        let record = record();
        let shuffled = shuffle_observer_frames(&record).unwrap();
        let error = fuse_wholeness_biome(&seed, &rooms, &shuffled, ChannelAblation::None).unwrap_err();
        assert!(error.contains("causal"), "unexpected error {error}");
    }

    #[test]
    fn static_clip_control_has_zero_motion_but_valid_biome() {
        let seed = seed();
        let rooms = rooms();
        let moving = record();
        let mut static_capture = capture();
        static_capture.motion_rank = 0;
        static_capture.route_closure = 0.0;
        let inputs: Vec<ObserverFrameInput> = (0..3)
            .map(|index| ObserverFrameInput {
                time_s: index as f32 * 0.2,
                step_s: 0.2,
                view: crate::capture::CaptureView {
                    center: [0.0, 1.6, 0.0],
                    right: [1.0, 0.0, 0.0],
                    up: [0.0, 1.0, 0.0],
                    forward: [0.0, 0.0, 1.0],
                    fov_y: 70.0f32.to_radians(),
                    width: 64,
                    height: 48,
                },
                coverage: 0.9,
                mask: Some(ObserverMaskSummary {
                    coverage: 0.1,
                    bottom_share: 0.5,
                    center_share: 0.1,
                    bbox: Some([0.0, 0.8, 1.0, 1.0]),
                    provenance: Origin::Inferred,
                }),
                attention: Some([0.5, 0.5]),
                flow: (index > 0).then_some(ObserverMotionSummary {
                    mean_flow: [0.0, 0.0],
                    residual: 0.0,
                    dynamic_fraction: 0.0,
                    confidence: 0.7,
                }),
                pose_sigma: None,
            })
            .collect();
        let static_record = build_observer_record(&inputs, static_capture).unwrap();
        let still = fuse_wholeness_biome(&seed, &rooms, &static_record, ChannelAblation::None).unwrap();
        assert_eq!(still.channels.motion_parallax.motion_rank, 0);
        assert_eq!(still.channels.motion_parallax.mean_flow_magnitude, 0.0);
        assert_eq!(still.channels.motion_parallax.mean_dynamic_fraction, 0.0);
        assert!(!still.channels.motion_parallax.cycle_detected);
        assert!(!still.seed_biome.regions.is_empty());
        let moving_biome = fuse_wholeness_biome(&seed, &rooms, &moving, ChannelAblation::None).unwrap();
        assert_ne!(still.channel_digest, moving_biome.channel_digest);
    }

    #[test]
    fn raw_observer_record_extracts_ordered_biome_p_sets_without_room_heuristics() {
        let mut seed = seed();
        seed.rooms.clear();
        seed.materials.clear();
        seed.atoms.clear();
        for material in 0..3u16 {
            seed.push_material(SeedMaterial {
                albedo: [0.2 + 0.2 * material as f32, 0.3, 0.4],
                roughness: 0.7,
                form: material as u32,
                weight: 0.5,
            })
            .unwrap();
        }
        let push = |seed: &mut ImplicateSeed,
                    material: u16,
                    position: [f32; 3],
                    normal: [f32; 3],
                    aperture: f32| {
            let offset = -(normal[0] * position[0] + normal[1] * position[1] + normal[2] * position[2]);
            seed.push_atom(SeedAtom {
                position,
                plane: SeedPlane::new(normal, offset, aperture, 0.0).unwrap(),
                distinction: [0.8, 0.4, 0.2, 0.8],
                heat: SeedHeat::new(0.7, 0.5, 0.2, 0.4).unwrap(),
                scale: 0,
                material,
                provenance: Origin::Observed,
                observations: 3,
                residual: 0.01,
            })
            .unwrap();
        };
        for i in 0..3 {
            push(&mut seed, 0, [i as f32 * 0.5, 1.0, 0.0], [0.0, 0.0, 1.0], 0.1);
            push(&mut seed, 1, [i as f32 * 0.5, 1.0, 1.0], [1.0, 0.0, 0.0], 0.2);
            push(&mut seed, 2, [i as f32 * 0.5, 0.0, -1.0], [0.0, 1.0, 0.0], 0.3);
        }
        let record = record();
        let biome = extract_biome_from_observer(&seed, &record).unwrap();
        assert_eq!(biome.regions.len(), 3);
        assert_eq!(biome.observer_digest.len(), 32);
        let mut extracted: Vec<u16> = biome
            .regions
            .iter()
            .map(|region| region.materials[0])
            .collect();
        extracted.sort_unstable();
        assert_eq!(extracted, vec![0, 1, 2]);
        assert_eq!(biome.regions[0].materials[0], 1, "first observer-visible p-set leads");
        assert!(biome.regions.iter().all(|r| r.provenance == Origin::Observed));
        assert!(!biome.contacts.is_empty());
        assert_eq!(biome.contacts[0].provenance, Origin::Observed);
        assert!(biome.validate(seed.materials.len(), seed.levels).is_ok());
        let again = extract_biome_from_observer(&seed, &record).unwrap();
        assert_eq!(biome, again, "observer p-set extraction is deterministic");
        let shuffled = shuffle_observer_frames(&record).unwrap();
        assert!(extract_biome_from_observer(&seed, &shuffled).is_err());
        // Video-swap control: source digest change alters the biome digest
        // while observed region p-sets stay identical.
        let mut swapped = seed.clone();
        swapped.source_digest[0] ^= 0x5a;
        let swapped_biome = extract_biome_from_observer(&swapped, &record).unwrap();
        assert_eq!(biome.regions, swapped_biome.regions);
        assert_eq!(biome.source_digest != swapped_biome.source_digest, true);
    }

    #[test]
    fn video_swap_changes_wholeness_biome() {
        let seed = seed();
        let record = record();
        let a = fuse_wholeness_biome(&seed, &rooms(), &record, ChannelAblation::None).unwrap();
        let mut swapped = seed.clone();
        swapped.materials[0].albedo = [0.1, 0.6, 0.2];
        swapped.rooms[0].weight = 0.9;
        swapped.rooms[1].weight = 0.1;
        let b = fuse_wholeness_biome(&swapped, &rooms(), &record, ChannelAblation::None).unwrap();
        assert_ne!(a.biome_digest, b.biome_digest);
        assert_ne!(a.combined_digest, b.combined_digest);
    }
}
