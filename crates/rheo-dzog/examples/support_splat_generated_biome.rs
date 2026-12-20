//! E4c probe: stream support splats from real unfolded generated biome windows
//! around a moving player path and compare against the generating forms.

use rheo_dzog::holomovement_bridge::{SupportSplatField, support_splat_chart_from_forms};
use rheo_dzog::implicate::ImplicateSeed;
use rheo_dzog::unfoldment::{
    FormSpec, StreamWindow, UnfoldOptions, biome_continuation_report,
};

fn form_depth(forms: &[FormSpec], origin: [f64; 3], direction: [f64; 3]) -> Option<f64> {
    let mut best: Option<f64> = None;
    for form in forms {
        let raw_n = form.normal;
        let len = (raw_n[0] * raw_n[0] + raw_n[1] * raw_n[1] + raw_n[2] * raw_n[2]).sqrt();
        if len <= 1.0e-9 {
            continue;
        }
        let normal = [
            f64::from(raw_n[0]) / f64::from(len),
            f64::from(raw_n[1]) / f64::from(len),
            f64::from(raw_n[2]) / f64::from(len),
        ];
        let denom = normal[0] * direction[0]
            + normal[1] * direction[1]
            + normal[2] * direction[2];
        if denom.abs() <= 1.0e-9 {
            continue;
        }
        let center = [
            f64::from(form.center[0]),
            f64::from(form.center[1]),
            f64::from(form.center[2]),
        ];
        let t = (normal[0] * (center[0] - origin[0])
            + normal[1] * (center[1] - origin[1])
            + normal[2] * (center[2] - origin[2]))
            / denom;
        if !t.is_finite() || t <= 0.05 {
            continue;
        }
        let hit = [
            origin[0] + t * direction[0],
            origin[1] + t * direction[1],
            origin[2] + t * direction[2],
        ];
        let offset = [
            hit[0] - center[0],
            hit[1] - center[1],
            hit[2] - center[2],
        ];
        let u = offset[0] * f64::from(form.tangent_u[0])
            + offset[1] * f64::from(form.tangent_u[1])
            + offset[2] * f64::from(form.tangent_u[2]);
        let v = offset[0] * f64::from(form.tangent_v[0])
            + offset[1] * f64::from(form.tangent_v[1])
            + offset[2] * f64::from(form.tangent_v[2]);
        if u.abs() > f64::from(form.half_extent[0]) + 1.0e-4
            || v.abs() > f64::from(form.half_extent[1]) + 1.0e-4
        {
            continue;
        }
        if best.is_none_or(|current| t < current) {
            best = Some(t);
        }
    }
    best
}

fn form_hit_distance(
    forms: &[FormSpec],
    origin: [f64; 3],
    direction: [f64; 3],
    depth: f64,
) -> f64 {
    let hit = [
        origin[0] + depth * direction[0],
        origin[1] + depth * direction[1],
        origin[2] + depth * direction[2],
    ];
    let mut best = f64::INFINITY;
    for form in forms {
        let raw_n = form.normal;
        let len = (raw_n[0] * raw_n[0] + raw_n[1] * raw_n[1] + raw_n[2] * raw_n[2]).sqrt();
        if len <= 1.0e-9 {
            continue;
        }
        let normal = [
            f64::from(raw_n[0]) / f64::from(len),
            f64::from(raw_n[1]) / f64::from(len),
            f64::from(raw_n[2]) / f64::from(len),
        ];
        let center = [
            f64::from(form.center[0]),
            f64::from(form.center[1]),
            f64::from(form.center[2]),
        ];
        let offset = [
            hit[0] - center[0],
            hit[1] - center[1],
            hit[2] - center[2],
        ];
        let normal_dist =
            offset[0] * normal[0] + offset[1] * normal[1] + offset[2] * normal[2];
        let u = offset[0] * f64::from(form.tangent_u[0])
            + offset[1] * f64::from(form.tangent_u[1])
            + offset[2] * f64::from(form.tangent_u[2]);
        let v = offset[0] * f64::from(form.tangent_v[0])
            + offset[1] * f64::from(form.tangent_v[1])
            + offset[2] * f64::from(form.tangent_v[2]);
        let du = (u.abs() - f64::from(form.half_extent[0])).max(0.0);
        let dv = (v.abs() - f64::from(form.half_extent[1])).max(0.0);
        let distance = (normal_dist * normal_dist + du * du + dv * dv).sqrt();
        best = best.min(distance);
    }
    best
}

fn parse_vec3(value: &str) -> Result<[f32; 3], String> {
    let parts: Vec<&str> = value.split(',').collect();
    if parts.len() != 3 {
        return Err(format!("expected x,y,z got {value:?}"));
    }
    Ok([
        parts[0].parse().map_err(|e| format!("{e}"))?,
        parts[1].parse().map_err(|e| format!("{e}"))?,
        parts[2].parse().map_err(|e| format!("{e}"))?,
    ])
}

fn parse_vec2(value: &str) -> Result<[f32; 2], String> {
    let parts: Vec<&str> = value.split(',').collect();
    if parts.len() != 2 {
        return Err(format!("expected x,z got {value:?}"));
    }
    Ok([
        parts[0].parse().map_err(|e| format!("{e}"))?,
        parts[1].parse().map_err(|e| format!("{e}"))?,
    ])
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().collect();
    let seed_path = args.get(1).ok_or(
        "usage: support_splat_generated_biome <seed> <spacing> --origin x,y,z --axis x,z --period p [--step x,y,z] [--player x,y,z] [--advances n]",
    )?;
    let spacing: f32 = args
        .get(2)
        .map(|value| value.parse::<f32>().map_err(|e| e.to_string()))
        .transpose()?
        .unwrap_or(0.5);
    let mut origin = [0.0f32; 3];
    let mut axis = [1.0f32, 0.0f32];
    let mut period: Option<f32> = None;
    let mut step = [8.0f32, 0.0f32, 0.0f32];
    let mut player: Option<[f32; 3]> = None;
    let mut advances = 4usize;
    let mut periodic_tiling = false;
    let mut index = 3usize;
    while index < args.len() {
        match args[index].as_str() {
            "--origin" => {
                origin = parse_vec3(&args[index + 1])?;
                index += 2;
            }
            "--axis" => {
                axis = parse_vec2(&args[index + 1])?;
                index += 2;
            }
            "--period" => {
                period = Some(args[index + 1].parse().map_err(|e| format!("{e}"))?);
                index += 2;
            }
            "--step" => {
                step = parse_vec3(&args[index + 1])?;
                index += 2;
            }
            "--player" => {
                player = Some(parse_vec3(&args[index + 1])?);
                index += 2;
            }
            "--advances" => {
                advances = args[index + 1].parse().map_err(|e| format!("{e}"))?;
                index += 2;
            }
            "--periodic" => {
                periodic_tiling = true;
                index += 1;
            }
            other => return Err(format!("unknown option {other}")),
        }
    }
    let bytes = std::fs::read(seed_path).map_err(|e| format!("{seed_path}: {e}"))?;
    let seed = ImplicateSeed::decode(&bytes)?;
    let report = biome_continuation_report(&seed, -8, 24)?;
    let options = UnfoldOptions {
        dims: [96, 48, 96],
        cell: 0.5,
        max_breadth: 6,
        max_regions: 80_000,
        origin: Some(origin),
        progression_axis: Some([axis[0], 0.0, axis[1]]),
        progression_origin: Some([0.0, 0.0]),
        toroidal_period_m: period,
        periodic_tiling,
        ..UnfoldOptions::default()
    };
    let mut base_player = player;
    let mut window = StreamWindow::new(seed, origin, step, options);
    let mut rows = Vec::new();
    for advance in 0..advances {
        let brick = window.advance()?;
        let generated = support_splat_chart_from_forms(&brick.forms, spacing)?;
        let field = generated
            .as_ref()
            .map(|generated| SupportSplatField::from_chart_if_structured(&generated.chart, 0.15))
            .transpose()
            .map_err(|e| format!("{e:?}"))?
            .flatten();
        if base_player.is_none() {
            let mut best = f32::NEG_INFINITY;
            let mut spawn = [origin[0] + 4.0, 1.25, origin[2] + 6.0];
            for form in &brick.forms {
                if form.normal[1] <= 0.5 {
                    continue;
                }
                let area = form.half_extent[0] * form.half_extent[1];
                if area.is_finite() && area > best {
                    best = area;
                    spawn = [form.center[0], form.center[1] + 1.25, form.center[2]];
                }
            }
            base_player = Some(spawn);
        }
        let base = base_player.unwrap();
        let player_now = [
            base[0] + advance as f32 * step[0],
            base[1],
            base[2] + advance as f32 * step[2],
        ];
        let mut rays = Vec::new();
        for iy in 0..=4 {
            let pitch = -0.4 + iy as f64 * 0.2;
            for ix in 0..12 {
                let yaw = 0.31 + ix as f64 * std::f64::consts::TAU / 12.0;
                rays.push([
                    yaw.sin() * pitch.cos(),
                    pitch.sin(),
                    yaw.cos() * pitch.cos(),
                ]);
            }
        }
        let mut hits = 0usize;
        let mut truth_hits = 0usize;
        let mut missed = 0usize;
        let mut false_hits = 0usize;
        let mut boundary_overhang = 0usize;
        let mut sq = 0.0f64;
        let mut max_error = 0.0f64;
        let origin_now = [f64::from(player_now[0]), f64::from(player_now[1]), f64::from(player_now[2])];
        if let Some(field) = field.as_ref() {
            for direction in &rays {
                let truth = form_depth(&brick.forms, origin_now, *direction);
                let candidate = field.raycast_hit(origin_now, *direction);
                if truth.is_some() {
                    truth_hits += 1;
                }
                match (truth, candidate) {
                    (Some(expected), Some((depth, _))) => {
                        hits += 1;
                        let error = (depth - expected).abs();
                        sq += error * error;
                        max_error = max_error.max(error);
                    }
                    (Some(_), None) => missed += 1,
                    (None, Some((depth, _))) => {
                        let radius = generated
                            .as_ref()
                            .map(|g| g.chart.splat_radius)
                            .unwrap_or(0.0);
                        if form_hit_distance(&brick.forms, origin_now, *direction, depth)
                            <= radius + 1.0e-6
                        {
                            boundary_overhang += 1;
                        } else {
                            false_hits += 1;
                        }
                    }
                    (None, None) => {}
                }
            }
        } else if truth_hits > 0 {
            missed += truth_hits;
        }
        let rmse = (sq / hits.max(1) as f64).sqrt();
        rows.push(serde_json::json!({
            "advance": advance,
            "player": player_now,
            "forms": brick.forms.len(),
            "sampled_forms": generated.as_ref().map(|g| g.sampled_forms),
            "observed_forms": generated.as_ref().map(|g| g.observed_forms),
            "inferred_forms": generated.as_ref().map(|g| g.inferred_forms),
            "chart_points": generated.as_ref().map(|g| g.chart.points.len()),
            "splat_radius": generated.as_ref().map(|g| g.chart.splat_radius),
            "structured": field.is_some(),
            "rays": rays.len(),
            "truth_hits": truth_hits,
            "candidate_hits": hits,
            "missed_hits": missed,
            "false_hits": false_hits,
            "boundary_overhang_hits": boundary_overhang,
            "rmse": rmse,
            "max_error": max_error,
            "observed_regions": brick.stats.observed_regions,
            "inferred_regions": brick.stats.inferred_regions,
            "seam_overlap_cells": window.last_seam.map(|s| s.overlap_cells),
            "seam_mismatch_cells": window.last_seam.map(|s| s.mismatch_cells),
            "seam_max_offset_error_m": window.last_seam.map(|s| s.max_offset_error_m),
        }));
    }
    let all_rows_clean = rows.iter().all(|row| {
        let truth = row["truth_hits"].as_u64().unwrap_or(0);
        truth > 0
            && row["missed_hits"].as_u64().unwrap_or(1) == 0
            && row["false_hits"].as_u64().unwrap_or(1) == 0
            && row["rmse"].as_f64().unwrap_or(1.0) <= 1.0e-4
            && row["max_error"].as_f64().unwrap_or(1.0) <= 1.0e-3
            && row["seam_mismatch_cells"].as_u64().unwrap_or(0) == 0
    });
    let has_inferred = rows
        .iter()
        .any(|row| row["inferred_forms"].as_u64().unwrap_or(0) > 0);
    let observed_first = rows
        .first()
        .and_then(|row| row["observed_forms"].as_u64())
        .unwrap_or(0);
    let observed_last = rows
        .last()
        .and_then(|row| row["observed_forms"].as_u64())
        .unwrap_or(1);
    let pass = all_rows_clean
        && has_inferred
        && observed_first > 0
        && observed_last == 0
        && report.contact_breaks == 0
        && report.distinct_regions > 1;
    println!(
        "{}",
        serde_json::to_string_pretty(&serde_json::json!({
            "schema": "rheo-support-splat-generated-biome/1",
            "pass": pass,
            "biome_regions": report.regions,
            "biome_sequence_distinct": report.distinct_regions,
            "biome_contact_breaks": report.contact_breaks,
            "rows": rows,
        }))
        .map_err(|e| e.to_string())?
    );
    Ok(())
}
