//! Isolated T5.3 one-field/plural-view determinism probe.
//!
//! `cargo run -p rheo-dzog --release --example multi_view`

use std::time::Instant;

use rheo_dzog::{BodyView, GpeConfig, GpeField, MultiView, Origin, SharedRules};

fn field() -> GpeField {
    let config = GpeConfig::new([64, 64, 1], [0.25, 0.25, 0.25], 0.001, 1.0).unwrap();
    let mut field = GpeField::new(config).unwrap();
    field.gaussian([8.0, 8.0, 0.0], 1.5, 1.0);
    field
}

fn bodies() -> Vec<BodyView> {
    vec![
        BodyView {
            id: 1,
            position: [7.0, 8.0, 0.0],
            velocity: [0.0; 3],
            origin: Origin::NewInstance,
        },
        BodyView {
            id: 2,
            position: [9.0, 8.0, 0.0],
            velocity: [0.0; 3],
            origin: Origin::NewInstance,
        },
        BodyView {
            id: 3,
            position: [8.0, 10.0, 0.0],
            velocity: [0.0; 3],
            origin: Origin::NewInstance,
        },
        BodyView {
            id: 4,
            position: [8.0, 6.0, 0.0],
            velocity: [0.0; 3],
            origin: Origin::NewInstance,
        },
    ]
}

fn rules() -> SharedRules {
    SharedRules {
        drag: 0.1,
        field_force: 20.0,
        gravity: [0.0, -0.01, 0.0],
    }
}

fn percentile(sorted: &[f64], fraction: f64) -> f64 {
    let index = (((sorted.len() - 1) as f64) * fraction).round() as usize;
    sorted[index]
}

fn main() {
    let mut view = MultiView::new(field(), bodies(), rules()).unwrap();
    let mut control = view.field.clone();
    for _ in 0..32 {
        view.step().unwrap();
        control.step().unwrap();
    }
    let snapshot = view.snapshot().unwrap();
    println!(
        "one field: digest {:#x}, steps {}, matches independent field {}, bodies {}",
        snapshot.field_digest,
        snapshot.field_steps,
        snapshot.field_digest == control.digest(),
        snapshot.bodies.len()
    );
    for body in &snapshot.bodies {
        println!(
            "body {}: position [{:.6}, {:.6}, {:.6}], density {:.6}, origin {}",
            body.id,
            body.position[0],
            body.position[1],
            body.position[2],
            body.density,
            body.origin.label()
        );
    }

    let mut reordered = bodies();
    reordered.reverse();
    let mut second = MultiView::new(field(), bodies(), rules()).unwrap();
    let mut third = MultiView::new(field(), reordered, rules()).unwrap();
    for _ in 0..32 {
        second.step().unwrap();
        third.step().unwrap();
    }
    let mut first_bodies = snapshot.bodies.clone();
    first_bodies.sort_by_key(|body| body.id);
    let mut third_bodies = third.snapshot().unwrap().bodies;
    third_bodies.sort_by_key(|body| body.id);
    println!(
        "determinism: replay digest equal {}, view-order bodies equal {}, shared field equal {}",
        view.digest().unwrap() == second.digest().unwrap(),
        first_bodies == third_bodies,
        snapshot.field_digest == third.snapshot().unwrap().field_digest
    );

    let mut costs = Vec::with_capacity(20);
    for _ in 0..20 {
        let start = Instant::now();
        let mut view = MultiView::new(field(), bodies(), rules()).unwrap();
        for _ in 0..8 {
            view.step().unwrap();
        }
        std::hint::black_box(&view);
        costs.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    costs.sort_by(f64::total_cmp);
    let mean = costs.iter().sum::<f64>() / costs.len() as f64;
    println!(
        "8 ticks x 4 views: p50 {:.3} ms, p95 {:.3} ms, mean {:.3} ms, max {:.3} ms",
        percentile(&costs, 0.50),
        percentile(&costs, 0.95),
        mean,
        costs.last().copied().unwrap_or(0.0)
    );
}
