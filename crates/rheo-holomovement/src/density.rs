//! Clifford/Dirac density element and spinor beable current (HM2/HM3 seed).
//!
//! Hiley's density element is written `ρ = ψ_L ε ψ_R` with a primitive
//! idempotent `ε` and left/right ideal factors. This module keeps the exact
//! finite-matrix reference so phase and left/right structure are not collapsed
//! into a positive probability table.

use crate::complex::{Complex, ComplexMatrix};
use crate::propagator::Propagator;

pub const DIRAC_DIM: usize = 4;

/// Dirac alpha matrices (Hermitian, anticommuting) in the 4-component sector.
pub fn dirac_alpha() -> [ComplexMatrix; 3] {
    let zero = Complex::ZERO;
    let one = Complex::ONE;
    let i = Complex::new(0.0, 1.0);
    let mut ax = ComplexMatrix::zeros(4, 4).unwrap();
    let mut ay = ComplexMatrix::zeros(4, 4).unwrap();
    let mut az = ComplexMatrix::zeros(4, 4).unwrap();
    // [[0, σx],[σx, 0]], etc.
    for (row, col, value) in [
        (0, 2, one),
        (2, 0, one),
        (1, 3, one),
        (3, 1, one),
    ] {
        ax.set(row, col, value).unwrap();
    }
    for (row, col, value) in [
        (0, 2, -i),
        (2, 0, i),
        (1, 3, -i),
        (3, 1, i),
    ] {
        ay.set(row, col, value).unwrap();
    }
    for (row, col, value) in [
        (0, 2, one),
        (2, 0, one),
        (1, 3, -one),
        (3, 1, -one),
    ] {
        az.set(row, col, value).unwrap();
    }
    let _ = zero;
    [ax, ay, az]
}

/// Four-component complex Dirac/Pauli spinor section.
#[derive(Clone, Debug, PartialEq)]
pub struct DiracSpinor {
    pub components: [Complex; DIRAC_DIM],
}

impl DiracSpinor {
    pub fn new(components: [Complex; DIRAC_DIM]) -> Result<Self, String> {
        if components.iter().any(|value| !value.is_finite()) {
            return Err("spinor contains a non-finite component".into());
        }
        Ok(Self { components })
    }

    pub fn density(&self) -> f64 {
        self.components
            .iter()
            .map(|value| value.norm_sq())
            .sum()
    }

    /// Conserved Dirac current `j^μ = (ρ, ψ† α ψ)` with `ρ = ψ†ψ` (§12.3).
    pub fn current(&self) -> Result<[f64; 4], String> {
        let rho = self.density();
        if rho <= 1.0e-15 {
            return Err("zero spinor has no current".into());
        }
        let alphas = dirac_alpha();
        let mut out = [rho, 0.0, 0.0, 0.0];
        for (axis, alpha) in alphas.iter().enumerate() {
            let mut sum = Complex::ZERO;
            for row in 0..DIRAC_DIM {
                let mut row_sum = Complex::ZERO;
                for col in 0..DIRAC_DIM {
                    row_sum += alpha.get(row, col) * self.components[col];
                }
                sum += self.components[row].conj() * row_sum;
            }
            if sum.im.abs() > 1.0e-9 {
                return Err("Dirac current is unexpectedly complex".into());
            }
            out[axis + 1] = sum.re;
        }
        Ok(out)
    }

    /// Guidance velocity `v = j / ρ` (§12.3); bounded by one for Dirac current.
    pub fn velocity(&self) -> Result<[f64; 3], String> {
        let current = self.current()?;
        let rho = current[0];
        Ok([
            current[1] / rho,
            current[2] / rho,
            current[3] / rho,
        ])
    }
}

/// A primitive idempotent in the chosen Dirac representation (`ε² = ε`).
pub fn primitive_idempotent() -> ComplexMatrix {
    let mut epsilon = ComplexMatrix::zeros(DIRAC_DIM, DIRAC_DIM).unwrap();
    epsilon.set(0, 0, Complex::ONE).unwrap();
    epsilon
}

#[derive(Clone, Debug, PartialEq)]
pub struct CliffordDensityElement {
    pub left: ComplexMatrix,
    pub epsilon: ComplexMatrix,
    pub right: ComplexMatrix,
    density: ComplexMatrix,
}

impl CliffordDensityElement {
    pub fn new(
        left: ComplexMatrix,
        epsilon: ComplexMatrix,
        right: ComplexMatrix,
    ) -> Result<Self, String> {
        let size = epsilon.rows();
        if epsilon.cols() != size
            || left.rows() != size
            || left.cols() != size
            || right.rows() != size
            || right.cols() != size
        {
            return Err("density factors must be square matrices of the same size".into());
        }
        let square = epsilon.matmul(&epsilon)?;
        if !matrices_close(&square, &epsilon, 1.0e-9) {
            return Err("density epsilon must be idempotent".into());
        }
        let density = left.matmul(&epsilon)?.matmul(&right)?;
        Ok(Self {
            left,
            epsilon,
            right,
            density,
        })
    }

    pub fn density(&self) -> &ComplexMatrix {
        &self.density
    }

    pub fn expectation(&self, observable: &ComplexMatrix) -> Result<Complex, String> {
        if observable.rows() != DIRAC_DIM && observable.rows() != self.density.rows() {
            return Err("observable dimension mismatch".into());
        }
        let product = self.density.matmul(observable)?;
        let mut trace = Complex::ZERO;
        for index in 0..product.rows().min(product.cols()) {
            trace += product.get(index, index);
        }
        Ok(trace)
    }

    /// Conjugate the density element by one propagator: `ρ' = T ρ T†`.
    pub fn propagate(&self, propagator: &Propagator) -> Result<ComplexMatrix, String> {
        if propagator.dimension() != self.density.rows() {
            return Err("propagator dimension mismatch for density element".into());
        }
        let right = self.density.matmul(&propagator.matrix().adjoint())?;
        propagator.matrix().matmul(&right)
    }
}

fn matrices_close(a: &ComplexMatrix, b: &ComplexMatrix, tolerance: f64) -> bool {
    if a.rows() != b.rows() || a.cols() != b.cols() {
        return false;
    }
    for row in 0..a.rows() {
        for col in 0..a.cols() {
            if (a.get(row, col) - b.get(row, col)).norm() > tolerance {
                return false;
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::complex::Complex;

    #[test]
    fn primitive_idempotent_and_density_factorization_hold() {
        let epsilon = primitive_idempotent();
        let square = epsilon.matmul(&epsilon).unwrap();
        assert_eq!(square, epsilon);
        let mut left = ComplexMatrix::identity(4).unwrap();
        let mut right = ComplexMatrix::identity(4).unwrap();
        left.set(0, 1, Complex::new(0.2, 0.1)).unwrap();
        left.set(2, 3, Complex::new(-0.4, 0.3)).unwrap();
        right.set(1, 0, Complex::new(0.5, -0.2)).unwrap();
        let element = CliffordDensityElement::new(left.clone(), epsilon.clone(), right.clone()).unwrap();
        let expected = left.matmul(&epsilon).unwrap().matmul(&right).unwrap();
        assert_eq!(element.density(), &expected);
        let identity = ComplexMatrix::identity(4).unwrap();
        assert_eq!(element.expectation(&identity).unwrap(), Complex::new(1.0, 0.0));
    }

    #[test]
    fn non_idempotent_epsilon_is_rejected() {
        let epsilon = ComplexMatrix::identity(4).unwrap();
        let mut bad = epsilon.clone();
        bad.set(0, 0, Complex::new(2.0, 0.0)).unwrap();
        let left = ComplexMatrix::identity(4).unwrap();
        let right = ComplexMatrix::identity(4).unwrap();
        assert!(CliffordDensityElement::new(left.clone(), bad, right).is_err());
        assert!(CliffordDensityElement::new(left.clone(), epsilon.clone(), left).is_ok());
    }

    #[test]
    fn dirac_spinor_current_is_timelike_and_velocity_bounded() {
        let spinor = DiracSpinor::new([
            Complex::new(1.0, 0.0),
            Complex::new(0.0, 0.0),
            Complex::new(0.2, 0.1),
            Complex::new(-0.1, 0.2),
        ])
        .unwrap();
        let current = spinor.current().unwrap();
        assert!(current[0] > 0.0);
        assert!(current[0] * current[0] - (current[1] * current[1] + current[2] * current[2] + current[3] * current[3]) >= -1.0e-9);
        let velocity = spinor.velocity().unwrap();
        let speed = (velocity[0] * velocity[0] + velocity[1] * velocity[1] + velocity[2] * velocity[2]).sqrt();
        assert!(speed <= 1.0 + 1.0e-9);
    }

    #[test]
    fn unitary_propagation_preserves_trace_of_density() {
        let epsilon = primitive_idempotent();
        let left = ComplexMatrix::identity(4).unwrap();
        let right = ComplexMatrix::identity(4).unwrap();
        let element = CliffordDensityElement::new(left, epsilon, right).unwrap();
        let mut data = vec![Complex::ZERO; 16];
        for row in 0..4 {
            for col in 0..4 {
                data[row * 4 + col] = if row == col {
                    Complex::new(1.0, 0.0)
                } else {
                    Complex::new(0.05 * ((row + col) % 3) as f64, 0.02)
                };
            }
        }
        let t = Propagator::new(ComplexMatrix::new(4, 4, data).unwrap()).unwrap();
        // Use a unitary rotation in the (0,1) plane to check conjugation.
        let mut unitary_data = vec![Complex::ZERO; 16];
        for idx in 0..4 {
            unitary_data[idx * 4 + idx] = Complex::ONE;
        }
        let c = 0.8;
        let s = 0.6;
        unitary_data[0] = Complex::new(c, 0.0);
        unitary_data[1] = Complex::new(-s, 0.0);
        unitary_data[4] = Complex::new(s, 0.0);
        unitary_data[5] = Complex::new(c, 0.0);
        let unitary = Propagator::new(ComplexMatrix::new(4, 4, unitary_data).unwrap()).unwrap();
        let propagated = element.propagate(&unitary).unwrap();
        let original_trace = element.expectation(&ComplexMatrix::identity(4).unwrap()).unwrap();
        let propagated_trace = (0..4).fold(Complex::ZERO, |sum, i| sum + propagated.get(i, i));
        assert!((original_trace - propagated_trace).norm() < 1.0e-10);
        let _ = t;
    }
}
