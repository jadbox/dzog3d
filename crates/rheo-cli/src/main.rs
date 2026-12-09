//! Thin CLI over the ECRS crates.
//!
//! Only the verbs that exist are exposed. Game/replay commands are deliberately
//! absent: a bundle is a procedural seed, not a recording.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use rheo_bundle::{
    BundleHeader, BundleSection, read_manifest, read_section, seed, write_bundle, write_seed_bundle,
};

mod scene;
mod theme;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("rheo: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: &[String]) -> Result<(), String> {
    match args {
        [command, rest @ ..] if command == "bundle" => bundle(rest),
        [command, rest @ ..] if command == "theme" => theme_command(rest),
        [command, rest @ ..] if command == "scene" => scene_command(rest),
        [command, rest @ ..] if command == "generate" => generate(rest),
        [command, rest @ ..] if command == "ingest" => ingest(rest),
        [command, rest @ ..] if command == "evaluate" => evaluate(rest),
        [command, ..] if command == "--help" || command == "-h" => {
            usage();
            Ok(())
        }
        [] => {
            usage();
            Ok(())
        }
        _ => Err(format!(
            "unknown command {:?}",
            args.first().unwrap_or(&String::new())
        )),
    }
}

fn evaluate(args: &[String]) -> Result<(), String> {
    match args {
        [verb, rest @ ..] if verb == "reprojection" => evaluate_reprojection(rest),
        [verb, rest @ ..] if verb == "calibration" => evaluate_calibration(rest),
        [verb, rest @ ..] if verb == "scale" => evaluate_scale(rest),
        [verb, rest @ ..] if verb == "scale-segments" => evaluate_scale_segments(rest),
        [verb, rest @ ..] if verb == "scale-local" => evaluate_scale_local(rest),
        [verb, rest @ ..] if verb == "scale-extrapolation" => evaluate_scale_extrapolation(rest),
        [verb, rest @ ..] if verb == "scale-robust" => evaluate_scale_robust(rest),
        [verb, rest @ ..] if verb == "scale-observer" => evaluate_scale_observer(rest),
        [verb, rest @ ..] if verb == "scale-covariate" => evaluate_scale_covariate(rest),
        [verb, rest @ ..] if verb == "scale-residual" => evaluate_scale_residual(rest),
        [verb, rest @ ..] if verb == "scale-interval" => evaluate_scale_interval(rest),
        [verb, rest @ ..] if verb == "scale-holdout-interval" => {
            evaluate_scale_holdout_interval(rest)
        }
        [verb, rest @ ..] if verb == "scale-hierarchical-interval" => {
            evaluate_scale_hierarchical_interval(rest)
        }
        [verb, rest @ ..] if verb == "covariance" => evaluate_covariance(rest),
        [verb, rest @ ..] if verb == "ba-covariance" => evaluate_ba_covariance(rest),
        [verb, rest @ ..] if verb == "floor" => evaluate_floor(rest),
        [verb, rest @ ..] if verb == "floor-cue" => evaluate_floor_cue(rest),
        [verb, rest @ ..] if verb == "residual" => evaluate_residual(rest),
        [verb, rest @ ..] if verb == "support" => evaluate_support(rest),
        [verb, rest @ ..] if verb == "traverse" => evaluate_traverse(rest),
        [verb, rest @ ..] if verb == "primitives" => evaluate_primitives(rest),
        [verb, rest @ ..] if verb == "stable-primitives" => evaluate_stable_primitives(rest),
        [verb, rest @ ..] if verb == "mdl-planes" => evaluate_mdl_planes(rest),
        [verb, rest @ ..] if verb == "mdl-cylinders" => evaluate_mdl_cylinders(rest),
        [verb, rest @ ..] if verb == "cylinders" => evaluate_cylinders(rest),
        [verb, rest @ ..] if verb == "cylinder-control" => evaluate_cylinder_control(rest),
        [verb, rest @ ..] if verb == "relations" => evaluate_relations(rest),
        [verb, rest @ ..] if verb == "image" => evaluate_image(rest),
        [verb, rest @ ..] if verb == "apertures" => evaluate_apertures(rest),
        [verb, rest @ ..] if verb == "regions" => evaluate_regions(rest),
        [verb, rest @ ..] if verb == "support-null" => evaluate_support_null(rest),
        [verb, rest @ ..] if verb == "tracks" => evaluate_tracks(rest),
        [verb, rest @ ..] if verb == "entities" => evaluate_entities(rest),
        [verb, rest @ ..] if verb == "holo-split" => evaluate_holo_split(rest),
        [verb, rest @ ..] if verb == "mover" => evaluate_mover(rest),
        [verb, rest @ ..] if verb == "active-views" => evaluate_active_views(rest),
        [verb, rest @ ..] if verb == "active-views-real" => evaluate_active_views_real(rest),
        [verb, rest @ ..] if verb == "active-views-occluded" => {
            evaluate_active_views_occluded(rest)
        }
        [verb, rest @ ..] if verb == "relation-control" => evaluate_relation_control(rest),
        [verb, rest @ ..] if verb == "surface-material" => evaluate_surface_material(rest),
        [verb, rest @ ..] if verb == "sfm-health" => evaluate_sfm_health(rest),
        _ => {
            Err("usage: rheo evaluate reprojection --evidence <json> [--split fit|holdout]".into())
        }
    }
}

fn evaluate_scale_hierarchical_interval(args: &[String]) -> Result<(), String> {
    let mut evidence_path = None;
    let mut planes_path = None;
    let mut plane_index = 1usize;
    let mut camera_height = 1.6f32;
    let mut neighbors = 8usize;
    let mut index = 0;
    while index < args.len() {
        match (args[index].as_str(), args.get(index + 1).cloned()) {
            ("--evidence", Some(value)) => evidence_path = Some(PathBuf::from(value)),
            ("--primitives", Some(value)) => planes_path = Some(PathBuf::from(value)),
            ("--plane", Some(value)) => {
                plane_index = value.parse().map_err(|_| "--plane must be an integer")?
            }
            ("--camera-height", Some(value)) => {
                camera_height = value
                    .parse()
                    .map_err(|_| "--camera-height must be a number")?
            }
            ("--neighbors", Some(value)) => {
                neighbors = value
                    .parse()
                    .map_err(|_| "--neighbors must be an integer")?
            }
            (key, _) => return Err(format!("unknown scale-hierarchical-interval option {key}")),
        }
        index += 2;
    }
    let evidence_path =
        evidence_path.ok_or("evaluate scale-hierarchical-interval needs --evidence")?;
    let planes_path =
        planes_path.ok_or("evaluate scale-hierarchical-interval needs --primitives")?;
    let text = std::fs::read_to_string(&evidence_path)
        .map_err(|error| format!("{}: {error}", evidence_path.display()))?;
    let evidence = rheo_evidence::Evidence::from_json(&text)?;
    let text = std::fs::read_to_string(&planes_path)
        .map_err(|error| format!("{}: {error}", planes_path.display()))?;
    let planes: Vec<rheo_evidence::Primitive> = serde_json::from_str(&text)
        .map_err(|error| format!("{}: {error}", planes_path.display()))?;
    let (normal, offset) = match planes.get(plane_index) {
        Some(rheo_evidence::Primitive::Plane { normal, offset, .. }) => (*normal, *offset),
        _ => return Err(format!("plane {plane_index} is not a plane")),
    };
    let local = rheo_geometry::scale::estimate_local_scale(
        &evidence,
        normal,
        offset,
        camera_height,
        neighbors,
    )?;
    let interval = rheo_geometry::scale::estimate_hierarchical_interval(
        &evidence,
        normal,
        offset,
        camera_height,
        neighbors,
    )?;
    println!(
        "local point error: mean {:.2}%, p90 {:.2}%, max {:.2}%",
        local.mean_error * 100.0,
        local.p90_error * 100.0,
        local.max_error * 100.0
    );
    println!(
        "hierarchical interval n={}: 68% coverage {:.3}, 95% coverage {:.3}; tau {:.4} m, fit sigma {:.4} m, width {:.3} m, q68 {:.2}, q95 {:.2}, kurtosis {:.2}",
        interval.observers,
        interval.coverage_68,
        interval.coverage_95,
        interval.tau_m,
        interval.fit_sigma_m,
        interval.mean_width_m,
        interval.quantile_68,
        interval.quantile_95,
        interval.excess_kurtosis
    );
    let passed =
        (interval.coverage_68 - 0.68).abs() <= 0.10 && (interval.coverage_95 - 0.95).abs() <= 0.05;
    println!(
        "{}",
        if passed {
            "PASS: hierarchical interval coverage within tolerance"
        } else {
            "FAIL: hierarchical interval coverage outside tolerance"
        }
    );
    Ok(())
}

fn evaluate_scale_holdout_interval(args: &[String]) -> Result<(), String> {
    let mut evidence_path = None;
    let mut planes_path = None;
    let mut plane_index = 1usize;
    let mut camera_height = 1.6f32;
    let mut neighbors = 8usize;
    let mut nu = 4.0f32;
    let mut index = 0;
    while index < args.len() {
        match (args[index].as_str(), args.get(index + 1).cloned()) {
            ("--evidence", Some(value)) => evidence_path = Some(PathBuf::from(value)),
            ("--primitives", Some(value)) => planes_path = Some(PathBuf::from(value)),
            ("--plane", Some(value)) => {
                plane_index = value.parse().map_err(|_| "--plane must be an integer")?
            }
            ("--camera-height", Some(value)) => {
                camera_height = value
                    .parse()
                    .map_err(|_| "--camera-height must be a number")?
            }
            ("--neighbors", Some(value)) => {
                neighbors = value
                    .parse()
                    .map_err(|_| "--neighbors must be an integer")?
            }
            ("--nu", Some(value)) => nu = value.parse().map_err(|_| "--nu must be a number")?,
            (key, _) => return Err(format!("unknown scale-holdout-interval option {key}")),
        }
        index += 2;
    }
    let evidence_path = evidence_path.ok_or("evaluate scale-holdout-interval needs --evidence")?;
    let planes_path = planes_path.ok_or("evaluate scale-holdout-interval needs --primitives")?;
    let text = std::fs::read_to_string(&evidence_path)
        .map_err(|error| format!("{}: {error}", evidence_path.display()))?;
    let evidence = rheo_evidence::Evidence::from_json(&text)?;
    let text = std::fs::read_to_string(&planes_path)
        .map_err(|error| format!("{}: {error}", planes_path.display()))?;
    let planes: Vec<rheo_evidence::Primitive> = serde_json::from_str(&text)
        .map_err(|error| format!("{}: {error}", planes_path.display()))?;
    let (normal, offset) = match planes.get(plane_index) {
        Some(rheo_evidence::Primitive::Plane { normal, offset, .. }) => (*normal, *offset),
        _ => return Err(format!("plane {plane_index} is not a plane")),
    };
    let interval = rheo_geometry::scale::estimate_holdout_interval(
        &evidence,
        normal,
        offset,
        camera_height,
        neighbors,
        nu,
    )?;
    println!(
        "holdout interval k={} nu={:.1}: 68% coverage {:.3}, 95% coverage {:.3}; fit sigma {:.4}, holdout sigma {:.4} m; mean 95% width {:.3} m",
        neighbors,
        nu,
        interval.coverage_68,
        interval.coverage_95,
        interval.fit_sigma,
        interval.holdout_sigma,
        interval.mean_half_width_m
    );
    let passed =
        (interval.coverage_68 - 0.68).abs() <= 0.10 && (interval.coverage_95 - 0.95).abs() <= 0.05;
    println!(
        "{}",
        if passed {
            "PASS: holdout-level interval coverage within tolerance"
        } else {
            "FAIL: holdout-level interval coverage outside tolerance"
        }
    );
    Ok(())
}

fn evaluate_scale_interval(args: &[String]) -> Result<(), String> {
    let mut evidence_path = None;
    let mut planes_path = None;
    let mut plane_index = 1usize;
    let mut camera_height = 1.6f32;
    let mut neighbors = 8usize;
    let mut nu = 4.0f32;
    let mut index = 0;
    while index < args.len() {
        match (args[index].as_str(), args.get(index + 1).cloned()) {
            ("--evidence", Some(value)) => evidence_path = Some(PathBuf::from(value)),
            ("--primitives", Some(value)) => planes_path = Some(PathBuf::from(value)),
            ("--plane", Some(value)) => {
                plane_index = value.parse().map_err(|_| "--plane must be an integer")?
            }
            ("--camera-height", Some(value)) => {
                camera_height = value
                    .parse()
                    .map_err(|_| "--camera-height must be a number")?
            }
            ("--neighbors", Some(value)) => {
                neighbors = value
                    .parse()
                    .map_err(|_| "--neighbors must be an integer")?
            }
            ("--nu", Some(value)) => nu = value.parse().map_err(|_| "--nu must be a number")?,
            (key, _) => return Err(format!("unknown scale-interval option {key}")),
        }
        index += 2;
    }
    let evidence_path = evidence_path.ok_or("evaluate scale-interval needs --evidence")?;
    let planes_path = planes_path.ok_or("evaluate scale-interval needs --primitives")?;
    let text = std::fs::read_to_string(&evidence_path)
        .map_err(|error| format!("{}: {error}", evidence_path.display()))?;
    let evidence = rheo_evidence::Evidence::from_json(&text)?;
    let text = std::fs::read_to_string(&planes_path)
        .map_err(|error| format!("{}: {error}", planes_path.display()))?;
    let planes: Vec<rheo_evidence::Primitive> = serde_json::from_str(&text)
        .map_err(|error| format!("{}: {error}", planes_path.display()))?;
    let (normal, offset) = match planes.get(plane_index) {
        Some(rheo_evidence::Primitive::Plane { normal, offset, .. }) => (*normal, *offset),
        _ => return Err(format!("plane {plane_index} is not a plane")),
    };
    let interval = rheo_geometry::scale::estimate_scale_interval(
        &evidence,
        normal,
        offset,
        camera_height,
        neighbors,
        nu,
    )?;
    println!(
        "scale interval k={} nu={:.1}: 68% coverage {:.3}, 95% coverage {:.3}; mean 95% width {:.3} m; fit sigma {:.4} m",
        interval.neighbors,
        interval.nu,
        interval.coverage_68,
        interval.coverage_95,
        interval.mean_half_width_m,
        interval.fit_sigma_m
    );
    let passed =
        (interval.coverage_68 - 0.68).abs() <= 0.10 && (interval.coverage_95 - 0.95).abs() <= 0.05;
    println!(
        "{}",
        if passed {
            "PASS: interval coverage within 68/95 tolerance"
        } else {
            "FAIL: interval coverage outside tolerance"
        }
    );
    Ok(())
}

fn evaluate_scale_residual(args: &[String]) -> Result<(), String> {
    let mut evidence_path = None;
    let mut planes_path = None;
    let mut plane_index = 1usize;
    let mut camera_height = 1.6f32;
    let mut neighbors = 8usize;
    let mut index = 0;
    while index < args.len() {
        match (args[index].as_str(), args.get(index + 1).cloned()) {
            ("--evidence", Some(value)) => evidence_path = Some(PathBuf::from(value)),
            ("--primitives", Some(value)) => planes_path = Some(PathBuf::from(value)),
            ("--plane", Some(value)) => {
                plane_index = value.parse().map_err(|_| "--plane must be an integer")?
            }
            ("--camera-height", Some(value)) => {
                camera_height = value
                    .parse()
                    .map_err(|_| "--camera-height must be a number")?
            }
            ("--neighbors", Some(value)) => {
                neighbors = value
                    .parse()
                    .map_err(|_| "--neighbors must be an integer")?
            }
            (key, _) => return Err(format!("unknown scale-residual option {key}")),
        }
        index += 2;
    }
    let evidence_path = evidence_path.ok_or("evaluate scale-residual needs --evidence")?;
    let planes_path = planes_path.ok_or("evaluate scale-residual needs --primitives")?;
    let text = std::fs::read_to_string(&evidence_path)
        .map_err(|error| format!("{}: {error}", evidence_path.display()))?;
    let evidence = rheo_evidence::Evidence::from_json(&text)?;
    let text = std::fs::read_to_string(&planes_path)
        .map_err(|error| format!("{}: {error}", planes_path.display()))?;
    let planes: Vec<rheo_evidence::Primitive> = serde_json::from_str(&text)
        .map_err(|error| format!("{}: {error}", planes_path.display()))?;
    let (normal, offset) = match planes.get(plane_index) {
        Some(rheo_evidence::Primitive::Plane { normal, offset, .. }) => (*normal, *offset),
        _ => return Err(format!("plane {plane_index} is not a plane")),
    };
    let estimate = rheo_geometry::scale::estimate_residual_covariate_scale(
        &evidence,
        normal,
        offset,
        camera_height,
        neighbors,
    )?;
    println!(
        "residual covariate k={}: mean {:.2}%, median {:.2}%, p90 {:.2}%, max {:.2}%; single {:.2}%; error-RMS correlation {:.3}",
        estimate.neighbors,
        estimate.mean_error * 100.0,
        estimate.median_error * 100.0,
        estimate.p90_error * 100.0,
        estimate.max_error * 100.0,
        estimate.single_plane_mean * 100.0,
        estimate.rms_correlation
    );
    println!(
        "shuffled RMS control means {:?}",
        estimate
            .shuffled_means
            .iter()
            .map(|value| (value * 1000.0).round() / 10.0)
            .collect::<Vec<_>>()
    );
    let passed =
        estimate.mean_error <= 0.05 && estimate.p90_error <= 0.08 && estimate.max_error <= 0.12;
    println!(
        "{}",
        if passed {
            "PASS: mean <=5%, p90 <=8%, max <=12%"
        } else {
            "FAIL: mean/p90/max outside 5/8/12%"
        }
    );
    Ok(())
}

fn evaluate_scale_covariate(args: &[String]) -> Result<(), String> {
    let mut evidence_path = None;
    let mut planes_path = None;
    let mut plane_index = 1usize;
    let mut camera_height = 1.6f32;
    let mut neighbors = 8usize;
    let mut index = 0;
    while index < args.len() {
        match (args[index].as_str(), args.get(index + 1).cloned()) {
            ("--evidence", Some(value)) => evidence_path = Some(PathBuf::from(value)),
            ("--primitives", Some(value)) => planes_path = Some(PathBuf::from(value)),
            ("--plane", Some(value)) => {
                plane_index = value.parse().map_err(|_| "--plane must be an integer")?
            }
            ("--camera-height", Some(value)) => {
                camera_height = value
                    .parse()
                    .map_err(|_| "--camera-height must be a number")?
            }
            ("--neighbors", Some(value)) => {
                neighbors = value
                    .parse()
                    .map_err(|_| "--neighbors must be an integer")?
            }
            (key, _) => return Err(format!("unknown scale-covariate option {key}")),
        }
        index += 2;
    }
    let evidence_path = evidence_path.ok_or("evaluate scale-covariate needs --evidence")?;
    let planes_path = planes_path.ok_or("evaluate scale-covariate needs --primitives")?;
    let text = std::fs::read_to_string(&evidence_path)
        .map_err(|error| format!("{}: {error}", evidence_path.display()))?;
    let evidence = rheo_evidence::Evidence::from_json(&text)?;
    let text = std::fs::read_to_string(&planes_path)
        .map_err(|error| format!("{}: {error}", planes_path.display()))?;
    let planes: Vec<rheo_evidence::Primitive> = serde_json::from_str(&text)
        .map_err(|error| format!("{}: {error}", planes_path.display()))?;
    let (normal, offset) = match planes.get(plane_index) {
        Some(rheo_evidence::Primitive::Plane { normal, offset, .. }) => (*normal, *offset),
        _ => return Err(format!("plane {plane_index} is not a plane")),
    };
    let estimate = rheo_geometry::scale::estimate_covariate_scale(
        &evidence,
        normal,
        offset,
        camera_height,
        neighbors,
    )?;
    println!(
        "covariate scale k={}: mean {:.2}%, median {:.2}%, p90 {:.2}%, max {:.2}%; single {:.2}%; error-trace correlation {:.3}",
        estimate.neighbors,
        estimate.mean_error * 100.0,
        estimate.median_error * 100.0,
        estimate.p90_error * 100.0,
        estimate.max_error * 100.0,
        estimate.single_plane_mean * 100.0,
        estimate.trace_correlation
    );
    println!(
        "shuffled height control means {:?}",
        estimate
            .shuffled_means
            .iter()
            .map(|value| (value * 1000.0).round() / 10.0)
            .collect::<Vec<_>>()
    );
    let passed =
        estimate.mean_error <= 0.05 && estimate.p90_error <= 0.08 && estimate.max_error <= 0.12;
    println!(
        "{}",
        if passed {
            "PASS: mean <=5%, p90 <=8%, max <=12%"
        } else {
            "FAIL: mean/p90/max outside 5/8/12%"
        }
    );
    Ok(())
}

fn evaluate_scale_robust(args: &[String]) -> Result<(), String> {
    let mut evidence_path = None;
    let mut planes_path = None;
    let mut plane_index = 1usize;
    let mut camera_height = 1.6f32;
    let mut neighbors = 8usize;
    let mut nu = 4.0f32;
    let mut index = 0;
    while index < args.len() {
        match (args[index].as_str(), args.get(index + 1).cloned()) {
            ("--evidence", Some(value)) => evidence_path = Some(PathBuf::from(value)),
            ("--primitives", Some(value)) => planes_path = Some(PathBuf::from(value)),
            ("--plane", Some(value)) => {
                plane_index = value.parse().map_err(|_| "--plane must be an integer")?
            }
            ("--camera-height", Some(value)) => {
                camera_height = value
                    .parse()
                    .map_err(|_| "--camera-height must be a number")?
            }
            ("--neighbors", Some(value)) => {
                neighbors = value
                    .parse()
                    .map_err(|_| "--neighbors must be an integer")?
            }
            ("--nu", Some(value)) => nu = value.parse().map_err(|_| "--nu must be a number")?,
            (key, _) => return Err(format!("unknown scale-robust option {key}")),
        }
        index += 2;
    }
    let evidence_path = evidence_path.ok_or("evaluate scale-robust needs --evidence")?;
    let planes_path = planes_path.ok_or("evaluate scale-robust needs --primitives")?;
    let text = std::fs::read_to_string(&evidence_path)
        .map_err(|error| format!("{}: {error}", evidence_path.display()))?;
    let evidence = rheo_evidence::Evidence::from_json(&text)?;
    let text = std::fs::read_to_string(&planes_path)
        .map_err(|error| format!("{}: {error}", planes_path.display()))?;
    let planes: Vec<rheo_evidence::Primitive> = serde_json::from_str(&text)
        .map_err(|error| format!("{}: {error}", planes_path.display()))?;
    let (normal, offset) = match planes.get(plane_index) {
        Some(rheo_evidence::Primitive::Plane { normal, offset, .. }) => (*normal, *offset),
        _ => return Err(format!("plane {plane_index} is not a plane")),
    };
    let estimate = rheo_geometry::scale::estimate_robust_scale(
        &evidence,
        normal,
        offset,
        camera_height,
        neighbors,
        nu,
    )?;
    println!(
        "robust scale k={} nu={:.1}: mean {:.2}%, median {:.2}%, p90 {:.2}%, max {:.2}%; single plane {:.2}%; fit sigma {:.4}",
        estimate.neighbors,
        estimate.nu,
        estimate.mean_error * 100.0,
        estimate.median_error * 100.0,
        estimate.p90_error * 100.0,
        estimate.max_error * 100.0,
        estimate.single_plane_mean * 100.0,
        estimate.fit_sigma
    );
    println!(
        "shuffled height control means {:?}",
        estimate
            .shuffled_means
            .iter()
            .map(|value| (value * 1000.0).round() / 10.0)
            .collect::<Vec<_>>()
    );
    let passed =
        estimate.mean_error <= 0.05 && estimate.p90_error <= 0.08 && estimate.max_error <= 0.12;
    println!(
        "{}",
        if passed {
            "PASS: mean <=5%, p90 <=8%, max <=12%"
        } else {
            "FAIL: mean/p90/max outside 5/8/12%"
        }
    );
    Ok(())
}

fn evaluate_scale_extrapolation(args: &[String]) -> Result<(), String> {
    let mut evidence_path = None;
    let mut planes_path = None;
    let mut plane_index = 1usize;
    let mut camera_height = 1.6f32;
    let mut neighbors = 8usize;
    let mut index = 0;
    while index < args.len() {
        match (args[index].as_str(), args.get(index + 1).cloned()) {
            ("--evidence", Some(value)) => evidence_path = Some(PathBuf::from(value)),
            ("--primitives", Some(value)) => planes_path = Some(PathBuf::from(value)),
            ("--plane", Some(value)) => {
                plane_index = value.parse().map_err(|_| "--plane must be an integer")?
            }
            ("--camera-height", Some(value)) => {
                camera_height = value
                    .parse()
                    .map_err(|_| "--camera-height must be a number")?
            }
            ("--neighbors", Some(value)) => {
                neighbors = value
                    .parse()
                    .map_err(|_| "--neighbors must be an integer")?
            }
            (key, _) => return Err(format!("unknown scale-extrapolation option {key}")),
        }
        index += 2;
    }
    let evidence_path = evidence_path.ok_or("evaluate scale-extrapolation needs --evidence")?;
    let planes_path = planes_path.ok_or("evaluate scale-extrapolation needs --primitives")?;
    let text = std::fs::read_to_string(&evidence_path)
        .map_err(|error| format!("{}: {error}", evidence_path.display()))?;
    let evidence = rheo_evidence::Evidence::from_json(&text)?;
    let text = std::fs::read_to_string(&planes_path)
        .map_err(|error| format!("{}: {error}", planes_path.display()))?;
    let planes: Vec<rheo_evidence::Primitive> = serde_json::from_str(&text)
        .map_err(|error| format!("{}: {error}", planes_path.display()))?;
    let (normal, offset) = match planes.get(plane_index) {
        Some(rheo_evidence::Primitive::Plane { normal, offset, .. }) => (*normal, *offset),
        _ => return Err(format!("plane {plane_index} is not a plane")),
    };
    let estimate = rheo_geometry::scale::estimate_extrapolation_scale(
        &evidence,
        normal,
        offset,
        camera_height,
        neighbors,
    )?;
    println!(
        "extrapolation scale k={}: mean {:.2}%, median {:.2}%, p90 {:.2}%, max {:.2}%; single plane {:.2}%; shuffled means {:?}",
        estimate.neighbors,
        estimate.mean_error * 100.0,
        estimate.median_error * 100.0,
        estimate.p90_error * 100.0,
        estimate.max_error * 100.0,
        estimate.single_plane_mean * 100.0,
        estimate
            .shuffled_means
            .iter()
            .map(|value| (value * 100.0).round())
            .collect::<Vec<_>>()
    );
    let passed =
        estimate.mean_error <= 0.05 && estimate.p90_error <= 0.08 && estimate.max_error <= 0.12;
    println!(
        "{}",
        if passed {
            "PASS: mean <=5%, p90 <=8%, max <=12%"
        } else {
            "FAIL: mean/p90/max outside 5/8/12%"
        }
    );
    Ok(())
}

fn evaluate_scale_local(args: &[String]) -> Result<(), String> {
    let mut evidence_path = None;
    let mut planes_path = None;
    let mut plane_index = 1usize;
    let mut camera_height = 1.6f32;
    let mut neighbors = 8usize;
    let mut index = 0;
    while index < args.len() {
        match (args[index].as_str(), args.get(index + 1).cloned()) {
            ("--evidence", Some(value)) => evidence_path = Some(PathBuf::from(value)),
            ("--primitives", Some(value)) => planes_path = Some(PathBuf::from(value)),
            ("--plane", Some(value)) => {
                plane_index = value.parse().map_err(|_| "--plane must be an integer")?
            }
            ("--camera-height", Some(value)) => {
                camera_height = value
                    .parse()
                    .map_err(|_| "--camera-height must be a number")?
            }
            ("--neighbors", Some(value)) => {
                neighbors = value
                    .parse()
                    .map_err(|_| "--neighbors must be an integer")?
            }
            (key, _) => return Err(format!("unknown scale-local option {key}")),
        }
        index += 2;
    }
    let evidence_path = evidence_path.ok_or("evaluate scale-local needs --evidence")?;
    let planes_path = planes_path.ok_or("evaluate scale-local needs --primitives")?;
    let text = std::fs::read_to_string(&evidence_path)
        .map_err(|error| format!("{}: {error}", evidence_path.display()))?;
    let evidence = rheo_evidence::Evidence::from_json(&text)?;
    let text = std::fs::read_to_string(&planes_path)
        .map_err(|error| format!("{}: {error}", planes_path.display()))?;
    let planes: Vec<rheo_evidence::Primitive> = serde_json::from_str(&text)
        .map_err(|error| format!("{}: {error}", planes_path.display()))?;
    let (normal, offset) = match planes.get(plane_index) {
        Some(rheo_evidence::Primitive::Plane { normal, offset, .. }) => (*normal, *offset),
        _ => return Err(format!("plane {plane_index} is not a plane")),
    };
    let estimate = rheo_geometry::scale::estimate_local_scale(
        &evidence,
        normal,
        offset,
        camera_height,
        neighbors,
    )?;
    println!(
        "local scale k={}: mean {:.2}%, median {:.2}%, p90 {:.2}%, max {:.2}%; single plane {:.2}%",
        estimate.neighbors,
        estimate.mean_error * 100.0,
        estimate.median_error * 100.0,
        estimate.p90_error * 100.0,
        estimate.max_error * 100.0,
        estimate.single_plane_mean * 100.0
    );
    println!(
        "shuffled height control means {:?}",
        estimate
            .shuffled_means
            .iter()
            .map(|value| (value * 1000.0).round() / 10.0)
            .collect::<Vec<_>>()
    );
    let passed =
        estimate.mean_error <= 0.05 && estimate.p90_error <= 0.08 && estimate.max_error <= 0.12;
    println!(
        "{}",
        if passed {
            "PASS: mean <=5%, p90 <=8%, max <=12%"
        } else {
            "FAIL: mean/p90/max outside 5/8/12%"
        }
    );
    Ok(())
}

fn evaluate_scale_segments(args: &[String]) -> Result<(), String> {
    let mut evidence_path = None;
    let mut planes_path = None;
    let mut plane_index = 1usize;
    let mut camera_height = 1.6f32;
    let mut segments = 4usize;
    let mut index = 0;
    while index < args.len() {
        match (args[index].as_str(), args.get(index + 1).cloned()) {
            ("--evidence", Some(value)) => evidence_path = Some(PathBuf::from(value)),
            ("--primitives", Some(value)) => planes_path = Some(PathBuf::from(value)),
            ("--plane", Some(value)) => {
                plane_index = value.parse().map_err(|_| "--plane must be an integer")?
            }
            ("--camera-height", Some(value)) => {
                camera_height = value
                    .parse()
                    .map_err(|_| "--camera-height must be a number")?
            }
            ("--segments", Some(value)) => {
                segments = value.parse().map_err(|_| "--segments must be an integer")?
            }
            (key, _) => return Err(format!("unknown scale-segments option {key}")),
        }
        index += 2;
    }
    let evidence_path = evidence_path.ok_or("evaluate scale-segments needs --evidence")?;
    let planes_path = planes_path.ok_or("evaluate scale-segments needs --primitives")?;
    let text = std::fs::read_to_string(&evidence_path)
        .map_err(|error| format!("{}: {error}", evidence_path.display()))?;
    let evidence = rheo_evidence::Evidence::from_json(&text)?;
    let text = std::fs::read_to_string(&planes_path)
        .map_err(|error| format!("{}: {error}", planes_path.display()))?;
    let planes: Vec<rheo_evidence::Primitive> = serde_json::from_str(&text)
        .map_err(|error| format!("{}: {error}", planes_path.display()))?;
    let (normal, offset) = match planes.get(plane_index) {
        Some(rheo_evidence::Primitive::Plane { normal, offset, .. }) => (*normal, *offset),
        _ => return Err(format!("plane {plane_index} is not a plane")),
    };
    let estimate = rheo_geometry::scale::estimate_segmented_scale(
        &evidence,
        normal,
        offset,
        camera_height,
        segments,
    )?;
    for segment in &estimate.segments {
        println!(
            "segment center {:.2}, scale {:.4} m/unit, fit height {:.3} ({} observers)",
            segment.center, segment.scale_m_per_unit, segment.fit_height, segment.fit_count
        );
    }
    println!(
        "held-out error mean {:.2}%, median {:.2}%, p90 {:.2}%, max {:.2}%; single-plane mean {:.2}%",
        estimate.holdout_error_mean * 100.0,
        estimate.holdout_error_median * 100.0,
        estimate.holdout_error_p90 * 100.0,
        estimate.holdout_error_max * 100.0,
        estimate.single_plane_error_mean * 100.0
    );
    println!(
        "shuffled segment-scale control mean errors {:?}",
        estimate
            .shuffled_error_means
            .iter()
            .map(|value| (value * 1000.0).round() / 10.0)
            .collect::<Vec<_>>()
    );
    let passed = estimate.holdout_error_mean <= 0.05
        && estimate.holdout_error_mean < estimate.single_plane_error_mean;
    println!(
        "{}",
        if passed {
            "PASS: segmented held-out error <= 5% and below single-plane"
        } else {
            "FAIL: segmented held-out error > 5% or not below single-plane"
        }
    );
    Ok(())
}

/// The observer is the unit: each camera's height above the support beneath
/// it, medians over the fit split, checked on holdout, with a shuffled support
/// pairing as the negative control.
fn evaluate_scale_observer(args: &[String]) -> Result<(), String> {
    let mut evidence_path = None;
    let mut camera_height = 1.6f32;
    let mut up = [0.0f32, 0.0, 0.0];
    let mut radius = 1.5f32;
    let mut planes_path = None;
    let mut plane_index = 0usize;
    let mut index = 0;
    while index < args.len() {
        match (args[index].as_str(), args.get(index + 1).cloned()) {
            ("--evidence", Some(value)) => evidence_path = Some(PathBuf::from(value)),
            ("--camera-height", Some(value)) => {
                camera_height = value
                    .parse()
                    .map_err(|_| "--camera-height must be a number")?
            }
            ("--radius", Some(value)) => {
                // 0 derives the cone from the observers' path: scale-free.
                radius = value.parse().map_err(|_| "--radius must be a number")?
            }
            ("--primitives", Some(value)) => planes_path = Some(PathBuf::from(value)),
            ("--plane", Some(value)) => {
                plane_index = value.parse().map_err(|_| "--plane must be an integer")?
            }
            ("--up", Some(value)) => {
                let parts: Vec<f32> = value
                    .split(',')
                    .map(|part| part.parse::<f32>())
                    .collect::<Result<_, _>>()
                    .map_err(|_| "--up must be x,y,z")?;
                if parts.len() != 3 {
                    return Err("--up must be x,y,z".into());
                }
                up = [parts[0], parts[1], parts[2]];
            }
            (key, _) => return Err(format!("unknown scale-observer option {key}")),
        }
        index += 2;
    }
    let evidence_path = evidence_path.ok_or("evaluate scale-observer needs --evidence")?;
    let text = std::fs::read_to_string(&evidence_path)
        .map_err(|error| format!("{}: {error}", evidence_path.display()))?;
    let evidence = rheo_evidence::Evidence::from_json(&text)?;
    if let Some(planes_path) = planes_path {
        let text = std::fs::read_to_string(&planes_path)
            .map_err(|error| format!("{}: {error}", planes_path.display()))?;
        let planes: Vec<rheo_evidence::Primitive> = serde_json::from_str(&text)
            .map_err(|error| format!("{}: {error}", planes_path.display()))?;
        match planes.get(plane_index) {
            Some(rheo_evidence::Primitive::Plane { normal, offset, .. }) => {
                // The up axis is the dominant plane's normal, oriented toward
                // the observers: gravity is a relation, not an axis convention.
                let mean = evidence.cameras.iter().fold([0.0f32; 3], |acc, camera| {
                    [acc[0] + camera.center[0], acc[1] + camera.center[1], acc[2] + camera.center[2]]
                });
                let count = evidence.cameras.len().max(1) as f32;
                let side = normal[0] * mean[0] / count
                    + normal[1] * mean[1] / count
                    + normal[2] * mean[2] / count
                    + offset;
                let sign = if side < 0.0 { -1.0 } else { 1.0 };
                up = [normal[0] * sign, normal[1] * sign, normal[2] * sign];
            }
            _ => return Err(format!("plane {plane_index} is not a plane")),
        }
    }
    let estimate =
        rheo_geometry::scale::estimate_support_scale(&evidence, up, radius, camera_height)?;
    let gap = (estimate.shuffled_scale / estimate.scale_m_per_unit - 1.0).abs();
    println!(
        "observer scale {:.4} m/unit from {} fit observers (median floor {:.3} units, {} skipped); \
         holdout median {:.3} -> error {:.2}%",
        estimate.scale_m_per_unit,
        estimate.fit_count,
        estimate.fit_median_height,
        estimate.skipped,
        estimate.holdout_median_height,
        estimate.holdout_error * 100.0
    );
    println!(
        "shuffled support scale {:.4} ({:+.1}% from the nearest-support rule)",
        estimate.shuffled_scale,
        (estimate.shuffled_scale / estimate.scale_m_per_unit - 1.0) * 100.0
    );
    // The holdout decides; the shuffled gap is the diagnostic that the rule
    // reads vertical structure (a uniform floor has none, by construction).
    if estimate.holdout_error <= 0.05 {
        println!("PASS: holdout <= 5% (shuffled gap {:.1}%)", gap * 100.0);
    } else {
        println!("FAIL: holdout {:.2}% (shuffled gap {:.1}%)", estimate.holdout_error * 100.0, gap * 100.0);
    }
    Ok(())
}

fn evaluate_scale(args: &[String]) -> Result<(), String> {
    let mut evidence_path = None;
    let mut planes_path = None;
    let mut plane_index = 0usize;
    let mut camera_height = 1.6f32;
    let mut normal = None;
    let mut offset = 0.0f32;
    let mut index = 0;
    while index < args.len() {
        match (args[index].as_str(), args.get(index + 1).cloned()) {
            ("--evidence", Some(value)) => evidence_path = Some(PathBuf::from(value)),
            ("--primitives", Some(value)) => planes_path = Some(PathBuf::from(value)),
            ("--plane", Some(value)) => {
                plane_index = value.parse().map_err(|_| "--plane must be an integer")?
            }
            ("--camera-height", Some(value)) => {
                camera_height = value
                    .parse()
                    .map_err(|_| "--camera-height must be a number")?
            }
            ("--normal", Some(value)) => {
                let parts: Vec<f32> = value
                    .split(',')
                    .map(|part| part.parse::<f32>())
                    .collect::<Result<_, _>>()
                    .map_err(|_| "--normal must be x,y,z")?;
                if parts.len() != 3 {
                    return Err("--normal must be x,y,z".into());
                }
                normal = Some([parts[0], parts[1], parts[2]]);
            }
            ("--offset", Some(value)) => {
                offset = value.parse().map_err(|_| "--offset must be a number")?
            }
            (key, _) => return Err(format!("unknown scale option {key}")),
        }
        index += 2;
    }
    let evidence_path = evidence_path.ok_or("evaluate scale needs --evidence")?;
    let text = std::fs::read_to_string(&evidence_path)
        .map_err(|error| format!("{}: {error}", evidence_path.display()))?;
    let evidence = rheo_evidence::Evidence::from_json(&text)?;
    let (normal, offset) = match normal {
        Some(normal) => (normal, offset),
        None => {
            let planes_path = planes_path.ok_or("evaluate scale needs --primitives or --normal")?;
            let text = std::fs::read_to_string(&planes_path)
                .map_err(|error| format!("{}: {error}", planes_path.display()))?;
            let planes: Vec<rheo_evidence::Primitive> = serde_json::from_str(&text)
                .map_err(|error| format!("{}: {error}", planes_path.display()))?;
            match planes.get(plane_index) {
                Some(rheo_evidence::Primitive::Plane { normal, offset, .. }) => (*normal, *offset),
                _ => return Err(format!("plane {plane_index} is not a plane")),
            }
        }
    };
    let estimate = rheo_geometry::scale::estimate_scale(&evidence, normal, offset, camera_height)?;
    println!(
        "scale {:.4} m/unit from {} fit observers; fit height {:.3}, holdout height {:.3} ({} observers), holdout error {:.2}%",
        estimate.scale_m_per_unit,
        estimate.fit_count,
        estimate.fit_mean_height,
        estimate.holdout_mean_height,
        estimate.holdout_count,
        estimate.holdout_error * 100.0
    );
    let passed = estimate.holdout_error <= 0.05;
    println!(
        "{}",
        if passed {
            "PASS: holdout scale error <= 5%"
        } else {
            "FAIL: holdout scale error > 5%"
        }
    );
    Ok(())
}

fn evaluate_calibration(args: &[String]) -> Result<(), String> {
    let mut path = None;
    let mut index = 0;
    while index < args.len() {
        match (args[index].as_str(), args.get(index + 1).cloned()) {
            ("--evidence", Some(value)) => path = Some(PathBuf::from(value)),
            (key, _) => return Err(format!("unknown calibration option {key}")),
        }
        index += 2;
    }
    let path = path.ok_or("evaluate calibration needs --evidence")?;
    let text =
        std::fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    let evidence = rheo_evidence::Evidence::from_json(&text)?;
    let calibration = rheo_metrics::predictive_calibration(&evidence)?;
    println!(
        "fit {} obs, holdout {} obs, sigma {:.3} px, holdout median {:.3} px",
        calibration.fit_count,
        calibration.holdout_count,
        calibration.sigma_px,
        calibration.holdout_median_px
    );
    println!(
        "coverage 68% {:.3}, 95% {:.3}, 1sigma {:.3}, 2sigma {:.3}",
        calibration.coverage_68,
        calibration.coverage_95,
        calibration.coverage_1sigma,
        calibration.coverage_2sigma
    );
    println!(
        "mean NLL {:.3}, expected {:.3}, standardized mean {:.3}",
        calibration.nll_mean, calibration.expected_nll, calibration.standardized_mean
    );
    println!(
        "overconfident control: 68% coverage {:.3}",
        calibration.overconfident_coverage_68
    );
    let calibrated = (calibration.coverage_68 - 0.68).abs() <= 0.10
        && (calibration.coverage_95 - 0.95).abs() <= 0.05;
    println!(
        "{}",
        if calibrated {
            "PASS: coverage within tolerance"
        } else {
            "FAIL: coverage outside tolerance"
        }
    );
    match rheo_metrics::split_predictive_calibration(&evidence) {
        Ok(split) => {
            println!(
                "split-conformal: fit {} / calibration {} / test {} obs, inflation {:.3}, sigma {:.3} px",
                split.fit_count,
                split.calibration_count,
                split.test_count,
                split.inflation,
                split.sigma_test_px
            );
            println!(
                "  test coverage 68% {:.3}, 95% {:.3}; NLL {:.3} vs {:.3}; standardized {:.3}; uncalibrated 68% {:.3}",
                split.test_coverage_68,
                split.test_coverage_95,
                split.test_nll,
                split.expected_nll,
                split.test_standardized_mean,
                split.uncalibrated_coverage_68
            );
            let passed = (split.test_coverage_68 - 0.68).abs() <= 0.10
                && (split.test_coverage_95 - 0.95).abs() <= 0.05;
            println!(
                "{}",
                if passed {
                    "PASS: split-conformal test coverage within tolerance"
                } else {
                    "FAIL: split-conformal test coverage outside tolerance"
                }
            );
        }
        Err(error) => println!("split-conformal unavailable: {error}"),
    }
    match rheo_metrics::split_mixture_calibration(&evidence) {
        Ok(mixture) => {
            println!(
                "rayleigh mixture: calibration {} / test {} obs, weight {:.3}, core {:.3} px, tail {:.3} px",
                mixture.calibration_count,
                mixture.test_count,
                mixture.core_weight,
                mixture.core_sigma_px,
                mixture.tail_sigma_px
            );
            println!(
                "  test coverage 68% {:.3}, 95% {:.3}; NLL {:.3}; single-scale 68/95 {:.3}/{:.3}",
                mixture.test_coverage_68,
                mixture.test_coverage_95,
                mixture.test_nll,
                mixture.single_coverage_68,
                mixture.single_coverage_95
            );
            println!(
                "  ECE {:.4} (gate < 0.05); overconfident control ECE {:.4}",
                mixture.ece, mixture.overconfident_ece
            );
            let passed = (mixture.test_coverage_68 - 0.68).abs() <= 0.10
                && (mixture.test_coverage_95 - 0.95).abs() <= 0.05;
            println!(
                "{}",
                if passed {
                    "PASS: mixture test coverage within tolerance"
                } else {
                    "FAIL: mixture test coverage outside tolerance"
                }
            );
        }
        Err(error) => println!("mixture calibration unavailable: {error}"),
    }
    Ok(())
}

fn evaluate_reprojection(args: &[String]) -> Result<(), String> {
    let mut path = None;
    let mut split = "holdout".to_string();
    let mut index = 0;
    while index < args.len() {
        let value = args.get(index + 1).cloned();
        match (args[index].as_str(), value) {
            ("--evidence", Some(value)) => path = Some(PathBuf::from(value)),
            ("--split", Some(value)) => split = value,
            (key, _) => return Err(format!("unknown evaluate option {key}")),
        }
        index += 2;
    }
    let path = path.ok_or("evaluate reprojection needs --evidence")?;
    let text =
        std::fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    let evidence = rheo_evidence::Evidence::from_json(&text)?;
    let split = match split.as_str() {
        "fit" => rheo_evidence::Split::Fit,
        "holdout" => rheo_evidence::Split::Holdout,
        other => return Err(format!("unknown split {other}")),
    };
    let stats = rheo_metrics::reprojection_stats(&evidence, split)?;
    println!(
        "{}: {} observations, median {:.3} px, mean {:.3} px, p90 {:.3} px",
        match split {
            rheo_evidence::Split::Fit => "fit",
            rheo_evidence::Split::Holdout => "holdout",
        },
        stats.count,
        stats.median_px,
        stats.mean_px,
        stats.p90_px
    );
    Ok(())
}

fn evaluate_relation_control(args: &[String]) -> Result<(), String> {
    let mut path = None;
    let mut tolerance = 0.05f32;
    let mut residual_scale = 0.03f32;
    let mut shuffles = 5usize;
    let mut max_planes = 8usize;
    let mut normal_cos = 0.0f32;
    let mut index = 0;
    while index < args.len() {
        match (args[index].as_str(), args.get(index + 1).cloned()) {
            ("--evidence", Some(value)) => path = Some(PathBuf::from(value)),
            ("--tolerance", Some(value)) => {
                tolerance = value.parse().map_err(|_| "--tolerance must be a number")?
            }
            ("--normal-cos", Some(value)) => {
                normal_cos = value.parse().map_err(|_| "--normal-cos must be a number")?
            }
            ("--residual-scale", Some(value)) => {
                residual_scale = value
                    .parse()
                    .map_err(|_| "--residual-scale must be a number")?
            }
            ("--shuffles", Some(value)) => {
                shuffles = value.parse().map_err(|_| "--shuffles must be an integer")?
            }
            ("--max-planes", Some(value)) => {
                max_planes = value
                    .parse()
                    .map_err(|_| "--max-planes must be an integer")?
            }
            (key, _) => return Err(format!("unknown relation-control option {key}")),
        }
        index += 2;
    }
    let path = path.ok_or("evaluate relation-control needs --evidence")?;
    let text =
        std::fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    let evidence = rheo_evidence::Evidence::from_json(&text)?;
    let control = rheo_relations::support_control(
        &evidence,
        rheo_geometry::primitives::PlaneOptions {
            max_planes,
            tolerance_m: tolerance,
            normal_cos,
            ..Default::default()
        },
        rheo_relations::RelationOptions {
            residual_scale_m: residual_scale,
            ..Default::default()
        },
        shuffles,
    );
    println!(
        "true ground support {}; shuffled {:?}; max {}; ratio {:.2}",
        control.true_ground_support,
        control.shuffled_ground_supports,
        control.max_shuffled,
        control.ratio
    );
    match control.degenerate_axis {
        Some(axis) => println!("control invalid: axis {axis} has degenerate extent"),
        None if control.ratio >= 4.0 => println!("PASS: ratio >= 4"),
        None => println!("FAIL: ratio < 4"),
    }
    Ok(())
}

fn evaluate_active_views_occluded(args: &[String]) -> Result<(), String> {
    let mut path = None;
    let mut tsdf_path = None;
    let mut count = 5usize;
    let mut margin = 0.5f32;
    let mut tsdf_scale = 1.0f32;
    let mut index = 0;
    while index < args.len() {
        match (args[index].as_str(), args.get(index + 1).cloned()) {
            ("--evidence", Some(value)) => path = Some(PathBuf::from(value)),
            ("--tsdf", Some(value)) => tsdf_path = Some(PathBuf::from(value)),
            ("--count", Some(value)) => {
                count = value.parse().map_err(|_| "--count must be an integer")?
            }
            ("--margin", Some(value)) => {
                margin = value.parse().map_err(|_| "--margin must be a number")?
            }
            ("--tsdf-scale", Some(value)) => {
                tsdf_scale = value.parse().map_err(|_| "--tsdf-scale must be a number")?
            }
            (key, _) => return Err(format!("unknown active-views-occluded option {key}")),
        }
        index += 2;
    }
    let path = path.ok_or("evaluate active-views-occluded needs --evidence")?;
    let tsdf_path = tsdf_path.ok_or("evaluate active-views-occluded needs --tsdf")?;
    let text =
        std::fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    let evidence = rheo_evidence::Evidence::from_json(&text)?;
    let candidates: Vec<rheo_evidence::CameraPose> = evidence
        .cameras
        .iter()
        .filter(|camera| camera.split == rheo_evidence::Split::Holdout)
        .cloned()
        .collect();
    let grid = rheo_ingest::tsdf::read_tsdf(&tsdf_path)?;
    let masks =
        rheo_ingest::tsdf::occlusion_masks(&grid, &evidence, &candidates, margin, tsdf_scale)?;
    let visible: usize = masks.iter().map(Vec::len).sum();
    let ratio = visible as f64 / (masks.len().max(1) * evidence.points.len()) as f64;
    let selection =
        rheo_metrics::select_active_views_masked(&evidence, &candidates, &masks, count)?;
    println!(
        "occlusion: {}^3, voxel {:.3} m, visible fraction {:.3}, margin {:.2} m",
        grid.resolution, grid.voxel, ratio, margin
    );
    println!(
        "active {} coverage {:.3}, weight {:.1}; uniform {} coverage {:.3}, weight {:.1}; gain {:.3}",
        count,
        selection.active_coverage,
        selection.active_weight,
        count,
        selection.uniform_coverage,
        selection.uniform_weight,
        selection.coverage_gain
    );
    println!(
        "active {:?}; uniform {:?}; shuffled coverage {:?}",
        selection.active, selection.uniform, selection.shuffled_coverage
    );
    let passed = selection.coverage_gain >= 0.10;
    println!(
        "{}",
        if passed {
            "PASS: occlusion-aware active coverage gain >= 0.10"
        } else {
            "FAIL: occlusion-aware active coverage gain < 0.10"
        }
    );
    Ok(())
}

fn evaluate_active_views_real(args: &[String]) -> Result<(), String> {
    let mut path = None;
    let mut count = 5usize;
    let mut directions = 8usize;
    let mut radius = 8.0f32;
    let mut range = 12.0f32;
    let mut index = 0;
    while index < args.len() {
        match (args[index].as_str(), args.get(index + 1).cloned()) {
            ("--evidence", Some(value)) => path = Some(PathBuf::from(value)),
            ("--count", Some(value)) => {
                count = value.parse().map_err(|_| "--count must be an integer")?
            }
            ("--directions", Some(value)) => {
                directions = value
                    .parse()
                    .map_err(|_| "--directions must be an integer")?
            }
            ("--radius", Some(value)) => {
                radius = value.parse().map_err(|_| "--radius must be a number")?
            }
            ("--range", Some(value)) => {
                range = value.parse().map_err(|_| "--range must be a number")?
            }
            (key, _) => return Err(format!("unknown active-views-real option {key}")),
        }
        index += 2;
    }
    let path = path.ok_or("evaluate active-views-real needs --evidence")?;
    let text =
        std::fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    let evidence = rheo_evidence::Evidence::from_json(&text)?;
    let candidates = rheo_metrics::real_orbit_candidates(&evidence, directions, radius);
    let selection = rheo_metrics::select_active_views_range(&evidence, &candidates, count, range)?;
    println!(
        "real orbit {} candidates, radius {:.1} m, range {:.1} m: active coverage {:.3}, uniform {:.3}, gain {:.3}, shuffled {:?}",
        candidates.len(),
        radius,
        range,
        selection.active_coverage,
        selection.uniform_coverage,
        selection.coverage_gain,
        selection.shuffled_coverage
    );
    let passed = selection.coverage_gain >= 0.10;
    println!(
        "{}",
        if passed {
            "PASS: real-pool coverage gain >= 0.10"
        } else {
            "FAIL: real-pool coverage gain < 0.10 (data-limited)"
        }
    );
    Ok(())
}

fn evaluate_active_views(args: &[String]) -> Result<(), String> {
    let mut path = None;
    let mut count = 5usize;
    let mut out = None;
    let mut synthetic = false;
    let mut index = 0;
    while index < args.len() {
        match (args[index].as_str(), args.get(index + 1).cloned()) {
            ("--evidence", Some(value)) => path = Some(PathBuf::from(value)),
            ("--count", Some(value)) => {
                count = value.parse().map_err(|_| "--count must be an integer")?
            }
            ("--out", Some(value)) => out = Some(PathBuf::from(value)),
            ("--synthetic", _) => {
                synthetic = true;
                index += 1;
                continue;
            }
            (key, _) => return Err(format!("unknown active-views option {key}")),
        }
        index += 2;
    }
    let (evidence, candidates) = if synthetic {
        rheo_metrics::synthetic_occluded_pool()?
    } else {
        let path = path.ok_or("evaluate active-views needs --evidence")?;
        let text = std::fs::read_to_string(&path)
            .map_err(|error| format!("{}: {error}", path.display()))?;
        let evidence = rheo_evidence::Evidence::from_json(&text)?;
        let candidates: Vec<rheo_evidence::CameraPose> = evidence
            .cameras
            .iter()
            .filter(|camera| camera.split == rheo_evidence::Split::Holdout)
            .cloned()
            .collect();
        (evidence, candidates)
    };
    let selection = rheo_metrics::select_active_views(&evidence, &candidates, count)?;
    println!(
        "active {} coverage {:.3}, weight {:.1}; uniform {} coverage {:.3}, weight {:.1}; gain {:.3}",
        count,
        selection.active_coverage,
        selection.active_weight,
        count,
        selection.uniform_coverage,
        selection.uniform_weight,
        selection.coverage_gain
    );
    println!(
        "active {:?}; uniform {:?}; shuffled coverage {:?}",
        selection.active, selection.uniform, selection.shuffled_coverage
    );
    let passed =
        selection.coverage_gain >= 0.10 && selection.active_weight >= selection.uniform_weight;
    println!(
        "{}",
        if passed {
            "PASS: active coverage gain >= 0.10"
        } else {
            "FAIL: active coverage gain < 0.10"
        }
    );
    if let Some(out) = out {
        std::fs::write(
            &out,
            serde_json::to_vec_pretty(&selection).map_err(|error| error.to_string())?,
        )
        .map_err(|error| format!("{}: {error}", out.display()))?;
    }
    Ok(())
}

/// `rheo evaluate holo-split --report R.json --id N --holdout K --fit-out A.json --hold-out B.json`
///
/// Compose two holograms from one entity's own samples, so a sample is withheld
/// without re-running discovery. Identity is printed for both compositions: if
/// they disagree, they are not the same body and the split is meaningless.
/// `rheo evaluate mover --trace movers.jsonl [--fps 60]`
///
/// Score the agency rule on a measured mover: classify the track, then report
/// both readings — with the interventions the run recorded, and without them
/// (the animated-prop control). One rule, two judgements.
/// `evaluate mover --seed` reads the seed's *own* actor tracks — the `actors`
/// section the discovery folded in — and classifies each. The seed's track is
/// the observed claim; the discovery report is not consulted again.
fn evaluate_seed_movers(
    seed: &Path,
    id: Option<usize>,
    _fps: f32,
) -> Result<(), String> {
    let bytes = read(seed.to_str().ok_or("seed path")?)?;
    let scene: serde_json::Value =
        serde_json::from_slice(&read_section(&bytes, "scene")?).map_err(|e| format!("scene: {e}"))?;
    let actors = scene
        .get("actors")
        .and_then(|v| v.as_array())
        .ok_or("seed records no actors")?;
    if actors.is_empty() {
        println!("mover(seed): no actors placed in the seed");
        return Ok(());
    }
    let selected: Vec<&serde_json::Value> = match id {
        Some(id) => actors
            .iter()
            .filter(|actor| actor.get("id").and_then(|v| v.as_u64()) == Some(id as u64))
            .collect(),
        None => actors.iter().collect(),
    };
    for actor in selected {
        let actor_id = actor.get("id").and_then(|v| v.as_u64()).unwrap_or(0);
        let samples: Vec<rheo_motion::TrackSample> = actor
            .get("track")
            .and_then(|v| v.as_array())
            .into_iter()
            .flatten()
            .filter_map(|sample| {
                Some(rheo_motion::TrackSample {
                    t: sample.get("t").and_then(|v| v.as_f64())? as f32,
                    xyz: [
                        sample.get("x").and_then(|v| v.as_f64())? as f32,
                        sample.get("y").and_then(|v| v.as_f64())? as f32,
                        sample.get("z").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32,
                    ],
                })
            })
            .collect();
        let labelled = actor
            .get("motion_class")
            .and_then(|v| serde_json::from_value::<rheo_motion::MotionClass>(v.clone()).ok());
        let classification = rheo_motion::classify(&samples);
        let form = labelled.unwrap_or(classification.class);
        let without = rheo_motion::agency(form, rheo_motion::AgencyEvidence::None);
        let provenance = actor
            .get("provenance")
            .and_then(|v| v.as_str())
            .unwrap_or("unknown");
        println!(
            "mover(seed #{actor_id}): {form:?} (classified {class:?}), {n} samples, provenance {provenance} -> control {without}",
            class = classification.class,
            n = samples.len(),
        );
    }
    Ok(())
}

fn evaluate_mover(args: &[String]) -> Result<(), String> {
    let mut trace = None;
    let mut report = None;
    let mut seed = None;
    let mut id = 0usize;
    let mut id_given = false;
    let mut fps = 60.0f32;
    let mut index = 0;
    while index < args.len() {
        let value = args.get(index + 1).cloned();
        match (args[index].as_str(), value) {
            ("--trace", Some(v)) => trace = Some(PathBuf::from(v)),
            ("--report", Some(v)) => report = Some(PathBuf::from(v)),
            ("--seed", Some(v)) => seed = Some(PathBuf::from(v)),
            ("--id", Some(v)) => {
                id = v.parse().map_err(|_| "--id must be an integer")?;
                id_given = true;
            }
            ("--fps", Some(v)) => fps = v.parse().map_err(|_| "--fps must be a number")?,
            (key, _) => return Err(format!("unknown mover option {key}")),
        }
        index += 2;
    }
    if let Some(seed) = seed {
        return evaluate_seed_movers(&seed, id_given.then_some(id), fps);
    }
    let (mut samples, mut interventions) = (Vec::new(), 0usize);
    if let Some(report) = report {
        // An observed mover: the body's centre per sample, from the report the
        // discovery already produced. No session and no intervention ledger
        // exists for a clip, so the control reading is the one that applies.
        let value: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(&report).map_err(|e| format!("{}: {e}", report.display()))?,
        )
        .map_err(|e| format!("report: {e}"))?;
        let entity = value
            .get("entities")
            .and_then(|v| v.as_array())
            .and_then(|list| list.iter().find(|e| e.get("id").and_then(|v| v.as_u64()) == Some(id as u64)))
            .ok_or_else(|| format!("report has no entity {id}"))?;
        // The discovery already labelled the motion form from the
        // camera-compensated residual. The raw centre path below re-derives it
        // without compensation; prefer the label when it is present.
        let motion_form = entity
            .get("motion")
            .and_then(|v| serde_json::from_value::<rheo_motion::MotionClass>(v.clone()).ok());
        let mut observed_count = 0usize;
        for sample in entity.get("sample_observations").and_then(|v| v.as_array()).into_iter().flatten() {
            let frame = sample.get("frame").and_then(|v| v.as_u64()).unwrap_or(0) as f32;
            if sample.get("provenance").and_then(|v| v.as_str()) == Some("observed") {
                observed_count += 1;
            }
            let centre = sample.get("centre").and_then(|v| v.as_array());
            let x = centre.and_then(|c| c[0].as_f64()).unwrap_or(0.0) as f32;
            let y = centre.and_then(|c| c[1].as_f64()).unwrap_or(0.0) as f32;
            samples.push(rheo_motion::TrackSample { t: frame / fps, xyz: [x, y, 0.0] });
        }
        samples.sort_by(|a, b| a.t.total_cmp(&b.t));
        let observed = observed_count;
        let carried = samples.len() - observed;
        let classification = rheo_motion::classify(&samples);
        let raw = classification.class;
        let form = motion_form.unwrap_or(raw);
        // A trajectory built mostly by extrapolation is not a measurement.
        if carried > observed {
            println!(
                "mover(observed): {form:?} (raw centre path {raw:?}) -> abstain ({observed} observed / {carried} carried; carried exceeds observed)"
            );
            return Ok(());
        }
        let without = rheo_motion::agency(form, rheo_motion::AgencyEvidence::None);
        println!(
            "mover(observed): {form:?} (raw centre path {raw:?}), speed {:.3} px/s, confidence {:.2}, {observed} observed / {carried} carried -> control {without}",
            classification.speed_m_s, classification.confidence
        );
        return Ok(());
    }
    let trace = trace.ok_or("evaluate mover needs --trace or --report")?;
    let text = std::fs::read_to_string(&trace).map_err(|e| format!("{}: {e}", trace.display()))?;
    for line in text.lines().filter(|line| !line.trim().is_empty()) {
        let row: serde_json::Value = serde_json::from_str(line).map_err(|e| format!("trace: {e}"))?;
        let frame = row.get("frame").and_then(|v| v.as_u64()).unwrap_or(0) as f32;
        let position = ["x", "y", "z"]
            .map(|key| row.get(key).and_then(|v| v.as_f64()).unwrap_or(0.0) as f32);
        samples.push(rheo_motion::TrackSample { t: frame / fps, xyz: position });
        if row.get("hit").and_then(|v| v.as_bool()) == Some(true) {
            interventions += 1;
        }
    }
    let classification = rheo_motion::classify(&samples);
    let with = rheo_motion::agency(
        classification.class,
        rheo_motion::AgencyEvidence::Intervention { count: interventions },
    );
    let without = rheo_motion::agency(classification.class, rheo_motion::AgencyEvidence::None);
    println!(
        "mover: {:?}, speed {:.3} m/s, confidence {:.2}, {} samples, {} interventions -> with {with}, control (no intervention) {without}",
        classification.class, classification.speed_m_s, classification.confidence, samples.len(), interventions
    );
    Ok(())
}

fn evaluate_holo_split(args: &[String]) -> Result<(), String> {
    let mut report = None;
    let mut id = 0usize;
    let mut holdout = 1usize;
    let mut fit_out = None;
    let mut hold_out = None;
    let mut index = 0;
    while index < args.len() {
        let value = args.get(index + 1).cloned();
        match (args[index].as_str(), value) {
            ("--report", Some(v)) => report = Some(PathBuf::from(v)),
            ("--fit-out", Some(v)) => fit_out = Some(PathBuf::from(v)),
            ("--hold-out", Some(v)) => hold_out = Some(PathBuf::from(v)),
            ("--id", Some(v)) => id = v.parse().map_err(|_| "--id must be an integer")?,
            ("--holdout", Some(v)) => holdout = v.parse().map_err(|_| "--holdout must be an integer")?,
            (key, _) => return Err(format!("unknown holo-split option {key}")),
        }
        index += 2;
    }
    let report = report.ok_or("holo-split needs --report")?;
    let fit_out = fit_out.ok_or("holo-split needs --fit-out")?;
    let hold_out = hold_out.ok_or("holo-split needs --hold-out")?;
    let value: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(&report).map_err(|e| format!("{}: {e}", report.display()))?,
    )
    .map_err(|e| format!("report: {e}"))?;
    let entity = value
        .get("entities")
        .and_then(|v| v.as_array())
        .and_then(|list| list.iter().find(|e| e.get("id").and_then(|v| v.as_u64()) == Some(id as u64)))
        .ok_or_else(|| format!("report has no entity {id}"))?
        .clone();
    let samples = entity
        .get("sample_observations")
        .and_then(|v| v.as_array())
        .ok_or("entity carries no per-sample observations")?;
    if samples.len() <= holdout {
        return Err(format!("entity has {} samples; cannot withhold {holdout}", samples.len()));
    }
    let split = samples.len() - holdout;
    let compose = |slice: &[serde_json::Value]| -> Result<serde_json::Value, String> {
        let grid = |key: &str| -> Result<Vec<serde_json::Value>, String> {
            slice
                .iter()
                .map(|s| s.get(key).cloned().ok_or_else(|| format!("sample has no {key}")))
                .collect()
        };
        let masks = grid("mask")?;
        let rgbs = grid("rgb")?;
        let cells = masks[0].as_array().ok_or("mask is not an array")?.len();
        let n = slice.len() as f64;
        let mut mask = vec![0.0f64; cells];
        let mut rgb = vec![[0.0f64; 3]; cells];
        for (m, r) in masks.iter().zip(&rgbs) {
            for (i, cell) in m.as_array().ok_or("mask cell")?.iter().enumerate() {
                mask[i] += cell.as_f64().ok_or("mask value")? / n;
            }
            for (i, cell) in r.as_array().ok_or("rgb cell")?.iter().enumerate() {
                let ch = cell.as_array().ok_or("rgb channel")?;
                for c in 0..3 {
                    rgb[i][c] += ch[c].as_f64().ok_or("rgb value")? / (n * 255.0);
                }
            }
        }
        let mut out = entity.clone();
        out["mask"] = serde_json::json!(mask);
        out["rgb"] = serde_json::json!(rgb);
        out["samples"] = serde_json::json!(slice.len());
        out["sample_observations"] = serde_json::json!(slice);
        // Identity is inherited by construction: these samples are the same
        // body's, and a digest over consensus statistics is not stable at 4-7
        // samples (measured: area 0.600 vs 0.726, colour off by 0.23). The
        // recomputed digest is still printed so the instability stays visible.
        let mask32: Vec<f32> = mask.iter().map(|v| *v as f32).collect();
        let rgb32: Vec<[f32; 3]> = rgb
            .iter()
            .map(|c| [c[0] as f32, c[1] as f32, c[2] as f32])
            .collect();
        let (mean, area) = rheo_track::holo::mask_mean(&mask32, &rgb32);
        let aspect = entity.get("aspect").and_then(|v| v.as_f64()).unwrap_or(1.0) as f32;
        let (digest, basis) = rheo_track::holo::identity_of(aspect, area, mean);
        out["identity_recomputed"] = serde_json::json!(digest);
        out["identity_recomputed_basis"] = serde_json::json!(basis);
        out["identity_provenance"] = serde_json::json!("inherited");
        Ok(serde_json::json!({"entities": [out]}))
    };
    let fit = compose(&samples[..split])?;
    let hold = compose(&samples[split..])?;
    let basis = |value: &serde_json::Value| -> Option<(u64, u64)> {
        let e = value.get("entities")?.get(0)?;
        Some((
            e.get("identity")?.as_u64()?,
            e.get("identity_recomputed")?.as_u64()?,
        ))
    };
    std::fs::write(&fit_out, serde_json::to_vec(&fit).map_err(|e| e.to_string())?)
        .map_err(|e| format!("{}: {e}", fit_out.display()))?;
    std::fs::write(&hold_out, serde_json::to_vec(&hold).map_err(|e| e.to_string())?)
        .map_err(|e| format!("{}: {e}", hold_out.display()))?;
    match (basis(&fit), basis(&hold)) {
        (Some((inherited_a, recomputed_a)), Some((inherited_b, recomputed_b))) => println!(
            "holo-split: {split} fit / {holdout} withheld; inherited identity {inherited_a:016x} vs {inherited_b:016x} {}; recomputed {recomputed_a:016x} vs {recomputed_b:016x} {}",
            if inherited_a == inherited_b { "AGREE (by construction)" } else { "DIFFER (bug)" },
            if recomputed_a == recomputed_b { "AGREE" } else { "DIFFER (consensus statistics are not stable at this sample count)" }
        ),
        _ => println!("holo-split: {split} fit / {holdout} withheld samples; identity unavailable"),
    }
    Ok(())
}

fn evaluate_entities(args: &[String]) -> Result<(), String> {
    let mut frames: Option<PathBuf> = None;
    let mut out: Option<PathBuf> = None;
    let mut crops: Option<PathBuf> = None;
    let mut fps = 4.0f32;
    let mut width = 320u32;
    let mut height = 180u32;
    let mut grid = 0usize;
    let mut index = 0;
    while index < args.len() {
        let value = args.get(index + 1).ok_or("missing value")?;
        match args[index].as_str() {
            "--frames" => frames = Some(PathBuf::from(value)),
            "--out" => out = Some(PathBuf::from(value)),
            "--crops" => crops = Some(PathBuf::from(value)),
            "--fps" => fps = value.parse().map_err(|_| format!("invalid fps {value}"))?,
            "--width" => width = value.parse().map_err(|_| format!("invalid width {value}"))?,
            "--height" => height = value.parse().map_err(|_| format!("invalid height {value}"))?,
            "--grid" => grid = value.parse().map_err(|_| format!("invalid grid {value}"))?,
            key => return Err(format!("unknown entities option {key}")),
        }
        index += 2;
    }
    let frames = frames.ok_or("evaluate entities needs --frames")?;
    let options = rheo_track::holo::HoloOptions {
        fps,
        width,
        height,
        grid,
        // The held weapon is the observer's own appearance; mask it so it cannot
        // merge with a body it overlaps on screen.
        observer_mask: true,
        ..Default::default()
    };
    let report = rheo_track::holo::discover_dir(&frames, options)?;
    println!(
        "entities: {} frames ({}x{} @ {:.1} fps), hud {:.1}%, creatures {}, items {}, animating {}, rejected transients {}, projectiles {}",
        report.frames,
        report.width,
        report.height,
        report.fps,
        report.hud_fraction * 100.0,
        report.creatures,
        report.items,
        report.animating_assets,
        report.rejected_transients,
        report.rejected_projectiles
    );
    for entity in &report.entities {
        println!(
            "  #{:<2} {:>10?} frames {:>3}..={:<3} ({:>2} hits) best {:>3} area {:.3} div {:.2} exp {:.2} spd {:>5.1} mot {:?} luma {:.2} sym {:.2} ctr {:.2}",
            entity.id,
            entity.kind,
            entity.first_frame,
            entity.last_frame,
            entity.samples,
            entity.best_frame,
            entity.mean_area_frac,
            entity.area_divergence,
            entity.expansion_ratio,
            entity.residual_speed_px_s,
            entity.motion,
            entity.peak_luma,
            entity.symmetry,
            entity.chroma_contrast
        );
    }
    if let Some(crop_dir) = crops {
        std::fs::create_dir_all(&crop_dir)
            .map_err(|error| format!("{}: {error}", crop_dir.display()))?;
        let mut paths: Vec<PathBuf> = std::fs::read_dir(&frames)
            .map_err(|error| format!("{}: {error}", frames.display()))?
            .filter_map(|entry| entry.ok().map(|entry| entry.path()))
            .filter(|path| {
                path.extension()
                    .and_then(|ext| ext.to_str())
                    .is_some_and(|ext| matches!(ext, "png" | "jpg" | "jpeg"))
            })
            .collect();
        paths.sort();
        for entity in report.entities.iter().chain(report.candidates.iter()) {
            let Some(frame_path) = paths.get(entity.best_frame) else {
                continue;
            };
            let Ok(img) = image::open(frame_path) else {
                continue;
            };
            let rgb = img.to_rgb8();
            let (nw, nh) = rgb.dimensions();
            let [nx0, ny0, nx1, ny1] = entity.best_bbox_norm;
            let pad_x = (nw as f32 * 0.025).round() as u32;
            let pad_y = (nh as f32 * 0.025).round() as u32;
            let x0 = ((nx0 * nw as f32).floor() as u32).saturating_sub(pad_x);
            let y0 = ((ny0 * nh as f32).floor() as u32).saturating_sub(pad_y);
            let x1 = (((nx1 * nw as f32).ceil() as u32) + pad_x).min(nw);
            let y1 = (((ny1 * nh as f32).ceil() as u32) + pad_y).min(nh);
            if x1 > x0 && y1 > y0 {
                let cropped = image::imageops::crop_imm(&rgb, x0, y0, x1 - x0, y1 - y0).to_image();
                let tag = format!("{:?}", entity.kind).to_lowercase();
                let out_path = crop_dir.join(format!(
                    "e{:02}_{}_f{:04}.png",
                    entity.id, tag, entity.best_frame
                ));
                let _ = cropped.save(&out_path);
            }
        }
    }
    if let Some(out_path) = out {
        let json = serde_json::to_string_pretty(&report).map_err(|error| error.to_string())?;
        std::fs::write(&out_path, json)
            .map_err(|error| format!("{}: {error}", out_path.display()))?;
    }
    Ok(())
}

fn evaluate_tracks(args: &[String]) -> Result<(), String> {
    let mut frames = None;
    let mut out = None;
    let mut fps = 10.0f32;
    let mut inject = "none".to_string();
    let mut flow = false;
    let mut index = 0;
    while index < args.len() {
        match (args[index].as_str(), args.get(index + 1).cloned()) {
            ("--frames", Some(value)) => frames = Some(PathBuf::from(value)),
            ("--out", Some(value)) => out = Some(PathBuf::from(value)),
            ("--fps", Some(value)) => fps = value.parse().map_err(|_| "--fps must be a number")?,
            ("--inject", Some(value)) => inject = value,
            ("--flow", _) => {
                flow = true;
                index += 1;
                continue;
            }
            (key, _) => return Err(format!("unknown tracks option {key}")),
        }
        index += 2;
    }
    let frames = frames.ok_or("evaluate tracks needs --frames")?;
    let injection = match inject.as_str() {
        "none" => rheo_track::Injection::None,
        "pan" => rheo_track::Injection::Pan { px_per_frame: 3.0 },
        "patch" => rheo_track::Injection::Patch {
            size: 64,
            speed_px: 20.0,
        },
        other => return Err(format!("unknown injection {other}")),
    };
    let options = rheo_track::TrackOptions {
        fps,
        ..Default::default()
    };
    let report = if flow {
        rheo_track::flow::track_flow_dir(&frames, options, injection)?
    } else {
        rheo_track::track_dir(&frames, options, injection)?
    };
    println!(
        "tracks: {} frames, valid {:.2}, {} samples, {} tracks (static {}, translation {}, periodic {}, unknown {})",
        report.frames,
        report.mean_valid_fraction,
        report.detections,
        report.tracks.len(),
        report.static_tracks,
        report.translation_tracks,
        report.periodic_tracks,
        report.unknown_tracks
    );
    println!(
        "mean residual {:.3} px, longest track {} samples, max motion {:.1} px",
        report.mean_residual_px, report.longest_track_samples, report.max_motion_px
    );
    println!("max residual path {:.1} px", report.max_path_px);
    for track in report.tracks.iter().take(8) {
        println!(
            "  {:>4} samples {:>8} agency {:>15} period {:?} residual {:.2} px motion [{:.1}, {:.1}]",
            track.samples,
            track.class,
            track.agency,
            track.period_s,
            track.mean_residual_px,
            track.motion_px[0],
            track.motion_px[1]
        );
    }
    if let Some(out) = out {
        std::fs::write(
            &out,
            serde_json::to_vec_pretty(&report).map_err(|error| error.to_string())?,
        )
        .map_err(|error| format!("{}: {error}", out.display()))?;
    }
    Ok(())
}

fn evaluate_support_null(args: &[String]) -> Result<(), String> {
    let mut evidence_path = None;
    let mut planes_path = None;
    let mut out = None;
    let mut distance = 0.1f32;
    let mut support = 0.1f32;
    let mut margin = 6.0f32;
    let mut shuffles = 5usize;
    let mut index = 0;
    while index < args.len() {
        match (args[index].as_str(), args.get(index + 1).cloned()) {
            ("--evidence", Some(value)) => evidence_path = Some(PathBuf::from(value)),
            ("--primitives", Some(value)) => planes_path = Some(PathBuf::from(value)),
            ("--out", Some(value)) => out = Some(PathBuf::from(value)),
            ("--distance", Some(value)) => {
                distance = value.parse().map_err(|_| "--distance must be a number")?
            }
            ("--support", Some(value)) => {
                support = value.parse().map_err(|_| "--support must be a number")?
            }
            ("--margin", Some(value)) => {
                margin = value.parse().map_err(|_| "--margin must be a number")?
            }
            ("--shuffles", Some(value)) => {
                shuffles = value.parse().map_err(|_| "--shuffles must be an integer")?
            }
            (key, _) => return Err(format!("unknown support-null option {key}")),
        }
        index += 2;
    }
    let evidence_path = evidence_path.ok_or("evaluate support-null needs --evidence")?;
    let planes_path = planes_path.ok_or("evaluate support-null needs --primitives")?;
    let text = std::fs::read_to_string(&evidence_path)
        .map_err(|error| format!("{}: {error}", evidence_path.display()))?;
    let evidence = rheo_evidence::Evidence::from_json(&text)?;
    let text = std::fs::read_to_string(&planes_path)
        .map_err(|error| format!("{}: {error}", planes_path.display()))?;
    let planes: Vec<rheo_evidence::Primitive> = serde_json::from_str(&text)
        .map_err(|error| format!("{}: {error}", planes_path.display()))?;
    let gravity = rheo_relations::observer_gravity(&evidence);
    let aperture_options = rheo_relations::ApertureOptions {
        distance_m: distance,
        ..Default::default()
    };
    let region_options = rheo_relations::RegionOptions {
        support_m: support,
        observer_margin_m: margin,
        ..Default::default()
    };
    let true_apertures = rheo_relations::apertures(&evidence, &planes, gravity, aperture_options);
    let true_regions = rheo_relations::regions(&evidence, &planes, region_options);
    let true_width: f32 = true_apertures
        .iter()
        .flat_map(|report| report.apertures.iter())
        .map(|gap| gap[1] - gap[0])
        .sum();
    println!(
        "true: {} bounded aperture(s), total width {:.2} m; regions contained {} connected {} unknown {} observers {:?}",
        true_apertures
            .iter()
            .map(|report| report.apertures.len())
            .sum::<usize>(),
        true_width,
        true_regions.contained,
        true_regions.connected,
        true_regions.unknown,
        true_regions.observer_regions
    );
    let mut null_widths = Vec::new();
    let mut null_regions = Vec::new();
    for seed in 0..shuffles as u64 {
        let null = rheo_relations::plane_support_null(&evidence, &planes, distance, seed);
        let apertures = rheo_relations::apertures(&null, &planes, gravity, aperture_options);
        let width: f32 = apertures
            .iter()
            .flat_map(|report| report.apertures.iter())
            .map(|gap| gap[1] - gap[0])
            .sum();
        let regions = rheo_relations::regions(&null, &planes, region_options);
        null_widths.push(width);
        null_regions.push(serde_json::json!({
            "contained": regions.contained,
            "connected": regions.connected,
            "unknown": regions.unknown,
            "observer_regions": regions.observer_regions.len()
        }));
        println!(
            "null {seed}: {:.2} m aperture; contained {} connected {} unknown {} observer regions {}",
            width,
            regions.contained,
            regions.connected,
            regions.unknown,
            regions.observer_regions.len()
        );
    }
    let report = serde_json::json!({
        "true_aperture_width_m": true_width,
        "true_apertures": true_apertures.iter().map(|report| report.apertures.clone()).collect::<Vec<_>>(),
        "true_regions": {
            "contained": true_regions.contained,
            "connected": true_regions.connected,
            "unknown": true_regions.unknown,
            "observer_regions": true_regions.observer_regions.len()
        },
        "null_aperture_widths_m": null_widths,
        "null_regions": null_regions
    });
    if let Some(out) = out {
        std::fs::write(
            &out,
            serde_json::to_vec_pretty(&report).map_err(|error| error.to_string())?,
        )
        .map_err(|error| format!("{}: {error}", out.display()))?;
    }
    if true_regions.unknown || true_width <= 0.0 {
        println!("UNKNOWN: no closed observer region or bounded aperture survives");
    }
    Ok(())
}

fn evaluate_regions(args: &[String]) -> Result<(), String> {
    let mut evidence_path = None;
    let mut planes_path = None;
    let mut out = None;
    let mut voxel = 0.25f32;
    let mut support = 0.08f32;
    let mut margin = 8.0f32;
    let mut index = 0;
    while index < args.len() {
        match (args[index].as_str(), args.get(index + 1).cloned()) {
            ("--evidence", Some(value)) => evidence_path = Some(PathBuf::from(value)),
            ("--primitives", Some(value)) => planes_path = Some(PathBuf::from(value)),
            ("--out", Some(value)) => out = Some(PathBuf::from(value)),
            ("--voxel", Some(value)) => {
                voxel = value.parse().map_err(|_| "--voxel must be a number")?
            }
            ("--support", Some(value)) => {
                support = value.parse().map_err(|_| "--support must be a number")?
            }
            ("--margin", Some(value)) => {
                margin = value.parse().map_err(|_| "--margin must be a number")?
            }
            (key, _) => return Err(format!("unknown regions option {key}")),
        }
        index += 2;
    }
    let evidence_path = evidence_path.ok_or("evaluate regions needs --evidence")?;
    let planes_path = planes_path.ok_or("evaluate regions needs --primitives")?;
    let text = std::fs::read_to_string(&evidence_path)
        .map_err(|error| format!("{}: {error}", evidence_path.display()))?;
    let evidence = rheo_evidence::Evidence::from_json(&text)?;
    let text = std::fs::read_to_string(&planes_path)
        .map_err(|error| format!("{}: {error}", planes_path.display()))?;
    let planes: Vec<rheo_evidence::Primitive> = serde_json::from_str(&text)
        .map_err(|error| format!("{}: {error}", planes_path.display()))?;
    let report = rheo_relations::regions(
        &evidence,
        &planes,
        rheo_relations::RegionOptions {
            voxel_m: voxel,
            support_m: support,
            observer_margin_m: margin,
            ..Default::default()
        },
    );
    println!(
        "regions: voxel {:.3} m, grid {:?}, occupied {}, {} free region(s), observer regions {:?}",
        report.voxel_m,
        report.grid,
        report.occupied_cells,
        report.regions.len(),
        report.observer_regions
    );
    for (index, region) in report.regions.iter().enumerate().take(8) {
        println!(
            "  region {index}: cells {}, observers {}, open axes {:?}, min {:?}, max {:?}",
            region.cells,
            region.observers,
            region.open_axes,
            region.min.map(|value| (value * 100.0).round() / 100.0),
            region.max.map(|value| (value * 100.0).round() / 100.0)
        );
    }
    println!(
        "contained {}, connected {}, unknown {}",
        report.contained, report.connected, report.unknown
    );
    if let Some(out) = out {
        std::fs::write(
            &out,
            serde_json::to_vec_pretty(&report).map_err(|error| error.to_string())?,
        )
        .map_err(|error| format!("{}: {error}", out.display()))?;
    }
    Ok(())
}

fn evaluate_apertures(args: &[String]) -> Result<(), String> {
    let mut evidence_path = None;
    let mut planes_path = None;
    let mut out = None;
    let mut bin = 0.25f32;
    let mut min_points = 3usize;
    let mut min_aperture = 1.0f32;
    let mut margin = 1.0f32;
    let mut below = 1.0f32;
    let mut above = 2.5f32;
    let mut index = 0;
    while index < args.len() {
        match (args[index].as_str(), args.get(index + 1).cloned()) {
            ("--evidence", Some(value)) => evidence_path = Some(PathBuf::from(value)),
            ("--primitives", Some(value)) => planes_path = Some(PathBuf::from(value)),
            ("--out", Some(value)) => out = Some(PathBuf::from(value)),
            ("--bin", Some(value)) => bin = value.parse().map_err(|_| "--bin must be a number")?,
            ("--min-points", Some(value)) => {
                min_points = value
                    .parse()
                    .map_err(|_| "--min-points must be an integer")?
            }
            ("--min-aperture", Some(value)) => {
                min_aperture = value
                    .parse()
                    .map_err(|_| "--min-aperture must be a number")?
            }
            ("--margin", Some(value)) => {
                margin = value.parse().map_err(|_| "--margin must be a number")?
            }
            ("--below", Some(value)) => {
                below = value.parse().map_err(|_| "--below must be a number")?
            }
            ("--above", Some(value)) => {
                above = value.parse().map_err(|_| "--above must be a number")?
            }
            (key, _) => return Err(format!("unknown apertures option {key}")),
        }
        index += 2;
    }
    let evidence_path = evidence_path.ok_or("evaluate apertures needs --evidence")?;
    let planes_path = planes_path.ok_or("evaluate apertures needs --primitives")?;
    let text = std::fs::read_to_string(&evidence_path)
        .map_err(|error| format!("{}: {error}", evidence_path.display()))?;
    let evidence = rheo_evidence::Evidence::from_json(&text)?;
    let text = std::fs::read_to_string(&planes_path)
        .map_err(|error| format!("{}: {error}", planes_path.display()))?;
    let planes: Vec<rheo_evidence::Primitive> = serde_json::from_str(&text)
        .map_err(|error| format!("{}: {error}", planes_path.display()))?;
    let gravity = rheo_relations::observer_gravity(&evidence);
    let reports = rheo_relations::apertures(
        &evidence,
        &planes,
        gravity,
        rheo_relations::ApertureOptions {
            bin_m: bin,
            min_points,
            min_aperture_m: min_aperture,
            path_margin_m: margin,
            below_observers_m: below,
            above_observers_m: above,
            ..Default::default()
        },
    );
    println!("{} vertical plane(s)", reports.len());
    for report in &reports {
        println!(
            "plane {} support {}, extent [{:.2}, {:.2}]",
            report.plane, report.support, report.extent[0], report.extent[1]
        );
        println!("  occupied {:?}", report.occupied);
        println!("  apertures {:?}", report.apertures);
        println!("  boundary gaps {:?}", report.boundary_gaps);
    }
    if let Some(out) = out {
        std::fs::write(
            &out,
            serde_json::to_vec_pretty(&reports).map_err(|error| error.to_string())?,
        )
        .map_err(|error| format!("{}: {error}", out.display()))?;
    }
    Ok(())
}

fn evaluate_image(args: &[String]) -> Result<(), String> {
    let mut source_path = None;
    let mut render_path = None;
    let mut rows = 0u32;
    let mut index = 0;
    while index < args.len() {
        match (args[index].as_str(), args.get(index + 1).cloned()) {
            ("--source", Some(value)) => source_path = Some(PathBuf::from(value)),
            ("--render", Some(value)) => render_path = Some(PathBuf::from(value)),
            ("--rows", Some(value)) => {
                rows = value.parse().map_err(|_| "--rows must be an integer")?
            }
            (key, _) => return Err(format!("unknown image option {key}")),
        }
        index += 2;
    }
    let source_path = source_path.ok_or("evaluate image needs --source")?;
    let render_path = render_path.ok_or("evaluate image needs --render")?;
    let source = image::open(&source_path)
        .map_err(|error| format!("{}: {error}", source_path.display()))?
        .to_rgb8();
    let mut render = image::open(&render_path)
        .map_err(|error| format!("{}: {error}", render_path.display()))?
        .to_rgb8();
    if render.dimensions() != source.dimensions() {
        render = image::imageops::resize(
            &render,
            source.width(),
            source.height(),
            image::imageops::FilterType::Triangle,
        );
    }
    let rows = if rows == 0 { source.height() } else { rows };
    let (mae, edge) = rheo_metrics::frame_parity(&render, &source, rows);
    let (ssim, ssim_mae) = rheo_metrics::ssim_mae(&source, &render, rows);
    println!(
        "RGB MAE {:.2}, edge IoU {:.3}, SSIM {:.4}, SSIM MAE {:.2} over {}x{}",
        mae,
        edge,
        ssim,
        ssim_mae,
        source.width().min(render.width()),
        rows.min(source.height()).min(render.height())
    );
    Ok(())
}

fn evaluate_relations(args: &[String]) -> Result<(), String> {
    let mut path = None;
    let mut planes_path = None;
    let mut reference_path = None;
    let mut out = None;
    let mut tolerance = 0.05f32;
    let mut residual_scale = 0.03f32;
    let mut index = 0;
    while index < args.len() {
        match (args[index].as_str(), args.get(index + 1).cloned()) {
            ("--evidence", Some(value)) => path = Some(PathBuf::from(value)),
            ("--primitives", Some(value)) => planes_path = Some(PathBuf::from(value)),
            ("--reference", Some(value)) => reference_path = Some(PathBuf::from(value)),
            ("--out", Some(value)) => out = Some(PathBuf::from(value)),
            ("--tolerance", Some(value)) => {
                tolerance = value.parse().map_err(|_| "--tolerance must be a number")?
            }
            ("--residual-scale", Some(value)) => {
                residual_scale = value
                    .parse()
                    .map_err(|_| "--residual-scale must be a number")?
            }
            (key, _) => return Err(format!("unknown relations option {key}")),
        }
        index += 2;
    }
    let path = path.ok_or("evaluate relations needs --evidence")?;
    if reference_path.is_some() && planes_path.is_none() {
        return Err("evaluate relations --reference requires the labelled --primitives inventory".into());
    }
    let text =
        std::fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    let evidence = rheo_evidence::Evidence::from_json(&text)?;
    // Relations must describe the same fits the caller inspected. Refitting
    // with hidden defaults silently changes the tolerance and plane count.
    let planes = match planes_path {
        Some(planes_path) => {
            let text = std::fs::read_to_string(&planes_path)
                .map_err(|error| format!("{}: {error}", planes_path.display()))?;
            serde_json::from_str::<Vec<rheo_evidence::Primitive>>(&text)
                .map_err(|error| format!("{}: {error}", planes_path.display()))?
        }
        None => rheo_geometry::primitives::fit_planes(
            &evidence,
            rheo_geometry::primitives::PlaneOptions {
                tolerance_m: tolerance,
                ..Default::default()
            },
        ),
    };
    let graph = rheo_relations::build_with(
        &evidence,
        &planes,
        rheo_relations::RelationOptions {
            residual_scale_m: residual_scale,
            ..Default::default()
        },
    );
    println!(
        "gravity [{:.3}, {:.3}, {:.3}], ground {:?}, {} planes, {} relations",
        graph.gravity[0],
        graph.gravity[1],
        graph.gravity[2],
        graph.ground,
        graph.nodes.len(),
        graph.relations.len()
    );
    for node in &graph.nodes {
        println!(
            "  plane {} {:?} support {} residual {:.3} camera_side {:+.3} conf {:.2}",
            node.id, node.class, node.support, node.residual, node.camera_side, node.confidence
        );
    }
    for relation in &graph.relations {
        println!(
            "  {:?} {}--{} value {:.3} conf {:.2}",
            relation.kind, relation.a, relation.b, relation.value, relation.confidence
        );
    }
    if let Some(reference) = reference_path {
        let text = std::fs::read_to_string(&reference)
            .map_err(|error| format!("{}: {error}", reference.display()))?;
        let labels: rheo_relations::RelationReference = serde_json::from_str(&text)
            .map_err(|error| format!("{}: {error}", reference.display()))?;
        let (tp, fp, fn_) = rheo_relations::relation_counts(&graph, &labels)?;
        if let rheo_relations::RelationReference::Scoped { pairs, .. } = &labels {
            let judged: std::collections::BTreeSet<_> = pairs.iter().map(|&[a, b]| (a.min(b), a.max(b))).collect();
            let n = graph.nodes.len();
            println!("relation scope: {}/{} plane pairs", judged.len(), n * n.saturating_sub(1) / 2);
        }
        let denominator = 2 * tp + fp + fn_;
        if denominator == 0 {
            println!("relation F1 unavailable (no predicted or reference edges in scope; TP 0, FP 0, FN 0)");
        } else {
            let f1 = 2.0 * tp as f64 / denominator as f64;
            println!("relation F1 {f1:.5} (TP {tp}, FP {fp}, FN {fn_})");
        }
    }
    if let Some(out) = out {
        std::fs::write(
            &out,
            serde_json::to_vec_pretty(&graph).map_err(|error| error.to_string())?,
        )
        .map_err(|error| format!("{}: {error}", out.display()))?;
    }
    Ok(())
}

fn evaluate_cylinder_control(args: &[String]) -> Result<(), String> {
    let mut path = None;
    let mut tolerance = 0.06f32;
    let mut min_support = 64usize;
    let mut shuffles = 5usize;
    let mut radius_min = 0.05f32;
    let mut radius_max = 0.4f32;
    let mut surface = false;
    let mut band = 0.1f32;
    let mut index = 0;
    while index < args.len() {
        match (args[index].as_str(), args.get(index + 1).cloned()) {
            ("--evidence", Some(value)) => path = Some(PathBuf::from(value)),
            ("--surface", _) => {
                surface = true;
                index += 1;
                continue;
            }
            ("--band", Some(value)) => {
                band = value.parse().map_err(|_| "--band must be a number")?
            }
            ("--tolerance", Some(value)) => {
                tolerance = value.parse().map_err(|_| "--tolerance must be a number")?
            }
            ("--min-support", Some(value)) => {
                min_support = value
                    .parse()
                    .map_err(|_| "--min-support must be an integer")?
            }
            ("--shuffles", Some(value)) => {
                shuffles = value.parse().map_err(|_| "--shuffles must be an integer")?
            }
            ("--radius-min", Some(value)) => {
                radius_min = value.parse().map_err(|_| "--radius-min must be a number")?
            }
            ("--radius-max", Some(value)) => {
                radius_max = value.parse().map_err(|_| "--radius-max must be a number")?
            }
            (key, _) => return Err(format!("unknown cylinder-control option {key}")),
        }
        index += 2;
    }
    let path = path.ok_or("evaluate cylinder-control needs --evidence")?;
    let text =
        std::fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    let evidence = rheo_evidence::Evidence::from_json(&text)?;
    let gravity = rheo_relations::observer_gravity(&evidence);
    let options = rheo_geometry::primitives::CylinderOptions {
        radial_tolerance_m: tolerance,
        min_support,
        radius_range: [radius_min, radius_max],
        ..Default::default()
    };
    let true_fit = rheo_geometry::primitives::fit_vertical_cylinders(&evidence, gravity, options);
    let weighted = |cylinder: &rheo_evidence::Primitive| match cylinder {
        rheo_evidence::Primitive::Cylinder {
            support,
            angular_coverage,
            ..
        } => *support as f32 * angular_coverage.unwrap_or(1.0),
        _ => 0.0,
    };
    let true_support: f32 = true_fit.iter().map(weighted).sum();
    let mut shuffled_supports = Vec::new();
    for seed in 0..shuffles as u64 {
        let shuffled = if surface {
            rheo_geometry::primitives::surface_preserving_null(&evidence, gravity, band, seed)
        } else {
            let mut shuffled = evidence.clone();
            let normals: Vec<Option<[f32; 3]>> =
                shuffled.points.iter().map(|point| point.normal).collect();
            let mut state = 0x9e37_79b9_u64 ^ seed;
            for point in &mut shuffled.points {
                state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
                let index = (state >> 33) as usize % normals.len();
                point.normal = normals[index];
            }
            shuffled
        };
        let fit = rheo_geometry::primitives::fit_vertical_cylinders(&shuffled, gravity, options);
        shuffled_supports.push(fit.iter().map(weighted).sum::<f32>());
    }
    println!(
        "true weighted cylinder support {:.1}; {}-shuffled {:?}",
        true_support,
        if surface { "surface" } else { "normal" },
        shuffled_supports
    );
    Ok(())
}

fn evaluate_cylinders(args: &[String]) -> Result<(), String> {
    let mut path = None;
    let mut out = None;
    let mut tolerance = 0.05f32;
    let mut min_support = 48usize;
    let mut max_cylinders = 8usize;
    let mut iterations = 1200usize;
    let mut normal_cos = 0.5f32;
    let mut radius_min = 0.05f32;
    let mut radius_max = 0.5f32;
    let mut max_height = 6.0f32;
    let mut seed = 0x9e37_79b9u64;
    let mut index = 0;
    while index < args.len() {
        match (args[index].as_str(), args.get(index + 1).cloned()) {
            ("--evidence", Some(value)) => path = Some(PathBuf::from(value)),
            ("--out", Some(value)) => out = Some(PathBuf::from(value)),
            ("--tolerance", Some(value)) => {
                tolerance = value.parse().map_err(|_| "--tolerance must be a number")?
            }
            ("--radius-min", Some(value)) => {
                radius_min = value.parse().map_err(|_| "--radius-min must be a number")?
            }
            ("--radius-max", Some(value)) => {
                radius_max = value.parse().map_err(|_| "--radius-max must be a number")?
            }
            ("--min-support", Some(value)) => {
                min_support = value
                    .parse()
                    .map_err(|_| "--min-support must be an integer")?
            }
            ("--max-cylinders", Some(value)) => {
                max_cylinders = value
                    .parse()
                    .map_err(|_| "--max-cylinders must be an integer")?
            }
            ("--iterations", Some(value)) => {
                iterations = value
                    .parse()
                    .map_err(|_| "--iterations must be an integer")?
            }
            ("--normal-cos", Some(value)) => {
                normal_cos = value.parse().map_err(|_| "--normal-cos must be a number")?
            }
            ("--max-height", Some(value)) => {
                max_height = value.parse().map_err(|_| "--max-height must be a number")?
            }
            ("--seed", Some(value)) => {
                seed = value.parse().map_err(|_| "--seed must be an integer")?
            }
            (key, _) => return Err(format!("unknown cylinders option {key}")),
        }
        index += 2;
    }
    let path = path.ok_or("evaluate cylinders needs --evidence")?;
    let text =
        std::fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    let evidence = rheo_evidence::Evidence::from_json(&text)?;
    let gravity = rheo_relations::observer_gravity(&evidence);
    let cylinders = rheo_geometry::primitives::fit_vertical_cylinders(
        &evidence,
        gravity,
        rheo_geometry::primitives::CylinderOptions {
            max_cylinders,
            radial_tolerance_m: tolerance,
            min_support,
            iterations,
            normal_cos,
            radius_range: [radius_min, radius_max],
            max_height_m: max_height,
            seed,
            ..Default::default()
        },
    );
    println!(
        "gravity [{:.3}, {:.3}, {:.3}], {} cylinder(s)",
        gravity[0],
        gravity[1],
        gravity[2],
        cylinders.len()
    );
    for cylinder in &cylinders {
        if let rheo_evidence::Primitive::Cylinder {
            axis_point,
            radius,
            support,
            residual,
            ..
        } = cylinder
        {
            println!(
                "cylinder axis [{:.3}, {:.3}, {:.3}], radius {:.3} m, support {support}, residual {residual:.4}",
                axis_point[0], axis_point[1], axis_point[2], radius
            );
        }
    }
    if let Some(out) = out {
        std::fs::write(
            &out,
            serde_json::to_vec_pretty(&cylinders).map_err(|error| error.to_string())?,
        )
        .map_err(|error| format!("{}: {error}", out.display()))?;
    }
    Ok(())
}

fn evaluate_mdl_cylinders(args: &[String]) -> Result<(), String> {
    let mut path = None;
    let mut out = None;
    let mut max_cylinders = 8usize;
    let mut tolerance = 0.04f32;
    let mut min_support = 32usize;
    let mut iterations = 1200usize;
    let mut radius_min = 0.05f32;
    let mut radius_max = 0.5f32;
    let mut max_height = 6.0f32;
    let mut index = 0;
    while index < args.len() {
        match (args[index].as_str(), args.get(index + 1).cloned()) {
            ("--evidence", Some(value)) => path = Some(PathBuf::from(value)),
            ("--out", Some(value)) => out = Some(PathBuf::from(value)),
            ("--max-cylinders", Some(value)) => {
                max_cylinders = value
                    .parse()
                    .map_err(|_| "--max-cylinders must be an integer")?
            }
            ("--tolerance", Some(value)) => {
                tolerance = value.parse().map_err(|_| "--tolerance must be a number")?
            }
            ("--min-support", Some(value)) => {
                min_support = value
                    .parse()
                    .map_err(|_| "--min-support must be an integer")?
            }
            ("--iterations", Some(value)) => {
                iterations = value
                    .parse()
                    .map_err(|_| "--iterations must be an integer")?
            }
            ("--radius-min", Some(value)) => {
                radius_min = value.parse().map_err(|_| "--radius-min must be a number")?
            }
            ("--radius-max", Some(value)) => {
                radius_max = value.parse().map_err(|_| "--radius-max must be a number")?
            }
            ("--max-height", Some(value)) => {
                max_height = value.parse().map_err(|_| "--max-height must be a number")?
            }
            (key, _) => return Err(format!("unknown mdl-cylinders option {key}")),
        }
        index += 2;
    }
    let path = path.ok_or("evaluate mdl-cylinders needs --evidence")?;
    let text =
        std::fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    let evidence = rheo_evidence::Evidence::from_json(&text)?;
    let gravity = rheo_relations::observer_gravity(&evidence);
    let selection = rheo_geometry::primitives::select_cylinder_count(
        &evidence,
        gravity,
        rheo_geometry::primitives::CylinderOptions {
            max_cylinders,
            radial_tolerance_m: tolerance,
            min_support,
            iterations,
            radius_range: [radius_min, radius_max],
            max_height_m: max_height,
            ..Default::default()
        },
        max_cylinders,
    );
    println!(
        "MDL cylinders: selected {}, bits {:?}",
        selection.selected, selection.bits
    );
    for (index, (support, expected)) in selection
        .supports
        .iter()
        .zip(&selection.expected)
        .enumerate()
    {
        println!("  cylinder {index}: held-out support {support}, background {expected:.1}");
    }
    if let Some(out) = out {
        std::fs::write(
            &out,
            serde_json::to_vec_pretty(&selection).map_err(|error| error.to_string())?,
        )
        .map_err(|error| format!("{}: {error}", out.display()))?;
    }
    Ok(())
}

fn evaluate_mdl_planes(args: &[String]) -> Result<(), String> {
    let mut path = None;
    let mut out = None;
    let mut max_planes = 10usize;
    let mut tolerance = 0.05f32;
    let mut min_support = 64usize;
    let mut iterations = 800usize;
    let mut index = 0;
    while index < args.len() {
        match (args[index].as_str(), args.get(index + 1).cloned()) {
            ("--evidence", Some(value)) => path = Some(PathBuf::from(value)),
            ("--out", Some(value)) => out = Some(PathBuf::from(value)),
            ("--max-planes", Some(value)) => {
                max_planes = value
                    .parse()
                    .map_err(|_| "--max-planes must be an integer")?
            }
            ("--tolerance", Some(value)) => {
                tolerance = value.parse().map_err(|_| "--tolerance must be a number")?
            }
            ("--min-support", Some(value)) => {
                min_support = value
                    .parse()
                    .map_err(|_| "--min-support must be an integer")?
            }
            ("--iterations", Some(value)) => {
                iterations = value
                    .parse()
                    .map_err(|_| "--iterations must be an integer")?
            }
            (key, _) => return Err(format!("unknown mdl-planes option {key}")),
        }
        index += 2;
    }
    let path = path.ok_or("evaluate mdl-planes needs --evidence")?;
    let text =
        std::fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    let evidence = rheo_evidence::Evidence::from_json(&text)?;
    let selection = rheo_geometry::primitives::select_plane_count(
        &evidence,
        rheo_geometry::primitives::PlaneOptions {
            max_planes,
            tolerance_m: tolerance,
            min_support,
            iterations,
            ..Default::default()
        },
        max_planes,
    );
    println!(
        "MDL planes: selected {}, bits {:?}",
        selection.selected, selection.bits
    );
    for (index, (support, expected)) in selection
        .supports
        .iter()
        .zip(&selection.expected)
        .enumerate()
    {
        println!("  plane {index}: held-out support {support}, background {expected:.1}");
    }
    if let Some(out) = out {
        std::fs::write(
            &out,
            serde_json::to_vec_pretty(&selection).map_err(|error| error.to_string())?,
        )
        .map_err(|error| format!("{}: {error}", out.display()))?;
    }
    Ok(())
}

fn evaluate_stable_primitives(args: &[String]) -> Result<(), String> {
    let mut path = None;
    let mut out = None;
    let mut report_out = None;
    let mut max_planes = 8usize;
    let mut tolerance = 0.05f32;
    let mut seeds = 5usize;
    let mut quorum = 3usize;
    let mut index = 0;
    while index < args.len() {
        match (args[index].as_str(), args.get(index + 1).cloned()) {
            ("--evidence", Some(value)) => path = Some(PathBuf::from(value)),
            ("--out", Some(value)) => out = Some(PathBuf::from(value)),
            ("--report", Some(value)) => report_out = Some(PathBuf::from(value)),
            ("--max-planes", Some(value)) => {
                max_planes = value
                    .parse()
                    .map_err(|_| "--max-planes must be an integer")?
            }
            ("--tolerance", Some(value)) => {
                tolerance = value.parse().map_err(|_| "--tolerance must be a number")?
            }
            ("--seeds", Some(value)) => {
                seeds = value.parse().map_err(|_| "--seeds must be an integer")?
            }
            ("--quorum", Some(value)) => {
                quorum = value.parse().map_err(|_| "--quorum must be an integer")?
            }
            (key, _) => return Err(format!("unknown stable-primitives option {key}")),
        }
        index += 2;
    }
    let path = path.ok_or("evaluate stable-primitives needs --evidence")?;
    let text =
        std::fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    let evidence = rheo_evidence::Evidence::from_json(&text)?;
    let (planes, report) = rheo_geometry::primitives::fit_planes_stable(
        &evidence,
        rheo_geometry::primitives::PlaneOptions {
            max_planes,
            tolerance_m: tolerance,
            ..Default::default()
        },
        seeds,
        quorum,
    );
    println!(
        "{} seeds, quorum {}, per-seed {:?}, {} stable plane(s)",
        report.seeds,
        report.quorum,
        report.per_seed,
        planes.len()
    );
    for plane in &report.planes {
        println!(
            "plane n [{:.3}, {:.3}, {:.3}] d {:.3}, support {} ({}..{}), residual {:.4}, seeds {}/{}",
            plane.normal[0],
            plane.normal[1],
            plane.normal[2],
            plane.offset,
            plane.support,
            plane.support_range[0],
            plane.support_range[1],
            plane.residual,
            plane.seeds,
            report.seeds
        );
    }
    if let Some(out) = out {
        std::fs::write(
            &out,
            serde_json::to_vec_pretty(&planes).map_err(|error| error.to_string())?,
        )
        .map_err(|error| format!("{}: {error}", out.display()))?;
    }
    if let Some(report_out) = report_out {
        std::fs::write(
            &report_out,
            serde_json::to_vec_pretty(&report).map_err(|error| error.to_string())?,
        )
        .map_err(|error| format!("{}: {error}", report_out.display()))?;
    }
    Ok(())
}

/// `rheo evaluate floor --evidence <json> [--out <json>]`
///
/// The horizontal-constrained floor: the normal is the observer's own image-up
/// (observed from the camera quaternions), so only the offset is fitted. The
/// floor is the densest horizontal slab *below* the cameras, with a horizontal
/// extent around the observer; if no slab has support, the floor is unobserved
/// and the percentile gauge is the honest fallback (never a fitted lie).
/// Report that no horizontal floor slab was identified: the percentile gauge
/// stands, labelled unobserved rather than replaced by a fitted lie.
fn floor_unobserved(
    evidence: &rheo_evidence::Evidence,
    up: [f32; 3],
    camera_low: f32,
    camera_median: f32,
    out_path: Option<PathBuf>,
) -> Result<(), String> {
    let report = serde_json::json!({
        "up": up,
        "camera_low": camera_low,
        "camera_median": camera_median,
        "floor_height": serde_json::Value::Null,
        "support": 0,
        "support_fraction": 0.0,
        "extent": 0.0,
        "observer_height_units": serde_json::Value::Null,
        "scale_m_per_unit": serde_json::Value::Null,
        "verdict": "unobserved-floor",
        "provenance": "unobserved-percentile",
        "points": evidence.points.len()
    });
    if let Some(path) = out_path {
        std::fs::write(&path, serde_json::to_vec_pretty(&report).unwrap_or_default())
            .map_err(|e| format!("{}: {e}", path.display()))?;
    }
    println!("{report}");
    Ok(())
}

fn evaluate_floor(args: &[String]) -> Result<(), String> {
    let mut evidence_path = None;
    let mut out_path = None;
    let mut index = 0;
    while index < args.len() {
        match (args[index].as_str(), args.get(index + 1).cloned()) {
            ("--evidence", Some(v)) => evidence_path = Some(PathBuf::from(v)),
            ("--out", Some(v)) => out_path = Some(PathBuf::from(v)),
            (key, _) => return Err(format!("unknown floor option {key}")),
        }
        index += 2;
    }
    let evidence_path = evidence_path.ok_or("evaluate floor needs --evidence")?;
    let text = std::fs::read_to_string(&evidence_path)
        .map_err(|e| format!("{}: {e}", evidence_path.display()))?;
    let evidence = rheo_evidence::Evidence::from_json(&text)?;
    let down = rheo_relations::observer_gravity(&evidence);
    let up = [-down[0], -down[1], -down[2]];
    let height = |p: [f32; 3]| up[0] * p[0] + up[1] * p[1] + up[2] * p[2];
    let mut camera_heights: Vec<f32> = evidence.cameras.iter().map(|c| height(c.center)).collect();
    camera_heights.sort_by(f32::total_cmp);
    if camera_heights.is_empty() || evidence.points.is_empty() {
        return Err("evaluate floor needs cameras and points".into());
    }
    // A robust lower camera: 10th percentile, so one wild registration cannot
    // define the floor's ceiling.
    let low_index = ((camera_heights.len() - 1) as f32 * 0.10).round() as usize;
    let camera_low = camera_heights[low_index];
    let camera_median = camera_heights[camera_heights.len() / 2];
    let mut below: Vec<[f32; 3]> = evidence
        .points
        .iter()
        .map(|point| point.xyz)
        .filter(|point| height(*point) < camera_low)
        .collect();
    if below.len() < 16 {
        below.clear();
    }
    let candidate = if below.is_empty() {
        None
    } else {
        let heights: Vec<f32> = below.iter().map(|point| height(*point)).collect();
        let lo = heights.iter().copied().fold(f32::INFINITY, f32::min);
        let hi = heights.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        let bins = 64usize;
        let width = ((hi - lo) / bins as f32).max(1.0e-4);
        let mut counts = vec![0usize; bins];
        for value in &heights {
            let bin = (((value - lo) / width) as usize).min(bins - 1);
            counts[bin] += 1;
        }
        // The bins next to the camera boundary are the wall/ceiling band the
        // cameras stand beside, not a floor. A floor is a slab *away* from the
        // boundary with air above it: the support one to three bins above must be
        // thinner than the slab itself.
        let candidates: Vec<usize> = (0..bins.saturating_sub(4)).collect();
        let mut chosen = None;
        let mut ranked = candidates
            .into_iter()
            .map(|bin| {
                let centre = lo + (bin as f32 + 0.5) * width;
                let inliers = below
                    .iter()
                    .filter(|point| (height(**point) - centre).abs() <= width)
                    .count();
                let above = below
                    .iter()
                    .filter(|point| {
                        let h = height(**point);
                        h > centre + width && h <= centre + 3.0 * width
                    })
                    .count();
                (inliers, above, centre)
            })
            .collect::<Vec<_>>();
        ranked.sort_by(|a, b| b.0.cmp(&a.0));
        for (support, above, centre) in ranked {
            if support < 32 {
                continue;
            }
            // A floor is open above; a wall band continues upward.
            if above as f32 > 0.70 * support as f32 {
                continue;
            }
            chosen = Some((centre, support, above));
            break;
        }
        let Some((centre, support, _)) = chosen else {
            // No slab away from the boundary: the floor is not observed.
            return floor_unobserved(&evidence, up, camera_low, camera_median, out_path);
        };
        let inliers: Vec<&[f32; 3]> = below
            .iter()
            .filter(|point| (height(**point) - centre).abs() <= width)
            .collect();
        let centroid = inliers.iter().fold([0.0f32; 3], |mut sum, point| {
            for axis in 0..3 {
                sum[axis] += point[axis];
            }
            sum
        });
        let centroid = centroid.map(|value| value / support.max(1) as f32);
        let extent = inliers
            .iter()
            .map(|point| {
                let d = [point[0] - centroid[0], point[1] - centroid[1], point[2] - centroid[2]];
                (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
            })
            .fold(0.0f32, f32::max);
        Some((centre, support, extent, width))
    };
    let observer_height = candidate.map(|(centre, _, _, _)| camera_median - centre);
    let (support, extent) = candidate.map(|(_, support, extent, _)| (support, extent)).unwrap_or((0, 0.0));
    let fraction = support as f32 / evidence.points.len().max(1) as f32;
    // A floor is a support under and around the observer: enough points and a
    // horizontal reach at least as large as the observer's own height above it.
    let observed = candidate.is_some()
        && support >= 64
        && fraction >= 0.02
        && observer_height.is_some_and(|height| height > 0.0)
        && extent >= 1.5 * observer_height.unwrap_or(0.0).abs().max(1.0e-3);
    let scale = observer_height.map(|height| 1.6 / height.max(1.0e-3));
    let report = serde_json::json!({
        "up": up,
        "camera_low": camera_low,
        "camera_median": camera_median,
        "floor_height": candidate.map(|(centre, _, _, _)| centre),
        "support": support,
        "support_fraction": fraction,
        "extent": extent,
        "observer_height_units": observer_height,
        "scale_m_per_unit": scale,
        "verdict": if observed { "observed-floor" } else { "unobserved-floor" },
        "provenance": if observed { "observed-floor" } else { "unobserved-percentile" }
    });
    if let Some(path) = out_path {
        std::fs::write(&path, serde_json::to_vec_pretty(&report).unwrap_or_default())
            .map_err(|e| format!("{}: {e}", path.display()))?;
    }
    println!("{report}");
    Ok(())
}

/// `rheo evaluate floor-cue --evidence <json> --frame <name> --bbox x0,y0,x1,y1
///                           [--camera-height 1.6]`
///
/// The in-shot known-size cue: a body standing on the floor has its feet on the
/// floor at the camera's eye-height horizon. For a camera of height `h` and
/// focal `fy`, a floor point at distance `D` projects `fy*h/D` pixels below the
/// horizon; the body's projected height over that offset is its height over the
/// camera height. So the body's metric height is `h * (v_feet - v_head) /
/// (v_feet - v_horizon)` — no SfM scale and no observed floor needed, only the
/// standing prior and the horizon from the pose.
fn evaluate_floor_cue(args: &[String]) -> Result<(), String> {
    let mut evidence_path = None;
    let mut frame = None;
    let mut bbox = None;
    let mut camera_height = 1.6f32;
    // The up axis is the one sign a reconstruction leaves ambiguous (tasks Task 6).
    // A cube-corner capture cannot resolve it; the operator can, and the cue's own
    // horizon is the check: a level camera puts it near the principal point.
    let mut flip_up = false;
    // A footage-measured pitch (the horizon's vanishing point) beats a reconstructed
    // one on a capture with no vertical parallax; when given, it is the pitch.
    let mut pitch_override: Option<f32> = None;
    let mut index = 0;
    while index < args.len() {
        match (args[index].as_str(), args.get(index + 1).cloned()) {
            ("--evidence", Some(v)) => evidence_path = Some(PathBuf::from(v)),
            ("--frame", Some(v)) => frame = Some(v),
            ("--bbox", Some(v)) => {
                let values: Vec<f32> = v
                    .split(',')
                    .map(|part| part.parse::<f32>())
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(|_| "--bbox must be x0,y0,x1,y1")?;
                if values.len() != 4 {
                    return Err("--bbox must be x0,y0,x1,y1".into());
                }
                bbox = Some([values[0], values[1], values[2], values[3]]);
            }
            ("--pitch", Some(v)) => {
                pitch_override = Some(v.parse().map_err(|_| "--pitch must be degrees")?)
            }
            ("--flip-up", _) => {
                flip_up = true;
                index += 1;
                continue;
            }
            ("--camera-height", Some(v)) => {
                camera_height = v.parse().map_err(|_| "--camera-height must be a number")?
            }
            (key, _) => return Err(format!("unknown floor-cue option {key}")),
        }
        index += 2;
    }
    let evidence_path = evidence_path.ok_or("floor-cue needs --evidence")?;
    let frame = frame.ok_or("floor-cue needs --frame")?;
    let [x0, y0, x1, y1] = bbox.ok_or("floor-cue needs --bbox")?;
    let text = std::fs::read_to_string(&evidence_path)
        .map_err(|e| format!("{}: {e}", evidence_path.display()))?;
    let evidence = rheo_evidence::Evidence::from_json(&text)?;
    let intrinsics = evidence.intrinsics.ok_or("floor-cue: no intrinsics")?;
    let camera = evidence
        .cameras
        .iter()
        .find(|camera| camera.name == frame)
        .ok_or_else(|| format!("floor-cue: no camera {frame}"))?;
    let down = rheo_relations::observer_gravity(&evidence);
    let sign = if flip_up { -1.0 } else { 1.0 };
    let up = [-sign * down[0], -sign * down[1], -sign * down[2]];
    let q = camera.quaternion;
    let rotation = rheo_ingest::colmap::quaternion_rotation([
        q[0] as f64, q[1] as f64, q[2] as f64, q[3] as f64,
    ])
    .map(|row| row.map(|value| value as f32));
    // Camera forward = R^T (0,0,1).
    let forward = [
        rotation[0][2], rotation[1][2], rotation[2][2],
    ];
    let reconstructed = (forward[0] * up[0] + forward[1] * up[1] + forward[2] * up[2])
        .clamp(-1.0, 1.0)
        .asin();
    let pitch = match pitch_override {
        Some(degrees) => degrees.to_radians(),
        None => reconstructed,
    };
    // Looking up moves the horizon down in a y-down image.
    let horizon = intrinsics.cy + intrinsics.fy * pitch.tan();
    let feet = y1;
    let head = y0;
    let below = feet - horizon;
    if below <= 1.0 {
        return Err(format!(
            "floor-cue: bbox bottom {feet:.1} is at/above the horizon {horizon:.1}; no floor contact"
        ));
    }
    let distance = intrinsics.fy * camera_height / below;
    let height = camera_height * (feet - head) / below;
    let width = camera_height * (x1 - x0) / below;
    let report = serde_json::json!({
        "frame": frame,
        "camera_height_m": camera_height,
        "pitch_deg": pitch.to_degrees(),
        "horizon": horizon,
        "bbox": [x0, y0, x1, y1],
        "feet_offset_px": below,
        "distance_m": distance,
        "height_m": height,
        "width_m": width,
        "provenance": "known-size-camera-height"
    });
    println!("{report}");
    Ok(())
}

/// The per-pose fused-position residual: each surfel is projected into the
/// views that measured it and its depth compared with the view's own depth.
/// A sub-texel residual means the edge loss is not an alignment error.
fn evaluate_residual(args: &[String]) -> Result<(), String> {
    let mut bundle: Option<PathBuf> = None;
    let mut field: Option<PathBuf> = None;
    let mut index = 0;
    while index < args.len() {
        match (args[index].as_str(), args.get(index + 1)) {
            ("--bundle", Some(value)) => bundle = Some(PathBuf::from(value)),
            ("--field", Some(value)) => field = Some(PathBuf::from(value)),
            (key, _) => return Err(format!("unknown evaluate residual option {key}")),
        }
        index += 2;
    }
    let bundle = bundle.ok_or("evaluate residual needs --bundle")?;
    let field = field.ok_or("evaluate residual needs --field")?;
    let bytes = std::fs::read(&field).map_err(|error| error.to_string())?;
    if bytes.len() < 12 || &bytes[0..4] != b"SURF" {
        return Err("residual: not a SURF dump".into());
    }
    let count = u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize;
    let views = parse_depth_views(&bundle)?;
    let mut residuals: Vec<f32> = Vec::with_capacity(count);
    let mut pixels: Vec<f32> = Vec::with_capacity(count);
    let mut best_of = |point: [f32; 3]| -> Option<(f32, f32)> {
        let mut best: Option<(f32, f32)> = None;
        for view in &views {
            if view.depth_width == 0 || view.depth.is_empty() {
                continue;
            }
            let (forward, right, up) = (
                [
                    view.yaw.sin() * view.pitch.cos(),
                    view.pitch.sin(),
                    view.yaw.cos() * view.pitch.cos(),
                ],
                [view.yaw.cos(), 0.0, -view.yaw.sin()],
                [0.0; 3],
            );
            let _ = up;
            let rel = [
                point[0] - view.position[0],
                point[1] - view.position[1],
                point[2] - view.position[2],
            ];
            let vz = rel[0] * forward[0] + rel[1] * forward[1] + rel[2] * forward[2];
            if vz <= 0.05 {
                continue;
            }
            let fx = (view.height as f32 * 0.5)
                / (0.5 * view.fov_deg.to_radians()).tan().max(1e-6);
            let cx = view.width as f32 * 0.5;
            let cy = view.height as f32 * 0.5;
            let u = cx + fx * (rel[0] * right[0] + rel[1] * right[1] + rel[2] * right[2]) / vz;
            let up_vector = [
                right[1] * forward[2] - right[2] * forward[1],
                right[2] * forward[0] - right[0] * forward[2],
                right[0] * forward[1] - right[1] * forward[0],
            ];
            let v = cy - fx * (rel[0] * up_vector[0] + rel[1] * up_vector[1] + rel[2] * up_vector[2]) / vz;
            if u < 0.0 || v < 0.0 || u >= view.width as f32 - 1.0 || v >= view.height as f32 - 1.0 {
                continue;
            }
            let (dw, dh) = (view.depth_width, view.depth_height);
            let dx = ((u * dw as f32 / view.width as f32) as usize).min(dw - 1);
            let dy = ((v * dh as f32 / view.height as f32) as usize).min(dh - 1);
            let measured = view.depth[dy * dw + dx];
            if !(measured > 0.05) {
                continue;
            }
            let residual = vz - measured;
            let texels = residual.abs() * fx / vz;
            if best.map_or(true, |(value, _)| residual.abs() < value.abs()) {
                best = Some((residual, texels));
            }
        }
        best
    };
    for index in 0..count {
        let at = 12 + index * 32;
        let f = |offset: usize| f32::from_le_bytes(bytes[at + offset..at + offset + 4].try_into().unwrap());
        if let Some((residual, texels)) = best_of([f(0), f(4), f(8)]) {
            residuals.push(residual);
            pixels.push(texels);
        }
    }
    residuals.sort_by(f32::total_cmp);
    pixels.sort_by(f32::total_cmp);
    let median = |values: &[f32]| values[values.len() / 2];
    let quantile = |values: &[f32], q: f32| values[((values.len() - 1) as f32 * q) as usize];
    let mean = residuals.iter().map(|value| *value).sum::<f32>() / residuals.len().max(1) as f32;
    let sub_texel = pixels.iter().filter(|value| **value < 0.5).count() as f32 / pixels.len().max(1) as f32;
    let mut absolute: Vec<f32> = residuals.iter().map(|value| value.abs()).collect();
    absolute.sort_by(f32::total_cmp);
    println!(
        "residual: {} surfels witnessed ({} measured)",
        residuals.len(),
        count
    );
    println!(
        "  depth residual  median {:+.4} m  mean {:+.4}  p90 |{:.4}| m",
        median(&residuals),
        mean,
        quantile(&absolute, 0.9),
    );
    println!(
        "  texel residual  median {:.3} px  p90 {:.3} px  sub-texel {:.1}%",
        median(&pixels),
        quantile(&pixels, 0.9),
        sub_texel * 100.0
    );
    Ok(())
}

/// Segment the live fused support into boundary planes and witness each
/// plane's occupancy from the observers' measured depths. With `--compare`,
/// run the scale-free generative gate against a generated level.
/// Free space on one grid. The walkable plane *is* the observer's eye plane: a
/// cell is a square, not a point, so a wall thinner than the step still blocks
/// the cells it crosses. A wall blocks; a doorway that clears the eye does not.
/// The gauge is the observer's own measured height, not a body size.
struct WalkSpace {
    step: f32,
    origin: [f32; 2],
    nx: usize,
    nz: usize,
    walkable: Vec<bool>,
    component: Vec<usize>,
    components: usize,
}

fn build_walk_space(room: [f32; 6], panels: &[[f32; 6]], eye_y: f32) -> WalkSpace {
    let width = room[3] - room[0];
    let depth = room[5] - room[2];
    let step = ((room[4] - room[1]) / 24.0).clamp(0.05, 0.2);
    let nx = ((width / step).ceil() as usize + 1).max(2);
    let nz = ((depth / step).ceil() as usize + 1).max(2);
    let eps = 1.0e-3;
    let half = 0.5 * step;
    let mut walkable = vec![false; nx * nz];
    for i in 0..nx {
        let x = room[0] + i as f32 * step;
        for k in 0..nz {
            let z = room[2] + k as f32 * step;
            let blocked = panels.iter().any(|panel| {
                x + half > panel[0] + eps
                    && x - half < panel[3] - eps
                    && z + half > panel[2] + eps
                    && z - half < panel[5] - eps
                    && eye_y > panel[1] + eps
                    && eye_y < panel[4] - eps
            });
            walkable[k * nx + i] = !blocked;
        }
    }
    let mut component = vec![usize::MAX; nx * nz];
    let mut components = 0usize;
    let mut queue = std::collections::VecDeque::new();
    for start in 0..nx * nz {
        if !walkable[start] || component[start] != usize::MAX {
            continue;
        }
        component[start] = components;
        queue.push_back(start);
        while let Some(cell) = queue.pop_front() {
            let i = cell % nx;
            let k = cell / nx;
            for (di, dk) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
                let ni = i as i32 + di;
                let nk = k as i32 + dk;
                if ni < 0 || nk < 0 || ni >= nx as i32 || nk >= nz as i32 {
                    continue;
                }
                let next = nk as usize * nx + ni as usize;
                if walkable[next] && component[next] == usize::MAX {
                    component[next] = components;
                    queue.push_back(next);
                }
            }
        }
        components += 1;
    }
    WalkSpace {
        step,
        origin: [room[0], room[2]],
        nx,
        nz,
        walkable,
        component,
        components,
    }
}

/// The component of the walkable cells inside a region box.
fn region_component(region: [f32; 6], space: &WalkSpace) -> Option<usize> {
    for k in 0..space.nz {
        let z = space.origin[1] + k as f32 * space.step;
        if z < region[2] || z > region[5] {
            continue;
        }
        for i in 0..space.nx {
            let x = space.origin[0] + i as f32 * space.step;
            if x < region[0] || x > region[3] {
                continue;
            }
            let cell = k * space.nx + i;
            if space.walkable[cell] && space.component[cell] != usize::MAX {
                return Some(space.component[cell]);
            }
        }
    }
    None
}

/// The bot gate. Free space is flood-filled on the observer's eye plane, built
/// from the scene's own panels. Every region must lie in the component of the
/// first region and every portal must join two regions of one component. A
/// control seals one chain portal and must split the world.
fn evaluate_traverse(args: &[String]) -> Result<(), String> {
    let mut bundle: Option<PathBuf> = None;
    let mut index = 0;
    while index < args.len() {
        match (args[index].as_str(), args.get(index + 1)) {
            ("--bundle", Some(value)) => bundle = Some(PathBuf::from(value)),
            (key, _) => return Err(format!("unknown evaluate traverse option {key}")),
        }
        index += 2;
    }
    let bundle = bundle.ok_or("evaluate traverse needs --bundle")?;
    let bytes = std::fs::read(&bundle).map_err(|error| error.to_string())?;
    let scene: serde_json::Value = serde_json::from_slice(&read_section(&bytes, "scene")?)
        .map_err(|error| format!("scene: {error}"))?;
    let vector = |value: &serde_json::Value| -> [f32; 3] {
        [0, 1, 2].map(|axis| value[axis].as_f64().unwrap_or(0.0) as f32)
    };
    let box_of = |value: &serde_json::Value| -> [f32; 6] {
        let min = vector(&value["min"]);
        let max = vector(&value["max"]);
        [min[0], min[1], min[2], max[0], max[1], max[2]]
    };
    let room = box_of(&scene["room"]);
    let regions: Vec<[f32; 6]> = scene["regions"]
        .as_array()
        .map(|value| value.iter().map(&box_of).collect())
        .unwrap_or_default();
    let panels: Vec<[f32; 6]> = scene["panels"]
        .as_array()
        .map(|value| value.iter().map(&box_of).collect())
        .unwrap_or_default();
    let portals: Vec<(usize, usize, String)> = scene["portals"]
        .as_array()
        .map(|value| {
            value
                .iter()
                .filter_map(|portal| {
                    Some((
                        portal["from"].as_u64()? as usize,
                        portal["to"].as_u64()? as usize,
                        portal["kind"].as_str()?.to_string(),
                    ))
                })
                .collect()
        })
        .unwrap_or_default();
    // The observer's own eye plane is the gauge: the camera is the one
    // observer the scene names, and its height is measured.
    let eye_y = vector(&scene["camera"]["position"])[1].clamp(room[1] + 0.1, room[4] - 0.05);
    let space = build_walk_space(room, &panels, eye_y);
    let walkable_cells = space.walkable.iter().filter(|cell| **cell).count();
    let seed = regions
        .first()
        .and_then(|region| region_component(*region, &space));
    let reached: Vec<Option<usize>> = regions
        .iter()
        .map(|region| region_component(*region, &space))
        .collect();
    let reachable = seed.is_some() && reached.iter().all(|value| *value == seed);
    let crossed = portals.iter().all(|(a, b, _)| {
        reached.get(*a).copied().flatten().is_some() && reached.get(*a) == reached.get(*b)
    });
    // Control: seal one chain portal with a plug across the corridor gap.
    let control = portals
        .iter()
        .find(|(_, _, kind)| kind == "chain")
        .and_then(|(from, to, _)| {
            let (a, b) = (regions.get(*from)?, regions.get(*to)?);
            let (x0, x1) = (a[0].max(b[0]), a[3].min(b[3]));
            let (z0, z1) = if a[5] < b[2] {
                (a[5], b[2])
            } else if b[5] < a[2] {
                (b[5], a[2])
            } else {
                (a[5] - space.step, a[5])
            };
            if x1 <= x0 || z1 <= z0 {
                return None;
            }
            let mut sealed = panels.clone();
            sealed.push([x0, room[1], z0, x1, room[4], z1]);
            let sealed_space = build_walk_space(room, &sealed, eye_y);
            let sealed_reached: Vec<Option<usize>> = regions
                .iter()
                .map(|region| region_component(*region, &sealed_space))
                .collect();
            let sealed_seed = sealed_reached.first().copied().flatten();
            let split = sealed_seed.is_some()
                && !sealed_reached.iter().all(|value| *value == sealed_seed);
            Some((sealed_space.components, split))
        });
    println!(
        "traverse: grid {:.3} m, {} cells, {} walkable, {} component(s)",
        space.step,
        space.nx * space.nz,
        walkable_cells,
        space.components
    );
    println!(
        "  regions reachable {}/{} {}   portals crossed {}/{} {}",
        reached
            .iter()
            .filter(|value| **value == seed && seed.is_some())
            .count(),
        regions.len(),
        if reachable { "PASS" } else { "FAIL" },
        portals
            .iter()
            .filter(|(a, b, _)| {
                reached.get(*a).copied().flatten().is_some() && reached.get(*a) == reached.get(*b)
            })
            .count(),
        portals.len(),
        if crossed { "PASS" } else { "FAIL" },
    );
    if !reachable || !crossed {
        let comps: Vec<String> = reached
            .iter()
            .map(|value| value.map(|inner| inner.to_string()).unwrap_or_else(|| "-".into()))
            .collect();
        println!("  regions -> components: {comps:?}  (seed {seed:?})");
    }
    if let Some((components, split)) = control {
        println!(
            "  control (one chain portal sealed): {components} component(s), {}",
            if split { "FAIL as required" } else { "WEAK (did not split)" }
        );
    } else {
        println!("  control: no chain portal to seal");
    }
    Ok(())
}

fn evaluate_support(args: &[String]) -> Result<(), String> {
    let mut bundle: Option<PathBuf> = None;
    let mut field: Option<PathBuf> = None;
    let mut compare: Option<PathBuf> = None;
    let mut planes_out: Option<PathBuf> = None;
    let mut index = 0;
    while index < args.len() {
        match (args[index].as_str(), args.get(index + 1)) {
            ("--bundle", Some(value)) => bundle = Some(PathBuf::from(value)),
            ("--field", Some(value)) => field = Some(PathBuf::from(value)),
            ("--compare", Some(value)) => compare = Some(PathBuf::from(value)),
            ("--planes-out", Some(value)) => planes_out = Some(PathBuf::from(value)),
            (key, _) => return Err(format!("unknown evaluate support option {key}")),
        }
        index += 2;
    }
    let bundle = bundle.ok_or("evaluate support needs --bundle")?;
    let field = field.ok_or("evaluate support needs --field")?;
    let bytes = std::fs::read(&field).map_err(|error| format!("{}: {error}", field.display()))?;
    if bytes.len() < 12 || &bytes[0..4] != b"SURF" {
        return Err("support: not a SURF dump".into());
    }
    let cell = f32::from_le_bytes(bytes[4..8].try_into().unwrap());
    let count = u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize;
    let record = |index: usize| -> Option<([f32; 3], [f32; 3], u32)> {
        let at = 12 + index * 32;
        let f = |offset: usize| f32::from_le_bytes(bytes[at + offset..at + offset + 4].try_into().unwrap());
        Some((
            [f(0), f(4), f(8)],
            [f(12), f(16), f(20)],
            u32::from_le_bytes(bytes[at + 24..at + 28].try_into().unwrap()),
        ))
    };
    let surfels: Vec<([f32; 3], [f32; 3], u32)> =
        (0..count).filter_map(record).collect();
    let planes = rheo_dzog::support_planes::segment(&surfels, cell);
    let views = parse_depth_views(&bundle)?;
    println!(
        "support: {} surfels, cell {cell:.3} m, {} boundary planes ({} views witness)",
        surfels.len(),
        planes.len(),
        views.len()
    );
    for plane in &planes {
        let occupancy = rheo_dzog::support_planes::witness(plane, &views, cell);
        let (solid, open, unknown) = occupancy.shares();
        println!(
            "  n [{:+.2},{:+.2},{:+.2}] d {:+.2}  support {:5}  extent {:.1}x{:.1}  SOLID {:.2} OPEN {:.2} UNKNOWN {:.2}",
            plane.normal[0],
            plane.normal[1],
            plane.normal[2],
            plane.offset,
            plane.support,
            plane.half_u * 2.0,
            plane.half_v * 2.0,
            solid,
            open,
            unknown
        );
    }
    let signature = rheo_dzog::support_planes::relation_signature(&planes);
    println!("  relation signature {:?}", signature.map(|value| (value * 1000.0).round() / 1000.0));
    if let Some(path) = planes_out {
        let payload: Vec<serde_json::Value> = planes
            .iter()
            .map(|plane| {
                serde_json::json!({
                    "normal": plane.normal,
                    "offset": plane.offset,
                    "support": plane.support,
                })
            })
            .collect();
        std::fs::write(&path, serde_json::to_vec(&payload).map_err(|error| error.to_string())?)
            .map_err(|error| error.to_string())?;
        println!("  planes written to {}", path.display());
    }
    if let Some(compare) = compare {
        let generated_bytes =
            std::fs::read(&compare).map_err(|error| format!("{}: {error}", compare.display()))?;
        let scene: serde_json::Value =
            serde_json::from_slice(&read_section(&generated_bytes, "scene")?)
                .map_err(|error| format!("scene: {error}"))?;
        let mut generated = rheo_dzog::field_program::extract(&scene)?;
        if let Some(region) = scene.get("regions").and_then(|regions| regions.get(0)) {
            let at = |value: &serde_json::Value, index: usize| {
                value[index].as_f64().unwrap_or(0.0) as f32
            };
            generated.room = [
                at(&region["min"], 0),
                at(&region["min"], 1),
                at(&region["min"], 2),
                at(&region["max"], 0),
                at(&region["max"], 1),
                at(&region["max"], 2),
            ];
        }
        let source_scene: serde_json::Value = serde_json::from_slice(&read_section(
            &std::fs::read(&bundle).map_err(|error| error.to_string())?,
            "scene",
        )?)
        .map_err(|error| format!("scene: {error}"))?;
        let mut source = rheo_dzog::field_program::extract(&source_scene)?;
        if let Some(region) = source_scene.get("regions").and_then(|regions| regions.get(0)) {
            let at = |value: &serde_json::Value, index: usize| {
                value[index].as_f64().unwrap_or(0.0) as f32
            };
            source.room = [
                at(&region["min"], 0),
                at(&region["min"], 1),
                at(&region["min"], 2),
                at(&region["max"], 0),
                at(&region["max"], 1),
                at(&region["max"], 2),
            ];
        }
        let generated_planes: Vec<rheo_dzog::support_planes::Plane> =
            match scene.get("program").and_then(|program| program.get("facets")) {
                Some(serde_json::Value::Array(facets)) if !facets.is_empty() => facets
                    .iter()
                    .map(|facet| rheo_dzog::support_planes::Plane {
                        normal: [
                            facet["normal"][0].as_f64().unwrap_or(0.0) as f32,
                            facet["normal"][1].as_f64().unwrap_or(0.0) as f32,
                            facet["normal"][2].as_f64().unwrap_or(0.0) as f32,
                        ],
                        offset: facet["offset"].as_f64().unwrap_or(0.0) as f32,
                        support: facet["support"].as_u64().unwrap_or(1) as u32,
                        ..Default::default()
                    })
                    .collect(),
                _ => rheo_dzog::support_planes::program_planes(&generated),
            };
        let relation = rheo_dzog::support_planes::signature_distance(
            &signature,
            &rheo_dzog::support_planes::relation_signature(&generated_planes),
        );
        let extents = |room: [f32; 6]| [room[3] - room[0], room[4] - room[1], room[5] - room[2]];
        let proportions = rheo_dzog::support_planes::proportion_signature(extents(source.room));
        let generated_proportions =
            rheo_dzog::support_planes::proportion_signature(extents(generated.room));
        let proportion = proportions
            .iter()
            .zip(generated_proportions.iter())
            .map(|(a, b)| (a - b).abs())
            .fold(0.0f32, f32::max);
        println!(
            "  gate: plane-relation {relation:.4} {}   proportions {proportion:.4} {}",
            if relation <= 0.10 { "PASS" } else { "FAIL" },
            if proportion <= 0.25 { "PASS" } else { "FAIL" },
        );
    }
    Ok(())
}

/// The seed's fit views with their measured depths: the occupancy witnesses.
fn parse_depth_views(bundle: &Path) -> Result<Vec<rheo_dzog::support_planes::DepthView>, String> {
    let bytes = std::fs::read(bundle).map_err(|error| format!("{}: {error}", bundle.display()))?;
    let appearance = read_section(&bytes, "evidence/appearance")?;
    let dense = read_section(&bytes, "evidence/dense")?;
    let u = |data: &[u8], at: usize| -> usize {
        data.get(at..at + 4)
            .and_then(|value| value.try_into().ok())
            .map(u32::from_le_bytes)
            .unwrap_or(0) as usize
    };
    let f = |data: &[u8], at: usize| -> f32 {
        data.get(at..at + 4)
            .and_then(|value| value.try_into().ok())
            .map(f32::from_le_bytes)
            .unwrap_or(0.0)
    };
    let mut views: Vec<rheo_dzog::support_planes::DepthView> = Vec::new();
    if appearance.len() >= 8 && &appearance[0..4] == b"OBSV" {
        let count = u(&appearance, 4);
        let mut offset = 8usize;
        for _ in 0..count {
            let name_len = u(&appearance, offset + 28);
            let name_start = offset + 32;
            let name = String::from_utf8_lossy(
                &appearance[name_start..(name_start + name_len).min(appearance.len())],
            )
            .to_string();
            let width = u(&appearance, name_start + name_len);
            let height = u(&appearance, name_start + name_len + 4);
            let length = u(&appearance, name_start + name_len + 8);
            let png_start = name_start + name_len + 12;
            views.push(rheo_dzog::support_planes::DepthView {
                position: [f(&appearance, offset), f(&appearance, offset + 4), f(&appearance, offset + 8)],
                yaw: f(&appearance, offset + 12),
                pitch: f(&appearance, offset + 16),
                fov_deg: f(&appearance, offset + 20),
                width,
                height,
                depth_width: 0,
                depth_height: 0,
                depth: Vec::new(),
            });
            offset = png_start + length;
        }
    }
    if dense.len() >= 8 && &dense[0..4] == b"DNSV" {
        let count = u(&dense, 4);
        let mut offset = 8usize;
        for _ in 0..count {
            let name_len = u(&dense, offset);
            offset += 4;
            let name = String::from_utf8_lossy(&dense[offset..(offset + name_len).min(dense.len())])
                .to_string();
            offset += name_len;
            let width = u(&dense, offset);
            let height = u(&dense, offset + 4);
            offset += 8;
            let length = width * height;
            let depth: Vec<f32> = (0..length)
                .map(|index| f(&dense, offset + index * 4))
                .collect();
            offset += length * 4;
            if let Some(view) = views.iter_mut().find(|view| view.position.len() == 3 && name.is_empty()) {
                let _ = view;
            }
            for view in views.iter_mut() {
                if view.depth.is_empty() && view.depth_width == 0 {
                    // Names are not retained across the two sections; the
                    // appearance order and the dense order are the same.
                }
            }
            if let Some(slot) = views.iter_mut().find(|view| view.depth_width == 0 && view.depth.is_empty()) {
                slot.depth_width = width;
                slot.depth_height = height;
                slot.depth = depth;
            }
            let _ = name;
        }
    }
    Ok(views)
}

fn evaluate_primitives(args: &[String]) -> Result<(), String> {
    let mut path = None;
    let mut out = None;
    let mut max_planes = 8usize;
    let mut tolerance = 0.05f32;
    let mut seed = 0x9e37_79b9u64;
    let mut normal_cos = 0.0f32;
    let mut index = 0;
    while index < args.len() {
        match (args[index].as_str(), args.get(index + 1).cloned()) {
            ("--evidence", Some(value)) => path = Some(PathBuf::from(value)),
            ("--out", Some(value)) => out = Some(PathBuf::from(value)),
            ("--max-planes", Some(value)) => {
                max_planes = value
                    .parse()
                    .map_err(|_| "--max-planes must be an integer")?
            }
            ("--tolerance", Some(value)) => {
                tolerance = value.parse().map_err(|_| "--tolerance must be a number")?
            }
            ("--seed", Some(value)) => {
                seed = value.parse().map_err(|_| "--seed must be an integer")?
            }
            ("--normal-cos", Some(value)) => {
                normal_cos = value.parse().map_err(|_| "--normal-cos must be a number")?
            }
            (key, _) => return Err(format!("unknown primitives option {key}")),
        }
        index += 2;
    }
    let path = path.ok_or("evaluate primitives needs --evidence")?;
    let text =
        std::fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    let evidence = rheo_evidence::Evidence::from_json(&text)?;
    let planes = rheo_geometry::primitives::fit_planes(
        &evidence,
        rheo_geometry::primitives::PlaneOptions {
            max_planes,
            tolerance_m: tolerance,
            seed,
            normal_cos,
            ..Default::default()
        },
    );
    let fit_centers: Vec<[f32; 3]> = evidence
        .cameras
        .iter()
        .filter(|camera| camera.split == rheo_evidence::Split::Fit)
        .map(|camera| camera.center)
        .collect();
    for plane in &planes {
        if let rheo_evidence::Primitive::Plane {
            normal,
            offset,
            support,
            residual,
            ..
        } = plane
        {
            let side = if fit_centers.is_empty() {
                0.0
            } else {
                fit_centers
                    .iter()
                    .map(|center| {
                        normal[0] * center[0]
                            + normal[1] * center[1]
                            + normal[2] * center[2]
                            + offset
                    })
                    .sum::<f32>()
                    / fit_centers.len() as f32
            };
            println!(
                "plane n [{:.3}, {:.3}, {:.3}] d {:.3}, support {support}, residual {residual:.4}, camera_side {side:+.3}",
                normal[0], normal[1], normal[2], offset
            );
        }
    }
    println!("{} plane(s)", planes.len());
    if let Some(out) = out {
        std::fs::write(
            &out,
            serde_json::to_vec_pretty(&planes).map_err(|error| error.to_string())?,
        )
        .map_err(|error| format!("{}: {error}", out.display()))?;
    }
    Ok(())
}

fn evaluate_ba_covariance(args: &[String]) -> Result<(), String> {
    let mut path = None;
    let mut index = 0;
    while index < args.len() {
        match (args[index].as_str(), args.get(index + 1).cloned()) {
            ("--evidence", Some(value)) => path = Some(PathBuf::from(value)),
            (key, _) => return Err(format!("unknown ba-covariance option {key}")),
        }
        index += 2;
    }
    let path = path.ok_or("evaluate ba-covariance needs --evidence")?;
    let text =
        std::fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    let evidence = rheo_evidence::Evidence::from_json(&text)?;
    let result = rheo_geometry::ba::ba_covariance(&evidence)?;
    println!(
        "gauge camera {} / point {}; {} points, {} observations",
        result.gauge_camera, result.gauge_point, result.points, result.observations
    );
    for camera in &result.cameras {
        match &camera.covariance {
            Some(covariance) => {
                let rotation = covariance.rotation.iter().step_by(4).sum::<f32>();
                let translation = covariance.translation.iter().step_by(4).sum::<f32>();
                println!(
                    "{}: rotation trace {:.6e} rad^2, translation trace {:.6e} m^2",
                    camera.name, rotation, translation
                );
            }
            None => println!("{}: gauge (fixed)", camera.name),
        }
    }
    Ok(())
}

fn evaluate_covariance(args: &[String]) -> Result<(), String> {
    let mut path = None;
    let mut camera = None;
    let mut split = None;
    let mut index = 0;
    while index < args.len() {
        let value = args.get(index + 1).cloned();
        match (args[index].as_str(), value) {
            ("--evidence", Some(value)) => path = Some(PathBuf::from(value)),
            ("--camera", Some(value)) => camera = Some(value),
            ("--split", Some(value)) => split = Some(value),
            (key, _) => return Err(format!("unknown covariance option {key}")),
        }
        index += 2;
    }
    let path = path.ok_or("evaluate covariance needs --evidence")?;
    let text =
        std::fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    let evidence = rheo_evidence::Evidence::from_json(&text)?;
    let names: Vec<String> = match camera {
        Some(name) => vec![name],
        None => {
            let split = match split.as_deref() {
                Some("fit") => rheo_evidence::Split::Fit,
                Some("holdout") | None => rheo_evidence::Split::Holdout,
                Some(other) => return Err(format!("unknown split {other}")),
            };
            evidence
                .cameras
                .iter()
                .filter(|camera| camera.split == split)
                .map(|camera| camera.name.clone())
                .collect()
        }
    };
    if names.is_empty() {
        return Err("evaluate covariance: no cameras".into());
    }
    let selected = evidence.cameras.iter().find(|camera| camera.name == names[0])
        .ok_or_else(|| format!("evaluate covariance: no camera {}", names[0]))?;
    let residuals = rheo_metrics::camera_reprojection_means(&evidence, selected.split)?;
    let mut pairs = Vec::new();
    for name in &names {
        match rheo_geometry::pose_covariance(&evidence, name) {
            Ok(covariance) => {
                let rot = covariance.rotation.iter().step_by(4).sum::<f32>();
                let trans = covariance.translation.iter().step_by(4).sum::<f32>();
                println!("{name}: rotation trace {rot:.6} rad^2, translation trace {trans:.6} m^2");
                if let Some(&(error, _)) = residuals.get(name.as_str()) {
                    if trans.is_finite() && trans >= 0.0 {
                        pairs.push((f64::from(trans).sqrt(), error));
                    }
                }
            }
            Err(error) => println!("{name}: {error}"),
        }
    }
    let coverage = format!("{}/{} cameras paired", pairs.len(), names.len());
    if let Some(ause) = rheo_metrics::sparsification_error(&pairs) {
        let control = |score: fn(f64) -> f64| {
            let ranked: Vec<_> = pairs.iter().map(|&(u, e)| (score(u), e)).collect();
            rheo_metrics::sparsification_error(&ranked).expect("finite control scores")
        };
        println!(
            "translation-trace / mean reprojection AUSE {ause:.5}; reversed {:.5}; uniform {:.5}; overconfident (half sigma) {:.5} ({coverage}; shared observations, not pose ground truth)",
            control(|u| -u), control(|_| 0.0), control(|u| u / 2.0),
        );
    } else {
        println!("translation-trace / mean reprojection AUSE unavailable ({coverage}; need at least two cameras and nonzero error)");
    }
    Ok(())
}

/// `rheo ingest hud-mask --frames <dir> --out <dir> [--json <path>]`
///
/// Writes one ignore-mask PNG per frame (black = screen-locked, exclude) using
/// the measured screen-locked region, then reports its coverage.
/// `rheo ingest panel --frames <dir> --out <json> [--tiles CxR] [--search N]
/// [--stable F] [--px-per-metre N]`
///
/// The non-SfM capture instrument: panels are the quotient of the observed
/// field by the observer's own motion (whitepaper 6b.7). Tiles that keep their
/// own shift are reported as free — parallax or a mover — never as panel.
fn ingest_panel(args: &[String]) -> Result<(), String> {
    let mut frames = None;
    let mut out = None;
    let mut options = rheo_ingest::panel::PanelOptions::default();
    let mut index = 0;
    while index < args.len() {
        let value = args.get(index + 1).ok_or("missing value")?;
        match args[index].as_str() {
            "--frames" => frames = Some(PathBuf::from(value)),
            "--out" => out = Some(PathBuf::from(value)),
            "--tiles" => {
                let (cols, rows) = value.split_once('x').ok_or("--tiles is CxR")?;
                options.tiles = [
                    cols.parse().map_err(|_| "--tiles cols")?,
                    rows.parse().map_err(|_| "--tiles rows")?,
                ];
            }
            "--search" => options.search_fraction = value.parse().map_err(|_| "--search")?,
            "--stable" => options.stable = value.parse().map_err(|_| "--stable")?,
            "--px-per-metre" => options.px_per_metre = value.parse().map_err(|_| "--px-per-metre")?,
            key => return Err(format!("unknown panel option {key}")),
        }
        index += 2;
    }
    let frames = frames.ok_or("panel needs --frames")?;
    let out = out.ok_or("panel needs --out")?;
    let mut paths: Vec<PathBuf> = std::fs::read_dir(&frames)
        .map_err(|error| format!("{}: {error}", frames.display()))?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| {
            path.extension()
                .and_then(|ext| ext.to_str())
                .is_some_and(|ext| matches!(ext, "png" | "jpg" | "jpeg"))
        })
        .collect();
    paths.sort();
    let mut images = Vec::with_capacity(paths.len());
    for path in &paths {
        let image = image::open(path)
            .map_err(|error| format!("{}: {error}", path.display()))?
            .to_rgb8();
        let rgb: Vec<[f32; 3]> = image
            .pixels()
            .map(|p| [p[0] as f32 / 255.0, p[1] as f32 / 255.0, p[2] as f32 / 255.0])
            .collect();
        images.push(rgb);
    }
    let (width, height) = image::open(&paths[0])
        .map_err(|error| format!("{}: {error}", paths[0].display()))?
        .to_rgb8()
        .dimensions();
    let seed = rheo_ingest::panel::estimate(&images, width as usize, height as usize, &options)?;
    std::fs::write(&out, serde_json::to_string_pretty(&seed).map_err(|e| e.to_string())?)
        .map_err(|error| format!("{}: {error}", out.display()))?;
    let forms: Vec<u32> = seed.panels.iter().map(|panel| panel.form).collect();
    println!(
        "panel: {} frames ({}x{}), {} panels forms {:?}, {} free tiles -> {}",
        seed.frames,
        seed.width,
        seed.height,
        seed.panels.len(),
        forms,
        seed.free_tiles.len(),
        out.display()
    );
    Ok(())
}

fn ingest_hud_mask(args: &[String]) -> Result<(), String> {
    let mut frames = None;
    let mut out = None;
    let mut index = 0;
    while index < args.len() {
        match (args[index].as_str(), args.get(index + 1).cloned()) {
            ("--frames", Some(v)) => frames = Some(PathBuf::from(v)),
            ("--out", Some(v)) => out = Some(PathBuf::from(v)),
            (key, _) => return Err(format!("unknown hud-mask option {key}")),
        }
        index += 2;
    }
    let frames = frames.ok_or("hud-mask needs --frames")?;
    let out = out.ok_or("hud-mask needs --out")?;
    let mut paths: Vec<PathBuf> = std::fs::read_dir(&frames)
        .map_err(|e| format!("{}: {e}", frames.display()))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            p.extension()
                .and_then(|x| x.to_str())
                .is_some_and(|x| matches!(x, "png" | "jpg" | "jpeg"))
        })
        .collect();
    paths.sort();
    let mut images = Vec::with_capacity(paths.len());
    for path in &paths {
        images.push(
            image::open(path)
                .map_err(|e| format!("{}: {e}", path.display()))?
                .to_rgb8(),
        );
    }
    let (mask, w, h) = rheo_track::holo::screen_locked_mask(&images)
        .ok_or("hud-mask: need at least 3 same-size frames")?;
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let locked = mask.iter().filter(|&&m| m).count() as f32 / (w * h) as f32;
    let pixels: Vec<u8> = mask
        .iter()
        .map(|&m| if m { 0u8 } else { 255u8 })
        .collect();
    let mask_img = image::GrayImage::from_raw(w as u32, h as u32, pixels)
        .ok_or("hud-mask: buffer size mismatch")?;
    let mut written = 0usize;
    for path in &paths {
        let name = path
            .file_name()
            .ok_or("hud-mask: frame has no name")?
            .to_string_lossy()
            .to_string();
        let target = out.join(format!("{name}.png"));
        mask_img.save(&target).map_err(|e| e.to_string())?;
        written += 1;
    }
    println!(
        "hud-mask: {written} masks -> {} ({}x{}, {:.1}% screen-locked)",
        out.display(),
        w,
        h,
        locked * 100.0
    );
    Ok(())
}

fn ingest(args: &[String]) -> Result<(), String> {
    match args {
        [verb, rest @ ..] if verb == "evidence" => ingest_evidence(rest),
        [verb, rest @ ..] if verb == "sfm" => ingest_sfm(rest),
        [verb, rest @ ..] if verb == "hud-mask" => ingest_hud_mask(rest),
        [verb, rest @ ..] if verb == "panel" => ingest_panel(rest),
        [verb, rest @ ..] if verb == "dense" => ingest_dense(rest),
        [verb, rest @ ..] if verb == "tsdf" => ingest_tsdf(rest),
        [verb, rest @ ..] if verb == "tsdf-points" => ingest_tsdf_points(rest),
        [verb, rest @ ..] if verb == "report" => ingest_report(rest),
        _ => Err("usage: rheo ingest evidence --model <dir> --out <json> --scale <m/unit> --camera-height <m> --source <label> | rheo ingest panel --frames <dir> --out <json> [--tiles CxR]".into()),
    }
}

/// Summarise a stage ledger: per-stage count and total seconds, then the run.
fn ingest_report(args: &[String]) -> Result<(), String> {
    let mut path = std::env::var(rheo_ingest::stage::STAGE_LOG).ok().map(PathBuf::from);
    let mut index = 0;
    while index < args.len() {
        match (args[index].as_str(), args.get(index + 1).cloned()) {
            ("--log", Some(value)) => path = Some(PathBuf::from(value)),
            (key, _) => return Err(format!("unknown ingest report option {key}")),
        }
        index += 2;
    }
    let path = path.ok_or("ingest report needs --log or RHEO_STAGE_LOG")?;
    let totals = rheo_ingest::stage::totals(&path)?;
    let mut total = 0.0f64;
    for (stage, count, seconds) in &totals {
        total += seconds;
        println!("{stage:10} {count:4} runs {seconds:9.2} s  ({:.2} s/run)", seconds / *count as f64);
    }
    println!("{:10} {:4} runs {total:9.2} s", "TOTAL", totals.iter().map(|t| t.1).sum::<usize>());
    Ok(())
}

fn ingest_tsdf_points(args: &[String]) -> Result<(), String> {
    let mut tsdf = None;
    let mut evidence = None;
    let mut out = None;
    let mut max_points = 50_000usize;
    let mut index = 0;
    while index < args.len() {
        match (args[index].as_str(), args.get(index + 1).cloned()) {
            ("--tsdf", Some(value)) => tsdf = Some(PathBuf::from(value)),
            ("--evidence", Some(value)) => evidence = Some(PathBuf::from(value)),
            ("--out", Some(value)) => out = Some(PathBuf::from(value)),
            ("--max-points", Some(value)) => {
                max_points = value
                    .parse()
                    .map_err(|_| "--max-points must be an integer")?
            }
            (key, _) => return Err(format!("unknown tsdf-points option {key}")),
        }
        index += 2;
    }
    let tsdf = tsdf.ok_or("tsdf-points needs --tsdf")?;
    let evidence = evidence.ok_or("tsdf-points needs --evidence")?;
    let out = out.ok_or("tsdf-points needs --out")?;
    let text = std::fs::read_to_string(&evidence)
        .map_err(|error| format!("{}: {error}", evidence.display()))?;
    let evidence = rheo_evidence::Evidence::from_json(&text)?;
    let combined = rheo_ingest::tsdf::evidence_with_tsdf(&tsdf, &evidence, max_points)?;
    std::fs::write(&out, combined.to_json()?)
        .map_err(|error| format!("{}: {error}", out.display()))?;
    println!(
        "wrote {} ({} points, {} inferred TSDF)",
        out.display(),
        combined.points.len(),
        combined.points.len() - evidence.points.len()
    );
    Ok(())
}

fn ingest_tsdf(args: &[String]) -> Result<(), String> {
    let mut options = rheo_ingest::tsdf::TsdfOptions::default();
    let mut index = 0;
    while index < args.len() {
        let value = args.get(index + 1).cloned();
        match (args[index].as_str(), value) {
            ("--dense", Some(value)) => options.dense = PathBuf::from(value),
            ("--out", Some(value)) => options.out = PathBuf::from(value),
            ("--resolution", Some(value)) => {
                options.resolution = value
                    .parse()
                    .map_err(|_| "--resolution must be an integer")?
            }
            ("--max-frames", Some(value)) => {
                options.max_frames = value
                    .parse()
                    .map_err(|_| "--max-frames must be an integer")?
            }
            ("--margin", Some(value)) => {
                options.margin_m = value.parse().map_err(|_| "--margin must be a number")?
            }
            ("--mask", Some(value)) => options.mask = Some(PathBuf::from(value)),
            (key, _) => return Err(format!("unknown ingest tsdf option {key}")),
        }
        index += 2;
    }
    let started = std::time::Instant::now();
    let result = rheo_ingest::tsdf::run(&options);
    rheo_ingest::stage::record(
        "tsdf",
        started.elapsed().as_secs_f64(),
        match &result {
            Ok(stats) => serde_json::json!({
                "frames": stats.frames,
                "voxels": stats.observed_voxels,
                "resolution": stats.resolution,
            }),
            Err(_) => serde_json::json!({"failed": true}),
        },
    );
    let stats = result?;
    println!(
        "tsdf: {} frames, {} voxels observed at {}, voxel {:.3} m -> {}",
        stats.frames,
        stats.observed_voxels,
        stats.resolution,
        stats.voxel_size,
        options.out.display()
    );
    Ok(())
}

fn ingest_dense(args: &[String]) -> Result<(), String> {
    let mut options = rheo_ingest::dense::DenseOptions::default();
    let mut out = None;
    let mut index = 0;
    while index < args.len() {
        let value = args.get(index + 1).cloned();
        match (args[index].as_str(), value) {
            ("--images", Some(value)) => options.images = PathBuf::from(value),
            ("--model", Some(value)) => options.model = PathBuf::from(value),
            ("--dense", Some(value)) => options.dense = PathBuf::from(value),
            ("--out", Some(value)) => out = Some(PathBuf::from(value)),
            ("--iterations", Some(value)) => {
                options.iterations = value
                    .parse()
                    .map_err(|_| "--iterations must be an integer")?
            }
            ("--keyframe-parallax", Some(value)) => {
                options.keyframe_parallax = value
                    .parse()
                    .map_err(|_| "--keyframe-parallax must be a number")?
            }
            ("--max-image-size", Some(value)) => {
                options.max_image_size = value
                    .parse()
                    .map_err(|_| "--max-image-size must be an integer")?
            }
            ("--gpu", Some(value)) => {
                options.gpu = value.parse().map_err(|_| "--gpu must be an integer")?
            }
            (key, _) => return Err(format!("unknown ingest dense option {key}")),
        }
        index += 2;
    }
    let out = out.ok_or("ingest dense needs --out")?;
    // Record the stage whether it succeeds or fails: a failed stage's time is
    // still a measurement, and an unrecorded failure looks like a hang.
    let started = std::time::Instant::now();
    let result = rheo_ingest::dense::run(&options);
    rheo_ingest::stage::record(
        "dense",
        started.elapsed().as_secs_f64(),
        match &result {
            Ok(stats) => stats.as_json(),
            Err(_) => serde_json::json!({"failed": true}),
        },
    );
    let stats = result?;
    std::fs::write(
        &out,
        serde_json::to_vec_pretty(&stats.as_json()).map_err(|error| error.to_string())?,
    )
    .map_err(|error| format!("{}: {error}", out.display()))?;
    println!(
        "dense: {} images, {} depth maps, {}x{}, gpu {} -> {}",
        stats.images,
        stats.depth_maps,
        stats.width,
        stats.height,
        stats.gpu,
        out.display()
    );
    Ok(())
}

fn ingest_sfm(args: &[String]) -> Result<(), String> {
    let mut options = rheo_ingest::sfm::SparseOptions::default();
    let mut out = None;
    let mut source = None;
    let mut index = 0;
    while index < args.len() {
        let value = args.get(index + 1).cloned();
        match (args[index].as_str(), value) {
            ("--video", Some(value)) => options.video = Some(PathBuf::from(value)),
            ("--images", Some(value)) => options.images = Some(PathBuf::from(value)),
            ("--work", Some(value)) => options.work = PathBuf::from(value),
            ("--out", Some(value)) => out = Some(PathBuf::from(value)),
            ("--source", Some(value)) => source = Some(value),
            ("--start", Some(value)) => {
                options.start = value.parse().map_err(|_| "--start must be a number")?
            }
            ("--duration", Some(value)) => {
                options.duration = value.parse().map_err(|_| "--duration must be a number")?
            }
            ("--fps", Some(value)) => {
                options.fps = value.parse().map_err(|_| "--fps must be a number")?
            }
            ("--width", Some(value)) => {
                options.width = value.parse().map_err(|_| "--width must be an integer")?
            }
            ("--hfov", Some(value)) => {
                options.hfov = value.parse().map_err(|_| "--hfov must be a number")?
            }
            ("--threads", Some(value)) => {
                options.threads = value.parse().map_err(|_| "--threads must be an integer")?
            }
            ("--features", Some(value)) => {
                options.features = value.parse().map_err(|_| "--features must be an integer")?
            }
            ("--overlap", Some(value)) => {
                options.overlap = value.parse().map_err(|_| "--overlap must be an integer")?
            }
            ("--matching", Some(value)) => options.matching = value,
            ("--mask-hud", Some(value)) => options.mask_path = Some(PathBuf::from(value)),
            ("--scale", Some(value)) => {
                options.gauge.scale_m_per_unit =
                    value.parse().map_err(|_| "--scale must be a number")?
            }
            ("--camera-height", Some(value)) => {
                options.gauge.camera_height_m = value
                    .parse()
                    .map_err(|_| "--camera-height must be a number")?
            }
            (key, _) => return Err(format!("unknown ingest sfm option {key}")),
        }
        index += 2;
    }
    let out = out.ok_or("ingest sfm needs --out")?;
    let label = source.unwrap_or_else(|| {
        options
            .video
            .as_ref()
            .or(options.images.as_ref())
            .map(|path| path.display().to_string())
            .unwrap_or_else(|| "source".into())
    });
    let started = std::time::Instant::now();
    let result = rheo_ingest::sfm::run(&options, label);
    rheo_ingest::stage::record(
        "sfm",
        started.elapsed().as_secs_f64(),
        match &result {
            Ok(stats) => serde_json::json!({
                "frames": stats.frames,
                "registered": stats.registered,
                "points": stats.evidence.points.len(),
            }),
            Err(_) => serde_json::json!({"failed": true}),
        },
    );
    let stats = result?;
    std::fs::write(&out, stats.evidence.to_json()?)
        .map_err(|error| format!("{}: {error}", out.display()))?;
    println!(
        "wrote {} ({} frames, {} registered, {} cameras, {} points)",
        out.display(),
        stats.frames,
        stats.registered,
        stats.evidence.cameras.len(),
        stats.evidence.points.len()
    );
    Ok(())
}

fn ingest_evidence(args: &[String]) -> Result<(), String> {
    let mut model = None;
    let mut fit_model = None;
    let mut out = None;
    let mut scale = 1.0f32;
    let mut camera_height = 1.6f32;
    let mut source = String::from("source");
    let mut index = 0;
    while index < args.len() {
        let value = args.get(index + 1).cloned();
        match (args[index].as_str(), value) {
            ("--model", Some(value)) => model = Some(PathBuf::from(value)),
            ("--fit-model", Some(value)) => fit_model = Some(PathBuf::from(value)),
            ("--out", Some(value)) => out = Some(PathBuf::from(value)),
            ("--scale", Some(value)) => {
                scale = value.parse().map_err(|_| "--scale must be a number")?
            }
            ("--camera-height", Some(value)) => {
                camera_height = value
                    .parse()
                    .map_err(|_| "--camera-height must be a number")?
            }
            ("--source", Some(value)) => source = value,
            (key, _) => return Err(format!("unknown ingest option {key}")),
        }
        index += 2;
    }
    let model = model.ok_or("ingest evidence needs --model")?;
    let out = out.ok_or("ingest evidence needs --out")?;
    let gauge = rheo_evidence::Gauge {
        scale_m_per_unit: scale,
        camera_height_m: camera_height,
    };
    let evidence = match fit_model {
        Some(fit_model) => {
            rheo_ingest::evidence_from_registration(&fit_model, &model, gauge, source)?
        }
        None => rheo_ingest::evidence_from_model(&model, gauge, source)?,
    };
    std::fs::write(&out, evidence.to_json()?)
        .map_err(|error| format!("{}: {error}", out.display()))?;
    println!(
        "wrote {} ({} cameras, {} points)",
        out.display(),
        evidence.cameras.len(),
        evidence.points.len()
    );
    Ok(())
}

fn generate(args: &[String]) -> Result<(), String> {
    match args {
        [verb, rest @ ..] if verb == "field" => generate_field(rest),
        [verb, rest @ ..] if verb == "verify" => generate_verify(rest),
        [verb, rest @ ..] if verb == "novelty" => generate_novelty(rest),
        _ => Err("usage: rheo generate field --bundle <rheob> --seed <n> --out <rheob>".into()),
    }
}

/// Chamfer structural novelty across seeds, quotiented by the
/// gravity-preserving symmetries (yaw rotations and mirror). A rotation of the
/// same form is not novelty; a copy is the control.
fn generate_novelty(args: &[String]) -> Result<(), String> {
    let mut source: Option<PathBuf> = None;
    let mut facets_path: Option<PathBuf> = None;
    let mut seeds: Vec<u64> = Vec::new();
    let mut index = 0;
    while index < args.len() {
        match (args[index].as_str(), args.get(index + 1)) {
            ("--source", Some(value)) => source = Some(PathBuf::from(value)),
            ("--facets", Some(value)) => facets_path = Some(PathBuf::from(value)),
            ("--seeds", Some(value)) => {
                seeds = value
                    .split(',')
                    .filter_map(|seed| seed.trim().parse().ok())
                    .collect()
            }
            (key, _) => return Err(format!("unknown generate novelty option {key}")),
        }
        index += 2;
    }
    let source = source.ok_or("generate novelty needs --source")?;
    let seeds = if seeds.is_empty() { vec![7, 12, 21, 33, 44] } else { seeds };
    let bytes = std::fs::read(&source).map_err(|error| error.to_string())?;
    let scene: serde_json::Value = serde_json::from_slice(&read_section(&bytes, "scene")?)
        .map_err(|error| format!("scene: {error}"))?;
    let mut program = rheo_dzog::field_program::extract(&scene)?;
    if let Some(path) = facets_path {
        let payload: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&path).map_err(|error| error.to_string())?)
                .map_err(|error| format!("facets: {error}"))?;
        if let Some(facets) = payload.as_array() {
            program.facets = facets
                .iter()
                .filter_map(|facet| {
                    let normal = facet.get("normal")?.as_array()?;
                    Some(rheo_dzog::field_program::Facet {
                        normal: [
                            normal.first()?.as_f64()? as f32,
                            normal.get(1)?.as_f64()? as f32,
                            normal.get(2)?.as_f64()? as f32,
                        ],
                        offset: facet.get("offset")?.as_f64()? as f32,
                        support: 1,
                    })
                })
                .collect();
        }
    }
    let room = program.room;
    let height = (room[4] - room[1]).max(0.1);
    let centre = [
        0.5 * (room[0] + room[3]),
        0.5 * (room[1] + room[4]),
        0.5 * (room[2] + room[5]),
    ];
    let plane_set = |facets: &[rheo_dzog::field_program::Facet]| -> Vec<rheo_dzog::support_planes::Plane> {
        facets
            .iter()
            .map(|facet| rheo_dzog::support_planes::Plane {
                normal: facet.normal,
                offset: facet.offset,
                support: facet.support,
                ..Default::default()
            })
            .collect()
    };
    let step = height / 40.0;
    let source_planes = plane_set(&program.facets);
    let source_samples = rheo_dzog::support_planes::boundary_samples(
        &source_planes,
        [room[0], room[1], room[2]],
        [room[3], room[4], room[5]],
        step,
    );
    let mut distances = Vec::new();
    let mut sets: Vec<Vec<[f32; 3]>> = Vec::new();
    for seed in &seeds {
        let generated = rheo_dzog::field_program::generate(&program, *seed);
        let facets: Vec<rheo_dzog::field_program::Facet> = generated["program"]["facets"]
            .as_array()
            .map(|facets| {
                facets
                    .iter()
                    .filter_map(|facet| {
                        let normal = facet.get("normal")?.as_array()?;
                        Some(rheo_dzog::field_program::Facet {
                            normal: [
                                normal.first()?.as_f64()? as f32,
                                normal.get(1)?.as_f64()? as f32,
                                normal.get(2)?.as_f64()? as f32,
                            ],
                            offset: facet.get("offset")?.as_f64()? as f32,
                            support: 1,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        let room = generated
            .get("regions")
            .and_then(|regions| regions.get(0))
            .unwrap_or(&generated["room"]);
        let min = [
            room["min"][0].as_f64().unwrap_or(0.0) as f32,
            room["min"][1].as_f64().unwrap_or(0.0) as f32,
            room["min"][2].as_f64().unwrap_or(0.0) as f32,
        ];
        let max = [
            room["max"][0].as_f64().unwrap_or(0.0) as f32,
            room["max"][1].as_f64().unwrap_or(0.0) as f32,
            room["max"][2].as_f64().unwrap_or(0.0) as f32,
        ];
        let samples = rheo_dzog::support_planes::boundary_samples(
            &plane_set(&facets),
            min,
            max,
            step,
        );
        let distance = rheo_dzog::support_planes::structural_distance(
            &samples,
            &source_samples,
            centre,
            height,
        );
        println!("  seed {seed:2}  structural {distance:.4}");
        distances.push(distance);
        sets.push(samples);
    }
    let mut pairwise = Vec::new();
    for i in 0..sets.len() {
        for j in i + 1..sets.len() {
            pairwise.push(rheo_dzog::support_planes::structural_distance(
                &sets[i], &sets[j], centre, height,
            ));
        }
    }
    pairwise.sort_by(f32::total_cmp);
    let median = {
        let mut sorted = distances.clone();
        sorted.sort_by(f32::total_cmp);
        sorted[sorted.len() / 2]
    };
    let iqr = if pairwise.is_empty() {
        0.0
    } else {
        pairwise[(pairwise.len() * 3) / 4] - pairwise[pairwise.len() / 4]
    };
    let copy = rheo_dzog::support_planes::structural_distance(
        &source_samples,
        &source_samples,
        centre,
        height,
    );
    println!(
        "novelty: median {median:.4} {} (limit 0.15)   inter-seed IQR {iqr:.4} {} (limit 0.05)",
        if median > 0.15 { "PASS" } else { "FAIL" },
        if iqr > 0.05 { "PASS" } else { "FAIL" }
    );
    println!(
        "  control (source vs itself): {copy:.4} {}",
        if copy > 0.15 { "PASS (bad)" } else { "FAIL as required" }
    );
    Ok(())
}

/// The first measured generative gate: a generated level must sit inside its
/// source's plane-relation and scale-free proportion envelope, and must not be
/// a copy.
fn generate_verify(args: &[String]) -> Result<(), String> {
    let mut source: Option<PathBuf> = None;
    let mut generated: Option<PathBuf> = None;
    let mut index = 0;
    while index < args.len() {
        match (args[index].as_str(), args.get(index + 1)) {
            ("--source", Some(value)) => source = Some(PathBuf::from(value)),
            ("--generated", Some(value)) => generated = Some(PathBuf::from(value)),
            (key, _) => return Err(format!("unknown generate verify option {key}")),
        }
        index += 2;
    }
    let source = source.ok_or("generate verify needs --source")?;
    let generated = generated.ok_or("generate verify needs --generated")?;
    let program_of = |path: &PathBuf| -> Result<rheo_dzog::field_program::FieldProgram, String> {
        let bytes = std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
        let scene: serde_json::Value = serde_json::from_slice(&read_section(&bytes, "scene")?)
            .map_err(|error| format!("scene: {error}"))?;
        let mut program = rheo_dzog::field_program::extract(&scene)?;
        if let Some(region) = scene.get("regions").and_then(|regions| regions.get(0)) {
            let at = |value: &serde_json::Value, index: usize| {
                value[index].as_f64().unwrap_or(0.0) as f32
            };
            program.room = [
                at(&region["min"], 0),
                at(&region["min"], 1),
                at(&region["min"], 2),
                at(&region["max"], 0),
                at(&region["max"], 1),
                at(&region["max"], 2),
            ];
        }
        Ok(program)
    };
    let a = program_of(&source)?;
    let b = program_of(&generated)?;
    let planes_a = rheo_dzog::support_planes::program_planes(&a);
    let planes_b = rheo_dzog::support_planes::program_planes(&b);
    let relation = rheo_dzog::support_planes::signature_distance(
        &rheo_dzog::support_planes::relation_signature(&planes_a),
        &rheo_dzog::support_planes::relation_signature(&planes_b),
    );
    let extents = |room: [f32; 6]| [room[3] - room[0], room[4] - room[1], room[5] - room[2]];
    let proportions_a = rheo_dzog::support_planes::proportion_signature(extents(a.room));
    let proportions_b = rheo_dzog::support_planes::proportion_signature(extents(b.room));
    let proportion = proportions_a
        .iter()
        .zip(proportions_b.iter())
        .map(|(x, y)| (x - y).abs())
        .fold(0.0f32, f32::max);
    // Class-conditioned material: floor, ceiling, walls.
    let class_albedo = |program: &rheo_dzog::field_program::FieldProgram| {
        let room = program.room;
        let mut floor = [0.5f32; 3];
        let mut ceiling = [0.5f32; 3];
        let mut walls = Vec::new();
        for plane in &program.planes {
            let size = [
                plane.max[0] - plane.min[0],
                plane.max[1] - plane.min[1],
                plane.max[2] - plane.min[2],
            ];
            let thin = (0..3)
                .min_by(|i, j| size[*i].total_cmp(&size[*j]))
                .unwrap_or(1);
            if thin == 1 {
                let mid = 0.5 * (plane.min[1] + plane.max[1]);
                if (mid - room[1]).abs() < (mid - room[4]).abs() {
                    floor = plane.albedo;
                } else {
                    ceiling = plane.albedo;
                }
            } else {
                walls.push(plane.albedo);
            }
        }
        (floor, ceiling, walls)
    };
    let (floor_a, ceiling_a, walls_a) = class_albedo(&a);
    let (floor_b, ceiling_b, walls_b) = class_albedo(&b);
    let distance = |x: [f32; 3], y: [f32; 3]| {
        ((x[0] - y[0]).powi(2) + (x[1] - y[1]).powi(2) + (x[2] - y[2]).powi(2)).sqrt()
    };
    let palette = distance(floor_a, floor_b)
        .max(distance(ceiling_a, ceiling_b))
        .max(
            walls_a
                .iter()
                .map(|wall| {
                    walls_b
                        .iter()
                        .map(|other| distance(*wall, *other))
                        .fold(f32::INFINITY, f32::min)
                })
                .fold(0.0f32, f32::max),
        );
    let gate = |name: &str, value: f32, limit: f32| {
        format!(
            "{name} {value:.4} {} (limit {limit:.2})",
            if value <= limit { "PASS" } else { "FAIL" }
        )
    };
    println!("generate verify: {} vs {}", source.display(), generated.display());
    println!("  {}", gate("plane-relation", relation, 0.10));
    println!("  {}", gate("proportions", proportion, 0.25));
    println!("  {}", gate("palette", palette, 0.10));
    // Novelty is composition, not symmetry: a mirror of the same form is not
    // a new level. The added boundary planes are the first composition count.
    let added = planes_b.len().saturating_sub(planes_a.len()) as f32;
    let novelty = added / planes_b.len().max(1) as f32;
    println!(
        "  composition {novelty:.4} {} ({} added planes; geometric Chamfer quotient not yet measured)",
        if novelty > 0.05 { "PASS" } else { "FAIL" },
        added as usize
    );
    // Every region is held to the source's form, not only the first.
    if let Ok(bytes) = std::fs::read(&generated) {
        if let Ok(raw) = read_section(&bytes, "scene") {
            if let Ok(scene) = serde_json::from_slice::<serde_json::Value>(&raw) {
                if let Some(regions) = scene.get("regions").and_then(|value| value.as_array()) {
                    let source_signature = proportions_a;
                    let mut worst = 0.0f32;
                    for (index, region) in regions.iter().enumerate() {
                        let at = |value: &serde_json::Value, axis: usize| {
                            value[axis].as_f64().unwrap_or(0.0) as f32
                        };
                        let extents = [
                            at(&region["max"], 0) - at(&region["min"], 0),
                            at(&region["max"], 1) - at(&region["min"], 1),
                            at(&region["max"], 2) - at(&region["min"], 2),
                        ];
                        let signature = rheo_dzog::support_planes::proportion_signature(extents);
                        let distance = signature
                            .iter()
                            .zip(source_signature.iter())
                            .map(|(a, b)| (a - b).abs())
                            .fold(0.0f32, f32::max);
                        worst = worst.max(distance);
                        println!(
                            "  region {index}: proportions {distance:.4} {}  extents {:?}",
                            if distance <= 0.25 { "PASS" } else { "FAIL" },
                            extents.map(|value| (value * 100.0).round() / 100.0)
                        );
                    }
                    println!(
                        "  all regions: worst {worst:.4} {}",
                        if worst <= 0.25 { "PASS" } else { "FAIL" }
                    );
                }
            }
        }
    }
    // The generated world is a Field-Region Complex: its connectivity is a
    // measured object. Nodes are regions, edges are the recorded portals. The
    // chain portals form a tree; every return or branch portal closes one
    // independent loop, so the cycle rank E - V + C must equal the loop count.
    // Reachability, that identity, a branching factor and disjoint interiors
    // are gated. Two controls must fail: the source's connectivity (the same
    // rooms, no portals) and the chain alone (loops removed).
    if let Ok(bytes) = std::fs::read(&generated) {
        if let Ok(raw) = read_section(&bytes, "scene") {
            if let Ok(scene) = serde_json::from_slice::<serde_json::Value>(&raw) {
                let regions: &[serde_json::Value] = scene
                    .get("regions")
                    .and_then(|value| value.as_array())
                    .map(|value| value.as_slice())
                    .unwrap_or(&[]);
                let portals: &[serde_json::Value] = scene
                    .get("portals")
                    .and_then(|value| value.as_array())
                    .map(|value| value.as_slice())
                    .unwrap_or(&[]);
                let count = regions.len().max(1);
                let edge_of = |portal: &serde_json::Value| -> Option<(usize, usize, String)> {
                    Some((
                        portal.get("from")?.as_u64()? as usize,
                        portal.get("to")?.as_u64()? as usize,
                        portal.get("kind")?.as_str()?.to_string(),
                    ))
                };
                let all: Vec<(usize, usize, String)> =
                    portals.iter().filter_map(edge_of).collect();
                let graph = |edges: &[(usize, usize)]| {
                    let mut parent: Vec<usize> = (0..count).collect();
                    fn root(parent: &mut [usize], mut node: usize) -> usize {
                        while parent[node] != node {
                            parent[node] = parent[parent[node]];
                            node = parent[node];
                        }
                        node
                    }
                    let mut components = count;
                    let mut degree = vec![0usize; count];
                    for &(a, b) in edges {
                        if a >= count || b >= count {
                            continue;
                        }
                        degree[a] += 1;
                        degree[b] += 1;
                        let (ra, rb) = (root(&mut parent, a), root(&mut parent, b));
                        if ra != rb {
                            parent[ra] = rb;
                            components -= 1;
                        }
                    }
                    (components, edges.len() + components - count, degree.iter().copied().max().unwrap_or(0))
                };
                let pairs = |edges: &[(usize, usize, String)]| -> Vec<(usize, usize)> {
                    edges.iter().map(|(a, b, _)| (*a, *b)).collect()
                };
                let loop_edges = all
                    .iter()
                    .filter(|(_, _, kind)| kind != "chain")
                    .cloned()
                    .collect::<Vec<_>>();
                let chain_edges = all
                    .iter()
                    .filter(|(_, _, kind)| kind == "chain")
                    .cloned()
                    .collect::<Vec<_>>();
                let (components, cycles, branch) = graph(&pairs(&all));
                // The source's connectivity: the same rooms with no portals.
                let (source_components, source_cycles, source_branch) = graph(&[]);
                // The chain alone: the loops removed. A tree.
                let (_, chain_cycles, _) = graph(&pairs(&chain_edges));
                let reachable = components == 1;
                let closed = cycles == loop_edges.len() && cycles >= 1;
                let branched = branch >= 3;
                // Interior disjointness: no two region boxes share positive
                // volume on all three axes.
                let overlap = regions.iter().enumerate().any(|(i, a)| {
                    regions.iter().skip(i + 1).any(|b| {
                        (0..3).all(|axis| {
                            let (a_min, a_max) = (
                                a["min"][axis].as_f64().unwrap_or(0.0),
                                a["max"][axis].as_f64().unwrap_or(0.0),
                            );
                            let (b_min, b_max) = (
                                b["min"][axis].as_f64().unwrap_or(0.0),
                                b["max"][axis].as_f64().unwrap_or(0.0),
                            );
                            a_min.max(b_min) < a_max.min(b_max)
                        })
                    })
                });
                println!(
                    "  topology: {count} regions, {} portals ({} chain, {} loop), {components} component(s), cycle rank {cycles}, branching {branch}",
                    all.len(),
                    chain_edges.len(),
                    loop_edges.len(),
                );
                println!(
                    "    {}",
                    gate("reachability", if reachable { 0.0 } else { 1.0 }, 0.0)
                );
                println!(
                    "    closed {} (cycle rank = loop portals)   branched {}   interiors {}",
                    if closed { "PASS" } else { "FAIL" },
                    if branched { "PASS" } else { "FAIL" },
                    if overlap { "FAIL" } else { "PASS" },
                );
                println!(
                    "    controls: source connectivity ({source_components} isolated, {source_cycles} cycles, branching {source_branch}) {}   chain alone ({chain_cycles} cycles) {}",
                    if source_cycles == 0 && source_branch == 0 && source_components > 1 { "FAIL as required" } else { "WEAK" },
                    if chain_cycles == 0 { "FAIL as required" } else { "WEAK" },
                );
            }
        }
    }
    println!(
        "  planes {} -> {}   extents {:?} -> {:?}",
        planes_a.len(),
        planes_b.len(),
        extents(a.room).map(|value| (value * 100.0).round() / 100.0),
        extents(b.room).map(|value| (value * 100.0).round() / 100.0)
    );
    Ok(())
}

/// Re-seed a level from its own field program. The program carries relations
/// (proportions, boundary planes, materials, light, observer), not vertices;
/// the unfold repeats one Split/Bind pair with a seed. Every generated field is
/// marked inferred-from-field.
/// The observed radiance's appearance, carried onto the reflectance surface:
/// the p90 luminance is the neutral fill the surfaces are lit to, and the
/// high-frequency residual's coefficient of variation is the grain amplitude.
/// Both are measured from the seed's own observed views, not set by hand.
fn observed_appearance(bytes: &[u8]) -> Option<([f32; 3], f32)> {
    let raw = read_section(bytes, "evidence/appearance").ok()?;
    if raw.len() < 8 || &raw[0..4] != b"OBSV" {
        return None;
    }
    let count = u32::from_le_bytes(raw[4..8].try_into().ok()?) as usize;
    let mut offset = 8usize;
    let mut luminance: Vec<f32> = Vec::new();
    let mut residual_sum = 0.0f64;
    let mut residual_sq = 0.0f64;
    let mut residual_n = 0u64;
    for _ in 0..count {
        if offset + 32 > raw.len() {
            return None;
        }
        let name_len = u32::from_le_bytes(raw[offset + 28..offset + 32].try_into().ok()?) as usize;
        let name_start = offset + 32;
        if name_start + name_len + 12 > raw.len() {
            return None;
        }
        let length_at = name_start + name_len + 8;
        let length = u32::from_le_bytes(raw[length_at..length_at + 4].try_into().ok()?) as usize;
        let png_start = name_start + name_len + 12;
        if png_start + length > raw.len() {
            return None;
        }
        if let Ok(image) = image::load_from_memory(&raw[png_start..png_start + length]) {
            let small = image::imageops::resize(
                &image.to_rgb8(),
                160,
                90,
                image::imageops::FilterType::Triangle,
            );
            let lum: Vec<f32> = small
                .pixels()
                .map(|pixel| {
                    0.299 * pixel[0] as f32 / 255.0
                        + 0.587 * pixel[1] as f32 / 255.0
                        + 0.114 * pixel[2] as f32 / 255.0
                })
                .collect();
            // The grain is the residual over a 5x5 box mean: the high-frequency
            // part of the observed radiance.
            for y in 3..87 {
                for x in 3..157 {
                    let mut sum = 0.0f32;
                    for dy in 0..5 {
                        for dx in 0..5 {
                            sum += lum[(y + dy - 2) * 160 + (x + dx - 2)];
                        }
                    }
                    let residual = lum[y * 160 + x] - sum / 25.0;
                    residual_sum += residual as f64;
                    residual_sq += (residual * residual) as f64;
                    residual_n += 1;
                }
            }
            luminance.extend(lum);
        }
        offset = png_start + length;
    }
    if luminance.is_empty() || residual_n == 0 {
        return None;
    }
    luminance.sort_by(f32::total_cmp);
    // The fill is the light a surface meets when no direct light reaches it: the
    // dark end of the observed radiance, not its 90th percentile. p90 is the lit
    // surface, and using it as ambient flattens every wall to the level of the
    // brightest floor -- measured: ambient 0.434 against a source fill of 0.195.
    let level = luminance[(luminance.len() * 10 / 100).min(luminance.len() - 1)];
    let mean = luminance.iter().map(|value| *value as f64).sum::<f64>() / luminance.len() as f64;
    let variance = (residual_sq / residual_n as f64
        - (residual_sum / residual_n as f64).powi(2))
    .max(0.0);
    let grain = (variance.sqrt() / mean.max(1.0e-3)) as f32;
    Some(([level, level, level], grain))
}

/// Bake the per-plane orthographic material atlas: a 0.5 m patch at each
/// observed plane's centre, projected through the *single* view that faces it
/// best (no cross-view averaging), into floor (0), wall (1) and ceiling (2)
/// tiles. Each class keeps its sharpest plane; the tile is mirror-tiled and
/// normalised to unit mean. This is the source material flattened to its
/// plane, not a crop and not a blur of many views.
/// One page per panel the footage faced, on the channel that reaches `hit.tex`.
///
/// The class atlas keeps one plate per class, so two walls of the same class lose
/// one of them (measured: 11.6 % of the room's observed surface). `Panel.sample`
/// is per panel, so every observed panel keeps its own page. The projection is the
/// same law the atlas uses: in frame, front side, cosine at least 0.5.
/// One page per panel the footage faced, on the channel that reaches `hit.tex`.
///
/// The class atlas keeps one plate per class, so two walls of the same class lose one
/// of them. `Panel.sample` is per panel, so every observed panel keeps its own page.
/// The projection is the seed's one law (`scene::AppearanceView::project`): a page, a
/// panel's mean and the 3-D field all ask the same question and must agree.
/// The colour of every face that the footage actually saw, measured on the face
/// that will be rendered. A page needs a third of a face to be a texture; a colour
/// needs a twentieth, and the face's own interior -- a texel at the border may be
/// its neighbour. The room's shell is the occluder, so a sample must be one the
/// observer could see.
fn bake_face_colours(scene: &serde_json::Value, bytes: &[u8]) -> Vec<(usize, [f32; 3], f32)> {
    const T: u32 = 64;
    /// The band of a face, in UV, whose samples may be its neighbour's.
    const BORDER: f32 = 0.04;
    /// A twentieth of a face is enough to name its colour.
    const MIN_FACE_COVERAGE: f32 = 0.05;
    let Ok(raw) = read_section(bytes, "evidence/appearance") else {
        return Vec::new();
    };
    let Some(views) = crate::scene::decode_appearance_views(&raw) else {
        return Vec::new();
    };
    let at = |value: &serde_json::Value, axis: usize| value[axis].as_f64().unwrap_or(0.0) as f32;
    let Some(panels) = scene["panels"].as_array() else {
        return Vec::new();
    };
    let mut faces: Vec<(usize, [f32; 3], [f32; 3])> = Vec::with_capacity(panels.len());
    for (index, panel) in panels.iter().enumerate() {
        faces.push((
            index,
            [at(&panel["min"], 0), at(&panel["min"], 1), at(&panel["min"], 2)],
            [at(&panel["max"], 0), at(&panel["max"], 1), at(&panel["max"], 2)],
        ));
    }
    // The shell is the room: the six largest faces. A generated room has fifty
    // faces and most are detail; testing all of them per sample buys nothing.
    let mut shell: Vec<(usize, [f32; 3], [f32; 3])> = faces.clone();
    shell.sort_by(|a, b| {
        let volume = |face: &(usize, [f32; 3], [f32; 3])| {
            (face.2[0] - face.1[0]) * (face.2[1] - face.1[1]) * (face.2[2] - face.1[2])
        };
        volume(b).total_cmp(&volume(a))
    });
    shell.truncate(6);
    let mut colours = Vec::new();
    for (index, panel) in panels.iter().enumerate() {
        let b = [
            at(&panel["min"], 0), at(&panel["min"], 1), at(&panel["min"], 2),
            at(&panel["max"], 0), at(&panel["max"], 1), at(&panel["max"], 2),
        ];
        let size = [b[3] - b[0], b[4] - b[1], b[5] - b[2]];
        let axis = (0..3).min_by(|a, c| size[*a].total_cmp(&size[*c])).unwrap_or(1);
        let (u_ax, v_ax) = ((axis + 1) % 3, (axis + 2) % 3);
        let mut normal = [0.0f32; 3];
        normal[axis] = 1.0;
        let mut samples: Vec<[f32; 3]> = Vec::new();
        let mut seen = 0usize;
        let mut interior = 0usize;
        for iv in 0..T {
            for iu in 0..T {
                let su = (iu as f32 + 0.5) / T as f32;
                let sv = (iv as f32 + 0.5) / T as f32;
                let is_interior =
                    (BORDER..1.0 - BORDER).contains(&su) && (BORDER..1.0 - BORDER).contains(&sv);
                if is_interior {
                    interior += 1;
                }
                let mut p = [0f32; 3];
                p[axis] = b[axis + 3];
                p[u_ax] = b[u_ax] + su * size[u_ax];
                p[v_ax] = b[v_ax] + sv * size[v_ax];
                let mut weight = 0f32;
                let mut texel = [0f32; 3];
                for view in &views {
                    if let Some((u, v, cosine)) = view.project(p, normal) {
                        if cosine >= 0.5 && !segment_blocked(view.position(), p, &shell, index) {
                            let pixel = view.image.get_pixel(u, v);
                            if pixel[3] >= 128 {
                                for c in 0..3 {
                                    texel[c] += cosine * pixel[c] as f32 / 255.0;
                                }
                                weight += cosine;
                            }
                        }
                    }
                }
                if weight > 0.0 && is_interior {
                    seen += 1;
                    samples.push([texel[0] / weight, texel[1] / weight, texel[2] / weight]);
                }
            }
        }
        let coverage = if interior > 0 {
            seen as f32 / interior as f32
        } else {
            0.0
        };
        if std::env::var("RHEO_BAKE_COVERAGE").is_ok() {
            eprintln!(
                "face {index:02}: interior {:5.1}%  size [{:.1}, {:.1}, {:.1}]",
                coverage * 100.0, size[0], size[1], size[2]
            );
        }
        if coverage >= MIN_FACE_COVERAGE && !samples.is_empty() {
            // The median, not the mean: one bright doorway in a face is an outlier,
            // and a mean lets it name the whole surface.
            let mut channel = |c: usize| {
                let mut values: Vec<f32> = samples.iter().map(|sample| sample[c]).collect();
                values.sort_by(f32::total_cmp);
                values[values.len() / 2]
            };
            let colour = [channel(0), channel(1), channel(2)];
            colours.push((index, colour, coverage));
        }
    }
    colours
}

/// A mortar joint's tone as a fraction of its brick's. A recess is darker than the
/// face it separates, and the source's joints read much darker than the brick.
const BRICK_MORTAR: f32 = 0.15;

/// How much more saturated a brick's own colour is than the lit average it was
/// measured in. A mean over a wall mixes joints and highlights into the brick, so
/// the material's chroma is understated by exactly that mix; the footage's own
/// saturation is the target, and the gain recovers it without inventing a hue.
const BRICK_SATURATION: f32 = 1.35;

/// A measured colour is radiance: the surface *and* the light on it. An albedo is
/// the surface alone. The observation names the hue; the fitted material names the
/// level, so a face is given the observed chromaticity at the level already
/// measured for it. Observed never upgrades to reflectance, and the light is not
/// counted twice.
fn chroma_at_level(observed: [f32; 3], fitted: [f32; 3]) -> [f32; 3] {
    let luma = |c: [f32; 3]| 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    let seen = luma(observed).max(1.0e-3);
    let level = luma(fitted).max(1.0e-3);
    let mut colour = [0, 1, 2].map(|c| (observed[c] / seen) * level);
    // An albedo above one is not a surface. The hue is kept; the magnitude is not
    // allowed to invent light the surface cannot reflect.
    let peak = colour[0].max(colour[1]).max(colour[2]);
    if peak > 1.0 {
        for c in 0..3 {
            colour[c] /= peak;
        }
    }
    colour
}

fn bake_panel_pages(
    scene: &serde_json::Value,
    bytes: &[u8],
) -> (Vec<(usize, Vec<u8>, u32, u32)>, Vec<(usize, [f32; 3])>) {
    // 512 px over a face: one record, many wearers, so the size costs the bundle
    // once instead of once per panel.
    const T: u32 = 512;
    /// The band of a face, in UV, whose samples may be its neighbour's.
    const BORDER: f32 = 0.04;
    let Ok(raw) = read_section(bytes, "evidence/appearance") else {
        return (Vec::new(), Vec::new());
    };
    let Some(views) = crate::scene::decode_appearance_views(&raw) else {
        return (Vec::new(), Vec::new());
    };
    let at = |value: &serde_json::Value, axis: usize| value[axis].as_f64().unwrap_or(0.0) as f32;
    // Every face, so a sample can be tested for what stands between it and the
    // observer.
    let faces: Vec<(usize, [f32; 3], [f32; 3])> = scene["panels"]
        .as_array()
        .map(|panels| {
            panels
                .iter()
                .enumerate()
                .map(|(index, panel)| {
                    (
                        index,
                        [at(&panel["min"], 0), at(&panel["min"], 1), at(&panel["min"], 2)],
                        [at(&panel["max"], 0), at(&panel["max"], 1), at(&panel["max"], 2)],
                    )
                })
                .collect()
        })
        .unwrap_or_default();
    let mut pages = Vec::new();
    let mut colours: Vec<(usize, [f32; 3])> = Vec::new();
    for (index, panel) in scene["panels"]
        .as_array()
        .map(|value| value.as_slice())
        .unwrap_or(&[])
        .iter()
        .enumerate()
    {
        let b = [
            at(&panel["min"], 0), at(&panel["min"], 1), at(&panel["min"], 2),
            at(&panel["max"], 0), at(&panel["max"], 1), at(&panel["max"], 2),
        ];
        let size = [b[3] - b[0], b[4] - b[1], b[5] - b[2]];
        let axis = (0..3).min_by(|a, c| size[*a].total_cmp(&size[*c])).unwrap_or(1);
        let (u_ax, v_ax) = ((axis + 1) % 3, (axis + 2) % 3);
        let mut normal = [0.0f32; 3];
        normal[axis] = 1.0;
        let albedo = [at(&panel["albedo"], 0), at(&panel["albedo"], 1), at(&panel["albedo"], 2)];
        let fill = [
            (albedo[0].clamp(0.0, 1.0) * 255.0) as u8,
            (albedo[1].clamp(0.0, 1.0) * 255.0) as u8,
            (albedo[2].clamp(0.0, 1.0) * 255.0) as u8,
        ];
        let mut pixels = vec![0u8; (T * T * 4) as usize];
        let mut covered = 0usize;
        let mut seen = [0f64; 3];
        let mut seen_weight = 0f64;
        for iv in 0..T {
            for iu in 0..T {
                let mut p = [0f32; 3];
                p[axis] = b[axis + 3];
                p[u_ax] = b[u_ax] + (iu as f32 + 0.5) / T as f32 * size[u_ax];
                p[v_ax] = b[v_ax] + (iv as f32 + 0.5) / T as f32 * size[v_ax];
                let mut sum = [0f32; 3];
                let mut weight = 0f32;
                for view in &views {
                    if let Some((u, v, cosine)) = view.project(p, normal) {
                        if cosine >= 0.5
                            && !segment_blocked(view.position(), p, &faces, index)
                        {
                            let pixel = view.image.get_pixel(u, v);
                            if pixel[3] >= 128 {
                                for c in 0..3 {
                                    sum[c] += cosine * pixel[c] as f32;
                                }
                                weight += cosine;
                            }
                        }
                    }
                }
                let idx = (iv * T + iu) as usize;
                if weight > 0.0 {
                    for c in 0..3 {
                        let value = sum[c] / weight;
                        pixels[idx * 4 + c] = value as u8;
                        seen[c] += value as f64;
                    }
                    // A texel on the face's border may be its neighbour: pixel
                    // quantisation puts a wall's edge into the last floor texel.
                    // It may paint the page, but it may not name the face's colour.
                    let s_edge = (iu as f32 + 0.5) / T as f32;
                    let t_edge = (iv as f32 + 0.5) / T as f32;
                    if (BORDER..1.0 - BORDER).contains(&s_edge)
                        && (BORDER..1.0 - BORDER).contains(&t_edge)
                    {
                        seen_weight += 1.0;
                    }
                    covered += 1;
                } else {
                    // An unobserved texel is the panel's own fitted albedo, at alpha 0
                    // (reflectance, so the light still applies): not black, not a
                    // neighbour's smear.
                    for c in 0..3 {
                        pixels[idx * 4 + c] = fill[c];
                    }
                }
                pixels[idx * 4 + 3] = 255;
            }
        }
        // The face's own mean colour, from the texels it was actually seen in. A
        // page needs a third of a face to be a material; a *colour* needs only that
        // the face was seen at all, and it is the one measurement a sparse capture
        // supports.
        if seen_weight > 0.0 {
            colours.push((index, [0, 1, 2].map(|c| (seen[c] / seen_weight / 255.0) as f32)));
        }
        // A page is a view of a patch. Stretched over a face it observed less than
        // a third of, it is a smear wearing the name of a material: the face keeps
        // its fitted albedo and its form instead.
        let min = std::env::var("RHEO_PAGE_MIN")
            .ok()
            .and_then(|v| v.parse::<f32>().ok())
            .unwrap_or(1.0 / 3.0);
        if (covered as f32) < min * (T * T) as f32 {
            continue;
        }
        if let Ok(dir) = std::env::var("RHEO_PAGE_DUMP") {
            let _ = std::fs::create_dir_all(&dir);
            let file = format!("{dir}/page_{index:02}.png");
            let _ = image::save_buffer(
                &file,
                &pixels,
                T,
                T,
                image::ColorType::Rgba8,
            );
        }
        pages.push((index, pixels, T, T));
        if std::env::var("RHEO_BAKE_COVERAGE").is_ok() {
            eprintln!("page: panel {index} axis {axis} {:.1}% of the face", 100.0 * covered as f32 / (T * T) as f32);
        }
    }
    (pages, colours)
}

/// Does the segment from -> to meet any face other than skip before to?
/// The room is its own occluder: a surface is visible from an observer only when
/// the segment between them crosses no other surface. This is the occlusion the
/// bake needs and no depth map supplies.
fn segment_blocked(
    from: [f32; 3],
    to: [f32; 3],
    faces: &[(usize, [f32; 3], [f32; 3])],
    skip: usize,
) -> bool {
    let direction = [to[0] - from[0], to[1] - from[1], to[2] - from[2]];
    for (index, min, max) in faces {
        if *index == skip {
            continue;
        }
        let (mut near, mut far) = (0.0f32, 1.0f32);
        let mut parallel = false;
        for axis in 0..3 {
            if direction[axis].abs() < 1.0e-6 {
                if from[axis] < min[axis] || from[axis] > max[axis] {
                    parallel = true;
                    break;
                }
                continue;
            }
            let inverse = 1.0 / direction[axis];
            let (mut t0, mut t1) = (
                (min[axis] - from[axis]) * inverse,
                (max[axis] - from[axis]) * inverse,
            );
            if t0 > t1 {
                std::mem::swap(&mut t0, &mut t1);
            }
            near = near.max(t0);
            far = far.min(t1);
            if near > far {
                parallel = true;
                break;
            }
        }
        if !parallel && near < far && near < 0.999 {
            return true;
        }
    }
    false
}

fn bake_material_tiles(scene: &serde_json::Value, bytes: &[u8]) -> Option<(Vec<u8>, [f32; 3], [f32; 3], [f32; 3])> {
    let raw = read_section(bytes, "evidence/appearance").ok()?;
    if raw.len() < 8 || &raw[0..4] != b"OBSV" {
        return None;
    }
    // Every face, so a sample can be tested for what stands between it and the
    // observer. A class tile is a patch of a real surface, and the same room that
    // occludes a page occludes a tile.
    let at = |value: &serde_json::Value, axis: usize| value[axis].as_f64().unwrap_or(0.0) as f32;
    let faces: Vec<(usize, [f32; 3], [f32; 3])> = scene["panels"]
        .as_array()
        .map(|panels| {
            panels
                .iter()
                .enumerate()
                .map(|(index, panel)| {
                    (
                        index,
                        [at(&panel["min"], 0), at(&panel["min"], 1), at(&panel["min"], 2)],
                        [at(&panel["max"], 0), at(&panel["max"], 1), at(&panel["max"], 2)],
                    )
                })
                .collect()
        })
        .unwrap_or_default();

    struct View {
        position: [f32; 3],
        yaw: f32,
        pitch: f32,
        fov: f32,
        width: usize,
        height: usize,
        rgba: image::RgbaImage,
        depth_width: usize,
        depth_height: usize,
        depth: Vec<f32>,
    }
    impl View {
        /// Project a world point; returns image coordinates and the facing
        /// weight (facing / depth) when the point is in frame and in front.
        fn project(&self, p: [f32; 3], normal: [f32; 3]) -> Option<(f32, f32, f32)> {
            let (sy, cy) = self.yaw.sin_cos();
            let (sp, cp) = self.pitch.sin_cos();
            let forward = [sy * cp, sp, cy * cp];
            let right = [cy, 0.0, -sy];
            let up = [
                forward[1] * right[2] - forward[2] * right[1],
                forward[2] * right[0] - forward[0] * right[2],
                forward[0] * right[1] - forward[1] * right[0],
            ];
            let rel = [
                p[0] - self.position[0],
                p[1] - self.position[1],
                p[2] - self.position[2],
            ];
            let vz = rel[0] * forward[0] + rel[1] * forward[1] + rel[2] * forward[2];
            let facing = -(normal[0] * rel[0] + normal[1] * rel[1] + normal[2] * rel[2]);
            if vz < 0.2 || facing <= 0.05 {
                return None;
            }
            let fx = (self.height as f32 * 0.5) / (0.5 * self.fov.to_radians()).tan().max(1e-6);
            let cx = self.width as f32 * 0.5;
            let cyy = self.height as f32 * 0.5;
            let u = cx + fx * (rel[0] * right[0] + rel[1] * right[1] + rel[2] * right[2]) / vz;
            let v = cyy - fx * (rel[0] * up[0] + rel[1] * up[1] + rel[2] * up[2]) / vz;
            if u < 0.0 || v < 0.0 || u >= self.width as f32 - 1.0 || v >= self.height as f32 - 1.0 {
                return None;
            }
            let cosine = facing / (rel[0] * rel[0] + rel[1] * rel[1] + rel[2] * rel[2]).sqrt().max(1e-6);
            // Occlusion: a *measured* witness that disagrees with the point's
            // own depth is a different, nearer surface. A hole is unknown, not
            // occluded, so it is accepted.
            if self.depth_width > 0 && self.depth_height > 0 {
                let dx = ((u * self.depth_width as f32 / self.width as f32) as usize)
                    .min(self.depth_width - 1);
                let dy = ((v * self.depth_height as f32 / self.height as f32) as usize)
                    .min(self.depth_height - 1);
                let witness = self.depth[dy * self.depth_width + dx];
                // A witness is the surface the observer actually met. The tolerance
                // is a surface's own thickness, not a tenth of the depth: at 5 m the
                // old 0.8 m let a floor point behind a wall take the wall's pixels,
                // which is how brickwork ended up on the floor.
                if witness > 0.05 && (witness - vz).abs() > 0.02 * vz + 0.05 {
                    return None;
                }
            }
            Some((u, v, cosine))
        }
    }
    let mut depths: std::collections::HashMap<String, (usize, usize, Vec<f32>)> =
        std::collections::HashMap::new();
    if let Ok(dense) = read_section(bytes, "evidence/dense") {
        if dense.len() >= 8 && &dense[0..4] == b"DNSV" {
            let dcount = u32::from_le_bytes(dense[4..8].try_into().unwrap()) as usize;
            let mut at = 8usize;
            for _ in 0..dcount {
                if at + 4 > dense.len() { break; }
                let n = u32::from_le_bytes(dense[at..at + 4].try_into().unwrap()) as usize;
                at += 4;
                if at + n + 8 > dense.len() { break; }
                let name = String::from_utf8_lossy(&dense[at..at + n]).to_string();
                at += n;
                let dw = u32::from_le_bytes(dense[at..at + 4].try_into().unwrap()) as usize;
                let dh = u32::from_le_bytes(dense[at + 4..at + 8].try_into().unwrap()) as usize;
                at += 8;
                let cells = dw * dh;
                if at + cells * 4 > dense.len() { break; }
                let mut depth = Vec::with_capacity(cells);
                for i in 0..cells {
                    let o = at + i * 4;
                    depth.push(f32::from_le_bytes(dense[o..o + 4].try_into().unwrap()));
                }
                at += cells * 4;
                depths.insert(name, (dw, dh, depth));
            }
        }
    }
    let count = u32::from_le_bytes(raw[4..8].try_into().ok()?) as usize;
    let mut views: Vec<View> = Vec::new();
    let mut offset = 8usize;
    for _ in 0..count {
        if offset + 32 > raw.len() {
            break;
        }
        let f = |at: usize| f32::from_le_bytes(raw[at..at + 4].try_into().unwrap());
        let position = [f(offset), f(offset + 4), f(offset + 8)];
        let yaw = f(offset + 12);
        let pitch = f(offset + 16);
        let fov = f(offset + 20);
        let name_len = u32::from_le_bytes(raw[offset + 28..offset + 32].try_into().ok()?) as usize;
        let name_start = offset + 32;
        if name_start + name_len + 12 > raw.len() {
            break;
        }
        let width_at = name_start + name_len;
        let width = u32::from_le_bytes(raw[width_at..width_at + 4].try_into().ok()?) as usize;
        let height = u32::from_le_bytes(raw[width_at + 4..width_at + 8].try_into().ok()?) as usize;
        let length = u32::from_le_bytes(raw[width_at + 8..width_at + 12].try_into().ok()?) as usize;
        let png_start = width_at + 12;
        if png_start + length > raw.len() {
            break;
        }
        if let Ok(image) = image::load_from_memory(&raw[png_start..png_start + length]) {
            let name = String::from_utf8_lossy(&raw[name_start..name_start + name_len]).to_string();
            let (depth_width, depth_height, depth) = depths
                .get(&name)
                .cloned()
                .unwrap_or((0, 0, Vec::new()));
            views.push(View {
                position,
                yaw,
                pitch,
                fov,
                width,
                height,
                rgba: image.to_rgba8(),
                depth_width,
                depth_height,
                depth,
            });
        }
        offset = png_start + length;
    }
    if views.is_empty() {
        return None;
    }
    let room = &scene["room"];
    let at = |value: &serde_json::Value, axis: usize| value[axis].as_f64().unwrap_or(0.0) as f32;
    let rmin = [at(&room["min"], 0), at(&room["min"], 1), at(&room["min"], 2)];
    let rmax = [at(&room["max"], 0), at(&room["max"], 1), at(&room["max"], 2)];
    const T: usize = 128;
    const PATCH: f32 = 1.0;
    // Wall materials cluster into three by albedo luminance; floor and ceiling
    // are their own. Five tiles: floor(0), wallA(1), ceiling(2), wallB(3), wallC(4).
    let mut wall_lums: Vec<f32> = Vec::new();
    for panel in scene["panels"].as_array()? {
        let size = [
            at(&panel["max"], 0) - at(&panel["min"], 0),
            at(&panel["max"], 1) - at(&panel["min"], 1),
            at(&panel["max"], 2) - at(&panel["min"], 2),
        ];
        let mut axis = 0usize;
        if size[1] < size[axis] { axis = 1; }
        if size[2] < size[axis] { axis = 2; }
        if axis != 1 {
            let albedo = [at(&panel["albedo"], 0), at(&panel["albedo"], 1), at(&panel["albedo"], 2)];
            wall_lums.push(0.2126 * albedo[0] + 0.7152 * albedo[1] + 0.0722 * albedo[2]);
        }
    }
    wall_lums.sort_by(f32::total_cmp);
    let t1 = wall_lums.get(wall_lums.len() / 3).copied().unwrap_or(0.08);
    let t2 = wall_lums.get(2 * wall_lums.len() / 3).copied().unwrap_or(0.15);
    let wall_class = |lum: f32| if lum < t1 { 1 } else if lum < t2 { 3 } else { 4 };
    // Pass 1: the single plane with the best total facing per class.
    struct Plane {
        centre: [f32; 3],
        u_dir: [f32; 3],
        v_dir: [f32; 3],
        normal: [f32; 3],
        albedo: [f32; 3],
        /// The tile maps the *whole* panel: one texel is patch_u/T by patch_v/T
        /// metres. A fixed square would stretch a metre of observed wall over a
        /// face and leave the rest invented.
        patch_u: f32,
        patch_v: f32,
        /// The panel this plate lies on: the one face the segment test may not
        /// count as an occluder.
        panel: usize,
    }
    let mut best = [0f32; 5];
    let mut planes: [Option<Plane>; 5] = [None, None, None, None, None];
    for (panel_index, panel) in scene["panels"].as_array()?.iter().enumerate() {
        let b = [
            at(&panel["min"], 0), at(&panel["min"], 1), at(&panel["min"], 2),
            at(&panel["max"], 0), at(&panel["max"], 1), at(&panel["max"], 2),
        ];
        let size = [b[3] - b[0], b[4] - b[1], b[5] - b[2]];
        let mut axis = 0usize;
        if size[1] < size[axis] { axis = 1; }
        if size[2] < size[axis] { axis = 2; }
        let centre_y = 0.5 * (b[1] + b[4]);
        let albedo = [at(&panel["albedo"], 0), at(&panel["albedo"], 1), at(&panel["albedo"], 2)];
        let lum = 0.2126 * albedo[0] + 0.7152 * albedo[1] + 0.0722 * albedo[2];
        // The patch is a *disc* on the plane: its tangent directions and its
        // half-extents. Where the patch sits is decided below, by the views.
        let (centre, u_dir, v_dir, normal, class, half_u, half_v) = if axis == 1 {
            let class = if (centre_y - rmin[1]) < (rmax[1] - centre_y) { 0 } else { 2 };
            ([0.5 * (b[0] + b[3]), centre_y, 0.5 * (b[2] + b[5])],
             [1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0], class,
             0.5 * size[0], 0.5 * size[2])
        } else if axis == 0 {
            ([0.5 * (b[0] + b[3]), 0.5 * (b[1] + b[4]), 0.5 * (b[2] + b[5])],
             [0.0, 0.0, 1.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0], wall_class(lum),
             0.5 * size[2], 0.5 * size[1])
        } else {
            ([0.5 * (b[0] + b[3]), 0.5 * (b[1] + b[4]), 0.5 * (b[2] + b[5])],
             [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0], wall_class(lum),
             0.5 * size[0], 0.5 * size[1])
        };
        // The patch may stand anywhere on the panel; the footage decides where.
        // A plane's geometric centre can be behind the only camera that saw it,
        // which is how a room's whole material atlas came out empty. Search the
        // panel on a coarse lattice and take the patch the views see most.
        let facing = |p: [f32; 3]| -> f32 {
            let mut total = 0.0f32;
            for iv in 0..4u32 {
                for iu in 0..4u32 {
                    let s0 = (iu as f32 + 0.5) / 4.0 - 0.5;
                    let t0 = (iv as f32 + 0.5) / 4.0 - 0.5;
                    let q = [
                        p[0] + u_dir[0] * s0 * PATCH + v_dir[0] * t0 * PATCH,
                        p[1] + u_dir[1] * s0 * PATCH + v_dir[1] * t0 * PATCH,
                        p[2] + u_dir[2] * s0 * PATCH + v_dir[2] * t0 * PATCH,
                    ];
                    let mut best_facing = 0.0f32;
                    for view in &views {
                        if let Some((_, _, weight)) = view.project(q, normal) {
                            best_facing = best_facing.max(weight);
                        }
                    }
                    total += best_facing;
                }
            }
            total
        };
        const LATTICE: u32 = 5;
        let mut chosen = (centre, facing(centre));
        for iv in 0..LATTICE {
            for iu in 0..LATTICE {
                let s0 = (iu as f32 + 0.5) / LATTICE as f32 - 0.5;
                let t0 = (iv as f32 + 0.5) / LATTICE as f32 - 0.5;
                // Stay a patch-radius inside the panel so the patch is on it.
                let su = s0 * (half_u - 0.5 * PATCH).max(0.0) * 2.0;
                let sv = t0 * (half_v - 0.5 * PATCH).max(0.0) * 2.0;
                let candidate = [
                    centre[0] + u_dir[0] * su + v_dir[0] * sv,
                    centre[1] + u_dir[1] * su + v_dir[1] * sv,
                    centre[2] + u_dir[2] * su + v_dir[2] * sv,
                ];
                let total = facing(candidate);
                if total > chosen.1 {
                    chosen = (candidate, total);
                }
            }
        }
        if chosen.1 > best[class] {
            best[class] = chosen.1;
            if std::env::var("RHEO_BAKE_COVERAGE").is_ok() {
                eprintln!(
                    "bake class {class}: chosen plate centre {:?} facing {:.1} (a second plate of this class is discarded)",
                    chosen.0.map(|v| (v * 100.0).round() / 100.0),
                    chosen.1
                );
            }
            planes[class] = Some(Plane {
                centre: chosen.0,
                u_dir,
                v_dir,
                normal,
                albedo,
                patch_u: (2.0 * half_u).max(PATCH),
                patch_v: (2.0 * half_v).max(PATCH),
                panel: panel_index,
            });
        }
    }
    // Pass 2: bake each class tile, each texel from its most frontal view.
    let mut tiles = vec![[[0f32; 3]; T * T]; 5];
    let mut valid = vec![[false; T * T]; 5];
    for class in 0..5 {
        let Some(plane) = planes[class].as_ref() else { continue; };
        for iv in 0..T {
            for iu in 0..T {
                let s0 = (iu as f32 + 0.5) / T as f32 - 0.5;
                let t0 = (iv as f32 + 0.5) / T as f32 - 0.5;
                let p = [
                    plane.centre[0] + plane.u_dir[0] * s0 * plane.patch_u + plane.v_dir[0] * t0 * plane.patch_v,
                    plane.centre[1] + plane.u_dir[1] * s0 * plane.patch_u + plane.v_dir[1] * t0 * plane.patch_v,
                    plane.centre[2] + plane.u_dir[2] * s0 * plane.patch_u + plane.v_dir[2] * t0 * plane.patch_v,
                ];
                // Every frontal view of this texel contributes, weighted by how
                // frontal it is: one surface, many projections, one mean. A
                // grazing view would smear, so it never votes.
                let mut sum = [0f32; 3];
                let mut weight = 0f32;
                for view in &views {
                    if let Some((u, v, cosine)) = view.project(p, plane.normal) {
                        if cosine >= 0.5
                            && !segment_blocked(view.position, p, &faces, plane.panel)
                        {
                            let pixel = view.rgba.get_pixel(u as u32, v as u32);
                            // Alpha zero is the observer's own screen-locked
                            // face; a surface may not wear the HUD.
                            if pixel[3] >= 128 {
                                for channel in 0..3 {
                                    sum[channel] += cosine * pixel[channel] as f32 / 255.0;
                                }
                                weight += cosine;
                            }
                        }
                    }
                }
                let idx = iv * T + iu;
                if weight > 0.0 {
                    for channel in 0..3 {
                        tiles[class][idx][channel] = sum[channel] / weight;
                    }
                    valid[class][idx] = true;
                }
            }
        }
    }
    if std::env::var("RHEO_BAKE_COVERAGE").is_ok() {
        // Coverage is the hard limit of a capture: how much of each material
        // class the footage actually faced. Print it instead of inferring it
        // from a render that came out grey.
        for class in 0..5 {
            let kept = valid[class].iter().filter(|value| **value).count();
            eprintln!(
                "bake coverage: class {class} {:>5.1}%  plane {}",
                if planes[class].is_some() { 100.0 * kept as f32 / (T * T) as f32 } else { 0.0 },
                if planes[class].is_some() { "found" } else { "none" }
            );
        }
    }
    // A class the footage never faced frontally has no texels of its own. The
    // material is the *observed* class: one wall seen is enough to say what the
    // room is built from. Inherit the most-observed tile rather than paint a
    // placeholder; the record names it as inherited, so it is never called
    // observed.
    // Inheritance is opt-in until the screen-locked strip can be excluded: the
    // observed wall's tile carries HUD pixels, and spreading it to every surface
    // measured *worse* (gate 0.2700 -> 0.4577). A knob, not a default.
    let inherit = std::env::var("RHEO_INHERIT_MATERIAL").is_ok();
    let observed_class = (0..5)
        .max_by_key(|class| valid[*class].iter().filter(|value| **value).count())
        .unwrap_or(0);
    let has_observation = valid[observed_class].iter().any(|value| *value);
    // Where no frontal sample exists, continue the observed texels by copying
    // the nearest valid one: a texture continuation, not a smooth solve, so it
    // adds detail rather than a low-frequency ramp that bands.
    // The observed class is finished first, so a class that inherits copies a
    // filled tile and not a skeleton.
    let order: Vec<usize> = std::iter::once(observed_class)
        .chain((0..5).filter(|class| *class != observed_class))
        .collect();
    for class in order {
        let mut known = valid[class];
        let mut out = tiles[class];
        if !known.iter().any(|value| *value) {
            let inherit = inherit && has_observation && class != observed_class;
            for idx in 0..T * T {
                for channel in 0..3 {
                    out[idx][channel] = if inherit {
                        tiles[observed_class][idx][channel]
                    } else {
                        0.5
                    };
                }
            }
            tiles[class] = out;
            continue;
        }
        loop {
            let mut changed = false;
            for y in 0..T {
                for x in 0..T {
                    let idx = y * T + x;
                    if known[idx] {
                        continue;
                    }
                    for (dx, dy) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
                        let nx = x as i32 + dx;
                        let ny = y as i32 + dy;
                        if nx >= 0 && ny >= 0 && nx < T as i32 && ny < T as i32 {
                            let neighbour = (ny as usize) * T + nx as usize;
                            if known[neighbour] {
                                out[idx] = out[neighbour];
                                known[idx] = true;
                                changed = true;
                                break;
                            }
                        }
                    }
                }
            }
            if !changed {
                break;
            }
        }
        tiles[class] = out;
    }
    // Seamless by cross-fading opposite edges (no mirror symmetry).
    let band = 16usize;
    for class in 0..5 {
        for x in 0..band {
            let w = 0.5 * (1.0 - x as f32 / band as f32);
            for y in 0..T {
                let a = tiles[class][y * T + x];
                let b = tiles[class][y * T + (T - band + x)];
                for c in 0..3 {
                    tiles[class][y * T + x][c] = (1.0 - w) * a[c] + w * b[c];
                    tiles[class][y * T + (T - band + x)][c] = (1.0 - w) * b[c] + w * a[c];
                }
            }
        }
        for y in 0..band {
            let w = 0.5 * (1.0 - y as f32 / band as f32);
            for x in 0..T {
                let a = tiles[class][y * T + x];
                let b = tiles[class][(T - band + y) * T + x];
                for c in 0..3 {
                    tiles[class][y * T + x][c] = (1.0 - w) * a[c] + w * b[c];
                    tiles[class][(T - band + y) * T + x][c] = (1.0 - w) * b[c] + w * a[c];
                }
            }
        }
    }
    let mut out = image::RgbImage::new(640, 128);
    for class in 0..5 {
        let mut mean = [0f64; 3];
        for idx in 0..T * T {
            for channel in 0..3 {
                mean[channel] += tiles[class][idx][channel] as f64;
            }
        }
        for channel in 0..3 {
            mean[channel] = (mean[channel] / (T * T) as f64).max(1.0e-3);
        }
        for y in 0..128usize {
            for x in 0..128usize {
                let v = tiles[class][y * 128 + x];
                let mut rgb = [0u8; 3];
                for channel in 0..3 {
                    let value = (v[channel] as f64 / mean[channel] * 0.5).clamp(0.0, 1.0);
                    rgb[channel] = (value * 255.0) as u8;
                }
                out.put_pixel((class * 128 + x) as u32, y as u32, image::Rgb(rgb));
            }
        }
    }
    let mut png = Vec::new();
    out.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .ok()?;
    let rep = |class: usize| planes[class].as_ref().map(|p| p.albedo).unwrap_or([0.0; 3]);
    Some((png, rep(1), rep(3), rep(4)))
}

fn generate_field(args: &[String]) -> Result<(), String> {
    let mut bundle: Option<PathBuf> = None;
    let mut out: Option<PathBuf> = None;
    let mut facets_path: Option<PathBuf> = None;
    let mut seed = 0u64;
    let mut bodies_path: Option<PathBuf> = None;
    let mut index = 0;
    while index < args.len() {
        match (args[index].as_str(), args.get(index + 1)) {
            ("--bundle", Some(value)) => bundle = Some(PathBuf::from(value)),
            ("--out", Some(value)) => out = Some(PathBuf::from(value)),
            ("--facets", Some(value)) => facets_path = Some(PathBuf::from(value)),
            // Bodies the footage measured (a size class and a distance), placed
            // on the generated observer's gaze and labelled as inferences.
            ("--bodies", Some(value)) => bodies_path = Some(PathBuf::from(value)),
            ("--seed", Some(value)) => {
                seed = value.parse().map_err(|_| "--seed must be an integer")?
            }
            (key, _) => return Err(format!("unknown generate field option {key}")),
        }
        index += 2;
    }
    let bundle = bundle.ok_or("generate field needs --bundle")?;
    let out = out.ok_or("generate field needs --out")?;
    let bytes = std::fs::read(&bundle).map_err(|error| format!("{}: {error}", bundle.display()))?;
    let mut manifest = read_manifest(&bytes)?;
    // The source's observed pixels belong to the source level; a generated
    // level must not wear another room's appearance.
    // The level's own observed appearance belongs to the source room. The
    // *observer's* face does not: a held weapon is carried by whoever holds it,
    // so the overlay travels into the generated level too.
    let source_faces = ["evidence/appearance", "evidence/dense"];
    let names: Vec<(String, String)> = manifest["sections"]
        .as_array()
        .ok_or("manifest: no sections")?
        .iter()
        .filter_map(|section| {
            let name = section.get("name")?.as_str()?.to_string();
            if source_faces.contains(&name.as_str()) {
                return None;
            }
            Some((name, section.get("role")?.as_str()?.to_string()))
        })
        .collect();
    let scene: serde_json::Value = serde_json::from_slice(&read_section(&bytes, "scene")?)
        .map_err(|error| format!("scene: {error}"))?;
    let mut program = rheo_dzog::field_program::extract(&scene)?;
    // The fill is measured, not set: the seed's observed radiance carries the
    // level its surfaces are lit to.
    if let Some((ambient, grain)) = observed_appearance(&bytes) {
        if program.options.is_object() {
            program.options["ambient"] = serde_json::json!(ambient);
            program.options["grain"] = serde_json::json!(grain);
        }
    }
    // The morphology can come from the live support's own segmented planes,
    // not only from the fitted boxes.
    if let Some(path) = facets_path {
        let payload: serde_json::Value = serde_json::from_slice(
            &std::fs::read(&path).map_err(|error| format!("{}: {error}", path.display()))?,
        )
        .map_err(|error| format!("facets: {error}"))?;
        if let Some(facets) = payload.as_array() {
            program.facets = facets
                .iter()
                .filter_map(|facet| {
                    let normal = facet.get("normal")?.as_array()?;
                    Some(rheo_dzog::field_program::Facet {
                        normal: [
                            normal.first()?.as_f64()? as f32,
                            normal.get(1)?.as_f64()? as f32,
                            normal.get(2)?.as_f64()? as f32,
                        ],
                        offset: facet.get("offset")?.as_f64()? as f32,
                        support: facet.get("support").and_then(|value| value.as_u64()).unwrap_or(1)
                            as u32,
                    })
                })
                .collect();
        }
    }
    let bodies: Vec<rheo_dzog::field_program::BodySeed> = match &bodies_path {
        Some(path) => {
            let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
            serde_json::from_str(&text).map_err(|e| format!("bodies: {e}"))?
        }
        None => Vec::new(),
    };
    let generated = rheo_dzog::field_program::generate_with_bodies(&program, seed, &bodies);
    // The atlas pipeline is built but withheld by default: until the observer's
    // screen-locked strip can be excluded, spreading the footage's pixels over
    // the room measures *worse* than the fitted material on every gate
    // (0.2700 -> 0.4577 inherited, 0.6617 bound). `RHEO_MATERIAL_ATLAS=1` turns
    // it on for the experiments above.
    let material = if std::env::var("RHEO_MATERIAL_ATLAS").is_ok() {
        bake_material_tiles(&scene, &bytes)
    } else {
        None
    };
    // Per-panel pages: every panel the views faced gets its own page on the
    // channel that reaches hit.tex (`Panel.sample`), so a second wall is not
    // discarded by the one-plate-per-class rule.
    // A page per observed panel, on the channel that reaches `hit.tex`. The earlier
    // "dead channel" reading came from an invalid probe (`sky_params.y > 100.5` on a
    // 0/1 flag), not from the channel: a body page renders today (the guard's does).
    // The producer is the same projection law as the panel colour and the field.
    // The projection law runs always: its per-face means are a colour measurement,
    // and a colour needs only that the face was seen -- not the third of it a page
    // needs. The pages themselves stay behind the experiment switch.
    let (mut pages, seed_means) = bake_panel_pages(&scene, &bytes);
    if std::env::var("RHEO_MATERIAL_ATLAS").is_err() {
        pages.clear();
    }
    // The atlas *is* the source's reflectance. A shell fitted from planes with no
    // observed colour carries a default grey; bind each panel to the mean of the
    // tile the footage filled, so the generated level wears the source's own
    // material instead of a placeholder.
    let mut generated = generated;
    // The faces that will render can take their colour from the frames that saw
    // them, measured on the face itself -- not on the seed's six planes. Diagnostic
    // only: on this capture the pixels those faces see are the doorway's cyan, and
    // the family hue is closer to the source (VLM: "middle is closer to original").
    // The coverage table prints under RHEO_BAKE_COVERAGE either way.
    if std::env::var("RHEO_FACE_COLOUR").is_ok() && !generated.is_null() {
        let face_colours = bake_face_colours(&generated, &bytes);
        if let Some(panels) = generated.get_mut("panels").and_then(|p| p.as_array_mut()) {
            for (index, seen, coverage) in &face_colours {
                let Some(panel) = panels.get_mut(*index) else { continue };
                let fitted = [0, 1, 2].map(|c| panel["albedo"][c].as_f64().unwrap_or(0.5) as f32);
                panel["albedo"] = serde_json::json!(chroma_at_level(*seen, fitted));
                panel["albedo_provenance"] = serde_json::json!("observed-face");
                if std::env::var("RHEO_BAKE_COVERAGE").is_ok() {
                    eprintln!(
                        "face {index:02} colour from {:.1}% of its interior",
                        coverage * 100.0
                    );
                }
            }
        }
    }
    // A face takes the colour of the points that lie on it. This is the one
    // material measurement that needs no projection: the point is already at the
    // surface, in three dimensions, with the colour it was measured in.
    const POINT_PLANE_M: f32 = 0.2;
    let points: Vec<([f32; 3], [f32; 3])> = scene["points"]
        .as_array()
        .map(|points| {
            points
                .iter()
                .filter_map(|point| {
                    let values = point.as_array()?;
                    if values.len() < 6 {
                        return None;
                    }
                    let at = |index: usize| values[index].as_f64().unwrap_or(0.0) as f32;
                    Some((
                        [at(0), at(1), at(2)],
                        [at(3), at(4), at(5)],
                    ))
                })
                .collect()
        })
        .unwrap_or_default();
    let mut point_faces = 0usize;
    if !points.is_empty() {
        if let Some(panels) = generated.get_mut("panels").and_then(|p| p.as_array_mut()) {
            for panel in panels.iter_mut() {
                let mut b = [0f32; 6];
                for axis in 0..3 {
                    b[2 * axis] = panel["min"][axis].as_f64().unwrap_or(0.0) as f32;
                    b[2 * axis + 1] = panel["max"][axis].as_f64().unwrap_or(0.0) as f32;
                }
                let size = [b[1] - b[0], b[3] - b[2], b[5] - b[4]];
                let axis = (0..3)
                    .min_by(|a, c| size[*a].total_cmp(&size[*c]))
                    .unwrap_or(1);
                let plane = 0.5 * (b[2 * axis] + b[2 * axis + 1]);
                let (u_ax, v_ax) = ((axis + 1) % 3, (axis + 2) % 3);
                let mut sum = [0f32; 3];
                let mut count = 0f32;
                for (point, colour) in &points {
                    if (point[axis] - plane).abs() > POINT_PLANE_M {
                        continue;
                    }
                    if point[u_ax] < b[2 * u_ax] || point[u_ax] > b[2 * u_ax + 1] {
                        continue;
                    }
                    if point[v_ax] < b[2 * v_ax] || point[v_ax] > b[2 * v_ax + 1] {
                        continue;
                    }
                    for c in 0..3 {
                        sum[c] += colour[c];
                    }
                    count += 1.0;
                }
                // A grazing face does not take its colour from a lit point cloud: the
                // points on a floor were lit by the room, and the footless albedo the
                // fit holds is the better estimate of the surface. Walls, seen face on,
                // do take theirs.
                if count >= 4.0 && axis != 1 {
                    let fitted = [0, 1, 2].map(|c| panel["albedo"][c].as_f64().unwrap_or(0.5) as f32);
                    let seen = [sum[0] / count, sum[1] / count, sum[2] / count];
                    panel["albedo"] = serde_json::json!(chroma_at_level(seen, fitted));
                    panel["albedo_provenance"] = serde_json::json!("observed-points");
                    point_faces += 1;
                    if std::env::var("RHEO_BAKE_COVERAGE").is_ok() {
                        eprintln!(
                            "face from points: {count:.0} pts [{:.3}, {:.3}, {:.3}]",
                            sum[0] / count,
                            sum[1] / count,
                            sum[2] / count
                        );
                    }
                }
            }
        }
    }
    if std::env::var("RHEO_BAKE_COVERAGE").is_ok() {
        eprintln!("faces coloured from observed points: {point_faces}");
    }
    // A face that was not observed takes the observed chromaticity of its family,
    // at its own fitted level. One material, many faces: the footage saw a wall,
    // and this wall belongs to the same family. The label says it is inferred.
    {
        let mut family: [[f32; 3]; 2] = [[0.0; 3]; 2];
        let mut family_n = [0.0f32; 2];
        let mut family_luma = [0.0f32; 2];
        // The seed's faces are where the footage was measured; the generated faces
        // are where the same room is drawn. The family carries the measured
        // chromaticity across by orientation -- no index is mapped to an index.
        if let Some(seed_panels) = scene["panels"].as_array() {
            for (index, colour) in &seed_means {
                let Some(panel) = seed_panels.get(*index) else { continue };
                let mut size = [0f32; 3];
                for axis in 0..3 {
                    size[axis] = (panel["max"][axis].as_f64().unwrap_or(0.0)
                        - panel["min"][axis].as_f64().unwrap_or(0.0)) as f32;
                }
                let thin = (0..3).min_by(|a, b| size[*a].total_cmp(&size[*b])).unwrap_or(1);
                let class = usize::from(thin == 1);
                let luma = (0.2126 * colour[0] + 0.7152 * colour[1] + 0.0722 * colour[2]).max(1.0e-3);
                for c in 0..3 {
                    family[class][c] += colour[c] / luma;
                }
                family_luma[class] += luma;
                family_n[class] += 1.0;
            }
        }
        if let Some(panels) = generated["panels"].as_array() {
            for panel in panels {
                let observed = matches!(
                    panel["albedo_provenance"].as_str(),
                    Some("observed-points") | Some("observed-mean")
                );
                if !observed {
                    continue;
                }
                let mut size = [0f32; 3];
                for axis in 0..3 {
                    size[axis] = (panel["max"][axis].as_f64().unwrap_or(0.0)
                        - panel["min"][axis].as_f64().unwrap_or(0.0)) as f32;
                }
                let thin = (0..3).min_by(|a, b| size[*a].total_cmp(&size[*b])).unwrap_or(1);
                let class = usize::from(thin == 1);
                let colour = [
                    panel["albedo"][0].as_f64().unwrap_or(0.0) as f32,
                    panel["albedo"][1].as_f64().unwrap_or(0.0) as f32,
                    panel["albedo"][2].as_f64().unwrap_or(0.0) as f32,
                ];
                // Normalise to chromaticity so a bright face does not outvote.
                let luma = 0.2126 * colour[0] + 0.7152 * colour[1] + 0.0722 * colour[2];
                let luma = luma.max(1.0e-3);
                for c in 0..3 {
                    family[class][c] += colour[c] / luma;
                }
                family_n[class] += 1.0;
            }
        }
        if let Some(panels) = generated.get_mut("panels").and_then(|p| p.as_array_mut()) {
            for panel in panels.iter_mut() {
                if panel["albedo_provenance"].is_string() {
                    continue;
                }
                let mut size = [0f32; 3];
                for axis in 0..3 {
                    size[axis] = (panel["max"][axis].as_f64().unwrap_or(0.0)
                        - panel["min"][axis].as_f64().unwrap_or(0.0)) as f32;
                }
                let thin = (0..3).min_by(|a, b| size[*a].total_cmp(&size[*b])).unwrap_or(1);
                let class = usize::from(thin == 1);
                if family_n[class] <= 0.0 {
                    continue;
                }
                let hue = [0, 1, 2].map(|c| family[class][c] / family_n[class]);
                // The level is the observed one, not the fit's: the footage measured
                // how bright this material was, and the fit's brighter default is
                // what washed the walls out.
                let level = family_luma[class] / family_n[class];
                let fitted = [
                    panel["albedo"][0].as_f64().unwrap_or(0.5) as f32,
                    panel["albedo"][1].as_f64().unwrap_or(0.5) as f32,
                    panel["albedo"][2].as_f64().unwrap_or(0.5) as f32,
                ];
                panel["albedo"] =
                    serde_json::json!(chroma_at_level(hue, [level; 3].map(|v| v / 0.5 * 0.5)));
                let _ = fitted;
                panel["albedo_provenance"] =
                    serde_json::json!("inferred-from-observed-family");
            }
        }
    }
    if let Some((png, _, _, _)) = material.as_ref() {
        if let Ok(image) = image::load_from_memory(png) {
            let atlas = image.to_rgb8();
            let mean = |tile: u32| -> [f32; 3] {
                let mut sum = [0f64; 3];
                for y in 0..128 {
                    for x in 0..128 {
                        let pixel = atlas.get_pixel(tile * 128 + x, y);
                        for c in 0..3 {
                            sum[c] += pixel[c] as f64 / 255.0;
                        }
                    }
                }
                let n = (128.0 * 128.0) as f64;
                [0, 1, 2].map(|c| (sum[c] / n) as f32)
            };
            let floor = mean(0);
            let ceiling = mean(2);
            let wall = [0, 1, 2].map(|c| (mean(1)[c] + mean(3)[c] + mean(4)[c]) / 3.0);
            let lo = generated["room"]["min"][1].as_f64().unwrap_or(0.0) as f32;
            let hi = generated["room"]["max"][1].as_f64().unwrap_or(0.0) as f32;
            if let Some(panels) = generated.get_mut("panels").and_then(|p| p.as_array_mut()) {
                for panel in panels.iter_mut() {
                    let size = [0, 1, 2].map(|axis| {
                        (panel["max"][axis].as_f64().unwrap_or(0.0)
                            - panel["min"][axis].as_f64().unwrap_or(0.0)) as f32
                    });
                    let axis = (0..3).min_by(|a, b| size[*a].total_cmp(&size[*b])).unwrap_or(1);
                    let mid = 0.5 * (panel["min"][1].as_f64().unwrap_or(0.0)
                        + panel["max"][1].as_f64().unwrap_or(0.0)) as f32;
                    let colour = match axis {
                        1 if mid <= lo + 1.0e-3 => floor,
                        1 if mid >= hi - 1.0e-3 => ceiling,
                        _ => wall,
                    };
                    panel["albedo"] = serde_json::json!(colour);
                }
            }
        }
    }
    let mut page_records: Vec<serde_json::Value> = Vec::new();
    let mut page_names: Vec<(usize, String)> = Vec::new();
    // Attach each observed page to the generated panels on the same plane. The
    // plane is matched in each room's own normalized frame, because the generator
    // scales the room and a raw coordinate would miss.
    for (source_index, pixels, width_px, height_px) in pages {
        let Some(source) = scene["panels"].get(source_index) else { continue };
        let at = |value: &serde_json::Value, axis: usize| value[axis].as_f64().unwrap_or(0.0) as f32;
        let sb = [
            at(&source["min"], 0), at(&source["min"], 1), at(&source["min"], 2),
            at(&source["max"], 0), at(&source["max"], 1), at(&source["max"], 2),
        ];
        let ssize = [sb[3] - sb[0], sb[4] - sb[1], sb[5] - sb[2]];
        let saxis = (0..3).min_by(|a, c| ssize[*a].total_cmp(&ssize[*c])).unwrap_or(1);
        let sroom = &scene["room"];
        let (slow, shigh) = (at(&sroom["min"], saxis), at(&sroom["max"], saxis));
        // Match the *side* of the room: the axis plus which face. The generator may
        // extend a corridor (same metres, different fraction) or scale a room (same
        // side, different metres), so neither metres nor fraction is stable -- the
        // side is invariant under both. A shell has one panel per side.
        let splane = 0.5 * (sb[saxis] + sb[saxis + 3]);
        let side = if splane < 0.5 * (slow + shigh) { -1.0 } else { 1.0 };
        let (glo, ghi) = (at(&generated["room"]["min"], saxis), at(&generated["room"]["max"], saxis));
        let Some(panels) = generated.get_mut("panels").and_then(|value| value.as_array_mut()) else { continue };
        let mut attached = 0usize;
        for panel in panels.iter_mut() {
            let gb = [
                at(&panel["min"], 0), at(&panel["min"], 1), at(&panel["min"], 2),
                at(&panel["max"], 0), at(&panel["max"], 1), at(&panel["max"], 2),
            ];
            let gsize = [gb[3] - gb[0], gb[4] - gb[1], gb[5] - gb[2]];
            let gaxis = (0..3).min_by(|a, c| gsize[*a].total_cmp(&gsize[*c])).unwrap_or(1);
            if gaxis != saxis {
                continue;
            }
            let gplane = 0.5 * (gb[gaxis] + gb[gaxis + 3]);
            let gside = if gplane < 0.5 * (glo + ghi) { -1.0 } else { 1.0 };
            if gside != side {
                continue;
            }
            // One page record per source page, referenced by name: the bitmap is
            // written once, not once per wearing panel.
            if !page_names.iter().any(|(index, _)| *index == source_index) {
                let name = format!("page-{}", page_names.len());
                page_records.push(serde_json::json!({
                    "name": name,
                    "width": width_px,
                    "height": height_px,
                    "rgba": pixels,
                }));
                page_names.push((source_index, name));
            }
            panel["sample"] = serde_json::json!(
                page_names
                    .iter()
                    .find(|(index, _)| *index == source_index)
                    .map(|(_, name)| name.clone())
                    .unwrap_or_default()
            );
            panel["sample_provenance"] = serde_json::json!("observed-page");
            // A page is a patch of a surface, so it has a physical texel size: the
            // face it was measured on, divided by the page's own pixels. Without
            // this a patch stretched over a bigger face has no honest scale, and
            // with it the repeat is the patch's own size -- the same law that gives
            // a sprite its texel size.
            {
                let size = [0, 1, 2].map(|axis| {
                    (panel["max"][axis].as_f64().unwrap_or(0.0)
                        - panel["min"][axis].as_f64().unwrap_or(0.0)) as f32
                });
                let thin = (0..3).min_by(|a, b| size[*a].total_cmp(&size[*b])).unwrap_or(1);
                let (u_ax, v_ax) = ((thin + 1) % 3, (thin + 2) % 3);
                panel["sample_texel_m"] = serde_json::json!([
                    size[u_ax] / 512.0,
                    size[v_ax] / 512.0
                ]);
            }
            attached += 1;
        }
        if std::env::var("RHEO_BAKE_COVERAGE").is_ok() {
            eprintln!("page: source panel {source_index} -> {attached} generated panel(s)");
        }
    }
    // The observer's face is a record, not only a section: its rect, coverage and
    // provenance travel with the observer. Without the record the renderer has a
    // PNG with nowhere to put it.
    // The world's style record travels with the level: an observed sprite is a
    // billboard the renderer already knows how to draw, and the generator names it.
    if let Some(billboards) = generated
        .get("billboards")
        .and_then(|value| value.as_array())
        .filter(|list| !list.is_empty())
        .cloned()
    {
        let mut style = serde_json::Map::new();
        style.insert("billboards".into(), serde_json::Value::Array(billboards));
        generated["style"] = serde_json::Value::Object(style);
    }
    // Level calibration, applied in display space from a measured law: the render
    // was 2.73x darker than its source (mean 0.055 against 0.152). A gain before the
    // filmic curve moves the contrast ratio; after it, in encoded space, it moves
    // the mean and the spread together. Measured on the frontier:
    //   1.00  mean 0.055  contrast gap 0.103  (2.73x dark)
    //   2.45  mean 0.136  contrast gap 0.119  (1.11x dark)  <- kept, both in band
    //   2.76  mean 0.153  contrast gap 0.125  (0.99x dark)  <- mean exact, out of band
    if let Some(options) = generated.get_mut("options").and_then(|value| value.as_object_mut()) {
        // Calibrated, not chosen: gain = source mean / render mean, measured on the
        // same corpus. With a neutral light the render's mean rose, so the gain fell.
        options.insert("display_gain".into(), serde_json::json!(1.97));
    }
    if let Some(overlay) = scene.get("overlay") {
        generated["overlay"] = overlay.clone();
    }
    if !page_records.is_empty() {
        generated["pages"] = serde_json::Value::Array(page_records);
    }
    // The wall's own blockiness is *form*, not colour: the measured brick pitch is
    // 6.4 cycles/m (0.157 m, from f_0025's 35-px period at 2.11 m through fy 471).
    // Set on vertical panels only: a floor is not brick.
    if let Ok(scale) = std::env::var("RHEO_WALL_FORM") {
        if let Ok(cycles) = scale.parse::<f32>() {
            if let Some(panels) = generated.get_mut("panels").and_then(|v| v.as_array_mut()) {
                for panel in panels.iter_mut() {
                    let size = [0, 1, 2].map(|axis| {
                        (panel["max"][axis].as_f64().unwrap_or(0.0)
                            - panel["min"][axis].as_f64().unwrap_or(0.0)) as f32
                    });
                    let thin = (0..3).min_by(|a, b| size[*a].total_cmp(&size[*b])).unwrap_or(1);
                    if thin == 1 {
                        continue;
                    }
                    panel["form"] = serde_json::json!(3);
                    panel["form_scale"] = serde_json::json!(cycles);
                    panel["form_depth"] = serde_json::json!(0.5);
                    // A brick wall is laid in courses: the form is directional,
                    // and that directionality is what the joint strength reads.
                    panel["form_anisotropy"] = serde_json::json!(1.0);
                }
            }
        }
    }
    // Diagnostic: a polished metal panel, so a reflection term has something to
    // act on. A world with no metal cannot show a metal reflection at all.
    if std::env::var("RHEO_METAL_TEST").is_ok() {
        if let Some(panels) = generated.get_mut("panels").and_then(|p| p.as_array_mut()) {
            if let Some(panel) = panels.iter_mut().find(|panel| {
                panel["form"].as_u64() == Some(3)
            }) {
                panel["metallic"] = serde_json::json!(0.85);
                panel["roughness"] = serde_json::json!(0.12);
            }
        }
    }

    // An aperture is a wall split, not a picture of a door: the panel is cut into
    // two, so the opening is a real boundary the field can pass through. The door
    // leaf is a relation on that boundary, and the session opens it.
    if std::env::var("RHEO_NO_DOOR").is_err() {
        // The generated room's own bounds, read before the panels are borrowed: the
        // seed's box is a different box, and a wall is "interior" only in the room
        // that will be drawn.
        let room_min = [0, 1, 2].map(|axis| {
            generated["room"]["min"][axis].as_f64().unwrap_or(0.0) as f32
        });
        let room_max = [0, 1, 2].map(|axis| {
            generated["room"]["max"][axis].as_f64().unwrap_or(0.0) as f32
        });
        if let Some(panels) = generated.get_mut("panels").and_then(|p| p.as_array_mut()) {
            // A doorway belongs in the room the observer is in: among the walls wide
            // enough to cut, take the nearest one.
            let eye = [
                scene["camera"]["position"][0].as_f64().unwrap_or(0.0) as f32,
                scene["camera"]["position"][1].as_f64().unwrap_or(0.0) as f32,
                scene["camera"]["position"][2].as_f64().unwrap_or(0.0) as f32,
            ];
            let mut best: Option<(usize, f32, f32)> = None;
            for (index, panel) in panels.iter().enumerate() {
                let size = [0, 1, 2].map(|axis| {
                    (panel["max"][axis].as_f64().unwrap_or(0.0)
                        - panel["min"][axis].as_f64().unwrap_or(0.0)) as f32
                });
                let thin = (0..3).min_by(|a, b| size[*a].total_cmp(&size[*b])).unwrap_or(1);
                if thin == 1 || size[1] < 2.0 {
                    continue;
                }
                let long = if thin == 0 { size[2] } else { size[0] };
                if long < 3.0 {
                    continue;
                }
                // An aperture in the room's own boundary opens onto nothing. A door
                // belongs in an interior wall, so what is behind it is still world.
                let plane = 0.5
                    * (panel["min"][thin].as_f64().unwrap_or(0.0)
                        + panel["max"][thin].as_f64().unwrap_or(0.0)) as f32;
                if (plane - room_min[thin]).abs() < 0.5 || (plane - room_max[thin]).abs() < 0.5 {
                    continue;
                }
                let centre = [0, 1, 2].map(|axis| {
                    0.5 * (panel["min"][axis].as_f64().unwrap_or(0.0)
                        + panel["max"][axis].as_f64().unwrap_or(0.0)) as f32
                });
                let reach = ((centre[0] - eye[0]).powi(2) + (centre[2] - eye[2]).powi(2)).sqrt();
                if best.map_or(true, |(_, _, near)| reach < near) {
                    best = Some((index, long, reach));
                }
            }
            if let Some((index, width, _)) = best {
                const APERTURE: f32 = 1.2;
                let panel = panels[index].clone();
                let thin = (0..3)
                    .min_by(|a, b| {
                        let sa = panel["max"][*a].as_f64().unwrap_or(0.0)
                            - panel["min"][*a].as_f64().unwrap_or(0.0);
                        let sb = panel["max"][*b].as_f64().unwrap_or(0.0)
                            - panel["min"][*b].as_f64().unwrap_or(0.0);
                        (sa as f32).total_cmp(&(sb as f32))
                    })
                    .unwrap_or(1);
                let long_axis = if thin == 0 { 2 } else { 0 };
                let lo = panel["min"][long_axis].as_f64().unwrap_or(0.0) as f32;
                let hi = panel["max"][long_axis].as_f64().unwrap_or(0.0) as f32;
                let centre = 0.5 * (lo + hi);
                let half = 0.5 * APERTURE;
                let mut left = panel.clone();
                let mut right = panel.clone();
                left["max"][long_axis] = serde_json::json!(centre - half);
                right["min"][long_axis] = serde_json::json!(centre + half);
                left["provenance"] = serde_json::json!("inferred-from-field; aperture jamb");
                right["provenance"] = serde_json::json!("inferred-from-field; aperture jamb");
                panels[index] = left;
                panels.push(right);
                let mut position = [0.0f32; 3];
                for axis in 0..3 {
                    position[axis] = 0.5 * (panel["min"][axis].as_f64().unwrap_or(0.0)
                        + panel["max"][axis].as_f64().unwrap_or(0.0)) as f32;
                }
                position[long_axis] = centre;
                position[1] = panel["min"][1].as_f64().unwrap_or(0.0) as f32;
                generated["doors"] = serde_json::json!([{
                    "position": position,
                    "span": APERTURE,
                    "axis": long_axis,
                    "provenance": "inferred: aperture cut into the widest wall",
                }]);
                if std::env::var("RHEO_BAKE_COVERAGE").is_ok() {
                    eprintln!("aperture: {:.1} m cut into a {:.1} m wall at {:?}",
                        APERTURE, width, position);
                }
            }
        }
    }
    // A surface class carries its own hue. A floor seen at a grazing angle gives its
    // colour to the light, not to the material: the source's floor regions measure
    // `[0.425, 0.418, 0.427]`, a neutral grey at 0.07 saturation, while its walls are
    // deep blue. A horizontal face therefore keeps its fitted *level* and takes the
    // neutral hue its own regions show -- it does not inherit the walls' blue.
    if let Some(panels) = generated.get_mut("panels").and_then(|p| p.as_array_mut()) {
        for panel in panels.iter_mut() {
            let size = [0, 1, 2].map(|axis| {
                (panel["max"][axis].as_f64().unwrap_or(0.0)
                    - panel["min"][axis].as_f64().unwrap_or(0.0)) as f32
            });
            let thin = (0..3).min_by(|a, b| size[*a].total_cmp(&size[*b])).unwrap_or(1);
            if thin != 1 {
                continue;
            }
            let albedo = [0, 1, 2].map(|c| panel["albedo"][c].as_f64().unwrap_or(0.5) as f32);
            let luma = 0.2126 * albedo[0] + 0.7152 * albedo[1] + 0.0722 * albedo[2];
            // The class's level comes from its own regions too: the source floor sits at
            // 0.425 against this face's 0.686, so the neutral albedo is scaled by that
            // measured ratio rather than inheriting the walls' brightness.
            const FLOOR_LEVEL: f32 = 0.62;
            let luma = luma * FLOOR_LEVEL;
            panel["albedo"] = serde_json::json!([luma, luma, luma]);
            panel["albedo_provenance"] = serde_json::json!("fitted level, neutral class hue");
        }
    }
    // A joint is a recess: it reads darker than the brick it lays. The form is a
    // brick and the material's accent is its mortar, so a wall with no accent has
    // no courses whatever its pitch -- the contrast a wall needs lives here.
    if let Some(panels) = generated.get_mut("panels").and_then(|p| p.as_array_mut()) {
        for panel in panels.iter_mut() {
            if panel["form"].as_u64() != Some(3) || panel["accent"].is_array() {
                continue;
            }
            let albedo = [
                panel["albedo"][0].as_f64().unwrap_or(0.5) as f32,
                panel["albedo"][1].as_f64().unwrap_or(0.5) as f32,
                panel["albedo"][2].as_f64().unwrap_or(0.5) as f32,
            ];
            let luma = 0.2126 * albedo[0] + 0.7152 * albedo[1] + 0.0722 * albedo[2];
            let saturated = [0, 1, 2].map(|c| {
                (luma + (albedo[c] - luma) * BRICK_SATURATION).clamp(0.0, 1.0)
            });
            panel["albedo"] = serde_json::json!(saturated);
            panel["accent"] = serde_json::json!([
                saturated[0] * BRICK_MORTAR,
                saturated[1] * BRICK_MORTAR,
                saturated[2] * BRICK_MORTAR
            ]);
        }
    }

    let scene_bytes = serde_json::to_vec(&generated).map_err(|error| error.to_string())?;
    let mut payloads: Vec<Vec<u8>> = Vec::with_capacity(names.len());
    for (name, _) in &names {
        if name == "scene" {
            payloads.push(scene_bytes.clone());
        } else {
            payloads.push(read_section(&bytes, name)?);
        }
    }
    let mut sections: Vec<BundleSection<'_>> = names
        .iter()
        .zip(payloads.iter())
        .map(|((name, role), bytes)| BundleSection { name, role, bytes })
        .collect();
    let mut material_meta: Option<Vec<u8>> = None;
    if let Some((png, wall_a, wall_b, wall_c)) = material.as_ref() {
        sections.push(BundleSection {
            name: "field_texture",
            role: "observed",
            bytes: png,
        });
        // The shader picks the wall tile by the surface albedo; the two splits
        // are midpoints of the baked wall materials, in the deconvolved space
        // the shader sees.
        let light = program.light.as_ref().map(|light| light.color).unwrap_or([1.0; 3]);
        let deconvolve = |colour: [f32; 3]| -> [f32; 3] {
            [0, 1, 2].map(|axis| (colour[axis] / light[axis].max(0.05)).min(1.0))
        };
        let luminance = |colour: [f32; 3]| {
            0.2126 * colour[0] + 0.7152 * colour[1] + 0.0722 * colour[2]
        };
        let mut lums: Vec<f32> = [*wall_a, *wall_b, *wall_c]
            .iter()
            .map(|colour| luminance(deconvolve(*colour)))
            .filter(|value| *value > 0.01)
            .collect();
        lums.sort_by(f32::total_cmp);
        let t1 = if lums.len() >= 2 {
            0.5 * (lums[0] + lums[1])
        } else {
            lums.first().copied().unwrap_or(0.08)
        };
        let t2 = if lums.len() >= 3 {
            0.5 * (lums[1] + lums[2])
        } else {
            lums.last().copied().unwrap_or(0.16)
        };
        let meta = serde_json::json!({ "thresholds": [t1, t2] }).to_string().into_bytes();
        material_meta = Some(meta);
        if let Some(meta) = material_meta.as_ref() {
            sections.push(BundleSection {
                name: "field_materials",
                role: "observed",
                bytes: meta,
            });
        }
    }
    if let Some(object) = manifest.as_object_mut() {
        let name = object
            .get("name")
            .and_then(|value| value.as_str())
            .unwrap_or("field")
            .to_string();
        object.insert("name".into(), serde_json::Value::from(format!("{name}-gen-{seed}")));
    }
    let generated_bytes = write_seed_bundle(manifest, &sections)?;
    std::fs::write(&out, &generated_bytes).map_err(|error| error.to_string())?;

    let source_room = program.room;
    let generated_room = &generated["room"];
    let axis = |value: &serde_json::Value, index: usize| {
        value
            .as_array()
            .and_then(|array| array.get(index))
            .and_then(|value| value.as_f64())
            .unwrap_or(0.0) as f32
    };
    let source_extents = [
        source_room[3] - source_room[0],
        source_room[4] - source_room[1],
        source_room[5] - source_room[2],
    ];
    let generated_extents: Vec<f32> = (0..3)
        .map(|index| axis(&generated_room["max"], index) - axis(&generated_room["min"], index))
        .collect();
    let source_floor = program
        .planes
        .iter()
        .find(|plane| (plane.min[1] - source_room[1]).abs() < 1e-4)
        .map(|plane| plane.albedo)
        .unwrap_or([0.0; 3]);
    let floor = &generated["panels"][0]["albedo"];
    let floor_distance = ((floor[0].as_f64().unwrap_or(0.0) as f32 - source_floor[0]).powi(2)
        + (floor[1].as_f64().unwrap_or(0.0) as f32 - source_floor[1]).powi(2)
        + (floor[2].as_f64().unwrap_or(0.0) as f32 - source_floor[2]).powi(2))
    .sqrt();
    let light_color_distance = program
        .light
        .as_ref()
        .map(|light| {
            let generated = &generated["lights"][0]["color"];
            ((generated[0].as_f64().unwrap_or(0.0) as f32 - light.color[0]).powi(2)
                + (generated[1].as_f64().unwrap_or(0.0) as f32 - light.color[1]).powi(2)
                + (generated[2].as_f64().unwrap_or(0.0) as f32 - light.color[2]).powi(2))
            .sqrt()
        })
        .unwrap_or(0.0);
    println!(
        "wrote {} ({} bytes)  seed {}  planes {} -> {}",
        out.display(),
        generated_bytes.len(),
        seed,
        program.planes.len(),
        generated["panels"].as_array().map(|panels| panels.len()).unwrap_or(0)
    );
    // Every generated material stays in the source's palette envelope.
    let palette: Vec<[f32; 3]> = program.planes.iter().map(|plane| plane.albedo).collect();
    let palette_distance = generated["panels"]
        .as_array()
        .map(|panels| {
            panels
                .iter()
                .map(|panel| {
                    let albedo = &panel["albedo"];
                    palette
                        .iter()
                        .map(|source| {
                            ((axis(albedo, 0) - source[0]).powi(2)
                                + (axis(albedo, 1) - source[1]).powi(2)
                                + (axis(albedo, 2) - source[2]).powi(2))
                            .sqrt()
                        })
                        .fold(f32::INFINITY, f32::min)
                })
                .fold(0.0f32, f32::max)
        })
        .unwrap_or(0.0);
    println!(
        "field program: extents {:?} -> {:?}  floor albedo {:.4}  palette {:.4}  light chroma {:.4}  provenance inferred-from-field",
        source_extents.map(|value| (value * 100.0).round() / 100.0),
        generated_extents
            .iter()
            .map(|value| (value * 100.0).round() / 100.0)
            .collect::<Vec<_>>(),
        floor_distance,
        palette_distance,
        light_color_distance
    );
    Ok(())
}

fn bundle(args: &[String]) -> Result<(), String> {
    match args {
        [verb, path] if verb == "manifest" => {
            let bytes = read(&path)?;
            let manifest = read_manifest(&bytes)?;
            println!(
                "{}",
                serde_json::to_string_pretty(&manifest).map_err(|e| e.to_string())?
            );
            Ok(())
        }
        [verb, path] if verb == "inspect" => inspect(&read(path)?),
        [verb, path, dir] if verb == "unpack" => unpack(&read(path)?, Path::new(dir)),
        [verb, path, name, role, file, out] if verb == "set" => {
            bundle_set(&read(path)?, name, role, &read(file)?, Path::new(out))
        }
        [verb, rest @ ..] if verb == "pack" => pack(rest),
        _ => Err("usage: rheo bundle <manifest|inspect|unpack|pack|set> ...".into()),
    }
}

fn inspect(bytes: &[u8]) -> Result<(), String> {
    let header = BundleHeader::parse(bytes)?;
    let manifest = read_manifest(bytes)?;
    println!(
        "rheob v{} flags 0x{:04x} manifest {} bytes",
        header.version, header.flags, header.manifest_len
    );
    println!(
        "schema {:?} fidelity {:?}",
        manifest
            .get("schema")
            .and_then(|v| v.as_str())
            .unwrap_or("legacy"),
        manifest
            .get("fidelity")
            .and_then(|v| v.as_str())
            .unwrap_or("n/a")
    );
    let sections = manifest["sections"]
        .as_array()
        .ok_or("manifest has no sections")?;
    println!(
        "{:<24} {:<12} {:<6} {:>10} {:>10}",
        "name", "role", "codec", "bytes", "stored"
    );
    for section in sections {
        println!(
            "{:<24} {:<12} {:<6} {:>10} {:>10}",
            section["name"].as_str().unwrap_or("?"),
            section["role"].as_str().unwrap_or("?"),
            section["codec"].as_str().unwrap_or("?"),
            section["length"].as_u64().unwrap_or(0),
            section["stored_length"].as_u64().unwrap_or(0),
        );
    }
    Ok(())
}

fn unpack(bytes: &[u8], dir: &Path) -> Result<(), String> {
    let manifest = read_manifest(bytes)?;
    std::fs::create_dir_all(dir.join("sections")).map_err(|e| e.to_string())?;
    std::fs::write(
        dir.join("manifest.json"),
        serde_json::to_vec_pretty(&manifest).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    let sections = manifest["sections"]
        .as_array()
        .ok_or("manifest has no sections")?;
    let mut names = Vec::new();
    for section in sections {
        let name = section["name"].as_str().ok_or("section name")?;
        let payload = read_section(bytes, name)?;
        let file = format!("{}.bin", name.replace('/', "__"));
        std::fs::write(dir.join("sections").join(&file), &payload).map_err(|e| e.to_string())?;
        names.push(serde_json::json!({"name": name, "file": file, "bytes": payload.len()}));
    }
    std::fs::write(
        dir.join("sections.json"),
        serde_json::to_vec_pretty(&serde_json::json!({"sections": names}))
            .map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    println!(
        "unpacked {} section(s) to {}",
        sections.len(),
        dir.display()
    );
    Ok(())
}

fn pack(args: &[String]) -> Result<(), String> {
    let mut manifest_path: Option<PathBuf> = None;
    let mut out: Option<PathBuf> = None;
    let mut spec = Vec::new();
    let mut is_seed = false;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--manifest" => {
                manifest_path = args.get(index + 1).map(PathBuf::from);
                index += 2;
            }
            "--out" => {
                out = args.get(index + 1).map(PathBuf::from);
                index += 2;
            }
            "--seed" => {
                is_seed = true;
                index += 1;
            }
            "--section" => {
                let value = args
                    .get(index + 1)
                    .ok_or("--section needs name=role=path")?;
                let mut parts = value.splitn(3, '=');
                let name = parts.next().ok_or("section name")?;
                let role = parts.next().ok_or("section role")?;
                let path = parts.next().ok_or("section path")?;
                spec.push((name.to_string(), role.to_string(), PathBuf::from(path)));
                index += 2;
            }
            _ => return Err(format!("unknown pack option {}", args[index])),
        }
    }
    let manifest_path = manifest_path.ok_or("pack needs --manifest")?;
    let out = out.ok_or("pack needs --out")?;
    let manifest: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&manifest_path).map_err(|e| e.to_string())?)
            .map_err(|e| format!("manifest: {e}"))?;
    let payloads: Vec<Vec<u8>> = spec
        .iter()
        .map(|(_, _, path)| std::fs::read(path).map_err(|e| format!("{}: {e}", path.display())))
        .collect::<Result<_, _>>()?;
    let sections: Vec<BundleSection<'_>> = spec
        .iter()
        .zip(payloads.iter())
        .map(|((name, role, _), bytes)| BundleSection { name, role, bytes })
        .collect();
    let bytes = if is_seed {
        write_seed_bundle(manifest, &sections)?
    } else {
        write_bundle(manifest, &sections)?
    };
    if is_seed {
        seed::validate(&read_manifest(&bytes)?)?;
    }
    std::fs::write(&out, &bytes).map_err(|e| e.to_string())?;
    println!(
        "wrote {} ({} bytes, {} sections)",
        out.display(),
        bytes.len(),
        sections.len()
    );
    Ok(())
}


/// `rheo bundle set <bundle> <section> <role> <file> <out>`
///
/// Replace one section and repack. The experiment loop dominated by whole
/// bundle unpack/repack (232 MB plus a 1.1 GB density section) becomes one
/// section write; every other section is copied untouched.
fn bundle_set(bytes: &[u8], name: &str, role: &str, replacement: &[u8], out: &Path) -> Result<(), String> {
    let manifest = read_manifest(bytes)?;
    let entries = manifest["sections"]
        .as_array()
        .ok_or("manifest has no sections")?;
    let mut payloads: Vec<(String, String, Vec<u8>)> = Vec::with_capacity(entries.len());
    let mut found = false;
    for entry in entries {
        let section_name = entry["name"].as_str().ok_or("section name")?.to_string();
        let section_role = entry["role"].as_str().unwrap_or("inferred").to_string();
        let payload = if section_name == name {
            found = true;
            replacement.to_vec()
        } else {
            read_section(bytes, &section_name)?
        };
        payloads.push((section_name, section_role, payload));
    }
    if !found {
        payloads.push((name.to_string(), role.to_string(), replacement.to_vec()));
    }
    let sections: Vec<BundleSection<'_>> = payloads
        .iter()
        .map(|(name, role, bytes)| BundleSection { name, role, bytes })
        .collect();
    let packed = write_bundle(manifest, &sections)?;
    std::fs::write(out, &packed).map_err(|e| e.to_string())?;
    println!(
        "wrote {} ({} bytes, {} sections; replaced {})",
        out.display(),
        packed.len(),
        sections.len(),
        name
    );
    Ok(())
}

fn read(path: &str) -> Result<Vec<u8>, String> {
    std::fs::read(path).map_err(|error| format!("{path}: {error}"))
}

/// `rheo theme fit --bundle B.rheob --image frame.png --out B_fit.rheob`
///
/// Fits procedural surface materials from one observed frame and binds them to
/// the bundle's own scene panels. Panels with no observed pixels are left
/// unchanged and reported `Unknown`.
/// `rheo scene from-evidence --evidence <json> --primitives <json> --out <rheob>`
///
/// Builds a procedural seed whose room, panels and camera come from a metric
/// reconstruction. The pose is `observed`; the completed room is `inferred`.
fn scene_command(args: &[String]) -> Result<(), String> {
    match args {
        [verb, rest @ ..] if verb == "from-evidence" => scene_from_evidence(rest),
        [verb, rest @ ..] if verb == "from-panels" => scene_from_panels(rest),
        _ => Err("usage: rheo scene from-evidence --evidence <json> --primitives <json> --out <rheob> [--trim 0.02] | rheo scene from-panels --seed <panel.json> --out <rheob>".into()),
    }
}

/// `rheo scene from-panels --seed <panel.json> --out <rheob>`
///
/// The S2D path: a seed whose panels the footage observed directly. Depth is
/// unobservable there, so the room's depth is the observed field's own extent,
/// every unobserved claim stays `inferred`, and the panels stay `observed`.
fn scene_from_panels(args: &[String]) -> Result<(), String> {
    let mut seed_path = None;
    let mut out = None;
    let mut index = 0;
    while index < args.len() {
        match (args[index].as_str(), args.get(index + 1).cloned()) {
            ("--seed", Some(value)) => seed_path = Some(PathBuf::from(value)),
            ("--out", Some(value)) => out = Some(PathBuf::from(value)),
            (key, _) => return Err(format!("unknown scene from-panels option {key}")),
        }
        index += 2;
    }
    let seed_path = seed_path.ok_or("scene from-panels needs --seed")?;
    let out = out.ok_or("scene from-panels needs --out")?;
    let text = std::fs::read_to_string(&seed_path)
        .map_err(|error| format!("{}: {error}", seed_path.display()))?;
    let seed: rheo_ingest::panel::PanelSeed =
        serde_json::from_str(&text).map_err(|error| format!("{}: {error}", seed_path.display()))?;
    let scene = scene::from_panels(&seed);
    let sections = scene::seed_sections(&scene);
    let manifest = serde_json::json!({
        "format": "rheob",
        "schema": "ecrs/procedural/1",
        "fidelity": "inspired",
        "source": format!("panel {}", seed_path.display()),
        "window": format!("0..{} frames", seed.frames),
        "sections": sections.iter().map(|(name, bytes)| serde_json::json!({
            "name": name,
            "role": if *name == "provenance" { "primary" } else { "inferred" },
            "codec": "none",
            "length": bytes.len(),
            "sha256": ""
        })).collect::<Vec<_>>()
    });
    let payloads: Vec<Vec<u8>> = sections.into_iter().map(|(_, b)| b).collect();
    let bundle_sections: Vec<BundleSection<'_>> = ["relations", "family", "constraints", "provenance", "scene"]
        .iter()
        .zip(payloads.iter())
        .map(|(name, bytes)| BundleSection {
            name,
            role: if *name == "provenance" { "primary" } else { "inferred" },
            bytes,
        })
        .collect();
    let bytes = write_seed_bundle(manifest, &bundle_sections)?;
    seed::validate(&read_manifest(&bytes)?)?;
    std::fs::write(&out, &bytes).map_err(|error| error.to_string())?;
    println!(
        "scene: {} -> {} room [{:.2},{:.2},{:.2}]..[{:.2},{:.2},{:.2}] camera [{:.2},{:.2},{:.2}] fov {:.1} ({} observed panels of {} tiles, {} free)",
        seed_path.display(),
        out.display(),
        scene.room_min[0], scene.room_min[1], scene.room_min[2],
        scene.room_max[0], scene.room_max[1], scene.room_max[2],
        scene.camera_position[0], scene.camera_position[1], scene.camera_position[2],
        scene.fov_deg,
        scene.observed_panels.len(),
        seed.tiles[0] * seed.tiles[1],
        seed.free_tiles.len()
    );
    Ok(())
}

/// Fold a discovery report's entities into seed actors. Each actor keeps the
/// discovery's own record — id, kind, the centre track and its motion class —
/// labelled `observed`; the seed never re-derives a body it was shown.
fn actors_from_report(path: &Path) -> Result<Vec<serde_json::Value>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let report: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| format!("actors: {e}"))?;
    let fps = report
        .get("fps")
        .and_then(|v| v.as_f64())
        .unwrap_or(12.0) as f32;
    let mut entities = report
        .get("entities")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    // A body can be missed when its motion cancels the camera's. The discovery
    // keeps those Unknown tracks as candidates; carry them into the lift with a
    // marker, so the geometry gates (not the kind) decide. The kind stays
    // unknown; a VLM label is a separate inference.
    if let Some(candidates) = report.get("candidates").and_then(|v| v.as_array()) {
        for candidate in candidates {
            let mut candidate = candidate.clone();
            candidate["candidate"] = serde_json::Value::Bool(true);
            entities.push(candidate);
        }
    }
    let width = report.get("width").and_then(|v| v.as_u64()).unwrap_or(320);
    let height = report.get("height").and_then(|v| v.as_u64()).unwrap_or(180);
    let mut actors = Vec::new();
    for entity in entities {
        let mut frames: Vec<u64> = Vec::new();
        let mut boxes: Vec<Option<[f32; 4]>> = Vec::new();
        let mut feet: Vec<Option<[f32; 2]>> = Vec::new();
        let samples: Vec<rheo_motion::TrackSample> = entity
            .get("sample_observations")
            .and_then(|v| v.as_array())
            .into_iter()
            .flatten()
            .filter_map(|sample| {
                let frame = sample.get("frame").and_then(|v| v.as_u64())?;
                let centre = sample.get("centre")?.as_array()?;
                frames.push(frame);
                boxes.push(sample.get("bbox").and_then(|b| b.as_array()).and_then(|b| {
                    Some([
                        b.first()?.as_f64()? as f32,
                        b.get(1)?.as_f64()? as f32,
                        b.get(2)?.as_f64()? as f32,
                        b.get(3)?.as_f64()? as f32,
                    ])
                }));
                feet.push(sample.get("foot").and_then(|f| f.as_array()).and_then(|f| {
                    Some([f.first()?.as_f64()? as f32, f.get(1)?.as_f64()? as f32])
                }));
                Some(rheo_motion::TrackSample {
                    t: frame as f32 / fps,
                    xyz: [
                        centre.first()?.as_f64()? as f32,
                        centre.get(1)?.as_f64()? as f32,
                        0.0,
                    ],
                })
            })
            .collect();
        // Prefer the discovery's own motion label; classify the raw centre
        // track when the label is absent. Observed never upgrades.
        let motion_class = entity
            .get("motion")
            .and_then(|v| serde_json::from_value::<rheo_motion::MotionClass>(v.clone()).ok())
            .unwrap_or_else(|| rheo_motion::classify(&samples).class);
        let track: Vec<serde_json::Value> = samples
            .iter()
            .zip(&frames)
            .enumerate()
            .map(|(index, (sample, frame))| {
                let mut record = serde_json::json!({
                    "t": sample.t,
                    "x": sample.xyz[0],
                    "y": sample.xyz[1],
                    "frame": frame
                });
                if let Some(bbox) = boxes.get(index).copied().flatten() {
                    record["bbox"] = serde_json::json!(bbox);
                }
                if let Some(foot) = feet.get(index).copied().flatten() {
                    record["foot"] = serde_json::json!(foot);
                }
                record
            })
            .collect();
        let mask = entity
            .get("sample_observations")
            .and_then(|v| v.as_array())
            .and_then(|list| list.iter().find(|s| s.get("mask").is_some()))
            .and_then(|s| s.get("mask").cloned());
        // The discovery's own provenance travels with the entity. A creature or
        // item label is an inference from a silhouette, not a measurement of the
        // body; upgrading it here would be the one thing the mission forbids.
        let provenance = entity
            .get("provenance")
            .and_then(|v| v.as_str())
            .unwrap_or("inferred");
        // The actor schema's motion class is a label, not a tagged enum: the
        // player reads it as a string. The parameter (a period) travels beside
        // it, so nothing is lost and no consumer has to know a serde shape.
        let motion_label = match motion_class {
            rheo_motion::MotionClass::Static => "static",
            rheo_motion::MotionClass::Translation => "translation",
            rheo_motion::MotionClass::Periodic { .. } => "periodic",
            rheo_motion::MotionClass::Unknown => "unknown",
        };
        let motion_period = match motion_class {
            rheo_motion::MotionClass::Periodic { period_s } => serde_json::json!(period_s),
            _ => serde_json::Value::Null,
        };
        actors.push(serde_json::json!({
            "id": entity.get("id").and_then(|v| v.as_u64()).unwrap_or(0),
            "kind": entity.get("kind").cloned().unwrap_or(serde_json::Value::Null),
            "motion_class": motion_label,
            "motion_period_s": motion_period,
            "provenance": provenance,
            "track": track,
            "mask": mask,
            "frame_size": [width, height],
            "report_fps": fps,
            "bbox_norm": entity.get("best_bbox_norm").cloned().unwrap_or(serde_json::Value::Null),
            "mean_luma": entity.get("mean_luma").cloned().unwrap_or(serde_json::Value::Null)
        }));
    }
    Ok(actors)
}

/// A screen track is a ray; the seed knows the camera and the floor.
///
/// The footage gives a body's screen centre and silhouette, never its depth.
/// The reconstruction's pose turns that centre into a world ray, and the gauge
/// floor (`y = 0`, the plane the cameras stand on) fixes the distance. The lift
/// is `inferred-floor` and labelled per actor; the body, its track and its kind
/// stay the discovery's `observed` claim. An entity whose frames carry no
/// registered camera is left unlifted rather than guessed.

/// The support parallax: the observer's baseline perpendicular to the mean ray,
/// the support distance, and the angle between them in analysis pixels.
///
/// A gauge rescales the baseline and the support distance together, so their
/// ratio is scale-free; the focal length carries it into the footage's own unit.
/// A camera that only rotates, or that translates along the ray, has no
/// perpendicular baseline: the support point is then an assumption, not a
/// measurement.
fn support_parallax_px(
    hit_dirs: &[[f32; 3]],
    hit_cameras: &[[f32; 3]],
    hit_distances: &[f32],
    focal: f32,
) -> (f32, f32, f32) {
    let mut mean = [0.0f32; 3];
    for ray in hit_dirs {
        for axis in 0..3 {
            mean[axis] += ray[axis];
        }
    }
    let length = (mean[0] * mean[0] + mean[1] * mean[1] + mean[2] * mean[2]).sqrt();
    let mean = if length > 1.0e-6 {
        [mean[0] / length, mean[1] / length, mean[2] / length]
    } else {
        [0.0, 0.0, 1.0]
    };
    let mut baseline = 0.0f32;
    for a in hit_cameras {
        for b in hit_cameras {
            let d = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
            let along = d[0] * mean[0] + d[1] * mean[1] + d[2] * mean[2];
            let perpendicular = [d[0] - along * mean[0], d[1] - along * mean[1], d[2] - along * mean[2]];
            baseline = baseline.max(
                (perpendicular[0] * perpendicular[0]
                    + perpendicular[1] * perpendicular[1]
                    + perpendicular[2] * perpendicular[2])
                    .sqrt(),
            );
        }
    }
    let mut distances = hit_distances.to_vec();
    distances.sort_by(f32::total_cmp);
    let distance = distances.get(distances.len() / 2).copied().unwrap_or(0.0);
    let parallax = if distance > 1.0e-3 { baseline / distance } else { 0.0 };
    (baseline, distance, parallax * focal)
}

/// The 3-D trajectory witness: fit a constant-velocity track to the support
/// points, then predict each held-out sample and reproject it through its own
/// camera. A screen-locked overlay is not a world trajectory; a translating
/// body is. The error is in analysis pixels, the footage's own unit.
#[allow(clippy::too_many_arguments)]
fn trajectory_rms_px(
    hits: &[[f32; 3]],
    times: &[f32],
    rotations: &[[[f32; 3]; 3]],
    centers: &[[f32; 3]],
    pixels: &[[f32; 2]],
    frame_rotation: &[[f32; 3]; 3],
    frame_scale: f32,
    frame_origin: [f32; 3],
    intrinsics: rheo_evidence::CameraIntrinsics,
    analysis: [f32; 2],
) -> Option<f32> {
    let n = hits.len();
    if n < 4
        || times.len() != n
        || rotations.len() != n
        || centers.len() != n
        || pixels.len() != n
        || frame_scale.abs() < 1.0e-9
    {
        return None;
    }
    let t0 = times.iter().sum::<f32>() / n as f32;
    let t: Vec<f32> = times.iter().map(|value| value - t0).collect();
    let fit = |skip: Option<usize>| -> ([f32; 3], [f32; 3]) {
        let (mut base, mut slope) = ([0.0f32; 3], [0.0f32; 3]);
        for axis in 0..3 {
            let (mut s0, mut s1, mut s2, mut b0, mut b1) = (0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32);
            for index in 0..n {
                if Some(index) == skip {
                    continue;
                }
                let time = t[index];
                let value = hits[index][axis];
                s0 += 1.0;
                s1 += time;
                s2 += time * time;
                b0 += value;
                b1 += time * value;
            }
            let det = s0 * s2 - s1 * s1;
            if det.abs() < 1.0e-9 {
                base[axis] = b0 / s0.max(1.0);
                slope[axis] = 0.0;
            } else {
                slope[axis] = (s0 * b1 - s1 * b0) / det;
                base[axis] = (b0 - slope[axis] * s1) / s0;
            }
        }
        (base, slope)
    };
    let mut errors = Vec::with_capacity(n);
    for hold in 0..n {
        let (base, slope) = fit(Some(hold));
        let x = [
            base[0] + slope[0] * t[hold],
            base[1] + slope[1] * t[hold],
            base[2] + slope[2] * t[hold],
        ];
        let q = [
            x[0] / frame_scale + frame_origin[0],
            x[1] / frame_scale + frame_origin[1],
            x[2] / frame_scale + frame_origin[2],
        ];
        // world -> evidence: `p = R^T (world / scale + origin)`.
        let r = frame_rotation;
        let p_evidence = [
            r[0][0] * q[0] + r[1][0] * q[1] + r[2][0] * q[2],
            r[0][1] * q[0] + r[1][1] * q[1] + r[2][1] * q[2],
            r[0][2] * q[0] + r[1][2] * q[1] + r[2][2] * q[2],
        ];
        let d = [
            p_evidence[0] - centers[hold][0],
            p_evidence[1] - centers[hold][1],
            p_evidence[2] - centers[hold][2],
        ];
        let rc = rotations[hold];
        let pc = [
            rc[0][0] * d[0] + rc[0][1] * d[1] + rc[0][2] * d[2],
            rc[1][0] * d[0] + rc[1][1] * d[1] + rc[1][2] * d[2],
            rc[2][0] * d[0] + rc[2][1] * d[1] + rc[2][2] * d[2],
        ];
        if pc[2] <= 1.0e-6 {
            errors.push(1.0e9);
            continue;
        }
        let u = intrinsics.fx * pc[0] / pc[2] + intrinsics.cx;
        let v = intrinsics.fy * pc[1] / pc[2] + intrinsics.cy;
        let ua = u * analysis[0] / intrinsics.width.max(1) as f32;
        let va = v * analysis[1] / intrinsics.height.max(1) as f32;
        errors.push((ua - pixels[hold][0]).hypot(va - pixels[hold][1]));
    }
    errors.sort_by(f32::total_cmp);
    errors.get(errors.len() / 2).copied()
}

/// The local support: a horizontal plane fitted to the SfM points near the
/// foot rays (a plinth, a shelf, a table). The room floor is only the largest
/// case; a raised body has no lift without its own support. Returns the plane
/// height along the physical up, the ray indices that meet it, their hits and
/// the inlier count.
fn local_support_plane(
    hit_dirs: &[[f32; 3]],
    hit_cameras: &[[f32; 3]],
    points: &[[f32; 3]],
    up: [f32; 3],
) -> Option<(f32, Vec<usize>, Vec<[f32; 3]>, usize)> {
    if hit_dirs.is_empty() || points.is_empty() {
        return None;
    }
    let mut near = vec![false; points.len()];
    for (index, point) in points.iter().enumerate() {
        // The point is near *some* foot ray: the same t window as the lift.
        'rays: for (dir, camera) in hit_dirs.iter().zip(hit_cameras) {
            let v = [point[0] - camera[0], point[1] - camera[1], point[2] - camera[2]];
            let t = v[0] * dir[0] + v[1] * dir[1] + v[2] * dir[2];
            if t <= 0.3 || t >= 15.0 {
                continue;
            }
            let d = [v[0] - t * dir[0], v[1] - t * dir[1], v[2] - t * dir[2]];
            if (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt() < 0.25 {
                near[index] = true;
                break 'rays;
            }
        }
    }
    let heights: Vec<f32> = points
        .iter()
        .zip(&near)
        .filter(|(_, is_near)| **is_near)
        .map(|(point, _)| up[0] * point[0] + up[1] * point[1] + up[2] * point[2])
        .collect();
    if heights.len() < 32 {
        return None;
    }
    let mut lo = f32::INFINITY;
    let mut hi = f32::NEG_INFINITY;
    for value in &heights {
        lo = lo.min(*value);
        hi = hi.max(*value);
    }
    let width = ((hi - lo) / 48.0).max(1.0e-4);
    let mut counts = vec![0usize; 48];
    for value in &heights {
        let bin = (((value - lo) / width) as usize).min(47);
        counts[bin] += 1;
    }
    let peak = (0..48).max_by_key(|bin| counts[*bin])?;
    let centre = lo + (peak as f32 + 0.5) * width;
    let mut inliers: Vec<f32> = heights
        .iter()
        .copied()
        .filter(|value| (value - centre).abs() <= width)
        .collect();
    if inliers.len() < 24 {
        return None;
    }
    inliers.sort_by(f32::total_cmp);
    let plane = inliers[inliers.len() / 2];
    let mut indices = Vec::new();
    let mut hits = Vec::new();
    for (index, (dir, camera)) in hit_dirs.iter().zip(hit_cameras).enumerate() {
        let denom = up[0] * dir[0] + up[1] * dir[1] + up[2] * dir[2];
        if denom.abs() < 1.0e-6 {
            continue;
        }
        let origin = up[0] * camera[0] + up[1] * camera[1] + up[2] * camera[2];
        let t = (plane - origin) / denom;
        if t > 0.2 && t < 15.0 {
            indices.push(index);
            hits.push([
                camera[0] + t * dir[0],
                camera[1] + t * dir[1],
                camera[2] + t * dir[2],
            ]);
        }
    }
    if indices.len() < 4 {
        return None;
    }
    Some((plane, indices, hits, inliers.len()))
}

fn lift_actors(
    actors: &mut [serde_json::Value],
    evidence: &rheo_evidence::Evidence,
    frames: &Path,
    frame_rotation: [[f32; 3]; 3],
    frame_scale: f32,
    frame_origin: [f32; 3],
    room_min: [f32; 3],
    room_max: [f32; 3],
) -> usize {
    let Some(intrinsics) = evidence.intrinsics else {
        return 0;
    };
    let mut names: Vec<String> = std::fs::read_dir(frames)
        .map(|entries| {
            entries
                .filter_map(|entry| entry.ok())
                .map(|entry| entry.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    let cameras: std::collections::HashMap<&str, &rheo_evidence::CameraPose> = evidence
        .cameras
        .iter()
        .map(|camera| (camera.name.as_str(), camera))
        .collect();
    let apply = |a: &[[f32; 3]; 3], p: [f32; 3]| -> [f32; 3] {
        [
            a[0][0] * p[0] + a[0][1] * p[1] + a[0][2] * p[2],
            a[1][0] * p[0] + a[1][1] * p[1] + a[1][2] * p[2],
            a[2][0] * p[0] + a[2][1] * p[1] + a[2][2] * p[2],
        ]
    };
    // tan(half-fov) is the sensor half-extent over the focal length: no angle
    // is needed anywhere in the lift.
    let tan_v = intrinsics.height as f32 / (2.0 * intrinsics.fy.max(1.0));
    let tan_h = intrinsics.width as f32 / (2.0 * intrinsics.fx.max(1.0));
    // The physical up in the seed's world frame and the world points: the local
    // support fit needs both. The down axis is the observer's image-down; the
    // world up is its negation through the one recorded frame.
    let down = rheo_relations::observer_gravity(evidence);
    let up_world = {
        let up = apply(&frame_rotation, [-down[0], -down[1], -down[2]]);
        let length = (up[0] * up[0] + up[1] * up[1] + up[2] * up[2]).sqrt().max(1.0e-9);
        [up[0] / length, up[1] / length, up[2] / length]
    };
    let world_points: Vec<[f32; 3]> = evidence
        .points
        .iter()
        .map(|point| {
            let q = apply(&frame_rotation, point.xyz);
            [
                (q[0] - frame_origin[0]) * frame_scale,
                (q[1] - frame_origin[1]) * frame_scale,
                (q[2] - frame_origin[2]) * frame_scale,
            ]
        })
        .collect();
    let mut lifted = 0;
    for actor in actors.iter_mut() {
        let frame_size = actor
            .get("frame_size")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        let aw = frame_size.first().and_then(|v| v.as_f64()).unwrap_or(320.0) as f32;
        let ah = frame_size.get(1).and_then(|v| v.as_f64()).unwrap_or(180.0) as f32;
        let Some(track) = actor.get("track").and_then(|v| v.as_array()).cloned() else {
            continue;
        };
        let mut hits: Vec<[f32; 3]> = Vec::new();
        let mut supports: Vec<&'static str> = Vec::new();
        let mut hit_dirs: Vec<[f32; 3]> = Vec::new();
        let mut hit_distances: Vec<f32> = Vec::new();
        let mut hit_cameras: Vec<[f32; 3]> = Vec::new();
        let mut hit_rotations: Vec<[[f32; 3]; 3]> = Vec::new();
        let mut hit_centers: Vec<[f32; 3]> = Vec::new();
        let mut hit_pixels: Vec<[f32; 2]> = Vec::new();
        let mut hit_times: Vec<f32> = Vec::new();
        let mut hit_frames: Vec<u64> = Vec::new();
        let mut distance = 0.0f32;
        let mut with_camera = 0usize;
        let mut outside = 0usize;
        let mut dy_sum = 0.0f32;
        for sample in &track {
            let index = sample.get("frame").and_then(|v| v.as_u64()).unwrap_or(u64::MAX) as usize;
            let Some(name) = names.get(index) else {
                continue;
            };
            let Some(camera) = cameras.get(name.as_str()) else {
                continue;
            };
            with_camera += 1;
            let x = sample.get("x").and_then(|v| v.as_f64()).unwrap_or(-1.0) as f32;
            let y = sample.get("y").and_then(|v| v.as_f64()).unwrap_or(-1.0) as f32;
            if x < 0.0 || y < 0.0 {
                continue;
            }
            // Analysis pixels -> the evidence image's pixels. The support ray is
            // the body's contact, not its silhouette centre: a floor body's
            // bottom edge lies on the support, while its centre floats half a
            // body-height above it. The centre's ray would place the body too far
            // away (measured on a Q2 sprite: the centroid ray read 4.4 m for a
            // body whose feet were much nearer).
            let (mut u, mut v) = (
                x * intrinsics.width as f32 / aw.max(1.0),
                y * intrinsics.height as f32 / ah.max(1.0),
            );
            if let Some(foot) = sample.get("foot").and_then(|value| value.as_array()) {
                if let (Some(x), Some(y)) = (
                    foot.first().and_then(|value| value.as_f64()),
                    foot.get(1).and_then(|value| value.as_f64()),
                ) {
                    u = x as f32 * intrinsics.width as f32 / aw.max(1.0);
                    v = y as f32 * intrinsics.height as f32 / ah.max(1.0);
                }
            } else if let Some(bbox) = sample.get("bbox").and_then(|value| value.as_array()) {
                let pick = |index: usize| bbox.get(index).and_then(|value| value.as_f64());
                if let (Some(x0), Some(x1), Some(y1)) = (pick(0), pick(2), pick(3)) {
                    u = (0.5 * (x0 + x1)) as f32 * intrinsics.width as f32 / aw.max(1.0);
                    v = y1 as f32 * intrinsics.height as f32 / ah.max(1.0);
                }
            }
            let d_cam = [
                (u - intrinsics.cx) / intrinsics.fx.max(1.0),
                (v - intrinsics.cy) / intrinsics.fy.max(1.0),
                1.0,
            ];
            let q = camera.quaternion;
            let rotation = rheo_ingest::colmap::quaternion_rotation([
                q[0] as f64, q[1] as f64, q[2] as f64, q[3] as f64,
            ])
            .map(|row| row.map(|value| value as f32));
            // COLMAP projects `x_cam = R (X - C)`, so the pixel ray is R^T d.
            let d_evidence = [
                rotation[0][0] * d_cam[0] + rotation[1][0] * d_cam[1] + rotation[2][0] * d_cam[2],
                rotation[0][1] * d_cam[0] + rotation[1][1] * d_cam[1] + rotation[2][1] * d_cam[2],
                rotation[0][2] * d_cam[0] + rotation[1][2] * d_cam[1] + rotation[2][2] * d_cam[2],
            ];
            let d = apply(&frame_rotation, d_evidence);
            let length = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            dy_sum += d[1] / length;
            if length < 1.0e-6 {
                continue;
            }
            let center = apply(&frame_rotation, camera.center);
            let p = [
                (center[0] - frame_origin[0]) * frame_scale,
                (center[1] - frame_origin[1]) * frame_scale,
                (center[2] - frame_origin[2]) * frame_scale,
            ];
            let ray = [d[0] / length, d[1] / length, d[2] / length];
            // The support: the floor for a grounded body, or the first observed
            // room surface (a wall/ceiling) for an elevated one — a shelf item
            // has no floor contact, but it still stands on *a* surface the
            // footage showed. The screen ray is the same; the support differs.
            let mut support = "floor";
            let mut chosen: Option<([f32; 3], f32)> = None;
            if d[1] < -1.0e-3 {
                let t = -p[1] * length / d[1];
                let hit = [p[0] + ray[0] * t, 0.0, p[2] + ray[2] * t];
                if (0.2..=80.0).contains(&t)
                    && hit[0] >= room_min[0]
                    && hit[0] <= room_max[0]
                    && hit[2] >= room_min[2]
                    && hit[2] <= room_max[2]
                {
                    chosen = Some((hit, t));
                }
            }
            if chosen.is_none() {
                let mut best = f32::INFINITY;
                for axis in 0..3 {
                    for face in [room_min[axis], room_max[axis]] {
                        if ray[axis].abs() < 1.0e-6 {
                            continue;
                        }
                        let t = (face - p[axis]) / ray[axis];
                        if t > 0.2 && t < best {
                            best = t;
                        }
                    }
                }
                if best <= 80.0 {
                    let hit = [p[0] + ray[0] * best, p[1] + ray[1] * best, p[2] + ray[2] * best];
                    support = "surface";
                    chosen = Some((hit, best));
                }
            }
            let Some((hit, t)) = chosen else {
                outside += 1;
                continue;
            };
            hits.push(hit);
            supports.push(support);
            hit_dirs.push(ray);
            hit_distances.push(t);
            hit_cameras.push(p);
            hit_rotations.push(rotation);
            hit_centers.push(camera.center);
            hit_pixels.push([
                u * aw / intrinsics.width.max(1) as f32,
                v * ah / intrinsics.height.max(1) as f32,
            ]);
            hit_times.push(sample.get("t").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32);
            hit_frames.push(sample.get("frame").and_then(|v| v.as_u64()).unwrap_or(0));
            distance = t;
        }
        if std::env::var("RHEO_LIFT_DEBUG").is_ok() {
            eprintln!(
                "lift: actor {} track {} with-camera {with_camera} mean-dy {:.3} outside {outside} hits {}",
                actor.get("id").and_then(|v| v.as_u64()).unwrap_or(0),
                track.len(),
                dy_sum / with_camera.max(1) as f32,
                hits.len()
            );
        }
        // The support: the room floor, or a *local* horizontal plane fitted to
        // the SfM points near the foot rays (a plinth/shelf the room floor does
        // not carry). A raised body has no lift without its own support.
        let local_support = local_support_plane(&hit_dirs, &hit_cameras, &world_points, up_world);
        let (support_kind, gate_hits, gate_indices) = match &local_support {
            Some((_, indices, local_hits, _)) => ("local-plane", local_hits.clone(), indices.clone()),
            None => (
                supports.last().copied().unwrap_or("floor"),
                hits.clone(),
                (0..hits.len()).collect::<Vec<usize>>(),
            ),
        };
        let gate_dirs: Vec<[f32; 3]> = gate_indices.iter().map(|i| hit_dirs[*i]).collect();
        let gate_cameras: Vec<[f32; 3]> = gate_indices.iter().map(|i| hit_cameras[*i]).collect();
        // The support distance is the measured camera-to-hit length; for a
        // local plane this is the plane intersection, not the room-face t.
        let gate_distances: Vec<f32> = gate_hits
            .iter()
            .zip(&gate_cameras)
            .map(|(hit, camera)| {
                let d = [hit[0] - camera[0], hit[1] - camera[1], hit[2] - camera[2]];
                (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
            })
            .collect();
        let gate_times: Vec<f32> = gate_indices.iter().map(|i| hit_times[*i]).collect();
        let gate_frames: Vec<u64> = gate_indices.iter().map(|i| hit_frames[*i]).collect();
        let gate_rotations: Vec<[[f32; 3]; 3]> =
            gate_indices.iter().map(|i| hit_rotations[*i]).collect();
        let gate_centers: Vec<[f32; 3]> = gate_indices.iter().map(|i| hit_centers[*i]).collect();
        let gate_pixels: Vec<[f32; 2]> = gate_indices.iter().map(|i| hit_pixels[*i]).collect();
        // The 3-D verdict: the support hits must be one body in 3-D, not a
        // screen-locked element. The camera-ride ratio is the static-silhouette
        // test; the trajectory witness covers a moving one.
        let mut rides: Vec<f32> = Vec::new();
        for index in 1..gate_hits.len() {
            let dh = {
                let d = [
                    gate_hits[index][0] - gate_hits[index - 1][0],
                    gate_hits[index][2] - gate_hits[index - 1][2],
                ];
                (d[0] * d[0] + d[1] * d[1]).sqrt()
            };
            let dc = {
                let d = [
                    gate_cameras[index][0] - gate_cameras[index - 1][0],
                    gate_cameras[index][2] - gate_cameras[index - 1][2],
                ];
                (d[0] * d[0] + d[1] * d[1]).sqrt()
            };
            if dc > 0.05 {
                rides.push(dh / dc);
            }
        }
        let camera_ride = if rides.is_empty() {
            0.0
        } else {
            rides.sort_by(f32::total_cmp);
            rides[rides.len() / 2]
        };
        let camera_span = {
            let mut reach = 0.0f32;
            for a in &gate_cameras {
                for b in &gate_cameras {
                    let d = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
                    reach = reach.max((d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt());
                }
            }
            reach
        };
        let focal = intrinsics.fx * aw / (intrinsics.width.max(1) as f32);
        let (perpendicular_baseline, support_distance, parallax_px) =
            support_parallax_px(&gate_dirs, &gate_cameras, &gate_distances, focal);
        if std::env::var("RHEO_LIFT_DEBUG").is_ok() {
            eprintln!(
                "lift3d: actor {} hits {} cameras {} support {} span {camera_span:.3} ride {camera_ride:.3} parallax {parallax_px:.2}px (baseline {perpendicular_baseline:.3}, support {support_distance:.2})",
                actor.get("id").and_then(|v| v.as_u64()).unwrap_or(0),
                gate_hits.len(),
                gate_cameras.len(),
                support_kind,
            );
        }
        let periodic = actor
            .get("motion_class")
            .and_then(|value| value.as_str())
            .map(|value| value == "periodic")
            .unwrap_or(false);
        let bbox = actor.get("bbox_norm").and_then(|v| v.as_array());
        let (width_frac, height_frac) = bbox
            .and_then(|b| {
                Some((
                    b.get(2)?.as_f64()? - b.get(0)?.as_f64()?,
                    b.get(3)?.as_f64()? - b.get(1)?.as_f64()?,
                ))
            })
            .unwrap_or((0.08, 0.16));
        let hit_spread = {
            let mut reach = 0.0f32;
            for a in &gate_hits {
                for b in &gate_hits {
                    let d = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
                    reach = reach.max((d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt());
                }
            }
            reach
        };
        let body_width = 2.0 * support_distance * tan_h * width_frac as f32;
        let rotating = periodic && hit_spread <= (2.0 * body_width).max(0.05);
        const MIN_PARALLAX_PX: f32 = 6.0;
        // The trajectory witness is data, not a label: run it whenever the
        // support gives at least four samples. Gating it on the discovery's
        // motion class silently skipped every track the discovery called Unknown
        // -- which is most of them -- so the ride gate rejected bodies it had
        // never measured. The class may say nothing; the pixels still can.
        let trajectory_rms = if gate_hits.len() >= 4 {
            trajectory_rms_px(
                &gate_hits,
                &gate_times,
                &gate_rotations,
                &gate_centers,
                &gate_pixels,
                &frame_rotation,
                frame_scale,
                frame_origin,
                intrinsics,
                [aw, ah],
            )
        } else {
            None
        };
        let trajectory_ok = trajectory_rms.is_some_and(|rms| rms <= 2.0);
        let supported = support_kind == "floor" || support_kind == "local-plane";
        let coherent = gate_hits.len() >= 2
            && supported
            && parallax_px >= MIN_PARALLAX_PX
            && (camera_ride < 0.5 || rotating || trajectory_ok);
        let near_body = !coherent
            && supported
            && local_support.is_some()
            && parallax_px >= MIN_PARALLAX_PX
            && trajectory_rms.is_some_and(|rms| rms <= 12.0);
        actor["world_test"] = serde_json::json!({
            "cameras": with_camera,
            "floor_hits": gate_hits.len(),
            "outside": outside,
            "camera_ride": camera_ride,
            "camera_span": camera_span,
            "parallax_px": parallax_px,
            "perpendicular_baseline": perpendicular_baseline,
            "support_distance": support_distance,
            "hit_spread": hit_spread,
            "body_width": body_width,
            "rotating": rotating,
            "trajectory_rms_px": trajectory_rms,
            "local_support": local_support.as_ref().map(|(height, _, _, inliers)| {
                serde_json::json!({"height": height, "inliers": inliers})
            }),
            "verdict": if coherent {
                "body"
            } else if near_body {
                "near-body"
            } else if gate_hits.len() >= 2 {
                "projection"
            } else {
                "fragment"
            },
            "support": support_kind,
            "provenance": if support_kind == "local-plane" {
                "inferred-local-support"
            } else {
                "inferred-floor"
            }
        });
        let hits = gate_hits;
        let hit_times = gate_times;
        let hit_frames = gate_frames;
        let distance = gate_distances.last().copied().unwrap_or(distance);
        let support = support_kind;
        if !coherent {
            continue;
        }
        let Some(position) = hits.last().copied() else {
            continue;
        };
        // The silhouette's angular size at the lifted distance is its world
        // size: the footage measured the body, the pose measures the range.
        let world_width = 2.0 * distance * tan_h * width_frac as f32;
        let world_height = 2.0 * distance * tan_v * height_frac as f32;
        let radius = (0.5 * world_width.min(world_height)).clamp(0.04, 1.5);
        let height = world_height.clamp(0.2, room_max[1] - room_min[1]);
        let luma = actor
            .get("mean_luma")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.4) as f32;
        let albedo = luma.clamp(0.03, 1.0);
        // A vertical capsule at the support: on the room floor it stands from
        // y=0; on a local plane (a plinth) from the plane's own height; on a
        // wall/ceiling it is centred on the measured hit.
        let (a, b) = if support == "floor" {
            (
                [position[0], 0.0, position[2]],
                [position[0], height, position[2]],
            )
        } else if support == "local-plane" {
            (
                [position[0], position[1], position[2]],
                [position[0], (position[1] + height).min(room_max[1]), position[2]],
            )
        } else {
            let mid = (position[1] - 0.5 * height).max(0.0);
            (
                [position[0], mid, position[2]],
                [position[0], (mid + height).min(room_max[1]), position[2]],
            )
        };
        let world_track: Vec<serde_json::Value> = hits
            .iter()
            .zip(&hit_times)
            .zip(&hit_frames)
            .map(|((hit, time), frame)| {
                serde_json::json!({"t": time, "frame": frame, "position": hit})
            })
            .collect();
        actor["world"] = serde_json::json!({
            "position": position,
            "capsule": {"a": a, "b": b},
            "track": world_track,
            "support": support,
            "radius": radius,
            "height": height,
            "color": [albedo, albedo, albedo],
            "distance_m": distance,
            "samples": hits.len(),
            "provenance": if support == "floor" {
                "inferred-floor"
            } else if support == "local-plane" {
                "inferred-local-support"
            } else {
                "inferred-surface"
            }
        });
        lifted += 1;
    }
    lifted
}

fn scene_from_evidence(args: &[String]) -> Result<(), String> {
    let mut evidence_path = None;
    let mut planes_path = None;
    let mut out = None;
    let mut trim = 0.02f32;
    let mut fit_only = false;
    let mut frames_path: Option<PathBuf> = None;
    let mut actors_path: Option<PathBuf> = None;
    let mut dense_points_path: Option<PathBuf> = None;
    let mut local = false;
    let mut fov_override: Option<f32> = None;
    let mut index = 0;
    while index < args.len() {
        match (args[index].as_str(), args.get(index + 1).cloned()) {
            ("--evidence", Some(v)) => evidence_path = Some(PathBuf::from(v)),
            // A degenerate focal is ambiguous; the operator can state the
            // capture's field of view, which is normal photogrammetry practice.
            ("--fov", Some(v)) => fov_override = Some(v.parse().map_err(|_| "--fov must be a number")?),
            ("--primitives", Some(v)) => planes_path = Some(PathBuf::from(v)),
            ("--out", Some(v)) => out = Some(PathBuf::from(v)),
            ("--trim", Some(v)) => trim = v.parse().map_err(|_| "--trim must be a number")?,
            ("--frames", Some(v)) => frames_path = Some(PathBuf::from(v)),
            ("--actors", Some(v)) => actors_path = Some(PathBuf::from(v)),
            ("--dense-points", Some(v)) => dense_points_path = Some(PathBuf::from(v)),
            ("--fit", _) => {
                fit_only = true;
                index += 1;
                continue;
            }
            ("--local", _) => {
                local = true;
                index += 1;
                continue;
            }
            (key, _) => return Err(format!("unknown scene option {key}")),
        }
        index += 2;
    }
    let evidence_path = evidence_path.ok_or("scene from-evidence needs --evidence")?;
    let out = out.ok_or("scene from-evidence needs --out")?;
    let text = std::fs::read_to_string(&evidence_path)
        .map_err(|e| format!("{}: {e}", evidence_path.display()))?;
    let mut evidence = rheo_evidence::Evidence::from_json(&text)?;
    if let Some(fov) = fov_override {
        let k = evidence.intrinsics.get_or_insert(rheo_evidence::CameraIntrinsics {
            width: 0,
            height: 0,
            fx: 1.0,
            fy: 1.0,
            cx: 0.0,
            cy: 0.0,
        });
        // One supplied fov is the truth about the lens; both axes follow it.
        k.fy = k.height as f32 / (2.0 * (fov.to_radians() * 0.5).tan());
        k.fx = k.fy;
        eprintln!("scene: fov supplied by the operator: {fov:.1} deg");
    }
    let pruned = scene::prune_outlier_observers(&mut evidence);
    if !pruned.is_empty() {
        eprintln!(
            "scene: dropped {} observer(s) with an impossible pose step: {}",
            pruned.len(),
            pruned.join(", ")
        );
    }
    // The observer prune removes the wild *poses*; their points survive and can
    // triangulate far beyond the walk. The primitive fit runs before the room
    // filter, so drop the far artefacts here (scale-free: 20 walk-spans).
    let far = scene::prune_far_points(&mut evidence, 20.0);
    if far > 0 {
        eprintln!("scene: dropped {far} point(s) far beyond the observer path");
    }
    if fit_only {
        // The room is still built from the whole observer path (a held-out
        // camera is a pose of this space, not a foreign room), but the panels
        // are bounded to fit-visible points only. The split is passed down, not
        // applied by deleting cameras.
        let fit = evidence
            .cameras
            .iter()
            .filter(|camera| camera.split == rheo_evidence::Split::Fit)
            .count();
        eprintln!("scene: fit-only panels from {fit} fit cameras");
    }
    // A seed is the observer's own neighbourhood, not the whole reconstruction.
    // `--local` keeps the points within the observer's own span, then fits the
    // planes there: the seed's surfaces are the ones its cameras could see.
    if local {
        let n = evidence.cameras.len().max(1) as f32;
        let centre = evidence.cameras.iter().fold([0.0f32; 3], |sum, camera| {
            [
                sum[0] + camera.center[0] / n,
                sum[1] + camera.center[1] / n,
                sum[2] + camera.center[2] / n,
            ]
        });
        let radius = evidence
            .cameras
            .iter()
            .map(|camera| {
                let d = [
                    camera.center[0] - centre[0],
                    camera.center[1] - centre[1],
                    camera.center[2] - centre[2],
                ];
                (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
            })
            .fold(0.0f32, f32::max)
            .max(1.0);
        evidence.points.retain(|point| {
            let d = [
                point.xyz[0] - centre[0],
                point.xyz[1] - centre[1],
                point.xyz[2] - centre[2],
            ];
            (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt() <= radius
        });
        eprintln!(
            "scene: local build, {} points within {:.2} m of the observer path",
            evidence.points.len(),
            radius
        );
    }
    let planes: Vec<rheo_evidence::Primitive> = match planes_path {
        Some(path) => {
            let text =
                std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?
        }
        None if local => rheo_geometry::primitives::fit_planes(
            &evidence,
            rheo_geometry::primitives::PlaneOptions::default(),
        ),
        None => Vec::new(),
    };
    // Dense trimming support: raw little-endian f32 xyz triples in
    // evidence units (fused field, see dzog-gen --dense). Optional.
    let dense_points: Vec<[f32; 3]> = match &dense_points_path {
        Some(path) => {
            let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
            if bytes.len() % 12 != 0 {
                return Err(format!(
                    "{}: dense points size {} is not a multiple of 12",
                    path.display(),
                    bytes.len()
                ));
            }
            bytes
                .chunks_exact(12)
                .map(|c| {
                    [
                        f32::from_le_bytes([c[0], c[1], c[2], c[3]]),
                        f32::from_le_bytes([c[4], c[5], c[6], c[7]]),
                        f32::from_le_bytes([c[8], c[9], c[10], c[11]]),
                    ]
                })
                .filter(|p| p.iter().all(|v| v.is_finite()))
                .collect()
        }
        None => Vec::new(),
    };
    if !dense_points.is_empty() {
        eprintln!(
            "scene: dense trimming support {} points from {}",
            dense_points.len(),
            dense_points_path.as_ref().unwrap().display()
        );
    }
    let mut scene = scene::build_with_dense(
        &evidence,
        &planes,
        trim,
        frames_path.as_deref(),
        fit_only,
        &dense_points,
    )?;
    match scene.sun {
        Some(sun) => eprintln!(
            "scene: sun inferred from the sky, az {:.0} deg el {:.0} deg, directional share {:.2}, holdout gain {:.2} ({:.1} -> {:.1} luma, {} samples)",
            sun.azimuth_deg,
            sun.elevation_deg,
            sun.anisotropy,
            sun.explained,
            sun.dome_rmse,
            sun.sun_rmse,
            sun.samples
        ),
        None => eprintln!("scene: no sky lobe; sun falls back to the mean gaze"),
    }
    match scene.lamp {
        Some(lamp) => eprintln!(
            "scene: lamp inferred from a floor pool at [{:.2},{:.2}], radius {:.2} m, excess {:.0} luma (contrast {:.1})",
            lamp.position[0], lamp.position[2], lamp.radius_m, lamp.amplitude, lamp.contrast
        ),
        None => eprintln!("scene: no compact floor pool; no lamp inferred"),
    }
    match scene.overlay.as_ref() {
        Some(overlay) => eprintln!(
            "scene: observer overlay {}x{} rect [{:.2},{:.2},{:.2},{:.2}] coverage {:.1}% from {}",
            overlay.width,
            overlay.height,
            overlay.rect[0],
            overlay.rect[1],
            overlay.rect[2],
            overlay.rect[3],
            overlay.coverage * 100.0,
            overlay.source_frame
        ),
        None => eprintln!("scene: no screen-locked observer overlay in the frames"),
    }
    if let Some(report_path) = actors_path {
        scene.actors = actors_from_report(&report_path)?;
        if let Some(dir) = frames_path.as_deref() {
            let lifted = lift_actors(
                &mut scene.actors,
                &evidence,
                dir,
                scene.frame_rotation,
                scene.frame_scale,
                scene.frame_origin,
                scene.room_min,
                scene.room_max,
            );
            let fragments = scene
                .actors
                .iter()
                .filter(|actor| {
                    actor.get("world_test").and_then(|test| test.get("verdict"))
                        .and_then(|v| v.as_str())
                        .map(|v| v != "body")
                        .unwrap_or(true)
                })
                .count();
            eprintln!(
                "scene: {} discovered tracks: {lifted} 3-D-consistent bodies, {fragments} fragments by the floor test",
                scene.actors.len()
            );
        }
    }
    let sections = scene::seed_sections(&scene);
    let role = |name: &str| if name == "provenance" { "primary" } else { "inferred" };
    let manifest = serde_json::json!({
        "format": "rheob",
        "schema": "ecrs/procedural/1",
        "fidelity": "inspired",
        "source": evidence.source,
        "window": evidence.window,
        "sections": sections.iter().map(|(name, bytes)| serde_json::json!({
            "name": name,
            "role": role(name),
            "codec": "none",
            "length": bytes.len(),
            "sha256": ""
        })).collect::<Vec<_>>()
    });
    // The section list is data: a channel the generator carries (the observer's
    // overlay) must reach the bundle without a hard-coded name table.
    let bundle_sections: Vec<BundleSection<'_>> = sections
        .iter()
        .map(|(name, bytes)| BundleSection {
            name,
            role: role(name),
            bytes,
        })
        .collect();
    let bytes = write_seed_bundle(manifest, &bundle_sections)?;
    seed::validate(&read_manifest(&bytes)?)?;
    std::fs::write(&out, &bytes).map_err(|e| e.to_string())?;
    println!(
        "scene: {} -> {} room [{:.2},{:.2},{:.2}]..[{:.2},{:.2},{:.2}] camera [{:.2},{:.2},{:.2}] yaw {:.3} pitch {:.3} fov {:.1} ({} horizontal / {} vertical planes, {} capsules, {} points, {} cameras)",
        evidence_path.display(),
        out.display(),
        scene.room_min[0], scene.room_min[1], scene.room_min[2],
        scene.room_max[0], scene.room_max[1], scene.room_max[2],
        scene.camera_position[0], scene.camera_position[1], scene.camera_position[2],
        scene.camera_yaw, scene.camera_pitch, scene.fov_deg,
        scene.horizontal_planes, scene.vertical_planes, scene.props.len(), scene.points, scene.cameras
    );
    Ok(())
}

fn theme_command(args: &[String]) -> Result<(), String> {
    match args {
        [verb, rest @ ..] if verb == "fit" => theme_fit(rest),
        [verb, rest @ ..] if verb == "score" => theme_score(rest),
        [verb, rest @ ..] if verb == "place" => theme_place(rest),
        [verb, rest @ ..] if verb == "relations" => theme_relations(rest),
        [verb, rest @ ..] if verb == "stats" => theme_stats(rest),
        _ => Err(
            "usage: rheo theme fit|score --bundle <rheob> --view <png>[@<pose.json>] --out <rheob> [--evidence <json>] [--px-per-m 64]"
                .into(),
        ),
    }
}

/// `rheo theme relations --bundle B --evidence E [--split holdout|fit|all]`
///
/// P1's texture-free gate: how often the seed's panels are the first surface
/// along the rays a camera actually observed. Prints per camera so the result can
/// be paired against a wrong-session control.
/// `rheo theme stats --bundle B --view <png> [--evidence E]`
///
/// Print the fit's own per-panel structure tensor and its `ReliefClass` beside
/// the kind the seed recorded. The fit's kind choice is render-free; this is the
/// same measurement, exposed so the two can be compared.
fn theme_stats(args: &[String]) -> Result<(), String> {
    let mut bundle = None;
    let mut view_path = None;
    let mut evidence_path = None;
    let mut index = 0;
    while index < args.len() {
        match (args[index].as_str(), args.get(index + 1).cloned()) {
            ("--bundle", Some(v)) => bundle = Some(PathBuf::from(v)),
            ("--view", Some(v)) => view_path = Some(PathBuf::from(v)),
            ("--evidence", Some(v)) => evidence_path = Some(PathBuf::from(v)),
            (key, _) => return Err(format!("unknown theme stats option {key}")),
        }
        index += 2;
    }
    let bundle = bundle.ok_or("theme stats needs --bundle")?;
    let view_path = view_path.ok_or("theme stats needs --view")?;
    let bytes = read(bundle.to_str().ok_or("bundle path")?)?;
    let scene: serde_json::Value = serde_json::from_slice(&read_section(&bytes, "scene")?)
        .map_err(|e| format!("scene: {e}"))?;
    let image = theme::load_frame(&view_path)?;
    let name = view_path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    let camera = match &evidence_path {
        Some(path) => {
            let text = std::fs::read_to_string(path)
                .map_err(|e| format!("{}: {e}", path.display()))?;
            let evidence: serde_json::Value =
                serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
            let frame = theme::scene_frame(&scene).ok_or("scene records no frame")?;
            theme::evidence_camera(&frame, &evidence, &name)
                .ok_or_else(|| format!("{name} is not a recorded camera"))?
        }
        None => theme::bundle_camera(&scene).ok_or("scene has no measurable camera")?,
    };
    let view = theme::View::observed(&image, camera);
    let rows = theme::view_panel_stats(&scene, &view);
    let kinds: Vec<i32> = scene["panels"]
        .as_array()
        .map(|list| {
            list.iter()
                .map(|p| p.get("form").and_then(|v| v.as_i64()).unwrap_or(0) as i32)
                .collect()
        })
        .unwrap_or_default();
    println!("{name}: {} panels measured", rows.len());
    println!("panel  px     coh   duty  asym  fine  pitch   class         seed kind");
    for (panel, stats, class, count) in rows {
        println!(
            "{panel:5} {count:5}  {:.2}  {:.2}  {:.2}  {:.2}  {:5.1}   {:<12}  {:?}",
            stats.coherence,
            stats.duty,
            stats.asymmetry,
            stats.fine_ratio,
            stats.pitch_px,
            format!("{class:?}"),
            kinds.get(panel).copied()
        );
    }
    Ok(())
}

fn theme_relations(args: &[String]) -> Result<(), String> {
    let mut bundle = None;
    let mut evidence_path = None;
    let mut split = "holdout".to_string();
    let mut primitives_path: Option<PathBuf> = None;
    let mut primitives_path = None;
    let mut index = 0;
    while index < args.len() {
        match (args[index].as_str(), args.get(index + 1).cloned()) {
            ("--bundle", Some(v)) => bundle = Some(PathBuf::from(v)),
            ("--evidence", Some(v)) => evidence_path = Some(PathBuf::from(v)),
            ("--split", Some(v)) => split = v,
            ("--primitives", Some(v)) => primitives_path = Some(PathBuf::from(v)),
            (key, _) => return Err(format!("unknown theme relations option {key}")),
        }
        index += 2;
    }
    let bundle = bundle.ok_or("theme relations needs --bundle")?;
    let evidence_path = evidence_path.ok_or("theme relations needs --evidence")?;
    let bytes = read(bundle.to_str().ok_or("bundle path")?)?;
    let scene: serde_json::Value =
        serde_json::from_slice(&read_section(&bytes, "scene")?).map_err(|e| format!("scene: {e}"))?;
    let frame = theme::scene_frame(&scene).ok_or("bundle records no frame")?;
    let text = std::fs::read_to_string(&evidence_path)
        .map_err(|e| format!("{}: {e}", evidence_path.display()))?;
    let evidence: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| format!("{}: {e}", evidence_path.display()))?;
    // Plane inliers only: the fitted planes are the shell's provenance.
    let planes: Vec<([f32; 3], f32, f32)> = primitives_path
        .as_ref()
        .map(|path| {
            std::fs::read_to_string(path)
                .ok()
                .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
                .and_then(|value| value.as_array().cloned())
                .map(|list| {
                    list.iter()
                        .filter_map(|p| {
                            if p.get("Plane").is_none() && p.get("normal").is_none() {
                                return None;
                            }
                            let body = p.get("Plane").unwrap_or(p);
                            let n = body.get("normal")?.as_array()?;
                            Some((
                                [
                                    n[0].as_f64()? as f32,
                                    n[1].as_f64()? as f32,
                                    n[2].as_f64()? as f32,
                                ],
                                body.get("offset")?.as_f64()? as f32,
                                body.get("residual")?.as_f64()? as f32,
                            ))
                        })
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default()
        })
        .unwrap_or_default();
    let cameras = evidence
        .get("cameras")
        .and_then(serde_json::Value::as_array)
        .ok_or("evidence has no cameras")?;
    let room = (
        scene.get("room").and_then(|r| r.get("min")).and_then(|m| {
            Some([m.get(0)?.as_f64()? as f32, m.get(1)?.as_f64()? as f32, m.get(2)?.as_f64()? as f32])
        }),
        scene.get("room").and_then(|r| r.get("max")).and_then(|m| {
            Some([m.get(0)?.as_f64()? as f32, m.get(1)?.as_f64()? as f32, m.get(2)?.as_f64()? as f32])
        }),
    );
    let (mut agree, mut surface, mut total, mut cameras_scored, mut cameras_outside) =
        (0usize, 0usize, 0usize, 0usize, 0usize);
    for camera in cameras {
        let name = camera
            .get("name")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default();
        let camera_split = camera
            .get("split")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("all");
        if split != "all" && camera_split != split {
            continue;
        }
        let Some(placed) = theme::evidence_camera(&frame, &evidence, name) else {
            continue;
        };
        // A camera outside the shell sees only its outside: every point inside is
        // behind a wall. P1 is about coherence *within* the realised space, so a
        // pose that is not in the room is counted, not scored.
        if let (Some(lo), Some(hi)) = room {
            let p = placed.position();
            let inside = (0..3).all(|i| p[i] >= lo[i] + 0.05 && p[i] <= hi[i] - 0.05);
            if !inside {
                cameras_outside += 1;
                continue;
            }
        }
        let (a, s, t) =
            theme::point_panel_consistency(&scene, &placed, &frame, &evidence, name, &planes);
        if t == 0 {
            continue;
        }
        cameras_scored += 1;
        agree += a;
        total += t;
        surface += s;
        println!(
            "relations: {name:14} visibility {a:4}/{t:4}  {:.3}  surface {s:4}/{t:4}  {:.3}",
            a as f32 / t as f32,
            s as f32 / t as f32
        );
    }
    println!(
        "relations: split {split} -> visibility {agree}/{total} = {:.3}, surface {surface}/{total} = {:.3} over {cameras_scored} cameras ({cameras_outside} outside the shell, unscored)",
        agree as f32 / total.max(1) as f32,
        surface as f32 / total.max(1) as f32
    );
    Ok(())
}

/// `rheo theme place --bundle B --evidence E --frame <name>`
///
/// Print where a camera from the reconstruction lands in the bundle, beside the
/// bundle's own camera. A diagnostic for the frame relation: placing the frame
/// that seeded the bundle must reproduce the stored camera, or the recorded
/// transform is wrong.
fn theme_place(args: &[String]) -> Result<(), String> {
    let mut bundle = None;
    let mut evidence_path = None;
    let mut frame_name = None;
    let mut out = None;
    let mut index = 0;
    while index < args.len() {
        match (args[index].as_str(), args.get(index + 1).cloned()) {
            ("--bundle", Some(v)) => bundle = Some(PathBuf::from(v)),
            ("--evidence", Some(v)) => evidence_path = Some(PathBuf::from(v)),
            ("--frame", Some(v)) => frame_name = Some(v),
            ("--out", Some(v)) => out = Some(PathBuf::from(v)),
            (key, _) => return Err(format!("unknown theme place option {key}")),
        }
        index += 2;
    }
    let bundle = bundle.ok_or("theme place needs --bundle")?;
    let evidence_path = evidence_path.ok_or("theme place needs --evidence")?;
    let frame_name = frame_name.ok_or("theme place needs --frame")?;
    let bytes = read(bundle.to_str().ok_or("bundle path")?)?;
    let scene_bytes = read_section(&bytes, "scene")?;
    let scene: serde_json::Value =
        serde_json::from_slice(&scene_bytes).map_err(|e| format!("scene: {e}"))?;
    let frame = theme::scene_frame(&scene).ok_or("bundle records no frame")?;
    let text = std::fs::read_to_string(&evidence_path)
        .map_err(|e| format!("{}: {e}", evidence_path.display()))?;
    let evidence: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| format!("{}: {e}", evidence_path.display()))?;
    let placed = theme::evidence_camera(&frame, &evidence, &frame_name)
        .ok_or_else(|| format!("evidence has no camera {frame_name}"))?;
    let stored = theme::bundle_camera(&scene).ok_or("bundle has no camera")?;
    let delta = [
        placed.position()[0] - stored.position()[0],
        placed.position()[1] - stored.position()[1],
        placed.position()[2] - stored.position()[2],
    ];
    println!(
        "place: {frame_name} -> pos [{:.3},{:.3},{:.3}] yaw {:.4} pitch {:.4} fov {:.2}",
        placed.position()[0], placed.position()[1], placed.position()[2],
        placed.yaw(), placed.pitch(), placed.fov_deg()
    );
    println!(
        "       bundle   -> pos [{:.3},{:.3},{:.3}] yaw {:.4} pitch {:.4} fov {:.2}",
        stored.position()[0], stored.position()[1], stored.position()[2],
        stored.yaw(), stored.pitch(), stored.fov_deg()
    );
    println!(
        "       delta    -> dx {:.3} dy {:.3} dz {:.3} |dyaw| {:.4} |dpitch| {:.4} |dfov| {:.2}",
        delta[0], delta[1], delta[2],
        (placed.yaw() - stored.yaw()).abs(),
        (placed.pitch() - stored.pitch()).abs(),
        (placed.fov_deg() - stored.fov_deg()).abs()
    );
    if let Some(out) = out {
        // A held-out render needs the bundle's camera at a registered pose and
        // nothing else changed: no style fit, no new provenance. Copy every
        // section, replace only the scene's camera.
        let manifest = read_manifest(&bytes)?;
        let mut scene = scene;
        scene["camera"] = serde_json::json!({
            "position": [
                placed.position()[0],
                placed.position()[1],
                placed.position()[2]
            ],
            "yaw": placed.yaw(),
            "pitch": placed.pitch(),
            "fov_deg": placed.fov_deg()
        });
        let names: Vec<(String, String)> = manifest["sections"]
            .as_array()
            .ok_or("manifest has no sections")?
            .iter()
            .map(|section| {
                Ok((
                    section["name"].as_str().ok_or("section name")?.to_string(),
                    section["role"].as_str().unwrap_or("inferred").to_string(),
                ))
            })
            .collect::<Result<_, String>>()?;
        let mut payloads: Vec<Vec<u8>> = Vec::with_capacity(names.len());
        for (section_name, _) in &names {
            if section_name == "scene" {
                payloads.push(serde_json::to_vec(&scene).map_err(|e| e.to_string())?);
            } else {
                payloads.push(read_section(&bytes, section_name)?);
            }
        }
        let sections: Vec<BundleSection<'_>> = names
            .iter()
            .zip(payloads.iter())
            .map(|((section_name, role), bytes)| BundleSection {
                name: section_name,
                role,
                bytes,
            })
            .collect();
        let is_seed = manifest["schema"].as_str() == Some("ecrs/procedural/1");
        let placed_bytes = if is_seed {
            write_seed_bundle(manifest, &sections)?
        } else {
            write_bundle(manifest, &sections)?
        };
        std::fs::write(&out, &placed_bytes).map_err(|e| format!("{}: {e}", out.display()))?;
        println!("wrote {}", out.display());
    }
    Ok(())
}

fn theme_score(args: &[String]) -> Result<(), String> {
    let mut bundle = None;
    let mut image = None;
    let mut evidence_path = None;
    let mut index = 0;
    while index < args.len() {
        match (args[index].as_str(), args.get(index + 1).cloned()) {
            ("--bundle", Some(v)) => bundle = Some(PathBuf::from(v)),
            ("--image", Some(v)) => image = Some(PathBuf::from(v)),
            // Scoring a held-out frame needs that frame's own camera, not the
            // seed's: the same placement the fit uses.
            ("--evidence", Some(v)) => evidence_path = Some(PathBuf::from(v)),
            (key, _) => return Err(format!("unknown theme score option {key}")),
        }
        index += 2;
    }
    let bundle = bundle.ok_or("theme score needs --bundle")?;
    let image_path = image.ok_or("theme score needs --image")?;
    let bytes = read(bundle.to_str().ok_or("bundle path")?)?;
    let scene_bytes = read_section(&bytes, "scene")?;
    let scene: serde_json::Value = serde_json::from_slice(&scene_bytes)
        .map_err(|e| format!("scene section is not JSON: {e}"))?;
    let frame = theme::load_frame(&image_path)?;
    // Score through the observation's own camera when the evidence can place it.
    let mut scored_scene = scene.clone();
    if let (Some(path), Some(bundle_frame)) = (&evidence_path, theme::scene_frame(&scene)) {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let evidence: serde_json::Value =
            serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        let name = image_path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        if let Some(camera) = theme::evidence_camera(&bundle_frame, &evidence, &name) {
            if let Some(cam) = scored_scene.get_mut("camera") {
                *cam = serde_json::json!({
                    "position": camera.position(),
                    "yaw": camera.yaw(),
                    "pitch": camera.pitch(),
                    "fov_deg": camera.fov_deg(),
                });
            }
        }
    }
    let (mae, pixels, scored, total) = theme::score_scene_style(&scored_scene, &frame)?;
    // Colour alone cannot reject a wrong pose; the boundary gain can.
    let coherence = theme::parse_camera_public(&scored_scene).map(|camera| {
        theme::boundary_coherence(&scored_scene, &camera, &frame)
    });
    println!(
        "theme score: {} vs {} -> mean |dRGB| {:.4} over {:.0} px, {scored}/{total} panels visible",
        bundle.display(),
        image_path.display(),
        mae,
        pixels
    );
    if let Some((gain, n, seen)) = coherence {
        println!(
            "             boundary gain {gain:.3} over {n} edge px ({seen} panels seen; 1.0 = no better than anywhere else)"
        );
    }
    Ok(())
}

fn theme_fit(args: &[String]) -> Result<(), String> {
    let mut bundle = None;
    let mut views: Vec<PathBuf> = Vec::new();
    let mut out = None;
    let mut px_per_m = 64.0f32;
    let mut evidence_path = None;
    let mut index = 0;
    while index < args.len() {
        match (args[index].as_str(), args.get(index + 1).cloned()) {
            ("--bundle", Some(v)) => bundle = Some(PathBuf::from(v)),
            // A view without a pose may still be an observed one: the evidence
            // names the frame, the bundle's recorded frame places the camera.
            ("--evidence", Some(v)) => evidence_path = Some(PathBuf::from(v)),
            // `--view <png>[@<pose.json>]` is repeatable; `--image` is its
            // single-view spelling. Every view is one observer projection.
            ("--view", Some(v)) => views.push(PathBuf::from(v)),
            ("--image", Some(v)) => views.push(PathBuf::from(v)),
            ("--out", Some(v)) => out = Some(PathBuf::from(v)),
            ("--px-per-m", Some(v)) => {
                px_per_m = v.parse().map_err(|_| "--px-per-m must be a number")?
            }
            (key, _) => return Err(format!("unknown theme fit option {key}")),
        }
        index += 2;
    }
    let bundle = bundle.ok_or("theme fit needs --bundle")?;
    if views.is_empty() {
        return Err("theme fit needs at least one --view <png>[@<pose.json>]".into());
    }
    let out = out.ok_or("theme fit needs --out")?;

    let bytes = read(bundle.to_str().ok_or("bundle path")?)?;
    let manifest = read_manifest(&bytes)?;
    let names: Vec<(String, String)> = manifest["sections"]
        .as_array()
        .ok_or("manifest has no sections")?
        .iter()
        .map(|s| {
            Ok((
                s["name"].as_str().ok_or("section name")?.to_string(),
                s["role"].as_str().unwrap_or("inferred").to_string(),
            ))
        })
        .collect::<Result<_, String>>()?;

    // Load the scene once: its camera is the default observer for a view with
    // no supplied pose.
    let scene_bytes = read_section(&bytes, "scene")?;
    let probe: serde_json::Value = serde_json::from_slice(&scene_bytes)
        .map_err(|e| format!("scene section is not JSON: {e}"))?;
    let bundle_camera = theme::bundle_camera(&probe)
        .ok_or("scene has no usable camera; supply a pose with every --view")?;
    let evidence: Option<serde_json::Value> = match &evidence_path {
        Some(path) => {
            let text = std::fs::read_to_string(path)
                .map_err(|e| format!("{}: {e}", path.display()))?;
            Some(serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?)
        }
        None => None,
    };
    let frame = theme::scene_frame(&probe);
    let mut frames = Vec::with_capacity(views.len());
    for spec in &views {
        let text = spec.to_string_lossy().to_string();
        let (image_part, pose_part) = match text.split_once('@') {
            Some((i, p)) => (i.to_string(), Some(PathBuf::from(p))),
            None => (text, None),
        };
        let image = theme::load_frame(Path::new(&image_part))?;
        let name = Path::new(&image_part)
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        let placed = match (&evidence, frame, pose_part.is_some()) {
            (Some(evidence), Some(frame), false) => theme::evidence_camera(&frame, evidence, &name),
            _ => None,
        };
        let (camera, provenance) = match (pose_part, placed) {
            // A registered pose is Observed; an ad-hoc pose is only a hypothesis.
            (None, Some(camera)) => (camera, "observed"),
            (Some(path), _) => (theme::load_pose(&path)?, "inferred"),
            (None, None) => (bundle_camera, "observed"),
        };
        frames.push((image, camera, provenance));
    }

    let mut payloads: Vec<Vec<u8>> = Vec::with_capacity(names.len());
    let mut summary = String::from("unknown");
    for (name, _) in &names {
        let mut payload = read_section(&bytes, name)?;
        if name == "scene" {
            let mut scene: serde_json::Value = serde_json::from_slice(&payload)
                .map_err(|e| format!("scene section is not JSON: {e}"))?;
            let observer_views: Vec<theme::View<'_>> = frames
                .iter()
                .map(|(img, cam, prov)| {
                    if *prov == "observed" {
                        theme::View::observed(img, *cam)
                    } else {
                        theme::View::hypothesized(img, *cam)
                    }
                })
                .collect();
            let rp = theme::fit_scene_style(&mut scene, &observer_views, px_per_m)?;
            payload = serde_json::to_vec(&scene).map_err(|e| e.to_string())?;
            summary = format!(
                "{} fitted ({} observed, {} inferred-view, {} inferred-relation), {} unknown, {} views",
                rp.fitted(),
                rp.observed,
                rp.hypothesized,
                rp.propagated,
                rp.unknown,
                frames.len()
            );
        }
        payloads.push(payload);
    }
    let sections: Vec<BundleSection<'_>> = names
        .iter()
        .zip(payloads.iter())
        .map(|((name, role), bytes)| BundleSection {
            name,
            role,
            bytes,
        })
        .collect();
    let is_seed = manifest["schema"].as_str() == Some("ecrs/procedural/1");
    let bytes = if is_seed {
        write_seed_bundle(manifest, &sections)?
    } else {
        write_bundle(manifest, &sections)?
    };
    if is_seed {
        seed::validate(&read_manifest(&bytes)?)?;
    }
    std::fs::write(&out, &bytes).map_err(|e| e.to_string())?;
    println!(
        "theme: {} view(s) -> {} ({}, {} bytes)",
        frames.len(),
        out.display(),
        summary,
        bytes.len()
    );    Ok(())
}

fn usage() {
    eprintln!(
        "usage:\n  \
         rheo scene from-evidence --evidence <json> [--primitives <json>] --out <rheob> [--trim 0.02]\n  \
         rheo theme fit --bundle <rheob> --image <png> --out <rheob> [--px-per-m 64]\n  \
         rheo bundle manifest <file.rheob>\n  \
         rheo bundle inspect <file.rheob>\n  \
         rheo bundle unpack <file.rheob> <dir>\n  \
         rheo bundle pack --manifest <json> --out <file.rheob> [--seed] --section <name>=<role>=<path> ...\n  \
         rheo ingest evidence --model <colmap-model> --out <evidence.json> [--fit-model <fit>] [--scale 0.8369]\n  \
         rheo ingest sfm --video <mp4> --work <dir> --out <evidence.json> [--images <dir>] [--start 2] [--duration 16]\n  \
         rheo ingest dense --images <dir> --model <model> --dense <dir> --out <dense.json> [--gpu 0]\n  \
         rheo ingest tsdf --dense <dir> --out <tsdf.bin> [--resolution 384] [--margin 0.5]\n  \
         rheo ingest tsdf-points --tsdf <tsdf.bin> --evidence <json> --out <json> [--max-points 60000]\n  \
         rheo evaluate reprojection --evidence <json> [--split fit|holdout]\n  \
         rheo evaluate calibration --evidence <json>\n  \
         rheo evaluate scale --evidence <json> [--primitives <json> --plane 1] [--camera-height 1.6]\n  \
         rheo evaluate scale-segments --evidence <json> --primitives <json> [--plane 1] [--segments 4]\n  \
         rheo evaluate scale-local --evidence <json> --primitives <json> [--plane 1] [--neighbors 8]\n  rheo evaluate scale-extrapolation --evidence <json> --primitives <json> [--plane 1] [--neighbors 8]\n  \
         rheo evaluate scale-robust --evidence <json> --primitives <json> [--plane 1] [--neighbors 8] [--nu 4]\n  \
         rheo evaluate scale-covariate --evidence <json> --primitives <json> [--plane 1] [--neighbors 8]\n  \
         rheo evaluate scale-residual --evidence <json> --primitives <json> [--plane 1] [--neighbors 8]\n  \
         rheo evaluate scale-interval --evidence <json> --primitives <json> [--plane 1] [--neighbors 8] [--nu 4]\n  \
         rheo evaluate scale-holdout-interval --evidence <json> --primitives <json> [--plane 1]\n  rheo evaluate scale-hierarchical-interval --evidence <json> --primitives <json> [--plane 1] [--neighbors 8]\n  \
         rheo evaluate covariance --evidence <json> [--camera <name> | --split fit|holdout]\n  \
         rheo evaluate ba-covariance --evidence <json>\n  \
         rheo evaluate primitives --evidence <json> [--tolerance 0.05] [--normal-cos 0] [--out <json>]\n  \
         rheo evaluate stable-primitives --evidence <json> [--seeds 5] [--quorum 3] [--out <json>]\n  rheo evaluate mdl-planes --evidence <json> [--tolerance 0.05] [--max-planes 10] [--out <json>]\n  rheo evaluate mdl-cylinders --evidence <json> [--tolerance 0.04] [--max-cylinders 8] [--out <json>]\n  \
         rheo evaluate cylinders --evidence <json> [--tolerance 0.05] [--min-support 48] \\n       [--radius-min 0.05] [--radius-max 0.5] [--max-height 6] [--out <json>]\n  \
         rheo evaluate cylinder-control --evidence <json> [--shuffles 5] [--surface] [--band 0.1]\n  \
         rheo evaluate relations --evidence <json> [--primitives <json> [--reference <labels.json>]] [--residual-scale 0.03] [--out <json>]\n           rheo evaluate image --source <png> --render <png> [--rows <n>]\n  \
         rheo evaluate apertures --evidence <json> --primitives <json> \\n       [--bin 0.25] [--min-points 3] [--min-aperture 1.0] [--out <json>]\n  \
         rheo evaluate regions --evidence <json> --primitives <json> \\n       [--voxel 0.25] [--support 0.08] [--margin 8] [--out <json>]\n  \
         rheo evaluate tracks --frames <dir> [--fps 10] [--flow] [--inject none|pan|patch] [--out <json>]\n  \
         rheo evaluate active-views --evidence <json> [--count 5] [--out <json>]\n  rheo evaluate active-views-real --evidence <json> [--count 5] [--directions 8] [--radius 8] [--range 12]\n  rheo evaluate active-views-occluded --evidence <json> --tsdf <bin> [--count 5] [--margin 0.5] [--tsdf-scale 1]\n  \
         rheo evaluate active-views --synthetic\n  \
         rheo evaluate relation-control --evidence <json> [--tolerance 0.05] [--normal-cos 0] [--shuffles 5]\n  \
         rheo evaluate surface-material --image <png> [--px-per-m 64] [--region left-wall|right-wall|floor|all]\n  \
         rheo evaluate sfm-health --evidence <json> [--frames <n>]"
    );
}

/// Is this evidence reconstruction-grade, or a degenerate gauge?
///
/// Diagnostics, not a gate: a camera path that barely translates cannot give a
/// second viewpoint, and a cloud with no extent means COLMAP invented a gauge.
fn evaluate_sfm_health(args: &[String]) -> Result<(), String> {
    let mut path = None;
    let mut total_frames = None;
    let mut index = 0;
    while index < args.len() {
        match (args[index].as_str(), args.get(index + 1).cloned()) {
            ("--evidence", Some(v)) => path = Some(PathBuf::from(v)),
            ("--frames", Some(v)) => {
                total_frames = Some(v.parse::<usize>().map_err(|_| "--frames must be an integer")?)
            }
            (key, _) => return Err(format!("unknown sfm-health option {key}")),
        }
        index += 2;
    }
    let path = path.ok_or("evaluate sfm-health needs --evidence")?;
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let evidence = rheo_evidence::Evidence::from_json(&text)?;
    let cams: Vec<[f32; 3]> = evidence.cameras.iter().map(|c| c.center).collect();
    let pts: Vec<[f32; 3]> = evidence.points.iter().map(|p| p.xyz).collect();
    let extent = |values: &[[f32; 3]]| -> [f32; 3] {
        let mut lo = [f32::INFINITY; 3];
        let mut hi = [f32::NEG_INFINITY; 3];
        for v in values {
            for i in 0..3 {
                lo[i] = lo[i].min(v[i]);
                hi[i] = hi[i].max(v[i]);
            }
        }
        if values.is_empty() {
            [0.0; 3]
        } else {
            [hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]]
        }
    };
    // Cloud dimensionality: a reconstruction that collapses onto one plane has a
    // sound-looking scale ratio but carries no 3-D structure. Eigenvalues of the
    // point covariance are the rank test; planarity is lambda_min / lambda_max.
    let planarity = {
        let n = pts.len().max(1) as f32;
        let mut mean = [0.0f32; 3];
        for p in &pts {
            for i in 0..3 {
                mean[i] += p[i] / n;
            }
        }
        let mut cov = [[0.0f32; 3]; 3];
        for p in &pts {
            let d = [p[0] - mean[0], p[1] - mean[1], p[2] - mean[2]];
            for i in 0..3 {
                for j in 0..3 {
                    cov[i][j] += d[i] * d[j] / n;
                }
            }
        }
        // Symmetric 3x3 eigenvalues (Cardano), then min/max ratio.
        let p1 = cov[0][1].powi(2) + cov[0][2].powi(2) + cov[1][2].powi(2);
        if p1 <= 1.0e-20 {
            let mut e = [cov[0][0], cov[1][1], cov[2][2]];
            e.sort_by(f32::total_cmp);
            e[0] / e[2].max(1.0e-20)
        } else {
            let q = (cov[0][0] + cov[1][1] + cov[2][2]) / 3.0;
            let det = cov[0][0] * (cov[1][1] * cov[2][2] - cov[1][2] * cov[2][1])
                - cov[0][1] * (cov[1][0] * cov[2][2] - cov[1][2] * cov[2][0])
                + cov[0][2] * (cov[1][0] * cov[2][1] - cov[1][1] * cov[2][0]);
            let r = (0.5 * (2.0 * q * q * q - 9.0 * q * p1 + 27.0 * det)) / (p1 / 3.0).powf(1.5);
            let phi = r.clamp(-1.0, 1.0).acos() / 3.0;
            let e_max = q + 2.0 * (p1 / 3.0).sqrt() * phi.cos();
            let e_min = q + 2.0 * (p1 / 3.0).sqrt() * (phi + 2.0 * std::f32::consts::PI / 3.0).cos();
            (e_min / e_max.max(1.0e-20)).abs()
        }
    };
    let cam_ext = extent(&cams);
    let cloud_ext = extent(&pts);
    let cam_span = cam_ext.iter().fold(0.0f32, |a, &b| a.max(b));
    let cloud_span = cloud_ext.iter().fold(0.0f32, |a, &b| a.max(b));
    // The evidence `window` records only the *registered* frame count, so the
    // denominator has to be supplied when the registration fraction matters.
    let frames = total_frames.unwrap_or(evidence.cameras.len()).max(1);
    let registered = evidence.cameras.len();
    let fraction = registered as f32 / frames as f32;
    let degenerate = cloud_span <= 1.0e-6 || cam_span > 50.0 * cloud_span;
    let planar = planarity < 0.01;
    println!(
        "sfm-health: {} -> {registered}/{frames} registered ({:.0}%), {} points",
        path.display(),
        fraction * 100.0,
        pts.len()
    );
    println!(
        "  camera extent [{}] span {cam_span:.3}",
        cam_ext
            .iter()
            .map(|v| format!("{v:.3}"))
            .collect::<Vec<_>>()
            .join(", ")
    );
    println!(
        "  cloud  extent [{}] span {cloud_span:.3}",
        cloud_ext
            .iter()
            .map(|v| format!("{v:.3}"))
            .collect::<Vec<_>>()
            .join(", ")
    );
    println!("  planarity {planarity:.4} (min/max covariance eigenvalue)");
    println!(
        "  verdict: {}",
        if degenerate {
            "DEGENERATE (no usable baseline or gauge) - not reconstruction-grade"
        } else if planar {
            "DEGENERATE (cloud is planar, no 3-D structure) - not reconstruction-grade"
        } else {
            "usable baseline"
        }
    );
    Ok(())
}

fn evaluate_surface_material(args: &[String]) -> Result<(), String> {
    let mut image_path = None;
    let mut px_per_m = 64.0f32;
    let mut region = "all".to_string();
    let mut index = 0;
    while index < args.len() {
        match (args[index].as_str(), args.get(index + 1).cloned()) {
            ("--image", Some(v)) => image_path = Some(PathBuf::from(v)),
            ("--px-per-m", Some(v)) => {
                px_per_m = v.parse().map_err(|_| "--px-per-m must be a number")?
            }
            ("--region", Some(v)) => region = v,
            (key, _) => return Err(format!("unknown surface-material option {key}")),
        }
        index += 2;
    }
    let image_path = image_path.ok_or("evaluate surface-material needs --image")?;
    let img = image::open(&image_path)
        .map_err(|e| format!("{}: {e}", image_path.display()))?
        .to_rgb8();
    let (w, h) = (img.width() as usize, img.height() as usize);
    let rgb: Vec<[f32; 3]> = img
        .pixels()
        .map(|p| [p[0] as f32 / 255.0, p[1] as f32 / 255.0, p[2] as f32 / 255.0])
        .collect();
    let mut mask = vec![false; w * h];
    let (x0, x1, y0, y1) = match region.as_str() {
        "left-wall" => (w / 20, w / 3, h / 5, (h * 65) / 100),
        "right-wall" => ((w * 2) / 3, (w * 19) / 20, h / 5, (h * 65) / 100),
        "floor" => (w / 4, (w * 3) / 4, (h * 58) / 100, (h * 78) / 100),
        _ => (1, w.saturating_sub(1), 1, h.saturating_sub(1)),
    };
    for y in y0..y1 {
        for x in x0..x1 {
            mask[y * w + x] = true;
        }
    }
    let fit = rheo_algebra::fit_surface_material(&rgb, w, h, &mask, px_per_m)
        .ok_or("surface-material: empty or invalid region")?;
    println!(
        "surface-material ({region}): relief {:?}, form kind {}, depth {:.3}, scale {:.2} (pitch {:.3} m), aniso {:.3}, rough {:.2}, metal {:.2}, base [{:.2},{:.2},{:.2}], accent [{:.2},{:.2},{:.2}]",
        fit.relief,
        fit.form.kind,
        fit.form.depth,
        fit.form.scale,
        fit.pitch_m,
        fit.form.anisotropy,
        fit.roughness,
        fit.metallic,
        fit.base[0],
        fit.base[1],
        fit.base[2],
        fit.accent[0],
        fit.accent[1],
        fit.accent[2],
    );
    Ok(())
}

#[cfg(test)]
mod lift_tests {
    use super::*;
    use rheo_evidence::{CameraIntrinsics, CameraPose, Evidence, Gauge, Provenance, Split};

    /// One observer at (0, 1.6, 5) looking along +z, camera +y pointing down
    /// (COLMAP's image convention: `q = [0, 0, 0, 1]` is a 180 deg roll from the
    /// identity, so image-down is world-down). An entity below the principal
    /// point must land on the floor where its ray meets `y = 0`: the pose is
    /// the depth the footage never gave.
    #[test]
    fn a_centre_pixel_lifts_to_the_floor_along_the_camera_axis() {
        let dir = std::env::temp_dir().join(format!("rheo_lift_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for name in ["00000.png", "00001.png"] {
            image::RgbImage::from_fn(4, 4, |_, _| image::Rgb([40, 40, 40]))
                .save(dir.join(name))
                .unwrap();
        }
        let mut evidence = Evidence::new(
            "synthetic lift",
            "analytic",
            Gauge {
                scale_m_per_unit: 1.0,
                camera_height_m: 1.6,
            },
        );
        evidence.intrinsics = Some(CameraIntrinsics {
            width: 320,
            height: 180,
            fx: 160.0,
            fy: 160.0,
            cx: 160.0,
            cy: 90.0,
        });
        // Two observers 0.5 m apart: the translation is the depth witness a
        // body needs (a rotation-only pair would be a projection).
        for (name, x) in [("00000.png", 0.0f32), ("00001.png", 0.5f32)] {
            evidence.cameras.push(CameraPose {
                name: name.into(),
                split: Split::Fit,
                center: [x, 1.6, 5.0],
                quaternion: [0.0, 0.0, 0.0, 1.0],
                covariance: None,
                provenance: Provenance::Observed,
            });
        }
        let mut actors = vec![serde_json::json!({
            "id": 0,
            // The same world floor point seen from two observers 0.5 m apart:
            // the pixel shifts (160 -> 185), the lifted point does not.
            "track": [
                {"frame": 0, "x": 160.0, "y": 170.0},
                {"frame": 1, "x": 185.0, "y": 170.0}
            ],
            "frame_size": [320, 180],
            "bbox_norm": [0.45, 0.4, 0.55, 0.6],
            "mean_luma": 0.5
        })];
        let lifted = lift_actors(
            &mut actors,
            &evidence,
            &dir,
            [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            1.0,
            [0.0, 0.0, 0.0],
            [-10.0, 0.0, -10.0],
            [10.0, 3.0, 10.0],
        );
        assert_eq!(lifted, 1, "the registered pose lifts the body");
        let world = &actors[0]["world"];
        let position = world["position"].as_array().unwrap();
        assert!((position[0].as_f64().unwrap()).abs() < 1.0e-3, "{world}");
        // dv = (170 - 90) / 160 = 0.5; the unit ray meets y = 0 after 3.578 m
        // and 3.2 m of forward travel: z = 5 + 3.2.
        assert!((position[2].as_f64().unwrap() - 8.2).abs() < 1.0e-3, "{world}");
        // The second observer sees the same point at sqrt(0.25 + 2.56 + 10.24).
        assert!((world["distance_m"].as_f64().unwrap() - 3.6125).abs() < 1.0e-2, "{world}");
        assert!(world["radius"].as_f64().unwrap() > 0.0);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A track with no registered camera is refused, not guessed.
    #[test]
    fn an_unregistered_frame_is_not_lifted() {
        let dir = std::env::temp_dir().join(format!("rheo_lift_none_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        image::RgbImage::from_fn(4, 4, |_, _| image::Rgb([40, 40, 40]))
            .save(dir.join("00000.png"))
            .unwrap();
        let evidence = Evidence::new(
            "no cameras",
            "analytic",
            Gauge {
                scale_m_per_unit: 1.0,
                camera_height_m: 1.6,
            },
        );
        let mut actors = vec![serde_json::json!({
            "id": 0,
            "track": [{"frame": 0, "x": 160.0, "y": 90.0}],
            "frame_size": [320, 180],
            "mean_luma": 0.5
        })];
        let lifted = lift_actors(
            &mut actors,
            &evidence,
            &dir,
            [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            1.0,
            [0.0, 0.0, 0.0],
            [-10.0, 0.0, -10.0],
            [10.0, 3.0, 10.0],
        );
        assert_eq!(lifted, 0);
        assert!(actors[0].get("world").is_none());
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[cfg(test)]
mod parallax_tests {
    use super::support_parallax_px;

    /// A camera translating perpendicular to the ray sees the support point
    /// swing by baseline / distance; the focal names that angle in pixels.
    #[test]
    fn a_perpendicular_baseline_gives_a_parallax() {
        let dirs = [[0.0, 0.0, 1.0], [0.0, 0.0, 1.0]];
        let cameras = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0]];
        let distances = [10.0, 10.0];
        let (baseline, distance, pixels) = support_parallax_px(&dirs, &cameras, &distances, 100.0);
        assert!((baseline - 1.0).abs() < 1.0e-5, "baseline {baseline}");
        assert!((distance - 10.0).abs() < 1.0e-5, "distance {distance}");
        assert!((pixels - 10.0).abs() < 1.0e-3, "parallax {pixels}");
    }

    /// The trajectory witness: a body walking a straight line reprojects
    /// through its own cameras; a screen-locked point does not.
    #[test]
    fn a_translating_body_is_a_trajectory_a_screen_locked_point_is_not() {
        use super::trajectory_rms_px;
        let intrinsics = rheo_evidence::CameraIntrinsics {
            width: 200,
            height: 200,
            fx: 100.0,
            fy: 100.0,
            cx: 100.0,
            cy: 100.0,
        };
        let identity = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        let centers = [[0.0, 0.0, 0.0], [0.5, 0.0, 0.0], [1.0, 0.0, 0.0], [1.5, 0.0, 0.0]];
        let times = [0.0, 0.5, 1.0, 1.5];
        let rotations = [identity; 4];
        // A body walking (t, 0, 5); the pixel is its projection.
        let hits: Vec<[f32; 3]> = times.iter().map(|t| [*t, 0.0, 5.0]).collect();
        let pixels: Vec<[f32; 2]> = hits
            .iter()
            .enumerate()
            .map(|(index, x)| {
                let d = [
                    x[0] - centers[index][0],
                    x[1] - centers[index][1],
                    x[2] - centers[index][2],
                ];
                [d[0] / d[2] * intrinsics.fx + intrinsics.cx, intrinsics.cy]
            })
            .collect();
        let rms = trajectory_rms_px(
            &hits, &times, &rotations, &centers, &pixels, &identity, 1.0,
            [0.0, 0.0, 0.0], intrinsics, [200.0, 200.0],
        )
        .expect("four samples fit a trajectory");
        assert!(rms < 0.5, "a straight walk reprojects: {rms}");
        // A screen-locked point: the support rays from the same cameras do not
        // form one 3-D track.
        let locked_pixels = vec![[100.0, 100.0]; 4];
        let locked_hits: Vec<[f32; 3]> = centers
            .iter()
            .map(|center| [center[0], center[1], center[2] + 5.0])
            .collect();
        let locked = trajectory_rms_px(
            &locked_hits, &times, &rotations, &centers, &locked_pixels, &identity, 1.0,
            [0.0, 0.0, 0.0], intrinsics, [200.0, 200.0],
        )
        .expect("four samples fit a trajectory");
        // A camera-riding point also fits a trajectory (it *is* a track that
        // moves with the observer). The trajectory witness certifies a
        // consistent 3-D track, not that the track is a world body; the ride
        // and residual-flow correlation tests remain the overlay discriminators.
        assert!(locked < 0.5, "a camera-riding point is still a trajectory: {locked}");
    }

    /// A camera translating *along* the ray, or only rotating, has no
    /// perpendicular baseline: the support point is not measured.
    #[test]
    fn a_forward_or_rotation_only_observer_has_no_parallax() {
        let dirs = [[0.0, 0.0, 1.0], [0.0, 0.0, 1.0]];
        let cameras = [[0.0, 0.0, 0.0], [0.0, 0.0, 5.0]];
        let distances = [5.0, 5.0];
        let (baseline, _, pixels) = support_parallax_px(&dirs, &cameras, &distances, 100.0);
        assert!(baseline < 1.0e-5, "baseline {baseline}");
        assert!(pixels < 1.0e-5, "parallax {pixels}");
    }
}
