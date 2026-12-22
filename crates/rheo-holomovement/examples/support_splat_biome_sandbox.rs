//! Synthetic E4b heterogeneous biome streaming sandbox: three contact-linked
//! room themes (heights 2.0/3.0/4.0) tile one shared lattice; stream themed
//! support cells around remote player coordinates and verify exact depths,
//! provenance and wrong-theme controls.

use rheo_holomovement::{
    SupportSplatBiomeHit, SupportSplatChart, SupportSplatField, SupportSplatLattice,
    raycast_support_biome_hit,
};

const CELL: f64 = 4.0;
const SPACING: f64 = 0.1;
const RADIUS: f64 = 0.2;
const HEIGHTS: [f64; 3] = [2.0, 3.0, 4.0];
const WINDOW_RADIUS: i32 = 0;

fn theme_chart(height: f64) -> Result<SupportSplatField, String> {
    let steps = (CELL / SPACING).round() as usize;
    let height_steps = (height / SPACING).round() as usize;
    let mut points = Vec::new();
    let mut normals = Vec::new();
    for iz in 0..=steps {
        for ix in 0..=steps {
            let x = ix as f64 * SPACING;
            let z = iz as f64 * SPACING;
            points.push([x, 0.0, z]);
            normals.push([0.0, 1.0, 0.0]);
            points.push([x, height, z]);
            normals.push([0.0, -1.0, 0.0]);
        }
    }
    for iy in 0..=height_steps {
        let y = iy as f64 * SPACING;
        for is in 0..=steps {
            let along = is as f64 * SPACING;
            points.push([0.0, y, along]);
            normals.push([1.0, 0.0, 0.0]);
            points.push([CELL, y, along]);
            normals.push([-1.0, 0.0, 0.0]);
            points.push([along, y, 0.0]);
            normals.push([0.0, 0.0, 1.0]);
            points.push([along, y, CELL]);
            normals.push([0.0, 0.0, -1.0]);
        }
    }
    let chart = SupportSplatChart {
        rank: 3,
        fit_views: 1,
        splat_radius: RADIUS,
        points,
        normals,
    };
    SupportSplatField::from_chart_if_structured(&chart, 0.15)
        .map_err(|e| format!("{e:?}"))?
        .ok_or_else(|| "structured gate refused theme box".into())
}

fn theme_at(cell: [i32; 3]) -> usize {
    let phase = (cell[0] * 3 + cell[1] * 5).rem_euclid(4);
    match phase {
        0 => 0,
        1 | 3 => 1,
        _ => 2,
    }
}

fn box_depth(origin: [f64; 3], direction: [f64; 3], height: f64) -> Option<f64> {
    let mut best = f64::INFINITY;
    let mut consider = |t: f64| {
        if t > 0.05 && t < best {
            best = t;
        }
    };
    if direction[0] > 1.0e-9 {
        consider((CELL - origin[0]) / direction[0]);
    } else if direction[0] < -1.0e-9 {
        consider((0.0 - origin[0]) / direction[0]);
    }
    if direction[1] > 1.0e-9 {
        consider((height - origin[1]) / direction[1]);
    } else if direction[1] < -1.0e-9 {
        consider((0.0 - origin[1]) / direction[1]);
    }
    if direction[2] > 1.0e-9 {
        consider((CELL - origin[2]) / direction[2]);
    } else if direction[2] < -1.0e-9 {
        consider((0.0 - origin[2]) / direction[2]);
    }
    best.is_finite().then_some(best)
}

fn rays() -> Vec<[f64; 3]> {
    let mut out = Vec::new();
    for iy in 0..=4 {
        let pitch = -0.4 + iy as f64 * 0.2;
        for ix in 0..12 {
            let yaw = 0.31 + ix as f64 * std::f64::consts::TAU / 12.0;
            out.push([
                yaw.sin() * pitch.cos(),
                pitch.sin(),
                yaw.cos() * pitch.cos(),
            ]);
        }
    }
    out
}

fn main() -> Result<(), String> {
    let themes: Vec<SupportSplatField> = HEIGHTS
        .iter()
        .map(|height| theme_chart(*height))
        .collect::<Result<Vec<_>, _>>()?;
    let lattice = SupportSplatLattice {
        vectors: vec![[CELL, 0.0, 0.0], [0.0, 0.0, CELL]],
        support: 1.0,
    };
    let players = [
        [0, 0],
        [5, 3],
        [-4, 2],
        [8, -6],
        [1, 2],
        [-3, -5],
    ];
    let directions = rays();
    let mut total_rays = 0usize;
    let mut hits = 0usize;
    let mut errors = Vec::new();
    let mut observed_hits = 0usize;
    let mut inferred_hits = 0usize;
    let mut far_observed = 0usize;
    let mut baseline_far_hits = 0usize;
    let mut candidate_theme_mismatch = 0usize;
    let mut wrong_theme_control_bad = 0usize;
    let mut themes_seen = vec![false; themes.len()];
    for cell in players {
        let origin = [
            CELL * cell[0] as f64 + 0.75,
            1.25,
            CELL * cell[1] as f64 + 0.75,
        ];
        let local = [0.75, 1.25, 0.75];
        let expected_theme = theme_at([cell[0], cell[1], 0]);
        let expected_height = HEIGHTS[expected_theme];
        let far = cell != [0, 0];
        for &direction in &directions {
            total_rays += 1;
            let truth = box_depth(local, direction, expected_height);
            let candidate: Option<SupportSplatBiomeHit> = raycast_support_biome_hit(
                &themes,
                &lattice,
                theme_at,
                origin,
                direction,
                WINDOW_RADIUS,
            );
            match (truth, candidate) {
                (Some(expected), Some(hit)) => {
                    hits += 1;
                    errors.push(hit.depth - expected);
                    themes_seen[hit.theme] = true;
                    if hit.observed {
                        observed_hits += 1;
                        if far {
                            far_observed += 1;
                        }
                    } else {
                        inferred_hits += 1;
                    }
                    if hit.theme != expected_theme {
                        candidate_theme_mismatch += 1;
                    }
                }
                _ => {
                    candidate_theme_mismatch += 1;
                }
            }
            let wrong = raycast_support_biome_hit(
                &themes,
                &lattice,
                |_| 0usize,
                origin,
                direction,
                WINDOW_RADIUS,
            );
            match (truth, wrong) {
                (Some(expected), Some(hit))
                    if hit.theme == expected_theme && (hit.depth - expected).abs() <= 1.0e-6 => {}
                (None, None) => {}
                _ => wrong_theme_control_bad += 1,
            }
            if far && themes[0].raycast_hit(origin, direction).is_some() {
                baseline_far_hits += 1;
            }
        }
    }
    let rmse = (errors.iter().map(|e| e * e).sum::<f64>() / errors.len().max(1) as f64).sqrt();
    let max_error = errors.iter().map(|e| e.abs()).fold(0.0_f64, f64::max);
    let coverage = hits as f64 / total_rays.max(1) as f64;
    let pass = coverage >= 0.95
        && rmse <= 1.0e-6
        && max_error <= 1.0e-5
        && observed_hits > 0
        && inferred_hits > 0
        && far_observed == 0
        && themes_seen.iter().all(|seen| *seen)
        && candidate_theme_mismatch == 0
        && wrong_theme_control_bad > 0
        && baseline_far_hits * 10 < hits;
    println!(
        "{}",
        serde_json::to_string_pretty(&serde_json::json!({
            "schema": "rheo-support-splat-biome-sandbox/1",
            "pass": pass,
            "themes": HEIGHTS.len(),
            "rays": total_rays,
            "hits": hits,
            "coverage": coverage,
            "candidate_rmse": rmse,
            "candidate_max_error": max_error,
            "observed_hits": observed_hits,
            "inferred_hits": inferred_hits,
            "far_observed_hits": far_observed,
            "themes_seen": themes_seen.iter().filter(|seen| **seen).count(),
            "candidate_theme_mismatch": candidate_theme_mismatch,
            "wrong_theme_control_bad": wrong_theme_control_bad,
            "baseline_far_hits": baseline_far_hits,
        }))
        .map_err(|e| e.to_string())?
    );
    if !pass {
        return Err("support splat biome sandbox failed".into());
    }
    Ok(())
}
