//! B4 moment agreement gate.
//!
//! Builds a deterministic small Holon support fixture from an `ImplicateSeed`
//! (the fixed Wolf/Q2 fixtures are the observed seeds themselves), runs the
//! same-support CPU reference `flux_cascade`, and measures each registered
//! analytic moment's spatial error, energy bias and cost against it. A moment
//! either agrees within its declared tolerance or is explicitly retained as a
//! labelled analytic closure; the gate never deletes useful visual code.

use std::collections::VecDeque;
use std::time::Instant;

use serde::{Deserialize, Serialize};

use crate::gi::{direct_radiance, flicker, PointLight, Probe};
use crate::holon::{
    HolonComplex, HolonPlane, HolonPack, HolonRegion, HolonSupport,
};
use crate::implicate::ImplicateSeed;
use crate::reference_flux::{flux_cascade, holon_occluders, ReferenceFlux};
use crate::transport_moment::{
    transport_moment_registry, AerialHazeClosure, MaterialClosure,
    TransportMomentKind,
};

/// Fixture support resolution per axis (fixed; the seed bounds set the cell
/// size, so Wolf/Q2 fixtures keep the same topology across runs).
pub const FIXTURE_DIMS: usize = 24;
/// Probe and fixture light counts (fixed for deterministic gates).
/// Probe lattice dimensions (cols, rows); the probe grid forms the fixture's
/// 2D image for image-space diff measurements.
pub const FIXTURE_IMAGE_DIMS: [usize; 2] = [4, 3];
pub const FIXTURE_PROBES: usize = FIXTURE_IMAGE_DIMS[0] * FIXTURE_IMAGE_DIMS[1];
pub const FIXTURE_LIGHTS: usize = 2;
pub const TEMPORAL_SAMPLES: usize = 4;
pub const TEMPORAL_TOLERANCE: f32 = 0.15;
/// Full-resolution CPU fixture image dimensions for the image-diff gate.
pub const FULL_IMAGE_DIMS: [usize; 2] = [96, 54];

/// Per-moment spatial tolerance (relative MAE against the reference flux).
pub const CONTACT_AO_TOLERANCE: f32 = 0.35;
pub const AERIAL_HAZE_TOLERANCE: f32 = 0.35;
pub const MATERIAL_FORM_TOLERANCE: f32 = 0.35;
pub const SKY_AMBIENT_TOLERANCE: f32 = 0.35;
pub const LUMINAIRE_FLUX_TOLERANCE: f32 = 0.30;

/// Declared temporal-stability tolerance for each registered analytic moment.
pub fn moment_temporal_tolerance(_kind: TransportMomentKind) -> f32 {
    TEMPORAL_TOLERANCE
}

/// Declared tolerance for each registered analytic moment.
pub fn moment_tolerance(kind: TransportMomentKind) -> f32 {
    match kind {
        TransportMomentKind::ContactAo => CONTACT_AO_TOLERANCE,
        TransportMomentKind::AerialHaze => AERIAL_HAZE_TOLERANCE,
        TransportMomentKind::MaterialFormReflectance => MATERIAL_FORM_TOLERANCE,
        TransportMomentKind::SkyAmbient => SKY_AMBIENT_TOLERANCE,
        TransportMomentKind::LuminaireFlux => LUMINAIRE_FLUX_TOLERANCE,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgreementVerdict {
    Agrees,
    RetainAnalytic,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MomentAgreement {
    pub kind: TransportMomentKind,
    pub tolerance: f32,
    /// Relative MAE of analytic vs reference fields over fixture probes.
    pub error: f32,
    /// Maximum relative probe-image difference (image-space diff).
    pub image_max_error: f32,
    /// Full-resolution raycast image relative MAE against the reference field.
    pub full_image_mae: f32,
    /// Full-resolution raycast image max relative pixel difference.
    pub full_image_max_error: f32,
    /// Relative mean energy bias `(mean_analytic - mean_reference) / scale`.
    pub energy_bias: f32,
    /// Temporal drift of the analytic/reference energy ratio over time samples.
    pub temporal_error: f32,
    pub temporal_tolerance: f32,
    pub analytic_ms_p50: f32,
    pub analytic_ms_p95: f32,
    pub reference_ms_p50: f32,
    pub reference_ms_p95: f32,
    pub verdict: AgreementVerdict,
    pub comparator: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FixtureAgreement {
    pub fixture: String,
    pub image_dims: [usize; 2],
    pub full_image_dims: [usize; 2],
    pub full_image_hits: usize,
    pub probes: usize,
    pub lights: usize,
    pub regions: u32,
    pub occluders: usize,
    pub reference_samples: Vec<ReferenceFlux>,
    pub moments: Vec<MomentAgreement>,
}

impl FixtureAgreement {
    /// A fixture gate can pass with retained analytic moments; it fails if
    /// the measurement itself is incomplete, non-finite or inconsistent.
    pub fn validate(&self) -> Result<(), String> {
        if self.probes == 0 || self.lights == 0 || self.probes != self.reference_samples.len() {
            return Err("agreement fixture measurement is incomplete".into());
        }
        if self.image_dims[0] * self.image_dims[1] != self.probes {
            return Err("agreement probe image dims do not match probes".into());
        }
        if self.full_image_dims[0] * self.full_image_dims[1] == 0
            || self.full_image_hits == 0
            || self.full_image_hits > self.full_image_dims[0] * self.full_image_dims[1]
        {
            return Err("agreement full-resolution image measurement is invalid".into());
        }
        let registry = transport_moment_registry();
        for kind in registry.iter().map(|moment| moment.kind) {
            let count = self.moments.iter().filter(|m| m.kind == kind).count();
            if count != 1 {
                return Err(format!(
                    "agreement gate expected one record for {kind:?}, found {count}"
                ));
            }
        }
        for moment in &self.moments {
            if !moment.tolerance.is_finite() || moment.tolerance <= 0.0 {
                return Err(format!("moment {:?} has invalid tolerance", moment.kind));
            }
            if !moment.error.is_finite()
                || moment.error < 0.0
                || !moment.image_max_error.is_finite()
                || moment.image_max_error < 0.0
                || !moment.full_image_mae.is_finite()
                || moment.full_image_mae < 0.0
                || !moment.full_image_max_error.is_finite()
                || moment.full_image_max_error < 0.0
                || !moment.energy_bias.is_finite()
                || !moment.temporal_error.is_finite()
                || moment.temporal_error < 0.0
                || !moment.temporal_tolerance.is_finite()
                || moment.temporal_tolerance <= 0.0
            {
                return Err(format!("moment {:?} has invalid error/bias/temporal", moment.kind));
            }
            for value in [
                moment.analytic_ms_p50,
                moment.analytic_ms_p95,
                moment.reference_ms_p50,
                moment.reference_ms_p95,
            ] {
                if !value.is_finite() || value < 0.0 {
                    return Err(format!("moment {:?} has invalid timing", moment.kind));
                }
            }
            let expected = if moment.error <= moment.tolerance
                && moment.temporal_error <= moment.temporal_tolerance
            {
                AgreementVerdict::Agrees
            } else {
                AgreementVerdict::RetainAnalytic
            };
            if moment.verdict != expected {
                return Err(format!("moment {:?} verdict disagrees with tolerance", moment.kind));
            }
        }
        Ok(())
    }
}

fn percentile(sorted: &[f32], fraction: f32) -> f32 {
    if sorted.is_empty() {
        return 0.0;
    }
    let index = ((sorted.len() - 1) as f32 * fraction.clamp(0.0, 1.0))
        .round() as usize;
    sorted[index.min(sorted.len() - 1)]
}

fn timing_stats(mut samples: Vec<f32>) -> (f32, f32) {
    samples.sort_by(f32::total_cmp);
    (percentile(&samples, 0.50), percentile(&samples, 0.95))
}

fn cell_center(origin: [f32; 3], dims: [usize; 3], cell: f32, linear: usize) -> [f32; 3] {
    let x = linear % dims[0];
    let y = (linear / dims[0]) % dims[1];
    let z = linear / (dims[0] * dims[1]);
    [
        origin[0] + (x as f32 + 0.5) * cell,
        origin[1] + (y as f32 + 0.5) * cell,
        origin[2] + (z as f32 + 0.5) * cell,
    ]
}

/// Build the deterministic same-support fixture for one seed.
///
/// Observed seed atoms are projected into a fixed `24^3` Holon support;
/// boundary regions with transmission < 0.5 are opaque occluders. Probes and
/// lights live on the centers of free cells of that same support.
pub fn build_fixture(
    name: &str,
    seed: &ImplicateSeed,
) -> Result<(String, HolonPack, Vec<Probe>, Vec<PointLight>), String> {
    let bounds = seed.bounds;
    let size = bounds.size();
    let extent = size[0].max(size[1]).max(size[2]).max(seed.support_cell * 2.0);
    let cell = extent / FIXTURE_DIMS as f32;
    let dims = [FIXTURE_DIMS; 3];
    let origin = bounds.min;
    let support = HolonSupport::new(dims, origin, cell)?;
    let mut complex = HolonComplex::new(support);
    for atom in &seed.atoms {
        if atom.plane.is_free_space() || atom.plane.normal == [0.0; 3] {
            continue;
        }
        let offset = atom.plane.offset
            + atom.plane.normal[0] * origin[0]
            + atom.plane.normal[1] * origin[1]
            + atom.plane.normal[2] * origin[2];
        let Some(plane) = HolonPlane::new(
            atom.plane.normal,
            offset,
            atom.plane.aperture,
            atom.plane.transmission,
        ) else {
            continue;
        };
        let region = HolonRegion::from_planes(&[plane], atom.material as u32, atom.provenance)?;
        let mut c = [0i32; 3];
        for axis in 0..3 {
            let index = ((atom.position[axis] - origin[axis]) / cell).floor() as i32;
            c[axis] = index.clamp(0, dims[axis] as i32 - 1);
        }
        complex.insert(c, region)?;
    }
    let pack = complex.pack();
    // Choose interior free cells for probes, deterministically spread across z.
    let mut free_interior = Vec::new();
    let dims_u = [dims[0] as usize, dims[1] as usize, dims[2] as usize];
    for z in 2..dims_u[2].saturating_sub(2) {
        for y in 2..dims_u[1].saturating_sub(2) {
            for x in 2..dims_u[0].saturating_sub(2) {
                let linear = (z * dims_u[1] + y) * dims_u[0] + x;
                if pack.index.get(linear).copied().unwrap_or(1) == 0 {
                    free_interior.push(linear);
                }
            }
        }
    }
    if free_interior.is_empty() {
        return Err(format!("fixture {name}: no free interior cells for probes"));
    }
    let albedo = MaterialClosure::from_seed(seed).material_luma.clamp(0.05, 0.95);
    let center = [
        origin[0] + 0.5 * extent,
        origin[1] + 0.5 * extent,
        origin[2] + 0.5 * extent,
    ];
    // Build a deterministic 4x3 probe lattice: each image cell picks the
    // nearest unused free interior cell center to its target point. The
    // ordered probes are also the fixture's 2D image for image-space diff.
    let mut free_cells: Vec<([f32; 3], usize)> = free_interior
        .iter()
        .map(|linear| (cell_center(origin, dims, cell, *linear), *linear))
        .collect();
    let mut probes = Vec::with_capacity(FIXTURE_PROBES);
    let img_cols = FIXTURE_IMAGE_DIMS[0];
    let img_rows = FIXTURE_IMAGE_DIMS[1];
    for row in 0..img_rows {
        for col in 0..img_cols {
            let target = [
                origin[0] + (col as f32 + 0.5) / img_cols as f32 * extent,
                center[1],
                origin[2] + (row as f32 + 0.5) / img_rows as f32 * extent,
            ];
            let mut best = 0usize;
            let mut best_d2 = f32::INFINITY;
            for (index, (position, _)) in free_cells.iter().enumerate() {
                let dx = position[0] - target[0];
                let dy = position[1] - target[1];
                let dz = position[2] - target[2];
                let d2 = dx * dx + dy * dy + dz * dz;
                if d2 < best_d2 {
                    best_d2 = d2;
                    best = index;
                }
            }
            let (position, _) = free_cells.swap_remove(best);
            // Interior probes face the fixture center so probes exchange bounce
            // (all-up normals would make a one-bounce coupling identically zero).
            let offset = [
                center[0] - position[0],
                center[1] - position[1],
                center[2] - position[2],
            ];
            let length = (offset[0] * offset[0] + offset[1] * offset[1] + offset[2] * offset[2]).sqrt();
            let normal = if length > 1.0e-6 {
                [offset[0] / length, offset[1] / length, offset[2] / length]
            } else {
                [0.0, 1.0, 0.0]
            };
            probes.push(Probe {
                position,
                normal,
                area: cell * cell,
                albedo,
            });
        }
    }
    // Highest free cells give deterministic luminaire positions.
    let mut free_sorted = Vec::new();
    for z in 0..dims_u[2] {
        for y in 0..dims_u[1] {
            for x in 0..dims_u[0] {
                let linear = (z * dims_u[1] + y) * dims_u[0] + x;
                if pack.index.get(linear).copied().unwrap_or(1) == 0 {
                    free_sorted.push((y, linear));
                }
            }
        }
    }
    free_sorted.sort_unstable_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    let material = MaterialClosure::from_seed(seed);
    let mut lights = Vec::with_capacity(FIXTURE_LIGHTS);
    for sample in 0..FIXTURE_LIGHTS {
        let (_, linear) = free_sorted[(sample * free_sorted.len() / FIXTURE_LIGHTS)
            .min(free_sorted.len() - 1)];
        lights.push(PointLight {
            position: cell_center(origin, dims, cell, linear),
            intensity: 200.0 * material.lamp_radiance,
            range: extent * 4.0,
        });
    }
    Ok((name.to_string(), pack, probes, lights))
}

fn relative_error(analytic: &[f32], reference: &[f32]) -> (f32, f32) {
    if analytic.is_empty() || analytic.len() != reference.len() {
        return (f32::INFINITY, 0.0);
    }
    let reference_mean = reference.iter().sum::<f32>() / reference.len() as f32;
    let analytic_mean = analytic.iter().sum::<f32>() / analytic.len() as f32;
    let scale = reference_mean.abs().max(0.05);
    let mae = analytic
        .iter()
        .zip(reference)
        .map(|(a, r)| (a - r).abs())
        .sum::<f32>()
        / analytic.len() as f32;
    (mae / scale, (analytic_mean - reference_mean) / scale)
}

fn nearest_boundary_distance(pack: &HolonPack, position: [f32; 3]) -> f32 {
    let cell = pack.support_cell.max(1.0e-6);
    let dims = pack.dims;
    let mut best = f32::INFINITY;
    for region in 0..pack.region_count as usize {
        let header = region * crate::holon::HOLON_HEADER_BYTES;
        let plane_count = u32::from_le_bytes(
            pack.headers[header + 32..header + 36]
                .try_into()
                .unwrap_or([0; 4]),
        );
        if plane_count == 0 {
            continue;
        }
        let cell_bytes = region * crate::holon::HOLON_CELL_BYTES;
        let cx = i32::from_le_bytes(
            pack.cells[cell_bytes..cell_bytes + 4].try_into().unwrap_or([0; 4]),
        );
        let cy = i32::from_le_bytes(
            pack.cells[cell_bytes + 4..cell_bytes + 8].try_into().unwrap_or([0; 4]),
        );
        let cz = i32::from_le_bytes(
            pack.cells[cell_bytes + 8..cell_bytes + 12].try_into().unwrap_or([0; 4]),
        );
        if cx < 0 || cy < 0 || cz < 0 {
            continue;
        }
        let min = [
            pack.support_origin[0] + cx as f32 * cell,
            pack.support_origin[1] + cy as f32 * cell,
            pack.support_origin[2] + cz as f32 * cell,
        ];
        let max = [min[0] + cell, min[1] + cell, min[2] + cell];
        let mut dist2 = 0.0f32;
        for axis in 0..3 {
            if position[axis] < min[axis] {
                let d = min[axis] - position[axis];
                dist2 += d * d;
            } else if position[axis] > max[axis] {
                let d = position[axis] - max[axis];
                dist2 += d * d;
            }
        }
        if dist2 < best {
            best = dist2;
        }
    }
    if best.is_finite() {
        best.sqrt()
    } else {
        // No boundary: far from any seam.
        dims[0].max(dims[1]).max(dims[2]) as f32 * cell
    }
}

fn opaque_mask(pack: &HolonPack) -> Vec<u8> {
    let dims = pack.dims;
    let linear_count = dims[0] as usize * dims[1] as usize * dims[2] as usize;
    let mut mask = vec![0u8; linear_count];
    let regions = pack.region_count as usize;
    if pack.cells.len() < regions * crate::holon::HOLON_CELL_BYTES
        || pack.headers.len() < regions * crate::holon::HOLON_HEADER_BYTES
    {
        return mask;
    }
    for region in 0..regions {
        let header = region * crate::holon::HOLON_HEADER_BYTES;
        let plane_count = u32::from_le_bytes(
            pack.headers[header + 32..header + 36]
                .try_into()
                .unwrap_or([0; 4]),
        );
        if plane_count == 0 {
            continue;
        }
        let plane_offset = u32::from_le_bytes(
            pack.headers[header + 52..header + 56]
                .try_into()
                .unwrap_or([0; 4]),
        ) as usize;
        let mut opaque = false;
        for plane in 0..plane_count as usize {
            let offset = (plane_offset + plane) * crate::holon::HOLON_PLANE_BYTES;
            let transmission = f32::from_le_bytes(
                pack.planes[offset + 20..offset + 24]
                    .try_into()
                    .unwrap_or([0; 4]),
            );
            if transmission.is_finite() && transmission < 0.5 {
                opaque = true;
                break;
            }
        }
        if !opaque {
            continue;
        }
        let cell_bytes = region * crate::holon::HOLON_CELL_BYTES;
        let cx = i32::from_le_bytes(
            pack.cells[cell_bytes..cell_bytes + 4]
                .try_into()
                .unwrap_or([0; 4]),
        );
        let cy = i32::from_le_bytes(
            pack.cells[cell_bytes + 4..cell_bytes + 8]
                .try_into()
                .unwrap_or([0; 4]),
        );
        let cz = i32::from_le_bytes(
            pack.cells[cell_bytes + 8..cell_bytes + 12]
                .try_into()
                .unwrap_or([0; 4]),
        );
        if cx < 0
            || cy < 0
            || cz < 0
            || cx as u32 >= dims[0]
            || cy as u32 >= dims[1]
            || cz as u32 >= dims[2]
        {
            continue;
        }
        let linear = (cz as usize * dims[1] as usize + cy as usize) * dims[0] as usize
            + cx as usize;
        mask[linear] = 1;
    }
    mask
}

fn cell_distance_field(pack: &HolonPack, opaque: &[u8]) -> Vec<f32> {
    let dims = [
        pack.dims[0] as usize,
        pack.dims[1] as usize,
        pack.dims[2] as usize,
    ];
    let mut dist = vec![u32::MAX; opaque.len()];
    let mut queue = VecDeque::new();
    for (index, value) in opaque.iter().enumerate() {
        if *value != 0 {
            dist[index] = 0;
            queue.push_back(index);
        }
    }
    while let Some(index) = queue.pop_front() {
        let next = dist[index].saturating_add(1);
        let x = index % dims[0];
        let y = (index / dims[0]) % dims[1];
        let z = index / (dims[0] * dims[1]);
        for (dx, dy, dz) in [
            (-1i32, 0i32, 0i32),
            (1, 0, 0),
            (0, -1, 0),
            (0, 1, 0),
            (0, 0, -1),
            (0, 0, 1),
        ] {
            let nx = x as i32 + dx;
            let ny = y as i32 + dy;
            let nz = z as i32 + dz;
            if nx < 0 || ny < 0 || nz < 0 || nx >= dims[0] as i32 || ny >= dims[1] as i32 || nz >= dims[2] as i32 {
                continue;
            }
            let neighbor = (nz as usize * dims[1] + ny as usize) * dims[0] + nx as usize;
            if next < dist[neighbor] {
                dist[neighbor] = next;
                queue.push_back(neighbor);
            }
        }
    }
    let cell = pack.support_cell.max(1.0e-6);
    dist.into_iter()
        .map(|steps| {
            if steps == u32::MAX {
                cell * dims[0].max(dims[1]).max(dims[2]) as f32
            } else {
                steps as f32 * cell
            }
        })
        .collect()
}

fn ray_box(
    origin: [f32; 3],
    direction: [f32; 3],
    min: [f32; 3],
    max: [f32; 3],
) -> Option<(f32, [f32; 3])> {
    let mut near = -f32::INFINITY;
    let mut far = f32::INFINITY;
    let mut axis = 0usize;
    for a in 0..3 {
        if direction[a].abs() <= 1.0e-9 {
            if origin[a] < min[a] || origin[a] > max[a] {
                return None;
            }
            continue;
        }
        let inv = 1.0 / direction[a];
        let mut t0 = (min[a] - origin[a]) * inv;
        let mut t1 = (max[a] - origin[a]) * inv;
        if t0 > t1 {
            std::mem::swap(&mut t0, &mut t1);
        }
        if t0 > near {
            near = t0;
            axis = a;
        }
        far = far.min(t1);
        if near > far {
            return None;
        }
    }
    if far < 0.0 {
        return None;
    }
    let t = near.max(0.0);
    let mut normal = [0.0; 3];
    normal[axis] = -direction[axis].signum();
    Some((t, normal))
}

/// DDA through the packed support grid; returns first opaque cell hit, its
/// point, normal, linear cell index and path distance.
fn trace_support_hit(
    pack: &HolonPack,
    opaque: &[u8],
    origin: [f32; 3],
    direction: [f32; 3],
    tmax: f32,
) -> Option<(f32, [f32; 3], [f32; 3], usize)> {
    let cell = pack.support_cell.max(1.0e-6);
    let dims = [
        pack.dims[0] as i32,
        pack.dims[1] as i32,
        pack.dims[2] as i32,
    ];
    let min_bound = pack.support_origin;
    let max_bound = [
        min_bound[0] + dims[0] as f32 * cell,
        min_bound[1] + dims[1] as f32 * cell,
        min_bound[2] + dims[2] as f32 * cell,
    ];
    let mut t_enter = 0.0f32;
    let mut t_exit = tmax;
    for axis in 0..3 {
        if direction[axis].abs() <= 1.0e-9 {
            if origin[axis] < min_bound[axis] || origin[axis] > max_bound[axis] {
                return None;
            }
        } else {
            let inv = 1.0 / direction[axis];
            let mut a = (min_bound[axis] - origin[axis]) * inv;
            let mut b = (max_bound[axis] - origin[axis]) * inv;
            if a > b {
                std::mem::swap(&mut a, &mut b);
            }
            t_enter = t_enter.max(a);
            t_exit = t_exit.min(b);
            if t_enter > t_exit {
                return None;
            }
        }
    }
    let start_p = [
        origin[0] + direction[0] * (t_enter + 1.0e-4),
        origin[1] + direction[1] * (t_enter + 1.0e-4),
        origin[2] + direction[2] * (t_enter + 1.0e-4),
    ];
    let mut c = [0i32; 3];
    for axis in 0..3 {
        c[axis] = (((start_p[axis] - min_bound[axis]) / cell).floor() as i32)
            .clamp(0, dims[axis] - 1);
    }
    let mut step = [0i32; 3];
    let mut t_max = [f32::INFINITY; 3];
    let mut t_delta = [f32::INFINITY; 3];
    for axis in 0..3 {
        if direction[axis].abs() <= 1.0e-9 {
            continue;
        }
        step[axis] = if direction[axis] > 0.0 { 1 } else { -1 };
        let next_boundary = min_bound[axis]
            + (c[axis] + if step[axis] > 0 { 1 } else { 0 }) as f32 * cell;
        t_max[axis] = (next_boundary - origin[axis]) / direction[axis];
        t_delta[axis] = (cell / direction[axis]).abs();
    }
    let mut t_current = t_enter + 1.0e-4;
    for _ in 0..(dims[0] as usize + dims[1] as usize + dims[2] as usize + 4) {
        let linear = (c[2] as usize * dims[1] as usize + c[1] as usize) * dims[0] as usize
            + c[0] as usize;
        if opaque.get(linear).copied().unwrap_or(0) != 0 {
            let cell_min = [
                min_bound[0] + c[0] as f32 * cell,
                min_bound[1] + c[1] as f32 * cell,
                min_bound[2] + c[2] as f32 * cell,
            ];
            let cell_max = [
                cell_min[0] + cell,
                cell_min[1] + cell,
                cell_min[2] + cell,
            ];
            let (t_hit, normal) = ray_box(origin, direction, cell_min, cell_max)?;
            let t_hit = t_hit.max(t_current);
            if t_hit > t_exit {
                return None;
            }
            let p = [
                origin[0] + direction[0] * t_hit,
                origin[1] + direction[1] * t_hit,
                origin[2] + direction[2] * t_hit,
            ];
            return Some((t_hit, p, normal, linear));
        }
        let axis = if t_max[0] <= t_max[1] && t_max[0] <= t_max[2] {
            0
        } else if t_max[1] <= t_max[2] {
            1
        } else {
            2
        };
        if !t_max[axis].is_finite() {
            return None;
        }
        t_current = t_max[axis];
        if t_current > t_exit {
            return None;
        }
        c[axis] += step[axis];
        if c[axis] < 0 || c[axis] >= dims[axis] {
            return None;
        }
        t_max[axis] += t_delta[axis];
    }
    None
}

fn visibility_at(
    pack: &HolonPack,
    opaque: &[u8],
    position: [f32; 3],
    normal: [f32; 3],
    lights: &[PointLight],
) -> (f32, f32) {
    let mut open = 0.0f32;
    let mut shadowed = 0.0f32;
    for light in lights {
        let offset = [
            light.position[0] - position[0],
            light.position[1] - position[1],
            light.position[2] - position[2],
        ];
        let distance = (offset[0] * offset[0] + offset[1] * offset[1] + offset[2] * offset[2]).sqrt();
        if distance <= 1.0e-6 || distance > light.range {
            continue;
        }
        let dir = [offset[0] / distance, offset[1] / distance, offset[2] / distance];
        let cosine = (normal[0] * dir[0] + normal[1] * dir[1] + normal[2] * dir[2]).max(0.0);
        if cosine <= 0.0 {
            continue;
        }
        let contribution =
            light.intensity * cosine / (4.0 * std::f32::consts::PI * distance * distance);
        open += contribution;
        let start = [
            position[0] + normal[0] * 1.0e-3,
            position[1] + normal[1] * 1.0e-3,
            position[2] + normal[2] * 1.0e-3,
        ];
        let blocked = trace_support_hit(pack, opaque, start, dir, distance - 1.0e-3).is_some();
        if !blocked {
            shadowed += contribution;
        }
    }
    let ratio = if open > 1.0e-9 {
        (shadowed / open).clamp(0.0, 1.0)
    } else {
        1.0
    };
    (open, ratio)
}

/// Run the B4 agreement gate against the same-support reference flux.
pub fn moment_agreement_gate(name: &str, seed: &ImplicateSeed) -> Result<FixtureAgreement, String> {
    let (fixture, pack, probes, lights) = build_fixture(name, seed)?;
    let haze = AerialHazeClosure::from_seed(seed);
    let material = MaterialClosure::from_seed(seed);
    let amb_luma = 0.2126 * 0.04 + 0.7152 * 0.05 + 0.0722 * 0.035;

    // Reference field solve timed (5 sample runs keep Pareto p50/p95 stable).
    let mut reference_times = Vec::with_capacity(5);
    let mut reference = None;
    for _ in 0..5 {
        let start = Instant::now();
        let cascade = flux_cascade(&pack, &probes, &lights, 6, 1.0e-4)?;
        reference_times.push(start.elapsed().as_secs_f32() * 1000.0);
        reference = Some(cascade);
    }
    let (reference_p50, reference_p95) = timing_stats(reference_times);
    let cascade = reference.ok_or_else(|| "reference flux did not run".to_string())?;
    let samples = &cascade.samples;
    let occluders = holon_occluders(&pack).len();

    // Reference fields on the fixture probes.
    let ref_total: Vec<f32> = samples.iter().map(|s| s.total).collect();
    let ref_direct: Vec<f32> = samples.iter().map(|s| s.direct).collect();
    let ref_indirect: Vec<f32> = samples.iter().map(|s| s.indirect).collect();
    let ref_visibility: Vec<f32> = samples.iter().map(|s| s.visibility).collect();

    type FieldFn<'a> = Box<dyn Fn(&[PointLight]) -> Vec<f32> + 'a>;
    let bounds = seed.bounds;
    let size = bounds.size();
    let viewpoint = [
        bounds.min[0] + 0.5 * size[0],
        bounds.min[1] + 0.5 * size[1],
        bounds.min[2] - 0.5 * size[2],
    ];
    let mut analytic_fields: Vec<(TransportMomentKind, FieldFn, String, Vec<f32>)> = Vec::new();

    // Contact AO: analytic distance-to-occluder falloff vs reference shadow
    // visibility proxy (same metric frame prior scale 0.42 m).
    let ref_ao: Vec<f32> = ref_visibility
        .iter()
        .map(|v| 0.5 + 0.5 * v)
        .collect();
    analytic_fields.push((
        TransportMomentKind::ContactAo,
        Box::new(|_lights| {
            probes
                .iter()
                .map(|probe| {
                    let d = nearest_boundary_distance(&pack, probe.position);
                    (1.0 - 0.5 * (-d / 0.42).exp()).clamp(0.22, 1.0)
                })
                .collect()
        }),
        "analytic seam contact AO (exp falloff 0.42 m) vs reference shadow visibility proxy".into(),
        ref_ao,
    ));

    // Aerial haze: analytic in-scatter over probe->viewpoint path vs
    // reference visibility-loss proxy (1 - visibility).
    let ref_haze: Vec<f32> = ref_visibility.iter().map(|v| (1.0 - v).clamp(0.0, 1.0)).collect();
    analytic_fields.push((
        TransportMomentKind::AerialHaze,
        Box::new(|_lights| {
            probes
                .iter()
                .map(|probe| {
                    let dx = probe.position[0] - viewpoint[0];
                    let dy = probe.position[1] - viewpoint[1];
                    let dz = probe.position[2] - viewpoint[2];
                    let path = (dx * dx + dy * dy + dz * dz).sqrt();
                    haze.scatter_fraction(path) * haze.gain
                })
                .collect()
        }),
        "analytic AerialHazeClosure scatter*gain vs reference visibility-loss proxy".into(),
        ref_haze,
    ));

    // Material/form reflectance: seed material luma closure vs reference
    // diffuse bounce share indirect/total.
    let ref_material: Vec<f32> = samples
        .iter()
        .map(|s| (s.indirect / s.total.max(1.0e-6)).clamp(0.0, 1.0))
        .collect();
    analytic_fields.push((
        TransportMomentKind::MaterialFormReflectance,
        Box::new(|_lights| vec![material.material_luma.clamp(0.05, 0.95); probes.len()]),
        "analytic MaterialClosure material_luma vs reference bounce share indirect/total".into(),
        ref_material,
    ));

    // Sky/ambient: analytic ambient fill hemisphere vs reference visibility
    // (the probe's open-sky proxy on this support).
    let ref_sky: Vec<f32> = ref_visibility.clone();
    analytic_fields.push((
        TransportMomentKind::SkyAmbient,
        Box::new(|_lights| {
            probes
                .iter()
                .map(|probe| amb_luma * (0.5 + 0.5 * probe.normal[1]).clamp(0.0, 1.0))
                .collect()
        }),
        "analytic ambient fill [0.04,0.05,0.035] hemisphere vs reference visibility proxy".into(),
        ref_sky,
    ));

    // Luminaire flux: analytic unoccluded direct + ambient fill vs reference
    // total (occluded direct + one-bounce diffuse).
    analytic_fields.push((
        TransportMomentKind::LuminaireFlux,
        Box::new(|lights: &[PointLight]| {
            direct_radiance(&probes, lights, &[])
                .unwrap_or_else(|_| vec![0.0; probes.len()])
                .iter()
                .map(|direct| direct + amb_luma)
                .collect()
        }),
        "analytic unoccluded luminaire direct + ambient fill vs reference total flux".into(),
        ref_total,
    ));

    // Temporal stability: modulate the fixture luminaires with the existing
    // smooth flicker relation and measure drift of the analytic/reference
    // energy ratio across time samples.
    let time_seed = 0.37 + f32::from(seed.source_digest[0]) / 255.0;
    let mut temporal_ratios: Vec<Vec<f32>> =
        vec![Vec::with_capacity(TEMPORAL_SAMPLES); analytic_fields.len()];
    for time in 0..TEMPORAL_SAMPLES {
        let modulated: Vec<PointLight> = lights
            .iter()
            .enumerate()
            .map(|(index, light)| {
                let factor = flicker(time_seed + index as f32 * 3.1, time as f32 * 0.8);
                PointLight {
                    intensity: light.intensity * factor,
                    ..*light
                }
            })
            .collect();
        let cascade_t = flux_cascade(&pack, &probes, &modulated, 6, 1.0e-4)?;
        let reference_mean = cascade_t
            .samples
            .iter()
            .map(|sample| sample.total)
            .sum::<f32>()
            / probes.len() as f32;
        let reference_scale = reference_mean.abs().max(0.05);
        for (index, (_, compute, _, _)) in analytic_fields.iter().enumerate() {
            let values = compute(&modulated);
            let analytic_mean = values.iter().sum::<f32>() / probes.len() as f32;
            temporal_ratios[index].push(analytic_mean / reference_scale);
        }
    }

    // Full-resolution image diff: raycast the fixed image camera through the
    // same packed Holon support and compare per-pixel analytic and reference
    // fields for every moment. This uses the same probe cascade for bounce
    // (nearest-probe indirect) and the same DDA/shadow relation for visibility.
    let kinds: Vec<TransportMomentKind> =
        analytic_fields.iter().map(|(kind, _, _, _)| *kind).collect();
    let opaque = opaque_mask(&pack);
    let distance_field = cell_distance_field(&pack, &opaque);
    let dims = [
        pack.dims[0] as usize,
        pack.dims[1] as usize,
        pack.dims[2] as usize,
    ];
    let cell = pack.support_cell.max(1.0e-6);
    let mut opaque_centroid = [0.0f64; 3];
    let mut opaque_count = 0usize;
    for z in 0..dims[2] {
        for y in 0..dims[1] {
            for x in 0..dims[0] {
                let linear = (z * dims[1] + y) * dims[0] + x;
                if opaque[linear] != 0 {
                    opaque_centroid[0] += f64::from(pack.support_origin[0] + (x as f32 + 0.5) * cell);
                    opaque_centroid[1] += f64::from(pack.support_origin[1] + (y as f32 + 0.5) * cell);
                    opaque_centroid[2] += f64::from(pack.support_origin[2] + (z as f32 + 0.5) * cell);
                    opaque_count += 1;
                }
            }
        }
    }
    if opaque_count > 0 {
        for axis in 0..3 {
            opaque_centroid[axis] /= opaque_count as f64;
        }
    } else {
        opaque_centroid = [
            f64::from(pack.support_origin[0] + 0.5 * dims[0] as f32 * cell),
            f64::from(pack.support_origin[1] + 0.5 * dims[1] as f32 * cell),
            f64::from(pack.support_origin[2] + 0.5 * dims[2] as f32 * cell),
        ];
    }
    let centroid = [
        opaque_centroid[0] as f32,
        opaque_centroid[1] as f32,
        opaque_centroid[2] as f32,
    ];
    let mut camera = probes[0].position;
    let mut forward = {
        let d = [centroid[0] - camera[0], centroid[1] - camera[1], centroid[2] - camera[2]];
        let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1.0e-6);
        [d[0] / l, d[1] / l, d[2] / l]
    };
    for probe in &probes {
        let d = [centroid[0] - probe.position[0], centroid[1] - probe.position[1], centroid[2] - probe.position[2]];
        let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        if l <= 1.0e-6 {
            continue;
        }
        let dir = [d[0] / l, d[1] / l, d[2] / l];
        if trace_support_hit(&pack, &opaque, probe.position, dir, l * 4.0).is_some() {
            camera = probe.position;
            forward = dir;
            break;
        }
    }
    let up_hint = if forward[1].abs() > 0.9 {
        [0.0, 0.0, 1.3]
    } else {
        [0.0, 1.0, 0.0]
    };
    let right_raw = [
        forward[1] * up_hint[2] - forward[2] * up_hint[1],
        forward[2] * up_hint[0] - forward[0] * up_hint[2],
        forward[0] * up_hint[1] - forward[1] * up_hint[0],
    ];
    let right_len = (right_raw[0] * right_raw[0]
        + right_raw[1] * right_raw[1]
        + right_raw[2] * right_raw[2])
        .sqrt()
        .max(1.0e-6);
    let right = [
        right_raw[0] / right_len,
        right_raw[1] / right_len,
        right_raw[2] / right_len,
    ];
    let up = [
        right[1] * forward[2] - right[2] * forward[1],
        right[2] * forward[0] - right[0] * forward[2],
        right[0] * forward[1] - right[1] * forward[0],
    ];
    let full_tan = (0.5 * 70.0f32.to_radians()).tan();
    let aspect = FULL_IMAGE_DIMS[0] as f32 / FULL_IMAGE_DIMS[1] as f32;
    let mut full_sum = [0.0f64; 5];
    let mut full_max = [0.0f64; 5];
    let mut full_ref_sum = [0.0f64; 5];
    let mut full_hits = 0usize;
    for py in 0..FULL_IMAGE_DIMS[1] {
        for px in 0..FULL_IMAGE_DIMS[0] {
            let u = ((px as f32 + 0.5) / FULL_IMAGE_DIMS[0] as f32 * 2.0 - 1.0) * full_tan * aspect;
            let v = (1.0 - (py as f32 + 0.5) / FULL_IMAGE_DIMS[1] as f32 * 2.0) * full_tan;
            let dir = [
                forward[0] + right[0] * u + up[0] * v,
                forward[1] + right[1] * u + up[1] * v,
                forward[2] + right[2] * u + up[2] * v,
            ];
            let dir_len = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt().max(1.0e-6);
            let dir = [dir[0] / dir_len, dir[1] / dir_len, dir[2] / dir_len];
            let view_extent = (dims[0] + dims[1] + dims[2]) as f32 * cell * 4.0;
            let Some((hit_t, hit_p, hit_n, linear)) =
                trace_support_hit(&pack, &opaque, camera, dir, view_extent)
            else {
                continue;
            };
            full_hits += 1;
            let (direct_open, visibility) = visibility_at(&pack, &opaque, hit_p, hit_n, &lights);
            let direct_shadowed = direct_open * visibility;
            let nearest = probes
                .iter()
                .enumerate()
                .min_by(|(_, a), (_, b)| {
                    let da = (a.position[0] - hit_p[0]).powi(2)
                        + (a.position[1] - hit_p[1]).powi(2)
                        + (a.position[2] - hit_p[2]).powi(2);
                    let db = (b.position[0] - hit_p[0]).powi(2)
                        + (b.position[1] - hit_p[1]).powi(2)
                        + (b.position[2] - hit_p[2]).powi(2);
                    da.total_cmp(&db)
                })
                .map(|(index, _)| index)
                .unwrap_or(0);
            let indirect = samples.get(nearest).map(|sample| sample.indirect).unwrap_or(0.0);
            let total = direct_shadowed + indirect;
            for (moment_index, kind) in kinds.iter().enumerate() {
                let (analytic, reference) = match kind {
                    TransportMomentKind::ContactAo => {
                        let d = distance_field.get(linear).copied().unwrap_or(0.0);
                        (
                            (1.0 - 0.5 * (-d / 0.42).exp()).clamp(0.22, 1.0),
                            0.5 + 0.5 * visibility,
                        )
                    }
                    TransportMomentKind::AerialHaze => (
                        haze.scatter_fraction(hit_t) * haze.gain,
                        (1.0 - visibility).clamp(0.0, 1.0),
                    ),
                    TransportMomentKind::MaterialFormReflectance => (
                        material.material_luma.clamp(0.05, 0.95),
                        (indirect / total.max(1.0e-6)).clamp(0.0, 1.0),
                    ),
                    TransportMomentKind::SkyAmbient => (
                        amb_luma * (0.5 + 0.5 * hit_n[1]).clamp(0.0, 1.0),
                        visibility,
                    ),
                    TransportMomentKind::LuminaireFlux => (direct_open + amb_luma, total),
                };
                let diff = (analytic - reference).abs() as f64;
                full_sum[moment_index] += diff;
                full_max[moment_index] = full_max[moment_index].max(diff);
                full_ref_sum[moment_index] += reference.abs() as f64;
            }
        }
    }
    if full_hits == 0 {
        return Err(format!("fixture {name}: full-resolution image diff hit no support"));
    }

    let mut moments = Vec::with_capacity(analytic_fields.len());
    for (index, (kind, compute, comparator, reference_field)) in
        analytic_fields.into_iter().enumerate()
    {
        let analytic = compute(&lights);
        let mut times = Vec::with_capacity(30);
        for _ in 0..30 {
            let start = Instant::now();
            let mut checksum = 0.0f32;
            for _ in 0..128 {
                checksum += std::hint::black_box(compute(&lights)).iter().sum::<f32>();
            }
            times.push(start.elapsed().as_secs_f32() * 1000.0 / 128.0);
            std::hint::black_box(checksum);
        }
        let (adaptive_p50, adaptive_p95) = timing_stats(times);
        let (error, bias) = relative_error(&analytic, &reference_field);
        // Image-space diff over the 4x3 probe-image lattice: normalized max
        // per-pixel difference and relative MAE (error above).
        let reference_mean = reference_field.iter().sum::<f32>() / probes.len() as f32;
        let scale = reference_mean.abs().max(0.05);
        let image_max_error = analytic
            .iter()
            .zip(&reference_field)
            .map(|(a, r)| (a - r).abs() / scale)
            .fold(0.0f32, f32::max);
        let ratios = &temporal_ratios[index];
        let base_ratio = ratios.first().copied().unwrap_or(0.0).abs().max(0.05);
        let temporal_error = if ratios.len() > 1 {
            ratios
                .iter()
                .skip(1)
                .map(|r| (r - ratios[0]).abs() / base_ratio)
                .sum::<f32>()
                / (ratios.len() - 1) as f32
        } else {
            0.0
        };
        let full_scale = (full_ref_sum[index] / full_hits as f64).abs().max(0.05);
        let full_image_mae = (full_sum[index] / full_hits as f64 / full_scale) as f32;
        let full_image_max_error = (full_max[index] / full_scale) as f32;
        let tolerance = moment_tolerance(kind);
        let temporal_tolerance = moment_temporal_tolerance(kind);
        let verdict = if error <= tolerance && temporal_error <= temporal_tolerance {
            AgreementVerdict::Agrees
        } else {
            AgreementVerdict::RetainAnalytic
        };
        moments.push(MomentAgreement {
            kind,
            tolerance,
            error,
            image_max_error,
            full_image_mae,
            full_image_max_error,
            energy_bias: bias,
            temporal_error,
            temporal_tolerance,
            analytic_ms_p50: adaptive_p50,
            analytic_ms_p95: adaptive_p95,
            reference_ms_p50: reference_p50,
            reference_ms_p95: reference_p95,
            verdict,
            comparator,
        });
    }
    let _ = (ref_direct, ref_indirect);
    let agreement = FixtureAgreement {
        fixture,
        image_dims: FIXTURE_IMAGE_DIMS,
        full_image_dims: FULL_IMAGE_DIMS,
        full_image_hits: full_hits,
        probes: probes.len(),
        lights: lights.len(),
        regions: pack.region_count,
        occluders,
        reference_samples: samples.clone(),
        moments,
    };
    agreement.validate()?;
    Ok(agreement)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::implicate::{SeedBounds, SeedHeat, SeedMotor, SeedPlane, SeedRoom};
    use crate::provenance::Origin;

    fn fixture_seed() -> ImplicateSeed {
        let mut seed = ImplicateSeed::new(
            0.25,
            SeedBounds { min: [0.0; 3], max: [6.0, 4.0, 6.0] },
            4,
            [7u8; 32],
        )
        .unwrap();
        let normal = [0.0, 1.0, 0.0];
        let offset = -1.2;
        for i in 0..12 {
            let position = [0.25 + i as f32 * 0.05, 1.8 + (i % 3) as f32 * 0.1, 0.3 + (i % 4) as f32 * 0.04];
            seed.atoms.push(crate::implicate::SeedAtom {
                position,
                plane: SeedPlane::new(normal, offset, 1.0, 0.0).unwrap(),
                distinction: [0.0; 4],
                heat: SeedHeat::new(0.1, 0.2, 0.05, 0.1).unwrap(),
                scale: 0,
                material: 0,
                provenance: Origin::Observed,
                observations: 2,
                residual: 0.01,
            });
        }
        seed.motors.push(SeedMotor {
            translation: [3.0, 0.0, 0.0],
            rotor: [0.0, 0.0, 0.0, 1.0],
            weight: 10.0,
            scale: 1,
        });
        seed.rooms.push(SeedRoom {
            wall: 0,
            accent: 0,
            floor: 0,
            ceiling: 0,
            weight: 1.0,
            width_scale: 1.0,
            depth_scale: 1.0,
            height_scale: 1.0,
            opening_share: 0.12,
            neighbors: [u16::MAX; 4],
        });
        seed
    }

    #[test]
    fn fixture_is_deterministic_and_builds_free_probes_and_lights() {
        let seed = fixture_seed();
        let (name_a, pack_a, probes_a, lights_a) = build_fixture("wolf", &seed).unwrap();
        let (name_b, pack_b, probes_b, lights_b) = build_fixture("wolf", &seed).unwrap();
        assert_eq!(name_a, "wolf");
        assert_eq!(name_a, name_b);
        assert_eq!(pack_a.cells, pack_b.cells);
        assert_eq!(pack_a.planes, pack_b.planes);
        assert_eq!(probes_a, probes_b);
        assert_eq!(lights_a, lights_b);
        assert_eq!(probes_a.len(), FIXTURE_PROBES);
        assert_eq!(lights_a.len(), FIXTURE_LIGHTS);
        assert!(pack_a.region_count > 0);
    }

    #[test]
    fn agreement_gate_records_every_moment_tolerance_verdict_and_cost() {
        let seed = fixture_seed();
        let gate = moment_agreement_gate("wolf", &seed).unwrap();
        gate.validate().unwrap();
        assert_eq!(gate.moments.len(), 5);
        assert_eq!(gate.image_dims, FIXTURE_IMAGE_DIMS);
        assert_eq!(gate.full_image_dims, FULL_IMAGE_DIMS);
        assert!(gate.full_image_hits > 0);
        assert_eq!(gate.probes, FIXTURE_PROBES);
        assert_eq!(gate.reference_samples.len(), FIXTURE_PROBES);
        for moment in &gate.moments {
            assert_eq!(moment.tolerance, moment_tolerance(moment.kind));
            assert!(moment.error.is_finite() && moment.error >= 0.0);
            assert!(moment.image_max_error.is_finite() && moment.image_max_error >= 0.0);
            assert!(moment.image_max_error >= moment.error - 1.0e-5);
            assert!(moment.full_image_mae.is_finite() && moment.full_image_mae >= 0.0);
            assert!(moment.full_image_max_error.is_finite() && moment.full_image_max_error >= 0.0);
            assert!(moment.full_image_max_error >= moment.full_image_mae - 1.0e-5);
            assert!(moment.temporal_error.is_finite() && moment.temporal_error >= 0.0);
            assert_eq!(moment.temporal_tolerance, TEMPORAL_TOLERANCE);
            assert!(moment.energy_bias.is_finite());
            assert!(moment.analytic_ms_p50 <= moment.analytic_ms_p95);
            assert!(moment.reference_ms_p50 <= moment.reference_ms_p95);
            match moment.verdict {
                AgreementVerdict::Agrees => assert!(
                    moment.error <= moment.tolerance
                        && moment.temporal_error <= moment.temporal_tolerance
                ),
                AgreementVerdict::RetainAnalytic => assert!(
                    moment.error > moment.tolerance
                        || moment.temporal_error > moment.temporal_tolerance
                ),
            }
            assert!(!moment.comparator.is_empty());
        }
    }

    #[test]
    fn gate_validation_rejects_missing_or_invalid_moment_records() {
        let seed = fixture_seed();
        let mut gate = moment_agreement_gate("wolf", &seed).unwrap();
        let removed = gate.moments.pop().unwrap();
        assert!(gate.validate().is_err());
        gate.moments.push(removed);
        gate.moments[0].error = f32::NAN;
        assert!(gate.validate().is_err());
    }
}
