//! The enfolder: observed evidence → Implicate Seed.
//!
//! This is the inverse direction of the unfoldment. It back-projects the
//! observed p-sets on the support, estimates one plane per occupied cell,
//! aggregates the same invariants at coarser scales, and extracts the recurrent
//! PGA motors. It stores no depthmap, no page and no camera image.

use std::collections::{BTreeMap, HashMap};

use rheo_dzog::implicate::{
    ImplicateSeed, SeedAppearanceBand, SeedAtom, SeedBounds, SeedHeat, SeedMaterial, SeedMotor,
    SeedPlane,
};
use rheo_dzog::provenance::Origin;
use sha2::{Digest, Sha256};

use crate::calibrate::{bundle_depth_scale, calibrate_and_apply, scale_depth_views};
use crate::contact_field::{ContactField, ContactFieldOptions};
use crate::evidence::{alpha_observed_at, project_point};
use crate::evidence::{DepthView, ObservedView, camera_ray, lift_depth, parse_dnsv, parse_obsv};

/// Enfoldment parameters. The defaults are the film-run support: 0.25 m cells,
/// a 4-pixel stride, the 0.86 heat quantile, four scales and two observations
/// per atom.
#[derive(Clone, Debug)]
pub struct EnfoldOptions {
    pub voxel: f32,
    pub stride: usize,
    pub quantile: f32,
    pub levels: u8,
    pub max_atoms: usize,
    pub max_motors: usize,
    pub min_observations: u16,
    /// Range samples outside this interval are not evidence.
    pub min_depth: f32,
    pub max_depth: f32,
    /// Motor pairs are considered inside this radius.
    pub motor_radius: f32,
    /// Support densification passes: fill a cell with >=3 face neighbours.
    pub densify_passes: u32,
    /// Keep only views whose index satisfies `index % view_mod == view_phase`.
    /// `1/0` enfolds every view; `2/0` and `2/1` are the holdout split.
    pub view_mod: usize,
    pub view_phase: usize,
    /// Negative control: ignore the heat distinctions and sample only the
    /// coarse coverage grid. A seed that still passes with flat heat is not
    /// evidence that the heat channels carry structure.
    pub flat_heat: bool,
    /// Metres per `DNSV` range unit (the bundle scene's `frame_scale`).
    /// `enfold_bundle`/`audit_holdout` read it from the bundle; raw section
    /// callers use 1.0 (the unit is metres).
    pub depth_scale: f32,
    /// Solve per-view depth scale from multi-view range consensus before
    /// atomization (`dzog-seed::calibrate`). Disable for the A/B control.
    pub calibrate: bool,
    /// Fuse calibrated ranges into one contact field and sample p-set atoms at
    /// its zero crossing (default). `false` restores the legacy per-voxel PCA
    /// atomizer for A/B control only.
    pub contact_field: bool,
}

impl Default for EnfoldOptions {
    fn default() -> Self {
        Self {
            voxel: 0.25,
            stride: 4,
            quantile: 0.86,
            levels: 4,
            max_atoms: 131_072,
            max_motors: 256,
            min_observations: 2,
            min_depth: 0.3,
            max_depth: 20.0,
            motor_radius: 8.0,
            densify_passes: 1,
            view_mod: 1,
            view_phase: 0,
            flat_heat: false,
            depth_scale: 1.0,
            calibrate: true,
            contact_field: true,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct VoxelAccum {
    sum: [f64; 3],
    color: [f64; 3],
    normal: [f64; 3],
    heat: [f64; 4],
    outer: [f64; 6],
    count: u32,
}

impl VoxelAccum {
    fn new() -> Self {
        Self {
            sum: [0.0; 3],
            color: [0.0; 3],
            normal: [0.0; 3],
            heat: [0.0; 4],
            outer: [0.0; 6],
            count: 0,
        }
    }
}

fn push(
    voxels: &mut BTreeMap<[i32; 3], VoxelAccum>,
    key: [i32; 3],
    point: [f32; 3],
    color: [u8; 3],
    normal: [f32; 3],
    heat: [f32; 4],
) {
    let entry = voxels.entry(key).or_insert_with(VoxelAccum::new);
    entry.count += 1;
    for axis in 0..3 {
        entry.sum[axis] += point[axis] as f64;
        entry.normal[axis] += normal[axis] as f64;
        entry.color[axis] += color[axis] as f64 / 255.0;
    }
    for channel in 0..4 {
        entry.heat[channel] += heat[channel] as f64;
    }
    let x = point[0] as f64;
    let y = point[1] as f64;
    let z = point[2] as f64;
    entry.outer[0] += x * x;
    entry.outer[1] += y * y;
    entry.outer[2] += z * z;
    entry.outer[3] += x * y;
    entry.outer[4] += x * z;
    entry.outer[5] += y * z;
}

fn normalize_channel(values: &mut [f32]) {
    if values.is_empty() {
        return;
    }
    for value in values.iter_mut() {
        if !value.is_finite() {
            *value = 0.0;
        }
    }
    let mut sorted = values.to_vec();
    sorted.sort_unstable_by(f32::total_cmp);
    let lo = percentile(&sorted, 0.02);
    let hi = percentile(&sorted, 0.98);
    if hi - lo <= 1.0e-9 {
        values.fill(0.0);
        return;
    }
    let scale = 1.0 / (hi - lo);
    for value in values.iter_mut() {
        *value = ((*value - lo) * scale).clamp(0.0, 1.0);
    }
}

fn percentile(sorted: &[f32], q: f32) -> f32 {
    if sorted.is_empty() {
        return 0.0;
    }
    let index = ((sorted.len() - 1) as f32 * q).round() as usize;
    sorted[index.min(sorted.len() - 1)]
}

fn gradient_magnitude(gray: &[f32], width: usize, height: usize) -> Vec<f32> {
    let mut out = vec![0.0; gray.len()];
    for y in 0..height {
        for x in 0..width {
            let x0 = x.saturating_sub(1);
            let x1 = (x + 1).min(width - 1);
            let y0 = y.saturating_sub(1);
            let y1 = (y + 1).min(height - 1);
            let gx = (gray[y * width + x1] - gray[y * width + x0]) * 0.5;
            let gy = (gray[y1 * width + x] - gray[y0 * width + x]) * 0.5;
            out[y * width + x] = (gx * gx + gy * gy).sqrt();
        }
    }
    out
}

fn depth_jump(depth: &[f32], width: usize, height: usize) -> Vec<f32> {
    let mut out = vec![0.0; depth.len()];
    for y in 0..height {
        for x in 0..width {
            let x0 = x.saturating_sub(1);
            let x1 = (x + 1).min(width - 1);
            let y0 = y.saturating_sub(1);
            let y1 = (y + 1).min(height - 1);
            let dx = (depth[y * width + x1] - depth[y * width + x0]).abs();
            let dy = (depth[y1 * width + x] - depth[y0 * width + x]).abs();
            out[y * width + x] = dx + dy;
        }
    }
    out
}

fn laplacian(gray: &[f32], width: usize, height: usize) -> Vec<f32> {
    let mut out = vec![0.0; gray.len()];
    for y in 0..height {
        for x in 0..width {
            let x0 = x.saturating_sub(1);
            let x1 = (x + 1).min(width - 1);
            let y0 = y.saturating_sub(1);
            let y1 = (y + 1).min(height - 1);
            let center = gray[y * width + x];
            out[y * width + x] = (4.0 * center
                - gray[y * width + x0]
                - gray[y * width + x1]
                - gray[y0 * width + x]
                - gray[y1 * width + x])
                .abs();
        }
    }
    out
}

fn heat_channels(view: &ObservedView, depth: &[f32]) -> (Vec<f32>, Vec<f32>, Vec<f32>, Vec<f32>) {
    let width = view.width as usize;
    let height = view.height as usize;
    let mut gray = Vec::with_capacity(width * height);
    let mut saturation = Vec::with_capacity(width * height);
    let mut green = Vec::with_capacity(width * height);
    for pixel in &view.rgb {
        let r = pixel[0] as f32 / 255.0;
        let g = pixel[1] as f32 / 255.0;
        let b = pixel[2] as f32 / 255.0;
        gray.push(0.299 * r + 0.587 * g + 0.114 * b);
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        saturation.push((max - min) / (max + 1.0e-5));
        green.push(((g - r.max(b)) * 3.0).clamp(0.0, 1.0));
    }
    let mut geometry = gradient_magnitude(&gray, width, height);
    let mut jump = depth_jump(depth, width, height);
    let mut material = saturation;
    let mut scale = laplacian(&gray, width, height);
    let mut aperture = depth
        .iter()
        .map(|d| {
            if d.is_finite() {
                ((d - 8.0) / 16.0).clamp(0.0, 1.0)
            } else {
                0.0
            }
        })
        .collect::<Vec<_>>();
    normalize_channel(&mut geometry);
    normalize_channel(&mut jump);
    normalize_channel(&mut material);
    normalize_channel(&mut scale);
    normalize_channel(&mut aperture);
    for (index, value) in green.iter().enumerate() {
        material[index] = (0.75 * material[index] + 0.25 * value).clamp(0.0, 1.0);
        aperture[index] = (0.7 * aperture[index] + 0.3 * jump[index]).clamp(0.0, 1.0);
        geometry[index] = (0.65 * geometry[index] + 0.35 * jump[index]).clamp(0.0, 1.0);
    }
    (geometry, material, aperture, scale)
}

fn combination(heat: [f32; 4]) -> f32 {
    0.35 * heat[0] + 0.25 * heat[1] + 0.20 * heat[2] + 0.20 * heat[3]
}

/// Enfold one bundle's `evidence/appearance` and `evidence/dense` sections.
pub fn enfold_bundle(bundle: &[u8], options: &EnfoldOptions) -> Result<ImplicateSeed, String> {
    let appearance = rheo_bundle::read_section(bundle, "evidence/appearance")
        .map_err(|error| format!("seed: no evidence/appearance section: {error}"))?;
    let dense = rheo_bundle::read_section(bundle, "evidence/dense")
        .map_err(|error| format!("seed: no evidence/dense section: {error}"))?;
    let mut options = options.clone();
    options.depth_scale = bundle_depth_scale(bundle).unwrap_or(options.depth_scale);
    enfold_sections(&appearance, &dense, &options)
}

/// Enfold the raw sections. This is the testable core: no bundle I/O.
pub fn enfold_sections(
    appearance: &[u8],
    dense: &[u8],
    options: &EnfoldOptions,
) -> Result<ImplicateSeed, String> {
    if !options.voxel.is_finite() || options.voxel <= 0.0 {
        return Err("seed: voxel size must be positive".into());
    }
    if options.stride == 0 {
        return Err("seed: stride must be non-zero".into());
    }
    if options.view_mod == 0 || options.view_phase >= options.view_mod {
        return Err("seed: view holdout phase is outside the modulus".into());
    }
    if !(0.0..=1.0).contains(&options.quantile) {
        return Err("seed: quantile must be in [0, 1]".into());
    }
    if options.levels == 0 || options.levels > rheo_dzog::implicate::MAX_SEED_LEVELS {
        return Err("seed: levels is outside the seed bound".into());
    }
    if !options.min_depth.is_finite()
        || !options.max_depth.is_finite()
        || options.min_depth < 0.0
        || options.max_depth <= options.min_depth
    {
        return Err("seed: depth interval is invalid".into());
    }
    let views = parse_obsv(appearance)?;
    let mut depths = parse_dnsv(dense)?;
    scale_depth_views(&mut depths, options.depth_scale);
    if options.calibrate {
        calibrate_and_apply(&views, &mut depths);
    }
    if views.is_empty() {
        return Err("seed: appearance section carries no views".into());
    }
    let mut digest = Sha256::new();
    digest.update(appearance);
    digest.update(dense);
    let source_digest: [u8; 32] = digest.finalize().into();

    if options.contact_field {
        return enfold_contact_sections(&views, &depths, options, source_digest);
    }

    let mut voxels = BTreeMap::new();
    let mut low = [f32::INFINITY; 3];
    let mut high = [f32::NEG_INFINITY; 3];
    let mut used_views = 0usize;
    for (view_index, view) in views.iter().enumerate() {
        if options.view_mod > 1 && view_index % options.view_mod != options.view_phase {
            continue;
        }
        let Some(depth) = depths.get(&view.name) else {
            continue;
        };
        let depth = lift_depth(depth, view.width, view.height);
        let width = view.width as usize;
        let height = view.height as usize;
        if view.rgb.len() != width * height {
            return Err(format!(
                "seed: view {} has a mismatched RGB frame",
                view.name
            ));
        }
        let (geometry, material, aperture, scale) = heat_channels(view, &depth);
        let mut combined = Vec::with_capacity(width * height);
        for index in 0..width * height {
            let heat = if options.flat_heat {
                [0.0; 4]
            } else {
                [geometry[index], material[index], aperture[index], scale[index]]
            };
            combined.push(combination(heat));
        }
        let mut sorted = combined.clone();
        sorted.sort_unstable_by(f32::total_cmp);
        let threshold = percentile(&sorted, options.quantile);
        used_views += 1;
        let (forward, _, _) = crate::evidence::camera_basis(view);
        for y in (0..height).step_by(options.stride) {
            for x in (0..width).step_by(options.stride) {
                let index = y * width + x;
                // Heat selects detail, not coverage: a smooth floor or wall
                // has low edge heat but is still a surface. A coarse grid
                // samples every valid surface; hot pixels add the detail.
                let hot = combined[index] >= threshold;
                let coverage = x % (options.stride * 2) == 0 && y % (options.stride * 2) == 0;
                if !hot && !coverage {
                    continue;
                }
                let distance = depth[index];
                if !distance.is_finite()
                    || distance <= options.min_depth
                    || distance >= options.max_depth
                {
                    continue;
                }
                let ray = camera_ray(view, x as u32, y as u32);
                let denominator =
                    (ray[0] * forward[0] + ray[1] * forward[1] + ray[2] * forward[2]).max(1.0e-4);
                let t = distance / denominator;
                let point = [
                    view.position[0] + ray[0] * t,
                    view.position[1] + ray[1] * t,
                    view.position[2] + ray[2] * t,
                ];
                if point.iter().any(|value| !value.is_finite()) {
                    continue;
                }
                for axis in 0..3 {
                    low[axis] = low[axis].min(point[axis]);
                    high[axis] = high[axis].max(point[axis]);
                }
                let key = [
                    (point[0] / options.voxel).floor() as i32,
                    (point[1] / options.voxel).floor() as i32,
                    (point[2] / options.voxel).floor() as i32,
                ];
                let normal = [-ray[0], -ray[1], -ray[2]];
                push(
                    &mut voxels,
                    key,
                    point,
                    view.rgb[index],
                    normal,
                    [
                        geometry[index],
                        material[index],
                        aperture[index],
                        scale[index],
                    ],
                );
            }
        }
    }
    if used_views == 0 {
        return Err("seed: no view has a matching dense range image".into());
    }
    if voxels.is_empty() {
        return Err("seed: no valid observed sample survived".into());
    }
    let expand = options.voxel;
    let bounds = SeedBounds::new(
        [low[0] - expand, low[1] - expand, low[2] - expand],
        [high[0] + expand, high[1] + expand, high[2] + expand],
    )?;

    // Material p-sets: a deterministic 4×4×4 colour quantizer, kept by weight.
    let mut bins: BTreeMap<u16, ([f64; 3], f64)> = BTreeMap::new();
    for voxel in voxels.values() {
        if voxel.count < options.min_observations as u32 {
            continue;
        }
        let color = [
            voxel.color[0] / voxel.count as f64,
            voxel.color[1] / voxel.count as f64,
            voxel.color[2] / voxel.count as f64,
        ];
        let key = quantize(color);
        let entry = bins.entry(key).or_insert(([0.0; 3], 0.0));
        for channel in 0..3 {
            entry.0[channel] += color[channel];
        }
        entry.1 += 1.0;
    }
    if bins.is_empty() {
        return Err("seed: no atom met the observation minimum".into());
    }
    let mut kept: Vec<(u16, [f32; 3], f64)> = bins
        .into_iter()
        .map(|(key, (sum, weight))| {
            (
                key,
                [
                    (sum[0] / weight) as f32,
                    (sum[1] / weight) as f32,
                    (sum[2] / weight) as f32,
                ],
                weight,
            )
        })
        .collect();
    kept.sort_by(|a, b| b.2.total_cmp(&a.2));
    kept.truncate(24);
    kept.sort_by_key(|entry| entry.0);
    let total_weight: f64 = kept.iter().map(|entry| entry.2).sum();
    let mut seed = ImplicateSeed::new(options.voxel, bounds, options.levels, source_digest)?;
    let mut bin_material = HashMap::new();
    for (index, (key, albedo, weight)) in kept.iter().enumerate() {
        // The OBSV page is lit radiance, not reflectance. Normalize the
        // cluster to a mid reflectance while preserving its chromatic ratio;
        // the observed radiance stays in the pages, never in the material.
        let luminance = 0.2126 * albedo[0] + 0.7152 * albedo[1] + 0.0722 * albedo[2];
        let scale = 0.42 / luminance.max(0.05);
        let mean = (albedo[0] + albedo[1] + albedo[2]) / 3.0;
        let reflectance = [
            ((mean + (albedo[0] - mean) * 2.2) * scale).clamp(0.03, 0.85),
            ((mean + (albedo[1] - mean) * 2.2) * scale).clamp(0.03, 0.85),
            ((mean + (albedo[2] - mean) * 2.2) * scale).clamp(0.03, 0.85),
        ];
        let material = SeedMaterial {
            albedo: reflectance,
            roughness: 0.75,
            form: 0,
            weight: (weight / total_weight) as f32,
        };
        let material_index = seed.push_material(material)?;
        bin_material.insert(*key, material_index);
        let _ = index;
    }

    let mut base_atoms = Vec::new();
    for (key, voxel) in &voxels {
        if voxel.count < options.min_observations as u32 {
            continue;
        }
        let count = voxel.count as f64;
        let position = [
            (voxel.sum[0] / count) as f32,
            (voxel.sum[1] / count) as f32,
            (voxel.sum[2] / count) as f32,
        ];
        let color = [
            (voxel.color[0] / count) as f32,
            (voxel.color[1] / count) as f32,
            (voxel.color[2] / count) as f32,
        ];
        let camera_normal = normalize3([
            (voxel.normal[0] / count) as f32,
            (voxel.normal[1] / count) as f32,
            (voxel.normal[2] / count) as f32,
        ]);
        let heat = [
            (voxel.heat[0] / count) as f32,
            (voxel.heat[1] / count) as f32,
            (voxel.heat[2] / count) as f32,
            (voxel.heat[3] / count) as f32,
        ];
        let material = nearest_material(color, &bin_material, &kept);
        let mean = [
            voxel.sum[0] / count,
            voxel.sum[1] / count,
            voxel.sum[2] / count,
        ];
        let covariance = [
            [
                voxel.outer[0] / count - mean[0] * mean[0],
                voxel.outer[3] / count - mean[0] * mean[1],
                voxel.outer[4] / count - mean[0] * mean[2],
            ],
            [
                voxel.outer[3] / count - mean[0] * mean[1],
                voxel.outer[1] / count - mean[1] * mean[1],
                voxel.outer[5] / count - mean[1] * mean[2],
            ],
            [
                voxel.outer[4] / count - mean[0] * mean[2],
                voxel.outer[5] / count - mean[1] * mean[2],
                voxel.outer[2] / count - mean[2] * mean[2],
            ],
        ];
        let (pooled, _pooled_residual) = pooled_moments(&voxels, *key, 1);
        let pooled_covariance = if pooled.0 > 0 {
            let inv = 1.0 / pooled.0 as f64;
            let mean = [
                pooled.2[0] * inv,
                pooled.2[1] * inv,
                pooled.2[2] * inv,
            ];
            [
                [
                    pooled.1[0] * inv - mean[0] * mean[0],
                    pooled.1[3] * inv - mean[0] * mean[1],
                    pooled.1[4] * inv - mean[0] * mean[2],
                ],
                [
                    pooled.1[3] * inv - mean[0] * mean[1],
                    pooled.1[1] * inv - mean[1] * mean[1],
                    pooled.1[5] * inv - mean[1] * mean[2],
                ],
                [
                    pooled.1[4] * inv - mean[0] * mean[2],
                    pooled.1[5] * inv - mean[1] * mean[2],
                    pooled.1[2] * inv - mean[2] * mean[2],
                ],
            ]
        } else {
            covariance
        };
        let (mut normal, _pooled_rms) = smallest_eigenvector(pooled_covariance);
        let along = normal[0] as f64 * normal[0] as f64 * covariance[0][0]
            + normal[1] as f64 * normal[1] as f64 * covariance[1][1]
            + normal[2] as f64 * normal[2] as f64 * covariance[2][2]
            + 2.0 * normal[0] as f64 * normal[1] as f64 * covariance[0][1]
            + 2.0 * normal[0] as f64 * normal[2] as f64 * covariance[0][2]
            + 2.0 * normal[1] as f64 * normal[2] as f64 * covariance[1][2];
        let trace = covariance[0][0] + covariance[1][1] + covariance[2][2];
        let residual = (trace - along).max(0.0).sqrt() as f32;
        let camera_dot = normal[0] * camera_normal[0]
            + normal[1] * camera_normal[1]
            + normal[2] * camera_normal[2];
        if camera_dot < 0.0 {
            normal = [-normal[0], -normal[1], -normal[2]];
        }
        let normal = normalize3(normal);
        let plane = if normal == [0.0; 3] {
            SeedPlane::default()
        } else {
            let pooled_mean = if pooled.0 > 0 {
                [
                    pooled.2[0] / pooled.0 as f64,
                    pooled.2[1] / pooled.0 as f64,
                    pooled.2[2] / pooled.0 as f64,
                ]
            } else {
                mean
            };
            SeedPlane::new(
                normal,
                -(normal[0] as f64 * pooled_mean[0]
                    + normal[1] as f64 * pooled_mean[1]
                    + normal[2] as f64 * pooled_mean[2]) as f32,
                1.0,
                if heat[2] > 0.8 { 1.0 } else { 0.0 },
            )?
        };
        base_atoms.push(SeedAtom {
            position,
            plane,
            distinction: [1.0, 1.0, 0.0, 1.0],
            heat: SeedHeat::new(heat[0], heat[1], heat[2], heat[3])?,
            scale: 0,
            material,
            provenance: Origin::Observed,
            observations: voxel.count.min(u16::MAX as u32) as u16,
            residual,
        });
    }
    let appearance_points = appearance_points_from_voxels(&voxels);
    finish_seed(seed, base_atoms, &appearance_points, options)
}


struct DenseHeat {
    width: usize,
    height: usize,
    geometry: Vec<f32>,
    material: Vec<f32>,
    aperture: Vec<f32>,
    scale: Vec<f32>,
}

fn dense_heat_maps(
    views: &[ObservedView],
    depths: &BTreeMap<String, DepthView>,
    selected: &[usize],
) -> Result<BTreeMap<String, DenseHeat>, String> {
    let mut maps = BTreeMap::new();
    for &view_index in selected {
        let view = &views[view_index];
        let Some(depth) = depths.get(&view.name) else {
            continue;
        };
        let dw = depth.width as usize;
        let dh = depth.height as usize;
        if dw == 0 || dh == 0 {
            continue;
        }
        let vw = view.width as usize;
        let vh = view.height as usize;
        if view.rgb.len() != vw * vh {
            return Err(format!("seed: view {} has a mismatched RGB frame", view.name));
        }
        let mut rgb = Vec::with_capacity(dw * dh);
        for iy in 0..dh {
            let sy = (((iy as f32 + 0.5) * vh as f32 / dh as f32) as usize).min(vh - 1);
            for ix in 0..dw {
                let sx = (((ix as f32 + 0.5) * vw as f32 / dw as f32) as usize).min(vw - 1);
                rgb.push(view.rgb[sy * vw + sx]);
            }
        }
        let dense = ObservedView {
            name: view.name.clone(),
            position: view.position,
            yaw: view.yaw,
            pitch: view.pitch,
            fov_deg: view.fov_deg,
            roll: view.roll,
            width: depth.width,
            height: depth.height,
            rgb,
            alpha: Vec::new(),
        };
        let (geometry, material, aperture, scale) = heat_channels(&dense, &depth.depth);
        maps.insert(
            view.name.clone(),
            DenseHeat {
                width: dw,
                height: dh,
                geometry,
                material,
                aperture,
                scale,
            },
        );
    }
    Ok(maps)
}

fn sample_channel(data: &[f32], width: usize, height: usize, fx: f32, fy: f32) -> f32 {
    if width == 0 || height == 0 || data.len() < width * height {
        return 0.0;
    }
    let x = fx.clamp(0.0, width as f32 - 1.0);
    let y = fy.clamp(0.0, height as f32 - 1.0);
    let x0 = x.floor() as usize;
    let y0 = y.floor() as usize;
    let x1 = (x0 + 1).min(width - 1);
    let y1 = (y0 + 1).min(height - 1);
    let tx = x - x0 as f32;
    let ty = y - y0 as f32;
    let at = |ix: usize, iy: usize| data[iy * width + ix];
    let a = at(x0, y0) * (1.0 - tx) + at(x1, y0) * tx;
    let b = at(x0, y1) * (1.0 - tx) + at(x1, y1) * tx;
    a * (1.0 - ty) + b * ty
}

fn sample_depth_bilinear(depth: &DepthView, fx: f32, fy: f32) -> Option<f32> {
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

fn sample_rgb_bilinear(view: &ObservedView, px: f32, py: f32) -> [f32; 3] {
    let width = view.width as usize;
    let height = view.height as usize;
    if width == 0 || height == 0 || view.rgb.len() < width * height {
        return [0.5; 3];
    }
    let fx = (px - 0.5).clamp(0.0, width as f32 - 1.0);
    let fy = (py - 0.5).clamp(0.0, height as f32 - 1.0);
    let x0 = fx.floor() as usize;
    let y0 = fy.floor() as usize;
    let x1 = (x0 + 1).min(width - 1);
    let y1 = (y0 + 1).min(height - 1);
    let tx = fx - x0 as f32;
    let ty = fy - y0 as f32;
    let mut color = [0.0f32; 3];
    for channel in 0..3 {
        let a = view.rgb[y0 * width + x0][channel] as f32 / 255.0;
        let b = view.rgb[y0 * width + x1][channel] as f32 / 255.0;
        let c = view.rgb[y1 * width + x0][channel] as f32 / 255.0;
        let d = view.rgb[y1 * width + x1][channel] as f32 / 255.0;
        color[channel] =
            (a * (1.0 - tx) + b * tx) * (1.0 - ty) + (c * (1.0 - tx) + d * tx) * ty;
    }
    color
}

fn enfold_contact_sections(
    views: &[ObservedView],
    depths: &BTreeMap<String, DepthView>,
    options: &EnfoldOptions,
    source_digest: [u8; 32],
) -> Result<ImplicateSeed, String> {
    // The fused contact field already samples every occupied support brick;
    // interpolating extra Hybrid cells would downgrade observed plane
    // provenance and blur the field's own surface.
    let mut adjusted = options.clone();
    adjusted.densify_passes = 0;
    let options = &adjusted;
    let selected: Vec<usize> = views
        .iter()
        .enumerate()
        .filter(|(index, _)| {
            options.view_mod <= 1 || index % options.view_mod == options.view_phase
        })
        .map(|(index, _)| index)
        .collect();
    let mut selected_mask = vec![false; views.len()];
    for &index in &selected {
        selected_mask[index] = true;
    }
    let used_views = selected
        .iter()
        .filter(|&&index| depths.contains_key(&views[index].name))
        .count();
    if used_views == 0 {
        return Err("seed: no view has a matching dense range image".into());
    }
    let cf_options = ContactFieldOptions {
        voxel: options.voxel / 4.0,
        min_depth: options.min_depth.max(0.05),
        max_depth: options.max_depth,
        // DNSV depth in masked pixels is already filled from the world by
        // the native front-end; RGB masking still governs appearance.
        accept_masked_depth: true,
        ..ContactFieldOptions::default()
    };
    let field = ContactField::fuse_selected(views, depths, &cf_options, &|index, _| {
        selected_mask[index]
    });
    let surface_atoms = field.surface_atoms();
    if std::env::var_os("RHEO_SEED_STATS").is_some() {
        eprintln!(
            "contact field: {} views, {} samples, {} bricks, {} surface voxels, {} surface atoms, bounds {:?}..{:?}",
            field.stats.views,
            field.stats.samples,
            field.stats.bricks,
            field.stats.surface_voxels,
            surface_atoms.len(),
            field.bounds_min,
            field.bounds_max
        );
    }
    if surface_atoms.is_empty() {
        return Err("seed: no valid observed sample survived".into());
    }
    let heats = dense_heat_maps(views, depths, &selected)?;
    let selected_views: Vec<&ObservedView> = selected
        .iter()
        .map(|&index| &views[index])
        .filter(|view| depths.contains_key(&view.name))
        .collect();

    struct Draft {
        position: [f32; 3],
        normal: [f32; 3],
        residual: f32,
        color: [f32; 3],
        heat: [f32; 4],
        observations: u16,
        support: u32,
    }
    // A single-view / 2D planar capture can only ever provide one agreeing
    // view; cap the agreement minimum by the available observed views while
    // preserving the configured minimum for multi-view captures.
    let available_views = selected_views.len().max(1) as u32;
    let min_views = (options.min_observations.max(1) as u32).min(available_views);
    let mut drafts: Vec<Draft> = Vec::new();
    for atom in surface_atoms {
        let mut color_sum = [0.0f32; 3];
        let mut heat_sum = [0.0f32; 4];
        let mut view_dir_sum = [0.0f32; 3];
        let mut agree = 0u32;
        for view in &selected_views {
            let Some([px, py, z]) = project_point(view, atom.position) else {
                continue;
            };
            if !alpha_observed_at(view, px, py) {
                continue;
            }
            let Some(depth) = depths.get(&view.name) else {
                continue;
            };
            let fx = (px / view.width as f32) * depth.width as f32 - 0.5;
            let fy = (py / view.height as f32) * depth.height as f32 - 0.5;
            let Some(measured) = sample_depth_bilinear(depth, fx, fy) else {
                continue;
            };
            if (measured - z).abs() > 0.12 + 0.06 * z {
                continue;
            }
            let rgb = sample_rgb_bilinear(view, px, py);
            for channel in 0..3 {
                color_sum[channel] += rgb[channel];
            }
            view_dir_sum[0] += view.position[0] - atom.position[0];
            view_dir_sum[1] += view.position[1] - atom.position[1];
            view_dir_sum[2] += view.position[2] - atom.position[2];
            if !options.flat_heat {
                if let Some(heat) = heats.get(&view.name) {
                    heat_sum[0] +=
                        sample_channel(&heat.geometry, heat.width, heat.height, fx, fy);
                    heat_sum[1] +=
                        sample_channel(&heat.material, heat.width, heat.height, fx, fy);
                    heat_sum[2] +=
                        sample_channel(&heat.aperture, heat.width, heat.height, fx, fy);
                    heat_sum[3] += sample_channel(&heat.scale, heat.width, heat.height, fx, fy);
                }
            }
            agree += 1;
        }
        if agree < min_views {
            continue;
        }
        let inv = 1.0 / agree as f32;
        let mut normal = atom.normal;
        if normal[0] * view_dir_sum[0]
            + normal[1] * view_dir_sum[1]
            + normal[2] * view_dir_sum[2]
            < 0.0
        {
            normal = [-normal[0], -normal[1], -normal[2]];
        }
        drafts.push(Draft {
            position: atom.position,
            normal,
            residual: atom.residual,
            color: [
                color_sum[0] * inv,
                color_sum[1] * inv,
                color_sum[2] * inv,
            ],
            heat: [
                (heat_sum[0] * inv).clamp(0.0, 1.0),
                (heat_sum[1] * inv).clamp(0.0, 1.0),
                (heat_sum[2] * inv).clamp(0.0, 1.0),
                (heat_sum[3] * inv).clamp(0.0, 1.0),
            ],
            observations: agree.min(u16::MAX as u32) as u16,
            support: atom.support,
        });
    }
    if drafts.is_empty() {
        return Err("seed: no base atom met the observation minimum".into());
    }
    let mut bounds_min = field.bounds_min;
    let mut bounds_max = field.bounds_max;
    for draft in &drafts {
        for axis in 0..3 {
            bounds_min[axis] = bounds_min[axis].min(draft.position[axis] - options.voxel);
            bounds_max[axis] = bounds_max[axis].max(draft.position[axis] + options.voxel);
        }
    }
    let bounds = SeedBounds::new(bounds_min, bounds_max)?;

    // Material p-sets: a deterministic 4×4×4 colour quantizer, kept by weight.
    let mut bins: BTreeMap<u16, ([f64; 3], f64)> = BTreeMap::new();
    for draft in &drafts {
        let color = [
            draft.color[0] as f64,
            draft.color[1] as f64,
            draft.color[2] as f64,
        ];
        let key = quantize(color);
        let entry = bins.entry(key).or_insert(([0.0; 3], 0.0));
        for channel in 0..3 {
            entry.0[channel] += color[channel];
        }
        entry.1 += draft.support.max(1) as f64;
    }
    if bins.is_empty() {
        return Err("seed: no atom met the observation minimum".into());
    }
    let mut kept: Vec<(u16, [f32; 3], f64)> = bins
        .into_iter()
        .map(|(key, (sum, weight))| {
            (
                key,
                [
                    (sum[0] / weight) as f32,
                    (sum[1] / weight) as f32,
                    (sum[2] / weight) as f32,
                ],
                weight,
            )
        })
        .collect();
    kept.sort_by(|a, b| b.2.total_cmp(&a.2));
    kept.truncate(24);
    kept.sort_by_key(|entry| entry.0);
    let total_weight: f64 = kept.iter().map(|entry| entry.2).sum();
    let mut seed = ImplicateSeed::new(options.voxel, bounds, options.levels, source_digest)?;
    let mut bin_material = HashMap::new();
    for (key, albedo, weight) in kept.iter() {
        let luminance = 0.2126 * albedo[0] + 0.7152 * albedo[1] + 0.0722 * albedo[2];
        let scale = 0.42 / luminance.max(0.05);
        let mean = (albedo[0] + albedo[1] + albedo[2]) / 3.0;
        let reflectance = [
            ((mean + (albedo[0] - mean) * 2.2) * scale).clamp(0.03, 0.85),
            ((mean + (albedo[1] - mean) * 2.2) * scale).clamp(0.03, 0.85),
            ((mean + (albedo[2] - mean) * 2.2) * scale).clamp(0.03, 0.85),
        ];
        let material = SeedMaterial {
            albedo: reflectance,
            roughness: 0.75,
            form: 0,
            weight: (weight / total_weight) as f32,
        };
        let material_index = seed.push_material(material)?;
        bin_material.insert(*key, material_index);
    }

    let mut base_atoms = Vec::with_capacity(drafts.len());
    let mut appearance_points = Vec::with_capacity(drafts.len());
    for draft in &drafts {
        let material = nearest_material(draft.color, &bin_material, &kept);
        let normal = normalize3(draft.normal);
        if normal == [0.0; 3] {
            continue;
        }
        let offset = -(normal[0] * draft.position[0]
            + normal[1] * draft.position[1]
            + normal[2] * draft.position[2]);
        let plane = SeedPlane::new(
            normal,
            offset,
            1.0,
            if draft.heat[2] > 0.8 { 1.0 } else { 0.0 },
        )?;
        base_atoms.push(SeedAtom {
            position: draft.position,
            plane,
            distinction: [1.0, 1.0, 0.0, 1.0],
            heat: SeedHeat::new(
                draft.heat[0],
                draft.heat[1],
                draft.heat[2],
                draft.heat[3],
            )?,
            scale: 0,
            material,
            provenance: Origin::Observed,
            observations: draft.observations,
            residual: draft.residual,
        });
        appearance_points.push((draft.position, draft.color));
    }
    finish_seed(seed, base_atoms, &appearance_points, options)
}

fn finish_seed(
    mut seed: ImplicateSeed,
    mut base_atoms: Vec<SeedAtom>,
    appearance_points: &[([f32; 3], [f32; 3])],
    options: &EnfoldOptions,
) -> Result<ImplicateSeed, String> {
    if base_atoms.is_empty() {
        return Err("seed: no base atom met the observation minimum".into());
    }
    for _ in 0..options.densify_passes {
        densify(&mut base_atoms, options.voxel);
    }
    base_atoms.sort_by(|a, b| {
        (a.position[2], a.position[1], a.position[0])
            .partial_cmp(&(b.position[2], b.position[1], b.position[0]))
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    // Coarse p-set atoms: one aggregation per scale, conditioned on the base.
    let mut all_atoms = base_atoms.clone();
    for scale in 1..options.levels {
        let cell = options.voxel * (1u32 << scale) as f32;
        let mut groups: BTreeMap<[i32; 3], Vec<&SeedAtom>> = BTreeMap::new();
        for atom in &base_atoms {
            let key = [
                (atom.position[0] / cell).floor() as i32,
                (atom.position[1] / cell).floor() as i32,
                (atom.position[2] / cell).floor() as i32,
            ];
            groups.entry(key).or_default().push(atom);
        }
        let minimum = 1usize << (scale + 1);
        for group in groups.values() {
            if group.len() < minimum {
                continue;
            }
            let mut position = [0.0f64; 3];
            let mut normal = [0.0f64; 3];
            let mut heat = [0.0f64; 4];
            let mut distinction = [0.0f64; 4];
            let mut weight = 0.0f64;
            let mut observations = 0u32;
            let mut residual = 0.0f64;
            let mut material_weight: BTreeMap<u16, f64> = BTreeMap::new();
            for atom in group {
                let w = atom.observations.max(1) as f64;
                weight += w;
                observations += atom.observations as u32;
                residual += atom.residual as f64 * w;
                for axis in 0..3 {
                    position[axis] += atom.position[axis] as f64 * w;
                    normal[axis] += atom.plane.normal[axis] as f64 * w;
                }
                for channel in 0..4 {
                    heat[channel] += atom.heat.as_array()[channel] as f64 * w;
                    distinction[channel] += atom.distinction[channel] as f64 * w;
                }
                *material_weight.entry(atom.material).or_insert(0.0) += w;
            }
            let position = [
                (position[0] / weight) as f32,
                (position[1] / weight) as f32,
                (position[2] / weight) as f32,
            ];
            let normal = normalize3([
                (normal[0] / weight) as f32,
                (normal[1] / weight) as f32,
                (normal[2] / weight) as f32,
            ]);
            let material = material_weight
                .into_iter()
                .max_by(|a, b| a.1.total_cmp(&b.1))
                .map(|entry| entry.0)
                .unwrap_or(0);
            let plane = if normal == [0.0; 3] {
                SeedPlane::default()
            } else {
                SeedPlane::new(
                    normal,
                    -(normal[0] * position[0] + normal[1] * position[1] + normal[2] * position[2]),
                    1.0,
                    0.0,
                )?
            };
            all_atoms.push(SeedAtom {
                position,
                plane,
                distinction: [
                    (distinction[0] / weight) as f32,
                    (distinction[1] / weight) as f32,
                    (distinction[2] / weight) as f32,
                    (distinction[3] / weight) as f32,
                ],
                heat: SeedHeat::new(
                    (heat[0] / weight) as f32,
                    (heat[1] / weight) as f32,
                    (heat[2] / weight) as f32,
                    (heat[3] / weight) as f32,
                )?,
                scale: scale as u8,
                material,
                provenance: Origin::Observed,
                observations: observations.min(u16::MAX as u32) as u16,
                residual: (residual / weight) as f32,
            });
        }
    }
    if all_atoms.len() > options.max_atoms {
        all_atoms.sort_by(|a, b| b.observations.cmp(&a.observations));
        all_atoms.truncate(options.max_atoms);
    }
    all_atoms.sort_by(|a, b| {
        (a.scale, a.position[2], a.position[1], a.position[0])
            .partial_cmp(&(b.scale, b.position[2], b.position[1], b.position[0]))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    for atom in all_atoms {
        seed.push_atom(atom)?;
    }

    // Recurrent motors: one histogram per scale, both directions.
    for scale in 1..options.levels {
        let mut layer: Vec<&SeedAtom> = seed
            .atoms
            .iter()
            .filter(|atom| atom.scale == scale as u8)
            .collect();
        layer.sort_by(|a, b| b.observations.cmp(&a.observations));
        layer.truncate(512);
        let mut bins: BTreeMap<MotorKey, MotorAccum> = BTreeMap::new();
        for i in 0..layer.len() {
            for j in i + 1..layer.len() {
                let a = layer[i];
                let b = layer[j];
                let delta = [
                    b.position[0] - a.position[0],
                    b.position[1] - a.position[1],
                    b.position[2] - a.position[2],
                ];
                let distance =
                    (delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]).sqrt();
                let scale_cell = options.voxel * (1u32 << scale) as f32;
                let minimum = (scale_cell * 1.5).max(0.75);
                if distance < minimum || distance > options.motor_radius {
                    continue;
                }
                let facing = a.plane.normal[0] * b.plane.normal[0]
                    + a.plane.normal[1] * b.plane.normal[1]
                    + a.plane.normal[2] * b.plane.normal[2];
                if facing < 0.25 {
                    continue;
                }
                let rotor = rotor_from_to(a.plane.normal, b.plane.normal);
                let weight = a.observations.min(b.observations) as f64 + 1.0;
                let key = MotorKey::new(delta, rotor, scale as u8, options.voxel);
                let entry = bins.entry(key).or_insert_with(MotorAccum::new);
                entry.add(delta, rotor, weight);
                let reverse = MotorKey::new(
                    [-delta[0], -delta[1], -delta[2]],
                    [-rotor[0], -rotor[1], -rotor[2], rotor[3]],
                    scale as u8,
                    options.voxel,
                );
                let entry = bins.entry(reverse).or_insert_with(MotorAccum::new);
                entry.add(
                    [-delta[0], -delta[1], -delta[2]],
                    [-rotor[0], -rotor[1], -rotor[2], rotor[3]],
                    weight,
                );
            }
        }
        let mut ranked: Vec<(MotorKey, MotorAccum)> = bins.into_iter().collect();
        ranked.sort_by(|a, b| b.1.weight.total_cmp(&a.1.weight));
        let remaining = options.max_motors.saturating_sub(seed.motors.len());
        for (key, accum) in ranked.into_iter().take(remaining.min(64)) {
            let count = accum.count.max(1) as f64;
            let translation = [
                (accum.translation[0] / count) as f32,
                (accum.translation[1] / count) as f32,
                (accum.translation[2] / count) as f32,
            ];
            let rotor = normalize4([
                (accum.rotor[0] / count) as f32,
                (accum.rotor[1] / count) as f32,
                (accum.rotor[2] / count) as f32,
                (accum.rotor[3] / count) as f32,
            ]);
            if rotor == [0.0; 4] {
                continue;
            }
            seed.push_motor(SeedMotor::new(
                translation,
                rotor,
                accum.weight as f32,
                key.scale,
            )?)?;
        }
    }

    // Fit continuous harmonic appearance bands per material class from the
    // observed voxel residuals `color(x) - albedo(material)` via greedy
    // matching pursuit over 3D spatial frequencies.
    fit_appearance_bands_points(appearance_points, &mut seed)?;
    seed.validate()?;
    Ok(seed)
}

fn appearance_points_from_voxels(
    voxels: &BTreeMap<[i32; 3], VoxelAccum>,
) -> Vec<([f32; 3], [f32; 3])> {
    let mut points = Vec::with_capacity(voxels.len());
    for voxel in voxels.values() {
        if voxel.count == 0 {
            continue;
        }
        let inv = 1.0 / voxel.count as f64;
        points.push((
            [
                (voxel.sum[0] * inv) as f32,
                (voxel.sum[1] * inv) as f32,
                (voxel.sum[2] * inv) as f32,
            ],
            [
                (voxel.color[0] * inv) as f32,
                (voxel.color[1] * inv) as f32,
                (voxel.color[2] * inv) as f32,
            ],
        ));
    }
    points
}

fn fit_appearance_bands_points(
    points: &[([f32; 3], [f32; 3])],
    seed: &mut ImplicateSeed,
) -> Result<(), String> {
    const MAX_BANDS_PER_MATERIAL: usize = 3;
    const MIN_SAMPLES: usize = 16;
    const MIN_AMPLITUDE: f32 = 0.015;
    const MAX_COEFFICIENT: f32 = 0.5;

    if seed.materials.is_empty() || points.is_empty() {
        return Ok(());
    }

    // Group observed (position, residual_rgb) by nearest quantized material.
    let mut by_material: Vec<Vec<([f32; 3], [f32; 3])>> = vec![Vec::new(); seed.materials.len()];
    for (pos, rgb) in points {
        let mut best_mat = 0usize;
        let mut best_dist = f32::INFINITY;
        for (idx, mat) in seed.materials.iter().enumerate() {
            let d = (mat.albedo[0] - rgb[0]).powi(2)
                + (mat.albedo[1] - rgb[1]).powi(2)
                + (mat.albedo[2] - rgb[2]).powi(2);
            if d < best_dist {
                best_dist = d;
                best_mat = idx;
            }
        }
        let albedo = seed.materials[best_mat].albedo;
        by_material[best_mat].push((
            *pos,
            [rgb[0] - albedo[0], rgb[1] - albedo[1], rgb[2] - albedo[2]],
        ));
    }

    // Candidate 3D spatial frequencies (cycles/m): axis-aligned macro/meso/micro
    // plus planar diagonals.
    let candidates: &[[f32; 3]] = &[
        [0.25, 0.0, 0.0],
        [0.0, 0.25, 0.0],
        [0.0, 0.0, 0.25],
        [0.5, 0.0, 0.0],
        [0.0, 0.5, 0.0],
        [0.0, 0.0, 0.5],
        [1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [0.0, 0.0, 1.0],
        [2.0, 0.0, 0.0],
        [0.0, 2.0, 0.0],
        [0.0, 0.0, 2.0],
        [0.5, 0.0, 0.5],
        [0.5, 0.0, -0.5],
        [1.0, 0.0, 1.0],
        [1.0, 0.0, -1.0],
    ];

    for (mat_idx, samples) in by_material.iter_mut().enumerate() {
        if samples.len() < MIN_SAMPLES {
            continue;
        }
        let inv_n = 2.0 / samples.len() as f64;
        let mut used = vec![false; candidates.len()];

        for _ in 0..MAX_BANDS_PER_MATERIAL {
            let mut best: Option<(usize, f64, [f32; 3], [f32; 3])> = None;
            for (cand_idx, &freq) in candidates.iter().enumerate() {
                if used[cand_idx] {
                    continue;
                }
                let mut cos_sum = [0.0f64; 3];
                let mut sin_sum = [0.0f64; 3];
                for &(pos, res) in samples.iter() {
                    let theta = std::f64::consts::TAU
                        * (freq[0] as f64 * pos[0] as f64
                            + freq[1] as f64 * pos[1] as f64
                            + freq[2] as f64 * pos[2] as f64);
                    let (s, c) = theta.sin_cos();
                    for ch in 0..3 {
                        cos_sum[ch] += res[ch] as f64 * c;
                        sin_sum[ch] += res[ch] as f64 * s;
                    }
                }
                let mut coeff = [0.0f32; 3];
                let mut phase = [0.0f32; 3];
                let mut energy = 0.0f64;
                for ch in 0..3 {
                    let a = cos_sum[ch] * inv_n;
                    let b = sin_sum[ch] * inv_n;
                    let amp = a.hypot(b).min(MAX_COEFFICIENT as f64);
                    coeff[ch] = amp as f32;
                    phase[ch] = (-b).atan2(a) as f32;
                    energy += amp * amp;
                }
                let max_amp = coeff[0].max(coeff[1]).max(coeff[2]);
                if max_amp < MIN_AMPLITUDE {
                    continue;
                }
                if best.is_none_or(|(_, e, _, _)| energy > e) {
                    best = Some((cand_idx, energy, coeff, phase));
                }
            }

            let Some((cand_idx, _, coeff, phase)) = best else {
                break;
            };
            used[cand_idx] = true;
            let band = SeedAppearanceBand {
                material: mat_idx as u16,
                frequency: candidates[cand_idx],
                phase,
                coefficient: coeff,
            };
            // Subtract fitted band from residuals before selecting the next.
            for (pos, res) in samples.iter_mut() {
                let delta = band.evaluate(*pos);
                for ch in 0..3 {
                    res[ch] -= delta[ch];
                }
            }
            seed.push_appearance(band)?;
        }
    }
    Ok(())
}

/// Pool the moments of the occupied voxels around a cell. The plane normal
/// comes from this local support, not from one 0.5 m sample; that is what makes
/// adjacent cells merge into one p-set patch.
fn pooled_moments(
    voxels: &BTreeMap<[i32; 3], VoxelAccum>,
    key: [i32; 3],
    radius: i32,
) -> ((u32, [f64; 6], [f64; 3]), f32) {
    let mut count = 0u64;
    let mut sum = [0.0f64; 3];
    let mut outer = [0.0f64; 6];
    for dx in -radius..=radius {
        for dy in -radius..=radius {
            for dz in -radius..=radius {
                if let Some(voxel) = voxels.get(&[key[0] + dx, key[1] + dy, key[2] + dz]) {
                    count += voxel.count as u64;
                    for axis in 0..3 {
                        sum[axis] += voxel.sum[axis];
                    }
                    for channel in 0..6 {
                        outer[channel] += voxel.outer[channel];
                    }
                }
            }
        }
    }
    if count == 0 {
        return ((0, outer, sum), 0.0);
    }
    let inv = 1.0 / count as f64;
    let mean = [sum[0] * inv, sum[1] * inv, sum[2] * inv];
    let covariance = [
        [
            outer[0] * inv - mean[0] * mean[0],
            outer[3] * inv - mean[0] * mean[1],
            outer[4] * inv - mean[0] * mean[2],
        ],
        [
            outer[3] * inv - mean[0] * mean[1],
            outer[1] * inv - mean[1] * mean[1],
            outer[5] * inv - mean[1] * mean[2],
        ],
        [
            outer[4] * inv - mean[0] * mean[2],
            outer[5] * inv - mean[1] * mean[2],
            outer[2] * inv - mean[2] * mean[2],
        ],
    ];
    let (_, rms) = smallest_eigenvector(covariance);
    ((count as u32, outer, sum), rms)
}

/// Fill support gaps between observed samples. A cell with at least three
/// occupied face neighbours is an interpolation of the observed p-set, not a
/// new observation: its provenance is `Hybrid`.
fn densify(atoms: &mut Vec<SeedAtom>, voxel: f32) {
    let occupied: BTreeMap<[i32; 3], SeedAtom> = atoms
        .iter()
        .map(|atom| {
            (
                [
                    (atom.position[0] / voxel).floor() as i32,
                    (atom.position[1] / voxel).floor() as i32,
                    (atom.position[2] / voxel).floor() as i32,
                ],
                *atom,
            )
        })
        .collect();
    let mut additions: BTreeMap<[i32; 3], SeedAtom> = BTreeMap::new();
    for (key, atom) in &occupied {
        for axis in 0..3 {
            for sign in [-1i32, 1] {
                let mut probe = *key;
                probe[axis] += sign;
                if occupied.contains_key(&probe) || additions.contains_key(&probe) {
                    continue;
                }
                let mut neighbours = Vec::new();
                for face in 0..3 {
                    for direction in [-1i32, 1] {
                        let mut neighbour = probe;
                        neighbour[face] += direction;
                        if let Some(found) = occupied.get(&neighbour) {
                            neighbours.push(*found);
                        }
                    }
                }
                if neighbours.len() < 3 {
                    continue;
                }
                let position = [
                    (probe[0] as f32 + 0.5) * voxel,
                    (probe[1] as f32 + 0.5) * voxel,
                    (probe[2] as f32 + 0.5) * voxel,
                ];
                let mut normal = [0.0f32; 3];
                let mut heat = [0.0f32; 4];
                let mut material_weight: BTreeMap<u16, u32> = BTreeMap::new();
                let mut observations = u16::MAX;
                let mut residual = 0.0f32;
                for neighbour in &neighbours {
                    for axis in 0..3 {
                        normal[axis] += neighbour.plane.normal[axis];
                    }
                    for channel in 0..4 {
                        heat[channel] += neighbour.heat.as_array()[channel];
                    }
                    *material_weight.entry(neighbour.material).or_insert(0) += 1;
                    observations = observations.min(neighbour.observations);
                    residual = residual.max(neighbour.residual);
                }
                let normal = normalize3(normal);
                let count = neighbours.len() as f32;
                let material = material_weight
                    .into_iter()
                    .max_by_key(|entry| entry.1)
                    .map(|entry| entry.0)
                    .unwrap_or(atom.material);
                let plane = if normal == [0.0; 3] {
                    SeedPlane::default()
                } else {
                    let offset = -(normal[0] * position[0]
                        + normal[1] * position[1]
                        + normal[2] * position[2]);
                    match SeedPlane::new(normal, offset, 1.0, 0.0) {
                        Ok(plane) => plane,
                        Err(_) => continue,
                    }
                };
                let Ok(heat) = SeedHeat::new(
                    heat[0] / count,
                    heat[1] / count,
                    heat[2] / count,
                    heat[3] / count,
                ) else {
                    continue;
                };
                additions.insert(
                    probe,
                    SeedAtom {
                        position,
                        plane,
                        distinction: [1.0, 1.0, 0.0, 1.0],
                        heat,
                        scale: 0,
                        material,
                        provenance: Origin::Hybrid,
                        observations: if observations == u16::MAX {
                            1
                        } else {
                            observations
                        },
                        residual,
                    },
                );
            }
        }
    }
    atoms.extend(additions.into_values());
}

fn quantize(color: [f64; 3]) -> u16 {
    let r = (color[0].clamp(0.0, 0.999) * 4.0) as u16;
    let g = (color[1].clamp(0.0, 0.999) * 4.0) as u16;
    let b = (color[2].clamp(0.0, 0.999) * 4.0) as u16;
    r | (g << 2) | (b << 4)
}

fn nearest_material(
    color: [f32; 3],
    bins: &HashMap<u16, u16>,
    kept: &[(u16, [f32; 3], f64)],
) -> u16 {
    let key = quantize([color[0] as f64, color[1] as f64, color[2] as f64]);
    if let Some(material) = bins.get(&key) {
        return *material;
    }
    let mut best = 0u16;
    let mut best_distance = f32::INFINITY;
    for (index, (_, albedo, _)) in kept.iter().enumerate() {
        let distance = (albedo[0] - color[0]).powi(2)
            + (albedo[1] - color[1]).powi(2)
            + (albedo[2] - color[2]).powi(2);
        if distance < best_distance {
            best_distance = distance;
            best = index as u16;
        }
    }
    best
}

fn smallest_eigenvector(mut a: [[f64; 3]; 3]) -> ([f32; 3], f32) {
    let mut v = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    for _ in 0..16 {
        let (p, q) = [(0, 1), (0, 2), (1, 2)]
            .into_iter()
            .max_by(|(a0, a1), (b0, b1)| a[*a0][*a1].abs().total_cmp(&a[*b0][*b1].abs()))
            .unwrap();
        let off = a[p][q];
        if off.abs() < 1.0e-12 {
            break;
        }
        let theta = (a[q][q] - a[p][p]) / (2.0 * off);
        let t = theta.signum() / (theta.abs() + (theta * theta + 1.0).sqrt());
        let c = 1.0 / (t * t + 1.0).sqrt();
        let s = t * c;
        for k in 0..3 {
            let akp = a[k][p];
            let akq = a[k][q];
            a[k][p] = c * akp - s * akq;
            a[k][q] = s * akp + c * akq;
        }
        for k in 0..3 {
            let apk = a[p][k];
            let aqk = a[q][k];
            a[p][k] = c * apk - s * aqk;
            a[q][k] = s * apk + c * aqk;
        }
        for k in 0..3 {
            let vkp = v[k][p];
            let vkq = v[k][q];
            v[k][p] = c * vkp - s * vkq;
            v[k][q] = s * vkp + c * vkq;
        }
    }
    let mut index = 0;
    for axis in 1..3 {
        if a[axis][axis] < a[index][index] {
            index = axis;
        }
    }
    (
        [v[0][index] as f32, v[1][index] as f32, v[2][index] as f32],
        a[index][index].max(0.0).sqrt() as f32,
    )
}

fn normalize3(value: [f32; 3]) -> [f32; 3] {
    let length = (value[0] * value[0] + value[1] * value[1] + value[2] * value[2]).sqrt();
    if !length.is_finite() || length <= 1.0e-9 {
        [0.0; 3]
    } else {
        [value[0] / length, value[1] / length, value[2] / length]
    }
}

fn normalize4(value: [f32; 4]) -> [f32; 4] {
    let length =
        (value[0] * value[0] + value[1] * value[1] + value[2] * value[2] + value[3] * value[3])
            .sqrt();
    if !length.is_finite() || length <= 1.0e-9 {
        [0.0; 4]
    } else {
        [
            value[0] / length,
            value[1] / length,
            value[2] / length,
            value[3] / length,
        ]
    }
}

fn rotor_from_to(a: [f32; 3], b: [f32; 3]) -> [f32; 4] {
    let dot = a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    if dot > 0.999_99 {
        return [0.0, 0.0, 0.0, 1.0];
    }
    if dot < -0.999_99 {
        let axis = if a[0].abs() < 0.9 {
            normalize3([0.0, -a[2], a[1]])
        } else {
            normalize3([-a[2], 0.0, a[0]])
        };
        return [axis[0], axis[1], axis[2], 0.0];
    }
    let cross = [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ];
    normalize4([cross[0], cross[1], cross[2], 1.0 + dot])
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct MotorKey {
    scale: u8,
    tx: i32,
    ty: i32,
    tz: i32,
    qx: i16,
    qy: i16,
    qz: i16,
    qw: i16,
}

impl MotorKey {
    fn new(translation: [f32; 3], rotor: [f32; 4], scale: u8, cell: f32) -> Self {
        let quantum = cell.max(0.05);
        Self {
            scale,
            tx: (translation[0] / quantum).round() as i32,
            ty: (translation[1] / quantum).round() as i32,
            tz: (translation[2] / quantum).round() as i32,
            qx: (rotor[0] * 20.0).round() as i16,
            qy: (rotor[1] * 20.0).round() as i16,
            qz: (rotor[2] * 20.0).round() as i16,
            qw: (rotor[3] * 20.0).round() as i16,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct MotorAccum {
    translation: [f64; 3],
    rotor: [f64; 4],
    weight: f64,
    count: u32,
}

impl MotorAccum {
    fn new() -> Self {
        Self {
            translation: [0.0; 3],
            rotor: [0.0; 4],
            weight: 0.0,
            count: 0,
        }
    }

    fn add(&mut self, translation: [f32; 3], rotor: [f32; 4], weight: f64) {
        for axis in 0..3 {
            self.translation[axis] += translation[axis] as f64;
        }
        for channel in 0..4 {
            self.rotor[channel] += rotor[channel] as f64;
        }
        self.weight += weight;
        self.count += 1;
    }
}


/// Held-out evidence audit. The seed is built from one view phase; the other
/// phase is back-projected with the same sampling law and checked against the
/// seed atoms. Coverage is the fraction of held-out support cells that a
/// scale-0 atom owns; contact sign is the fraction of covered samples whose
/// seed normal faces the held-out camera (`n . ray < 0`).
#[derive(Clone, Copy, Debug, Default)]
pub struct HoldoutAudit {
    pub views: usize,
    pub samples: usize,
    pub cells: usize,
    pub covered_cells: usize,
    pub covered_samples: usize,
    pub sign_agree: usize,
    pub plane_rms: f32,
    /// Held-out cells the seed views could see (inside their observed envelope).
    pub envelope_cells: usize,
    pub covered_envelope_cells: usize,
    /// High-curvature held-out samples: scale-0 atom within 1.5 cells and its
    /// plane error. A uniform (flat-heat) seed can cover the envelope yet put
    /// its fine atoms on flat ground instead of the edges.
    pub detail_samples: usize,
    pub detail_covered: usize,
    pub detail_plane_error: f64,
    /// Observed surface-normal agreement of the nearest fine atom on the
    /// high-curvature samples, `|n_atom . n_observed|`.
    pub detail_normal_sum: f64,
    pub detail_normal_agree: usize,
    pub detail_normal_count: usize,
}

impl HoldoutAudit {
    pub fn coverage(&self) -> f32 {
        if self.cells == 0 {
            0.0
        } else {
            self.covered_cells as f32 / self.cells as f32
        }
    }

    /// Raw held-out cells with no owning seed atom (includes cells outside the
    /// seed's observed envelope, e.g. outlier depth samples).
    pub fn raw_outlier_cells(&self) -> usize {
        self.cells.saturating_sub(self.covered_cells)
    }

    pub fn raw_outlier_fraction(&self) -> f32 {
        if self.cells == 0 {
            0.0
        } else {
            self.raw_outlier_cells() as f32 / self.cells as f32
        }
    }

    /// Raw cells excluded from the envelope coverage gate because they lie
    /// outside the seed views' observed bounds/visibility.
    pub fn envelope_excluded_cells(&self) -> usize {
        self.cells.saturating_sub(self.envelope_cells)
    }

    pub fn envelope_excluded_fraction(&self) -> f32 {
        if self.cells == 0 {
            0.0
        } else {
            self.envelope_excluded_cells() as f32 / self.cells as f32
        }
    }

    pub fn envelope_outlier_cells(&self) -> usize {
        self.envelope_cells
            .saturating_sub(self.covered_envelope_cells)
    }

    /// Coverage of the observed envelope: cells that are also seen by the
    /// seed's own views. A disoccluded cell (only the holdout sees it) is not
    /// a seed miss, so it is excluded from this gate.
    pub fn envelope_coverage(&self) -> f32 {
        if self.envelope_cells == 0 {
            0.0
        } else {
            self.covered_envelope_cells as f32 / self.envelope_cells as f32
        }
    }

    /// Scale-0 coverage of the high-curvature held-out samples.
    pub fn detail_coverage(&self) -> f32 {
        if self.detail_samples == 0 {
            0.0
        } else {
            self.detail_covered as f32 / self.detail_samples as f32
        }
    }

    /// Mean plane distance of the nearest scale-0 atom on those samples.
    pub fn detail_plane_rms(&self) -> f32 {
        if self.detail_covered == 0 {
            0.0
        } else {
            (self.detail_plane_error / self.detail_covered as f64) as f32
        }
    }

    pub fn detail_normal_mean(&self) -> f32 {
        if self.detail_normal_count == 0 {
            0.0
        } else {
            (self.detail_normal_sum / self.detail_normal_count as f64) as f32
        }
    }

    pub fn detail_normal_agreement(&self) -> f32 {
        if self.detail_normal_count == 0 {
            0.0
        } else {
            self.detail_normal_agree as f32 / self.detail_normal_count as f32
        }
    }

    pub fn sign_agreement(&self) -> f32 {
        if self.covered_samples == 0 {
            0.0
        } else {
            self.sign_agree as f32 / self.covered_samples as f32
        }
    }
}

/// World-space observed normal of one held-out depth sample from its forward
/// neighbours. A missing or non-finite neighbour yields `None`; the gate
/// skips it rather than inventing a normal.
fn observed_normal(
    view: &ObservedView,
    depth: &[f32],
    x: u32,
    y: u32,
    forward: [f32; 3],
) -> Option<[f32; 3]> {
    let width = view.width as usize;
    let height = view.height as usize;
    if x as usize + 1 >= width || y as usize + 1 >= height {
        return None;
    }
    let point = |x: u32, y: u32| -> Option<[f32; 3]> {
        let distance = depth[y as usize * width + x as usize];
        if !distance.is_finite() || distance <= 0.0 {
            return None;
        }
        let ray = camera_ray(view, x, y);
        let denominator =
            (ray[0] * forward[0] + ray[1] * forward[1] + ray[2] * forward[2]).max(1.0e-4);
        let t = distance / denominator;
        Some([
            view.position[0] + ray[0] * t,
            view.position[1] + ray[1] * t,
            view.position[2] + ray[2] * t,
        ])
    };
    let p = point(x, y)?;
    let px = point(x + 1, y)?;
    let py = point(x, y + 1)?;
    let e1 = [px[0] - p[0], px[1] - p[1], px[2] - p[2]];
    let e2 = [py[0] - p[0], py[1] - p[1], py[2] - p[2]];
    let n = [
        e1[1] * e2[2] - e1[2] * e2[1],
        e1[2] * e2[0] - e1[0] * e2[2],
        e1[0] * e2[1] - e1[1] * e2[0],
    ];
    let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    if len <= 1.0e-9 {
        return None;
    }
    Some([n[0] / len, n[1] / len, n[2] / len])
}

pub fn audit_holdout(
    bundle: &[u8],
    seed: &ImplicateSeed,
    options: &EnfoldOptions,
    view_mod: usize,
    view_phase: usize,
) -> Result<HoldoutAudit, String> {
    let appearance = rheo_bundle::read_section(bundle, "evidence/appearance")
        .map_err(|error| format!("audit: no evidence/appearance section: {error}"))?;
    let dense = rheo_bundle::read_section(bundle, "evidence/dense")
        .map_err(|error| format!("audit: no evidence/dense section: {error}"))?;
    let mut options = options.clone();
    options.depth_scale = bundle_depth_scale(bundle).unwrap_or(options.depth_scale);
    audit_sections(&appearance, &dense, seed, &options, view_mod, view_phase)
}

pub fn audit_sections(
    appearance: &[u8],
    dense: &[u8],
    seed: &ImplicateSeed,
    options: &EnfoldOptions,
    view_mod: usize,
    view_phase: usize,
) -> Result<HoldoutAudit, String> {
    if view_mod == 0 || view_phase >= view_mod {
        return Err("audit: view phase is outside the modulus".into());
    }
    let views = parse_obsv(appearance)?;
    let mut depths = parse_dnsv(dense)?;
    scale_depth_views(&mut depths, options.depth_scale);
    if options.calibrate {
        calibrate_and_apply(&views, &mut depths);
    }
    let cell = seed.support_cell.max(1.0e-4);
    // The seed is multi-scale: a coarse atom owns a region of `cell * 2^scale`.
    // Bucket at the coarsest cell so a held-out point checks only 27 buckets.
    let bucket = cell * (1u32 << (seed.levels.saturating_sub(1)) as u32) as f32;
    let mut atoms: BTreeMap<[i32; 3], Vec<&SeedAtom>> = BTreeMap::new();
    let mut fine: BTreeMap<[i32; 3], &SeedAtom> = BTreeMap::new();
    for atom in &seed.atoms {
        let key = [
            (atom.position[0] / bucket).floor() as i32,
            (atom.position[1] / bucket).floor() as i32,
            (atom.position[2] / bucket).floor() as i32,
        ];
        atoms.entry(key).or_default().push(atom);
        if atom.scale == 0 {
            let cell_key = [
                (atom.position[0] / cell).floor() as i32,
                (atom.position[1] / cell).floor() as i32,
                (atom.position[2] / cell).floor() as i32,
            ];
            fine.entry(cell_key).or_insert(atom);
        }
    }
    // The seed phase is the other phase of the split; its depth frames define
    // the observed envelope the holdout may legitimately expect covered.
    let seed_phase = (view_phase + view_mod - 1) % view_mod;
    let even: Vec<(&ObservedView, Vec<f32>)> = views
        .iter()
        .enumerate()
        .filter(|(index, _)| index % view_mod == seed_phase)
        .filter_map(|(_, view)| {
            depths
                .get(&view.name)
                .map(|depth| (view, lift_depth(depth, view.width, view.height)))
        })
        .collect();
    let sees = |point: [f32; 3]| -> bool {
        let bounds = seed.bounds;
        if point[0] < bounds.min[0]
            || point[1] < bounds.min[1]
            || point[2] < bounds.min[2]
            || point[0] > bounds.max[0]
            || point[1] > bounds.max[1]
            || point[2] > bounds.max[2]
        {
            return false;
        }
        for (view, depth) in &even {
            let (forward, right, up) = crate::evidence::camera_basis(view);
            let v = [
                point[0] - view.position[0],
                point[1] - view.position[1],
                point[2] - view.position[2],
            ];
            let z = v[0] * forward[0] + v[1] * forward[1] + v[2] * forward[2];
            if z <= options.min_depth || z >= options.max_depth {
                continue;
            }
            let tan_half = (0.5 * view.fov_deg.to_radians()).tan();
            let aspect = view.width as f32 / view.height.max(1) as f32;
            let sx = (v[0] * right[0] + v[1] * right[1] + v[2] * right[2]) / z;
            let sy = (v[0] * up[0] + v[1] * up[1] + v[2] * up[2]) / z;
            let px = ((sx / (tan_half * aspect) + 1.0) * 0.5 * view.width as f32 - 0.5).round();
            let py = ((1.0 - sy / tan_half) * 0.5 * view.height as f32 - 0.5).round();
            if px < 0.0 || py < 0.0 || px >= view.width as f32 || py >= view.height as f32 {
                continue;
            }
            let at = py as usize * view.width as usize + px as usize;
            if (depth[at] - z).abs() <= 0.5 {
                return true;
            }
        }
        false
    };
    let mut report = HoldoutAudit::default();
    let mut cells: BTreeMap<[i32; 3], bool> = BTreeMap::new();
    let mut envelope: BTreeMap<[i32; 3], bool> = BTreeMap::new();
    let mut plane_error = 0.0f64;
    for (view_index, view) in views.iter().enumerate() {
        if view_index % view_mod != view_phase {
            continue;
        }
        let Some(depth) = depths.get(&view.name) else {
            continue;
        };
        report.views += 1;
        let depth = lift_depth(depth, view.width, view.height);
        let width = view.width as usize;
        let height = view.height as usize;
        if view.rgb.len() != width * height {
            continue;
        }
        let (geometry, material, aperture, scale) = heat_channels(view, &depth);
        let mut combined = Vec::with_capacity(width * height);
        for index in 0..width * height {
            combined.push(combination([
                geometry[index],
                material[index],
                aperture[index],
                scale[index],
            ]));
        }
        let mut sorted = combined.clone();
        sorted.sort_unstable_by(f32::total_cmp);
        let threshold = percentile(&sorted, options.quantile);
        let mut geometry_sorted = geometry.clone();
        geometry_sorted.sort_unstable_by(f32::total_cmp);
        let detail_threshold = percentile(&geometry_sorted, 0.90);
        let (forward, _, _) = crate::evidence::camera_basis(view);
        for y in (0..height).step_by(options.stride) {
            for x in (0..width).step_by(options.stride) {
                let index = y * width + x;
                let hot = combined[index] >= threshold;
                let coverage = x % (options.stride * 2) == 0 && y % (options.stride * 2) == 0;
                if !hot && !coverage {
                    continue;
                }
                let distance = depth[index];
                if !distance.is_finite()
                    || distance <= options.min_depth
                    || distance >= options.max_depth
                {
                    continue;
                }
                let ray = camera_ray(view, x as u32, y as u32);
                let denominator =
                    (ray[0] * forward[0] + ray[1] * forward[1] + ray[2] * forward[2]).max(1.0e-4);
                let t = distance / denominator;
                let point = [
                    view.position[0] + ray[0] * t,
                    view.position[1] + ray[1] * t,
                    view.position[2] + ray[2] * t,
                ];
                if point.iter().any(|value| !value.is_finite()) {
                    continue;
                }
                report.samples += 1;
                let key = [
                    (point[0] / cell).floor() as i32,
                    (point[1] / cell).floor() as i32,
                    (point[2] / cell).floor() as i32,
                ];
                let bucket_key = [
                    (point[0] / bucket).floor() as i32,
                    (point[1] / bucket).floor() as i32,
                    (point[2] / bucket).floor() as i32,
                ];
                let mut atom: Option<&SeedAtom> = None;
                let mut best = f32::INFINITY;
                let mut best_scale = u8::MAX;
                for dz in -1..=1 {
                    for dy in -1..=1 {
                        for dx in -1..=1 {
                            let Some(list) = atoms.get(&[
                                bucket_key[0] + dx,
                                bucket_key[1] + dy,
                                bucket_key[2] + dz,
                            ]) else {
                                continue;
                            };
                            for candidate in list {
                                let reach = cell * (1u32 << candidate.scale) as f32;
                                let distance = ((candidate.position[0] - point[0]).powi(2)
                                    + (candidate.position[1] - point[1]).powi(2)
                                    + (candidate.position[2] - point[2]).powi(2))
                                .sqrt();
                                let ratio = distance / (reach * 1.1);
                                if ratio <= 1.0 && ratio < best {
                                    best = ratio;
                                    best_scale = candidate.scale;
                                    atom = Some(candidate);
                                }
                            }
                        }
                    }
                }
                let covered = atom.is_some();
                cells
                    .entry(key)
                    .and_modify(|seen| *seen |= covered)
                    .or_insert(covered);
                if sees(point) {
                    envelope
                        .entry(key)
                        .and_modify(|seen| *seen |= covered)
                        .or_insert(covered);
                }
                if geometry[index] >= detail_threshold {
                    report.detail_samples += 1;
                    let mut nearest: Option<(f32, &SeedAtom)> = None;
                    for dz in -1..=1 {
                        for dy in -1..=1 {
                            for dx in -1..=1 {
                                let Some(candidate) =
                                    fine.get(&[key[0] + dx, key[1] + dy, key[2] + dz])
                                else {
                                    continue;
                                };
                                let distance = ((candidate.position[0] - point[0]).powi(2)
                                    + (candidate.position[1] - point[1]).powi(2)
                                    + (candidate.position[2] - point[2]).powi(2))
                                .sqrt();
                                if distance <= cell * 1.0
                                    && nearest.is_none_or(|(best, _)| distance < best)
                                {
                                    nearest = Some((distance, candidate));
                                }
                            }
                        }
                    }
                    if let Some((_, atom)) = nearest {
                        report.detail_covered += 1;
                        let n = atom.plane.normal;
                        report.detail_plane_error += (n[0] * point[0]
                            + n[1] * point[1]
                            + n[2] * point[2]
                            + atom.plane.offset)
                            .abs() as f64;
                        if let Some(observed) = observed_normal(view, &depth, x as u32, y as u32, forward) {
                            let agreement = (n[0] * observed[0]
                                + n[1] * observed[1]
                                + n[2] * observed[2])
                                .abs();
                            report.detail_normal_sum += agreement as f64;
                            report.detail_normal_count += 1;
                            if agreement >= 0.8 {
                                report.detail_normal_agree += 1;
                            }
                        }
                    }
                }
                if let Some(atom) = atom {
                    report.covered_samples += 1;
                    let n = atom.plane.normal;
                    if n[0] * ray[0] + n[1] * ray[1] + n[2] * ray[2] < 0.0 {
                        report.sign_agree += 1;
                    }
                    plane_error += (n[0] * point[0]
                        + n[1] * point[1]
                        + n[2] * point[2]
                        + atom.plane.offset)
                        .abs() as f64;
                }
            }
        }
    }
    report.cells = cells.len();
    report.covered_cells = cells.values().filter(|covered| **covered).count();
    report.envelope_cells = envelope.len();
    report.covered_envelope_cells = envelope.values().filter(|covered| **covered).count();
    report.plane_rms = if report.covered_samples == 0 {
        0.0
    } else {
        (plane_error / report.covered_samples as f64) as f32
    };
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::evidence::encode_png;

    fn synthetic_sections() -> (Vec<u8>, Vec<u8>) {
        let width = 8u32;
        let height = 8u32;
        let mut rgb = Vec::with_capacity((width * height * 3) as usize);
        for y in 0..height {
            for x in 0..width {
                rgb.push((x * 30) as u8);
                rgb.push((y * 30) as u8);
                rgb.push(90);
            }
        }
        let png = encode_png(&rgb, width, height).unwrap();
        let mut obsv = Vec::new();
        obsv.extend_from_slice(b"OBSV");
        obsv.extend_from_slice(&2u32.to_le_bytes());
        for name in ["v00", "v01"] {
            for value in [0.0f32, 1.5, 0.0, 0.0, 0.0, 64.0, 0.0] {
                obsv.extend_from_slice(&value.to_le_bytes());
            }
            obsv.extend_from_slice(&(name.len() as u32).to_le_bytes());
            obsv.extend_from_slice(name.as_bytes());
            obsv.extend_from_slice(&width.to_le_bytes());
            obsv.extend_from_slice(&height.to_le_bytes());
            obsv.extend_from_slice(&(png.len() as u32).to_le_bytes());
            obsv.extend_from_slice(&png);
        }
        let mut dnsv = Vec::new();
        dnsv.extend_from_slice(b"DNSV");
        dnsv.extend_from_slice(&2u32.to_le_bytes());
        for name in ["v00", "v01"] {
            dnsv.extend_from_slice(&(name.len() as u32).to_le_bytes());
            dnsv.extend_from_slice(name.as_bytes());
            dnsv.extend_from_slice(&width.to_le_bytes());
            dnsv.extend_from_slice(&height.to_le_bytes());
            for _ in 0..width * height {
                dnsv.extend_from_slice(&2.0f32.to_le_bytes());
            }
        }
        (obsv, dnsv)
    }

    fn options() -> EnfoldOptions {
        EnfoldOptions {
            voxel: 0.5,
            stride: 1,
            quantile: 0.0,
            levels: 3,
            max_atoms: 4096,
            max_motors: 64,
            min_observations: 1,
            min_depth: 0.3,
            max_depth: 20.0,
            motor_radius: 8.0,
            densify_passes: 1,
            view_mod: 1,
            view_phase: 0,
            flat_heat: false,
            depth_scale: 1.0,
            calibrate: true,
            contact_field: true,
        }
    }

    #[test]
    fn synthetic_evidence_enfolds() {
        let (obsv, dnsv) = synthetic_sections();
        let seed = enfold_sections(&obsv, &dnsv, &options()).unwrap();
        assert!(!seed.atoms.is_empty());
        assert!(!seed.materials.is_empty());
        assert!(seed.stats().observed_atoms > 0);
        let bytes = seed.encode().unwrap();
        let decoded = ImplicateSeed::decode(&bytes).unwrap();
        assert_eq!(seed, decoded);
    }

    #[test]
    fn single_view_2d_capture_enfolds_with_default_observation_minimum() {
        let (obsv, dnsv) = synthetic_sections();
        let mut opts = options();
        opts.min_observations = 2;
        opts.view_mod = 2;
        opts.view_phase = 0;
        let seed = enfold_sections(&obsv, &dnsv, &opts).unwrap();
        assert!(!seed.atoms.is_empty(), "single selected view must enfold");
        assert!(seed.atoms.iter().all(|a| a.observations >= 1));
    }

    #[test]
    fn holdout_filter_uses_one_phase_and_audits_the_other() {
        let (obsv, dnsv) = synthetic_sections();
        let mut split = options();
        split.view_mod = 2;
        split.view_phase = 0;
        let seed = enfold_sections(&obsv, &dnsv, &split).unwrap();
        let report = audit_sections(&obsv, &dnsv, &seed, &split, 2, 1).unwrap();
        assert_eq!(report.views, 1);
        assert!(report.coverage() > 0.9, "coverage {}", report.coverage());
        assert!(
            report.sign_agreement() > 0.99,
            "sign {}",
            report.sign_agreement()
        );
        assert_eq!(report.raw_outlier_cells(), report.cells - report.covered_cells);
        assert_eq!(
            report.envelope_excluded_cells(),
            report.cells - report.envelope_cells
        );
        assert_eq!(
            report.envelope_outlier_cells(),
            report.envelope_cells - report.covered_envelope_cells
        );
        assert!((report.raw_outlier_fraction() + report.coverage() - 1.0).abs() < 1.0e-6);
        assert!((report.envelope_excluded_fraction() - report.envelope_excluded_cells() as f32 / report.cells.max(1) as f32).abs() < 1.0e-6);
    }

    #[test]
    fn enfoldment_is_deterministic() {
        let (obsv, dnsv) = synthetic_sections();
        let a = enfold_sections(&obsv, &dnsv, &options()).unwrap();
        let b = enfold_sections(&obsv, &dnsv, &options()).unwrap();
        assert_eq!(a.encode().unwrap(), b.encode().unwrap());
    }

    #[test]
    fn missing_dense_view_is_rejected() {
        let (obsv, _) = synthetic_sections();
        let mut empty = Vec::new();
        empty.extend_from_slice(b"DNSV");
        empty.extend_from_slice(&0u32.to_le_bytes());
        assert!(enfold_sections(&obsv, &empty, &options()).is_err());
    }

    #[test]
    fn bad_quantile_is_rejected() {
        let (obsv, dnsv) = synthetic_sections();
        let mut bad = options();
        bad.quantile = 1.5;
        assert!(enfold_sections(&obsv, &dnsv, &bad).is_err());
    }

    #[test]
    fn rotor_maps_one_normal_to_the_other() {
        let a = [0.0, 1.0, 0.0];
        let b = [1.0, 0.0, 0.0];
        let rotor = rotor_from_to(a, b);
        let motor = SeedMotor::new([0.0; 3], rotor, 1.0, 1).unwrap();
        let mapped = motor.rotate(a);
        assert!((mapped[0] - b[0]).abs() < 1.0e-5);
        assert!((mapped[1] - b[1]).abs() < 1.0e-5);
        assert!((mapped[2] - b[2]).abs() < 1.0e-5);
    }
}
