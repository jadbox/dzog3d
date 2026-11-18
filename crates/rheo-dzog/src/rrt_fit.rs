//! Isolated offline RRT-style parameter fit (T5.1).
//!
//! The RRT is a proposer; this module is the deterministic fitter that verifies
//! a proposal against held-out events. It reads an `rheo.event/1` groupoid and
//! fits a shared response model:
//!
//! ```text
//! response = c[material] * energy^p * r[relation]
//! ```
//!
//! `c` is Tier 0 (per material class), `p` and `r` are Tier 1 (shared across
//! the bundle). One reference relation fixes the gauge (`r = 1`). Parameters
//! the training set cannot distinguish stay at their prior, are marked frozen,
//! and carry `Inferred` provenance. Nothing writes pixels or `Observed`.
//!
//! The held-out residual is compared with a fixed deterministic baseline
//! (`c = 1`, `p = 0.5`, `r = 1`). The report exposes the gain; callers decide.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::event::{EventGroupoid, TransitionRelation};
use crate::provenance::Origin;

pub const RELATIONS: [TransitionRelation; 9] = [
    TransitionRelation::Contact,
    TransitionRelation::Impulse,
    TransitionRelation::Fracture,
    TransitionRelation::Light,
    TransitionRelation::Portal,
    TransitionRelation::Spawn,
    TransitionRelation::Phase,
    // Appended so the recorded fit indices 0..6 keep their meaning.
    TransitionRelation::Dent,
    TransitionRelation::Tear,
];

/// Fit slots follow the relation list; appended relations keep old indices.
pub const RELATION_COUNT: usize = RELATIONS.len();

/// One observed response tied to an event-groupoid transition.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct EventFitSample {
    pub transition: u32,
    pub energy: f32,
    pub response: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RrtFitInput {
    pub groupoid: EventGroupoid,
    pub training: Vec<EventFitSample>,
    pub held_out: Vec<EventFitSample>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FitParameter {
    pub name: String,
    pub value: f32,
    pub prior: f32,
    pub frozen: bool,
    /// Always `Inferred`: a fit never writes `Observed`.
    pub origin: Origin,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RrtFitReport {
    pub parameters: Vec<FitParameter>,
    pub training_rmse: f32,
    pub held_out_rmse: f32,
    pub baseline_held_out_rmse: f32,
    pub iterations: usize,
}

impl RrtFitReport {
    pub fn parameter(&self, name: &str) -> Option<&FitParameter> {
        self.parameters
            .iter()
            .find(|parameter| parameter.name == name)
    }

    /// Fractional held-out improvement over the deterministic baseline.
    pub fn held_out_gain(&self) -> f32 {
        if self.baseline_held_out_rmse <= 0.0 {
            return 0.0;
        }
        1.0 - self.held_out_rmse / self.baseline_held_out_rmse
    }

    pub fn beats_baseline(&self, margin: f32) -> bool {
        self.held_out_rmse + margin * self.baseline_held_out_rmse < self.baseline_held_out_rmse
    }
}

#[derive(Clone, Copy)]
struct Record {
    material: usize,
    relation: usize,
    energy: f32,
    response: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Params {
    c: [f32; 8],
    p: f32,
    r: [f32; RELATION_COUNT],
}

const PRIOR_C: f32 = 1.0;
const PRIOR_P: f32 = 0.5;
const PRIOR_R: f32 = 1.0;

fn relation_index(relation: TransitionRelation) -> Option<usize> {
    RELATIONS
        .iter()
        .position(|candidate| *candidate == relation)
}

fn records(
    groupoid: &EventGroupoid,
    samples: &[EventFitSample],
    materials: &[String],
) -> Result<Vec<Record>, String> {
    let mut output = Vec::with_capacity(samples.len());
    for sample in samples {
        if !sample.energy.is_finite() || sample.energy <= 0.0 {
            return Err("event energy must be positive and finite".into());
        }
        if !sample.response.is_finite() {
            return Err("event response must be finite".into());
        }
        let transition = groupoid
            .transition(sample.transition)
            .ok_or_else(|| format!("unknown transition {}", sample.transition))?;
        let process = groupoid
            .processes
            .iter()
            .find(|process| process.id == transition.source)
            .ok_or_else(|| format!("transition {} has no source process", transition.id))?;
        let material = materials
            .iter()
            .position(|name| *name == process.material)
            .ok_or_else(|| "material is missing from the fit index".to_string())?;
        let relation = relation_index(transition.relation)
            .ok_or_else(|| "transition relation is unknown".to_string())?;
        output.push(Record {
            material,
            relation,
            energy: sample.energy,
            response: sample.response,
        });
    }
    Ok(output)
}

fn predict(params: &Params, record: &Record) -> f32 {
    params.c[record.material] * record.energy.powf(params.p) * params.r[record.relation]
}

fn sse(params: &Params, records: &[Record]) -> f32 {
    records
        .iter()
        .map(|record| {
            let residual = predict(params, record) - record.response;
            residual * residual
        })
        .sum()
}

fn rmse(params: &Params, records: &[Record]) -> f32 {
    if records.is_empty() {
        return f32::INFINITY;
    }
    (sse(params, records) / records.len() as f32).sqrt()
}

/// Deterministic coordinate-descent fit with a held-out comparison.
pub fn fit_rrt(input: &RrtFitInput) -> Result<RrtFitReport, String> {
    if input.training.is_empty() {
        return Err("RRT fit needs training events".into());
    }
    if input.held_out.is_empty() {
        return Err("RRT fit needs held-out events".into());
    }
    let materials: Vec<String> = input
        .groupoid
        .processes
        .iter()
        .map(|process| process.material.clone())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    if materials.is_empty() {
        return Err("RRT fit has no material classes".into());
    }
    if materials.len() > 8 {
        return Err("RRT fit supports at most 8 material classes".into());
    }
    let training = records(&input.groupoid, &input.training, &materials)?;
    let held_out = records(&input.groupoid, &input.held_out, &materials)?;

    let mut seen = [false; RELATION_COUNT];
    for record in &training {
        seen[record.relation] = true;
    }
    let reference = (0..7)
        .find(|index| seen[*index])
        .ok_or_else(|| "training has no relation".to_string())?;

    let mut c_seen = [false; 8];
    for record in &training {
        c_seen[record.material] = true;
    }
    let p_frozen = {
        let min = training
            .iter()
            .map(|record| record.energy)
            .fold(f32::INFINITY, f32::min);
        let max = training
            .iter()
            .map(|record| record.energy)
            .fold(0.0, f32::max);
        max - min < 1.0e-6
    };

    let mut params = Params {
        c: [PRIOR_C; 8],
        p: PRIOR_P,
        r: [PRIOR_R; RELATION_COUNT],
    };
    params.r[reference] = 1.0;
    let mut iterations = 0;
    let mut previous = sse(&params, &training);
    for iteration in 0..30 {
        iterations = iteration + 1;
        for material in 0..materials.len() {
            if !c_seen[material] {
                continue;
            }
            let mut numerator = 0.0f32;
            let mut denominator = 0.0f32;
            for record in &training {
                if record.material != material {
                    continue;
                }
                let basis = record.energy.powf(params.p) * params.r[record.relation];
                numerator += basis * record.response;
                denominator += basis * basis;
            }
            if denominator > 0.0 {
                params.c[material] = (numerator / denominator).max(0.0);
            }
        }
        if !p_frozen {
            let mut best = params.p;
            let mut best_error = f32::INFINITY;
            for step in 0..=200 {
                params.p = step as f32 * 0.01;
                let error = sse(&params, &training);
                if error < best_error {
                    best_error = error;
                    best = params.p;
                }
            }
            params.p = best;
        }
        for relation in 0..7 {
            if relation == reference || !seen[relation] {
                continue;
            }
            let mut best = params.r[relation];
            let mut best_error = f32::INFINITY;
            for step in 0..=195 {
                params.r[relation] = 0.1 + step as f32 * 0.02;
                let error = sse(&params, &training);
                if error < best_error {
                    best_error = error;
                    best = params.r[relation];
                }
            }
            params.r[relation] = best;
        }
        let current = sse(&params, &training);
        if (previous - current).abs() <= 1.0e-7 * previous.max(1.0) {
            break;
        }
        previous = current;
    }

    let baseline = Params {
        c: [PRIOR_C; 8],
        p: PRIOR_P,
        r: [PRIOR_R; RELATION_COUNT],
    };
    let training_rmse = rmse(&params, &training);
    let held_out_rmse = rmse(&params, &held_out);
    let baseline_held_out_rmse = rmse(&baseline, &held_out);
    if !training_rmse.is_finite() || !held_out_rmse.is_finite() {
        return Err("RRT fit produced a non-finite residual".into());
    }

    let mut parameters = Vec::new();
    for (index, material) in materials.iter().enumerate() {
        parameters.push(FitParameter {
            name: format!("c:{material}"),
            value: params.c[index],
            prior: PRIOR_C,
            frozen: !c_seen[index],
            origin: Origin::Inferred,
        });
    }
    parameters.push(FitParameter {
        name: "p".into(),
        value: params.p,
        prior: PRIOR_P,
        frozen: p_frozen,
        origin: Origin::Inferred,
    });
    for (index, relation) in RELATIONS.iter().enumerate() {
        if !seen[index] && index != reference {
            parameters.push(FitParameter {
                name: format!("relation:{}", relation_name(*relation)),
                value: PRIOR_R,
                prior: PRIOR_R,
                frozen: true,
                origin: Origin::Inferred,
            });
            continue;
        }
        parameters.push(FitParameter {
            name: format!("relation:{}", relation_name(*relation)),
            value: params.r[index],
            prior: PRIOR_R,
            frozen: index == reference,
            origin: Origin::Inferred,
        });
    }
    Ok(RrtFitReport {
        parameters,
        training_rmse,
        held_out_rmse,
        baseline_held_out_rmse,
        iterations,
    })
}

fn relation_name(relation: TransitionRelation) -> &'static str {
    match relation {
        TransitionRelation::Contact => "contact",
        TransitionRelation::Impulse => "impulse",
        TransitionRelation::Dent => "dent",
        TransitionRelation::Tear => "tear",
        TransitionRelation::Fracture => "fracture",
        TransitionRelation::Light => "light",
        TransitionRelation::Portal => "portal",
        TransitionRelation::Spawn => "spawn",
        TransitionRelation::Phase => "phase",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::{Process, Transition};

    const MATERIALS: [(&str, f32); 3] = [("stone", 2.0), ("wood", 0.6), ("metal", 3.0)];
    const RELATION_GAINS: [(TransitionRelation, f32); 3] = [
        (TransitionRelation::Impulse, 1.0),
        (TransitionRelation::Fracture, 1.5),
        (TransitionRelation::Light, 0.5),
    ];
    const TRUE_P: f32 = 0.7;

    fn lcg(state: &mut u32) -> f32 {
        *state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        ((*state >> 8) as f32 / 16_777_216.0) * 2.0 - 1.0
    }

    fn fixture() -> RrtFitInput {
        let processes: Vec<Process> = MATERIALS
            .iter()
            .enumerate()
            .map(|(index, (class, _))| Process {
                id: index as u32 + 1,
                region: [index as f32, 0.0, 0.0],
                material: (*class).into(),
                provenance: Origin::Observed,
            })
            .collect();
        let mut transitions = Vec::new();
        let mut training = Vec::new();
        let mut held_out = Vec::new();
        let mut seed = 0x1234_5678u32;
        for index in 0..90 {
            let material = index % 3;
            let relation = (index / 3) % 3;
            let energy = 0.5 + ((index * 7) % 12) as f32 * 0.3;
            let noise = 1.0 + 0.01 * lcg(&mut seed);
            let response =
                MATERIALS[material].1 * energy.powf(TRUE_P) * RELATION_GAINS[relation].1 * noise;
            let id = index as u32 + 10;
            transitions.push(Transition {
                id,
                source: material as u32 + 1,
                target: material as u32 + 1,
                relation: RELATION_GAINS[relation].0,
                time: index as f32 * 0.1,
                support: "synthetic".into(),
                provenance: Origin::Observed,
            });
            let sample = EventFitSample {
                transition: id,
                energy,
                response,
            };
            if index % 4 == 3 {
                held_out.push(sample);
            } else {
                training.push(sample);
            }
        }
        RrtFitInput {
            groupoid: EventGroupoid::new(processes, transitions).unwrap(),
            training,
            held_out,
        }
    }

    #[test]
    fn fit_beats_the_deterministic_baseline() {
        let report = fit_rrt(&fixture()).unwrap();
        assert!(
            report.beats_baseline(0.5),
            "gain {}",
            report.held_out_gain()
        );
        assert!(report.held_out_gain() > 0.5);
        let stone = report.parameter("c:stone").unwrap().value;
        let wood = report.parameter("c:wood").unwrap().value;
        let metal = report.parameter("c:metal").unwrap().value;
        assert!((stone - 2.0).abs() < 0.1, "stone {stone}");
        assert!((wood - 0.6).abs() < 0.05, "wood {wood}");
        assert!((metal - 3.0).abs() < 0.15, "metal {metal}");
        let p = report.parameter("p").unwrap().value;
        assert!((p - TRUE_P).abs() < 0.05, "p {p}");
        let fracture = report.parameter("relation:fracture").unwrap().value;
        let light = report.parameter("relation:light").unwrap().value;
        assert!((fracture - 1.5).abs() < 0.1, "fracture {fracture}");
        assert!((light - 0.5).abs() < 0.05, "light {light}");
    }

    #[test]
    fn parameters_are_inferred_never_observed() {
        let report = fit_rrt(&fixture()).unwrap();
        assert!(
            report
                .parameters
                .iter()
                .all(|parameter| parameter.origin == Origin::Inferred)
        );
        assert!(
            report
                .parameters
                .iter()
                .all(|parameter| parameter.name == "p"
                    || parameter.name.starts_with("c:")
                    || parameter.name.starts_with("relation:"))
        );
    }

    #[test]
    fn unidentifiable_parameters_stay_at_prior() {
        let mut input = fixture();
        for sample in &mut input.training {
            sample.energy = 2.0;
        }
        for sample in &mut input.held_out {
            sample.energy = 2.0;
        }
        let report = fit_rrt(&input).unwrap();
        let p = report.parameter("p").unwrap();
        assert!(p.frozen);
        assert_eq!(p.value, PRIOR_P);
        assert_eq!(p.origin, Origin::Inferred);
    }

    #[test]
    fn unseen_classes_are_frozen_priors() {
        let mut input = fixture();
        input.groupoid.processes.push(Process {
            id: 9,
            region: [9.0, 0.0, 0.0],
            material: "glass".into(),
            provenance: Origin::Observed,
        });
        input.groupoid.transitions.push(Transition {
            id: 999,
            source: 9,
            target: 9,
            relation: TransitionRelation::Portal,
            time: 99.0,
            support: "synthetic".into(),
            provenance: Origin::Observed,
        });
        input.held_out.push(EventFitSample {
            transition: 999,
            energy: 1.5,
            response: 1.0,
        });
        let report = fit_rrt(&input).unwrap();
        let glass = report.parameter("c:glass").unwrap();
        assert!(glass.frozen);
        assert_eq!(glass.value, PRIOR_C);
        let portal = report.parameter("relation:portal").unwrap();
        assert!(portal.frozen);
        assert_eq!(portal.value, PRIOR_R);
    }

    #[test]
    fn invalid_fit_inputs_are_refused() {
        let mut input = fixture();
        input.training.clear();
        assert!(fit_rrt(&input).is_err());
        let mut input = fixture();
        input.held_out.clear();
        assert!(fit_rrt(&input).is_err());
        let mut input = fixture();
        input.training[0].transition = 99_999;
        assert!(fit_rrt(&input).is_err());
        let mut input = fixture();
        input.training[0].energy = f32::NAN;
        assert!(fit_rrt(&input).is_err());
        let mut input = fixture();
        input.held_out[0].response = f32::INFINITY;
        assert!(fit_rrt(&input).is_err());
    }

    #[test]
    fn fit_cost_stays_under_budget() {
        let input = fixture();
        let mut samples = Vec::with_capacity(20);
        for _ in 0..20 {
            let start = std::time::Instant::now();
            let report = fit_rrt(&input).unwrap();
            std::hint::black_box(&report);
            samples.push(start.elapsed().as_secs_f64() * 1000.0);
        }
        samples.sort_by(f64::total_cmp);
        let p95 = samples[((samples.len() - 1) as f64 * 0.95).round() as usize];
        assert!(p95 < 20.0, "RRT fit p95 {p95:.3} ms");
    }
}
