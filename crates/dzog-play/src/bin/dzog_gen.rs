//! dzog-gen: video -> playable world bundle in one Rust program.
//!
//! `dzog-gen <video.mp4> <out.lvl> [--work DIR] [--start S] [--duration S]`
//!
//! The generator is one field on one support, evolved toward the
//! footage (Undivided Universe §15.7/§15.10): SfM poses+tracks are the
//! observed scaffold, the support is uprighted into gravity, gauged to
//! meters from the observer height, projected into primitives, and the
//! seeded bundle is assembled by the pinned seed steps (from-evidence,
//! theme fit, pages, exposure, pack) — every later stage reads the same
//! evidence record, never a second representation. HoleST: stages that
//! already exist as `rheo` subcommands are shelled (seed_build.py parity);
//! SfM/evidence/upright/gauge/primitives run in-process.

use std::path::{Path, PathBuf};
use std::process::Command;

use rheo_algebra::pga::Pga3;
use rheo_evidence::Evidence;
use rheo_geometry::primitives::{PlaneOptions, fit_planes};
use sha2::{Digest, Sha256};

fn main() {
    if let Err(error) = real_main() {
        eprintln!("dzog-gen: {error}");
        std::process::exit(1);
    }
}

fn real_main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("seed")
        && args.get(1).map(String::as_str) == Some("build")
    {
        return seed_build_cli(&args[2..]);
    }
    if args.first().map(String::as_str) == Some("seed") {
        return dzog_seed::cli::run(&args[1..]);
    }
    if args.first().map(String::as_str) == Some("observe")
        && args.get(1).map(String::as_str) != Some("world")
    {
        return real_main_with_args(args[1..].to_vec());
    }
    if args.first().map(String::as_str) == Some("--observe-world") {
        let mut video: Option<PathBuf> = None;
        let mut out: Option<PathBuf> = None;
        let mut work: Option<PathBuf> = None;
        let mut params: Option<PathBuf> = None;
        let mut width = 320usize;
        let mut index = 1usize;
        while index < args.len() {
            match args[index].as_str() {
                "--work" => {
                    work = args.get(index + 1).map(PathBuf::from);
                    if work.is_none() {
                        return Err("--observe-world: --work needs a directory".into());
                    }
                    index += 2;
                }
                "--width" => {
                    width = args
                        .get(index + 1)
                        .and_then(|v| v.parse().ok())
                        .unwrap_or(width);
                    index += 2;
                }
                "--params" => {
                    params = args.get(index + 1).map(PathBuf::from);
                    if params.is_none() {
                        return Err("--observe-world: --params needs a JSON file".into());
                    }
                    index += 2;
                }
                other if !other.starts_with('-') && video.is_none() => {
                    video = Some(PathBuf::from(other));
                    index += 1;
                }
                other if !other.starts_with('-') && out.is_none() => {
                    out = Some(PathBuf::from(other));
                    index += 1;
                }
                other => return Err(format!("--observe-world: unknown option {other}")),
            }
        }
        let video = video.ok_or("usage: dzog-gen --observe-world <video.mp4> <out.json> [--work DIR]")?;
        let out = out.ok_or("usage: dzog-gen --observe-world <video.mp4> <out.json> [--work DIR]")?;
        let fresh_work = work.is_none();
        let work = work.unwrap_or_else(|| {
            std::env::temp_dir().join(format!("dzog_observe_world_{}", std::process::id()))
        });
        std::fs::create_dir_all(&work).map_err(|e| format!("{}: {e}", work.display()))?;
        let appearance = match params.as_deref() {
            Some(path) => dzog_play::config::load_params_config(path)
                .map_err(|error| format!("observe-world params: {error}"))?
                .appearance,
            None => rheo_dzog::tuning::AppearanceConfig::default(),
        };
        let (world, _motif_charts, _support_plane_charts, _support_splat_charts) = observe_video_world(
            &video,
            &work,
            width.min(320).max(64),
            &appearance,
            None,
        )?;
        std::fs::write(&out, world.encode()?).map_err(|e| format!("{}: {e}", out.display()))?;
        println!(
            "dzog-gen observe-world: {} regions, {} materials, {} features, {} valid / {} sampled frames -> {}",
            world.regions.len(),
            world.materials.len(),
            world.features.len(),
            world.valid_frames,
            world.frame_count,
            out.display()
        );
        if fresh_work {
            let _ = std::fs::remove_dir_all(&work);
        }
        return Ok(());
    }
    real_main_with_args(args)
}

fn real_main_with_args(args: Vec<String>) -> Result<(), String> {
    if args.first().map(String::as_str) == Some("holomovement-gate") {
        return holomovement_gate_cli(&args[1..]);
    }
    if args.first().map(String::as_str) == Some("holomovement-render") {
        return holomovement_render_cli(&args[1..]);
    }
    if args.first().map(String::as_str) == Some("holomovement") {
        return holomovement_cli(&args[1..]);
    }
    if args.first().map(String::as_str) == Some("world")
        && args.get(1).map(String::as_str) == Some("report")
    {
        return world_report_cli(&args[2..]);
    }
    if args.first().map(String::as_str) == Some("world")
        && args.get(1).map(String::as_str) == Some("smooth")
    {
        let input = args
            .get(2)
            .ok_or("usage: dzog-gen world smooth <in.lvl|world.json> <out.json> [--radius N]")?;
        let out = args
            .get(3)
            .ok_or("usage: dzog-gen world smooth <in.lvl|world.json> <out.json> [--radius N]")?;
        let radius = args
            .windows(2)
            .find(|w| w[0] == "--radius")
            .and_then(|w| w[1].parse::<usize>().ok())
            .unwrap_or(3);
        let bytes = std::fs::read(input).map_err(|e| format!("{input}: {e}"))?;
        let world_bytes = if bytes.first().is_some_and(|b| *b == b'{') {
            bytes
        } else {
            rheo_bundle::read_section(&bytes, rheo_dzog::observed_world::OBSERVED_WORLD_SECTION)
                .map_err(|e| format!("{input}: observed world section: {e}"))?
                .to_vec()
        };
        let mut world = rheo_dzog::observed_world::ObservedWorld::decode(&world_bytes)?;
        let changed = world.smooth_place_chronology_anchored(radius);
        let dropped = world.reconcile_feature_chronology();
        world.validate()?;
        std::fs::write(out, world.encode()?).map_err(|e| format!("{out}: {e}"))?;
        println!(
            "dzog-gen world smooth: radius {radius}, {changed} labels changed, {dropped} unobserved features dropped -> {out}"
        );
        return Ok(());
    }
    if args.first().map(String::as_str) == Some("world")
        && args.get(1).map(String::as_str) == Some("prune-features")
    {
        let input = args
            .get(2)
            .ok_or("usage: dzog-gen world prune-features <in.lvl|world.json> <out.json> [--keep SHARE]")?;
        let out = args
            .get(3)
            .ok_or("usage: dzog-gen world prune-features <in.lvl|world.json> <out.json> [--keep SHARE]")?;
        let share = args
            .windows(2)
            .find(|w| w[0] == "--keep")
            .and_then(|w| w[1].parse::<f32>().ok())
            .unwrap_or(1.0);
        let bytes = std::fs::read(input).map_err(|e| format!("{input}: {e}"))?;
        let world_bytes = if bytes.first().is_some_and(|b| *b == b'{') {
            bytes
        } else {
            rheo_bundle::read_section(&bytes, rheo_dzog::observed_world::OBSERVED_WORLD_SECTION)
                .map_err(|e| format!("{input}: observed world section: {e}"))?
                .to_vec()
        };
        let mut world = rheo_dzog::observed_world::ObservedWorld::decode(&world_bytes)?;
        let before = world.features.len();
        let dropped = world.retain_feature_confidence_share(share);
        world.validate()?;
        std::fs::write(out, world.encode()?).map_err(|e| format!("{out}: {e}"))?;
        println!(
            "dzog-gen world prune-features: keep {share:.2}, {before} -> {} features ({dropped} dropped) -> {out}",
            world.features.len()
        );
        return Ok(());
    }
    if args.first().map(String::as_str) == Some("world")
        && args.get(1).map(String::as_str) == Some("refresh-features")
    {
        let frames_dir = args
            .get(2)
            .ok_or("usage: dzog-gen world refresh-features <frames-dir> <in.lvl|world.json> <out.json> [--per-support K]")?;
        let input = args
            .get(3)
            .ok_or("usage: dzog-gen world refresh-features <frames-dir> <in.lvl|world.json> <out.json> [--per-support K]")?;
        let out = args
            .get(4)
            .ok_or("usage: dzog-gen world refresh-features <frames-dir> <in.lvl|world.json> <out.json> [--per-support K]")?;
        let per_support = args
            .windows(2)
            .find(|w| w[0] == "--per-support")
            .and_then(|w| w[1].parse::<usize>().ok())
            .unwrap_or(12);
        let bytes = std::fs::read(input).map_err(|e| format!("{input}: {e}"))?;
        let world_bytes = if bytes.first().is_some_and(|b| *b == b'{') {
            bytes
        } else {
            rheo_bundle::read_section(&bytes, rheo_dzog::observed_world::OBSERVED_WORLD_SECTION)
                .map_err(|e| format!("{input}: observed world section: {e}"))?
                .to_vec()
        };
        let mut world = rheo_dzog::observed_world::ObservedWorld::decode(&world_bytes)?;
        let paths = list_frames(Path::new(frames_dir))?;
        if paths.is_empty() {
            return Err(format!("{frames_dir}: no frames found"));
        }
        let mut frames = Vec::with_capacity(paths.len());
        for path in &paths {
            let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
            let image = image::load_from_memory(&bytes)
                .map_err(|e| format!("{}: {e}", path.display()))?
                .to_rgb8();
            let (width, height) = image.dimensions();
            frames.push(rheo_dzog::observed_level::RoomFrame {
                width: width as usize,
                height: height as usize,
                rgb: image.pixels().map(|p| [p[0], p[1], p[2]]).collect(),
            });
        }
        let masks = scan_observer_masks(&frames);
        let before = world.features.len();
        let after = rheo_dzog::observed_level::refresh_observed_world_features(
            &mut world,
            &frames,
            &masks,
            per_support,
        )?;
        std::fs::write(out, world.encode()?).map_err(|e| format!("{out}: {e}"))?;
        println!(
            "dzog-gen world refresh-features: cap {per_support}/support, {before} -> {after} features, {} materials ({} regions) -> {out}",
            world.materials.len(),
            world.regions.len(),
        );
        return Ok(());
    }
    if args.first().map(String::as_str) == Some("--observe-rooms") {
        let video = args
            .get(1)
            .ok_or("usage: dzog-gen --observe-rooms <video.mp4> <out.bin>")?;
        let out = args
            .get(2)
            .ok_or("usage: dzog-gen --observe-rooms <video.mp4> <out.bin>")?;
        let work = std::env::temp_dir().join(format!("dzog_observe_{}", std::process::id()));
        std::fs::create_dir_all(&work).map_err(|e| format!("{}: {e}", work.display()))?;
        let set = observe_video_room_set(Path::new(video), &work, 320)?;
        std::fs::write(out, set.encode()?).map_err(|e| format!("{out}: {e}"))?;
        println!(
            "dzog-gen observe-rooms: {} room themes, {} materials -> {}",
            set.rooms.len(),
            set.materials.len(),
            out
        );
        let _ = std::fs::remove_dir_all(&work);
        return Ok(());
    }
    // Parse every generator compatibility switch once through the typed config
    // layer; no stage reads the process environment directly.
    let generator = dzog_play::config::env_generator();
    if args.first().map(String::as_str) == Some("--unfold-scene") {
        let input = args
            .get(1)
            .ok_or("usage: dzog-gen --unfold-scene <in.lvl> <out.lvl> [--texels N]")?;
        let output = args
            .get(2)
            .ok_or("usage: dzog-gen --unfold-scene <in.lvl> <out.lvl> [--texels N]")?;
        let texels = args
            .windows(2)
            .find(|w| w[0] == "--texels")
            .and_then(|w| w[1].parse::<u32>().ok())
            .unwrap_or(128);
        let diagnostics = args
            .windows(2)
            .find(|w| w[0] == "--diagnostics")
            .map(|w| PathBuf::from(&w[1]));
        let seed_override = args
            .windows(2)
            .find(|w| w[0] == "--seed")
            .map(|w| PathBuf::from(&w[1]));
        let observed_only = args.iter().any(|arg| arg == "--observed-only");
        return unfold_field_scene(
            Path::new(input),
            Path::new(output),
            texels,
            diagnostics.as_deref(),
            seed_override.as_deref(),
            observed_only,
            &generator,
        );
    }
    let mut video: Option<PathBuf> = None;
    let mut out: Option<PathBuf> = None;
    let mut work: Option<PathBuf> = None;
    let mut start = 2.0f64;
    let mut duration = 16.0f64;
    let mut width = 1920usize;
    let mut dense = false;
    let mut fast = false;
    let mut hfov = 90.0f64;
    let mut fps = 6.0f64;
    let mut solver = String::from("native");
    let mut evidence_in: Option<PathBuf> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--work" => {
                work = args.get(i + 1).map(PathBuf::from);
                i += 2;
            }
            "--start" => {
                start = args.get(i + 1).and_then(|v| v.parse().ok()).unwrap_or(start);
                i += 2;
            }
            "--duration" => {
                duration = args.get(i + 1).and_then(|v| v.parse().ok()).unwrap_or(duration);
                i += 2;
            }
            "--width" => {
                width = args.get(i + 1).and_then(|v| v.parse().ok()).unwrap_or(width);
                i += 2;
            }
            "--dense" => {
                dense = true;
                i += 1;
            }
            "--fast" => {
                fast = true;
                i += 1;
            }
            "--mask-bottom" => {
                // Retained for CLI compatibility; the observer mask is measured.
                i += 2;
            }
            "--hfov" => {
                hfov = args.get(i + 1).and_then(|v| v.parse().ok()).unwrap_or(hfov);
                i += 2;
            }
            "--solver" => {
                solver = args.get(i + 1).cloned().unwrap_or(solver);
                i += 2;
            }
            "--evidence" => {
                evidence_in = args.get(i + 1).map(PathBuf::from);
                i += 2;
            }
            "--fps" => {
                fps = args.get(i + 1).and_then(|v| v.parse().ok()).unwrap_or(fps);
                i += 2;
            }
            other if !other.starts_with('-') && video.is_none() => {
                video = Some(PathBuf::from(other));
                i += 1;
            }
            other if !other.starts_with('-') && out.is_none() => {
                out = Some(PathBuf::from(other));
                i += 1;
            }
            other => return Err(format!("unknown option {other}")),
        }
    }
    let native = solver == "native";
    if solver != "native" {
        return Err(format!(
            "--solver {solver} was retired: the native front-end is the only builder (COLMAP is gone)"
        ));
    }
    let video = video.ok_or("usage: dzog-gen <video.mp4> <out.lvl> [--work DIR] [--start S] [--duration S] [--width PX] [--hfov DEG] [--dense] [--mask-bottom FRAC]")?;
    let out = out.ok_or("usage: dzog-gen <video.mp4> <out.lvl> [--work DIR] [--start S] [--duration S] [--width PX] [--hfov DEG] [--dense] [--mask-bottom FRAC]")?;
    let stem = video
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("video")
        .to_string();
    let work = work.unwrap_or_else(|| {
        std::env::temp_dir().join(format!("dzog_gen_{stem}"))
    });
    std::fs::create_dir_all(&work).map_err(|e| format!("{}: {e}", work.display()))?;

    // Native front-end: a bare video becomes evidence without COLMAP.
    // frames -> DepthPro2 metric depth -> the cycle-certified groupoid chain.
    let mut evidence_in = evidence_in;
    if native && evidence_in.is_none() {
        let stage = std::time::Instant::now();
        let repo = repo_root()?;
        let frames = work.join("frames");
        std::fs::create_dir_all(&frames).map_err(|e| format!("{}: {e}", frames.display()))?;
        let have_frames = std::fs::read_dir(&frames)
            .map(|mut it| it.any(|e| e.is_ok()))
            .unwrap_or(false);
        if !have_frames {
            let height = (width * 9 / 16).max(2);
            let status = Command::new("ffmpeg")
                .args([
                    "-hide_banner", "-loglevel", "error", "-y",
                    "-ss", &start.to_string(), "-t", &duration.to_string(),
                    "-i", &video.to_string_lossy(),
                    "-vf", &format!("fps={fps},scale={width}:{height}"),
                    "-start_number", "1",
                    &frames.join("%04d.jpg").to_string_lossy(),
                ])
                .status()
                .map_err(|e| format!("ffmpeg frames: {e}"))?;
            if !status.success() {
                return Err(format!("ffmpeg frame extraction failed: {status}"));
            }
        }
        let depth_python = generator.depth_python();
        let depth_fx = (width as f64 * 0.5) / (0.5 * hfov.to_radians()).tan();
        run_logged(
            &depth_python,
            &[
                repo.join("scripts/dp2_depth_dir.py").to_string_lossy().into_owned(),
                frames.to_string_lossy().into_owned(),
                work.join("dp2_depth").to_string_lossy().into_owned(),
                "--fx".into(),
                format!("{depth_fx:.4}"),
            ],
            &repo,
        )?;
        // The observer's own face is not world evidence. Masking the measured
        // depth before the metric chain also keeps the held viewmodel out of
        // the translation baselines; the frames stay raw for the matcher and
        // are masked only after the evidence is certified.
        let mut observer = observer_stage(&work, &generator)?;
        let chain = std::env::current_exe()
            .map_err(|e| e.to_string())?
            .parent()
            .map(|p| p.join("motor_chain"))
            .ok_or("dzog-gen: no motor_chain beside the binary")?;
        let evidence_path = work.join("evidence_native.json");
        run_logged(
            &chain.to_string_lossy(),
            &[
                work.to_string_lossy().into_owned(),
                "--no-oracle".into(),
                "--width".into(),
                "480".into(),
                "--chain".into(),
                generator.chain(),
                "--hfov".into(),
                hfov.to_string(),
                "--certify".into(),
                "--stitch-windows".into(),
                "--write-evidence".into(),
                evidence_path.to_string_lossy().into_owned(),
            ],
            &repo,
        )?;
        if !evidence_path.exists() {
            return Err(format!(
                "native solver refused this capture: no certified evidence was exported \
                 (largest connected component and cycle certification are in the log above). \
                 A fragmented or rotation-only clip is not a world; move the camera with \
                 overlap, or take a contiguous span."
            ));
        }
        reprojected_actor_stage(
            &work,
            &evidence_path,
            hfov as f32,
            observer.as_mut(),
            &generator,
        )?;
        apply_observer_frames(&work, observer.as_ref())?;
        eprintln!(
            "dzog-gen: native front-end ({:.1}s)",
            stage.elapsed().as_secs_f64()
        );
        evidence_in = Some(evidence_path);
    }

    // 1) Sparse SfM in-process (ffmpeg extract + COLMAP PINHOLE + BA):
    //    poses and tracks are the Observed scaffold everything else reads.
    let stage_t0 = std::time::Instant::now();
    let mut evidence = {
        // Native evidence: the engine's own motor solver already produced the
        // certified poses, metric baselines and depth-field geometry. SfM would
        // be a second, independent instrument -- exactly the oracle this path
        // exists to retire.
        let path = evidence_in.as_ref().ok_or("--solver native requires --evidence")?;
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let evidence = Evidence::from_json(&text)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        eprintln!(
            "dzog-gen: native evidence {} cameras, {} points ({:.1}s)",
            evidence.cameras.len(),
            evidence.points.len(),
            stage_t0.elapsed().as_secs_f64()
        );
        evidence
    };

    // 2) Upright: gravity +Y from the dominant plane, oriented toward the
    //    observers (one rigid rotation of the whole record).
    let stage_t0 = std::time::Instant::now();
    upright(&mut evidence)?;
    eprintln!("dzog-gen: upright ({:.1}s)", stage_t0.elapsed().as_secs_f64());

    // 3) Gauge: meters per raw unit from the observer-height law
    //    (median camera height above the p5 ground = 1.6 m).
    // Native evidence is already metric: its depth fields are metres, so the
    // observer-height law would re-scale a measured world (and it misfires on
    // open scenery, whose lowest points are a distant valley, not the floor
    // the camera stands on). Trust the measured gauge.
    let scale = if native {
        evidence.gauge.scale_m_per_unit
    } else {
        gauge_scale(&evidence)?
    };
    evidence.gauge.scale_m_per_unit = scale;
    eprintln!(
        "dzog-gen: gauge scale {scale:.4} m/unit ({})",
        if native { "measured, native" } else { "observer-height law" }
    );

    let evidence_path = work.join("evidence.json");
    std::fs::write(&evidence_path, evidence.to_json()?)
        .map_err(|e| format!("{}: {e}", evidence_path.display()))?;

    // 4) Primitives. Default: dominant planes of the sparse support
    //    (fit_planes in-process). --dense: the fused metric-depth field
    //    segmented into support regions (scripts/dp2_field_segment.py,
    //    RANSAC planes on the evolved field) — denser geometry from the
    //    same seam. DepthPro2 python comes from DZOG_GEN_PYTHON or the
    //    depthpro venv.
    let stage_t0 = std::time::Instant::now();
    let repo = repo_root()?;
    let primitives_path = if dense {
        let python = generator.depth_python();
        run_logged(
            &python,
            &[repo.join("scripts/dp2_depth_all.py").to_string_lossy().into_owned(), work.to_string_lossy().into_owned()],
            &repo,
        )?;
        // Capture observability gate: dense depth must agree (up to the
        // median gauge ratio) with sparse SfM projections before the
        // field is segmented into primitives.
        depth_agreement(&evidence, &work)?;
        run_logged(
            &python,
            &[
                repo.join("scripts/dp2_field_segment.py").to_string_lossy().into_owned(),
                work.to_string_lossy().into_owned(),
            ],
            &repo,
        )?;
        let segmented = work.join("primitives_segmented.json");
        if !segmented.exists() {
            return Err(format!("--dense: {} not produced", segmented.display()));
        }
        eprintln!("dzog-gen: dense-field primitives from {}", segmented.display());
        segmented
    } else {
        let planes = fit_planes(
            &evidence,
            PlaneOptions {
                max_planes: 48,
                tolerance_m: 0.03,
                min_support: 300,
                ..Default::default()
            },
        );
        let path = work.join("primitives.json");
        let prim_json = serde_json::to_string_pretty(&planes).map_err(|e| e.to_string())?;
        std::fs::write(&path, prim_json)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        eprintln!("dzog-gen: {} primitives", planes.len());
        path
    };
    eprintln!(
        "dzog-gen: primitives ({:.1}s)",
        stage_t0.elapsed().as_secs_f64()
    );

    // 5) Pinned profile for the seed assembler (same fields seed_build.py
    //    reads; paths absolute so any cwd works).
    let frames_dir = work.join("frames");
    let mut profile = serde_json::json!({
        "name": stem,
        "evidence": evidence_path,
        "primitives": primitives_path,
        "frames": frames_dir,
        "observed_views": true,
        "exposure_passes": 1,
    });
    if fast {
        // Geometry-only iteration bundle: no theme fit, no exposure
        // passes. Steering only — acceptance bundles are full-dress
        // (labelled tiers, brainstorming 2026-12-08-iteration-speed).
        if let Some(obj) = profile.as_object_mut() {
            obj.insert("skip_theme".into(), serde_json::json!(true));
            obj.insert("exposure_passes".into(), serde_json::json!(0));
        }
        eprintln!("dzog-gen: --fast geometry-only bundle (no theme/exposure)");
    }
    // NOTE: dense_points trimming is deliberately NOT enabled here:
    // measured worse on the holdout gate (85.3 vs 80.2 sparse-trimmed,
    // ledger 8.84 — dense rectangles span gaps with fabricated surface).
    // The capability stays in from-evidence/seed_build for experiments;
    // dzog-gen's --dense path keeps sparse trimming + dense primitives.
    let profile_path = work.join("profile.json");
    std::fs::write(
        &profile_path,
        serde_json::to_string_pretty(&profile).map_err(|e| e.to_string())?,
    )
    .map_err(|e| format!("{}: {e}", profile_path.display()))?;

    // 6) Seed assembly: the pinned steps (from-evidence -> theme fit ->
    //    pages -> exposure -> pack) live in seed_build.py + rheo
    //    subcommands; invoke the same assembler so the bundle digest
    //    semantics stay identical to the scripted pipeline.
    let stage_t0 = std::time::Instant::now();
    let status = Command::new("python3")
        .arg(repo.join("scripts/seed_build.py"))
        .arg("--profile")
        .arg(&profile_path)
        .arg("--out")
        .arg(&out)
        .current_dir(&repo)
        .status()
        .map_err(|e| format!("seed_build spawn: {e}"))?;
    if !status.success() {
        return Err(format!("seed_build failed with {status}"));
    }
    eprintln!(
        "dzog-gen: seed assembly ({:.1}s)",
        stage_t0.elapsed().as_secs_f64()
    );

    // Native post-assembly: three corrections that the seed's generic path
    // cannot make for a native record, folded here so one dzog-gen command
    // produces the corrected world.
    //   1. appearance poses from the geometry rotor (`forward = R^T e_z`);
    //   2. `evidence/dense` from the measured depth (the appearance law needs
    //      a per-view depth witness, or the field falls back to voxel colour);
    //   3. the evolved field carried into the native frame through the two
    //      solves' similarity, rebuilt as the density section.
    if native {
        let stage = std::time::Instant::now();
        let python = generator.python();
        let uprighted = work.join("evidence.json");
        run_logged(
            &python,
            &[
                repo.join("scripts/rewrite_appearance_poses.py").to_string_lossy().into_owned(),
                out.to_string_lossy().into_owned(),
                uprighted.to_string_lossy().into_owned(),
                out.to_string_lossy().into_owned(),
            ],
            &repo,
        )?;
        let dense = work.join("dense_section.bin");
        run_logged(
            &python,
            &[
                repo.join("scripts/native_dense_section.py").to_string_lossy().into_owned(),
                work.to_string_lossy().into_owned(),
                out.to_string_lossy().into_owned(),
                dense.to_string_lossy().into_owned(),
            ],
            &repo,
        )?;
        run_logged(
            &python,
            &[
                repo.join("scripts/pack_section.py").to_string_lossy().into_owned(),
                dense.to_string_lossy().into_owned(),
                "evidence/dense".into(),
                out.to_string_lossy().into_owned(),
                out.to_string_lossy().into_owned(),
            ],
            &repo,
        )?;
        // The density is built directly from the native depth fields: no
        // evolved field, no COLMAP frame, no similarity carry.
        let density = work.join("density_section.bin");
        run_logged(
            &python,
            &[
                repo.join("scripts/native_density_section.py").to_string_lossy().into_owned(),
                work.to_string_lossy().into_owned(),
                out.to_string_lossy().into_owned(),
                "--voxel".into(),
                "0.119".into(),
                "--stride".into(),
                "4".into(),
            ],
            &repo,
        )?;
        run_logged(
            &python,
            &[
                repo.join("scripts/pack_section.py").to_string_lossy().into_owned(),
                density.to_string_lossy().into_owned(),
                "evidence/density".into(),
                out.to_string_lossy().into_owned(),
                out.to_string_lossy().into_owned(),
            ],
            &repo,
        )?;
        // The contact surface is the near face of the same support: a
        // signed-distance fusion of the measured depth contacts, coherent
        // from any angle and collidable. Appearance is sampled from the
        // dense face at this surface's hit, so the two faces are one world.
        if generator.no_mesh != Some(true) {
            let mesh = work.join("mesh_section.bin");
            run_logged(
                &python,
                &[
                    repo.join("scripts/tsdf_mesh.py").to_string_lossy().into_owned(),
                    out.to_string_lossy().into_owned(),
                    mesh.to_string_lossy().into_owned(),
                    "--smooth".into(),
                    "1".into(),
                ],
                &repo,
            )?;
            run_logged(
                &python,
                &[
                    repo.join("scripts/pack_section.py").to_string_lossy().into_owned(),
                    mesh.to_string_lossy().into_owned(),
                    "evidence/mesh".into(),
                    out.to_string_lossy().into_owned(),
                    out.to_string_lossy().into_owned(),
                ],
                &repo,
            )?;
            eprintln!("dzog-gen: contact surface built from the measured contacts");
        }
        eprintln!("dzog-gen: native field built from the measured depth");
        eprintln!(
            "dzog-gen: native post-assembly ({:.1}s)",
            stage.elapsed().as_secs_f64()
        );
    }
    // Observe the whole source video into the versioned `observed/world`
    // contract (the single production input for seed build/unfold).
    {
        let stage = std::time::Instant::now();
        let scan_width = width.min(320).max(64);
        let (world, motif_charts, support_plane_charts, support_splat_charts) = observe_video_world(
            &video,
            &work,
            scan_width,
            &rheo_dzog::tuning::AppearanceConfig::default(),
            Some(&out),
        )?;
        let world_path = work.join("observed_world.json");
        std::fs::write(&world_path, world.encode()?)
            .map_err(|e| format!("{}: {e}", world_path.display()))?;
        run_logged(
            "python3",
            &[
                repo.join("scripts/pack_section.py")
                    .to_string_lossy()
                    .into_owned(),
                world_path.to_string_lossy().into_owned(),
                rheo_dzog::observed_world::OBSERVED_WORLD_SECTION.into(),
                out.to_string_lossy().into_owned(),
                out.to_string_lossy().into_owned(),
            ],
            &repo,
        )?;
        let core_seed = rheo_dzog::holomovement_bridge::core_seed_from_observed_world(&world)?
            .with_motif_charts(motif_charts)
            .map_err(|error| format!("dzog-gen: fit-view motif charts: {error}"))?
            .with_support_plane_charts(support_plane_charts)
            .map_err(|error| format!("dzog-gen: fit-view support-plane charts: {error}"))?
            .with_support_splat_charts(support_splat_charts)
            .map_err(|error| format!("dzog-gen: fit-view support-splat charts: {error}"))?;
        let holo_path = work.join("holomovement_seed.hseed4");
        std::fs::write(&holo_path, core_seed.encode_hseed4()?)
            .map_err(|e| format!("{}: {e}", holo_path.display()))?;
        run_logged(
            "python3",
            &[
                repo.join("scripts/pack_section.py")
                    .to_string_lossy()
                    .into_owned(),
                holo_path.to_string_lossy().into_owned(),
                "holomovement".into(),
                out.to_string_lossy().into_owned(),
                out.to_string_lossy().into_owned(),
            ],
            &repo,
        )?;
        let core_summary = rheo_dzog::holomovement_bridge::core_seed_summary(&core_seed)?;
        let hseed_digest = core_seed.digest_hseed4()?;
        let motif_bands: usize = core_seed
            .motif_charts
            .iter()
            .map(|chart| chart.bands.len())
            .sum();
        let motif_lines: usize = core_seed
            .motif_charts
            .iter()
            .map(|chart| chart.closed_lines)
            .sum();
        let support_planes: usize = core_seed
            .support_plane_charts
            .iter()
            .map(|chart| chart.planes.len())
            .sum();
        let support_coverage: f64 = core_seed
            .support_plane_charts
            .iter()
            .map(|chart| chart.assigned_fit_fraction)
            .sum();
        eprintln!(
            "dzog-gen: HSEED4 seed {} regions / {} contacts / {} channels / {} observations / {} motif chart(s) ({} bands, {} closed lines) / {} support-plane chart(s) ({} planes, assigned {:.3}), digest {}",
            core_summary.regions,
            core_summary.contacts,
            core_summary.channels,
            core_summary.observations,
            core_seed.motif_charts.len(),
            motif_bands,
            motif_lines,
            core_seed.support_plane_charts.len(),
            support_planes,
            support_coverage,
            &hseed_digest[..12],
        );
        eprintln!(
            "dzog-gen: observed world {} regions / {} materials / {} features, {} valid / {} frames (unknown {:.2}) ({:.1}s)",
            world.regions.len(),
            world.materials.len(),
            world.features.len(),
            world.valid_frames,
            world.frame_count,
            world.unknown_fraction,
            stage.elapsed().as_secs_f64()
        );
    }
    // Persist the unified capture assessment as `observed/assessment`; the
    // unfoldment reads the same section back to select its projection
    // subspace (A4) without recomputing the measurement.
    {
        let stage = std::time::Instant::now();
        let bytes = std::fs::read(&out).map_err(|e| format!("{}: {e}", out.display()))?;
        match dzog_seed::capture::assess_bundle(
            &bytes,
            &dzog_seed::capture::CaptureAssessOptions::default(),
        ) {
            Ok(model) => {
                let assessment_path = work.join("observed_assessment.json");
                std::fs::write(
                    &assessment_path,
                    rheo_dzog::capture::encode_assessment(&model)?,
                )
                .map_err(|e| format!("{}: {e}", assessment_path.display()))?;
                run_logged(
                    "python3",
                    &[
                        repo.join("scripts/pack_section.py")
                            .to_string_lossy()
                            .into_owned(),
                        assessment_path.to_string_lossy().into_owned(),
                        "observed/assessment".into(),
                        out.to_string_lossy().into_owned(),
                        out.to_string_lossy().into_owned(),
                    ],
                    &repo,
                )?;
                let subspace =
                    rheo_dzog::capture::ProjectionSubspace::from_model(&model);
                eprintln!(
                    "dzog-gen: capture assessment subspace {:?} confidence {:.3} ({:.1}s)",
                    subspace.kind,
                    subspace.confidence,
                    stage.elapsed().as_secs_f64()
                );
            }
            Err(error) => {
                eprintln!("dzog-gen: capture assessment skipped: {error}");
            }
        }
    }
    // Pack the typed run config into the new bundle so every generated world
    // carries its config layer for `RunConfig` loading and manifest provenance.
    pack_typed_config_section(&out, &dzog_play::config::default_bundle_config())?;
    println!(
        "dzog-gen: wrote {} from {}",
        out.display(),
        video.display()
    );
    Ok(())
}

/// Unfold a video bundle's `ImplicateSeed` into smooth 3D `FormSpec` planes
/// carrying video-projected field pages (`project_form_page`), plus the
/// `implicate` seed and `holon` pack — one self-contained Rust pipeline with
/// zero game-specific branches.
fn unfold_field_scene(
    input: &Path,
    output: &Path,
    texels: u32,
    diagnostics_path: Option<&Path>,
    seed_override: Option<&Path>,
    observed_only: bool,
    generator: &dzog_play::config::GeneratorConfig,
) -> Result<(), String> {
    let t0 = std::time::Instant::now();
    let observed_only = observed_only || generator.observed_only == Some(true);
    let bundle_bytes = std::fs::read(input).map_err(|e| format!("{}: {e}", input.display()))?;
    let obs_bytes = rheo_bundle::read_section(&bundle_bytes, "evidence/appearance")?;
    let dns_bytes = rheo_bundle::read_section(&bundle_bytes, "evidence/dense")?;
    let scene_bytes = rheo_bundle::read_section(&bundle_bytes, "scene")?;
    let mut scene: serde_json::Value =
        serde_json::from_slice(&scene_bytes).map_err(|e| format!("scene json: {e}"))?;

    // 1. Enfold ImplicateSeed (4 heat channels, repeat motors, materials, harmonic bands).
    let (capture_model, assessment_from_bundle) =
        match rheo_bundle::read_section(&bundle_bytes, rheo_dzog::capture::ASSESSMENT_SECTION)
            .ok()
            .and_then(|raw| rheo_dzog::capture::decode_assessment(&raw).ok())
        {
            Some(model) => (model, true),
            None => (
                dzog_seed::capture::assess_bundle(
                    &bundle_bytes,
                    &dzog_seed::capture::CaptureAssessOptions::default(),
                )?,
                false,
            ),
        };
    let capture_subspace = rheo_dzog::capture::ProjectionSubspace::from_model(&capture_model);
    eprintln!(
        "dzog-gen unfold: capture assessment {} subspace {:?} confidence {:.3}",
        if assessment_from_bundle { "read" } else { "computed" },
        capture_subspace.kind,
        capture_subspace.confidence
    );
    let mut seed = if let Some(path) = seed_override {
        let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let seed = rheo_dzog::implicate::ImplicateSeed::decode(&bytes)?;
        if seed.biome.is_some() {
            return Err(format!(
                "{}: seed override must be a raw unbound seed from `dzog-gen seed enfold`",
                path.display()
            ));
        }
        let mut digest = Sha256::new();
        digest.update(&obs_bytes);
        digest.update(&dns_bytes);
        let expected: [u8; 32] = digest.finalize().into();
        if seed.source_digest != expected {
            return Err(format!(
                "{}: seed source_digest does not match this bundle's observation evidence",
                path.display()
            ));
        }
        seed
    } else {
        dzog_seed::enfold::enfold_bundle(
            &bundle_bytes,
            &dzog_seed::enfold::EnfoldOptions::default(),
        )?
    };
    let mut observed_world_binding = None;
    let mut observed_world_for_fields: Option<rheo_dzog::observed_world::ObservedWorld> = None;
    let mut observed_world_binding_for_fields: Option<
        rheo_dzog::observed_world::ObservedWorldBinding,
    > = None;
    let mut observer_record_for_diag: Option<rheo_dzog::observer::ObserverRecord> = None;
    let world_section = rheo_bundle::read_section(
        &bundle_bytes,
        rheo_dzog::observed_world::OBSERVED_WORLD_SECTION,
    );
    if let Ok(world_bytes) = world_section {
        // Production path (I0.2/I1.3): one observed-world contract binds the
        // seed and fuses the biome through the wholeness channels.
        let world = rheo_dzog::observed_world::ObservedWorld::decode(&world_bytes)?;
        let record = dzog_seed::observer::observe_bundle(
            &bundle_bytes,
            &dzog_seed::observer::ObserverOptions::default(),
        )
        .map_err(|error| format!("unfold observer record: {error}"))?;
        let (binding, wholeness) =
            rheo_dzog::wholeness::bind_observed_world_seed_in_frame(
                &mut seed,
                &world,
                &record,
                rheo_dzog::wholeness::ChannelAblation::None,
                scene_frame_from_bundle(&bundle_bytes),
            )?;
        let hex = |d: &[u8; 32]| -> String {
            d[..4].iter().map(|b| format!("{b:02x}")).collect()
        };
        eprintln!(
            "dzog-gen unfold: observed world {} frames ({} unknown), {} regions/{} materials/{} features, material merge {}/{} ({})",
            world.frame_count,
            world.unknown_frames,
            world.regions.len(),
            world.materials.len(),
            world.features.len(),
            binding.merge.merged,
            binding.merge.requested,
            hex(&binding.world_digest),
        );
        eprintln!(
            "dzog-gen unfold: {} wholeness channels {} biome {} combined {} (observer {} frames)",
            wholeness.seed_biome.summary(),
            hex(&wholeness.channel_digest),
            hex(&wholeness.biome_digest),
            hex(&wholeness.combined_digest),
            wholeness.channels.persistent_events.frame_count
        );
        seed.biome = Some(wholeness.seed_biome);
        observed_world_binding_for_fields = Some(binding.clone());
        observed_world_binding = Some(binding);
        observed_world_for_fields = Some(world);
        observer_record_for_diag = Some(record);
    } else {
        // No observed-world contract: extract the biome directly from the raw
        // observer record + observed p-set atoms (C3). Observer causality is
        // enforced; the extraction is absent if evidence is missing.
        match dzog_seed::observer::observe_bundle(
            &bundle_bytes,
            &dzog_seed::observer::ObserverOptions::default(),
        ) {
            Ok(record) => {
                let biome = rheo_dzog::wholeness::extract_biome_from_observer(&seed, &record)?;
                eprintln!(
                    "dzog-gen unfold: observer p-set {} ({} observer frames)",
                    biome.summary(),
                    record.frames.len()
                );
                seed.biome = Some(biome);
                observer_record_for_diag = Some(record);
            }
            Err(error) => {
                eprintln!("dzog-gen unfold: no observed world or observer record: {error}");
            }
        }
    }
    eprintln!(
        "dzog-gen unfold: enfolded {} atoms, {} motors, {} materials, {} bands, {} observed rooms ({:.1}s)",
        seed.atoms.len(),
        seed.motors.len(),
        seed.materials.len(),
        seed.appearance.len(),
        seed.rooms.len(),
        t0.elapsed().as_secs_f64()
    );

    // 2. Unfold HolonComplex centred on the observed bounds so the seed's
    // repeat motors extend corridors, walls, floors, and apertures seamlessly
    // beyond the observed envelope (`Inferred` provenance).
    let views = dzog_seed::evidence::parse_obsv(&obs_bytes)?;
    let mut options = rheo_dzog::unfoldment::UnfoldOptions::default();
    // Window covers both the observed camera envelope and the metric seed
    // bounds. Metric DP2 depths put Q2's room ~12 m ahead of the camera;
    // centring only on seed bounds excluded the observer and clipped the
    // architecture behind the start pose.
    options.cell = 0.125;
    let mut bound_min = seed.bounds.min;
    let mut bound_max = seed.bounds.max;
    for view in &views {
        for axis in 0..3 {
            bound_min[axis] = bound_min[axis].min(view.position[axis]);
            bound_max[axis] = bound_max[axis].max(view.position[axis]);
        }
    }
    let margin = 2.0f32;
    let span = [
        (bound_max[0] - bound_min[0] + 2.0 * margin).max(4.0),
        (bound_max[1] - bound_min[1] + 2.0 * margin).max(4.0),
        (bound_max[2] - bound_min[2] + 2.0 * margin).max(4.0),
    ];
    let mut needed = [
        (span[0] / options.cell).ceil() as usize,
        (span[1] / options.cell).ceil() as usize,
        (span[2] / options.cell).ceil() as usize,
    ];
    options.dims = [
        needed[0].clamp(160, 192),
        96,
        needed[2].clamp(160, 192),
    ];
    // Keep grid extents modest while covering the observed envelope.
    needed = options.dims;
    let _ = needed;
    options.motor_min_scale = 0;
    options.max_regions = 320_000;
    options.progression_axis = views
        .first()
        .map(|view| [view.yaw.sin(), 0.0, view.yaw.cos()]);
    options.progression_origin = views
        .first()
        .map(|view| [view.position[0], view.position[2]]);
    options.periodic_tiling = generator.periodic == Some(true);
    options.capture_subspace = Some(capture_subspace);
    options.max_breadth = generator.unfold_breadth.unwrap_or(6);
    options.observed_only = observed_only;
    options.origin = Some([
        bound_min[0] - margin,
        bound_min[1] - 1.0,
        bound_min[2] - margin,
    ]);
    // Derive the completed floor height from the observed floor atoms so the
    // inferred support joins the observed leaf without a step; the runtime
    // walk/architecture datum is shared separately from the seed frame.
    options.floor = None;
    if let Some(cell) = generator.unfold_cell {
        options.cell = cell;
    }
    if let Some(dims) = generator.unfold_dims {
        options.dims = dims;
    }
    options.toroidal_period_m = generator.toroidal_period_m;
    let brick = rheo_dzog::unfoldment::unfold_brick(
        &seed,
        rheo_dzog::unfoldment::BrickKey::new(0, 0, 0),
        options,
    )?;
    eprintln!(
        "dzog-gen unfold: {} regions ({} observed, {} inferred), {} FormSpec planes ({:.1}s)",
        brick.complex.len(),
        brick.stats.observed_regions,
        brick.stats.inferred_regions,
        brick.forms.len(),
        t0.elapsed().as_secs_f64()
    );
    let diagnostics_path = diagnostics_path
        .map(PathBuf::from)
        .or_else(|| generator.unfold_diagnostics.clone());
    if let Some(path) = diagnostics_path.as_deref() {
        let origin = options.origin.unwrap_or(seed.bounds.min);
        let high = [
            origin[0] + options.dims[0] as f32 * options.cell,
            origin[1] + options.dims[1] as f32 * options.cell,
            origin[2] + options.dims[2] as f32 * options.cell,
        ];
        let projection =
            rheo_dzog::unfoldment::projection_diagnostics(&seed, options, origin, high);
        let hex = |d: &[u8; 32]| -> String {
            d.iter().map(|b| format!("{b:02x}")).collect()
        };
        let biome = seed.biome.as_ref().map(|biome| {
            serde_json::json!({
                "regions": biome.regions.len(),
                "contacts": biome.contacts.len(),
                "motors": biome.motors.len(),
                "source_digest": hex(&biome.source_digest),
                "observer_digest": hex(&biome.observer_digest),
            })
        });
        let route = rheo_dzog::unfoldment::route_report(
            &seed,
            options,
            origin,
            high,
            observer_record_for_diag.as_ref(),
        );
        let world_binding = observed_world_binding.as_ref().map(|binding| {
            serde_json::json!({
                "world_digest": hex(&binding.world_digest),
                "material_base": binding.material_base,
                "material_count": binding.material_count,
                "material_map": binding.material_map,
                "room_base": binding.room_base,
                "feature_base": binding.feature_base,
                "merge": binding.merge,
            })
        });
        let seed_encoded = seed.encode()?;
        let seed_info = serde_json::json!({
            "sha256": format!("{:x}", Sha256::digest(&seed_encoded)),
            "source_digest": hex(&seed.source_digest),
            "levels": seed.levels,
            "atoms": seed.atoms.len(),
            "motors": seed.motors.len(),
            "materials": seed.materials.len(),
            "rooms": seed.rooms.len(),
            "features": seed.features.len(),
            "override": seed_override.is_some(),
            "observed_only": observed_only,
        });
        let value = serde_json::json!({
            "schema": "rheo-unfold-diagnostics/1",
            "seed": seed_info,
            "projection": projection,
            "regions": {
                "total": brick.complex.len(),
                "observed": brick.stats.observed_regions,
                "inferred": brick.stats.inferred_regions,
            },
            "forms": brick.forms.len(),
            "biome": biome,
            "observed_world_binding": world_binding,
            "route": route,
        });
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            let _ = std::fs::create_dir_all(parent);
        }
        std::fs::write(path, serde_json::to_string_pretty(&value).map_err(|e| e.to_string())?)
            .map_err(|e| format!("{}: {e}", path.display()))?;
    }

    let use_forms = generator.unfold_forms == Some(true);
    let replace_mesh = use_forms
        || generator.replace_mesh == Some(true)
        || rheo_bundle::read_section(&bundle_bytes, "evidence/mesh").is_err();
    let mut depths = dzog_seed::evidence::parse_dnsv(&dns_bytes)?;
    let frame_scale = scene
        .get("frame_scale")
        .and_then(|v| v.as_f64())
        .map(|v| v as f32)
        .filter(|v| v.is_finite() && *v > 0.0)
        .unwrap_or(1.0);
    dzog_seed::calibrate::scale_depth_views(&mut depths, frame_scale);
    let calibration = dzog_seed::calibrate::calibrate_and_apply(&views, &mut depths);
    eprintln!(
        "dzog-gen unfold: depth calibration {} views, {} edges, scale {:.3}..{:.3}, residual {:.4} ({:.4} before)",
        calibration.views,
        calibration.edges_used,
        calibration.scale_min,
        calibration.scale_max,
        calibration.median_abs_log_residual,
        calibration.before_median_abs_log_ratio
    );
    let frame = rheo_dzog::frame::FrameVersor::identity();
    let field_texture = build_material_tiles(
        &seed,
        observed_world_for_fields.as_ref(),
        observed_world_binding_for_fields.as_ref(),
        &views,
        &depths,
        &frame,
    );
    let base_mesh: rheo_dzog::unfoldment::SeedMesh = if replace_mesh {
        let mesh = if use_forms {
            let clean_forms: Vec<_> = brick
                .forms
                .iter()
                .filter(|f| f.half_extent[0] >= 0.12 && f.half_extent[1] >= 0.12)
                .cloned()
                .collect();
            let mut form_mesh = rheo_dzog::unfoldment::mesh_from_forms_with_bands(
                &clean_forms,
                &seed.materials,
                &seed.appearance,
            );
            dzog_seed::page::bake_world_pages(&mut form_mesh, &views, &depths, &frame, 1.0, 1);
            form_mesh
        } else {
            let cf_options = dzog_seed::contact_field::ContactFieldOptions {
                voxel: 0.25 / 4.0,
                min_depth: 0.3,
                max_depth: 20.0,
                truncate_voxels: 8.0,
                accept_masked_depth: false,
                ..dzog_seed::contact_field::ContactFieldOptions::default()
            };
            let surface_field =
                dzog_seed::contact_field::ContactField::fuse(&views, &depths, &cf_options);
            let mut smooth_mesh = surface_field.surface_mesh();
            let observed_vertices = dzog_seed::page::bake_world_pages_mask(
                &mut smooth_mesh,
                &views,
                &depths,
                &frame,
                1.0,
                1,
            );
            // Masked observer/actor regions have no page sample: seed the
            // inferred fill with the mean observed radiance instead of letting
            // a dark shadow neighbour diffuse black into the hole.
            let mut mean = [0.0f32; 3];
            let mut count = 0.0f32;
            for (index, &seen) in observed_vertices.iter().enumerate() {
                if seen {
                    for axis in 0..3 {
                        mean[axis] += smooth_mesh.colors[index][axis];
                    }
                    count += 1.0;
                }
            }
            if count > 0.0 {
                for axis in 0..3 {
                    mean[axis] /= count;
                }
                for (index, &seen) in observed_vertices.iter().enumerate() {
                    if !seen {
                        smooth_mesh.colors[index] = mean;
                    }
                }
            }
            dzog_seed::page::diffuse_unobserved_colors(&mut smooth_mesh, &observed_vertices, 24);
            // Keep walls/shadows dark as observed, but give the horizontal
            // support (floor/ceiling) a small bounce floor so the seam between
            // the observed leaf and inferred floor does not read as a black void.
            for (index, color) in smooth_mesh.colors.iter_mut().enumerate() {
                let up = smooth_mesh.normals.get(index).map(|n| n[1]).unwrap_or(0.0);
                if up > 0.5 {
                    for (channel, base) in color.iter_mut().zip([0.07f32, 0.045, 0.025]) {
                        *channel = channel.max(base);
                    }
                } else {
                    for channel in color.iter_mut() {
                        *channel = channel.max(0.015);
                    }
                }
            }
            smooth_mesh
        };
        mesh
    } else {
        eprintln!(
            "dzog-gen unfold: preserving input observed leaf `evidence/mesh` + repeating its motor module as inferred copies"
        );
        rheo_bundle::read_section(&bundle_bytes, "evidence/mesh")
            .ok()
            .and_then(|raw| parse_dmesh_leaf(&raw))
            .unwrap_or_else(|| surface_field_mesh_fallback(&views, &depths, &frame))
    };
    let base_tris = base_mesh.indices.len();
    let mut tiled_mesh = base_mesh.clone();
    let axis_v = views
        .first()
        .map(|v| [v.yaw.sin(), 0.0, v.yaw.cos()])
        .unwrap_or([0.0, 0.0, 1.0]);
    let start = views
        .first()
        .map(|v| [v.position[0], v.position[2]])
        .unwrap_or([0.0, 0.0]);
    if generator.leaf_copy == Some(true) {
        if let Some(atlas) = field_texture.as_ref() {
        let added = append_periodic_inferred_copy(
            &mut tiled_mesh,
            &base_mesh,
            &seed,
            axis_v,
            start,
            atlas,
            1_400_000,
        );
        if added > 0 {
            eprintln!(
                "dzog-gen unfold: inferred motor-tiled leaf copy {} tris -> total {} tris (field-swatch recolored)",
                added, tiled_mesh.indices.len()
            );
        }
        }
    }
    let dmesh = tiled_mesh.to_dmesh4();
    let tris = tiled_mesh.indices.len();
    eprintln!(
        "dzog-gen unfold: DMESH4 carrier {} verts, {} tris ({} observed base + {} periodic copy; {:.1} MB, {:.1}s)",
        tiled_mesh.positions.len(),
        tris,
        base_tris,
        tris.saturating_sub(base_tris),
        dmesh.len() as f64 / 1.0e6,
        t0.elapsed().as_secs_f64()
    );
    let replacement_dmesh: Option<(Vec<u8>, usize)> = Some((dmesh, tris));

    // Keep one tiny 1 cm anchor panel at room.min so FieldComplex initializes,
    // letting observed rays hit `evidence/mesh` and rays outside the observed
    // envelope trace the unfolded `HolonComplex` (`Inferred` provenance).
    // Scene bounds match the unfolded window, which covers both the metric
    // seed bounds and the observed camera envelope.
    let lo = [
        bound_min[0] - margin,
        bound_min[1] - 1.0,
        bound_min[2] - margin,
    ];
    let hi = [
        options.origin.unwrap_or(lo)[0] + options.dims[0] as f32 * options.cell,
        bound_max[1] + 1.0,
        options.origin.unwrap_or(lo)[2] + options.dims[2] as f32 * options.cell,
    ];
    let anchor = serde_json::json!({
        "min": [lo[0] + 0.01, lo[1] + 0.01, lo[2] + 0.01],
        "max": [lo[0] + 0.02, lo[1] + 0.02, lo[2] + 0.02],
        "albedo": [0.3, 0.25, 0.2],
        "accent": [0.3, 0.25, 0.2],
        "emission": 0.0,
        "pattern": 2,
        "form": 0,
        "form_scale": 1.0,
        "form_depth": 0.0,
        "form_anisotropy": 0.0,
        "metallic": 0.0,
        "roughness": 0.85,
        "transmission": 0.0,
        "ior": 1.0,
        "optical_density": 0.0,
        "absorption": [0.0, 0.0, 0.0],
        "sample": null,
        "style_provenance": "inferred",
        "sample_provenance": "fitted-albedo-page",
    });

    if let Some(obj) = scene.as_object_mut() {
        obj.insert("panels".into(), serde_json::Value::Array(vec![anchor]));
        obj.insert("capsules".into(), serde_json::Value::Array(Vec::new()));
        obj.insert("apertures".into(), serde_json::Value::Array(Vec::new()));
        obj.insert("portals".into(), serde_json::Value::Array(Vec::new()));
        obj.insert("sectors".into(), serde_json::Value::Array(Vec::new()));
        obj.insert("lights".into(), serde_json::Value::Array(Vec::new()));
        obj.insert("room".into(), serde_json::json!({ "min": lo, "max": hi }));
        let measured_open_sky = rheo_dzog::unfoldment::measured_open_sky_share(&seed);
        let open_sky = measured_open_sky.unwrap_or(1.0);
        eprintln!(
            "dzog-gen unfold: measured open-sky share {:.3} ({})",
            open_sky,
            if measured_open_sky.is_some() {
                "observed region detail"
            } else {
                "legacy no observed detail"
            }
        );
        // Measured open-sky evidence owns whether a display sky exists; a
        // closed interior keeps a zero-radiance boundary (no invented daylight).
        obj.insert("sky".into(), unfolded_sky_json(&seed, measured_open_sky));
        if let Some(opts) = obj.get_mut("options").and_then(|v| v.as_object_mut()) {
            opts.insert("no_shell".into(), serde_json::json!(true));
            opts.insert("textures".into(), serde_json::json!(true));
        }
    }

    // 4. Pack updated scene + implicate seed + unfolded holon pack (and
    // optional replacement DMESH4).
    let _ = texels;
    let tmp_dir = std::env::temp_dir().join(format!("dzog_unfold_{}", std::process::id()));
    std::fs::create_dir_all(&tmp_dir).map_err(|e| e.to_string())?;
    let scene_path = tmp_dir.join("scene.json");
    let assessment_path = tmp_dir.join("observed_assessment.json");
    let mesh_path = tmp_dir.join("forms.dmesh4");
    let seed_path = tmp_dir.join("implicate.seed");
    let holon_path = tmp_dir.join("brick.holn");
    let texture_path = tmp_dir.join("field_texture.png");
    let materials_path = tmp_dir.join("field_materials.json");
    std::fs::write(&scene_path, serde_json::to_vec(&scene).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    if let Some((ref dmesh, _)) = replacement_dmesh {
        std::fs::write(&mesh_path, dmesh).map_err(|e| e.to_string())?;
    }
    std::fs::write(&seed_path, seed.encode()?).map_err(|e| e.to_string())?;
    std::fs::write(
        &assessment_path,
        rheo_dzog::capture::encode_assessment(&capture_model)?,
    )
    .map_err(|e| e.to_string())?;
    std::fs::write(&holon_path, brick.complex.pack().to_bytes()).map_err(|e| e.to_string())?;

    let input_has_config = dzog_play::config::load_bundle_config(input)
        .ok()
        .flatten()
        .is_some();
    std::fs::copy(input, output).map_err(|e| format!("copy {}: {e}", output.display()))?;
    let repo = repo_root()?;
    let mut sections: Vec<(&PathBuf, &str)> = vec![
        (&scene_path, "scene"),
        (&seed_path, "implicate"),
        (&holon_path, "holon"),
        (&assessment_path, "observed/assessment"),
    ];
    if replacement_dmesh.is_some() {
        sections.push((&mesh_path, "evidence/mesh"));
    }
    let field_texture_sections = if let Some(field) = field_texture.as_ref() {
        image::save_buffer(
            &texture_path,
            &field.rgba,
            field.width as u32,
            field.height as u32,
            image::ColorType::Rgba8,
        )
        .map_err(|e| e.to_string())?;
        let meta = serde_json::to_string(&field.metadata).map_err(|e| e.to_string())?;
        std::fs::write(&materials_path, meta).map_err(|e| e.to_string())?;
        let retained = field.material_tiles.iter().filter(|tile| tile.is_some()).count();
        let dropped = field
            .material_tiles
            .iter()
            .filter(|tile| tile.is_none())
            .count();
        eprintln!(
            "dzog-gen unfold: per-material field atlas baked ({}x{} RGBA, {} tiles, {} dropped, thresholds {:.2}/{:.2})",
            field.width,
            field.height,
            retained,
            dropped,
            field.thresholds[0],
            field.thresholds[1]
        );
        true
    } else {
        false
    };
    if field_texture_sections {
        sections.push((&texture_path, "field_texture"));
        sections.push((&materials_path, "field_materials"));
    }
    for (path, name) in sections {
        run_logged(
            "python3",
            &[
                repo.join("scripts/pack_section.py").to_string_lossy().into_owned(),
                path.to_string_lossy().into_owned(),
                name.into(),
                output.to_string_lossy().into_owned(),
                output.to_string_lossy().into_owned(),
            ],
            &repo,
        )?;
    }
    if observed_only {
        let mut config = dzog_play::config::load_bundle_config(output)
            .ok()
            .flatten()
            .unwrap_or_else(dzog_play::config::default_bundle_config);
        config.generator.observed_only = Some(true);
        pack_typed_config_section(output, &config)?;
    } else if !input_has_config {
        pack_typed_config_section(output, &dzog_play::config::default_bundle_config())?;
    }
    let _ = std::fs::remove_dir_all(&tmp_dir);
    println!(
        "dzog-gen unfold: wrote {} ({} regions, {} FormSpec planes, {:.1}s)",
        output.display(),
        brick.complex.len(),
        brick.forms.len(),
        t0.elapsed().as_secs_f64()
    );
    Ok(())
}

/// Parse a `DMESH3` / `DMESH4` section back into a `SeedMesh` so its motor
/// copies can be appended with inferred provenance.
fn parse_dmesh_leaf(raw: &[u8]) -> Option<rheo_dzog::unfoldment::SeedMesh> {
    if raw.len() < 14 || (&raw[0..6] != b"DMESH3" && &raw[0..6] != b"DMESH4") {
        return None;
    }
    let vcount = u32::from_le_bytes(raw[6..10].try_into().ok()?) as usize;
    let tcount = u32::from_le_bytes(raw[10..14].try_into().ok()?) as usize;
    let vbytes = vcount * 36;
    let ibytes = tcount * 12;
    let flag_bytes = if &raw[0..6] == b"DMESH4" { tcount } else { 0 };
    if raw.len() < 14 + vbytes + ibytes + flag_bytes {
        return None;
    }
    let fv = |o: usize, k: usize| -> f32 {
        f32::from_le_bytes(raw[o + 4 * k..o + 4 * k + 4].try_into().unwrap())
    };
    let mut mesh = rheo_dzog::unfoldment::SeedMesh::default();
    mesh.positions.reserve(vcount);
    mesh.colors.reserve(vcount);
    mesh.normals.reserve(vcount);
    for i in 0..vcount {
        let o = 14 + i * 36;
        mesh.positions.push([fv(o, 0), fv(o, 1), fv(o, 2)]);
        mesh.colors.push([fv(o, 3), fv(o, 4), fv(o, 5)]);
        mesh.normals.push([fv(o, 6), fv(o, 7), fv(o, 8)]);
    }
    let ibase = 14 + vbytes;
    for i in 0..tcount {
        let o = ibase + i * 12;
        let a = u32::from_le_bytes(raw[o..o + 4].try_into().ok()?);
        let b = u32::from_le_bytes(raw[o + 4..o + 8].try_into().ok()?);
        let c = u32::from_le_bytes(raw[o + 8..o + 12].try_into().ok()?);
        mesh.indices.push([a, b, c]);
        mesh.inferred.push(
            if flag_bytes > 0 {
                raw[ibase + ibytes + i]
            } else {
                0
            },
        );
    }
    Some(mesh)
}

fn surface_field_mesh_fallback(
    views: &[dzog_seed::evidence::ObservedView],
    depths: &std::collections::BTreeMap<String, dzog_seed::evidence::DepthView>,
    frame: &rheo_dzog::frame::FrameVersor,
) -> rheo_dzog::unfoldment::SeedMesh {
    let cf_options = dzog_seed::contact_field::ContactFieldOptions {
        voxel: 0.25 / 4.0,
        min_depth: 0.3,
        max_depth: 20.0,
        truncate_voxels: 8.0,
        accept_masked_depth: false,
        ..dzog_seed::contact_field::ContactFieldOptions::default()
    };
    let field = dzog_seed::contact_field::ContactField::fuse(views, depths, &cf_options);
    let mut mesh = field.surface_mesh();
    let observed = dzog_seed::page::bake_world_pages_mask(&mut mesh, views, depths, frame, 1.0, 1);
    dzog_seed::page::diffuse_unobserved_colors(&mut mesh, &observed, 24);
    mesh
}

/// One generated per-material field atlas plus its explicit structured
/// material->tile metadata. The layout is deterministic: retained seed
/// material `m` owns tile `m` in a row-major 16x16 grid.
#[derive(Clone, Debug)]
struct MaterialFieldAtlas {
    rgba: Vec<u8>,
    width: usize,
    height: usize,
    columns: usize,
    rows: usize,
    tile_size: usize,
    thresholds: [f32; 2],
    /// Seed material index -> field atlas tile. `None` is an explicit dropped
    /// entry beyond the bounded atlas capacity.
    material_tiles: Vec<Option<u32>>,
    metadata: serde_json::Value,
}

const FIELD_TARGET_LUMA: f32 = 0.42;
const FIELD_PATCH_HALF: f32 = 0.30;
const MAX_FIELD_ATOMS_PER_MATERIAL: usize = 2;
const MAX_FIELD_VIEWS_PER_ATOM: usize = 4;

struct FieldViewProjector<'a> {
    view: &'a dzog_seed::evidence::ObservedView,
    forward: [f32; 3],
    right: [f32; 3],
    up: [f32; 3],
    inv_z_x: f32,
    inv_z_y: f32,
    depth: Option<&'a dzog_seed::evidence::DepthView>,
    border: [u8; 3],
}

impl<'a> FieldViewProjector<'a> {
    fn project(&self, p: [f32; 3]) -> Option<[f32; 3]> {
        let delta = [
            p[0] - self.view.position[0],
            p[1] - self.view.position[1],
            p[2] - self.view.position[2],
        ];
        let z = delta[0] * self.forward[0]
            + delta[1] * self.forward[1]
            + delta[2] * self.forward[2];
        if z <= 1.0e-3 || !z.is_finite() {
            return None;
        }
        let sx = (delta[0] * self.right[0]
            + delta[1] * self.right[1]
            + delta[2] * self.right[2])
            / (z * self.inv_z_x);
        let sy = (delta[0] * self.up[0] + delta[1] * self.up[1] + delta[2] * self.up[2])
            / (z * self.inv_z_y);
        let px = (sx * 0.5 + 0.5) * self.view.width as f32;
        let py = (0.5 - sy * 0.5) * self.view.height as f32;
        if px < 0.0
            || py < 0.0
            || px >= self.view.width as f32
            || py >= self.view.height as f32
        {
            return None;
        }
        Some([px, py, z])
    }
}

/// Append one forward motor-period copy of the observed leaf mesh, labelled
/// inferred and recolored from the per-material field atlas (nearest seed
/// material p-set, never from observed pages). Returns appended triangles.
fn append_periodic_inferred_copy(
    out: &mut rheo_dzog::unfoldment::SeedMesh,
    base: &rheo_dzog::unfoldment::SeedMesh,
    seed: &rheo_dzog::implicate::ImplicateSeed,
    axis_v: [f32; 3],
    start: [f32; 2],
    atlas: &MaterialFieldAtlas,
    max_tris: usize,
) -> usize {
    if base.positions.is_empty() || base.indices.is_empty() || seed.materials.is_empty() {
        return 0;
    }
    let budget = max_tris.saturating_sub(out.indices.len());
    if base.indices.len() > budget {
        return 0;
    }
    let mut v_min = f32::INFINITY;
    let mut v_max = f32::NEG_INFINITY;
    for p in &base.positions {
        let v = (p[0] - start[0]) * axis_v[0] + (p[2] - start[1]) * axis_v[2];
        v_min = v_min.min(v);
        v_max = v_max.max(v);
    }
    let period = (v_max - v_min).max(2.0);
    let shift = [axis_v[0] * period, 0.0, axis_v[2] * period];
    let offset = out.positions.len() as u32;
    let frac = |x: f32| -> f32 { x - x.floor() };
    for (index, p) in base.positions.iter().enumerate() {
        let wp = [p[0] + shift[0], p[1] + shift[1], p[2] + shift[2]];
        let n = base.normals.get(index).copied().unwrap_or([0.0, 1.0, 0.0]);
        let source_color = base
            .colors
            .get(index)
            .copied()
            .unwrap_or([0.35, 0.3, 0.25]);
        let material = seed
            .materials
            .iter()
            .enumerate()
            .min_by(|(ia, a), (ib, b)| {
                let da = (source_color[0] - a.albedo[0]).powi(2)
                    + (source_color[1] - a.albedo[1]).powi(2)
                    + (source_color[2] - a.albedo[2]).powi(2);
                let db = (source_color[0] - b.albedo[0]).powi(2)
                    + (source_color[1] - b.albedo[1]).powi(2)
                    + (source_color[2] - b.albedo[2]).powi(2);
                da.total_cmp(&db).then_with(|| ia.cmp(ib))
            })
            .map(|(index, _)| index)
            .unwrap_or(0);
        let tile = atlas
            .material_tiles
            .get(material)
            .copied()
            .flatten()
            .unwrap_or(0) as usize;
        let tile_col = tile % atlas.columns;
        let tile_row = (tile / atlas.columns).min(atlas.rows.saturating_sub(1));
        let wc = if n[0].abs() > n[2].abs() { wp[2] } else { wp[0] };
        let (u, v) = if n[1].abs() > 0.5 {
            (wp[0], wp[2])
        } else {
            (wc, wp[1])
        };
        let sx = (frac(u * 1.8) * 128.0)
            .floor()
            .clamp(0.0, atlas.tile_size.saturating_sub(1) as f32)
            as usize;
        let sy = (frac(v * 1.8) * 128.0)
            .floor()
            .clamp(0.0, atlas.tile_size.saturating_sub(1) as f32)
            as usize;
        let px = ((tile_row * atlas.tile_size + sy) * atlas.width
            + tile_col * atlas.tile_size
            + sx)
            * 4;
        let color = if px + 3 < atlas.rgba.len() {
            [
                atlas.rgba[px] as f32 / 255.0,
                atlas.rgba[px + 1] as f32 / 255.0,
                atlas.rgba[px + 2] as f32 / 255.0,
            ]
        } else {
            [0.35, 0.3, 0.25]
        };
        out.positions.push(wp);
        out.normals.push(n);
        out.colors.push(color);
    }
    let mut added = 0usize;
    for (index, tri) in base.indices.iter().enumerate() {
        if let Some(&flag) = base.inferred.get(index) {
            // Copy only observed leaf triangles as inferred extension.
            if flag != 0 {
                continue;
            }
        }
        out.indices.push([
            tri[0] + offset,
            tri[1] + offset,
            tri[2] + offset,
        ]);
        out.inferred.push(1);
        added += 1;
    }
    added
}

/// Sample a de-lit monochrome reflectance tile for every seed material from
/// the observed views through that material's own observed plane atoms. No
/// role or luma buckets: each retained material owns tile `material_index` in
/// a deterministic 16x16 field atlas, and the structured metadata records the
/// full material->tile map plus every dropped/overflow entry explicitly.
fn build_material_tiles(
    seed: &rheo_dzog::implicate::ImplicateSeed,
    world: Option<&rheo_dzog::observed_world::ObservedWorld>,
    binding: Option<&rheo_dzog::observed_world::ObservedWorldBinding>,
    views: &[dzog_seed::evidence::ObservedView],
    depths: &std::collections::BTreeMap<String, dzog_seed::evidence::DepthView>,
    _frame: &rheo_dzog::frame::FrameVersor,
) -> Option<MaterialFieldAtlas> {
    use dzog_seed::evidence::{ObservedView, alpha_observed_at};
    use rheo_dzog_render::room::{
        FIELD_ATLAS_COLUMNS, FIELD_ATLAS_ROWS, FIELD_ATLAS_SIZE, FIELD_ATLAS_SLOTS,
        FIELD_TILE_SIZE,
    };
    if views.is_empty() || seed.materials.is_empty() {
        return None;
    }
    const TILE: usize = FIELD_TILE_SIZE;
    const COLS: usize = FIELD_ATLAS_COLUMNS;
    const ROWS: usize = FIELD_ATLAS_ROWS;
    const CAP: usize = FIELD_ATLAS_SLOTS;
    const WIDTH: usize = FIELD_ATLAS_SIZE;
    const HEIGHT: usize = FIELD_ATLAS_SIZE;

    let cross = |a: [f32; 3], b: [f32; 3]| {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    };
    let normalize = |v: [f32; 3]| -> [f32; 3] {
        let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2])
            .sqrt()
            .max(1.0e-5);
        [v[0] / len, v[1] / len, v[2] / len]
    };
    let luma = |c: [f32; 3]| 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];

    let border_colors: Vec<[u8; 3]> = views
        .iter()
        .map(|view| {
            let w = view.width as usize;
            let h = view.height as usize;
            if w < 8 || h < 8 || view.rgb.len() != w * h {
                return [0, 0, 0];
            }
            let mut channels: [Vec<u8>; 3] = [Vec::new(), Vec::new(), Vec::new()];
            for y in 0..h {
                for x in 0..w {
                    if x < 2 || y < 2 || x + 2 >= w || y + 2 >= h {
                        let rgb = view.rgb[y * w + x];
                        for c in 0..3 {
                            channels[c].push(rgb[c]);
                        }
                    }
                }
            }
            let median = |values: &mut Vec<u8>| -> u8 {
                values.sort_unstable();
                values[values.len() / 2]
            };
            [
                median(&mut channels[0]),
                median(&mut channels[1]),
                median(&mut channels[2]),
            ]
        })
        .collect();
    let projectors: Vec<FieldViewProjector> = views
        .iter()
        .enumerate()
        .filter_map(|(index, view)| {
            let width = view.width as usize;
            let height = view.height as usize;
            if width == 0 || height == 0 || view.rgb.len() != width * height {
                return None;
            }
            let (forward, right, up) = dzog_seed::evidence::camera_basis(view);
            let tan_half = (0.5 * view.fov_deg.to_radians()).tan().abs().max(1.0e-6);
            let aspect = view.width as f32 / view.height.max(1) as f32;
            Some(FieldViewProjector {
                view,
                forward,
                right,
                up,
                inv_z_x: tan_half * aspect,
                inv_z_y: tan_half,
                depth: depths.get(&view.name),
                border: border_colors.get(index).copied().unwrap_or([0, 0, 0]),
            })
        })
        .collect();

    let material_count = seed.materials.len();
    let retained = material_count.min(CAP);
    let mut material_tiles: Vec<Option<u32>> = vec![None; material_count];
    let mut entries: Vec<serde_json::Value> = Vec::with_capacity(retained);
    let mut dropped_entries: Vec<serde_json::Value> = Vec::new();
    let mut out = vec![0u8; WIDTH * HEIGHT * 4];

    let mut world_index_for_seed: Vec<Option<usize>> = vec![None; material_count];
    if let (Some(world), Some(binding)) = (world, binding) {
        for (world_index, &seed_index) in binding.material_map.iter().enumerate() {
            let seed_index = seed_index as usize;
            if seed_index < material_count
                && world_index < world.materials.len()
                && world_index_for_seed[seed_index].is_none()
            {
                world_index_for_seed[seed_index] = Some(world_index);
            }
        }
    }

    let mut atoms_by_material: Vec<Vec<usize>> = vec![Vec::new(); retained];
    for (atom_index, atom) in seed.atoms.iter().enumerate() {
        let material = atom.material as usize;
        if atom.scale == 0
            && atom.observations > 0
            && material < retained
            && !atom.plane.is_free_space()
        {
            atoms_by_material[material].push(atom_index);
        }
    }
    for group in &mut atoms_by_material {
        group.sort_by(|&a, &b| {
            let left = &seed.atoms[a];
            let right = &seed.atoms[b];
            right
                .observations
                .cmp(&left.observations)
                .then_with(|| left.residual.total_cmp(&right.residual))
                .then_with(|| left.position[0].total_cmp(&right.position[0]))
                .then_with(|| left.position[1].total_cmp(&right.position[1]))
                .then_with(|| left.position[2].total_cmp(&right.position[2]))
                .then_with(|| a.cmp(&b))
        });
        group.truncate(MAX_FIELD_ATOMS_PER_MATERIAL);
    }

    for material_index in 0..retained {
        let material = seed.materials[material_index];
        let tile = material_index as u32;
        material_tiles[material_index] = Some(tile);
        let mut sum = vec![0.0f32; TILE * TILE * 3];
        let mut weight = vec![0.0f32; TILE * TILE];
        let mut sampled_pixels = 0usize;
        let mut sampled_weight = 0.0f32;
        let atom_indices = &atoms_by_material[material_index];
        for &atom_index in atom_indices {
            let atom = &seed.atoms[atom_index];
            let normal = normalize(atom.plane.normal);
            if !normal.iter().all(|v| v.is_finite()) {
                continue;
            }
            let reference = if normal[1].abs() > 0.9 {
                [1.0, 0.0, 0.0]
            } else {
                [0.0, 1.0, 0.0]
            };
            let tu = normalize(cross(normal, reference));
            let tv = normalize(cross(normal, tu));
            let mut scored: Vec<(f32, f32, usize)> = Vec::new();
            for (view_index, projector) in projectors.iter().enumerate() {
                let Some(depth) = projector.depth else {
                    continue;
                };
                if depth.width == 0
                    || depth.height == 0
                    || depth.depth.len() < depth.width as usize * depth.height as usize
                {
                    continue;
                }
                let to_atom = normalize([
                    atom.position[0] - projector.view.position[0],
                    atom.position[1] - projector.view.position[1],
                    atom.position[2] - projector.view.position[2],
                ]);
                let facing = (normal[0] * to_atom[0]
                    + normal[1] * to_atom[1]
                    + normal[2] * to_atom[2])
                    .abs();
                if facing < 0.25 {
                    continue;
                }
                let fwd_dot = projector.forward[0] * to_atom[0]
                    + projector.forward[1] * to_atom[1]
                    + projector.forward[2] * to_atom[2];
                if fwd_dot.abs() < 0.20 {
                    continue;
                }
                let z_atom = ((atom.position[0] - projector.view.position[0])
                    * projector.forward[0]
                    + (atom.position[1] - projector.view.position[1]) * projector.forward[1]
                    + (atom.position[2] - projector.view.position[2]) * projector.forward[2])
                    .abs()
                    .max(0.25);
                let score = facing * facing / (1.0 + 0.15 * z_atom);
                if score.is_finite() {
                    scored.push((score, facing, view_index));
                }
            }
            scored.sort_by(|a, b| {
                b.0.total_cmp(&a.0)
                    .then_with(|| a.2.cmp(&b.2))
                    .then_with(|| a.1.total_cmp(&b.1))
            });
            scored.truncate(MAX_FIELD_VIEWS_PER_ATOM);
            for (_, facing, view_index) in scored {
                let projector = &projectors[view_index];
                let Some(depth) = projector.depth else {
                    continue;
                };
                let view: &ObservedView = projector.view;
                for y in 0..TILE {
                    let sv = (y as f32 + 0.5) / TILE as f32 * 2.0 - 1.0;
                    let base = [
                        atom.position[0] + tv[0] * sv * FIELD_PATCH_HALF,
                        atom.position[1] + tv[1] * sv * FIELD_PATCH_HALF,
                        atom.position[2] + tv[2] * sv * FIELD_PATCH_HALF,
                    ];
                    for x in 0..TILE {
                        let su = (x as f32 + 0.5) / TILE as f32 * 2.0 - 1.0;
                        let p = [
                            base[0] + tu[0] * su * FIELD_PATCH_HALF,
                            base[1] + tu[1] * su * FIELD_PATCH_HALF,
                            base[2] + tu[2] * su * FIELD_PATCH_HALF,
                        ];
                        let Some([px, py, z]) = projector.project(p) else {
                            continue;
                        };
                        if z <= 0.25 || !alpha_observed_at(view, px, py) {
                            continue;
                        }
                        let du = ((px / view.width as f32) * depth.width as f32)
                            .floor()
                            .clamp(0.0, depth.width as f32 - 1.0)
                            as u32;
                        let dv = ((py / view.height as f32) * depth.height as f32)
                            .floor()
                            .clamp(0.0, depth.height as f32 - 1.0)
                            as u32;
                        let d = depth.at(du as usize, dv as usize);
                        if !(d.is_finite() && (d - z).abs() <= 0.12 + 0.04 * z) {
                            continue;
                        }
                        let sx = (px as usize).min(view.width as usize - 1);
                        let sy = (py as usize).min(view.height as usize - 1);
                        let rgb = view.rgb[sy * view.width as usize + sx];
                        let border_distance = (0..3)
                            .map(|c| rgb[c].abs_diff(projector.border[c]))
                            .max()
                            .unwrap_or(0);
                        if rgb.iter().all(|c| *c < 10) || border_distance <= 18 {
                            continue;
                        }
                        let w = facing * facing / (1.0 + 0.15 * z);
                        let index = y * TILE + x;
                        for c in 0..3 {
                            sum[index * 3 + c] += rgb[c] as f32 / 255.0 * w;
                        }
                        weight[index] += w;
                    }
                }
            }
        }
        let mut sampled = vec![false; TILE * TILE];
        let mut tile_rgb = vec![[0.0f32; 3]; TILE * TILE];
        let mut mean_sum = [0.0f32; 3];
        for i in 0..TILE * TILE {
            if weight[i] > 1.0e-4 {
                let inv = 1.0 / weight[i];
                let c = [sum[i * 3] * inv, sum[i * 3 + 1] * inv, sum[i * 3 + 2] * inv];
                tile_rgb[i] = c;
                sampled[i] = true;
                sampled_pixels += 1;
                for k in 0..3 {
                    mean_sum[k] += c[k] * weight[i];
                }
                sampled_weight += weight[i];
            }
        }
        let (mean, source) = if sampled_weight > 1.0e-4 {
            let raw_mean = [
                mean_sum[0] / sampled_weight,
                mean_sum[1] / sampled_weight,
                mean_sum[2] / sampled_weight,
            ];
            let mean_luma = luma(raw_mean).max(0.04);
            let gain = FIELD_TARGET_LUMA / mean_luma;
            let mut mean = [0.0f32; 3];
            for k in 0..3 {
                mean[k] = (raw_mean[k] * gain).clamp(0.0, 1.0);
            }
            for i in 0..TILE * TILE {
                if sampled[i] {
                    for k in 0..3 {
                        tile_rgb[i][k] = (tile_rgb[i][k] * gain).clamp(0.0, 1.0);
                    }
                } else {
                    tile_rgb[i] = mean;
                }
            }
            (mean, "observed_plane_samples")
        } else {
            let mean = [FIELD_TARGET_LUMA; 3];
            for pixel in &mut tile_rgb {
                *pixel = mean;
            }
            (mean, "material_pset_fallback")
        };
        let tile_x0 = (tile as usize % COLS) * TILE;
        let tile_y0 = ((tile as usize / COLS).min(ROWS - 1)) * TILE;
        for y in 0..TILE {
            for x in 0..TILE {
                let edge = x.min(TILE - 1 - x).min(y).min(TILE - 1 - y) as f32;
                let blend = (edge / 10.0).clamp(0.0, 1.0);
                let mut c = tile_rgb[y * TILE + x];
                for k in 0..3 {
                    c[k] = mean[k] * (1.0 - blend) + c[k] * blend;
                }
                let value = luma(c).clamp(0.10, 0.90);
                let byte = (value * 255.0).round() as u8;
                let dst = ((tile_y0 + y) * WIDTH + tile_x0 + x) * 4;
                out[dst] = byte;
                out[dst + 1] = byte;
                out[dst + 2] = byte;
                out[dst + 3] = 255;
            }
        }
        let observed_material = world_index_for_seed[material_index]
            .and_then(|index| world.and_then(|world| world.materials.get(index)));
        let observed_pset = observed_material
            .and_then(|material| material.appearance.as_ref())
            .map(|appearance| {
                serde_json::json!({
                    "metallic": appearance.metallic,
                    "emission": appearance.emission,
                    "coverage": appearance.coverage,
                    "confidence": appearance.confidence,
                    "spatial_form": {
                        "band_energy": appearance.spatial_form.band_energy,
                        "orientation_anisotropy": appearance.spatial_form.orientation_anisotropy,
                        "edge_density": appearance.spatial_form.edge_density,
                        "contrast": appearance.spatial_form.contrast,
                        "periodicity_scale": appearance.spatial_form.periodicity_scale,
                        "component_size_mean": appearance.spatial_form.component_size_mean,
                        "relief": appearance.spatial_form.relief,
                        "roughness": appearance.spatial_form.roughness,
                    },
                    "order": appearance.order,
                })
            });
        entries.push(serde_json::json!({
            "material": material_index,
            "tile": tile,
            "source": source,
            "sampled_weight": sampled_weight,
            "coverage": sampled_pixels as f32 / (TILE * TILE) as f32,
            "atoms": atom_indices.len(),
            "albedo": material.albedo,
            "roughness": material.roughness,
            "form": material.form,
            "weight": material.weight,
            "observed_material": world_index_for_seed[material_index],
            "observed_pset": observed_pset,
        }));
    }
    for material_index in retained..material_count {
        dropped_entries.push(serde_json::json!({
            "material": material_index,
            "tile": null,
            "reason": "field_atlas_capacity_exceeded",
        }));
    }
    let dropped = dropped_entries.len();
    let thresholds = [0.20f32, 0.36f32];
    let metadata = serde_json::json!({
        "schema": "rheo-field-materials/1",
        "legacy": false,
        "layout": {
            "tile_size": TILE,
            "columns": COLS,
            "rows": ROWS,
            "width": WIDTH,
            "height": HEIGHT,
            "order": "row_major_material_index",
        },
        "requested": material_count,
        "retained": retained,
        "capacity": CAP,
        "overflow": {
            "requested": material_count,
            "capacity": CAP,
            "retained": retained,
            "dropped": dropped,
        },
        "materials": entries,
        "dropped": dropped_entries,
        "material_tile_map": material_tiles,
    });
    Some(MaterialFieldAtlas {
        rgba: out,
        width: WIDTH,
        height: HEIGHT,
        columns: COLS,
        rows: ROWS,
        tile_size: TILE,
        thresholds,
        material_tiles,
        metadata,
    })
}

/// Observe the full source video's ordered room set at 1 fps. The section is
/// written into every video->world bundle and consumed by `--unfold-scene` and
/// `dzog-play` so the infinite continuation repeats the observed level motif.
fn video_duration_seconds(video: &Path) -> Option<f64> {
    let output = Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-show_entries",
            "format=duration",
            "-of",
            "default=nw=1:nk=1",
            &video.to_string_lossy(),
        ])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    String::from_utf8_lossy(&output.stdout)
        .trim()
        .parse::<f64>()
        .ok()
        .filter(|value| value.is_finite() && *value > 0.0)
}

/// Structured world/seed diagnostic report. Reads one bundle (`implicate` +
/// `observed/world`) or a raw observed-world JSON file and prints JSON or a
/// concise summary; the same report is the gate input. Legacy room records
/// appear only as the diagnostic `project_room_set` projection.
fn world_report_cli(args: &[String]) -> Result<(), String> {
    let mut path: Option<PathBuf> = None;
    let mut json = false;
    let mut out: Option<PathBuf> = None;
    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--json" => {
                json = true;
                i += 1;
            }
            "--out" => {
                out = args.get(i + 1).map(PathBuf::from);
                if out.is_none() {
                    return Err("usage: dzog-gen world report <bundle.lvl|world.json> [--json] [--out FILE]".into());
                }
                i += 2;
            }
            other if !other.starts_with('-') && path.is_none() => {
                path = Some(PathBuf::from(other));
                i += 1;
            }
            other => return Err(format!("world report: unknown option {other}")),
        }
    }
    let path = path.ok_or(
        "usage: dzog-gen world report <bundle.lvl|world.json> [--json] [--out FILE]",
    )?;
    let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let is_world_file = bytes.first().is_some_and(|b| *b == b'{')
        && [
            rheo_dzog::observed_world::OBSERVED_WORLD_SCHEMA,
            rheo_dzog::observed_world::OBSERVED_WORLD_LEGACY_SCHEMA,
        ]
        .iter()
        .any(|schema| {
            bytes
                .windows(schema.len())
                .any(|w| w == schema.as_bytes())
        });
    let seed = if is_world_file {
        None
    } else {
        match rheo_bundle::read_section(&bytes, "implicate") {
            Ok(section) => Some(rheo_dzog::implicate::ImplicateSeed::decode(&section)?),
            // A fresh observed bundle (before seed build/unfold) has no
            // implicate section yet; its observed-world contract is still a
            // complete reportable observation.
            Err(_) => None,
        }
    };
    let world = if is_world_file {
        Some(rheo_dzog::observed_world::ObservedWorld::decode(&bytes)?)
    } else {
        rheo_bundle::read_section(&bytes, rheo_dzog::observed_world::OBSERVED_WORLD_SECTION)
            .ok()
            .and_then(|section| rheo_dzog::observed_world::ObservedWorld::decode(&section).ok())
    };
    let rooms = world
        .as_ref()
        .and_then(|world| world.project_room_set().ok());
    let report = rheo_dzog::world_report::build_world_report_with_observed_world(
        seed.as_ref(),
        rooms.as_ref(),
        world.as_ref(),
        Some(path.display().to_string()),
    );
    let text = serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?;
    if let Some(out) = out.as_ref() {
        if let Some(parent) = out.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        std::fs::write(out, &text).map_err(|e| format!("{}: {e}", out.display()))?;
    }
    if json {
        println!("{text}");
    } else {
        println!("world report: {}", path.display());
        if let Some(seed) = &report.seed {
            println!(
                "  seed: {} rooms, {} materials, {} features, {} atoms, {} motors",
                seed.rooms, seed.materials, seed.features, seed.atoms, seed.motors
            );
        }
        if let Some(biome) = &report.biome {
            println!(
                "  biome: {} regions, {} contacts, {} motors; entropy {:.2} bits, effective themes {:.2}, dominant {:.2}",
                biome.region_count,
                biome.contact_count,
                biome.motor_count,
                biome.theme_entropy_bits,
                biome.effective_themes,
                biome.dominant_theme_weight
            );
            let forms: Vec<String> = biome
                .form_weights
                .iter()
                .map(|(name, weight)| format!("{name} {:.0}%", weight * 100.0))
                .collect();
            println!("  forms: {}", forms.join(", "));
        }
        if let Some(observed) = &report.observed_rooms {
            println!(
                "  observed rooms: {} themes, {} materials, {} features; entropy {:.2} bits, dominant {:.2}",
                observed.rooms,
                observed.materials,
                observed.features,
                observed.room_entropy_bits,
                observed.dominant_room_weight
            );
        }
        if let Some(observed) = &report.observed_world {
            println!(
                "  observed world: {} regions, {} materials (merged {} of {}, budget {}), {} features, {} contacts; frames {} valid / {} unknown ({:.2}); entropy {:.2} bits, dominant {:.2}",
                observed.regions.len(),
                observed.material_count,
                observed.merge.merged,
                observed.merge.requested,
                observed.merge.budget,
                observed.features,
                observed.contacts,
                observed.valid_frames,
                observed.unknown_frames,
                observed.unknown_fraction,
                observed.region_entropy_bits,
                observed.dominant_region_weight
            );
        }
        if report.warnings.is_empty() {
            println!("  warnings: none");
        } else {
            for warning in &report.warnings {
                println!("  warning: {warning}");
            }
        }
    }
    Ok(())
}

fn holomovement_gate_cli(args: &[String]) -> Result<(), String> {
    if args.len() != 2 || args.iter().any(|arg| arg.starts_with('-')) {
        return Err("usage: dzog-gen holomovement-gate <world.json|bundle.lvl> <out.json>".into());
    }
    let bytes = std::fs::read(&args[0]).map_err(|e| format!("{}: {e}", args[0]))?;
    let world_bytes = if bytes.first().is_some_and(|byte| *byte == b'{') {
        bytes
    } else {
        rheo_bundle::read_section(
            &bytes,
            rheo_dzog::observed_world::OBSERVED_WORLD_SECTION,
        )
        .map_err(|e| format!("{}: observed world section: {e}", args[0]))?
        .to_vec()
    };
    let world = rheo_dzog::observed_world::ObservedWorld::decode(&world_bytes)?;
    let seed = rheo_dzog::holomovement_bridge::core_seed_from_observed_world(&world)?;
    let summary = rheo_dzog::holomovement_bridge::core_seed_summary(&seed)?;
    let model = rheo_dzog::holomovement_bridge::TemporalEnfolder::fit(&seed)?;
    let evaluation = model.evaluate(&seed)?;
    let mut value = serde_json::to_value(&evaluation).map_err(|e| e.to_string())?;
    if let Some(object) = value.as_object_mut() {
        object.insert("world_regions".into(), serde_json::json!(summary.regions));
        object.insert("world_materials".into(), serde_json::json!(world.materials.len()));
        object.insert("world_features".into(), serde_json::json!(world.features.len()));
        object.insert("seed_digest".into(), serde_json::json!(summary.digest));
        object.insert("pass".into(), serde_json::json!(evaluation.pass()));
    }
    std::fs::write(&args[1], serde_json::to_string_pretty(&value).map_err(|e| e.to_string())? + "\n")
        .map_err(|e| format!("{}: {e}", args[1]))?;
    println!(
        "dzog-gen holomovement-gate: baseline {:.5} candidate {:.5} control {:.5} alpha {:.2} heldout {} pass {} -> {}",
        evaluation.baseline_global_error,
        evaluation.candidate_error,
        evaluation.shuffled_control_error,
        evaluation.alpha,
        evaluation.heldout_transitions,
        evaluation.pass(),
        args[1]
    );
    Ok(())
}

fn holomovement_render_cli(args: &[String]) -> Result<(), String> {
    if args.len() != 2 || args.iter().any(|arg| arg.starts_with('-')) {
        return Err(
            "usage: dzog-gen holomovement-render <world.json|bundle.lvl> <out.json>".into(),
        );
    }
    let bytes = std::fs::read(&args[0]).map_err(|e| format!("{}: {e}", args[0]))?;
    let world_bytes = if bytes.first().is_some_and(|byte| *byte == b'{') {
        bytes
    } else {
        rheo_bundle::read_section(
            &bytes,
            rheo_dzog::observed_world::OBSERVED_WORLD_SECTION,
        )
        .map_err(|e| format!("{}: observed world section: {e}", args[0]))?
        .to_vec()
    };
    let world = rheo_dzog::observed_world::ObservedWorld::decode(&world_bytes)?;
    let projection = rheo_dzog::holomovement_bridge::core_render_projection_from_observed_world(
        &world,
        1.0 / 30.0,
        1,
    )?;
    let value = serde_json::to_value(&projection).map_err(|e| e.to_string())?;
    std::fs::write(
        &args[1],
        serde_json::to_string_pretty(&value).map_err(|e| e.to_string())? + "\n",
    )
    .map_err(|e| format!("{}: {e}", args[1]))?;
    println!(
        "dzog-gen holomovement-render: {} regions ({} observed / {} inferred), visibility {:.4}, luma {:.4}, sat {:.4}, classical residual {:.6} -> {}",
        projection.regions.len(),
        projection.observed_regions,
        projection.inferred_regions,
        projection.visibility_mass,
        projection.luma_mean,
        projection.saturation,
        projection.classical_limit_residual,
        args[1]
    );
    Ok(())
}

fn holomovement_cli(args: &[String]) -> Result<(), String> {
    if args.len() != 2 || args.iter().any(|arg| arg.starts_with('-')) {
        return Err("usage: dzog-gen holomovement <world.json|bundle.lvl> <out.holomovement.json|out.hseed4>".into());
    }
    let bytes = std::fs::read(&args[0]).map_err(|e| format!("{}: {e}", args[0]))?;
    let world_bytes = if bytes.first().is_some_and(|byte| *byte == b'{') {
        bytes
    } else {
        rheo_bundle::read_section(
            &bytes,
            rheo_dzog::observed_world::OBSERVED_WORLD_SECTION,
        )
        .map_err(|e| format!("{}: observed world section: {e}", args[0]))?
        .to_vec()
    };
    let world = rheo_dzog::observed_world::ObservedWorld::decode(&world_bytes)?;
    let seed = rheo_dzog::holomovement_bridge::core_seed_from_observed_world(&world)?;
    let summary = rheo_dzog::holomovement_bridge::core_seed_summary(&seed)?;
    if args[1].ends_with(".hseed4") {
        let bytes = seed.encode_hseed4()?;
        std::fs::write(&args[1], &bytes).map_err(|e| format!("{}: {e}", args[1]))?;
        let hseed_digest = seed.digest_hseed4()?;
        println!(
            "dzog-gen holomovement: {} regions, {} contacts, {} p-set channels, {} observations, dual-transform={} HSEED4 {} ({} bytes) -> {}",
            summary.regions,
            summary.contacts,
            summary.channels,
            summary.observations,
            summary.dual_transform_invertible,
            &hseed_digest[..12],
            bytes.len(),
            args[1]
        );
    } else {
        let text = seed.encode_json()?;
        std::fs::write(&args[1], &text).map_err(|e| format!("{}: {e}", args[1]))?;
        println!(
            "dzog-gen holomovement: {} regions, {} contacts, {} p-set channels, {} observations, dual-transform={} digest {} -> {}",
            summary.regions,
            summary.contacts,
            summary.channels,
            summary.observations,
            summary.dual_transform_invertible,
            &summary.digest[..12],
            args[1]
        );
    }
    Ok(())
}

fn scene_frame_from_bundle(bytes: &[u8]) -> Option<rheo_dzog::implicate::BiomeFrame> {
    let scene_raw = rheo_bundle::read_section(bytes, "scene").ok()?;
    let scene: serde_json::Value = serde_json::from_slice(&scene_raw).ok()?;
    let frame = scene.get("observed")?.get("frame")?;
    let scale = frame.get("scale")?.as_f64()?;
    let origin_src = frame.get("origin")?.as_array()?;
    if origin_src.len() != 3 {
        return None;
    }
    let origin = [
        origin_src[0].as_f64()?,
        origin_src[1].as_f64()?,
        origin_src[2].as_f64()?,
    ];
    let rotation_src = frame.get("rotation")?.as_array()?;
    if rotation_src.len() != 3 {
        return None;
    }
    let mut rotation = [[0.0f64; 3]; 3];
    for (row, values) in rotation_src.iter().enumerate() {
        let cols = values.as_array()?;
        if cols.len() != 3 {
            return None;
        }
        for (col, value) in cols.iter().enumerate() {
            rotation[row][col] = value.as_f64()?;
        }
    }
    let frame = rheo_dzog::implicate::BiomeFrame {
        origin,
        rotation,
        scale,
    };
    frame.validate().ok()?;
    Some(frame)
}

fn seed_build_cli(args: &[String]) -> Result<(), String> {
    let mut positional: Vec<&str> = Vec::new();
    for arg in args {
        if arg.starts_with('-') {
            return Err(format!("seed build: unknown option {arg}"));
        }
        positional.push(arg.as_str());
    }
    if positional.len() != 2 {
        return Err("usage: dzog-gen seed build <bundle.lvl> <out.seed>".into());
    }
    let bundle_bytes = std::fs::read(positional[0])
        .map_err(|e| format!("{}: {e}", positional[0]))?;
    let world_bytes = rheo_bundle::read_section(
        &bundle_bytes,
        rheo_dzog::observed_world::OBSERVED_WORLD_SECTION,
    )
    .map_err(|e| {
        format!(
            "seed build: bundle has no {} section ({e}); run `dzog-gen observe` first",
            rheo_dzog::observed_world::OBSERVED_WORLD_SECTION
        )
    })?;
    let world = rheo_dzog::observed_world::ObservedWorld::decode(&world_bytes)?;
    let mut seed = dzog_seed::enfold::enfold_bundle(
        &bundle_bytes,
        &dzog_seed::enfold::EnfoldOptions::default(),
    )?;
    let record = dzog_seed::observer::observe_bundle(
        &bundle_bytes,
        &dzog_seed::observer::ObserverOptions::default(),
    )
    .map_err(|error| format!("seed build observer record: {error}"))?;
    let (binding, wholeness) = rheo_dzog::wholeness::bind_observed_world_seed_in_frame(
        &mut seed,
        &world,
        &record,
        rheo_dzog::wholeness::ChannelAblation::None,
        scene_frame_from_bundle(&bundle_bytes),
    )?;
    seed.biome = Some(wholeness.seed_biome);
    let bytes = seed.encode()?;
    std::fs::write(positional[1], &bytes)
        .map_err(|e| format!("{}: {e}", positional[1]))?;
    println!(
        "dzog-gen seed build: {} regions, {} materials (merged {} of {}), {} features, {} atoms -> {} ({} bytes); {}",
        seed.biome.as_ref().map(|b| b.regions.len()).unwrap_or(0),
        seed.materials.len(),
        binding.merge.merged,
        binding.merge.requested,
        seed.features.len(),
        seed.atoms.len(),
        positional[1],
        bytes.len(),
        seed.biome.as_ref().map(|b| b.summary()).unwrap_or_default()
    );
    Ok(())
}

const MOTIF_APPEARANCE_MODES: usize = 128;

fn extract_fit_view_motif_charts(
    views: &[rheo_dzog::observed_level::ObserverView],
) -> Result<Vec<rheo_dzog::holomovement_bridge::MotifChartExtraction>, String> {
    let config = rheo_dzog::holomovement_bridge::ClosureConfig::for_rank(2)
        .map_err(|error| format!("motif chart config: {error}"))?;
    let mut best: Option<(
        (usize, usize, usize),
        usize,
        usize,
        rheo_dzog::holomovement_bridge::MotifChartExtraction,
    )> = None;
    for (view_index, view) in views.iter().enumerate() {
        for tile in [8usize, 16usize] {
            let Ok((shape, features)) =
                rheo_dzog::observed_level::tile_feature_grid(&view.frame, tile)
            else {
                continue;
            };
            for motifs in [4usize, 8usize] {
                let Ok(extraction) = rheo_dzog::holomovement_bridge::extract_motif_charts(
                    2, shape, &features, 0, 8, motifs, &config,
                ) else {
                    continue;
                };
                if extraction.bands.is_empty() {
                    continue;
                }
                let generated: usize = extraction
                    .bands
                    .iter()
                    .map(|band| band.extension.generated.len())
                    .sum();
                let score = (
                    extraction.closed_lines,
                    extraction.bands.len(),
                    generated,
                );
                if best
                    .as_ref()
                    .is_none_or(|(best_score, _, _, _)| score > *best_score)
                {
                    best = Some((score, view_index, tile, extraction));
                }
            }
        }
    }
    let Some((_, view_index, tile, mut extraction)) = best else {
        return Ok(Vec::new());
    };
    let (_, fine_features) =
        rheo_dzog::observed_level::tile_appearance_grid(&views[view_index].frame, tile)
            .map_err(|error| format!("fit-view motif appearance grid: {error}"))?;
    rheo_dzog::holomovement_bridge::attach_motif_appearance_order(
        &mut extraction,
        &fine_features,
        MOTIF_APPEARANCE_MODES,
    )
    .map_err(|error| format!("fit-view motif appearance order: {error}"))?;
    Ok(vec![extraction])
}

fn observe_video_world(
    video: &Path,
    work: &Path,
    scan_width: usize,
    appearance: &rheo_dzog::tuning::AppearanceConfig,
    scene_bundle: Option<&Path>,
) -> Result<
    (
        rheo_dzog::observed_world::ObservedWorld,
        Vec<rheo_dzog::holomovement_bridge::MotifChartExtraction>,
        Vec<rheo_dzog::holomovement_bridge::SupportPlaneChart>,
        Vec<rheo_dzog::holomovement_bridge::SupportSplatChart>,
    ),
    String,
> {
    // One undivided seed: the whole source video scan supplies the full
    // appearance/place field, while the fit-split observer views supply the
    // pose/depth scaffold for geometry/support. Holdout views remain unseen
    // truth (load_observer_views filters to the fit split). Motif-mode charts
    // are extracted from those fit views only.
    let views = load_observer_views(work);
    let frames = load_video_scan_frames(video, work, scan_width)?;
    let masks = scan_observer_masks(&frames);
    eprintln!(
        "dzog-gen: unified observer pass {} scan frames ({} masked) + {} fitted pose/depth views",
        frames.len(),
        masks.iter().filter(|mask| mask.is_some()).count(),
        views.len()
    );
    let world = rheo_dzog::observed_level::observe_world_with_observer_config(
        &frames,
        &masks,
        &views,
        appearance,
    )?;
    let motif_charts = extract_fit_view_motif_charts(&views)?;
    let support_plane_charts = rheo_dzog::holomovement_bridge::extract_fit_support_plane_chart(
        &views,
    )?
    .into_iter()
    .collect::<Vec<_>>();
    eprintln!(
        "dzog-gen: fit-view motif charts {} chart(s), {} closed lines, {} bands; support-plane charts {} chart(s), {} planes, assigned {:.3}",
        motif_charts.len(),
        motif_charts.iter().map(|chart| chart.closed_lines).sum::<usize>(),
        motif_charts.iter().map(|chart| chart.bands.len()).sum::<usize>(),
        support_plane_charts.len(),
        support_plane_charts.iter().map(|chart| chart.planes.len()).sum::<usize>(),
        support_plane_charts.iter().map(|chart| chart.assigned_fit_fraction).sum::<f64>(),
    );
    let mut support_splat_charts = rheo_dzog::holomovement_bridge::extract_fit_support_splat_chart(
        &views,
    )?
    .into_iter()
    .collect::<Vec<_>>();
    if let Some(bundle) = scene_bundle {
        if let Ok(bytes) = std::fs::read(bundle) {
            if let Ok(scene_raw) = rheo_bundle::read_section(&bytes, "scene") {
                if let Ok(scene) = serde_json::from_slice::<serde_json::Value>(&scene_raw) {
                    if let Some(frame) = scene.get("observed").and_then(|o| o.get("frame")) {
                        let scale = frame.get("scale").and_then(|v| v.as_f64()).unwrap_or(1.0);
                        let origin = frame.get("origin").and_then(|v| v.as_array()).and_then(|a| {
                            if a.len() == 3 {
                                Some([a[0].as_f64()?, a[1].as_f64()?, a[2].as_f64()?])
                            } else {
                                None
                            }
                        });
                        let rotation = frame.get("rotation").and_then(|v| v.as_array()).and_then(|rows| {
                            if rows.len() != 3 { return None; }
                            let mut out = [[0.0f64; 3]; 3];
                            for (i, row) in rows.iter().enumerate() {
                                let cols = row.as_array()?;
                                if cols.len() != 3 { return None; }
                                for j in 0..3 { out[i][j] = cols[j].as_f64()?; }
                            }
                            Some(out)
                        });
                        if let (Some(origin), Some(rotation)) = (origin, rotation) {
                            for chart in &mut support_splat_charts {
                                if let Ok(aligned) = chart.transformed(scale, rotation, origin) {
                                    *chart = aligned;
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    eprintln!(
        "dzog-gen: fit-view support-splat charts {} chart(s), {} points (scene-gauge aligned={})",
        support_splat_charts.len(),
        support_splat_charts.iter().map(|chart| chart.points.len()).sum::<usize>(),
        scene_bundle.is_some(),
    );
    Ok((world, motif_charts, support_plane_charts, support_splat_charts))
}

/// One observer pass: screen-stable HUD/overlay masks computed on the same
/// scan frames the world is observed from (viewmodel/actor layers join when a
/// depth witness is available in the evidence views).
fn scan_observer_masks(
    frames: &[rheo_dzog::observed_level::RoomFrame],
) -> Vec<Option<Vec<bool>>> {
    if frames.len() < 3 {
        return vec![None; frames.len()];
    }
    let images: Vec<image::RgbImage> = frames
        .iter()
        .filter_map(|frame| {
            let bytes: Vec<u8> = frame
                .rgb
                .iter()
                .flat_map(|pixel| pixel.iter().copied())
                .collect();
            image::RgbImage::from_raw(frame.width as u32, frame.height as u32, bytes)
        })
        .collect();
    if images.len() != frames.len() {
        return vec![None; frames.len()];
    }
    let fields = vec![None; images.len()];
    let Some(masks) = rheo_track::observer::observer_masks(&images, &fields) else {
        return vec![None; frames.len()];
    };
    let total = (masks.width * masks.height * masks.frames.len()).max(1);
    let covered = masks.frames.iter().flatten().filter(|m| **m).count();
    let coverage = covered as f32 / total as f32;
    if !coverage.is_finite() || coverage > 0.35 {
        eprintln!("dzog-gen: scan observer mask coverage {:.3} too broad; withheld", coverage);
        return vec![None; frames.len()];
    }
    eprintln!("dzog-gen: scan observer masks coverage {:.3}", coverage);
    masks.frames.into_iter().map(Some).collect()
}

/// Load pose/depth/observer-layer evidence views from the work directory,
/// downsampled to the scan resolution (320x180) for the one observed pass.
fn load_observer_views(work: &Path) -> Vec<rheo_dzog::observed_level::ObserverView> {
    use rheo_dzog::observed_level::{ObserverView, RoomFrame};
    let evidence_path = [
        work.join("evidence.json"),
        work.join("evidence_native.json"),
    ]
    .into_iter()
    .find(|path| path.exists());
    let Some(evidence_path) = evidence_path else {
        return Vec::new();
    };
    let Ok(evidence_bytes) = std::fs::read(&evidence_path) else {
        return Vec::new();
    };
    let evidence = match serde_json::from_slice::<rheo_evidence::Evidence>(&evidence_bytes) {
        Ok(evidence) => evidence,
        Err(error) => {
            eprintln!("dzog-gen: observer evidence parse skipped: {error}");
            return Vec::new();
        }
    };
    let Some(intrinsics) = evidence.intrinsics else {
        return Vec::new();
    };
    if intrinsics.width == 0 || intrinsics.height == 0 {
        return Vec::new();
    }
    let target_w = 320usize;
    let target_h = 180usize;
    let sx = target_w as f32 / intrinsics.width as f32;
    let sy = target_h as f32 / intrinsics.height as f32;
    let frames_dir = work.join("frames");
    let depth_dir = work.join("dp2_depth");
    let masks_dir = work.join("observer_masks");
    let mut views = Vec::new();
    for camera in &evidence.cameras {
        // The observed seed is fit from the fit split only; holdout cameras
        // remain unseen truth for held-out projection/coherence evaluation.
        if camera.split != rheo_evidence::Split::Fit {
            continue;
        }
        let frame_path = frames_dir.join(&camera.name);
        let Ok(frame_bytes) = std::fs::read(&frame_path) else {
            continue;
        };
        let image = match image::load_from_memory(&frame_bytes) {
            Ok(image) => image,
            Err(error) => {
                eprintln!("dzog-gen: observer view decode skipped {}: {error}", frame_path.display());
                continue;
            }
        };
        let image = image.to_rgb8();
        let resized = image::imageops::resize(
            &image,
            target_w as u32,
            target_h as u32,
            image::imageops::FilterType::Triangle,
        );
        let rgb: Vec<[u8; 3]> = resized
            .pixels()
            .map(|pixel| [pixel[0], pixel[1], pixel[2]])
            .collect();
        let frame = RoomFrame {
            width: target_w,
            height: target_h,
            rgb,
        };
        let stem = Path::new(&camera.name)
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or("");
        let depth_path = depth_dir.join(format!("{stem}.npy"));
        let depth = if depth_path.exists() {
            rheo_track::observer::read_depth_npy(&depth_path)
                .ok()
                .filter(|field| {
                    field.width > 0
                        && field.height > 0
                        && field.depth.len() == field.width * field.height
                })
                .map(|field| {
                    let mut out = vec![0.0f32; target_w * target_h];
                    for y in 0..target_h {
                        let src_y = (y * field.height / target_h).min(field.height - 1);
                        for x in 0..target_w {
                            let src_x = (x * field.width / target_w).min(field.width - 1);
                            out[y * target_w + x] = field.depth[src_y * field.width + src_x];
                        }
                    }
                    out
                })
        } else {
            None
        };
        let mask_path = masks_dir.join(format!("{}.png", camera.name));
        let mask = if mask_path.exists() {
            rheo_track::observer::read_bool_mask(&mask_path, target_w, target_h).ok()
        } else {
            None
        };
        let pose = rheo_dzog::observed_level::observer_view_pose(
            camera.center,
            camera.rotation(),
            intrinsics.fx * sx,
            intrinsics.fy * sy,
            intrinsics.cx * sx,
            intrinsics.cy * sy,
        );
        views.push(ObserverView {
            frame,
            mask,
            pose: Some(pose),
            depth,
        });
    }
    eprintln!(
        "dzog-gen: loaded {} observer views from {} ({} cameras)",
        views.len(),
        evidence_path.display(),
        evidence.cameras.len()
    );
    views
}

fn load_video_scan_frames(
    video: &Path,
    work: &Path,
    scan_width: usize,
) -> Result<Vec<rheo_dzog::observed_level::RoomFrame>, String> {
    let frames_dir = work.join("level_frames");
    std::fs::create_dir_all(&frames_dir)
        .map_err(|e| format!("{}: {e}", frames_dir.display()))?;
    let have_frames = std::fs::read_dir(&frames_dir)
        .map(|mut it| it.any(|e| e.is_ok()))
        .unwrap_or(false);
    if !have_frames {
        // Whole-video 1 fps motif scan, capped at ~300 frames for long
        // captures (short clips keep the 6 fps training cadence). Previously
        // this always decoded at 6 fps and wrote every PNG for a 40 min
        // source before decimating, making the seed scan scale with duration.
        const MAX_SCAN_FRAMES: f64 = 300.0;
        let duration = video_duration_seconds(video).unwrap_or(60.0);
        let scan_fps = (MAX_SCAN_FRAMES / duration.max(0.1)).clamp(0.05, 6.0);
        let status = Command::new("ffmpeg")
            .args([
                "-hide_banner",
                "-loglevel",
                "error",
                "-y",
                "-i",
                &video.to_string_lossy(),
                "-vf",
                &format!("fps={scan_fps:.6},scale={scan_width}:-2"),
                "-start_number",
                "1",
                &frames_dir.join("%04d.png").to_string_lossy(),
            ])
            .status()
            .map_err(|e| format!("ffmpeg level scan: {e}"))?;
        if !status.success() {
            return Err(format!("ffmpeg level scan failed: {status}"));
        }
    }
    let mut paths = list_frames(&frames_dir)?;
    if paths.is_empty() {
        return Err("level scan produced no frames".into());
    }
    // Keep the temporal sample near 1 fps for long captures while preserving
    // enough frames for short clips: cap at ~300 frames by decimation.
    let stride = (paths.len() / 300).max(1);
    if stride > 1 {
        paths = paths.into_iter().step_by(stride).collect();
    }
    let mut frames = Vec::with_capacity(paths.len());
    for path in paths {
        let image = image::open(&path)
            .map_err(|e| format!("{}: {e}", path.display()))?
            .to_rgb8();
        let (width, height) = image.dimensions();
        frames.push(rheo_dzog::observed_level::RoomFrame {
            width: width as usize,
            height: height as usize,
            rgb: image.pixels().map(|p| [p[0], p[1], p[2]]).collect(),
        });
    }
    Ok(frames)
}

fn observe_video_room_set(
    video: &Path,
    work: &Path,
    scan_width: usize,
) -> Result<rheo_dzog::observed_level::ObservedRoomSet, String> {
    Ok(observe_video_world(
        video,
        work,
        scan_width,
        &rheo_dzog::tuning::AppearanceConfig::default(),
        None,
    )?
    .0
    .project_room_set()?)
}

fn list_frames(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let mut paths: Vec<PathBuf> = std::fs::read_dir(dir)
        .map_err(|error| format!("{}: {error}", dir.display()))?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| {
            path.extension()
                .and_then(|ext| ext.to_str())
                .is_some_and(|ext| matches!(ext, "png" | "jpg" | "jpeg"))
        })
        .collect();
    paths.sort();
    Ok(paths)
}

fn observer_stage(
    work: &Path,
    generator: &dzog_play::config::GeneratorConfig,
) -> Result<Option<rheo_track::observer::ObserverMasks>, String> {
    if generator.no_observer_mask == Some(true) {
        return Ok(None);
    }
    let frames_dir = work.join("frames");
    let frames = list_frames(&frames_dir)?;
    if frames.len() < 3 {
        return Ok(None);
    }
    let mut images = Vec::with_capacity(frames.len());
    let mut fields = Vec::with_capacity(frames.len());
    for path in &frames {
        let bytes = std::fs::read(path).map_err(|error| format!("{}: {}", path.display(), error))?;
        images.push(image::load_from_memory(&bytes).map_err(|error| format!("{}: {}", path.display(), error))?.to_rgb8());
        let stem = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .ok_or("observer stage: frame has no stem")?;
        let depth_path = work.join("dp2_depth").join(format!("{stem}.npy"));
        fields.push(if depth_path.exists() {
            Some(
                rheo_track::observer::read_depth_npy(&depth_path)
                    .map_err(|error| format!("{}: {error}", depth_path.display()))?,
            )
        } else {
            None
        });
    }
    let Some(mut masks) = rheo_track::observer::observer_masks(&images, &fields) else {
        return Ok(None);
    };
    // Actor tracks are separate temporal processes. Their masks may be staged
    // in work/actor_masks by discovery (or a labelled observed track); they
    // join the observer mask for depth/colour exclusion but stay a distinct
    // provenance class in the task ledger.
    let actor_dir = work.join("actor_masks");
    let mut actor_pixels = 0usize;
    for (path, mask) in frames.iter().zip(masks.frames.iter_mut()) {
        let name = path
            .file_name()
            .ok_or("observer stage: frame has no name")?
            .to_string_lossy()
            .to_string();
        let stem = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or("");
        let actor_path = [
            actor_dir.join(format!("{name}.png")),
            actor_dir.join(format!("{name}.png")),
            actor_dir.join(format!("{stem}.png")),
            actor_dir.join(format!("{stem}.png")),
            actor_dir.join(format!("{name}.png")),
        ]
        .into_iter()
        .find(|candidate| candidate.exists());
        if let Some(actor_path) = actor_path {
            let actor = rheo_track::observer::read_bool_mask(&actor_path, masks.width, masks.height)?;
            for (pixel, &actor_mask) in mask.iter_mut().zip(&actor) {
                if actor_mask {
                    actor_pixels += 1;
                    *pixel = true;
                }
            }
        }
    }
    if actor_pixels > 0 {
        eprintln!("dzog-gen: staged actor masks excluded {actor_pixels} frame-pixels");
    }
    let out = work.join("observer_masks");
    std::fs::create_dir_all(&out).map_err(|error| error.to_string())?;
    for (path, mask) in frames.iter().zip(&masks.frames) {
        let name = path
            .file_name()
            .ok_or("observer stage: frame has no name")?
            .to_string_lossy()
            .to_string();
        rheo_track::observer::write_mask_png(
            &out.join(format!("{name}.png")),
            mask,
            masks.width,
            masks.height,
        )?;
        let stem = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .ok_or("observer stage: frame has no stem")?;
        let depth_path = work.join("dp2_depth").join(format!("{stem}.npy"));
        if depth_path.exists() {
            rheo_track::observer::zero_masked_depth(
                &depth_path,
                mask,
                masks.width,
                masks.height,
            )?;
        }
    }
    eprintln!(
        "dzog-gen: observer mask {:.2}% of pixels (viewmodel depth foreground + screen-stable UI)",
        masks.coverage() * 100.0
    );
    Ok(Some(masks))
}

/// 3D multi-view reprojection actor separation: runs after `motor_chain`
/// certifies camera poses so static 3D walls/doorways/lights reproject with
/// zero parallax error while moving actors stand out cleanly.
fn reprojected_actor_stage(
    work: &Path,
    evidence_path: &Path,
    hfov_deg: f32,
    masks: Option<&mut rheo_track::observer::ObserverMasks>,
    generator: &dzog_play::config::GeneratorConfig,
) -> Result<(), String> {
    if generator.no_actor_mask == Some(true) || work.join("actor_masks").exists() {
        return Ok(());
    }
    let Some(masks) = masks else {
        return Ok(());
    };
    let text = std::fs::read_to_string(evidence_path)
        .map_err(|e| format!("{}: {e}", evidence_path.display()))?;
    let evidence = Evidence::from_json(&text)
        .map_err(|e| format!("{}: {e}", evidence_path.display()))?;
    let frames = list_frames(&work.join("frames"))?;
    if frames.len() != masks.frames.len() || frames.len() < 6 {
        return Ok(());
    }
    let mut images = Vec::with_capacity(frames.len());
    let mut fields = Vec::with_capacity(frames.len());
    let mut poses = Vec::with_capacity(frames.len());
    for path in &frames {
        let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        images.push(image::load_from_memory(&bytes).map_err(|e| format!("{}: {e}", path.display()))?.to_rgb8());
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("");
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("");
        let depth_path = work.join("dp2_depth").join(format!("{stem}.npy"));
        fields.push(if depth_path.exists() {
            Some(
                rheo_track::observer::read_depth_npy(&depth_path)
                    .map_err(|e| format!("{}: {e}", depth_path.display()))?,
            )
        } else {
            None
        });
        let pose = evidence
            .cameras
            .iter()
            .find(|c| c.name == name)
            .map(|c| (c.center, c.rotation()));
        poses.push(pose);
    }
    let Some(actors) = rheo_track::actor_residual::reprojected_actor_masks(
        &images,
        &fields,
        &poses,
        hfov_deg,
        &masks.frames,
    ) else {
        return Ok(());
    };
    let mut auto_pixels = 0usize;
    let out = work.join("observer_masks");
    for ((path, mask), actor) in frames.iter().zip(masks.frames.iter_mut()).zip(&actors.frames) {
        let mut frame_added = 0usize;
        for (pixel, &actor_mask) in mask.iter_mut().zip(actor) {
            if actor_mask && !*pixel {
                auto_pixels += 1;
                frame_added += 1;
                *pixel = true;
            }
        }
        if frame_added > 0 {
            let name = path
                .file_name()
                .ok_or("reprojected actor stage: frame has no name")?
                .to_string_lossy()
                .to_string();
            rheo_track::observer::write_mask_png(
                &out.join(format!("{name}.png")),
                mask,
                masks.width,
                masks.height,
            )?;
            let stem = path
                .file_stem()
                .and_then(|s| s.to_str())
                .ok_or("reprojected actor stage: frame has no stem")?;
            let depth_path = work.join("dp2_depth").join(format!("{stem}.npy"));
            if depth_path.exists() {
                rheo_track::observer::zero_masked_depth(
                    &depth_path,
                    mask,
                    masks.width,
                    masks.height,
                )?;
            }
        }
    }
    eprintln!("dzog-gen: 3D reprojection actor mask excluded {auto_pixels} frame-pixels");
    Ok(())
}

fn apply_observer_frames(
    work: &Path,
    masks: Option<&rheo_track::observer::ObserverMasks>,
) -> Result<(), String> {
    let Some(masks) = masks else {
        return Ok(());
    };
    let frames = list_frames(&work.join("frames"))?;
    if frames.len() != masks.frames.len() {
        return Err("observer stage: frame count changed before masking".into());
    }
    for (path, mask) in frames.iter().zip(&masks.frames) {
        rheo_track::observer::mask_frame_file(path, mask, masks.width, masks.height)?;
        let stem = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .ok_or("observer stage: frame has no stem")?;
        let depth_path = work.join("dp2_depth").join(format!("{stem}.npy"));
        if depth_path.exists() {
            rheo_track::observer::fill_masked_depth(
                &depth_path,
                mask,
                masks.width,
                masks.height,
            )?;
        }
    }
    Ok(())
}

/// Compose the typed config section into a generated bundle in-process with
/// the one bundle config packer (replacing any prior config section).
fn pack_typed_config_section(
    out: &Path,
    config: &dzog_play::config::RunConfig,
) -> Result<(), String> {
    let bytes = std::fs::read(out).map_err(|e| format!("{}: {e}", out.display()))?;
    let packed = dzog_play::config::bundle_with_config(&bytes, config)?;
    std::fs::write(out, packed).map_err(|e| format!("{}: {e}", out.display()))
}

fn run_logged(program: &str, args: &[String], cwd: &Path) -> Result<(), String> {
    let status = Command::new(program)
        .args(args)
        .current_dir(cwd)
        .status()
        .map_err(|e| format!("{program} spawn: {e}"))?;
    if !status.success() {
        return Err(format!("{program} failed with {status}"));
    }
    Ok(())
}

fn repo_root() -> Result<PathBuf, String> {
    // seed_build.py lives at <repo>/scripts; this binary runs from the
    // repo target dir in dev, but pin by walking up from the exe path to
    // find scripts/seed_build.py, falling back to cwd.
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut dir = exe.parent().map(|p| p.to_path_buf());
    while let Some(d) = dir {
        if d.join("scripts/seed_build.py").exists() {
            return Ok(d);
        }
        dir = d.parent().map(|p| p.to_path_buf());
    }
    let cwd = std::env::current_dir().map_err(|e| e.to_string())?;
    if cwd.join("scripts/seed_build.py").exists() {
        return Ok(cwd);
    }
    Err("dzog-gen: cannot locate repo root (scripts/seed_build.py)".into())
}

/// Rotate the whole evidence record so gravity is +Y: up = dominant
/// plane normal oriented toward the mean camera position. One rigid
/// rotation on points, centres and quaternions (projection-invariant;
/// self-checked by reprojection before/after).
fn upright(evidence: &mut Evidence) -> Result<(), String> {
    if evidence.points.is_empty() || evidence.cameras.is_empty() {
        return Err("upright: evidence has no points/cameras".into());
    }
    let planes = fit_planes(
        evidence,
        PlaneOptions {
            max_planes: 1,
            ..Default::default()
        },
    );
    let up = match planes.first() {
        Some(rheo_evidence::Primitive::Plane { normal, .. }) => *normal,
        _ => return Err("upright: no dominant plane".into()),
    };
    let cam_mean = mean3(evidence.cameras.iter().map(|c| c.center).collect());
    let pts_mean = mean3(evidence.points.iter().map(|p| p.xyz).collect());
    let to_cam = sub3(cam_mean, pts_mean);
    let up = if dot3(up, to_cam) < 0.0 {
        scale3(up, -1.0)
    } else {
        up
    };
    // One rigid motor for the whole record (points by sandwich,
    // camera rotations by composition) — the frame change is a single
    // algebra element, so points/cameras/planes cannot drift apart by
    // independent convention choices (the offset-sign bug class).
    let up_n = scale3(up, 1.0 / norm3(up));
    let cos_a = dot3(up_n, [0.0, 1.0, 0.0]).clamp(-1.0, 1.0);
    let axis = cross3(up_n, [0.0, 1.0, 0.0]);
    let rotor = if norm3(axis) < 1.0e-9 {
        if cos_a > 0.0 {
            Pga3::identity()
        } else {
            Pga3::rotor([1.0, 0.0, 0.0], std::f32::consts::PI)
                .ok_or("upright: rotor construction failed")?
        }
    } else {
        Pga3::rotor(axis, cos_a.acos()).ok_or("upright: rotor construction failed")?
    };
    // Self-check on one observation: uv must not move under a rigid world rotation.
    let before = project_uv(evidence, 0);
    for p in &mut evidence.points {
        p.xyz = mv_point(&rotor.sandwich(&point_mv(p.xyz)));
    }
    for c in &mut evidence.cameras {
        c.center = mv_point(&rotor.sandwich(&point_mv(c.center)));
        let m_old = quat_to_rotor(c.quaternion);
        let m_new = m_old.geo_mul(&rotor.reverse());
        c.quaternion = rotor_to_quat(&m_new);
    }
    if let Some((c0, p0)) = before {
        let after = project_uv(evidence, 0);
        if let Some((c1, p1)) = after {
            let _ = (c0, c1);
            let d = ((p0[0] - p1[0]).powi(2) + (p0[1] - p1[1]).powi(2)).sqrt();
            // Intrinsics may be absent in synthetic evidence; only assert when comparable.
            if d > 1.0 {
                return Err(format!("upright: reprojection moved {d:.2} px (rotation bug)"));
            }
        }
    }
    Ok(())
}

fn gauge_scale(evidence: &Evidence) -> Result<f32, String> {
    let mut ys: Vec<f32> = evidence.points.iter().map(|p| p.xyz[1]).collect();
    if ys.is_empty() || evidence.cameras.is_empty() {
        return Err("gauge: no points/cameras".into());
    }
    ys.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let ground = ys[(ys.len() as f32 * 0.05) as usize];
    let mut cam_y: Vec<f32> = evidence.cameras.iter().map(|c| c.center[1]).collect();
    cam_y.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let median_cam = cam_y[cam_y.len() / 2];
    let height_units = median_cam - ground;
    if height_units <= 1.0e-6 {
        return Err(format!("gauge: degenerate camera height {height_units}"));
    }
    Ok(evidence.gauge.camera_height_m / height_units)
}

// --- small vector/matrix helpers (evidence frame math, no deps) ---

fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn sub3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn scale3(a: [f32; 3], s: f32) -> [f32; 3] {
    [a[0] * s, a[1] * s, a[2] * s]
}
fn cross3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn norm3(a: [f32; 3]) -> f32 {
    dot3(a, a).sqrt().max(1.0e-12)
}
fn mean3(points: Vec<[f32; 3]>) -> [f32; 3] {
    let n = points.len().max(1) as f32;
    let mut s = [0.0f32; 3];
    for p in points {
        s = [s[0] + p[0], s[1] + p[1], s[2] + p[2]];
    }
    scale3(s, 1.0 / n)
}
/// PGA point embedding: e0 - x e023 + y e013 - z e012. The z sign
/// is flipped vs the original embedding: with +z the rotor sandwich
/// action is D·R·D (D=diag(1,1,-1)), invisible under z-rotations
/// (all the old tests pinned) but wrong for general axes — upright
/// rotated points by D·R·D while camera quaternions updated by R,
/// distorting regenerated evidence (measured relIQR 1.21 vs 0.17).
/// Pinned externally by `quat_rotor_matches_quat_rotation` below.
fn point_mv(p: [f32; 3]) -> Pga3 {
    let mut blades = [0.0f32; rheo_algebra::pga::PGA_BLADES];
    blades[rheo_algebra::pga::P_E0] = 1.0;
    blades[rheo_algebra::pga::P_E023] = -p[0];
    blades[rheo_algebra::pga::P_E013] = p[1];
    blades[rheo_algebra::pga::P_E012] = -p[2];
    Pga3 { blades }
}

fn mv_point(m: &Pga3) -> [f32; 3] {
    use rheo_algebra::pga::{P_E0, P_E012, P_E013, P_E023};
    let w = m.blades[P_E0];
    if w.abs() < 1.0e-12 {
        return [0.0, 0.0, 0.0];
    }
    [
        -m.blades[P_E023] / w,
        m.blades[P_E013] / w,
        -m.blades[P_E012] / w,
    ]
}

/// World-to-camera quaternion -> rotor (axis-angle from the quat).
fn quat_to_rotor(q: [f32; 4]) -> Pga3 {
    let n = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt().max(1.0e-12);
    let (w, x, y, z) = (q[0] / n, q[1] / n, q[2] / n, q[3] / n);
    let s = (x * x + y * y + z * z).sqrt();
    if s < 1.0e-9 {
        return Pga3::identity();
    }
    Pga3::rotor([x / s, y / s, z / s], 2.0 * w.clamp(-1.0, 1.0).acos())
        .unwrap_or_else(Pga3::identity)
}

/// Rotor -> quaternion [w, x, y, z] (inverse of quat_to_rotor; signs
/// from Pga3::rotor's blade convention E23=-s*x, E13=+s*y, E12=-s*z).
fn rotor_to_quat(r: &Pga3) -> [f32; 4] {
    use rheo_algebra::pga::{P_E12, P_E13, P_E23, P_S};
    let q = [
        r.blades[P_S],
        -r.blades[P_E23],
        r.blades[P_E13],
        -r.blades[P_E12],
    ];
    let n = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt().max(1.0e-12);
    [q[0] / n, q[1] / n, q[2] / n, q[3] / n]
}

/// Project point 0 through its first observing camera; used only for the
/// upright self-check (uv must be invariant under the rigid rotation).
fn project_uv(evidence: &Evidence, point_index: usize) -> Option<(usize, [f32; 2])> {
    let point = evidence.points.get(point_index)?;
    let obs = point.observations.first()?;
    let cam = evidence.cameras.iter().find(|c| c.name == obs.camera)?;
    let k = evidence.intrinsics.as_ref()?;
    let r = quat_to_rotor(cam.quaternion);
    let rel = sub3(point.xyz, cam.center);
    let pc = mv_point(&r.sandwich(&point_mv(rel)));
    if pc[2] <= 1.0e-9 {
        return None;
    }
    Some((
        0,
        [
            pc[0] / pc[2] * k.fx + k.cx,
            k.cy - pc[1] / pc[2] * k.fy,
        ],
    ))
}

/// Depth-agreement observability gate for the --dense path.
///
/// For every 6th fit camera, project the sparse points it observed into
/// its dense depth map (native resolution, meters) and collect
/// `sampled_depth / pc_z` (pc_z in evidence units). The median absorbs
/// the meters-per-unit gauge; the spread does not. Prints the relative
/// IQR, warns above 0.35, and refuses above 1.5 (calibration: film-run
/// 0.168 good, river 1.173 murky but shippable).
fn depth_agreement(evidence: &Evidence, work: &Path) -> Result<(), String> {
    use std::collections::HashMap;

    let Some(k) = evidence.intrinsics else {
        eprintln!("dzog-gen: warning: depth agreement skipped (no intrinsics)");
        return Ok(());
    };
    let selected: Vec<&rheo_evidence::CameraPose> = evidence
        .cameras
        .iter()
        .filter(|c| c.split == rheo_evidence::Split::Fit)
        .step_by(6)
        .collect();
    if selected.is_empty() {
        eprintln!("dzog-gen: warning: depth agreement skipped (no fit cameras)");
        return Ok(());
    }
    // Points observed by each selected camera (one pass over tracks).
    let cam_index: HashMap<&str, usize> = selected
        .iter()
        .enumerate()
        .map(|(i, c)| (c.name.as_str(), i))
        .collect();
    let mut observed: Vec<Vec<usize>> = vec![Vec::new(); selected.len()];
    for (point_index, point) in evidence.points.iter().enumerate() {
        for observation in &point.observations {
            if let Some(&camera_index) = cam_index.get(observation.camera.as_str()) {
                observed[camera_index].push(point_index);
            }
        }
    }

    let mut ratios: Vec<f32> = Vec::new();
    for (camera_index, cam) in selected.iter().enumerate() {
        let stem = cam.name.rsplit_once('.').map_or(cam.name.as_str(), |(s, _)| s);
        let depth_path = work.join("dp2_depth").join(format!("{stem}.npy"));
        let depth = match read_depth_npy(&depth_path) {
            Ok(depth) => depth,
            Err(error) => {
                eprintln!("dzog-gen: warning: depth agreement skipping {}: {error}", depth_path.display());
                continue;
            }
        };
        // Explicit quaternion rotation (world->camera), NOT the PGA
        // embedding above: dzog-gen's point_mv embedding is
        // D-conjugated (z-sign flipped, see dzog_solve's pinned test),
        // which mirrors projections. The calibrated metric (Python
        // quat_R) uses the plain matrix.
        let q = cam.quaternion;
        let qn = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt().max(1.0e-12);
        let (w_, x_, y_, z_) = (q[0] / qn, q[1] / qn, q[2] / qn, q[3] / qn);
        let rot = [
            [1.0 - 2.0 * (y_ * y_ + z_ * z_), 2.0 * (x_ * y_ - z_ * w_), 2.0 * (x_ * z_ + y_ * w_)],
            [2.0 * (x_ * y_ + z_ * w_), 1.0 - 2.0 * (x_ * x_ + z_ * z_), 2.0 * (y_ * z_ - x_ * w_)],
            [2.0 * (x_ * z_ - y_ * w_), 2.0 * (y_ * z_ + x_ * w_), 1.0 - 2.0 * (x_ * x_ + y_ * y_)],
        ];
        for &point_index in &observed[camera_index] {
            let point = &evidence.points[point_index];
            let rel = sub3(point.xyz, cam.center);
            let pc = [
                rot[0][0] * rel[0] + rot[0][1] * rel[1] + rot[0][2] * rel[2],
                rot[1][0] * rel[0] + rot[1][1] * rel[1] + rot[1][2] * rel[2],
                rot[2][0] * rel[0] + rot[2][1] * rel[1] + rot[2][2] * rel[2],
            ];
            if !(pc[2].is_finite() && pc[2] > 1.0e-9) {
                continue;
            }
            let u = pc[0] / pc[2] * k.fx + k.cx;
            let v = pc[1] / pc[2] * k.fy + k.cy;
            // Evidence intrinsics are at the frame size; rescale into
            // the depth map's native resolution before sampling.
            let iu = (u * depth.width as f32 / k.width.max(1) as f32).round();
            let iv = (v * depth.height as f32 / k.height.max(1) as f32).round();
            if iu < 0.0 || iv < 0.0 || iu >= depth.width as f32 || iv >= depth.height as f32 {
                continue;
            }
            let index = (iv as usize * depth.width + iu as usize) * depth.channels;
            let Some(sampled) = depth.data.get(index).copied() else {
                continue;
            };
            if sampled.is_finite() && sampled > 0.0 {
                let ratio = sampled / pc[2];
                if ratio.is_finite() && ratio > 0.0 {
                    ratios.push(ratio);
                }
            }
        }
    }

    if ratios.is_empty() {
        eprintln!("dzog-gen: warning: depth agreement skipped (n=0 usable samples)");
        return Ok(());
    }
    ratios.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let median = quantile(&ratios, 0.5);
    let rel_iqr = (quantile(&ratios, 0.75) - quantile(&ratios, 0.25)) / median;
    eprintln!("dzog-gen: depth agreement relIQR {:.3} (n={})", rel_iqr, ratios.len());
    if rel_iqr > 1.5 {
        return Err(format!(
            "depth agreement relIQR {rel_iqr:.3} > 1.5 (n={}): dense depth and sparse poses disagree — refusing --dense, recapture with more parallax/overlap",
            ratios.len()
        ));
    }
    if rel_iqr > 0.35 {
        eprintln!("dzog-gen: warning: depth agreement relIQR {rel_iqr:.3} > 0.35 (murky capture)");
    }
    Ok(())
}

struct DepthMap {
    width: usize,
    height: usize,
    channels: usize,
    data: Vec<f32>,
}

fn read_depth_npy(path: &Path) -> Result<DepthMap, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{e}"))?;
    parse_depth_npy(&bytes, path)
}

/// Minimal .npy reader for dense depth: little-endian float16/float32,
/// C-order, shape taken from the header's `shape` tuple (never from
/// digits elsewhere in the header).
fn parse_depth_npy(bytes: &[u8], path: &Path) -> Result<DepthMap, String> {
    let where_ = path.display();
    if bytes.len() < 10 || &bytes[0..6] != b"\x93NUMPY" {
        return Err(format!("{where_}: not an .npy file"));
    }
    let (header_len, data_start) = match bytes[6] {
        1 => (
            u16::from_le_bytes([bytes[8], bytes[9]]) as usize,
            10,
        ),
        2 | 3 => {
            if bytes.len() < 12 {
                return Err(format!("{where_}: truncated .npy header"));
            }
            (
                u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]) as usize,
                12,
            )
        }
        version => return Err(format!("{where_}: unsupported .npy version {version}")),
    };
    let data_offset = data_start + header_len;
    if data_offset > bytes.len() {
        return Err(format!("{where_}: truncated .npy header"));
    }
    let header = String::from_utf8_lossy(&bytes[data_start..data_offset]);
    if header_value(&header, "fortran_order") == Some("True") {
        return Err(format!("{where_}: Fortran-order .npy unsupported"));
    }
    let descr = header_value(&header, "descr")
        .ok_or_else(|| format!("{where_}: .npy header has no descr"))?;
    let element_bytes = match descr {
        "<f2" => 2usize,
        "<f4" => 4usize,
        other => return Err(format!("{where_}: unsupported depth dtype {other:?}")),
    };
    let shape: Vec<usize> = {
        let start = header
            .find("'shape'")
            .ok_or_else(|| format!("{where_}: .npy header has no shape"))?;
        let rest = &header[start + "'shape'".len()..];
        let open = rest.find('(').ok_or_else(|| format!("{where_}: malformed shape"))?;
        let close = rest[open..]
            .find(')')
            .ok_or_else(|| format!("{where_}: malformed shape"))?
            + open;
        rest[open + 1..close]
            .split(',')
            .map(str::trim)
            .filter(|part| !part.is_empty())
            .map(|part| {
                part.parse::<usize>()
                    .map_err(|_| format!("{where_}: malformed shape dimension {part:?}"))
            })
            .collect::<Result<Vec<usize>, String>>()?
    };
    let (height, width, channels) = match shape.as_slice() {
        [height, width] => (*height, *width, 1usize),
        [height, width, channels] => (*height, *width, *channels),
        _ => return Err(format!("{where_}: unsupported depth shape {shape:?}")),
    };
    if height == 0 || width == 0 || channels == 0 {
        return Err(format!("{where_}: empty depth shape {shape:?}"));
    }
    let count = height
        .checked_mul(width)
        .and_then(|n| n.checked_mul(channels))
        .ok_or_else(|| format!("{where_}: depth shape overflow"))?;
    let data = &bytes[data_offset..];
    if data.len() < count * element_bytes {
        return Err(format!("{where_}: truncated depth data"));
    }
    let mut values = Vec::with_capacity(count);
    if element_bytes == 2 {
        for chunk in data[..count * 2].chunks_exact(2) {
            values.push(half_to_f32(u16::from_le_bytes([chunk[0], chunk[1]])));
        }
    } else {
        for chunk in data[..count * 4].chunks_exact(4) {
            values.push(f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]));
        }
    }
    Ok(DepthMap {
        width,
        height,
        channels,
        data: values,
    })
}

/// Value after `'key':` in an .npy header dict — quoted if the value is
/// a string, otherwise up to the next comma, trimmed.
fn header_value<'a>(header: &'a str, key: &str) -> Option<&'a str> {
    let pattern = format!("'{key}'");
    let start = header.find(&pattern)? + pattern.len();
    let rest = &header[start..];
    let rest = &rest[rest.find(':')? + 1..];
    let rest = rest.trim_start();
    if let Some(quoted) = rest.strip_prefix('\'') {
        quoted.find('\'').map(|end| &quoted[..end])
    } else {
        rest.split(',').next().map(str::trim)
    }
}

fn half_to_f32(half: u16) -> f32 {
    let sign = ((half >> 15) & 1) as u32;
    let exponent = ((half >> 10) & 0x1f) as i32;
    let fraction = (half & 0x03ff) as u32;
    let bits = if exponent == 0 {
        if fraction == 0 {
            sign << 31
        } else {
            // Half subnormal: normalize the fraction into f32 range.
            let mut fraction = fraction;
            let mut exponent = -14i32;
            while fraction & 0x0400 == 0 {
                fraction <<= 1;
                exponent -= 1;
            }
            (sign << 31) | (((exponent + 127) as u32) << 23) | ((fraction & 0x03ff) << 13)
        }
    } else if exponent == 31 {
        (sign << 31) | 0x7f80_0000 | (fraction << 13)
    } else {
        (sign << 31) | (((exponent - 15 + 127) as u32) << 23) | (fraction << 13)
    };
    f32::from_bits(bits)
}

fn quantile(sorted: &[f32], q: f32) -> f32 {
    let last = sorted.len().saturating_sub(1) as f32;
    let position = (q * last).clamp(0.0, last);
    let lower = position.floor() as usize;
    let upper = position.ceil() as usize;
    let fraction = position - lower as f32;
    sorted[lower] * (1.0 - fraction) + sorted[upper] * fraction
}

#[allow(dead_code)]
fn _path_unused(p: &Path) -> bool {
    p.exists()
}

fn unfolded_sky_json(
    seed: &rheo_dzog::implicate::ImplicateSeed,
    measured_open_sky: Option<f32>,
) -> serde_json::Value {
    if measured_open_sky.is_some_and(|share| share <= 0.01) {
        return serde_json::json!({
            "zenith_color": [0.0, 0.0, 0.0],
            "horizon_color": [0.0, 0.0, 0.0],
            "ground_color": [0.0, 0.0, 0.0],
            "sun_color": [0.0, 0.0, 0.0],
            "sun_intensity": 0.0,
            "haze": 0.0,
            "radiance_scale": 0.0,
        });
    }
    // Derive open-courtyard sky from the seed's brightest observed material
    // so outdoor apertures show the video's sky rather than black void.
    // Reflectance materials are not sky radiance: scale the coolest/brighter
    // seed material up to a display-referred hazy sky so open courtyard
    // apertures read as daylight, not flat navy.
    let sky_base = seed
        .materials
        .iter()
        .max_by(|a, b| {
            let cool = |m: &rheo_dzog::implicate::SeedMaterial| {
                0.5 - (m.albedo[0] - m.albedo[2]) * 0.5
                    + 0.5 * (m.albedo[0] + m.albedo[1] + m.albedo[2]) / 3.0
            };
            cool(a).total_cmp(&cool(b))
        })
        .map(|m| m.albedo)
        .unwrap_or([0.45, 0.52, 0.62]);
    let sky_rgb = [
        (sky_base[0] * 1.45 + 0.22).clamp(0.55, 0.92),
        (sky_base[1] * 1.40 + 0.24).clamp(0.62, 0.94),
        (sky_base[2] * 1.35 + 0.24).clamp(0.70, 0.97),
    ];
    // Hazy daylight: cool bright zenith fading to a warm pale horizon, the
    // outdoor atmosphere read from the seed's bright sky material.
    let zenith = [
        (sky_rgb[0] * 0.86 + 0.06).clamp(0.55, 0.94),
        (sky_rgb[1] * 0.92 + 0.06).clamp(0.62, 0.96),
        (sky_rgb[2] * 1.00 + 0.04).clamp(0.70, 0.99),
    ];
    let horizon = [
        (sky_rgb[0] * 0.85 + 0.20).clamp(0.72, 0.98),
        (sky_rgb[1] * 0.84 + 0.18).clamp(0.74, 0.97),
        (sky_rgb[2] * 0.78 + 0.15).clamp(0.72, 0.95),
    ];
    serde_json::json!({
        "zenith_color": zenith,
        "horizon_color": horizon,
        "ground_color": [0.18, 0.15, 0.12],
        "radiance_scale": 1.0,
    })
}

#[cfg(test)]
mod sky_tests {
    use super::*;
    use rheo_dzog::implicate::{ImplicateSeed, SeedBounds};

    #[test]
    fn closed_measured_sky_is_zero_and_open_or_legacy_keeps_derived_daylight() {
        let bounds = SeedBounds::new([-1.0; 3], [1.0; 3]).expect("bounds");
        let seed = ImplicateSeed::new(0.25, bounds, 4, [0u8; 32]).expect("seed");
        let closed = unfolded_sky_json(&seed, Some(0.0));
        assert_eq!(closed["sun_intensity"], 0.0);
        assert_eq!(closed["zenith_color"][0], 0.0);
        for share in [Some(0.5), None] {
            let open = unfolded_sky_json(&seed, share);
            assert!(open["zenith_color"][0].as_f64().unwrap() > 0.5);
            assert!(open["horizon_color"][2].as_f64().unwrap() > 0.7);
            assert!(open.get("sun_intensity").is_none());
        }
    }
}

#[cfg(test)]
mod motor_tests {
    use super::*;

    #[test]
    fn quat_rotor_matches_quat_rotation() {
        // External convention pin (rheo_measure.quat_rotation): the
        // rotor sandwich action must equal the standard quaternion
        // rotation matrix for a general-axis quat — the old embedding
        // failed this (D-conjugated) while passing z-only tests.
        let q = [0.5f32, 0.5, 0.5, 0.5];
        let (w_, x_, y_, z_) = (q[0], q[1], q[2], q[3]);
        let expect = [
            [1.0 - 2.0 * (y_ * y_ + z_ * z_), 2.0 * (x_ * y_ - z_ * w_), 2.0 * (x_ * z_ + y_ * w_)],
            [2.0 * (x_ * y_ + z_ * w_), 1.0 - 2.0 * (x_ * x_ + z_ * z_), 2.0 * (y_ * z_ - x_ * w_)],
            [2.0 * (x_ * z_ - y_ * w_), 2.0 * (y_ * z_ + x_ * w_), 1.0 - 2.0 * (x_ * x_ + y_ * y_)],
        ];
        let r = quat_to_rotor(q);
        for (col, e) in [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]
            .iter()
            .enumerate()
        {
            let got = mv_point(&r.sandwich(&point_mv(*e)));
            for row in 0..3 {
                assert!(
                    (got[row] - expect[row][col]).abs() < 1e-5,
                    "col {col} row {row}: {} vs {}",
                    got[row],
                    expect[row][col]
                );
            }
        }
    }

    #[test]
    fn rotor_z90_maps_x_to_y() {
        let r = Pga3::rotor([0.0, 0.0, 1.0], std::f32::consts::FRAC_PI_2).expect("rotor");
        let ox = mv_point(&r.sandwich(&point_mv([1.0, 0.0, 0.0])));
        let oy = mv_point(&r.sandwich(&point_mv([0.0, 1.0, 0.0])));
        let oz = mv_point(&r.sandwich(&point_mv([0.0, 0.0, 1.0])));
        let near = |a: f32, b: f32| (a - b).abs() < 1e-5;
        assert!(near(ox[0], 0.0) && near(ox[1], 1.0) && near(ox[2], 0.0), "x->{ox:?}");
        assert!(near(oy[0], -1.0) && near(oy[1], 0.0) && near(oy[2], 0.0), "y->{oy:?}");
        assert!(near(oz[0], 0.0) && near(oz[1], 0.0) && near(oz[2], 1.0), "z->{oz:?}");
        // Roundtrip: embedding is invertible.
        assert_eq!(mv_point(&point_mv([1.5, -2.0, 3.25])), [1.5, -2.0, 3.25]);
    }

    #[test]
    fn half_to_f32_values() {
        assert_eq!(half_to_f32(0x3c00), 1.0);
        assert_eq!(half_to_f32(0xc000), -2.0);
        assert_eq!(half_to_f32(0x0000), 0.0);
        assert_eq!(half_to_f32(0x0001), f32::powi(2.0, -24));
        assert!(half_to_f32(0x7c00).is_infinite());
        assert!((half_to_f32(0x3555) - 1.0 / 3.0).abs() < 1.0e-3);
    }

    #[test]
    fn npy_depth_shape_and_f16() {
        // Header digits in descr ('<f2') must not leak into the shape.
        let mut header = "{'descr': '<f2', 'fortran_order': False, 'shape': (2, 3), }".to_string();
        while (10 + header.len() + 1) % 64 != 0 {
            header.push(' ');
        }
        header.push('\n');
        let mut bytes = b"\x93NUMPY\x01\x00".to_vec();
        bytes.extend((header.len() as u16).to_le_bytes());
        bytes.extend(header.as_bytes());
        for value in [0x3c00u16, 0x4000, 0x4200, 0x4400, 0x4500, 0x4600] {
            bytes.extend(value.to_le_bytes());
        }
        let depth = parse_depth_npy(&bytes, Path::new("test.npy")).expect("parse");
        assert_eq!((depth.height, depth.width, depth.channels), (2, 3, 1));
        assert_eq!(depth.data, [1.0, 2.0, 3.0, 4.0, 5.0, 6.0]);
    }

    #[test]
    fn quat_rotor_roundtrip() {
        let q = [0.7071068f32, 0.0, 0.7071068, 0.0];
        let back = rotor_to_quat(&quat_to_rotor(q));
        let dot: f32 = q.iter().zip(&back).map(|(a, b)| a * b).sum::<f32>().abs();
        assert!((dot - 1.0).abs() < 1e-5, "roundtrip dot {dot}");
    }
}

#[cfg(test)]
mod field_atlas_tests {
    use super::*;
    use dzog_seed::evidence::{DepthView, ObservedView};
    use rheo_dzog::frame::FrameVersor;
    use rheo_dzog::implicate::{
        ImplicateSeed, SeedAtom, SeedBounds, SeedHeat, SeedMaterial, SeedPlane,
    };
    use rheo_dzog::provenance::Origin;

    fn synthetic_inputs() -> (ImplicateSeed, Vec<ObservedView>, std::collections::BTreeMap<String, DepthView>) {
        let width = 64usize;
        let height = 64usize;
        let mut rgb = vec![[0u8; 3]; width * height];
        for y in 0..height {
            for x in 0..width {
                let border = x < 2 || y < 2 || x + 2 >= width || y + 2 >= height;
                rgb[y * width + x] = if border {
                    [240, 240, 240]
                } else {
                    let v = 80 + ((x * 3 + y * 5) % 120) as u8;
                    [v, v, v]
                };
            }
        }
        let view = ObservedView {
            name: "v0".into(),
            position: [0.0, 0.0, 0.0],
            yaw: 0.0,
            pitch: 0.0,
            fov_deg: 60.0,
            roll: 0.0,
            width: width as u32,
            height: height as u32,
            rgb,
            alpha: vec![255u8; width * height],
        };
        let depth = DepthView {
            width: width as u32,
            height: height as u32,
            depth: vec![3.0f32; width * height],
        };
        let mut depths = std::collections::BTreeMap::new();
        depths.insert("v0".to_string(), depth);
        let bounds = SeedBounds::new([-2.0, -2.0, 0.0], [2.0, 2.0, 4.0]).expect("bounds");
        let mut seed = ImplicateSeed::new(0.25, bounds, 1, [7u8; 32]).expect("seed");
        seed.push_material(SeedMaterial {
            albedo: [0.8, 0.2, 0.2],
            roughness: 0.4,
            form: 3,
            weight: 1.0,
        })
        .expect("material 0");
        seed.push_material(SeedMaterial {
            albedo: [0.1, 0.2, 0.8],
            roughness: 0.7,
            form: 5,
            weight: 0.5,
        })
        .expect("material 1");
        seed.push_material(SeedMaterial {
            albedo: [0.3, 0.3, 0.3],
            roughness: 0.5,
            form: 1,
            weight: 0.25,
        })
        .expect("material 2");
        for (x, material, observations) in [(-0.2f32, 0u16, 4u16), (0.2f32, 1u16, 3u16)] {
            seed.push_atom(SeedAtom {
                position: [x, 0.0, 3.0],
                plane: SeedPlane::new([0.0, 0.0, -1.0], 3.0, 1.0, 0.0).expect("plane"),
                distinction: [0.5, 0.5, 0.0, 1.0],
                heat: SeedHeat::default(),
                scale: 0,
                material,
                provenance: Origin::Observed,
                observations,
                residual: 0.01,
            })
            .expect("atom");
        }
        (seed, vec![view], depths)
    }

    #[test]
    fn per_material_field_atlas_maps_tiles_and_is_deterministic() {
        let (seed, views, depths) = synthetic_inputs();
        let frame = FrameVersor::identity();
        let atlas =
            build_material_tiles(&seed, None, None, &views, &depths, &frame).expect("atlas");
        assert_eq!(
            (atlas.width, atlas.height, atlas.columns, atlas.rows, atlas.tile_size),
            (2048, 2048, 16, 16, 128)
        );
        assert_eq!(atlas.material_tiles, vec![Some(0), Some(1), Some(2)]);
        let meta = &atlas.metadata;
        assert_eq!(meta["schema"], "rheo-field-materials/1");
        assert_eq!(meta["legacy"], false);
        assert_eq!(meta["layout"]["tile_size"], 128);
        assert_eq!(meta["layout"]["columns"], 16);
        assert_eq!(meta["layout"]["rows"], 16);
        assert_eq!(meta["requested"], 3);
        assert_eq!(meta["retained"], 3);
        assert_eq!(meta["capacity"], 256);
        assert_eq!(meta["overflow"]["dropped"], 0);
        assert_eq!(meta["dropped"].as_array().map(Vec::len), Some(0));
        let materials = meta["materials"].as_array().expect("materials");
        assert_eq!(materials.len(), 3);
        for (index, entry) in materials.iter().enumerate() {
            assert_eq!(entry["material"], index);
            assert_eq!(entry["tile"], index);
        }
        assert_eq!(materials[0]["source"], "observed_plane_samples");
        assert_eq!(materials[1]["source"], "observed_plane_samples");
        assert_eq!(materials[2]["source"], "material_pset_fallback");
        assert!(materials[0]["coverage"].as_f64().unwrap() > 0.2);
        assert!(materials[1]["coverage"].as_f64().unwrap() > 0.2);
        assert_eq!(materials[2]["coverage"], 0.0);
        assert_eq!(meta["material_tile_map"].as_array().unwrap().len(), 3);

        let byte = |tile: usize, x: usize, y: usize| -> u8 {
            let col = tile % atlas.columns;
            let row = tile / atlas.columns;
            atlas.rgba[((row * atlas.tile_size + y) * atlas.width + col * atlas.tile_size + x) * 4]
        };
        let mut min = 255u8;
        let mut max = 0u8;
        for y in 20..108 {
            for x in 20..108 {
                let value = byte(0, x, y);
                min = min.min(value);
                max = max.max(value);
            }
        }
        assert!(max > min + 2, "sampled material tile carries no measured detail");
        for y in 0..atlas.tile_size {
            for x in 0..atlas.tile_size {
                assert_eq!(byte(2, x, y), byte(2, 0, 0), "fallback tile is not flat");
            }
        }
        // Repeat produces the same pixels and structured metadata bytes.
        let again =
            build_material_tiles(&seed, None, None, &views, &depths, &frame).expect("atlas");
        assert_eq!(atlas.rgba, again.rgba);
        assert_eq!(atlas.material_tiles, again.material_tiles);
        assert_eq!(atlas.metadata, again.metadata);
        assert_eq!(
            serde_json::to_string(&atlas.metadata).unwrap(),
            serde_json::to_string(&again.metadata).unwrap()
        );
    }

    #[test]
    fn field_atlas_reports_overflow_explicitly_without_silent_truncation() {
        let (mut seed, views, depths) = synthetic_inputs();
        seed.materials.clear();
        for index in 0..257usize {
            seed.materials.push(SeedMaterial {
                albedo: [index as f32 / 512.0, 0.4, 0.3],
                roughness: 0.5,
                form: (index % 7) as u32,
                weight: 1.0,
            });
        }
        seed.atoms.retain(|atom| atom.material == 0);
        let frame = FrameVersor::identity();
        let atlas =
            build_material_tiles(&seed, None, None, &views, &depths, &frame).expect("atlas");
        let meta = &atlas.metadata;
        assert_eq!(atlas.material_tiles.len(), 257);
        assert_eq!(atlas.material_tiles[255], Some(255));
        assert_eq!(atlas.material_tiles[256], None);
        assert_eq!(meta["requested"], 257);
        assert_eq!(meta["retained"], 256);
        assert_eq!(meta["overflow"]["dropped"], 1);
        assert_eq!(meta["materials"].as_array().unwrap().len(), 256);
        let dropped = meta["dropped"].as_array().expect("dropped entries");
        assert_eq!(dropped.len(), 1);
        assert_eq!(dropped[0]["material"], 256);
        assert!(dropped[0]["tile"].is_null());
        assert_eq!(dropped[0]["reason"], "field_atlas_capacity_exceeded");
        let map = meta["material_tile_map"].as_array().unwrap();
        assert_eq!(map.len(), 257);
        assert!(map[256].is_null());
    }
}
