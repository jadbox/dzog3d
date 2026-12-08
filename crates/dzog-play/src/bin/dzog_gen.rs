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
use rheo_ingest::sfm::{SparseOptions, run as sfm_run};

fn main() {
    if let Err(error) = real_main() {
        eprintln!("dzog-gen: {error}");
        std::process::exit(1);
    }
}

fn real_main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut video: Option<PathBuf> = None;
    let mut out: Option<PathBuf> = None;
    let mut work: Option<PathBuf> = None;
    let mut start = 2.0f64;
    let mut duration = 16.0f64;
    let mut width = 1920usize;
    let mut dense = false;
    let mut fast = false;
    let mut mask_bottom = 0.0f32;
    let mut hfov = 90.0f64;
    let mut fps = 6.0f64;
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
                mask_bottom = args.get(i + 1).and_then(|v| v.parse().ok()).unwrap_or(0.0);
                i += 2;
            }
            "--hfov" => {
                hfov = args.get(i + 1).and_then(|v| v.parse().ok()).unwrap_or(hfov);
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

    // 1) Sparse SfM in-process (ffmpeg extract + COLMAP PINHOLE + BA):
    //    poses and tracks are the Observed scaffold everything else reads.
    // Screen-fixed overlays (HUD, weapon viewmodel) match at zero
    // parallax and poison SfM initialization on gameplay footage
    // (measured: Doom init failure, ledger 8.82). --mask-bottom
    // pre-extracts frames exactly as sfm would, then writes ignore
    // masks (bottom band + centre weapon cone) for COLMAP to exclude.
    let mask_path = if mask_bottom > 0.0 {
        let frames = work.join("frames");
        std::fs::create_dir_all(&frames).map_err(|e| format!("{}: {e}", frames.display()))?;
        let has_frames = std::fs::read_dir(&frames)
            .map(|mut it| it.any(|e| e.is_ok()))
            .unwrap_or(false);
        if !has_frames {
            let height = width * 9 / 16;
            let status = Command::new("ffmpeg")
                .args([
                    "-hide_banner", "-loglevel", "error", "-y",
                    "-ss", &start.to_string(), "-t", &duration.to_string(),
                    "-i", &video.to_string_lossy(),
                    "-vf", &format!("fps={fps},scale={width}:{height}"),
                    "-start_number", "0",
                    &frames.join("%05d.png").to_string_lossy(),
                ])
                .status()
                .map_err(|e| format!("ffmpeg frames: {e}"))?;
            if !status.success() {
                return Err(format!("ffmpeg frame extraction failed: {status}"));
            }
        }
        let masks = work.join("masks");
        std::fs::create_dir_all(&masks).map_err(|e| format!("{}: {e}", masks.display()))?;
        for entry in std::fs::read_dir(&frames).map_err(|e| e.to_string())? {
            let path = entry.map_err(|e| e.to_string())?.path();
            let Some(name) = path.file_name().map(|n| n.to_string_lossy().into_owned()) else {
                continue;
            };
            let img = image::open(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            let (w, h) = (img.width(), img.height());
            let mut mask = image::GrayImage::from_pixel(w, h, image::Luma([255u8]));
            let band_top = ((1.0 - mask_bottom) * h as f32) as u32;
            for y in band_top..h {
                for x in 0..w {
                    mask.put_pixel(x, y, image::Luma([0u8]));
                }
            }
            // Weapon cone: centre-bottom trapezoid above the band.
            for y in (h / 2)..h {
                let half = ((y - h / 2) as f32 / (h / 2) as f32) * (w as f32 * 0.09);
                let cx = w as f32 * 0.5;
                for x in ((cx - half) as i32).max(0) as u32..((cx + half) as i32).min(w as i32) as u32 {
                    mask.put_pixel(x, y, image::Luma([0u8]));
                }
            }
            mask.save(masks.join(&name))
                .map_err(|e| format!("mask {name}: {e}"))?;
        }
        eprintln!("dzog-gen: HUD masks in {}", masks.display());
        Some(masks)
    } else {
        None
    };

    let options = SparseOptions {
        video: Some(video.clone()),
        work: work.clone(),
        mask_path,
        start,
        duration,
        fps,
        width,
        hfov,
        gauge: rheo_evidence::Gauge {
            scale_m_per_unit: 1.0,
            camera_height_m: 1.6,
        },
        ..Default::default()
    };
    let stage_t0 = std::time::Instant::now();
    let stats = sfm_run(&options, stem.clone())?;
    eprintln!(
        "dzog-gen: sfm {} frames, {} registered, model {} ({:.1}s)",
        stats.frames,
        stats.registered,
        stats.model.display(),
        stage_t0.elapsed().as_secs_f64()
    );
    // Honesty guard: a bundle seeded from a failed registration is an
    // empty world with a meaningless gauge (measured: Doom mouse-look
    // registered 2/117 and gauged 2571 m/unit). Refuse loudly instead.
    if stats.registered * 2 < stats.frames {
        return Err(format!(
            "sfm registered only {}/{} frames (rotation-dominated or low-parallax footage?): \
             pick a translating window or denser capture",
            stats.registered, stats.frames
        ));
    }
    let mut evidence = stats.evidence;

    // 2) Upright: gravity +Y from the dominant plane, oriented toward the
    //    observers (one rigid rotation of the whole record).
    let stage_t0 = std::time::Instant::now();
    upright(&mut evidence)?;
    eprintln!("dzog-gen: upright ({:.1}s)", stage_t0.elapsed().as_secs_f64());

    // 3) Gauge: meters per raw unit from the observer-height law
    //    (median camera height above the p5 ground = 1.6 m).
    let scale = gauge_scale(&evidence)?;
    evidence.gauge.scale_m_per_unit = scale;
    eprintln!("dzog-gen: gauge scale {scale:.4} m/unit");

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
        let python = std::env::var("DZOG_GEN_PYTHON")
            .unwrap_or_else(|_| {
                std::env::var("HOME")
                    .map(|h| format!("{h}/.venvs/depthpro/bin/python"))
                    .unwrap_or_else(|_| "python3".into())
            });
        run_logged(
            &python,
            &[repo.join("scripts/dp2_depth_all.py").to_string_lossy().into_owned(), work.to_string_lossy().into_owned()],
            &repo,
        )?;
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
    println!("dzog-gen: wrote {} from {}", out.display(), video.display());
    Ok(())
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
fn apply3(r: &[[f32; 3]; 3], p: [f32; 3]) -> [f32; 3] {
    [
        r[0][0] * p[0] + r[0][1] * p[1] + r[0][2] * p[2],
        r[1][0] * p[0] + r[1][1] * p[1] + r[1][2] * p[2],
        r[2][0] * p[0] + r[2][1] * p[1] + r[2][2] * p[2],
    ]
}
/// PGA point embedding: e0 - x e023 + y e013 + z e012. Signs pinned by
/// the unit tests below (rotor z +90° must map x→y, y→−x, z→z) — the
/// convention is measured, not assumed.
fn point_mv(p: [f32; 3]) -> Pga3 {
    let mut blades = [0.0f32; rheo_algebra::pga::PGA_BLADES];
    blades[rheo_algebra::pga::P_E0] = 1.0;
    blades[rheo_algebra::pga::P_E023] = -p[0];
    blades[rheo_algebra::pga::P_E013] = p[1];
    blades[rheo_algebra::pga::P_E012] = p[2];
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
        m.blades[P_E012] / w,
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
            pc[1] / pc[2] * k.fy + k.cy,
        ],
    ))
}

#[allow(dead_code)]
fn _path_unused(p: &Path) -> bool {
    p.exists()
}

#[cfg(test)]
mod motor_tests {
    use super::*;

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
    fn quat_rotor_roundtrip() {
        let q = [0.7071068f32, 0.0, 0.7071068, 0.0];
        let back = rotor_to_quat(&quat_to_rotor(q));
        let dot: f32 = q.iter().zip(&back).map(|(a, b)| a * b).sum::<f32>().abs();
        assert!((dot - 1.0).abs() < 1e-5, "roundtrip dot {dot}");
    }
}
