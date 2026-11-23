//! Thin CLI over the ECRS crates.
//!
//! Only the verbs that exist are exposed. Game/replay commands are deliberately
//! absent: a bundle is a procedural seed, not a recording.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use rheo_bundle::{
    BundleHeader, BundleSection, read_manifest, read_section, seed, write_bundle, write_seed_bundle,
};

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
        [verb, rest @ ..] if verb == "active-views" => evaluate_active_views(rest),
        [verb, rest @ ..] if verb == "active-views-real" => evaluate_active_views_real(rest),
        [verb, rest @ ..] if verb == "active-views-occluded" => {
            evaluate_active_views_occluded(rest)
        }
        [verb, rest @ ..] if verb == "relation-control" => evaluate_relation_control(rest),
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

fn evaluate_entities(args: &[String]) -> Result<(), String> {
    let mut frames: Option<PathBuf> = None;
    let mut out: Option<PathBuf> = None;
    let mut crops: Option<PathBuf> = None;
    let mut fps = 4.0f32;
    let mut index = 0;
    while index < args.len() {
        let value = args.get(index + 1).ok_or("missing value")?;
        match args[index].as_str() {
            "--frames" => frames = Some(PathBuf::from(value)),
            "--out" => out = Some(PathBuf::from(value)),
            "--crops" => crops = Some(PathBuf::from(value)),
            "--fps" => fps = value.parse().map_err(|_| format!("invalid fps {value}"))?,
            key => return Err(format!("unknown entities option {key}")),
        }
        index += 2;
    }
    let frames = frames.ok_or("evaluate entities needs --frames")?;
    let options = rheo_track::holo::HoloOptions {
        fps,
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
            "  #{:<2} {:>10?} frames {:>3}..={:<3} ({:>2} hits) best {:>3} area {:.3} div {:.2} exp {:.2} spd {:>5.1} luma {:.2} sym {:.2} ctr {:.2}",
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
        for entity in &report.entities {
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
    let mut out = None;
    let mut tolerance = 0.05f32;
    let mut residual_scale = 0.03f32;
    let mut index = 0;
    while index < args.len() {
        match (args[index].as_str(), args.get(index + 1).cloned()) {
            ("--evidence", Some(value)) => path = Some(PathBuf::from(value)),
            ("--primitives", Some(value)) => planes_path = Some(PathBuf::from(value)),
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
    for name in names {
        match rheo_geometry::pose_covariance(&evidence, &name) {
            Ok(covariance) => {
                let rot = covariance.rotation.iter().step_by(4).sum::<f32>();
                let trans = covariance.translation.iter().step_by(4).sum::<f32>();
                println!("{name}: rotation trace {rot:.6} rad^2, translation trace {trans:.6} m^2");
            }
            Err(error) => println!("{name}: {error}"),
        }
    }
    Ok(())
}

fn ingest(args: &[String]) -> Result<(), String> {
    match args {
        [verb, rest @ ..] if verb == "evidence" => ingest_evidence(rest),
        [verb, rest @ ..] if verb == "sfm" => ingest_sfm(rest),
        [verb, rest @ ..] if verb == "dense" => ingest_dense(rest),
        [verb, rest @ ..] if verb == "tsdf" => ingest_tsdf(rest),
        [verb, rest @ ..] if verb == "tsdf-points" => ingest_tsdf_points(rest),
        _ => Err("usage: rheo ingest evidence --model <dir> --out <json> --scale <m/unit> --camera-height <m> --source <label>".into()),
    }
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
            (key, _) => return Err(format!("unknown ingest tsdf option {key}")),
        }
        index += 2;
    }
    let stats = rheo_ingest::tsdf::run(&options)?;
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
            ("--gpu", Some(value)) => {
                options.gpu = value.parse().map_err(|_| "--gpu must be an integer")?
            }
            (key, _) => return Err(format!("unknown ingest dense option {key}")),
        }
        index += 2;
    }
    let out = out.ok_or("ingest dense needs --out")?;
    let stats = rheo_ingest::dense::run(&options)?;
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
    let stats = rheo_ingest::sfm::run(&options, label)?;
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
        [verb, rest @ ..] if verb == "pack" => pack(rest),
        _ => Err("usage: rheo bundle <manifest|inspect|unpack|pack> ...".into()),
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

fn read(path: &str) -> Result<Vec<u8>, String> {
    std::fs::read(path).map_err(|error| format!("{path}: {error}"))
}

fn usage() {
    eprintln!(
        "usage:\n  \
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
         rheo evaluate relations --evidence <json> [--primitives <json>] [--residual-scale 0.03] [--out <json>]\n           rheo evaluate image --source <png> --render <png> [--rows <n>]\n  \
         rheo evaluate apertures --evidence <json> --primitives <json> \\n       [--bin 0.25] [--min-points 3] [--min-aperture 1.0] [--out <json>]\n  \
         rheo evaluate regions --evidence <json> --primitives <json> \\n       [--voxel 0.25] [--support 0.08] [--margin 8] [--out <json>]\n  \
         rheo evaluate tracks --frames <dir> [--fps 10] [--flow] [--inject none|pan|patch] [--out <json>]\n  \
         rheo evaluate active-views --evidence <json> [--count 5] [--out <json>]\n  rheo evaluate active-views-real --evidence <json> [--count 5] [--directions 8] [--radius 8] [--range 12]\n  rheo evaluate active-views-occluded --evidence <json> --tsdf <bin> [--count 5] [--margin 0.5] [--tsdf-scale 1]\n  \
         rheo evaluate active-views --synthetic\n  \
         rheo evaluate relation-control --evidence <json> [--tolerance 0.05] [--normal-cos 0] [--shuffles 5]"
    );
}
