//! Recursive order of similar differences and different similarities (§15.6).
//!
//! `OrderHierarchy` is the core's minimal order record: successive finite
//! difference levels and their scale-invariant similarity. It describes form
//! (pitch, orientation, repeat, curvature) without assigning a named style.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OrderHierarchy {
    /// Forward differences at each order: `levels[0]` is the first difference.
    pub levels: Vec<Vec<f64>>,
    /// Similarity in `[0, 1]` of each difference level (`1` = identical steps).
    pub similarity: Vec<f64>,
}

impl OrderHierarchy {
    pub fn from_samples(samples: &[f64], max_levels: usize) -> Result<Self, String> {
        if samples.len() < 2 {
            return Err("order hierarchy needs at least two samples".into());
        }
        if max_levels == 0 {
            return Err("order hierarchy needs at least one level".into());
        }
        if samples.iter().any(|value| !value.is_finite()) {
            return Err("order samples contain a non-finite value".into());
        }
        let mut levels = Vec::new();
        let mut similarity = Vec::new();
        let mut current = samples.to_vec();
        for _ in 0..max_levels {
            if current.len() < 2 {
                break;
            }
            let next: Vec<f64> = current
                .windows(2)
                .map(|pair| pair[1] - pair[0])
                .collect();
            if next.len() < 2 {
                break;
            }
            similarity.push(level_similarity(&next));
            levels.push(next.clone());
            current = next;
        }
        Ok(Self { levels, similarity })
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.levels.len() != self.similarity.len() {
            return Err("order level/similarity counts disagree".into());
        }
        for level in &self.levels {
            if level.len() < 2 || level.iter().any(|value| !value.is_finite()) {
                return Err("order level is not a finite difference sequence".into());
            }
        }
        if self
            .similarity
            .iter()
            .any(|value| !value.is_finite() || !(0.0..=1.0).contains(value))
        {
            return Err("order similarity is outside [0, 1]".into());
        }
        Ok(())
    }

    pub fn is_uniform(&self, level: usize, tolerance: f64) -> bool {
        self.similarity
            .get(level)
            .is_some_and(|similarity| 1.0 - *similarity <= tolerance)
    }

    pub fn level_count(&self) -> usize {
        self.levels.len()
    }
}

fn level_similarity(differences: &[f64]) -> f64 {
    if differences.len() < 2 {
        return 1.0;
    }
    let mean = differences.iter().sum::<f64>() / differences.len() as f64;
    let variance = differences
        .iter()
        .map(|value| (value - mean).powi(2))
        .sum::<f64>()
        / differences.len() as f64;
    let spread = variance.sqrt();
    let scale = mean.abs().max(differences.iter().map(|value| value.abs()).fold(0.0, f64::max));
    if scale <= 1.0e-15 {
        return 1.0;
    }
    // Relative spread is scale invariant; a uniform difference level has
    // zero spread and similarity one.
    (1.0 / (1.0 + spread / scale)).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uniform_pitch_is_a_first_order_similarity() {
        let line = OrderHierarchy::from_samples(&[0.0, 2.0, 4.0, 6.0, 8.0], 4).unwrap();
        line.validate().unwrap();
        assert!(line.is_uniform(0, 1.0e-9));
        assert!((line.similarity[0] - 1.0).abs() < 1.0e-12);
        assert!(line.levels[0].iter().all(|value| (*value - 2.0).abs() < 1.0e-12));
    }

    #[test]
    fn quadratic_form_unfolds_at_the_next_order() {
        let parabola = OrderHierarchy::from_samples(&[0.0, 1.0, 4.0, 9.0, 16.0], 4).unwrap();
        assert!(!parabola.is_uniform(0, 0.05));
        assert!(parabola.is_uniform(1, 1.0e-9));
    }

    #[test]
    fn order_similarity_is_scale_invariant() {
        let base = OrderHierarchy::from_samples(&[0.0, 1.0, 3.0, 4.0, 9.0], 4).unwrap();
        let scaled = OrderHierarchy::from_samples(
            &[0.0, 2.5, 7.5, 10.0, 22.5],
            4,
        )
        .unwrap();
        for (a, b) in base.similarity.iter().zip(&scaled.similarity) {
            assert!((a - b).abs() < 1.0e-12);
        }
    }
}
