//! Sequential RANSAC structural primitives.
//!
//! Planes first. Each fit carries support, residual and an approximate 4×4
//! parameter covariance. Provenance is `Inferred`; observed points remain the
//! evidence.

use std::collections::BTreeMap;

use rheo_evidence::{Evidence, Primitive, Provenance};
use serde::{Deserialize, Serialize};

/// Plane fitting options.
#[derive(Clone, Copy, Debug)]
pub struct PlaneOptions {
    pub max_planes: usize,
    pub tolerance_m: f32,
    pub min_support: usize,
    pub iterations: usize,
    pub seed: u64,
    /// Minimum |cos| between a point normal and the plane normal. Points
    /// without normals are gated by distance only. `0.0` disables the gate.
    pub normal_cos: f32,
}

impl Default for PlaneOptions {
    fn default() -> Self {
        Self {
            max_planes: 8,
            tolerance_m: 0.05,
            min_support: 64,
            iterations: 800,
            seed: 0x9e37_79b9,
            // The gate is opt-in: on noisy TSDF normals it halves ground
            // support and fails the structureless control.
            normal_cos: 0.0,
        }
    }
}

/// Surface-preserving null: permute horizontal coordinates within height
/// bands. Planes at each height keep their points and density; vertical
/// cylinders lose their coherent ring structure.
pub fn surface_preserving_null(
    evidence: &Evidence,
    gravity: [f32; 3],
    band_m: f32,
    seed: u64,
) -> Evidence {
    let length =
        (gravity[0] * gravity[0] + gravity[1] * gravity[1] + gravity[2] * gravity[2]).sqrt();
    if length < 1.0e-9 {
        return evidence.clone();
    }
    let gravity = [
        gravity[0] / length,
        gravity[1] / length,
        gravity[2] / length,
    ];
    let helper = if gravity[0].abs() < 0.9 {
        [1.0, 0.0, 0.0]
    } else {
        [0.0, 0.0, 1.0]
    };
    let u = normalize(cross(gravity, helper));
    let v = cross(gravity, u);
    let band = band_m.max(1.0e-3);
    let mut buckets: BTreeMap<i32, Vec<usize>> = BTreeMap::new();
    let mut shuffled = evidence.clone();
    let mut state = seed;
    let mut coords: Vec<[f32; 3]> = Vec::with_capacity(shuffled.points.len());
    for (index, point) in shuffled.points.iter().enumerate() {
        let h = dot(point.xyz, gravity);
        let su = dot(point.xyz, u);
        let sv = dot(point.xyz, v);
        coords.push([h, su, sv]);
        buckets
            .entry((h / band).floor() as i32)
            .or_default()
            .push(index);
    }
    for indices in buckets.values() {
        if indices.len() < 2 {
            continue;
        }
        for axis in 1..=2 {
            for position in (1..indices.len()).rev() {
                state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
                let swap = (state >> 33) as usize % (position + 1);
                let a = indices[position];
                let b = indices[swap];
                let value = coords[a][axis];
                coords[a][axis] = coords[b][axis];
                coords[b][axis] = value;
            }
        }
    }
    for (point, coord) in shuffled.points.iter_mut().zip(coords) {
        point.xyz = [
            gravity[0] * coord[0] + u[0] * coord[1] + v[0] * coord[2],
            gravity[1] * coord[0] + u[1] * coord[1] + v[1] * coord[2],
            gravity[2] * coord[0] + u[2] * coord[1] + v[2] * coord[2],
        ];
        point.normal = None;
        point.observations.clear();
        point.provenance = Provenance::Inferred;
    }
    shuffled
}

/// Held-out MDL selection of the cylinder count.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CylinderMdlSelection {
    pub selected: usize,
    pub bits: Vec<f64>,
    pub supports: Vec<usize>,
    pub expected: Vec<f64>,
    pub cylinders: Vec<Primitive>,
}

/// Select the vertical-cylinder count by held-out MDL.
///
/// The background is a uniform volume; the cylinder shell area is
/// `2 pi r H` with `H` the full observed height extent, so a compact post is
/// scored conservatively. Height extent is not stored in the primitive yet.
pub fn select_cylinder_count(
    evidence: &Evidence,
    gravity: [f32; 3],
    options: CylinderOptions,
    max_cylinders: usize,
) -> CylinderMdlSelection {
    let fit_indices: Vec<usize> = (0..evidence.points.len())
        .filter(|index| fit_split(*index))
        .collect();
    let validation: Vec<[f32; 3]> = evidence
        .points
        .iter()
        .enumerate()
        .filter(|(index, _)| !fit_split(*index))
        .map(|(_, point)| point.xyz)
        .collect();
    let mut fit_evidence = evidence.clone();
    fit_evidence.points = fit_indices
        .iter()
        .map(|index| evidence.points[*index].clone())
        .collect();
    let length = dot(gravity, gravity).sqrt();
    if length < 1.0e-9 || validation.is_empty() {
        return CylinderMdlSelection {
            selected: 0,
            bits: vec![0.0],
            supports: Vec::new(),
            expected: Vec::new(),
            cylinders: Vec::new(),
        };
    }
    let gravity = [
        gravity[0] / length,
        gravity[1] / length,
        gravity[2] / length,
    ];
    let cylinders = fit_vertical_cylinders(
        &fit_evidence,
        gravity,
        CylinderOptions {
            max_cylinders,
            min_support: (options.min_support / 2).max(8),
            ..options
        },
    );
    let tolerance = options.radial_tolerance_m / evidence.gauge.scale_m_per_unit.max(1.0e-6);
    let n_fit = fit_evidence.points.len().max(1);
    let parameter_bits = 2.0 * (n_fit as f64).log2();
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    for point in &validation {
        for axis in 0..3 {
            min[axis] = min[axis].min(point[axis]);
            max[axis] = max[axis].max(point[axis]);
        }
    }
    let volume = (0..3)
        .map(|axis| (max[axis] - min[axis]).max(tolerance * 2.0) as f64)
        .product::<f64>();
    let height = validation
        .iter()
        .map(|point| dot(*point, gravity))
        .fold((f32::INFINITY, f32::NEG_INFINITY), |(low, high), value| {
            (low.min(value), high.max(value))
        });
    let height = (height.1 - height.0).max(tolerance as f32) as f64;
    let helper = if gravity[0].abs() < 0.9 {
        [1.0, 0.0, 0.0]
    } else {
        [0.0, 0.0, 1.0]
    };
    let u = normalize(cross(gravity, helper));
    let v = cross(gravity, u);
    let mut bits = vec![0.0f64];
    let mut supports = vec![0usize; cylinders.len()];
    let mut expected = vec![0.0f64; cylinders.len()];
    let mut best = 0usize;
    let mut best_bits = 0.0f64;
    for k in 1..=cylinders.len() {
        let mut assignment = vec![usize::MAX; validation.len()];
        let mut distances = vec![f32::INFINITY; validation.len()];
        for (cylinder_index, cylinder) in cylinders.iter().take(k).enumerate() {
            let Primitive::Cylinder {
                axis_point, radius, ..
            } = cylinder
            else {
                continue;
            };
            let center_u = dot(*axis_point, u);
            let center_v = dot(*axis_point, v);
            for (point_index, point) in validation.iter().enumerate() {
                let du = dot(*point, u) - center_u;
                let dv = dot(*point, v) - center_v;
                let distance = ((du * du + dv * dv).sqrt() - radius).abs();
                if distance <= tolerance && distance < distances[point_index] {
                    distances[point_index] = distance;
                    assignment[point_index] = cylinder_index;
                }
            }
        }
        let mut total = 0.0f64;
        for cylinder_index in 0..k {
            let observed = assignment
                .iter()
                .filter(|assigned| **assigned == cylinder_index)
                .count();
            supports[cylinder_index] = observed;
            let (radius, span) = match &cylinders[cylinder_index] {
                Primitive::Cylinder {
                    radius,
                    height_range,
                    ..
                } => (
                    *radius as f64,
                    height_range
                        .map(|[low, high]| (high - low).abs() as f64)
                        .unwrap_or(height)
                        .max(tolerance as f64 * 2.0),
                ),
                _ => (0.0, height),
            };
            let area = 2.0 * std::f64::consts::PI * radius * span;
            let background = validation.len() as f64 * 2.0 * tolerance as f64 * area / volume;
            expected[cylinder_index] = background;
            let coverage = match &cylinders[cylinder_index] {
                Primitive::Cylinder {
                    angular_coverage, ..
                } => angular_coverage.unwrap_or(1.0) as f64,
                _ => 1.0,
            };
            let effective = observed as f64 * coverage;
            let gain = if effective > 0.0 && background > 0.0 {
                (effective * (effective / background).ln() - (effective - background))
                    / std::f64::consts::LN_2
            } else {
                0.0
            };
            total += gain - parameter_bits;
        }
        bits.push(total);
        if total > best_bits {
            best_bits = total;
            best = k;
        }
    }
    supports.truncate(best);
    expected.truncate(best);
    CylinderMdlSelection {
        selected: best,
        bits,
        supports,
        expected,
        cylinders: cylinders.into_iter().take(best).collect(),
    }
}

/// Held-out MDL selection of the plane count.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MdlSelection {
    pub selected: usize,
    /// Total description length for each prefix, in bits.
    pub bits: Vec<f64>,
    /// Validation inliers for each plane in the selected prefix.
    pub supports: Vec<usize>,
    /// Poisson background expectation for each of those supports.
    pub expected: Vec<f64>,
    /// Fit-half planes; the count is selected on held-out points.
    pub planes: Vec<Primitive>,
}

/// Select the plane count by held-out MDL.
///
/// Planes are fitted on even-indexed points. Each prefix is scored on the
/// odd-indexed points against a uniform-volume background:
/// bits = Poisson KL(observed || expected) - 3/2 log2(N_fit) per plane.
/// Fitting and scoring on disjoint points removes RANSAC's in-sample
/// selection bias; a structureless cloud gains nothing.
pub fn select_plane_count(
    evidence: &Evidence,
    options: PlaneOptions,
    max_planes: usize,
) -> MdlSelection {
    let fit_indices: Vec<usize> = (0..evidence.points.len())
        .filter(|index| fit_split(*index))
        .collect();
    let validation: Vec<[f32; 3]> = evidence
        .points
        .iter()
        .enumerate()
        .filter(|(index, _)| !fit_split(*index))
        .map(|(_, point)| point.xyz)
        .collect();
    let mut fit_evidence = evidence.clone();
    fit_evidence.points = fit_indices
        .iter()
        .map(|index| evidence.points[*index].clone())
        .collect();
    let planes = fit_planes(
        &fit_evidence,
        PlaneOptions {
            max_planes,
            ..options
        },
    );
    let tolerance = options.tolerance_m / evidence.gauge.scale_m_per_unit.max(1.0e-6);
    let n_fit = fit_evidence.points.len().max(1);
    let parameter_bits = 1.5 * (n_fit as f64).log2();
    let volume = if validation.is_empty() {
        1.0
    } else {
        let mut min = [f32::INFINITY; 3];
        let mut max = [f32::NEG_INFINITY; 3];
        for point in &validation {
            for axis in 0..3 {
                min[axis] = min[axis].min(point[axis]);
                max[axis] = max[axis].max(point[axis]);
            }
        }
        (0..3)
            .map(|axis| (max[axis] - min[axis]).max(tolerance * 2.0) as f64)
            .product::<f64>()
    };
    let mut bits = vec![0.0f64];
    let mut supports = vec![0usize; planes.len()];
    let mut expected = vec![0.0f64; planes.len()];
    let mut best = 0usize;
    let mut best_bits = 0.0f64;
    for k in 1..=planes.len() {
        let mut assignment = vec![usize::MAX; validation.len()];
        let mut distances = vec![f32::INFINITY; validation.len()];
        for (plane_index, plane) in planes.iter().take(k).enumerate() {
            let Primitive::Plane { normal, offset, .. } = plane else {
                continue;
            };
            for (point_index, point) in validation.iter().enumerate() {
                let distance = (dot(*normal, *point) + offset).abs();
                if distance <= tolerance && distance < distances[point_index] {
                    distances[point_index] = distance;
                    assignment[point_index] = plane_index;
                }
            }
        }
        let mut total = 0.0f64;
        for plane_index in 0..k {
            let assigned: Vec<[f32; 3]> = validation
                .iter()
                .zip(&assignment)
                .filter(|(_, assigned)| **assigned == plane_index)
                .map(|(point, _)| *point)
                .collect();
            let observed = assigned.len();
            supports[plane_index] = observed;
            let area = match &planes[plane_index] {
                Primitive::Plane { normal, .. } => plane_area(&assigned, *normal),
                _ => 0.0,
            };
            let background = validation.len() as f64 * 2.0 * tolerance as f64 * area / volume;
            expected[plane_index] = background;
            let gain = if observed > 0 && background > 0.0 {
                (observed as f64 * (observed as f64 / background).ln()
                    - (observed as f64 - background))
                    / std::f64::consts::LN_2
            } else {
                0.0
            };
            total += gain - parameter_bits;
        }
        bits.push(total);
        if total > best_bits {
            best_bits = total;
            best = k;
        }
    }
    supports.truncate(best);
    expected.truncate(best);
    MdlSelection {
        selected: best,
        bits,
        supports,
        expected,
        planes: planes.into_iter().take(best).collect(),
    }
}

/// Deterministic pseudo-random split; parity alone aliases with alternating
/// append order and can place an entire surface in one half.
fn fit_split(index: usize) -> bool {
    let mut value = index as u64;
    value = (value ^ (value >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    (value ^ (value >> 31)) & 1 == 0
}

/// Bounding-rectangle area of points projected onto the plane.
fn plane_area(points: &[[f32; 3]], normal: [f32; 3]) -> f64 {
    if points.len() < 3 {
        return 0.0;
    }
    let helper = if normal[0].abs() < 0.9 {
        [1.0, 0.0, 0.0]
    } else {
        [0.0, 0.0, 1.0]
    };
    let u = normalize(cross(normal, helper));
    let v = cross(normal, u);
    let mut min_u = f32::INFINITY;
    let mut max_u = f32::NEG_INFINITY;
    let mut min_v = f32::INFINITY;
    let mut max_v = f32::NEG_INFINITY;
    for point in points {
        let su = dot(*point, u);
        let sv = dot(*point, v);
        min_u = min_u.min(su);
        max_u = max_u.max(su);
        min_v = min_v.min(sv);
        max_v = max_v.max(sv);
    }
    ((max_u - min_u) as f64 * (max_v - min_v) as f64).max(0.0)
}

/// A plane that survives a quorum of independently seeded fits.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StablePlane {
    pub normal: [f32; 3],
    pub offset: f32,
    pub support: usize,
    pub residual: f32,
    pub seeds: usize,
    pub support_range: [usize; 2],
    pub offset_range: [f32; 2],
    pub provenance: Provenance,
}

/// Stability of the plane inventory across seeds.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StabilityReport {
    pub seeds: usize,
    pub quorum: usize,
    pub per_seed: Vec<usize>,
    pub planes: Vec<StablePlane>,
}

/// Fit with several seeds and keep only planes found by a quorum.
///
/// A single RANSAC inventory is not stable across resolutions or seeds. This
/// matches planes by normal and offset and keeps clusters supported by at
/// least `quorum` distinct seeds. The cluster window is |cos| >= 0.99 and
/// |offset delta| <= 4 * tolerance. Support and residual are medians over the
/// matched fits; the covariance comes from the best-supported fit.
pub fn fit_planes_stable(
    evidence: &Evidence,
    options: PlaneOptions,
    seeds: usize,
    quorum: usize,
) -> (Vec<Primitive>, StabilityReport) {
    let seeds = seeds.max(1);
    let quorum = quorum.clamp(1, seeds);
    let tolerance = options.tolerance_m / evidence.gauge.scale_m_per_unit.max(1.0e-6);
    let mut runs: Vec<Vec<([f32; 3], f32, usize, f32, Option<Vec<f32>>)>> = Vec::new();
    for index in 0..seeds {
        let options = PlaneOptions {
            seed: options.seed ^ (index as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15),
            ..options
        };
        let mut fit = Vec::new();
        for plane in fit_planes(evidence, options) {
            if let Primitive::Plane {
                normal,
                offset,
                support,
                residual,
                covariance,
                ..
            } = plane
            {
                fit.push((normal, offset, support, residual, covariance));
            }
        }
        runs.push(fit);
    }
    let mut clusters: Vec<Cluster> = Vec::new();
    for (seed, planes) in runs.iter().enumerate() {
        let mut ordered: Vec<_> = planes.iter().collect();
        ordered.sort_by_key(|(_, _, support, _, _)| std::cmp::Reverse(*support));
        for (normal, offset, support, residual, covariance) in ordered {
            let matched = clusters.iter().position(|cluster| {
                cluster.members.iter().all(|member| member.seed != seed)
                    && dot(cluster.normal, *normal).abs() >= 0.99
                    && (cluster.offset - *offset).abs() <= tolerance * 4.0
            });
            let member = Member {
                seed,
                normal: *normal,
                offset: *offset,
                support: *support,
                residual: *residual,
                covariance: covariance.clone(),
            };
            match matched {
                Some(index) => clusters[index].push(member),
                None => clusters.push(Cluster::new(member)),
            }
        }
    }
    let mut report = StabilityReport {
        seeds,
        quorum,
        per_seed: runs.iter().map(Vec::len).collect(),
        planes: Vec::new(),
    };
    let mut primitives = Vec::new();
    for cluster in clusters {
        let distinct: std::collections::BTreeSet<usize> =
            cluster.members.iter().map(|member| member.seed).collect();
        if distinct.len() < quorum {
            continue;
        }
        let mut normal = [0.0f64; 3];
        let mut offset = 0.0f64;
        for member in &cluster.members {
            for axis in 0..3 {
                normal[axis] += member.normal[axis] as f64;
            }
            offset += member.offset as f64;
        }
        let length = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
        if length < 1.0e-9 {
            continue;
        }
        let normal = [
            (normal[0] / length) as f32,
            (normal[1] / length) as f32,
            (normal[2] / length) as f32,
        ];
        let offset = (offset / cluster.members.len() as f64) as f32;
        let mut supports: Vec<usize> = cluster
            .members
            .iter()
            .map(|member| member.support)
            .collect();
        let mut residuals: Vec<f32> = cluster
            .members
            .iter()
            .map(|member| member.residual)
            .collect();
        supports.sort_unstable();
        residuals.sort_by(|left, right| left.partial_cmp(right).unwrap());
        let support = supports[supports.len() / 2];
        let residual = residuals[residuals.len() / 2];
        let support_range = [supports[0], supports[supports.len() - 1]];
        let mut offsets: Vec<f32> = cluster.members.iter().map(|member| member.offset).collect();
        offsets.sort_by(|left, right| left.partial_cmp(right).unwrap());
        let offset_range = [offsets[0], offsets[offsets.len() - 1]];
        let covariance = cluster
            .members
            .iter()
            .max_by_key(|member| member.support)
            .and_then(|member| member.covariance.clone());
        report.planes.push(StablePlane {
            normal,
            offset,
            support,
            residual,
            seeds: distinct.len(),
            support_range,
            offset_range,
            provenance: Provenance::Inferred,
        });
        primitives.push(Primitive::Plane {
            normal,
            offset,
            support,
            residual,
            covariance,
            provenance: Provenance::Inferred,
        });
    }
    let mut order: Vec<usize> = (0..report.planes.len()).collect();
    order.sort_by_key(|&index| std::cmp::Reverse(report.planes[index].support));
    report.planes = order
        .iter()
        .map(|&index| report.planes[index].clone())
        .collect();
    primitives = order
        .iter()
        .map(|&index| primitives[index].clone())
        .collect();
    (primitives, report)
}

#[derive(Clone)]
struct Member {
    seed: usize,
    normal: [f32; 3],
    offset: f32,
    support: usize,
    residual: f32,
    covariance: Option<Vec<f32>>,
}

struct Cluster {
    normal: [f32; 3],
    offset: f32,
    members: Vec<Member>,
}

impl Cluster {
    fn new(member: Member) -> Self {
        Self {
            normal: member.normal,
            offset: member.offset,
            members: vec![member],
        }
    }

    /// Keep the best-supported fit per seed.
    fn push(&mut self, member: Member) {
        self.members.push(member);
        self.members
            .sort_by_key(|member| std::cmp::Reverse(member.support));
        let count = self.members.len() as f32;
        let mut normal = [0.0f32; 3];
        let mut offset = 0.0f32;
        for member in &self.members {
            for axis in 0..3 {
                normal[axis] += member.normal[axis];
            }
            offset += member.offset;
        }
        let length = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
        if length > 1.0e-9 {
            for axis in 0..3 {
                self.normal[axis] = normal[axis] / length;
            }
        }
        self.offset = offset / count;
    }
}

/// Fit dominant planes by sequential RANSAC.
pub fn fit_planes(evidence: &Evidence, options: PlaneOptions) -> Vec<Primitive> {
    let tolerance = options.tolerance_m / evidence.gauge.scale_m_per_unit.max(1.0e-6);
    let points: Vec<[f32; 3]> = evidence.points.iter().map(|point| point.xyz).collect();
    let normals: Vec<Option<[f32; 3]>> = evidence.points.iter().map(|point| point.normal).collect();
    let mut used = vec![false; points.len()];
    let mut planes = Vec::new();
    let mut seed = options.seed;
    for _ in 0..options.max_planes {
        let available: Vec<usize> = (0..points.len()).filter(|index| !used[*index]).collect();
        if available.len() < options.min_support {
            break;
        }
        // Sample triplets from one spatial cell. Global uniform triplets are
        // proportional to point count, so a dense floor can hide sparse walls.
        let cells = Cells::build(&points, &used, (tolerance * 8.0).max(1.0e-3));
        let mut best: Option<([f32; 3], f32, Vec<usize>, f32)> = None;
        for _ in 0..options.iterations {
            let Some([a, b, c]) = cells.sample(&mut seed) else {
                continue;
            };
            // Coherent hypotheses: sampled normals must agree. This keeps a
            // noisy normal from seeding a plane that its own surface rejects.
            let reference = normals[a].or(normals[b]).or(normals[c]);
            if options.normal_cos > 0.0 {
                if let Some(reference) = reference {
                    let coherent = [a, b, c].iter().all(|&index| {
                        normals[index].is_none_or(|normal| dot(normal, reference).abs() >= 0.8)
                    });
                    if !coherent {
                        continue;
                    }
                }
            }
            let normal = cross(sub(points[b], points[a]), sub(points[c], points[a]));
            let length = dot(normal, normal).sqrt();
            if length < 1.0e-6 {
                continue;
            }
            let normal = [normal[0] / length, normal[1] / length, normal[2] / length];
            let offset = -dot(normal, points[a]);
            let mut inliers = Vec::new();
            let mut residual = 0.0f32;
            for &index in &available {
                let distance = dot(normal, points[index]) + offset;
                if distance.abs() > tolerance {
                    continue;
                }
                if normals[index].is_some_and(|point_normal| {
                    dot(point_normal, normal).abs() < options.normal_cos
                }) {
                    continue;
                }
                inliers.push(index);
                residual += distance.abs();
            }
            if inliers.len() < options.min_support {
                continue;
            }
            residual /= inliers.len() as f32;
            if best
                .as_ref()
                .is_none_or(|(_, _, current, _)| inliers.len() > current.len())
            {
                best = Some((normal, offset, inliers, residual));
            }
        }
        let Some((mut normal, mut offset, inliers, residual)) = best else {
            break;
        };
        // Canonical sign: the largest absolute component is positive. This
        // makes duplicate/opposite plane hypotheses comparable.
        let axis = (0..3)
            .max_by(|&a, &b| normal[a].abs().partial_cmp(&normal[b].abs()).unwrap())
            .unwrap();
        if normal[axis] < 0.0 {
            normal = [-normal[0], -normal[1], -normal[2]];
            offset = -offset;
        }
        if planes.iter().any(|plane| match plane {
            Primitive::Plane {
                normal: other,
                offset: other_offset,
                ..
            } => {
                dot(normal, *other).abs() > 0.95 && (offset - other_offset).abs() < tolerance * 3.0
            }
            _ => false,
        }) {
            for index in &inliers {
                used[*index] = true;
            }
            continue;
        }
        let covariance = plane_covariance(&points, &inliers, tolerance, residual);
        for index in &inliers {
            used[*index] = true;
        }
        planes.push(Primitive::Plane {
            normal,
            offset,
            support: inliers.len(),
            residual,
            covariance,
            provenance: Provenance::Inferred,
        });
    }
    planes
}

/// Occupied spatial cells over unused points.
struct Cells {
    keys: Vec<[i32; 3]>,
    members: BTreeMap<[i32; 3], Vec<usize>>,
}

impl Cells {
    fn build(points: &[[f32; 3]], used: &[bool], size: f32) -> Self {
        let mut members: BTreeMap<[i32; 3], Vec<usize>> = BTreeMap::new();
        for (index, point) in points.iter().enumerate() {
            if used[index] {
                continue;
            }
            let key = [
                (point[0] / size).floor() as i32,
                (point[1] / size).floor() as i32,
                (point[2] / size).floor() as i32,
            ];
            members.entry(key).or_default().push(index);
        }
        let keys = members.keys().copied().collect();
        Self { keys, members }
    }

    fn sample(&self, seed: &mut u64) -> Option<[usize; 3]> {
        if self.keys.is_empty() {
            return None;
        }
        for _ in 0..32 {
            let key = self.keys[(next(seed) as usize) % self.keys.len()];
            let members = &self.members[&key];
            if members.len() < 3 {
                continue;
            }
            let a = members[(next(seed) as usize) % members.len()];
            let mut b = members[(next(seed) as usize) % members.len()];
            while b == a {
                b = members[(next(seed) as usize) % members.len()];
            }
            let mut c = members[(next(seed) as usize) % members.len()];
            while c == a || c == b {
                c = members[(next(seed) as usize) % members.len()];
            }
            return Some([a, b, c]);
        }
        None
    }
}

/// Vertical-cylinder options.
#[derive(Clone, Copy, Debug)]
pub struct CylinderOptions {
    pub max_cylinders: usize,
    pub radial_tolerance_m: f32,
    pub min_support: usize,
    pub iterations: usize,
    pub seed: u64,
    pub radius_range: [f32; 2],
    /// Minimum |normal · radial| for a point with a normal.
    pub normal_cos: f32,
    /// Maximum |normal · gravity| for a side-surface candidate.
    pub axis_cos: f32,
    /// A post is a compact segment, not a tube through the whole volume.
    pub max_height_m: f32,
    /// Minimum occupied fraction of 12 angular bins.
    pub min_angular_coverage: f32,
    /// Minimum measured height extent for a post.
    pub min_height_m: f32,
}

impl Default for CylinderOptions {
    fn default() -> Self {
        Self {
            max_cylinders: 8,
            radial_tolerance_m: 0.05,
            min_support: 48,
            iterations: 1200,
            seed: 0x9e37_79b9,
            radius_range: [0.03, 1.5],
            normal_cos: 0.5,
            axis_cos: 0.6,
            max_height_m: 6.0,
            min_angular_coverage: 0.5,
            min_height_m: 0.5,
        }
    }
}

/// Fit cylinders whose axis is parallel to gravity.
///
/// Posts are vertical circles in the plane perpendicular to gravity. Local
/// 3x3-cell triplets form circle hypotheses; support is scored globally with
/// a radial-normal gate, then refined by algebraic least squares. Covariance
/// is not yet estimated.
pub fn fit_vertical_cylinders(
    evidence: &Evidence,
    gravity: [f32; 3],
    options: CylinderOptions,
) -> Vec<Primitive> {
    let length = dot(gravity, gravity).sqrt();
    if length < 1.0e-9 || evidence.points.is_empty() {
        return Vec::new();
    }
    let gravity = [
        gravity[0] / length,
        gravity[1] / length,
        gravity[2] / length,
    ];
    let helper = if gravity[0].abs() < 0.9 {
        [1.0, 0.0, 0.0]
    } else {
        [0.0, 0.0, 1.0]
    };
    let u = normalize(cross(gravity, helper));
    let v = cross(gravity, u);
    let tolerance = options.radial_tolerance_m / evidence.gauge.scale_m_per_unit.max(1.0e-6);
    let points: Vec<[f32; 3]> = evidence.points.iter().map(|point| point.xyz).collect();
    let normals: Vec<Option<[f32; 3]>> = evidence.points.iter().map(|point| point.normal).collect();
    let flat: Vec<[f32; 2]> = points
        .iter()
        .map(|point| [dot(*point, u), dot(*point, v)])
        .collect();
    let height: Vec<f32> = points.iter().map(|point| dot(*point, gravity)).collect();
    let side = |index: usize| {
        normals[index].is_none_or(|normal| dot(normal, gravity).abs() <= options.axis_cos)
    };
    let mut used: Vec<bool> = (0..points.len()).map(|index| !side(index)).collect();
    let mut cylinders = Vec::new();
    let mut state = options.seed;
    for _ in 0..options.max_cylinders {
        let available: Vec<usize> = (0..points.len()).filter(|index| !used[*index]).collect();
        if available.len() < options.min_support {
            break;
        }
        let cells = CircleCells::build(&flat, &used, 1.0);
        let max_height = options.max_height_m / evidence.gauge.scale_m_per_unit.max(1.0e-6);
        let mut best: Option<(f32, f32, f32, Vec<usize>, f32, f32, f32)> = None;
        for _ in 0..options.iterations {
            let Some([a, b, c]) = cells.sample(&mut state) else {
                continue;
            };
            let Some((center, radius)) = circle_through(flat[a], flat[b], flat[c]) else {
                continue;
            };
            if radius < options.radius_range[0] || radius > options.radius_range[1] {
                continue;
            }
            let mut inliers = Vec::new();
            let mut residual = 0.0f32;
            let mut min_height = f32::INFINITY;
            let mut max_height_seen = f32::NEG_INFINITY;
            for &index in &available {
                let delta = [flat[index][0] - center[0], flat[index][1] - center[1]];
                let distance = (delta[0] * delta[0] + delta[1] * delta[1]).sqrt();
                if (distance - radius).abs() > tolerance {
                    continue;
                }
                if options.normal_cos > 0.0
                    && normals[index].is_some_and(|normal| {
                        let radial = [
                            u[0] * delta[0] + v[0] * delta[1],
                            u[1] * delta[0] + v[1] * delta[1],
                            u[2] * delta[0] + v[2] * delta[1],
                        ];
                        let norm = dot(radial, radial).sqrt();
                        norm < 1.0e-9 || dot(normal, radial).abs() / norm < options.normal_cos
                    })
                {
                    continue;
                }
                min_height = min_height.min(height[index]);
                max_height_seen = max_height_seen.max(height[index]);
                inliers.push(index);
                residual += (distance - radius).abs();
            }
            if inliers.len() < options.min_support || max_height_seen - min_height > max_height {
                continue;
            }
            residual /= inliers.len() as f32;
            if best
                .as_ref()
                .is_none_or(|(_, _, _, current, _, _, _)| inliers.len() > current.len())
            {
                best = Some((
                    center[0],
                    center[1],
                    radius,
                    inliers,
                    residual,
                    min_height,
                    max_height_seen,
                ));
            }
        }
        let Some((
            mut center_u,
            mut center_v,
            mut radius,
            mut inliers,
            mut residual,
            min_height,
            max_height_seen,
        )) = best
        else {
            break;
        };
        // Refine the circle on the inlier set; RANSAC triplets are noisy.
        for _ in 0..3 {
            let Some((center, fitted, next)) =
                refine_circle(&flat, &inliers, tolerance, options.radius_range)
            else {
                break;
            };
            center_u = center[0];
            center_v = center[1];
            radius = fitted;
            inliers = next;
            residual = inliers
                .iter()
                .map(|&index| {
                    let delta = [flat[index][0] - center_u, flat[index][1] - center_v];
                    ((delta[0] * delta[0] + delta[1] * delta[1]).sqrt() - radius).abs()
                })
                .sum::<f32>()
                / inliers.len().max(1) as f32;
        }
        inliers.retain(|&index| height[index] >= min_height && height[index] <= max_height_seen);
        if inliers.len() < options.min_support {
            break;
        }
        let mean_height =
            inliers.iter().map(|&index| height[index]).sum::<f32>() / inliers.len() as f32;
        for index in &inliers {
            used[*index] = true;
        }
        let coverage = angular_coverage(&flat, &inliers, center_u, center_v);
        if coverage < options.min_angular_coverage
            || max_height_seen - min_height < options.min_height_m
        {
            continue;
        }
        cylinders.push(Primitive::Cylinder {
            axis_point: [
                u[0] * center_u + v[0] * center_v + gravity[0] * mean_height,
                u[1] * center_u + v[1] * center_v + gravity[1] * mean_height,
                u[2] * center_u + v[2] * center_v + gravity[2] * mean_height,
            ],
            axis_direction: gravity,
            radius,
            support: inliers.len(),
            residual,
            height_range: Some([min_height, max_height_seen]),
            angular_coverage: Some(coverage),
            covariance: None,
            provenance: Provenance::Inferred,
        });
    }
    suppress_coaxial(cylinders)
}

fn angular_coverage(flat: &[[f32; 2]], inliers: &[usize], center_u: f32, center_v: f32) -> f32 {
    const BINS: usize = 12;
    let mut occupied = [false; BINS];
    for index in inliers {
        let du = flat[*index][0] - center_u;
        let dv = flat[*index][1] - center_v;
        let angle = dv.atan2(du);
        let bin = (((angle + std::f32::consts::PI) / (2.0 * std::f32::consts::PI)) * BINS as f32)
            .floor() as usize;
        occupied[bin.min(BINS - 1)] = true;
    }
    occupied.iter().filter(|value| **value).count() as f32 / BINS as f32
}

/// Keep the best-covered cylinder when two axes nearly coincide.
fn suppress_coaxial(mut cylinders: Vec<Primitive>) -> Vec<Primitive> {
    cylinders.sort_by(|left, right| {
        let score = |cylinder: &Primitive| match cylinder {
            Primitive::Cylinder {
                support,
                angular_coverage,
                ..
            } => *support as f32 * angular_coverage.unwrap_or(1.0),
            _ => 0.0,
        };
        score(right).total_cmp(&score(left))
    });
    let mut kept: Vec<Primitive> = Vec::new();
    for cylinder in cylinders {
        let Primitive::Cylinder {
            axis_point,
            axis_direction,
            radius,
            ..
        } = &cylinder
        else {
            continue;
        };
        let duplicate = kept.iter().any(|other| {
            let Primitive::Cylinder {
                axis_point: other_point,
                axis_direction: other_direction,
                radius: other_radius,
                ..
            } = other
            else {
                return false;
            };
            if dot(*axis_direction, *other_direction).abs() < 0.99 {
                return false;
            }
            let delta = [
                axis_point[0] - other_point[0],
                axis_point[1] - other_point[1],
                axis_point[2] - other_point[2],
            ];
            // Remove the component along the axis: coaxial distance only.
            let along = dot(delta, *axis_direction);
            let perpendicular = [
                delta[0] - axis_direction[0] * along,
                delta[1] - axis_direction[1] * along,
                delta[2] - axis_direction[2] * along,
            ];
            dot(perpendicular, perpendicular).sqrt() < 1.5 * radius.max(*other_radius)
        });
        if !duplicate {
            kept.push(cylinder);
        }
    }
    kept
}

fn normalize(value: [f32; 3]) -> [f32; 3] {
    let length = dot(value, value).sqrt();
    if length < 1.0e-9 {
        [0.0, 0.0, 0.0]
    } else {
        [value[0] / length, value[1] / length, value[2] / length]
    }
}

/// Circle through three 2-D points; `None` when near-collinear.
fn circle_through(a: [f32; 2], b: [f32; 2], c: [f32; 2]) -> Option<([f32; 2], f32)> {
    let d = 2.0 * (a[0] * (b[1] - c[1]) + b[0] * (c[1] - a[1]) + c[0] * (a[1] - b[1]));
    if d.abs() < 1.0e-5 {
        return None;
    }
    let a2 = a[0] * a[0] + a[1] * a[1];
    let b2 = b[0] * b[0] + b[1] * b[1];
    let c2 = c[0] * c[0] + c[1] * c[1];
    let center = [
        (a2 * (b[1] - c[1]) + b2 * (c[1] - a[1]) + c2 * (a[1] - b[1])) / d,
        (a2 * (c[0] - b[0]) + b2 * (a[0] - c[0]) + c2 * (b[0] - a[0])) / d,
    ];
    let radius = ((a[0] - center[0]).powi(2) + (a[1] - center[1]).powi(2)).sqrt();
    Some((center, radius))
}

/// Algebraic circle fit (Kasa) on a support set, then re-score inliers.
fn refine_circle(
    flat: &[[f32; 2]],
    inliers: &[usize],
    tolerance: f32,
    radius_range: [f32; 2],
) -> Option<([f32; 2], f32, Vec<usize>)> {
    if inliers.len() < 3 {
        return None;
    }
    let mut n = 0.0f64;
    let mut su = 0.0f64;
    let mut sv = 0.0f64;
    let mut suu = 0.0f64;
    let mut svv = 0.0f64;
    let mut suv = 0.0f64;
    let mut sz = 0.0f64;
    let mut suz = 0.0f64;
    let mut svz = 0.0f64;
    for &index in inliers {
        let u = flat[index][0] as f64;
        let v = flat[index][1] as f64;
        let z = u * u + v * v;
        n += 1.0;
        su += u;
        sv += v;
        suu += u * u;
        svv += v * v;
        suv += u * v;
        sz += z;
        suz += u * z;
        svz += v * z;
    }
    let matrix = [
        [2.0 * su, 2.0 * sv, n],
        [2.0 * suu, 2.0 * suv, su],
        [2.0 * suv, 2.0 * svv, sv],
    ];
    let inverse = invert3(&matrix)?;
    let rhs = [sz, suz, svz];
    let solution = [
        inverse[0][0] * rhs[0] + inverse[0][1] * rhs[1] + inverse[0][2] * rhs[2],
        inverse[1][0] * rhs[0] + inverse[1][1] * rhs[1] + inverse[1][2] * rhs[2],
        inverse[2][0] * rhs[0] + inverse[2][1] * rhs[1] + inverse[2][2] * rhs[2],
    ];
    let center = [solution[0] as f32, solution[1] as f32];
    let radius_sq = solution[2] + solution[0] * solution[0] + solution[1] * solution[1];
    if radius_sq <= 0.0 {
        return None;
    }
    let radius = radius_sq.sqrt() as f32;
    if radius < radius_range[0] || radius > radius_range[1] {
        return None;
    }
    let next: Vec<usize> = (0..flat.len())
        .filter(|&index| {
            let delta = [flat[index][0] - center[0], flat[index][1] - center[1]];
            ((delta[0] * delta[0] + delta[1] * delta[1]).sqrt() - radius).abs() <= tolerance
        })
        .collect();
    Some((center, radius, next))
}

/// Occupied 2-D cells with 3x3 neighbourhood sampling for circle triplets.
struct CircleCells {
    keys: Vec<[i32; 2]>,
    members: BTreeMap<[i32; 2], Vec<usize>>,
}

impl CircleCells {
    fn build(flat: &[[f32; 2]], used: &[bool], size: f32) -> Self {
        let mut members: BTreeMap<[i32; 2], Vec<usize>> = BTreeMap::new();
        for (index, point) in flat.iter().enumerate() {
            if used[index] {
                continue;
            }
            let key = [
                (point[0] / size).floor() as i32,
                (point[1] / size).floor() as i32,
            ];
            members.entry(key).or_default().push(index);
        }
        let keys = members.keys().copied().collect();
        Self { keys, members }
    }

    fn sample(&self, seed: &mut u64) -> Option<[usize; 3]> {
        if self.keys.is_empty() {
            return None;
        }
        for _ in 0..32 {
            let key = self.keys[(next(seed) as usize) % self.keys.len()];
            let mut pool = Vec::new();
            for du in -1..=1 {
                for dv in -1..=1 {
                    if let Some(members) = self
                        .members
                        .get(&[key[0].saturating_add(du), key[1].saturating_add(dv)])
                    {
                        pool.extend_from_slice(members);
                    }
                }
            }
            if pool.len() < 3 {
                continue;
            }
            let a = pool[(next(seed) as usize) % pool.len()];
            let mut b = pool[(next(seed) as usize) % pool.len()];
            while b == a {
                b = pool[(next(seed) as usize) % pool.len()];
            }
            let mut c = pool[(next(seed) as usize) % pool.len()];
            while c == a || c == b {
                c = pool[(next(seed) as usize) % pool.len()];
            }
            return Some([a, b, c]);
        }
        None
    }
}

fn plane_covariance(
    points: &[[f32; 3]],
    inliers: &[usize],
    tolerance: f32,
    residual: f32,
) -> Option<Vec<f32>> {
    let mut normal = [[0.0f64; 4]; 4];
    let mut mean = [0.0f64; 4];
    for &index in inliers {
        let row = [
            points[index][0] as f64,
            points[index][1] as f64,
            points[index][2] as f64,
            1.0,
        ];
        for a in 0..4 {
            mean[a] += row[a];
            for b in 0..4 {
                normal[a][b] += row[a] * row[b];
            }
        }
    }
    let count = inliers.len() as f64;
    let mut centered = [[0.0f64; 4]; 4];
    for a in 0..4 {
        for b in 0..4 {
            centered[a][b] = normal[a][b] - mean[a] * mean[b] / count;
        }
    }
    let inverse = invert4(&centered)?;
    let sigma2 = (residual as f64 / tolerance as f64).max(1.0e-6);
    let mut output = Vec::with_capacity(16);
    for row in inverse {
        for value in row {
            output.push((value * sigma2) as f32);
        }
    }
    Some(output)
}

fn invert3(matrix: &[[f64; 3]; 3]) -> Option<[[f64; 3]; 3]> {
    let determinant = matrix[0][0] * (matrix[1][1] * matrix[2][2] - matrix[1][2] * matrix[2][1])
        - matrix[0][1] * (matrix[1][0] * matrix[2][2] - matrix[1][2] * matrix[2][0])
        + matrix[0][2] * (matrix[1][0] * matrix[2][1] - matrix[1][1] * matrix[2][0]);
    if determinant.abs() < 1.0e-12 {
        return None;
    }
    Some([
        [
            (matrix[1][1] * matrix[2][2] - matrix[1][2] * matrix[2][1]) / determinant,
            (matrix[0][2] * matrix[2][1] - matrix[0][1] * matrix[2][2]) / determinant,
            (matrix[0][1] * matrix[1][2] - matrix[0][2] * matrix[1][1]) / determinant,
        ],
        [
            (matrix[1][2] * matrix[2][0] - matrix[1][0] * matrix[2][2]) / determinant,
            (matrix[0][0] * matrix[2][2] - matrix[0][2] * matrix[2][0]) / determinant,
            (matrix[0][2] * matrix[1][0] - matrix[0][0] * matrix[1][2]) / determinant,
        ],
        [
            (matrix[1][0] * matrix[2][1] - matrix[1][1] * matrix[2][0]) / determinant,
            (matrix[0][1] * matrix[2][0] - matrix[0][0] * matrix[2][1]) / determinant,
            (matrix[0][0] * matrix[1][1] - matrix[0][1] * matrix[1][0]) / determinant,
        ],
    ])
}

fn invert4(matrix: &[[f64; 4]; 4]) -> Option<[[f64; 4]; 4]> {
    let mut a = *matrix;
    let mut inverse = [[0.0f64; 4]; 4];
    for (index, row) in inverse.iter_mut().enumerate() {
        row[index] = 1.0;
    }
    for column in 0..4 {
        let pivot = (column..4).max_by(|&left, &right| {
            a[left][column]
                .abs()
                .partial_cmp(&a[right][column].abs())
                .unwrap()
        })?;
        if a[pivot][column].abs() < 1.0e-12 {
            return None;
        }
        if pivot != column {
            a.swap(pivot, column);
            inverse.swap(pivot, column);
        }
        let scale = a[column][column];
        for value in &mut a[column] {
            *value /= scale;
        }
        for value in &mut inverse[column] {
            *value /= scale;
        }
        for row in 0..4 {
            if row == column {
                continue;
            }
            let factor = a[row][column];
            for index in 0..4 {
                a[row][index] -= factor * a[column][index];
                inverse[row][index] -= factor * inverse[column][index];
            }
        }
    }
    Some(inverse)
}

fn next(seed: &mut u64) -> u64 {
    *seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
    *seed
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use rheo_evidence::{Evidence, EvidencePoint, Gauge};

    fn cloud_evidence(count: usize, seed: u64, spread: f32) -> Evidence {
        let mut evidence = Evidence::new(
            "mdl",
            "synthetic",
            Gauge {
                scale_m_per_unit: 1.0,
                camera_height_m: 1.6,
            },
        );
        let mut state = seed;
        for _ in 0..count {
            let mut value = || {
                state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
                ((state >> 40) as f32) / ((1u64 << 24) as f32)
            };
            evidence.points.push(EvidencePoint {
                xyz: [
                    (value() - 0.5) * spread,
                    (value() - 0.5) * spread,
                    (value() - 0.5) * spread,
                ],
                rgb: [0; 3],
                covariance: None,
                observations: Vec::new(),
                reprojection_error: None,
                normal: None,
                provenance: Provenance::Observed,
            });
        }
        evidence
    }

    #[test]
    fn partial_arc_is_rejected_as_a_cylinder() {
        let mut evidence = Evidence::new(
            "arc",
            "synthetic",
            Gauge {
                scale_m_per_unit: 1.0,
                camera_height_m: 1.6,
            },
        );
        for index in 0..200 {
            let angle = -0.5 + index as f32 / 200.0 * 1.0;
            let normal = [angle.cos(), 0.0, angle.sin()];
            evidence.points.push(EvidencePoint {
                xyz: [
                    0.7 + 0.25 * normal[0],
                    -1.0 + (index % 9) as f32 * 0.25,
                    -0.4 + 0.25 * normal[2],
                ],
                rgb: [0; 3],
                covariance: None,
                observations: Vec::new(),
                reprojection_error: None,
                normal: Some(normal),
                provenance: Provenance::Observed,
            });
        }
        let cylinders = fit_vertical_cylinders(
            &evidence,
            [0.0, 1.0, 0.0],
            CylinderOptions {
                max_cylinders: 2,
                radial_tolerance_m: 0.02,
                min_support: 32,
                iterations: 800,
                radius_range: [0.1, 0.5],
                ..Default::default()
            },
        );
        assert!(cylinders.is_empty(), "{cylinders:?}");
    }

    #[test]
    fn mdl_cylinder_selects_a_post_against_background() {
        let mut evidence = cloud_evidence(1200, 53, 8.0);
        let center = [0.7f32, -0.4];
        let radius = 0.25f32;
        for index in 0..400 {
            let angle = index as f32 / 400.0 * std::f32::consts::TAU;
            let normal = [angle.cos(), 0.0, angle.sin()];
            evidence.points.push(EvidencePoint {
                xyz: [
                    center[0] + radius * normal[0],
                    -1.0 + (index % 9) as f32 * 0.25,
                    center[1] + radius * normal[2],
                ],
                rgb: [0; 3],
                covariance: None,
                observations: Vec::new(),
                reprojection_error: None,
                normal: Some(normal),
                provenance: Provenance::Observed,
            });
        }
        let selection = select_cylinder_count(
            &evidence,
            [0.0, 1.0, 0.0],
            CylinderOptions {
                max_cylinders: 3,
                radial_tolerance_m: 0.03,
                min_support: 32,
                iterations: 800,
                radius_range: [0.1, 0.5],
                ..Default::default()
            },
            3,
        );
        assert!(selection.selected >= 1, "{selection:?}");
        assert!(selection.supports[0] > 100, "{selection:?}");
    }

    #[test]
    fn surface_null_keeps_height_and_scatters_rings() {
        let mut evidence = cloud_evidence(200, 71, 8.0);
        for point in &mut evidence.points {
            point.xyz[1] = 0.5;
        }
        let null = surface_preserving_null(&evidence, [0.0, 1.0, 0.0], 0.1, 7);
        assert!(
            null.points
                .iter()
                .all(|point| (point.xyz[1] - 0.5).abs() < 1.0e-4)
        );
        assert!(null.points.iter().all(|point| point.normal.is_none()));
    }

    #[test]
    fn mdl_cylinder_rejects_a_structureless_cloud() {
        let evidence = cloud_evidence(4000, 61, 8.0);
        let selection = select_cylinder_count(
            &evidence,
            [0.0, 1.0, 0.0],
            CylinderOptions {
                max_cylinders: 4,
                radial_tolerance_m: 0.03,
                min_support: 32,
                iterations: 600,
                radius_range: [0.05, 0.5],
                ..Default::default()
            },
            4,
        );
        assert_eq!(selection.selected, 0, "{selection:?}");
    }

    #[test]
    fn mdl_rejects_a_structureless_cloud() {
        let evidence = cloud_evidence(4000, 31, 10.0);
        let selection = select_plane_count(
            &evidence,
            PlaneOptions {
                tolerance_m: 0.05,
                min_support: 32,
                iterations: 600,
                ..Default::default()
            },
            5,
        );
        assert_eq!(selection.selected, 0, "{selection:?}");
    }

    #[test]
    fn mdl_selects_walls_against_background() {
        let mut evidence = cloud_evidence(1200, 41, 10.0);
        for index in 0..600 {
            let x = (index % 25) as f32 * 0.2 - 2.4;
            let z = (index / 25) as f32 * 0.2;
            evidence.points.push(EvidencePoint {
                xyz: [x, 0.0, z],
                rgb: [0; 3],
                covariance: None,
                observations: Vec::new(),
                reprojection_error: None,
                normal: None,
                provenance: Provenance::Observed,
            });
            evidence.points.push(EvidencePoint {
                xyz: [0.0, x, z],
                rgb: [0; 3],
                covariance: None,
                observations: Vec::new(),
                reprojection_error: None,
                normal: None,
                provenance: Provenance::Observed,
            });
        }
        let selection = select_plane_count(
            &evidence,
            PlaneOptions {
                tolerance_m: 0.05,
                min_support: 32,
                iterations: 800,
                ..Default::default()
            },
            4,
        );
        assert!(selection.selected >= 2, "{selection:?}");
        assert!(
            selection
                .supports
                .iter()
                .take(2)
                .all(|support| *support > 200),
            "{selection:?}"
        );
    }

    #[test]
    fn normal_gate_rejects_wrong_normals() {
        let mut evidence = Evidence::new(
            "normals",
            "synthetic",
            Gauge {
                scale_m_per_unit: 1.0,
                camera_height_m: 1.6,
            },
        );
        for index in 0..200 {
            evidence.points.push(EvidencePoint {
                xyz: [(index % 20) as f32 * 0.1, 0.0, (index / 20) as f32 * 0.1],
                rgb: [0; 3],
                covariance: None,
                observations: Vec::new(),
                reprojection_error: None,
                normal: Some([1.0, 0.0, 0.0]),
                provenance: Provenance::Observed,
            });
        }
        let open = fit_planes(
            &evidence,
            PlaneOptions {
                max_planes: 2,
                tolerance_m: 0.02,
                min_support: 32,
                iterations: 400,
                normal_cos: 0.0,
                ..Default::default()
            },
        );
        assert!(!open.is_empty());
        let gated = fit_planes(
            &evidence,
            PlaneOptions {
                max_planes: 2,
                tolerance_m: 0.02,
                min_support: 32,
                iterations: 400,
                normal_cos: 0.5,
                ..Default::default()
            },
        );
        assert!(gated.is_empty(), "{gated:?}");
    }

    #[test]
    fn vertical_cylinder_is_recovered() {
        let mut evidence = Evidence::new(
            "cylinder",
            "synthetic",
            Gauge {
                scale_m_per_unit: 1.0,
                camera_height_m: 1.6,
            },
        );
        let center = [0.7f32, -0.4];
        let radius = 0.25f32;
        for index in 0..300 {
            let angle = index as f32 / 300.0 * std::f32::consts::TAU;
            let normal = [angle.cos(), 0.0, angle.sin()];
            evidence.points.push(EvidencePoint {
                xyz: [
                    center[0] + radius * normal[0],
                    -1.0 + (index % 7) as f32 * 0.3,
                    center[1] + radius * normal[2],
                ],
                rgb: [0; 3],
                covariance: None,
                observations: Vec::new(),
                reprojection_error: None,
                normal: Some(normal),
                provenance: Provenance::Observed,
            });
        }
        let cylinders = fit_vertical_cylinders(
            &evidence,
            [0.0, 1.0, 0.0],
            CylinderOptions {
                max_cylinders: 2,
                radial_tolerance_m: 0.02,
                min_support: 64,
                iterations: 800,
                radius_range: [0.1, 0.5],
                ..Default::default()
            },
        );
        assert!(!cylinders.is_empty(), "{cylinders:?}");
        match &cylinders[0] {
            Primitive::Cylinder {
                axis_point,
                axis_direction,
                radius: fitted,
                support,
                ..
            } => {
                assert!((fitted - radius).abs() < 0.03, "{fitted}");
                assert!((axis_point[0] - center[0]).abs() < 0.03, "{axis_point:?}");
                assert!((axis_point[2] - center[1]).abs() < 0.03, "{axis_point:?}");
                assert!((axis_direction[1] - 1.0).abs() < 1.0e-3);
                assert!(*support >= 250, "{support}");
            }
            other => panic!("expected cylinder, got {other:?}"),
        }
    }

    #[test]
    fn stable_fit_keeps_planes_found_by_a_quorum() {
        let mut evidence = Evidence::new(
            "synthetic",
            "synthetic",
            Gauge {
                scale_m_per_unit: 1.0,
                camera_height_m: 1.6,
            },
        );
        let mut seed = 7u64;
        for _ in 0..200 {
            let x = (next(&mut seed) % 1000) as f32 / 1000.0 * 4.0 - 2.0;
            let z = (next(&mut seed) % 1000) as f32 / 1000.0 * 4.0;
            evidence.points.push(EvidencePoint {
                xyz: [x, 0.0, z],
                rgb: [0; 3],
                covariance: None,
                observations: Vec::new(),
                reprojection_error: None,
                normal: None,
                provenance: Provenance::Observed,
            });
            evidence.points.push(EvidencePoint {
                xyz: [1.0, x, z],
                rgb: [0; 3],
                covariance: None,
                observations: Vec::new(),
                reprojection_error: None,
                normal: None,
                provenance: Provenance::Observed,
            });
        }
        let (planes, report) = fit_planes_stable(
            &evidence,
            PlaneOptions {
                max_planes: 4,
                tolerance_m: 0.05,
                min_support: 32,
                iterations: 400,
                ..Default::default()
            },
            3,
            2,
        );
        assert_eq!(report.seeds, 3);
        assert_eq!(report.quorum, 2);
        assert_eq!(report.per_seed.len(), 3);
        assert!(planes.len() >= 2, "{report:?}");
        assert!(report.planes.iter().all(|plane| plane.seeds >= 2));
    }

    #[test]
    fn two_synthetic_planes_are_found() {
        let mut evidence = Evidence::new(
            "synthetic",
            "synthetic",
            Gauge {
                scale_m_per_unit: 1.0,
                camera_height_m: 1.6,
            },
        );
        let mut seed = 7u64;
        for _ in 0..200 {
            let x = (next(&mut seed) % 1000) as f32 / 1000.0 * 4.0 - 2.0;
            let z = (next(&mut seed) % 1000) as f32 / 1000.0 * 4.0;
            evidence.points.push(EvidencePoint {
                xyz: [x, 0.0, z],
                rgb: [0; 3],
                covariance: None,
                observations: Vec::new(),
                reprojection_error: None,
                normal: None,
                provenance: Provenance::Observed,
            });
            evidence.points.push(EvidencePoint {
                xyz: [1.0, x, z],
                rgb: [0; 3],
                covariance: None,
                observations: Vec::new(),
                reprojection_error: None,
                normal: None,
                provenance: Provenance::Observed,
            });
        }
        let planes = fit_planes(&evidence, PlaneOptions::default());
        assert!(planes.len() >= 2, "{planes:?}");
        assert!(planes.iter().any(|plane| matches!(
            plane,
            Primitive::Plane { normal, .. } if normal[1].abs() > 0.99
        )));
    }
}
