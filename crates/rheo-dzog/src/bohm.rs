//! Bohmian two-slit pilot compatibility adapters.
//!
//! The active-information law lives once in `rheo-holomovement::two_slit`
//! (HM3 product bridge). This module preserves the legacy f32 API for
//! diagnostics; it contains no second quantum-potential implementation.

pub use rheo_holomovement::two_slit::{
    advect_path_f32 as advect_path, advect_to_screen_f32 as advect_to_screen,
    fringe_contrast_f32 as fringe_contrast, guidance_f32 as guidance,
    guidance_scaled_f32 as guidance_scaled, quantum_potential_f32 as quantum_potential,
    two_slit_psi_f32 as two_slit_psi,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delegated_pilot_preserves_degree_zero_law() {
        let (sep, k, h) = (2.0f32, 3.0f32, 0.05f32);
        let q1 = quantum_potential(4.0, 0.7, sep, k, h);
        let q2 = quantum_potential(4.0, 0.7, sep, k, h * 0.5);
        assert!(q1.is_finite() && q2.is_finite());
        let g1 = guidance(4.0, 0.7, sep, k, h);
        let g2 = guidance_scaled(4.0, 0.7, sep, k, h, 7.0);
        assert!((g1[0] - g2[0]).abs() < 2.0e-3);
        assert!((g1[1] - g2[1]).abs() < 2.0e-3);
    }
}
