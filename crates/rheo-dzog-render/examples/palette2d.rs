//! T3.17 2D `d_z = 0` palette fixture.
//!
//! `cargo run -p rheo-dzog-render --profile fast --example palette2d`
//!
//! A 2D pixel-art base is composited with a chart-composed field at `d_z = 0`.
//! The charts use the same `FieldChart` record and partition-of-unity weights
//! as the 3D room; the compositor quantizes to a palette and writes the same
//! base-vs-field provenance bit.

use rheo_dzog_render::room::{
    FieldChart, chart_contains, chart_gi_weight, chart_partition_weights, chart_uv,
};
use rheo_dzog_render::{CompositeParams, GpuComposite};

const WIDTH: u32 = 320;
const HEIGHT: u32 = 180;
const PALETTE: u32 = 4;
const STEP: u8 = 85;

fn base_scene() -> Vec<[u8; 4]> {
    let mut pixels = vec![[0u8, 0, 0, 255]; (WIDTH * HEIGHT) as usize];
    let mut put = |x: i32, y: i32, color: [u8; 4]| {
        if x >= 0 && y >= 0 && x < WIDTH as i32 && y < HEIGHT as i32 {
            pixels[(y as u32 * WIDTH + x as u32) as usize] = color;
        }
    };
    // Maze walls in the 4-level blue palette.
    for x in 20..300 {
        put(x, 20, [0, 85, 170, 255]);
        put(x, 160, [0, 85, 170, 255]);
    }
    for y in 20..160 {
        put(20, y, [0, 85, 170, 255]);
        put(300, y, [0, 85, 170, 255]);
    }
    for (x, y) in [
        (90, 20),
        (90, 50),
        (90, 80),
        (230, 100),
        (230, 130),
        (230, 160),
    ] {
        for dx in -2..=2 {
            for dy in -2..=2 {
                put(x + dx, y + dy, [0, 85, 170, 255]);
            }
        }
    }
    // Player disc and ghost block, both palette-aligned.
    for y in -10..=10 {
        for x in -10..=10 {
            if x * x + y * y <= 100 {
                put(100 + x, 90 + y, [255, 255, 0, 255]);
            }
        }
    }
    for y in 80..=100 {
        for x in 210..=230 {
            put(x, y, [255, 0, 0, 255]);
        }
    }
    pixels
}

fn charts() -> Vec<FieldChart> {
    vec![
        FieldChart {
            min: [60.0, 30.0, 0.0],
            max: [170.0, 150.0, 0.0],
            sources: 0,
            priority: 1.0,
            medium_density: 0.0,
            medium_radius: 1.0,
            medium_albedo: [1.0; 3],
            gi_material: rheo_dzog_render::room::ChartMaterial::Record(rheo_dzog_render::level::SyntheticMaterial { base: [0.6; 3], ..Default::default() }),
        },
        FieldChart {
            min: [140.0, 40.0, 0.0],
            max: [250.0, 170.0, 0.0],
            sources: 0,
            priority: 1.0,
            medium_density: 0.0,
            medium_radius: 1.0,
            medium_albedo: [1.0; 3],
            gi_material: rheo_dzog_render::room::ChartMaterial::Record(rheo_dzog_render::level::SyntheticMaterial { base: [0.6; 3], ..Default::default() }),
        },
    ]
}

fn kernel(center: [f32; 2], point: [f32; 2]) -> f32 {
    let dx = point[0] - center[0];
    let dy = point[1] - center[1];
    (-(dx * dx + dy * dy) / (2.0 * 32.0 * 32.0)).exp()
}

fn field_frame(charts: &[FieldChart]) -> (Vec<f32>, f32) {
    let centers = [[100.0, 90.0], [200.0, 120.0]];
    let mut field = vec![0.0f32; (WIDTH * HEIGHT) as usize];
    let mut max_weight_error = 0.0f32;
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let p = [x as f32 + 0.5, y as f32 + 0.5, 0.0];
            let mut edges = Vec::with_capacity(charts.len());
            let mut local = Vec::with_capacity(charts.len());
            for (index, chart) in charts.iter().enumerate() {
                if !chart_contains(chart, p, [0.0; 3]) {
                    continue;
                }
                let uv = chart_uv(chart, p);
                let edge = uv
                    .iter()
                    .map(|value| value.min(1.0 - value))
                    .fold(f32::INFINITY, f32::min);
                edges.push(edge);
                local.push(kernel(centers[index], [p[0], p[1]]));
            }
            if edges.is_empty() {
                continue;
            }
            let weights = chart_partition_weights(&edges);
            let weight_sum: f32 = weights.iter().sum();
            max_weight_error = max_weight_error.max((weight_sum - 1.0).abs());
            let value: f32 = weights
                .iter()
                .zip(&local)
                .map(|(weight, local)| weight * local)
                .sum();
            // The same edge law as the local GI blend; a section edge is zero.
            let coverage: f32 = weights
                .iter()
                .zip(&edges)
                .map(|(weight, edge)| weight * chart_gi_weight(*edge))
                .sum();
            field[(y * WIDTH + x) as usize] = value * coverage;
        }
    }
    (field, max_weight_error)
}

fn main() -> Result<(), String> {
    let base = base_scene();
    let charts = charts();
    let (field, weight_error) = field_frame(&charts);
    let params = CompositeParams {
        gain: 120.0,
        bias: 0.0,
        provenance: true,
        palette_levels: PALETTE,
    };
    let mut gpu = GpuComposite::new(WIDTH, HEIGHT)?;
    let zero = vec![0.0f32; field.len()];
    let observed = gpu.composite_with_mask(&base, &zero, params)?;
    if observed.rgba != base || observed.field_bit.iter().any(|bit| *bit) {
        return Err("zero field changed the observed 2D base".into());
    }
    let frame = gpu.composite_with_mask(&base, &field, params)?;
    let changed = frame
        .rgba
        .iter()
        .zip(&base)
        .filter(|(pixel, source)| pixel != source)
        .count();
    let bits = frame.field_bit.iter().filter(|bit| **bit).count();
    for pixel in &frame.rgba {
        if !pixel[..3].iter().all(|channel| channel % STEP == 0) {
            return Err(format!("2D palette leaked {pixel:?}"));
        }
    }
    let mismatches = frame
        .rgba
        .iter()
        .zip(&base)
        .zip(&frame.field_bit)
        .filter(|((pixel, source), bit)| (pixel != source) != **bit)
        .count();
    if mismatches != 0 {
        return Err(format!(
            "2D palette provenance mismatch at {mismatches} pixels"
        ));
    }
    std::fs::create_dir_all("out").map_err(|error| format!("out dir: {error}"))?;
    let rgba: Vec<u8> = frame.rgba.iter().flatten().copied().collect();
    image::save_buffer(
        "out/t3_17_palette2d.png",
        &rgba,
        WIDTH,
        HEIGHT,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("png: {error}"))?;
    let mask: Vec<u8> = frame
        .field_bit
        .iter()
        .flat_map(|bit| [if *bit { 255u8 } else { 0 }, 0, 0, 255])
        .collect();
    image::save_buffer(
        "out/t3_17_palette2d_provenance.png",
        &mask,
        WIDTH,
        HEIGHT,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("png: {error}"))?;
    println!(
        "palette2d: {WIDTH}x{HEIGHT} palette {PALETTE} charts {} overlap weights err {:.6} changed {changed} bits {bits} d_z=0 png out/t3_17_palette2d.png",
        charts.len(),
        weight_error
    );
    if weight_error > 1.0e-5 {
        return Err(format!("chart weights do not sum to one: {weight_error}"));
    }
    if changed < 100 || bits < 100 {
        return Err(format!(
            "2D palette path changed only {changed} pixels ({bits} bits)"
        ));
    }
    Ok(())
}
