//! Runtime wiring for the one process normal form (`rheo-process/1`).
//!
//! Observed/seed processes and runtime observer-attached/free layers (HUD,
//! viewmodel, actor, interactables, billboards, body plan) share one process
//! record, one clock and one support-transform composition law. World geometry
//! stays separated by `ProcessRecord::is_world_geometry`; observer/free layers
//! never enter the world seed, pages or GI.

use rheo_dzog::implicate::{ImplicateSeed, SeedBiome};
use rheo_dzog::observed_world::{
    ObjectAttachment, ObjectDetail, ObservedWorld, TemporalMode, observed_evidence_provenance,
};
use rheo_dzog::process::{
    CompositionRelation, MAX_PROCESSES, PROCESS_SCHEMA, ProcessBranch, ProcessClock, ProcessRecord,
    ProcessSet, ProcessState,
};
use rheo_dzog::provenance::{Origin, ProducerRelation, ProvenanceRecord};
use serde_json::Value;
use sha2::{Digest as _, Sha256};

fn hash_str(hasher: &mut Sha256, value: &str) {
    hasher.update((value.len() as u64).to_le_bytes());
    hasher.update(value.as_bytes());
}

fn hash_bytes(hasher: &mut Sha256, bytes: &[u8]) {
    hasher.update((bytes.len() as u64).to_le_bytes());
    hasher.update(bytes);
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

use crate::body::BodyPlan;
use crate::overlay::HudStyle;
use crate::play::{Billboard, Interactable, SessionActor, WeaponSpec};
use crate::scene_runtime::FrameClock;

/// Where the source process set came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProcessSource {
    ObservedWorld,
    SeedBiome,
    Empty,
}

impl ProcessSource {
    pub fn label(self) -> &'static str {
        match self {
            Self::ObservedWorld => "observed_world",
            Self::SeedBiome => "seed_biome",
            Self::Empty => "empty",
        }
    }
}

/// Counts of the process normal form's three identity classes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ProcessSummary {
    pub world: usize,
    pub observer_attached: usize,
    pub free: usize,
    pub total: usize,
}

/// Interpolated support-local track pose at the observed timeline frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InterpolatedTrack {
    pub frame: f32,
    pub anchor: [f32; 2],
    pub scale: [f32; 2],
    pub bbox: [f32; 4],
}

fn lerp2(a: [f32; 2], b: [f32; 2], t: f32) -> [f32; 2] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}

fn lerp4(a: [f32; 4], b: [f32; 4], t: f32) -> [f32; 4] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
        a[3] + (b[3] - a[3]) * t,
    ]
}

/// Interpolate one process's measured track on the observed timeline. Samples
/// carry source frame indices; the master clock's frame index selects the
/// interval and the pose interpolates linearly. No per-object timer exists.
pub fn interpolate_track(process: &ProcessRecord, frame: f32) -> Option<InterpolatedTrack> {
    let samples = &process.track.as_ref()?.samples;
    if samples.is_empty() {
        return None;
    }
    if frame <= samples[0].frame as f32 {
        let sample = &samples[0];
        return Some(InterpolatedTrack {
            frame: sample.frame as f32,
            anchor: sample.anchor,
            scale: sample.scale,
            bbox: sample.bbox,
        });
    }
    let last = samples.last()?;
    if frame >= last.frame as f32 {
        return Some(InterpolatedTrack {
            frame: last.frame as f32,
            anchor: last.anchor,
            scale: last.scale,
            bbox: last.bbox,
        });
    }
    for pair in samples.windows(2) {
        let (a, b) = (&pair[0], &pair[1]);
        let frame_a = a.frame as f32;
        let frame_b = b.frame as f32;
        if frame >= frame_a && frame <= frame_b {
            let span = (frame_b - frame_a).max(1.0e-6);
            let t = ((frame - frame_a) / span).clamp(0.0, 1.0);
            return Some(InterpolatedTrack {
                frame,
                anchor: lerp2(a.anchor, b.anchor, t),
                scale: lerp2(a.scale, b.scale, t),
                bbox: lerp4(a.bbox, b.bbox, t),
            });
        }
    }
    None
}

/// One runtime process timeline: the shared process set and its clock.
#[derive(Clone, Debug, PartialEq)]
pub struct ProcessTimeline {
    pub set: ProcessSet,
    pub source: ProcessSource,
}

impl ProcessTimeline {
    pub fn empty(clock: ProcessClock) -> Result<Self, String> {
        Ok(Self {
            set: ProcessSet::new(clock, Vec::new())?,
            source: ProcessSource::Empty,
        })
    }

    pub fn from_observed_world(world: &ObservedWorld, clock: ProcessClock) -> Result<Self, String> {
        Ok(Self {
            set: ProcessSet::from_observed_world(world, clock)?,
            source: ProcessSource::ObservedWorld,
        })
    }

    pub fn from_seed_biome(biome: &SeedBiome, clock: ProcessClock) -> Result<Self, String> {
        Ok(Self {
            set: ProcessSet::from_seed_biome(biome, clock)?,
            source: ProcessSource::SeedBiome,
        })
    }

    /// Build from whichever world record the bundle carries: the observed-world
    /// contract first (it includes observer-attached and free processes), else
    /// the preserved seed biome objects (world geometry only).
    pub fn from_runtime(
        observed_world: Option<&ObservedWorld>,
        seed: Option<&ImplicateSeed>,
        clock: ProcessClock,
    ) -> Result<Self, String> {
        let biome = seed.and_then(|seed| seed.biome.as_ref());
        if let Some(world) = observed_world
            && (!world.features.is_empty() || biome.is_none())
        {
            return Self::from_observed_world(world, clock);
        }
        if let Some(biome) = biome {
            return Self::from_seed_biome(biome, clock);
        }
        if let Some(world) = observed_world {
            return Self::from_observed_world(world, clock);
        }
        Self::empty(clock)
    }

    pub fn summary(&self) -> ProcessSummary {
        let world = self.set.world_geometry_count();
        let observer_attached = self.set.observer_attached_count();
        let total = self.set.processes.len();
        ProcessSummary {
            world,
            observer_attached,
            free: total.saturating_sub(world + observer_attached),
            total,
        }
    }

    pub fn world_processes(&self) -> impl Iterator<Item = &ProcessRecord> {
        self.set
            .processes
            .iter()
            .filter(|process| process.is_world_geometry())
    }

    pub fn observer_processes(&self) -> impl Iterator<Item = &ProcessRecord> {
        self.set
            .processes
            .iter()
            .filter(|process| process.is_observer_attached())
    }

    pub fn free_processes(&self) -> impl Iterator<Item = &ProcessRecord> {
        self.set.processes.iter().filter(|process| {
            !process.is_world_geometry() && !process.is_observer_attached()
        })
    }

    /// Deterministic digest of world geometry only. Observer-attached and free
    /// layers cannot alter it, which is the no-leak invariant for seed/pages/GI.
    pub fn world_digest(&self) -> Result<String, String> {
        let mut records: Vec<&ProcessRecord> = self.world_processes().collect();
        records.sort_by_key(|record| record.id);
        let bytes = serde_json::to_vec(&records)
            .map_err(|error| format!("process world encode: {error}"))?;
        let mut hasher = Sha256::new();
        hash_str(&mut hasher, PROCESS_SCHEMA);
        hash_bytes(&mut hasher, &bytes);
        Ok(hex(hasher.finalize().as_slice()))
    }

    pub fn next_id(&self) -> u32 {
        self.set
            .processes
            .iter()
            .map(|process| process.id)
            .max()
            .map_or(0, |id| id.saturating_add(1))
    }

    /// Add one runtime layer through the same validation and cap as source
    /// processes. Identity is provenance/support data; no layer-specific branch
    /// exists here.
    pub fn ingest(&mut self, record: ProcessRecord) -> Result<(), String> {
        if self.set.processes.len() >= MAX_PROCESSES {
            return Err("process set exceeds record bound".into());
        }
        record.validate()?;
        if self
            .set
            .processes
            .iter()
            .any(|existing| existing.id == record.id)
        {
            return Err(format!("duplicate process id {}", record.id));
        }
        self.set.processes.push(record);
        Ok(())
    }

    pub fn ingest_all<I>(&mut self, records: I) -> Result<(), String>
    where
        I: IntoIterator<Item = ProcessRecord>,
    {
        for record in records {
            self.ingest(record)?;
        }
        Ok(())
    }

    /// Replay/interpolate every process at an explicit master time on the one
    /// clock. State is a pure function of `(record, clock)`: no per-object timer.
    pub fn replay_at(&self, time_s: f64) -> Result<Vec<(u32, ProcessState)>, String> {
        let mut clock = self.set.clock;
        clock.time_s = time_s;
        clock.validate()?;
        Ok(self
            .set
            .processes
            .iter()
            .map(|process| (process.id, clock.state_at(process)))
            .collect())
    }

    pub fn sample(&self) -> Vec<(u32, ProcessState)> {
        self.set
            .processes
            .iter()
            .map(|process| (process.id, self.set.clock.state_at(process)))
            .collect()
    }

    /// Replay every process plus its interpolated observed track (if any) at an
    /// explicit master time, with the frame index derived from the clock.
    pub fn replay_tracks_at(
        &self,
        time_s: f64,
    ) -> Result<Vec<(u32, ProcessState, Option<InterpolatedTrack>)>, String> {
        let mut clock = self.set.clock;
        clock.time_s = time_s;
        clock.validate()?;
        let frame = (clock.time_s * clock.frame_hz) as f32;
        Ok(self
            .set
            .processes
            .iter()
            .map(|process| {
                (
                    process.id,
                    clock.state_at(process),
                    interpolate_track(process, frame),
                )
            })
            .collect())
    }

    pub fn sample_tracks(&self) -> Vec<(u32, ProcessState, Option<InterpolatedTrack>)> {
        let frame = (self.set.clock.time_s * self.set.clock.frame_hz) as f32;
        self.set
            .processes
            .iter()
            .map(|process| {
                (
                    process.id,
                    self.set.clock.state_at(process),
                    interpolate_track(process, frame),
                )
            })
            .collect()
    }

    /// Sync to the shared runtime frame clock. A backward jump marks a
    /// discontinuity epoch; forward stepping stays on the same epoch.
    pub fn sync_frame_clock(&mut self, clock: &FrameClock) -> Result<(), String> {
        let time_s = f64::from(clock.time());
        let frame_hz = f64::from(clock.fps());
        if time_s < self.set.clock.time_s {
            self.set.clock.advance_epoch();
        }
        self.set.clock.time_s = time_s;
        self.set.clock.frame_hz = frame_hz;
        self.set.clock.validate()
    }

    /// Rebase/return law: set the master time and increment the discontinuity
    /// epoch. Derived phases/alphas/offsets at the returned time are bit-exact
    /// with the earlier visit; only the epoch records the discontinuity.
    pub fn rebase_frame_clock(&mut self, clock: &FrameClock) -> Result<(), String> {
        self.set.clock.rebase(f64::from(clock.time()))?;
        self.set.clock.frame_hz = f64::from(clock.fps());
        self.set.clock.validate()
    }

    pub fn branch(&self) -> Result<ProcessBranch, String> {
        self.set.branch()
    }

    pub fn restore(&mut self, branch: &ProcessBranch) -> Result<(), String> {
        self.set.restore(branch)
    }

    /// Additive manifest/trace schema for the runtime process channel.
    pub fn manifest_json(&self) -> Value {
        let summary = self.summary();
        let tracks = self
            .set
            .processes
            .iter()
            .filter(|process| process.track.is_some())
            .count();
        let track_samples = self
            .set
            .processes
            .iter()
            .filter_map(|process| process.track.as_ref())
            .map(|track| track.samples.len())
            .sum::<usize>();
        let track_events = self
            .set
            .processes
            .iter()
            .filter_map(|process| process.track.as_ref())
            .map(|track| track.events.len())
            .sum::<usize>();
        serde_json::json!({
            "schema": PROCESS_SCHEMA,
            "source": self.source.label(),
            "clock": {
                "time_s": self.set.clock.time_s,
                "frame_hz": self.set.clock.frame_hz,
                "epoch": self.set.clock.epoch,
                "frame": self.set.clock.frame_index(),
            },
            "world": summary.world,
            "observer_attached": summary.observer_attached,
            "free": summary.free,
            "total": summary.total,
            "tracks": tracks,
            "track_samples": track_samples,
            "track_events": track_events,
            "world_digest": self.world_digest().unwrap_or_default(),
        })
    }

    pub fn trace_fields(&self) -> Value {
        let mut value = self.manifest_json();
        if let Some(object) = value.as_object_mut() {
            object.remove("schema");
            object.insert(
                "process_schema".into(),
                Value::String(PROCESS_SCHEMA.into()),
            );
        }
        value
    }
}

/// One runtime support binding: anchor/extent/orientation, attachment/temporal
/// identity, provenance, alpha and composition relation. All runtime layers
/// (HUD, viewmodel, actor, interactable, billboard, body plan) collapse onto
/// this one normal form.
#[allow(clippy::too_many_arguments)]
pub fn runtime_process(
    id: u32,
    region: u16,
    support: u16,
    anchor: [f32; 2],
    half_extent: [f32; 2],
    material: u16,
    detail: ObjectDetail,
    provenance: ProvenanceRecord,
    alpha: f32,
    composition: Option<CompositionRelation>,
) -> ProcessRecord {
    let mut record = ProcessRecord::from_object_detail(
        id,
        region,
        support,
        material,
        anchor,
        half_extent,
        0.0,
        provenance,
        &detail,
    );
    record.alpha = alpha;
    if let Some(relation) = composition {
        record.composition = relation;
    }
    record
}

/// Observer-attached viewport layer (HUD/UI). Composition is Blend via the
/// observer attachment data, never a type branch.
pub fn hud_process(id: u32, style: &HudStyle, width: u32, height: u32, material: u16) -> ProcessRecord {
    let bar = style.bar_height.max(1) as f32;
    let detail = ObjectDetail {
        anchor_world: Some([0.0, height as f32 - bar * 0.5, 0.0]),
        orientation: None,
        extent_world: Some([width.max(1) as f32 * 0.5, bar * 0.5, 1.0]),
        depth: None,
        relief: None,
        attachment: ObjectAttachment::CameraViewport,
        temporal: TemporalMode::ObserverAttached,
        lifetime_s: None,
        cadence_hz: None,
        observer_attached: true,
        silhouette: None,
    };
    runtime_process(
        id,
        0,
        0,
        [0.0, 0.0],
        [0.5, 0.1],
        material,
        detail,
        ProvenanceRecord::new(Origin::Observed, ProducerRelation::ObserverViewport, 0),
        1.0,
        Some(CompositionRelation::Blend),
    )
}

/// Observer-attached camera-held layer (viewmodel). Derived from weapon data,
/// not a weapon-family branch.
pub fn viewmodel_process(
    id: u32,
    actor: &SessionActor,
    spec: &WeaponSpec,
    material: u16,
) -> ProcessRecord {
    let position = crate::play::weapon_hand_point(
        actor,
        0.0,
        0.60,
        spec.view_side,
        spec.view_height,
        spec.view_cant,
    );
    let yaw = actor.yaw + spec.view_cant;
    let half = [
        spec.body[0].abs().max(0.02),
        spec.body[1].abs().max(0.02),
        spec.body[2].abs().max(0.02),
    ];
    let detail = ObjectDetail {
        anchor_world: Some(position),
        orientation: Some([0.0, yaw, 0.0]),
        extent_world: Some(half),
        depth: Some(0.5),
        relief: Some(0.1),
        attachment: ObjectAttachment::CameraHeld,
        temporal: TemporalMode::ObserverAttached,
        lifetime_s: None,
        cadence_hz: None,
        observer_attached: true,
        silhouette: None,
    };
    runtime_process(
        id,
        0,
        0,
        [0.0, 0.0],
        [half[0], half[1]],
        material,
        detail,
        ProvenanceRecord::new(Origin::Observed, ProducerRelation::ObserverHeld, 0),
        1.0,
        Some(CompositionRelation::Blend),
    )
}

/// Free actor layer (inferred continuation on the one clock).
pub fn actor_process(id: u32, actor: &SessionActor, material: u16, inferred_generation: u32) -> ProcessRecord {
    let detail = ObjectDetail {
        anchor_world: Some(actor.position),
        orientation: Some([0.0, actor.yaw, 0.0]),
        extent_world: Some([actor.radius.max(0.05), 0.9, actor.radius.max(0.05)]),
        depth: None,
        relief: None,
        attachment: ObjectAttachment::Free,
        temporal: TemporalMode::Moving,
        lifetime_s: None,
        cadence_hz: None,
        observer_attached: false,
        silhouette: None,
    };
    runtime_process(
        id,
        0,
        0,
        [0.5, 0.5],
        [actor.radius.max(0.05), 0.9],
        material,
        detail,
        ProvenanceRecord::inferred_closure(inferred_generation),
        1.0,
        Some(CompositionRelation::Opaque),
    )
}

/// World-anchored runtime object (interactable support). Provenance is
/// explicit inferred continuation unless the caller supplies observed evidence.
pub fn interactable_process(id: u32, item: &Interactable, material: u16) -> ProcessRecord {
    let half = [item.radius.max(0.05), (item.span * 0.5).max(0.1), item.radius.max(0.05)];
    let detail = ObjectDetail {
        anchor_world: Some(item.position),
        orientation: None,
        extent_world: Some(half),
        depth: None,
        relief: None,
        attachment: ObjectAttachment::Surface,
        temporal: TemporalMode::Static,
        lifetime_s: None,
        cadence_hz: None,
        observer_attached: false,
        silhouette: None,
    };
    runtime_process(
        id,
        0,
        0,
        [0.5, 0.5],
        [half[0], half[1]],
        material,
        detail,
        ProvenanceRecord::inferred_closure(0),
        1.0,
        None,
    )
}

/// World-anchored observed crop (billboard). Appearance is observed; its
/// support placement remains inferred.
pub fn billboard_process(id: u32, board: &Billboard, material: u16) -> ProcessRecord {
    let half = [
        board.width.max(0.01) * 0.5,
        board.height.max(0.01) * 0.5,
        0.02,
    ];
    let detail = ObjectDetail {
        anchor_world: Some(board.position),
        orientation: Some(board.up),
        extent_world: Some(half),
        depth: None,
        relief: None,
        attachment: ObjectAttachment::Surface,
        temporal: TemporalMode::Static,
        lifetime_s: None,
        cadence_hz: None,
        observer_attached: false,
        silhouette: None,
    };
    runtime_process(
        id,
        0,
        1,
        [0.5, 0.5],
        [half[0], half[1]],
        material,
        detail,
        ProvenanceRecord::inferred_closure(0),
        1.0,
        None,
    )
}

fn body_plan_bounds(plan: &BodyPlan) -> ([f32; 3], [f32; 3]) {
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    for segment in &plan.segments {
        for point in [segment.a, segment.b] {
            let radius = if point == segment.a {
                segment.radius
            } else {
                segment.radius_b.max(segment.radius)
            };
            for axis in 0..3 {
                min[axis] = min[axis].min(point[axis] - radius);
                max[axis] = max[axis].max(point[axis] + radius);
            }
        }
    }
    if !min.iter().all(|v| v.is_finite()) {
        return ([0.0; 3], [0.3, 1.8, 0.3]);
    }
    let center = [0, 1, 2].map(|axis| 0.5 * (min[axis] + max[axis]));
    let extent = [0, 1, 2].map(|axis| 0.5 * (max[axis] - min[axis]).max(0.05));
    (center, extent)
}

/// Body-plan identity as a free process: plan bounds become the support
/// transform extent, so form/identity travels the same record as actors.
pub fn body_plan_process(
    id: u32,
    plan: &BodyPlan,
    position: [f32; 3],
    yaw: f32,
    material: u16,
) -> ProcessRecord {
    let (center, extent) = body_plan_bounds(plan);
    let anchor_world = [
        position[0] + center[0],
        position[1] + center[1],
        position[2] + center[2],
    ];
    let detail = ObjectDetail {
        anchor_world: Some(anchor_world),
        orientation: Some([0.0, yaw, 0.0]),
        extent_world: Some(extent),
        depth: None,
        relief: None,
        attachment: ObjectAttachment::Free,
        temporal: TemporalMode::Static,
        lifetime_s: None,
        cadence_hz: None,
        observer_attached: false,
        silhouette: None,
    };
    runtime_process(
        id,
        0,
        0,
        [0.5, 0.5],
        [extent[0], extent[1]],
        material,
        detail,
        ProvenanceRecord::inferred_closure(0),
        1.0,
        None,
    )
}

pub fn observer_provenance_placeholder() -> ProvenanceRecord {
    observed_evidence_provenance()
}

#[cfg(test)]
mod tests {
    use super::*;
    use rheo_dzog::implicate::{BiomeObject, SeedBiome};
    use rheo_dzog::observed_world::{
        MaterialAppearance, MaterialMergePolicy, OBSERVED_WORLD_SCHEMA, ObservedFeature,
        ObservedMaterial, ObservedRegion, RegionSupport, SupportSpace,
    };

    fn clock() -> ProcessClock {
        ProcessClock::new(0.0, 30.0, 0).unwrap()
    }

    fn object(
        attachment: ObjectAttachment,
        temporal: TemporalMode,
        observer_attached: bool,
        provenance: ProvenanceRecord,
    ) -> BiomeObject {
        BiomeObject {
            region: 0,
            support: 0,
            material: 0,
            anchor: [0.5, 0.5],
            half_extent: [0.1, 0.2],
            emission: 0.0,
            weight: 0.5,
            support_count: 4,
            confidence: 0.8,
            anchor_world: Some([1.0, 0.5, 2.0]),
            orientation: Some([0.0, 0.25, 0.0]),
            extent_world: Some([0.2, 0.4, 0.1]),
            depth: Some(1.0),
            relief: Some(0.2),
            attachment,
            temporal,
            lifetime_s: None,
            cadence_hz: Some(2.0),
            observer_attached,
            silhouette: None,
            provenance,
        }
    }

    fn biome_samples() -> SeedBiome {
        SeedBiome {
            source_digest: [0u8; 32],
            observer_digest: [1u8; 32],
            regions: Vec::new(),
            contacts: Vec::new(),
            motors: Vec::new(),
            world_merge: None,
            frame: None,
            objects: vec![
                object(
                    ObjectAttachment::Surface,
                    TemporalMode::Animated,
                    false,
                    observed_evidence_provenance(),
                ),
                object(
                    ObjectAttachment::CameraViewport,
                    TemporalMode::ObserverAttached,
                    true,
                    ProvenanceRecord::new(Origin::Observed, ProducerRelation::ObserverViewport, 0),
                ),
                object(
                    ObjectAttachment::Free,
                    TemporalMode::Moving,
                    false,
                    ProvenanceRecord::inferred_closure(0),
                ),
            ],
        }
    }

    fn observed_world_samples() -> ObservedWorld {
        let detail = |attachment, temporal, observer_attached| ObjectDetail {
            anchor_world: Some([0.5, 1.0, 1.5]),
            orientation: Some([0.0, 0.0, 0.0]),
            extent_world: Some([0.2, 0.4, 0.1]),
            depth: Some(1.0),
            relief: Some(0.1),
            attachment,
            temporal,
            lifetime_s: Some([0.0, 10.0]),
            cadence_hz: Some(2.0),
            observer_attached,
            silhouette: None,
        };
        let feature = |attachment, temporal, observer_attached, provenance| ObservedFeature {
            region: 0,
            support: 0,
            material: 0,
            anchor: [0.5, 0.5],
            half_extent: [0.1, 0.2],
            emission: 0.0,
            weight: 0.5,
            support_count: 4,
            confidence: 0.8,
            provenance,
            object: Some(detail(attachment, temporal, observer_attached)),
            track: None,
        };
        ObservedWorld {
            schema: OBSERVED_WORLD_SCHEMA.into(),
            frame_count: 0,
            valid_frames: 0,
            unknown_frames: 0,
            unknown_fraction: 0.0,
            dropped_frames: [0; 4],
            chronology: Vec::new(),
            regions: vec![ObservedRegion {
                id: 0,
                materials: [0; 4],
                forms: [0; 4],
                wall_form: 0,
                weight: 1.0,
                support_count: 1,
                confidence: 1.0,
                extent: [1.0, 1.0, 1.0],
                aspect: 1.0,
                openness: 0.0,
                ceiling_openness: 0.0,
                aperture: 0.0,
                portal_width: 0.0,
                light: [0.0, 0.0],
                features_by_support: [2, 1, 0],
                max_feature_emission: 0.0,
                contact: [u16::MAX; 4],
                contact_weights: [0.0; 4],
                support: Some(RegionSupport {
                    support_space: SupportSpace::default(),
                    surface_patches: Vec::new(),
                    support_materials: [0, 0, 0],
                    feature_refs: vec![0, 1, 2],
                    floor_level: None,
                    ceiling_level: None,
                    sky_openness: 0.0,
                    portal: None,
                    plane_family: [0.0, 0.0, 1.0],
                    provenance: observed_evidence_provenance(),
                }),
            }],
            materials: vec![ObservedMaterial {
                albedo: [0.5, 0.5, 0.5],
                roughness: 0.8,
                form: 0,
                weight: 1.0,
                support_count: 4,
                merged_from: 0,
                appearance: Some(MaterialAppearance {
                    metallic: 0.0,
                    emission: 0.0,
                    spatial_form: Default::default(),
                    coverage: 1.0,
                    confidence: 0.8,
                    provenance: observed_evidence_provenance(),
                    appearance: rheo_dzog::observed_world::AppearanceRecord::observed_reflectance(
                        1.0, 0,
                    ),
                    prior_spatial_form: None,
                    order: Default::default(),
                }),
            }],
            features: vec![
                feature(
                    ObjectAttachment::Surface,
                    TemporalMode::Animated,
                    false,
                    observed_evidence_provenance(),
                ),
                feature(
                    ObjectAttachment::CameraViewport,
                    TemporalMode::ObserverAttached,
                    true,
                    ProvenanceRecord::new(Origin::Observed, ProducerRelation::ObserverViewport, 0),
                ),
                feature(
                    ObjectAttachment::Free,
                    TemporalMode::Moving,
                    false,
                    ProvenanceRecord::inferred_closure(0),
                ),
            ],
            contacts: Vec::new(),
            merge_policy: MaterialMergePolicy {
                budget: rheo_dzog::implicate::MAX_SEED_MATERIALS,
                requested: 1,
                retained: 1,
                merged: 0,
                strategy: "exact".into(),
            },
            provenance: Origin::Observed,
            residual: None,
        }
    }

    #[test]
    fn builds_from_observed_world_or_seed_biome_with_separated_counts() {
        let observed = ProcessTimeline::from_observed_world(&observed_world_samples(), clock()).unwrap();
        let summary = observed.summary();
        assert_eq!(summary.world, 1);
        assert_eq!(summary.observer_attached, 1);
        assert_eq!(summary.free, 1);
        assert_eq!(summary.total, 3);
        assert_eq!(observed.source, ProcessSource::ObservedWorld);

        let seed = ImplicateSeed::new(
            0.25,
            rheo_dzog::implicate::SeedBounds::new([-1.0; 3], [1.0; 3]).unwrap(),
            1,
            [0u8; 32],
        )
        .unwrap();
        let biome = biome_samples();
        let mut seed = seed;
        seed.biome = Some(biome);
        let timeline = ProcessTimeline::from_runtime(None, Some(&seed), clock()).unwrap();
        assert_eq!(timeline.source, ProcessSource::SeedBiome);
        assert_eq!(timeline.summary().world, 1);
        assert_eq!(timeline.summary().observer_attached, 1);
        assert_eq!(timeline.summary().free, 1);
        assert_eq!(
            timeline.manifest_json()["observer_attached"].as_u64(),
            Some(1)
        );
        assert_eq!(timeline.trace_fields()["world"].as_u64(), Some(1));

        let world = observed_world_samples();
        let from_both = ProcessTimeline::from_runtime(Some(&world), Some(&seed), clock()).unwrap();
        assert_eq!(from_both.source, ProcessSource::ObservedWorld);
        assert_eq!(from_both.summary(), observed.summary());
        let empty = ProcessTimeline::from_runtime(None, None, clock()).unwrap();
        assert_eq!(empty.source, ProcessSource::Empty);
        assert_eq!(empty.summary().total, 0);
    }

    #[test]
    fn timeline_is_deterministic_and_replays_on_one_clock() {
        let world = observed_world_samples();
        let a = ProcessTimeline::from_observed_world(&world, clock()).unwrap();
        let b = ProcessTimeline::from_observed_world(&world, clock()).unwrap();
        assert_eq!(a, b);
        for time_s in [0.0f64, 0.25, 1.0, 3.5] {
            let replay_a = a.replay_at(time_s).unwrap();
            let replay_b = b.replay_at(time_s).unwrap();
            assert_eq!(replay_a, replay_b);
            for (left, right) in replay_a.iter().zip(&replay_b) {
                assert_eq!(left.1.phase.to_bits(), right.1.phase.to_bits());
                assert_eq!(left.1.alpha.to_bits(), right.1.alpha.to_bits());
                assert_eq!(
                    left.1.offset.map(f32::to_bits),
                    right.1.offset.map(f32::to_bits)
                );
            }
        }
        let early = a.replay_at(0.0).unwrap();
        let later = a.replay_at(0.3).unwrap();
        assert_ne!(early, later);
        // Observer-attached stays fixed to the current clock: visible, zero
        // offset, full base alpha at every time.
        let observer_id = a.observer_processes().next().unwrap().id;
        for states in [&early, &later] {
            let (_, state) = states
                .iter()
                .find(|(id, _)| *id == observer_id)
                .unwrap();
            assert!(state.visible);
            assert_eq!(state.alpha, 1.0);
            assert_eq!(state.offset, [0.0; 3]);
        }
        // Stepping the shared frame clock matches replay at the clock's time.
        let mut timeline = a.clone();
        let mut frame = FrameClock::new(30.0);
        for _ in 0..30 {
            frame.advance();
            timeline.sync_frame_clock(&frame).unwrap();
        }
        let direct = a.replay_at(f64::from(frame.time())).unwrap();
        assert_eq!(timeline.sample(), direct);
    }

    #[test]
    fn observer_and_actor_layers_cannot_leak_into_world_geometry() {
        let base = ProcessTimeline::from_observed_world(&observed_world_samples(), clock()).unwrap();
        let world_digest = base.world_digest().unwrap();
        let world_ids: Vec<u32> = base.world_processes().map(|p| p.id).collect();
        assert_eq!(world_ids.len(), 1);
        assert!(base.world_processes().all(|process| process.is_world_geometry()));
        assert!(base.world_processes().all(|process| !process.is_observer_attached()));

        let mut with_layers = base.clone();
        let id = with_layers.next_id();
        let session_actor = SessionActor {
            position: [0.0, 0.0, 0.0],
            yaw: 0.0,
            radius: 0.3,
            distance: 0.0,
            speed: 0.0,
        };
        let hud = hud_process(id, &HudStyle::default(), 640, 360, 0);
        let view = viewmodel_process(id + 1, &session_actor, &crate::play::default_weapons()[0], 0);
        let actor = actor_process(id + 2, &session_actor, 0, 1);
        let body = body_plan_process(id + 3, &crate::body::humanoid_plan(crate::body::HumanoidBuild::guard()), [0.0; 3], 0.0, 0);
        with_layers.ingest(hud).unwrap();
        with_layers.ingest(view).unwrap();
        with_layers.ingest(actor).unwrap();
        with_layers.ingest(body).unwrap();
        assert_eq!(with_layers.world_digest().unwrap(), world_digest);
        let summary = with_layers.summary();
        assert_eq!(summary.world, 1);
        assert_eq!(summary.observer_attached, 3);
        assert_eq!(summary.free, 3);
        let manifest = with_layers.manifest_json();
        assert_eq!(manifest["world"].as_u64(), Some(1));
        assert_eq!(manifest["observer_attached"].as_u64(), Some(3));
        assert_eq!(manifest["free"].as_u64(), Some(3));
        assert_eq!(manifest["world_digest"].as_str(), Some(world_digest.as_str()));
        let trace = with_layers.trace_fields();
        assert_eq!(trace["process_schema"].as_str(), Some(PROCESS_SCHEMA));
        assert_eq!(trace["observer_attached"].as_u64(), Some(3));
    }

    #[test]
    fn branch_restore_and_rebase_return_are_bit_exact() {
        let world = observed_world_samples();
        let mut timeline = ProcessTimeline::from_observed_world(&world, clock()).unwrap();
        let mut frame = FrameClock::new(30.0);
        for _ in 0..12 {
            frame.advance();
            timeline.sync_frame_clock(&frame).unwrap();
        }
        let branch = timeline.branch().unwrap();
        let bytes = branch.encode().unwrap();
        let decoded = ProcessBranch::decode(&bytes).unwrap();
        let states = timeline.sample();
        let manifest = timeline.manifest_json();

        for _ in 0..40 {
            frame.advance();
        }
        timeline.sync_frame_clock(&frame).unwrap();
        timeline.rebase_frame_clock(&frame).unwrap();
        assert!(timeline.set.clock.epoch > branch.clock.epoch);
        // Return to the branched time on the one clock: derived states are
        // bit-exact; the clock/epoch is restored by the branch snapshot.
        let mut returned = timeline.clone();
        frame.advance();
        returned.sync_frame_clock(&frame).unwrap();
        let return_states = timeline.replay_at(branch.clock.time_s).unwrap();
        assert_eq!(return_states, states);
        return_states
            .iter()
            .zip(&states)
            .for_each(|(a, b)| assert_eq!(a.1.phase.to_bits(), b.1.phase.to_bits()));

        timeline.restore(&decoded).unwrap();
        assert_eq!(timeline.sample(), states);
        assert_eq!(timeline.set.clock, branch.clock);
        assert_eq!(timeline.manifest_json(), manifest);
        assert_eq!(timeline.branch().unwrap().encode().unwrap(), bytes);
    }

    #[test]
    fn observed_tracks_interpolate_deterministically_on_the_one_clock() {
        use rheo_dzog::observed_world::{ProcessTrack, TrackSample};
        let world = observed_world_samples();
        let mut timeline = ProcessTimeline::from_observed_world(&world, clock()).unwrap();
        let free_index = timeline
            .set
            .processes
            .iter()
            .position(|process| !process.is_world_geometry() && !process.is_observer_attached())
            .unwrap();
        let sample = |frame: usize, anchor: [f32; 2], scale: [f32; 2]| TrackSample {
            frame,
            bbox: [anchor[0] - 0.1, anchor[1] - 0.1, anchor[0] + 0.1, anchor[1] + 0.1],
            anchor,
            scale,
            silhouette_fill: 0.5,
            area_share: 0.1,
        };
        timeline.set.processes[free_index].track = Some(ProcessTrack {
            samples: vec![
                sample(0, [0.0, 0.0], [0.1, 0.1]),
                sample(10, [1.0, 2.0], [0.3, 0.5]),
                sample(20, [2.0, 4.0], [0.5, 0.9]),
            ],
            trajectory: Default::default(),
            iou_confidence: 0.9,
            events: Vec::new(),
        });
        timeline.set.validate().unwrap();
        let frame_hz = timeline.set.clock.frame_hz;
        let at_half = timeline.replay_tracks_at(5.0 / frame_hz).unwrap();
        let at_mid = timeline.replay_tracks_at(10.0 / frame_hz).unwrap();
        let at_three_quarters = timeline.replay_tracks_at(15.0 / frame_hz).unwrap();
        let track = |states: &[(u32, ProcessState, Option<InterpolatedTrack>)]| {
            states[free_index].2.unwrap()
        };
        let half = track(&at_half);
        assert!((half.anchor[0] - 0.5).abs() < 1.0e-6);
        assert!((half.anchor[1] - 1.0).abs() < 1.0e-6);
        let mid = track(&at_mid);
        assert_eq!(mid.anchor, [1.0, 2.0]);
        assert_eq!(mid.scale, [0.3, 0.5]);
        let three_quarters = track(&at_three_quarters);
        assert!((three_quarters.anchor[0] - 1.5).abs() < 1.0e-6);
        assert!((three_quarters.anchor[1] - 3.0).abs() < 1.0e-6);
        // Repeated replay is bit-identical.
        let repeat = timeline.replay_tracks_at(15.0 / frame_hz).unwrap();
        assert_eq!(repeat, at_three_quarters);
        // Track metadata appears in the additive manifest/trace schema.
        let manifest = timeline.manifest_json();
        assert_eq!(manifest["tracks"].as_u64(), Some(1));
        assert_eq!(manifest["track_samples"].as_u64(), Some(3));
        assert_eq!(manifest["track_events"].as_u64(), Some(0));
        assert_eq!(timeline.trace_fields()["tracks"].as_u64(), Some(1));
    }

    #[test]
    fn runtime_layers_share_one_process_normal_form() {
        let actor = SessionActor {
            position: [0.0, 0.0, 0.0],
            yaw: 0.0,
            radius: 0.3,
            distance: 0.0,
            speed: 0.0,
        };
        let spec = crate::play::default_weapons()[0].clone();
        let plan = crate::body::humanoid_plan(crate::body::HumanoidBuild::guard());
        let item = Interactable {
            position: [0.2, 0.0, -1.0],
            radius: 1.2,
            action: crate::play::ActionKind::Pickup,
            state: 0,
            span: 0.0,
        };
        let board = Billboard {
            position: [1.0, 1.0, 2.0],
            up: [0.0, 1.0, 0.0],
            height: 0.5,
            width: 0.4,
            rgba: vec![255; 4],
            width_px: 1,
            height_px: 1,
            provenance: "observed-crop/inferred-support".into(),
        };
        let records = vec![
            hud_process(1, &HudStyle::default(), 320, 180, 0),
            viewmodel_process(2, &actor, &spec, 0),
            actor_process(3, &actor, 0, 1),
            body_plan_process(4, &plan, actor.position, actor.yaw, 0),
            interactable_process(5, &item, 0),
            billboard_process(6, &board, 0),
        ];
        for record in &records {
            record.validate().unwrap();
            assert!(record.support_transform.translation.iter().all(|v| v.is_finite()));
            assert!(record.support_transform.scale.iter().all(|v| *v >= 0.0));
        }
        assert!(records[0].is_observer_attached());
        assert_eq!(records[0].composition, CompositionRelation::Blend);
        assert!(records[1].is_observer_attached());
        assert_eq!(records[1].composition, CompositionRelation::Blend);
        assert!(!records[2].is_observer_attached());
        assert!(!records[2].is_world_geometry());
        assert!(!records[3].is_observer_attached());
        assert!(!records[3].is_world_geometry());
        assert!(records[4].is_world_geometry());
        assert!(records[5].is_world_geometry());
        let timeline = ProcessTimeline::from_observed_world(&observed_world_samples(), clock()).unwrap();
        let mut merged = timeline.clone();
        let base = merged.next_id();
        for (index, mut record) in records.into_iter().enumerate() {
            record.id = base + index as u32;
            merged.ingest(record).unwrap();
        }
        merged.set.validate().unwrap();
        assert_eq!(merged.summary().world, 3);
        assert_eq!(merged.summary().observer_attached, 3);
        assert_eq!(merged.summary().free, 3);
        let branch = merged.branch().unwrap();
        let bytes = branch.encode().unwrap();
        let restored = ProcessBranch::decode(&bytes).unwrap();
        merged.restore(&restored).unwrap();
        merged.set.validate().unwrap();
    }
}
