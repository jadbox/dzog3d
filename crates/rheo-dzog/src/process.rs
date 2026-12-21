//! One process normal form (`rheo-process/1`) and the one process clock (F3.3).
//!
//! Observed/inferred objects, free actors and observer-attached HUD/viewmodel
//! processes share one record. Composition is data — support transform, alpha,
//! composition relation, attachment and provenance — never a renderer branch on
//! actor/HUD/weapon type. Phases and offsets derive from the one master clock
//! and the record's (anchor, cadence, seed); there are no per-object timers.

use serde::{Deserialize, Serialize};

use crate::implicate::{BiomeObject, ImplicateSeed, SeedBiome, SeedMaterial};
use crate::observed_world::{
    ObjectAttachment, ObjectDetail, ObservedFeature, ObservedWorld, ProcessTrack, TemporalMode,
};
use crate::provenance::{Origin, ProducerRelation, ProvenanceRecord};
use crate::surface_form::SurfaceForm;

/// Schema string carried by serialized process sets/branches.
pub const PROCESS_SCHEMA: &str = "rheo-process/1";
/// Upper bound on one process set (aligned with the observed feature bound).
pub const MAX_PROCESSES: usize = 1024;
/// Lower bound of the animated alpha envelope (derived from phase, no timers).
pub const ANIMATED_ALPHA_FLOOR: f32 = 0.75;

fn unit_alpha() -> f32 {
    1.0
}

fn unit_scale() -> [f32; 3] {
    [1.0, 1.0, 1.0]
}

/// How a process composes with the support behind it. An explicit relation,
/// derived from attachment/provenance at conversion time and carried as data.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum CompositionRelation {
    /// Writes depth and color over the support.
    #[default]
    Opaque,
    /// Alpha-tested cutout.
    Cutout,
    /// Alpha-blended overlay (observer-attached HUD/viewmodel default).
    Blend,
    /// Additive emissive overlay.
    Additive,
}

/// Support-local to support-world transform of a process. Reuses the observed
/// `ObjectDetail` anchor/orientation/extent fields; missing metric evidence
/// stays at the support anchor with the 2D half-extent as local scale.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SupportTransform {
    #[serde(default)]
    pub translation: [f32; 3],
    #[serde(default)]
    pub orientation: [f32; 3],
    #[serde(default = "unit_scale")]
    pub scale: [f32; 3],
}

impl Default for SupportTransform {
    fn default() -> Self {
        Self {
            translation: [0.0; 3],
            orientation: [0.0; 3],
            scale: unit_scale(),
        }
    }
}

impl SupportTransform {
    pub fn validate(&self) -> Result<(), String> {
        if self
            .translation
            .iter()
            .chain(self.orientation.iter())
            .any(|v| !v.is_finite())
            || self
                .scale
                .iter()
                .any(|v| !v.is_finite() || *v < 0.0)
        {
            return Err("process support transform is invalid".into());
        }
        Ok(())
    }
}

/// One process normal form covering observed/inferred objects, free actors and
/// observer-attached HUD/viewmodel layers.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ProcessRecord {
    pub id: u32,
    /// Owning support region (observer processes keep the captured region, or 0).
    pub region: u16,
    /// 0 floor, 1 wall, 2 ceiling.
    pub support: u16,
    /// Normalised support-local anchor `[across, vertical]`.
    #[serde(default)]
    pub anchor: [f32; 2],
    /// Normalised support-local half extent `[across, vertical]`.
    #[serde(default)]
    pub half_extent: [f32; 2],
    #[serde(default)]
    pub anchor_world: Option<[f32; 3]>,
    #[serde(default)]
    pub orientation: Option<[f32; 3]>,
    #[serde(default)]
    pub extent_world: Option<[f32; 3]>,
    /// Vertical half extent when `extent_world` exists (`extent_world[1]`).
    #[serde(default)]
    pub height: Option<f32>,
    #[serde(default)]
    pub depth: Option<f32>,
    #[serde(default)]
    pub relief: Option<f32>,
    /// Material index in the owning observed/seed material table.
    pub material: u16,
    /// Material/form reference (form id).
    #[serde(default)]
    pub form: u32,
    #[serde(default)]
    pub emission: f32,
    /// Optional direct compiled surface-form reference.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surface_form: Option<SurfaceForm>,
    #[serde(default)]
    pub attachment: ObjectAttachment,
    #[serde(default)]
    pub temporal: TemporalMode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lifetime_s: Option<[f32; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cadence_hz: Option<f32>,
    #[serde(default)]
    pub observer_attached: bool,
    pub provenance: ProvenanceRecord,
    /// Base composition alpha in `[0, 1]`; state modulation is clock-derived.
    #[serde(default = "unit_alpha")]
    pub alpha: f32,
    #[serde(default)]
    pub composition: CompositionRelation,
    #[serde(default)]
    pub support_transform: SupportTransform,
    /// Observed novelty/weight and support evidence.
    #[serde(default)]
    pub weight: f32,
    #[serde(default)]
    pub support_count: u32,
    #[serde(default)]
    pub confidence: f32,
    /// Stable phase seed derived deterministically from id/anchor/provenance.
    #[serde(default)]
    pub seed: u32,
    /// Measured actor/process track evidence (observer/free processes only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub track: Option<ProcessTrack>,
}

fn fnv_bytes(hash: &mut u64, bytes: &[u8]) {
    for &byte in bytes {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(0x100_0000_01b3);
    }
}

fn process_seed(
    id: u32,
    region: u16,
    support: u16,
    material: u16,
    form: u32,
    anchor: [f32; 2],
    provenance: ProvenanceRecord,
) -> u32 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    crate::fnv::fnv_u64(&mut hash, u64::from(id));
    crate::fnv::fnv_u64(&mut hash, u64::from(region));
    crate::fnv::fnv_u64(&mut hash, u64::from(support));
    crate::fnv::fnv_u64(&mut hash, u64::from(material));
    crate::fnv::fnv_u64(&mut hash, u64::from(form));
    crate::fnv::fnv_f32(&mut hash, anchor[0]);
    crate::fnv::fnv_f32(&mut hash, anchor[1]);
    fnv_bytes(&mut hash, provenance.origin.label().as_bytes());
    fnv_bytes(&mut hash, provenance.producer.label().as_bytes());
    crate::fnv::fnv_u64(&mut hash, u64::from(provenance.generation));
    (hash & 0xffff_ffff) as u32
}

fn normalize_observer_attached(
    attachment: ObjectAttachment,
    temporal: TemporalMode,
    flag: bool,
) -> bool {
    flag || temporal == TemporalMode::ObserverAttached
        || matches!(
            attachment,
            ObjectAttachment::CameraViewport
                | ObjectAttachment::CameraHeld
                | ObjectAttachment::Observer
        )
}

fn default_composition(
    attachment: ObjectAttachment,
    observer_attached: bool,
) -> CompositionRelation {
    if observer_attached
        || matches!(
            attachment,
            ObjectAttachment::CameraViewport
                | ObjectAttachment::CameraHeld
                | ObjectAttachment::Observer
        )
    {
        CompositionRelation::Blend
    } else {
        CompositionRelation::Opaque
    }
}

impl ProcessRecord {
    /// Deterministic conversion from one recorded object detail plus its
    /// support/identity context. Used by all other constructors.
    pub fn from_object_detail(
        id: u32,
        region: u16,
        support: u16,
        material: u16,
        anchor: [f32; 2],
        half_extent: [f32; 2],
        emission: f32,
        provenance: ProvenanceRecord,
        detail: &ObjectDetail,
    ) -> Self {
        let mut record = Self {
            id,
            region,
            support,
            anchor,
            half_extent,
            anchor_world: None,
            orientation: None,
            extent_world: None,
            height: None,
            depth: None,
            relief: None,
            material,
            form: 0,
            emission,
            surface_form: None,
            attachment: detail.attachment,
            temporal: detail.temporal,
            lifetime_s: detail.lifetime_s,
            cadence_hz: detail.cadence_hz,
            observer_attached: false,
            provenance,
            alpha: 1.0,
            composition: CompositionRelation::Opaque,
            support_transform: SupportTransform::default(),
            weight: 0.0,
            support_count: 0,
            confidence: 1.0,
            seed: 0,
            track: None,
        };
        record.apply_object_detail(detail);
        record.seed = process_seed(
            id,
            region,
            support,
            material,
            record.form,
            anchor,
            provenance,
        );
        record
    }

    /// Deterministic conversion from an observed feature/object p-set.
    pub fn from_observed_feature(id: u32, feature: &ObservedFeature) -> Self {
        let detail = feature.object.unwrap_or_default();
        let mut record = Self::from_object_detail(
            id,
            feature.region,
            feature.support,
            feature.material,
            feature.anchor,
            feature.half_extent,
            feature.emission,
            feature.provenance,
            &detail,
        );
        record.weight = feature.weight;
        record.support_count = feature.support_count;
        record.confidence = feature.confidence;
        record.track = feature.track.clone();
        record
    }

    /// Deterministic conversion from a preserved biome object p-set.
    pub fn from_biome_object(id: u32, object: &BiomeObject) -> Self {
        let detail = ObjectDetail {
            anchor_world: object.anchor_world,
            orientation: object.orientation,
            extent_world: object.extent_world,
            depth: object.depth,
            relief: object.relief,
            attachment: object.attachment,
            temporal: object.temporal,
            lifetime_s: object.lifetime_s,
            cadence_hz: object.cadence_hz,
            observer_attached: object.observer_attached,
            silhouette: None,
        };
        let mut record = Self::from_object_detail(
            id,
            object.region,
            object.support,
            object.material,
            object.anchor,
            object.half_extent,
            object.emission,
            object.provenance,
            &detail,
        );
        record.weight = object.weight;
        record.support_count = object.support_count;
        record.confidence = object.confidence;
        record
    }

    /// Copy one `ObjectDetail` into this record, deriving the explicit
    /// support transform and composition relation.
    pub fn apply_object_detail(&mut self, detail: &ObjectDetail) {
        self.anchor_world = detail.anchor_world;
        self.orientation = detail.orientation;
        self.extent_world = detail.extent_world;
        self.height = detail.extent_world.map(|extent| extent[1]);
        self.depth = detail.depth;
        self.relief = detail.relief;
        self.attachment = detail.attachment;
        self.temporal = detail.temporal;
        self.lifetime_s = detail.lifetime_s;
        self.cadence_hz = detail.cadence_hz;
        self.observer_attached = normalize_observer_attached(
            detail.attachment,
            detail.temporal,
            detail.observer_attached,
        );
        self.composition = default_composition(self.attachment, self.observer_attached);
        let translation = detail
            .anchor_world
            .unwrap_or([self.anchor[0], self.anchor[1], 0.0]);
        let orientation = detail.orientation.unwrap_or([0.0; 3]);
        let scale = detail.extent_world.unwrap_or([
            self.half_extent[0],
            self.half_extent[1],
            self.height.unwrap_or(0.0),
        ]);
        self.support_transform = SupportTransform {
            translation,
            orientation,
            scale,
        };
    }

    /// Attach the material form id, keeping the phase seed deterministic.
    pub fn with_form(mut self, form: u32) -> Self {
        self.form = form;
        self.seed = process_seed(
            self.id,
            self.region,
            self.support,
            self.material,
            self.form,
            self.anchor,
            self.provenance,
        );
        self
    }

    /// Attach a compiled `SurfaceForm` reference (material/form/emission).
    pub fn with_surface_form(mut self, surface_form: SurfaceForm) -> Self {
        self.form = surface_form.form;
        self.surface_form = Some(surface_form);
        self.seed = process_seed(
            self.id,
            self.region,
            self.support,
            self.material,
            self.form,
            self.anchor,
            self.provenance,
        );
        self
    }

    /// Whether this process may enter world surfaces/seed/GI. Observer and
    /// free actor processes never do.
    pub fn is_world_geometry(&self) -> bool {
        !self.observer_attached && self.attachment == ObjectAttachment::Surface
    }

    pub fn is_observer_attached(&self) -> bool {
        self.observer_attached
            || matches!(
                self.attachment,
                ObjectAttachment::CameraViewport
                    | ObjectAttachment::CameraHeld
                    | ObjectAttachment::Observer
            )
            || self.temporal == TemporalMode::ObserverAttached
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.support > 2 {
            return Err("process support is not floor/wall/ceiling".into());
        }
        if self.anchor.iter().chain(self.half_extent.iter()).any(|v| !v.is_finite())
            || self.half_extent.iter().any(|v| *v < 0.0)
            || self
                .anchor_world
                .is_some_and(|a| a.iter().any(|v| !v.is_finite()))
            || self
                .orientation
                .is_some_and(|o| o.iter().any(|v| !v.is_finite()))
            || self
                .extent_world
                .is_some_and(|e| e.iter().any(|v| !v.is_finite() || *v < 0.0))
            || self.height.is_some_and(|v| !v.is_finite() || v < 0.0)
            || self.depth.is_some_and(|v| !v.is_finite() || v < 0.0)
            || self.relief.is_some_and(|v| !v.is_finite() || v < 0.0)
            || !self.emission.is_finite()
            || self.emission < 0.0
            || self
                .lifetime_s
                .is_some_and(|l| l.iter().any(|v| !v.is_finite()) || l[1] < l[0])
            || self.cadence_hz.is_some_and(|v| !v.is_finite() || v < 0.0)
            || !self.weight.is_finite()
            || self.weight < 0.0
            || !self.confidence.is_finite()
            || !(0.0..=1.0).contains(&self.confidence)
            || !self.alpha.is_finite()
            || !(0.0..=1.0).contains(&self.alpha)
        {
            return Err("process record fields are invalid".into());
        }
        if let Err(error) = self.provenance.validate() {
            // Observer viewport/held support is measured observer evidence: an
            // observed origin with the observer producer is lawful only on an
            // observer-attached process.
            let observer_producer = matches!(
                self.provenance.producer,
                ProducerRelation::ObserverViewport | ProducerRelation::ObserverHeld
            );
            if !(self.observer_attached
                && observer_producer
                && self.provenance.origin == Origin::Observed)
            {
                return Err(error);
            }
        }
        if let Some(surface_form) = &self.surface_form {
            surface_form.validate()?;
            if surface_form.form != self.form {
                return Err("process surface form disagrees with form reference".into());
            }
        }
        if matches!(
            self.attachment,
            ObjectAttachment::CameraViewport
                | ObjectAttachment::CameraHeld
                | ObjectAttachment::Observer
        ) && !self.observer_attached
        {
            return Err("observer attachment requires observer_attached flag".into());
        }
        if self.temporal == TemporalMode::ObserverAttached && !self.observer_attached {
            return Err("observer-attached temporal mode requires observer_attached".into());
        }
        if let Some(track) = &self.track {
            track.validate()?;
            if !crate::observed_world::process_provenance_allowed(
                &self.provenance,
                self.observer_attached,
            ) {
                return Err("process track provenance is invalid".into());
            }
            if track.events.iter().any(|event| {
                !crate::observed_world::process_provenance_allowed(
                    &event.provenance,
                    self.observer_attached,
                )
            }) {
                return Err("process track event provenance is invalid".into());
            }
        }
        self.support_transform.validate()?;
        Ok(())
    }

    /// Validate plus region/material index bounds against an owning world.
    pub fn validate_in(&self, regions: usize, materials: usize) -> Result<(), String> {
        self.validate()?;
        if self.region as usize >= regions {
            return Err("process region is outside the observed world".into());
        }
        if self.material as usize >= materials {
            return Err("process material is outside the observed world".into());
        }
        Ok(())
    }
}

/// Derived state of one process at the current clock. No per-object state is
/// stored; this is recomputed purely from the process record and clock.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ProcessState {
    pub visible: bool,
    /// Cycle phase in `[0, 1)` (0 for static processes).
    pub phase: f32,
    pub alpha: f32,
    /// Support-local excursion (moving processes); zero otherwise.
    pub offset: [f32; 3],
}

/// The one process clock: master time, cadence and discontinuity epoch. All
/// phases/alphas/offsets derive from this clock; rebasing increments `epoch`
/// and re-derives every process purely from the new time (no drift).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ProcessClock {
    /// Master source/playback time in seconds.
    pub time_s: f64,
    /// Frame cadence in Hz (source cadence or runtime tick cadence).
    pub frame_hz: f64,
    /// Discontinuity epoch: increments on rebase/seek/return.
    pub epoch: u64,
}

impl ProcessClock {
    pub fn new(time_s: f64, frame_hz: f64, epoch: u64) -> Result<Self, String> {
        let clock = Self {
            time_s,
            frame_hz,
            epoch,
        };
        clock.validate()?;
        Ok(clock)
    }

    pub fn at_zero(frame_hz: f64) -> Result<Self, String> {
        Self::new(0.0, frame_hz, 0)
    }

    pub fn validate(&self) -> Result<(), String> {
        if !self.time_s.is_finite() || self.time_s < 0.0 {
            return Err("process clock time is invalid".into());
        }
        if !self.frame_hz.is_finite() || self.frame_hz <= 0.0 {
            return Err("process clock frame cadence is invalid".into());
        }
        Ok(())
    }

    pub fn frame_index(&self) -> u64 {
        (self.time_s * self.frame_hz).max(0.0).floor() as u64
    }

    pub fn advance(&mut self, dt_s: f64) -> Result<(), String> {
        self.validate()?;
        if !dt_s.is_finite() || dt_s < 0.0 {
            return Err("process clock advance is invalid".into());
        }
        self.time_s += dt_s;
        Ok(())
    }

    pub fn advance_frame(&mut self) -> Result<(), String> {
        self.validate()?;
        let dt = 1.0 / self.frame_hz;
        self.advance(dt)
    }

    /// Rebase to a new master time. `epoch` increments; derived phases/states
    /// are pure functions of the new time (no per-object timer carries over).
    pub fn rebase(&mut self, time_s: f64) -> Result<(), String> {
        self.validate()?;
        if !time_s.is_finite() || time_s < 0.0 {
            return Err("process clock rebase time is invalid".into());
        }
        self.time_s = time_s;
        self.epoch = self.epoch.wrapping_add(1);
        Ok(())
    }

    /// Mark a discontinuity without changing the current time.
    pub fn advance_epoch(&mut self) {
        self.epoch = self.epoch.wrapping_add(1);
    }

    fn cadence_of(&self, process: &ProcessRecord) -> f64 {
        process
            .cadence_hz
            .filter(|value| value.is_finite() && *value > 0.0)
            .map(f64::from)
            .unwrap_or(self.frame_hz)
    }

    /// Deterministic cycle phase in `[0, 1)` derived from seed, anchor and
    /// cadence on the one clock. Static processes hold phase 0.
    pub fn phase_at(&self, process: &ProcessRecord) -> f32 {
        if process.temporal == TemporalMode::Static {
            return 0.0;
        }
        let seed_unit = f64::from(process.seed) / 4_294_967_296.0;
        let anchor_bias =
            (f64::from(process.anchor[0]) + f64::from(process.anchor[1])).rem_euclid(1.0);
        let cycles = self.time_s * self.cadence_of(process);
        let phase = ((seed_unit + anchor_bias + cycles).rem_euclid(1.0)) as f32;
        if phase >= 1.0 || !phase.is_finite() {
            0.0
        } else {
            phase
        }
    }

    /// Deterministic state at master time. Lifetime windows gate world
    /// processes; observer-attached processes stay fixed to the current clock
    /// (always visible, phase derived at current time, zero offset).
    pub fn state_at(&self, process: &ProcessRecord) -> ProcessState {
        let phase = self.phase_at(process);
        let in_window = match process.lifetime_s {
            Some([start, end]) => {
                let time = self.time_s as f32;
                time >= start && time <= end
            }
            None => true,
        };
        match process.temporal {
            TemporalMode::ObserverAttached => ProcessState {
                visible: true,
                phase,
                alpha: process.alpha,
                offset: [0.0; 3],
            },
            TemporalMode::Static => ProcessState {
                visible: in_window,
                phase: 0.0,
                alpha: if in_window { process.alpha } else { 0.0 },
                offset: [0.0; 3],
            },
            TemporalMode::Animated => {
                let envelope = ANIMATED_ALPHA_FLOOR
                    + (1.0 - ANIMATED_ALPHA_FLOOR)
                        * (0.5 + 0.5 * (std::f32::consts::TAU * phase).cos());
                ProcessState {
                    visible: in_window,
                    phase,
                    alpha: if in_window {
                        process.alpha * envelope.clamp(0.0, 1.0)
                    } else {
                        0.0
                    },
                    offset: [0.0; 3],
                }
            }
            TemporalMode::Moving => {
                let angle = std::f32::consts::TAU * phase;
                let offset = if in_window {
                    [
                        process.half_extent[0] * angle.cos(),
                        0.0,
                        process.half_extent[1] * angle.sin(),
                    ]
                } else {
                    [0.0; 3]
                };
                ProcessState {
                    visible: in_window,
                    phase,
                    alpha: if in_window { process.alpha } else { 0.0 },
                    offset,
                }
            }
            TemporalMode::Transient => {
                let mut alpha = 0.0;
                let visible = if in_window {
                    match process.lifetime_s {
                        Some([start, end]) if end > start => {
                            let span = end - start;
                            let u = ((self.time_s as f32 - start) / span).clamp(0.0, 1.0);
                            alpha = process.alpha * (std::f32::consts::PI * u).sin().clamp(0.0, 1.0);
                            alpha > 0.0
                        }
                        _ => {
                            alpha = process.alpha;
                            process.alpha > 0.0
                        }
                    }
                } else {
                    false
                };
                ProcessState {
                    visible,
                    phase,
                    alpha,
                    offset: [0.0; 3],
                }
            }
        }
    }
}

/// Recover the measured material form for a biome carrier from the region
/// invariants (`BiomeRegion.detail.forms` when present, else the wall form).
fn biome_material_form(
    biome: &SeedBiome,
    region: u16,
    material: u16,
    support: u16,
) -> Option<u32> {
    let region = biome.regions.iter().find(|candidate| candidate.id == region)?;
    let slot = region
        .materials
        .iter()
        .position(|candidate| *candidate == material);
    let role_slot = match support {
        0 => 2,
        1 => 0,
        _ => 3,
    };
    if let Some(detail) = region.detail.as_ref() {
        let index = slot.unwrap_or(role_slot).min(3);
        return Some(detail.forms[index]);
    }
    if slot == Some(0) || role_slot == 0 {
        Some(region.form)
    } else {
        None
    }
}

fn validate_processes(processes: &[ProcessRecord]) -> Result<(), String> {
    if processes.len() > MAX_PROCESSES {
        return Err("process set exceeds record bound".into());
    }
    for (index, process) in processes.iter().enumerate() {
        process.validate()?;
        if processes[..index]
            .iter()
            .any(|other| other.id == process.id)
        {
            return Err(format!("duplicate process id {}", process.id));
        }
    }
    Ok(())
}

/// A serializable process set at one clock state: the unit a runtime replays,
/// a manifest/trace records, and a branch snapshots.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ProcessSet {
    pub schema: String,
    pub clock: ProcessClock,
    pub processes: Vec<ProcessRecord>,
}

impl ProcessSet {
    pub fn new(clock: ProcessClock, processes: Vec<ProcessRecord>) -> Result<Self, String> {
        let set = Self {
            schema: PROCESS_SCHEMA.into(),
            clock,
            processes,
        };
        set.validate()?;
        Ok(set)
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.schema != PROCESS_SCHEMA {
            return Err(format!(
                "process schema {:?} is not {PROCESS_SCHEMA}",
                self.schema
            ));
        }
        self.clock.validate()?;
        validate_processes(&self.processes)
    }

    pub fn encode(&self) -> Result<Vec<u8>, String> {
        self.validate()?;
        serde_json::to_vec(self).map_err(|error| format!("process set encode: {error}"))
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        let set: Self =
            serde_json::from_slice(bytes).map_err(|error| format!("process set decode: {error}"))?;
        set.validate()?;
        Ok(set)
    }

    /// Deterministic conversion of every observed feature (world objects,
    /// free actors and observer-attached HUD/viewmodel) on one clock. Each
    /// record carries the compiled `SurfaceForm` row of its measured material
    /// p-set (form/roughness/scale/atlas/mip/provenance preserved).
    pub fn from_observed_world(world: &ObservedWorld, clock: ProcessClock) -> Result<Self, String> {
        world.validate()?;
        let mut processes = Vec::with_capacity(world.features.len());
        for (index, feature) in world.features.iter().enumerate() {
            let id = u32::try_from(index).map_err(|_| "process id overflow".to_string())?;
            let mut record = ProcessRecord::from_observed_feature(id, feature);
            if let Some(material) = world.materials.get(feature.material as usize) {
                let surface = SurfaceForm::from_observed_feature(
                    feature.material,
                    feature,
                    material,
                );
                record = record.with_surface_form(surface);
            }
            processes.push(record);
        }
        Self::new(clock, processes)
    }

    /// Deterministic conversion of the preserved world-object biome record and
    /// its carried actor/process track metadata. Form ids are recovered from
    /// the biome region invariants; named priors fill fields the biome did not
    /// carry. Use `from_seed_biome_with_materials` / `from_seed` when the seed
    /// material table is available for measured form/roughness rows.
    pub fn from_seed_biome(biome: &SeedBiome, clock: ProcessClock) -> Result<Self, String> {
        Self::from_seed_biome_impl(biome, None, clock)
    }

    /// Biome process conversion with the seed material table, preserving each
    /// carrier's measured material form/roughness/scale/spatial basis in its
    /// compiled `SurfaceForm`.
    pub fn from_seed_biome_with_materials(
        biome: &SeedBiome,
        materials: &[SeedMaterial],
        clock: ProcessClock,
    ) -> Result<Self, String> {
        Self::from_seed_biome_impl(biome, Some(materials), clock)
    }

    fn from_seed_biome_impl(
        biome: &SeedBiome,
        materials: Option<&[SeedMaterial]>,
        clock: ProcessClock,
    ) -> Result<Self, String> {
        let seed_form = |material: u16,
                         region: u16,
                         support: u16,
                         emission: f32,
                         provenance: ProvenanceRecord|
         -> Option<SurfaceForm> {
            if let Some(material_record) = materials.and_then(|table| table.get(material as usize)) {
                return Some(SurfaceForm::from_seed_material_carrier(
                    material,
                    material_record,
                    emission,
                    provenance,
                ));
            }
            biome_material_form(biome, region, material, support).map(|form| {
                SurfaceForm::from_material_form_prior(material, form, emission, provenance)
            })
        };
        let mut processes = Vec::with_capacity(biome.objects.len());
        let mut track_used = vec![
            false;
            biome
                .world_merge
                .as_ref()
                .map_or(0, |meta| meta.process_tracks.len())
        ];
        for object in &biome.objects {
            let id = u32::try_from(processes.len())
                .map_err(|_| "process id overflow".to_string())?;
            let mut record = ProcessRecord::from_biome_object(id, object);
            if let Some(surface) = seed_form(
                object.material,
                object.region,
                object.support,
                object.emission,
                object.provenance,
            ) {
                record = record.with_surface_form(surface);
            }
            if let Some(meta) = biome.world_merge.as_ref() {
                if let Some((index, track)) = meta.process_tracks.iter().enumerate().find(
                    |(index, track)| {
                        !track_used[*index]
                            && track.region == object.region
                            && track.support == object.support
                            && track.material == object.material
                            && (track.anchor[0] - object.anchor[0]).abs() <= 1.0e-6
                            && (track.anchor[1] - object.anchor[1]).abs() <= 1.0e-6
                            && track.provenance == object.provenance
                    },
                ) {
                    track_used[index] = true;
                    record.track = Some(track.track.clone());
                }
            }
            processes.push(record);
        }
        if let Some(meta) = biome.world_merge.as_ref() {
            for (index, track) in meta.process_tracks.iter().enumerate() {
                if track_used[index] {
                    continue;
                }
                let id = u32::try_from(processes.len())
                    .map_err(|_| "process id overflow".to_string())?;
                let detail = ObjectDetail {
                    anchor_world: None,
                    orientation: None,
                    extent_world: None,
                    depth: None,
                    relief: None,
                    attachment: track.attachment,
                    temporal: track.temporal,
                    lifetime_s: track.lifetime_s,
                    cadence_hz: track.cadence_hz,
                    observer_attached: track.observer_attached,
                    silhouette: None,
                };
                let mut record = ProcessRecord::from_object_detail(
                    id,
                    track.region,
                    track.support,
                    track.material,
                    track.anchor,
                    track.half_extent,
                    track.emission,
                    track.provenance,
                    &detail,
                );
                if let Some(surface) = seed_form(
                    track.material,
                    track.region,
                    track.support,
                    track.emission,
                    track.provenance,
                ) {
                    record = record.with_surface_form(surface);
                }
                record.weight = track.weight;
                record.support_count = track.support_count;
                record.confidence = track.confidence;
                record.track = Some(track.track.clone());
                processes.push(record);
            }
        }
        Self::new(clock, processes)
    }

    /// Deterministic conversion of a whole seed (biome objects/tracks when
    /// present, otherwise seed surface features) with the seed material table.
    pub fn from_seed(seed: &ImplicateSeed, clock: ProcessClock) -> Result<Self, String> {
        if let Some(biome) = seed.biome.as_ref() {
            return Self::from_seed_biome_with_materials(biome, &seed.materials, clock);
        }
        let mut processes = Vec::with_capacity(seed.features.len());
        for (index, feature) in seed.features.iter().enumerate() {
            let id = u32::try_from(processes.len())
                .map_err(|_| "process id overflow".to_string())?;
            let detail = ObjectDetail::default();
            let mut record = ProcessRecord::from_object_detail(
                id,
                feature.room,
                feature.support,
                feature.material,
                feature.anchor,
                feature.half_extent,
                feature.emission,
                feature.provenance,
                &detail,
            );
            record.weight = feature.weight;
            record.confidence = 1.0;
            if let Some(material) = seed.materials.get(feature.material as usize) {
                let surface = SurfaceForm::from_seed_feature(
                    feature.material,
                    feature,
                    material,
                );
                record = record.with_surface_form(surface);
            }
            let _ = index;
            processes.push(record);
        }
        Self::new(clock, processes)
    }

    pub fn world_geometry_count(&self) -> usize {
        self.processes
            .iter()
            .filter(|process| process.is_world_geometry())
            .count()
    }

    pub fn observer_attached_count(&self) -> usize {
        self.processes
            .iter()
            .filter(|process| process.is_observer_attached())
            .count()
    }

    /// Snapshot this process set (clock included) for branch/restore.
    pub fn branch(&self) -> Result<ProcessBranch, String> {
        self.validate()?;
        Ok(ProcessBranch {
            schema: self.schema.clone(),
            clock: self.clock,
            processes: self.processes.clone(),
        })
    }

    /// Restore a previously branched process set. The branch clock (including
    /// its epoch) wins; later state is re-derived from it.
    pub fn restore(&mut self, branch: &ProcessBranch) -> Result<(), String> {
        branch.validate()?;
        self.schema = branch.schema.clone();
        self.clock = branch.clock;
        self.processes = branch.processes.clone();
        Ok(())
    }
}

/// Serializable branch snapshot of a `ProcessSet` (clock + records).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ProcessBranch {
    pub schema: String,
    pub clock: ProcessClock,
    pub processes: Vec<ProcessRecord>,
}

impl ProcessBranch {
    pub fn validate(&self) -> Result<(), String> {
        if self.schema != PROCESS_SCHEMA {
            return Err(format!(
                "process branch schema {:?} is not {PROCESS_SCHEMA}",
                self.schema
            ));
        }
        self.clock.validate()?;
        validate_processes(&self.processes)
    }

    pub fn encode(&self) -> Result<Vec<u8>, String> {
        self.validate()?;
        serde_json::to_vec(self).map_err(|error| format!("process branch encode: {error}"))
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        let branch: Self = serde_json::from_slice(bytes)
            .map_err(|error| format!("process branch decode: {error}"))?;
        branch.validate()?;
        Ok(branch)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::implicate::SeedMaterial;
    use crate::observed_world::observed_evidence_provenance;
    use crate::provenance::{Origin, ProducerRelation};

    fn detail(
        attachment: ObjectAttachment,
        temporal: TemporalMode,
        observer_attached: bool,
    ) -> ObjectDetail {
        ObjectDetail {
            anchor_world: Some([0.5, 1.0, 2.0]),
            orientation: Some([1.0, 0.0, 0.0]),
            extent_world: Some([0.25, 0.5, 0.125]),
            depth: Some(2.0),
            relief: Some(0.4),
            attachment,
            temporal,
            lifetime_s: Some([1.0, 4.0]),
            cadence_hz: Some(2.0),
            observer_attached,
            silhouette: None,
        }
    }

    fn feature(
        attachment: ObjectAttachment,
        temporal: TemporalMode,
        observer_attached: bool,
        provenance: ProvenanceRecord,
    ) -> ObservedFeature {
        ObservedFeature {
            region: 0,
            support: 1,
            material: 2,
            anchor: [0.1, 0.5],
            half_extent: [0.05, 0.08],
            emission: 0.2,
            weight: 0.3,
            support_count: 12,
            confidence: 0.8,
            provenance,
            object: Some(detail(attachment, temporal, observer_attached)),
            track: None,
        }
    }

    fn biome_object(attachment: ObjectAttachment, temporal: TemporalMode) -> BiomeObject {
        let detail = detail(attachment, temporal, true);
        BiomeObject {
            region: 0,
            support: 1,
            material: 2,
            anchor: [0.1, 0.5],
            half_extent: [0.05, 0.08],
            emission: 0.2,
            weight: 0.3,
            support_count: 12,
            confidence: 0.8,
            anchor_world: detail.anchor_world,
            orientation: detail.orientation,
            extent_world: detail.extent_world,
            depth: detail.depth,
            relief: detail.relief,
            attachment: detail.attachment,
            temporal: detail.temporal,
            lifetime_s: detail.lifetime_s,
            cadence_hz: detail.cadence_hz,
            observer_attached: detail.observer_attached,
            silhouette: None,
            provenance: ProvenanceRecord::new(
                Origin::Observed,
                ProducerRelation::ObserverViewport,
                0,
            ),
        }
    }

    fn sample_process(
        id: u32,
        temporal: TemporalMode,
        attachment: ObjectAttachment,
        observer_attached: bool,
        anchor: [f32; 2],
        lifetime_s: Option<[f32; 2]>,
    ) -> ProcessRecord {
        let mut process = ProcessRecord::from_object_detail(
            id,
            0,
            1,
            0,
            anchor,
            [0.1, 0.2],
            0.1,
            observed_evidence_provenance(),
            &ObjectDetail {
                anchor_world: Some([anchor[0], anchor[1], 2.0]),
                orientation: Some([1.0, 0.0, 0.0]),
                extent_world: Some([0.1, 0.2, 0.05]),
                depth: Some(2.0),
                relief: Some(0.3),
                attachment,
                temporal,
                lifetime_s,
                cadence_hz: Some(2.0),
                observer_attached,
                silhouette: None,
            },
        );
        if observer_attached {
            process.provenance = ProvenanceRecord::new(
                Origin::Observed,
                ProducerRelation::ObserverViewport,
                0,
            );
        }
        process
    }

    #[test]
    fn conversions_from_feature_biome_and_detail_agree_and_validate() {
        let observed = feature(
            ObjectAttachment::Surface,
            TemporalMode::Moving,
            false,
            observed_evidence_provenance(),
        );
        let record = ProcessRecord::from_observed_feature(7, &observed);
        let detail = observed.object.unwrap();
        let from_detail = ProcessRecord::from_object_detail(
            7,
            observed.region,
            observed.support,
            observed.material,
            observed.anchor,
            observed.half_extent,
            observed.emission,
            observed.provenance,
            &detail,
        );
        assert_eq!(record.id, 7);
        assert_eq!(record.region, 0);
        assert_eq!(record.support, 1);
        assert_eq!(record.material, 2);
        assert_eq!(record.emission, 0.2);
        assert_eq!(record.anchor, [0.1, 0.5]);
        assert_eq!(record.half_extent, [0.05, 0.08]);
        assert_eq!(record.anchor_world, Some([0.5, 1.0, 2.0]));
        assert_eq!(record.extent_world, Some([0.25, 0.5, 0.125]));
        assert_eq!(record.height, Some(0.5));
        assert_eq!(record.depth, Some(2.0));
        assert_eq!(record.orientation, Some([1.0, 0.0, 0.0]));
        assert_eq!(record.lifetime_s, Some([1.0, 4.0]));
        assert_eq!(record.cadence_hz, Some(2.0));
        assert_eq!(record.attachment, ObjectAttachment::Surface);
        assert_eq!(record.temporal, TemporalMode::Moving);
        assert!(!record.observer_attached);
        assert!(record.is_world_geometry());
        assert_eq!(record.composition, CompositionRelation::Opaque);
        assert_eq!(record.support_transform.translation, [0.5, 1.0, 2.0]);
        assert_eq!(record.support_transform.orientation, [1.0, 0.0, 0.0]);
        assert_eq!(record.support_transform.scale, [0.25, 0.5, 0.125]);
        assert_eq!(record.weight, 0.3);
        assert_eq!(record.confidence, 0.8);
        assert_eq!(record.support_count, 12);
        record.validate().unwrap();
        assert_eq!(from_detail.id, record.id);
        assert_eq!(from_detail.anchor, record.anchor);
        assert_eq!(from_detail.support_transform, record.support_transform);
        assert_eq!(from_detail.seed, record.seed);
        // Deterministic across repeated conversions.
        assert_eq!(
            ProcessRecord::from_observed_feature(7, &observed),
            record
        );

        let observer = feature(
            ObjectAttachment::CameraViewport,
            TemporalMode::ObserverAttached,
            true,
            ProvenanceRecord::new(Origin::Observed, ProducerRelation::ObserverViewport, 0),
        );
        let hud = ProcessRecord::from_observed_feature(8, &observer);
        assert!(hud.is_observer_attached());
        assert!(!hud.is_world_geometry());
        assert_eq!(hud.composition, CompositionRelation::Blend);
        hud.validate().unwrap();

        let actor = feature(
            ObjectAttachment::Free,
            TemporalMode::Moving,
            false,
            observed_evidence_provenance(),
        );
        let actor = ProcessRecord::from_observed_feature(9, &actor);
        assert!(!actor.is_observer_attached());
        assert!(!actor.is_world_geometry());
        actor.validate().unwrap();

        let object = biome_object(ObjectAttachment::CameraHeld, TemporalMode::Moving);
        let from_biome = ProcessRecord::from_biome_object(10, &object);
        assert_eq!(from_biome.region, object.region);
        assert_eq!(from_biome.material, object.material);
        assert_eq!(from_biome.anchor_world, object.anchor_world);
        assert_eq!(from_biome.depth, object.depth);
        assert_eq!(from_biome.relief, object.relief);
        assert_eq!(from_biome.lifetime_s, object.lifetime_s);
        assert_eq!(from_biome.cadence_hz, object.cadence_hz);
        assert!(from_biome.is_observer_attached());
        assert!(!from_biome.is_world_geometry());
        from_biome.validate().unwrap();

        // SurfaceForm reference populates form and validates.
        let form = SurfaceForm::from_seed_material(
            0,
            &SeedMaterial {
                albedo: [0.3, 0.3, 0.3],
                roughness: 0.6,
                form: 4,
                weight: 1.0,
            },
            ProvenanceRecord::inferred_closure(1),
        );
        let with_form = record.clone().with_surface_form(form);
        assert_eq!(with_form.form, 4);
        assert!(with_form.surface_form.is_some());
        with_form.validate().unwrap();
        let mut mismatched = with_form.clone();
        mismatched.form = 5;
        assert!(mismatched.validate().is_err());

        // Invalid field combinations are refused, not panicked on.
        let mut bad_support = record.clone();
        bad_support.support = 3;
        assert!(bad_support.validate().is_err());
        let mut bad_depth = record.clone();
        bad_depth.depth = Some(f32::NAN);
        assert!(bad_depth.validate().is_err());
        let mut bad_extent = record.clone();
        bad_extent.extent_world = Some([0.1, -1.0, 0.1]);
        assert!(bad_extent.validate().is_err());
        let mut bad_lifetime = record.clone();
        bad_lifetime.lifetime_s = Some([3.0, 1.0]);
        assert!(bad_lifetime.validate().is_err());
        let mut bad_flag = record.clone();
        bad_flag.attachment = ObjectAttachment::CameraHeld;
        bad_flag.observer_attached = false;
        assert!(bad_flag.validate().is_err());
        let mut bad_transform = record.clone();
        bad_transform.support_transform.scale = [1.0, f32::INFINITY, 1.0];
        assert!(bad_transform.validate().is_err());

        let inferred = ProcessRecord::from_object_detail(
            11,
            0,
            1,
            2,
            [0.0, 0.5],
            [0.1, 0.1],
            0.0,
            ProvenanceRecord::inferred_closure(2),
            &ObjectDetail::default(),
        );
        assert_eq!(inferred.provenance.origin, Origin::Inferred);
        assert!(inferred.provenance.producer == ProducerRelation::InferredClosure);
        assert!(inferred.is_world_geometry());
        inferred.validate().unwrap();
    }

    #[test]
    fn deterministic_timeline_covers_static_animated_moving_transient_and_observer() {
        let clock = ProcessClock::new(2.0, 30.0, 0).unwrap();
        let static_process = sample_process(1, TemporalMode::Static, ObjectAttachment::Surface, false, [0.1, 0.2], Some([0.0, 4.0]));
        let animated = sample_process(2, TemporalMode::Animated, ObjectAttachment::Surface, false, [0.2, 0.3], Some([0.0, 4.0]));
        let moving = sample_process(3, TemporalMode::Moving, ObjectAttachment::Surface, false, [-0.6, 0.1], Some([0.0, 4.0]));
        let transient = sample_process(4, TemporalMode::Transient, ObjectAttachment::Surface, false, [0.3, 0.7], Some([1.0, 3.0]));
        let observer = sample_process(5, TemporalMode::ObserverAttached, ObjectAttachment::CameraViewport, true, [0.0, 0.8], Some([0.0, 1.0]));

        let s = clock.state_at(&static_process);
        assert!(s.visible);
        assert_eq!(s.phase, 0.0);
        assert_eq!(s.alpha, 1.0);
        assert_eq!(s.offset, [0.0; 3]);

        let a = clock.state_at(&animated);
        assert!(a.visible);
        assert!(a.phase >= 0.0 && a.phase < 1.0);
        assert!(a.alpha >= ANIMATED_ALPHA_FLOOR && a.alpha <= 1.0);
        assert_eq!(a.offset, [0.0; 3]);
        let mut later = clock;
        later.advance(0.25).unwrap();
        let a_later = later.state_at(&animated);
        assert!((a_later.phase - a.phase).abs() > 1.0e-5, "animated phase advances");

        let m = clock.state_at(&moving);
        assert!(m.visible);
        assert!(m.offset != [0.0; 3]);
        assert!((later.state_at(&moving).offset[0] - m.offset[0]).abs() > 1.0e-5);

        let t = clock.state_at(&transient);
        assert!(t.visible);
        assert!(t.alpha > 0.0 && t.alpha <= 1.0);
        let before = ProcessClock::new(0.5, 30.0, 0).unwrap().state_at(&transient);
        assert!(!before.visible);
        assert_eq!(before.alpha, 0.0);
        let after = ProcessClock::new(3.5, 30.0, 0).unwrap().state_at(&transient);
        assert!(!after.visible);

        // Observer-attached processes stay fixed to the current clock: visible
        // outside their source lifetime window and phase derived at current time.
        let o = clock.state_at(&observer);
        assert!(o.visible);
        assert_eq!(o.alpha, 1.0);
        assert_eq!(o.offset, [0.0; 3]);
        let observer_late = ProcessClock::new(20.0, 30.0, 0).unwrap().state_at(&observer);
        assert!(observer_late.visible);
        assert_eq!(o.phase, clock.phase_at(&observer));
        assert_eq!(clock.state_at(&observer), o);
        assert_eq!(clock.state_at(&static_process), s);
        assert_eq!(clock.state_at(&animated), a);
        assert_eq!(clock.state_at(&moving), m);
        assert_eq!(clock.state_at(&transient), t);

        // Advancing in fixed steps equals a direct jump (no per-object timer).
        let mut stepped = ProcessClock::new(0.0, 30.0, 0).unwrap();
        for _ in 0..4 {
            stepped.advance(0.25).unwrap();
        }
        let jumped = ProcessClock::new(1.0, 30.0, 0).unwrap();
        assert_eq!(stepped.time_s, jumped.time_s);
        for process in [&static_process, &animated, &moving, &transient, &observer] {
            assert_eq!(stepped.state_at(process), jumped.state_at(process));
            assert_eq!(stepped.phase_at(process), jumped.phase_at(process));
        }
        assert_eq!(stepped.frame_index(), 30);
    }

    #[test]
    fn rebase_and_epoch_advance_keep_derived_phases_without_drift() {
        let clock = ProcessClock::new(2.5, 30.0, 0).unwrap();
        let processes = vec![
            sample_process(1, TemporalMode::Static, ObjectAttachment::Surface, false, [0.1, 0.2], None),
            sample_process(2, TemporalMode::Animated, ObjectAttachment::Surface, false, [0.2, 0.3], None),
            sample_process(3, TemporalMode::Moving, ObjectAttachment::Surface, false, [-0.4, 0.5], None),
            sample_process(4, TemporalMode::Transient, ObjectAttachment::Surface, false, [0.0, 0.5], Some([1.0, 4.0])),
            sample_process(5, TemporalMode::ObserverAttached, ObjectAttachment::CameraViewport, true, [0.3, 0.3], Some([0.0, 1.0])),
        ];
        let base_states: Vec<ProcessState> = processes.iter().map(|p| clock.state_at(p)).collect();
        let base_phases: Vec<f32> = processes.iter().map(|p| clock.phase_at(p)).collect();

        // Epoch advance alone increments epoch and leaves every derived state identical.
        let mut epoch_clock = clock;
        epoch_clock.advance_epoch();
        assert_eq!(epoch_clock.epoch, 1);
        assert_eq!(epoch_clock.time_s, clock.time_s);
        for (process, state) in processes.iter().zip(&base_states) {
            assert_eq!(epoch_clock.state_at(process), *state);
        }

        // Rebase to the same local time increments epoch and preserves states bit-for-bit.
        let mut rebased = clock;
        rebased.rebase(2.5).unwrap();
        assert_eq!(rebased.epoch, 1);
        for (process, (state, phase)) in processes
            .iter()
            .zip(base_states.iter().zip(&base_phases))
        {
            assert_eq!(rebased.state_at(process), *state);
            assert_eq!(rebased.phase_at(process), *phase);
            assert_eq!(rebased.phase_at(process), clock.phase_at(process));
        }

        // Rebase to a different time equals a fresh clock at that time: phases
        // are re-derived from master time, never accumulated per object.
        let target = 7.75;
        rebased.rebase(target).unwrap();
        assert_eq!(rebased.epoch, 2);
        assert_eq!(rebased.time_s, target);
        let fresh = ProcessClock::new(target, 30.0, 0).unwrap();
        for process in &processes {
            assert_eq!(rebased.state_at(process), fresh.state_at(process));
            assert_eq!(rebased.phase_at(process), fresh.phase_at(process));
        }

        // Invalid rebase is refused without mutating the clock.
        let before = rebased;
        assert!(rebased.rebase(-1.0).is_err());
        assert_eq!(rebased, before);
        assert!(ProcessClock::new(f64::NAN, 30.0, 0).is_err());
        assert!(ProcessClock::new(0.0, 0.0, 0).is_err());
        let mut invalid_advance = clock;
        assert!(invalid_advance.advance(f64::INFINITY).is_err());
    }

    #[test]
    fn process_set_branch_and_restore_round_trip_and_separation() {
        let observed = feature(
            ObjectAttachment::Surface,
            TemporalMode::Moving,
            false,
            observed_evidence_provenance(),
        );
        let hud = feature(
            ObjectAttachment::CameraViewport,
            TemporalMode::ObserverAttached,
            true,
            ProvenanceRecord::new(Origin::Observed, ProducerRelation::ObserverViewport, 0),
        );
        let actor = feature(
            ObjectAttachment::Free,
            TemporalMode::Moving,
            false,
            observed_evidence_provenance(),
        );
        let processes = vec![
            ProcessRecord::from_observed_feature(0, &observed),
            ProcessRecord::from_observed_feature(1, &hud),
            ProcessRecord::from_observed_feature(2, &actor),
        ];
        let clock = ProcessClock::new(1.5, 24.0, 3).unwrap();
        let set = ProcessSet::new(clock, processes).unwrap();
        assert_eq!(set.world_geometry_count(), 1);
        assert_eq!(set.observer_attached_count(), 1);

        // Set round-trips through bytes with deterministic repeat.
        let bytes = set.encode().unwrap();
        let decoded = ProcessSet::decode(&bytes).unwrap();
        assert_eq!(decoded, set);
        assert_eq!(decoded.encode().unwrap(), bytes);

        // Branch -> serialize -> decode -> mutate source -> restore is exact.
        let branch = set.branch().unwrap();
        let branch_bytes = branch.encode().unwrap();
        let decoded_branch = ProcessBranch::decode(&branch_bytes).unwrap();
        assert_eq!(decoded_branch, branch);
        let mut live = set.clone();
        live.clock.rebase(9.0).unwrap();
        live.clock.advance_epoch();
        live.processes.pop();
        assert_ne!(live, set);
        live.restore(&decoded_branch).unwrap();
        assert_eq!(live, set);
        for (before, after) in set.processes.iter().zip(&live.processes) {
            assert_eq!(set.clock.state_at(before), live.clock.state_at(after));
        }

        // Observer/world separation is carried in the record, not inferred by
        // the renderer: the HUD is never world geometry, the free actor neither.
        assert!(set.processes[0].is_world_geometry());
        assert!(!set.processes[1].is_world_geometry());
        assert!(!set.processes[2].is_world_geometry());

        // Invalid sets/bytes are refused without panic.
        let mut duplicate = set.clone();
        duplicate.processes[1].id = 0;
        assert!(duplicate.validate().is_err());
        assert!(duplicate.encode().is_err());
        let mut wrong_schema = set.clone();
        wrong_schema.schema = "rheo-process/9".into();
        assert!(wrong_schema.validate().is_err());
        assert!(ProcessSet::decode(&bytes[..bytes.len() / 2]).is_err());
        assert!(ProcessSet::decode(b"{}").is_err());
        assert!(ProcessBranch::decode(&branch_bytes[..branch_bytes.len() / 2]).is_err());
    }

    #[test]
    fn observed_and_seed_process_forms_carry_measured_material_ownership() {
        use crate::implicate::{
            BiomeObject, BiomeRegion, MAX_SEED_MATERIALS, SeedBounds,
        };
        use crate::observed_world::{
            AppearanceFace, AppearanceRecord, MaterialAppearance, MaterialMergePolicy,
            OBSERVED_WORLD_SCHEMA, ObservedMaterial, ObservedRegion, RegionSupport,
            SpatialFormStats, SupportSpace,
        };
        let material = ObservedMaterial {
            albedo: [0.42, 0.42, 0.42],
            roughness: 0.41,
            form: 10,
            weight: 1.0,
            support_count: 5,
            merged_from: 0,
            appearance: Some(MaterialAppearance {
                metallic: 0.2,
                emission: 0.05,
                spatial_form: SpatialFormStats {
                    band_energy: [0.1, 0.2, 0.3, 0.4],
                    orientation_anisotropy: 0.3,
                    edge_density: 0.4,
                    contrast: 0.3,
                    periodicity_scale: 0.27,
                    component_size_mean: 0.04,
                    relief: 0.5,
                    roughness: 0.41,
                },
                coverage: 0.8,
                confidence: 0.7,
                provenance: observed_evidence_provenance(),
                appearance: AppearanceRecord {
                    face: AppearanceFace::Reflectance,
                    coverage: 0.8,
                    uv_u: [1.0, 0.0, 0.0],
                    uv_v: [0.0, 1.0, 0.0],
                    atlas_owner: 2,
                    atlas_slot: 11,
                    mip_owner: 3,
                    sample_before_form: true,
                },
                prior_spatial_form: None,
                order: Default::default(),
            }),
        };
        let detail = |attachment, temporal, observer_attached| ObjectDetail {
            anchor_world: Some([0.5, 1.0, 2.0]),
            orientation: Some([1.0, 0.0, 0.0]),
            extent_world: Some([0.1, 0.2, 0.05]),
            depth: Some(1.0),
            relief: Some(0.4),
            attachment,
            temporal,
            lifetime_s: Some([0.0, 4.0]),
            cadence_hz: Some(2.0),
            observer_attached,
            silhouette: None,
        };
        let feature = |attachment, temporal, observer_attached, provenance| ObservedFeature {
            region: 0,
            support: 1,
            material: 0,
            anchor: [0.1, 0.5],
            half_extent: [0.05, 0.08],
            emission: 0.3,
            weight: 0.5,
            support_count: 4,
            confidence: 0.8,
            provenance,
            object: Some(detail(attachment, temporal, observer_attached)),
            track: None,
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
                materials: [0; 4],
                forms: [10; 4],
                wall_form: 10,
                weight: 1.0,
                support_count: 1,
                confidence: 0.8,
                extent: [1.0; 3],
                aspect: 1.0,
                openness: 0.1,
                ceiling_openness: 0.1,
                aperture: 0.1,
                portal_width: 0.1,
                light: [0.4, 0.2],
                features_by_support: [0, 3, 0],
                max_feature_emission: 0.3,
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
            materials: vec![material],
            features: vec![
                feature(
                    ObjectAttachment::Surface,
                    TemporalMode::Static,
                    false,
                    observed_evidence_provenance(),
                ),
                feature(
                    ObjectAttachment::Free,
                    TemporalMode::Moving,
                    false,
                    observed_evidence_provenance(),
                ),
                feature(
                    ObjectAttachment::CameraViewport,
                    TemporalMode::ObserverAttached,
                    true,
                    ProvenanceRecord::new(Origin::Observed, ProducerRelation::ObserverViewport, 0),
                ),
            ],
            contacts: Vec::new(),
            merge_policy: MaterialMergePolicy {
                budget: MAX_SEED_MATERIALS,
                requested: 1,
                retained: 1,
                merged: 0,
                strategy: "test".into(),
            },
            provenance: Origin::Observed,
            residual: None,
        };
        world.validate().unwrap();
        let clock = ProcessClock::at_zero(30.0).unwrap();
        let processes = ProcessSet::from_observed_world(&world, clock).unwrap();
        assert_eq!(processes.processes.len(), 3);
        for record in &processes.processes {
            record.validate().unwrap();
            let form = record.surface_form.as_ref().expect("compiled process surface form");
            assert_eq!(record.form, 10);
            assert_eq!(form.form, 10);
            assert!((form.roughness - 0.41).abs() < 1.0e-6);
            assert!((form.form_scale - 0.27).abs() < 1.0e-6);
            assert!((form.spatial.periodicity_scale - 0.27).abs() < 1.0e-6);
            assert_eq!(form.appearance.atlas_owner, 2);
            assert_eq!(form.appearance.atlas_slot, 11);
            assert_eq!(form.appearance.mip_owner, 3);
            assert!(form.appearance.sample_before_form);
            assert!((form.emission - 0.3).abs() < 1.0e-6);
            assert!((form.metallic - 0.2).abs() < 1.0e-6);
        }
        assert_eq!(
            processes.processes[0].surface_form.as_ref().unwrap().provenance,
            observed_evidence_provenance()
        );
        assert_eq!(
            processes.processes[2].surface_form.as_ref().unwrap().provenance.producer,
            ProducerRelation::ObserverViewport
        );
        let bytes = processes.encode().unwrap();
        let decoded = ProcessSet::decode(&bytes).unwrap();
        assert_eq!(decoded, processes);

        let mut seed = ImplicateSeed::new(
            0.25,
            SeedBounds::new([-2.0; 3], [2.0; 3]).unwrap(),
            1,
            [3u8; 32],
        )
        .unwrap();
        seed.push_material(SeedMaterial {
            albedo: [0.42, 0.42, 0.42],
            roughness: 0.41,
            form: 10,
            weight: 1.0,
        })
        .unwrap();
        let biome = SeedBiome {
            source_digest: [0u8; 32],
            observer_digest: [1u8; 32],
            regions: vec![BiomeRegion {
                id: 0,
                materials: [0; 4],
                plane_family: [0.0, 1.0, 0.0],
                extent: [1.0; 3],
                contact: [u16::MAX; 4],
                form: 10,
                aperture: 0.1,
                light: [0.0, 0.2],
                weight: 1.0,
                provenance: Origin::Observed,
                detail: None,
            }],
            contacts: Vec::new(),
            motors: Vec::new(),
            objects: vec![BiomeObject {
                region: 0,
                support: 1,
                material: 0,
                anchor: [0.1, 0.5],
                half_extent: [0.05, 0.08],
                emission: 0.3,
                weight: 0.5,
                support_count: 4,
                confidence: 0.8,
                anchor_world: Some([0.5, 1.0, 2.0]),
                orientation: Some([1.0, 0.0, 0.0]),
                extent_world: Some([0.1, 0.2, 0.05]),
                depth: Some(1.0),
                relief: Some(0.4),
                attachment: ObjectAttachment::Surface,
                temporal: TemporalMode::Static,
                lifetime_s: Some([0.0, 4.0]),
                cadence_hz: Some(2.0),
                observer_attached: false,
                provenance: observed_evidence_provenance(),
                silhouette: None,
            }],
            world_merge: None,
            frame: None,
        };
        let with_materials =
            ProcessSet::from_seed_biome_with_materials(&biome, &seed.materials, clock).unwrap();
        with_materials.validate().unwrap();
        let form = with_materials.processes[0]
            .surface_form
            .as_ref()
            .expect("seed material form");
        assert_eq!(form.form, 10);
        assert!((form.roughness - 0.41).abs() < 1.0e-6);
        assert!(form.form_scale > 0.0);
        assert!(form.spatial.band_energy.iter().sum::<f32>() > 0.99);
        assert_eq!(form.observed_page_slot(), None);
        let biome_only = ProcessSet::from_seed_biome(&biome, clock).unwrap();
        biome_only.validate().unwrap();
        let form = biome_only.processes[0]
            .surface_form
            .as_ref()
            .expect("biome region form");
        assert_eq!(form.form, 10);
        assert_ne!(form.roughness, 0.75);
        assert!(form.form_scale > 0.0);
        seed.biome = Some(biome);
        let from_seed = ProcessSet::from_seed(&seed, clock).unwrap();
        from_seed.validate().unwrap();
        let form = from_seed.processes[0]
            .surface_form
            .as_ref()
            .expect("seed process form");
        assert_eq!(form.form, 10);
        assert!((form.roughness - 0.41).abs() < 1.0e-6);
        assert!(form.form_scale > 0.0);
        assert_eq!(form.observed_page_slot(), None);
    }
}
