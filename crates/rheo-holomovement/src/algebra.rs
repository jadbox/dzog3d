//! Transformation algebra, idempotent projections and partial groupoid law
//! (§15.7; HM2 seed).

use crate::complex::{Complex, ComplexMatrix};
use crate::propagator::Propagator;

#[derive(Clone, Debug, PartialEq)]
pub struct ProjectionOperator {
    matrix: ComplexMatrix,
}

impl ProjectionOperator {
    pub fn new(matrix: ComplexMatrix) -> Result<Self, String> {
        if matrix.rows() != matrix.cols() {
            return Err("projection must be square".into());
        }
        let square = matrix.matmul(&matrix)?;
        if !matrices_close(&square, &matrix, 1.0e-9) {
            return Err("projection operator is not idempotent (P² != P)".into());
        }
        Ok(Self { matrix })
    }

    pub fn matrix(&self) -> &ComplexMatrix {
        &self.matrix
    }

    pub fn apply(&self, state: &[Complex]) -> Result<Vec<Complex>, String> {
        apply_matrix(&self.matrix, state)
    }

    /// Propagate a projection by unitary conjugation `P' = T P T†`.
    pub fn conjugate_by(&self, propagator: &Propagator) -> Result<Self, String> {
        if propagator.dimension() != self.matrix.rows() {
            return Err("projection/propagator dimension mismatch".into());
        }
        let left = propagator.matrix().matmul(&self.matrix)?;
        let right = left.matmul(&propagator.matrix().adjoint())?;
        Self::new(right)
    }

    pub fn is_idempotent(&self, tolerance: f64) -> Result<bool, String> {
        Ok(matrices_close(
            &self.matrix.matmul(&self.matrix)?,
            &self.matrix,
            tolerance,
        ))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ObserverIdempotent {
    pub id: u64,
    pub projection: ProjectionOperator,
}

impl ObserverIdempotent {
    pub fn new(id: u64, projection: ProjectionOperator) -> Self {
        Self { id, projection }
    }

    pub fn observe(&self, state: &[Complex]) -> Result<Vec<Complex>, String> {
        self.projection.apply(state)
    }
}

/// One partial groupoid process `source -> target` carrying a linear operator.
#[derive(Clone, Debug, PartialEq)]
pub struct GroupoidElement {
    pub source: u64,
    pub target: u64,
    pub operator: ComplexMatrix,
}

impl GroupoidElement {
    pub fn new(source: u64, target: u64, operator: ComplexMatrix) -> Result<Self, String> {
        if operator.rows() != operator.cols() {
            return Err("groupoid operator must be square".into());
        }
        Ok(Self {
            source,
            target,
            operator,
        })
    }

    /// Compose `self` followed by `next`, defined only when `self.target == next.source`.
    pub fn compose(&self, next: &Self) -> Result<Self, String> {
        if self.target != next.source || self.operator.rows() != next.operator.rows() {
            return Err("groupoid composition requires matching target/source and dimension".into());
        }
        Ok(Self {
            source: self.source,
            target: next.target,
            operator: next.operator.matmul(&self.operator)?,
        })
    }
}

pub fn apply_matrix(matrix: &ComplexMatrix, state: &[Complex]) -> Result<Vec<Complex>, String> {
    if state.len() != matrix.cols() {
        return Err(format!(
            "state length {} does not match matrix cols {}",
            state.len(),
            matrix.cols()
        ));
    }
    if state.iter().any(|value| !value.is_finite()) {
        return Err("state contains a non-finite component".into());
    }
    let mut out = vec![Complex::ZERO; matrix.rows()];
    for row in 0..matrix.rows() {
        let mut sum = Complex::ZERO;
        for col in 0..matrix.cols() {
            sum += matrix.get(row, col) * state[col];
        }
        out[row] = sum;
    }
    Ok(out)
}

pub fn matrix_power(operator: &ComplexMatrix, exponent: u32) -> Result<ComplexMatrix, String> {
    if operator.rows() != operator.cols() {
        return Err("matrix power needs a square matrix".into());
    }
    let mut result = ComplexMatrix::identity(operator.rows())?;
    let mut base = operator.clone();
    let mut power = exponent;
    while power > 0 {
        if power & 1 == 1 {
            result = result.matmul(&base)?;
        }
        power >>= 1;
        if power > 0 {
            base = base.matmul(&base)?;
        }
    }
    Ok(result)
}

pub fn commutator(left: &ComplexMatrix, right: &ComplexMatrix) -> Result<ComplexMatrix, String> {
    if left.rows() != left.cols() || right.rows() != right.cols() || left.rows() != right.rows() {
        return Err("commutator needs square matrices of equal dimension".into());
    }
    let lr = left.matmul(right)?;
    let rl = right.matmul(left)?;
    let mut out = ComplexMatrix::zeros(left.rows(), left.cols())?;
    for row in 0..left.rows() {
        for col in 0..left.cols() {
            out.set(row, col, lr.get(row, col) - rl.get(row, col))?;
        }
    }
    Ok(out)
}

/// Apply a coherent complex superposition `Σ c_n O_n ψ`. The complex
/// coefficients retain interference; this is not a positive mixture.
pub fn superposition_apply(
    terms: &[(Complex, ComplexMatrix)],
    state: &[Complex],
) -> Result<Vec<Complex>, String> {
    if terms.is_empty() {
        return Err("superposition needs at least one operator term".into());
    }
    let dim = terms[0].1.rows();
    if terms.iter().any(|(_, operator)| operator.rows() != dim || operator.cols() != dim) {
        return Err("superposition operators have inconsistent dimensions".into());
    }
    let mut out = vec![Complex::ZERO; dim];
    for (coefficient, operator) in terms {
        if !coefficient.is_finite() {
            return Err("superposition coefficient is not finite".into());
        }
        let applied = apply_matrix(operator, state)?;
        for (slot, value) in out.iter_mut().zip(applied) {
            *slot += *coefficient * value;
        }
    }
    Ok(out)
}

pub(crate) fn matrices_close(a: &ComplexMatrix, b: &ComplexMatrix, tolerance: f64) -> bool {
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
    use crate::propagator::Propagator;

    fn projection_2() -> ProjectionOperator {
        let mut m = ComplexMatrix::zeros(2, 2).unwrap();
        m.set(0, 0, Complex::ONE).unwrap();
        ProjectionOperator::new(m).unwrap()
    }

    fn rotation_2(angle: f64, dim: usize) -> Propagator {
        let mut m = ComplexMatrix::identity(dim).unwrap();
        if dim >= 2 {
            let c = angle.cos();
            let s = angle.sin();
            m.set(0, 0, Complex::new(c, 0.0)).unwrap();
            m.set(0, 1, Complex::new(-s, 0.0)).unwrap();
            m.set(1, 0, Complex::new(s, 0.0)).unwrap();
            m.set(1, 1, Complex::new(c, 0.0)).unwrap();
        }
        Propagator::new(m).unwrap()
    }

    #[test]
    fn idempotent_projection_rejects_non_idempotent_and_preserves_purity() {
        let projection = projection_2();
        assert!(projection.is_idempotent(1.0e-12).unwrap());
        let state = vec![Complex::new(0.8, 0.2), Complex::new(-0.3, 0.5)];
        let projected = projection.apply(&state).unwrap();
        let again = projection.apply(&projected).unwrap();
        assert_eq!(projected, again);
        let rotate = rotation_2(0.7, 2);
        let moved = projection.conjugate_by(&rotate).unwrap();
        assert!(moved.is_idempotent(1.0e-12).unwrap());
        // Propagating a projected pure state equals projecting the propagated
        // state through the propagated projection (T P ψ = (T P T†) T ψ).
        let evolved = rotate.unfold(&state).unwrap();
        let projected_evolved = moved.apply(&evolved).unwrap();
        let evolved_projected = rotate.unfold(&projected).unwrap();
        for (left, right) in projected_evolved.iter().zip(&evolved_projected) {
            assert!((*left - *right).norm() < 1.0e-12);
        }
        let mut bad = ComplexMatrix::zeros(2, 2).unwrap();
        bad.set(0, 0, Complex::new(2.0, 0.0)).unwrap();
        assert!(ProjectionOperator::new(bad).is_err());
    }

    #[test]
    fn groupoid_composition_is_partial_and_associative() {
        let identity = GroupoidElement::new(
            0,
            1,
            ComplexMatrix::identity(2).unwrap(),
        )
        .unwrap();
        let next = GroupoidElement::new(
            1,
            2,
            ComplexMatrix::identity(2).unwrap(),
        )
        .unwrap();
        let composed = identity.compose(&next).unwrap();
        assert_eq!((composed.source, composed.target), (0, 2));
        assert!(identity.compose(&identity).is_err());
        let a = GroupoidElement::new(0, 1, ComplexMatrix::identity(2).unwrap()).unwrap();
        let b = GroupoidElement::new(1, 2, ComplexMatrix::identity(2).unwrap()).unwrap();
        let c = GroupoidElement::new(2, 3, ComplexMatrix::identity(2).unwrap()).unwrap();
        assert_eq!(a.compose(&b).unwrap().compose(&c).unwrap(), a.compose(&b.compose(&c).unwrap()).unwrap());
        let observer = ObserverIdempotent::new(7, projection_2());
        let state = vec![Complex::new(0.5, 0.0), Complex::new(0.2, -0.4)];
        assert_eq!(observer.observe(&state).unwrap(), projection_2().apply(&state).unwrap());
    }

    #[test]
    fn noncommuting_generators_and_coherent_superposition_interfere() {
        let mut a = ComplexMatrix::zeros(2, 2).unwrap();
        a.set(0, 1, Complex::ONE).unwrap();
        a.set(1, 0, Complex::ONE).unwrap();
        let mut y = ComplexMatrix::zeros(2, 2).unwrap();
        y.set(0, 1, Complex::new(0.0, -1.0)).unwrap();
        y.set(1, 0, Complex::new(0.0, 1.0)).unwrap();
        let comm = commutator(&a, &y).unwrap();
        assert!(comm.max_abs() > 1.0e-9);
        assert_eq!(matrix_power(&a, 0).unwrap(), ComplexMatrix::identity(2).unwrap());
        let sq = matrix_power(&a, 2).unwrap();
        assert_eq!(sq, ComplexMatrix::identity(2).unwrap());

        let state = vec![Complex::ONE, Complex::ZERO];
        // Opposite-phase terms cancel: interference, not mixture.
        let cancel = superposition_apply(
            &[
                (Complex::new(1.0, 0.0), ComplexMatrix::identity(2).unwrap()),
                (Complex::new(-1.0, 0.0), ComplexMatrix::identity(2).unwrap()),
            ],
            &state,
        )
        .unwrap();
        assert!(cancel.iter().map(|value| value.norm_sq()).sum::<f64>() < 1.0e-20);
        // Same-phase terms add coherently (Born weight 4x one term).
        let add = superposition_apply(
            &[
                (Complex::new(1.0, 0.0), ComplexMatrix::identity(2).unwrap()),
                (Complex::new(1.0, 0.0), ComplexMatrix::identity(2).unwrap()),
            ],
            &state,
        )
        .unwrap();
        assert!((add.iter().map(|value| value.norm_sq()).sum::<f64>() - 4.0).abs() < 1.0e-12);
    }
}
