//! T3.1 halo-buffer vs cell-map bake-off at 1.5M cells.
//!
//! `cargo run -p rheo-dzog --release --features gpu --example brick3_bakeoff`

use std::time::Instant;

use rheo_dzog::{Brick3FieldGpu, Brick3FieldHaloGpu, Brick3Key, Brick3Table};

fn full_table(dims: [usize; 3]) -> Brick3Table {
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
    table
}

fn percentile(sorted: &[f64], fraction: f64) -> f64 {
    let index = (((sorted.len() - 1) as f64) * fraction).round() as usize;
    sorted[index]
}

fn main() {
    let dims = [128, 128, 96];
    let cells = dims[0] * dims[1] * dims[2];
    let values = vec![0.0f32; cells];

    let mut cell_table = full_table(dims);
    let bricks = cell_table.bricks();
    let slots = bricks[0] * bricks[1] * bricks[2];
    let cell_bytes = (slots * 512 * 4 * 2 + cells * 4) as f64 / (1024.0 * 1024.0);
    let mut cell_gpu = Brick3FieldGpu::new(&mut cell_table, &values).unwrap();
    let info = cell_gpu.adapter_info().clone();
    for _ in 0..10 {
        cell_gpu.step(0.1).unwrap();
    }
    let mut cell_samples = Vec::with_capacity(200);
    for _ in 0..200 {
        let start = Instant::now();
        cell_gpu.step(0.1).unwrap();
        cell_samples.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    cell_samples.sort_by(f64::total_cmp);

    let mut halo_table = full_table(dims);
    let halo_bytes = Brick3FieldHaloGpu::approx_bytes(&halo_table) as f64 / (1024.0 * 1024.0);
    let mut halo_gpu = Brick3FieldHaloGpu::new(&mut halo_table, &values).unwrap();
    for _ in 0..10 {
        halo_gpu.step(0.1).unwrap();
    }
    let mut halo_samples = Vec::with_capacity(200);
    for _ in 0..200 {
        let start = Instant::now();
        halo_gpu.step(0.1).unwrap();
        halo_samples.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    halo_samples.sort_by(f64::total_cmp);

    println!(
        "{cells} cells, {slots} bricks, 8^3 [{} / {:?}]",
        info.name, info.backend
    );
    println!(
        "cell-map: {cell_bytes:.2} MiB, p50 {:.3} ms, p95 {:.3} ms",
        percentile(&cell_samples, 0.50),
        percentile(&cell_samples, 0.95)
    );
    println!(
        "halo:     {halo_bytes:.2} MiB, p50 {:.3} ms, p95 {:.3} ms",
        percentile(&halo_samples, 0.50),
        percentile(&halo_samples, 0.95)
    );
}
