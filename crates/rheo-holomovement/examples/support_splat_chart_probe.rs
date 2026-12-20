//! Phase E3i probe: consume packed SupportSplatChart charts via SupportSplatField
//! for held-out raycast metrics and diagnostic depth-map frames.

use std::io::{Read, Write};
use std::path::Path;

use rheo_holomovement::{
    SupportSplatChart, SupportSplatField, evaluate_support_splat_raycast,
};
use serde::Deserialize;

#[derive(Clone, Debug, Deserialize)]
struct ViewInput {
    name: String,
    ray_origin: [f64; 3],
    directions: Vec<[f64; 3]>,
    observed_depths: Vec<f64>,
    baseline_depths: Vec<f64>,
    observed_normals: Vec<[f64; 3]>,
    grid: [usize; 2],
}

#[derive(Clone, Debug, Deserialize)]
struct WorldInput {
    name: String,
    chart: SupportSplatChart,
    views: Vec<ViewInput>,
}

#[derive(Clone, Debug, Deserialize)]
struct ChartInput {
    worlds: Vec<WorldInput>,
}

fn depth_color(value: f64, min: f64, max: f64) -> [u8; 3] {
    let t = ((value - min) / (max - min).max(1.0e-9)).clamp(0.0, 1.0);
    let r = (1.5 - (4.0 * t - 3.0).abs()).clamp(0.0, 1.0);
    let g = (1.5 - (4.0 * t - 2.0).abs()).clamp(0.0, 1.0);
    let b = (1.5 - (4.0 * t - 1.0).abs()).clamp(0.0, 1.0);
    [(r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8]
}

fn error_color(value: f64, max_error: f64) -> [u8; 3] {
    let t = (value / max_error.max(1.0e-6)).clamp(0.0, 1.0);
    [(t * 255.0) as u8, ((1.0 - t) * 80.0) as u8, ((1.0 - t) * 180.0) as u8]
}

fn write_panel_ppm(
    path: &Path,
    observed: &[f64],
    predicted: &[Option<f64>],
    baseline: &[f64],
    grid: [usize; 2],
) -> Result<(), String> {
    let (w, h) = (grid[0], grid[1]);
    let valid: Vec<f64> = observed.iter().chain(baseline).copied().filter(|v| *v > 0.05).collect();
    let min = valid.iter().copied().fold(f64::INFINITY, f64::min);
    let max = valid.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let mut max_err = 1.0e-3f64;
    for index in 0..observed.len() {
        if observed[index] > 0.05 {
            if let Some(p) = predicted[index] {
                max_err = max_err.max((p - observed[index]).abs());
            }
            if baseline[index] > 0.05 {
                max_err = max_err.max((baseline[index] - observed[index]).abs());
            }
        }
    }
    let (panel_w, panel_h) = (320usize, 180usize);
    let (total_w, total_h) = (640usize, 360usize);
    let mut pixels = vec![0u8; total_w * total_h * 3];
    for panel in 0..4usize {
        let ox = (panel % 2) * panel_w;
        let oy = (panel / 2) * panel_h;
        for py in 0..panel_h {
            let gy = (py * h / panel_h).min(h - 1);
            for px in 0..panel_w {
                let gx = (px * w / panel_w).min(w - 1);
                let index = gy * w + gx;
                let color = match panel {
                    0 => if observed[index] > 0.05 { depth_color(observed[index], min, max) } else { [10, 10, 14] },
                    1 => predicted[index].map_or([20, 20, 26], |v| depth_color(v, min, max)),
                    2 => if baseline[index] > 0.05 { depth_color(baseline[index], min, max) } else { [10, 10, 14] },
                    _ => if observed[index] > 0.05 {
                        let e = predicted[index].map_or(max_err, |p| (p - observed[index]).abs());
                        error_color(e, max_err)
                    } else {
                        [10, 10, 14]
                    },
                };
                let offset = ((oy + py) * total_w + ox + px) * 3;
                pixels[offset..offset + 3].copy_from_slice(&color);
            }
        }
    }
    let mut bytes = format!("P6\n{total_w} {total_h}\n255\n").into_bytes();
    bytes.extend_from_slice(&pixels);
    std::fs::write(path, bytes).map_err(|error| format!("{}: {error}", path.display()))
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().collect();
    let mut input_path: Option<String> = None;
    let mut output_path: Option<String> = None;
    let mut render_dir: Option<&Path> = None;
    let mut i = 1usize;
    while i < args.len() {
        match args[i].as_str() {
            "--render-dir" => {
                render_dir = args.get(i + 1).map(Path::new);
                i += 2;
            }
            "--out" => {
                output_path = args.get(i + 1).cloned();
                i += 2;
            }
            other if input_path.is_none() => {
                input_path = Some(other.to_string());
                i += 1;
            }
            other if output_path.is_none() => {
                output_path = Some(other.to_string());
                i += 1;
            }
            _ => i += 1,
        }
    }
    let mut input_text = String::new();
    if let Some(path) = input_path {
        input_text = std::fs::read_to_string(&path).map_err(|error| format!("{path}: {error}"))?;
    } else {
        std::io::stdin()
            .read_to_string(&mut input_text)
            .map_err(|error| format!("stdin: {error}"))?;
    }
    let input: ChartInput =
        serde_json::from_str(&input_text).map_err(|error| format!("chart probe input: {error}"))?;
    let mut rows = Vec::new();
    for world in &input.worlds {
        let field = SupportSplatField::from_chart(&world.chart)
            .map_err(|error| format!("{}: {error:?}", world.name))?;
        let lattice = field.infer_lattice();
        for view in &world.views {
            let evaluation = match evaluate_support_splat_raycast(
                &world.chart.points,
                &world.chart.normals,
                world.chart.splat_radius,
                view.ray_origin,
                &view.directions,
                &view.observed_depths,
                &view.baseline_depths,
                &view.observed_normals,
                view.grid,
            ) {
                Ok(evaluation) => evaluation,
                Err(rheo_holomovement::TangentRefusal::EmptyHoldout) => {
                    rows.push(serde_json::json!({
                        "name": format!("{}/{}", world.name, view.name),
                        "refused": "EmptyHoldout",
                    }));
                    continue;
                }
                Err(error) => {
                    return Err(format!("{}/{}: {error:?}", world.name, view.name));
                }
            };
            if let Some(dir) = render_dir {
                std::fs::create_dir_all(dir).map_err(|error| format!("{}: {error}", dir.display()))?;
                let predicted: Vec<Option<f64>> = view
                    .directions
                    .iter()
                    .map(|direction| field.raycast(view.ray_origin, *direction))
                    .collect();
                let name = format!("{}_{}.ppm", world.name.replace('/', "_"), view.name);
                write_panel_ppm(
                    &dir.join(name),
                    &view.observed_depths,
                    &predicted,
                    &view.baseline_depths,
                    view.grid,
                )?;
            }
            rows.push(serde_json::json!({
                "name": format!("{}/{}", world.name, view.name),
                "evaluation": evaluation,
                "lattice": lattice,
            }));
        }
    }
    let text = serde_json::to_string_pretty(&serde_json::json!({
        "schema": "rheo-support-splat-chart-probe/1",
        "rows": rows,
    }))
    .map_err(|error| format!("chart probe output: {error}"))?;
    if let Some(path) = output_path {
        std::fs::write(&path, format!("{text}\n")).map_err(|error| format!("{path}: {error}"))?;
    } else {
        std::io::stdout()
            .write_all(format!("{text}\n").as_bytes())
            .map_err(|error| format!("stdout: {error}"))?;
    }
    Ok(())
}
