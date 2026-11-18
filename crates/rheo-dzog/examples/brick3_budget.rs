//! T3.1 3D active-brick budget: 1.5M cells, 8x8x8 bricks.
//!
//! Run with:
//! `cargo run -p rheo-dzog --release --features gpu --example brick3_budget`

use std::hint::black_box;
use std::time::Instant;

use rheo_dzog::{Brick3FieldGpu, Brick3Key, Brick3Table};

fn percentile(sorted: &[f64], fraction: f64) -> f64 {
    let index = (((sorted.len() - 1) as f64) * fraction).round() as usize;
    sorted[index]
}

fn main() {
    let dims = [128, 128, 96];
    let cells = dims[0] * dims[1] * dims[2];
    let mut table = Brick3Table::new(dims).unwrap();
    let bricks = table.bricks();
    for z in 0..bricks[2] {
        for y in 0..bricks[1] {
            for x in 0..bricks[0] {
                table
                    .activate(
                        Brick3Key {
                            x: x as i32,
                            y: y as i32,
                            z: z as i32,
                        },
                        1.0,
                    )
                    .unwrap();
            }
        }
    }
    let values = vec![0.0f32; cells];
    let mut gpu = match Brick3FieldGpu::new(&mut table, &values) {
        Ok(gpu) => gpu,
        Err(error) => {
            eprintln!("3D budget skipped: {error}");
            return;
        }
    };
    let info = gpu.adapter_info().clone();
    for _ in 0..10 {
        gpu.step(0.1).unwrap();
    }
    let mut samples = Vec::with_capacity(100);
    for _ in 0..100 {
        let start = Instant::now();
        gpu.step(0.1).unwrap();
        samples.push(start.elapsed().as_secs_f64() * 1000.0);
        black_box(&gpu);
    }
    samples.sort_by(f64::total_cmp);
    let mean = samples.iter().sum::<f64>() / samples.len() as f64;
    println!(
        "{} cells, {} bricks, 8^3 [{} / {:?}]: p50 {:.3} ms, p95 {:.3} ms, mean {:.3} ms, max {:.3} ms",
        cells,
        bricks[0] * bricks[1] * bricks[2],
        info.name,
        info.backend,
        percentile(&samples, 0.50),
        percentile(&samples, 0.95),
        mean,
        samples.last().copied().unwrap_or(0.0)
    );
}
