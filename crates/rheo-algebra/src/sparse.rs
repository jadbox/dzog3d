//! Small deterministic CSR matrix used for incidence/boundary operators.
//!
//! The engine's Hodge layer is offline and small. This is the reusable assembly
//! and rank primitive; large-scale sparse factorization/eigen work lives in the
//! optional offline backend selected in T0.9.

use serde::{Deserialize, Serialize};

/// Compressed sparse row matrix with `f64` coefficients.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CsrMatrix {
    rows: usize,
    cols: usize,
    row_ptr: Vec<usize>,
    col_idx: Vec<usize>,
    values: Vec<f64>,
}

impl CsrMatrix {
    pub fn zeros(rows: usize, cols: usize) -> Self {
        Self {
            rows,
            cols,
            row_ptr: vec![0; rows + 1],
            col_idx: Vec::new(),
            values: Vec::new(),
        }
    }

    /// Build from `(row, col, value)` triplets; duplicate coordinates sum.
    pub fn from_triplets(
        rows: usize,
        cols: usize,
        triplets: &[(usize, usize, f64)],
    ) -> Result<Self, String> {
        for &(row, col, value) in triplets {
            if row >= rows || col >= cols {
                return Err(format!("triplet ({row},{col}) outside {rows}x{cols}"));
            }
            if !value.is_finite() {
                return Err("triplet value is not finite".into());
            }
        }
        let mut sorted = triplets.to_vec();
        sorted.sort_by_key(|&(row, col, _)| (row, col));
        let mut row_ptr = vec![0usize; rows + 1];
        let mut col_idx = Vec::new();
        let mut values = Vec::new();
        let mut i = 0;
        while i < sorted.len() {
            let (row, col, mut value) = sorted[i];
            i += 1;
            while i < sorted.len() && sorted[i].0 == row && sorted[i].1 == col {
                value += sorted[i].2;
                i += 1;
            }
            if value != 0.0 {
                col_idx.push(col);
                values.push(value);
            }
            row_ptr[row + 1] = col_idx.len();
        }
        // The loop above fills row_ptr[row+1] only for rows that have entries;
        // propagate the last count for empty rows.
        for row in 1..=rows {
            if row_ptr[row] < row_ptr[row - 1] {
                row_ptr[row] = row_ptr[row - 1];
            }
        }
        Ok(Self {
            rows,
            cols,
            row_ptr,
            col_idx,
            values,
        })
    }

    pub fn rows(&self) -> usize {
        self.rows
    }

    pub fn cols(&self) -> usize {
        self.cols
    }

    pub fn nnz(&self) -> usize {
        self.values.len()
    }

    pub fn row(&self, row: usize) -> Result<impl Iterator<Item = (usize, f64)> + '_, String> {
        if row >= self.rows {
            return Err(format!("row {row} outside {}", self.rows));
        }
        let start = self.row_ptr[row];
        let end = self.row_ptr[row + 1];
        Ok((start..end).map(move |i| (self.col_idx[i], self.values[i])))
    }

    pub fn matvec(&self, x: &[f64], out: &mut [f64]) -> Result<(), String> {
        if x.len() != self.cols || out.len() != self.rows {
            return Err("matvec dimension mismatch".into());
        }
        out.fill(0.0);
        for row in 0..self.rows {
            let mut sum = 0.0;
            for i in self.row_ptr[row]..self.row_ptr[row + 1] {
                sum += self.values[i] * x[self.col_idx[i]];
            }
            out[row] = sum;
        }
        Ok(())
    }

    pub fn transpose(&self) -> Self {
        let mut triplets = Vec::with_capacity(self.nnz());
        for row in 0..self.rows {
            for i in self.row_ptr[row]..self.row_ptr[row + 1] {
                triplets.push((self.col_idx[i], row, self.values[i]));
            }
        }
        Self::from_triplets(self.cols, self.rows, &triplets).expect("valid transpose")
    }

    pub fn to_dense(&self) -> Vec<Vec<f64>> {
        let mut dense = vec![vec![0.0; self.cols]; self.rows];
        for row in 0..self.rows {
            for i in self.row_ptr[row]..self.row_ptr[row + 1] {
                dense[row][self.col_idx[i]] = self.values[i];
            }
        }
        dense
    }

    /// Rank by deterministic Gaussian elimination on the dense form.
    pub fn rank(&self, eps: f64) -> usize {
        let mut a = self.to_dense();
        let rows = self.rows;
        let cols = self.cols;
        let mut rank = 0usize;
        for col in 0..cols {
            let pivot = (rank..rows)
                .max_by(|&x, &y| a[x][col].abs().total_cmp(&a[y][col].abs()))
                .unwrap_or(rank);
            if pivot >= rows || a[pivot][col].abs() <= eps {
                continue;
            }
            a.swap(rank, pivot);
            let inv = 1.0 / a[rank][col];
            for value in &mut a[rank][col..] {
                *value *= inv;
            }
            for r in 0..rows {
                if r == rank {
                    continue;
                }
                let factor = a[r][col];
                if factor != 0.0 {
                    for c in col..cols {
                        a[r][c] -= factor * a[rank][c];
                    }
                }
            }
            rank += 1;
            if rank == rows {
                break;
            }
        }
        rank
    }

    /// Matrix product, used to verify `∂∂ = 0` on small complexes.
    pub fn mul(&self, rhs: &CsrMatrix) -> Result<Self, String> {
        if self.cols != rhs.rows {
            return Err("matrix product dimension mismatch".into());
        }
        let mut triplets = Vec::new();
        for row in 0..self.rows {
            for i in self.row_ptr[row]..self.row_ptr[row + 1] {
                let k = self.col_idx[i];
                let a = self.values[i];
                for j in rhs.row_ptr[k]..rhs.row_ptr[k + 1] {
                    triplets.push((row, rhs.col_idx[j], a * rhs.values[j]));
                }
            }
        }
        Self::from_triplets(self.rows, rhs.cols, &triplets)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn triplets_sum_duplicates_and_matvec() {
        let m =
            CsrMatrix::from_triplets(2, 2, &[(0, 0, 1.0), (0, 0, 2.0), (0, 1, 3.0), (1, 0, 4.0)])
                .unwrap();
        let mut out = vec![0.0; 2];
        m.matvec(&[1.0, 1.0], &mut out).unwrap();
        assert_eq!(out, vec![6.0, 4.0]);
        assert_eq!(m.nnz(), 3);
    }

    #[test]
    fn transpose_and_rank() {
        let m = CsrMatrix::from_triplets(2, 2, &[(0, 0, 1.0), (1, 1, 1.0)]).unwrap();
        assert_eq!(m.rank(1.0e-12), 2);
        let t = m.transpose();
        assert_eq!(t.rows(), 2);
        assert_eq!(t.cols(), 2);
    }

    #[test]
    fn rank_detects_dependent_rows() {
        let m =
            CsrMatrix::from_triplets(2, 2, &[(0, 0, 1.0), (0, 1, 2.0), (1, 0, 2.0), (1, 1, 4.0)])
                .unwrap();
        assert_eq!(m.rank(1.0e-12), 1);
    }
}
