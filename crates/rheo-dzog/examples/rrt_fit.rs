//! Isolated T5.1 offline event-groupoid parameter fit.
//!
//! `cargo run -p rheo-dzog --release --example rrt_fit`

use std::time::Instant;

use rheo_dzog::{
    EventFitSample, EventGroupoid, Origin, Process, RrtFitInput, Transition, TransitionRelation,
    fit_rrt,
};

const MATERIALS: [(&str, f32); 3] = [("stone", 2.0), ("wood", 0.6), ("metal", 3.0)];
const RELATIONS: [(TransitionRelation, f32); 3] = [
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
        let response = MATERIALS[material].1 * energy.powf(TRUE_P) * RELATIONS[relation].1 * noise;
        let id = index as u32 + 10;
        transitions.push(Transition {
            id,
            source: material as u32 + 1,
            target: material as u32 + 1,
            relation: RELATIONS[relation].0,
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

fn percentile(sorted: &[f64], fraction: f64) -> f64 {
    let index = (((sorted.len() - 1) as f64) * fraction).round() as usize;
    sorted[index]
}

fn main() {
    let input = fixture();
    let report = fit_rrt(&input).unwrap();
    println!(
        "events: {} training, {} held out; iterations {}",
        input.training.len(),
        input.held_out.len(),
        report.iterations
    );
    for name in [
        "c:stone",
        "c:wood",
        "c:metal",
        "p",
        "relation:impulse",
        "relation:fracture",
        "relation:light",
    ] {
        let parameter = report.parameter(name).unwrap();
        println!(
            "{name}: {:.4} (prior {:.4}, frozen {}, origin {})",
            parameter.value,
            parameter.prior,
            parameter.frozen,
            parameter.origin.label()
        );
    }
    let frozen = report
        .parameters
        .iter()
        .filter(|parameter| parameter.frozen)
        .count();
    println!(
        "RMSE: training {:.4}, held-out {:.4}, baseline {:.4}, gain {:.2}, frozen {frozen}",
        report.training_rmse,
        report.held_out_rmse,
        report.baseline_held_out_rmse,
        report.held_out_gain()
    );

    let mut costs = Vec::with_capacity(20);
    for _ in 0..20 {
        let start = Instant::now();
        let report = fit_rrt(&input).unwrap();
        std::hint::black_box(&report);
        costs.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    costs.sort_by(f64::total_cmp);
    let mean = costs.iter().sum::<f64>() / costs.len() as f64;
    println!(
        "fit cost: p50 {:.3} ms, p95 {:.3} ms, mean {:.3} ms, max {:.3} ms",
        percentile(&costs, 0.50),
        percentile(&costs, 0.95),
        mean,
        costs.last().copied().unwrap_or(0.0)
    );
    println!("inputs: event/1 transitions only; no game token, no pixels");
}
