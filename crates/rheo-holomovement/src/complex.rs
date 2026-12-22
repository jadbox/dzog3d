//! Minimal exact complex scalar/matrix algebra for the HV2 core.
//!
//! No renderer or world type appears here: p-sets, density elements and
//! propagators all share this one complex field.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Complex {
    pub re: f64,
    pub im: f64,
}

impl Complex {
    pub const ZERO: Self = Self { re: 0.0, im: 0.0 };
    pub const ONE: Self = Self { re: 1.0, im: 0.0 };

    pub const fn new(re: f64, im: f64) -> Self {
        Self { re, im }
    }

    pub fn from_polar(radius: f64, phase: f64) -> Self {
        Self::new(radius * phase.cos(), radius * phase.sin())
    }

    pub fn is_finite(self) -> bool {
        self.re.is_finite() && self.im.is_finite()
    }

    pub fn conj(self) -> Self {
        Self::new(self.re, -self.im)
    }

    pub fn norm_sq(self) -> f64 {
        self.re * self.re + self.im * self.im
    }

    pub fn norm(self) -> f64 {
        self.norm_sq().sqrt()
    }

    pub fn scale(self, factor: f64) -> Self {
        Self::new(self.re * factor, self.im * factor)
    }
}

impl std::ops::Add for Complex {
    type Output = Self;
    fn add(self, rhs: Self) -> Self {
        Self::new(self.re + rhs.re, self.im + rhs.im)
    }
}

impl std::ops::AddAssign for Complex {
    fn add_assign(&mut self, rhs: Self) {
        self.re += rhs.re;
        self.im += rhs.im;
    }
}

impl std::ops::Sub for Complex {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self {
        Self::new(self.re - rhs.re, self.im - rhs.im)
    }
}

impl std::ops::SubAssign for Complex {
    fn sub_assign(&mut self, rhs: Self) {
        self.re -= rhs.re;
        self.im -= rhs.im;
    }
}

impl std::ops::Neg for Complex {
    type Output = Self;
    fn neg(self) -> Self {
        Self::new(-self.re, -self.im)
    }
}

impl std::ops::Mul for Complex {
    type Output = Self;
    fn mul(self, rhs: Self) -> Self {
        Self::new(
            self.re * rhs.re - self.im * rhs.im,
            self.re * rhs.im + self.im * rhs.re,
        )
    }
}

impl std::ops::Mul<f64> for Complex {
    type Output = Self;
    fn mul(self, rhs: f64) -> Self {
        self.scale(rhs)
    }
}

impl std::ops::Div for Complex {
    type Output = Self;
    fn div(self, rhs: Self) -> Self {
        let denominator = rhs.norm_sq();
        if denominator <= f64::MIN_POSITIVE {
            return Self::ZERO;
        }
        let numerator = self * rhs.conj();
        Self::new(numerator.re / denominator, numerator.im / denominator)
    }
}

impl std::ops::Div<f64> for Complex {
    type Output = Self;
    fn div(self, rhs: f64) -> Self {
        if rhs.abs() <= f64::MIN_POSITIVE {
            return Self::ZERO;
        }
        Self::new(self.re / rhs, self.im / rhs)
    }
}

/// Row-major dense complex matrix used by the exact CPU reference.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ComplexMatrix {
    rows: usize,
    cols: usize,
    data: Vec<Complex>,
}

impl ComplexMatrix {
    pub fn new(rows: usize, cols: usize, data: Vec<Complex>) -> Result<Self, String> {
        if rows == 0 || cols == 0 {
            return Err("matrix dimensions must be non-zero".into());
        }
        if data.len() != rows * cols {
            return Err(format!(
                "matrix has {} entries, expected {}",
                data.len(),
                rows * cols
            ));
        }
        if data.iter().any(|value| !value.is_finite()) {
            return Err("matrix contains a non-finite entry".into());
        }
        Ok(Self { rows, cols, data })
    }

    pub fn zeros(rows: usize, cols: usize) -> Result<Self, String> {
        if rows == 0 || cols == 0 {
            return Err("matrix dimensions must be non-zero".into());
        }
        Ok(Self {
            rows,
            cols,
            data: vec![Complex::ZERO; rows * cols],
        })
    }

    pub fn identity(size: usize) -> Result<Self, String> {
        let mut matrix = Self::zeros(size, size)?;
        for index in 0..size {
            matrix.set(index, index, Complex::ONE)?;
        }
        Ok(matrix)
    }

    pub fn from_rows(rows: &[Vec<Complex>]) -> Result<Self, String> {
        if rows.is_empty() || rows[0].is_empty() {
            return Err("matrix rows must be non-empty".into());
        }
        let cols = rows[0].len();
        if rows.iter().any(|row| row.len() != cols) {
            return Err("ragged matrix rows".into());
        }
        let data = rows.iter().flatten().copied().collect();
        Self::new(rows.len(), cols, data)
    }

    pub fn rows(&self) -> usize {
        self.rows
    }

    pub fn cols(&self) -> usize {
        self.cols
    }

    pub fn get(&self, row: usize, col: usize) -> Complex {
        self.data[row * self.cols + col]
    }

    pub fn set(&mut self, row: usize, col: usize, value: Complex) -> Result<(), String> {
        if row >= self.rows || col >= self.cols {
            return Err(format!("matrix index ({row},{col}) out of bounds"));
        }
        if !value.is_finite() {
            return Err("matrix value is not finite".into());
        }
        self.data[row * self.cols + col] = value;
        Ok(())
    }

    pub fn transpose(&self) -> Self {
        let mut out = Self {
            rows: self.cols,
            cols: self.rows,
            data: vec![Complex::ZERO; self.data.len()],
        };
        for row in 0..self.rows {
            for col in 0..self.cols {
                out.data[col * out.cols + row] = self.get(row, col);
            }
        }
        out
    }

    pub fn adjoint(&self) -> Self {
        let mut out = self.transpose();
        for value in &mut out.data {
            *value = value.conj();
        }
        out
    }

    pub fn matmul(&self, rhs: &Self) -> Result<Self, String> {
        if self.cols != rhs.rows {
            return Err(format!(
                "matrix shape mismatch: {}x{} * {}x{}",
                self.rows, self.cols, rhs.rows, rhs.cols
            ));
        }
        let mut out = Self::zeros(self.rows, rhs.cols)?;
        for row in 0..self.rows {
            for col in 0..rhs.cols {
                let mut sum = Complex::ZERO;
                for k in 0..self.cols {
                    sum += self.get(row, k) * rhs.get(k, col);
                }
                out.set(row, col, sum)?;
            }
        }
        Ok(out)
    }

    pub fn frobenius_norm(&self) -> f64 {
        self.data.iter().map(|value| value.norm_sq()).sum::<f64>().sqrt()
    }

    pub fn max_abs(&self) -> f64 {
        self.data.iter().map(|value| value.norm()).fold(0.0, f64::max)
    }

    /// Solve `self * x = rhs` column-by-column by Gauss-Jordan elimination.
    pub fn inverse(&self) -> Result<Self, String> {
        if self.rows != self.cols {
            return Err("inverse requires a square matrix".into());
        }
        let n = self.rows;
        let mut augmented = Vec::with_capacity(n);
        for row in 0..n {
            let mut line = Vec::with_capacity(2 * n);
            for col in 0..n {
                line.push(self.get(row, col));
            }
            for col in 0..n {
                line.push(if row == col { Complex::ONE } else { Complex::ZERO });
            }
            augmented.push(line);
        }
        for col in 0..n {
            let mut pivot_row = col;
            let mut pivot_size = augmented[col][col].norm();
            for row in col + 1..n {
                let size = augmented[row][col].norm();
                if size > pivot_size {
                    pivot_size = size;
                    pivot_row = row;
                }
            }
            if pivot_size <= 1.0e-12 {
                return Err("matrix is singular".into());
            }
            if pivot_row != col {
                augmented.swap(col, pivot_row);
            }
            let pivot = augmented[col][col];
            for entry in &mut augmented[col] {
                *entry = *entry / pivot;
            }
            for row in 0..n {
                if row == col {
                    continue;
                }
                let factor = augmented[row][col];
                if factor.norm() <= 1.0e-18 {
                    continue;
                }
                for index in 0..2 * n {
                    let subtract = factor * augmented[col][index];
                    augmented[row][index] = augmented[row][index] - subtract;
                }
            }
        }
        let mut out = Self::zeros(n, n)?;
        for row in 0..n {
            for col in 0..n {
                out.set(row, col, augmented[row][n + col])?;
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: Complex, b: Complex, tol: f64) -> bool {
        (a - b).norm() <= tol
    }

    #[test]
    fn complex_arithmetic_is_consistent() {
        let a = Complex::new(1.5, -2.0);
        let b = Complex::new(-0.5, 0.75);
        let quotient = a / b;
        assert!(close(quotient * b, a, 1.0e-12));
        assert!(close(a.conj() * a, Complex::new(a.norm_sq(), 0.0), 1.0e-12));
    }

    #[test]
    fn complex_matrix_inverse_round_trips() {
        let matrix = ComplexMatrix::from_rows(&[
            vec![Complex::new(2.0, 0.0), Complex::new(1.0, -1.0)],
            vec![Complex::new(0.5, 1.0), Complex::new(3.0, 0.0)],
        ])
        .unwrap();
        let inverse = matrix.inverse().unwrap();
        let identity = matrix.matmul(&inverse).unwrap();
        let expected = ComplexMatrix::identity(2).unwrap();
        for row in 0..2 {
            for col in 0..2 {
                assert!(close(identity.get(row, col), expected.get(row, col), 1.0e-10));
            }
        }
        assert_eq!(matrix.adjoint().get(0, 1), matrix.get(1, 0).conj());
    }
}
