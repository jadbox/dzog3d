//! Surface-free GPU composite budget: 512x288 and 1080p.
//!
//! Includes texture upload, compute dispatch, mask readback, and RGBA readback.
//! Run with:
//!
//! ```bash
//! cargo run -p rheo-dzog-render --release --example budget
//! ```

use std::hint::black_box;
use std::time::Instant;

use rheo_dzog_render::{CompositeParams, GpuComposite};

fn percentile(sorted: &[f64], fraction: f64) -> f64 {
    let index = (((sorted.len() - 1) as f64) * fraction).round() as usize;
    sorted[index]
}

fn measure(width: u32, height: u32) {
    let mut gpu = match GpuComposite::new(width, height) {
        Ok(gpu) => gpu,
        Err(error) => {
            eprintln!("{width}x{height} skipped: {error}");
            return;
        }
    };
    let info = gpu.adapter_info().clone();
    let expected = width as usize * height as usize;
    let base: Vec<[u8; 4]> = (0..expected)
        .map(|i| {
            [
                (i * 7 % 256) as u8,
                (i * 13 % 256) as u8,
                (i * 29 % 256) as u8,
                255 - (i % 256) as u8,
            ]
        })
        .collect();
    let field: Vec<f32> = (0..expected)
        .map(|i| ((i % 17) as f32 - 8.0) * 0.7)
        .collect();
    let params = CompositeParams {
        gain: 2.5,
        bias: 3.0,
        provenance: true,
        palette_levels: 0,
    };
    for _ in 0..20 {
        gpu.composite(&base, &field, params).unwrap();
    }
    let mut samples = Vec::with_capacity(120);
    for _ in 0..120 {
        let start = Instant::now();
        let frame = gpu.composite(&base, &field, params).unwrap();
        samples.push(start.elapsed().as_secs_f64() * 1000.0);
        black_box(frame);
    }
    samples.sort_by(f64::total_cmp);
    let mean = samples.iter().sum::<f64>() / samples.len() as f64;
    println!(
        "{width}x{height} [{} / {:?} / {}]: p50 {:.3} ms, p95 {:.3} ms, mean {:.3} ms, max {:.3} ms (composite+readback)",
        info.name,
        info.backend,
        info.driver,
        percentile(&samples, 0.50),
        percentile(&samples, 0.95),
        mean,
        samples.last().copied().unwrap_or(0.0)
    );
}

fn main() {
    measure(512, 288);
    measure(1920, 1080);
}
