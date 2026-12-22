//! Small dense linear algebra for the motor solve: symmetric Jacobi eigen and
//! a 3x3 SVD built from it. No external linear-algebra dependency.

/// Symmetric eigen-decomposition by cyclic Jacobi sweeps.
/// Returns (eigenvalues, eigenvectors as columns).
pub fn jacobi<const N: usize>(matrix: [[f64; N]; N]) -> ([f64; N], [[f64; N]; N]) {
    let mut a = matrix;
    let mut v = [[0.0f64; N]; N];
    for (i, row) in v.iter_mut().enumerate() {
        row[i] = 1.0;
    }
    for _ in 0..64 {
        let mut off = 0.0;
        for p in 0..N {
            for q in p + 1..N {
                off += a[p][q] * a[p][q];
            }
        }
        if off < 1e-26 {
            break;
        }
        for p in 0..N {
            for q in p + 1..N {
                let apq = a[p][q];
                if apq.abs() < 1e-20 {
                    continue;
                }
                let theta = (a[q][q] - a[p][p]) / (2.0 * apq);
                let t = if theta >= 0.0 {
                    1.0 / (theta + (theta * theta + 1.0).sqrt())
                } else {
                    -1.0 / (-theta + (theta * theta + 1.0).sqrt())
                };
                let c = 1.0 / (t * t + 1.0).sqrt();
                let s = t * c;
                // Rotate the symmetric matrix in the (p,q) plane.
                for k in 0..N {
                    let akp = a[k][p];
                    let akq = a[k][q];
                    a[k][p] = c * akp - s * akq;
                    a[k][q] = s * akp + c * akq;
                }
                for k in 0..N {
                    let apk = a[p][k];
                    let aqk = a[q][k];
                    a[p][k] = c * apk - s * aqk;
                    a[q][k] = s * apk + c * aqk;
                }
                a[p][q] = 0.0;
                a[q][p] = 0.0;
                for row in v.iter_mut() {
                    let vkp = row[p];
                    let vkq = row[q];
                    row[p] = c * vkp - s * vkq;
                    row[q] = s * vkp + c * vkq;
                }
            }
        }
    }
    let mut values = [0.0f64; N];
    for (i, value) in values.iter_mut().enumerate() {
        *value = a[i][i];
    }
    (values, v)
}

pub type Mat3 = [[f64; 3]; 3];

pub fn transpose(m: Mat3) -> Mat3 {
    [
        [m[0][0], m[1][0], m[2][0]],
        [m[0][1], m[1][1], m[2][1]],
        [m[0][2], m[1][2], m[2][2]],
    ]
}

pub fn mul(a: Mat3, b: Mat3) -> Mat3 {
    let mut out = [[0.0; 3]; 3];
    for i in 0..3 {
        for j in 0..3 {
            let mut sum = 0.0;
            for k in 0..3 {
                sum += a[i][k] * b[k][j];
            }
            out[i][j] = sum;
        }
    }
    out
}

pub fn mul_vec(m: Mat3, v: [f64; 3]) -> [f64; 3] {
    [
        m[0][0] * v[0] + m[0][1] * v[1] + m[0][2] * v[2],
        m[1][0] * v[0] + m[1][1] * v[1] + m[1][2] * v[2],
        m[2][0] * v[0] + m[2][1] * v[1] + m[2][2] * v[2],
    ]
}

pub fn det(m: Mat3) -> f64 {
    m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
        - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
        + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
}

pub fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

pub fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub fn norm(a: [f64; 3]) -> f64 {
    dot(a, a).sqrt()
}

/// SVD of a 3x3 matrix: A = U diag(s) V^T, singular values descending.
pub fn svd3(a: Mat3) -> (Mat3, [f64; 3], Mat3) {
    let at = transpose(a);
    let ata = mul(at, a);
    let (values, vectors) = jacobi(ata);
    let mut order = [0usize, 1, 2];
    order.sort_by(|&i, &j| values[j].total_cmp(&values[i]));
    let mut s = [0.0f64; 3];
    let mut v = [[0.0f64; 3]; 3];
    for (column, &index) in order.iter().enumerate() {
        s[column] = values[index].max(0.0).sqrt();
        for row in 0..3 {
            v[row][column] = vectors[row][index];
        }
    }
    // A singular value is numerically zero relative to the largest one; a
    // near-null direction divided by its own magnitude is noise, not a basis
    // vector (measured: an absolute 1e-8 threshold let a rank-2 essential
    // matrix produce a zero third column and a 60 deg wrong rotor).
    let rank_eps = 1e-6 * s[0].max(1.0);
    let mut u = [[0.0f64; 3]; 3];
    for column in 0..3 {
        if s[column] <= rank_eps {
            continue;
        }
        let vc = [v[0][column], v[1][column], v[2][column]];
        let av = mul_vec(a, vc);
        for row in 0..3 {
            u[row][column] = av[row] / s[column];
        }
    }
    // Complete the basis for zero singular directions.
    for column in 0..3 {
        if s[column] > rank_eps {
            continue;
        }
        let u0 = [u[0][0], u[1][0], u[2][0]];
        let u1 = [u[0][1], u[1][1], u[2][1]];
        let mut c = cross(u0, u1);
        if norm(c) < 1e-6 {
            c = cross(u0, [0.0, 1.0, 0.0]);
        }
        if norm(c) < 1e-6 {
            c = cross(u0, [0.0, 0.0, 1.0]);
        }
        let n = norm(c).max(1e-12);
        for row in 0..3 {
            u[row][column] = c[row] / n;
        }
    }
    (u, s, v)
}

/// Rank-2 projection: the essential matrix is singular with equal non-zero
/// singular values.
pub fn project_essential(e: Mat3) -> Mat3 {
    let (u, s, v) = svd3(e);
    let mean = 0.5 * (s[0] + s[1]);
    let d = [mean, mean, 0.0];
    let mut out = [[0.0f64; 3]; 3];
    for i in 0..3 {
        for j in 0..3 {
            let mut sum = 0.0;
            for k in 0..3 {
                sum += u[i][k] * d[k] * v[j][k];
            }
            out[i][j] = sum;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jacobi_diagonalises_a_symmetric_matrix() {
        let m = [[2.0, 1.0, 0.0], [1.0, 2.0, 0.0], [0.0, 0.0, 5.0]];
        let (values, vectors) = jacobi(m);
        let mut sorted = values;
        sorted.sort_by(f64::total_cmp);
        assert!((sorted[0] - 1.0).abs() < 1e-9);
        assert!((sorted[1] - 3.0).abs() < 1e-9);
        assert!((sorted[2] - 5.0).abs() < 1e-9);
        // A v = lambda v
        for column in 0..3 {
            let v = [vectors[0][column], vectors[1][column], vectors[2][column]];
            let av = mul_vec(m, v);
            for row in 0..3 {
                assert!((av[row] - values[column] * v[row]).abs() < 1e-8);
            }
        }
    }

    #[test]
    fn svd_reconstructs() {
        let a = [[1.0, 2.0, 3.0], [0.5, -1.0, 2.0], [4.0, 0.0, 1.0]];
        let (u, s, v) = svd3(a);
        let mut rebuilt = [[0.0; 3]; 3];
        for i in 0..3 {
            for j in 0..3 {
                let mut sum = 0.0;
                for k in 0..3 {
                    sum += u[i][k] * s[k] * v[j][k];
                }
                rebuilt[i][j] = sum;
            }
        }
        for i in 0..3 {
            for j in 0..3 {
                assert!((rebuilt[i][j] - a[i][j]).abs() < 1e-8);
            }
        }
    }
}
