//! P1 gate: one material record, three projections.
//!
//! `cargo run -p rheo-dzog --profile fast --example material_section_three`
//!
//! Brick, wood, and cloth differ only by record values. The same uniaxial law
//! returns a dent (plastic strain), a fracture (damage = 1, support removal),
//! and the calibration recovers the elastic parameters from a synthetic path;
//! an elastic-only path leaves the yield at its prior and labels it Inferred.

use rheo_dzog::calibrate::{MaterialPrior, calibrate_uniaxial, samples_from_record};
use rheo_dzog::damage::UniaxialState;
use rheo_dzog::material::{MaterialDamage, MaterialSection};
use rheo_dzog::provenance::Origin;

fn record(
    bulk: f32,
    shear: f32,
    yield_strain: f32,
    hardening: f32,
    energy: f32,
) -> MaterialSection {
    MaterialSection {
        stiffness: bulk,
        density: if bulk > 5.0e9 { 1800.0 } else { 200.0 },
        damage: MaterialDamage {
            shear,
            yield_strain,
            hardening,
            fracture_energy: energy,
            ..Default::default()
        },
        ..MaterialSection::default()
    }
}

/// Sweep one loading path and return (failure strain, peak stress, state).
fn sweep(
    material: &MaterialSection,
    max_strain: f32,
    steps: usize,
) -> (Option<f32>, f32, UniaxialState) {
    let mut state = UniaxialState::default();
    let mut failure = None;
    let mut peak = 0.0f32;
    for step in 1..=steps {
        let strain = max_strain * step as f32 / steps as f32;
        state.step(material, strain);
        peak = peak.max(state.stress);
        if state.failed && failure.is_none() {
            failure = Some(strain);
        }
    }
    (failure, peak, state)
}

fn main() -> Result<(), String> {
    let brick = record(10.0e9, 8.0e9, 4.0e-4, 0.0, 8.0e3);
    let wood = record(8.0e9, 4.0e9, 6.0e-3, 1.0e8, 2.0e5);
    let cloth = record(0.5e9, 0.2e9, 2.0e-2, 1.0e7, 4.0e4);
    let materials = [("brick", &brick), ("wood", &wood), ("cloth", &cloth)];
    let max_strain = 0.03;

    let mut failures = Vec::new();
    for (name, material) in materials {
        let (failure, peak, state) = sweep(material, max_strain, 600);
        let failure = failure.ok_or_else(|| format!("{name} never failed"))?;
        println!(
            "{name}: E {:.3e} Pa K {:.3e} mu {:.3e} failure {failure:.5} peak {peak:.3e} Pa plastic {:.5} damage {:.3}",
            material.youngs_modulus(),
            material.stiffness,
            material.damage.shear,
            state.plastic_strain,
            state.damage,
        );
        failures.push((name, failure));
    }
    // One law: the brittle material fails first, the shell last.
    if !(failures[0].1 < failures[1].1 && failures[1].1 < failures[2].1) {
        return Err(format!(
            "failure order is not brick<wood<cloth: {failures:?}"
        ));
    }
    // The elastic order at small strain is the modulus order.
    let small = uniaxial_probe(&brick, &wood, &cloth);
    if !(small.0 > small.1 && small.1 > small.2) {
        return Err(format!(
            "elastic stress order is not brick>wood>cloth: {small:?}"
        ));
    }

    // Calibration recovers a synthetic wood record from one loading path.
    let samples = samples_from_record(&wood, 2.0e-2, 64, 1.0e-3);
    let calibration = calibrate_uniaxial(&samples, MaterialPrior::default())?;
    let truth_youngs = wood.youngs_modulus();
    let youngs_error = (calibration.youngs() - truth_youngs).abs() / truth_youngs;
    let yield_error =
        (calibration.yield_strain() - wood.damage.yield_strain).abs() / wood.damage.yield_strain;
    let hardening_error =
        (calibration.hardening() - wood.damage.hardening).abs() / wood.damage.hardening;
    println!(
        "calibration: youngs {:.4e} vs {truth_youngs:.4e} ({youngs_error:.3}) yield {:.4e} vs {:.4e} ({yield_error:.3}) hardening {:.4e} vs {:.4e} ({hardening_error:.3}) train {:.4e} held {:.4e} {:?}",
        calibration.youngs(),
        calibration.yield_strain(),
        wood.damage.yield_strain,
        calibration.hardening(),
        wood.damage.hardening,
        calibration.training_rmse,
        calibration.held_out_rmse,
        calibration.provenance,
    );
    if youngs_error > 0.05 || yield_error > 0.10 || hardening_error > 0.10 {
        return Err("calibration did not recover the synthetic record".into());
    }
    if calibration.provenance != Origin::Inferred {
        return Err("calibration wrote evidence".into());
    }

    // Elastic-only data cannot identify the yield: it stays at the prior.
    let elastic = samples_from_record(&wood, 2.0e-3, 32, 0.0);
    let prior = MaterialPrior {
        youngs: 1.0e9,
        yield_strain: 1.0e-2,
        hardening: 5.0e7,
        fracture_energy: 7.0e5,
    };
    let frozen = calibrate_uniaxial(&elastic, prior)?;
    let yield_parameter = frozen.parameter("yield_strain").expect("yield parameter");
    if !yield_parameter.frozen || yield_parameter.value != prior.yield_strain {
        return Err("unidentifiable yield did not stay at its prior".into());
    }
    println!(
        "calibration (elastic-only): yield frozen {} at {:.4e} prior, origin {:?}; hardening frozen {}",
        yield_parameter.frozen,
        yield_parameter.value,
        yield_parameter.origin,
        frozen.parameter("hardening").expect("hardening").frozen,
    );
    println!(
        "material_section_three: 3 projections from one record, calibration recovered, unidentifiable direction at prior"
    );
    Ok(())
}

fn uniaxial_probe(
    brick: &MaterialSection,
    wood: &MaterialSection,
    cloth: &MaterialSection,
) -> (f32, f32, f32) {
    let strain = 2.0e-4;
    (
        rheo_dzog::damage::uniaxial(brick, strain).stress,
        rheo_dzog::damage::uniaxial(wood, strain).stress,
        rheo_dzog::damage::uniaxial(cloth, strain).stress,
    )
}
