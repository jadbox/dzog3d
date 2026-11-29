//! Process-first holomovement entity discovery from video frames.
//!
//! Instead of segmenting single frames by game-specific colours, this analyzer
//! separates patterns by their temporal and attachment relations in phase space:
//!
//! - Screen-locked UI / HUD / borders: invariant in screen space while camera
//!   flow is non-zero.
//! - Transient effects (explosions, muzzle flashes): short lifetime, high area
//!   divergence or bright emissive core.
//! - Projectiles: fast, linear camera-compensated residual motion, small area.
//! - Animating assets (torches, lamps): world-anchored with periodic change.
//! - Grounded items (pickups, barrels, keys): persistent, compact, locally
//!   distinct patterns that move *with* camera flow.
//! - Creatures / actors: persistent, area-coherent patterns with independent
//!   world residual motion or articulated dynamic residual.
//!
//! Each discovered entity is enfolded into an aligned `EntityHologram`
//! (temporal consensus foreground mask + RGB field + measured invariants)
//! ready for coarse-to-fine procedural unfolding into a `BodyPlan`.

use std::path::{Path, PathBuf};

use image::imageops::FilterType;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use crate::{global_motion, solve_global};

/// Resolution of the consensus holographic patch stored per discovered entity.
pub const HOLO_GRID: usize = 48;

/// Process-derived entity category. Always labelled `inferred`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EntityKind {
    Creature,
    Item,
    AnimatingAsset,
    Projectile,
    TransientEffect,
    Unknown,
}

/// Options for holomovement video entity discovery.
#[derive(Clone, Copy, Debug)]
pub struct HoloOptions {
    pub width: u32,
    pub height: u32,
    pub fps: f32,
    pub min_creature_frames: usize,
    pub min_item_frames: usize,
    pub max_entities: usize,
    /// Consensus hologram resolution per entity. `0` uses `HOLO_GRID`.
    pub grid: usize,
    /// Also mask the observer's own screen-locked appearance (the held weapon)
    /// with the slow-capture stability law. Without it, a first-person viewmodel
    /// merges with a body that overlaps it on screen.
    pub observer_mask: bool,
}

impl Default for HoloOptions {
    fn default() -> Self {
        Self {
            width: 320,
            height: 180,
            fps: 4.0,
            min_creature_frames: 3,
            min_item_frames: 3,
            max_entities: 16,
            grid: HOLO_GRID,
            observer_mask: false,
        }
    }
}

impl HoloOptions {
    #[inline]
    pub fn grid(&self) -> usize {
        if self.grid == 0 { HOLO_GRID } else { self.grid }
    }
}

/// Temporally aligned foreground observation of one discovered entity.
///
/// The 2-D mask and RGB consensus are observed projections; the entity kind
/// and any downstream 3-D volume are inferred.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EntityHologram {
    pub id: usize,
    pub kind: EntityKind,
    pub provenance: String,
    pub first_frame: usize,
    pub last_frame: usize,
    pub best_frame: usize,
    pub samples: usize,
    /// Bounding box `[x0, y0, x1, y1]` in analysis-resolution pixels.
    pub best_bbox: [u32; 4],
    /// Normalized bounding box `[x0/w, y0/h, x1/w, y1/h]` in `[0, 1]`.
    pub best_bbox_norm: [f32; 4],
    pub duration_s: f32,
    pub mean_area_frac: f32,
    pub area_divergence: f32,
    pub expansion_ratio: f32,
    pub residual_speed_px_s: f32,
    pub residual_linearity: f32,
    pub dynamic_fraction: f32,
    pub peak_luma: f32,
    pub mean_luma: f32,
    pub chroma_contrast: f32,
    pub symmetry: f32,
    pub aspect: f32,
    pub grid_w: u32,
    pub grid_h: u32,
    /// Consensus foreground mask in `[0, 1]`, row-major `grid_w * grid_h`.
    pub mask: Vec<f32>,
    /// Consensus foreground RGB in `[0, 1]`, row-major `grid_w * grid_h`.
    pub rgb: Vec<[f32; 3]>,
    /// Digest of the quantized observation `identity_basis`. Agreement is a
    /// *candidate* match, not proof: consensus statistics shift with the sample
    /// set (measured: same body, area 0.600 vs 0.726). A composition of one
    /// body's own samples inherits the digest instead of recomputing it.
    #[serde(default)]
    pub identity: u64,
    /// Observed quantities the digest is taken over: aspect, area fraction and
    /// masked mean colour. Quantized coarsely so a resampled clip still agrees.
    #[serde(default)]
    pub identity_basis: [f32; 5],
    /// The track's motion form relative to its surround, labelled beside the
    /// kind. A body and its motion are two questions: the kind says what was
    /// seen, this says how it moved. `evaluate mover` reads the form, not a
    /// speed band.
    #[serde(default)]
    pub motion: rheo_motion::MotionClass,
    /// Samples behind the consensus, newest last.
    #[serde(default)]
    pub sample_observations: Vec<SampleObservation>,
}

/// The one identity law: a body's digest over its appearance invariants.
///
/// Coarse on purpose — a resampled clip shifts the consensus slightly and must
/// not change who the body is. The mask area is reported in the basis for audit
/// but **not hashed**: it is a sample-count artifact (measured on one body: the
/// consensus area shifted 0.568 -> 0.003 across a split, changing the digest).
/// Aspect and masked mean colour identify the body; the area describes the
/// sample, not the body.
pub fn identity_of(aspect: f32, area_frac: f32, mean_rgb: [f32; 3]) -> (u64, [f32; 5]) {
    let basis = [aspect, area_frac, mean_rgb[0], mean_rgb[1], mean_rgb[2]];
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for (value, scale) in [
        (basis[0], 2.0),
        (basis[2], 15.0),
        (basis[3], 15.0),
        (basis[4], 15.0),
    ] {
        let word = (value * scale).round() as i64;
        for byte in word.to_le_bytes() {
            hash ^= byte as u64;
            hash = hash.wrapping_mul(0x1000_0000_01b3);
        }
    }
    (hash, basis)
}

/// Mean colour of a mask's foreground, and its area fraction.
pub fn mask_mean(mask: &[f32], rgb: &[[f32; 3]]) -> ([f32; 3], f32) {
    let (mut sum, mut count) = ([0.0f32; 3], 0.0f32);
    for (m, c) in mask.iter().zip(rgb) {
        if *m >= 0.4 {
            for axis in 0..3 {
                sum[axis] += c[axis];
            }
            count += 1.0;
        }
    }
    let scale = if count > 0.0 { 1.0 / count } else { 0.0 };
    (sum.map(|v| v * scale), count / mask.len().max(1) as f32)
}

/// One sample the consensus was built from. Masks are the same grid as the
/// consensus, so a held-out sample can be composed without re-running discovery.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SampleObservation {
    pub frame: usize,
    /// `observed` when the detector fired, `carried` when the position was
    /// extrapolated. Consensus shape uses observed samples only.
    #[serde(default)]
    pub provenance: String,
    /// Foreground centre in analysis-resolution pixels: the measured position of
    /// the body in that frame, so a report carries a track, not just a shape.
    #[serde(default)]
    pub centre: [f32; 2],
    /// The sample's bounding box `[x0, y0, x1, y1]` in analysis pixels. The
    /// bottom edge is the body's contact with its support, so a floor lift uses
    /// the bottom-centre ray, not the silhouette centre (which floats a body's
    /// half-height above the floor).
    #[serde(default)]
    pub bbox: [f32; 4],
    /// The body's contact in this sample, normalized to `bbox`: the consensus
    /// silhouette's lowest row and its horizontal centre. A transient flash at
    /// the box bottom is suppressed by the consensus, so the foot stays on the
    /// body, not on the effect.
    #[serde(default)]
    pub foot: [f32; 2],
    pub mask: Vec<f32>,
    pub rgb: Vec<[u8; 3]>,
}

/// A track the classifier refused, kept as a measured sample.
///
/// A sprite-era enemy animates between frames, so its colour and silhouette
/// change faster than a static-object track; the transient rules can refuse a
/// real body. Recording *why* a track was refused (its duration, area form,
/// luma and motion) is the instrument that separates a muzzle flash from a
/// billboard, without guessing a type.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RejectedTrack {
    pub kind: EntityKind,
    pub first_frame: usize,
    pub last_frame: usize,
    pub samples: usize,
    pub best_bbox: [u32; 4],
    pub mean_area_frac: f32,
    pub expansion_ratio: f32,
    pub area_divergence: f32,
    pub peak_luma: f32,
    pub mean_luma: f32,
    pub chroma_contrast: f32,
    pub dynamic_fraction: f32,
    pub residual_speed_px_s: f32,
    pub residual_linearity: f32,
    pub motion: rheo_motion::MotionClass,
}

impl RejectedTrack {
    fn of(hologram: &EntityHologram) -> Self {
        Self {
            kind: hologram.kind,
            first_frame: hologram.first_frame,
            last_frame: hologram.last_frame,
            samples: hologram.samples,
            best_bbox: hologram.best_bbox,
            mean_area_frac: hologram.mean_area_frac,
            expansion_ratio: hologram.expansion_ratio,
            area_divergence: hologram.area_divergence,
            peak_luma: hologram.peak_luma,
            mean_luma: hologram.mean_luma,
            chroma_contrast: hologram.chroma_contrast,
            dynamic_fraction: hologram.dynamic_fraction,
            residual_speed_px_s: hologram.residual_speed_px_s,
            residual_linearity: hologram.residual_linearity,
            motion: hologram.motion.clone(),
        }
    }
}

/// Summary of a video entity discovery pass.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HoloReport {
    pub frames: usize,
    pub width: u32,
    pub height: u32,
    pub fps: f32,
    /// Fraction of the frame automatically masked as screen-locked HUD/border.
    pub hud_fraction: f32,
    pub creatures: usize,
    pub items: usize,
    pub animating_assets: usize,
    pub rejected_transients: usize,
    pub rejected_projectiles: usize,
    /// Refused tracks, as measured samples (bounded; no masks).
    #[serde(default)]
    pub rejected: Vec<RejectedTrack>,
    /// Tracks the kind ladder left Unknown. They are not entities, but a body
    /// can be missed when its camera-compensated motion cancels the camera's
    /// (a monster walking toward the observer); the lift/VLM triage can test
    /// them. Kept with their samples, capped.
    #[serde(default)]
    pub candidates: Vec<EntityHologram>,
    pub entities: Vec<EntityHologram>,
}

/// Analyze a directory of ordered PNG/JPG frames.
pub fn discover_dir(dir: &Path, options: HoloOptions) -> Result<HoloReport, String> {
    let mut paths: Vec<PathBuf> = std::fs::read_dir(dir)
        .map_err(|error| format!("{}: {error}", dir.display()))?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| {
            path.extension()
                .and_then(|ext| ext.to_str())
                .is_some_and(|ext| matches!(ext, "png" | "jpg" | "jpeg"))
        })
        .collect();
    paths.sort();
    discover_frames(&paths, options)
}

/// Analyze an ordered list of frame paths.
pub fn discover_frames(paths: &[PathBuf], options: HoloOptions) -> Result<HoloReport, String> {
    if paths.len() < 2 {
        return Err("holo: at least two frames are required".into());
    }
    // Frames are independent: decode and downscale in parallel. A 1080p
    // capture is dominated by PNG decode, and a serial decode is what made a
    // 16 s clip cost minutes of observation.
    let frames: Vec<image::RgbImage> = paths
        .par_iter()
        .map(|path| {
            let image = image::open(path)
                .map_err(|error| format!("{}: {error}", path.display()))?
                .to_rgb8();
            Ok(image::imageops::resize(
                &image,
                options.width,
                options.height,
                FilterType::Triangle,
            ))
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok(discover_rgb(&frames, options))
}

/// Core analyzer over already-decoded RGB frames of uniform dimensions.
pub fn discover_rgb(frames: &[image::RgbImage], options: HoloOptions) -> HoloReport {
    let n = frames.len();
    if n < 2 {
        return HoloReport {
            frames: n,
            width: options.width,
            height: options.height,
            fps: options.fps,
            hud_fraction: 0.0,
            creatures: 0,
            items: 0,
            animating_assets: 0,
            rejected_transients: 0,
            rejected_projectiles: 0,
            rejected: Vec::new(),
            candidates: Vec::new(),
            entities: Vec::new(),
        };
    }
    let width = frames[0].width() as usize;
    let height = frames[0].height() as usize;
    let lumas: Vec<Vec<u8>> = frames.par_iter().map(rgb_to_luma).collect();

    // 1. Estimate global camera motion per consecutive frame pair.
    let estimated: Vec<([f32; 12], f32)> = (0..n - 1)
        .into_par_iter()
        .map(|t| estimate_camera_model(&lumas[t], &lumas[t + 1], width, height))
        .collect();
    let (camera_models, camera_speeds): (Vec<[f32; 12]>, Vec<f32>) =
        estimated.into_iter().unzip();

    // 2. Screen-locked observer mask (HUD, pillarbox borders, static overlays).
    let internal_hud = detect_hud_mask(frames, &camera_speeds, width, height);
    // A slow capture has no camera-speed pairs, so the internal mask misses the
    // held weapon and it merges with a body behind it. The *local* pair stability
    // is the law without the speed gate; a long capture's weapon animates, so a
    // per-frame mask is used for the candidates and the union for the track test.
    // Motion decomposition: the viewmodel is screen-stable *and* inconsistent
    // with the camera flow. This is a global mask (the weapon persists), and it
    // is the primary observer mask when its coverage is body-like.
    let viewmodel = if options.observer_mask {
        viewmodel_mask(frames).filter(|mask| {
            let fraction = mask.iter().filter(|&&locked| locked).count() as f32
                / (width * height).max(1) as f32;
            (0.002..=0.40).contains(&fraction)
        })
    } else {
        None
    };
    let observer_frames: Option<Vec<Vec<bool>>> = if options.observer_mask {
        observer_stability_masks(frames).map(|masks| {
            // A viewmodel silhouette is a small part of the frame. A "stable"
            // set covering most of the frame is the world drifting slowly, not
            // the observer's body; discard it rather than mask the room.
            masks
                .into_iter()
                .map(|mask| {
                    let fraction = mask.iter().filter(|&&locked| locked).count() as f32
                        / (width * height).max(1) as f32;
                    if (0.002..=0.40).contains(&fraction) {
                        mask
                    } else {
                        vec![false; width * height]
                    }
                })
                .collect::<Vec<Vec<bool>>>()
        })
    } else {
        None
    };
    let mut hud_mask = internal_hud.clone();
    if let Some(viewmodel) = viewmodel.as_ref() {
        for (masked, locked) in hud_mask.iter_mut().zip(viewmodel) {
            *masked |= *locked;
        }
    }
    if let Some(per_frame) = observer_frames.as_ref() {
        // The union of 60 local masks covers most of the frame (the world is
        // locally still somewhere); the *intersection* is the screen-locked core
        // the track test should use. Candidate extraction uses each frame's mask.
        let mut intersection: Option<Vec<bool>> = None;
        for mask in per_frame {
            if !mask.iter().any(|locked| *locked) {
                continue;
            }
            intersection = Some(match intersection {
                None => mask.clone(),
                Some(current) => current
                    .iter()
                    .zip(mask)
                    .map(|(a, b)| *a && *b)
                    .collect(),
            });
        }
        if let Some(core) = intersection {
            for (masked, locked) in hud_mask.iter_mut().zip(&core) {
                *masked |= *locked;
            }
        }
    }
    let hud_fraction =
        hud_mask.iter().filter(|&&locked| locked).count() as f32 / (width * height).max(1) as f32;

    // 3. Per-frame candidate extraction from two complementary channels:
    //    (A) camera-compensated dynamic residual (movers, backlit silhouettes, VFX)
    //    (B) local spatial distinction (grounded items & stationary props)
    let grid = options.grid();
    // A pair's candidates depend only on that pair, so the pass is frame-parallel
    // and order-preserving: the association step still sees frames in order.
    let extracted: Vec<(usize, Vec<Observation>)> = (0..n - 1)
        .into_par_iter()
        .map(|t| {
            // The candidate extraction is local: mask this frame's own silhouette,
            // not the union over the capture (a union can mask pixels that were only
            // locally still in some unrelated pair).
            let mut frame_mask = internal_hud.clone();
            if let Some(viewmodel) = viewmodel.as_ref() {
                for (masked, locked) in frame_mask.iter_mut().zip(viewmodel) {
                    *masked |= *locked;
                }
            }
            if let Some(per_frame) = observer_frames.as_ref() {
                if let Some(local) = per_frame.get(t + 1).or_else(|| per_frame.get(t)) {
                    for (masked, locked) in frame_mask.iter_mut().zip(local) {
                        *masked |= *locked;
                    }
                }
            }
            let dyn_obs = extract_dynamic_candidates(
                &frames[t],
                &frames[t + 1],
                &camera_models[t],
                &frame_mask,
                width,
                height,
                t + 1,
                grid,
            );
            let sal_obs = extract_salient_candidates(
                &frames[t + 1],
                &camera_models[t],
                &frame_mask,
                width,
                height,
                t + 1,
                grid,
            );
            // Merge: if a salient box overlaps a dynamic box strongly, keep the dynamic
            // observation (richer process signal); otherwise keep both so static items survive.
            let mut merged = dyn_obs;
            for candidate in sal_obs {
                let duplicate = merged
                    .iter()
                    .any(|existing| bbox_iou(existing.bbox, candidate.bbox) > 0.35);
                if !duplicate {
                    merged.push(candidate);
                }
            }
            (t + 1, merged)
        })
        .collect();
    let mut all_obs: Vec<Vec<Observation>> = vec![Vec::new(); n];
    for (frame, observations) in extracted {
        all_obs[frame] = observations;
    }

    // 4. Temporal association with camera-flow prediction and colour similarity.
    let mut raw_tracks = link_tracks(&all_obs, &camera_models, width, height);
    // Extrapolate short gaps so a body that is followed but not re-detected
    // still has a trajectory. Carried samples are labelled and never contribute
    // to the consensus shape.
    // extension is opt-in for now (see extend_track)
    // Each track owns its samples and only reads the luma field, so the
    // extension is track-parallel. It is the dominant pass on long captures.
    raw_tracks
        .par_iter_mut()
        .for_each(|track| extend_track(track, &lumas, width, height));

    // 5. Process-first classification and consensus hologram extraction.
    let frame_area = (width * height) as f32;
    let mut entities = Vec::new();
    let mut creatures = 0usize;
    let mut items = 0usize;
    let mut animating_assets = 0usize;
    let mut rejected_transients = 0usize;
    let mut rejected_projectiles = 0usize;
    let mut rejected: Vec<RejectedTrack> = Vec::new();
    let mut candidates: Vec<EntityHologram> = Vec::new();

    for track in raw_tracks {
        let Some(hologram) = summarize_track(
            &track, frames, &hud_mask, width, height, frame_area, options,
        ) else {
            continue;
        };
        match hologram.kind {
            EntityKind::TransientEffect => {
                rejected_transients += 1;
                if rejected.len() < 40 {
                    rejected.push(RejectedTrack::of(&hologram));
                }
            }
            EntityKind::Projectile => {
                rejected_projectiles += 1;
                if rejected.len() < 40 {
                    rejected.push(RejectedTrack::of(&hologram));
                }
            }
            EntityKind::Creature => {
                creatures += 1;
                entities.push(hologram);
            }
            EntityKind::Item => {
                items += 1;
                entities.push(hologram);
            }
            EntityKind::AnimatingAsset => {
                animating_assets += 1;
                entities.push(hologram);
            }
            EntityKind::Unknown => {
                if rejected.len() < 40 {
                    rejected.push(RejectedTrack::of(&hologram));
                }
                if candidates.len() < 16 {
                    candidates.push(hologram);
                }
            }
        }
    }

    // Balance creatures and items so a busy clip surfaces both categories.
    let score_entity = |e: &EntityHologram| -> f32 {
        (e.samples as f32).sqrt()
            * e.mean_area_frac.sqrt()
            * (0.25 + e.chroma_contrast)
            * (0.5 + 0.5 * e.symmetry)
            / (1.0 + e.area_divergence)
    };
    let mut creature_list: Vec<EntityHologram> = entities
        .iter()
        .filter(|e| e.kind == EntityKind::Creature)
        .cloned()
        .collect();
    let mut item_list: Vec<EntityHologram> = entities
        .iter()
        .filter(|e| e.kind == EntityKind::Item)
        .cloned()
        .collect();
    let mut anim_list: Vec<EntityHologram> = entities
        .iter()
        .filter(|e| e.kind == EntityKind::AnimatingAsset)
        .cloned()
        .collect();
    creature_list.sort_by(|a, b| score_entity(b).total_cmp(&score_entity(a)));
    item_list.sort_by(|a, b| score_entity(b).total_cmp(&score_entity(a)));
    anim_list.sort_by(|a, b| score_entity(b).total_cmp(&score_entity(a)));
    let half = (options.max_entities / 2).max(1);
    creature_list.truncate(half);
    item_list.truncate(half);
    anim_list.truncate(2);
    let mut kept = creature_list;
    kept.extend(item_list);
    kept.extend(anim_list);
    kept.truncate(options.max_entities);
    for (id, entity) in kept.iter_mut().enumerate() {
        entity.id = id;
    }
    candidates.sort_by(|a, b| score_entity(b).total_cmp(&score_entity(a)));
    candidates.truncate(16);
    for (index, candidate) in candidates.iter_mut().enumerate() {
        candidate.id = 1000 + index;
    }

    HoloReport {
        frames: n,
        width: width as u32,
        height: height as u32,
        fps: options.fps,
        hud_fraction,
        creatures,
        items,
        animating_assets,
        rejected_transients,
        rejected_projectiles,
        rejected,
        candidates,
        entities: kept,
    }
}

#[derive(Clone, Debug)]
struct Observation {
    frame: usize,
    bbox: [usize; 4],
    centroid: [f32; 2],
    area: f32,
    camera_flow: [f32; 2],
    is_dynamic: bool,
    mean_rgb: [f32; 3],
    peak_luma: f32,
    mean_luma: f32,
    chroma_contrast: f32,
    /// Compact foreground mask inside `bbox`, resampled to `HOLO_GRID x HOLO_GRID`.
    mask: Vec<f32>,
    /// Masked RGB inside `bbox`, resampled to `HOLO_GRID x HOLO_GRID`.
    rgb: Vec<[f32; 3]>,
    /// `false` when the detector fired on this frame; `true` when the position
    /// was extrapolated from the track and the mask carried from the last
    /// detection. A carried sample is a trajectory point, never shape evidence.
    #[allow(dead_code)]
    carried: bool,
}

#[derive(Clone, Debug)]
struct RawTrack {
    obs: Vec<Observation>,
    velocity: [f32; 2],
}

fn rgb_to_luma(frame: &image::RgbImage) -> Vec<u8> {
    frame
        .pixels()
        .map(|p| ((77 * p[0] as u32 + 150 * p[1] as u32 + 29 * p[2] as u32) >> 8) as u8)
        .collect()
}

fn estimate_camera_model(
    prev: &[u8],
    next: &[u8],
    width: usize,
    height: usize,
) -> ([f32; 12], f32) {
    let block = 12usize;
    let stride = 16usize;
    let search = 12i32;
    if width <= block + 2 || height <= block + 2 {
        return ([0.0; 12], 0.0);
    }
    let cols = (width - block) / stride + 1;
    let rows = (height - block) / stride + 1;
    let mut motions = Vec::with_capacity(cols * rows);
    for r in 0..rows {
        for c in 0..cols {
            let x0 = c * stride;
            let y0 = r * stride;
            // Skip flat textureless patches.
            let mut var = 0i32;
            let center = prev[(y0 + block / 2) * width + x0 + block / 2] as i32;
            for dy in (0..block).step_by(4) {
                for dx in (0..block).step_by(4) {
                    var += (prev[(y0 + dy) * width + x0 + dx] as i32 - center).abs();
                }
            }
            if var < 40 {
                continue;
            }
            let mut best = (f32::INFINITY, 0i32, 0i32);
            for dy in (-search..=search).step_by(2) {
                for dx in (-search..=search).step_by(2) {
                    let tx = x0 as i32 + dx;
                    let ty = y0 as i32 + dy;
                    if tx < 0
                        || ty < 0
                        || tx + block as i32 > width as i32
                        || ty + block as i32 > height as i32
                    {
                        continue;
                    }
                    let mut total = 0.0f32;
                    let mut count = 0.0f32;
                    for y in (0..block).step_by(3) {
                        for x in (0..block).step_by(3) {
                            let a = prev[(y0 + y) * width + x0 + x] as f32;
                            let b = next[(ty as usize + y) * width + (tx as usize + x)] as f32;
                            total += (a - b).abs();
                            count += 1.0;
                        }
                    }
                    let sad = total / count;
                    if sad < best.0 {
                        best = (sad, dx, dy);
                    }
                }
            }
            if best.0 < 28.0 {
                motions.push((
                    (x0 + block / 2) as f32,
                    (y0 + block / 2) as f32,
                    best.1 as f32,
                    best.2 as f32,
                    c,
                    r,
                ));
            }
        }
    }
    if motions.len() < 6 {
        return ([0.0; 12], 0.0);
    }
    let mut model = solve_global(&motions);
    for _ in 0..2 {
        let residuals: Vec<f32> = motions
            .iter()
            .map(|(x, y, u, v, _, _)| {
                let (pu, pv) = global_motion(&model, *x, *y);
                (u - pu).hypot(v - pv)
            })
            .collect();
        let mut sorted = residuals.clone();
        sorted.sort_by(f32::total_cmp);
        let cutoff = sorted[(sorted.len() as f32 * 0.75) as usize];
        let kept: Vec<_> = motions
            .iter()
            .zip(&residuals)
            .filter(|(_, r)| **r <= cutoff)
            .map(|(m, _)| *m)
            .collect();
        if kept.len() < 6 {
            break;
        }
        model = solve_global(&kept);
    }
    let mean_speed = motions
        .iter()
        .map(|(x, y, _, _, _, _)| {
            let (pu, pv) = global_motion(&model, *x, *y);
            pu.hypot(pv)
        })
        .sum::<f32>()
        / motions.len().max(1) as f32;
    (model, mean_speed)
}

/// Per-block motion field between two luma frames.
///
/// The same 12-px block matcher the camera model uses, but the field is kept:
/// the viewmodel is the region whose blocks do **not** carry the global flow.
fn block_motions(
    prev: &[u8],
    next: &[u8],
    width: usize,
    height: usize,
) -> Vec<(f32, f32, f32, f32, usize, usize)> {
    let block = 12usize;
    let stride = 16usize;
    let search = 12i32;
    if width <= block + 2 || height <= block + 2 {
        return Vec::new();
    }
    let cols = (width - block) / stride + 1;
    let rows = (height - block) / stride + 1;
    let mut motions = Vec::with_capacity(cols * rows);
    for r in 0..rows {
        for c in 0..cols {
            let x0 = c * stride;
            let y0 = r * stride;
            let mut var = 0i32;
            let center = prev[(y0 + block / 2) * width + x0 + block / 2] as i32;
            for dy in (0..block).step_by(4) {
                for dx in (0..block).step_by(4) {
                    var += (prev[(y0 + dy) * width + x0 + dx] as i32 - center).abs();
                }
            }
            if var < 40 {
                continue;
            }
            let mut best = (f32::INFINITY, 0i32, 0i32);
            for dy in (-search..=search).step_by(2) {
                for dx in (-search..=search).step_by(2) {
                    let tx = x0 as i32 + dx;
                    let ty = y0 as i32 + dy;
                    if tx < 0
                        || ty < 0
                        || tx + block as i32 > width as i32
                        || ty + block as i32 > height as i32
                    {
                        continue;
                    }
                    let mut total = 0.0f32;
                    let mut count = 0.0f32;
                    for y in (0..block).step_by(3) {
                        for x in (0..block).step_by(3) {
                            let a = prev[(y0 + y) * width + x0 + x] as f32;
                            let b = next[(ty as usize + y) * width + (tx as usize + x)] as f32;
                            total += (a - b).abs();
                            count += 1.0;
                        }
                    }
                    let sad = total / count;
                    if sad < best.0 {
                        best = (sad, dx, dy);
                    }
                }
            }
            if best.0 < 28.0 {
                motions.push((
                    (x0 + block / 2) as f32,
                    (y0 + block / 2) as f32,
                    best.1 as f32,
                    best.2 as f32,
                    c,
                    r,
                ));
            }
        }
    }
    motions
}

/// The viewmodel mask by a per-block flow field.
///
/// The viewmodel's blocks have flow ~0 while the world's blocks carry the
/// global camera flow. Unlike a warped-residual test (which sees only the
/// leading edge of a large screen-fixed object), this sees its **interior**:
/// the block simply does not move. Pairs with no meaningful global flow are
/// skipped — without camera motion the two are indistinguishable.
pub fn viewmodel_flow_mask(frames: &[image::RgbImage]) -> Option<Vec<bool>> {
    if frames.len() < 3 {
        return None;
    }
    let width = frames[0].width() as usize;
    let height = frames[0].height() as usize;
    if frames
        .iter()
        .any(|frame| frame.width() as usize != width || frame.height() as usize != height)
    {
        return None;
    }
    let pixels = width * height;
    let block = 12usize;
    let stride = 16usize;
    if width <= block + 2 || height <= block + 2 {
        return None;
    }
    let cols = (width - block) / stride + 1;
    let rows = (height - block) / stride + 1;
    let blocks = cols * rows;
    // Per-block flow *mode over the capture*: the weapon's animation makes a
    // block fail to match on many pairs, but when it does match it matches at
    // zero. The world's blocks match at the camera flow in most pairs. A mode
    // over the successful matches is the temporal regulariser that tolerates the
    // animation; a single-pair vote does not (measured: 5/57).
    let mut hist: Vec<std::collections::HashMap<(i32, i32), u32>> =
        vec![std::collections::HashMap::new(); blocks];
    let mut global_sum = vec![0.0f32; blocks];
    let mut global_count = vec![0u32; blocks];
    let lumas: Vec<Vec<u8>> = frames.iter().map(rgb_to_luma).collect();
    let mut used = 0u16;
    for t in 0..frames.len() - 1 {
        let motions = block_motions(&lumas[t], &lumas[t + 1], width, height);
        if motions.len() < 6 {
            continue;
        }
        let model = solve_global(&motions);
        let speed = motions
            .iter()
            .map(|(x, y, _, _, _, _)| {
                let (pu, pv) = global_motion(&model, *x, *y);
                pu.hypot(pv)
            })
            .sum::<f32>()
            / motions.len() as f32;
        if speed < 0.5 {
            continue;
        }
        used += 1;
        for r in 0..rows {
            for c in 0..cols {
                let x = (c * stride + block / 2) as f32;
                let y = (r * stride + block / 2) as f32;
                let (pu, pv) = global_motion(&model, x, y);
                let index = r * cols + c;
                global_sum[index] += pu.hypot(pv);
                global_count[index] += 1;
            }
        }
        for (_, _, u, v, c, r) in &motions {
            let index = (*r) * cols + (*c);
            if index >= blocks {
                continue;
            }
            let key = (u.round() as i32, v.round() as i32);
            *hist[index].entry(key).or_insert(0) += 1;
        }
    }
    if used < 2 {
        if std::env::var("RHEO_VM_FLOW_DEBUG").is_ok() {
            eprintln!("flow: used {used} pairs (need 2 with global speed >= 0.5)");
        }
        return None;
    }
    let min_matches: u32 = std::env::var("RHEO_FLOW_MATCHES")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(3)
        .min(used as u32);
    let mut mask = vec![false; pixels];
    let mut voted = 0usize;
    for r in 0..rows {
        for c in 0..cols {
            let index = r * cols + c;
            let Some((&(mu, mv), &count)) = hist[index].iter().max_by_key(|(_, value)| **value)
            else {
                continue;
            };
            if count < min_matches {
                continue;
            }
            let modal = ((mu * mu + mv * mv) as f32).sqrt();
            let global = if global_count[index] > 0 {
                global_sum[index] / global_count[index] as f32
            } else {
                0.0
            };
            if modal >= 0.6 || global <= 1.0 {
                continue;
            }
            voted += 1;
            let x0 = c * stride;
            let y0 = r * stride;
            for y in y0..(y0 + block).min(height) {
                for x in x0..(x0 + block).min(width) {
                    mask[y * width + x] = true;
                }
            }
        }
    }
    if std::env::var("RHEO_VM_FLOW_DEBUG").is_ok() {
        eprintln!(
            "flow: used {used} pairs, {voted} viewmodel blocks, mask {:.2}%",
            mask.iter().filter(|&&m| m).count() as f32 * 100.0 / pixels as f32
        );
        if std::env::var("RHEO_VM_BLOCKS").is_ok() {
            let mut blocks_list = Vec::new();
            for r in 0..rows {
                for c in 0..cols {
                    if mask[(r * stride + block / 2) * width + c * stride + block / 2] {
                        blocks_list.push((c, r));
                    }
                }
            }
            eprintln!("flow blocks {blocks_list:?}");
        }
    }
    Some(mask)
}

/// Detect screen-locked HUD, status bars, and pillarbox borders without
/// hardcoded screen-region magic numbers.
///
/// When the camera moves (`speed > 0.75 px`), world pixels change while
/// observer-attached UI pixels stay nearly identical across frames.
/// Screen-locked region of a frame sequence: HUD, viewmodel, pillarbox.
///
/// Measured from temporal stability under camera motion, never from a fixed
/// rectangle: a pixel that holds still while the world moves belongs to the
/// observer, whatever shape it is. Returns `(mask, width, height)` with `true`
/// meaning "screen-locked, ignore".
pub fn screen_locked_mask(frames: &[image::RgbImage]) -> Option<(Vec<bool>, usize, usize)> {
    if frames.len() < 3 {
        return None;
    }
    let width = frames[0].width() as usize;
    let height = frames[0].height() as usize;
    if frames.iter().any(|f| f.width() as usize != width || f.height() as usize != height) {
        return None;
    }
    let lumas: Vec<Vec<u8>> = frames.iter().map(rgb_to_luma).collect();
    let mut speeds = Vec::with_capacity(frames.len() - 1);
    for t in 0..frames.len() - 1 {
        let (_, speed) = estimate_camera_model(&lumas[t], &lumas[t + 1], width, height);
        speeds.push(speed);
    }
    Some((detect_hud_mask(frames, &speeds, width, height), width, height))
}

/// The viewmodel mask by motion decomposition.
///
/// A held weapon is the one surface that is *screen-stable* while the world
/// moves: warp the previous frame by the estimated camera motion and the world
/// lines up (small residual), while the weapon does not (large residual). The
/// two together — screen-stable AND inconsistent with the camera flow — are the
/// observer's own body, not a wall that happens to drift slowly.
pub fn viewmodel_mask(frames: &[image::RgbImage]) -> Option<Vec<bool>> {
    if frames.len() < 3 {
        return None;
    }
    let width = frames[0].width() as usize;
    let height = frames[0].height() as usize;
    if frames
        .iter()
        .any(|frame| frame.width() as usize != width || frame.height() as usize != height)
    {
        return None;
    }
    let pixels = width * height;
    let lumas: Vec<Vec<u8>> = frames.iter().map(rgb_to_luma).collect();
    let raw_limit: i32 = std::env::var("RHEO_VM_RAW")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(12);
    let warp_limit: i32 = std::env::var("RHEO_VM_WARP")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(60);
    let vote_fraction: f32 = std::env::var("RHEO_VM_VOTE")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(0.35);
    let mut votes = vec![0u16; pixels];
    let mut used = 0u16;
    for t in 0..frames.len() - 1 {
        let (model, _speed) = estimate_camera_model(&lumas[t], &lumas[t + 1], width, height);
        let prev = frames[t].as_raw();
        let next = frames[t + 1].as_raw();
        let mut warped = vec![[0u8; 3]; pixels];
        let mut valid = vec![false; pixels];
        for y in 0..height {
            for x in 0..width {
                let (u, v) = global_motion(&model, x as f32, y as f32);
                let tx = (x as f32 + u).round() as i32;
                let ty = (y as f32 + v).round() as i32;
                if tx >= 0 && ty >= 0 && tx < width as i32 && ty < height as i32 {
                    let dst = ty as usize * width + tx as usize;
                    let src = y * width + x;
                    let p = src * 3;
                    warped[dst] = [prev[p], prev[p + 1], prev[p + 2]];
                    valid[dst] = true;
                }
            }
        }
        used += 1;
        for index in 0..pixels {
            if !valid[index] {
                continue;
            }
            let p = index * 3;
            let raw = (prev[p] as i32 - next[p] as i32).abs()
                + (prev[p + 1] as i32 - next[p + 1] as i32).abs()
                + (prev[p + 2] as i32 - next[p + 2] as i32).abs();
            let warped_diff = (warped[index][0] as i32 - next[p] as i32).abs()
                + (warped[index][1] as i32 - next[p + 1] as i32).abs()
                + (warped[index][2] as i32 - next[p + 2] as i32).abs();
            if raw <= raw_limit && warped_diff > warp_limit {
                votes[index] += 1;
            }
        }
    }
    if used == 0 {
        return None;
    }
    let threshold = ((used as f32) * vote_fraction).ceil() as u16;
    let mask: Vec<bool> = votes.iter().map(|&vote| vote >= threshold).collect();
    if std::env::var("RHEO_VIEWMODEL_DEBUG").is_ok() {
        let max = votes.iter().copied().max().unwrap_or(0);
        let above: usize = votes.iter().filter(|&&v| v > 0).count();
        eprintln!(
            "viewmodel: {used} pairs, max votes {max}, pixels with any vote {above} ({:.2}%), mask {:.2}%",
            above as f32 * 100.0 / pixels as f32,
            mask.iter().filter(|&&m| m).count() as f32 * 100.0 / pixels as f32
        );
    }
    Some(mask)
}

/// Per-frame observer silhouettes from *local* pair stability.
///
/// A held weapon bobs, fires and reloads, so over a long capture no pixel is
/// stable across most of it (measured on Q2 RTX: the global mask finds 0 % over
/// 60 frames but 2 % over a 14-frame span). The weapon is stable across the
/// *local* pair, which is exactly what a viewmodel is: screen-attached from one
/// frame to the next. Each frame's mask is the stable set of a moving
/// neighbouring pair.
pub fn observer_stability_masks(frames: &[image::RgbImage]) -> Option<Vec<Vec<bool>>> {
    if frames.len() < 3 {
        return None;
    }
    let width = frames[0].width() as usize;
    let height = frames[0].height() as usize;
    if frames
        .iter()
        .any(|frame| frame.width() as usize != width || frame.height() as usize != height)
    {
        return None;
    }
    let pixels = width * height;
    // Pair masks: the pixels stable from t to t+1, only for a *moving* pair.
    let mut pairs: Vec<Option<Vec<bool>>> = Vec::with_capacity(frames.len().saturating_sub(1));
    let mut moving_pairs = 0usize;
    for t in 0..frames.len() - 1 {
        let (a, b) = (frames[t].as_raw(), frames[t + 1].as_raw());
        let mut changed = 0usize;
        let mut locked = vec![false; pixels];
        for index in 0..pixels {
            let p = index * 3;
            let diff = (a[p] as i32 - b[p] as i32).abs()
                + (a[p + 1] as i32 - b[p + 1] as i32).abs()
                + (a[p + 2] as i32 - b[p + 2] as i32).abs();
            if diff > 12 {
                changed += 1;
            } else {
                locked[index] = true;
            }
        }
        if changed as f32 > 0.10 * pixels as f32 {
            moving_pairs += 1;
            pairs.push(Some(locked));
        } else {
            pairs.push(None);
        }
    }
    if moving_pairs < 2 {
        return None;
    }
    // A single pair cannot separate a screen-locked weapon from a slowly
    // drifting wall: much of the frame is stable in any one pair (measured:
    // 65 %). The local *window* is the right unit — still short enough for an
    // animating weapon, long enough for the world to drift.
    // A viewmodel bobs and fires: it is stable in only part of a window, while
    // a drifting wall is stable in much of one. The window and the fraction are
    // measured on Q2 RTX: 5 pairs / 35 % keeps the weapon and loses most of the
    // wall (a 60 % global threshold lost the weapon entirely over 60 frames).
    const HALF_WINDOW: usize = 2;
    let mut masks = Vec::with_capacity(frames.len());
    for t in 0..frames.len() {
        let lo = t.saturating_sub(HALF_WINDOW);
        let hi = (t + HALF_WINDOW).min(pairs.len().saturating_sub(1));
        let mut counts = vec![0u16; pixels];
        let mut used = 0u16;
        for pair in pairs.iter().take(hi + 1).skip(lo).flatten() {
            used += 1;
            for index in 0..pixels {
                if pair[index] {
                    counts[index] += 1;
                }
            }
        }
        if used == 0 {
            masks.push(vec![false; pixels]);
            continue;
        }
        let threshold = ((used as f32) * 0.35).ceil() as u16;
        masks.push(counts.iter().map(|&count| count >= threshold).collect());
    }
    Some(masks)
}

/// The observer's own screen-locked silhouette in a slow capture.
///
/// The internal HUD mask gates on a camera-speed estimate and finds nothing in
/// a slow walkthrough. The scale-free statement is the same: a pair is a motion
/// pair when enough of the frame changes, and a pixel is locked when it stays
/// put across those pairs. The fraction is the frame's own, so no capture speed
/// is assumed. Used both by discovery (to separate the viewmodel from a body)
/// and by the seed's observed-overlay channel.
pub fn observer_stability_mask(frames: &[image::RgbImage]) -> Option<Vec<bool>> {
    if frames.len() < 3 {
        return None;
    }
    let width = frames[0].width() as usize;
    let height = frames[0].height() as usize;
    if frames
        .iter()
        .any(|frame| frame.width() as usize != width || frame.height() as usize != height)
    {
        return None;
    }
    let pixels = width * height;
    let moving: Vec<usize> = (0..frames.len() - 1)
        .filter(|&t| {
            let (a, b) = (frames[t].as_raw(), frames[t + 1].as_raw());
            let mut changed = 0usize;
            for index in 0..pixels {
                let p = index * 3;
                let diff = (a[p] as i32 - b[p] as i32).abs()
                    + (a[p + 1] as i32 - b[p + 1] as i32).abs()
                    + (a[p + 2] as i32 - b[p + 2] as i32).abs();
                if diff > 12 {
                    changed += 1;
                }
            }
            changed as f32 > 0.10 * pixels as f32
        })
        .collect();
    if moving.len() < 3 {
        return None;
    }
    let mut stable = vec![0u32; pixels];
    for &t in &moving {
        let (a, b) = (frames[t].as_raw(), frames[t + 1].as_raw());
        for index in 0..pixels {
            let p = index * 3;
            let diff = (a[p] as i32 - b[p] as i32).abs()
                + (a[p + 1] as i32 - b[p + 1] as i32).abs()
                + (a[p + 2] as i32 - b[p + 2] as i32).abs();
            if diff <= 12 {
                stable[index] += 1;
            }
        }
    }
    let threshold = ((moving.len() as f32) * 0.6).ceil() as u32;
    Some(stable.iter().map(|&count| count >= threshold).collect())
}

fn detect_hud_mask(
    frames: &[image::RgbImage],
    camera_speeds: &[f32],
    width: usize,
    height: usize,
) -> Vec<bool> {
    let moving_pairs: Vec<usize> = camera_speeds
        .iter()
        .enumerate()
        .filter(|(_, speed)| **speed > 0.75)
        .map(|(index, _)| index)
        .collect();
    if moving_pairs.len() < 2 {
        // Stationary-camera game (e.g. 2-D arena): no camera motion to separate
        // HUD from static walls; only truly constant zero-variance outer border
        // rows/columns (scoreboards/pillarboxes) are locked.
        let mut locked = vec![false; width * height];
        let mut static_px = vec![true; width * height];
        let raw0 = frames[0].as_raw();
        for frame in &frames[1..] {
            let raw = frame.as_raw();
            for i in 0..width * height {
                if !static_px[i] {
                    continue;
                }
                let p = i * 3;
                let diff = (raw[p] as i32 - raw0[p] as i32).abs()
                    + (raw[p + 1] as i32 - raw0[p + 1] as i32).abs()
                    + (raw[p + 2] as i32 - raw0[p + 2] as i32).abs();
                if diff > 10 {
                    static_px[i] = false;
                }
            }
        }
        // Lock contiguous all-static border bands at top/bottom/left/right.
        for y in 0..height {
            let frac = (0..width).filter(|&x| static_px[y * width + x]).count() as f32
                / width.max(1) as f32;
            if frac > 0.96 {
                for x in 0..width {
                    locked[y * width + x] = true;
                }
            } else {
                break;
            }
        }
        for y in (0..height).rev() {
            let frac = (0..width).filter(|&x| static_px[y * width + x]).count() as f32
                / width.max(1) as f32;
            if frac > 0.96 {
                for x in 0..width {
                    locked[y * width + x] = true;
                }
            } else {
                break;
            }
        }
        return locked;
    }

    let mut stable_count = vec![0u32; width * height];
    for &t in &moving_pairs {
        let a = frames[t].as_raw();
        let b = frames[t + 1].as_raw();
        for i in 0..width * height {
            let p = i * 3;
            let diff = (a[p] as i32 - b[p] as i32).abs()
                + (a[p + 1] as i32 - b[p + 1] as i32).abs()
                + (a[p + 2] as i32 - b[p + 2] as i32).abs();
            if diff <= 12 {
                stable_count[i] += 1;
            }
        }
    }
    let threshold = ((moving_pairs.len() as f32) * 0.68).ceil() as u32;
    let raw_locked: Vec<bool> = stable_count
        .iter()
        .map(|&count| count >= threshold)
        .collect();

    // Lock any full UI strip (top/bottom status bar or left/right pillarbox)
    // where >= 42% of the row/column is screen-locked. This closes holes for
    // animated widgets embedded inside the HUD (e.g. face portraits, ammo
    // counters, radar displays) without hardcoding any screen region.
    let mut hud = vec![false; width * height];
    for y in 0..height {
        let row_locked = (0..width).filter(|&x| raw_locked[y * width + x]).count();
        if row_locked * 100 >= width * 42 {
            for x in 0..width {
                hud[y * width + x] = true;
            }
        }
    }
    for x in 0..width {
        let col_locked = (0..height).filter(|&y| raw_locked[y * width + x]).count();
        if col_locked * 100 >= height * 42 {
            for y in 0..height {
                hud[y * width + x] = true;
            }
        }
    }
    // Also lock large contiguous screen-locked components (e.g. centered status plaque
    // or static weapon silhouette).
    let comps = connected_components(&raw_locked, width, height);
    let min_ui_area = (width * height) / 65;
    for comp in comps {
        if comp.pixels.len() >= min_ui_area {
            for idx in comp.pixels {
                hud[idx] = true;
            }
        }
    }
    // 1-pixel dilation for HUD edge cleanliness.
    let mut dilated = hud.clone();
    for y in 1..height.saturating_sub(1) {
        for x in 1..width.saturating_sub(1) {
            let i = y * width + x;
            if hud[i - 1] || hud[i + 1] || hud[i - width] || hud[i + width] {
                dilated[i] = true;
            }
        }
    }
    dilated
}

fn extract_dynamic_candidates(
    prev: &image::RgbImage,
    next: &image::RgbImage,
    model: &[f32; 12],
    hud_mask: &[bool],
    width: usize,
    height: usize,
    frame_index: usize,
    grid: usize,
) -> Vec<Observation> {
    let prev_raw = prev.as_raw();
    let next_raw = next.as_raw();
    let mut warped = vec![[0u8; 3]; width * height];
    let mut valid = vec![false; width * height];
    for y in 0..height {
        for x in 0..width {
            let src = y * width + x;
            if hud_mask[src] {
                continue;
            }
            let (u, v) = global_motion(model, x as f32, y as f32);
            let tx = (x as f32 + u).round() as i32;
            let ty = (y as f32 + v).round() as i32;
            if tx >= 0 && ty >= 0 && tx < width as i32 && ty < height as i32 {
                let dst = ty as usize * width + tx as usize;
                let p = src * 3;
                warped[dst] = [prev_raw[p], prev_raw[p + 1], prev_raw[p + 2]];
                valid[dst] = true;
            }
        }
    }
    let mut mask = vec![false; width * height];
    for i in 0..width * height {
        if !valid[i] || hud_mask[i] {
            continue;
        }
        let p = i * 3;
        let diff = (warped[i][0] as i32 - next_raw[p] as i32).abs()
            + (warped[i][1] as i32 - next_raw[p + 1] as i32).abs()
            + (warped[i][2] as i32 - next_raw[p + 2] as i32).abs();
        if diff > 60 {
            mask[i] = true;
        }
    }
    // 1-pixel erosion removes thin camera-warp disocclusion edges.
    let mut eroded = vec![false; width * height];
    for y in 1..height.saturating_sub(1) {
        for x in 1..width.saturating_sub(1) {
            let i = y * width + x;
            if mask[i] && mask[i - 1] && mask[i + 1] && mask[i - width] && mask[i + width] {
                eroded[i] = true;
            }
        }
    }
    // Dilate 1 px back to recover body boundary.
    let mut clean = eroded.clone();
    for y in 1..height.saturating_sub(1) {
        for x in 1..width.saturating_sub(1) {
            let i = y * width + x;
            if !hud_mask[i]
                && (eroded[i - 1] || eroded[i + 1] || eroded[i - width] || eroded[i + width])
            {
                clean[i] = true;
            }
        }
    }
    components_to_observations(
        &clean,
        next,
        Some(prev),
        model,
        hud_mask,
        width,
        height,
        frame_index,
        true,
        grid,
    )
}

/// Extract compact locally-distinct foreground regions (catches world-anchored
/// items such as pickups, keys, barrels, cherries, and stationary guards).
fn extract_salient_candidates(
    frame: &image::RgbImage,
    model: &[f32; 12],
    hud_mask: &[bool],
    width: usize,
    height: usize,
    frame_index: usize,
    grid: usize,
) -> Vec<Observation> {
    let raw = frame.as_raw();
    // Integral image of RGB for O(1) local-ring background mean.
    let stride = width + 1;
    let mut integral = vec![[0.0f64; 3]; stride * (height + 1)];
    for y in 0..height {
        let mut row = [0.0f64; 3];
        for x in 0..width {
            let p = (y * width + x) * 3;
            row[0] += raw[p] as f64;
            row[1] += raw[p + 1] as f64;
            row[2] += raw[p + 2] as f64;
            let dst = (y + 1) * stride + (x + 1);
            let above = y * stride + (x + 1);
            for c in 0..3 {
                integral[dst][c] = integral[above][c] + row[c];
            }
        }
    }
    let box_mean = |x0: usize, y0: usize, x1: usize, y1: usize| -> [f32; 3] {
        let area = ((x1 - x0) * (y1 - y0)).max(1) as f64;
        let a = y0 * stride + x0;
        let b = y0 * stride + x1;
        let c = y1 * stride + x0;
        let d = y1 * stride + x1;
        [
            ((integral[d][0] - integral[b][0] - integral[c][0] + integral[a][0]) / area) as f32,
            ((integral[d][1] - integral[b][1] - integral[c][1] + integral[a][1]) / area) as f32,
            ((integral[d][2] - integral[b][2] - integral[c][2] + integral[a][2]) / area) as f32,
        ]
    };

    let radius = (width.min(height) / 10).clamp(10, 24);
    let mut mask = vec![false; width * height];
    for y in 0..height {
        let y0 = y.saturating_sub(radius);
        let y1 = (y + radius + 1).min(height);
        for x in 0..width {
            let idx = y * width + x;
            if hud_mask[idx] {
                continue;
            }
            let x0 = x.saturating_sub(radius);
            let x1 = (x + radius + 1).min(width);
            let bg = box_mean(x0, y0, x1, y1);
            let p = idx * 3;
            let dr = raw[p] as f32 - bg[0];
            let dg = raw[p + 1] as f32 - bg[1];
            let db = raw[p + 2] as f32 - bg[2];
            let dist = (dr * dr + dg * dg + db * db).sqrt();
            if dist > 62.0 {
                mask[idx] = true;
            }
        }
    }
    components_to_observations(
        &mask,
        frame,
        None,
        model,
        hud_mask,
        width,
        height,
        frame_index,
        false,
        grid,
    )
}

struct Component {
    pixels: Vec<usize>,
    bbox: [usize; 4],
}

fn connected_components(mask: &[bool], width: usize, height: usize) -> Vec<Component> {
    let mut seen = vec![false; width * height];
    let mut out = Vec::new();
    for seed in 0..width * height {
        if !mask[seed] || seen[seed] {
            continue;
        }
        seen[seed] = true;
        let mut stack = vec![seed];
        let mut pixels = Vec::new();
        let mut min_x = width;
        let mut min_y = height;
        let mut max_x = 0usize;
        let mut max_y = 0usize;
        while let Some(idx) = stack.pop() {
            let x = idx % width;
            let y = idx / width;
            pixels.push(idx);
            min_x = min_x.min(x);
            max_x = max_x.max(x);
            min_y = min_y.min(y);
            max_y = max_y.max(y);
            if x > 0 && mask[idx - 1] && !seen[idx - 1] {
                seen[idx - 1] = true;
                stack.push(idx - 1);
            }
            if x + 1 < width && mask[idx + 1] && !seen[idx + 1] {
                seen[idx + 1] = true;
                stack.push(idx + 1);
            }
            if y > 0 && mask[idx - width] && !seen[idx - width] {
                seen[idx - width] = true;
                stack.push(idx - width);
            }
            if y + 1 < height && mask[idx + width] && !seen[idx + width] {
                seen[idx + width] = true;
                stack.push(idx + width);
            }
        }
        out.push(Component {
            pixels,
            bbox: [min_x, min_y, max_x + 1, max_y + 1],
        });
    }
    out
}

/// Best alignment of current-frame samples to the previous frame, searched
/// around a predicted displacement. Returns the absolute prev->next
/// displacement, or `None` when too few samples survive the frame bounds.
#[allow(clippy::too_many_arguments)]
fn match_displacement(
    prev_raw: &[u8],
    next_raw: &[u8],
    hud_mask: &[bool],
    samples: &[(usize, usize)],
    predictor: [f32; 2],
    gate: i32,
    width: usize,
    height: usize,
) -> Option<([f32; 2], u32)> {
    if samples.len() < 12 {
        return None;
    }
    let mut best: Option<(u32, [f32; 2])> = None;
    for dy in -gate..=gate {
        for dx in -gate..=gate {
            let shift = [predictor[0] + dx as f32, predictor[1] + dy as f32];
            let mut sad = 0u32;
            let mut n = 0u32;
            for &(x, y) in samples {
                let px = x as i32 - shift[0].round() as i32;
                let py = y as i32 - shift[1].round() as i32;
                if px < 0 || py < 0 || px >= width as i32 || py >= height as i32 {
                    continue;
                }
                let pi = py as usize * width + px as usize;
                if hud_mask[pi] {
                    continue;
                }
                let ci = y * width + x;
                let current = next_raw[ci * 3]
                    .max(next_raw[ci * 3 + 1])
                    .max(next_raw[ci * 3 + 2]);
                let previous = prev_raw[pi * 3]
                    .max(prev_raw[pi * 3 + 1])
                    .max(prev_raw[pi * 3 + 2]);
                sad += (current as i32 - previous as i32).unsigned_abs();
                n += 1;
            }
            if n < 8 {
                continue;
            }
            // Mean absolute difference in thousandths of an LSB; integer only.
            let score = sad * 1000 / n;
            if best.is_none_or(|(s, _)| score < s) {
                best = Some((score, shift));
            }
        }
    }
    best.map(|(score, shift)| (shift, score))
}

/// Mean absolute luma difference (thousandths of an LSB) for one fixed shift.
#[allow(clippy::too_many_arguments)]
fn displacement_sad(
    prev_raw: &[u8],
    next_raw: &[u8],
    hud_mask: &[bool],
    samples: &[(usize, usize)],
    shift: [f32; 2],
    width: usize,
    height: usize,
) -> Option<u32> {
    if samples.len() < 12 {
        return None;
    }
    let mut sad = 0u32;
    let mut n = 0u32;
    for &(x, y) in samples {
        let px = x as i32 - shift[0].round() as i32;
        let py = y as i32 - shift[1].round() as i32;
        if px < 0 || py < 0 || px >= width as i32 || py >= height as i32 {
            continue;
        }
        let pi = py as usize * width + px as usize;
        if hud_mask[pi] {
            continue;
        }
        let ci = y * width + x;
        let current = next_raw[ci * 3]
            .max(next_raw[ci * 3 + 1])
            .max(next_raw[ci * 3 + 2]);
        let previous = prev_raw[pi * 3]
            .max(prev_raw[pi * 3 + 1])
            .max(prev_raw[pi * 3 + 2]);
        sad += (current as i32 - previous as i32).unsigned_abs();
        n += 1;
    }
    (n >= 8).then(|| sad * 1000 / n)
}

#[allow(clippy::too_many_arguments)]
fn components_to_observations(
    mask: &[bool],
    frame: &image::RgbImage,
    prev: Option<&image::RgbImage>,
    model: &[f32; 12],
    hud_mask: &[bool],
    width: usize,
    height: usize,
    frame_index: usize,
    is_dynamic: bool,
    grid: usize,
) -> Vec<Observation> {
    let raw = frame.as_raw();
    let frame_area = (width * height) as f32;
    let mut out = Vec::new();
    for comp in connected_components(mask, width, height) {
        let [x0, y0, x1, y1] = comp.bbox;
        let bw = x1 - x0;
        let bh = y1 - y0;
        let area = comp.pixels.len() as f32;
        if area < (frame_area * 0.0012).max(24.0) || bw < 4 || bh < 4 {
            continue;
        }
        if bw as f32 > width as f32 * 0.48 || bh as f32 > height as f32 * 0.78 {
            continue;
        }
        let fill = area / (bw * bh) as f32;
        if fill < 0.22 {
            continue;
        }
        let aspect = bh as f32 / bw as f32;
        if !(0.35..=5.5).contains(&aspect) {
            continue;
        }
        let mut sx = 0.0f32;
        let mut sy = 0.0f32;
        let mut rgb_sum = [0.0f32; 3];
        let mut lumas = Vec::with_capacity(comp.pixels.len());
        for &idx in &comp.pixels {
            sx += (idx % width) as f32;
            sy += (idx / width) as f32;
            let p = idx * 3;
            let r = raw[p] as f32 / 255.0;
            let g = raw[p + 1] as f32 / 255.0;
            let b = raw[p + 2] as f32 / 255.0;
            rgb_sum[0] += r;
            rgb_sum[1] += g;
            rgb_sum[2] += b;
            // Use HSV Value `max(R, G, B)` rather than Rec.601 luma so a pure
            // red explosion/fireball reads at its true peak intensity (~1.0).
            lumas.push(r.max(g).max(b));
        }
        let mean_rgb = [rgb_sum[0] / area, rgb_sum[1] / area, rgb_sum[2] / area];
        let mean_luma = lumas.iter().sum::<f32>() / lumas.len().max(1) as f32;
        lumas.sort_by(f32::total_cmp);
        let peak_luma = lumas[((lumas.len() as f32 * 0.95) as usize).min(lumas.len() - 1)];

        // Compute foreground vs surrounding ring RGB contrast.
        let pad = 6usize;
        let rx0 = x0.saturating_sub(pad);
        let ry0 = y0.saturating_sub(pad);
        let rx1 = (x1 + pad).min(width);
        let ry1 = (y1 + pad).min(height);
        let mut ring_rgb = [0.0f32; 3];
        let mut ring_n = 0.0f32;
        for y in ry0..ry1 {
            for x in rx0..rx1 {
                let idx = y * width + x;
                if mask[idx] || hud_mask[idx] {
                    continue;
                }
                let p = idx * 3;
                ring_rgb[0] += raw[p] as f32 / 255.0;
                ring_rgb[1] += raw[p + 1] as f32 / 255.0;
                ring_rgb[2] += raw[p + 2] as f32 / 255.0;
                ring_n += 1.0;
            }
        }
        let chroma_contrast = if ring_n > 0.0 {
            let dr = mean_rgb[0] - ring_rgb[0] / ring_n;
            let dg = mean_rgb[1] - ring_rgb[1] / ring_n;
            let db = mean_rgb[2] - ring_rgb[2] / ring_n;
            (dr * dr + dg * dg + db * db).sqrt()
        } else {
            0.0
        };

        let centroid = [sx / area, sy / area];
        let (cu, cv) = global_motion(model, centroid[0], centroid[1]);
        // A motion difference after a global camera model still lights up a
        // near surface's parallax. Ask the relation instead: a body moves
        // differently from the ring of world around it; a wall moves with it.
        // The ring's own match becomes the local camera flow, so a residual
        // measured later is against the local background, not the frame mean.
        let detected_dynamic = is_dynamic;
        let mut relative_dynamic = is_dynamic;
        let mut camera_flow = [cu, cv];
        // Opt-in. The motion-form relation already removes the wall false
        // positives on its own (motion Unknown); on the one body in the measured
        // window the ring flow adds a periodic false positive and raises the
        // contaminated residual (86 -> 189 px/s). Keep it as a diagnostic until a
        // body-dominant clip shows it helps. `RHEO_LOCAL_VETO=1` enables it.
        let local_veto = std::env::var("RHEO_LOCAL_VETO")
            .map(|value| value == "1")
            .unwrap_or(false);
        if let (true, true, Some(prev)) = (is_dynamic, local_veto, prev) {
            let gate = (bw.max(bh) / 3).clamp(3, 12) as i32;
            let pad = (bw.max(bh) / 3).clamp(3, 10);
            let mut ring: Vec<(usize, usize)> = Vec::new();
            for y in y0.saturating_sub(pad)..(y1 + pad).min(height) {
                for x in x0.saturating_sub(pad)..(x1 + pad).min(width) {
                    let idx = y * width + x;
                    if !mask[idx] && !hud_mask[idx] {
                        ring.push((x, y));
                    }
                }
            }
            // The bbox interior, not the difference pixels: the mask marks the
            // pixels that *changed*, and matching changed pixels back to the
            // previous frame is an ambiguous, flat SAD surface. The interior is
            // the whole patch, so its best shift is the patch's own motion.
            let body: Vec<(usize, usize)> = (y0..y1)
                .flat_map(|y| (x0..x1).map(move |x| (x, y)))
                .filter(|&(x, y)| !hud_mask[y * width + x])
                .collect();
            // The SAD is over `gate^2` shifts; cap the sample count so a large
            // component cannot make detection quadratic in its own area.
            let stride = (ring.len() / 256).max(1);
            let ring: Vec<(usize, usize)> = ring.into_iter().step_by(stride).collect();
            let stride = (body.len() / 256).max(1);
            let body: Vec<(usize, usize)> = body.into_iter().step_by(stride).collect();
            let prev_raw = prev.as_raw();
            if let (Some((ring_shift, ring_sad)), Some((body_shift, body_sad))) = (
                match_displacement(prev_raw, raw, hud_mask, &ring, [cu, cv], gate, width, height),
                match_displacement(prev_raw, raw, hud_mask, &body, [cu, cv], gate, width, height),
            ) {
                let at_ring =
                    displacement_sad(prev_raw, raw, hud_mask, &body, ring_shift, width, height)
                        .unwrap_or(u32::MAX);
                let relative =
                    (body_shift[0] - ring_shift[0]).hypot(body_shift[1] - ring_shift[1]);
                // A body must be explained materially better by its own motion
                // than by the surround's. Equal fit means the patch moves with
                // the world (a wall); a flat or repetitive texture makes the
                // displacement difference alone unreliable.
                relative_dynamic = body_sad.saturating_mul(2) < at_ring;
                camera_flow = ring_shift;
                if std::env::var("RHEO_TRACK_DEBUG").is_ok() {
                    eprintln!(
                        "veto: frame {frame_index} bbox {:?} body {body_shift:?} sad {body_sad} ring {ring_shift:?} sad {ring_sad} at_ring {at_ring} rel {relative:.2} dynamic {relative_dynamic}",
                        comp.bbox
                    );
                }
            }
        }
        let (
            final_bbox,
            final_area,
            final_centroid,
            final_rgb,
            final_peak,
            final_mean,
            patch_mask,
            patch_rgb,
        ) = if detected_dynamic {
            let Some(refined) =
                refine_dynamic_foreground(raw, hud_mask, width, height, comp.bbox, mask, grid)
            else {
                // Pure trailing background ghost or low-contrast noise; keep
                // raw diff only if it is genuinely bright/contrasting (e.g. a
                // flash/transient that must still be counted and rejected).
                if peak_luma < 0.80 {
                    continue;
                }
                let (pm, pr) = resample_patch(mask, raw, width, comp.bbox, grid);
                out.push(Observation {
                    frame: frame_index,
                    bbox: comp.bbox,
                    centroid,
                    area,
                    camera_flow,
                    is_dynamic: relative_dynamic,
                    mean_rgb,
                    peak_luma,
                    mean_luma,
                    chroma_contrast,
                    mask: pm,
                    rgb: pr,
                    carried: false,
                });
                continue;
            };
            refined
        } else {
            let (pm, pr) = resample_patch(mask, raw, width, comp.bbox, grid);
            (
                comp.bbox, area, centroid, mean_rgb, peak_luma, mean_luma, pm, pr,
            )
        };
        // Deduplicate if two motion-edge seeds (e.g. left & right limbs) grew
        // into the exact same body silhouette.
        if out.iter().any(|prev| bbox_iou(prev.bbox, final_bbox) > 0.5) {
            continue;
        }
        out.push(Observation {
            frame: frame_index,
            bbox: final_bbox,
            centroid: final_centroid,
            area: final_area,
            camera_flow,
            is_dynamic: relative_dynamic,
            mean_rgb: final_rgb,
            peak_luma: final_peak,
            mean_luma: final_mean,
            chroma_contrast,
            mask: patch_mask,
            rgb: patch_rgb,
            carried: false,
        });
    }
    out
}

/// A two-frame motion difference leaves a hollow interior and a trailing
/// background ghost. Refine the foreground inside `bbox` in the current frame
/// by comparing pixels against the surrounding background ring, keeping the
/// dominant connected foreground body.
#[allow(clippy::type_complexity)]
fn refine_dynamic_foreground(
    raw: &[u8],
    hud_mask: &[bool],
    width: usize,
    height: usize,
    bbox: [usize; 4],
    diff_mask: &[bool],
    grid: usize,
) -> Option<(
    [usize; 4],
    f32,
    [f32; 2],
    [f32; 3],
    f32,
    f32,
    Vec<f32>,
    Vec<[f32; 3]>,
)> {
    let [sx0, sy0, sx1, sy1] = bbox;
    if sx1 <= sx0 || sy1 <= sy0 {
        return None;
    }
    // Expand a local search window around the motion seed so flood-fill
    // recovers the entire body (head, torso, limbs), not just its leading edge.
    let margin = (width.min(height) / 4).clamp(24, 56);
    let wx0 = sx0.saturating_sub(margin);
    let wy0 = sy0.saturating_sub(margin);
    let wx1 = (sx1 + margin).min(width);
    let wy1 = (sy1 + margin).min(height);
    let bw = wx1 - wx0;
    let bh = wy1 - wy0;

    // Sample the outer border of the search window as the local background model.
    let mut ring = Vec::new();
    for y in wy0..wy1 {
        for x in wx0..wx1 {
            if x >= wx0 + 4 && x + 4 < wx1 && y >= wy0 + 4 && y + 4 < wy1 {
                continue;
            }
            let idx = y * width + x;
            if hud_mask[idx] || diff_mask[idx] {
                continue;
            }
            let p = idx * 3;
            ring.push([raw[p] as f32, raw[p + 1] as f32, raw[p + 2] as f32]);
        }
    }
    if ring.len() < 16 {
        return None;
    }
    let mut bg = [0.0f32; 3];
    for c in &ring {
        bg[0] += c[0];
        bg[1] += c[1];
        bg[2] += c[2];
    }
    let rn = ring.len() as f32;
    bg = [bg[0] / rn, bg[1] / rn, bg[2] / rn];
    let var = ring
        .iter()
        .map(|c| (c[0] - bg[0]).powi(2) + (c[1] - bg[1]).powi(2) + (c[2] - bg[2]).powi(2))
        .sum::<f32>()
        / rn;
    let thresh = (var.sqrt() * 2.1).clamp(28.0, 95.0);

    // Foreground map inside the window.
    let mut fg = vec![false; bw * bh];
    for ly in 0..bh {
        for lx in 0..bw {
            let idx = (wy0 + ly) * width + (wx0 + lx);
            if hud_mask[idx] {
                continue;
            }
            let p = idx * 3;
            let dist = ((raw[p] as f32 - bg[0]).powi(2)
                + (raw[p + 1] as f32 - bg[1]).powi(2)
                + (raw[p + 2] as f32 - bg[2]).powi(2))
            .sqrt();
            if dist > thresh {
                fg[ly * bw + lx] = true;
            }
        }
    }

    // Flood-fill only from foreground pixels that lie inside the motion seed.
    // A trailing background ghost has no foreground pixels in the current frame
    // and therefore yields an empty region and disappears cleanly.
    let mut visited = vec![false; bw * bh];
    let mut stack = Vec::new();
    for gy in sy0..sy1 {
        for gx in sx0..sx1 {
            let idx = gy * width + gx;
            if !diff_mask[idx] {
                continue;
            }
            let li = (gy - wy0) * bw + (gx - wx0);
            if fg[li] && !visited[li] {
                visited[li] = true;
                stack.push(li);
            }
        }
    }
    let mut pixels = Vec::new();
    let mut lx0 = bw;
    let mut ly0 = bh;
    let mut lx1 = 0usize;
    let mut ly1 = 0usize;
    while let Some(li) = stack.pop() {
        let lx = li % bw;
        let ly = li / bw;
        pixels.push(li);
        lx0 = lx0.min(lx);
        lx1 = lx1.max(lx + 1);
        ly0 = ly0.min(ly);
        ly1 = ly1.max(ly + 1);
        if lx > 0 && fg[li - 1] && !visited[li - 1] {
            visited[li - 1] = true;
            stack.push(li - 1);
        }
        if lx + 1 < bw && fg[li + 1] && !visited[li + 1] {
            visited[li + 1] = true;
            stack.push(li + 1);
        }
        if ly > 0 && fg[li - bw] && !visited[li - bw] {
            visited[li - bw] = true;
            stack.push(li - bw);
        }
        if ly + 1 < bh && fg[li + bw] && !visited[li + bw] {
            visited[li + bw] = true;
            stack.push(li + bw);
        }
    }
    if pixels.len() < 24 {
        return None;
    }
    let nbw = (lx1 - lx0).max(1);
    let nbh = (ly1 - ly0).max(1);
    if nbw as f32 > width as f32 * 0.48 || nbh as f32 > height as f32 * 0.78 {
        return None;
    }
    let mut best_mask = vec![false; bw * bh];
    let mut sx = 0.0f32;
    let mut sy = 0.0f32;
    let mut rgb_sum = [0.0f32; 3];
    let mut lumas = Vec::with_capacity(pixels.len());
    for &pi in &pixels {
        best_mask[pi] = true;
        let gx = wx0 + pi % bw;
        let gy = wy0 + pi / bw;
        sx += gx as f32;
        sy += gy as f32;
        let p = (gy * width + gx) * 3;
        let r = raw[p] as f32 / 255.0;
        let g = raw[p + 1] as f32 / 255.0;
        let b = raw[p + 2] as f32 / 255.0;
        rgb_sum[0] += r;
        rgb_sum[1] += g;
        rgb_sum[2] += b;
        lumas.push(r.max(g).max(b));
    }
    let area = pixels.len() as f32;
    let mean_rgb = [rgb_sum[0] / area, rgb_sum[1] / area, rgb_sum[2] / area];
    let mean_luma = lumas.iter().sum::<f32>() / lumas.len().max(1) as f32;
    lumas.sort_by(f32::total_cmp);
    let peak_luma = lumas[((lumas.len() as f32 * 0.95) as usize).min(lumas.len() - 1)];

    let mut out_mask = vec![0.0f32; grid * grid];
    let mut out_rgb = vec![[0.0f32; 3]; grid * grid];
    for gy in 0..grid {
        let sy_l = (ly0 as f32 + (gy as f32 + 0.5) / grid as f32 * nbh as f32) as usize;
        let sy_l = sy_l.min(ly1 - 1);
        for gx in 0..grid {
            let sx_l = (lx0 as f32 + (gx as f32 + 0.5) / grid as f32 * nbw as f32) as usize;
            let sx_l = sx_l.min(lx1 - 1);
            let dst = gy * grid + gx;
            out_mask[dst] = if best_mask[sy_l * bw + sx_l] {
                1.0
            } else {
                0.0
            };
            let p = ((wy0 + sy_l) * width + (wx0 + sx_l)) * 3;
            out_rgb[dst] = [
                raw[p] as f32 / 255.0,
                raw[p + 1] as f32 / 255.0,
                raw[p + 2] as f32 / 255.0,
            ];
        }
    }
    Some((
        [wx0 + lx0, wy0 + ly0, wx0 + lx1, wy0 + ly1],
        area,
        [sx / area, sy / area],
        mean_rgb,
        peak_luma,
        mean_luma,
        out_mask,
        out_rgb,
    ))
}

fn resample_patch(
    mask: &[bool],
    raw: &[u8],
    width: usize,
    bbox: [usize; 4],
    grid: usize,
) -> (Vec<f32>, Vec<[f32; 3]>) {
    let [x0, y0, x1, y1] = bbox;
    let bw = (x1 - x0).max(1) as f32;
    let bh = (y1 - y0).max(1) as f32;
    let mut out_mask = vec![0.0f32; grid * grid];
    let mut out_rgb = vec![[0.0f32; 3]; grid * grid];
    for gy in 0..grid {
        let sy = (y0 as f32 + (gy as f32 + 0.5) / grid as f32 * bh) as usize;
        let sy = sy.min(y1 - 1);
        for gx in 0..grid {
            let sx = (x0 as f32 + (gx as f32 + 0.5) / grid as f32 * bw) as usize;
            let sx = sx.min(x1 - 1);
            let src = sy * width + sx;
            let dst = gy * grid + gx;
            out_mask[dst] = if mask[src] { 1.0 } else { 0.0 };
            let p = src * 3;
            out_rgb[dst] = [
                raw[p] as f32 / 255.0,
                raw[p + 1] as f32 / 255.0,
                raw[p + 2] as f32 / 255.0,
            ];
        }
    }
    (out_mask, out_rgb)
}

/// Continue a track past its last detection by constant velocity.
///
/// The detector reports a creature for a few frames per encounter; the body is
/// still there in between. Each extrapolated sample is `carried`: it is a
/// trajectory point with the last detection's mask, so it may time a track but
/// must never teach shape.
/// Continue a track past its last detection by **correlation re-acquisition**.
///
/// Extrapolation alone was rejected: a predicted tail carries no observation and
/// every classification threw it away. Here the next frame must actually contain
/// the body — the patch at the predicted centre has to match as well as the
/// track's own last two detections match each other. That reference is the
/// body's measured stability, so the acceptance has no tuned threshold.
fn extend_track(track: &mut RawTrack, lumas: &[Vec<u8>], width: usize, height: usize) {
    let observed: Vec<Observation> = track.obs.iter().filter(|o| !o.carried).cloned().collect();
    if observed.len() < 2 {
        return;
    }
    if std::env::var("RHEO_TRACK_DEBUG").is_ok() {
        eprintln!(
            "extend: track span {}..{} obs {} vel {:?}",
            observed[0].frame,
            observed.last().unwrap().frame,
            observed.len(),
            track.velocity
        );
    }
    let patch = |frame: usize, bbox: [usize; 4]| -> Option<Vec<f32>> {
        let row = lumas.get(frame)?;
        let [x0, y0, x1, y1] = bbox;
        if x1 <= x0 || y1 <= y0 || x1 > width || y1 > height {
            return None;
        }
        Some(
            (y0..y1)
                .flat_map(|y| (x0..x1).map(move |x| (x, y)))
                .map(|(x, y)| row[y * width + x] as f32 / 255.0)
                .collect(),
        )
    };
    let score = |a: &[f32], b: &[f32]| -> f32 {
        if a.len() != b.len() || a.is_empty() {
            return 0.0;
        }
        1.0 - a.iter().zip(b).map(|(x, y)| (x - y).abs()).sum::<f32>() / a.len() as f32
    };
    // One template size, two centres. Each sample's own bbox differs by a few
    // pixels, so comparing the raw patches returned length mismatch and a
    // reference of exactly 0.0 — which silently disabled the whole extension.
    let last_two = &observed[observed.len() - 2..];
    let size = [
        last_two[1].bbox[2] - last_two[1].bbox[0],
        last_two[1].bbox[3] - last_two[1].bbox[1],
    ];
    let centred = |obs: &Observation| -> [usize; 4] {
        let x = (obs.centroid[0] as usize).saturating_sub(size[0] / 2);
        let y = (obs.centroid[1] as usize).saturating_sub(size[1] / 2);
        [x, y, x + size[0], y + size[1]]
    };
    let (Some(previous), Some(latest)) = (
        patch(last_two[0].frame, centred(&last_two[0])),
        patch(last_two[1].frame, centred(&last_two[1])),
    ) else {
        return;
    };
    let reference = score(&previous, &latest);
    let debug = std::env::var("RHEO_TRACK_DEBUG").is_ok();
    if reference <= 0.0 {
        if debug {
            eprintln!("extend: reference {reference:.3} -> stop");
        }
        return;
    }
    let template = latest;
    // Score the template against a rectangle in place. The search below visits
    // ~(2*gate+1)^2 offsets per frame; allocating a patch for each one was the
    // measured bottleneck (76 % of a capture's analysis time).
    let score_at = |frame: usize, bbox: [usize; 4]| -> Option<f32> {
        let row = lumas.get(frame)?;
        let [x0, y0, x1, y1] = bbox;
        if x1 <= x0 || y1 <= y0 || x1 > width || y1 > height {
            return None;
        }
        let mut sum = 0.0f32;
        let mut index = 0usize;
        for y in y0..y1 {
            for x in x0..x1 {
                sum += (template[index] - row[y * width + x] as f32 / 255.0).abs();
                index += 1;
            }
        }
        Some(1.0 - sum / template.len() as f32)
    };
    let gate = size[0].max(size[1]).max(4);
    // The window is the body's own size, so an exhaustive ±gate sweep is
    // O(gate^2 x area) -- quartic in the body's extent, and the measured cost on
    // a long capture. Motion is already predicted by the track's velocity: a
    // coarse stride over the window plus a unit refinement around the winner
    // finds the same minimum with a bounded patch count (~514) at any gate.
    let coarse = (gate / 8).clamp(1, 8);
    let mut current = last_two[1].clone();
    let limit = (lumas.len().saturating_sub(1)).min(current.frame + 2 * observed.len());
    for frame in (current.frame + 1)..=limit {
        let step = (frame - current.frame) as f32;
        let predict = [
            current.centroid[0] + track.velocity[0] * step,
            current.centroid[1] + track.velocity[1] * step,
        ];
        let mut best: Option<(f32, [usize; 4])> = None;
        let mut scores: Vec<f32> = Vec::new();
        let mut probe = |dx: i32, dy: i32, best: &mut Option<(f32, [usize; 4])>,
                         scores: &mut Vec<f32>| {
            let origin = [
                (predict[0] as i32 + dx).max(0) as usize,
                (predict[1] as i32 + dy).max(0) as usize,
            ];
            let bbox = [
                origin[0].saturating_sub(size[0] / 2),
                origin[1].saturating_sub(size[1] / 2),
                origin[0].saturating_sub(size[0] / 2) + size[0],
                origin[1].saturating_sub(size[1] / 2) + size[1],
            ];
            let Some(value) = score_at(frame, bbox) else {
                return;
            };
            scores.push(value);
            if best.is_none_or(|(b, _)| value > b) {
                *best = Some((value, bbox));
            }
        };
        let step = coarse as i32;
        let mut dy = -(gate as i32);
        while dy <= gate as i32 {
            let mut dx = -(gate as i32);
            while dx <= gate as i32 {
                probe(dx, dy, &mut best, &mut scores);
                dx += step;
            }
            dy += step;
        }
        if let Some((_, [bx, by, _, _])) = best {
            let centre = [
                (0.5 * (bx + size[0]) as f32) as i32,
                (0.5 * (by + size[1]) as f32) as i32,
            ];
            for oy in -(step - 1)..=(step - 1) {
                for ox in -(step - 1)..=(step - 1) {
                    let dx = centre[0] - predict[0] as i32 + ox;
                    let dy = centre[1] - predict[1] as i32 + oy;
                    if dx.abs() <= gate as i32 && dy.abs() <= gate as i32 && dx % step != 0 {
                        probe(dx, dy, &mut best, &mut scores);
                    }
                }
            }
        }
        // Scale-free acceptance: the best candidate must be nearer the body's
        // measured stability than to the frame's own background. An absolute
        // gate against self-similarity is useless here — that reference is
        // 0.93-0.97 for a near-static body, so nothing real can reach it.
        scores.sort_by(f32::total_cmp);
        let background = scores.get(scores.len() / 2).copied().unwrap_or(0.0);
        if debug {
            eprintln!(
                "extend: frame {frame} candidates {} best {:?} background {background:.3} reference {reference:.3}",
                scores.len(),
                best.map(|(v, _)| (v * 1000.0).round() / 1000.0)
            );
        }
        let Some((value, bbox)) = best.filter(|(value, _)| {
            (value - reference).abs() < (value - background).abs()
        }) else {
            if debug {
                eprintln!("extend: frame {frame} rejected");
            }
            break;
        };
        let mut next = current.clone();
        next.frame = frame;
        next.bbox = bbox;
        next.centroid = [
            0.5 * (bbox[0] + bbox[2]) as f32,
            0.5 * (bbox[1] + bbox[3]) as f32,
        ];
        next.carried = true;
        track.obs.push(next.clone());
        current = next;
        let _ = value;
    }
}

fn link_tracks(
    all_obs: &[Vec<Observation>],
    camera_models: &[[f32; 12]],
    width: usize,
    height: usize,
) -> Vec<RawTrack> {
    let mut tracks: Vec<RawTrack> = Vec::new();
    let max_gate = (width.min(height) as f32 * 0.24).max(28.0);
    for (_frame, observations) in all_obs.iter().enumerate() {
        let mut used = vec![false; tracks.len()];
        for obs in observations {
            let mut best: Option<(usize, f32)> = None;
            for (ti, track) in tracks.iter().enumerate() {
                if used[ti] {
                    continue;
                }
                let last = track.obs.last().unwrap();
                let dt = obs.frame.saturating_sub(last.frame);
                if dt == 0 || dt > 2 {
                    continue;
                }
                let (cu, cv) = if last.frame > 0 && last.frame - 1 < camera_models.len() {
                    global_motion(
                        &camera_models[last.frame - 1],
                        last.centroid[0],
                        last.centroid[1],
                    )
                } else {
                    (0.0, 0.0)
                };
                let pred_x = last.centroid[0] + (cu + track.velocity[0]) * dt as f32;
                let pred_y = last.centroid[1] + (cv + track.velocity[1]) * dt as f32;
                let dist = (obs.centroid[0] - pred_x).hypot(obs.centroid[1] - pred_y);
                let colour_dist = ((obs.mean_rgb[0] - last.mean_rgb[0]).powi(2)
                    + (obs.mean_rgb[1] - last.mean_rgb[1]).powi(2)
                    + (obs.mean_rgb[2] - last.mean_rgb[2]).powi(2))
                .sqrt();
                let area_ratio = (obs.area / last.area.max(1.0)).max(last.area / obs.area.max(1.0));
                if dist > max_gate || area_ratio > 8.0 || colour_dist > 0.65 {
                    continue;
                }
                let cost = dist + colour_dist * 30.0 + (area_ratio - 1.0) * 8.0;
                if best.map_or(true, |(_, best_cost)| cost < best_cost) {
                    best = Some((ti, cost));
                }
            }
            if let Some((ti, _)) = best {
                used[ti] = true;
                let track = &mut tracks[ti];
                let last = track.obs.last().unwrap();
                let dt = (obs.frame - last.frame).max(1) as f32;
                let res_x = (obs.centroid[0] - last.centroid[0]) / dt - obs.camera_flow[0];
                let res_y = (obs.centroid[1] - last.centroid[1]) / dt - obs.camera_flow[1];
                track.velocity[0] = 0.6 * track.velocity[0] + 0.4 * res_x;
                track.velocity[1] = 0.6 * track.velocity[1] + 0.4 * res_y;
                track.obs.push(obs.clone());
            } else {
                tracks.push(RawTrack {
                    obs: vec![obs.clone()],
                    velocity: [0.0, 0.0],
                });
                used.push(true);
            }
        }
    }
    tracks
}

fn summarize_track(
    track: &RawTrack,
    frames: &[image::RgbImage],
    hud_mask: &[bool],
    width: usize,
    height: usize,
    frame_area: f32,
    options: HoloOptions,
) -> Option<EntityHologram> {
    let samples = track.obs.len();
    if samples < 2 {
        return None;
    }
    let first_frame = track.obs.first()?.frame;
    let last_frame = track.obs.last()?.frame;
    let duration_s = (last_frame - first_frame + 1) as f32 / options.fps.max(1.0e-3);

    // Observer-attached (bobbing first-person viewmodel / screen overlay) test:
    // if the pattern stays glued to the same screen coordinate while the world
    // moves behind it, or sits directly on the HUD border with small screen
    // drift, it belongs to the observer idempotent, not the world.
    let min_cx = track
        .obs
        .iter()
        .map(|o| o.centroid[0])
        .fold(f32::INFINITY, f32::min);
    let max_cx = track
        .obs
        .iter()
        .map(|o| o.centroid[0])
        .fold(f32::NEG_INFINITY, f32::max);
    let min_cy = track
        .obs
        .iter()
        .map(|o| o.centroid[1])
        .fold(f32::INFINITY, f32::min);
    let max_cy = track
        .obs
        .iter()
        .map(|o| o.centroid[1])
        .fold(f32::NEG_INFINITY, f32::max);
    let screen_span_x = max_cx - min_cx;
    let screen_span_y = max_cy - min_cy;
    let mean_cam_speed = track
        .obs
        .iter()
        .map(|o| o.camera_flow[0].hypot(o.camera_flow[1]))
        .sum::<f32>()
        / samples as f32;
    let hud_touch_frac = track
        .obs
        .iter()
        .filter(|o| {
            let [x0, y0, x1, y1] = o.bbox;
            let row = y1.min(height - 1);
            let touches_bottom_hud = (x0..x1.min(width)).any(|x| hud_mask[row * width + x]);
            let touches_top = y0 <= 2;
            touches_bottom_hud || touches_top
        })
        .count() as f32
        / samples as f32;
    if (hud_touch_frac > 0.35
        && screen_span_x < width as f32 * 0.12
        && screen_span_y < height as f32 * 0.12)
        || (hud_touch_frac >= 0.60 && screen_span_x < width as f32 * 0.10)
        || (samples >= 5
            && mean_cam_speed > 1.2
            && screen_span_x < width as f32 * 0.07
            && screen_span_y < height as f32 * 0.08)
    {
        return None;
    }

    // Reject horizon/sky/wall parallax bands glued to the top or outer edges.
    let top_or_side_frac = track
        .obs
        .iter()
        .filter(|o| {
            let [x0, y0, x1, _] = o.bbox;
            y0 <= 3 || x0 <= 3 || x1 + 3 >= width
        })
        .count() as f32
        / samples as f32;

    // Area coherence & expansion ratio.
    let mut min_area = f32::INFINITY;
    let mut max_area = 0.0f32;
    let mut area_sum = 0.0f32;
    let mut divergences = Vec::with_capacity(samples.saturating_sub(1));
    for (i, obs) in track.obs.iter().enumerate() {
        min_area = min_area.min(obs.area);
        max_area = max_area.max(obs.area);
        area_sum += obs.area;
        if i > 0 {
            let prev = track.obs[i - 1].area.max(1.0);
            divergences.push((obs.area - prev).abs() / prev);
        }
    }
    divergences.sort_by(f32::total_cmp);
    let area_divergence = if divergences.is_empty() {
        0.0
    } else {
        divergences[divergences.len() / 2]
    };
    let expansion_ratio = max_area / min_area.max(1.0);
    let mean_area_frac = (area_sum / samples as f32) / frame_area.max(1.0);

    // Camera-compensated residual motion trajectory.
    let mut res_disp = [0.0f32; 2];
    let mut res_path = 0.0f32;
    let mut motion_samples = Vec::with_capacity(samples);
    let mut world_pos = [0.0f32; 2];
    motion_samples.push(rheo_motion::TrackSample {
        t: track.obs[0].frame as f32 / options.fps.max(1.0e-3),
        xyz: [0.0, 0.0, 0.0],
    });
    for pair in track.obs.windows(2) {
        let dt = (pair[1].frame - pair[0].frame).max(1) as f32;
        let rx = pair[1].centroid[0] - pair[0].centroid[0] - pair[1].camera_flow[0] * dt;
        let ry = pair[1].centroid[1] - pair[0].centroid[1] - pair[1].camera_flow[1] * dt;
        res_disp[0] += rx;
        res_disp[1] += ry;
        res_path += rx.hypot(ry);
        world_pos[0] += rx;
        world_pos[1] += ry;
        motion_samples.push(rheo_motion::TrackSample {
            t: pair[1].frame as f32 / options.fps.max(1.0e-3),
            xyz: [world_pos[0] * 0.01, world_pos[1] * 0.01, 0.0],
        });
    }
    let net_disp = res_disp[0].hypot(res_disp[1]);
    let residual_speed_px_s = res_path / duration_s.max(1.0e-3);
    let residual_linearity = if res_path > 1.0e-4 {
        (net_disp / res_path).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let motion_class = rheo_motion::classify(&motion_samples);

    let dynamic_fraction =
        track.obs.iter().filter(|o| o.is_dynamic).count() as f32 / samples as f32;
    let peak_luma = track.obs.iter().map(|o| o.peak_luma).fold(0.0f32, f32::max);
    let mean_luma = track.obs.iter().map(|o| o.mean_luma).sum::<f32>() / samples as f32;
    let chroma_contrast = track.obs.iter().map(|o| o.chroma_contrast).sum::<f32>() / samples as f32;

    let mean_chroma = track
        .obs
        .iter()
        .map(|o| {
            o.mean_rgb[0].max(o.mean_rgb[1]).max(o.mean_rgb[2])
                - o.mean_rgb[0].min(o.mean_rgb[1]).min(o.mean_rgb[2])
        })
        .sum::<f32>()
        / samples as f32;

    // Three relations, not a type ladder. Attachment (observer vs world vs
    // viewport edge) is handled above by the viewmodel/HUD `return None` and
    // the top/side band. Expansion is a form over the track's own persistence:
    // a transient diverges. Motion is the track's form relative to its
    // surround, delegated to `rheo-motion` so the kind is a projection of
    // forms, never a band of magnitude.
    // A sprite-era enemy (a Q2 billboard) is a compact, coloured, humanoid
    // silhouette that grows *smoothly* as the player approaches. A muzzle flash
    // or explosion grows chaotically and is white-hot. The distinction is form —
    // smooth perspective growth, a tall aspect and colour — not a brightness
    // band. Measure the aspect over the track's own boxes, not the best frame.
    let mut median_aspects: Vec<f32> = track
        .obs
        .iter()
        .map(|obs| {
            (obs.bbox[3] - obs.bbox[1]).max(1) as f32 / (obs.bbox[2] - obs.bbox[0]).max(1) as f32
        })
        .collect();
    median_aspects.sort_by(f32::total_cmp);
    let track_aspect = median_aspects
        .get(median_aspects.len() / 2)
        .copied()
        .unwrap_or(1.0);
    let growing_body = samples >= 4
        && duration_s <= 2.5
        && mean_area_frac < 0.03
        && expansion_ratio <= 8.0
        && area_divergence < 0.30
        && (1.0..=3.5).contains(&track_aspect)
        && chroma_contrast >= 0.15
        && mean_luma > 0.08
        && mean_luma < 0.85;
    let transient = !growing_body
        && ((duration_s < 1.25 && (expansion_ratio > 2.2 || area_divergence > 0.36))
            || (samples <= 5 && peak_luma > 0.84 && mean_luma > 0.56 && dynamic_fraction > 0.5)
            || (samples <= 5 && mean_chroma > 0.45 && dynamic_fraction > 0.6)
            || (peak_luma > 0.94
                && mean_chroma > 0.40
                && expansion_ratio > 2.2
                && dynamic_fraction > 0.6));
    let translating = matches!(motion_class.class, rheo_motion::MotionClass::Translation);
    let periodic = matches!(motion_class.class, rheo_motion::MotionClass::Periodic { .. });
    let anchored = matches!(motion_class.class, rheo_motion::MotionClass::Static);
    let kind = if top_or_side_frac > 0.5 {
        // A band glued to the viewport top or side is the horizon, a wall edge
        // or a UI strip, whatever its growth form.
        EntityKind::Unknown
    } else if growing_body {
        EntityKind::Creature
    } else if transient {
        EntityKind::TransientEffect
    } else if expansion_ratio > 5.0 {
        EntityKind::Unknown
    } else if translating
        && mean_area_frac < 0.025
        && duration_s < 1.8
        && residual_linearity > 0.78
    {
        EntityKind::Projectile
    } else if periodic && samples >= options.min_item_frames && residual_speed_px_s < 10.0 {
        EntityKind::AnimatingAsset
    } else if (translating || periodic)
        && samples >= options.min_creature_frames
        && mean_area_frac >= 0.0015
        && mean_area_frac <= 0.25
        && area_divergence < 0.40
    {
        EntityKind::Creature
    } else if anchored
        && samples >= options.min_item_frames
        && mean_area_frac >= 0.0015
        && mean_area_frac <= 0.14
        && chroma_contrast >= 0.14
        && area_divergence < 0.35
    {
        EntityKind::Item
    } else {
        EntityKind::Unknown
    };

    // One line per entity: the decision, its motion form, and the inputs that
    // fed it. A diagnosis is a grep, not a flood of per-frame scores.
    if std::env::var("RHEO_TRACK_TRACE")
        .is_ok_and(|value| value.contains("entity"))
    {
        eprintln!(
            "entity: frames {first_frame}..{last_frame} kind {kind:?} motion {:?} conf {:.2} dyn {dynamic_fraction:.2} speed {residual_speed_px_s:.1} lin {residual_linearity:.2} exp {expansion_ratio:.2} area {mean_area_frac:.4} chroma {chroma_contrast:.2}",
            motion_class.class,
            motion_class.confidence
        );
    }

    // Best representative frame: largest area weighted by foreground contrast.
    let best = track.obs.iter().max_by(|a, b| {
        let sa = a.area * (0.25 + a.chroma_contrast);
        let sb = b.area * (0.25 + b.chroma_contrast);
        sa.total_cmp(&sb)
    })?;
    let [bx0, by0, bx1, by1] = best.bbox;
    let aspect = (by1 - by0).max(1) as f32 / (bx1 - bx0).max(1) as f32;

    // Temporal consensus mask across up to 7 best frames (suppresses noise),
    // paired with the sharpest best-frame RGB so moving interior features
    // (eyes, armor trims) do not wash out in the temporal average.
    // Follow one body through time. The previous rule took the seven largest
    // frames, which in a busy clip are seven *different* bodies: their centres
    // jump, the consensus is a composite, and any downstream track abstains.
    // Continuity is the relation: a sample belongs to the body when its centre
    // is within a body's width of the one it follows.
    let centre_of = |obs: &Observation| {
        [
            0.5 * (obs.bbox[0] + obs.bbox[2]) as f32,
            0.5 * (obs.bbox[1] + obs.bbox[3]) as f32,
        ]
    };
    let mut by_time: Vec<&Observation> = track.obs.iter().collect();
    by_time.sort_by_key(|obs| obs.frame);
    let seed = by_time
        .iter()
        .enumerate()
        .max_by(|a, b| {
            let score = |o: &&Observation| o.area * (0.25 + o.chroma_contrast);
            score(&a.1).total_cmp(&score(&b.1))
        })
        .map(|(index, _)| index)
        .unwrap_or(0);
    let body_width = |obs: &Observation| (obs.bbox[2] - obs.bbox[0]).max(obs.bbox[3] - obs.bbox[1]) as f32;
    let gate = 1.5 * body_width(by_time[seed]);
    let mut ranked: Vec<&Observation> = vec![by_time[seed]];
    for step in 1..by_time.len() {
        for index in [seed.checked_sub(step), seed.checked_add(step)].into_iter().flatten() {
            let Some(candidate) = by_time.get(index) else {
                continue;
            };
            let last = centre_of(ranked.last().copied().unwrap_or(by_time[seed]));
            let centre = centre_of(candidate);
            let distance = (centre[0] - last[0]).hypot(centre[1] - last[1]);
            if distance <= gate && ranked.len() < 7 {
                ranked.push(candidate);
            }
        }
    }
    ranked.sort_by_key(|obs| obs.frame);
    ranked.truncate(7);
    let grid = options.grid();
    let mut mask = vec![0.0f32; grid * grid];
    let k = ranked.len() as f32;
    for obs in &ranked {
        for i in 0..grid * grid {
            mask[i] += obs.mask[i] / k;
        }
    }
    // The contact is the consensus silhouette's lowest foreground row; a flash
    // that only some frames show is averaged out, so the foot is the body's.
    let mut foot_row = None;
    for row in (0..grid).rev() {
        if (0..grid).any(|col| mask[row * grid + col] >= 0.4) {
            foot_row = Some(row);
            break;
        }
    }
    let (foot_frac, foot_x_frac) = match foot_row {
        Some(row) => {
            let cols: Vec<f32> = (0..grid)
                .filter(|col| mask[row * grid + *col] >= 0.4)
                .map(|col| col as f32 + 0.5)
                .collect();
            let x = if cols.is_empty() {
                0.5
            } else {
                cols.iter().sum::<f32>() / cols.len() as f32 / grid as f32
            };
            ((row as f32 + 1.0) / grid as f32, x)
        }
        None => (1.0, 0.5),
    };
    let rgb = best.rgb.clone();
    let symmetry = bilateral_symmetry(&mask, grid, grid);
    let _ = frames;

    // The track, not the consensus subset: carried samples are trajectory and
    // must be visible to a mover reading, while shape stays observed-only below.
    let mut track_obs: Vec<&Observation> = track.obs.iter().collect();
    track_obs.sort_by_key(|obs| obs.frame);
    let sample_observations: Vec<SampleObservation> = track_obs
        .iter()
        .map(|obs| SampleObservation {
            frame: obs.frame,
            provenance: if obs.carried { "carried".into() } else { "observed".into() },
            centre: [
                0.5 * (obs.bbox[0] + obs.bbox[2]) as f32,
                0.5 * (obs.bbox[1] + obs.bbox[3]) as f32,
            ],
            bbox: [
                obs.bbox[0] as f32,
                obs.bbox[1] as f32,
                obs.bbox[2] as f32,
                obs.bbox[3] as f32,
            ],
            foot: [
                obs.bbox[0] as f32
                    + foot_x_frac * (obs.bbox[2] - obs.bbox[0]) as f32,
                obs.bbox[1] as f32
                    + foot_frac * (obs.bbox[3] - obs.bbox[1]) as f32,
            ],
            mask: obs.mask.clone(),
            rgb: obs
                .rgb
                .iter()
                .map(|c| {
                    [
                        (c[0].clamp(0.0, 1.0) * 255.0) as u8,
                        (c[1].clamp(0.0, 1.0) * 255.0) as u8,
                        (c[2].clamp(0.0, 1.0) * 255.0) as u8,
                    ]
                })
                .collect(),
        })
        .collect();
    // Identity from the consensus itself, not from the best frame: the same
    // law then applies to any composition of the same samples.
    let (mean, area_frac) = mask_mean(&mask, &best.rgb);
    let (identity, identity_basis) = identity_of(aspect, area_frac, mean);

    Some(EntityHologram {
        id: 0,
        kind,
        provenance: "inferred".into(),
        first_frame,
        last_frame,
        best_frame: best.frame,
        samples,
        best_bbox: [bx0 as u32, by0 as u32, bx1 as u32, by1 as u32],
        best_bbox_norm: [
            bx0 as f32 / width as f32,
            by0 as f32 / height as f32,
            bx1 as f32 / width as f32,
            by1 as f32 / height as f32,
        ],
        duration_s,
        mean_area_frac,
        area_divergence,
        expansion_ratio,
        residual_speed_px_s,
        residual_linearity,
        dynamic_fraction,
        peak_luma,
        mean_luma,
        chroma_contrast,
        symmetry,
        aspect,
        grid_w: grid as u32,
        grid_h: grid as u32,
        mask,
        rgb,
        identity,
        identity_basis,
        motion: motion_class.class,
        sample_observations,
    })
}

fn bilateral_symmetry(mask: &[f32], w: usize, h: usize) -> f32 {
    let mut inter = 0.0f32;
    let mut union = 0.0f32;
    for y in 0..h {
        for x in 0..w {
            let a = mask[y * w + x] >= 0.4;
            let b = mask[y * w + (w - 1 - x)] >= 0.4;
            if a && b {
                inter += 1.0;
            }
            if a || b {
                union += 1.0;
            }
        }
    }
    if union <= 0.0 { 1.0 } else { inter / union }
}

fn bbox_iou(a: [usize; 4], b: [usize; 4]) -> f32 {
    let ix = a[2].min(b[2]).saturating_sub(a[0].max(b[0]));
    let iy = a[3].min(b[3]).saturating_sub(a[1].max(b[1]));
    let inter = (ix * iy) as f32;
    let area_a = ((a[2] - a[0]) * (a[3] - a[1])) as f32;
    let area_b = ((b[2] - b[0]) * (b[3] - b[1])) as f32;
    let union = area_a + area_b - inter;
    if union <= 0.0 { 0.0 } else { inter / union }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn textured_bg(width: u32, height: u32, pan_x: i32) -> image::RgbImage {
        let mut img = image::RgbImage::new(width, height);
        for y in 0..height {
            for x in 0..width {
                let wx = x as i32 - pan_x;
                let tile = ((wx.div_euclid(20) + (y as i32).div_euclid(20)) & 1) as u8;
                let base = if tile == 0 { 64 } else { 78 };
                // Gentle micro-variation so block matching locks onto the pan.
                let fine = (((wx * 13 + y as i32 * 7) & 15) as u8) / 2;
                img.put_pixel(
                    x,
                    y,
                    image::Rgb([base + fine, base + 4 + fine, base + fine]),
                );
            }
        }
        img
    }

    fn draw_hud(img: &mut image::RgbImage, bar_h: u32) {
        let h = img.height();
        for y in (h - bar_h)..h {
            for x in 0..img.width() {
                img.put_pixel(x, y, image::Rgb([30, 26, 22]));
            }
        }
    }

    #[test]
    fn expanding_bright_explosion_is_rejected_as_transient_not_creature() {
        let mut frames = Vec::new();
        for t in 0..10 {
            let mut img = textured_bg(320, 180, t * 4);
            draw_hud(&mut img, 28);
            // Frames 3..=5: rapidly expanding bright red/yellow fireball explosion.
            if (3..=5).contains(&t) {
                let r = (t - 2) * 14;
                for y in 0..180i32 {
                    for x in 0..320i32 {
                        let d2 = (x - 160).pow(2) + (y - 80).pow(2);
                        if d2 <= r * r {
                            let core = d2 <= (r / 2).pow(2);
                            let px = if core { [255, 240, 140] } else { [245, 70, 20] };
                            img.put_pixel(x as u32, y as u32, image::Rgb(px));
                        }
                    }
                }
            }
            frames.push(img);
        }
        let report = discover_rgb(
            &frames,
            HoloOptions {
                fps: 4.0,
                ..Default::default()
            },
        );
        assert!(
            report.hud_fraction > 0.12,
            "HUD should be masked: {report:?}"
        );
        assert_eq!(
            report.creatures, 0,
            "explosion must not classify as creature: {report:?}"
        );
        assert!(
            report.rejected_transients >= 1,
            "explosion should be counted as transient: {report:?}"
        );
    }

    #[test]
    fn identity_is_independent_of_the_sample_area() {
        let (a, _) = super::identity_of(1.147, 0.568, [0.224, 0.444, 0.354]);
        let (b, _) = super::identity_of(1.147, 0.003, [0.224, 0.444, 0.354]);
        assert_eq!(a, b, "area is a sample-count artifact, not identity");
        let (c, _) = super::identity_of(1.5, 0.568, [0.224, 0.444, 0.354]);
        assert_ne!(a, c, "aspect still separates bodies");
    }

    #[test]
    fn screen_locked_mask_covers_a_fixed_bar_not_the_moving_world() {
        // A textured world translates; a solid bar and a viewmodel patch hold.
        let (w, h) = (96u32, 72u32);
        let mut frames = Vec::new();
        for t in 0..8u32 {
            let mut img = image::RgbImage::from_pixel(w, h, image::Rgb([0, 0, 0]));
            for y in 0..h {
                for x in 0..w {
                    // World: a ramp that scrolls every frame, so no column can
                    // look screen-locked (a periodic tile would, which is the
                    // same trap that breaks feature matching on Wolf3D walls).
                    // Step must exceed the 10/255 static threshold, or the fallback
                    // path calls a moving world static.
                    let v = (20 + ((x + t * 5) % 24) * 9) as u8;
                    img.put_pixel(x, y, image::Rgb([v, v, v]));
                }
            }
            // Screen-locked HUD bar across the bottom 16 rows.
            for y in (h - 16)..h {
                for x in 0..w {
                    img.put_pixel(x, y, image::Rgb([120, 20, 20]));
                }
            }
            // Screen-locked viewmodel blob near the centre-bottom.
            for y in (h - 40)..(h - 16) {
                for x in 44..56 {
                    img.put_pixel(x, y, image::Rgb([80, 80, 80]));
                }
            }
            frames.push(img);
        }
        let (mask, mw, mh) = screen_locked_mask(&frames).expect("mask");
        assert_eq!((mw, mh), (w as usize, h as usize));
        let locked_rows = |y0: usize, y1: usize| -> f32 {
            let total = ((y1 - y0) * mw) as f32;
            let hit = (y0..y1)
                .flat_map(|y| (0..mw).map(move |x| (x, y)))
                .filter(|&(x, y)| mask[y * mw + x])
                .count() as f32;
            hit / total
        };
        assert!(
            locked_rows(mh - 16, mh) > 0.9,
            "the fixed bar must be screen-locked"
        );
        // The viewmodel occupies columns 44..56 for rows 32..56 and the bar
        // locks those columns top-to-bottom, which is correct. Check a region
        // that no observer-attached element touches.
        let clear = (8..24)
            .flat_map(|y| (0..40).map(move |x| (x, y)))
            .filter(|&(x, y)| mask[y * mw + x])
            .count() as f32
            / (16.0 * 40.0);
        assert!(
            clear < 0.05,
            "the scrolling world must not be masked: {:.0}% locked",
            clear * 100.0
        );
    }

    #[test]
    fn persistent_moving_humanoid_is_discovered_as_creature() {
        let mut frames = Vec::new();
        for t in 0..10 {
            let pan = t * 2;
            let mut img = textured_bg(320, 180, pan);
            draw_hud(&mut img, 24);
            // Humanoid silhouette walking left-to-right faster than the pan.
            let cx = 70 + pan + t * 8;
            let cy = 96i32;
            for y in (cy - 32)..(cy + 28) {
                for x in (cx - 18)..(cx + 18) {
                    if x < 0 || y < 0 || x >= 320 || y >= 156 {
                        continue;
                    }
                    let dy = y - cy;
                    let dx = (x - cx).abs();
                    let in_head = dy < -16 && dy > -30 && dx < 7;
                    let in_torso = (-16..=6).contains(&dy) && dx < 12;
                    let in_arms = (-12..=4).contains(&dy) && (12..=17).contains(&dx);
                    let in_legs = dy > 6 && dy < 26 && (4..=10).contains(&dx);
                    if in_head || in_torso || in_arms || in_legs {
                        img.put_pixel(x as u32, y as u32, image::Rgb([155, 85, 42]));
                    }
                }
            }
            frames.push(img);
        }
        let report = discover_rgb(
            &frames,
            HoloOptions {
                fps: 4.0,
                ..Default::default()
            },
        );
        assert!(report.hud_fraction > 0.10, "HUD masked: {report:?}");
        assert!(
            report.creatures >= 1,
            "persistent moving humanoid must be discovered as Creature: {report:?}"
        );
        let creature = report
            .entities
            .iter()
            .find(|e| e.kind == EntityKind::Creature)
            .unwrap();
        assert!(creature.samples >= 4);
        assert!(creature.symmetry > 0.65, "symmetry {}", creature.symmetry);
    }

    #[test]
    fn world_anchored_distinct_pickup_is_discovered_as_item() {
        let mut frames = Vec::new();
        for t in 0..10 {
            let pan = t * 4;
            let mut img = textured_bg(320, 180, pan);
            draw_hud(&mut img, 24);
            // A bright blue armor pickup anchored to the world (moves strictly with pan).
            let cx = 90 + pan;
            let cy = 100;
            for y in (cy - 12)..(cy + 12) {
                for x in (cx - 10)..(cx + 10) {
                    if x >= 0 && y >= 0 && x < 320 && y < 156 {
                        img.put_pixel(x as u32, y as u32, image::Rgb([30, 90, 235]));
                    }
                }
            }
            frames.push(img);
        }
        let report = discover_rgb(
            &frames,
            HoloOptions {
                fps: 4.0,
                ..Default::default()
            },
        );
        assert!(
            report.items >= 1,
            "world-anchored distinct pickup must be discovered as Item: {report:?}"
        );
        let item = report
            .entities
            .iter()
            .find(|e| e.kind == EntityKind::Item)
            .unwrap();
        assert!(
            item.residual_speed_px_s < 12.0,
            "speed {}",
            item.residual_speed_px_s
        );
        assert!(
            item.chroma_contrast > 0.3,
            "contrast {}",
            item.chroma_contrast
        );
    }

    #[test]
    fn bobbing_viewmodel_and_pure_red_flash_are_rejected() {
        let mut frames = Vec::new();
        for t in 0..10 {
            let mut img = textured_bg(320, 180, t * 4);
            draw_hud(&mut img, 26);
            // A first-person weapon bobbing by +/- 3 px right above the HUD.
            let bob = if t % 2 == 0 { 0 } else { 3 };
            for y in (122 + bob)..154 {
                for x in 146..174 {
                    img.put_pixel(x, y, image::Rgb([70, 72, 76]));
                }
            }
            // A pure-red explosion (low Rec.601 luma ~0.29, high HSV Value ~0.98) at t=4..6.
            if (4..=6).contains(&t) {
                let r = 18;
                for y in 0..180i32 {
                    for x in 0..320i32 {
                        if (x - 220).pow(2) + (y - 80).pow(2) <= r * r {
                            img.put_pixel(x as u32, y as u32, image::Rgb([250, 12, 8]));
                        }
                    }
                }
            }
            frames.push(img);
        }
        let report = discover_rgb(
            &frames,
            HoloOptions {
                fps: 4.0,
                ..Default::default()
            },
        );
        assert_eq!(
            report.creatures, 0,
            "bobbing viewmodel and pure-red flash must not classify as Creature: {report:?}"
        );
        assert!(
            report.rejected_transients >= 1,
            "pure-red flash must be rejected as TransientEffect: {report:?}"
        );
    }

    /// The per-block flow mask sees the viewmodel's *interior*: its blocks do
    /// not carry the global flow, while the world's blocks do.
    #[test]
    fn a_screen_fixed_square_has_zero_block_flow() {
        use image::{Rgb, RgbImage};
        let (w, h) = (96usize, 64usize);
        let mut seed = 0x0bad_c0de_dead_beefu64;
        let mut noise = |index: usize| -> u8 {
            let mut x = seed ^ (index as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
            x ^= x >> 33;
            x = x.wrapping_mul(0xff51_afd7_ed55_8ccd);
            x ^= x >> 33;
            (x & 0xff) as u8
        };
        let make = |shift: i32| -> RgbImage {
            let mut image = RgbImage::new(w as u32, h as u32);
            for y in 0..h {
                for x in 0..w {
                    let sx = (x as i32 - shift).rem_euclid(w as i32) as usize;
                    let background = noise(y * w + sx);
                    // A 32-px square, aligned with the 16-px block grid so at
                    // least one block lies wholly inside it (the flow field is
                    // sampled per block).
                    let in_square = (32..64).contains(&x) && (32..64).contains(&y);
                    // The square is textured but static frame to frame.
                    let value = if in_square {
                        noise(0xabcd_ef01 ^ (y * w + x))
                    } else {
                        background
                    };
                    image.put_pixel(x as u32, y as u32, Rgb([value, value, value]));
                }
            }
            image
        };
        let frames = [make(0), make(4), make(8)];
        let mask = viewmodel_flow_mask(&frames).expect("a moving capture has a flow mask");
        let at = |x: usize, y: usize| mask[y * w + x];
        assert!(at(40, 40), "the screen-fixed square's interior has zero flow");
        assert!(!at(4, 4), "the drifting background carries the global flow");
    }

    /// The viewmodel is screen-fixed while the world follows the camera model:
    /// its pixels vote, the drifting background does not.
    #[test]
    fn a_screen_fixed_square_is_a_viewmodel() {
        use image::{Rgb, RgbImage};
        let (w, h) = (96usize, 64usize);
        let mut seed = 0x1234_5678_9abc_def0u64;
        let mut noise = |index: usize| -> u8 {
            let mut x = seed ^ (index as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
            x ^= x >> 33;
            x = x.wrapping_mul(0xff51_afd7_ed55_8ccd);
            x ^= x >> 33;
            (x & 0xff) as u8
        };
        let background = |shift: i32, x: usize, y: usize| -> u8 {
            let sx = (x as i32 - shift).rem_euclid(w as i32) as usize;
            noise(y * w + sx)
        };
        let make = |shift: i32| -> RgbImage {
            let mut image = RgbImage::new(w as u32, h as u32);
            for y in 0..h {
                for x in 0..w {
                    let value = background(shift, x, y);
                    let in_square = (40..56).contains(&x) && (44..60).contains(&y);
                    image.put_pixel(
                        x as u32,
                        y as u32,
                        if in_square {
                            Rgb([120, 120, 120])
                        } else {
                            Rgb([value, value, value])
                        },
                    );
                }
            }
            image
        };
        let frames = [make(0), make(4), make(8)];
        let mask = viewmodel_mask(&frames).expect("a three-frame capture has a mask");
        let at = |x: usize, y: usize| mask[y * w + x];
        // Under a global *translation* warp, a screen-fixed square is
        // inconsistent with the camera flow only on its leading edge (the
        // interior samples itself in the previous frame). The mechanism is
        // therefore an edge detector for large viewmodels; the interior needs a
        // per-pixel flow field (zero flow while the world carries the global
        // flow). The test pins the mechanism, including its limit.
        assert!(at(41, 52), "the viewmodel's leading edge is inconsistent");
        assert!(!at(48, 52), "the interior samples itself; a translation warp cannot see it");
        assert!(!at(4, 4), "the drifting background is not the viewmodel");
    }
}

