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

#[derive(Clone)]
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
        // DZOG_FIT_ALL=1: product fit — every registered frame is a fit
        // view (the evidence split designates measurement picks only;
        // shipping a bundle that ignores held-out footage was the Q2
        // coverage-hole bug class, ledger 9.41).
        let fit_all = std::env::var_os("DZOG_FIT_ALL").is_some();
        match c["split"].as_str() {
            Some("fit") => fit.push(cam),
            Some("holdout") => {
                hold.push(cam.clone());
                if fit_all {
                    fit.push(cam);
                }
            }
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
    // Shape from the 'shape' tuple only (descr digits polluted the old
    // parse: float16 files read as h=2 garbage, silently killing the
    // depth term in every Rust evolution — measured 2026-12-08).
    let shape_at = hdr.find("shape").ok_or("npy: no shape")?;
    let nums: Vec<usize> = hdr[shape_at..]
        .split(|c: char| !c.is_ascii_digit())
        .filter(|s| !s.is_empty())
        .filter_map(|s| s.parse().ok())
        .collect();
    if nums.len() < 2 {
        return Err(format!("{}: bad shape {hdr}", path.display()));
    }
    let (h, w) = (nums[0], nums[1]);
    let half_to_f32 = |bits: u16| -> f32 {
        let sign = ((bits >> 15) & 1) as u32;
        let exp = ((bits >> 10) & 0x1f) as i32;
        let frac = (bits & 0x3ff) as u32;
        let fbits = if exp == 0 {
            if frac == 0 {
                sign << 31
            } else {
                // subnormal: normalize
                let mut e = -14i32;
                let mut f = frac;
                while f & 0x400 == 0 {
                    f <<= 1;
                    e -= 1;
                }
                (sign << 31) | (((e + 127) as u32) << 23) | ((f & 0x3ff) << 13)
            }
        } else if exp == 31 {
            (sign << 31) | (0xff << 23) | (frac << 13)
        } else {
            (sign << 31) | (((exp - 15 + 127) as u32) << 23) | (frac << 13)
        };
        f32::from_bits(fbits)
    };
    let data: Vec<f32> = if hdr.contains("<f2") {
        raw[data_off..]
            .chunks_exact(2)
            .map(|c| half_to_f32(u16::from_le_bytes([c[0], c[1]])))
            .collect()
    } else {
        raw[data_off..]
            .chunks_exact(4)
            .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
            .collect()
    };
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

#[derive(Clone)]
struct Field {
    p: Vec<V3>,
    c: Vec<V3>,
    nrm: Vec<V3>,
    /// View-dependent lobe: color(dir) = c + spec * max(dir·n, 0),
    /// dir = unit vector surfel->camera. FSTATE2 only (zeros in v1).
    spec: Vec<V3>,
}

fn load_field(path: &Path) -> Result<Field, String> {
    let raw = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let v2 = raw.len() >= 7 && &raw[..7] == b"FSTATE2";
    if raw.len() < 12 || !(v2 || &raw[..7] == b"FSTATE1") {
        return Err(format!("{}: bad magic (run dp2_export_field.py)", path.display()));
    }
    let n = u32::from_le_bytes([raw[7], raw[8], raw[9], raw[10]]) as usize;
    let f32s: Vec<f32> = raw[11..]
        .chunks_exact(4)
        .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect();
    if f32s.len() < 9 * n || (v2 && f32s.len() < 12 * n) {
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
        spec: if v2 { take(9 * n) } else { vec![[0.0; 3]; n] },
    })
}

fn save_field(path: &Path, f: &Field) -> Result<(), String> {
    let tmp = path.with_extension("tmp");
    {
        let mut bytes = Vec::with_capacity(11 + 48 * f.p.len());
        bytes.extend_from_slice(b"FSTATE2");
        bytes.extend_from_slice(&(f.p.len() as u32).to_le_bytes());
        for v in [&f.p, &f.c, &f.nrm, &f.spec] {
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

fn score_cams(
    work: &Path,
    ev: &Evidence,
    f: &Field,
    cams: &[Cam],
    full_frame: bool,
) -> Result<(f32, f32), String> {
    let mut maes = Vec::new();
    let mut covs = Vec::new();
    for cam in cams {
        let gt = load_rgb(work, ev, &cam.name)?;
        let ctr_m = scale(cam.center, ev.gauge);
        let mut hits: Vec<(f32, usize, usize, usize)> = Vec::new();
        for (i, p) in f.p.iter().enumerate() {
            if let Some((pc, u, v)) = project(ev, cam, *p, ctr_m) {
                hits.push((pc[2], u, v, i));
            }
        }
        hits.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
        // View-dependent color per hit: c + spec * max(v·n, 0).
        let hit_cols: Vec<V3> = hits
            .iter()
            .map(|&(_, _, _, i)| {
                let t = dot(unit(sub(ctr_m, f.p[i])), f.nrm[i]).clamp(0.0, 1.0);
                [
                    f.c[i][0] + f.spec[i][0] * t,
                    f.c[i][1] + f.spec[i][1] * t,
                    f.c[i][2] + f.spec[i][2] * t,
                ]
            })
            .collect();
        let mut img = vec![[0.0f32; 3]; ev.w * ev.h];
        let mut covered = vec![false; ev.w * ev.h];
        let mut zbuf = vec![8.0f32; ev.w * ev.h];
        for (hi, &(z, u, v, i)) in hits.iter().enumerate() {
            for dy in -2i64..=2 {
                for dx in -2i64..=2 {
                    let (uu, vv) = (u as i64 + dx, v as i64 + dy);
                    if uu < 0 || vv < 0 || uu as usize >= ev.w || vv as usize >= ev.h {
                        continue;
                    }
                    let k = vv as usize * ev.w + uu as usize;
                    img[k] = hit_cols[hi];
                    covered[k] = true;
                    zbuf[k] = z;
                }
            }
        }
        // Fit energy (full_frame): depth-weighted MAE — near-field
        // pixels dominate the march gate (river murk lives at grazing
        // near-bank angles where splat proxy is indifferent). Weight
        // w(z) = 1/(1+z/2); uncovered depth prior z=8 (w=0.2).
        let (mut se, mut cnt, mut wsum) = (0.0f64, 0u64, 0.0f64);
        for k in 0..covered.len() {
            if covered[k] || full_frame {
                let w = if full_frame {
                    1.0 / (1.0 + zbuf[k] as f64 / 2.0)
                } else {
                    1.0
                };
                for ch in 0..3 {
                    se += w * (img[k][ch] - gt[k][ch]).abs() as f64;
                }
                wsum += w;
                cnt += 1;
            }
        }
        if cnt > 100 {
            let denom = if full_frame { wsum } else { cnt as f64 };
            maes.push((se / (denom * 3.0)) as f32);
            covs.push(
                covered.iter().filter(|&&c| c).count() as f32 / (ev.w * ev.h) as f32,
            );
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

fn laplacian_smooth(p: &mut [V3], nrm: &[V3], weight: f32) {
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
        // Normal-aware (edge-preserving): neighbors across a crease
        // (normal agreement < 0.3) don't smooth; tangent neighbors
        // weight by agreement^2. Preserves bank/post edges that the
        // plain Laplacian blurs into murk.
        let (mut sum, mut wsum) = ([0.0f32; 3], 0.0f32);
        for &(_, j) in &cand[..keep] {
            let dn = dot(nrm[i], nrm[j as usize]);
            if dn < 0.3 {
                continue;
            }
            let w = dn * dn;
            sum = add(sum, scale(p[j as usize], w));
            wsum += w;
        }
        if wsum > 0.0 {
            delta[i] = scale(sub(scale(sum, 1.0 / wsum), *pt), weight);
        }
    }
    for i in 0..p.len() {
        p[i] = add(p[i], delta[i]);
    }
}

/// Whole-field descent direction (Jacobi sweep over fit views):
/// mean depth-meet offsets + photo/spec mean errors + Laplacian
/// smoothing target, all as one direction field. The caller line-
/// searches along it against fit-view projection energy (energy-
/// as-loss; no step schedule magic numbers).
fn compute_direction(
    work: &Path,
    ev: &Evidence,
    f: &Field,
    smooth: f32,
) -> Result<(Vec<V3>, Vec<V3>, Vec<V3>), String> {
    let n = f.p.len();
    // Contact-graph smoothing (env DZOG_CONTACT_SMOOTH): neighbors by
    // co-visibility (image-adjacent front-most in some fit view) —
    // the book's contact matrix: relations first, container distance
    // never. Smoothing across occlusion boundaries cannot happen
    // because occluding/occluded surfels are never image-adjacent
    // front-most in the same view.
    let contact_mode = std::env::var_os("DZOG_CONTACT_SMOOTH").is_some();
    let mut adj: Vec<Vec<u32>> = if contact_mode {
        vec![Vec::new(); n]
    } else {
        Vec::new()
    };
    // Cycle-consistency weighting (env DZOG_CYCLE): each view's meet
    // scored by leave-one-out agreement with the consensus of the
    // others (composition form, self-normalized by field median).
    let cycle_mode = std::env::var_os("DZOG_CYCLE").is_some();
    let mut meets: Vec<Vec<V3>> = if cycle_mode {
        vec![Vec::new(); n]
    } else {
        Vec::new()
    };
    let mut moves = vec![[0.0f32; 3]; n];
    let mut dc_sum = vec![[0.0f32; 3]; n];
    let mut ds_sum = vec![[0.0f32; 3]; n];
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
        let mut pixmap: Vec<i32> = if contact_mode {
            vec![-1; ev.w * ev.h]
        } else {
            Vec::new()
        };
        for &(z, u, v, i) in &hits {
            let px = v * ev.w + u;
            if seen_px[px] {
                continue;
            }
            seen_px[px] = true;
            if contact_mode {
                pixmap[px] = i as i32;
            }
            if u >= dw || v >= dh {
                continue;
            }
            let obs = depth[v * dw + u];
            if !(obs.is_finite() && obs > 0.2 && obs < 80.0) {
                continue;
            }
            // Photo term: accumulate mean error along the view lobe
            // (pred = c + spec*max(v·n,0)); applied via line search.
            {
                let vdir = unit(sub(ctr_m, f.p[i]));
                let t = dot(vdir, f.nrm[i]).clamp(0.0, 1.0);
                for ch in 0..3 {
                    let pred = f.c[i][ch] + f.spec[i][ch] * t;
                    let err = gt[px][ch] - pred;
                    dc_sum[i][ch] += err;
                    ds_sum[i][ch] += err * t;
                }
            }
            // Depth term as PGA meet: viewing ray (line through camera
            // center and surfel) meets the tangent plane offset by the
            // depth residual along the ray. Grazing incidence falls
            // back to the ray-scaled target point.
            let delta = (obs - z).clamp(-0.3, 0.3);
            let target = add(f.p[i], scale(sub(f.p[i], ctr_m), delta / z.max(1e-6)));
            let meet = meet_ray_plane(ctr_m, f.p[i], f.nrm[i], target);
            moves[i] = add(moves[i], sub(meet, f.p[i]));
            wsum[i] += 1.0;
            if cycle_mode {
                meets[i].push(meet);
            }
        }
        if contact_mode {
            // Contact edges: image-adjacent front-most surfels.
            for y in 0..ev.h {
                for x in 0..ev.w {
                    let a = pixmap[y * ev.w + x];
                    if a < 0 {
                        continue;
                    }
                    if x + 1 < ev.w {
                        let b = pixmap[y * ev.w + x + 1];
                        if b >= 0 && b != a {
                            adj[a as usize].push(b as u32);
                            adj[b as usize].push(a as u32);
                        }
                    }
                    if y + 1 < ev.h {
                        let b = pixmap[(y + 1) * ev.w + x];
                        if b >= 0 && b != a {
                            adj[a as usize].push(b as u32);
                            adj[b as usize].push(a as u32);
                        }
                    }
                }
            }
        }
    }
    if contact_mode {
        for a in adj.iter_mut() {
            a.sort_unstable();
            a.dedup();
        }
    }
    // Cycle weights: global median LOO squared residual (self-norm).
    let cycle_sigma2 = if cycle_mode {
        let mut res: Vec<f32> = Vec::new();
        for ms in &meets {
            if ms.len() >= 3 {
                let tot = ms.iter().fold([0.0f32; 3], |a, m| add(a, *m));
                let cnt = ms.len() as f32;
                for m in ms {
                    let loo = scale(sub(tot, *m), 1.0 / (cnt - 1.0));
                    let d = sub(*m, loo);
                    res.push(dot(d, d));
                }
            }
        }
        if res.is_empty() {
            1.0
        } else {
            let mid = res.len() / 2;
            res.select_nth_unstable_by(mid, |a, b| {
                a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal)
            });
            res[mid].max(1.0e-9)
        }
    } else {
        1.0
    };
    let mut dp = vec![[0.0f32; 3]; n];
    let mut dc = vec![[0.0f32; 3]; n];
    let mut ds = vec![[0.0f32; 3]; n];
    for i in 0..n {
        if wsum[i] > 0.0 {
            if cycle_mode && meets[i].len() >= 3 {
                let ms = &meets[i];
                let tot = ms.iter().fold([0.0f32; 3], |a, m| add(a, *m));
                let cnt = ms.len() as f32;
                let (mut acc, mut wacc) = ([0.0f32; 3], 0.0f32);
                for m in ms {
                    let loo = scale(sub(tot, *m), 1.0 / (cnt - 1.0));
                    let d = sub(*m, loo);
                    let w = (-dot(d, d) / cycle_sigma2).exp();
                    acc = add(acc, scale(sub(*m, f.p[i]), w));
                    wacc += w;
                }
                dp[i] = scale(acc, 1.0 / wacc.max(1.0e-9));
            } else {
                dp[i] = scale(moves[i], 1.0 / wsum[i]);
            }
            dc[i] = scale(dc_sum[i], 0.3 / wsum[i]);
            ds[i] = scale(ds_sum[i], 0.3 / wsum[i]);
        }
    }
    if smooth > 0.0 && contact_mode {
        // Contact smoothing: mean of co-visible neighbors (relation
        // neighborhood), falling back to no smoothing when isolated.
        for i in 0..n {
            if adj[i].is_empty() {
                continue;
            }
            let mut mean = [0.0f32; 3];
            for &j in &adj[i] {
                mean = add(mean, f.p[j as usize]);
            }
            mean = scale(mean, 1.0 / adj[i].len() as f32);
            dp[i] = add(dp[i], scale(sub(mean, f.p[i]), smooth));
        }
    } else if smooth > 0.0 {
        let mut smoothed = f.p.clone();
        laplacian_smooth(&mut smoothed, &f.nrm, 1.0);
        for i in 0..n {
            dp[i] = add(dp[i], scale(sub(smoothed[i], f.p[i]), smooth));
        }
    }
    Ok((dp, dc, ds))
}

fn apply_direction(f: &Field, dp: &[V3], dc: &[V3], ds: &[V3], alpha: f32) -> Field {
    let mut g = f.clone();
    for i in 0..f.p.len() {
        g.p[i] = add(f.p[i], scale(dp[i], alpha));
        for ch in 0..3 {
            g.c[i][ch] = (f.c[i][ch] + alpha * dc[i][ch]).clamp(0.0, 255.0);
            g.spec[i][ch] = (f.spec[i][ch] + alpha * ds[i][ch]).clamp(-255.0, 255.0);
        }
    }
    g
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
    lin: bool,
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
    // Adaptive radius (radius<=0): per-surfel disc sized by nearest-
    // neighbor spacing — sparse regions (walls) get coverage without
    // bridging gaps the way a continuous surface does.
    let radii: Vec<f32> = if radius <= 0.0 {
        let cell = 0.5f32;
        let mut grid: HashMap<(i32, i32, i32), Vec<u32>> = HashMap::new();
        for (i, pt) in f.p.iter().enumerate() {
            let key = (
                (pt[0] / cell).floor() as i32,
                (pt[1] / cell).floor() as i32,
                (pt[2] / cell).floor() as i32,
            );
            grid.entry(key).or_default().push(i as u32);
        }
        f.p.iter()
            .enumerate()
            .map(|(i, pt)| {
                let base = (
                    (pt[0] / cell).floor() as i32,
                    (pt[1] / cell).floor() as i32,
                    (pt[2] / cell).floor() as i32,
                );
                let mut best = f32::INFINITY;
                for dx in -1..=1 {
                    for dy in -1..=1 {
                        for dz in -1..=1 {
                            if let Some(m) = grid.get(&(base.0 + dx, base.1 + dy, base.2 + dz)) {
                                for &j in m {
                                    if j as usize == i {
                                        continue;
                                    }
                                    let d = norm(sub(f.p[j as usize], *pt));
                                    if d < best {
                                        best = d;
                                    }
                                }
                            }
                        }
                    }
                }
                (best * 1.5).clamp(0.07, 0.6)
            })
            .collect()
    } else {
        vec![radius; f.p.len()]
    };
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"DMESH1");
    bytes.extend_from_slice(&((2 * f.p.len()) as u32).to_le_bytes());
    for i in 0..f.p.len() {
        let radius = radii[i];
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
            let base = (f.c[i][ch] / 255.0).clamp(0.0, 1.0);
            let v = if lin { base.powf(2.2) } else { base };
            (v * gain / (0.30 * class)).clamp(0.0, 8.0)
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

// --- renderer-true per-face color optimization (mesh-opt) ---
//
// CPU twin of the observed-triangle response (room.wgsl kind-9
// slotless branch): linear_out = clamp(stored * 0.30 * class),
// display = linear_out^(1/2.2). Fit-view renders (barycentric
// rasterizer, z-buffer) accumulate per-face target/current ratios in
// linear domain; stored colors update multiplicatively. Geometry
// fixed; holdout poses never touched. Acceptance stays the
// external renderer gate.

fn response_linear(stored: V3, class: f32) -> V3 {
    [
        (stored[0] * 0.30 * class).clamp(0.0, 1.0),
        (stored[1] * 0.30 * class).clamp(0.0, 1.0),
        (stored[2] * 0.30 * class).clamp(0.0, 1.0),
    ]
}

fn face_class(p0: V3, p1: V3, p2: V3) -> f32 {
    let n = unit(cross(sub(p1, p0), sub(p2, p0)));
    if n[1] > 0.5 {
        3.25
    } else if n[1] < -0.5 {
        1.60
    } else {
        1.0
    }
}

fn load_rgb_wh(work: &Path, name: &str, w: usize, h: usize) -> Result<Vec<[f32; 3]>, String> {
    let path = work.join("frames").join(name);
    let img = image::open(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let img = img
        .resize_exact(w as u32, h as u32, image::imageops::FilterType::Triangle)
        .to_rgb8();
    Ok(img
        .pixels()
        .map(|p| [p[0] as f32, p[1] as f32, p[2] as f32])
        .collect())
}

struct Frame3 {
    rot: [[f32; 3]; 3],
    scale: f32,
    origin: V3,
}

fn load_frame(work: &Path) -> Result<Frame3, String> {
    let text =
        std::fs::read_to_string(work.join("frame.json")).map_err(|e| format!("{e}"))?;
    let fr: serde_json::Value = serde_json::from_str(&text).map_err(|e| format!("{e}"))?;
    let r = fr["rotation"].as_array().ok_or("frame.rotation")?;
    Ok(Frame3 {
        rot: std::array::from_fn(|i| {
            std::array::from_fn(|j| r[i][j].as_f64().unwrap_or(0.0) as f32)
        }),
        scale: fr["scale"].as_f64().unwrap_or(1.0) as f32,
        origin: [
            fr["origin"][0].as_f64().unwrap_or(0.0) as f32,
            fr["origin"][1].as_f64().unwrap_or(0.0) as f32,
            fr["origin"][2].as_f64().unwrap_or(0.0) as f32,
        ],
    })
}


// --- per-view pose refinement (PGA motor coordinate descent) ---
// A camera is an observer motor: centre + rotor. Refinement moves that
// motor by small whole steps (metres + axis-angle), accepted only when the
// same fit-view projection energy falls. Holdout poses are never touched:
// each refined motor is scored by its own view only.

fn mat_mul(a: [[f32; 3]; 3], b: [[f32; 3]; 3]) -> [[f32; 3]; 3] {
    let mut out = [[0.0f32; 3]; 3];
    for i in 0..3 {
        for j in 0..3 {
            out[i][j] = a[i][0] * b[0][j] + a[i][1] * b[1][j] + a[i][2] * b[2][j];
        }
    }
    out
}

fn rot_axis_angle(v: V3) -> [[f32; 3]; 3] {
    let angle = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if angle < 1e-12 {
        return [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    }
    let (x, y, z) = (v[0] / angle, v[1] / angle, v[2] / angle);
    let (c, sn) = (angle.cos(), angle.sin());
    let t = 1.0 - c;
    [
        [t * x * x + c, t * x * y - sn * z, t * x * z + sn * y],
        [t * x * y + sn * z, t * y * y + c, t * y * z - sn * x],
        [t * x * z - sn * y, t * y * z + sn * x, t * z * z + c],
    ]
}

/// Apply [tx,ty,tz metres, rx,ry,rz axis-angle] to a camera motor.
fn cam_apply(base: &Cam, params: [f32; 6], gauge: f32) -> Cam {
    let dr = rot_axis_angle([params[3], params[4], params[5]]);
    Cam {
        name: base.name.clone(),
        center: [
            base.center[0] + params[0] / gauge,
            base.center[1] + params[1] / gauge,
            base.center[2] + params[2] / gauge,
        ],
        rot: mat_mul(dr, base.rot),
    }
}

fn rot_angle_between(a: [[f32; 3]; 3], b: [[f32; 3]; 3]) -> f32 {
    // angle of a * b^T
    let mut tr = 0.0f32;
    for i in 0..3 {
        for k in 0..3 {
            tr += a[i][k] * b[i][k];
        }
    }
    ((tr - 1.0) * 0.5).clamp(-1.0, 1.0).acos()
}


/// Per-view energy for pose refinement: photometric MAE on the nearest
/// splat (1 px, sharp) plus depth consistency against the view's DP2 map.
/// The photometric term alone is too flat to identify a pose (measured:
/// a perturbed pose recovers *below* the true energy while wandering
/// 0.47 m); depth edges anchor it.
fn cam_energy(
    work: &Path,
    ev: &Evidence,
    f: &Field,
    cam: &Cam,
    gt: &[[f32; 3]],
    depth: Option<(usize, usize, &[f32])>,
) -> f32 {
    let ctr_m = scale(cam.center, ev.gauge);
    let mut img = vec![[0.0f32; 3]; ev.w * ev.h];
    let mut zbuf = vec![f32::INFINITY; ev.w * ev.h];
    let mut covered = vec![false; ev.w * ev.h];
    for (i, p) in f.p.iter().enumerate() {
        let Some((pc, u, v)) = project(ev, cam, *p, ctr_m) else { continue };
        let k = v * ev.w + u;
        if pc[2] < zbuf[k] {
            zbuf[k] = pc[2];
            let t = dot(unit(sub(ctr_m, f.p[i])), f.nrm[i]).clamp(0.0, 1.0);
            img[k] = [
                f.c[i][0] + f.spec[i][0] * t,
                f.c[i][1] + f.spec[i][1] * t,
                f.c[i][2] + f.spec[i][2] * t,
            ];
            covered[k] = true;
        }
    }
    let (mut se, mut sd, mut cnt) = (0.0f64, 0.0f64, 0u64);
    for k in 0..covered.len() {
        if !covered[k] {
            continue;
        }
        for ch in 0..3 {
            se += (img[k][ch] - gt[k][ch]).abs() as f64;
        }
        if let Some((dw, dh, dmap)) = depth {
            let u = (k % ev.w) as f32 * dw as f32 / ev.w as f32;
            let v = (k / ev.w) as f32 * dh as f32 / ev.h as f32;
            let du = (u as usize).min(dw - 1);
            let dv = (v as usize).min(dh - 1);
            let dz = dmap[dv * dw + du];
            if dz > 0.05 && dz < 80.0 {
                sd += (zbuf[k] - dz).abs() as f64;
                cnt += 1;
            }
        }
    }
    let ncov = covered.iter().filter(|&&c| c).count().max(1) as f64;
    let photo = se / (ncov * 3.0);
    let dep = if cnt > 0 { sd / cnt as f64 } else { 0.0 };
    (photo + 100.0 * dep) as f32
}


/// Pattern search over one camera motor against a caller energy.
fn refine_with<F: Fn(&Cam) -> f32>(
    base: &Cam,
    gauge: f32,
    budget: usize,
    energy_of: F,
) -> (Cam, f32, usize) {
    let mut params = [0.0f32; 6];
    let mut cur = energy_of(base);
    let mut evals = 1usize;
    let mut steps = [0.05f32, 0.05, 0.05, 0.004, 0.004, 0.004];
    let mins = [0.001f32, 0.001, 0.001, 0.0001, 0.0001, 0.0001];
    while evals < budget && steps.iter().zip(mins.iter()).any(|(s, m)| s > m) {
        let mut improved = false;
        for i in 0..6 {
            if evals >= budget { break; }
            let mut best: Option<(f32, [f32; 6])> = None;
            for sign in [1.0f32, -1.0] {
                if evals >= budget { break; }
                let mut trial = params;
                trial[i] += sign * steps[i];
                let e = energy_of(&cam_apply(base, trial, gauge));
                evals += 1;
                if e < cur && best.as_ref().map_or(true, |(be, _)| e < *be) {
                    best = Some((e, trial));
                }
            }
            if let Some((e, trial)) = best {
                params = trial;
                cur = e;
                improved = true;
            }
        }
        if !improved {
            for st in steps.iter_mut() { *st *= 0.5; }
        }
    }
    (cam_apply(base, params, gauge), cur, evals)
}

/// Track reprojection energy (px, robust): the sharp observable. Points are
/// evidence metres; observations are subpixel COLMAP tracks.
fn track_energy(ev: &Evidence, tracks: &[(V3, [f32; 2])], cam: &Cam) -> f32 {
    let ctr_m = scale(cam.center, ev.gauge);
    let (mut sum, mut n) = (0.0f64, 0u64);
    for (p, uv) in tracks {
        let rel = sub(*p, ctr_m);
        let pc = [
            cam.rot[0][0] * rel[0] + cam.rot[0][1] * rel[1] + cam.rot[0][2] * rel[2],
            cam.rot[1][0] * rel[0] + cam.rot[1][1] * rel[1] + cam.rot[1][2] * rel[2],
            cam.rot[2][0] * rel[0] + cam.rot[2][1] * rel[1] + cam.rot[2][2] * rel[2],
        ];
        if pc[2] <= 0.2 { continue; }
        let u = pc[0] / pc[2] * ev.fx + ev.cx;
        let v = pc[1] / pc[2] * ev.fy + ev.cy;
        // Pseudo-Huber (delta 5 px): quadratic near zero, linear far away —
        // a hard clamp saturates flat at a perturbed pose and the search
        // has no gradient to climb back.
        let e = ((u - uv[0]).powi(2) + (v - uv[1]).powi(2)).sqrt();
        let e = 5.0 * ((1.0 + (e / 5.0).powi(2)).sqrt() - 1.0);
        sum += e as f64;
        n += 1;
    }
    if n < 10 { return 1e6; }
    (sum / n as f64) as f32
}

/// Per-camera track lists from evidence points (metres).
fn load_tracks(work: &Path, gauge: f32) -> Result<std::collections::HashMap<String, Vec<(V3, [f32; 2])>>, String> {
    let text = std::fs::read_to_string(work.join("evidence.json")).map_err(|e| format!("{e}"))?;
    let v: serde_json::Value = serde_json::from_str(&text).map_err(|e| format!("{e}"))?;
    let mut map: std::collections::HashMap<String, Vec<(V3, [f32; 2])>> = std::collections::HashMap::new();
    for pt in v["points"].as_array().ok_or("evidence.points")? {
        let xyz = pt["xyz"].as_array().ok_or("point.xyz")?;
        let p = scale([
            xyz[0].as_f64().unwrap_or(0.0) as f32,
            xyz[1].as_f64().unwrap_or(0.0) as f32,
            xyz[2].as_f64().unwrap_or(0.0) as f32,
        ], gauge);
        for ob in pt["observations"].as_array().cloned().unwrap_or_default() {
            let name = ob["camera"].as_str().unwrap_or("");
            let uv = ob["uv"].as_array().ok_or("obs.uv")?;
            map.entry(name.to_string()).or_default().push((p, [
                uv[0].as_f64().unwrap_or(0.0) as f32,
                uv[1].as_f64().unwrap_or(0.0) as f32,
            ]));
        }
    }
    Ok(map)
}

/// Pattern-search one camera motor against its own fit energy.
fn refine_cam(
    work: &Path,
    ev: &Evidence,
    f: &Field,
    base: &Cam,
    budget: usize,
) -> Result<(Cam, f32, usize), String> {
    let gt = load_rgb(work, ev, &base.name)?;
    let stem = base.name.rsplit('.').next().map_or(base.name.as_str(), |_| {
        base.name.rsplit_once('.').map_or(base.name.as_str(), |(s0, _)| s0)
    });
    let depth_owned: Option<(usize, usize, Vec<f32>)> =
        match load_depth(&work.join("dp2_depth").join(format!("{stem}.npy"))) {
            Ok((dw, dh, d)) => Some((dw, dh, d)),
            Err(_) => None,
        };
    let depth_ref = depth_owned
        .as_ref()
        .map(|(dw, dh, d)| (*dw, *dh, d.as_slice()));
    let energy = |cam: &Cam| cam_energy(work, ev, f, cam, &gt, depth_ref);
    let mut params = [0.0f32; 6];
    let mut cur = energy(base);
    let mut evals = 1usize;
    let mut steps = [0.05f32, 0.05, 0.05, 0.004, 0.004, 0.004];
    let mins = [0.002f32, 0.002, 0.002, 0.0002, 0.0002, 0.0002];
    while evals < budget && steps.iter().zip(mins.iter()).any(|(s, m)| s > m) {
        let mut improved = false;
        for i in 0..6 {
            if evals >= budget {
                break;
            }
            let mut best: Option<(f32, [f32; 6])> = None;
            for sign in [1.0f32, -1.0] {
                if evals >= budget {
                    break;
                }
                let mut trial = params;
                trial[i] += sign * steps[i];
                let e = energy(&cam_apply(base, trial, ev.gauge));
                evals += 1;
                if e < cur && best.as_ref().map_or(true, |(be, _)| e < *be) {
                    best = Some((e, trial));
                }
            }
            if let Some((e, trial)) = best {
                params = trial;
                cur = e;
                improved = true;
            }
        }
        if !improved {
            for s in steps.iter_mut() {
                *s *= 0.5;
            }
        }
    }
    Ok((cam_apply(base, params, ev.gauge), cur, evals))
}


/// Matrix (columns are basis images) -> quaternion [w,x,y,z]; inverse of
/// rotor_matrix's convention.
fn quat_from_matrix(m: [[f32; 3]; 3]) -> [f32; 4] {
    let (m00, m01, m02) = (m[0][0], m[0][1], m[0][2]);
    let (m10, m11, m12) = (m[1][0], m[1][1], m[1][2]);
    let (m20, m21, m22) = (m[2][0], m[2][1], m[2][2]);
    let tr = m00 + m11 + m22;
    let q = if tr > 0.0 {
        let s = (tr + 1.0).sqrt() * 2.0;
        [(s * 0.25), (m21 - m12) / s, (m02 - m20) / s, (m10 - m01) / s]
    } else if m00 > m11 && m00 > m22 {
        let s = (1.0 + m00 - m11 - m22).sqrt() * 2.0;
        [(m21 - m12) / s, s * 0.25, (m01 + m10) / s, (m02 + m20) / s]
    } else if m11 > m22 {
        let s = (1.0 + m11 - m00 - m22).sqrt() * 2.0;
        [(m02 - m20) / s, (m01 + m10) / s, s * 0.25, (m12 + m21) / s]
    } else {
        let s = (1.0 + m22 - m00 - m11).sqrt() * 2.0;
        [(m10 - m01) / s, (m02 + m20) / s, (m12 + m21) / s, s * 0.25]
    };
    let n = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt().max(1e-12);
    [q[0] / n, q[1] / n, q[2] / n, q[3] / n]
}

fn frame_index(name: &str) -> Option<i64> {
    name.rsplit_once('.').and_then(|(stem, _)| stem.parse::<i64>().ok())
}

/// Initial motor for a dropped frame from its registered neighbours:
/// interpolated when bracketed, constant-velocity extrapolated at the ends.
fn init_from_neighbors(all: &[Cam], name: &str) -> Option<Cam> {
    let idx = frame_index(name)?;
    let mut sorted: Vec<&Cam> = all.iter().collect();
    sorted.sort_by_key(|c| frame_index(&c.name).unwrap_or(0));
    let prev_opt = sorted.iter().rev().find(|c| frame_index(&c.name).map_or(false, |i| i < idx));
    let next = sorted.iter().find(|c| frame_index(&c.name).map_or(false, |i| i > idx));
    let prev = match prev_opt {
        Some(prev) => prev,
        None => {
            // Head extrapolation: velocity from next -> next2, backwards.
            let next = next?;
            let ni = frame_index(&next.name)?;
            let next2 = sorted.iter().find(|c| frame_index(&c.name).map_or(false, |i| i > ni))?;
            let span = (frame_index(&next2.name)? - ni).max(1) as f32;
            let t = (ni - idx) as f32 / span;
            let mut qa = quat_from_matrix(next.rot);
            let mut qb = quat_from_matrix(next2.rot);
            if qa[0] * qb[0] + qa[1] * qb[1] + qa[2] * qb[2] + qa[3] * qb[3] < 0.0 {
                for x in qb.iter_mut() { *x = -*x; }
            }
            let mut q = [0.0f32; 4];
            for i in 0..4 { q[i] = qa[i] - (qb[i] - qa[i]) * t; }
            let n = (q.iter().map(|x| x * x).sum::<f32>()).sqrt().max(1e-12);
            for x in q.iter_mut() { *x /= n; }
            return Some(Cam {
                name: name.to_string(),
                center: [
                    next.center[0] - (next2.center[0] - next.center[0]) * t,
                    next.center[1] - (next2.center[1] - next.center[1]) * t,
                    next.center[2] - (next2.center[2] - next.center[2]) * t,
                ],
                rot: rotor_matrix(q),
            });
        }
    };
    let nlerp = |a: &Cam, b: &Cam, t: f32| -> Cam {
        let mut qa = quat_from_matrix(a.rot);
        let mut qb = quat_from_matrix(b.rot);
        if qa[0] * qb[0] + qa[1] * qb[1] + qa[2] * qb[2] + qa[3] * qb[3] < 0.0 {
            for x in qb.iter_mut() { *x = -*x; }
        }
        let mut q = [0.0f32; 4];
        for i in 0..4 { q[i] = qa[i] + (qb[i] - qa[i]) * t; }
        let n = (q.iter().map(|x| x * x).sum::<f32>()).sqrt().max(1e-12);
        for x in q.iter_mut() { *x /= n; }
        let _ = &mut qa;
        Cam {
            name: name.to_string(),
            center: [
                a.center[0] + (b.center[0] - a.center[0]) * t,
                a.center[1] + (b.center[1] - a.center[1]) * t,
                a.center[2] + (b.center[2] - a.center[2]) * t,
            ],
            rot: rotor_matrix(q),
        }
    };
    let pi = frame_index(&prev.name)?;
    match next {
        Some(next) => {
            let ni = frame_index(&next.name)?;
            let t = (idx - pi) as f32 / (ni - pi).max(1) as f32;
            Some(nlerp(prev, next, t))
        }
        None => {
            let prev2 = sorted.iter().rev().find(|c| frame_index(&c.name).map_or(false, |i| i < pi))?;
            let span = (pi - frame_index(&prev2.name)?).max(1) as f32;
            let t = (idx - pi) as f32 / span;
            // extrapolate past prev along prev2 -> prev
            let mut qb = quat_from_matrix(prev.rot);
            let qa = quat_from_matrix(prev2.rot);
            if qa[0] * qb[0] + qa[1] * qb[1] + qa[2] * qb[2] + qa[3] * qb[3] < 0.0 {
                for x in qb.iter_mut() { *x = -*x; }
            }
            let mut q = [0.0f32; 4];
            for i in 0..4 { q[i] = qb[i] + (qb[i] - qa[i]) * t; }
            let n = (q.iter().map(|x| x * x).sum::<f32>()).sqrt().max(1e-12);
            for x in q.iter_mut() { *x /= n; }
            Some(Cam {
                name: name.to_string(),
                center: [
                    prev.center[0] + (prev.center[0] - prev2.center[0]) * t,
                    prev.center[1] + (prev.center[1] - prev2.center[1]) * t,
                    prev.center[2] + (prev.center[2] - prev2.center[2]) * t,
                ],
                rot: rotor_matrix(q),
            })
        }
    }
}

fn world_to_evidence_m(fr: &Frame3, gauge: f32, w: V3) -> V3 {
    // eu = R^T (world/scale + origin); evidence meters = eu * gauge
    let q = add(scale(w, 1.0 / fr.scale), fr.origin);
    let eu = [
        fr.rot[0][0] * q[0] + fr.rot[1][0] * q[1] + fr.rot[2][0] * q[2],
        fr.rot[0][1] * q[0] + fr.rot[1][1] * q[1] + fr.rot[2][1] * q[2],
        fr.rot[0][2] * q[0] + fr.rot[1][2] * q[1] + fr.rot[2][2] * q[2],
    ];
    scale(eu, gauge)
}

fn load_dmesh(path: &Path) -> Result<(Vec<[V3; 3]>, Vec<V3>), String> {
    let raw = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    if raw.len() < 10 || &raw[..6] != b"DMESH1" {
        return Err(format!("{}: not DMESH1", path.display()));
    }
    let cnt = u32::from_le_bytes([raw[6], raw[7], raw[8], raw[9]]) as usize;
    let plain = 10 + cnt * 48;
    let atlas = plain + 128 * 128 * 4;
    let base = if raw.len() == atlas { atlas } else { 10 };
    if raw.len() < base + cnt * 48 {
        return Err("dmesh truncated".into());
    }
    let f = |o: usize, k: usize| {
        f32::from_le_bytes([raw[o + 4 * k], raw[o + 4 * k + 1], raw[o + 4 * k + 2], raw[o + 4 * k + 3]])
    };
    let mut tris = Vec::with_capacity(cnt);
    let mut cols = Vec::with_capacity(cnt);
    for i in 0..cnt {
        let o = base + i * 48;
        tris.push([
            [f(o, 0), f(o, 1), f(o, 2)],
            [f(o, 3), f(o, 4), f(o, 5)],
            [f(o, 6), f(o, 7), f(o, 8)],
        ]);
        cols.push([f(o, 9), f(o, 10), f(o, 11)]);
    }
    Ok((tris, cols))
}

fn save_dmesh(path: &Path, tris: &[[V3; 3]], cols: &[V3]) -> Result<(), String> {
    let mut bytes = Vec::with_capacity(10 + 48 * tris.len());
    bytes.extend_from_slice(b"DMESH1");
    bytes.extend_from_slice(&(tris.len() as u32).to_le_bytes());
    for (i, tri) in tris.iter().enumerate() {
        for vtx in tri {
            for x in vtx {
                bytes.extend_from_slice(&x.to_le_bytes());
            }
        }
        for x in cols[i] {
            bytes.extend_from_slice(&x.to_le_bytes());
        }
    }
    std::fs::write(path, &bytes).map_err(|e| format!("{e}"))?;
    Ok(())
}

fn mesh_optimize(
    work: &Path,
    ev: &Evidence,
    tris_world: &[[V3; 3]],
    cols: &mut [V3],
    rounds: usize,
    damp: f32,
) -> Result<(), String> {
    let fr = load_frame(work)?;
    let tris_ev: Vec<[V3; 3]> = tris_world
        .iter()
        .map(|t| std::array::from_fn(|i| world_to_evidence_m(&fr, ev.gauge, t[i])))
        .collect();
    let classes: Vec<f32> = tris_world.iter().map(|t| face_class(t[0], t[1], t[2])).collect();
    let (gw, gh) = (640usize, 360usize);
    let (sx, sy) = (gw as f32 / ev.w as f32, gh as f32 / ev.h as f32);
    let (gfx, gfy, gcx, gcy) = (ev.fx * sx, ev.fy * sy, ev.cx * sx, ev.cy * sy);
    // Preload fit GT once (linearized).
    let mut gts: Vec<Vec<[f32; 3]>> = Vec::with_capacity(ev.fit.len());
    for cam in &ev.fit {
        let rgb = load_rgb_wh(work, &cam.name, gw, gh)?;
        gts.push(
            rgb.iter()
                .map(|p| {
                    [
                        (p[0] / 255.0).powf(2.2),
                        (p[1] / 255.0).powf(2.2),
                        (p[2] / 255.0).powf(2.2),
                    ]
                })
                .collect(),
        );
    }
    let n = tris_ev.len();
    for round in 1..=rounds {
        let t0 = std::time::Instant::now();
        let mut gt_sum = vec![[0.0f32; 3]; n];
        let mut cnt = vec![0u32; n];
        let mut zbuf = vec![f32::INFINITY; gw * gh];
        let mut idbuf = vec![u32::MAX; gw * gh];
        for (ci, cam) in ev.fit.iter().enumerate() {
            zbuf.fill(f32::INFINITY);
            idbuf.fill(u32::MAX);
            let ctr_m = scale(cam.center, ev.gauge);
            for (fi, tri) in tris_ev.iter().enumerate() {
                let mut sp = [[0.0f32; 2]; 3];
                let mut sz = [0.0f32; 3];
                let mut ok = true;
                for vi in 0..3 {
                    let rel = sub(tri[vi], ctr_m);
                    let pc = [
                        cam.rot[0][0] * rel[0] + cam.rot[0][1] * rel[1] + cam.rot[0][2] * rel[2],
                        cam.rot[1][0] * rel[0] + cam.rot[1][1] * rel[1] + cam.rot[1][2] * rel[2],
                        cam.rot[2][0] * rel[0] + cam.rot[2][1] * rel[1] + cam.rot[2][2] * rel[2],
                    ];
                    if pc[2] < 0.2 || pc[2] > 300.0 {
                        ok = false;
                        break;
                    }
                    sz[vi] = pc[2];
                    sp[vi] = [pc[0] / pc[2] * gfx + gcx, pc[1] / pc[2] * gfy + gcy];
                }
                if !ok {
                    continue;
                }
                let (x0, x1) = (
                    sp.iter().map(|s| s[0]).fold(f32::INFINITY, f32::min),
                    sp.iter().map(|s| s[0]).fold(f32::NEG_INFINITY, f32::max),
                );
                let (y0, y1) = (
                    sp.iter().map(|s| s[1]).fold(f32::INFINITY, f32::min),
                    sp.iter().map(|s| s[1]).fold(f32::NEG_INFINITY, f32::max),
                );
                let (bx0, bx1) = ((x0.floor() as i64).max(0), (x1.ceil() as i64).min(gw as i64 - 1));
                let (by0, by1) = ((y0.floor() as i64).max(0), (y1.ceil() as i64).min(gh as i64 - 1));
                if bx1 < bx0 || by1 < by0 {
                    continue;
                }
                let denom = (sp[1][1] - sp[2][1]) * (sp[0][0] - sp[2][0])
                    + (sp[2][0] - sp[1][0]) * (sp[0][1] - sp[2][1]);
                if denom.abs() < 1e-9 {
                    continue;
                }
                for yy in by0..=by1 {
                    for xx in bx0..=bx1 {
                        let (px, py) = (xx as f32 + 0.5, yy as f32 + 0.5);
                        let w0 = ((sp[1][1] - sp[2][1]) * (px - sp[2][0])
                            + (sp[2][0] - sp[1][0]) * (py - sp[2][1]))
                            / denom;
                        let w1 = ((sp[2][1] - sp[0][1]) * (px - sp[2][0])
                            + (sp[0][0] - sp[2][0]) * (py - sp[2][1]))
                            / denom;
                        let w2 = 1.0 - w0 - w1;
                        if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 {
                            continue;
                        }
                        let z = w0 * sz[0] + w1 * sz[1] + w2 * sz[2];
                        let k = yy as usize * gw + xx as usize;
                        if z < zbuf[k] {
                            zbuf[k] = z;
                            idbuf[k] = fi as u32;
                        }
                    }
                }
            }
            let gt = &gts[ci];
            for k in 0..idbuf.len() {
                let id = idbuf[k];
                if id != u32::MAX {
                    let f = id as usize;
                    gt_sum[f] = add(gt_sum[f], gt[k]);
                    cnt[f] += 1;
                }
            }
        }
        let (mut updated, mut dev) = (0u32, 0.0f64);
        for fi in 0..n {
            if cnt[fi] < 1 {
                continue;
            }
            // Confidence-weighted step: faces seen in few pixels move less.
            let damp_f = damp * (cnt[fi] as f32 / (cnt[fi] as f32 + 8.0));
            let cur = response_linear(cols[fi], classes[fi]);
            let mut ratio = [1.0f32; 3];
            for ch in 0..3 {
                let target = gt_sum[fi][ch] / cnt[fi] as f32;
                ratio[ch] = (target / cur[ch].max(1e-4)).clamp(0.05, 20.0);
            }
            dev += ((ratio[0] - 1.0).abs() + (ratio[1] - 1.0).abs() + (ratio[2] - 1.0).abs()) as f64;
            for ch in 0..3 {
                cols[fi][ch] = (cols[fi][ch] * ratio[ch].powf(damp_f)).clamp(0.0, 8.0);
            }
            updated += 1;
        }
        println!(
            "mesh-opt round {}: updated {} faces, mean |ratio-1| {:.3} ({:.1}s)",
            round,
            updated,
            if updated > 0 {
                dev / updated as f64 / 3.0
            } else {
                0.0
            },
            t0.elapsed().as_secs_f32()
        );
    }
    Ok(())
}

/// Visibility union-fill: rasterize base; fill faces that win pixels
/// where base is empty (over all fit views) are appended. Coverage is
/// an observer-projection property (§15.7), so selection happens in
/// projection space, not 3D distance.
fn union_fill(
    work: &Path,
    ev: &Evidence,
    base: &[[V3; 3]],
    fill: &[[V3; 3]],
    min_wins: u32,
) -> Result<Vec<usize>, String> {
    let fr = load_frame(work)?;
    let to_ev = |tris: &[[V3; 3]]| -> Vec<[V3; 3]> {
        tris.iter()
            .map(|t| std::array::from_fn(|i| world_to_evidence_m(&fr, ev.gauge, t[i])))
            .collect()
    };
    let base_ev = to_ev(base);
    let fill_ev = to_ev(fill);
    let (gw, gh) = (640usize, 360usize);
    let (sx, sy) = (gw as f32 / ev.w as f32, gh as f32 / ev.h as f32);
    let (gfx, gfy, gcx, gcy) = (ev.fx * sx, ev.fy * sy, ev.cx * sx, ev.cy * sy);
    let mut wins = vec![0u32; fill_ev.len()];
    let mut zbuf = vec![f32::INFINITY; gw * gh];
    let mut idbuf = vec![u32::MAX; gw * gh];
    let raster = |tris: &[[V3; 3]],
                  cam: &Cam,
                  zbuf: &mut [f32],
                  idbuf: &mut [u32],
                  only_empty: bool,
                  wins: &mut [u32]| {
        let ctr_m = scale(cam.center, ev.gauge);
        for (fi, tri) in tris.iter().enumerate() {
            let mut sp = [[0.0f32; 2]; 3];
            let mut sz = [0.0f32; 3];
            let mut ok = true;
            for vi in 0..3 {
                let rel = sub(tri[vi], ctr_m);
                let pc = [
                    cam.rot[0][0] * rel[0] + cam.rot[0][1] * rel[1] + cam.rot[0][2] * rel[2],
                    cam.rot[1][0] * rel[0] + cam.rot[1][1] * rel[1] + cam.rot[1][2] * rel[2],
                    cam.rot[2][0] * rel[0] + cam.rot[2][1] * rel[1] + cam.rot[2][2] * rel[2],
                ];
                if pc[2] < 0.2 || pc[2] > 300.0 {
                    ok = false;
                    break;
                }
                sz[vi] = pc[2];
                sp[vi] = [pc[0] / pc[2] * gfx + gcx, pc[1] / pc[2] * gfy + gcy];
            }
            if !ok {
                continue;
            }
            let (x0, x1) = (
                sp.iter().map(|s| s[0]).fold(f32::INFINITY, f32::min),
                sp.iter().map(|s| s[0]).fold(f32::NEG_INFINITY, f32::max),
            );
            let (y0, y1) = (
                sp.iter().map(|s| s[1]).fold(f32::INFINITY, f32::min),
                sp.iter().map(|s| s[1]).fold(f32::NEG_INFINITY, f32::max),
            );
            let (bx0, bx1) = ((x0.floor() as i64).max(0), (x1.ceil() as i64).min(gw as i64 - 1));
            let (by0, by1) = ((y0.floor() as i64).max(0), (y1.ceil() as i64).min(gh as i64 - 1));
            if bx1 < bx0 || by1 < by0 {
                continue;
            }
            let denom = (sp[1][1] - sp[2][1]) * (sp[0][0] - sp[2][0])
                + (sp[2][0] - sp[1][0]) * (sp[0][1] - sp[2][1]);
            if denom.abs() < 1e-9 {
                continue;
            }
            for yy in by0..=by1 {
                for xx in bx0..=bx1 {
                    let (px, py) = (xx as f32 + 0.5, yy as f32 + 0.5);
                    let w0 = ((sp[1][1] - sp[2][1]) * (px - sp[2][0])
                        + (sp[2][0] - sp[1][0]) * (py - sp[2][1]))
                        / denom;
                    let w1 = ((sp[2][1] - sp[0][1]) * (px - sp[2][0])
                        + (sp[0][0] - sp[2][0]) * (py - sp[2][1]))
                        / denom;
                    let w2 = 1.0 - w0 - w1;
                    if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 {
                        continue;
                    }
                    let z = w0 * sz[0] + w1 * sz[1] + w2 * sz[2];
                    let k = yy as usize * gw + xx as usize;
                    if only_empty && idbuf[k] != u32::MAX {
                        continue;
                    }
                    if z < zbuf[k] {
                        zbuf[k] = z;
                        idbuf[k] = fi as u32;
                        if only_empty {
                            wins[fi] += 1;
                        }
                    }
                }
            }
        }
    };
    for cam in &ev.fit {
        zbuf.fill(f32::INFINITY);
        idbuf.fill(u32::MAX);
        raster(&base_ev, cam, &mut zbuf, &mut idbuf, false, &mut []);
        // Fill pass: fresh z-buffer but only where base is empty.
        let base_id = idbuf.clone();
        zbuf.fill(f32::INFINITY);
        idbuf.fill(u32::MAX);
        // Temporarily restore base ids as blockers via only_empty check
        // against base_id: emulate by rasterizing fill into separate
        // buffers then counting wins on base-empty pixels.
        let mut fz = vec![f32::INFINITY; gw * gh];
        let mut fid = vec![u32::MAX; gw * gh];
        let mut fwins = vec![0u32; fill_ev.len()];
        raster(&fill_ev, cam, &mut fz, &mut fid, false, &mut []);
        for k in 0..fid.len() {
            if fid[k] != u32::MAX && base_id[k] == u32::MAX {
                fwins[fid[k] as usize] += 1;
            }
        }
        for i in 0..wins.len() {
            wins[i] += fwins[i];
        }
    }
    let kept: Vec<usize> = (0..fill_ev.len())
        .filter(|&i| wins[i] >= min_wins)
        .collect();
    println!(
        "union-fill: {} fill faces with >={} empty-pixel wins",
        kept.len(),
        min_wins
    );
    Ok(kept)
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
    let mut mesh_opt: Option<PathBuf> = None;
    let mut union_fill_args: Option<(PathBuf, PathBuf, PathBuf)> = None;
    let mut mesh_out: Option<PathBuf> = None;
    let mut pose_test = false;
    let mut pose_refine = false;
    let mut register_dropped: Option<String> = None;
    let mut damp = 0.7f32;
    let mut quad_lin = true;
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
            "--mesh-opt" => mesh_opt = Some(PathBuf::from(next(&args, &mut i)?)),
            "--union-fill" => {
                let b = PathBuf::from(next(&args, &mut i)?);
                let f = PathBuf::from(next(&args, &mut i)?);
                let o = PathBuf::from(next(&args, &mut i)?);
                union_fill_args = Some((b, f, o));
            }
            "--mesh-out" => mesh_out = Some(PathBuf::from(next(&args, &mut i)?)),
            "--damp" => damp = next(&args, &mut i)?.parse().map_err(|_| "damp")?,
            "--quad-raw" => quad_lin = false,
            "--quad-lin" => quad_lin = true,
            "--pose-test" => pose_test = true,
            "--pose-refine" => pose_refine = true,
            "--register-dropped" => register_dropped = Some(next(&args, &mut i)?),
            other => return Err(format!("unknown arg {other}")),
        }
        i += 1;
    }
    let mut ev = load_evidence(&work, scale_override)?;
    if let Some((base_p, fill_p, out_p)) = union_fill_args {
        let (base_tris, base_cols) = load_dmesh(&base_p)?;
        let (fill_tris, fill_cols) = load_dmesh(&fill_p)?;
        let kept = union_fill(&work, &ev, &base_tris, &fill_tris, 3)?;
        let mut tris = base_tris.clone();
        let mut cols = base_cols.clone();
        for &i in &kept {
            tris.push(fill_tris[i]);
            cols.push(fill_cols[i]);
        }
        save_dmesh(&out_p, &tris, &cols)?;
        println!("union-fill section: {} ({} tris)", out_p.display(), tris.len());
        return Ok(());
    }
    if let Some(inp) = mesh_opt {
        let (tris, mut cols) = load_dmesh(&inp)?;
        println!("mesh-opt: {} tris from {}", tris.len(), inp.display());
        mesh_optimize(&work, &ev, &tris, &mut cols, rounds, damp)?;
        let out = mesh_out.unwrap_or_else(|| {
            let mut s = inp.clone();
            s.set_file_name(format!("{}_opt.bin", inp.file_stem().unwrap_or_default().to_string_lossy()));
            s
        });
        save_dmesh(&out, &tris, &cols)?;
        println!("mesh-opt section: {}", out.display());
        return Ok(());
    }
    let mut f = load_field(&work.join("field_in.bin"))?;
    println!("dzog-solve: {} surfels, fit {} hold {}", f.p.len(), ev.fit.len(), ev.hold.len());
    if pose_test {
        let true_cam = ev.fit[10.min(ev.fit.len() - 1)].clone();
        let pert_params = [0.12f32, -0.08, 0.05, 0.025, -0.035, 0.020];
        let perturbed = cam_apply(&true_cam, pert_params, ev.gauge);
        // Track reprojection residual is the sharp observable (the splat
        // photometric/depth energies measured flat: recovery wandered
        // 0.34 m while lowering energy). Tracks identify the motor.
        let track_map = load_tracks(&work, ev.gauge)?;
        let tracks = track_map.get(&true_cam.name).cloned().unwrap_or_default();
        println!("pose-test {}: {} tracks", true_cam.name, tracks.len());
        let e0 = track_energy(&ev, &tracks, &true_cam);
        let ep = track_energy(&ev, &tracks, &perturbed);
        let (rec, er, evals) = refine_with(&perturbed, ev.gauge, 600, |c| track_energy(&ev, &tracks, c));
        let dc = sub(rec.center, true_cam.center);
        let center_err_m = (dc[0] * dc[0] + dc[1] * dc[1] + dc[2] * dc[2]).sqrt() * ev.gauge;
        let rot_err = rot_angle_between(rec.rot, true_cam.rot);
        let pass = center_err_m < 0.02 && rot_err < 0.003 && er <= e0 * 1.10;
        println!(
            "pose-test {}: track px true {:.3} perturbed {:.3} recovered {:.3} | center err {:.4} m rot err {:.5} rad evals {}",
            if pass { "PASS" } else { "FAIL" }, e0, ep, er, center_err_m, rot_err, evals
        );
        return Ok(());
    }
    if pose_refine {
        let track_map = load_tracks(&work, ev.gauge)?;
        let mut moved = Vec::new();
        for i in 0..ev.fit.len() {
            let before = ev.fit[i].clone();
            let tracks = track_map.get(&before.name).cloned().unwrap_or_default();
            let (rec, e, _) = if tracks.len() >= 10 {
                refine_with(&before, ev.gauge, 300, |c| track_energy(&ev, &tracks, c))
            } else {
                refine_cam(&work, &ev, &f, &before, 24)?
            };
            let dc = sub(rec.center, before.center);
            let dm = (dc[0] * dc[0] + dc[1] * dc[1] + dc[2] * dc[2]).sqrt() * ev.gauge;
            let dr = rot_angle_between(rec.rot, before.rot);
            if dm > 1e-4 || dr > 1e-5 {
                moved.push((dm, dr));
            }
            ev.fit[i] = rec;
            let _ = e;
        }
        if !moved.is_empty() {
            let md: f32 = moved.iter().map(|x| x.0).sum::<f32>() / moved.len() as f32;
            let mr: f32 = moved.iter().map(|x| x.1).sum::<f32>() / moved.len() as f32;
            println!(
                "pose-refine: {} cameras moved, mean {:.3} m / {:.4} rad",
                moved.len(), md, mr
            );
        } else {
            println!("pose-refine: no camera moved");
        }
    }
    // Energy-as-loss: acceptance on FIT-view projection energy only
    // (backtracking line search along the whole-field direction);
    // holdout proxy is monitoring, never selection. Every accepted
    // iterate is a valid field written atomically (anytime).
    let _ = offset;
    if let Some(name) = register_dropped.as_ref() {
        let mut all: Vec<Cam> = ev.fit.iter().chain(ev.hold.iter()).cloned().collect();
        let init = init_from_neighbors(&all, name)
            .ok_or_else(|| format!("no registered neighbours for {name}"))?;
        let gt = load_rgb(&work, &ev, name)?;
        let stem = name.rsplit_once('.').map_or(name.as_str(), |(s0, _)| s0);
        let depth_owned = load_depth(&work.join("dp2_depth").join(format!("{stem}.npy"))).ok();
        let depth_ref = depth_owned.as_ref().map(|(dw, dh, d)| (*dw, *dh, d.as_slice()));
        let e_init = cam_energy(&work, &ev, &f, &init, &gt, depth_ref);
        let (rec, er, evals) = refine_cam(&work, &ev, &f, &init, 300)?;
        let dc = sub(rec.center, init.center);
        let dm = (dc[0] * dc[0] + dc[1] * dc[1] + dc[2] * dc[2]).sqrt() * ev.gauge;
        let dr = rot_angle_between(rec.rot, init.rot);
        // nearest registered neighbour distance (plausibility)
        let nnd = all.iter().map(|c| {
            let d = sub(rec.center, c.center);
            (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt() * ev.gauge
        }).fold(f32::INFINITY, f32::min);
        println!(
            "register {}: E init {:.2} refined {:.2} | moved {:.3} m / {:.4} rad | nearest registered {:.3} m | evals {}",
            name, e_init, er, dm, dr, nnd, evals
        );
        println!(
            "register {}: center_ev {:?} rot_row0 {:?}",
            name, rec.center, rec.rot[0]
        );
        if let Some(true_cam) = all.iter().find(|c| &c.name == name) {
            let dc = sub(rec.center, true_cam.center);
            let ce = (dc[0] * dc[0] + dc[1] * dc[1] + dc[2] * dc[2]).sqrt() * ev.gauge;
            let re = rot_angle_between(rec.rot, true_cam.rot);
            let dc0 = sub(init.center, true_cam.center);
            let ce0 = (dc0[0] * dc0[0] + dc0[1] * dc0[1] + dc0[2] * dc0[2]).sqrt() * ev.gauge;
            let re0 = rot_angle_between(init.rot, true_cam.rot);
            println!(
                "register {} self-test: init err {:.3} m / {:.4} rad -> recovered err {:.3} m / {:.4} rad",
                name, ce0, re0, ce, re
            );
        }
        return Ok(());
    }
    let (mae0, cov0) = score_cams(&work, &ev, &f, &ev.hold, false)?;
    println!("round 0: holdout splat MAE [proxy] {:.2} cov {:.3}", mae0, cov0);
    let mut cur_e = score_cams(&work, &ev, &f, &ev.fit, true)?.0;
    let mut rejects = 0usize;
    for r in 1..=rounds {
        let t0 = std::time::Instant::now();
        let (dp, dc, ds) = compute_direction(&work, &ev, &f, smooth)?;
        let mut accepted: Option<(Field, f32, f32)> = None;
        for alpha in [1.0f32, 0.5, 0.25, 0.125] {
            let cand = apply_direction(&f, &dp, &dc, &ds, alpha);
            let e = score_cams(&work, &ev, &cand, &ev.fit, true)?.0;
            if e < cur_e {
                accepted = Some((cand, e, alpha));
                break;
            }
        }
        let (mae, cov) = match accepted {
            Some((cand, e, alpha)) => {
                f = cand;
                cur_e = e;
                rejects = 0;
                save_field(&work.join("field_out.bin"), &f)?;
                let h = score_cams(&work, &ev, &f, &ev.hold, false)?;
                println!(
                    "round {}: holdout MAE [proxy] {:.2} cov {:.3} | fit E {:.2} alpha {:.3} ({:.1}s)",
                    r, h.0, h.1, cur_e, alpha,
                    t0.elapsed().as_secs_f32()
                );
                h
            }
            None => {
                rejects += 1;
                println!(
                    "round {}: no improving step (fit E {:.2}) reject {}/2 ({:.1}s)",
                    r, cur_e, rejects,
                    t0.elapsed().as_secs_f32()
                );
                if rejects >= 2 {
                    break;
                }
                continue;
            }
        };
        let _ = (mae, cov);
    }
    if emit {
        let out = emit_section(&work, &ev, &f, radius, gain, quad_lin)?;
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
