//! Wholeness observation channels: fuse geometry/contacts, motion/parallax,
//! appearance/material, observer separation, persistent events and temporal
//! recurrence onto one observer support before projecting a biome seed.
//! Observer-attached supports never enter the world biome (leakage gate).

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::implicate::{ImplicateSeed, SeedBiome};
use crate::observed_level::ObservedRoomSet;
use crate::observer::ObserverRecord;
use crate::provenance::Origin;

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
    let weight_sum: f32 = seed.materials.iter().map(|m| m.weight.max(0.0)).sum();
    let (mut luma_sum, mut chroma_sum) = (0.0f32, 0.0f32);
    let mut panel_forms = 0usize;
    let mut wood_forms = 0usize;
    let mut masonry_forms = 0usize;
    for material in &seed.materials {
        let w = material.weight.max(0.0);
        let l = 0.2126 * material.albedo[0] + 0.7152 * material.albedo[1] + 0.0722 * material.albedo[2];
        let chroma = material.albedo[0].max(material.albedo[1]).max(material.albedo[2])
            - material.albedo[0].min(material.albedo[1]).min(material.albedo[2]);
        luma_sum += l * w;
        chroma_sum += chroma * w;
        match material.form {
            crate::material::MaterialForm::WOOD => wood_forms += 1,
            crate::observed_level::MATERIAL_FORM_PANEL => panel_forms += 1,
            0 => masonry_forms += 1,
            _ => {}
        }
    }
    let (mean_luma, mean_chroma) = if weight_sum > 1.0e-6 {
        (luma_sum / weight_sum, chroma_sum / weight_sum)
    } else {
        (0.0, 0.0)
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
    Ok(WholenessChannels {
        geometry_contacts: GeometryContactsChannel {
            plane_rank: capture.plane_rank,
            geometry_rank: capture.geometry_rank,
            contact_edges,
            mean_aperture,
            plane_normal: capture.plane_normal,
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
            materials: rooms.materials.len(),
            rooms: rooms.rooms.len(),
            appearance_bands: seed.appearance.len(),
            mean_luma,
            mean_chroma,
            panel_forms,
            wood_forms,
            masonry_forms,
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
        },
        provenance: Origin::Inferred,
    })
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
    let mut biome = SeedBiome::from_implicate(seed, digest)?;
    let mut channels = extract_wholeness_channels(record, seed, rooms, &biome)?;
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
