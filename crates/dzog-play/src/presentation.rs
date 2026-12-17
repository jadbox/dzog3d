//! Unified runtime presentation on the one process normal form (`rheo-process/1`).
//!
//! HUD/viewport, viewmodel/camera-held, free actor/body-plan,
//! interactable/capsule, style billboards and overlay layers all enter
//! `ProcessTimeline` as `ProcessRecord`s. This module composes their support
//! transform, clock-derived alpha/offset, composition relation and provenance
//! through one law; consumers select by geometry/provenance/visibility, never
//! by a HUD/weapon/game branch.

use rheo_dzog::observed_world::{ObjectAttachment, ObjectDetail, TemporalMode};
use rheo_dzog::process::{
    CompositionRelation, ProcessClock, ProcessRecord, SupportTransform,
};
use rheo_dzog::provenance::{Origin, ProducerRelation, ProvenanceRecord};
use rheo_dzog_render::room::{BillboardSprite, Capsule};
use serde_json::Value;
use sha2::{Digest as _, Sha256};

use crate::overlay::HudStyle;
use crate::play::{Interactable, PlayOverlay, SessionActor, StyleData};
use crate::process_runtime::{self, InterpolatedTrack, ProcessTimeline};

/// Stable ids of the runtime layers ingested into the one process timeline.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RuntimeLayerIds {
    pub viewport: u32,
    pub held: Vec<u32>,
    pub actor: Option<u32>,
    pub body_plan: Option<u32>,
    pub interactables: Vec<u32>,
    pub billboards: Vec<u32>,
    pub overlay: Option<u32>,
}

impl RuntimeLayerIds {
    pub fn all(&self) -> Vec<u32> {
        let mut ids = Vec::new();
        ids.push(self.viewport);
        ids.extend(self.held.iter().copied());
        ids.extend(self.actor);
        ids.extend(self.body_plan);
        ids.extend(self.interactables.iter().copied());
        ids.extend(self.billboards.iter().copied());
        ids.extend(self.overlay);
        ids
    }
}

/// Inputs shared by headless and window runtime layer ingestion.
pub struct RuntimeLayerInputs<'a> {
    pub style: Option<&'a StyleData>,
    pub actor: Option<&'a SessionActor>,
    pub interactables: &'a [Interactable],
    pub overlay: Option<&'a PlayOverlay>,
    pub width: u32,
    pub height: u32,
}

/// Observer-attached screen layer: the observer's own face/overlay quad.
/// Its normalized screen rect is carried in the support transform
/// (screen-pixel centre translation, half-extent scale).
pub fn overlay_process(
    id: u32,
    overlay: &PlayOverlay,
    width: u32,
    height: u32,
    material: u16,
) -> ProcessRecord {
    let w = width.max(1) as f32;
    let h = height.max(1) as f32;
    let x0 = overlay.rect[0] * w;
    let y0 = overlay.rect[1] * h;
    let x1 = overlay.rect[2] * w;
    let y1 = overlay.rect[3] * h;
    let detail = ObjectDetail {
        anchor_world: Some([(x0 + x1) * 0.5, (y0 + y1) * 0.5, 0.0]),
        orientation: None,
        extent_world: Some([
            ((x1 - x0) * 0.5).max(0.0),
            ((y1 - y0) * 0.5).max(0.0),
            1.0,
        ]),
        depth: None,
        relief: None,
        attachment: ObjectAttachment::CameraViewport,
        temporal: TemporalMode::ObserverAttached,
        lifetime_s: None,
        cadence_hz: None,
        observer_attached: true,
    };
    process_runtime::runtime_process(
        id,
        0,
        0,
        [0.0, 0.0],
        [0.5, 0.5],
        material,
        detail,
        ProvenanceRecord::new(Origin::Observed, ProducerRelation::ObserverViewport, 0),
        1.0,
        Some(CompositionRelation::Blend),
    )
}

/// Ingest every runtime layer through the one process normal form. World
/// geometry (interactables, observed-crop supports) and observer/free layers
/// share the same record; identity stays provenance/attachment data.
pub fn ingest_runtime_layers(
    timeline: &mut ProcessTimeline,
    inputs: RuntimeLayerInputs<'_>,
) -> Result<RuntimeLayerIds, String> {
    let mut next_id = timeline.next_id();
    let hud = inputs
        .style
        .map(|style| &style.hud)
        .cloned()
        .unwrap_or_default();
    let viewport = next_id;
    timeline.ingest(process_runtime::hud_process(
        viewport,
        &hud,
        inputs.width,
        inputs.height,
        0,
    ))?;
    next_id = next_id.saturating_add(1);
    let mut ids = RuntimeLayerIds {
        viewport,
        ..Default::default()
    };
    if let Some(actor) = inputs.actor {
        if let Some(style) = inputs.style {
            for spec in &style.weapons {
                let id = next_id;
                timeline.ingest(process_runtime::viewmodel_process(id, actor, spec, 0))?;
                ids.held.push(id);
                next_id = next_id.saturating_add(1);
            }
        }
        let id = next_id;
        timeline.ingest(process_runtime::actor_process(id, actor, 0, 0))?;
        ids.actor = Some(id);
        next_id = next_id.saturating_add(1);
        let id = next_id;
        timeline.ingest(process_runtime::body_plan_process(
            id,
            &crate::play::actor_plan(),
            actor.position,
            actor.yaw,
            0,
        ))?;
        ids.body_plan = Some(id);
        next_id = next_id.saturating_add(1);
    }
    for item in inputs.interactables {
        let id = next_id;
        timeline.ingest(process_runtime::interactable_process(id, item, 0))?;
        ids.interactables.push(id);
        next_id = next_id.saturating_add(1);
    }
    if let Some(style) = inputs.style {
        for board in &style.billboards {
            let id = next_id;
            timeline.ingest(process_runtime::billboard_process(id, board, 0))?;
            ids.billboards.push(id);
            next_id = next_id.saturating_add(1);
        }
    }
    if let Some(overlay) = inputs.overlay {
        let id = next_id;
        timeline.ingest(overlay_process(
            id,
            overlay,
            inputs.width,
            inputs.height,
            0,
        ))?;
        ids.overlay = Some(id);
    }
    Ok(ids)
}

/// Refresh dynamic support transforms in-place from the current session state.
/// Records keep their ids (and provenance), so branch/restore and manifests
/// stay continuous across frames. No layer-specific timer or hidden state.
pub fn refresh_runtime_layers(
    timeline: &mut ProcessTimeline,
    ids: &RuntimeLayerIds,
    style: Option<&StyleData>,
    actor: Option<&SessionActor>,
    interactables: &[Interactable],
) -> Result<(), String> {
    let mut updates: Vec<(u32, ProcessRecord)> = Vec::new();
    if let Some(actor) = actor {
        if let Some(style) = style {
            for (id, spec) in ids.held.iter().copied().zip(style.weapons.iter()) {
                updates.push((id, process_runtime::viewmodel_process(id, actor, spec, 0)));
            }
        }
        if let Some(id) = ids.actor {
            updates.push((id, process_runtime::actor_process(id, actor, 0, 0)));
        }
        if let Some(id) = ids.body_plan {
            updates.push((
                id,
                process_runtime::body_plan_process(
                    id,
                    &crate::play::actor_plan(),
                    actor.position,
                    actor.yaw,
                    0,
                ),
            ));
        }
    }
    for (&id, item) in ids.interactables.iter().zip(interactables.iter()) {
        updates.push((id, process_runtime::interactable_process(id, item, 0)));
    }
    for (id, record) in updates {
        record.validate()?;
        if let Some(slot) = timeline
            .set
            .processes
            .iter_mut()
            .find(|process| process.id == id)
        {
            *slot = record;
        }
    }
    Ok(())
}

fn resolve_transform(transform: &SupportTransform, offset: [f32; 3]) -> SupportTransform {
    SupportTransform {
        translation: [
            transform.translation[0] + offset[0],
            transform.translation[1] + offset[1],
            transform.translation[2] + offset[2],
        ],
        orientation: transform.orientation,
        scale: transform.scale,
    }
}

/// One process layer composed at the current clock: support transform,
/// alpha, composition relation and provenance are data, never a type branch.
#[derive(Clone, Debug, PartialEq)]
pub struct ComposedLayer {
    pub id: u32,
    pub world: bool,
    pub observer_attached: bool,
    pub free: bool,
    pub attachment: ObjectAttachment,
    pub temporal: TemporalMode,
    pub transform: SupportTransform,
    pub offset: [f32; 3],
    pub alpha: f32,
    pub visible: bool,
    pub composition: CompositionRelation,
    pub provenance: ProvenanceRecord,
    pub material: u16,
    pub form: u32,
    pub emission: f32,
    pub depth: Option<f32>,
    pub relief: Option<f32>,
    pub phase: f32,
    pub track: Option<InterpolatedTrack>,
}

impl ComposedLayer {
    /// Support transform with the clock-derived support-local offset folded in.
    pub fn resolved_transform(&self) -> SupportTransform {
        resolve_transform(&self.transform, self.offset)
    }

    /// Map a support-local point through the composed support transform:
    /// local scale, orientation yaw, then translation + clock offset.
    pub fn world_point(&self, local: [f32; 3]) -> [f32; 3] {
        let transform = self.resolved_transform();
        let scaled = [
            local[0] * transform.scale[0],
            local[1] * transform.scale[1],
            local[2] * transform.scale[2],
        ];
        let yaw = transform.orientation[1];
        let (sin, cos) = yaw.sin_cos();
        [
            transform.translation[0] + scaled[0] * cos + scaled[2] * sin,
            transform.translation[1] + scaled[1],
            transform.translation[2] - scaled[0] * sin + scaled[2] * cos,
        ]
    }

    /// Convert a support-local capsule into world space through this layer's
    /// resolved support transform (translation + clock-derived offset + yaw;
    /// extent scale is footprint/height metadata, not a shape multiplier).
    /// Alpha attenuates non-opaque layers.
    pub fn compose_capsule(&self, capsule: &Capsule) -> Option<Capsule> {
        if !self.visible || self.alpha <= 0.0 {
            return None;
        }
        let transform = self.resolved_transform();
        let yaw = transform.orientation[1];
        let (sin, cos) = yaw.sin_cos();
        let point = |p: [f32; 3]| -> [f32; 3] {
            [
                transform.translation[0] + p[0] * cos + p[2] * sin,
                transform.translation[1] + p[1],
                transform.translation[2] - p[0] * sin + p[2] * cos,
            ]
        };
        let mut out = capsule.clone();
        out.a = point(capsule.a);
        out.b = point(capsule.b);
        if self.composition != CompositionRelation::Opaque {
            out.material.emission *= self.alpha.clamp(0.0, 1.0);
        }
        Some(out)
    }

    /// World capsule -> support-local capsule (inverse resolved translation +
    /// yaw). Pairs with `compose_capsule` for a bit-exact round-trip at the
    /// current clock.
    pub fn local_capsule(&self, capsule: &Capsule) -> Capsule {
        let transform = self.resolved_transform();
        let yaw = transform.orientation[1];
        let (sin, cos) = yaw.sin_cos();
        let point = |p: [f32; 3]| -> [f32; 3] {
            let dx = p[0] - transform.translation[0];
            let dy = p[1] - transform.translation[1];
            let dz = p[2] - transform.translation[2];
            [dx * cos - dz * sin, dy, dx * sin + dz * cos]
        };
        let mut out = capsule.clone();
        out.a = point(capsule.a);
        out.b = point(capsule.b);
        out
    }
}

/// Deterministic per-frame composition of the one process timeline.
#[derive(Clone, Debug, PartialEq)]
pub struct PresentationFrame {
    pub clock: ProcessClock,
    pub layers: Vec<ComposedLayer>,
}

impl PresentationFrame {
    pub fn compose(timeline: &ProcessTimeline) -> Self {
        let samples = timeline.sample_tracks();
        let mut layers = Vec::with_capacity(timeline.set.processes.len());
        for (process, (_, state, track)) in timeline.set.processes.iter().zip(samples.into_iter()) {
            let world = process.is_world_geometry();
            let observer_attached = process.is_observer_attached();
            layers.push(ComposedLayer {
                id: process.id,
                world,
                observer_attached,
                free: !world && !observer_attached,
                attachment: process.attachment,
                temporal: process.temporal,
                transform: process.support_transform,
                offset: state.offset,
                alpha: state.alpha,
                visible: state.visible && state.alpha > 0.0,
                composition: process.composition,
                provenance: process.provenance,
                material: process.material,
                form: process.form,
                emission: process.emission,
                depth: process.depth,
                relief: process.relief,
                phase: state.phase,
                track,
            });
        }
        layers.sort_by_key(|layer| layer.id);
        Self {
            clock: timeline.set.clock,
            layers,
        }
    }

    pub fn layer(&self, id: u32) -> Option<&ComposedLayer> {
        self.layers.iter().find(|layer| layer.id == id)
    }

    pub fn world_layers(&self) -> impl Iterator<Item = &ComposedLayer> {
        self.layers.iter().filter(|layer| layer.world)
    }

    pub fn observer_layers(&self) -> impl Iterator<Item = &ComposedLayer> {
        self.layers
            .iter()
            .filter(|layer| layer.observer_attached)
    }

    pub fn free_layers(&self) -> impl Iterator<Item = &ComposedLayer> {
        self.layers.iter().filter(|layer| layer.free)
    }

    /// Digest of rendered/recorded world geometry only. Observer-attached and
    /// free layers cannot alter it (no HUD/actor/viewmodel leak into the world).
    pub fn world_digest(&self) -> String {
        let mut hasher = Sha256::new();
        hasher.update(b"rheo-presentation-world/1");
        for layer in self.world_layers() {
            let bytes = serde_json::to_vec(&(
                layer.id,
                layer.attachment,
                layer.temporal,
                &layer.transform,
                layer.offset,
                layer.alpha,
                layer.composition,
                &layer.provenance,
                layer.material,
                layer.form,
            ))
            .unwrap_or_default();
            hasher.update((bytes.len() as u64).to_le_bytes());
            hasher.update(&bytes);
        }
        hasher
            .finalize()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect()
    }

    /// Recorded per-layer projection with world/observer/free separation.
    pub fn recorded_json(&self) -> Value {
        let entry = |layer: &ComposedLayer| {
            serde_json::json!({
                "id": layer.id,
                "attachment": serde_json::to_value(layer.attachment).unwrap_or(Value::Null),
                "temporal": serde_json::to_value(layer.temporal).unwrap_or(Value::Null),
                "transform": serde_json::to_value(layer.resolved_transform()).unwrap_or(Value::Null),
                "alpha": layer.alpha,
                "visible": layer.visible,
                "composition": serde_json::to_value(layer.composition).unwrap_or(Value::Null),
                "provenance": serde_json::to_value(layer.provenance).unwrap_or(Value::Null),
                "material": layer.material,
                "form": layer.form,
                "emission": layer.emission,
                "phase": layer.phase,
                "depth": layer.depth,
                "relief": layer.relief,
            })
        };
        serde_json::json!({
            "schema": "rheo-presentation/1",
            "clock": serde_json::to_value(self.clock).unwrap_or(Value::Null),
            "world": self.world_layers().map(entry).collect::<Vec<_>>(),
            "observer_attached": self.observer_layers().map(entry).collect::<Vec<_>>(),
            "free": self.free_layers().map(entry).collect::<Vec<_>>(),
            "world_digest": self.world_digest(),
        })
    }

    pub fn summary_json(&self) -> Value {
        serde_json::json!({
            "schema": "rheo-presentation/1",
            "clock": serde_json::to_value(self.clock).unwrap_or(Value::Null),
            "world": self.world_layers().count(),
            "observer_attached": self.observer_layers().count(),
            "free": self.free_layers().count(),
            "visible": self.layers.iter().filter(|layer| layer.visible).count(),
            "world_digest": self.world_digest(),
        })
    }

    /// Run-manifest presentation record: summary counts/digest plus the full
    /// per-layer world/observer/free records.
    pub fn manifest_json(&self) -> Value {
        let mut value = self.summary_json();
        if let Some(object) = value.as_object_mut() {
            object.insert("records".into(), self.recorded_json());
        }
        value
    }

    /// Trace presentation record: same layer projection with schema marker.
    pub fn trace_fields(&self) -> Value {
        let mut value = self.recorded_json();
        if let Some(object) = value.as_object_mut() {
            object.insert(
                "presentation_schema".into(),
                Value::String("rheo-presentation/1".into()),
            );
        }
        value
    }

    /// Viewport/HUD opacity from the observer-attached viewport layer.
    pub fn viewport_opacity(&self, ids: &RuntimeLayerIds) -> f32 {
        self.layer(ids.viewport)
            .filter(|layer| layer.observer_attached && layer.visible)
            .map_or(0.0, |layer| layer.alpha.clamp(0.0, 1.0))
    }

    /// Overlay quad rect/opacity from the observer-attached overlay layer,
    /// derived from its support transform (screen-pixel centre/half extent).
    pub fn overlay_rect(
        &self,
        ids: &RuntimeLayerIds,
        width: u32,
        height: u32,
    ) -> Option<([f32; 4], f32)> {
        let id = ids.overlay?;
        let layer = self.layer(id)?;
        if !layer.observer_attached || !layer.visible {
            return None;
        }
        let transform = layer.resolved_transform();
        let w = width.max(1) as f32;
        let h = height.max(1) as f32;
        let cx = transform.translation[0];
        let cy = transform.translation[1];
        let hx = transform.scale[0].abs();
        let hy = transform.scale[1].abs();
        Some((
            [
                (cx - hx) / w,
                (cy - hy) / h,
                (cx + hx) / w,
                (cy + hy) / h,
            ],
            layer.alpha.clamp(0.0, 1.0),
        ))
    }

    /// Bind world-space capsule payloads to one process id in that layer's
    /// support-local frame, ready for `compose_capsules`.
    pub fn local_capsules(&self, id: u32, capsules: &[Capsule]) -> Vec<Capsule> {
        match self.layer(id) {
            Some(layer) => capsules.iter().map(|c| layer.local_capsule(c)).collect(),
            None => capsules.to_vec(),
        }
    }

    /// World geometry billboards composed from the world process records'
    /// support transforms/alpha; observer/free records never enter this list.
    pub fn compose_billboards(
        &self,
        style: &StyleData,
        ids: &RuntimeLayerIds,
        taken_supports: &[[f32; 3]],
    ) -> Vec<BillboardSprite> {
        style
            .billboards
            .iter()
            .zip(ids.billboards.iter().copied())
            .filter(|(board, _)| {
                !taken_supports.iter().any(|support| {
                    (support[0] - board.position[0]).abs() < 0.05
                        && (support[2] - board.position[2]).abs() < 0.05
                })
            })
            .filter_map(|(board, id)| {
                let layer = self.layer(id)?;
                if !layer.world || !layer.visible {
                    return None;
                }
                let transform = layer.resolved_transform();
                let up_len = (transform.orientation[0].powi(2)
                    + transform.orientation[1].powi(2)
                    + transform.orientation[2].powi(2))
                .sqrt();
                let up = if up_len > 1.0e-6 {
                    [
                        transform.orientation[0] / up_len,
                        transform.orientation[1] / up_len,
                        transform.orientation[2] / up_len,
                    ]
                } else {
                    board.up
                };
                let alpha = layer.alpha.clamp(0.0, 1.0);
                let mut rgba = board.rgba.clone();
                if alpha < 1.0 {
                    for pixel in rgba.chunks_exact_mut(4) {
                        pixel[3] = ((pixel[3] as f32) * alpha).round().clamp(0.0, 255.0) as u8;
                    }
                }
                Some(BillboardSprite {
                    position: transform.translation,
                    up,
                    width: (2.0 * transform.scale[0].abs()).max(board.width.min(0.01)),
                    height: (2.0 * transform.scale[1].abs()).max(board.height.min(0.01)),
                    width_px: board.width_px,
                    height_px: board.height_px,
                    rgba,
                })
            })
            .collect()
    }
}

/// Compose support-local capsule payloads bound to process ids through the one
/// composition law. Unbound payloads (entities without a process record yet)
/// keep their transient geometry without silently joining the process timeline.
pub fn compose_capsules(
    frame: &PresentationFrame,
    bound: &[(u32, Vec<Capsule>)],
    unbound: &[Capsule],
) -> Vec<Capsule> {
    let mut out = Vec::new();
    for (id, capsules) in bound {
        let Some(layer) = frame.layer(*id) else {
            continue;
        };
        for capsule in capsules {
            if let Some(composed) = layer.compose_capsule(capsule) {
                out.push(composed);
            }
        }
    }
    out.extend(unbound.iter().cloned());
    out
}

/// World-only capsule composition used by world geometry consumers.
pub fn compose_world_capsules(
    frame: &PresentationFrame,
    bound: &[(u32, Vec<Capsule>)],
) -> Vec<Capsule> {
    let mut out = Vec::new();
    for (id, capsules) in bound {
        let Some(layer) = frame.layer(*id) else {
            continue;
        };
        if !layer.world {
            continue;
        }
        for capsule in capsules {
            if let Some(composed) = layer.compose_capsule(capsule) {
                out.push(composed);
            }
        }
    }
    out
}

pub fn default_hud_process(timeline: &mut ProcessTimeline, width: u32, height: u32) -> Result<u32, String> {
    let id = timeline.next_id();
    timeline.ingest(process_runtime::hud_process(
        id,
        &HudStyle::default(),
        width,
        height,
        0,
    ))?;
    Ok(id)
}

/// Refresh one observer-attached overlay process in place (window resize or
/// changed overlay rect). Keeps its id, material and provenance continuous.
pub fn refresh_overlay_layer(
    timeline: &mut ProcessTimeline,
    id: Option<u32>,
    overlay: &PlayOverlay,
    width: u32,
    height: u32,
) -> Result<(), String> {
    let Some(id) = id else {
        return Ok(());
    };
    let material = timeline
        .set
        .processes
        .iter()
        .find(|process| process.id == id)
        .map_or(0, |process| process.material);
    let record = overlay_process(id, overlay, width, height, material);
    record.validate()?;
    if let Some(slot) = timeline
        .set
        .processes
        .iter_mut()
        .find(|process| process.id == id)
    {
        *slot = record;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::overlay::HudStyle;
    use crate::play::{ActionKind, Billboard};
    use rheo_dzog::process::ProcessBranch;

    fn timeline() -> ProcessTimeline {
        ProcessTimeline::empty(ProcessClock::at_zero(30.0).unwrap()).unwrap()
    }

    fn actor() -> SessionActor {
        SessionActor {
            position: [1.0, 0.5, -2.0],
            yaw: 0.4,
            radius: 0.3,
            distance: 0.0,
            speed: 0.0,
        }
    }

    fn style() -> StyleData {
        let mut style = StyleData::default();
        style.weapons = crate::play::default_weapons();
        style.hud = HudStyle::default();
        style.billboards = vec![Billboard {
            position: [2.0, 1.0, 3.0],
            up: [0.0, 1.0, 0.0],
            height: 0.5,
            width: 0.4,
            rgba: vec![255; 4],
            width_px: 1,
            height_px: 1,
            provenance: "observed-crop/inferred-support".into(),
        }];
        style
    }

    fn interactable() -> Interactable {
        Interactable {
            position: [0.5, 0.0, -1.0],
            radius: 1.2,
            action: ActionKind::Pickup,
            state: 0,
            span: 0.0,
        }
    }

    fn overlay() -> PlayOverlay {
        PlayOverlay {
            rect: [0.1, 0.2, 0.5, 0.7],
            width: 1,
            height: 1,
            rgba: vec![128; 4],
        }
    }

    fn with_layers() -> (ProcessTimeline, RuntimeLayerIds, SessionActor, StyleData, Vec<Interactable>) {
        let mut tl = timeline();
        let actor = actor();
        let style = style();
        let items = vec![interactable()];
        let mut overlay = overlay();
        overlay.rgba = vec![128; 4];
        let ids = ingest_runtime_layers(
            &mut tl,
            RuntimeLayerInputs {
                style: Some(&style),
                actor: Some(&actor),
                interactables: &items,
                overlay: Some(&overlay),
                width: 640,
                height: 360,
            },
        )
        .unwrap();
        (tl, ids, actor, style, items)
    }

    #[test]
    fn deterministic_timeline_composition_applies_clock_alpha_and_offset() {
        let (mut tl, ids, actor, style, items) = with_layers();
        let mut frame_clock = crate::scene_runtime::FrameClock::new(30.0);
        for _ in 0..15 {
            frame_clock.advance();
            tl.sync_frame_clock(&frame_clock).unwrap();
        }
        refresh_runtime_layers(&mut tl, &ids, Some(&style), Some(&actor), &items).unwrap();
        let a = PresentationFrame::compose(&tl);
        let b = PresentationFrame::compose(&tl);
        assert_eq!(a, b);
        assert_eq!(a.world_digest(), b.world_digest());
        // Every runtime process was ingested through the one normal form.
        for id in ids.all() {
            let layer = a.layer(id).expect("runtime layer present");
            assert!(layer.transform.translation.iter().all(|v| v.is_finite()));
            assert!((0.0..=1.0).contains(&layer.alpha));
            layer.provenance.validate().or_else(|_| {
                assert!(layer.observer_attached);
                Ok::<(), String>(())
            }).unwrap();
        }
        // Observer-attached layers stay fixed to the clock; free/world layers
        // derive their state from the one master clock (no per-object timer).
        let viewport = a.layer(ids.viewport).unwrap();
        assert!(viewport.observer_attached);
        assert_eq!(viewport.alpha, 1.0);
        assert_eq!(viewport.offset, [0.0; 3]);
        assert!(viewport.composition == CompositionRelation::Blend);
        // Determinism across two fresh timelines with identical inputs.
        let (tl2, _, _, _, _) = with_layers();
        let c = PresentationFrame::compose(&tl2);
        assert_eq!(a.world_digest(), c.world_digest());
    }

    #[test]
    fn world_vs_observer_separation_in_rendered_and_recorded_layers() {
        let (mut tl, ids, actor, style, items) = with_layers();
        let base = PresentationFrame::compose(&tl);
        let world_digest = base.world_digest();
        let recorded = base.recorded_json();
        assert!(recorded["world"].as_array().unwrap().len() >= 2);
        assert!(recorded["observer_attached"].as_array().unwrap().len() >= 2);
        assert!(recorded["free"].as_array().unwrap().len() >= 2);
        // Observer/free layers never appear in world layers or world digest.
        for layer in base.world_layers() {
            assert!(layer.world && !layer.observer_attached);
        }
        for layer in base.observer_layers() {
            assert!(layer.observer_attached && !layer.world);
        }
        for layer in base.free_layers() {
            assert!(layer.free && !layer.world && !layer.observer_attached);
        }
        // Adding/changing observer/free runtime state cannot alter world digest.
        let mut changed_actor = actor.clone();
        changed_actor.position = [9.0, 0.0, 9.0];
        changed_actor.yaw = 1.7;
        refresh_runtime_layers(&mut tl, &ids, Some(&style), Some(&changed_actor), &items).unwrap();
        let moved = PresentationFrame::compose(&tl);
        assert_eq!(moved.world_digest(), world_digest);
        // Rendered billboards are world-only; an observer record with the same
        // id/geometry is rejected by the selected scope.
        let sprites = base.compose_billboards(&style, &ids, &[]);
        assert_eq!(sprites.len(), 1);
        assert_eq!(sprites[0].position, [2.0, 1.0, 3.0]);
        let mut spoofed = base.clone();
        let bill_id = ids.billboards[0];
        for layer in &mut spoofed.layers {
            if layer.id == bill_id {
                layer.world = false;
                layer.observer_attached = true;
            }
        }
        assert!(spoofed.compose_billboards(&style, &ids, &[]).is_empty());
        // Overlay/HUD require the observer-attached layers.
        let (rect, alpha) = base.overlay_rect(&ids, 640, 360).unwrap();
        assert!((rect[0] - overlay().rect[0]).abs() < 1.0e-5);
        assert!((rect[1] - overlay().rect[1]).abs() < 1.0e-5);
        assert!((rect[2] - overlay().rect[2]).abs() < 1.0e-5);
        assert!((rect[3] - overlay().rect[3]).abs() < 1.0e-5);
        assert_eq!(alpha, 1.0);
        assert_eq!(base.viewport_opacity(&ids), 1.0);
        let digest_recorded = recorded["world_digest"].as_str().unwrap();
        assert_eq!(digest_recorded, world_digest);
    }

    #[test]
    fn branch_restore_round_trip_replays_presentation_and_manifest() {
        let (mut tl, ids, actor, style, items) = with_layers();
        let mut frame_clock = crate::scene_runtime::FrameClock::new(30.0);
        for _ in 0..10 {
            frame_clock.advance();
            tl.sync_frame_clock(&frame_clock).unwrap();
        }
        refresh_runtime_layers(&mut tl, &ids, Some(&style), Some(&actor), &items).unwrap();
        let branch = tl.branch().unwrap();
        let bytes = branch.encode().unwrap();
        let decoded = ProcessBranch::decode(&bytes).unwrap();
        let frame = PresentationFrame::compose(&tl);
        let manifest = tl.manifest_json();
        let trace = tl.trace_fields();
        for _ in 0..25 {
            frame_clock.advance();
            tl.sync_frame_clock(&frame_clock).unwrap();
        }
        tl.rebase_frame_clock(&frame_clock).unwrap();
        let later = PresentationFrame::compose(&tl);
        assert_ne!(later.clock.epoch, frame.clock.epoch);
        // Returning to the branch clock re-derives bit-exact presentation.
        let returned = tl.replay_at(branch.clock.time_s).unwrap();
        assert_eq!(returned, tl.replay_at(frame.clock.time_s).unwrap());
        tl.restore(&decoded).unwrap();
        let restored = PresentationFrame::compose(&tl);
        assert_eq!(restored, frame);
        assert_eq!(tl.manifest_json(), manifest);
        assert_eq!(tl.trace_fields(), trace);
        assert_eq!(tl.branch().unwrap().encode().unwrap(), bytes);
    }

    #[test]
    fn capsule_composition_uses_process_support_transform_alpha_and_visibility() {
        let (tl, ids, actor, _, _) = with_layers();
        let frame = PresentationFrame::compose(&tl);
        let id = ids.actor.unwrap();
        let layer = frame.layer(id).unwrap();
        let local = Capsule::new(
            [0.0, 0.9, 0.0],
            [0.0, 1.45, 0.0],
            actor.radius,
            [0.85, 0.32, 0.18],
            0.0,
        );
        let world = layer.compose_capsule(&local).unwrap();
        let transform = layer.resolved_transform();
        let yaw = transform.orientation[1];
        let expected = [
            transform.translation[0] + local.a[2] * yaw.sin(),
            transform.translation[1] + local.a[1],
            transform.translation[2] + local.a[2] * yaw.cos(),
        ];
        assert!((world.a[0] - expected[0]).abs() < 1.0e-5);
        assert!((world.a[1] - expected[1]).abs() < 1.0e-5);
        assert!((world.a[2] - expected[2]).abs() < 1.0e-5);
        let round = layer.compose_capsule(&layer.local_capsule(&world)).unwrap();
        assert_eq!(round.a.map(f32::to_bits), world.a.map(f32::to_bits));
        assert_eq!(round.b.map(f32::to_bits), world.b.map(f32::to_bits));
        let mut hidden = frame.clone();
        for l in &mut hidden.layers {
            if l.id == id {
                l.visible = false;
            }
        }
        assert!(hidden.layer(id).unwrap().compose_capsule(&local).is_none());
        let world_caps = compose_world_capsules(&frame, &[(id, vec![local.clone()])]);
        assert!(world_caps.is_empty());
    }

    #[test]
    fn manifest_and_trace_carry_process_records_world_observer_split() {
        let (tl, ids, _, _, _) = with_layers();
        let manifest = tl.manifest_json();
        let trace = tl.trace_fields();
        assert_eq!(manifest["schema"], rheo_dzog::process::PROCESS_SCHEMA);
        assert_eq!(trace["process_schema"], rheo_dzog::process::PROCESS_SCHEMA);
        assert_eq!(manifest["source"], "empty");
        assert_eq!(manifest["world"].as_u64(), Some(2));
        assert_eq!(manifest["observer_attached"].as_u64(), Some(2 + ids.held.len() as u64));
        assert_eq!(manifest["free"].as_u64(), Some(2));
        assert_eq!(manifest["world_digest"], trace["world_digest"]);
        assert!(!manifest["world_digest"].as_str().unwrap().is_empty());
        let frame = PresentationFrame::compose(&tl);
        let summary = frame.summary_json();
        assert_eq!(summary["world"].as_u64(), Some(2));
        assert_eq!(summary["observer_attached"].as_u64(), manifest["observer_attached"].as_u64());
        assert_eq!(summary["free"].as_u64(), Some(2));
        let recorded = frame.recorded_json();
        assert_eq!(recorded["schema"], "rheo-presentation/1");
        assert_eq!(recorded["world_digest"], summary["world_digest"]);
        assert_eq!(recorded["world"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn presentation_manifest_and_trace_records_separate_world_observer() {
        let (tl, ids, _, _, _) = with_layers();
        let frame = PresentationFrame::compose(&tl);
        let manifest = frame.manifest_json();
        let trace = frame.trace_fields();
        assert_eq!(manifest["schema"], "rheo-presentation/1");
        assert_eq!(manifest["records"]["schema"], "rheo-presentation/1");
        assert_eq!(manifest["records"]["world_digest"], trace["world_digest"]);
        assert_eq!(trace["presentation_schema"], "rheo-presentation/1");
        assert_eq!(
            manifest["records"]["world"].as_array().unwrap().len(),
            frame.world_layers().count()
        );
        assert_eq!(
            manifest["records"]["observer_attached"].as_array().unwrap().len(),
            frame.observer_layers().count()
        );
        assert_eq!(
            manifest["records"]["free"].as_array().unwrap().len(),
            frame.free_layers().count()
        );
        let observer_ids: Vec<u64> = frame
            .observer_layers()
            .map(|layer| u64::from(layer.id))
            .collect();
        let world_ids: Vec<u64> = trace["world"]
            .as_array()
            .unwrap()
            .iter()
            .map(|entry| entry["id"].as_u64().unwrap())
            .collect();
        for id in observer_ids {
            assert!(!world_ids.contains(&id), "observer id {id} leaked into world records");
        }
        // Every emitted record carries support transform, alpha, composition
        // and provenance (never a layer-type branch).
        for entry in trace["world"]
            .as_array()
            .unwrap()
            .iter()
            .chain(trace["observer_attached"].as_array().unwrap())
            .chain(trace["free"].as_array().unwrap())
        {
            assert!(entry["transform"]["translation"].is_array());
            assert!(entry["alpha"].is_number());
            assert!(entry["composition"].is_string());
            assert!(entry["provenance"].is_object());
        }
        // Refreshing the overlay process keeps its id and updates its rect.
        let mut overlay_moved = overlay();
        overlay_moved.rect = [0.25, 0.1, 0.75, 0.5];
        let mut tl = tl;
        refresh_overlay_layer(&mut tl, ids.overlay, &overlay_moved, 640, 360).unwrap();
        let moved = PresentationFrame::compose(&tl);
        let (rect, alpha) = moved.overlay_rect(&ids, 640, 360).unwrap();
        assert!((rect[0] - 0.25).abs() < 1.0e-5);
        assert!((rect[2] - 0.75).abs() < 1.0e-5);
        assert_eq!(alpha, 1.0);
        assert_eq!(moved.world_digest(), frame.world_digest());
    }

    #[test]
    fn body_plan_layer_and_clock_offset_compose_without_world_leakage() {
        let (tl, ids, _, _, _) = with_layers();
        let mut frame = PresentationFrame::compose(&tl);
        let body_id = ids.body_plan.expect("body plan process");
        let body = frame.layer(body_id).unwrap().clone();
        assert!(body.free && !body.world && !body.observer_attached);
        assert!(body.provenance.origin == Origin::Inferred);
        // A clock-derived support-local offset and alpha fold into capsule
        // composition and invert bit-exactly through local_capsule.
        let local = Capsule::new([0.0, 0.4, 0.0], [0.0, 1.0, 0.0], 0.25, [0.5, 0.4, 0.3], 0.6);
        for layer in &mut frame.layers {
            if layer.id == body_id {
                layer.offset = [0.0, 0.25, 0.0];
                layer.alpha = 0.5;
                layer.composition = CompositionRelation::Blend;
            }
        }
        let layer = frame.layer(body_id).unwrap();
        let world = layer.compose_capsule(&local).unwrap();
        assert!((world.a[1] - (layer.transform.translation[1] + 0.4 + 0.25)).abs() < 1.0e-5);
        assert!((world.material.emission - local.material.emission * 0.5).abs() < 1.0e-5);
        let round = layer.compose_capsule(&layer.local_capsule(&world)).unwrap();
        assert_eq!(round.a.map(f32::to_bits), world.a.map(f32::to_bits));
        assert_eq!(round.b.map(f32::to_bits), world.b.map(f32::to_bits));
        // World-only composition rejects the free body-plan layer; changing
        // observer/free offsets/alpha cannot change the world digest/digest.
        let world_before = frame.world_digest();
        assert!(compose_world_capsules(&frame, &[(body_id, vec![local.clone()])]).is_empty());
        for layer in &mut frame.layers {
            if !layer.world {
                layer.offset = [3.0, 2.0, 1.0];
                layer.alpha = 0.1;
            }
        }
        assert_eq!(frame.world_digest(), world_before);
    }
}
