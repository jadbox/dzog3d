//! E3q sandbox visual geometry projection: yaw sweep rendering normal/depth
//! shaded support-splat surface from a packed SupportSplatChart.

use std::io::Read;
use std::path::Path;

use rheo_holomovement::{SupportSplatChart, SupportSplatField};
use serde::Deserialize;

#[derive(Clone, Debug, Deserialize)]
struct Input {
    chart: SupportSplatChart,
    origin: [f64; 3],
    yaw_start: f64,
    yaw_end: f64,
    pitch: f64,
    fov_deg: f64,
    frames: usize,
    raster_dir: String,
}

fn main() -> Result<(), String> {
    let mut text = String::new();
    let args: Vec<String> = std::env::args().collect();
    if let Some(path) = args.get(1) {
        text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    } else {
        std::io::stdin()
            .read_to_string(&mut text)
            .map_err(|e| format!("stdin: {e}"))?;
    }
    let input: Input = serde_json::from_str(&text).map_err(|e| format!("input: {e}"))?;
    let field = SupportSplatField::from_chart(&input.chart).map_err(|e| format!("{e:?}"))?;
    let (gw, gh) = (48usize, 27usize);
    let (ow, oh) = (640usize, 360usize);
    let aspect = ow as f64 / oh as f64;
    let tan_half = (input.fov_deg.to_radians() * 0.5).tan();
    let dir = Path::new(&input.raster_dir);
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let mut coverages = Vec::new();
    for frame in 0..input.frames {
        let t = if input.frames > 1 {
            frame as f64 / (input.frames - 1) as f64
        } else {
            0.0
        };
        let yaw = input.yaw_start + (input.yaw_end - input.yaw_start) * t;
        let (sy, cy) = yaw.sin_cos();
        let (sp, cp) = input.pitch.sin_cos();
        let forward = [sy * cp, sp, cy * cp];
        let mut right = [forward[2], 0.0, -forward[0]];
        let rl = (right[0] * right[0] + right[2] * right[2]).sqrt().max(1e-6);
        right = [right[0] / rl, 0.0, right[2] / rl];
        let up = [
            forward[1] * right[2] - forward[2] * right[1],
            forward[2] * right[0] - forward[0] * right[2],
            forward[0] * right[1] - forward[1] * right[0],
        ];
        let mut pixels = vec![0.0f64; ow * oh * 3];
        let mut hits = 0usize;
        let mut grid_colors = Vec::with_capacity(gw * gh);
        for gy in 0..gh {
            let ny = 1.0 - 2.0 * (gy as f64 + 0.5) / gh as f64;
            for gx in 0..gw {
                let nx = 2.0 * (gx as f64 + 0.5) / gw as f64 - 1.0;
                let sx = nx * tan_half * aspect;
                let syy = ny * tan_half;
                let d = [
                    forward[0] + sx * right[0] + syy * up[0],
                    forward[1] + sx * right[1] + syy * up[1],
                    forward[2] + sx * right[2] + syy * up[2],
                ];
                let color = match field.raycast_hit(input.origin, d) {
                    Some((depth, normal)) => {
                        hits += 1;
                        let shade = (1.0 / (1.0 + 0.12 * depth)).clamp(0.12, 1.0);
                        [
                            ((0.5 + 0.5 * normal[0]) * shade).clamp(0.0, 1.0),
                            ((0.5 + 0.5 * normal[1]) * shade).clamp(0.0, 1.0),
                            ((0.5 + 0.5 * normal[2]) * shade).clamp(0.0, 1.0),
                        ]
                    }
                    None => [0.015, 0.02, 0.03],
                };
                grid_colors.push(color);
            }
        }
        coverages.push(hits as f64 / (gw * gh) as f64);
        for py in 0..oh {
            let gy = (py * gh / oh).min(gh - 1);
            for px in 0..ow {
                let gx = (px * gw / ow).min(gw - 1);
                let c = grid_colors[gy * gw + gx];
                let o = (py * ow + px) * 3;
                pixels[o] = c[0];
                pixels[o + 1] = c[1];
                pixels[o + 2] = c[2];
            }
        }
        let mut ppm = format!("P6\n{ow} {oh}\n255\n").into_bytes();
        for value in pixels {
            ppm.push((value * 255.0).round().clamp(0.0, 255.0) as u8);
        }
        std::fs::write(dir.join(format!("frame_{frame:04}.ppm")), ppm)
            .map_err(|e| format!("frame: {e}"))?;
    }
    let mean = coverages.iter().sum::<f64>() / coverages.len().max(1) as f64;
    let min = coverages.iter().copied().fold(f64::INFINITY, f64::min);
    let max = coverages.iter().copied().fold(0.0f64, f64::max);
    let pass = coverages.iter().all(|c| *c >= 0.15) && mean >= 0.30;
    println!(
        "{}",
        serde_json::to_string_pretty(&serde_json::json!({
            "schema": "rheo-support-splat-visual-projection/1",
            "frames": input.frames,
            "coverage_mean": mean,
            "coverage_min": min,
            "coverage_max": max,
            "pass": pass,
        }))
        .map_err(|e| e.to_string())?
    );
    if !pass {
        return Err("visual projection coverage below threshold".into());
    }
    Ok(())
}
