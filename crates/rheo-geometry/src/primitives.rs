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
}

impl Default for PlaneOptions {
    fn default() -> Self {
        Self {
            max_planes: 8,
            tolerance_m: 0.05,
            min_support: 64,
            iterations: 800,
            seed: 0x9e37_79b9,
        }
    }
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
/// least `quorum` distinct seeds. Support and residual are medians over the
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
                    && dot(cluster.normal, *normal).abs() >= 0.995
                    && (cluster.offset - *offset).abs() <= tolerance * 2.0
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
                if distance.abs() <= tolerance {
                    inliers.push(index);
                    residual += distance.abs();
                }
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
