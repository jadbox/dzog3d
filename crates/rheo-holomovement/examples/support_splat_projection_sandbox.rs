//! Synthetic E3j projection sandbox: a bounded support-splat room with a
//! front occluder and back plane, camera ray projection, visibility ordering,
//! horizon refusal and shuffled-normal control.

use rheo_holomovement::{SupportSplatChart, SupportSplatField};

fn expected_depth(origin: [f64; 3], direction: [f64; 3]) -> Option<f64> {
    if direction[2] <= 1.0e-9 || direction[1].abs() > 1.0e-9 {
        return None;
    }
    let t_front = 1.5 / direction[2];
    let x_front = origin[0] + t_front * direction[0];
    if x_front.abs() <= 0.66 {
        return Some(t_front);
    }
    let t_back = 3.0 / direction[2];
    let x_back = origin[0] + t_back * direction[0];
    if x_back.abs() <= 2.16 {
        Some(t_back)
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
    for iz in 0..31 {
        for iy in 0..41 {
            points.push([6.0, 5.0 + iy as f64 * 0.1, iz as f64 * 0.1]);
            normals.push([1.0, 0.0, 0.0]);
        }
    }
    let chart = SupportSplatChart {
        rank: 3,
        fit_views: 1,
        splat_radius: 0.16,
        points,
        normals,
    };
    let field = SupportSplatField::from_chart_if_structured(&chart, 0.15)
        .map_err(|e| format!("{e:?}"))?
        .ok_or("structured support gate refused room")?;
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
    let truth: Vec<Option<f64>> = directions.iter().map(|d| expected_depth(origin, *d)).collect();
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
    // Free-roam lateral camera sweep: compare against previous-frame persistence.
    let mut sweep_frames = 0usize;
    let mut sweep_hits = 0usize;
    let mut sweep_cand_sq = 0.0;
    let mut sweep_pers_sq = 0.0;
    let mut sweep_shuf_sq = 0.0;
    let mut sweep_expected_horizons = 0usize;
    let mut sweep_correct_horizons = 0usize;
    let mut sweep_edge_inter = 0usize;
    let mut sweep_edge_union = 0usize;
    let mut sweep_base_edge_inter = 0usize;
    let mut sweep_base_edge_union = 0usize;
    for frame in 0..24usize {
        let ox = -0.55 + frame as f64 * 0.05;
        let origin_now = [ox, 0.0, 0.0];
        let origin_prev = [ox - 0.05, 0.0, 0.0];
        let predicted = field.project_depth(origin_now, &directions);
        let shuf = shuffled.project_depth(origin_now, &directions);
        let truth: Vec<Option<f64>> = directions.iter().map(|d| expected_depth(origin_now, *d)).collect();
        let baseline: Vec<Option<f64>> = directions.iter().map(|d| expected_depth(origin_prev, *d)).collect();
        sweep_frames += 1;
        for i in 0..directions.len() {
            match truth[i] {
                Some(t) => {
                    if let Some(p) = predicted[i] {
                        sweep_hits += 1;
                        sweep_cand_sq += (p - t) * (p - t);
                    }
                    if frame > 0 {
                        let b = baseline[i].unwrap_or(3.0);
                        sweep_pers_sq += (b - t) * (b - t);
                    }
                    let s = shuf[i].unwrap_or(3.0);
                    sweep_shuf_sq += (s - t) * (s - t);
                }
                None => {
                    sweep_expected_horizons += 1;
                    if predicted[i].is_none() {
                        sweep_correct_horizons += 1;
                    }
                }
            }
        }
        for i in 0..directions.len() - 1 {
            let (a, b) = (truth[i], truth[i + 1]);
            if let (Some(da), Some(db)) = (a, b) {
                let truth_edge = (da - db).abs() > 0.5;
                let pred_edge = match (predicted[i], predicted[i + 1]) {
                    (Some(pa), Some(pb)) => (pa - pb).abs() > 0.5,
                    _ => false,
                };
                if truth_edge || pred_edge {
                    sweep_edge_union += 1;
                    if truth_edge && pred_edge { sweep_edge_inter += 1; }
                }
                let base_a = baseline[i].unwrap_or(3.0);
                let base_b = baseline[i + 1].unwrap_or(3.0);
                let base_edge = (base_a - base_b).abs() > 0.5;
                if truth_edge || base_edge {
                    sweep_base_edge_union += 1;
                    if truth_edge && base_edge { sweep_base_edge_inter += 1; }
                }
            }
        }
    }
    let sweep_candidate_rmse = (sweep_cand_sq / sweep_hits.max(1) as f64).sqrt();
    let sweep_persistence_rmse = (sweep_pers_sq / sweep_hits.max(1) as f64).sqrt();
    let sweep_shuffled_rmse = (sweep_shuf_sq / sweep_hits.max(1) as f64).sqrt();
    let sweep_edge_iou = sweep_edge_inter as f64 / sweep_edge_union.max(1) as f64;
    let sweep_base_edge_iou = sweep_base_edge_inter as f64 / sweep_base_edge_union.max(1) as f64;
    let sweep_pass = sweep_hits > 0
        && sweep_candidate_rmse < 1.0e-6
        && sweep_candidate_rmse < sweep_persistence_rmse
        && sweep_candidate_rmse < sweep_shuffled_rmse
        && sweep_correct_horizons == sweep_expected_horizons
        && sweep_edge_iou + 1.0e-9 >= sweep_base_edge_iou;
    let flat_chart = SupportSplatChart {
        rank: 3,
        fit_views: 1,
        splat_radius: 0.16,
        points: vec![[0.0, 0.0, 2.0], [0.1, 0.0, 2.0], [0.0, 0.1, 2.0]],
        normals: vec![[0.0, 0.0, 1.0]; 3],
    };
    let flat_refused = SupportSplatField::from_chart_if_structured(&flat_chart, 0.15)
        .map_err(|e| format!("{e:?}"))?
        .is_none();
    let room_spread = field.normal_spread();
    // Multi-angle yaw sweep around the same support field.
    let mut angle_cand_sq = 0.0;
    let mut angle_hits = 0usize;
    let mut angle_expected_horizons = 0usize;
    let mut angle_correct_horizons = 0usize;
    let mut angle_max_rmse = 0.0f64;
    for yaw in [-0.6f64, 0.0, 0.6] {
        let (sy, cy) = yaw.sin_cos();
        let rotated: Vec<[f64; 3]> = directions
            .iter()
            .map(|d| [cy * d[0] + sy * d[2], d[1], -sy * d[0] + cy * d[2]])
            .collect();
        let predicted = field.project_depth(origin, &rotated);
        let truth: Vec<Option<f64>> = rotated.iter().map(|d| expected_depth(origin, *d)).collect();
        let mut local_hits = 0usize;
        let mut local_sq = 0.0;
        for i in 0..rotated.len() {
            match truth[i] {
                Some(t) => {
                    if let Some(p) = predicted[i] {
                        local_hits += 1;
                        local_sq += (p - t) * (p - t);
                    }
                }
                None => {
                    angle_expected_horizons += 1;
                    if predicted[i].is_none() {
                        angle_correct_horizons += 1;
                    }
                }
            }
        }
        angle_hits += local_hits;
        angle_cand_sq += local_sq;
        angle_max_rmse = angle_max_rmse.max((local_sq / local_hits.max(1) as f64).sqrt());
    }
    let angle_rmse = (angle_cand_sq / angle_hits.max(1) as f64).sqrt();
    let angle_pass = angle_max_rmse < 1.0e-6
        && angle_correct_horizons == angle_expected_horizons
        && angle_hits > 0;
    let pass = sweep_pass && angle_pass && hits == directions.len() - expected_horizons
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
        "free_roam_sweep": {
            "frames": sweep_frames,
            "hits": sweep_hits,
            "expected_horizons": sweep_expected_horizons,
            "correct_horizons": sweep_correct_horizons,
            "candidate_rmse": sweep_candidate_rmse,
            "persistence_rmse": sweep_persistence_rmse,
            "shuffled_normal_rmse": sweep_shuffled_rmse,
            "edge_iou": sweep_edge_iou,
            "persistence_edge_iou": sweep_base_edge_iou,
            "pass": sweep_pass,
        },
        "room_normal_spread": room_spread,
        "flat_support_refused": flat_refused,
        "angle_sweep": {
            "yaws": [-0.6, 0.0, 0.6],
            "hits": angle_hits,
            "expected_horizons": angle_expected_horizons,
            "correct_horizons": angle_correct_horizons,
            "rmse": angle_rmse,
            "max_frame_rmse": angle_max_rmse,
            "pass": angle_pass,
        },
        "pass": pass && flat_refused,
    });
    println!("{}", serde_json::to_string_pretty(&output).map_err(|e| e.to_string())?);
    if !pass { return Err("splat projection sandbox failed controls".into()); }
    Ok(())
}
