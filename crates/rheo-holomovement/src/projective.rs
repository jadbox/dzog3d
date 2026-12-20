//! Projective/gauge quotient for active-information states (R2).
//!
//! Overall positive scale and global phase are gauge; a state is a ray plus
//! form. `canonical_ray` removes that gauge exactly so `Q`, guidance, current
//! and order cannot silently depend on normalization or a global phase.

use crate::complex::Complex;

pub const RAY_GAUGE_TOLERANCE: f64 = 1.0e-15;

/// Normalize a complex amplitude vector to its canonical projective ray:
/// unit norm and first non-zero component real positive.
pub fn canonical_ray(values: &[Complex]) -> Result<Vec<Complex>, String> {
    if values.is_empty() {
        return Err("projective ray needs at least one component".into());
    }
    if values.iter().any(|value| !value.is_finite()) {
        return Err("projective ray contains a non-finite component".into());
    }
    let norm_sq = values.iter().map(|value| value.norm_sq()).sum::<f64>();
    if norm_sq <= RAY_GAUGE_TOLERANCE {
        return Err("projective ray is zero".into());
    }
    let norm = norm_sq.sqrt();
    let first = values
        .iter()
        .copied()
        .find(|value| value.norm() > RAY_GAUGE_TOLERANCE)
        .ok_or_else(|| "projective ray is zero".to_string())?;
    let phase = first.conj() / first.norm();
    Ok(values
        .iter()
        .map(|value| (*value * phase) / norm)
        .collect())
}

/// Gauge-invariant Fubini-Study-like distance between two (unnormalized)
/// complex state vectors in `[0, 1]`; zero iff same ray.
pub fn projective_distance(a: &[Complex], b: &[Complex]) -> Result<f64, String> {
    if a.len() != b.len() || a.is_empty() {
        return Err("projective distance needs equal non-zero lengths".into());
    }
    if a.iter().chain(b).any(|value| !value.is_finite()) {
        return Err("projective distance contains a non-finite component".into());
    }
    let norm_a = a.iter().map(|value| value.norm_sq()).sum::<f64>();
    let norm_b = b.iter().map(|value| value.norm_sq()).sum::<f64>();
    if norm_a <= RAY_GAUGE_TOLERANCE || norm_b <= RAY_GAUGE_TOLERANCE {
        return Err("projective distance needs non-zero states".into());
    }
    let overlap: Complex = a
        .iter()
        .zip(b)
        .fold(Complex::ZERO, |sum, (left, right)| sum + left.conj() * *right);
    let fidelity = overlap.norm_sq() / (norm_a * norm_b);
    Ok((1.0 - fidelity.clamp(0.0, 1.0)).max(0.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::complex::Complex;

    fn sample() -> Vec<Complex> {
        vec![
            Complex::new(0.8, -0.3),
            Complex::new(0.1, 0.9),
            Complex::new(-0.4, 0.2),
        ]
    }

    #[test]
    fn canonical_ray_is_scale_and_phase_invariant() {
        let base = canonical_ray(&sample()).unwrap();
        let scaled = sample()
            .iter()
            .map(|value| *value * Complex::from_polar(7.3, 2.1))
            .collect::<Vec<_>>();
        let transformed = canonical_ray(&scaled).unwrap();
        for (a, b) in base.iter().zip(&transformed) {
            assert!((*a - *b).norm() < 1.0e-12);
        }
        let norm_sq = base.iter().map(|value| value.norm_sq()).sum::<f64>();
        assert!((norm_sq - 1.0).abs() < 1.0e-12);
        let first = base.iter().find(|value| value.norm() > 1.0e-12).unwrap();
        assert!(first.im.abs() < 1.0e-12 && first.re > 0.0);
    }

    #[test]
    fn projective_distance_ignores_gauge_and_sees_form() {
        let a = sample();
        let scaled = a
            .iter()
            .map(|value| *value * Complex::from_polar(3.2, -1.4))
            .collect::<Vec<_>>();
        assert!(projective_distance(&a, &scaled).unwrap() < 1.0e-14);
        let b = vec![
            Complex::new(0.2, 0.5),
            Complex::new(-0.7, 0.1),
            Complex::new(0.3, -0.8),
        ];
        assert!(projective_distance(&a, &b).unwrap() > 0.05);
    }

    #[test]
    fn zero_and_non_finite_rays_are_rejected() {
        assert!(canonical_ray(&[Complex::ZERO]).is_err());
        assert!(canonical_ray(&[Complex::new(f64::NAN, 0.0)]).is_err());
    }
}
