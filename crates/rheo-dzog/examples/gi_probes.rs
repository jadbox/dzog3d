//! Isolated T4.2 diffuse GI probe/radiosity probe.
//!
//! `cargo run -p rheo-dzog --release --example gi_probes`

use std::time::Instant;

use rheo_dzog::{GiAabb, Patch, PointLight, Probe, RadiositySystem, direct_radiance, solve_probes};

fn patch(id: u32, albedo: f32, emission: f32) -> Patch {
    Patch {
        id,
        area: 1.0,
        albedo,
        emission,
    }
}

fn probe(position: [f32; 3], normal: [f32; 3]) -> Probe {
    Probe {
        position,
        normal,
        area: 1.0,
        albedo: 0.8,
    }
}

fn light(position: [f32; 3], intensity: f32, range: f32) -> PointLight {
    PointLight {
        position,
        intensity,
        range,
    }
}

fn percentile(sorted: &[f64], fraction: f64) -> f64 {
    let index = (((sorted.len() - 1) as f64) * fraction).round() as usize;
    sorted[index]
}

fn main() {
    let system = RadiositySystem {
        patches: vec![patch(0, 0.6, 1.0), patch(1, 0.4, 0.5)],
        form_factors: vec![vec![0.0, 1.0], vec![1.0, 0.0]],
    };
    let solution = system.solve(256, 1.0e-12).unwrap();
    let denominator = 1.0 - 0.6 * 0.4;
    let analytic = [(1.0 + 0.6 * 0.5) / denominator, (0.5 + 0.4) / denominator];
    println!(
        "2-patch radiosity: iterative [{:.6}, {:.6}], analytic [{:.6}, {:.6}], residual {:.2e}",
        solution.radiosity[0], solution.radiosity[1], analytic[0], analytic[1], solution.residual
    );

    let mut probes = vec![probe([4.0, 0.0, 0.0], [-1.0, 0.0, 0.0])];
    for step in 1..4 {
        let angle = std::f32::consts::TAU * step as f32 / 4.0;
        probes.push(probe(
            [4.0 * angle.cos(), 4.0 * angle.sin(), 0.0],
            [-angle.cos(), -angle.sin(), 0.0],
        ));
    }
    let lights = [light([3.5, 0.0, 0.0], 6.0, 1.0)];
    let bounce = solve_probes(&probes, &lights, &[], 512, 1.0e-10).unwrap();
    let mut observed = 0;
    let mut inferred = 0;
    let mut unknown = 0;
    for sample in &bounce.samples {
        match sample.origin {
            rheo_dzog::Origin::Observed => observed += 1,
            rheo_dzog::Origin::Inferred => inferred += 1,
            _ => unknown += 1,
        }
    }
    println!(
        "bounce probes: observed {observed}, inferred {inferred}, unknown {unknown}; totals {:?}",
        bounce
            .samples
            .iter()
            .map(|sample| (sample.direct, sample.indirect, sample.total))
            .collect::<Vec<_>>()
    );

    let occluded = direct_radiance(
        &[probe([0.0, 0.0, 5.0], [0.0, 0.0, -1.0])],
        &[light([0.0, 0.0, 0.0], 10.0, 100.0)],
        &[GiAabb {
            min: [-2.0, -2.0, 2.0],
            max: [2.0, 2.0, 3.0],
        }],
    )
    .unwrap();
    println!("occluded probe direct radiance: {:.6}", occluded[0]);

    let mut many = Vec::with_capacity(1024);
    for index in 0..1024 {
        let angle = std::f32::consts::TAU * index as f32 / 1024.0;
        many.push(probe(
            [16.0 * angle.cos(), 16.0 * angle.sin(), 0.0],
            [-angle.cos(), -angle.sin(), 0.0],
        ));
    }
    let lights = [light([0.0, 0.0, 4.0], 20.0, 100.0)];
    let mut samples = Vec::with_capacity(30);
    for _ in 0..30 {
        let start = Instant::now();
        let solution = solve_probes(&many, &lights, &[], 8, 1.0e-6).unwrap();
        std::hint::black_box(&solution);
        samples.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    samples.sort_by(f64::total_cmp);
    let mean = samples.iter().sum::<f64>() / samples.len() as f64;
    println!(
        "1024 probes x 8 bounces: p50 {:.3} ms, p95 {:.3} ms, mean {:.3} ms, max {:.3} ms",
        percentile(&samples, 0.50),
        percentile(&samples, 0.95),
        mean,
        samples.last().copied().unwrap_or(0.0)
    );
}
