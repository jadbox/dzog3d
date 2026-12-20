//! Synthetic E3j projection sandbox: a bounded support-splat room with a
//! front occluder and back plane, camera ray projection, visibility ordering,
//! horizon refusal and shuffled-normal control.

use rheo_holomovement::{SupportSplatChart, SupportSplatField};

fn expected_depth(direction: [f64; 3]) -> Option<f64> {
    if direction[2] <= 1.0e-9 || direction[1].abs() > 1.0e-9 {
        return None;
    }
    let dx = direction[0].abs();
    if dx <= 0.43 {
        Some(1.5)
    } else if dx <= 0.72 {
        Some(3.0)
    } else {
        None
    }
}

fn main() -> Result<(), String> {
    let mut points = Vec::new();
    let mut normals = Vec::new();
    for iy in 0..41 {
        for ix in 0..41 {
            points.push([-2.0 + ix as f64 * 0.1, -2.0 + iy as f64 * 0.1, 3.0]);
            normals.push([0.0, 0.0, 1.0]);
        }
    }
    for iy in 0..21 {
        for ix in 0..21 {
            points.push([-0.5 + ix as f64 * 0.05, -0.5 + iy as f64 * 0.05, 1.5]);
            normals.push([0.0, 0.0, 1.0]);
        }
    }
    let chart = SupportSplatChart {
        rank: 3,
        fit_views: 1,
        splat_radius: 0.16,
        points,
        normals,
    };
    let field = SupportSplatField::from_chart(&chart).map_err(|e| format!("{e:?}"))?;
    let mut shuffled_chart = chart.clone();
    for normal in &mut shuffled_chart.normals {
        *normal = [1.0, 0.0, 0.0];
    }
    let shuffled = SupportSplatField::from_chart(&shuffled_chart).map_err(|e| format!("{e:?}"))?;
    let mut directions = Vec::new();
    for ix in 0..=32 {
        let x = -0.8 + ix as f64 * 0.05;
        directions.push([x, 0.0, 1.0]);
    }
    let origin = [0.0, 0.0, 0.0];
    let predicted = field.project_depth(origin, &directions);
    let shuf = shuffled.project_depth(origin, &directions);
    let truth: Vec<Option<f64>> = directions.iter().map(|d| expected_depth(*d)).collect();
    let mut hits = 0usize;
    let mut cand_sq = 0.0;
    let mut shuf_sq = 0.0;
    let mut base_sq = 0.0;
    let mut correct_horizons = 0usize;
    let mut expected_horizons = 0usize;
    for i in 0..directions.len() {
        match truth[i] {
            Some(t) => {
                if let Some(p) = predicted[i] {
                    hits += 1;
                    cand_sq += (p - t) * (p - t);
                    base_sq += (3.0 - t) * (3.0 - t);
                }
                let s = shuf[i].unwrap_or(3.0);
                shuf_sq += (s - t) * (s - t);
            }
            None => {
                expected_horizons += 1;
                if predicted[i].is_none() {
                    correct_horizons += 1;
                }
            }
        }
    }
    let rays = directions.len();
    let candidate_mae = (cand_sq / hits.max(1) as f64).sqrt();
    let persistence_mae = (base_sq / hits.max(1) as f64).sqrt();
    let shuffled_mae = (shuf_sq / hits.max(1) as f64).sqrt();
    // Visibility/occluder: center ray sees front at 1.5, outer sees back at 3.
    let center = directions.iter().position(|d| d[0].abs() < 1e-9).unwrap_or(0);
    let outer = directions.iter().position(|d| (d[0] - 0.5).abs() < 1e-9).unwrap_or(0);
    let center_depth = predicted[center];
    let outer_depth = predicted[outer];
    let pass = hits == directions.len() - expected_horizons
        && correct_horizons == expected_horizons
        && candidate_mae < 1.0e-6
        && candidate_mae < persistence_mae
        && candidate_mae < shuffled_mae
        && center_depth.map_or(false, |d| (d - 1.5).abs() < 1e-6)
        && outer_depth.map_or(false, |d| (d - 3.0).abs() < 1e-6);
    let output = serde_json::json!({
        "schema": "rheo-support-splat-projection-sandbox/1",
        "rays": rays,
        "hits": hits,
        "expected_horizons": expected_horizons,
        "correct_horizons": correct_horizons,
        "candidate_rmse": candidate_mae,
        "persistence_rmse": persistence_mae,
        "shuffled_normal_rmse": shuffled_mae,
        "center_depth": center_depth,
        "outer_depth": outer_depth,
        "pass": pass,
    });
    println!("{}", serde_json::to_string_pretty(&output).map_err(|e| e.to_string())?);
    if !pass { return Err("splat projection sandbox failed controls".into()); }
    Ok(())
}
