//! Pair motors: an essential relation from correspondences, solved by the
//! normalised eight-point algorithm with RANSAC, then decomposed into a rotor
//! (rotation) and a baseline direction. Cheirality is decided by triangulation,
//! not by a prior.

use crate::linalg::{cross, det, dot, mul, norm, project_essential, svd3};
pub use crate::linalg::Mat3;

pub type Point = [f64; 2];

/// Hartley normalisation: the eight-point solve is only as good as its
/// conditioning.
pub fn normalize(points: &[Point]) -> (Vec<Point>, Mat3) {
    let n = points.len().max(1) as f64;
    let mut cx = 0.0;
    let mut cy = 0.0;
    for p in points {
        cx += p[0];
        cy += p[1];
    }
    cx /= n;
    cy /= n;
    let mut mean = 0.0;
    for p in points {
        mean += ((p[0] - cx).powi(2) + (p[1] - cy).powi(2)).sqrt();
    }
    mean /= n;
    let s = if mean > 1e-12 {
        std::f64::consts::SQRT_2 / mean
    } else {
        1.0
    };
    let t = [[s, 0.0, -s * cx], [0.0, s, -s * cy], [0.0, 0.0, 1.0]];
    let mapped = points
        .iter()
        .map(|p| [s * (p[0] - cx), s * (p[1] - cy)])
        .collect();
    (mapped, t)
}

/// The essential relation: x_b^T E x_a = 0.
pub fn eight_point(pa: &[Point], pb: &[Point]) -> Mat3 {
    let (qa, ta) = normalize(pa);
    let (qb, tb) = normalize(pb);
    // The null vector of the 9x9 normal matrix is the smallest eigenvector.
    let mut ata = [[0.0f64; 9]; 9];
    for (a, b) in qa.iter().zip(qb.iter()) {
        let row = [
            b[0] * a[0],
            b[0] * a[1],
            b[0],
            b[1] * a[0],
            b[1] * a[1],
            b[1],
            a[0],
            a[1],
            1.0,
        ];
        for i in 0..9 {
            for j in 0..9 {
                ata[i][j] += row[i] * row[j];
            }
        }
    }
    let (values, vectors) = crate::linalg::jacobi(ata);
    let mut smallest = 0usize;
    for i in 1..9 {
        if values[i] < values[smallest] {
            smallest = i;
        }
    }
    let f = [
        [
            vectors[0][smallest],
            vectors[1][smallest],
            vectors[2][smallest],
        ],
        [
            vectors[3][smallest],
            vectors[4][smallest],
            vectors[5][smallest],
        ],
        [
            vectors[6][smallest],
            vectors[7][smallest],
            vectors[8][smallest],
        ],
    ];
    let e = mul(mul(crate::linalg::transpose(tb), f), ta);
    project_essential(e)
}

pub fn sampson(e: Mat3, a: Point, b: Point) -> f64 {
    let xa = [a[0], a[1], 1.0];
    let xb = [b[0], b[1], 1.0];
    let ex = crate::linalg::mul_vec(e, xa);
    let etx = crate::linalg::mul_vec(crate::linalg::transpose(e), xb);
    let num = dot(xb, ex);
    let den = ex[0] * ex[0] + ex[1] * ex[1] + etx[0] * etx[0] + etx[1] * etx[1];
    if den <= 1e-18 {
        f64::INFINITY
    } else {
        num * num / den
    }
}

/// xorshift64: a deterministic RANSAC draws the same samples every run.
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed | 1)
    }
    pub fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    pub fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
}

pub struct RansacResult {
    pub essential: Mat3,
    pub inliers: Vec<bool>,
    pub count: usize,
}

/// Sampson-distance RANSAC. `threshold` is in normalised coordinates
/// (pixels / focal length).
pub fn ransac(pa: &[Point], pb: &[Point], threshold: f64, iterations: usize) -> RansacResult {
    let n = pa.len();
    let mut best = RansacResult {
        essential: [[0.0; 3]; 3],
        inliers: vec![false; n],
        count: 0,
    };
    if n < 8 {
        return best;
    }
    let mut rng = Rng::new(0x9e3779b97f4a7c15);
    for _ in 0..iterations {
        let mut sample = [0usize; 8];
        for slot in 0..8 {
            // Distinct indices.
            loop {
                let index = rng.below(n);
                if !sample[..slot].contains(&index) {
                    sample[slot] = index;
                    break;
                }
            }
        }
        let (sa, sb): (Vec<Point>, Vec<Point>) = sample
            .iter()
            .map(|&index| (pa[index], pb[index]))
            .unzip();
        let e = eight_point(&sa, &sb);
        let mut count = 0usize;
        let mut inliers = vec![false; n];
        for index in 0..n {
            if sampson(e, pa[index], pb[index]) < threshold * threshold {
                inliers[index] = true;
                count += 1;
            }
        }
        if count > best.count {
            best = RansacResult {
                essential: e,
                inliers,
                count,
            };
        }
    }
    // Local optimisation: refit on the consensus set.
    for _ in 0..2 {
        let (ia, ib): (Vec<Point>, Vec<Point>) = (0..n)
            .filter(|&index| best.inliers[index])
            .map(|index| (pa[index], pb[index]))
            .unzip();
        if ia.len() < 8 {
            break;
        }
        let e = eight_point(&ia, &ib);
        let mut count = 0usize;
        let mut inliers = vec![false; n];
        for index in 0..n {
            if sampson(e, pa[index], pb[index]) < threshold * threshold {
                inliers[index] = true;
                count += 1;
            }
        }
        if count >= best.count {
            best = RansacResult {
                essential: e,
                inliers,
                count,
            };
        } else {
            break;
        }
    }
    best
}

fn skew(t: [f64; 3]) -> Mat3 {
    [[0.0, -t[2], t[1]], [t[2], 0.0, -t[0]], [-t[1], t[0], 0.0]]
}

/// Triangulate one correspondence and report whether the point is in front of
/// both cameras (cheirality).
fn in_front(r: Mat3, t: [f64; 3], a: Point, b: Point) -> bool {
    let p1 = [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
    ];
    let p2 = [
        [r[0][0], r[0][1], r[0][2], t[0]],
        [r[1][0], r[1][1], r[1][2], t[1]],
        [r[2][0], r[2][1], r[2][2], t[2]],
    ];
    let rows = [
        [
            a[0] * p1[2][0] - p1[0][0],
            a[0] * p1[2][1] - p1[0][1],
            a[0] * p1[2][2] - p1[0][2],
            a[0] * p1[2][3] - p1[0][3],
        ],
        [
            a[1] * p1[2][0] - p1[1][0],
            a[1] * p1[2][1] - p1[1][1],
            a[1] * p1[2][2] - p1[1][2],
            a[1] * p1[2][3] - p1[1][3],
        ],
        [
            b[0] * p2[2][0] - p2[0][0],
            b[0] * p2[2][1] - p2[0][1],
            b[0] * p2[2][2] - p2[0][2],
            b[0] * p2[2][3] - p2[0][3],
        ],
        [
            b[1] * p2[2][0] - p2[1][0],
            b[1] * p2[2][1] - p2[1][1],
            b[1] * p2[2][2] - p2[1][2],
            b[1] * p2[2][3] - p2[1][3],
        ],
    ];
    // The homogeneous solution is the row of V with the smallest singular
    // value of the 4x4 system; a 4x4 Jacobi on A^T A gives it.
    let mut ata = [[0.0f64; 4]; 4];
    for i in 0..4 {
        for j in 0..4 {
            let mut sum = 0.0;
            for row in &rows {
                sum += row[i] * row[j];
            }
            ata[i][j] = sum;
        }
    }
    let (values, vectors) = crate::linalg::jacobi(ata);
    let mut smallest = 0usize;
    for i in 1..4 {
        if values[i] < values[smallest] {
            smallest = i;
        }
    }
    let w = vectors[3][smallest];
    if w.abs() < 1e-12 {
        return false;
    }
    let x = [
        vectors[0][smallest] / w,
        vectors[1][smallest] / w,
        vectors[2][smallest] / w,
    ];
    let x2 = crate::linalg::mul_vec(r, x);
    let x2 = [x2[0] + t[0], x2[1] + t[1], x2[2] + t[2]];
    x[2] > 0.0 && x2[2] > 0.0
}

/// Decompose the essential relation into the motor (R, t) with unit baseline.
pub fn decompose(e: Mat3, pa: &[Point], pb: &[Point]) -> Option<(Mat3, [f64; 3])> {
    let (mut u, singular, mut v) = svd3(e);
    // The essential matrix is rank 2, so the null direction's sign is free.
    // Negating the *last* column fixes the determinant without changing E;
    // negating the whole matrix would flip the recovered rotor by 180 deg.
    let _ = singular;
    if det(u) < 0.0 {
        for row in u.iter_mut() {
            row[2] = -row[2];
        }
    }
    if det(v) < 0.0 {
        for row in v.iter_mut() {
            row[2] = -row[2];
        }
    }
    let w = [[0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]];
    let wt = crate::linalg::transpose(w);
    let t = [u[0][2], u[1][2], u[2][2]];
    let mut candidates = Vec::new();
    for r in [mul(mul(u, w), crate::linalg::transpose(v)), mul(mul(u, wt), crate::linalg::transpose(v))] {
        for tt in [t, [-t[0], -t[1], -t[2]]] {
            candidates.push((r, tt));
        }
    }
    let mut best: Option<(usize, Mat3, [f64; 3])> = None;
    for (r, tt) in candidates {
        let mut count = 0;
        let step = (pa.len() / 64).max(1);
        for index in (0..pa.len()).step_by(step) {
            if in_front(r, tt, pa[index], pb[index]) {
                count += 1;
            }
        }
        if rheo_env::var("RHEO_SOLVER_DEBUG").is_ok() {
            eprintln!(
                "candidate: in_front {count}, R row0 {:?}, t {:?}",
                r[0], tt
            );
        }
        if best.as_ref().is_none_or(|(c, _, _)| count > *c) {
            best = Some((count, r, tt));
        }
    }
    let (count, r, tt) = best?;
    if count == 0 {
        return None;
    }
    let n = norm(tt);
    if n < 1e-12 {
        return None;
    }
    let _ = skew;
    Some((r, [tt[0] / n, tt[1] / n, tt[2] / n]))
}

/// Fraction of correspondences that triangulate in front of both cameras.
/// A model that "explains" inliers behind a camera is not a motor; this is a
/// model-quality term, not a gate on the data.
pub fn cheirality_fraction(r: Mat3, t: [f64; 3], pa: &[Point], pb: &[Point]) -> f64 {
    let step = (pa.len() / 64).max(1);
    let mut good = 0usize;
    let mut total = 0usize;
    for index in (0..pa.len()).step_by(step) {
        total += 1;
        if in_front(r, t, pa[index], pb[index]) {
            good += 1;
        }
    }
    if total == 0 {
        0.0
    } else {
        good as f64 / total as f64
    }
}

/// Rotation angle of a rotation matrix, degrees.
pub fn rotation_angle(r: Mat3) -> f64 {
    let trace = r[0][0] + r[1][1] + r[2][2];
    (((trace - 1.0) / 2.0).clamp(-1.0, 1.0)).acos().to_degrees()
}

/// Angle between a rotation estimate and a reference, degrees.
pub fn rotation_error(estimate: Mat3, reference: Mat3) -> f64 {
    let mut product = [[0.0f64; 3]; 3];
    for i in 0..3 {
        for j in 0..3 {
            let mut sum = 0.0;
            for k in 0..3 {
                sum += estimate[k][i] * reference[k][j];
            }
            product[i][j] = sum;
        }
    }
    rotation_angle(product)
}

/// Angle between two baseline directions (sign-free), degrees.
pub fn baseline_error(a: [f64; 3], b: [f64; 3]) -> f64 {
    let d = dot(a, b).abs() / (norm(a) * norm(b)).max(1e-12);
    d.clamp(-1.0, 1.0).acos().to_degrees()
}

pub fn identity() -> Mat3 {
    [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]
}

pub fn quaternion_rotation(q: [f64; 4]) -> Mat3 {
    let [w, x, y, z] = q;
    [
        [
            1.0 - 2.0 * (y * y + z * z),
            2.0 * (x * y - z * w),
            2.0 * (x * z + y * w),
        ],
        [
            2.0 * (x * y + z * w),
            1.0 - 2.0 * (x * x + z * z),
            2.0 * (y * z - x * w),
        ],
        [
            2.0 * (x * z - y * w),
            2.0 * (y * z + x * w),
            1.0 - 2.0 * (x * x + y * y),
        ],
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::linalg::mul_vec;

    fn axang(axis: [f64; 3], angle: f64) -> Mat3 {
        let n = norm(axis);
        let [x, y, z] = [axis[0] / n, axis[1] / n, axis[2] / n];
        let c = angle.cos();
        let s = angle.sin();
        let t = 1.0 - c;
        [
            [t * x * x + c, t * x * y - s * z, t * x * z + s * y],
            [t * x * y + s * z, t * y * y + c, t * y * z - s * x],
            [t * x * z - s * y, t * y * z + s * x, t * z * z + c],
        ]
    }

    #[test]
    fn self_test_recovers_a_known_motor() {
        let r = axang([0.3, -0.8, 0.5], 4f64.to_radians());
        let t = {
            let v = [0.9, 0.05, -0.1];
            let n = norm(v);
            [v[0] / n, v[1] / n, v[2] / n]
        };
        let mut pa = Vec::new();
        let mut pb = Vec::new();
        let mut state = 12345u64;
        let mut rnd = || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            ((state >> 11) as f64) / ((1u64 << 53) as f64)
        };
        while pa.len() < 200 {
            let x = [rnd() * 4.0 - 2.0, rnd() * 2.0 - 1.0, 4.0 + rnd() * 5.0];
            let y = mul_vec(r, x);
            let y = [y[0] + t[0], y[1] + t[1], y[2] + t[2]];
            if y[2] <= 0.1 {
                continue;
            }
            pa.push([x[0] / x[2], x[1] / x[2]]);
            pb.push([y[0] / y[2], y[1] / y[2]]);
        }
        let e = eight_point(&pa, &pb);
        let (re, te) = decompose(e, &pa, &pb).expect("motor");
        assert!(rotation_error(re, r) < 1e-6, "rotation {}", rotation_error(re, r));
        assert!(baseline_error(te, t) < 1e-6, "baseline {}", baseline_error(te, t));
    }
}

/// Log map of a rotation: the axis-angle vector (radians).
pub fn rotation_log(r: Mat3) -> [f64; 3] {
    let trace = r[0][0] + r[1][1] + r[2][2];
    let angle = (((trace - 1.0) / 2.0).clamp(-1.0, 1.0)).acos();
    if angle < 1e-10 {
        return [0.0; 3];
    }
    let k = angle / (2.0 * angle.sin());
    [
        (r[2][1] - r[1][2]) * k,
        (r[0][2] - r[2][0]) * k,
        (r[1][0] - r[0][1]) * k,
    ]
}

/// Exponential map: axis-angle vector (radians) to a rotation (Rodrigues).
pub fn rotation_exp(v: [f64; 3]) -> Mat3 {
    let angle = norm(v);
    if angle < 1e-12 {
        return identity();
    }
    let [x, y, z] = [v[0] / angle, v[1] / angle, v[2] / angle];
    let c = angle.cos();
    let s = angle.sin();
    let t = 1.0 - c;
    [
        [t * x * x + c, t * x * y - s * z, t * x * z + s * y],
        [t * x * y + s * z, t * y * y + c, t * y * z - s * x],
        [t * x * z - s * y, t * y * z + s * x, t * z * z + c],
    ]
}

#[cfg(test)]
mod exp_tests {
    use super::*;
    #[test]
    fn log_exp_round_trip() {
        let q: [f64; 4] = [0.96, 0.1, -0.2, 0.05];
        let n = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
        let r = quaternion_rotation([q[0] / n, q[1] / n, q[2] / n, q[3] / n]);
        let v = rotation_log(r);
        let back = rotation_exp(v);
        assert!(rotation_error(back, r) < 1e-8);
    }
}
