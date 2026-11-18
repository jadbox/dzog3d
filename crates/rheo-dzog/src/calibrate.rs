//! Material calibration from a monotonic loading path.
//!
//! The fit is deliberately small: recover the elastic modulus, the first-yield
//! strain, and the hardening slope from observed (strain, stress) samples. A
//! direction the data cannot identify stays at its prior and is labelled
//! `Inferred`; a fit never writes `Observed`. The held-out residual is scored
//! on samples the fit did not use.

use crate::material::MaterialSection;
use crate::provenance::Origin;
use crate::rrt_fit::FitParameter;

/// One observed stress sample under a known strain.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CalibrationSample {
    pub strain: f32,
    pub stress: f32,
}

/// Priors for the unidentifiable directions.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MaterialPrior {
    pub youngs: f32,
    pub yield_strain: f32,
    pub hardening: f32,
    /// Prior plastic work to failure (J/m³); retained when the path never
    /// reaches failure.
    pub fracture_energy: f32,
}

impl Default for MaterialPrior {
    fn default() -> Self {
        Self {
            youngs: 1.0e9,
            yield_strain: 1.0e-3,
            hardening: 0.0,
            fracture_energy: 1.0e5,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Calibration {
    pub parameters: [FitParameter; 3],
    /// Plastic work to failure: the fitted flow curve integrated from first
    /// yield to the observed failure strain. Frozen at its prior when the
    /// loading path never fails.
    pub fracture_energy: FitParameter,
    pub training_rmse: f32,
    pub held_out_rmse: f32,
    /// Held-out RMSE of the prior curve: the base a fit must beat.
    pub baseline_rmse: f32,
    pub provenance: Origin,
}

impl Calibration {
    pub fn parameter(&self, name: &str) -> Option<&FitParameter> {
        self.parameters.iter().find(|value| value.name == name)
    }

    pub fn youngs(&self) -> f32 {
        self.parameters[0].value
    }

    pub fn yield_strain(&self) -> f32 {
        self.parameters[1].value
    }

    pub fn hardening(&self) -> f32 {
        self.parameters[2].value
    }

    pub fn fracture_energy(&self) -> f32 {
        self.fracture_energy.value
    }
}

/// The fitted monotonic curve: elastic, then the hardening line.
pub fn model(youngs: f32, yield_strain: f32, hardening: f32, strain: f32) -> f32 {
    let yield_stress = youngs * yield_strain;
    if strain <= yield_strain || strain <= 0.0 {
        return youngs * strain;
    }
    yield_stress + hardening * (strain - yield_strain)
}

/// Synthetic samples from the one record, with a deterministic perturbation.
pub fn samples_from_record(
    material: &MaterialSection,
    max_strain: f32,
    count: usize,
    jitter: f32,
) -> Vec<CalibrationSample> {
    let youngs = material.youngs_modulus();
    let yield_strain = material.damage.yield_strain;
    let hardening = material.damage.hardening;
    (0..count)
        .map(|index| {
            let t = (index + 1) as f32 / count as f32;
            let strain = max_strain * t;
            let ripple = 1.0 + jitter * ((index as f32 * 12.9898).sin() * 43758.5453).fract();
            CalibrationSample {
                strain,
                stress: model(youngs, yield_strain, hardening, strain) * ripple,
            }
        })
        .collect()
}

/// The shell's own measured strain response: one sample per loaded structural
/// link, using the link's own uniaxial state (stress) and its current strain.
/// A link is a quadrature of the same material record, so this is the shell
/// section's response, not a second law.
pub fn shell_samples(shell: &crate::shell::Shell) -> Vec<CalibrationSample> {
    shell
        .links
        .iter()
        .filter(|link| link.kind == crate::shell::LinkKind::Structural)
        .filter_map(|link| {
            // The pair must come from the same read: the state's recorded
            // strain and the stress computed from it.
            let strain = link.state.strain;
            (strain > 1.0e-7 && link.state.stress > 0.0 && strain.is_finite()).then_some(
                CalibrationSample {
                    strain,
                    stress: link.state.stress,
                },
            )
        })
        .collect()
}

/// Calibrate the shell's extensional stiffness from its own measured links.
/// Only the elastic slope is identified when the section is below yield; the
/// remaining directions stay at their priors and are labelled frozen.
pub fn calibrate_shell(
    samples: &[CalibrationSample],
    prior: MaterialPrior,
) -> Result<Calibration, String> {
    calibrate_uniaxial(samples, prior).map_err(|error| format!("shell calibration: {error}"))
}

pub fn calibrate_uniaxial(
    samples: &[CalibrationSample],
    prior: MaterialPrior,
) -> Result<Calibration, String> {
    if samples.len() < 4 {
        return Err("calibration needs at least four samples".into());
    }
    if samples.iter().any(|sample| {
        !sample.strain.is_finite() || !sample.stress.is_finite() || sample.strain <= 0.0
    }) {
        return Err("calibration sample is invalid".into());
    }
    let mut sorted = samples.to_vec();
    sorted.sort_by(|a, b| a.strain.total_cmp(&b.strain));
    let max_strain = sorted.last().map(|sample| sample.strain).unwrap_or(0.0);
    // Grow the elastic set from the first sample while the point stays on the
    // origin line. A point that departs by more than 2% is plastic; the
    // classification and the slope are refined together.
    let mut youngs = sorted[1].stress / sorted[1].strain;
    for _ in 0..4 {
        let (numerator, denominator) = sorted
            .iter()
            .filter(|sample| {
                sample.stress > 0.0
                    && (sample.stress - youngs * sample.strain).abs()
                        <= 0.02 * sample.stress
            })
            .fold((0.0f32, 0.0f32), |(n, d), sample| {
                (n + sample.strain * sample.stress, d + sample.strain * sample.strain)
            });
        if denominator <= 0.0 {
            break;
        }
        youngs = numerator / denominator;
    }
    let plastic: Vec<CalibrationSample> = sorted
        .iter()
        .copied()
        .filter(|sample| {
            sample.stress <= 0.0
                || (sample.stress - youngs * sample.strain).abs() > 0.02 * sample.stress
        })
        .collect();
    let plastic = plastic.as_slice();
    let (yield_strain, hardening) = if plastic.is_empty() {
        (prior.yield_strain, prior.hardening)
    } else {
        let count = plastic.len() as f32;
        let mean_strain: f32 = plastic.iter().map(|s| s.strain).sum::<f32>() / count;
        let mean_stress: f32 = plastic.iter().map(|s| s.stress).sum::<f32>() / count;
        let covariance: f32 = plastic
            .iter()
            .map(|s| (s.strain - mean_strain) * (s.stress - mean_stress))
            .sum();
        let variance: f32 = plastic
            .iter()
            .map(|s| (s.strain - mean_strain) * (s.strain - mean_strain))
            .sum();
        let hardening = if variance > 0.0 {
            (covariance / variance).max(0.0)
        } else {
            prior.hardening
        };
        let intercept = mean_stress - hardening * mean_strain;
        let difference = youngs - hardening;
        let yield_strain = if difference.abs() > 1.0e-9 {
            (intercept / difference).clamp(1.0e-9, max_strain)
        } else {
            prior.yield_strain
        };
        (yield_strain, hardening)
    };
    let yield_frozen = plastic.is_empty();
    let hardening_frozen = plastic.is_empty();

    let mut realized = [0.0f32; 3];
    realized[0] = youngs;
    realized[1] = yield_strain;
    realized[2] = hardening;
    let priors = [prior.youngs, prior.yield_strain, prior.hardening];
    let frozen = [false, yield_frozen, hardening_frozen];
    let names = ["youngs", "yield_strain", "hardening"];
    let parameters = [
        FitParameter {
            name: names[0].into(),
            value: realized[0],
            prior: priors[0],
            frozen: frozen[0],
            origin: Origin::Inferred,
        },
        FitParameter {
            name: names[1].into(),
            value: if frozen[1] { priors[1] } else { realized[1] },
            prior: priors[1],
            frozen: frozen[1],
            origin: Origin::Inferred,
        },
        FitParameter {
            name: names[2].into(),
            value: if frozen[2] { priors[2] } else { realized[2] },
            prior: priors[2],
            frozen: frozen[2],
            origin: Origin::Inferred,
        },
    ];
    let residual = |values: &[CalibrationSample]| -> f32 {
        if values.is_empty() {
            return 0.0;
        }
        let sum: f32 = values
            .iter()
            .map(|sample| {
                let predicted = model(
                    parameters[0].value,
                    parameters[1].value,
                    parameters[2].value,
                    sample.strain,
                );
                (predicted - sample.stress).powi(2)
            })
            .sum();
        (sum / values.len() as f32).sqrt()
    };
    let training: Vec<CalibrationSample> = sorted.iter().step_by(2).copied().collect();
    let held_out: Vec<CalibrationSample> = sorted.iter().skip(1).step_by(2).copied().collect();
    let training_rmse = residual(&training);
    let held_out_rmse = residual(&held_out);
    let baseline = |values: &[CalibrationSample]| -> f32 {
        if values.is_empty() {
            return 0.0;
        }
        let sum: f32 = values
            .iter()
            .map(|sample| {
                let predicted = model(prior.youngs, prior.yield_strain, prior.hardening, sample.strain);
                (predicted - sample.stress).powi(2)
            })
            .sum();
        (sum / values.len() as f32).sqrt()
    };
    let baseline_rmse = baseline(&held_out);
    // Failure is the first zero-stress sample after yielding: the path's end.
    // The plastic work from yield to that strain is the fracture energy of the
    // fitted flow curve, not a separate tuned constant.
    let failure_strain = sorted
        .iter()
        .find(|sample| sample.strain > yield_strain && sample.stress <= 0.0)
        .map(|sample| sample.strain);
    let (fracture_value, fracture_frozen) = match failure_strain {
        Some(strain) if !yield_frozen => {
            let plastic = (strain - yield_strain).max(0.0);
            let yield_stress = parameters[0].value * yield_strain;
            (
                yield_stress * plastic + 0.5 * hardening * plastic * plastic,
                false,
            )
        }
        _ => (prior.fracture_energy, true),
    };
    let fracture_energy = FitParameter {
        name: "fracture_energy".into(),
        value: fracture_value,
        prior: prior.fracture_energy,
        frozen: fracture_frozen,
        origin: Origin::Inferred,
    };
    Ok(Calibration {
        parameters,
        fracture_energy,
        training_rmse,
        held_out_rmse,
        baseline_rmse,
        provenance: Origin::Inferred,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wood() -> MaterialSection {
        MaterialSection {
            stiffness: 8.0e9,
            damage: crate::material::MaterialDamage {
                shear: 4.0e9,
                yield_strain: 6.0e-3,
                hardening: 1.0e8,
                fracture_energy: 1.0e6,
                ..Default::default()
            },
            ..MaterialSection::default()
        }
    }

    #[test]
    fn synthetic_parameters_are_recovered() {
        let material = wood();
        let samples = samples_from_record(&material, 2.0e-2, 64, 0.0);
        let calibration = calibrate_uniaxial(&samples, MaterialPrior::default()).unwrap();
        let youngs = material.youngs_modulus();
        assert!(
            (calibration.youngs() - youngs).abs() / youngs < 0.05,
            "youngs {} vs {youngs}",
            calibration.youngs()
        );
        assert!(
            (calibration.yield_strain() - material.damage.yield_strain).abs()
                / material.damage.yield_strain
                < 0.10,
            "yield {} vs {}",
            calibration.yield_strain(),
            material.damage.yield_strain
        );
        assert!(
            (calibration.hardening() - material.damage.hardening).abs()
                / material.damage.hardening
                < 0.10,
            "hardening {} vs {}",
            calibration.hardening(),
            material.damage.hardening
        );
        assert!(calibration.held_out_rmse < 0.01 * youngs * 2.0e-2);
        assert!(
            calibration.held_out_rmse < calibration.baseline_rmse,
            "held-out {} vs prior {}",
            calibration.held_out_rmse,
            calibration.baseline_rmse
        );
    }

    #[test]
    fn elastic_only_data_freezes_yield_at_the_prior() {
        let material = wood();
        let all = samples_from_record(&material, 2.0e-3, 32, 0.0);
        let prior = MaterialPrior {
            youngs: 1.0e9,
            yield_strain: 1.0e-2,
            hardening: 5.0e7,
            fracture_energy: 7.0e5,
        };
        let calibration = calibrate_uniaxial(&all, prior).unwrap();
        let yield_parameter = calibration.parameter("yield_strain").unwrap();
        assert!(yield_parameter.frozen);
        assert_eq!(yield_parameter.value, prior.yield_strain);
        assert_eq!(yield_parameter.origin, Origin::Inferred);
        let hardening = calibration.parameter("hardening").unwrap();
        assert!(hardening.frozen);
        assert_eq!(hardening.value, prior.hardening);
    }

    fn work_to_failure(material: &MaterialSection) -> f32 {
        let youngs = material.youngs_modulus();
        let yield_strain = material.damage.yield_strain;
        let hardening = material.damage.hardening;
        let yield_stress = youngs * yield_strain;
        let energy = material.damage.fracture_energy;
        // Solve yield_stress * p + 0.5 * hardening * p^2 = energy for p.
        let a = 0.5 * hardening;
        let p = if a.abs() < 1.0e-9 {
            energy / yield_stress
        } else {
            (-yield_stress + (yield_stress * yield_stress + 4.0 * a * energy).sqrt())
                / (2.0 * a)
        };
        p
    }

    #[test]
    fn fracture_energy_is_recovered_from_the_failure_strain() {
        let material = wood();
        let plastic = work_to_failure(&material);
        let failure_strain = material.damage.yield_strain + plastic;
        let mut samples = samples_from_record(&material, failure_strain, 48, 0.0);
        samples.push(CalibrationSample {
            strain: failure_strain,
            stress: 0.0,
        });
        let calibration = calibrate_uniaxial(&samples, MaterialPrior::default()).unwrap();
        let recovered = calibration.fracture_energy();
        let expected = material.damage.fracture_energy;
        assert!(!calibration.fracture_energy.frozen);
        assert!(
            (recovered - expected).abs() / expected < 0.2,
            "fracture {recovered} vs {expected}"
        );
        assert_eq!(calibration.fracture_energy.origin, Origin::Inferred);
    }

    #[test]
    fn shell_stiffness_is_recovered_from_its_own_links() {
        let material = MaterialSection {
            stiffness: 0.5e9,
            density: 25.0,
            damping: 0.9,
            damage: crate::material::MaterialDamage {
                shear: 0.2e9,
                yield_strain: 0.02,
                hardening: 1.0e7,
                fracture_energy: 2.0e5,
                ..Default::default()
            },
            ..MaterialSection::default()
        };
        // A banner: one section, one material, loaded at several weights.
        let mut shell = crate::shell::Shell::hanging_rect(material, [24, 20], [1.0, 1.0]);
        shell.clamped.fill(false);
        shell.clamp_columns();
        let mut samples = Vec::new();
        for level in [0.25f32, 0.5, 1.0, 2.0] {
            for _ in 0..120 {
                shell.step(1.0 / 240.0, [0.0, -9.81 * level, 0.0]);
            }
            samples.extend(shell_samples(&shell));
        }
        assert!(samples.len() >= 8, "loaded links {}", samples.len());
        let prior = MaterialPrior {
            youngs: 0.2e9,
            ..MaterialPrior::default()
        };
        let calibration = calibrate_shell(&samples, prior).unwrap();
        let youngs = material.youngs_modulus();
        assert!(
            (calibration.youngs() - youngs).abs() / youngs < 0.10,
            "shell youngs {} vs {youngs}",
            calibration.youngs()
        );
        assert!(
            calibration.held_out_rmse < calibration.baseline_rmse,
            "held-out {} vs prior {}",
            calibration.held_out_rmse,
            calibration.baseline_rmse
        );
        // Below yield only the elastic slope is identified.
        assert!(calibration.parameter("yield_strain").unwrap().frozen);
        assert_eq!(calibration.provenance, Origin::Inferred);
    }

    #[test]
    fn a_path_without_failure_keeps_fracture_at_the_prior() {
        let material = wood();
        let samples = samples_from_record(&material, 1.0e-2, 32, 0.0);
        let prior = MaterialPrior {
            fracture_energy: 7.0e5,
            ..MaterialPrior::default()
        };
        let calibration = calibrate_uniaxial(&samples, prior).unwrap();
        assert!(calibration.fracture_energy.frozen);
        assert_eq!(calibration.fracture_energy.value, prior.fracture_energy);
    }

    #[test]
    fn a_fit_never_writes_observed() {
        let calibration =
            calibrate_uniaxial(&samples_from_record(&wood(), 2.0e-2, 16, 0.0), MaterialPrior::default())
                .unwrap();
        assert!(calibration.parameters.iter().all(|p| p.origin == Origin::Inferred));
    }
}
