//! One bricked narrow-band contact field fused from calibrated depth views.
//!
//! The field is a signed distance on one support lattice: positive outside
//! (camera side), negative inside/behind the measured surface. Only voxels
//! touched by an unmasked observed range sample exist; everything else stays
//! `Unknown` (weight 0), never invented as free space or `+trunc`. The fine
//! grid is temporary enfolder state; the seed carries only surface p-set atoms
//! sampled at the zero crossing.

use std::collections::{BTreeMap, BTreeSet};

use crate::evidence::{
    DepthView, ObservedView, alpha_observed_at, camera_basis, camera_ray_at,
};
use rheo_dzog::unfoldment::SeedMesh;

/// Fine voxel edge in bricks: 4 fine voxels per support brick (brick world
/// edge = 4 * voxel = the seed support cell when voxel = cell / 4).
pub const BRICK_EDGE: usize = 4;
const BRICK_CELLS: usize = BRICK_EDGE * BRICK_EDGE * BRICK_EDGE;

#[derive(Clone, Debug)]
pub struct ContactFieldOptions {
    /// Fine voxel edge in world units (default: support cell / 4 = 0.0625 m).
    pub voxel: f32,
    /// Dense-pixel stride sampled per view.
    pub depth_stride: usize,
    /// Truncation half-band in fine voxels.
    pub truncate_voxels: f32,
    pub min_depth: f32,
    pub max_depth: f32,
    /// Per-axis quantile trimmed from each tail for robust field bounds.
    pub bound_trim: f32,
    /// Bounds margin beyond the trimmed percentile in support cells.
    pub bound_margin_cells: f32,
    /// Nearest other views checked for multi-view range agreement.
    pub agreement_views: usize,
    /// Required agreeing views; `0` = one third of the checked neighbours.
    pub min_agreement: usize,
    /// Agreement tolerance: `base + rel * |z|` in world units.
    pub agreement_base: f32,
    pub agreement_rel: f32,
    /// Plausible SDF gradient magnitude at a zero crossing (unit slope).
    pub min_gradient: f32,
    pub max_gradient: f32,
    /// Use depth in observer/actor-masked pixels (the native pipeline fills
    /// masked depth from neighbouring world depth before packing DNSV; RGB
    /// remains masked for appearance). Off = strict provenance control.
    pub accept_masked_depth: bool,
}

impl Default for ContactFieldOptions {
    fn default() -> Self {
        Self {
            voxel: 0.0625,
            depth_stride: 1,
            truncate_voxels: 3.0,
            min_depth: 0.05,
            max_depth: 40.0,
            bound_trim: 0.02,
            bound_margin_cells: 2.0,
            agreement_views: 12,
            min_agreement: 0,
            agreement_base: 0.06,
            agreement_rel: 0.04,
            min_gradient: 0.35,
            max_gradient: 2.5,
            accept_masked_depth: false,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct ContactFieldStats {
    pub views: usize,
    pub samples: usize,
    pub bricks: usize,
    pub surface_voxels: usize,
}

/// One fused p-set surface sample in a support brick.
#[derive(Clone, Debug, PartialEq)]
pub struct SurfaceAtom {
    /// Coarse support cell index (brick coordinates).
    pub cell: [i32; 3],
    pub position: [f32; 3],
    /// Normal pointing toward the observed free space (positive SDF side).
    pub normal: [f32; 3],
    pub residual: f32,
    /// Number of fused surface voxels supporting this patch.
    pub support: u32,
}

#[derive(Clone, Debug)]
struct Brick {
    sum: [f32; BRICK_CELLS],
    weight: [u32; BRICK_CELLS],
}

impl Brick {
    fn new() -> Self {
        Self {
            sum: [0.0; BRICK_CELLS],
            weight: [0; BRICK_CELLS],
        }
    }
}

#[derive(Clone, Debug)]
pub struct ContactField {
    pub voxel: f32,
    pub bounds_min: [f32; 3],
    pub bounds_max: [f32; 3],
    bricks: BTreeMap<[i32; 3], Brick>,
    pub stats: ContactFieldStats,
    min_gradient: f32,
    max_gradient: f32,
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn normalize(v: [f32; 3]) -> [f32; 3] {
    let n = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if !n.is_finite() || n <= 1.0e-9 {
        [0.0; 3]
    } else {
        [v[0] / n, v[1] / n, v[2] / n]
    }
}

fn local_index(lx: usize, ly: usize, lz: usize) -> usize {
    lx + BRICK_EDGE * (ly + BRICK_EDGE * lz)
}

fn voxel_key(point: [f32; 3], voxel: f32) -> ([i32; 3], [usize; 3]) {
    let ix = (point[0] / voxel).floor() as i32;
    let iy = (point[1] / voxel).floor() as i32;
    let iz = (point[2] / voxel).floor() as i32;
    let edge = BRICK_EDGE as i32;
    let brick = [ix.div_euclid(edge), iy.div_euclid(edge), iz.div_euclid(edge)];
    let local = [
        ix.rem_euclid(edge) as usize,
        iy.rem_euclid(edge) as usize,
        iz.rem_euclid(edge) as usize,
    ];
    (brick, local)
}

struct ProjView<'a> {
    view: &'a ObservedView,
    depth: &'a DepthView,
    fwd: [f32; 3],
    right: [f32; 3],
    up: [f32; 3],
    fpx: f32,
}

pub(crate) fn sample_depth_bilinear(depth: &DepthView, fx: f32, fy: f32) -> Option<f32> {
    let width = depth.width as usize;
    let height = depth.height as usize;
    if width == 0 || height == 0 || depth.depth.len() < width * height {
        return None;
    }
    let x = fx.clamp(0.0, width as f32 - 1.0);
    let y = fy.clamp(0.0, height as f32 - 1.0);
    let x0 = x.floor() as usize;
    let y0 = y.floor() as usize;
    let x1 = (x0 + 1).min(width - 1);
    let y1 = (y0 + 1).min(height - 1);
    let tx = x - x0 as f32;
    let ty = y - y0 as f32;
    let at = |ix: usize, iy: usize| depth.depth[iy * width + ix];
    let a = at(x0, y0) * (1.0 - tx) + at(x1, y0) * tx;
    let b = at(x0, y1) * (1.0 - tx) + at(x1, y1) * tx;
    let value = a * (1.0 - ty) + b * ty;
    (value.is_finite() && value > 0.0).then_some(value)
}

/// `None` = the view has no valid measured depth at this point (behind,
/// outside the frame, or masked); `Some(true/false)` = it sees the point and
/// its measured range agrees / disagrees.
fn projection_agreement(
    target: &ProjView<'_>,
    point: [f32; 3],
    base: f32,
    relative: f32,
    accept_masked_depth: bool,
) -> Option<bool> {
    let view = target.view;
    let depth = target.depth;
    let delta = [
        point[0] - view.position[0],
        point[1] - view.position[1],
        point[2] - view.position[2],
    ];
    let z = dot(delta, target.fwd);
    if z <= 0.05 || !z.is_finite() {
        return None;
    }
    let px = view.width as f32 * 0.5 + target.fpx * dot(delta, target.right) / z;
    let py = view.height as f32 * 0.5 - target.fpx * dot(delta, target.up) / z;
    if px < 0.0 || py < 0.0 || px >= view.width as f32 || py >= view.height as f32 {
        return None;
    }
    if !accept_masked_depth && !alpha_observed_at(view, px, py) {
        return None;
    }
    let fx = (px / view.width as f32) * depth.width as f32 - 0.5;
    let fy = (py / view.height as f32) * depth.height as f32 - 0.5;
    let measured = sample_depth_bilinear(depth, fx, fy)?;
    Some((measured - z).abs() <= base + relative * z.abs())
}

fn compute_bounds(
    samples: &[[f32; 3]],
    options: &ContactFieldOptions,
) -> ([f32; 3], [f32; 3]) {
    if samples.is_empty() {
        return ([0.0; 3], [0.0; 3]);
    }
    let margin = options.bound_margin_cells.max(0.0) * options.voxel * BRICK_EDGE as f32;
    let trim = options.bound_trim.clamp(0.0, 0.49);
    let mut low = [0.0f32; 3];
    let mut high = [0.0f32; 3];
    for axis in 0..3 {
        let mut values: Vec<f32> = samples.iter().map(|p| p[axis]).collect();
        values.sort_unstable_by(f32::total_cmp);
        let lo_i = ((values.len() as f32 - 1.0) * trim) as usize;
        let hi_i = ((values.len() as f32 - 1.0) * (1.0 - trim)) as usize;
        low[axis] = values[lo_i] - margin;
        high[axis] = values[hi_i] + margin;
    }
    (low, high)
}


/// Projective TSDF value at one world point from all calibrated views: robust
/// median of in-band signed distances. `None` = no view observed the point
/// within the truncation band (`Unknown`).
fn evaluate_voxel(
    projections: &[ProjView<'_>],
    center: [f32; 3],
    options: &ContactFieldOptions,
    trunc: f32,
) -> Option<(f32, u32)> {
    let mut values: Vec<f32> = Vec::new();
    for projection in projections {
        let view = projection.view;
        let depth = projection.depth;
        let dw = depth.width as usize;
        let dh = depth.height as usize;
        if dw == 0 || dh == 0 {
            continue;
        }
        let delta = [
            center[0] - view.position[0],
            center[1] - view.position[1],
            center[2] - view.position[2],
        ];
        let z = dot(delta, projection.fwd);
        if z <= 0.05 || !z.is_finite() {
            continue;
        }
        let px = view.width as f32 * 0.5 + projection.fpx * dot(delta, projection.right) / z;
        let py = view.height as f32 * 0.5 - projection.fpx * dot(delta, projection.up) / z;
        if px < 0.0 || py < 0.0 || px >= view.width as f32 || py >= view.height as f32 {
            continue;
        }
        if !options.accept_masked_depth && !alpha_observed_at(view, px, py) {
            continue;
        }
        let fx = (px / view.width as f32) * depth.width as f32 - 0.5;
        let fy = (py / view.height as f32) * depth.height as f32 - 0.5;
        let Some(measured) = sample_depth_bilinear(depth, fx, fy) else {
            continue;
        };
        let diff = measured - z;
        let distance = dot(delta, delta).sqrt().max(1.0e-6);
        let cos = (z / distance).max(0.05);
        let sdf = diff / cos;
        if !sdf.is_finite() || sdf.abs() > trunc {
            continue;
        }
        values.push(sdf);
    }
    if values.is_empty() {
        return None;
    }
    values.sort_unstable_by(f32::total_cmp);
    let fused = if values.len() >= 3 {
        values[values.len() / 2]
    } else {
        values.iter().sum::<f32>() / values.len() as f32
    };
    Some((fused, values.len() as u32))
}

impl ContactField {
    /// Fuse one calibrated view/depth set into a bricked narrow-band field.
    pub fn fuse(
        views: &[ObservedView],
        depths: &BTreeMap<String, DepthView>,
        options: &ContactFieldOptions,
    ) -> Self {
        Self::fuse_selected(views, depths, options, &|_, _| true)
    }

    /// Fuse only the views accepted by `keep` (view index, view). Used by
    /// holdout splits so a seed is built from one phase of views.
    pub fn fuse_selected(
        views: &[ObservedView],
        depths: &BTreeMap<String, DepthView>,
        options: &ContactFieldOptions,
        keep: &dyn Fn(usize, &ObservedView) -> bool,
    ) -> Self {
        assert!(options.voxel.is_finite() && options.voxel > 0.0);
        let stride = options.depth_stride.max(1);
        let mut projections: Vec<ProjView<'_>> = views
            .iter()
            .enumerate()
            .filter(|(index, view)| keep(*index, view))
            .filter_map(|(_, view)| {
                depths.get(&view.name).map(|depth| {
                    let (fwd, right, up) = camera_basis(view);
                    let tan_half = (0.5 * view.fov_deg.to_radians()).tan();
                    let fpx = (view.height.max(1) as f32 * 0.5) / tan_half.max(1.0e-6);
                    ProjView {
                        view,
                        depth,
                        fwd,
                        right,
                        up,
                        fpx,
                    }
                })
            })
            .collect();
        let view_count = projections.len();
        // Nearest-neighbour agreement graph: local views witness the same
        // surface; monocular outliers and sky tails fail consensus.
        let mut neighbours: Vec<Vec<usize>> = vec![Vec::new(); view_count];
        for i in 0..view_count {
            let mut order: Vec<(f32, usize)> = (0..view_count)
                .filter(|&j| j != i)
                .map(|j| {
                    let a = projections[i].view.position;
                    let b = projections[j].view.position;
                    let d = [
                        a[0] - b[0],
                        a[1] - b[1],
                        a[2] - b[2],
                    ];
                    (d[0] * d[0] + d[1] * d[1] + d[2] * d[2], j)
                })
                .collect();
            order.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
            neighbours[i] = order
                .into_iter()
                .take(options.agreement_views.max(1))
                .map(|(_, j)| j)
                .collect();
        }
        let trunc = options.truncate_voxels.max(0.5) * options.voxel;
        let step = options.voxel;
        let mut candidates: BTreeSet<[i32; 3]> = BTreeSet::new();
        let mut samples = 0usize;
        let mut bound_samples: Vec<[f32; 3]> = Vec::new();
        // Pass 1: choose trusted surface samples and mark the narrow-band
        // bricks they touch. Sample-level multi-view agreement rejects
        // monocular sky/dark-tail outliers before they can seed geometry.
        for (view_index, projection) in projections.iter().enumerate() {
            let view = projection.view;
            let depth = projection.depth;
            let dw = depth.width as usize;
            let dh = depth.height as usize;
            if dw == 0 || dh == 0 {
                continue;
            }
            let dw_f = depth.width as f32;
            let dh_f = depth.height as f32;
            let neighbour_list = &neighbours[view_index];
            let required_agreement = if neighbour_list.is_empty() {
                0
            } else if options.min_agreement > 0 {
                options.min_agreement
            } else {
                (neighbour_list.len() / 3).max(1)
            };
            for iy in (0..dh).step_by(stride) {
                let py = (iy as f32 + 0.5) * view.height as f32 / dh_f;
                for ix in (0..dw).step_by(stride) {
                    let px = (ix as f32 + 0.5) * view.width as f32 / dw_f;
                    if !options.accept_masked_depth && !alpha_observed_at(view, px, py) {
                        continue;
                    }
                    let depth_value = depth.depth[iy * dw + ix];
                    if !depth_value.is_finite()
                        || depth_value < options.min_depth
                        || depth_value > options.max_depth
                    {
                        continue;
                    }
                    let ray = camera_ray_at(view, px, py);
                    let cos = dot(ray, projection.fwd).max(0.1);
                    let surface_s = depth_value / cos;
                    let surface_point = [
                        view.position[0] + ray[0] * surface_s,
                        view.position[1] + ray[1] * surface_s,
                        view.position[2] + ray[2] * surface_s,
                    ];
                    if surface_point.iter().any(|value| !value.is_finite()) {
                        continue;
                    }
                    let mut agreeing = 0usize;
                    let mut witnesses = 0usize;
                    for &other in neighbour_list {
                        match projection_agreement(
                            &projections[other],
                            surface_point,
                            options.agreement_base,
                            options.agreement_rel,
                            options.accept_masked_depth,
                        ) {
                            Some(true) => {
                                witnesses += 1;
                                agreeing += 1;
                            }
                            Some(false) => witnesses += 1,
                            None => {}
                        }
                    }
                    if witnesses > 0 {
                        let required = if options.min_agreement > 0 {
                            options.min_agreement.min(witnesses)
                        } else {
                            required_agreement.max(1).min(witnesses)
                        };
                        if agreeing < required {
                            continue;
                        }
                    }
                    // Accepted surface samples mark every brick in their narrow
                    // band; the projective pass below decides the continuous
                    // signed distance (and leaves untouched voxels Unknown).
                    let steps = ((trunc / step).ceil() as i32).max(1);
                    for k in -steps..=steps {
                        let ray_s = surface_s + k as f32 * step;
                        if ray_s <= 0.0 {
                            continue;
                        }
                        let point = [
                            view.position[0] + ray[0] * ray_s,
                            view.position[1] + ray[1] * ray_s,
                            view.position[2] + ray[2] * ray_s,
                        ];
                        let (brick_key, _) = voxel_key(point, options.voxel);
                        candidates.insert(brick_key);
                    }
                    samples += 1;
                    if samples % 8 == 0 {
                        bound_samples.push(surface_point);
                    }
                }
            }
        }
        // Pass 2: projective TSDF. Evaluate each candidate voxel by projecting
        // its centre into every view and averaging the signed distance to that
        // view's depth field (only within the truncation band). Splatting ray
        // samples made the zero crossing alias with ray spacing; projective
        // evaluation gives one continuous signed field whose gradient normals
        // are stable across views.
        let brick_edge_world = options.voxel * BRICK_EDGE as f32;
        let debug_field = std::env::var_os("DZOG_FIELD_DEBUG").is_some();
        let candidate_count = candidates.len();
        let mut dropped_bricks = 0usize;
        let mut zero_weight_voxels = 0usize;
        let mut in_bricks_total = 0usize;
        let mut weights_hist = [0usize; 8];
        let mut bricks: BTreeMap<[i32; 3], Brick> = BTreeMap::new();
        for brick_key in candidates {
            let origin = [
                brick_key[0] as f32 * brick_edge_world,
                brick_key[1] as f32 * brick_edge_world,
                brick_key[2] as f32 * brick_edge_world,
            ];
            let mut brick = Brick::new();
            let mut any = false;
            for lz in 0..BRICK_EDGE {
                for ly in 0..BRICK_EDGE {
                    for lx in 0..BRICK_EDGE {
                        let center = [
                            origin[0] + (lx as f32 + 0.5) * options.voxel,
                            origin[1] + (ly as f32 + 0.5) * options.voxel,
                            origin[2] + (lz as f32 + 0.5) * options.voxel,
                        ];
                        if let Some((fused, count)) =
                            evaluate_voxel(&projections, center, options, trunc)
                        {
                            let index = local_index(lx, ly, lz);
                            brick.sum[index] = fused * count as f32;
                            brick.weight[index] = count;
                            any = true;
                            if debug_field {
                                in_bricks_total += 1;
                                weights_hist[(count as usize).min(7)] += 1;
                            }
                        } else if debug_field {
                            zero_weight_voxels += 1;
                        }
                    }
                }
            }
            if any {
                bricks.insert(brick_key, brick);
            } else if debug_field {
                dropped_bricks += 1;
            }
        }
        // Narrow-band completion: an unknown voxel whose cube touches a known
        // sign crossing is measured again projectively. Candidate rays can
        // miss a neighbouring brick; the same view measurement law fills only
        // observed support (still Unknown when no view has an in-band range).
        for _pass in 0..4 {
            let mut occupied: BTreeSet<[i32; 3]> = BTreeSet::new();
            let edge = BRICK_EDGE as i32;
            for (brick_key, brick) in &bricks {
                for lz in 0..BRICK_EDGE {
                    for ly in 0..BRICK_EDGE {
                        for lx in 0..BRICK_EDGE {
                            if brick.weight[local_index(lx, ly, lz)] > 0 {
                                occupied.insert([
                                    brick_key[0] * edge + lx as i32,
                                    brick_key[1] * edge + ly as i32,
                                    brick_key[2] * edge + lz as i32,
                                ]);
                            }
                        }
                    }
                }
            }
            let mut cubes: BTreeSet<[i32; 3]> = BTreeSet::new();
            for key in &occupied {
                for dx in 0..=1 {
                    for dy in 0..=1 {
                        for dz in 0..=1 {
                            cubes.insert([key[0] - dx, key[1] - dy, key[2] - dz]);
                        }
                    }
                }
            }
            let mut to_fill: BTreeSet<[i32; 3]> = BTreeSet::new();
            for cube in &cubes {
                let mut has_pos = false;
                let mut has_neg = false;
                let mut unknown_keys: Vec<[i32; 3]> = Vec::new();
                for index in 0..8 {
                    let key = [
                        cube[0] + (index & 1),
                        cube[1] + ((index >> 1) & 1),
                        cube[2] + ((index >> 2) & 1),
                    ];
                    match self_voxel_value_in(&bricks, key) {
                        Some(value) => {
                            if value >= 0.0 {
                                has_pos = true;
                            } else {
                                has_neg = true;
                            }
                        }
                        None => unknown_keys.push(key),
                    }
                }
                if has_pos && has_neg {
                    for key in unknown_keys {
                        to_fill.insert(key);
                    }
                }
            }
            if to_fill.is_empty() {
                break;
            }
            let mut added = 0usize;
            for key in to_fill {
                let center = [
                    (key[0] as f32 + 0.5) * options.voxel,
                    (key[1] as f32 + 0.5) * options.voxel,
                    (key[2] as f32 + 0.5) * options.voxel,
                ];
                if let Some((fused, count)) = evaluate_voxel(&projections, center, options, trunc)
                {
                    let (brick_key, local) = voxel_key(center, options.voxel);
                    let brick = bricks.entry(brick_key).or_insert_with(Brick::new);
                    let index = local_index(local[0], local[1], local[2]);
                    brick.sum[index] = fused * count as f32;
                    brick.weight[index] = count;
                    added += 1;
                }
            }
            if debug_field {
                eprintln!("field completion pass: filled {} voxels", added);
            }
            if added == 0 {
                break;
            }
        }
        if debug_field {
            eprintln!(
                "field fuse: candidates {} dropped {} voxels nonzero {} zero {} weight hist {:?}",
                candidate_count, dropped_bricks, in_bricks_total, zero_weight_voxels, weights_hist
            );
        }
        let (bounds_min, bounds_max) = compute_bounds(&bound_samples, options);
        let mut field = Self {
            voxel: options.voxel,
            bounds_min,
            bounds_max,
            bricks,
            stats: ContactFieldStats {
                views: view_count,
                samples,
                bricks: 0,
                surface_voxels: 0,
            },
            min_gradient: options.min_gradient,
            max_gradient: options.max_gradient,
        };
        let voxel = field.voxel;
        let mut surface_voxels = 0usize;
        for brick in field.bricks.values() {
            for index in 0..BRICK_CELLS {
                if brick.weight[index] > 0 {
                    let f = brick.sum[index] / brick.weight[index] as f32;
                    if f.abs() <= voxel {
                        surface_voxels += 1;
                    }
                }
            }
        }
        field.stats.bricks = field.bricks.len();
        field.stats.surface_voxels = surface_voxels;
        projections.clear();
        field
    }

    /// `None` means `Unknown` (no observed sample ever touched the voxel).
    pub fn voxel_value(&self, key: [i32; 3]) -> Option<f32> {
        let edge = BRICK_EDGE as i32;
        let brick_key = [
            key[0].div_euclid(edge),
            key[1].div_euclid(edge),
            key[2].div_euclid(edge),
        ];
        let local = [
            key[0].rem_euclid(edge) as usize,
            key[1].rem_euclid(edge) as usize,
            key[2].rem_euclid(edge) as usize,
        ];
        let brick = self.bricks.get(&brick_key)?;
        let index = local_index(local[0], local[1], local[2]);
        let weight = brick.weight[index];
        if weight == 0 {
            None
        } else {
            Some(brick.sum[index] / weight as f32)
        }
    }

    pub fn is_unknown(&self, point: [f32; 3]) -> bool {
        let voxel = self.voxel;
        let key = [
            (point[0] / voxel).floor() as i32,
            (point[1] / voxel).floor() as i32,
            (point[2] / voxel).floor() as i32,
        ];
        self.voxel_value(key).is_none()
    }

    fn gradient(&self, key: [i32; 3]) -> [f32; 3] {
        let central = self.voxel_value(key).unwrap_or(0.0);
        let mut grad = [0.0f32; 3];
        for axis in 0..3 {
            let mut lo = key;
            let mut hi = key;
            lo[axis] -= 1;
            hi[axis] += 1;
            let v_lo = self.voxel_value(lo);
            let v_hi = self.voxel_value(hi);
            let derivative = match (v_lo, v_hi) {
                (Some(a), Some(b)) => (b - a) / (2.0 * self.voxel),
                (Some(a), None) => (central - a) / self.voxel,
                (None, Some(b)) => (b - central) / self.voxel,
                (None, None) => 0.0,
            };
            grad[axis] = derivative;
        }
        grad
    }

    /// Sample one p-set surface atom per dominant normal cluster per occupied
    /// brick cell. Deterministic order; corners may yield more than one atom
    /// in a cell (the complex stores up to four planes per region).
    pub fn surface_atoms(&self) -> Vec<SurfaceAtom> {
        let mut atoms = Vec::new();
        let voxel = self.voxel;
        let edge = BRICK_EDGE as i32;
        for (brick_key, brick) in &self.bricks {
            let origin = [
                brick_key[0] as f32 * voxel * edge as f32,
                brick_key[1] as f32 * voxel * edge as f32,
                brick_key[2] as f32 * voxel * edge as f32,
            ];
            let brick_max = [
                origin[0] + voxel * edge as f32,
                origin[1] + voxel * edge as f32,
                origin[2] + voxel * edge as f32,
            ];
            if brick_max[0] < self.bounds_min[0]
                || brick_max[1] < self.bounds_min[1]
                || brick_max[2] < self.bounds_min[2]
                || origin[0] > self.bounds_max[0]
                || origin[1] > self.bounds_max[1]
                || origin[2] > self.bounds_max[2]
            {
                continue;
            }
            struct Sample {
                position: [f32; 3],
                normal: [f32; 3],
                weight: f32,
            }
            let mut samples: Vec<Sample> = Vec::new();
            for lz in 0..BRICK_EDGE {
                for ly in 0..BRICK_EDGE {
                    for lx in 0..BRICK_EDGE {
                        let index = local_index(lx, ly, lz);
                        let weight = brick.weight[index];
                        if weight == 0 {
                            continue;
                        }
                        let f = brick.sum[index] / weight as f32;
                        if f.abs() > voxel {
                            continue;
                        }
                        let key = [
                            brick_key[0] * edge + lx as i32,
                            brick_key[1] * edge + ly as i32,
                            brick_key[2] * edge + lz as i32,
                        ];
                        let grad = self.gradient(key);
                        let gnorm = dot(grad, grad).sqrt();
                        if !gnorm.is_finite()
                            || gnorm < self.min_gradient
                            || gnorm > self.max_gradient
                        {
                            continue;
                        }
                        let normal = normalize(grad);
                        if normal == [0.0; 3] {
                            continue;
                        }
                        let center = [
                            origin[0] + (lx as f32 + 0.5) * voxel,
                            origin[1] + (ly as f32 + 0.5) * voxel,
                            origin[2] + (lz as f32 + 0.5) * voxel,
                        ];
                        // Linear zero crossing along the gradient.
                        let grad2 = dot(grad, grad).max(1.0e-6);
                        let step_vec = [
                            (-f * grad[0] / grad2).clamp(-voxel, voxel),
                            (-f * grad[1] / grad2).clamp(-voxel, voxel),
                            (-f * grad[2] / grad2).clamp(-voxel, voxel),
                        ];
                        let position = [
                            center[0] + step_vec[0],
                            center[1] + step_vec[1],
                            center[2] + step_vec[2],
                        ];
                        let sample_weight = (1.0 - (f.abs() / voxel).min(1.0)).max(0.05);
                        samples.push(Sample {
                            position,
                            normal,
                            weight: sample_weight,
                        });
                    }
                }
            }
            if samples.is_empty() {
                continue;
            }
            // Deterministic normal clustering: surfaces meeting inside one
            // 0.25 m cell stay separate p-set planes instead of averaging
            // into a diagonal artefact.
            let mut clusters: Vec<Vec<usize>> = Vec::new();
            let mut means: Vec<[f32; 3]> = Vec::new();
            for (index, sample) in samples.iter().enumerate() {
                let mut best: Option<(f32, usize)> = None;
                for (cluster_index, mean) in means.iter().enumerate() {
                    let alignment = dot(sample.normal, *mean).abs();
                    if alignment >= 0.7
                        && best.is_none_or(|(current, _)| alignment > current)
                    {
                        best = Some((alignment, cluster_index));
                    }
                }
                if let Some((_, cluster_index)) = best {
                    clusters[cluster_index].push(index);
                    let mut sum = [0.0f32; 3];
                    for &i in &clusters[cluster_index] {
                        let n = samples[i].normal;
                        let sign = if dot(n, means[cluster_index]) < 0.0 {
                            -1.0
                        } else {
                            1.0
                        };
                        for axis in 0..3 {
                            sum[axis] += n[axis] * sign * samples[i].weight;
                        }
                    }
                    means[cluster_index] = normalize(sum);
                } else {
                    clusters.push(vec![index]);
                    means.push(sample.normal);
                }
            }
            let dominant = clusters
                .iter()
                .enumerate()
                .max_by_key(|(_, cluster)| cluster.len())
                .map(|(index, _)| index)
                .unwrap_or(0);
            for (cluster_index, cluster) in clusters.iter().enumerate() {
                if cluster_index != dominant && cluster.len() < 2 {
                    continue;
                }
                let mut weight_sum = 0.0f32;
                let mut position = [0.0f32; 3];
                let mut normal = [0.0f32; 3];
                let seed_normal = means[cluster_index];
                for &index in cluster {
                    let sample = &samples[index];
                    let sign = if dot(sample.normal, seed_normal) < 0.0 {
                        -1.0
                    } else {
                        1.0
                    };
                    weight_sum += sample.weight;
                    for axis in 0..3 {
                        position[axis] += sample.position[axis] * sample.weight;
                        normal[axis] += sample.normal[axis] * sign * sample.weight;
                    }
                }
                if weight_sum <= 0.0 {
                    continue;
                }
                let mean_position = [
                    position[0] / weight_sum,
                    position[1] / weight_sum,
                    position[2] / weight_sum,
                ];
                let mean_normal = normalize(normal);
                if mean_normal == [0.0; 3] {
                    continue;
                }
                let offset = -dot(mean_normal, mean_position);
                let mut residual_sq = 0.0f32;
                let mut residual_w = 0.0f32;
                for &index in cluster {
                    let sample = &samples[index];
                    let distance = dot(mean_normal, sample.position) + offset;
                    residual_sq += distance * distance * sample.weight;
                    residual_w += sample.weight;
                }
                let residual = (residual_sq / residual_w.max(1.0e-6)).sqrt();
                atoms.push(SurfaceAtom {
                    cell: *brick_key,
                    position: mean_position,
                    normal: mean_normal,
                    residual,
                    support: cluster.len() as u32,
                });
            }
        }
        atoms
    }

    /// Extract one smooth connected observed surface from the SDF zero
    /// crossing by marching tetrahedra over the narrow-band voxels. Vertices
    /// lie on the zero set; normals are the trilinear SDF gradient; skipped
    /// unknown corners keep unobserved space as holes instead of invented
    /// surface. Colors start neutral (the enfolder bakes observed pages).
    pub fn surface_mesh(&self) -> SeedMesh {
        let mut mesh = SeedMesh::default();
        if self.bricks.is_empty() {
            return mesh;
        }
        let mut occupied: BTreeSet<[i32; 3]> = BTreeSet::new();
        for (brick_key, brick) in &self.bricks {
            let edge = BRICK_EDGE as i32;
            for lz in 0..BRICK_EDGE {
                for ly in 0..BRICK_EDGE {
                    for lx in 0..BRICK_EDGE {
                        let index = local_index(lx, ly, lz);
                        if brick.weight[index] > 0 {
                            occupied.insert([
                                brick_key[0] * edge + lx as i32,
                                brick_key[1] * edge + ly as i32,
                                brick_key[2] * edge + lz as i32,
                            ]);
                        }
                    }
                }
            }
        }
        if occupied.is_empty() {
            return mesh;
        }
        let mut cubes: BTreeSet<[i32; 3]> = BTreeSet::new();
        for key in &occupied {
            for dx in 0..=1 {
                for dy in 0..=1 {
                    for dz in 0..=1 {
                        cubes.insert([key[0] - dx, key[1] - dy, key[2] - dz]);
                    }
                }
            }
        }
        const TETS: [[usize; 4]; 6] = [
            [0, 1, 3, 7],
            [0, 1, 5, 7],
            [0, 2, 3, 7],
            [0, 2, 6, 7],
            [0, 4, 5, 7],
            [0, 4, 6, 7],
        ];
        let mut vertex_map: BTreeMap<[i64; 3], u32> = BTreeMap::new();
        let mut debug_cubes = 0usize;
        let mut debug_cross_known = 0usize;
        let mut debug_cross_unknown = 0usize;
        let mut debug_skipped_tets = 0usize;
        let mut debug_unknown_missing_brick = 0usize;
        let mut debug_unknown_zero_weight = 0usize;
        for cube in cubes {
            debug_cubes += 1;
            let mut keys = [[0i32; 3]; 8];
            let mut values = [0.0f32; 8];
            let mut positions = [[0.0f32; 3]; 8];
            let mut known = [false; 8];
            let mut any_known = false;
            for index in 0..8 {
                let ox = (index & 1) as i32;
                let oy = ((index >> 1) & 1) as i32;
                let oz = ((index >> 2) & 1) as i32;
                let key = [cube[0] + ox, cube[1] + oy, cube[2] + oz];
                keys[index] = key;
                if let Some(value) = self.voxel_value(key) {
                    known[index] = true;
                    any_known = true;
                    values[index] = value;
                    positions[index] = [
                        (key[0] as f32 + 0.5) * self.voxel,
                        (key[1] as f32 + 0.5) * self.voxel,
                        (key[2] as f32 + 0.5) * self.voxel,
                    ];
                }
            }
            if !any_known {
                continue;
            }
            let grads: [[f32; 3]; 8] = keys.map(|key| self.gradient(key));
            // Linear zero-crossing on one tetrahedron edge plus interpolated
            // SDF gradient normal.
            let edge_vertex = |ia: usize, ib: usize| -> Option<([f32; 3], [f32; 3])> {
                let fa = values[ia];
                let fb = values[ib];
                if (fa >= 0.0) == (fb >= 0.0) {
                    return None;
                }
                let denom = fa - fb;
                if !denom.is_finite() || denom.abs() < 1.0e-9 {
                    return None;
                }
                let t = (fa / denom).clamp(0.0, 1.0);
                let pa = positions[ia];
                let pb = positions[ib];
                let position = [
                    pa[0] + (pb[0] - pa[0]) * t,
                    pa[1] + (pb[1] - pa[1]) * t,
                    pa[2] + (pb[2] - pa[2]) * t,
                ];
                let ga = grads[ia];
                let gb = grads[ib];
                let normal = normalize([
                    ga[0] + (gb[0] - ga[0]) * t,
                    ga[1] + (gb[1] - ga[1]) * t,
                    ga[2] + (gb[2] - ga[2]) * t,
                ]);
                Some((position, normal))
            };
            let all_known = known.iter().all(|k| *k);
            let mut has_pos0 = false;
            let mut has_neg0 = false;
            for index in 0..8 {
                if known[index] {
                    if values[index] >= 0.0 { has_pos0 = true; } else { has_neg0 = true; }
                }
            }
            if has_pos0 && has_neg0 {
                if all_known { debug_cross_known += 1; } else {
                    debug_cross_unknown += 1;
                    let edge = BRICK_EDGE as i32;
                    for index in 0..8 {
                        if !known[index] {
                            let key = keys[index];
                            let bkey = [key[0].div_euclid(edge), key[1].div_euclid(edge), key[2].div_euclid(edge)];
                            if self.bricks.contains_key(&bkey) {
                                debug_unknown_zero_weight += 1;
                            } else {
                                debug_unknown_missing_brick += 1;
                            }
                        }
                    }
                }
            }
            for tet in TETS {
                if tet.iter().any(|&corner| !known[corner]) {
                    debug_skipped_tets += 1;
                    continue;
                }
                let mut neg = Vec::with_capacity(2);
                let mut pos = Vec::with_capacity(2);
                for &corner in &tet {
                    if values[corner] < 0.0 {
                        neg.push(corner);
                    } else {
                        pos.push(corner);
                    }
                }
                if neg.is_empty() || pos.is_empty() {
                    continue;
                }
                let mut tri_vertices: Vec<([f32; 3], [f32; 3])> = Vec::with_capacity(3);
                if neg.len() == 1 || pos.len() == 1 {
                    let (lone, others): (usize, Vec<usize>) = if neg.len() == 1 {
                        (neg[0], pos)
                    } else {
                        (pos[0], neg)
                    };
                    for other in others {
                        if let Some(vertex) = edge_vertex(lone, other) {
                            tri_vertices.push(vertex);
                        }
                    }
                    if tri_vertices.len() != 3 {
                        continue;
                    }
                    emit_triangle(
                        &mut mesh,
                        &mut vertex_map,
                        [tri_vertices[0], tri_vertices[1], tri_vertices[2]],
                    );
                } else {
                    let (n0, n1) = (neg[0], neg[1]);
                    let (p0, p1) = (pos[0], pos[1]);
                    let (Some(a), Some(b), Some(c), Some(d)) = (
                        edge_vertex(n0, p0),
                        edge_vertex(n0, p1),
                        edge_vertex(n1, p1),
                        edge_vertex(n1, p0),
                    ) else {
                        continue;
                    };
                    emit_triangle(&mut mesh, &mut vertex_map, [a, d, c]);
                    emit_triangle(&mut mesh, &mut vertex_map, [a, c, b]);
                }
            }
        }
        if std::env::var_os("DZOG_FIELD_DEBUG").is_some() {
            eprintln!(
                "surface_mesh: {} cubes, sign-cross all-known {}, with-unknown {}, skipped tets {}, unknown corners: missing brick {}, zero weight {}, tris {}, verts {}",
                debug_cubes, debug_cross_known, debug_cross_unknown, debug_skipped_tets,
                debug_unknown_missing_brick, debug_unknown_zero_weight,
                mesh.indices.len(), mesh.positions.len()
            );
        }
        mesh
    }

    /// Stable digest of the fused field (bricks and sums), for determinism
    /// tests. Unknown cells are absent, so absence is part of the digest.
    pub fn digest(&self) -> [u8; 32] {
        use sha2::{Digest, Sha256};
        let mut hasher = Sha256::new();
        hasher.update(self.voxel.to_le_bytes());
        for (key, brick) in &self.bricks {
            for value in key {
                hasher.update(value.to_le_bytes());
            }
            for index in 0..BRICK_CELLS {
                hasher.update(brick.sum[index].to_le_bytes());
                hasher.update(brick.weight[index].to_le_bytes());
            }
        }
        hasher.finalize().into()
    }
}


fn self_voxel_value_in(bricks: &BTreeMap<[i32; 3], Brick>, key: [i32; 3]) -> Option<f32> {
    let edge = BRICK_EDGE as i32;
    let brick_key = [
        key[0].div_euclid(edge),
        key[1].div_euclid(edge),
        key[2].div_euclid(edge),
    ];
    let local = [
        key[0].rem_euclid(edge) as usize,
        key[1].rem_euclid(edge) as usize,
        key[2].rem_euclid(edge) as usize,
    ];
    let brick = bricks.get(&brick_key)?;
    let index = local_index(local[0], local[1], local[2]);
    let weight = brick.weight[index];
    if weight == 0 {
        None
    } else {
        Some(brick.sum[index] / weight as f32)
    }
}

fn push_mesh_vertex(
    mesh: &mut SeedMesh,
    vertex_map: &mut BTreeMap<[i64; 3], u32>,
    position: [f32; 3],
    normal: [f32; 3],
) -> u32 {
    let key = [
        (position[0] * 100_000.0).round() as i64,
        (position[1] * 100_000.0).round() as i64,
        (position[2] * 100_000.0).round() as i64,
    ];
    if let Some(&index) = vertex_map.get(&key) {
        return index;
    }
    let index = mesh.positions.len() as u32;
    mesh.positions.push(position);
    mesh.normals.push(normal);
    mesh.colors.push([0.5, 0.5, 0.5]);
    vertex_map.insert(key, index);
    index
}

fn emit_triangle(
    mesh: &mut SeedMesh,
    vertex_map: &mut BTreeMap<[i64; 3], u32>,
    vertices: [([f32; 3], [f32; 3]); 3],
) {
    let [a, b, c] = vertices;
    let e1 = [b.0[0] - a.0[0], b.0[1] - a.0[1], b.0[2] - a.0[2]];
    let e2 = [c.0[0] - a.0[0], c.0[1] - a.0[1], c.0[2] - a.0[2]];
    let face = [
        e1[1] * e2[2] - e1[2] * e2[1],
        e1[2] * e2[0] - e1[0] * e2[2],
        e1[0] * e2[1] - e1[1] * e2[0],
    ];
    let length = dot(face, face).sqrt();
    if !length.is_finite() || length <= 1.0e-12 {
        return;
    }
    let avg_normal = [a.1[0] + b.1[0] + c.1[0], a.1[1] + b.1[1] + c.1[1], a.1[2] + b.1[2] + c.1[2]];
    let flip = dot(face, avg_normal) < 0.0;
    let ia = push_mesh_vertex(mesh, vertex_map, a.0, a.1);
    let ib = push_mesh_vertex(mesh, vertex_map, b.0, b.1);
    let ic = push_mesh_vertex(mesh, vertex_map, c.0, c.1);
    if flip {
        mesh.indices.push([ia, ic, ib]);
    } else {
        mesh.indices.push([ia, ib, ic]);
    }
    mesh.inferred.push(0);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::evidence::project_point;

    fn view(name: &str, position: [f32; 3], size: u32, alpha: u8) -> ObservedView {
        ObservedView {
            name: name.into(),
            position,
            yaw: 0.0,
            pitch: 0.0,
            fov_deg: 60.0,
            roll: 0.0,
            width: size,
            height: size,
            rgb: vec![[128; 3]; (size * size) as usize],
            alpha: vec![alpha; (size * size) as usize],
        }
    }

    fn plane_depth(size: u32, value: f32) -> DepthView {
        DepthView {
            width: size,
            height: size,
            depth: vec![value; (size * size) as usize],
        }
    }

    fn options() -> ContactFieldOptions {
        ContactFieldOptions {
            voxel: 0.25,
            depth_stride: 1,
            truncate_voxels: 3.0,
            min_depth: 0.1,
            max_depth: 20.0,
            bound_trim: 0.0,
            bound_margin_cells: 1.0,
            ..ContactFieldOptions::default()
        }
    }

    #[test]
    fn plane_sdf_gives_position_and_normal() {
        let size = 32;
        let views = vec![view("a", [0.0, 0.0, 0.0], size, 255)];
        let mut depths = BTreeMap::new();
        depths.insert("a".into(), plane_depth(size, 3.0));
        let field = ContactField::fuse(&views, &depths, &options());
        let atoms = field.surface_atoms();
        assert!(!atoms.is_empty(), "no atoms; stats {:?}", field.stats);
        let atom = atoms
            .iter()
            .max_by_key(|atom| atom.support)
            .expect("atom");
        assert!((atom.position[2] - 3.0).abs() < 0.3, "z {}", atom.position[2]);
        assert!(atom.normal[2].abs() > 0.95, "normal {:?}", atom.normal);
        assert!(atom.residual < 0.15, "residual {}", atom.residual);
        // Camera looks +z, free space is in front (z < 3): normal faces -z.
        assert!(atom.normal[2] < 0.0, "normal sign {:?}", atom.normal);
    }

    #[test]
    fn unseen_space_stays_unknown() {
        let size = 16;
        let views = vec![view("a", [0.0, 0.0, 0.0], size, 255)];
        let mut depths = BTreeMap::new();
        depths.insert("a".into(), plane_depth(size, 2.0));
        let field = ContactField::fuse(&views, &depths, &options());
        assert!(!field.bricks.is_empty());
        assert!(field.is_unknown([0.0, 0.0, 10.0]));
        assert!(field.is_unknown([0.0, 5.0, 2.0]));
        assert!(!field.is_unknown([0.0, 0.0, 2.0]));
    }

    #[test]
    fn masked_pixels_do_not_fuse() {
        let size = 16;
        let views = vec![view("a", [0.0, 0.0, 0.0], size, 0)];
        let mut depths = BTreeMap::new();
        depths.insert("a".into(), plane_depth(size, 2.0));
        let field = ContactField::fuse(&views, &depths, &options());
        assert!(field.bricks.is_empty());
        assert_eq!(field.stats.samples, 0);
        assert!(field.surface_atoms().is_empty());
    }

    #[test]
    fn fusion_is_deterministic_and_boundary_consistent() {
        let size = 32;
        let views = vec![
            view("a", [0.0, 0.0, 0.0], size, 255),
            view("b", [0.1, 0.0, 0.0], size, 255),
        ];
        let mut depths = BTreeMap::new();
        depths.insert("a".into(), plane_depth(size, 3.0));
        depths.insert("b".into(), plane_depth(size, 3.0));
        let first = ContactField::fuse(&views, &depths, &options());
        let second = ContactField::fuse(&views, &depths, &options());
        assert_eq!(first.digest(), second.digest());
        let atoms = first.surface_atoms();
        assert!(!atoms.is_empty());
        // Atoms on both sides of a brick boundary agree on plane z ~ 3.
        let left = atoms.iter().find(|a| a.position[0] < 0.0);
        let right = atoms.iter().find(|a| a.position[0] >= 0.0);
        if let (Some(a), Some(b)) = (left, right) {
            assert!((a.position[2] - 3.0).abs() < 0.3);
            assert!((b.position[2] - 3.0).abs() < 0.3);
            assert!(dot(a.normal, b.normal).abs() > 0.9);
        }
    }

    #[test]
    fn inconsistent_views_fail_agreement() {
        let size = 24;
        let views = vec![
            view("a", [0.0, 0.0, 0.0], size, 255),
            view("b", [0.0, 0.0, 0.0], size, 255),
        ];
        let mut depths = BTreeMap::new();
        depths.insert("a".into(), plane_depth(size, 2.0));
        depths.insert("b".into(), plane_depth(size, 4.0));
        let field = ContactField::fuse(&views, &depths, &options());
        assert_eq!(field.stats.samples, 0);
        assert!(field.bricks.is_empty());
    }

    #[test]
    fn smooth_surface_mesh_covers_plane() {
        let size = 24;
        let views = vec![view("a", [0.0, 0.0, 0.0], size, 255)];
        let mut depths = BTreeMap::new();
        depths.insert("a".into(), plane_depth(size, 3.0));
        let field = ContactField::fuse(&views, &depths, &options());
        let mesh = field.surface_mesh();
        assert!(!mesh.indices.is_empty(), "no triangles; stats {:?}", field.stats);
        assert_eq!(mesh.indices.len(), mesh.inferred.len());
        assert!(mesh.inferred.iter().all(|flag| *flag == 0));
        let mut z_sum = 0.0;
        let mut n_z = 0.0;
        for vertex in 0..mesh.positions.len() {
            let p = mesh.positions[vertex];
            let n = mesh.normals[vertex];
            assert!(p.iter().all(|value| value.is_finite()));
            assert!(n.iter().all(|value| value.is_finite()));
            z_sum += p[2];
            n_z += n[2].abs();
        }
        let count = mesh.positions.len() as f32;
        assert!((z_sum / count - 3.0).abs() < 0.25, "mean z {}", z_sum / count);
        assert!(n_z / count > 0.9, "mean |nz| {}", n_z / count);
        let again = field.surface_mesh();
        assert_eq!(again.positions, mesh.positions);
        assert_eq!(again.indices, mesh.indices);
    }

    #[test]
    fn smooth_surface_mesh_is_connected_not_slabs() {
        let size = 32;
        let views = vec![
            view("a", [0.0, 0.0, 0.0], size, 255),
            view("b", [0.05, 0.0, 0.0], size, 255),
        ];
        let mut depths = BTreeMap::new();
        depths.insert("a".into(), plane_depth(size, 2.5));
        depths.insert("b".into(), plane_depth(size, 2.5));
        let field = ContactField::fuse(&views, &depths, &options());
        let mesh = field.surface_mesh();
        assert!(!mesh.indices.is_empty());
        // A plane patch should share vertices densely: vertex count much
        // smaller than 3x triangle count.
        assert!(mesh.positions.len() < mesh.indices.len() * 2);
    }

    #[test]
    fn projection_matches_camera_convention() {
        let size = 32;
        let v = view("a", [0.0, 0.0, 0.0], size, 255);
        let p = project_point(&v, [0.0, 0.0, 2.0]).expect("centre projects");
        assert!((p[0] - 16.0).abs() < 1e-4);
        assert!((p[1] - 16.0).abs() < 1e-4);
        assert!((p[2] - 2.0).abs() < 1e-4);
    }
}
