//! Super-implicate normal-mode field functional reference (HM4 seed).
//!
//! Continuous fields are represented as coherent/Gaussian normal modes. The
//! coherent-state super-quantum potential is bounded (`ω/4` mean per mode)
//! while total oscillator energy is `ω(|α|² + ½)`, so the classical linear
//! field is recovered as occupation grows (§11.6, §15.11).

use serde::{Deserialize, Serialize};

use crate::complex::Complex;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct FieldMode {
    pub frequency: f64,
    /// Coherent displacement `α`; zero is the ground state.
    pub alpha: Complex,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ModeFieldFunctional {
    pub modes: Vec<FieldMode>,
}

impl ModeFieldFunctional {
    pub fn new(modes: Vec<FieldMode>) -> Result<Self, String> {
        if modes.is_empty() {
            return Err("field functional needs at least one normal mode".into());
        }
        for mode in &modes {
            if !mode.frequency.is_finite() || mode.frequency <= 0.0 {
                return Err("mode frequency must be positive and finite".into());
            }
            if !mode.alpha.is_finite() {
                return Err("mode coherent amplitude must be finite".into());
            }
        }
        Ok(Self { modes })
    }

    pub fn total_energy(&self) -> f64 {
        self.modes
            .iter()
            .map(|mode| mode.frequency * (mode.alpha.norm_sq() + 0.5))
            .sum()
    }

    /// Mean super-quantum potential of the coherent/Gaussian sector (units
    /// ħ = 1). It is local for this product sector and does not grow with α.
    pub fn mean_super_quantum_potential(&self) -> f64 {
        self.modes.iter().map(|mode| 0.25 * mode.frequency).sum()
    }

    pub fn classicality_ratio(&self) -> f64 {
        let energy = self.total_energy();
        if energy <= 1.0e-15 {
            0.0
        } else {
            self.mean_super_quantum_potential().abs() / energy
        }
    }

    pub fn is_ground_state(&self, tolerance: f64) -> bool {
        self.modes
            .iter()
            .all(|mode| mode.alpha.norm() <= tolerance)
    }

    /// Mean coherent field quadrature per normal mode; it oscillates as the
    /// classical limit of the bosonic field when `|α|` is large.
    pub fn mean_quadratures(&self) -> Vec<[f64; 2]> {
        self.modes
            .iter()
            .map(|mode| {
                let scale = 2.0f64.sqrt();
                [
                    scale * mode.alpha.re,
                    -scale * mode.alpha.im,
                ]
            })
            .collect()
    }

    /// Expected momentum `π = Im(conj(α) * sqrt(2))`? For a coherent mode the
    /// ground state has zero mean momentum; retained as an explicit ledger.
    pub fn mean_momenta(&self) -> Vec<f64> {
        self.modes
            .iter()
            .map(|mode| -(2.0f64.sqrt()) * mode.alpha.im)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::complex::Complex;

    #[test]
    fn ground_state_is_static_and_local_in_q() {
        let functional = ModeFieldFunctional::new(vec![
            FieldMode {
                frequency: 2.0,
                alpha: Complex::ZERO,
            },
            FieldMode {
                frequency: 0.5,
                alpha: Complex::ZERO,
            },
        ])
        .unwrap();
        assert!(functional.is_ground_state(1.0e-12));
        assert!((functional.total_energy() - 1.25).abs() < 1.0e-12);
        // ω/4 per mode, independent of occupancy.
        assert!((functional.mean_super_quantum_potential() - 0.625).abs() < 1.0e-12);
        assert!(functional.mean_momenta().iter().all(|value| value.abs() < 1.0e-12));
        let quadrature = functional.mean_quadratures();
        assert!(quadrature.iter().all(|value| value[0].abs() + value[1].abs() < 1.0e-12));
    }

    #[test]
    fn coherent_field_recovers_the_classical_limit_with_bounded_q() {
        let low = ModeFieldFunctional::new(vec![FieldMode {
            frequency: 1.0,
            alpha: Complex::new(1.0, 0.0),
        }])
        .unwrap();
        let high = ModeFieldFunctional::new(vec![FieldMode {
            frequency: 1.0,
            alpha: Complex::new(16.0, 0.0),
        }])
        .unwrap();
        assert!(!low.is_ground_state(1.0e-12));
        assert!(low.classicality_ratio() > 0.1);
        assert!(high.classicality_ratio() < 0.002);
        assert!(high.classicality_ratio() < low.classicality_ratio() * 0.02);
        assert!((high.total_energy() - 256.5).abs() < 1.0e-9);
        assert!((high.mean_super_quantum_potential() - 0.25).abs() < 1.0e-12);
        assert!(high.mean_quadratures()[0][0] > 20.0);
    }

    #[test]
    fn invalid_modes_are_rejected() {
        assert!(ModeFieldFunctional::new(vec![]).is_err());
        assert!(
            ModeFieldFunctional::new(vec![FieldMode {
                frequency: 0.0,
                alpha: Complex::ONE,
            }])
            .is_err()
        );
        assert!(
            ModeFieldFunctional::new(vec![FieldMode {
                frequency: 1.0,
                alpha: Complex::new(f64::NAN, 0.0),
            }])
            .is_err()
        );
    }
}
