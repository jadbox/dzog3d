//! Spectral/ROM primitives.
//!
//! This is the dependency-light T0.0 surface. T0.9 selects the offline dense/
//! matrix-free backend (`faer` or an alternative); T3.5 adds the ROM workflow.
//! Nothing here is used in the per-frame GPU loop.

/// A square linear operator with a matrix-free application.
pub trait LinearOperator {
    fn size(&self) -> usize;
    fn apply(&self, x: &[f64], out: &mut [f64]) -> Result<(), String>;
}

/// Small dense row-major operator for tests and mode-level work.
#[derive(Clone, Debug, PartialEq)]
pub struct DenseOperator {
    n: usize,
    rows: Vec<Vec<f64>>,
}

impl DenseOperator {
    pub fn new(rows: Vec<Vec<f64>>) -> Result<Self, String> {
        let n = rows.len();
        if rows.iter().any(|row| row.len() != n) {
            return Err("operator must be square".into());
        }
        if rows.iter().flatten().any(|v| !v.is_finite()) {
            return Err("operator contains a non-finite value".into());
        }
        Ok(Self { n, rows })
    }

    pub fn row(&self, index: usize) -> &[f64] {
        &self.rows[index]
    }
}

impl LinearOperator for DenseOperator {
    fn size(&self) -> usize {
        self.n
    }

    fn apply(&self, x: &[f64], out: &mut [f64]) -> Result<(), String> {
        if x.len() != self.n || out.len() != self.n {
            return Err("operator dimension mismatch".into());
        }
        for (i, row) in self.rows.iter().enumerate() {
            out[i] = row.iter().zip(x).map(|(a, b)| a * b).sum();
        }
        Ok(())
    }
}

/// Rayleigh quotient `xᵀ A x / xᵀ x`.
pub fn rayleigh_quotient(op: &impl LinearOperator, x: &[f64]) -> Result<f64, String> {
    if x.len() != op.size() {
        return Err("vector dimension mismatch".into());
    }
    let mut ax = vec![0.0; x.len()];
    op.apply(x, &mut ax)?;
    let num: f64 = ax.iter().zip(x).map(|(a, b)| a * b).sum();
    let den: f64 = x.iter().map(|v| v * v).sum();
    if den <= f64::EPSILON {
        return Err("zero vector".into());
    }
    Ok(num / den)
}

/// Power iteration for the dominant eigenpair. Returns `(eigenvalue, vector)`.
pub fn power_iteration(
    op: &impl LinearOperator,
    seed: &[f64],
    iterations: usize,
) -> Result<(f64, Vec<f64>), String> {
    if seed.len() != op.size() {
        return Err("seed dimension mismatch".into());
    }
    let mut x = seed.to_vec();
    let norm = x.iter().map(|v| v * v).sum::<f64>().sqrt();
    if norm <= f64::EPSILON {
        return Err("zero seed".into());
    }
    for value in &mut x {
        *value /= norm;
    }
    let mut y = vec![0.0; x.len()];
    let mut lambda = 0.0;
    for _ in 0..iterations {
        op.apply(&x, &mut y)?;
        lambda = x.iter().zip(&y).map(|(a, b)| a * b).sum();
        let norm = y.iter().map(|v| v * v).sum::<f64>().sqrt();
        if norm <= f64::EPSILON {
            return Err("operator collapsed the vector".into());
        }
        for value in &mut y {
            *value /= norm;
        }
        x.copy_from_slice(&y);
    }
    Ok((lambda, x))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn power_iteration_finds_dominant_diagonal() {
        let op = DenseOperator::new(vec![vec![2.0, 0.0], vec![0.0, 1.0]]).unwrap();
        let (lambda, vector) = power_iteration(&op, &[1.0, 1.0], 64).unwrap();
        assert!((lambda - 2.0).abs() < 1.0e-6);
        assert!(vector[0].abs() > 0.99);
    }

    #[test]
    fn rayleigh_quotient_of_eigenvector_is_eigenvalue() {
        let op = DenseOperator::new(vec![vec![3.0, 0.0], vec![0.0, -1.0]]).unwrap();
        let q = rayleigh_quotient(&op, &[1.0, 0.0]).unwrap();
        assert!((q - 3.0).abs() < 1.0e-12);
    }

    #[test]
    fn rejects_non_square() {
        assert!(DenseOperator::new(vec![vec![1.0, 2.0]]).is_err());
    }
}
