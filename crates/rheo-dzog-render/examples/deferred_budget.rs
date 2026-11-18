//! T3.3 isolated deferred 3D shading budget at 1080p.
//!
//! `cargo run -p rheo-dzog-render --release --example deferred_budget`

use std::time::Instant;

use rheo_dzog::{Brick3Field, Brick3Key};
use rheo_dzog_render::{DeferredGpu, DeferredParams, Light, ShadeCamera, ShadeParams};

fn scene() -> Brick3Field {
    let dims = [128, 128, 96];
    let mut values = vec![0.0f32; dims[0] * dims[1] * dims[2]];
    let mut set = |x: usize, y: usize, z: usize, value: f32| {
        values[(z * dims[1] + y) * dims[0] + x] = value;
    };
    for z in 48..52 {
        for y in 0..dims[1] {
            for x in 0..dims[0] {
                let doorway = (48..80).contains(&x) && (32..96).contains(&y);
                if !doorway {
                    set(x, y, z, 1.0);
                }
            }
        }
    }
    for z in 72..80 {
        for y in 32..96 {
            for x in 40..88 {
                set(x, y, z, 4.0);
            }
        }
    }
    let mut field = Brick3Field::new(dims, values).unwrap();
    let bricks = field.table.bricks();
    for z in 0..bricks[2] {
        for y in 0..bricks[1] {
            for x in 0..bricks[0] {
                field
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
    field
}

fn base(width: usize, height: usize) -> Vec<[u8; 4]> {
    (0..width * height)
        .map(|index| {
            let x = (index % width) as u8;
            let y = (index / width) as u8;
            [16 + x / 8, 24 + y / 4, 40, 255]
        })
        .collect()
}

fn percentile(sorted: &[f64], fraction: f64) -> f64 {
    let index = (((sorted.len() - 1) as f64) * fraction).round() as usize;
    sorted[index]
}

fn main() {
    let field = scene();
    let mut gpu = match DeferredGpu::new(1920, 1080, &field) {
        Ok(gpu) => gpu,
        Err(error) => {
            eprintln!("deferred budget skipped: {error}");
            return;
        }
    };
    let view = ShadeParams {
        width: 1920,
        height: 1080,
        camera: ShadeCamera {
            origin: [64.0, 64.0, -8.0],
            forward: [0.0, 0.0, 1.0],
            right: [1.0, 0.0, 0.0],
            up: [0.0, 1.0, 0.0],
            tan_half_fov: 0.8,
        },
        max_steps: 128,
        step: 1.0,
        density_scale: 1.0,
        light: [-0.4, 0.8, -0.2],
        background: [8, 12, 20, 255],
    };
    let lights = [
        Light::Directional {
            direction: [0.3, 0.5, 1.0],
            color: [1.0, 0.95, 0.85],
            intensity: 1.2,
        },
        Light::Point {
            position: [32.0, 80.0, 16.0],
            color: [0.4, 0.6, 1.0],
            intensity: 2.0,
            range: 48.0,
        },
    ];
    let base = base(1920, 1080);
    let params = DeferredParams::default();
    for _ in 0..5 {
        gpu.shade(&view, &lights, &base, &params).unwrap();
    }
    let mut samples = Vec::with_capacity(20);
    for _ in 0..20 {
        let start = Instant::now();
        gpu.shade(&view, &lights, &base, &params).unwrap();
        samples.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    samples.sort_by(f64::total_cmp);
    let mean = samples.iter().sum::<f64>() / samples.len() as f64;
    let info = gpu.adapter_info();
    println!(
        "1920x1080, 1,572,864 cells [{} / {:?}]: p50 {:.3} ms, p95 {:.3} ms, mean {:.3} ms, max {:.3} ms",
        info.name,
        info.backend,
        percentile(&samples, 0.50),
        percentile(&samples, 0.95),
        mean,
        samples.last().copied().unwrap_or(0.0)
    );
}
