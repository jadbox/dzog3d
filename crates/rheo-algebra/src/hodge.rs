//! Cubical/simplicial chain-complex primitives for the offline topology layer.
//!
//! The runtime room complex is assembled by the Dzog project (`../dzog3d`); this module owns the
//! reusable boundary/incidence matrices, Betti numbers, and `∂∂ = 0` check. It
//! deliberately does not claim an acoustic response: topology invalidates and
//! tiers; the ROM predicts.

use serde::{Deserialize, Serialize};

use crate::sparse::CsrMatrix;

/// A chain complex with one count and one boundary matrix per dimension.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChainComplex {
    dimensions: Vec<usize>,
    /// `boundaries[k]` maps `k`-chains to `(k-1)`-chains.
    boundaries: Vec<CsrMatrix>,
}

/// Free-function form of [`ChainComplex::betti_numbers`].
pub fn betti_numbers(complex: &ChainComplex) -> Vec<usize> {
    complex.betti_numbers()
}

impl ChainComplex {
    pub fn new(dimensions: Vec<usize>, boundaries: Vec<CsrMatrix>) -> Result<Self, String> {
        if dimensions.len() != boundaries.len() {
            return Err("dimensions and boundaries must have the same length".into());
        }
        for (k, boundary) in boundaries.iter().enumerate() {
            let expected_rows = if k == 0 { 0 } else { dimensions[k] };
            let expected_cols = if k == 0 {
                dimensions[0]
            } else {
                dimensions[k - 1]
            };
            if boundary.rows() != expected_rows || boundary.cols() != expected_cols {
                return Err(format!(
                    "boundary {k} is {}x{}, expected {expected_rows}x{expected_cols}",
                    boundary.rows(),
                    boundary.cols()
                ));
            }
        }
        Ok(Self {
            dimensions,
            boundaries,
        })
    }

    /// A 1-complex from vertices and undirected edges.
    pub fn from_edges(vertices: usize, edges: &[(usize, usize)]) -> Result<Self, String> {
        for &(a, b) in edges {
            if a >= vertices || b >= vertices {
                return Err(format!("edge ({a},{b}) outside {vertices} vertices"));
            }
        }
        let triplets: Vec<(usize, usize, f64)> = edges
            .iter()
            .enumerate()
            .flat_map(|(edge, &(a, b))| [(edge, a, -1.0), (edge, b, 1.0)])
            .collect();
        let boundary1 = CsrMatrix::from_triplets(edges.len(), vertices, &triplets)?;
        Self::new(
            vec![vertices, edges.len()],
            vec![CsrMatrix::zeros(0, vertices), boundary1],
        )
    }

    pub fn dimensions(&self) -> &[usize] {
        &self.dimensions
    }

    pub fn boundary(&self, k: usize) -> Option<&CsrMatrix> {
        self.boundaries.get(k)
    }

    /// `∂_{k} ∂_{k-1} = 0` for every `k >= 2`.
    pub fn validate(&self) -> Result<(), String> {
        for k in 2..self.boundaries.len() {
            let product = self.boundaries[k].mul(&self.boundaries[k - 1])?;
            for row in product.to_dense() {
                if row.iter().any(|v| v.abs() > 1.0e-9) {
                    return Err(format!("boundary {k} does not compose to zero"));
                }
            }
        }
        Ok(())
    }

    /// Betti numbers `β_k = dim ker ∂_k - dim im ∂_{k+1}`.
    pub fn betti_numbers(&self) -> Vec<usize> {
        let mut out = Vec::with_capacity(self.dimensions.len());
        for k in 0..self.dimensions.len() {
            let rank_k = if k == 0 {
                0
            } else {
                self.boundaries[k].rank(1.0e-9)
            };
            let rank_next = self
                .boundaries
                .get(k + 1)
                .map(|b| b.rank(1.0e-9))
                .unwrap_or(0);
            out.push(self.dimensions[k].saturating_sub(rank_k + rank_next));
        }
        out
    }

    pub fn euler_characteristic(&self) -> i64 {
        self.dimensions
            .iter()
            .enumerate()
            .map(|(k, &n)| if k % 2 == 0 { n as i64 } else { -(n as i64) })
            .sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square_loop() -> ChainComplex {
        let boundary1 = CsrMatrix::from_triplets(
            4,
            4,
            &[
                (0, 0, -1.0),
                (0, 1, 1.0),
                (1, 1, -1.0),
                (1, 2, 1.0),
                (2, 2, -1.0),
                (2, 3, 1.0),
                (3, 3, -1.0),
                (3, 0, 1.0),
            ],
        )
        .unwrap();
        ChainComplex::new(
            vec![4, 4, 0],
            vec![CsrMatrix::zeros(0, 4), boundary1, CsrMatrix::zeros(0, 4)],
        )
        .unwrap()
    }

    #[test]
    fn loop_has_one_component_and_one_hole() {
        let complex = square_loop();
        complex.validate().unwrap();
        assert_eq!(complex.betti_numbers(), vec![1, 1, 0]);
        assert_eq!(complex.euler_characteristic(), 0);
    }

    #[test]
    fn filled_square_kills_the_hole() {
        let mut complex = square_loop();
        let mut boundaries = vec![
            CsrMatrix::zeros(0, 4),
            complex.boundary(1).unwrap().clone(),
            CsrMatrix::from_triplets(1, 4, &[(0, 0, 1.0), (0, 1, 1.0), (0, 2, 1.0), (0, 3, 1.0)])
                .unwrap(),
        ];
        complex = ChainComplex::new(vec![4, 4, 1], std::mem::take(&mut boundaries)).unwrap();
        complex.validate().unwrap();
        assert_eq!(complex.betti_numbers(), vec![1, 0, 0]);
        assert_eq!(complex.euler_characteristic(), 1);
    }

    #[test]
    fn two_components_have_beta_zero_two() {
        let complex = ChainComplex::from_edges(4, &[(0, 1), (2, 3)]).unwrap();
        complex.validate().unwrap();
        assert_eq!(complex.betti_numbers(), vec![2, 0]);
        assert_eq!(complex.euler_characteristic(), 2);
    }

    #[test]
    fn invalid_boundary_is_refused() {
        let result = ChainComplex::new(
            vec![2, 1],
            vec![CsrMatrix::zeros(0, 2), CsrMatrix::zeros(2, 2)],
        );
        assert!(result.is_err());
    }

    #[test]
    fn complex_roundtrips_through_json() {
        let complex = square_loop();
        let json = serde_json::to_string(&complex).unwrap();
        let back: ChainComplex = serde_json::from_str(&json).unwrap();
        assert_eq!(back, complex);
        assert_eq!(back.betti_numbers(), vec![1, 1, 0]);
    }
}
