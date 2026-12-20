//! Active configuration whole charts and certified truncation bounds (HM4).
//!
//! A whole is a joint complex state over active configuration factors. It is
//! factorized only when its bipartition rank is one; a truncation returns an
//! explicit residual bound and never silently clips entanglement.

use serde::{Deserialize, Serialize};

use crate::complex::{Complex, ComplexMatrix};
use crate::algebra::apply_matrix;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct TruncationBound {
    pub split: usize,
    pub max_rank: usize,
    pub achieved_rank: usize,
    pub residual_norm: f64,
    pub relative_residual: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WholeChart {
    dimensions: Vec<usize>,
    state: Vec<Complex>,
}

impl WholeChart {
    pub fn new(dimensions: Vec<usize>, state: Vec<Complex>) -> Result<Self, String> {
        if dimensions.is_empty() {
            return Err("whole chart needs at least one configuration factor".into());
        }
        if dimensions.iter().any(|dim| *dim == 0) {
            return Err("whole chart factor dimensions must be non-zero".into());
        }
        let count = dimensions
            .iter()
            .try_fold(1usize, |acc, dim| acc.checked_mul(*dim))
            .ok_or_else(|| "whole chart dimensions overflow".to_string())?;
        if state.len() != count {
            return Err(format!("whole chart has {} amplitudes, expected {count}", state.len()));
        }
        if state.iter().any(|value| !value.is_finite()) {
            return Err("whole chart contains a non-finite amplitude".into());
        }
        Ok(Self { dimensions, state })
    }

    pub fn dimensions(&self) -> &[usize] {
        &self.dimensions
    }

    pub fn state(&self) -> &[Complex] {
        &self.state
    }

    pub fn norm_sq(&self) -> f64 {
        self.state.iter().map(|value| value.norm_sq()).sum()
    }

    pub fn normalized(&self) -> Result<Self, String> {
        let norm = self.norm_sq().sqrt();
        if norm <= 1.0e-15 {
            return Err("cannot normalize a zero whole chart".into());
        }
        Ok(Self {
            dimensions: self.dimensions.clone(),
            state: self.state.iter().map(|value| *value / norm).collect(),
        })
    }

    fn split_shape(&self, split: usize) -> Result<(usize, usize), String> {
        if split == 0 || split >= self.dimensions.len() {
            return Err("split must separate at least one factor on each side".into());
        }
        let left = self.dimensions[..split].iter().product::<usize>();
        let right = self.dimensions[split..].iter().product::<usize>();
        Ok((left, right))
    }

    /// Reshape the joint state as `left_dim x right_dim` for a bipartition.
    pub fn split_matrix(&self, split: usize) -> Result<ComplexMatrix, String> {
        let (left, right) = self.split_shape(split)?;
        ComplexMatrix::new(left, right, self.state.clone())
    }

    /// Reduced density of the left subsystem (`ρ_L = M M†`).
    pub fn reduced_density_left(&self, split: usize) -> Result<ComplexMatrix, String> {
        let matrix = self.split_matrix(split)?;
        matrix.matmul(&matrix.adjoint())
    }

    /// Purity `Tr(ρ_L²)`; one for a product state, `< 1` when entangled.
    pub fn purity(&self, split: usize) -> Result<f64, String> {
        let rho = self.reduced_density_left(split)?;
        let mut purity = 0.0;
        for row in 0..rho.rows() {
            for col in 0..rho.cols() {
                purity += rho.get(row, col).norm_sq();
            }
        }
        Ok(purity)
    }

    fn column_basis(
        &self,
        split: usize,
        max_rank: usize,
        tolerance: f64,
    ) -> Result<(Vec<Vec<Complex>>, usize, usize), String> {
        let (left, right) = self.split_shape(split)?;
        let matrix = self.split_matrix(split)?;
        let mut columns: Vec<Vec<Complex>> = Vec::with_capacity(right);
        for col in 0..right {
            columns.push((0..left).map(|row| matrix.get(row, col)).collect());
        }
        let total_norm = self.norm_sq().sqrt();
        let threshold = tolerance * total_norm;
        let mut basis: Vec<Vec<Complex>> = Vec::new();
        let limit = max_rank.min(left).min(right);
        while basis.len() < limit {
            let mut best: Option<(usize, f64, Vec<Complex>)> = None;
            for column in &columns {
                let residual = subtract_projection(column, &basis);
                let norm = residual.iter().map(|value| value.norm_sq()).sum::<f64>().sqrt();
                if best.as_ref().map_or(true, |(_, best_norm, _)| norm > *best_norm) {
                    best = Some((0, norm, residual));
                }
            }
            let Some((_, norm, residual)) = best else {
                break;
            };
            if norm <= threshold.max(1.0e-15) {
                break;
            }
            let normalized = residual.iter().map(|value| *value / norm).collect();
            basis.push(normalized);
        }
        Ok((basis, left, right))
    }

    pub fn schmidt_rank(&self, split: usize, relative_tolerance: f64) -> Result<usize, String> {
        if !relative_tolerance.is_finite() || relative_tolerance < 0.0 {
            return Err("factorization tolerance must be finite and non-negative".into());
        }
        let (basis, _, _) = self.column_basis(split, usize::MAX, relative_tolerance)?;
        Ok(basis.len())
    }

    pub fn is_factorized(&self, split: usize, relative_tolerance: f64) -> Result<bool, String> {
        Ok(self.schmidt_rank(split, relative_tolerance)? <= 1)
    }

    /// Project the state onto an explicit rank-`max_rank` column subspace,
    /// returning the new whole and the certified residual norm bound.
    pub fn truncate(&self, split: usize, max_rank: usize) -> Result<(Self, TruncationBound), String> {
        let total_norm = self.norm_sq().sqrt();
        if total_norm <= 1.0e-15 {
            return Err("cannot truncate a zero whole chart".into());
        }
        let (left, right) = self.split_shape(split)?;
        let (basis, _, _) = self.column_basis(split, max_rank, 0.0)?;
        let matrix = self.split_matrix(split)?;
        let mut projected = vec![Complex::ZERO; self.state.len()];
        let mut residual_sq = 0.0;
        for col in 0..right {
            let column: Vec<Complex> = (0..left).map(|row| matrix.get(row, col)).collect();
            let mut approximation = vec![Complex::ZERO; left];
            for vector in &basis {
                let mut inner = Complex::ZERO;
                for (a, b) in vector.iter().zip(&column) {
                    inner += a.conj() * *b;
                }
                for (slot, value) in approximation.iter_mut().zip(vector) {
                    *slot += inner * *value;
                }
            }
            for row in 0..left {
                let residual = column[row] - approximation[row];
                residual_sq += residual.norm_sq();
                projected[row * right + col] = approximation[row];
            }
        }
        let residual_norm = residual_sq.sqrt();
        let bound = TruncationBound {
            split,
            max_rank,
            achieved_rank: basis.len(),
            residual_norm,
            relative_residual: residual_norm / total_norm,
        };
        let truncated = Self::new(self.dimensions.clone(), projected)?;
        Ok((truncated, bound))
    }

    /// Tensor product of normalized local factors; result is factorized.
    pub fn product_state(dimensions: Vec<usize>, factors: &[Vec<Complex>]) -> Result<Self, String> {
        if factors.len() != dimensions.len() || factors.is_empty() {
            return Err("product_state needs one factor per dimension".into());
        }
        if factors
            .iter()
            .zip(&dimensions)
            .any(|(factor, dim)| factor.len() != *dim || factor.iter().any(|value| !value.is_finite()))
        {
            return Err("product factor shape/value mismatch".into());
        }
        let mut state = vec![Complex::ONE];
        for factor in factors {
            let mut next = Vec::with_capacity(state.len() * factor.len());
            for left in &state {
                for right in factor {
                    next.push(*left * *right);
                }
            }
            state = next;
        }
        Self::new(dimensions, state)
    }
}

fn subtract_projection(vector: &[Complex], basis: &[Vec<Complex>]) -> Vec<Complex> {
    let mut residual = vector.to_vec();
    for basis_vector in basis {
        let mut inner = Complex::ZERO;
        for (a, b) in basis_vector.iter().zip(&residual) {
            inner += a.conj() * *b;
        }
        for (slot, value) in residual.iter_mut().zip(basis_vector) {
            *slot -= inner * *value;
        }
    }
    residual
}

/// Explicit two-way coupling hook between a lower and an upper whole level
/// (order of implicate orders, §15.11). Both directions are retained in the
/// record; no one-way decorative hierarchy is allowed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TwoWayCoupling {
    pub lower_to_upper: ComplexMatrix,
    pub upper_to_lower: ComplexMatrix,
}

impl TwoWayCoupling {
    pub fn new(
        lower_dimension: usize,
        upper_dimension: usize,
        lower_to_upper: ComplexMatrix,
        upper_to_lower: ComplexMatrix,
    ) -> Result<Self, String> {
        if lower_dimension == 0 || upper_dimension == 0 {
            return Err("whole-level dimensions must be non-zero".into());
        }
        if lower_to_upper.rows() != upper_dimension
            || lower_to_upper.cols() != lower_dimension
            || upper_to_lower.rows() != lower_dimension
            || upper_to_lower.cols() != upper_dimension
        {
            return Err("two-way coupling operator shapes disagree with levels".into());
        }
        Ok(Self {
            lower_to_upper,
            upper_to_lower,
        })
    }

    pub fn exchange(
        &self,
        lower: &[Complex],
        upper: &[Complex],
    ) -> Result<(Vec<Complex>, Vec<Complex>), String> {
        if lower.len() != self.lower_to_upper.cols() || upper.len() != self.upper_to_lower.cols() {
            return Err("coupling state length mismatch".into());
        }
        let lower_to_upper = apply_matrix(&self.lower_to_upper, lower)?;
        let upper_to_lower = apply_matrix(&self.upper_to_lower, upper)?;
        Ok((lower_to_upper, upper_to_lower))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::complex::Complex;

    fn inv_sqrt2() -> f64 {
        1.0 / 2.0f64.sqrt()
    }

    #[test]
    fn product_state_is_rank_one_pure_and_exactly_truncatable() {
        let state = WholeChart::product_state(
            vec![2, 2],
            &[
                vec![Complex::new(0.6, 0.0), Complex::new(0.8, 0.0)],
                vec![Complex::new(0.3, 0.4), Complex::new(0.8, 0.2)],
            ],
        )
        .unwrap();
        let normalized = state.normalized().unwrap();
        assert!(normalized.is_factorized(1, 1.0e-10).unwrap());
        assert!((normalized.schmidt_rank(1, 1.0e-10).unwrap() == 1));
        let (_, bound) = normalized.truncate(1, 1).unwrap();
        assert!(bound.residual_norm < 1.0e-10);
        assert!((normalized.purity(1).unwrap() - 1.0).abs() < 1.0e-10);
    }

    #[test]
    fn bell_and_ghz_are_entangled_and_truncation_reports_residual() {
        let inv = inv_sqrt2();
        let bell = WholeChart::new(
            vec![2, 2],
            vec![
                Complex::new(inv, 0.0),
                Complex::ZERO,
                Complex::ZERO,
                Complex::new(inv, 0.0),
            ],
        )
        .unwrap();
        assert!(!bell.is_factorized(1, 1.0e-10).unwrap());
        assert!((bell.purity(1).unwrap() - 0.5).abs() < 1.0e-10);
        let (_, bound) = bell.truncate(1, 1).unwrap();
        assert!((bound.residual_norm - inv).abs() < 1.0e-10);
        assert_eq!(bound.achieved_rank, 1);
        // rank 2 is exact.
        let (_, exact) = bell.truncate(1, 2).unwrap();
        assert!(exact.residual_norm < 1.0e-10);

        let mut ghz = vec![Complex::ZERO; 8];
        ghz[0] = Complex::new(inv, 0.0);
        ghz[7] = Complex::new(inv, 0.0);
        let ghz = WholeChart::new(vec![2, 2, 2], ghz).unwrap();
        assert!(!ghz.is_factorized(2, 1.0e-10).unwrap());
        assert_eq!(ghz.schmidt_rank(2, 1.0e-10).unwrap(), 2);
        let (_, bound) = ghz.truncate(2, 1).unwrap();
        assert!((bound.residual_norm - inv).abs() < 1.0e-10);
        let (_, exact) = ghz.truncate(2, 2).unwrap();
        assert!(exact.residual_norm < 1.0e-10);
    }

    #[test]
    fn two_way_coupling_hook_exchanges_in_both_directions() {
        let forward = ComplexMatrix::from_rows(&[
            vec![Complex::new(0.5, 0.0), Complex::new(0.1, 0.2)],
        ])
        .unwrap();
        let backward = ComplexMatrix::from_rows(&[
            vec![Complex::new(0.3, 0.0)],
            vec![Complex::new(-0.2, 0.1)],
        ])
        .unwrap();
        let coupling = TwoWayCoupling::new(2, 1, forward, backward.clone()).unwrap();
        let (up, down) = coupling
            .exchange(
                &[Complex::new(1.0, 0.0), Complex::new(0.2, -0.1)],
                &[Complex::new(0.8, 0.0)],
            )
            .unwrap();
        assert!(up[0].norm() > 0.4);
        assert!(down[0].norm() > 0.1 && down[1].norm() > 0.1);
        assert!(TwoWayCoupling::new(2, 1, ComplexMatrix::identity(2).unwrap(), backward).is_err());
    }

    #[test]
    fn random_whole_state_truncation_has_certified_positive_residual() {
        let inv = inv_sqrt2();
        let state = WholeChart::new(
            vec![2, 2, 2],
            vec![
                Complex::new(0.2, 0.1),
                Complex::new(-0.3, 0.4),
                Complex::new(0.5, -0.2),
                Complex::new(0.1, 0.3),
                Complex::new(-0.4, 0.2),
                Complex::new(0.3, 0.5),
                Complex::new(0.2, -0.1),
                Complex::new(0.4, 0.4),
            ],
        )
        .unwrap()
        .normalized()
        .unwrap();
        assert!(!state.is_factorized(1, 1.0e-6).unwrap());
        let (approx, bound) = state.truncate(1, 1).unwrap();
        assert!(bound.relative_residual > 1.0e-6);
        assert_eq!(bound.achieved_rank, 1);
        let mut diff = 0.0;
        for (a, b) in state.state().iter().zip(approx.state()) {
            diff += (*a - *b).norm_sq();
        }
        assert!((diff.sqrt() - bound.residual_norm).abs() < 1.0e-10);
        // Rank 2 is the full left dimension for a 2x4 split (exact here).
        let (_, exact) = state.truncate(1, 2).unwrap();
        assert!(exact.residual_norm < 1.0e-10);
        let _ = inv;
    }
}
