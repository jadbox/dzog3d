//! E3q/E3r sandbox visual geometry projection: depth-buffered oriented support
//! splats rendered at full raster resolution (normal/depth shaded) through a
//! yaw sweep, with coverage and depth-range measurements.

use std::io::{Read};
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

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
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
    let (width, height) = (640usize, 360usize);
    let aspect = width as f64 / height as f64;
    let tan_half = (input.fov_deg.to_radians() * 0.5).tan();
    let dir = Path::new(&input.raster_dir);
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let light = [0.35, 0.80, -0.48];
    let light_len = dot(light, light).sqrt();
    let light = [light[0] / light_len, light[1] / light_len, light[2] / light_len];
    let mut coverages = Vec::new();
    let mut depth_mins = Vec::new();
    let mut depth_maxs = Vec::new();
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
        let mut zbuf = vec![f64::INFINITY; width * height];
        let mut pixels = vec![0.0f64; width * height * 3];
        let mut coverage_hits = 0usize;
        let mut depth_min = f64::INFINITY;
        let mut depth_max = 0.0f64;
        for (point, normal) in field.points.iter().zip(&field.normals) {
            let delta = [point[0] - input.origin[0], point[1] - input.origin[1], point[2] - input.origin[2]];
            let depth = dot(delta, forward);
            if !depth.is_finite() || depth <= 0.05 {
                continue;
            }
            let x = dot(delta, right) / depth;
            let y = dot(delta, up) / depth;
            if x.abs() > tan_half * aspect * 1.15 || y.abs() > tan_half * 1.15 {
                continue;
            }
            let u = (x / (tan_half * aspect) * 0.5 + 0.5) * width as f64;
            let v = (0.5 - 0.5 * y / tan_half) * height as f64;
            let radius_px = (field.splat_radius * height as f64 / (2.0 * tan_half * depth)).clamp(1.0, 80.0);
            let r_int = radius_px.ceil() as i32 + 1;
            let u0 = u.floor() as i32;
            let v0 = v.floor() as i32;
            let shade = 0.35 + 0.65 * dot(*normal, light).abs();
            let base = [
                (0.5 + 0.5 * normal[0]) * shade,
                (0.5 + 0.5 * normal[1]) * shade,
                (0.5 + 0.5 * normal[2]) * shade,
            ];
            for dy in -r_int..=r_int {
                let py = v0 + dy;
                if py < 0 || py >= height as i32 {
                    continue;
                }
                for dx in -r_int..=r_int {
                    let px = u0 + dx;
                    if px < 0 || px >= width as i32 {
                        continue;
                    }
                    let du = px as f64 + 0.5 - u;
                    let dv = py as f64 + 0.5 - v;
                    if du * du + dv * dv > radius_px * radius_px {
                        continue;
                    }
                    let index = py as usize * width + px as usize;
                    if depth < zbuf[index] {
                        zbuf[index] = depth;
                        pixels[index * 3] = base[0].clamp(0.0, 1.0);
                        pixels[index * 3 + 1] = base[1].clamp(0.0, 1.0);
                        pixels[index * 3 + 2] = base[2].clamp(0.0, 1.0);
                    }
                }
            }
        }
        for index in 0..zbuf.len() {
            if zbuf[index].is_finite() {
                coverage_hits += 1;
                depth_min = depth_min.min(zbuf[index]);
                depth_max = depth_max.max(zbuf[index]);
            } else {
                pixels[index * 3] = 0.015;
                pixels[index * 3 + 1] = 0.02;
                pixels[index * 3 + 2] = 0.03;
            }
        }
        coverages.push(coverage_hits as f64 / zbuf.len() as f64);
        depth_mins.push(depth_min);
        depth_maxs.push(depth_max);
        let mut ppm = format!("P6\n{width} {height}\n255\n").into_bytes();
        for value in pixels {
            ppm.push((value * 255.0).round().clamp(0.0, 255.0) as u8);
        }
        std::fs::write(dir.join(format!("frame_{frame:04}.ppm")), ppm)
            .map_err(|e| format!("frame: {e}"))?;
    }
    let mean = coverages.iter().sum::<f64>() / coverages.len().max(1) as f64;
    let min = coverages.iter().copied().fold(f64::INFINITY, f64::min);
    let max = coverages.iter().copied().fold(0.0f64, f64::max);
    let finite_depth = depth_mins.iter().all(|v| v.is_finite());
    println!(
        "{}",
        serde_json::to_string_pretty(&serde_json::json!({
            "schema": "rheo-support-splat-visual-projection/2",
            "render": "depth-buffered oriented splat rasterization",
            "resolution": [width, height],
            "frames": input.frames,
            "coverage_mean": mean,
            "coverage_min": min,
            "coverage_max": max,
            "depth_min": depth_mins.iter().copied().fold(f64::INFINITY, f64::min),
            "depth_max": depth_maxs.iter().copied().fold(0.0f64, f64::max),
            "finite_depth": finite_depth,
        }))
        .map_err(|e| e.to_string())?
    );
    if !finite_depth || mean <= 0.0 {
        return Err("empty visual projection".into());
    }
    Ok(())
}
