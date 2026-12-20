//! Causal unfold vs adjoint re-enfold (R4 interface).
//!
//! `Propagator` owns one exact linear operator `T` on the core state. `unfold`
//! applies `T` causally; `enfold` applies `T†` for observation residual and
//! generator optimization. The preferred succession order stays on the causal
//! beable update; no adjoint call is a physical retrocausal update.

use crate::complex::{Complex, ComplexMatrix};

#[derive(Clone, Debug, PartialEq)]
pub struct Propagator {
    matrix: ComplexMatrix,
}

impl Propagator {
    pub fn new(matrix: ComplexMatrix) -> Result<Self, String> {
        if matrix.rows() != matrix.cols() {
            return Err("propagator must be a square operator".into());
        }
        Ok(Self { matrix })
    }

    pub fn identity(size: usize) -> Result<Self, String> {
        Self::new(ComplexMatrix::identity(size)?)
    }

    pub fn matrix(&self) -> &ComplexMatrix {
        &self.matrix
    }

    pub fn dimension(&self) -> usize {
        self.matrix.rows()
    }

    fn apply_matrix(&self, matrix: &ComplexMatrix, state: &[Complex]) -> Result<Vec<Complex>, String> {
        if state.len() != self.dimension() {
            return Err(format!(
                "state length {} does not match propagator dimension {}",
                state.len(),
                self.dimension()
            ));
        }
        if state.iter().any(|value| !value.is_finite()) {
            return Err("state contains a non-finite component".into());
        }
        let mut out = vec![Complex::ZERO; self.dimension()];
        for row in 0..self.dimension() {
            let mut sum = Complex::ZERO;
            for col in 0..self.dimension() {
                sum += matrix.get(row, col) * state[col];
            }
            out[row] = sum;
        }
        Ok(out)
    }

    /// Causal propagation `T psi` (forward unfold).
    pub fn unfold(&self, state: &[Complex]) -> Result<Vec<Complex>, String> {
        self.apply_matrix(&self.matrix, state)
    }

    /// Adjoint re-enfoldment `T† residual` used by observation and inverse fit.
    pub fn enfold(&self, residual: &[Complex]) -> Result<Vec<Complex>, String> {
        self.apply_matrix(&self.matrix.adjoint(), residual)
    }

    /// Composition `self ∘ other` (apply `other` then `self`).
    pub fn compose(&self, other: &Self) -> Result<Self, String> {
        if self.dimension() != other.dimension() {
            return Err("propagator dimensions disagree".into());
        }
        Self::new(self.matrix.matmul(&other.matrix)?)
    }

    pub fn is_unitary(&self, tolerance: f64) -> Result<bool, String> {
        let identity = ComplexMatrix::identity(self.dimension())?;
        let product = self.matrix.adjoint().matmul(&self.matrix)?;
        let mut max_error = 0.0f64;
        for row in 0..self.dimension() {
            for col in 0..self.dimension() {
                max_error = max_error.max((product.get(row, col) - identity.get(row, col)).norm());
            }
        }
        Ok(max_error <= tolerance)
    }
}

/// Hermitian inner product `<left, right> = sum conj(left_i) right_i`.
pub fn inner_product(left: &[Complex], right: &[Complex]) -> Result<Complex, String> {
    if left.len() != right.len() {
        return Err("inner product lengths disagree".into());
    }
    if left.iter().chain(right).any(|value| !value.is_finite()) {
        return Err("inner product contains a non-finite component".into());
    }
    Ok(left
        .iter()
        .zip(right)
        .fold(Complex::ZERO, |sum, (a, b)| sum + a.conj() * *b))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::complex::Complex;

    fn rotation(size: usize, angle: f64) -> Propagator {
        let mut matrix = ComplexMatrix::identity(size).unwrap();
        if size >= 2 {
            let c = angle.cos();
            let s = angle.sin();
            matrix.set(0, 0, Complex::new(c, 0.0)).unwrap();
            matrix.set(0, 1, Complex::new(-s, 0.0)).unwrap();
            matrix.set(1, 0, Complex::new(s, 0.0)).unwrap();
            matrix.set(1, 1, Complex::new(c, 0.0)).unwrap();
        }
        Propagator::new(matrix).unwrap()
    }

    #[test]
    fn unitary_propagator_unfold_and_enfold_round_trip() {
        let t = rotation(4, 0.37);
        assert!(t.is_unitary(1.0e-12).unwrap());
        let state = vec![
            Complex::new(1.0, 0.2),
            Complex::new(-0.3, 0.8),
            Complex::new(0.4, -0.1),
            Complex::new(0.0, 0.6),
        ];
        let unfolded = t.unfold(&state).unwrap();
        let restored = t.enfold(&unfolded).unwrap();
        for (a, b) in state.iter().zip(&restored) {
            assert!((*a - *b).norm() < 1.0e-12);
        }
    }

    #[test]
    fn adjoint_identity_holds_for_general_linear_operator() {
        let mut matrix = ComplexMatrix::zeros(3, 3).unwrap();
        for row in 0..3 {
            for col in 0..3 {
                matrix
                    .set(
                        row,
                        col,
                        Complex::new((row + 1) as f64 + col as f64 * 0.3, (row * 2 + col) as f64 * -0.2),
                    )
                    .unwrap();
            }
        }
        let t = Propagator::new(matrix).unwrap();
        let x = vec![Complex::new(0.2, 0.4), Complex::new(-0.5, 0.1), Complex::new(0.3, -0.6)];
        let y = vec![Complex::new(0.7, -0.2), Complex::new(0.1, 0.5), Complex::new(-0.4, 0.3)];
        let left = inner_product(&t.unfold(&x).unwrap(), &y).unwrap();
        let right = inner_product(&x, &t.enfold(&y).unwrap()).unwrap();
        assert!((left - right).norm() < 1.0e-12);
    }

    #[test]
    fn composition_and_identity_are_consistent() {
        let a = rotation(3, 0.2);
        let b = rotation(3, -0.45);
        let id = Propagator::identity(3).unwrap();
        let state = vec![Complex::ONE, Complex::new(0.2, -0.1), Complex::new(-0.3, 0.5)];
        let composed = a.compose(&b).unwrap();
        let ab = composed.unfold(&state).unwrap();
        let via = a.unfold(&b.unfold(&state).unwrap()).unwrap();
        for (lhs, rhs) in ab.iter().zip(&via) {
            assert!((*lhs - *rhs).norm() < 1.0e-12);
        }
        let back = id.compose(&a).unwrap().unfold(&state).unwrap();
        let direct = a.unfold(&state).unwrap();
        for (lhs, rhs) in back.iter().zip(&direct) {
            assert!((*lhs - *rhs).norm() < 1.0e-12);
        }
    }
}
