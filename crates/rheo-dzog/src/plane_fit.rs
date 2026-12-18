//! Robust plane/contact estimation from noisy depth samples (P1).
//!
//! Raw neighbour-cross normals are noise sensitive. This fits deterministic
//! RANSAC + covariance-weighted PCA planes over 3D samples, propagates plane
//! uncertainty, and scores dihedral/contact signs and plane spans. No scene
//! or genre branch appears here; the result is always an inferred relation.

use serde::{Deserialize, Serialize};

use crate::provenance::Origin;

/// Named prior: base inlier distance when no per-sample sigma is supplied.
pub const PLANE_INLIER_TOL_M: f32 = 0.04;
/// Named prior: per-sample sigma multiplier for the inlier radius.
pub const PLANE_SIGMA_SCALE: f32 = 2.5;
/// Named prior: minimum samples to claim a plane hypothesis.
pub const PLANE_MIN_INLIERS: usize = 6;
/// Named prior: deterministic RANSAC trials per plane hypothesis.
pub const PLANE_RANSAC_TRIALS: usize = 320;

/// One depth-lifted 3D sample with optional raw normal and uncertainty.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlaneSample {
    pub xyz: [f32; 3],
    pub normal: Option<[f32; 3]>,
    /// Per-sample depth/ray uncertainty in metres (0 = use default prior).
    pub sigma: f32,
}

/// Fitted plane relation `normal · p + offset = 0`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlaneFit {
    pub normal: [f32; 3],
    pub offset: f32,
    /// Weighted centroid of the inlier support.
    pub centroid: [f32; 3],
    /// Indices of supporting samples in the input slice.
    pub inliers: Vec<usize>,
    pub rms_m: f32,
    /// Approximate support diameter in the plane (metres).
    pub span_m: f32,
    /// Propagated normal uncertainty (radians, small-angle estimate).
    pub normal_sigma_rad: f32,
    /// Propagated offset uncertainty (metres).
    pub offset_sigma_m: f32,
    pub confidence: f32,
    pub provenance: Origin,
}

/// Dihedral relation between two fitted planes.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlaneContact {
    /// Acute angle between plane normals in `[0, pi/2]`.
    pub dihedral_rad: f32,
    /// +1 when plane B's support lies on the +normal side of plane A,
    /// -1 on the negative side, 0 for coincident centroids.
    pub contact_sign: i8,
    pub confidence: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlaneFitOptions {
    pub inlier_tol_m: f32,
    pub sigma_scale: f32,
    pub min_inliers: usize,
    pub max_planes: usize,
    pub trials: usize,
    pub seed: u64,
}

impl Default for PlaneFitOptions {
    fn default() -> Self {
        Self {
            inlier_tol_m: PLANE_INLIER_TOL_M,
            sigma_scale: PLANE_SIGMA_SCALE,
            min_inliers: PLANE_MIN_INLIERS,
            max_planes: 12,
            trials: PLANE_RANSAC_TRIALS,
            seed: 0x9e37_79b9_7f4a_7c15,
        }
    }
}

struct DeterministicRng(u64);
impl DeterministicRng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    fn index(&mut self, bound: usize) -> usize {
        (self.next() % bound as u64) as usize
    }
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn normalize(v: [f32; 3]) -> Option<[f32; 3]> {
    let len = dot(v, v).sqrt();
    if !len.is_finite() || len <= 1.0e-8 {
        None
    } else {
        Some([v[0] / len, v[1] / len, v[2] / len])
    }
}

fn signed_distance(normal: [f32; 3], offset: f32, p: [f32; 3]) -> f32 {
    dot(normal, p) + offset
}

/// Symmetric 3x3 Jacobi eigen-decomposition, returns eigenvalues descending
/// and matching eigenvectors as columns.
fn eigen3_symmetric(mut a: [[f64; 3]; 3]) -> ([f64; 3], [[f64; 3]; 3]) {
    let mut v = [[1.0f64, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    for _ in 0..32 {
        let (mut p, mut q) = (0usize, 1usize);
        let mut max = a[0][1].abs();
        for (i, j) in [(0, 2), (1, 2)] {
            if a[i][j].abs() > max {
                max = a[i][j].abs();
                p = i;
                q = j;
            }
        }
        if max < 1.0e-12 {
            break;
        }
        let theta = 0.5 * (2.0 * a[p][q]).atan2(a[q][q] - a[p][p]);
        let (s, c) = theta.sin_cos();
        let mut j = [[1.0f64, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        j[p][p] = c;
        j[q][q] = c;
        j[p][q] = s;
        j[q][p] = -s;
        let jt = [
            [j[0][0], j[1][0], j[2][0]],
            [j[0][1], j[1][1], j[2][1]],
            [j[0][2], j[1][2], j[2][2]],
        ];
        let mul = |x: [[f64; 3]; 3], y: [[f64; 3]; 3]| {
            let mut out = [[0.0f64; 3]; 3];
            for r in 0..3 {
                for c0 in 0..3 {
                    for k in 0..3 {
                        out[r][c0] += x[r][k] * y[k][c0];
                    }
                }
            }
            out
        };
        a = mul(mul(jt, a), j);
        v = mul(v, j);
    }
    let mut pairs = [
        (a[0][0], [v[0][0], v[1][0], v[2][0]]),
        (a[1][1], [v[0][1], v[1][1], v[2][1]]),
        (a[2][2], [v[0][2], v[1][2], v[2][2]]),
    ];
    pairs.sort_by(|x, y| y.0.total_cmp(&x.0));
    (
        [pairs[0].0, pairs[1].0, pairs[2].0],
        [pairs[0].1, pairs[1].1, pairs[2].1],
    )
}

fn sample_weight(sample: &PlaneSample) -> f64 {
    let sigma = if sample.sigma.is_finite() && sample.sigma > 1.0e-4 {
        sample.sigma as f64
    } else {
        (PLANE_INLIER_TOL_M / PLANE_SIGMA_SCALE) as f64
    };
    1.0 / (sigma * sigma)
}

fn inlier_tolerance(sample: &PlaneSample, options: &PlaneFitOptions) -> f32 {
    let sigma = if sample.sigma.is_finite() && sample.sigma > 0.0 {
        sample.sigma
    } else {
        0.0
    };
    options.inlier_tol_m.max(options.sigma_scale * sigma)
}

/// Refit a weighted PCA plane on the given member indices and recompute
/// inliers within the sample tolerances. Returns `None` for degenerate fits.
fn refit_plane(
    samples: &[PlaneSample],
    members: &[usize],
    options: &PlaneFitOptions,
) -> Option<PlaneFit> {
    if members.len() < 3 {
        return None;
    }
    let mut weight_sum = 0.0f64;
    let mut centroid = [0.0f64; 3];
    for &index in members {
        let w = sample_weight(&samples[index]);
        weight_sum += w;
        for axis in 0..3 {
            centroid[axis] += samples[index].xyz[axis] as f64 * w;
        }
    }
    if weight_sum <= 0.0 {
        return None;
    }
    for value in &mut centroid {
        *value /= weight_sum;
    }
    let mut cov = [[0.0f64; 3]; 3];
    for &index in members {
        let w = sample_weight(&samples[index]);
        let d = [
            samples[index].xyz[0] as f64 - centroid[0],
            samples[index].xyz[1] as f64 - centroid[1],
            samples[index].xyz[2] as f64 - centroid[2],
        ];
        for i in 0..3 {
            for j in 0..3 {
                cov[i][j] += w * d[i] * d[j];
            }
        }
    }
    for row in &mut cov {
        for value in row {
            *value /= weight_sum;
        }
    }
    let (eigenvalues, eigenvectors) = eigen3_symmetric(cov);
    let mut normal = [
        eigenvectors[2][0] as f32,
        eigenvectors[2][1] as f32,
        eigenvectors[2][2] as f32,
    ];
    normal = normalize(normal)?;
    // Orient using the measured sample normals when coherent; otherwise use
    // a deterministic canonical sign.
    let mut measured = [0.0f32; 3];
    for &index in members {
        if let Some(n) = samples[index].normal {
            if let Some(n) = normalize(n) {
                measured[0] += n[0];
                measured[1] += n[1];
                measured[2] += n[2];
            }
        }
    }
    if dot(measured, measured) > 1.0e-4 {
        if dot(normal, measured) < 0.0 {
            normal = [-normal[0], -normal[1], -normal[2]];
        }
    } else {
        for axis in 0..3 {
            if normal[axis].abs() > 1.0e-4 {
                if normal[axis] < 0.0 {
                    normal = [-normal[0], -normal[1], -normal[2]];
                }
                break;
            }
        }
    }
    let centroid = [centroid[0] as f32, centroid[1] as f32, centroid[2] as f32];
    let offset = -dot(normal, centroid);
    // Recompute inliers with the refitted plane.
    let mut inliers = Vec::new();
    let mut weighted_sq = 0.0f64;
    let mut total_weight = 0.0f64;
    for (index, sample) in samples.iter().enumerate() {
        let distance = signed_distance(normal, offset, sample.xyz).abs();
        if distance <= inlier_tolerance(sample, options) {
            let w = sample_weight(sample) as f64;
            inliers.push(index);
            weighted_sq += w * (distance as f64) * (distance as f64);
            total_weight += w;
        }
    }
    if inliers.len() < options.min_inliers {
        return None;
    }
    let rms_m = if total_weight > 0.0 {
        (weighted_sq / total_weight).sqrt() as f32
    } else {
        0.0
    };
    let l0 = eigenvalues[0].max(0.0);
    let l1 = eigenvalues[1].max(0.0);
    let l2 = eigenvalues[2].max(0.0);
    let span_m = 2.0 * (3.0 * (l0 + l1).max(0.0)).sqrt() as f32;
    let normal_sigma_rad = if l1 > 1.0e-12 {
        (l2 / l1).sqrt().atan() as f32
    } else {
        0.0
    };
    let offset_sigma_m = rms_m / (inliers.len() as f32).sqrt();
    let count_factor = inliers.len() as f32 / (inliers.len() as f32 + 4.0);
    let residual_factor = 1.0 / (1.0 + rms_m / options.inlier_tol_m.max(1.0e-4));
    let span_factor = if l1 > 1.0e-12 {
        ((l1 - l2).max(0.0) / l1) as f32
    } else {
        0.0
    };
    let confidence = (count_factor * residual_factor * span_factor.clamp(0.0, 1.0))
        .clamp(0.0, 1.0);
    Some(PlaneFit {
        normal,
        offset,
        centroid,
        inliers,
        rms_m,
        span_m,
        normal_sigma_rad,
        offset_sigma_m,
        confidence,
        provenance: Origin::Inferred,
    })
}

/// Unweighted PCA plane through positions, returning `(normal, offset,
/// centroid)`. For two points the normal is the component of `orient_hint`
/// perpendicular to the segment; for fewer than two points returns `None`.
pub fn fit_plane_positions(
    points: &[[f32; 3]],
    orient_hint: Option<[f32; 3]>,
) -> Option<([f32; 3], f32, [f32; 3])> {
    if points.len() < 2 {
        return None;
    }
    let mut centroid = [0.0f64; 3];
    for point in points {
        for axis in 0..3 {
            centroid[axis] += point[axis] as f64;
        }
    }
    for value in &mut centroid {
        *value /= points.len() as f64;
    }
    let centroid32 = [centroid[0] as f32, centroid[1] as f32, centroid[2] as f32];
    let normal = if points.len() == 2 {
        let segment = normalize(sub(points[1], points[0]))?;
        let hint = normalize(orient_hint?).unwrap_or([0.0, 0.0, 1.0]);
        let along = dot(hint, segment);
        let perpendicular = [
            hint[0] - segment[0] * along,
            hint[1] - segment[1] * along,
            hint[2] - segment[2] * along,
        ];
        normalize(perpendicular).or_else(|| {
            let helper = if segment[1].abs() < 0.8 {
                [0.0, 1.0, 0.0]
            } else {
                [1.0, 0.0, 0.0]
            };
            normalize(cross(segment, helper))
        })?
    } else {
        let mut cov = [[0.0f64; 3]; 3];
        for point in points {
            let d = [
                point[0] as f64 - centroid[0],
                point[1] as f64 - centroid[1],
                point[2] as f64 - centroid[2],
            ];
            for i in 0..3 {
                for j in 0..3 {
                    cov[i][j] += d[i] * d[j];
                }
            }
        }
        let (_, eigenvectors) = eigen3_symmetric(cov);
        let mut normal = normalize([
            eigenvectors[2][0] as f32,
            eigenvectors[2][1] as f32,
            eigenvectors[2][2] as f32,
        ])?;
        if let Some(hint) = orient_hint.and_then(normalize) {
            if dot(normal, hint) < 0.0 {
                normal = [-normal[0], -normal[1], -normal[2]];
            }
        }
        normal
    };
    let offset = -dot(normal, centroid32);
    Some((normal, offset, centroid32))
}

/// Fit up to `options.max_planes` planes deterministically from noisy samples.
pub fn fit_planes(
    samples: &[PlaneSample],
    options: &PlaneFitOptions,
) -> Result<Vec<PlaneFit>, String> {
    if !options.inlier_tol_m.is_finite() || options.inlier_tol_m <= 0.0 {
        return Err("plane fit inlier tolerance is invalid".into());
    }
    for sample in samples {
        if !sample.xyz.iter().all(|v| v.is_finite())
            || !sample.sigma.is_finite()
            || sample.sigma < 0.0
        {
            return Err("plane fit sample is not finite".into());
        }
    }
    if samples.len() < options.min_inliers {
        return Ok(Vec::new());
    }
    let mut assigned = vec![false; samples.len()];
    let mut planes = Vec::new();
    for plane_index in 0..options.max_planes {
        let remaining: Vec<usize> = (0..samples.len()).filter(|i| !assigned[*i]).collect();
        if remaining.len() < options.min_inliers {
            break;
        }
        let mut rng = DeterministicRng(
            options
                .seed
                .wrapping_add((plane_index as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15)),
        );
        let mut best: Option<(usize, Vec<usize>)> = None;
        for _ in 0..options.trials.max(1) {
            let a = remaining[rng.index(remaining.len())];
            let b = remaining[rng.index(remaining.len())];
            let c = remaining[rng.index(remaining.len())];
            if a == b || b == c || a == c {
                continue;
            }
            let ab = sub(samples[b].xyz, samples[a].xyz);
            let ac = sub(samples[c].xyz, samples[a].xyz);
            let Some(normal) = normalize(cross(ab, ac)) else {
                continue;
            };
            let offset = -dot(normal, samples[a].xyz);
            let mut inliers = Vec::new();
            for &index in &remaining {
                let sample = &samples[index];
                let distance = signed_distance(normal, offset, sample.xyz).abs();
                if distance <= inlier_tolerance(sample, options) {
                    if let Some(n) = sample.normal {
                        let facing = dot(normal, n).abs();
                        if facing < 0.5 && sample.normal.is_some() {
                            continue;
                        }
                    }
                    inliers.push(index);
                }
            }
            if inliers.len() < options.min_inliers {
                continue;
            }
            if best
                .as_ref()
                .is_none_or(|(count, _)| inliers.len() > *count)
            {
                best = Some((inliers.len(), inliers));
            }
        }
        let Some((_, mut members)) = best else {
            break;
        };
        let mut fitted = None;
        for _ in 0..3 {
            let Some(plane) = refit_plane(samples, &members, options) else {
                fitted = None;
                break;
            };
            let next = plane.inliers.clone();
            fitted = Some(plane);
            if next == members {
                break;
            }
            members = next;
        }
        let Some(plane) = fitted else {
            break;
        };
        // Keep a support when it explains new samples. Comparing normal and
        // origin offset alone falsely merges distant facets with similar
        // normals; novelty within the same inlier tolerance is the lawful test.
        let novel = plane
            .inliers
            .iter()
            .filter(|&&index| !assigned[index])
            .count();
        for &index in &plane.inliers {
            assigned[index] = true;
        }
        if novel >= options.min_inliers {
            planes.push(plane);
        }
    }
    Ok(planes)
}

/// Score the dihedral angle, contact side and confidence between two planes.
pub fn plane_contact(a: &PlaneFit, b: &PlaneFit) -> PlaneContact {
    let cosine = dot(a.normal, b.normal).clamp(-1.0, 1.0);
    let dihedral_rad = cosine.abs().clamp(0.0, 1.0).acos();
    let delta = sub(b.centroid, a.centroid);
    let side = dot(a.normal, delta);
    let contact_sign = if side > 1.0e-5 {
        1
    } else if side < -1.0e-5 {
        -1
    } else {
        0
    };
    let confidence = (a.confidence.min(b.confidence)
        * (dihedral_rad.sin().abs().max(0.25)))
        .clamp(0.0, 1.0);
    PlaneContact {
        dihedral_rad,
        contact_sign,
        confidence,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noisy_planar_wall_fits_plane_with_uncertainty() {
        let true_normal = normalize([0.15, 0.1, 1.0]).unwrap();
        let offset = -2.0f32;
        let mut samples = Vec::new();
        let mut state = 0x1234_5678u64;
        let mut next = || {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
            ((state >> 33) as f32 / (1u64 << 31) as f32) * 2.0 - 1.0
        };
        for ix in 0..20 {
            for iy in 0..15 {
                let x = ix as f32 * 0.1;
                let y = iy as f32 * 0.1;
                let z = (2.0 - true_normal[0] * x - true_normal[1] * y)
                    + next() * 0.02;
                let measured = normalize([
                    true_normal[0] + next() * 0.05,
                    true_normal[1] + next() * 0.05,
                    true_normal[2] + next() * 0.05,
                ])
                .unwrap();
                samples.push(PlaneSample {
                    xyz: [x, y, z],
                    normal: Some(measured),
                    sigma: 0.02,
                });
            }
        }
        let _ = offset;
        let planes = fit_planes(&samples, &PlaneFitOptions::default()).unwrap();
        assert_eq!(planes.len(), 1, "noisy planar wall must yield one plane");
        let plane = &planes[0];
        assert!(dot(plane.normal, true_normal) > 0.995, "{:?}", plane.normal);
        assert!(plane.inliers.len() >= 250, "inliers={}", plane.inliers.len());
        assert!(plane.rms_m < 0.03, "rms={}", plane.rms_m);
        assert!(plane.normal_sigma_rad > 0.0 && plane.normal_sigma_rad < 0.1);
        assert!(plane.offset_sigma_m > 0.0);
        assert!(plane.span_m > 1.5, "span={}", plane.span_m);
        assert!(plane.confidence > 0.6, "conf={}", plane.confidence);
        assert_eq!(plane.provenance, Origin::Inferred);
    }

    fn box_samples(noise: f32) -> Vec<PlaneSample> {
        let mut samples = Vec::new();
        let mut state = 0xfeed_faceu64;
        let mut next = || {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
            ((state >> 33) as f32 / (1u64 << 31) as f32) * 2.0 - 1.0
        };
        for axis in 0..3 {
            for sign in [-1.0f32, 1.0] {
                for i in 0..10 {
                    for j in 0..10 {
                        let u = i as f32 * 0.1 - 0.45;
                        let v = j as f32 * 0.1 - 0.45;
                        let mut xyz = [0.0f32; 3];
                        xyz[axis] = sign * 1.0 + next() * noise;
                        xyz[(axis + 1) % 3] = u + next() * noise;
                        xyz[(axis + 2) % 3] = v + next() * noise;
                        let mut normal = [0.0f32; 3];
                        normal[axis] = sign;
                        normal[(axis + 1) % 3] += next() * 0.05;
                        normal[(axis + 2) % 3] += next() * 0.05;
                        samples.push(PlaneSample {
                            xyz,
                            normal: Some(normalize(normal).unwrap()),
                            sigma: noise.max(0.01),
                        });
                    }
                }
            }
        }
        samples
    }

    #[test]
    fn noisy_box_recovers_all_six_faces() {
        let samples = box_samples(0.015);
        let planes = fit_planes(&samples, &PlaneFitOptions::default()).unwrap();
        assert_eq!(planes.len(), 6, "expected 6 box faces, got {}", planes.len());
        for plane in &planes {
            assert!(plane.confidence > 0.5, "conf={}", plane.confidence);
            assert!(plane.rms_m < 0.04, "rms={}", plane.rms_m);
            let dominant = plane
                .normal
                .iter()
                .map(|v| v.abs())
                .fold(0.0f32, f32::max);
            assert!(dominant > 0.97, "normal={:?}", plane.normal);
        }
        let mut parallel_pairs = 0usize;
        for a in 0..planes.len() {
            for b in (a + 1)..planes.len() {
                let contact = plane_contact(&planes[a], &planes[b]);
                if contact.dihedral_rad < 0.2 {
                    parallel_pairs += 1;
                }
            }
        }
        assert_eq!(parallel_pairs, 3, "box has three opposite-face pairs");
    }

    #[test]
    fn distant_facets_with_similar_normals_are_not_duplicate_planes() {
        let base = [0.0f32, 1.0, 0.0];
        let tilted = normalize([0.02f32, 1.0, 0.0]).unwrap();
        let mut samples = Vec::new();
        for ix in 0..8 {
            for iz in 0..8 {
                let x = 100.0 + ix as f32 * 0.1;
                let z = iz as f32 * 0.1;
                samples.push(PlaneSample {
                    xyz: [x, 0.0, z],
                    normal: Some(base),
                    sigma: 0.0,
                });
                let y = -(tilted[0] * x + tilted[2] * z) / tilted[1];
                samples.push(PlaneSample {
                    xyz: [x, y, z],
                    normal: Some(tilted),
                    sigma: 0.0,
                });
            }
        }
        let planes = fit_planes(&samples, &PlaneFitOptions::default()).unwrap();
        assert_eq!(
            planes.len(),
            2,
            "distant facets with similar normals must stay distinct, got {}",
            planes.len()
        );
    }

    #[test]
    fn two_plane_corner_scores_dihedral_and_contact_sign() {
        let mut samples = Vec::new();
        // Plane A: x = 0, normal +x; plane B: z = 0, normal +z.
        for i in 0..16 {
            for j in 0..12 {
                let u = i as f32 * 0.05;
                let v = j as f32 * 0.05 - 0.3;
                let noise = ((i * 7 + j * 13) % 5) as f32 * 0.002 - 0.004;
                samples.push(PlaneSample {
                    xyz: [noise, u, v],
                    normal: Some([1.0, 0.02, 0.0]),
                    sigma: 0.02,
                });
                samples.push(PlaneSample {
                    xyz: [u + 0.5, v, noise],
                    normal: Some([0.0, 0.02, 1.0]),
                    sigma: 0.02,
                });
            }
        }
        let planes = fit_planes(&samples, &PlaneFitOptions::default()).unwrap();
        assert_eq!(planes.len(), 2, "two-plane corner must yield two planes");
        let contact = plane_contact(&planes[0], &planes[1]);
        assert!(
            (contact.dihedral_rad - std::f32::consts::FRAC_PI_2).abs() < 0.1,
            "dihedral={}",
            contact.dihedral_rad
        );
        assert!(contact.confidence > 0.5, "conf={}", contact.confidence);
        // Plane B's centroid is on the +x side of plane A (+1), and plane A's
        // centroid is on the +z side of plane B -> signs match centroids.
        let side_a = dot(planes[0].normal, sub(planes[1].centroid, planes[0].centroid));
        assert_eq!(contact.contact_sign, if side_a >= 0.0 { 1 } else { -1 });
        assert!(contact.contact_sign != 0);
    }
}
