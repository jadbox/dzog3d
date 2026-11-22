//! Thin CLI over `rheo-bundle`.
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
        [verb, rest @ ..] if verb == "covariance" => evaluate_covariance(rest),
        [verb, rest @ ..] if verb == "ba-covariance" => evaluate_ba_covariance(rest),
        [verb, rest @ ..] if verb == "primitives" => evaluate_primitives(rest),
        [verb, rest @ ..] if verb == "relations" => evaluate_relations(rest),
        _ => {
            Err("usage: rheo evaluate reprojection --evidence <json> [--split fit|holdout]".into())
        }
    }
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

fn evaluate_relations(args: &[String]) -> Result<(), String> {
    let mut path = None;
    let mut out = None;
    let mut index = 0;
    while index < args.len() {
        match (args[index].as_str(), args.get(index + 1).cloned()) {
            ("--evidence", Some(value)) => path = Some(PathBuf::from(value)),
            ("--out", Some(value)) => out = Some(PathBuf::from(value)),
            (key, _) => return Err(format!("unknown relations option {key}")),
        }
        index += 2;
    }
    let path = path.ok_or("evaluate relations needs --evidence")?;
    let text =
        std::fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    let evidence = rheo_evidence::Evidence::from_json(&text)?;
    let planes = rheo_geometry::primitives::fit_planes(
        &evidence,
        rheo_geometry::primitives::PlaneOptions::default(),
    );
    let graph = rheo_relations::build(&evidence, &planes);
    println!(
        "gravity [{:.3}, {:.3}, {:.3}], ground {:?}, {} planes, {} relations",
        graph.gravity[0],
        graph.gravity[1],
        graph.gravity[2],
        graph.ground,
        graph.nodes.len(),
        graph.relations.len()
    );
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

fn evaluate_primitives(args: &[String]) -> Result<(), String> {
    let mut path = None;
    let mut out = None;
    let mut max_planes = 8usize;
    let mut tolerance = 0.05f32;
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
            ..Default::default()
        },
    );
    for plane in &planes {
        if let rheo_evidence::Primitive::Plane {
            normal,
            offset,
            support,
            residual,
            ..
        } = plane
        {
            println!(
                "plane n [{:.3}, {:.3}, {:.3}] d {:.3}, support {support}, residual {residual:.4}",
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
        _ => Err("usage: rheo ingest evidence --model <dir> --out <json> --scale <m/unit> --camera-height <m> --source <label>".into()),
    }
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
        "usage:\n  rheo bundle manifest <file.rheob>\n  rheo bundle inspect <file.rheob>\n  rheo bundle unpack <file.rheob> <dir>\n  rheo bundle pack --manifest <json> --out <file.rheob> [--seed] \\\n       --section <name>=<role>=<path> [--section ...]\n  rheo ingest evidence --model <colmap-model> --out <evidence.json> \\\n       [--fit-model <fit-model>] [--scale 0.8369] [--camera-height 1.6] \\\n       [--source <label>]\n  rheo ingest sfm --video <mp4> --work <dir> --out <evidence.json> \\\n       [--images <dir>] [--start 2] [--duration 16] [--fps 4] [--width 960]\n       [--scale 0.8369] [--camera-height 1.6] [--source <label>]"
    );
}
