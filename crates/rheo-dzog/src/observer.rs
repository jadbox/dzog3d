//! Deterministic observer record of a source capture.
//!
//! The observer is the measurer of the holomovement: it carries the per-view
//! projective camera motor, coverage/uncertainty, observer/HUD mask summary,
//! attention and optical-motion summary, plus cross-frame route/cycle closure,
//! causal intervals and explicit refusal. It is pure, deterministic and
//! idempotent; missing inputs stay `None` and are never invented.
//!
//! Observer-attached supports (HUD/viewmodel) are represented separately from
//! world geometry and never enter the world seed. This record is the shared
//! time base on which the later wholeness and biome phases build.

use rheo_algebra::pga::Pga3;
use serde::{Deserialize, Serialize};

use crate::capture::{CaptureModel, CaptureView, view_motor};
use crate::implicate::{
    SeedAppearanceBand, SeedFeature, SeedMaterial, SeedMotor, SeedPlane,
};
use crate::provenance::Origin;

/// Schema tag of an observer record.
pub const OBSERVER_SCHEMA: &str = "dzog.observer/1";
/// Endpoint distance fraction of path length below which a route is treated
/// as a closed cycle candidate. Named prior; the closure residual is always
/// reported even when a cycle is not detected.
pub const LOOP_EXTENT_FRACTION: f32 = 0.15;
/// Minimum traveled extent (metres) before a returning route is considered a
/// cycle rather than a stationary/jittering camera. Named prior.
pub const LOOP_MIN_EXTENT_M: f32 = 0.5;
/// Minimum world coverage below which an observer record refuses to claim an
/// observed world.
pub const MIN_OBSERVER_COVERAGE: f32 = 1.0e-4;
/// Deterministic ids for the first extracted observer-attached supports. Ids
/// are debug/selection handles; composition uses their attachment relations.
pub const VIEWPORT_ATTACHMENT_ID: u32 = 0;
pub const HELD_ATTACHMENT_ID: u32 = 1;
/// Layer class codes for per-cell observer segmentation.
pub const LAYER_WORLD_STATIC: u8 = 0;
pub const LAYER_VIEWPORT: u8 = 1;
pub const LAYER_HELD: u8 = 2;
pub const LAYER_DYNAMIC_WORLD: u8 = 3;
pub const LAYER_UNKNOWN: u8 = 4;
pub const LAYER_CLASSES: usize = 5;
/// Per-cell provenance codes for layer masks.
pub const LAYER_ORIGIN_OBSERVED: u8 = 0;
pub const LAYER_ORIGIN_INFERRED: u8 = 1;
pub const LAYER_ORIGIN_UNKNOWN: u8 = 2;

/// Per-cell occlusion ordering: 0 nearest the observer, larger values behind.
/// Viewport HUD is nearest, then camera-local held geometry, then dynamic
/// world actors, then static world; unknown cells are unobserved (last).
pub const OCCLUSION_VIEWPORT: u8 = 0;
pub const OCCLUSION_HELD: u8 = 1;
pub const OCCLUSION_DYNAMIC_WORLD: u8 = 2;
pub const OCCLUSION_WORLD_STATIC: u8 = 3;
pub const OCCLUSION_UNKNOWN: u8 = 4;

/// Canonical occlusion order for one layer class code.
pub fn class_occlusion_order(class: u8) -> u8 {
    match class {
        LAYER_VIEWPORT => OCCLUSION_VIEWPORT,
        LAYER_HELD => OCCLUSION_HELD,
        LAYER_DYNAMIC_WORLD => OCCLUSION_DYNAMIC_WORLD,
        LAYER_WORLD_STATIC => OCCLUSION_WORLD_STATIC,
        _ => OCCLUSION_UNKNOWN,
    }
}

/// Held-out calibration and leak-check report for one observer record.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ObserverHoldoutReport {
    pub split_frame: usize,
    pub train_frames: usize,
    pub heldout_frames: usize,
    /// Page confidence threshold calibrated on the train block.
    pub confidence_threshold: f32,
    /// Page alpha threshold calibrated on the train block.
    pub alpha_threshold: f32,
    pub train_precision: f32,
    pub train_recall: f32,
    pub heldout_precision: f32,
    pub heldout_recall: f32,
    pub heldout_page_leaks: usize,
    pub heldout_world_leaks: usize,
    pub heldout_provenance_mismatches: usize,
    pub heldout_occlusion_mismatches: usize,
    pub provenance: Origin,
}

fn page_scores(
    pages: &[AttachmentPage],
    confidence_threshold: f32,
    alpha_threshold: f32,
) -> (usize, usize, usize) {
    let mut true_positive = 0usize;
    let mut false_positive = 0usize;
    let mut false_negative = 0usize;
    for page in pages {
        let expected = page.coverage > 0.0;
        let predicted = page.confidence >= confidence_threshold
            && page.alpha.unwrap_or(1.0) >= alpha_threshold;
        match (predicted, expected) {
            (true, true) => true_positive += 1,
            (true, false) => false_positive += 1,
            (false, true) => false_negative += 1,
            (false, false) => {}
        }
    }
    (true_positive, false_positive, false_negative)
}

fn precision_recall(tp: usize, fp: usize, fneg: usize) -> (f32, f32) {
    let precision = if tp + fp == 0 {
        1.0
    } else {
        tp as f32 / (tp + fp) as f32
    };
    let recall = if tp + fneg == 0 {
        1.0
    } else {
        tp as f32 / (tp + fneg) as f32
    };
    (precision, recall)
}

/// Calibrate attachment-page confidence/alpha thresholds on a contiguous train
/// block of frames and evaluate them on a contiguous held-out block. Also
/// reports held-out leaks: attachment pages claiming absent coverage, world
/// cells with mismatched observed provenance, and invalid occlusion ordering.
/// No random split is used (held-out is a contiguous temporal block).
pub fn evaluate_observer_holdout(
    record: &ObserverRecord,
    split_frame: usize,
) -> Result<ObserverHoldoutReport, String> {
    for layer in &record.layers {
        layer.validate()?;
    }
    for attachment in &record.attachments {
        attachment.validate()?;
    }
    let frames = record.layers.len();
    if frames < 2 || split_frame == 0 || split_frame >= frames {
        return Err("observer holdout needs at least one train and one held-out frame".into());
    }
    if record.frames.len() != frames {
        return Err("observer holdout layer/frame counts differ".into());
    }
    // Grid search thresholds maximizing train F1 (deterministic lexicographic).
    let mut best = (0.0f32, 0.0f32, -1.0f32, 1.0f32, 1.0f32);
    for ci in 0..=20 {
        for ai in 0..=20 {
            let ct = ci as f32 * 0.05;
            let at = ai as f32 * 0.05;
            let mut tp = 0usize;
            let mut fp = 0usize;
            let mut fneg = 0usize;
            for attachment in &record.attachments {
                let end = attachment.pages.len().min(split_frame);
                let (t, f, n) = page_scores(&attachment.pages[..end], ct, at);
                tp += t;
                fp += f;
                fneg += n;
            }
            let (precision, recall) = precision_recall(tp, fp, fneg);
            let f1 = if precision + recall > 0.0 {
                2.0 * precision * recall / (precision + recall)
            } else {
                0.0
            };
            if f1 > best.2
                || ((f1 - best.2).abs() < 1.0e-6 && (ct + at) < (best.0 + best.1))
            {
                best = (ct, at, f1, precision, recall);
            }
        }
    }
    let (confidence_threshold, alpha_threshold, _, _, _) = best;
    let mut train_tp = 0usize;
    let mut train_fp = 0usize;
    let mut train_fn = 0usize;
    let mut held_tp = 0usize;
    let mut held_fp = 0usize;
    let mut held_fn = 0usize;
    for attachment in &record.attachments {
        let split = attachment.pages.len().min(split_frame);
        let (t, f, n) = page_scores(
            &attachment.pages[..split],
            confidence_threshold,
            alpha_threshold,
        );
        train_tp += t;
        train_fp += f;
        train_fn += n;
        let (t, f, n) = page_scores(
            &attachment.pages[split..],
            confidence_threshold,
            alpha_threshold,
        );
        held_tp += t;
        held_fp += f;
        held_fn += n;
    }
    let (train_precision, train_recall) = precision_recall(train_tp, train_fp, train_fn);
    let (heldout_precision, heldout_recall) = precision_recall(held_tp, held_fp, held_fn);
    let mut page_leaks = 0usize;
    let mut world_leaks = 0usize;
    let mut provenance_mismatches = 0usize;
    let mut occlusion_mismatches = 0usize;
    for frame_index in split_frame..frames {
        let layer = &record.layers[frame_index];
        let cells = layer.class.len();
        let tolerance = 1.0 / cells.max(1) as f32 + 1.0e-4;
        let mut counts = [0usize; LAYER_CLASSES];
        for cell in 0..cells {
            let class = layer.class[cell];
            if class as usize >= LAYER_CLASSES {
                continue;
            }
            counts[class as usize] += 1;
            let observed = layer.provenance[cell] == LAYER_ORIGIN_OBSERVED;
            if observed != (class == LAYER_WORLD_STATIC) {
                world_leaks += 1;
            }
            if !layer.occlusion.is_empty()
                && layer.occlusion[cell] != class_occlusion_order(class)
            {
                occlusion_mismatches += 1;
            }
        }
        for index in 0..LAYER_CLASSES {
            let coverage = counts[index] as f32 / cells.max(1) as f32;
            if !layer.occlusion.is_empty() && (layer.coverage[index] - coverage).abs() > tolerance {
                provenance_mismatches += 1;
            }
        }
        for attachment in &record.attachments {
            if let Some(page) = attachment.pages.get(frame_index) {
                let class_code = if attachment.id == VIEWPORT_ATTACHMENT_ID {
                    LAYER_VIEWPORT
                } else {
                    LAYER_HELD
                };
                if !layer.occlusion.is_empty()
                    && (page.coverage - layer.coverage[class_code as usize]).abs() > tolerance
                {
                    page_leaks += 1;
                }
                if page.coverage > 0.0 {
                    match &page.observed_page {
                        Some(page_ref)
                            if page_ref.view_index as usize == frame_index
                                && page.alpha.is_some() => {}
                        _ => page_leaks += 1,
                    }
                }
            }
        }
    }
    Ok(ObserverHoldoutReport {
        split_frame,
        train_frames: split_frame,
        heldout_frames: frames - split_frame,
        confidence_threshold,
        alpha_threshold,
        train_precision,
        train_recall,
        heldout_precision,
        heldout_recall,
        heldout_page_leaks: page_leaks,
        heldout_world_leaks: world_leaks,
        heldout_provenance_mismatches: provenance_mismatches,
        heldout_occlusion_mismatches: occlusion_mismatches,
        provenance: Origin::Inferred,
    })
}

/// Multi-clip held-out calibration: applies the same attachment-page
/// confidence/alpha calibration across several records (each split at
/// `split_fraction` into contiguous train/held-out blocks), aggregates
/// held-out page P/R and sums leak checks. Used to verify named cues
/// generalize across counterfactual/held-out clips rather than one series.
pub fn evaluate_observer_holdout_multi(
    records: &[ObserverRecord],
    split_fraction: f32,
) -> Result<ObserverHoldoutReport, String> {
    if records.is_empty() {
        return Err("observer holdout multi: no records".into());
    }
    if !split_fraction.is_finite() || !(0.0..1.0).contains(&split_fraction) {
        return Err("observer holdout multi: split_fraction must be in [0,1)".into());
    }
    let mut splits = Vec::with_capacity(records.len());
    let mut train_frames_total = 0usize;
    let mut heldout_frames_total = 0usize;
    for record in records {
        for layer in &record.layers {
            layer.validate()?;
        }
        for attachment in &record.attachments {
            attachment.validate()?;
        }
        let frames = record.layers.len();
        if frames < 2 || record.frames.len() != frames {
            return Err("observer holdout multi: each record needs >=2 layers matching frames".into());
        }
        let split = ((frames as f32 * split_fraction).floor() as usize)
            .clamp(1, frames - 1);
        train_frames_total += split;
        heldout_frames_total += frames - split;
        splits.push((record, split));
    }
    let mut best = (0.0f32, 0.0f32, -1.0f32);
    for ci in 0..=20 {
        for ai in 0..=20 {
            let ct = ci as f32 * 0.05;
            let at = ai as f32 * 0.05;
            let mut tp = 0usize;
            let mut fp = 0usize;
            let mut fneg = 0usize;
            for (record, split) in &splits {
                for attachment in &record.attachments {
                    let end = attachment.pages.len().min(*split);
                    let (t, f, n) = page_scores(&attachment.pages[..end], ct, at);
                    tp += t;
                    fp += f;
                    fneg += n;
                }
            }
            let (precision, recall) = precision_recall(tp, fp, fneg);
            let f1 = if precision + recall > 0.0 {
                2.0 * precision * recall / (precision + recall)
            } else {
                0.0
            };
            if f1 > best.2
                || ((f1 - best.2).abs() < 1.0e-6 && (ct + at) < (best.0 + best.1))
            {
                best = (ct, at, f1);
            }
        }
    }
    let (ct, at, _) = best;
    let mut train_tp = 0usize;
    let mut train_fp = 0usize;
    let mut train_fn = 0usize;
    let mut held_tp = 0usize;
    let mut held_fp = 0usize;
    let mut held_fn = 0usize;
    let mut page_leaks = 0usize;
    let mut world_leaks = 0usize;
    let mut provenance_mismatches = 0usize;
    let mut occlusion_mismatches = 0usize;
    for (record, split) in &splits {
        for attachment in &record.attachments {
            let end = attachment.pages.len().min(*split);
            let (t, f, n) = page_scores(&attachment.pages[..end], ct, at);
            train_tp += t;
            train_fp += f;
            train_fn += n;
            let (t, f, n) = page_scores(&attachment.pages[end..], ct, at);
            held_tp += t;
            held_fp += f;
            held_fn += n;
        }
        for frame_index in *split..record.layers.len() {
            let layer = &record.layers[frame_index];
            let cells = layer.class.len();
            let tolerance = 1.0 / cells.max(1) as f32 + 1.0e-4;
            let mut counts = [0usize; LAYER_CLASSES];
            for cell in 0..cells {
                let class = layer.class[cell];
                if class as usize >= LAYER_CLASSES {
                    continue;
                }
                counts[class as usize] += 1;
                let observed = layer.provenance[cell] == LAYER_ORIGIN_OBSERVED;
                if observed != (class == LAYER_WORLD_STATIC) {
                    world_leaks += 1;
                }
                if !layer.occlusion.is_empty()
                    && layer.occlusion[cell] != class_occlusion_order(class)
                {
                    occlusion_mismatches += 1;
                }
            }
            for index in 0..LAYER_CLASSES {
                let coverage = counts[index] as f32 / cells.max(1) as f32;
                if !layer.occlusion.is_empty()
                    && (layer.coverage[index] - coverage).abs() > tolerance
                {
                    provenance_mismatches += 1;
                }
            }
            for attachment in &record.attachments {
                if let Some(page) = attachment.pages.get(frame_index) {
                    let class_code = if attachment.id == VIEWPORT_ATTACHMENT_ID {
                        LAYER_VIEWPORT
                    } else {
                        LAYER_HELD
                    };
                    if !layer.occlusion.is_empty()
                        && (page.coverage - layer.coverage[class_code as usize]).abs() > tolerance
                    {
                        page_leaks += 1;
                    }
                    if page.coverage > 0.0 {
                        match &page.observed_page {
                            Some(page_ref)
                                if page_ref.view_index as usize == frame_index
                                    && page.alpha.is_some() => {}
                            _ => page_leaks += 1,
                        }
                    }
                }
            }
        }
    }
    let (train_precision, train_recall) = precision_recall(train_tp, train_fp, train_fn);
    let (heldout_precision, heldout_recall) = precision_recall(held_tp, held_fp, held_fn);
    Ok(ObserverHoldoutReport {
        split_frame: splits[0].1,
        train_frames: train_frames_total,
        heldout_frames: heldout_frames_total,
        confidence_threshold: ct,
        alpha_threshold: at,
        train_precision,
        train_recall,
        heldout_precision,
        heldout_recall,
        heldout_page_leaks: page_leaks,
        heldout_world_leaks: world_leaks,
        heldout_provenance_mismatches: provenance_mismatches,
        heldout_occlusion_mismatches: occlusion_mismatches,
        provenance: Origin::Inferred,
    })
}

/// Explicit relation attaching a support to the observer frame. Viewport
/// supports use `viewport_transform`; camera-local held supports use
/// `local_motor` (composed with the observer camera motor). Renderers compose
/// through these transforms, never by semantic HUD/weapon branches.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AttachmentRelation {
    /// Row-major 3x3 viewport homography; identity is a fixed screen support.
    pub viewport_transform: [f32; 9],
    /// Camera-local PGA motor; `None` for a fixed viewport support.
    pub local_motor: Option<Pga3>,
    pub provenance: Origin,
}

impl AttachmentRelation {
    pub fn fixed_viewport() -> Self {
        Self {
            viewport_transform: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
            local_motor: None,
            provenance: Origin::Inferred,
        }
    }

    pub fn camera_local(local_motor: Pga3) -> Self {
        Self {
            viewport_transform: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
            local_motor: Some(local_motor),
            provenance: Origin::Inferred,
        }
    }

    /// Compose a camera-local support motor with the observer camera motor.
    /// Returns `None` for a viewport support, which is composed in screen space.
    pub fn compose_local(&self, camera_motor: &Pga3) -> Option<Pga3> {
        self.local_motor
            .as_ref()
            .map(|local| camera_motor.geo_mul(local))
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.viewport_transform.iter().any(|v| !v.is_finite()) {
            return Err("attachment viewport transform is not finite".into());
        }
        if let Some(local_motor) = &self.local_motor {
            if local_motor.blades.iter().any(|v| !v.is_finite()) {
                return Err("attachment local motor is not finite".into());
            }
        }
        Ok(())
    }
}

/// Observed-page reference into the source view evidence (no pixel copy):
/// the page lives in the OBSV frame at `view_index`, cropped by normalized
/// `bbox` on the layered grid.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ObservedPageRef {
    pub view_index: u32,
    pub grid_width: usize,
    pub grid_height: usize,
    pub bbox: Option<[f32; 4]>,
    pub provenance: Origin,
}

impl ObservedPageRef {
    pub fn validate(&self) -> Result<(), String> {
        if self.grid_width == 0 || self.grid_height == 0 {
            return Err("observed page ref grid is empty".into());
        }
        if let Some(bbox) = self.bbox {
            if bbox.iter().any(|v| !v.is_finite()) {
                return Err("observed page bbox is not finite".into());
            }
        }
        Ok(())
    }
}

/// One observed page/summary of an observer-attached support at one time.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AttachmentPage {
    pub time_s: f32,
    pub coverage: f32,
    /// Soft posterior-weighted matte coverage (estimated alpha).
    pub alpha: Option<f32>,
    pub bbox: Option<[f32; 4]>,
    pub confidence: f32,
    /// Observed-page carrier pointing at the source OBSV frame crop.
    #[serde(default)]
    pub observed_page: Option<ObservedPageRef>,
    pub provenance: Origin,
}

/// One per-cell layered observer mask frame (downsampled evidence grid).
/// `class` is the argmax posterior, `confidence` is the quantized maximum
/// posterior (0..=255), and `provenance` is the per-cell origin code.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ObserverLayerFrame {
    pub width: usize,
    pub height: usize,
    pub class: Vec<u8>,
    pub confidence: Vec<u8>,
    pub provenance: Vec<u8>,
    pub coverage: [f32; LAYER_CLASSES],
    /// Per-cell inferred occlusion order: 0 nearest the observer; larger
    /// values lie behind. Resolves the layered attachment/world stack.
    #[serde(default)]
    pub occlusion: Vec<u8>,
}

impl ObserverLayerFrame {
    pub fn validate(&self) -> Result<(), String> {
        if self.width == 0 || self.height == 0 {
            return Err("observer layer frame is empty".into());
        }
        let cells = self.width * self.height;
        if self.class.len() != cells
            || self.confidence.len() != cells
            || self.provenance.len() != cells
            || (!self.occlusion.is_empty() && self.occlusion.len() != cells)
        {
            return Err("observer layer frame arrays do not match its extent".into());
        }
        if self.class.iter().any(|class| *class as usize >= LAYER_CLASSES)
            || self.provenance.iter().any(|origin| *origin > LAYER_ORIGIN_UNKNOWN)
            || self.occlusion.iter().any(|order| *order > OCCLUSION_UNKNOWN)
            || self.coverage.iter().any(|value| !value.is_finite() || !(0.0..=1.0).contains(value))
        {
            return Err("observer layer frame carries an invalid class/provenance/coverage".into());
        }
        Ok(())
    }
}

/// Same Holon support records as world content, in an attached frame.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
pub struct AttachmentSupport {
    pub planes: Vec<SeedPlane>,
    pub materials: Vec<SeedMaterial>,
    pub features: Vec<SeedFeature>,
    pub motors: Vec<SeedMotor>,
    pub bands: Vec<SeedAppearanceBand>,
}

impl AttachmentSupport {
    pub fn validate(&self) -> Result<(), String> {
        for plane in &self.planes {
            if plane.normal.iter().chain(std::iter::once(&plane.offset)).any(|v| !v.is_finite())
                || !(0.0..=1.0).contains(&plane.aperture)
                || !(0.0..=1.0).contains(&plane.transmission)
            {
                return Err("attachment support plane is invalid".into());
            }
        }
        for material in &self.materials {
            material.validate()?;
        }
        for band in &self.bands {
            band.validate(self.materials.len())?;
        }
        for feature in &self.features {
            feature.validate(1, self.materials.len())?;
        }
        for motor in &self.motors {
            if motor.translation.iter().chain(motor.rotor.iter()).any(|v| !v.is_finite())
                || !motor.weight.is_finite()
                || motor.weight < 0.0
            {
                return Err("attachment support motor is invalid".into());
            }
            let len = (motor.rotor[0] * motor.rotor[0]
                + motor.rotor[1] * motor.rotor[1]
                + motor.rotor[2] * motor.rotor[2]
                + motor.rotor[3] * motor.rotor[3])
                .sqrt();
            if (len - 1.0).abs() > 1.0e-3 {
                return Err("attachment support motor rotor is not unit".into());
            }
        }
        Ok(())
    }
}

/// One observer-attached Holomovement substructure (HUD viewport or held item).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ObserverAttachment {
    pub id: u32,
    pub relation: AttachmentRelation,
    pub support: AttachmentSupport,
    pub pages: Vec<AttachmentPage>,
    /// Inferred occlusion order: 0 nearest the observer, larger values behind.
    pub occlusion_order: f32,
    pub provenance: Origin,
}

impl ObserverAttachment {
    pub fn validate(&self) -> Result<(), String> {
        self.relation.validate()?;
        self.support.validate()?;
        if !self.occlusion_order.is_finite() {
            return Err("attachment occlusion order is not finite".into());
        }
        for page in &self.pages {
            if !page.time_s.is_finite()
                || !page.coverage.is_finite()
                || !(0.0..=1.0).contains(&page.coverage)
                || !page.confidence.is_finite()
                || !(0.0..=1.0).contains(&page.confidence)
                || page
                    .alpha
                    .is_some_and(|alpha| !alpha.is_finite() || !(0.0..=1.0).contains(&alpha))
            {
                return Err("attachment page is invalid".into());
            }
            if let Some(observed_page) = &page.observed_page {
                observed_page.validate()?;
            }
        }
        Ok(())
    }
}

/// Named priors for source-paced demo walking: the observed capture's mean
/// optical-flow magnitude (pixels/frame at the observer cadence) maps to a
/// source-like metric walk speed; clamped to a sane room-traversal pace.
/// Flow magnitude is a low-cadence (6 fps) scan statistic and under-reads the
/// source player's true traversal speed; 1.68 maps the Q2 observer flow to a
/// ~5 m/s room-traversal pace so a short showcase route reaches a
/// representative span of distinct measured rooms instead of one branch.
pub const SOURCE_WALK_FLOW_GAIN: f32 = 1.68;
pub const SOURCE_WALK_MIN_SPEED: f32 = 1.0;
pub const SOURCE_WALK_MAX_SPEED: f32 = 8.0;
/// Fallback source pace when no observer flow is present.
pub const SOURCE_WALK_FALLBACK_SPEED: f32 = 2.0;

/// Source camera pace for a walk showcase, measured from the observer record:
/// mean optical-flow magnitude over sampled frames times a named gain. When
/// flow is absent/unmeasured, falls back to the metric route speed and finally
/// to the named default. Deterministic and independent of start pose.
pub fn observer_walk_speed(record: &ObserverRecord) -> f32 {
    let mut flow_sum = 0.0f32;
    let mut flow_count = 0usize;
    for frame in &record.frames {
        if let Some(flow) = frame.flow.as_ref() {
            flow_sum += flow.mean_flow[0].hypot(flow.mean_flow[1]);
            flow_count += 1;
        }
    }
    if flow_count > 0 {
        let mean = flow_sum / flow_count as f32;
        if mean.is_finite() && mean > 1.0e-3 {
            return (mean * SOURCE_WALK_FLOW_GAIN)
                .clamp(SOURCE_WALK_MIN_SPEED, SOURCE_WALK_MAX_SPEED);
        }
    }
    let mut distance = 0.0f32;
    let mut span = 0.0f32;
    for pair in record.frames.windows(2) {
        let a = pair[0].view.center;
        let b = pair[1].view.center;
        distance += (b[0] - a[0]).hypot(b[1] - a[1]).hypot(b[2] - a[2]);
        span += (pair[1].time_s - pair[0].time_s).max(0.0);
    }
    if span > 1.0e-3 && distance.is_finite() {
        let speed = distance / span;
        if speed > 1.0e-3 {
            return speed.clamp(SOURCE_WALK_MIN_SPEED, SOURCE_WALK_MAX_SPEED);
        }
    }
    SOURCE_WALK_FALLBACK_SPEED
}

/// Summary of a screen-attached observer/HUD/actor mask (never world pixels).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ObserverMaskSummary {
    /// Fraction of frame pixels covered by the mask.
    pub coverage: f32,
    /// Masked fraction of masked pixels lying in the bottom third of the frame.
    pub bottom_share: f32,
    /// Masked fraction of masked pixels lying in the central third.
    pub center_share: f32,
    /// Normalized half-open bounding box `[x0, y0, x1, y1]`.
    pub bbox: Option<[f32; 4]>,
    /// Provenance of the mask (typically `Inferred` from observed frames).
    pub provenance: Origin,
}

impl ObserverMaskSummary {
    /// Summarize a row-major boolean mask. Returns `None` for a malformed mask.
    pub fn from_mask(width: usize, height: usize, mask: &[bool]) -> Option<Self> {
        if width == 0 || height == 0 || mask.len() != width * height {
            return None;
        }
        let mut count = 0usize;
        let mut bottom = 0usize;
        let mut center = 0usize;
        let mut x0 = width;
        let mut y0 = height;
        let mut x1 = 0usize;
        let mut y1 = 0usize;
        for y in 0..height {
            for x in 0..width {
                if !mask[y * width + x] {
                    continue;
                }
                count += 1;
                if y >= (2 * height) / 3 {
                    bottom += 1;
                }
                if x >= width / 3 && x < (2 * width) / 3 && y >= height / 3 && y < (2 * height) / 3 {
                    center += 1;
                }
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x + 1);
                y1 = y1.max(y + 1);
            }
        }
        let coverage = count as f32 / (width * height) as f32;
        let bbox = if count == 0 {
            None
        } else {
            Some([
                x0 as f32 / width as f32,
                y0 as f32 / height as f32,
                x1 as f32 / width as f32,
                y1 as f32 / height as f32,
            ])
        };
        let denom = count.max(1) as f32;
        Some(Self {
            coverage,
            bottom_share: bottom as f32 / denom,
            center_share: center as f32 / denom,
            bbox,
            provenance: Origin::Inferred,
        })
    }

    pub fn validate(&self) -> Result<(), String> {
        for (name, value) in [
            ("coverage", self.coverage),
            ("bottom_share", self.bottom_share),
            ("center_share", self.center_share),
        ] {
            if !value.is_finite() || !(0.0..=1.0).contains(&value) {
                return Err(format!("observer mask {name} is invalid"));
            }
        }
        if let Some(bbox) = self.bbox {
            if bbox.iter().any(|v| !v.is_finite()) {
                return Err("observer mask bbox is not finite".into());
            }
        }
        Ok(())
    }
}

/// Coarse observed optical-motion summary between consecutive frames.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ObserverMotionSummary {
    /// Mean block displacement in pixels per frame `(u right, v down)`.
    pub mean_flow: [f32; 2],
    /// Mean normalized appearance residual at the best block match.
    pub residual: f32,
    /// Fraction of blocks whose flow differs from the mean by more than the
    /// block search radius/2 (a coarse dynamic-content indicator).
    pub dynamic_fraction: f32,
    /// Confidence in `[0, 1]`.
    pub confidence: f32,
}

impl ObserverMotionSummary {
    pub fn validate(&self) -> Result<(), String> {
        if self.mean_flow.iter().any(|v| !v.is_finite())
            || !self.residual.is_finite()
            || !self.confidence.is_finite()
            || !(0.0..=1.0).contains(&self.confidence)
            || !self.dynamic_fraction.is_finite()
            || !(0.0..=1.0).contains(&self.dynamic_fraction)
        {
            return Err("observer motion summary is invalid".into());
        }
        Ok(())
    }
}

/// Per-view observed input before motor/frame construction.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ObserverFrameInput {
    pub time_s: f32,
    pub step_s: f32,
    pub view: CaptureView,
    /// Fraction of observed world pixels in the frame (in `[0, 1]`).
    pub coverage: f32,
    pub mask: Option<ObserverMaskSummary>,
    pub attention: Option<[f32; 2]>,
    pub flow: Option<ObserverMotionSummary>,
    pub pose_sigma: Option<[f32; 6]>,
}

impl ObserverFrameInput {
    pub fn validate(&self) -> Result<(), String> {
        self.view.validate()?;
        if !self.time_s.is_finite() || !self.step_s.is_finite() || self.step_s < 0.0 {
            return Err("observer frame time/step is invalid".into());
        }
        if !self.coverage.is_finite() || !(0.0..=1.0).contains(&self.coverage) {
            return Err("observer frame coverage is invalid".into());
        }
        if let Some(mask) = &self.mask {
            mask.validate()?;
        }
        if let Some(attention) = self.attention {
            if attention.iter().any(|v| !v.is_finite()) {
                return Err("observer attention is not finite".into());
            }
        }
        if let Some(flow) = &self.flow {
            flow.validate()?;
        }
        if let Some(sigma) = self.pose_sigma {
            if sigma.iter().any(|v| !v.is_finite()) {
                return Err("observer pose sigma is not finite".into());
            }
        }
        Ok(())
    }
}

/// One unfolded observer frame of the capture process.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ObserverFrame {
    pub index: usize,
    pub time_s: f32,
    pub step_s: f32,
    pub view: CaptureView,
    /// PGA motor mapping the canonical camera frame to the world.
    pub motor: Pga3,
    pub coverage: f32,
    /// `capture.confidence * coverage` (documented product, no hidden term).
    pub confidence: f32,
    pub mask: Option<ObserverMaskSummary>,
    pub attention: Option<[f32; 2]>,
    pub flow: Option<ObserverMotionSummary>,
    pub pose_sigma: Option<[f32; 6]>,
}

/// One consecutive-frame interval carrying mask/actor provenance and
/// continuity status (missing masks stay `None`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ObserverInterval {
    pub from: usize,
    pub to: usize,
    pub step_s: f32,
    pub world_coverage: f32,
    pub mask_provenance: Option<Origin>,
    pub continuous: bool,
}

/// Complete deterministic observer record of one video capture.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ObserverRecord {
    pub schema: String,
    pub frames: Vec<ObserverFrame>,
    pub capture: CaptureModel,
    pub coverage: f32,
    pub mask_coverage: Option<f32>,
    pub observability: f32,
    /// First-to-last camera motor distance.
    pub route_closure: f32,
    pub cycle_detected: bool,
    pub cycle_closure: Option<f32>,
    pub intervals: Vec<ObserverInterval>,
    /// Observer-attached Holomovement substructures (viewport HUD/held item).
    #[serde(default)]
    pub attachments: Vec<ObserverAttachment>,
    /// Per-frame layered observer masks (argmax class + max posterior +
    /// provenance) over the downsampled evidence grid.
    #[serde(default)]
    pub layers: Vec<ObserverLayerFrame>,
    pub refusal: Option<String>,
    pub provenance: Origin,
}

/// Build the deterministic observer record from per-view inputs and one
/// capture model. Idempotent: the same inputs always give an equal record.
pub fn build_observer_record(
    inputs: &[ObserverFrameInput],
    capture: CaptureModel,
) -> Result<ObserverRecord, String> {
    for input in inputs {
        input.validate()?;
    }
    if inputs.is_empty() {
        return Ok(ObserverRecord {
            schema: OBSERVER_SCHEMA.into(),
            frames: Vec::new(),
            capture,
            coverage: 0.0,
            mask_coverage: None,
            observability: 0.0,
            route_closure: 0.0,
            cycle_detected: false,
            cycle_closure: None,
            intervals: Vec::new(),
            attachments: Vec::new(),
            layers: Vec::new(),
            refusal: Some("no observer frames".into()),
            provenance: Origin::Inferred,
        });
    }

    let mut frames = Vec::with_capacity(inputs.len());
    for (index, input) in inputs.iter().enumerate() {
        let motor = view_motor(&input.view)
            .ok_or_else(|| format!("observer frame {index}: camera motor is invalid"))?;
        let confidence = (capture.confidence * input.coverage).clamp(0.0, 1.0);
        frames.push(ObserverFrame {
            index,
            time_s: input.time_s,
            step_s: input.step_s,
            view: input.view.clone(),
            motor,
            coverage: input.coverage,
            confidence,
            mask: input.mask.clone(),
            attention: input.attention,
            flow: input.flow.clone(),
            pose_sigma: input.pose_sigma,
        });
    }

    let coverage = frames.iter().map(|frame| frame.coverage).sum::<f32>() / frames.len() as f32;
    let masked: Vec<f32> = frames
        .iter()
        .filter_map(|frame| frame.mask.as_ref().map(|mask| mask.coverage))
        .collect();
    let mask_coverage = if masked.is_empty() {
        None
    } else {
        Some(masked.iter().sum::<f32>() / masked.len() as f32)
    };
    let observability = (capture.confidence * coverage).clamp(0.0, 1.0);

    let route_closure = if frames.len() >= 2 {
        (frames[0].motor.reverse().geo_mul(&frames.last().unwrap().motor) - Pga3::identity()).norm()
    } else {
        0.0
    };
    let mut path_length = 0.0f32;
    for pair in frames.windows(2) {
        let delta = [
            pair[1].view.center[0] - pair[0].view.center[0],
            pair[1].view.center[1] - pair[0].view.center[1],
            pair[1].view.center[2] - pair[0].view.center[2],
        ];
        path_length += (delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]).sqrt();
    }
    let endpoint = {
        let first = frames[0].view.center;
        let last = frames.last().unwrap().view.center;
        let delta = [last[0] - first[0], last[1] - first[1], last[2] - first[2]];
        (delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]).sqrt()
    };
    let mut extent = 0.0f32;
    for a in &frames {
        for b in &frames {
            let delta = [
                a.view.center[0] - b.view.center[0],
                a.view.center[1] - b.view.center[1],
                a.view.center[2] - b.view.center[2],
            ];
            extent = extent.max((delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]).sqrt());
        }
    }
    let cycle_detected = frames.len() >= 3
        && path_length > LOOP_MIN_EXTENT_M
        && extent >= LOOP_MIN_EXTENT_M
        && endpoint <= LOOP_EXTENT_FRACTION * path_length;
    let cycle_closure = cycle_detected.then_some(route_closure);

    let mut intervals = Vec::with_capacity(frames.len().saturating_sub(1));
    for pair in frames.windows(2) {
        let mask_provenance = match (&pair[0].mask, &pair[1].mask) {
            (Some(a), Some(b)) => Some(a.provenance.join(b.provenance)),
            _ => None,
        };
        let continuous = pair[1].index == pair[0].index + 1
            && pair[1].time_s > pair[0].time_s
            && pair[0].step_s > 0.0
            && pair[1].step_s > 0.0
            && pair[0].coverage > MIN_OBSERVER_COVERAGE
            && pair[1].coverage > MIN_OBSERVER_COVERAGE;
        intervals.push(ObserverInterval {
            from: pair[0].index,
            to: pair[1].index,
            step_s: pair[1].step_s,
            world_coverage: pair[0].coverage.min(pair[1].coverage),
            mask_provenance,
            continuous,
        });
    }

    let refusal = if let Some(reason) = &capture.refusal {
        Some(reason.clone())
    } else if coverage <= MIN_OBSERVER_COVERAGE {
        Some("no observed world coverage".into())
    } else {
        None
    };

    Ok(ObserverRecord {
        schema: OBSERVER_SCHEMA.into(),
        frames,
        capture,
        coverage,
        mask_coverage,
        observability,
        route_closure,
        cycle_detected,
        cycle_closure,
        intervals,
        attachments: Vec::new(),
        layers: Vec::new(),
        refusal,
        provenance: Origin::Inferred,
    })
}

impl ObserverRecord {
    /// Attach observer-attached substructures deterministically; validates all
    /// pages and transforms. Observed world frames remain separate.
    pub fn with_attachments(
        mut self,
        mut attachments: Vec<ObserverAttachment>,
    ) -> Result<Self, String> {
        attachments.sort_by_key(|attachment| attachment.id);
        for attachment in &attachments {
            attachment.validate()?;
        }
        self.attachments = attachments;
        Ok(self)
    }

    /// Attach per-frame layered masks; validates every cell array.
    pub fn with_layers(mut self, layers: Vec<ObserverLayerFrame>) -> Result<Self, String> {
        if !self.frames.is_empty() && layers.len() != self.frames.len() {
            return Err("observer layers do not match frame count".into());
        }
        for layer in &layers {
            layer.validate()?;
        }
        self.layers = layers;
        Ok(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view(center: [f32; 3]) -> CaptureView {
        CaptureView {
            center,
            right: [1.0, 0.0, 0.0],
            up: [0.0, 1.0, 0.0],
            forward: [0.0, 0.0, 1.0],
            fov_y: 70.0f32.to_radians(),
            width: 64,
            height: 48,
        }
    }

    fn input(index: usize, center: [f32; 3], coverage: f32) -> ObserverFrameInput {
        ObserverFrameInput {
            time_s: index as f32 * 0.1,
            step_s: 0.1,
            view: view(center),
            coverage,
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
        }
    }

    fn capture() -> CaptureModel {
        CaptureModel {
            views: 3,
            points: 12,
            observations: 36,
            center_w: 1.0,
            perspective_rms_px: 0.0,
            affine_rms_px: 1.0,
            incidence_rms_m: 0.0,
            plane_rank: 3,
            normal_span: [0.5, 0.3, 0.2],
            plane_normal: [0.0, 0.0, 1.0],
            geometry_rank: 3,
            geometry_span: [1.0, 0.5, 0.25],
            motion_rank: 2,
            motion_span: [1.0, 0.5, 0.0],
            motion_axis: [1.0, 0.0, 0.0],
            motor_closure: 0.0,
            route_closure: 0.0,
            route_translation_m: 0.0,
            route_rotation_rad: 0.0,
            depth_spread_ratio: 0.0,
            baseline_ratio: 0.0,
            multi_view_tracks: 0,
            full3d_observable: false,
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

    #[test]
    fn record_is_deterministic_and_idempotent() {
        let inputs = vec![
            input(0, [0.0, 1.6, 0.0], 0.9),
            input(1, [0.2, 1.6, 0.0], 0.8),
            input(2, [0.4, 1.6, 0.0], 0.95),
        ];
        let record = build_observer_record(&inputs, capture()).unwrap();
        let again = build_observer_record(&inputs, capture()).unwrap();
        assert_eq!(record, again);
        assert_eq!(record.frames.len(), 3);
        assert_eq!(record.frames[1].motor.blades.len(), 16);
        assert_eq!(record.intervals.len(), 2);
        assert!(record.intervals.iter().all(|interval| interval.continuous));
        assert_eq!(record.schema, OBSERVER_SCHEMA);
        assert!(record.mask_coverage.is_some());
    }

    #[test]
    fn open_path_has_no_cycle_but_loop_detects_cycle() {
        let open = vec![
            input(0, [0.0, 1.6, 0.0], 1.0),
            input(1, [1.0, 1.6, 0.0], 1.0),
            input(2, [2.0, 1.6, 0.0], 1.0),
        ];
        let record = build_observer_record(&open, capture()).unwrap();
        assert!(!record.cycle_detected);
        assert!(record.cycle_closure.is_none());
        assert!(record.route_closure > 0.5);

        let closed = vec![
            input(0, [0.0, 1.6, 0.0], 1.0),
            input(1, [1.0, 1.6, 0.0], 1.0),
            input(2, [1.0, 1.6, 1.0], 1.0),
            input(3, [0.0, 1.6, 1.0], 1.0),
            input(4, [0.0, 1.6, 0.0], 1.0),
        ];
        let loop_record = build_observer_record(&closed, capture()).unwrap();
        assert!(loop_record.cycle_detected);
        assert!(loop_record.cycle_closure.is_some());
        assert!(loop_record.cycle_closure.unwrap() < 1.0e-4);
    }

    #[test]
    fn empty_or_uncovered_observer_refuses() {
        let empty = build_observer_record(&[], capture()).unwrap();
        assert!(empty.refusal.as_deref().unwrap().contains("no observer"));
        let dark = vec![input(0, [0.0; 3], 0.0)];
        let record = build_observer_record(&dark, capture()).unwrap();
        assert!(record.refusal.as_deref().unwrap().contains("coverage"));
        assert_eq!(record.observability, 0.0);
    }

    #[test]
    fn attachment_relation_composes_camera_local_motor() {
        let camera = view([0.5, 1.6, 0.0]);
        let camera_motor = view_motor(&camera).unwrap();
        let relation = AttachmentRelation::fixed_viewport();
        assert!(relation.validate().is_ok());
        assert!(relation.compose_local(&camera_motor).is_none());
        let local = AttachmentRelation::camera_local(Pga3::identity());
        let composed = local.compose_local(&camera_motor).unwrap();
        assert!((composed - camera_motor).norm() < 1.0e-5);
        let record = build_observer_record(&[input(0, [0.0, 1.6, 0.0], 1.0)], capture())
            .unwrap()
            .with_attachments(vec![ObserverAttachment {
                id: 0,
                relation,
                support: AttachmentSupport::default(),
                pages: vec![AttachmentPage {
                    time_s: 0.0,
                    coverage: 0.2,
                    alpha: None,
                    bbox: Some([0.0, 0.8, 1.0, 1.0]),
                    confidence: 0.9,
                    observed_page: None,
                    provenance: Origin::Inferred,
                }],
                occlusion_order: 0.0,
                provenance: Origin::Inferred,
            }])
            .unwrap();
        assert_eq!(record.attachments.len(), 1);
        assert_eq!(record.attachments[0].id, 0);
    }

    #[test]
    fn mask_summary_tracks_bbox_and_bands() {
        let mut mask = vec![false; 10 * 6];
        for y in 4..6 {
            for x in 7..9 {
                mask[y * 10 + x] = true;
            }
        }
        let summary = ObserverMaskSummary::from_mask(10, 6, &mask).unwrap();
        assert!((summary.coverage - 4.0 / 60.0).abs() < 1.0e-5);
        assert!((summary.bottom_share - 1.0).abs() < 1.0e-5);
        assert_eq!(summary.bbox, Some([0.7, 4.0 / 6.0, 0.9, 1.0]));
        assert_eq!(summary.provenance, Origin::Inferred);
    }
    #[test]
    fn observer_walk_speed_follows_source_flow_and_falls_back() {
        let inputs: Vec<ObserverFrameInput> = (0..4)
            .map(|index| ObserverFrameInput {
                time_s: index as f32 * 0.2,
                step_s: 0.2,
                view: crate::capture::CaptureView {
                    center: [index as f32 * 0.1, 1.6, 0.0],
                    right: [1.0, 0.0, 0.0],
                    up: [0.0, 1.0, 0.0],
                    forward: [0.0, 0.0, 1.0],
                    fov_y: 70.0f32.to_radians(),
                    width: 64,
                    height: 48,
                },
                coverage: 0.9,
                mask: None,
                attention: None,
                flow: (index > 0).then_some(ObserverMotionSummary {
                    mean_flow: [2.0, 1.5],
                    residual: 0.1,
                    dynamic_fraction: 0.2,
                    confidence: 0.9,
                }),
                pose_sigma: None,
            })
            .collect();
        let mut capture = crate::capture::CaptureModel {
            views: 4,
            points: 0,
            observations: 0,
            center_w: 1.0,
            perspective_rms_px: 0.0,
            affine_rms_px: 0.0,
            incidence_rms_m: 0.0,
            plane_rank: 0,
            normal_span: [0.0; 3],
            plane_normal: [0.0, 0.0, 1.0],
            geometry_rank: 0,
            geometry_span: [0.0; 3],
            motion_rank: 0,
            motion_span: [0.0; 3],
            motion_axis: [0.0; 3],
            motor_closure: 0.0,
            route_closure: 0.0,
            route_translation_m: 0.0,
            route_rotation_rad: 0.0,
            depth_spread_ratio: 0.0,
            baseline_ratio: 0.0,
            multi_view_tracks: 0,
            full3d_observable: false,
            pose_observability_rank: 0,
            pose_min_singular_value: 0.0,
            pose_condition_number: 0.0,
            depth_observability: 0.0,
            whitened_observability: None,
            projection_hypotheses: Vec::new(),
            projection_hypothesis_bootstrap: Vec::new(),
            estimated_focal_px: None,
            confidence: 0.8,
            provenance: Origin::Inferred,
            refusal: None,
        };
        let with_flow = build_observer_record(&inputs, capture.clone()).unwrap();
        let speed = observer_walk_speed(&with_flow);
        assert!((speed - 2.5 * SOURCE_WALK_FLOW_GAIN).abs() < 1.0e-3, "speed={speed}");
        let mut no_flow = inputs.clone();
        for input in &mut no_flow {
            input.flow = None;
        }
        capture.route_translation_m = 1.0;
        let fallback = observer_walk_speed(&build_observer_record(&no_flow, capture).unwrap());
        assert!(fallback >= SOURCE_WALK_MIN_SPEED && fallback <= SOURCE_WALK_MAX_SPEED);
    }

}
