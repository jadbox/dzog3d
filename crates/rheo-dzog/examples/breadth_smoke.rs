//! Isolated T4.5 synthetic breadth smoke.
//!
//! `cargo run -p rheo-dzog --release --example breadth_smoke`

use std::time::Instant;

use rheo_dzog::synthetic_breadth_smoke;

fn percentile(sorted: &[f64], fraction: f64) -> f64 {
    let index = (((sorted.len() - 1) as f64) * fraction).round() as usize;
    sorted[index]
}

fn main() {
    let report = synthetic_breadth_smoke().unwrap();
    println!(
        "blast: discrete {:?} Betti {:?} ({} event), continuous {:?} Betti {:?} ({} event)",
        report.blast.discrete_tier,
        report.blast.discrete_betti,
        report.blast.discrete_events,
        report.blast.continuous_tier,
        report.blast.continuous_betti,
        report.blast.continuous_events
    );
    println!(
        "torch/door: room Betti {:?}, closed energy {:.1}, open energy {:.1}, RT60 {:.3}, probes observed/inferred/unknown {}/{}/{}, occluded direct {:.1}",
        report.torch_door.room_betti,
        report.torch_door.door_closed_energy,
        report.torch_door.door_open_energy,
        report.torch_door.door_rt60.unwrap_or(0.0),
        report.torch_door.torch_observed,
        report.torch_door.torch_inferred,
        report.torch_door.torch_unknown,
        report.torch_door.occlusion_direct
    );
    let json = serde_json::to_string(&report).unwrap();
    println!(
        "report: {} bytes, hash {:#x}, progression tokens {}",
        json.len(),
        report.hash(),
        ["score", "level", "progress", "experience", "xp", "game"]
            .iter()
            .filter(|token| json.contains(**token))
            .count()
    );

    let mut costs = Vec::with_capacity(20);
    for _ in 0..20 {
        let start = Instant::now();
        let report = synthetic_breadth_smoke().unwrap();
        std::hint::black_box(&report);
        costs.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    costs.sort_by(f64::total_cmp);
    let mean = costs.iter().sum::<f64>() / costs.len() as f64;
    println!(
        "smoke cost: p50 {:.3} ms, p95 {:.3} ms, mean {:.3} ms, max {:.3} ms",
        percentile(&costs, 0.50),
        percentile(&costs, 0.95),
        mean,
        costs.last().copied().unwrap_or(0.0)
    );
}
