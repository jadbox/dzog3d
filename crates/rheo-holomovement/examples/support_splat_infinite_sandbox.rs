//! Synthetic E4a structural extension sandbox: observed support splats cover
//! a 2x2 patch of an infinite periodic hall (floor, ceiling, walls every cell);
//! infer the lattice from the chart and stream coherent cells around players at
//! remote lattice coordinates. Controls: no extension, wrong lattice, shuffled
//! normals.

use rheo_holomovement::{
    SupportSplatChart, SupportSplatField, SupportSplatLattice, SupportSplatLatticeHit,
};

const CELL: f64 = 4.0;
const SPACING: f64 = 0.1;
const RADIUS: f64 = 0.22;
const CEILING: f64 = 3.0;
const WINDOW_RADIUS: i32 = 2;

fn add_plane_grid(points: &mut Vec<[f64; 3]>, normals: &mut Vec<[f64; 3]>) {
    let steps = (2.0 * CELL / SPACING).round() as usize;
    for iz in 0..=steps {
        for ix in 0..=steps {
            let x = ix as f64 * SPACING;
            let z = iz as f64 * SPACING;
            points.push([x, 0.0, z]);
            normals.push([0.0, 1.0, 0.0]);
            points.push([x, CEILING, z]);
            normals.push([0.0, -1.0, 0.0]);
        }
    }
}

fn add_walls(points: &mut Vec<[f64; 3]>, normals: &mut Vec<[f64; 3]>) {
    let height_steps = (CEILING / SPACING).round() as usize;
    let span_steps = (2.0 * CELL / SPACING).round() as usize;
    for wall in 0..4 {
        let fixed = CELL * 0.5 + CELL * (wall / 2) as f64;
        let normal_axis = wall % 2;
        for iy in 0..=height_steps {
            let y = iy as f64 * SPACING;
            for is in 0..=span_steps {
                let along = is as f64 * SPACING;
                if normal_axis == 0 {
                    points.push([fixed, y, along]);
                    normals.push([1.0, 0.0, 0.0]);
                    points.push([fixed, y, along]);
                    normals.push([-1.0, 0.0, 0.0]);
                } else {
                    points.push([along, y, fixed]);
                    normals.push([0.0, 0.0, 1.0]);
                    points.push([along, y, fixed]);
                    normals.push([0.0, 0.0, -1.0]);
                }
            }
        }
    }
}

fn truth_depth(origin: [f64; 3], direction: [f64; 3]) -> Option<f64> {
    let mut best: Option<f64> = None;
    let mut consider = |t: f64| {
        if t > 0.05 && best.is_none_or(|current| t < current) {
            best = Some(t);
        }
    };
    if direction[1] < -1.0e-9 {
        consider((0.0 - origin[1]) / direction[1]);
    }
    if direction[1] > 1.0e-9 {
        consider((CEILING - origin[1]) / direction[1]);
    }
    let base_x = ((origin[0] - CELL * 0.5) / CELL).round() as i32;
    let base_z = ((origin[2] - CELL * 0.5) / CELL).round() as i32;
    for di in -WINDOW_RADIUS..=WINDOW_RADIUS + 1 {
        if direction[0].abs() > 1.0e-9 {
            let wall_x = CELL * (base_x + di) as f64 + CELL * 0.5;
            let t = (wall_x - origin[0]) / direction[0];
            let hit_y = origin[1] + t * direction[1];
            if t > 0.05 && hit_y >= 0.0 && hit_y <= CEILING {
                consider(t);
            }
        }
        if direction[2].abs() > 1.0e-9 {
            let wall_z = CELL * (base_z + di) as f64 + CELL * 0.5;
            let t = (wall_z - origin[2]) / direction[2];
            let hit_y = origin[1] + t * direction[1];
            if t > 0.05 && hit_y >= 0.0 && hit_y <= CEILING {
                consider(t);
            }
        }
    }
    best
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

fn players() -> Vec<([i32; 2], [f64; 3])> {
    vec![
        ([0, 0], [0.75, 1.25, 0.75]),
        ([5, 3], [CELL * 5.0 + 0.75, 1.25, CELL * 3.0 + 0.75]),
        ([-4, 2], [CELL * -4.0 + 0.75, 1.25, CELL * 2.0 + 0.75]),
        ([8, -6], [CELL * 8.0 + 0.75, 1.25, CELL * -6.0 + 0.75]),
    ]
}

fn main() -> Result<(), String> {
    let mut points = Vec::new();
    let mut normals = Vec::new();
    add_plane_grid(&mut points, &mut normals);
    add_walls(&mut points, &mut normals);
    let chart = SupportSplatChart {
        rank: 3,
        fit_views: 4,
        splat_radius: RADIUS,
        points,
        normals,
    };
    let field = SupportSplatField::from_chart_if_structured(&chart, 0.15)
        .map_err(|e| format!("{e:?}"))?
        .ok_or("structured gate refused periodic hall")?;
    let lattice = field.infer_lattice().ok_or("no structural lattice inferred")?;
    if lattice.vectors.len() != 2 {
        return Err(format!("expected 2 lattice vectors, got {:?}", lattice.vectors));
    }
    let mut lengths: Vec<f64> = lattice
        .vectors
        .iter()
        .map(|v| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt())
        .collect();
    lengths.sort_by(f64::total_cmp);
    let orthogonal = (lattice.vectors[0][0] * lattice.vectors[1][0]
        + lattice.vectors[0][1] * lattice.vectors[1][1]
        + lattice.vectors[0][2] * lattice.vectors[1][2])
        .abs();
    if (lengths[0] - CELL).abs() > 1.0e-6
        || (lengths[1] - CELL).abs() > 1.0e-6
        || orthogonal > 1.0e-6
    {
        return Err(format!("wrong lattice {:?}", lattice.vectors));
    }

    let wrong = SupportSplatLattice {
        vectors: lattice
            .vectors
            .iter()
            .map(|v| [v[0] * 0.5, v[1] * 0.5, v[2] * 0.5])
            .collect(),
        support: lattice.support,
    };
    let mut shuffled = field.clone();
    shuffled.normals.rotate_left(field.normals.len() / 2);
    let shuffled_lattice = shuffled.infer_lattice();

    let directions = rays();
    let mut total_rays = 0usize;
    let mut hits = 0usize;
    let mut errors = Vec::new();
    let mut baseline_far_hits = 0usize;
    let mut horizon_expected = 0usize;
    let mut horizon_correct = 0usize;
    let mut observed_hits = 0usize;
    let mut inferred_hits = 0usize;
    let mut far_observed = 0usize;
    let mut wrong_bad = 0usize;
    let mut shuffled_bad = 0usize;
    for (cell_index, origin) in players() {
        let far = cell_index != [0, 0];
        for &direction in &directions {
            total_rays += 1;
            let truth = truth_depth(origin, direction);
            let candidate: Option<SupportSplatLatticeHit> =
                field.raycast_lattice_hit(origin, direction, &lattice, WINDOW_RADIUS);
            match (truth, candidate) {
                (Some(expected), Some(hit)) => {
                    hits += 1;
                    errors.push(hit.depth - expected);
                    if hit.observed {
                        observed_hits += 1;
                        if far {
                            far_observed += 1;
                        }
                    } else {
                        inferred_hits += 1;
                    }
                }
                (None, None) => {
                    horizon_expected += 1;
                    horizon_correct += 1;
                }
                _ => {}
            }
            if far && field.raycast_hit(origin, direction).is_some() {
                baseline_far_hits += 1;
            }
            let wrong_hit = field.raycast_lattice_hit(origin, direction, &wrong, WINDOW_RADIUS);
            match (truth, wrong_hit) {
                (Some(expected), Some(hit)) if (hit.depth - expected).abs() <= 1.0e-6 => {}
                (None, None) => {}
                _ => wrong_bad += 1,
            }
            if let Some(ref lattice_shuffled) = shuffled_lattice {
                let shuffled_hit = shuffled.raycast_lattice_hit(
                    origin,
                    direction,
                    lattice_shuffled,
                    WINDOW_RADIUS,
                );
                match (truth, shuffled_hit) {
                    (Some(expected), Some(hit)) if (hit.depth - expected).abs() <= 1.0e-6 => {}
                    (None, None) => {}
                    _ => shuffled_bad += 1,
                }
            } else {
                shuffled_bad += 1;
            }
        }
    }
    let candidate_rmse =
        (errors.iter().map(|e| e * e).sum::<f64>() / errors.len().max(1) as f64).sqrt();
    let candidate_max = errors.iter().map(|e| e.abs()).fold(0.0_f64, f64::max);
    let coverage = hits as f64 / total_rays.max(1) as f64;
    let pass = coverage >= 0.95
        && candidate_rmse <= 1.0e-6
        && candidate_max <= 1.0e-5
        && horizon_expected == horizon_correct
        && baseline_far_hits * 10 < hits
        && lattice.support >= 0.25
        && observed_hits > 0
        && inferred_hits > 0
        && far_observed == 0
        && wrong_bad > 0
        && shuffled_bad > 0;
    println!(
        "{}",
        serde_json::to_string_pretty(&serde_json::json!({
            "schema": "rheo-support-splat-infinite-sandbox/1",
            "pass": pass,
            "lattice": {
                "vectors": lattice.vectors,
                "support": lattice.support,
                "length_0": lengths[0],
                "length_1": lengths[1],
                "orthogonality": orthogonal,
            },
            "rays": total_rays,
            "hits": hits,
            "coverage": coverage,
            "candidate_rmse": candidate_rmse,
            "candidate_max_error": candidate_max,
            "baseline_hits": baseline_far_hits,
            "horizon_expected": horizon_expected,
            "horizon_correct": horizon_correct,
            "observed_hits": observed_hits,
            "inferred_hits": inferred_hits,
            "far_observed_hits": far_observed,
            "wrong_lattice_bad": wrong_bad,
            "shuffled_normals_bad": shuffled_bad,
            "shuffled_lattice_none": shuffled_lattice.is_none(),
        }))
        .map_err(|e| e.to_string())?
    );
    if !pass {
        return Err("support splat infinite sandbox failed".into());
    }
    Ok(())
}
