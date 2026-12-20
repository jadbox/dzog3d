//! Two-qubit singlet contextual spin and no-signalling reference (HM3).
//!
//! The singlet has isotropic single-particle marginals (`S_n = 0`), no rigid
//! intrinsic spin direction, and correlations `-a·b` that depend on both
//! apparatus contexts. Local unitaries cannot signal through the marginal.

use crate::complex::{Complex, ComplexMatrix};

pub fn spin_matrix(axis: [f64; 3]) -> Result<ComplexMatrix, String> {
    if axis.iter().any(|value| !value.is_finite()) {
        return Err("spin axis contains a non-finite value".into());
    }
    let length = (axis[0] * axis[0] + axis[1] * axis[1] + axis[2] * axis[2]).sqrt();
    if length <= 1.0e-12 {
        return Err("spin axis must be non-zero".into());
    }
    let [ax, ay, az] = [axis[0] / length, axis[1] / length, axis[2] / length];
    let mut matrix = ComplexMatrix::zeros(2, 2)?;
    matrix.set(0, 0, Complex::new(az, 0.0))?;
    matrix.set(1, 1, Complex::new(-az, 0.0))?;
    matrix.set(0, 1, Complex::new(ax, -ay))?;
    matrix.set(1, 0, Complex::new(ax, ay))?;
    Ok(matrix)
}

pub fn kron(left: &ComplexMatrix, right: &ComplexMatrix) -> Result<ComplexMatrix, String> {
    let rows = left.rows() * right.rows();
    let cols = left.cols() * right.cols();
    let mut out = ComplexMatrix::zeros(rows, cols)?;
    for lr in 0..left.rows() {
        for lc in 0..left.cols() {
            for rr in 0..right.rows() {
                for rc in 0..right.cols() {
                    out.set(
                        lr * right.rows() + rr,
                        lc * right.cols() + rc,
                        left.get(lr, lc) * right.get(rr, rc),
                    )?;
                }
            }
        }
    }
    Ok(out)
}

pub fn singlet_state() -> [Complex; 4] {
    let inv = 1.0 / 2.0f64.sqrt();
    [
        Complex::ZERO,
        Complex::new(inv, 0.0),
        Complex::new(-inv, 0.0),
        Complex::ZERO,
    ]
}

pub fn two_qubit_observable(a_axis: [f64; 3], b_axis: [f64; 3]) -> Result<ComplexMatrix, String> {
    let left = spin_matrix(a_axis)?;
    let right = spin_matrix(b_axis)?;
    kron(&left, &right)
}

pub fn apply_four(matrix: &ComplexMatrix, state: &[Complex; 4]) -> Result<[Complex; 4], String> {
    if matrix.rows() != 4 || matrix.cols() != 4 {
        return Err("two-qubit operator must be 4x4".into());
    }
    let mut out = [Complex::ZERO; 4];
    for row in 0..4 {
        let mut sum = Complex::ZERO;
        for col in 0..4 {
            sum += matrix.get(row, col) * state[col];
        }
        out[row] = sum;
    }
    Ok(out)
}

pub fn expectation_four(state: &[Complex; 4], observable: &ComplexMatrix) -> Result<f64, String> {
    let applied = apply_four(observable, state)?;
    let mut value = Complex::ZERO;
    for index in 0..4 {
        value += state[index].conj() * applied[index];
    }
    if value.im.abs() > 1.0e-8 {
        return Err("Hermitian expectation has an imaginary part".into());
    }
    Ok(value.re)
}

pub fn reduced_density_b(state: &[Complex; 4]) -> Result<ComplexMatrix, String> {
    let mut out = ComplexMatrix::zeros(2, 2)?;
    for row_b in 0..2 {
        for col_b in 0..2 {
            let mut sum = Complex::ZERO;
            for a in 0..2 {
                sum += state[a * 2 + row_b] * state[a * 2 + col_b].conj();
            }
            out.set(row_b, col_b, sum)?;
        }
    }
    Ok(out)
}

pub fn local_unitary_axis(axis: [f64; 3], angle: f64) -> Result<ComplexMatrix, String> {
    if !angle.is_finite() {
        return Err("rotation angle must be finite".into());
    }
    let sigma = spin_matrix(axis)?;
    let half = 0.5 * angle;
    let mut out = ComplexMatrix::zeros(2, 2)?;
    let sine = Complex::new(0.0, -half.sin());
    for row in 0..2 {
        for col in 0..2 {
            let identity = if row == col { Complex::ONE } else { Complex::ZERO };
            out.set(row, col, identity * half.cos() + sigma.get(row, col) * sine)?;
        }
    }
    Ok(out)
}

pub fn apply_local_on_a(op: &ComplexMatrix, state: &[Complex; 4]) -> Result<[Complex; 4], String> {
    if op.rows() != 2 || op.cols() != 2 {
        return Err("local operator must be 2x2".into());
    }
    let identity = ComplexMatrix::identity(2)?;
    let combined = kron(op, &identity)?;
    apply_four(&combined, state)
}

/// Condition on a spin measurement of particle A along `axis` with outcome
/// `sign` (`+1` up, `-1` down); returns the normalized B-conditional state and
/// the outcome probability.
pub fn conditional_on_a(
    state: &[Complex; 4],
    axis: [f64; 3],
    sign: i8,
) -> Result<([Complex; 4], f64), String> {
    if sign != 1 && sign != -1 {
        return Err("measurement sign must be ±1".into());
    }
    let sigma = spin_matrix(axis)?;
    let mut projector = ComplexMatrix::zeros(2, 2)?;
    for row in 0..2 {
        for col in 0..2 {
            let identity = if row == col { Complex::ONE } else { Complex::ZERO };
            projector.set(row, col, identity * 0.5 + sigma.get(row, col) * (0.5 * sign as f64))?;
        }
    }
    let projected = apply_local_on_a(&projector, state)?;
    let probability: f64 = projected.iter().map(|value| value.norm_sq()).sum();
    if probability <= 1.0e-15 {
        return Err("conditional channel has zero probability".into());
    }
    let norm = probability.sqrt();
    Ok((
        [
            projected[0] / norm,
            projected[1] / norm,
            projected[2] / norm,
            projected[3] / norm,
        ],
        probability,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dots(a: [f64; 3], b: [f64; 3]) -> f64 {
        a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
    }

    #[test]
    fn singlet_correlations_are_contextual_and_isotropic_in_marginal() {
        let state = singlet_state();
        // Isotropic single-particle marginal: no intrinsic spin direction.
        let reduced = reduced_density_b(&state).unwrap();
        let target = ComplexMatrix::identity(2).unwrap();
        for row in 0..2 {
            for col in 0..2 {
                let expected = target.get(row, col) * 0.5;
                assert!((reduced.get(row, col) - expected).norm() < 1.0e-12);
            }
        }
        let axes = [
            [0.0, 0.0, 1.0],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.6, 0.8, 0.0],
        ];
        for a in axes {
            let observable = two_qubit_observable(a, a).unwrap();
            let correlation = expectation_four(&state, &observable).unwrap();
            assert!((correlation + 1.0).abs() < 1.0e-10, "same-axis anti-correlation failed: {correlation}");
        }
        // Different contexts: E(a,b) = -a·b.
        let pairs = [
            ([0.0, 0.0, 1.0], [1.0, 0.0, 0.0], 0.0),
            ([0.0, 0.0, 1.0], [0.6, 0.0, 0.8], -0.8),
            ([0.6, 0.8, 0.0], [0.6, 0.0, 0.8], -0.36),
        ];
        for (a, b, expected) in pairs {
            let observed = expectation_four(&state, &two_qubit_observable(a, b).unwrap()).unwrap();
            assert!((observed - expected).abs() < 1.0e-10);
        }
        // CHSH context reaches the Tsirelson bound 2√2 (>2).
        let a0 = [0.0, 0.0, 1.0];
        let a1 = [1.0, 0.0, 0.0];
        let b0 = [1.0 / 2.0f64.sqrt(), 0.0, 1.0 / 2.0f64.sqrt()];
        let b1 = [-1.0 / 2.0f64.sqrt(), 0.0, 1.0 / 2.0f64.sqrt()];
        let e = |a: [f64; 3], b: [f64; 3]| {
            expectation_four(&state, &two_qubit_observable(a, b).unwrap()).unwrap()
        };
        let chsh = e(a0, b0) + e(a0, b1) + e(a1, b0) - e(a1, b1);
        assert!(chsh.abs() > 2.8 && chsh.abs() <= 2.0 * 2.0f64.sqrt() + 1.0e-9);
    }

    #[test]
    fn local_context_on_a_cannot_signal_to_b_marginal() {
        let state = singlet_state();
        let before = reduced_density_b(&state).unwrap();
        let unitary = local_unitary_axis([0.3, -0.5, 0.8], 1.1).unwrap();
        let transformed = apply_local_on_a(&unitary, &state).unwrap();
        let after = reduced_density_b(&transformed).unwrap();
        for row in 0..2 {
            for col in 0..2 {
                assert!((before.get(row, col) - after.get(row, col)).norm() < 1.0e-12);
            }
        }
        // B outcome probability is unchanged for any axis.
        let identity = ComplexMatrix::identity(2).unwrap();
        let b_only = kron(&identity, &spin_matrix([0.0, 0.0, 1.0]).unwrap()).unwrap();
        let e_before = expectation_four(&state, &b_only).unwrap();
        let e_after = expectation_four(&transformed, &b_only).unwrap();
        assert!((e_before - e_after).abs() < 1.0e-12);
    }

    #[test]
    fn measurement_on_a_selects_opposite_b_context() {
        let state = singlet_state();
        let (branch, probability) = conditional_on_a(&state, [0.0, 0.0, 1.0], 1).unwrap();
        assert!((probability - 0.5).abs() < 1.0e-12);
        let identity = ComplexMatrix::identity(2).unwrap();
        let sz_b = kron(&identity, &spin_matrix([0.0, 0.0, 1.0]).unwrap()).unwrap();
        let sx_b = kron(&identity, &spin_matrix([1.0, 0.0, 0.0]).unwrap()).unwrap();
        assert!((expectation_four(&branch, &sz_b).unwrap() + 1.0).abs() < 1.0e-10);
        assert!(expectation_four(&branch, &sx_b).unwrap().abs() < 1.0e-10);
        let _ = dots;
    }
}
