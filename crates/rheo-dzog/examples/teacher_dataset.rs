//! Isolated T5.2 field-as-teacher counterfactual dataset probe.
//!
//! `cargo run -p rheo-dzog --release --example teacher_dataset`

use std::time::Instant;

use rheo_dzog::{GpeConfig, GpeField, Origin, TeacherAction, generate_teacher_dataset};

fn base_field() -> GpeField {
    let config = GpeConfig::new([64, 64, 1], [0.25, 0.25, 0.25], 0.001, 1.0).unwrap();
    let mut field = GpeField::new(config).unwrap();
    field.gaussian([8.0, 8.0, 0.0], 1.5, 1.0);
    field
}

fn actions() -> Vec<TeacherAction> {
    vec![
        TeacherAction::Impulse {
            center: [8.0, 8.0, 0.0],
            sigma: 0.75,
            amplitude: 0.2,
        },
        TeacherAction::Boost { k: [0.2, 0.0, 0.0] },
        TeacherAction::Potential {
            center: [10.0, 8.0, 0.0],
            sigma: 0.75,
            strength: 0.1,
        },
    ]
}

fn percentile(sorted: &[f64], fraction: f64) -> f64 {
    let index = (((sorted.len() - 1) as f64) * fraction).round() as usize;
    sorted[index]
}

fn main() {
    let base = base_field();
    let digest = base.digest();
    let dataset = generate_teacher_dataset(&base, &actions(), 16).unwrap();
    println!(
        "state: energy {:.6}, norm {:.6}, centroid [{:.3}, {:.3}, {:.3}], digest {:#x}",
        dataset.tuples[0].state.energy,
        dataset.tuples[0].state.norm,
        dataset.tuples[0].state.centroid[0],
        dataset.tuples[0].state.centroid[1],
        dataset.tuples[0].state.centroid[2],
        dataset.tuples[0].state.digest
    );
    for tuple in &dataset.tuples {
        println!(
            "branch {} {:>9}: energy d {:.6}, centroid dx {:.6}, digest {:#x}, origins {}/{}/{}",
            tuple.branch,
            tuple.action.label(),
            tuple.response.energy_delta,
            tuple.response.centroid_delta[0],
            tuple.response.digest,
            tuple.state_origin.label(),
            tuple.action_origin.label(),
            tuple.response_origin.label()
        );
    }
    let observed = dataset
        .tuples
        .iter()
        .flat_map(|tuple| {
            [
                tuple.state_origin,
                tuple.action_origin,
                tuple.response_origin,
            ]
        })
        .filter(|origin| *origin == Origin::Observed)
        .count();
    let json = serde_json::to_string(&dataset).unwrap();
    println!(
        "dataset: {} tuples, offline_only {}, json {} bytes, no field payload {}, observed writes {}, base unchanged {}",
        dataset.tuples.len(),
        dataset.offline_only,
        json.len(),
        !json.contains("\"re\"") && !json.contains("\"config\""),
        observed,
        base.digest() == digest
    );

    let mut costs = Vec::with_capacity(20);
    for _ in 0..20 {
        let start = Instant::now();
        let generated = generate_teacher_dataset(&base, &actions(), 16).unwrap();
        std::hint::black_box(&generated);
        costs.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    costs.sort_by(f64::total_cmp);
    let mean = costs.iter().sum::<f64>() / costs.len() as f64;
    println!(
        "generation: p50 {:.3} ms, p95 {:.3} ms, mean {:.3} ms, max {:.3} ms",
        percentile(&costs, 0.50),
        percentile(&costs, 0.95),
        mean,
        costs.last().copied().unwrap_or(0.0)
    );
}
