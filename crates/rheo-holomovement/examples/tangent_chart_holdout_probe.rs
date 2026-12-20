//! Phase E3 probe: depth-supported local tangent chart extraction and
//! cross-view holdout transfer.

use std::io::{Read, Write};

use rheo_holomovement::{
    TangentChart, TangentRefusal, evaluate_tangent_chart_transfer, evaluate_tangent_holdout,
    fit_tangent_chart,
};
use serde::Deserialize;

#[derive(Clone, Debug, Deserialize)]
struct ViewInput {
    split: String,
    width: usize,
    height: usize,
    points: Vec<Option<[f64; 3]>>,
    depth: Vec<Option<f64>>,
}

#[derive(Clone, Debug, Deserialize)]
struct CaseInput {
    name: String,
    max_planarity: Vec<f64>,
    support_scale: f64,
    depth_jump_limit: f64,
    window_radius: usize,
    min_window_points: usize,
    views: Vec<ViewInput>,
}

#[derive(Clone, Debug, Deserialize)]
struct TangentInput {
    cases: Vec<CaseInput>,
}

fn extract_case(
    case: &CaseInput,
    max_planarity: f64,
) -> Result<serde_json::Value, String> {
    let radius = case.window_radius;
    let window = radius * 2 + 1;
    let mut charts: Vec<TangentChart> = Vec::new();
    let mut fit_points: Vec<[f64; 3]> = Vec::new();
    let mut holdout_points: Vec<[f64; 3]> = Vec::new();
    let mut fit_views = 0usize;
    let mut holdout_views = 0usize;
    let mut fit_windows = 0usize;
    let mut depth_refused = 0usize;
    let mut too_few_refused = 0usize;
    let mut planarity_refused = 0usize;
    let mut degenerate_refused = 0usize;
    let mut invalid_refused = 0usize;
    let mut local_charts = 0usize;
    let mut local_holdout_points = 0usize;
    let mut local_candidate_sq = 0.0f64;
    let mut local_persistence_sq = 0.0f64;
    let mut local_axis_sq = 0.0f64;
    let mut local_improved_persistence_windows = 0usize;
    let mut local_improved_axis_windows = 0usize;
    let mut local_improved_both_windows = 0usize;

    for view in &case.views {
        let expected = view.width * view.height;
        if view.points.len() != expected || view.depth.len() != expected {
            return Err(format!(
                "{}: view shape {}x{} mismatch points {} depth {}",
                case.name,
                view.width,
                view.height,
                view.points.len(),
                view.depth.len()
            ));
        }
        let fit = view.split == "fit";
        let holdout = view.split == "holdout";
        if !fit && !holdout {
            return Err(format!("{}: unknown split {}", case.name, view.split));
        }
        if fit {
            fit_views += 1;
            for point in view.points.iter().flatten() {
                fit_points.push(*point);
            }
        } else {
            holdout_views += 1;
            for point in view.points.iter().flatten() {
                holdout_points.push(*point);
            }
        }
        if !fit {
            continue;
        }
        if view.width < window || view.height < window {
            return Err(format!("{}: view smaller than extraction window", case.name));
        }
        for cy in radius..(view.height - radius) {
            for cx in radius..(view.width - radius) {
                fit_windows += 1;
                let index = |x: usize, y: usize| y * view.width + x;
                let center_index = index(cx, cy);
                if view.points[center_index].is_none() || view.depth[center_index].is_none() {
                    too_few_refused += 1;
                    continue;
                }
                let mut window_points = Vec::with_capacity(window * window);
                let mut window_depths: Vec<Option<f64>> = Vec::with_capacity(window * window);
                for y in (cy - radius)..=(cy + radius) {
                    for x in (cx - radius)..=(cx + radius) {
                        let cell = index(x, y);
                        if let Some(point) = view.points[cell] {
                            window_points.push(point);
                        }
                        window_depths.push(view.depth[cell]);
                    }
                }
                if window_points.len() < case.min_window_points {
                    too_few_refused += 1;
                    continue;
                }
                let mut discontinuous = false;
                for y in 0..window {
                    for x in 0..window {
                        let cell = y * window + x;
                        let Some(left) = window_depths[cell] else {
                            continue;
                        };
                        if x + 1 < window {
                            if let Some(right) = window_depths[cell + 1] {
                                let low = left.min(right).max(1.0e-6);
                                if (left - right).abs() / low > case.depth_jump_limit {
                                    discontinuous = true;
                                    break;
                                }
                            }
                        }
                        if y + 1 < window {
                            if let Some(down) = window_depths[cell + window] {
                                let low = left.min(down).max(1.0e-6);
                                if (left - down).abs() / low > case.depth_jump_limit {
                                    discontinuous = true;
                                    break;
                                }
                            }
                        }
                    }
                    if discontinuous {
                        break;
                    }
                }
                if discontinuous {
                    depth_refused += 1;
                    continue;
                }
                // Local holdout: outer ring fits, inner 3x3 is predicted.
                if radius >= 2 {
                    let mut ring_fit = Vec::new();
                    let mut inner = Vec::new();
                    for wy in 0..window {
                        for wx in 0..window {
                            let cell = index(cx - radius + wx, cy - radius + wy);
                            if let Some(point) = view.points[cell] {
                                let from_center =
                                    (wx as isize - radius as isize).abs().max(
                                        (wy as isize - radius as isize).abs(),
                                    );
                                if from_center <= 1 {
                                    inner.push(point);
                                } else {
                                    ring_fit.push(point);
                                }
                            }
                        }
                    }
                    if ring_fit.len() >= case.min_window_points && !inner.is_empty() {
                        match evaluate_tangent_holdout(&ring_fit, &inner, max_planarity) {
                            Ok(evaluation) => {
                                local_charts += 1;
                                let points = evaluation.holdout_points;
                                local_holdout_points += points;
                                let n = points as f64;
                                local_candidate_sq +=
                                    evaluation.holdout_plane_rms * evaluation.holdout_plane_rms * n;
                                local_persistence_sq +=
                                    evaluation.persistence_rms * evaluation.persistence_rms * n;
                                local_axis_sq +=
                                    evaluation.axis_control_rms * evaluation.axis_control_rms * n;
                                local_improved_persistence_windows +=
                                    usize::from(evaluation.improved_persistence);
                                local_improved_axis_windows +=
                                    usize::from(evaluation.improved_axis_control);
                                local_improved_both_windows += usize::from(
                                    evaluation.improved_persistence
                                        && evaluation.improved_axis_control,
                                );
                            }
                            Err(_) => {
                                planarity_refused += 1;
                            }
                        }
                    }
                }
                match fit_tangent_chart(&window_points, max_planarity) {
                    Ok(chart) => charts.push(chart),
                    Err(TangentRefusal::TooFewPoints { .. }) => too_few_refused += 1,
                    Err(TangentRefusal::NonPlanar { .. }) => planarity_refused += 1,
                    Err(TangentRefusal::DegenerateCloud) => degenerate_refused += 1,
                    Err(TangentRefusal::NonFiniteValue) => invalid_refused += 1,
                    Err(TangentRefusal::InvalidConfig(_)) => invalid_refused += 1,
                    Err(TangentRefusal::EmptyHoldout) => invalid_refused += 1,
                }
            }
        }
    }
    let transfer = if charts.is_empty() || fit_points.is_empty() || holdout_points.is_empty() {
        None
    } else {
        match evaluate_tangent_chart_transfer(
            &charts,
            &fit_points,
            &holdout_points,
            case.support_scale,
        ) {
            Ok(evaluation) => Some(evaluation),
            Err(TangentRefusal::EmptyHoldout) => None,
            Err(error) => return Err(format!("{}: transfer: {error:?}", case.name)),
        }
    };
    let mean_planarity = if charts.is_empty() {
        0.0
    } else {
        charts.iter().map(|chart| chart.planarity).sum::<f64>() / charts.len() as f64
    };
    let mean_residual = if charts.is_empty() {
        0.0
    } else {
        charts.iter().map(|chart| chart.residual_rms).sum::<f64>() / charts.len() as f64
    };
    let local_count = local_holdout_points.max(1) as f64;
    let local = serde_json::json!({
        "windows": local_charts,
        "holdout_points": local_holdout_points,
        "candidate_plane_rms": (local_candidate_sq / local_count).sqrt(),
        "persistence_rms": (local_persistence_sq / local_count).sqrt(),
        "axis_plane_rms": (local_axis_sq / local_count).sqrt(),
        "improved_persistence_windows": local_improved_persistence_windows,
        "improved_axis_windows": local_improved_axis_windows,
        "improved_both_windows": local_improved_both_windows,
    });
    Ok(serde_json::json!({
        "name": case.name,
        "max_planarity": max_planarity,
        "fit_views": fit_views,
        "holdout_views": holdout_views,
        "fit_view_points": fit_points.len(),
        "holdout_view_points": holdout_points.len(),
        "fit_windows": fit_windows,
        "depth_refused": depth_refused,
        "too_few_refused": too_few_refused,
        "planarity_refused": planarity_refused,
        "degenerate_refused": degenerate_refused,
        "invalid_refused": invalid_refused,
        "charts": charts.len(),
        "mean_chart_planarity": mean_planarity,
        "mean_chart_residual_rms": mean_residual,
        "local_holdout": local,
        "transfer": transfer,
    }))
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().collect();
    let mut input_text = String::new();
    if let Some(path) = args.get(1) {
        input_text = std::fs::read_to_string(path).map_err(|error| format!("{path}: {error}"))?;
    } else {
        std::io::stdin()
            .read_to_string(&mut input_text)
            .map_err(|error| format!("stdin: {error}"))?;
    }
    let input: TangentInput =
        serde_json::from_str(&input_text).map_err(|error| format!("tangent probe input: {error}"))?;
    let mut rows = Vec::new();
    for case in &input.cases {
        for &max_planarity in &case.max_planarity {
            rows.push(extract_case(case, max_planarity)?);
        }
    }
    let text = serde_json::to_string_pretty(&serde_json::json!({
        "schema": "rheo-tangent-chart-probe/1",
        "rows": rows,
    }))
    .map_err(|error| format!("tangent probe output: {error}"))?;
    if let Some(path) = args.get(2) {
        std::fs::write(path, format!("{text}\n")).map_err(|error| format!("{path}: {error}"))?;
    } else {
        std::io::stdout()
            .write_all(format!("{text}\n").as_bytes())
            .map_err(|error| format!("stdout: {error}"))?;
    }
    Ok(())
}
