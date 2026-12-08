//! dzog-solve: energy-as-loss field solver on one support (10.9, book
//! §15.7/§15.10). Cameras are PGA motors (rheo-algebra); each round is one
//! whole-field transformation T: depth evidence moves surfels by the meet
//! of the viewing ray (PGA line) with the depth-offset tangent plane,
//! photometric evidence relaxes colors, kNN Laplacian smooths form.
//! Every round is a valid state (anytime): field_out.bin is rewritten
//! atomically per round and scored only through observer projections
//! (holdout splat proxy here; renderer gate is acceptance, external).
//!
//! usage: dzog-solve <workdir> [--rounds N] [--scale M] [--smooth F]
//!        [--round-offset N] [--radius M] [--gain F]

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use rheo_algebra::pga::{Plane3, Pga3, Ray3};

type V3 = [f32; 3];

fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn scale(a: V3, s: f32) -> V3 {
    [a[0] * s, a[1] * s, a[2] * s]
}
fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn norm(a: V3) -> f32 {
    dot(a, a).sqrt()
}
fn unit(a: V3) -> V3 {
    let n = norm(a).max(1e-12);
    scale(a, 1.0 / n)
}

// --- PGA embedding (conventions pinned by dzog-gen unit tests) ---

fn point_mv(p: V3) -> Pga3 {
    // NOTE z sign flipped vs dzog-gen's embedding: measured motor
    // action here is D·R·D (D = diag(1,1,-1)) with dzog-gen's signs —
    // invisible under z-rotations (all dzog-gen's test pins), wrong
    // for general axes. Pinned by rotor_matrix_matches_quat_rotation.
    let mut blades = [0.0f32; rheo_algebra::pga::PGA_BLADES];
    blades[rheo_algebra::pga::P_E0] = 1.0;
    blades[rheo_algebra::pga::P_E023] = -p[0];
    blades[rheo_algebra::pga::P_E013] = p[1];
    blades[rheo_algebra::pga::P_E012] = -p[2];
    Pga3 { blades }
}

fn mv_point(m: &Pga3) -> V3 {
    use rheo_algebra::pga::{P_E0, P_E012, P_E013, P_E023};
    let w = m.blades[P_E0];
    if w.abs() < 1e-12 {
        return [0.0, 0.0, 0.0];
    }
    [
        -m.blades[P_E023] / w,
        m.blades[P_E013] / w,
        -m.blades[P_E012] / w,
    ]
}

fn quat_to_rotor(q: [f32; 4]) -> Pga3 {
    let n = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt().max(1e-12);
    let (w, x, y, z) = (q[0] / n, q[1] / n, q[2] / n, q[3] / n);
    let s = (x * x + y * y + z * z).sqrt();
    if s < 1e-9 {
        return Pga3::identity();
    }
    Pga3::rotor(unit([x / s, y / s, z / s]), 2.0 * w.clamp(-1.0, 1.0).acos())
        .unwrap_or_else(Pga3::identity)
}

/// World->camera rotation matrix extracted from the camera's PGA rotor
/// (the motor owns the convention; the matrix is its action on basis
/// points, per-point cost stays a matvec).
fn rotor_matrix(q: [f32; 4]) -> [[f32; 3]; 3] {
    let r = quat_to_rotor(q);
    let col = |e: V3| mv_point(&r.sandwich(&point_mv(e)));
    let (cx, cy, cz) = (
        col([1.0, 0.0, 0.0]),
        col([0.0, 1.0, 0.0]),
        col([0.0, 0.0, 1.0]),
    );
    [
        [cx[0], cy[0], cz[0]],
        [cx[1], cy[1], cz[1]],
        [cx[2], cy[2], cz[2]],
    ]
}

fn mat_t_vec(m: &[[f32; 3]; 3], v: V3) -> V3 {
    [
        m[0][0] * v[0] + m[1][0] * v[1] + m[2][0] * v[2],
        m[0][1] * v[0] + m[1][1] * v[1] + m[2][1] * v[2],
        m[0][2] * v[0] + m[1][2] * v[1] + m[2][2] * v[2],
    ]
}

// --- IO ---

struct Evidence {
    fx: f32,
    fy: f32,
    cx: f32,
    cy: f32,
    w: usize,
    h: usize,
    gauge: f32,
    fit: Vec<Cam>,
    hold: Vec<Cam>,
}

struct Cam {
    name: String,
    center: V3, // evidence units
    rot: [[f32; 3]; 3],
}

fn load_evidence(work: &Path, scale_override: Option<f32>) -> Result<Evidence, String> {
    let path = work.join("evidence.json");
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{e}"))?;
    let v: serde_json::Value = serde_json::from_str(&text).map_err(|e| format!("{e}"))?;
    let k = &v["intrinsics"];
    let g = v["gauge"]["scale_m_per_unit"].as_f64().unwrap_or(1.0) as f32;
    let mut fit = Vec::new();
    let mut hold = Vec::new();
    for c in v["cameras"].as_array().ok_or("evidence.cameras")? {
        let q = c["quaternion"].as_array().ok_or("quaternion")?;
        let ctr = c["center"].as_array().ok_or("center")?;
        let cam = Cam {
            name: c["name"].as_str().unwrap_or("").to_string(),
            center: [
                ctr[0].as_f64().unwrap_or(0.0) as f32,
                ctr[1].as_f64().unwrap_or(0.0) as f32,
                ctr[2].as_f64().unwrap_or(0.0) as f32,
            ],
            rot: rotor_matrix([
                q[0].as_f64().unwrap_or(1.0) as f32,
                q[1].as_f64().unwrap_or(0.0) as f32,
                q[2].as_f64().unwrap_or(0.0) as f32,
                q[3].as_f64().unwrap_or(0.0) as f32,
            ]),
        };
        match c["split"].as_str() {
            Some("fit") => fit.push(cam),
            Some("holdout") => hold.push(cam),
            _ => {}
        }
    }
    Ok(Evidence {
        fx: k["fx"].as_f64().unwrap_or(1.0) as f32,
        fy: k["fy"].as_f64().unwrap_or(1.0) as f32,
        cx: k["cx"].as_f64().unwrap_or(0.0) as f32,
        cy: k["cy"].as_f64().unwrap_or(0.0) as f32,
        w: k["width"].as_f64().unwrap_or(0.0) as usize,
        h: k["height"].as_f64().unwrap_or(0.0) as usize,
        gauge: scale_override.unwrap_or(g),
        fit,
        hold,
    })
}

fn load_depth(path: &Path) -> Result<(usize, usize, Vec<f32>), String> {
    let raw = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    if raw.len() < 10 || &raw[..6] != b"\x93NUMPY" {
        return Err(format!("{}: not npy", path.display()));
    }
    let (hdr_off, data_off) = match raw[6] {
        1 => (
            10usize,
            10 + u16::from_le_bytes([raw[8], raw[9]]) as usize,
        ),
        2 | 3 => {
            let n = u32::from_le_bytes([raw[8], raw[9], raw[10], raw[11]]) as usize;
            (12usize, 12 + n)
        }
        other => return Err(format!("npy version {other}")),
    };
    let hdr = String::from_utf8_lossy(&raw[hdr_off..data_off]).to_string();
    let nums: Vec<usize> = hdr
        .split(|c: char| !c.is_ascii_digit())
        .filter(|s| !s.is_empty())
        .filter_map(|s| s.parse().ok())
        .collect();
    if nums.len() < 2 {
        return Err(format!("{}: bad shape {hdr}", path.display()));
    }
    let (h, w) = (nums[0], nums[1]);
    let data: Vec<f32> = raw[data_off..]
        .chunks_exact(4)
        .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect();
    if data.len() < h * w {
        return Err(format!("{}: truncated", path.display()));
    }
    Ok((w, h, data))
}

fn load_rgb(work: &Path, ev: &Evidence, name: &str) -> Result<Vec<[f32; 3]>, String> {
    let path = work.join("frames").join(name);
    let img = image::open(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let img = if img.width() as usize == ev.w && img.height() as usize == ev.h {
        img.to_rgb8()
    } else {
        img.resize_exact(ev.w as u32, ev.h as u32, image::imageops::FilterType::Triangle)
            .to_rgb8()
    };
    Ok(img
        .pixels()
        .map(|p| [p[0] as f32, p[1] as f32, p[2] as f32])
        .collect())
}

struct Field {
    p: Vec<V3>,
    c: Vec<V3>,
    nrm: Vec<V3>,
}

fn load_field(path: &Path) -> Result<Field, String> {
    let raw = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    if raw.len() < 12 || &raw[..7] != b"FSTATE1" {
        return Err(format!("{}: bad magic (run dp2_export_field.py)", path.display()));
    }
    let n = u32::from_le_bytes([raw[7], raw[8], raw[9], raw[10]]) as usize;
    let f32s: Vec<f32> = raw[11..]
        .chunks_exact(4)
        .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect();
    if f32s.len() < 9 * n {
        return Err("field truncated".into());
    }
    let take = |off: usize| -> Vec<V3> {
        (0..n)
            .map(|i| {
                [
                    f32s[off + 3 * i],
                    f32s[off + 3 * i + 1],
                    f32s[off + 3 * i + 2],
                ]
            })
            .collect()
    };
    Ok(Field {
        p: take(0),
        c: take(3 * n),
        nrm: take(6 * n),
    })
}

fn save_field(path: &Path, f: &Field) -> Result<(), String> {
    let tmp = path.with_extension("tmp");
    {
        let mut bytes = Vec::with_capacity(11 + 36 * f.p.len());
        bytes.extend_from_slice(b"FSTATE1");
        bytes.extend_from_slice(&(f.p.len() as u32).to_le_bytes());
        for v in [&f.p, &f.c, &f.nrm] {
            for p in v.iter() {
                for x in p {
                    bytes.extend_from_slice(&x.to_le_bytes());
                }
            }
        }
        std::fs::write(&tmp, &bytes).map_err(|e| format!("{e}"))?;
    }
    std::fs::rename(&tmp, path).map_err(|e| format!("{e}"))?;
    Ok(())
}

// --- solver ---

fn project(ev: &Evidence, cam: &Cam, p: V3, ctr_m: V3) -> Option<(V3, usize, usize)> {
    let rel = sub(p, ctr_m);
    let pc = [
        cam.rot[0][0] * rel[0] + cam.rot[0][1] * rel[1] + cam.rot[0][2] * rel[2],
        cam.rot[1][0] * rel[0] + cam.rot[1][1] * rel[1] + cam.rot[1][2] * rel[2],
        cam.rot[2][0] * rel[0] + cam.rot[2][1] * rel[1] + cam.rot[2][2] * rel[2],
    ];
    if pc[2] <= 0.2 {
        return None;
    }
    let u = (pc[0] / pc[2] * ev.fx + ev.cx).round() as i64;
    let v = (pc[1] / pc[2] * ev.fy + ev.cy).round() as i64;
    if u < 0 || v < 0 || u as usize >= ev.w || v as usize >= ev.h {
        return None;
    }
    Some((pc, u as usize, v as usize))
}

fn holdout_score(
    work: &Path,
    ev: &Evidence,
    f: &Field,
) -> Result<(f32, f32), String> {
    let mut maes = Vec::new();
    let mut covs = Vec::new();
    for cam in &ev.hold {
        let gt = load_rgb(work, ev, &cam.name)?;
        let ctr_m = scale(cam.center, ev.gauge);
        let mut hits: Vec<(f32, usize, usize, usize)> = Vec::new();
        for (i, p) in f.p.iter().enumerate() {
            if let Some((pc, u, v)) = project(ev, cam, *p, ctr_m) {
                hits.push((pc[2], u, v, i));
            }
        }
        hits.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
        let mut img = vec![[0.0f32; 3]; ev.w * ev.h];
        let mut covered = vec![false; ev.w * ev.h];
        for &(_, u, v, i) in &hits {
            for dy in -2i64..=2 {
                for dx in -2i64..=2 {
                    let (uu, vv) = (u as i64 + dx, v as i64 + dy);
                    if uu < 0 || vv < 0 || uu as usize >= ev.w || vv as usize >= ev.h {
                        continue;
                    }
                    let k = vv as usize * ev.w + uu as usize;
                    img[k] = f.c[i];
                    covered[k] = true;
                }
            }
        }
        let (mut se, mut cnt) = (0.0f64, 0u64);
        for k in 0..covered.len() {
            if covered[k] {
                for ch in 0..3 {
                    se += (img[k][ch] - gt[k][ch]).abs() as f64;
                }
                cnt += 1;
            }
        }
        if cnt > 100 {
            maes.push((se / (cnt as f64 * 3.0)) as f32);
            covs.push(cnt as f32 / (ev.w * ev.h) as f32);
        }
    }
    if maes.is_empty() {
        return Ok((f32::INFINITY, 0.0));
    }
    Ok((
        maes.iter().sum::<f32>() / maes.len() as f32,
        covs.iter().sum::<f32>() / covs.len() as f32,
    ))
}

fn laplacian_smooth(p: &mut [V3], weight: f32) {
    let cell = 0.25f32;
    let mut grid: HashMap<(i32, i32, i32), Vec<u32>> = HashMap::new();
    for (i, pt) in p.iter().enumerate() {
        let key = (
            (pt[0] / cell).floor() as i32,
            (pt[1] / cell).floor() as i32,
            (pt[2] / cell).floor() as i32,
        );
        grid.entry(key).or_default().push(i as u32);
    }
    let mut delta = vec![[0.0f32; 3]; p.len()];
    for (i, pt) in p.iter().enumerate() {
        let base = (
            (pt[0] / cell).floor() as i32,
            (pt[1] / cell).floor() as i32,
            (pt[2] / cell).floor() as i32,
        );
        // True kNN (k=8): the Python law's tight neighborhood, not a
        // fixed-radius mean (radius means clump dense foliage).
        let mut cand: Vec<(f32, u32)> = Vec::new();
        for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    if let Some(members) = grid.get(&(base.0 + dx, base.1 + dy, base.2 + dz)) {
                        for &j in members {
                            if j as usize == i {
                                continue;
                            }
                            let d = sub(p[j as usize], *pt);
                            let d2 = dot(d, d);
                            if d2 < 0.25 {
                                cand.push((d2, j));
                            }
                        }
                    }
                }
            }
        }
        let keep = cand.len().min(8);
        if keep < cand.len() {
            cand.select_nth_unstable_by(keep, |a, b| {
                a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal)
            });
        }
        let (mut sum, mut cnt) = ([0.0f32; 3], 0u32);
        for &(_, j) in &cand[..keep] {
            sum = add(sum, p[j as usize]);
            cnt += 1;
        }
        if cnt > 0 {
            delta[i] = scale(sub(scale(sum, 1.0 / cnt as f32), *pt), weight);
        }
    }
    for i in 0..p.len() {
        p[i] = add(p[i], delta[i]);
    }
}

/// One whole-field transformation (Jacobi sweep over fit views).
fn evolve_round(
    work: &Path,
    ev: &Evidence,
    f: &mut Field,
    step: f32,
    smooth: f32,
) -> Result<(), String> {
    let n = f.p.len();
    let mut moves = vec![[0.0f32; 3]; n];
    let mut wsum = vec![0.0f32; n];
    for cam in &ev.fit {
        let depth_path = {
            let file = cam.name.rsplit('/').next().unwrap_or(&cam.name);
            let stem = file.split('.').next().unwrap_or(file);
            work.join("dp2_depth").join(format!("{stem}.npy"))
        };
        let (dw, dh, depth) = load_depth(&depth_path)?;
        let gt = load_rgb(work, ev, &cam.name)?;
        let ctr_m = scale(cam.center, ev.gauge);
        let mut hits: Vec<(f32, usize, usize, usize)> = Vec::with_capacity(n);
        for (i, p) in f.p.iter().enumerate() {
            if let Some((pc, u, v)) = project(ev, cam, *p, ctr_m) {
                hits.push((pc[2], u, v, i));
            }
        }
        hits.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
        let mut seen_px: Vec<bool> = vec![false; ev.w * ev.h];
        for &(z, u, v, i) in &hits {
            let px = v * ev.w + u;
            if seen_px[px] {
                continue;
            }
            seen_px[px] = true;
            if u >= dw || v >= dh {
                continue;
            }
            let obs = depth[v * dw + u];
            if !(obs.is_finite() && obs > 0.2 && obs < 80.0) {
                continue;
            }
            // Photo term (form ratio): relax color toward observed.
            f.c[i] = [
                0.7 * f.c[i][0] + 0.3 * gt[px][0],
                0.7 * f.c[i][1] + 0.3 * gt[px][1],
                0.7 * f.c[i][2] + 0.3 * gt[px][2],
            ];
            // Depth term as PGA meet: viewing ray (line through camera
            // center and surfel) meets the tangent plane offset by the
            // depth residual along the ray. Grazing incidence falls
            // back to the ray-scaled target point.
            let delta = (obs - z).clamp(-0.3, 0.3);
            let target = add(f.p[i], scale(sub(f.p[i], ctr_m), delta / z.max(1e-6)));
            let meet = meet_ray_plane(ctr_m, f.p[i], f.nrm[i], target);
            moves[i] = add(moves[i], sub(meet, f.p[i]));
            wsum[i] += 1.0;
        }
    }
    for i in 0..n {
        if wsum[i] > 0.0 {
            f.p[i] = add(f.p[i], scale(moves[i], step / wsum[i]));
        }
    }
    if smooth > 0.0 {
        laplacian_smooth(&mut f.p, smooth);
    }
    Ok(())
}

fn meet_ray_plane(center: V3, p: V3, nrm: V3, target: V3) -> V3 {
    let ray = match Ray3::new(center, sub(p, center)) {
        Some(r) => r,
        None => return target,
    };
    let plane = match Plane3::new(unit(nrm), -dot(unit(nrm), target)) {
        Some(pl) => pl,
        None => return target,
    };
    let dir = ray.direction();
    let denom = dot(plane.normal, dir);
    if denom.abs() < 0.2 {
        return target;
    }
    let t = -plane.signed_distance(ray.origin()) / denom;
    ray.at(t)
}

// --- section emit (surfel quads, DMESH1) ---

fn emit_section(
    work: &Path,
    ev: &Evidence,
    f: &Field,
    radius: f32,
    gain: f32,
) -> Result<PathBuf, String> {
    let frame_path = work.join("frame.json");
    let text = std::fs::read_to_string(&frame_path).map_err(|e| format!("{e}"))?;
    let fr: serde_json::Value = serde_json::from_str(&text).map_err(|e| format!("{e}"))?;
    let rot = fr["rotation"].as_array().ok_or("frame.rotation")?;
    let rmat: [[f32; 3]; 3] = std::array::from_fn(|i| {
        std::array::from_fn(|j| rot[i][j].as_f64().unwrap_or(0.0) as f32)
    });
    let fscale = fr["scale"].as_f64().unwrap_or(1.0) as f32;
    let origin: V3 = [
        fr["origin"][0].as_f64().unwrap_or(0.0) as f32,
        fr["origin"][1].as_f64().unwrap_or(0.0) as f32,
        fr["origin"][2].as_f64().unwrap_or(0.0) as f32,
    ];
    let to_world = |p_m: V3| -> V3 {
        let eu = scale(p_m, 1.0 / ev.gauge);
        let r = [
            rmat[0][0] * eu[0] + rmat[0][1] * eu[1] + rmat[0][2] * eu[2],
            rmat[1][0] * eu[0] + rmat[1][1] * eu[1] + rmat[1][2] * eu[2],
            rmat[2][0] * eu[0] + rmat[2][1] * eu[1] + rmat[2][2] * eu[2],
        ];
        scale(sub(r, origin), fscale)
    };
    let dir_world = |d: V3| -> V3 {
        unit([
            rmat[0][0] * d[0] + rmat[0][1] * d[1] + rmat[0][2] * d[2],
            rmat[1][0] * d[0] + rmat[1][1] * d[1] + rmat[1][2] * d[2],
            rmat[2][0] * d[0] + rmat[2][1] * d[1] + rmat[2][2] * d[2],
        ])
    };
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"DMESH1");
    bytes.extend_from_slice(&((2 * f.p.len()) as u32).to_le_bytes());
    for i in 0..f.p.len() {
        let n = unit(f.nrm[i]);
        let helper: V3 = if n[1].abs() < 0.9 {
            [0.0, 1.0, 0.0]
        } else {
            [1.0, 0.0, 0.0]
        };
        let t1 = unit(cross(n, helper));
        let t2 = cross(n, t1);
        let p = f.p[i];
        let c00 = to_world(sub(sub(p, scale(t1, radius)), scale(t2, radius)));
        let c10 = to_world(sub(add(p, scale(t1, radius)), scale(t2, radius)));
        let c11 = to_world(add(add(p, scale(t1, radius)), scale(t2, radius)));
        let c01 = to_world(add(sub(p, scale(t1, radius)), scale(t2, radius)));
        let wn = dir_world(n);
        let class = if wn[1] > 0.5 {
            3.25
        } else if wn[1] < -0.5 {
            1.60
        } else {
            1.0
        };
        // Exact inverse of the observed-triangle response with sRGB
        // linearization (encode measured: display ~= linear^(1/2.2)).
        let col: [f32; 3] = std::array::from_fn(|ch| {
            let lin = (f.c[i][ch] / 255.0).clamp(0.0, 1.0).powf(2.2);
            (lin * gain / (0.30 * class)).clamp(0.0, 8.0)
        });
        for tri in [[c00, c10, c11], [c00, c11, c01]] {
            for vtx in tri {
                for x in vtx {
                    bytes.extend_from_slice(&x.to_le_bytes());
                }
            }
            for x in col {
                bytes.extend_from_slice(&x.to_le_bytes());
            }
        }
    }
    let out = work.join("mesh_section_solve.bin");
    std::fs::write(&out, &bytes).map_err(|e| format!("{e}"))?;
    Ok(out)
}

fn main() {
    if let Err(e) = run() {
        eprintln!("dzog-solve: {e}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().collect();
    let mut it = args.iter().skip(1);
    let work_s = it.next().ok_or("usage: dzog-solve <workdir> [--rounds N] [--scale M] [--smooth F] [--round-offset N] [--radius M] [--gain F] [--emit-section]")?;
    let work = PathBuf::from(work_s);
    let mut rounds = 3usize;
    let mut scale_override: Option<f32> = None;
    let mut smooth = 0.25f32;
    let mut offset = 0usize;
    let mut radius = 0.12f32;
    let mut gain = 1.0f32;
    let mut emit = false;
    let mut i = 2usize;
    while i < args.len() {
        let next = |args: &[String], i: &mut usize| -> Result<String, String> {
            *i += 1;
            args.get(*i).cloned().ok_or("missing value".to_string())
        };
        match args[i].as_str() {
            "--rounds" => rounds = next(&args, &mut i)?.parse().map_err(|_| "rounds")?,
            "--scale" => scale_override = Some(next(&args, &mut i)?.parse().map_err(|_| "scale")?),
            "--smooth" => smooth = next(&args, &mut i)?.parse().map_err(|_| "smooth")?,
            "--round-offset" => offset = next(&args, &mut i)?.parse().map_err(|_| "offset")?,
            "--radius" => radius = next(&args, &mut i)?.parse().map_err(|_| "radius")?,
            "--gain" => gain = next(&args, &mut i)?.parse().map_err(|_| "gain")?,
            "--emit-section" => emit = true,
            other => return Err(format!("unknown arg {other}")),
        }
        i += 1;
    }
    let ev = load_evidence(&work, scale_override)?;
    let mut f = load_field(&work.join("field_in.bin"))?;
    println!("dzog-solve: {} surfels, fit {} hold {}", f.p.len(), ev.fit.len(), ev.hold.len());
    let (mae0, cov0) = holdout_score(&work, &ev, &f)?;
    println!("round 0: holdout splat MAE [proxy] {:.2} cov {:.3}", mae0, cov0);
    for r in 1..=rounds {
        let t0 = std::time::Instant::now();
        let step = 0.7f32 * 0.65f32.powi((offset + r - 1) as i32);
        evolve_round(&work, &ev, &mut f, step, smooth)?;
        let (mae, cov) = holdout_score(&work, &ev, &f)?;
        save_field(&work.join("field_out.bin"), &f)?;
        println!(
            "round {}: holdout splat MAE [proxy] {:.2} cov {:.3} ({:.1}s, step {:.3})",
            r, mae, cov,
            t0.elapsed().as_secs_f32(), step
        );
    }
    if emit {
        let out = emit_section(&work, &ev, &f, radius, gain)?;
        println!("section: {}", out.display());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotor_matrix_matches_quat_rotation() {
        // quat_rotation (rheo_measure.py): dc = R @ d for [w,x,y,z].
        let q = [0.5f32, 0.5, 0.5, 0.5];
        let (w, x, y, z) = (q[0], q[1], q[2], q[3]);
        let expect = [
            1.0 - 2.0 * (y * y + z * z),
            2.0 * (x * y - z * w),
            2.0 * (x * z + y * w),
            2.0 * (x * y + z * w),
            1.0 - 2.0 * (x * x + z * z),
            2.0 * (y * z - x * w),
            2.0 * (x * z - y * w),
            2.0 * (y * z + x * w),
            1.0 - 2.0 * (x * x + y * y),
        ];
        let m = rotor_matrix(q);
        let flat: Vec<f32> = m.iter().flatten().copied().collect();
        for i in 0..9 {
            assert!((flat[i] - expect[i]).abs() < 1e-5, "blade {i}: {} vs {}", flat[i], expect[i]);
        }
    }

    #[test]
    fn meet_ray_offset_plane() {
        // Ray +x from origin meets plane x=2 (normal x, offset -2) at t=2.
        let p = meet_ray_plane([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 0.0, 0.0], [2.0, 0.0, 0.0]);
        assert!((p[0] - 2.0).abs() < 1e-5 && p[1].abs() < 1e-5, "{p:?}");
    }
}
