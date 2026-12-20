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

/// Coupled Gaussian normal-mode wave functional `R(q) = exp(-½ q^T A q)`.
/// Its exact super-quantum potential
/// `Q = -½ Σ_i [(Aq)_i² - A_ii]` couples modes when `A` is non-diagonal.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GaussianFieldFunctional {
    precision: Vec<Vec<f64>>,
}

impl GaussianFieldFunctional {
    pub fn new(precision: Vec<Vec<f64>>) -> Result<Self, String> {
        let n = precision.len();
        if n == 0 || precision.iter().any(|row| row.len() != n) {
            return Err("gaussian field functional needs a non-empty square precision matrix".into());
        }
        if precision.iter().flatten().any(|value| !value.is_finite()) {
            return Err("precision matrix contains a non-finite value".into());
        }
        for i in 0..n {
            for j in 0..n {
                if (precision[i][j] - precision[j][i]).abs() > 1.0e-9 {
                    return Err("precision matrix must be symmetric".into());
                }
            }
        }
        // Cholesky check for positive definiteness.
        let mut lower = vec![vec![0.0f64; n]; n];
        for i in 0..n {
            for j in 0..=i {
                let mut sum = precision[i][j];
                for k in 0..j {
                    sum -= lower[i][k] * lower[j][k];
                }
                if i == j {
                    if sum <= 1.0e-12 {
                        return Err("precision matrix must be positive definite".into());
                    }
                    lower[i][j] = sum.sqrt();
                } else {
                    lower[i][j] = sum / lower[j][j];
                }
            }
        }
        Ok(Self { precision })
    }

    pub fn quantum_potential(&self, q: &[f64]) -> Result<f64, String> {
        let n = self.precision.len();
        if q.len() != n || q.iter().any(|value| !value.is_finite()) {
            return Err("mode configuration does not match precision dimension".into());
        }
        let mut sum = 0.0;
        for i in 0..n {
            let mut aq = 0.0;
            for j in 0..n {
                aq += self.precision[i][j] * q[j];
            }
            sum += aq * aq - self.precision[i][i];
        }
        Ok(-0.5 * sum)
    }

    pub fn coupling_strength(&self) -> f64 {
        let n = self.precision.len();
        let mut max = 0.0f64;
        for i in 0..n {
            for j in (i + 1)..n {
                max = max.max(self.precision[i][j].abs());
            }
        }
        max
    }

    pub fn is_local_q(&self, tolerance: f64) -> bool {
        self.coupling_strength() <= tolerance
    }
}

/// Single-quantum two-mode (Pfleegor–Mandel) superposition
/// `c1 |1,0> + c2 |0,1>`: one quantum is delocalized between two cavities;
/// no which-cavity label exists; detector interference depends on relative
/// phase and mode amplitudes (§11.8.3).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SingleQuantumMode {
    pub first: Complex,
    pub second: Complex,
}

impl SingleQuantumMode {
    pub fn new(first: Complex, second: Complex) -> Result<Self, String> {
        if !first.is_finite() || !second.is_finite() {
            return Err("single-quantum mode amplitudes must be finite".into());
        }
        let norm = (first.norm_sq() + second.norm_sq()).sqrt();
        if norm <= 1.0e-15 {
            return Err("single-quantum mode state is zero".into());
        }
        Ok(Self {
            first: first / norm,
            second: second / norm,
        })
    }

    pub fn occupations(&self) -> (f64, f64) {
        (self.first.norm_sq(), self.second.norm_sq())
    }

    pub fn total_occupation(&self) -> f64 {
        self.first.norm_sq() + self.second.norm_sq()
    }

    /// Probability that a normalized detector mode `(d1,d2)` sees the single
    /// quantum; includes the relative-phase interference term.
    pub fn detector_probability(&self, detector_first: Complex, detector_second: Complex) -> Result<f64, String> {
        if !detector_first.is_finite() || !detector_second.is_finite() {
            return Err("detector amplitudes must be finite".into());
        }
        let norm_sq = detector_first.norm_sq() + detector_second.norm_sq();
        if norm_sq <= 1.0e-15 {
            return Err("detector mode is zero".into());
        }
        let amplitude = detector_first.conj() * self.first + detector_second.conj() * self.second;
        Ok(amplitude.norm_sq() / norm_sq)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct FieldTruncationBound {
    pub cutoff: usize,
    pub residual_norm: f64,
    pub relative_residual: f64,
}

/// Fock/non-Gaussian expansion of one normal mode over occupation numbers.
/// Truncation always returns an explicit residual; no silent cutoff.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FockModeState {
    pub frequency: f64,
    pub coefficients: Vec<Complex>,
}

impl FockModeState {
    pub fn new(frequency: f64, coefficients: Vec<Complex>) -> Result<Self, String> {
        if !frequency.is_finite() || frequency <= 0.0 {
            return Err("fock mode frequency must be positive and finite".into());
        }
        if coefficients.is_empty() || coefficients.iter().any(|value| !value.is_finite()) {
            return Err("fock coefficients must be non-empty and finite".into());
        }
        if coefficients.iter().map(|value| value.norm_sq()).sum::<f64>() <= 1.0e-15 {
            return Err("fock mode state is zero".into());
        }
        Ok(Self {
            frequency,
            coefficients,
        })
    }

    pub fn fock(frequency: f64, occupation: usize) -> Result<Self, String> {
        let mut coefficients = vec![Complex::ZERO; occupation + 1];
        coefficients[occupation] = Complex::ONE;
        Self::new(frequency, coefficients)
    }

    /// Coherent state expansion truncated to `terms` coefficients (n=0..terms-1).
    pub fn coherent(frequency: f64, alpha: Complex, terms: usize) -> Result<Self, String> {
        if terms == 0 {
            return Err("coherent fock expansion needs at least one term".into());
        }
        if !alpha.is_finite() || !frequency.is_finite() || frequency <= 0.0 {
            return Err("invalid coherent mode parameters".into());
        }
        let mut coefficients = Vec::with_capacity(terms);
        let mut current = Complex::new((-0.5 * alpha.norm_sq()).exp(), 0.0);
        coefficients.push(current);
        for n in 1..terms {
            current = current * alpha / (n as f64).sqrt();
            coefficients.push(current);
        }
        Self::new(frequency, coefficients)
    }

    pub fn norm_sq(&self) -> f64 {
        self.coefficients.iter().map(|value| value.norm_sq()).sum()
    }

    pub fn mean_occupation_raw(&self) -> f64 {
        let norm_sq = self.norm_sq();
        if norm_sq <= 1.0e-15 {
            return 0.0;
        }
        self.coefficients
            .iter()
            .enumerate()
            .map(|(n, value)| n as f64 * value.norm_sq())
            .sum::<f64>()
            / norm_sq
    }

    pub fn energy(&self) -> f64 {
        self.frequency * (self.mean_occupation_raw() + 0.5)
    }

    pub fn truncate(&self, cutoff: usize) -> Result<(Self, FieldTruncationBound), String> {
        if cutoff == 0 || cutoff >= self.coefficients.len() {
            return Err("truncation cutoff must keep at least one term and drop some tail".into());
        }
        let total_norm = self.norm_sq().sqrt();
        let kept = self.coefficients[..cutoff].to_vec();
        let kept_norm = kept.iter().map(|value| value.norm_sq()).sum::<f64>().sqrt();
        if kept_norm <= 1.0e-15 {
            return Err("truncation removed the entire fock state".into());
        }
        let residual_norm = self.coefficients[cutoff..]
            .iter()
            .map(|value| value.norm_sq())
            .sum::<f64>()
            .sqrt();
        let state = Self::new(self.frequency, kept)?;
        Ok((
            state,
            FieldTruncationBound {
                cutoff,
                residual_norm,
                relative_residual: residual_norm / total_norm,
            },
        ))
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
    fn coupled_gaussian_modes_have_nonlocal_quantum_potential() {
        let local = GaussianFieldFunctional::new(vec![
            vec![1.0, 0.0],
            vec![0.0, 2.0],
        ])
        .unwrap();
        assert!(local.is_local_q(1.0e-12));
        let q = [0.7, -0.4];
        let separate = local.quantum_potential(&[0.7, 0.0]).unwrap()
            + local.quantum_potential(&[0.0, -0.4]).unwrap()
            - local.quantum_potential(&[0.0, 0.0]).unwrap();
        assert!((local.quantum_potential(&q).unwrap() - separate).abs() < 1.0e-12);

        let coupled = GaussianFieldFunctional::new(vec![
            vec![1.0, 0.4],
            vec![0.4, 1.2],
        ])
        .unwrap();
        assert!(coupled.coupling_strength() > 0.39);
        assert!(!coupled.is_local_q(1.0e-9));
        let separate_coupled = coupled.quantum_potential(&[0.7, 0.0]).unwrap()
            + coupled.quantum_potential(&[0.0, -0.4]).unwrap()
            - coupled.quantum_potential(&[0.0, 0.0]).unwrap();
        assert!((coupled.quantum_potential(&q).unwrap() - separate_coupled).abs() > 1.0e-3);
        let mixed = (coupled.quantum_potential(&[1.0, 1.0]).unwrap()
            - coupled.quantum_potential(&[1.0, -1.0]).unwrap()
            - coupled.quantum_potential(&[-1.0, 1.0]).unwrap()
            + coupled.quantum_potential(&[-1.0, -1.0]).unwrap())
            / 4.0;
        assert!(mixed.abs() > 1.0e-3);
        assert!(GaussianFieldFunctional::new(vec![
            vec![1.0, 2.0],
            vec![2.0, 1.0],
        ])
        .is_err());
    }

    #[test]
    fn pfleegor_mandel_single_quantum_is_delocalized_and_interferes() {
        let inv = 1.0 / 2.0f64.sqrt();
        let in_phase = SingleQuantumMode::new(
            Complex::new(inv, 0.0),
            Complex::new(inv, 0.0),
        )
        .unwrap();
        assert!((in_phase.total_occupation() - 1.0).abs() < 1.0e-12);
        assert!((in_phase.occupations().0 - 0.5).abs() < 1.0e-12);
        assert!((in_phase.occupations().1 - 0.5).abs() < 1.0e-12);
        let detector = |phase: f64| {
            in_phase
                .detector_probability(Complex::ONE, Complex::from_polar(1.0, phase))
                .unwrap()
        };
        assert!((detector(0.0) - 1.0).abs() < 1.0e-12);
        assert!(detector(std::f64::consts::PI).abs() < 1.0e-12);
        assert!((detector(std::f64::consts::FRAC_PI_2) - 0.5).abs() < 1.0e-12);
    }

    #[test]
    fn fock_non_gaussian_truncation_is_certified_not_silent() {
        let superposition = FockModeState::new(
            1.5,
            vec![
                Complex::new(0.5, 0.0),
                Complex::ZERO,
                Complex::new(1.0, 0.0),
            ],
        )
        .unwrap();
        assert!(superposition.mean_occupation_raw() > 1.0);
        let (truncated, bound) = superposition.truncate(2).unwrap();
        assert_eq!(truncated.coefficients.len(), 2);
        assert!((bound.residual_norm - 1.0).abs() < 1.0e-12);
        assert!((bound.relative_residual - 1.0 / (1.25f64).sqrt()).abs() < 1.0e-12);
        assert!(superposition.truncate(3).is_err());

        let coherent = FockModeState::coherent(1.0, Complex::new(1.5, 0.0), 40).unwrap();
        let (_, small_cut) = coherent.truncate(3).unwrap();
        let (_, larger_cut) = coherent.truncate(8).unwrap();
        assert!(larger_cut.residual_norm < small_cut.residual_norm);
        assert!(larger_cut.relative_residual < 0.05);
        let fock = FockModeState::fock(2.0, 2).unwrap();
        assert!((fock.energy() - 5.0).abs() < 1.0e-12);
        assert!(fock.truncate(2).is_err());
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
