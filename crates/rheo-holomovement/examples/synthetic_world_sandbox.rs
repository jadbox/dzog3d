//! Synthetic unified-world sandbox: one contact/order/beable law projected as
//! paired planar 2D and perspective 3D seeds, plus shared-present intervention
//! branching and a clock-driven periodic level channel.

use std::collections::BTreeMap;

use rheo_holomovement::{
    BeableExcitation, Complex, ContactMatrix, HolomovementClock, HolomovementSeed, ObservationOperator,
    OrderHierarchy, PSet, PreSpaceComplex, Provenance, RegionChart, RegionId, SharedBeableState,
    TemporalEnfolder,
};

const REGIONS: usize = 7;
const FRAMES: u64 = 61;

fn region_ids() -> Vec<RegionId> {
    (0..REGIONS).map(|index| RegionId(index as u64)).collect()
}

fn build_complex(planar: bool) -> Result<PreSpaceComplex, String> {
    let mut regions = Vec::new();
    for index in 0..REGIONS {
        regions.push(RegionChart {
            id: RegionId(index as u64),
            scale: 0,
            rank: if planar { 2 } else { 3 },
            measure: 1.0,
            boundary: Vec::new(),
            provenance: Provenance::Observed,
            uncertainty: 0.0,
        });
    }
    let mut p_sets = PSet::new(4)?;
    for index in 0..REGIONS {
        let angle = std::f64::consts::TAU * index as f64 / REGIONS as f64;
        let values = if planar {
            vec![
                Complex::new(angle.cos(), 0.0),
                Complex::new(angle.sin(), 0.0),
                Complex::ONE,
                Complex::new(index as f64 / REGIONS as f64, 0.0),
            ]
        } else {
            let (x, y, z) = (angle.cos(), angle.sin(), 1.5 + 0.1 * index as f64);
            vec![
                Complex::new(x / z, 0.0),
                Complex::new(y / z, 0.0),
                Complex::new(1.0 / z, 0.0),
                Complex::new(index as f64 / REGIONS as f64, 0.0),
            ]
        };
        p_sets.set(RegionId(index as u64), values)?;
    }
    let ids = region_ids();
    let mut contacts = ContactMatrix::new();
    for index in 0..REGIONS {
        let a = ids[index];
        let b = ids[(index + 1) % REGIONS];
        contacts.set(a, b, Complex::ONE)?;
        contacts.set(b, a, Complex::ONE)?;
    }
    let orders = vec![OrderHierarchy::from_samples(&[0.0, 1.0, 2.0, 3.0], 2)?];
    PreSpaceComplex::new(regions, p_sets, contacts, orders)
}

fn build_seed(planar: bool) -> Result<HolomovementSeed, String> {
    let complex = build_complex(planar)?;
    let mut observations = Vec::new();
    for frame in 0..FRAMES {
        let region = frame % REGIONS as u64;
        observations.push(ObservationOperator::new(
            frame,
            frame,
            vec![(RegionId(region as u64), Complex::ONE)],
            0.0,
            Provenance::Observed,
        )?);
    }
    HolomovementSeed::new(complex, observations, None, None)
}

fn l1(a: &[f64], b: &[f64]) -> f64 {
    a.iter()
        .zip(b)
        .map(|(x, y)| (x - y).abs())
        .sum::<f64>()
        / a.len().max(1) as f64
}

fn excitation_vector(state: &SharedBeableState) -> Vec<f64> {
    region_ids()
        .into_iter()
        .map(|region| state.excitation.probability(region))
        .collect()
}

fn periodic_asset(tick: u64, period: u64) -> f64 {
    let phase = std::f64::consts::TAU * (tick % period) as f64 / period as f64;
    0.5 + 0.5 * phase.sin()
}

fn main() -> Result<(), String> {
    let planar_seed = build_seed(true)?;
    let perspective_seed = build_seed(false)?;
    let planar_model = TemporalEnfolder::fit(&planar_seed)?;
    let perspective_model = TemporalEnfolder::fit(&perspective_seed)?;
    let planar_eval = planar_model.evaluate(&planar_seed)?;
    let perspective_eval = perspective_model.evaluate(&perspective_seed)?;

    let complex = build_complex(true)?;
    let mut amplitudes = BTreeMap::new();
    amplitudes.insert(RegionId(0), Complex::new(1.0, 0.0));
    amplitudes.insert(RegionId(1), Complex::new(0.0, 0.25));
    let excitation = BeableExcitation::new(&complex, amplitudes)?;
    let clock = HolomovementClock::new(0.1)?;
    let state = SharedBeableState::new(complex, excitation, clock)?;
    let present_digest = state.digest()?;
    let present_probabilities = excitation_vector(&state);
    let mass_before = state.excitation.norm_sq();
    let (mut baseline, mut edited) = state.branch_with_contact_edit(
        RegionId(0),
        RegionId(2),
        Complex::new(0.1, 0.0),
    )?;
    let (mut repeat_a, mut repeat_b) = state.branch_with_contact_edit(
        RegionId(0),
        RegionId(2),
        Complex::new(0.1, 0.0),
    )?;
    let present_unchanged = baseline.digest()? == present_digest
        && edited.excitation == state.excitation
        && edited.clock == state.clock
        && baseline.excitation.norm_sq() == mass_before;
    for _ in 0..12 {
        baseline.step()?;
        edited.step()?;
        repeat_a.step()?;
        repeat_b.step()?;
    }
    let baseline_probabilities = excitation_vector(&baseline);
    let edited_probabilities = excitation_vector(&edited);
    let branch_delta = l1(&baseline_probabilities, &edited_probabilities);
    let branch_repeat_delta = l1(&excitation_vector(&repeat_a), &baseline_probabilities);
    let edited_repeat_delta = l1(&excitation_vector(&repeat_b), &edited_probabilities);
    let mass_after = (baseline.excitation.norm_sq() - mass_before).abs()
        + (edited.excitation.norm_sq() - mass_before).abs();
    let clock_aligned = baseline.clock.tick() == edited.clock.tick()
        && baseline.clock.tick() == repeat_a.clock.tick();
    let period = 6u64;
    let tick = baseline.clock.tick();
    let asset_t0 = periodic_asset(tick, period);
    let asset_t1 = periodic_asset(tick + period, period);
    let asset_phase = periodic_asset(tick + 1, period);
    let asset_periodic = (asset_t0 - asset_t1).abs() < 1.0e-12
        && (asset_t0 - asset_phase).abs() > 1.0e-6;

    let pass = planar_eval.pass()
        && perspective_eval.pass()
        && present_unchanged
        && branch_delta > 1.0e-4
        && branch_repeat_delta < 1.0e-12
        && edited_repeat_delta < 1.0e-12
        && mass_after < 1.0e-9
        && clock_aligned
        && asset_periodic;

    let output = serde_json::json!({
        "schema": "rheo-synthetic-world-sandbox/1",
        "planar_eval": planar_eval,
        "perspective_eval": perspective_eval,
        "planar_pass": planar_eval.pass(),
        "perspective_pass": perspective_eval.pass(),
        "shared_present": {
            "digest": present_digest,
            "present_unchanged": present_unchanged,
            "probabilities": present_probabilities,
            "mass_before": mass_before,
            "mass_after_error": mass_after,
            "baseline_probabilities": baseline_probabilities,
            "edited_probabilities": edited_probabilities,
            "branch_delta_l1": branch_delta,
            "branch_repeat_delta_l1": branch_repeat_delta,
            "edited_repeat_delta_l1": edited_repeat_delta,
            "clock_aligned": clock_aligned,
            "tick": tick,
        },
        "periodic_level_asset": {
            "period_ticks": period,
            "value_t0": asset_t0,
            "value_t_plus_period": asset_t1,
            "value_phase_offset": asset_phase,
            "periodic": asset_periodic,
        },
        "pass": pass,
    });
    println!(
        "{}",
        serde_json::to_string_pretty(&output).map_err(|error| error.to_string())?
    );
    if !pass {
        return Err("synthetic unified-world sandbox failed controls".into());
    }
    Ok(())
}
