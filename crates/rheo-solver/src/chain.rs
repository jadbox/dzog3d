//! Groupoid composition with a support gate.
//!
//! A pair motor is admitted only if its consensus set is broad: many matches
//! with few inliers means the model found something moving (foliage), not the
//! world. A refused pair does not compose; it closes the segment and the next
//! camera re-seeds one, which is the principled form of a dropped frame.

use crate::linalg::Mat3;

pub struct Gate {
    pub min_inliers: usize,
    pub min_ratio: f64,
}

impl Default for Gate {
    fn default() -> Self {
        Self {
            min_inliers: 120,
            min_ratio: 0.15,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Segment {
    pub start: String,
    pub views: usize,
    pub cumulative_error_deg: f64,
}

impl Gate {
    pub fn admit(&self, inliers: usize, matches: usize) -> bool {
        inliers >= self.min_inliers
            && (inliers as f64) / (matches.max(1) as f64) >= self.min_ratio
    }
}

pub fn compose(left: Mat3, right: Mat3) -> Mat3 {
    let mut out = [[0.0f64; 3]; 3];
    for i in 0..3 {
        for j in 0..3 {
            let mut sum = 0.0;
            for k in 0..3 {
                sum += left[i][k] * right[k][j];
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
    fn the_gate_refuses_weak_support() {
        let gate = Gate::default();
        assert!(gate.admit(200, 1200));
        assert!(!gate.admit(40, 1200));
        assert!(!gate.admit(200, 5000));
    }

    #[test]
    fn composition_is_associative_on_the_identity() {
        let i = crate::motor::identity();
        let r = crate::motor::quaternion_rotation([0.9238795, 0.3826834, 0.0, 0.0]);
        let a = compose(r, i);
        let b = compose(i, r);
        for row in 0..3 {
            for column in 0..3 {
                assert!((a[row][column] - b[row][column]).abs() < 1e-12);
            }
        }
    }
}
