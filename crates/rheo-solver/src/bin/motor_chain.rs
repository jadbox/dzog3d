//! Motor chain probe: our own dense flow correspondences -> pair motors ->
//! gated groupoid chain, scored against COLMAP's evidence as the oracle.
//!
//! usage: motor_chain <workdir> [--chain N] [--width 960] [--views 3000]
//!        [--stitch-windows] (overlapping certified windows -> one evidence graph)

use std::path::{Path, PathBuf};

use image::imageops::FilterType;
use rheo_solver::chain::{compose, Gate, Segment};
use rheo_solver::motor::{
    baseline_error, decompose, identity, quaternion_rotation, ransac, rotation_error,
    rotation_angle, rotation_exp, rotation_log, Mat3,
};
use rheo_solver::linalg::{mul_vec, norm, transpose};
use rheo_track::flow::{descriptor_correspondences, flow_correspondences_coarse, flow_correspondences_ncc, Correspondence};

struct Oracle {
    rotation: Mat3,
    center: [f64; 3],
}


/// One measured depth field (DepthPro2, metric). A depth map is a field
/// section; sampling it at a correspondence gives the metric witness for the
/// baseline, so the chain's translation is anchored by measurement, not by the
/// oracle.
struct Depth {
    width: usize,
    height: usize,
    data: Vec<f32>,
}

fn half_to_f32(bits: u16) -> f32 {
    let sign = (bits >> 15) & 1;
    let exponent = (bits >> 10) & 0x1f;
    let mantissa = bits & 0x3ff;
    let value = if exponent == 0 {
        (mantissa as f32) * 2f32.powi(-24)
    } else if exponent == 31 {
        if mantissa == 0 { f32::INFINITY } else { f32::NAN }
    } else {
        (1.0 + mantissa as f32 / 1024.0) * 2f32.powi(exponent as i32 - 15)
    };
    if sign == 1 { -value } else { value }
}

fn read_depth(path: &Path) -> Result<Depth, String> {
    let bytes = std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
    if bytes.len() < 10 || &bytes[..6] != b"\x93NUMPY" {
        return Err(format!("{}: not npy", path.display()));
    }
    let major = bytes[6];
    let (header_start, header_len) = if major == 1 {
        (10usize, u16::from_le_bytes([bytes[8], bytes[9]]) as usize)
    } else {
        (12usize, u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]) as usize)
    };
    let header = std::str::from_utf8(&bytes[header_start..header_start + header_len])
        .map_err(|error| format!("{}: header {error}", path.display()))?;
    let shape_at = header.find("'shape'").ok_or("npy shape")?;
    let open = header[shape_at..].find('(').ok_or("npy shape (")? + shape_at;
    let close = header[open..].find(')').ok_or("npy shape )")? + open;
    let dims: Vec<usize> = header[open + 1..close]
        .split(',')
        .filter_map(|v| v.trim().parse().ok())
        .collect();
    if dims.len() != 2 {
        return Err(format!("{}: depth must be 2-D", path.display()));
    }
    let (height, width) = (dims[0], dims[1]);
    let data_at = header_start + header_len;
    let count = width * height;
    if bytes.len() < data_at + count * 2 {
        return Err(format!("{}: truncated depth", path.display()));
    }
    let mut data = Vec::with_capacity(count);
    for index in 0..count {
        let offset = data_at + index * 2;
        data.push(half_to_f32(u16::from_le_bytes([bytes[offset], bytes[offset + 1]])));
    }
    Ok(Depth { width, height, data })
}

fn sample_depth(depth: &Depth, u: f64, v: f64) -> Option<f32> {
    let x = (u * depth.width as f64).clamp(0.0, depth.width as f64 - 1.001);
    let y = (v * depth.height as f64).clamp(0.0, depth.height as f64 - 1.001);
    let x0 = x.floor() as usize;
    let y0 = y.floor() as usize;
    let fx = (x - x0 as f64) as f32;
    let fy = (y - y0 as f64) as f32;
    let at = |px: usize, py: usize| depth.data[py * depth.width + px];
    let top = at(x0, y0) * (1.0 - fx) + at(x0 + 1, y0) * fx;
    let bot = at(x0, y0 + 1) * (1.0 - fx) + at(x0 + 1, y0 + 1) * fx;
    let d = top * (1.0 - fy) + bot * fy;
    (d.is_finite() && d > 0.05 && d < 1000.0).then_some(d)
}

/// One pairwise estimate in the certify pass.
struct Est {
    r: Mat3,
    inliers: usize,
    matches: usize,
    cheirality: f64,
    pa: Vec<[f64; 2]>,
    pb: Vec<[f64; 2]>,
    mask: Vec<bool>,
}

/// One supported edge of the view graph, with the correspondences that
/// produced it (needed for the metric baseline).
#[derive(Clone)]
struct Edge {
    i: usize,
    j: usize,
    r: Mat3,
    w: f64,
    pa: Vec<[f64; 2]>,
    pb: Vec<[f64; 2]>,
    mask: Vec<bool>,
}


/// Metric support horizon: depths beyond this are the field's distant tail
/// (sky, far background), not geometry the camera stands on.
const DEPTH_CAP: f32 = 60.0;

/// Median rotation-compensated correspondence parallax (working pixels)
/// below which a view pair carries no observable translation: the baseline is
/// locked to zero instead of fitting camera noise as a depth-scaled step.
const ZERO_PARALLAX_PX: f64 = 2.0;

/// Mean absolute luma difference (0..255) at 320x180 between two source frames
/// below which the pair is visually static: the images cannot support a
/// translation estimate, so the baseline is locked to zero (2 LSB separates
/// the Q2 static span at <=1.3 from real motion at >=3.0).
const ZERO_PARALLAX_LUMA_MAE: f32 = 2.0;

fn component_root(parent: &mut [usize], mut x: usize) -> usize {
    while parent[x] != x {
        parent[x] = parent[parent[x]];
        x = parent[x];
    }
    x
}

/// Native evidence from a certified view graph.
///
/// The streaming chain breaks wherever one consecutive pair is refused; the
/// certified component is connected by *other* supported edges. This places
/// every camera on a spanning tree of those edges: the rotors come from the
/// rotation average, the baselines from the metric depth fields, so the output
/// is a connected, measured pose set rather than a chain of guesses.
#[allow(clippy::too_many_arguments)]
fn export_certified(
    path: &str,
    abs: &[Mat3],
    edges: &[Edge],
    cameras_list: &[(String, Oracle)],
    intrinsics: [f64; 4],
    frame_size: (usize, usize),
    scale_used: f64,
    depth_root: &Path,
    depth_gauge: f64,
    no_oracle: bool,
) -> Result<(), String> {
    let [fx, fy, cx, cy] = intrinsics;
    let count = abs.len();
    let (w, h) = frame_size;
    // Depth fields are sections of the same metric world; load them once.
    let depths: Vec<Option<Depth>> = (0..count)
        .map(|index| {
            let name = &cameras_list[index].0;
            let stem = name.rsplit_once('.').map_or(name.as_str(), |(s, _)| s);
            read_depth(&depth_root.join(format!("{stem}.npy"))).ok()
        })
        .collect();

    let frames_dir = depth_root.parent().map(|w| w.join("frames"));
    let thumbs: Vec<Option<Vec<f32>>> = (0..count)
        .map(|index| {
            let path = frames_dir.as_ref()?.join(&cameras_list[index].0);
            let bytes = std::fs::read(path).ok()?;
            let image = image::load_from_memory(&bytes)
                .ok()?
                .resize_exact(320, 180, image::imageops::FilterType::Triangle)
                .to_luma8();
            Some(image.into_raw().into_iter().map(|v| v as f32).collect())
        })
        .collect();
    // Visually static frames share one camera pose: threshold their pairwise
    // thumbnail luma MAE into connected components, average each component's
    // rotation, and later collapse each component's centre. Otherwise
    // inconsistent long-baseline closure loops stretch a static cluster.
    let mut parent: Vec<usize> = (0..count).collect();
    let thumb_mae = |a: &Option<Vec<f32>>, b: &Option<Vec<f32>>| -> Option<f32> {
        let (a, b) = (a.as_ref()?, b.as_ref()?);
        if a.len() != b.len() || a.is_empty() {
            return None;
        }
        let mae = a
            .iter()
            .zip(b.iter())
            .map(|(x, y)| (x - y).abs())
            .sum::<f32>()
            / a.len() as f32;
        Some(mae)
    };
    for i in 0..count {
        for j in (i + 1)..count {
            if thumb_mae(&thumbs[i], &thumbs[j])
                .is_some_and(|mae| mae <= ZERO_PARALLAX_LUMA_MAE)
            {
                let ri = component_root(&mut parent, i);
                let rj = component_root(&mut parent, j);
                if rj > ri {
                    parent[rj] = ri;
                } else {
                    parent[ri] = rj;
                }
            }
        }
    }
    let mut group_id = vec![0usize; count];
    let mut groups: Vec<Vec<usize>> = Vec::new();
    let mut root_group: std::collections::BTreeMap<usize, usize> = std::collections::BTreeMap::new();
    for i in 0..count {
        let root = component_root(&mut parent, i);
        let gid = if let Some(gid) = root_group.get(&root) {
            *gid
        } else {
            let gid = groups.len();
            groups.push(Vec::new());
            root_group.insert(root, gid);
            gid
        };
        group_id[i] = gid;
        groups[gid].push(i);
    }
    let mut abs_eff = abs.to_vec();
    for members in &groups {
        if members.len() < 2 {
            continue;
        }
        let reference = abs_eff[members[0]];
        let mut sum = [0.0f64; 3];
        for &member in members {
            let delta = rotation_log(compose(abs_eff[member], transpose(reference)));
            for c in 0..3 {
                sum[c] += delta[c];
            }
        }
        let n = members.len() as f64;
        let average = compose(
            rotation_exp([sum[0] / n, sum[1] / n, sum[2] / n]),
            reference,
        );
        for &member in members {
            abs_eff[member] = average;
        }
    }
    let abs = &abs_eff;

    // Metric baseline for an edge in its stored i->j direction. The pair's
    // essential-matrix rotation is noisy on zero-parallax frames; use the
    // rotation-averaged world-to-camera rotors (R_j R_i^T) so a few degrees
    // of pair rotation error cannot become a depth-scaled false translation.
    let relative_rotation = |edge: &Edge| -> Mat3 {
        compose(abs[edge.j], transpose(abs[edge.i]))
    };
    // Per-view multiplicative depth scale from edge correspondences.
    // Monocular depth carries a per-view scale bias; on a stationary pair a
    // 4% range drift otherwise turns into a false 0.3 m camera baseline.
    // Centering each edge's point set removes translation, so the remaining
    // least-squares scale beta is s_i / s_j; solve the log-scale graph with
    // a mean-zero gauge, then apply it to baselines and back-projected points.
    let mut depth_scales = vec![1.0f64; count];
    {
        let mut scale_edges: Vec<(usize, usize, f64, f64)> = Vec::new();
        for edge in edges.iter() {
            let (Some(da), Some(db)) = (depths[edge.i].as_ref(), depths[edge.j].as_ref()) else {
                continue;
            };
            let r_ij = relative_rotation(edge);
            let mut rva: Vec<[f64; 3]> = Vec::new();
            let mut vb: Vec<[f64; 3]> = Vec::new();
            for (k, inlier) in edge.mask.iter().enumerate() {
                if !inlier || rva.len() >= 300 {
                    continue;
                }
                let ua = (edge.pa[k][0] * fx + cx) / w as f64;
                let va = (edge.pa[k][1] * fy + cy) / h as f64;
                let ub = (edge.pb[k][0] * fx + cx) / w as f64;
                let vb_px = (edge.pb[k][1] * fy + cy) / h as f64;
                let (Some(depth_a), Some(depth_b)) =
                    (sample_depth(da, ua, va), sample_depth(db, ub, vb_px))
                else {
                    continue;
                };
                if depth_a > DEPTH_CAP || depth_b > DEPTH_CAP {
                    continue;
                }
                let pa3 = [
                    depth_gauge * depth_a as f64 * edge.pa[k][0],
                    depth_gauge * depth_a as f64 * edge.pa[k][1],
                    depth_gauge * depth_a as f64,
                ];
                let pb3 = [
                    depth_gauge * depth_b as f64 * edge.pb[k][0],
                    depth_gauge * depth_b as f64 * edge.pb[k][1],
                    depth_gauge * depth_b as f64,
                ];
                rva.push(mul_vec(r_ij, pa3));
                vb.push(pb3);
            }
            if rva.len() < 8 {
                continue;
            }
            let n = rva.len() as f64;
            let mut mean_a = [0.0f64; 3];
            let mut mean_b = [0.0f64; 3];
            for index in 0..rva.len() {
                for c in 0..3 {
                    mean_a[c] += rva[index][c];
                    mean_b[c] += vb[index][c];
                }
            }
            for c in 0..3 {
                mean_a[c] /= n;
                mean_b[c] /= n;
            }
            let mut denom = 0.0f64;
            let mut numer = 0.0f64;
            for index in 0..rva.len() {
                for c in 0..3 {
                    let a = rva[index][c] - mean_a[c];
                    let b = vb[index][c] - mean_b[c];
                    denom += a * a;
                    numer += a * b;
                }
            }
            if denom <= 1.0e-8 || numer <= 0.0 {
                continue;
            }
            let beta = numer / denom;
            if !beta.is_finite() || !(0.25..=4.0).contains(&beta) {
                continue;
            }
            let weight = (n / 64.0).clamp(0.25, 1.0) * edge.w.clamp(0.25, 1.0);
            scale_edges.push((edge.i, edge.j, beta.ln(), weight));
        }
        if !scale_edges.is_empty() {
            let mut log_scale = vec![0.0f64; count];
            for _ in 0..240 {
                for &(i, j, log_beta, weight) in &scale_edges {
                    let residual = log_scale[i] - log_scale[j] - log_beta;
                    let step = 0.1 * weight * residual;
                    log_scale[i] -= step;
                    log_scale[j] += step;
                }
                let mean = log_scale.iter().sum::<f64>() / count.max(1) as f64;
                for value in log_scale.iter_mut() {
                    *value -= mean;
                }
            }
            depth_scales = log_scale.iter().map(|value| value.exp()).collect();
            let lo = depth_scales.iter().copied().fold(f64::INFINITY, f64::min);
            let hi = depth_scales.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            println!(
                "depth scale calibration: {} edges, scale {:.3}..{:.3}",
                scale_edges.len(),
                lo,
                hi
            );
        }
    }
    let baseline = |edge: &Edge| -> Option<[f64; 3]> {
        let da = depths[edge.i].as_ref()?;
        let db = depths[edge.j].as_ref()?;
        let r_ij = relative_rotation(edge);
        let scale_a = depth_gauge * depth_scales[edge.i];
        let scale_b = depth_gauge * depth_scales[edge.j];
        if group_id[edge.i] == group_id[edge.j] {
            return Some([0.0; 3]);
        }
        let mut ts: Vec<[f64; 3]> = Vec::new();
        let mut parallax_px: Vec<f64> = Vec::new();
        for (k, inlier) in edge.mask.iter().enumerate() {
            if !inlier || ts.len() >= 300 {
                continue;
            }
            let ray_a = [edge.pa[k][0], edge.pa[k][1], 1.0];
            let predicted = mul_vec(r_ij, ray_a);
            if predicted[2] > 1.0e-6 {
                let px = predicted[0] / predicted[2];
                let py = predicted[1] / predicted[2];
                let dx = (edge.pb[k][0] - px) * fx;
                let dy = (edge.pb[k][1] - py) * fy;
                parallax_px.push(dx.hypot(dy));
            }
            let (ua, va) = (edge.pa[k][0] * fx + cx, edge.pa[k][1] * fy + cy);
            let (ub, vb) = (edge.pb[k][0] * fx + cx, edge.pb[k][1] * fy + cy);
            let (ua, va, ub, vb) = (ua / w as f64, va / h as f64, ub / w as f64, vb / h as f64);
            let (Some(da), Some(db)) = (sample_depth(da, ua, va), sample_depth(db, ub, vb)) else {
                continue;
            };
            // Sky and distant background are not metric supports: a depth of
            // hundreds of metres is the field's "no surface" tail.
            if da > DEPTH_CAP || db > DEPTH_CAP {
                continue;
            }
            let pa3 = [scale_a * da as f64 * edge.pa[k][0], scale_a * da as f64 * edge.pa[k][1], scale_a * da as f64];
            let pb3 = [scale_b * db as f64 * edge.pb[k][0], scale_b * db as f64 * edge.pb[k][1], scale_b * db as f64];
            let rpa = mul_vec(r_ij, pa3);
            ts.push([pb3[0] - rpa[0], pb3[1] - rpa[1], pb3[2] - rpa[2]]);
        }
        if ts.is_empty() {
            return None;
        }
        if parallax_px.len() >= 4 {
            parallax_px.sort_by(f64::total_cmp);
            if parallax_px[parallax_px.len() / 2] <= ZERO_PARALLAX_PX {
                return Some([0.0; 3]);
            }
        }
        let mut each = [Vec::new(), Vec::new(), Vec::new()];
        for t in &ts {
            for c in 0..3 {
                each[c].push(t[c]);
            }
        }
        let mut out = [0.0f64; 3];
        for c in 0..3 {
            each[c].sort_by(f64::total_cmp);
            out[c] = each[c][each[c].len() / 2];
        }
        Some(out)
    };

    // Spanning tree over the supported edges (BFS from view 0).
    let mut adj: Vec<Vec<(usize, usize, bool)>> = vec![Vec::new(); count];
    for (ei, edge) in edges.iter().enumerate() {
        adj[edge.i].push((edge.j, ei, true));
        adj[edge.j].push((edge.i, ei, false));
    }
    let mut parent: Vec<Option<(usize, usize, bool)>> = vec![None; count];
    let mut seen = vec![false; count];
    let mut order = vec![0usize];
    seen[0] = true;
    let mut queue = std::collections::VecDeque::from([0usize]);
    while let Some(v) = queue.pop_front() {
        for &(nb, ei, forward) in &adj[v] {
            if !seen[nb] {
                seen[nb] = true;
                parent[nb] = Some((v, ei, forward));
                order.push(nb);
                queue.push_back(nb);
            }
        }
    }
    if let Some(missing) = seen.iter().position(|s| !*s) {
        return Err(format!("certified graph does not reach view {missing}"));
    }

    // Place camera centres along the tree: c_v = c_from - R_v^T t_{from->v}.
    let mut centres = vec![[0.0f64; 3]; count];
    for &v in &order[1..] {
        let (from, ei, forward) = *parent[v].as_ref().unwrap();
        let edge = &edges[ei];
        let t_ij = baseline(edge).ok_or_else(|| {
            format!("{}->{}: no metric depth baseline", edge.i, edge.j)
        })?;
        let t_fv = if forward {
            t_ij
        } else {
            let rt = mul_vec(transpose(relative_rotation(edge)), t_ij);
            [-rt[0], -rt[1], -rt[2]]
        };
        let rv = mul_vec(transpose(abs[v]), t_fv);
        centres[v] = [
            centres[from][0] - rv[0],
            centres[from][1] - rv[1],
            centres[from][2] - rv[2],
        ];
    }
    // Gauss-Seidel: let every edge, not just the tree, pull the centres.
    let mut t_edge: Vec<Option<[f64; 3]>> = (0..edges.len()).map(|_| None).collect();
    for (ei, edge) in edges.iter().enumerate() {
        t_edge[ei] = baseline(edge);
    }
    for _ in 0..40 {
        for (ei, edge) in edges.iter().enumerate() {
            let Some(t_ij) = t_edge[ei] else { continue };
            let rj = mul_vec(transpose(abs[edge.j]), t_ij);
            let e = [
                centres[edge.j][0] - centres[edge.i][0] + rj[0],
                centres[edge.j][1] - centres[edge.i][1] + rj[1],
                centres[edge.j][2] - centres[edge.i][2] + rj[2],
            ];
            for c in 0..3 {
                centres[edge.i][c] += 0.35 * e[c];
                centres[edge.j][c] -= 0.35 * e[c];
            }
        }
    }
    for members in &groups {
        if members.len() < 2 {
            continue;
        }
        let n = members.len() as f64;
        let mut mean = [0.0f64; 3];
        for &member in members {
            for c in 0..3 {
                mean[c] += centres[member][c];
            }
        }
        for c in 0..3 {
            mean[c] /= n;
        }
        for &member in members {
            centres[member] = mean;
        }
    }
    // Anchor the world at the first camera.
    let anchor = centres[0];
    for c in centres.iter_mut() {
        for k in 0..3 {
            c[k] -= anchor[k];
        }
    }

    // Geometry from the same evidence: back-project the metric depth fields
    // through the averaged poses. These are not a point cloud search -- they
    // are the surface sampled by the depth field, so upright/gauge/primitives
    // read one continuous record of the same world.
    let mut points: Vec<serde_json::Value> = Vec::new();
    let per_view = 3000usize;
    // Intrinsics above are in the working (flow) frame; depth fields and the
    // exported evidence intrinsics are in full-frame pixels. Back-project the
    // depth samples through the normalized camera basis so the two resolutions
    // cannot be mixed (mixing them sheared the cloud and fit gravity 7x too far
    // below the camera: Q2 frame_scale 0.141).
    let (work_w, work_h) = frame_size;
    let full_w = work_w as f64 / scale_used.max(1.0e-9);
    let full_h = work_h as f64 / scale_used.max(1.0e-9);
    for index in 0..count {
        let Some(depth) = depths[index].as_ref() else { continue };
        let (dw, dh) = (depth.width, depth.height);
        let stride = (((dw * dh) as f64 / per_view as f64).sqrt() as usize).max(2);
        let frame = frames_dir
            .as_ref()
            .and_then(|dir| {
                std::fs::read(dir.join(&cameras_list[index].0))
                    .ok()
                    .and_then(|bytes| image::load_from_memory(&bytes).ok())
            })
            .map(|img| img.to_rgb8());
        let r = abs[index];
        for v in (0..dh).step_by(stride) {
            for u in (0..dw).step_by(stride) {
                let Some(d) = sample_depth(depth, (u as f64 + 0.5) / dw as f64, (v as f64 + 0.5) / dh as f64) else {
                    continue;
                };
                if d > DEPTH_CAP {
                    continue;
                }
                // Normalized image coordinates mapped into the working frame,
                // projected with the working intrinsics.
                let uw = (u as f64 + 0.5) / dw as f64 * work_w as f64;
                let vw = (v as f64 + 0.5) / dh as f64 * work_h as f64;
                let ray = [
                    (uw - cx) / fx,
                    (vw - cy) / fy,
                    1.0,
                ];
                let scale = depth_gauge * depth_scales[index] * d as f64;
                let cam = [scale * ray[0], scale * ray[1], scale * ray[2]];
                let rt = mul_vec(transpose(r), cam);
                let xyz = [
                    rt[0] + centres[index][0],
                    -(rt[1] + centres[index][1]),
                    rt[2] + centres[index][2],
                ];
                let rgb = frame
                    .as_ref()
                    .map(|img| {
                        let (fw, fh) = img.dimensions();
                        let px = ((u as f64 / dw as f64) * fw as f64) as u32;
                        let py = ((v as f64 / dh as f64) * fh as f64) as u32;
                        let p = img.get_pixel(px.min(fw - 1), py.min(fh - 1)).0;
                        [p[0], p[1], p[2]]
                    })
                    .unwrap_or([128, 128, 128]);
                // Observations are exported in full-frame pixel coordinates,
                // matching the exported intrinsics.
                let uv_full = [
                    (u as f64 + 0.5) / dw as f64 * full_w - 0.5,
                    (v as f64 + 0.5) / dh as f64 * full_h - 0.5,
                ];
                points.push(serde_json::json!({
                    "xyz": xyz,
                    "rgb": rgb,
                    "covariance": null,
                    "observations": [{
                        "camera": cameras_list[index].0,
                        "uv": uv_full,
                    }],
                    "reprojection_error": null,
                    "provenance": "observed",
                }));
            }
        }
    }
    println!("evidence points: {} back-projected from the depth fields", points.len());

    // Evidence camera coordinates are y-up (`camera_basis`/`camera_ray_at`),
    // while SfM bearings are y-down. Convert the reconstructed world and camera
    // frames by F = diag(1, -1, 1): world points/centres flip y and rotations
    // conjugate F R F. Without this the cloud is vertically mirrored against
    // the observed frames and the scene gauge/plane fit degenerates.
    let flip_y_matrix = |m: Mat3| -> Mat3 {
        [
            [m[0][0], -m[0][1], m[0][2]],
            [-m[1][0], m[1][1], -m[1][2]],
            [m[2][0], -m[2][1], m[2][2]],
        ]
    };
    let quaternion = |m: Mat3| -> [f64; 4] {
        let trace = m[0][0] + m[1][1] + m[2][2];
        if trace > 0.0 {
            let s = (trace + 1.0).sqrt() * 2.0;
            [0.25 * s, (m[2][1] - m[1][2]) / s, (m[0][2] - m[2][0]) / s, (m[1][0] - m[0][1]) / s]
        } else if m[0][0] > m[1][1] && m[0][0] > m[2][2] {
            let s = (1.0 + m[0][0] - m[1][1] - m[2][2]).sqrt() * 2.0;
            [(m[2][1] - m[1][2]) / s, 0.25 * s, (m[0][1] + m[1][0]) / s, (m[0][2] + m[2][0]) / s]
        } else if m[1][1] > m[2][2] {
            let s = (1.0 + m[1][1] - m[0][0] - m[2][2]).sqrt() * 2.0;
            [(m[0][2] - m[2][0]) / s, (m[0][1] + m[1][0]) / s, 0.25 * s, (m[1][2] + m[2][1]) / s]
        } else {
            let s = (1.0 + m[2][2] - m[0][0] - m[1][1]).sqrt() * 2.0;
            [(m[1][0] - m[0][1]) / s, (m[0][2] + m[2][0]) / s, (m[1][2] + m[2][1]) / s, 0.25 * s]
        }
    };
    // Held-out views: the evidence contract requires both splits. `RHEO_HOLDOUT_INTERIOR`
    // holds out evenly spaced interior views, which tests inference inside the observed
    // span; the default holds out the tail, which tests extrapolation beyond it.
    let interior = rheo_env::var("RHEO_HOLDOUT_INTERIOR").is_ok();
    let holdout_from = count.saturating_sub(4);
    let is_holdout = |index: usize| {
        if interior {
            index % 4 == 3 && index + 1 < count
        } else {
            index >= holdout_from
        }
    };
    let cameras: Vec<serde_json::Value> = (0..count)
        .map(|index| serde_json::json!({
            "name": cameras_list[index].0,
            "split": if is_holdout(index) { "holdout" } else { "fit" },
            "center": [centres[index][0], -centres[index][1], centres[index][2]],
            "quaternion": quaternion(flip_y_matrix(abs[index])),
            "covariance": null,
            "provenance": "observed",
        }))
        .collect();
    // Oracle agreement is a report, never a gate input.
    if !no_oracle {
        let mut sum = 0.0f64;
        let mut worst = 0.0f64;
        for index in 1..count {
            let r_or = compose(cameras_list[index].1.rotation, transpose(cameras_list[0].1.rotation));
            let err = rotation_error(abs[index], r_or);
            sum += err;
            worst = worst.max(err);
        }
        println!(
            "export rotors vs oracle: mean {:.2} deg, worst {:.2} deg over {} views",
            sum / (count - 1).max(1) as f64,
            worst,
            count
        );
        let mut span = 0.0f64;
        for index in 0..count.saturating_sub(1) {
            let d = [
                centres[index + 1][0] - centres[index][0],
                centres[index + 1][1] - centres[index][1],
                centres[index + 1][2] - centres[index][2],
            ];
            span += (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        }
        println!("export path length: {span:.2} m over {count} views");
    }
    let evidence = serde_json::json!({
        "schema": "ecrs/evidence/1",
        "source": "rheo-solver",
        "window": format!("{}..{}", cameras_list[0].0, cameras_list[count - 1].0),
        "intrinsics": {
            "width": (w as f64 / scale_used).round() as u32,
            "height": (h as f64 / scale_used).round() as u32,
            "fx": fx / scale_used,
            "fy": fy / scale_used,
            "cx": cx / scale_used,
            "cy": cy / scale_used,
        },
        "gauge": { "scale_m_per_unit": 1.0, "camera_height_m": 1.6 },
        "cameras": cameras,
        "points": points,
        "solver": { "name": "rheo-solver", "mode": "cycle-certified-tree", "oracle": !no_oracle },
    });
    std::fs::write(path, serde_json::to_string_pretty(&evidence).map_err(|e| format!("{e}"))?)
        .map_err(|e| format!("{path}: {e}"))?;
    println!("write-evidence: {path} ({} cameras, certified tree, metric baselines)", count);
    Ok(())
}

fn matrix_quaternion(m: Mat3) -> [f64; 4] {
    let trace = m[0][0] + m[1][1] + m[2][2];
    if trace > 0.0 {
        let s = (trace + 1.0).sqrt() * 2.0;
        [0.25 * s, (m[2][1] - m[1][2]) / s, (m[0][2] - m[2][0]) / s, (m[1][0] - m[0][1]) / s]
    } else if m[0][0] > m[1][1] && m[0][0] > m[2][2] {
        let s = (1.0 + m[0][0] - m[1][1] - m[2][2]).sqrt() * 2.0;
        [(m[2][1] - m[1][2]) / s, 0.25 * s, (m[0][1] + m[1][0]) / s, (m[0][2] + m[2][0]) / s]
    } else if m[1][1] > m[2][2] {
        let s = (1.0 + m[1][1] - m[0][0] - m[2][2]).sqrt() * 2.0;
        [(m[0][2] - m[2][0]) / s, (m[0][1] + m[1][0]) / s, 0.25 * s, (m[1][2] + m[2][1]) / s]
    } else {
        let s = (1.0 + m[2][2] - m[0][0] - m[1][1]).sqrt() * 2.0;
        [(m[1][0] - m[0][1]) / s, (m[0][2] + m[2][0]) / s, (m[1][2] + m[2][1]) / s, 0.25 * s]
    }
}

fn vec3(value: &serde_json::Value, field: &str) -> Result<[f64; 3], String> {
    let array = value
        .get(field)
        .and_then(|v| v.as_array())
        .ok_or_else(|| format!("window evidence camera missing {field}"))?;
    if array.len() != 3 {
        return Err(format!("window evidence camera {field} is not a triple"));
    }
    let at = |index: usize| {
        array[index]
            .as_f64()
            .ok_or_else(|| format!("window evidence camera {field}[{index}] is not a number"))
    };
    Ok([at(0)?, at(1)?, at(2)?])
}

fn quat4(value: &serde_json::Value, field: &str) -> Result<[f64; 4], String> {
    let array = value
        .get(field)
        .and_then(|v| v.as_array())
        .ok_or_else(|| format!("window evidence camera missing {field}"))?;
    if array.len() != 4 {
        return Err(format!("window evidence camera {field} is not a quaternion"));
    }
    let at = |index: usize| {
        array[index]
            .as_f64()
            .ok_or_else(|| format!("window evidence camera {field}[{index}] is not a number"))
    };
    Ok([at(0)?, at(1)?, at(2)?, at(3)?])
}

struct WindowCamera {
    name: String,
    center: [f64; 3],
    rotation: Mat3,
}

fn parse_window_cameras(value: &serde_json::Value) -> Result<Vec<WindowCamera>, String> {
    let cameras = value
        .get("cameras")
        .and_then(|v| v.as_array())
        .ok_or("window evidence missing cameras")?;
    let mut out = Vec::with_capacity(cameras.len());
    for camera in cameras {
        let name = camera
            .get("name")
            .and_then(|v| v.as_str())
            .ok_or("window evidence camera missing name")?
            .to_string();
        out.push(WindowCamera {
            name,
            center: vec3(camera, "center")?,
            rotation: quaternion_rotation(quat4(camera, "quaternion")?),
        });
    }
    Ok(out)
}

/// Align overlapping certified windows into one pose graph. Each window is
/// judged in its first-camera frame; shared frames fix the similarity
/// (rotation average of shared camera rotors, metric scale and translation
/// from shared centres). New cameras and their back-projected points are
/// transformed into the first window's frame; the first window remains the
/// authority on shared poses, so overlap drift is reported not hidden.
fn stitch_window_values(
    windows: &[serde_json::Value],
    interior_holdout: bool,
) -> Result<serde_json::Value, String> {
    let first = windows.first().ok_or("multi-window stitch needs at least one window")?;
    let mut merged_cameras: Vec<serde_json::Value> = first
        .get("cameras")
        .and_then(|v| v.as_array())
        .ok_or("window evidence missing cameras")?
        .clone();
    let mut merged_poses: std::collections::BTreeMap<String, (([f64; 3], Mat3), serde_json::Value)> =
        std::collections::BTreeMap::new();
    for camera in &merged_cameras {
        let name = camera["name"].as_str().unwrap_or_default().to_string();
        let center = vec3(camera, "center")?;
        let rotation = quaternion_rotation(quat4(camera, "quaternion")?);
        merged_poses.insert(name, ((center, rotation), camera.clone()));
    }
    let mut merged_points: Vec<serde_json::Value> = first
        .get("points")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    for (index, window) in windows.iter().enumerate().skip(1) {
        let window_cameras = parse_window_cameras(window)?;
        let mut window_poses = std::collections::BTreeMap::new();
        for camera in &window_cameras {
            window_poses.insert(camera.name.clone(), camera);
        }
        let shared: Vec<String> = merged_poses
            .keys()
            .filter(|name| window_poses.contains_key(*name))
            .cloned()
            .collect();
        if shared.len() < 2 {
            return Err(format!(
                "window {index} shares {} frames with the stitched graph; need >= 2",
                shared.len()
            ));
        }
        // Shared camera rotation gives A^T = R_window^T R_base.
        let mut average = [0.0f64; 4];
        let mut reference: Option<[f64; 4]> = None;
        for name in &shared {
            let r_base = merged_poses[name].0.1;
            let r_window = window_poses[name].rotation;
            let a_transpose = compose(transpose(r_window), r_base);
            let mut q = matrix_quaternion(a_transpose);
            if let Some(first_q) = reference {
                if q[0] * first_q[0] + q[1] * first_q[1] + q[2] * first_q[2] + q[3] * first_q[3]
                    < 0.0
                {
                    for value in &mut q {
                        *value = -*value;
                    }
                }
            } else {
                reference = Some(q);
            }
            for axis in 0..4 {
                average[axis] += q[axis];
            }
        }
        let length = (average[0] * average[0]
            + average[1] * average[1]
            + average[2] * average[2]
            + average[3] * average[3])
            .sqrt();
        if !length.is_finite() || length <= 1.0e-9 {
            return Err(format!("window {index}: shared rotation average degenerated"));
        }
        for value in &mut average {
            *value /= length;
        }
        let a_transpose = quaternion_rotation(average);
        let a = transpose(a_transpose);

        let mut p_mean = [0.0f64; 3];
        let mut q_mean = [0.0f64; 3];
        for name in &shared {
            let p = merged_poses[name].0.0;
            let q = mul_vec(a, window_poses[name].center);
            for axis in 0..3 {
                p_mean[axis] += p[axis];
                q_mean[axis] += q[axis];
            }
        }
        let count = shared.len() as f64;
        for axis in 0..3 {
            p_mean[axis] /= count;
            q_mean[axis] /= count;
        }
        let mut dot = 0.0f64;
        let mut norm = 0.0f64;
        for name in &shared {
            let p = merged_poses[name].0.0;
            let q = mul_vec(a, window_poses[name].center);
            for axis in 0..3 {
                dot += (p[axis] - p_mean[axis]) * (q[axis] - q_mean[axis]);
                norm += (q[axis] - q_mean[axis]) * (q[axis] - q_mean[axis]);
            }
        }
        let scale = if norm > 1.0e-12 && (dot / norm).is_finite() {
            (dot / norm).clamp(0.25, 4.0)
        } else {
            1.0
        };
        let translation = [
            p_mean[0] - scale * q_mean[0],
            p_mean[1] - scale * q_mean[1],
            p_mean[2] - scale * q_mean[2],
        ];
        let mut residual_center = 0.0f64;
        let mut residual_rotation = 0.0f64;
        for name in &shared {
            let (base_center, base_rotation) = merged_poses[name].0;
            let window_cam = window_poses[name];
            let aligned = [
                scale * mul_vec(a, window_cam.center)[0] + translation[0],
                scale * mul_vec(a, window_cam.center)[1] + translation[1],
                scale * mul_vec(a, window_cam.center)[2] + translation[2],
            ];
            let d = [
                aligned[0] - base_center[0],
                aligned[1] - base_center[1],
                aligned[2] - base_center[2],
            ];
            residual_center = residual_center.max((d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt());
            let aligned_rotation = compose(window_cam.rotation, a_transpose);
            residual_rotation =
                residual_rotation.max(rotation_error(aligned_rotation, base_rotation));
        }
        println!(
            "window {index}: {} shared frames, scale {scale:.4}, overlap centre {:.4} m / rotation {:.3} deg",
            shared.len(),
            residual_center,
            residual_rotation
        );
        let mut new_names: Vec<String> = Vec::new();
        for camera in &window_cameras {
            if merged_poses.contains_key(&camera.name) {
                continue;
            }
            new_names.push(camera.name.clone());
            let aligned_center = mul_vec(a, camera.center);
            let center = [
                scale * aligned_center[0] + translation[0],
                scale * aligned_center[1] + translation[1],
                scale * aligned_center[2] + translation[2],
            ];
            let aligned_rotation = compose(camera.rotation, a_transpose);
            let quaternion = matrix_quaternion(aligned_rotation);
            let mut camera_value = window
                .get("cameras")
                .and_then(|v| v.as_array())
                .and_then(|cameras| cameras.iter().find(|c| c["name"] == camera.name))
                .cloned()
                .ok_or("window camera disappeared")?;
            camera_value["center"] = serde_json::json!(center);
            camera_value["quaternion"] =
                serde_json::json!([quaternion[0], quaternion[1], quaternion[2], quaternion[3]]);
            merged_poses.insert(
                camera.name.clone(),
                ((center, aligned_rotation), camera_value.clone()),
            );
            merged_cameras.push(camera_value);
        }
        let new_set: std::collections::BTreeSet<String> = new_names.into_iter().collect();
        if let Some(points) = window.get("points").and_then(|v| v.as_array()) {
            for point in points {
                let Some(observations) = point.get("observations").and_then(|v| v.as_array()) else {
                    continue;
                };
                let belongs_to_new = !observations.is_empty()
                    && observations.iter().all(|observation| {
                        observation
                            .get("camera")
                            .and_then(|v| v.as_str())
                            .is_some_and(|name| new_set.contains(name))
                    });
                if !belongs_to_new {
                    continue;
                }
                let xyz = vec3(point, "xyz")?;
                let aligned = mul_vec(a, xyz);
                let moved = [
                    scale * aligned[0] + translation[0],
                    scale * aligned[1] + translation[1],
                    scale * aligned[2] + translation[2],
                ];
                let mut point_value = point.clone();
                point_value["xyz"] = serde_json::json!(moved);
                merged_points.push(point_value);
            }
        }
    }
    // Global fit/holdout split: last four views held out (or interior every
    // fourth) regardless of which window certified a frame.
    let total = merged_cameras.len();
    for (index, camera) in merged_cameras.iter_mut().enumerate() {
        let holdout = if interior_holdout {
            index % 4 == 3 && index + 1 < total
        } else {
            index >= total.saturating_sub(4)
        };
        camera["split"] = serde_json::json!(if holdout { "holdout" } else { "fit" });
    }
    let first_name = merged_cameras
        .first()
        .and_then(|c| c["name"].as_str())
        .unwrap_or_default()
        .to_string();
    let last_name = merged_cameras
        .last()
        .and_then(|c| c["name"].as_str())
        .unwrap_or_default()
        .to_string();
    let mut output = first.clone();
    output["window"] = serde_json::json!(format!("{first_name}..{last_name}"));
    output["cameras"] = serde_json::Value::Array(merged_cameras);
    output["points"] = serde_json::Value::Array(merged_points);
    output["solver"] = serde_json::json!({
        "name": "rheo-solver",
        "mode": "multi-window-cycle-certified-tree",
        "oracle": false,
    });
    Ok(output)
}

#[allow(clippy::too_many_arguments)]
fn run_stitched_windows(
    work: &Path,
    chain_len: usize,
    width: usize,
    max_points: usize,
    threshold_px: f64,
    hfov_deg: f64,
    no_oracle: bool,
    depth_dir: Option<&Path>,
    depth_gauge: Option<f64>,
    write_evidence: &str,
) -> Result<(), String> {
    let frames_dir = work.join("frames");
    let mut names: Vec<String> = std::fs::read_dir(&frames_dir)
        .map_err(|error| format!("{}: {error}", frames_dir.display()))?
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|path| {
            path.extension()
                .is_some_and(|ext| ext == "png" || ext == "jpg" || ext == "jpeg")
        })
        .map(|path| {
            path.file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    names.sort();
    let total = names.len();
    if total <= chain_len {
        return Err("window stitch requested but frames fit one window".into());
    }
    let window = chain_len.max(4).min(total);
    let overlap = (window / 3).max(4).min(window - 1);
    let step = (window - overlap).max(1);
    let mut starts = Vec::new();
    let mut start = 0usize;
    while start + window < total {
        starts.push(start);
        start += step;
    }
    let last = total - window;
    if starts.last().copied() != Some(last) {
        starts.push(last);
    }
    let executable = std::env::current_exe().map_err(|error| error.to_string())?;
    let scratch = work.join(".motor_windows");
    let _ = std::fs::remove_dir_all(&scratch);
    std::fs::create_dir_all(&scratch)
        .map_err(|error| format!("{}: {error}", scratch.display()))?;
    let mut windows = Vec::with_capacity(starts.len());
    for (index, start) in starts.iter().enumerate() {
        let path = scratch.join(format!("window_{index:03}.json"));
        let mut command = std::process::Command::new(&executable);
        command.arg(work);
        if no_oracle {
            command.arg("--no-oracle");
        }
        if let Some(dir) = depth_dir {
            command.arg("--depth-dir").arg(dir);
        }
        if let Some(gauge) = depth_gauge {
            command.arg("--depth-gauge").arg(gauge.to_string());
        }
        command
            .arg("--width").arg(width.to_string())
            .arg("--views").arg(max_points.to_string())
            .arg("--threshold").arg(threshold_px.to_string())
            .arg("--chain").arg(window.to_string())
            .arg("--start").arg(start.to_string())
            .arg("--hfov").arg(hfov_deg.to_string())
            .arg("--certify")
            .arg("--write-evidence").arg(&path);
        println!(
            "window chain: window {index} frames {}..{}",
            start + 1,
            start + window
        );
        let status = command
            .status()
            .map_err(|error| format!("window {index} spawn: {error}"))?;
        if !status.success() || !path.exists() {
            return Err(format!(
                "window {index} (frames {}..{}) failed to certify; no fragmented evidence exported",
                start + 1,
                start + window
            ));
        }
        let text = std::fs::read_to_string(&path)
            .map_err(|error| format!("{}: {error}", path.display()))?;
        windows.push(
            serde_json::from_str::<serde_json::Value>(&text)
                .map_err(|error| format!("{}: {error}", path.display()))?,
        );
    }
    let interior = rheo_env::var("RHEO_HOLDOUT_INTERIOR").is_ok();
    let evidence = stitch_window_values(&windows, interior)?;
    std::fs::write(
        write_evidence,
        serde_json::to_string_pretty(&evidence).map_err(|error| error.to_string())?,
    )
    .map_err(|error| format!("{write_evidence}: {error}"))?;
    let count = evidence["cameras"].as_array().map_or(0, |v| v.len());
    let points = evidence["points"].as_array().map_or(0, |v| v.len());
    println!(
        "window chain: {} certified windows stitched -> {} cameras, {} points -> {}",
        windows.len(),
        count,
        points,
        write_evidence
    );
    let _ = std::fs::remove_dir_all(&scratch);
    Ok(())
}

fn main() -> Result<(), String> {
    let mut work = PathBuf::new();
    let mut chain_len = 20usize;
    let mut width = 960usize;
    let mut max_points = 3000usize;
    let mut threshold_px = 1.5f64;
    let mut start = 0usize;
    let mut depth_gauge: Option<f64> = None;
    let mut calibrate = false;
    let mut no_oracle = false;
    let mut hfov_deg = 90.0f64;
    let mut write_evidence: Option<String> = None;
    let mut certify = false;
    let mut stitch_windows = false;
    let mut close_loop = false;
    let mut closure_factor = 4usize;
    let mut depth_dir: Option<PathBuf> = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--chain" => chain_len = args.next().ok_or("--chain N")?.parse().map_err(|e| format!("{e}"))?,
            "--width" => width = args.next().ok_or("--width N")?.parse().map_err(|e| format!("{e}"))?,
            "--views" => max_points = args.next().ok_or("--views N")?.parse().map_err(|e| format!("{e}"))?,
            "--threshold" => threshold_px = args.next().ok_or("--threshold PX")?.parse().map_err(|e| format!("{e}"))?,
            "--start" => start = args.next().ok_or("--start N")?.parse().map_err(|e| format!("{e}"))?,
            "--depth-gauge" => depth_gauge = Some(args.next().ok_or("--depth-gauge X")?.parse().map_err(|e| format!("{e}"))?),
            "--calibrate" => calibrate = true,
            "--no-oracle" => no_oracle = true,
            "--hfov" => hfov_deg = args.next().ok_or("--hfov DEG")?.parse().map_err(|e| format!("{e}"))?,
            "--write-evidence" => write_evidence = Some(args.next().ok_or("--write-evidence PATH")?),
            "--certify" => certify = true,
            "--stitch-windows" => stitch_windows = true,
            "--depth-dir" => depth_dir = Some(PathBuf::from(args.next().ok_or("--depth-dir DIR")?)),
            "--close" => close_loop = true,
            "--closure-factor" => closure_factor = args.next().ok_or("--closure-factor N")?.parse().map_err(|e| format!("{e}"))?,
            other => work = PathBuf::from(other),
        }
    }
    if work.as_os_str().is_empty() {
        return Err("usage: motor_chain <workdir> [--chain N] [--width PX] [--views K]".into());
    }
    if stitch_windows {
        let frame_count = std::fs::read_dir(work.join("frames"))
            .map_err(|error| format!("{}: {error}", work.join("frames").display()))?
            .filter_map(|entry| entry.ok().map(|e| e.path()))
            .filter(|path| {
                path.extension()
                    .is_some_and(|ext| ext == "png" || ext == "jpg" || ext == "jpeg")
            })
            .count();
        if frame_count > chain_len {
            let path = write_evidence
                .clone()
                .ok_or("--stitch-windows needs --write-evidence PATH")?;
            if !certify {
                return Err("--stitch-windows needs --certify".into());
            }
            run_stitched_windows(
                &work,
                chain_len,
                width,
                max_points,
                threshold_px,
                hfov_deg,
                no_oracle,
                depth_dir.as_deref(),
                depth_gauge,
                &path,
            )?;
            return Ok(());
        }
    }
    // Oracle mode reads evidence.json; --no-oracle ingests a frames directory
    // directly (the solver replaces COLMAP, so the oracle stops being a
    // dependency of the instrument — it only ever scored it).
    let (fx, fy, cx, cy, cameras): (f64, f64, f64, f64, Vec<(String, Oracle)>) =
        if no_oracle {
            let mut names: Vec<String> = Vec::new();
            let frames_dir = work.join("frames");
            let mut entries: Vec<PathBuf> = std::fs::read_dir(&frames_dir)
                .map_err(|error| format!("{}: {error}", frames_dir.display()))?
                .filter_map(|entry| entry.ok().map(|e| e.path()))
                .filter(|path| {
                    path.extension()
                        .is_some_and(|ext| ext == "png" || ext == "jpg" || ext == "jpeg")
                })
                .collect();
            entries.sort();
            if entries.len() < 2 {
                return Err("no-oracle needs at least two frames in <workdir>/frames".into());
            }
            let first_bytes = std::fs::read(&entries[0])
                .map_err(|error| format!("{}: {error}", entries[0].display()))?;
            let first = image::load_from_memory(&first_bytes)
                .map_err(|error| format!("{}: {error}", entries[0].display()))?;
            let (fw, fh) = (first.width() as f64, first.height() as f64);
            let scale = width as f64 / fw;
            let fx_full = (fw * 0.5) / (0.5 * hfov_deg.to_radians()).tan();
            let mut cams = Vec::new();
            for path in &entries {
                names.push(
                    path.file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned(),
                );
                cams.push((
                    names.last().unwrap().clone(),
                    Oracle {
                        rotation: identity(),
                        center: [0.0, 0.0, 0.0],
                    },
                ));
            }
            eprintln!(
                "motor chain: no-oracle mode, {} frames, assumed hfov {hfov_deg} deg (fx {:.1} full res)",
                cams.len(),
                fx_full
            );
            (
                fx_full * scale,
                fx_full * scale,
                fw * 0.5 * scale,
                fh * 0.5 * scale,
                cams,
            )
        } else {
        let text = std::fs::read_to_string(work.join("evidence.json"))
            .map_err(|error| format!("{}: {error}", work.display()))?;
        let value: serde_json::Value = serde_json::from_str(&text).map_err(|e| format!("{e}"))?;
        let intrinsics = &value["intrinsics"];
        let fx = intrinsics["fx"].as_f64().ok_or("intrinsics.fx")?;
        let fy = intrinsics["fy"].as_f64().ok_or("intrinsics.fy")?;
        let cx = intrinsics["cx"].as_f64().unwrap_or(0.0);
        let cy = intrinsics["cy"].as_f64().unwrap_or(0.0);
        let full_width = intrinsics["width"].as_f64().ok_or("intrinsics.width")?;
        let scale = width as f64 / full_width;
        let (fx, fy, cx, cy) = (fx * scale, fy * scale, cx * scale, cy * scale);
        let cameras: Vec<(String, Oracle)> = value["cameras"]
            .as_array()
            .ok_or("cameras")?
            .iter()
            .filter_map(|camera| {
                let name = camera["name"].as_str()?.to_string();
                let quaternion: Vec<f64> = camera["quaternion"]
                    .as_array()?
                    .iter()
                    .map(|v| v.as_f64().unwrap_or(0.0))
                    .collect();
                let center: Vec<f64> = camera["center"]
                    .as_array()?
                    .iter()
                    .map(|v| v.as_f64().unwrap_or(0.0))
                    .collect();
                if quaternion.len() != 4 || center.len() != 3 {
                    return None;
                }
                Some((
                    name,
                    Oracle {
                        rotation: quaternion_rotation([quaternion[0], quaternion[1], quaternion[2], quaternion[3]]),
                        center: [center[0], center[1], center[2]],
                    },
                ))
            })
            .collect();
            (fx, fy, cx, cy, cameras)
        };
    if cameras.len() < 2 {
        return Err("evidence has fewer than two cameras".into());
    }
    // The per-bundle metric gauge is a field of the bundle: the depth frame's
    // unit against the reconstruction frame's, calibrated once and reloaded.
    // Provenance is explicit: a calibrated value is not an observation.
    if depth_gauge.is_none() {
        if let Ok(text) = std::fs::read_to_string(work.join("metric_gauge.json")) {
            if let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) {
                depth_gauge = value["metric_gauge"].as_f64();
                if let Some(gauge) = depth_gauge {
                    println!("metric gauge: {gauge:.3} (from metric_gauge.json)");
                }
            }
        }
    }
    let depth_gauge = depth_gauge.unwrap_or(1.0);
    let cameras: Vec<(String, Oracle)> = cameras.into_iter().skip(start).collect();
    let count = chain_len.min(cameras.len());
    println!(
        "motor chain: {} / {} cameras, working width {} (xf {:.1})",
        count,
        cameras.len(),
        width,
        fx
    );

    // Build the frame list first: the evidence export needs the camera names.
    let cameras_list: Vec<(String, Oracle)> = cameras
        .iter()
        .map(|(name, oracle)| {
            (
                name.clone(),
                Oracle { rotation: oracle.rotation, center: oracle.center },
            )
        })
        .collect();
    let full_width = std::fs::read(work.join("frames").join(&cameras[0].0))
        .ok()
        .and_then(|bytes| image::load_from_memory(&bytes).ok())
        .map(|image| image.width() as f64)
        .unwrap_or(width as f64);
    let scale_used = width as f64 / full_width.max(1.0);
    let mut frames: Vec<(String, Vec<u8>)> = Vec::new();
    let mut world_masks: Vec<Option<Vec<bool>>> = Vec::new();
    let mut frame_size = (0usize, 0usize);
    let observer_masks_dir = work.join("observer_masks");
    for (name, _) in &cameras[..count] {
        let path = work.join("frames").join(name);
        let bytes = std::fs::read(&path)
            .map_err(|error| format!("{}: {error}", path.display()))?;
        let image = image::load_from_memory(&bytes)
            .map_err(|error| format!("{}: {error}", path.display()))?;
        let height = (image.height() as f64 * width as f64 / image.width() as f64).round() as u32;
        let small = image.resize_exact(width as u32, height.max(2), FilterType::Triangle);
        let luma = small.to_luma8();
        let (sw, sh) = (luma.width() as usize, luma.height() as usize);
        frame_size = (sw, sh);
        // Load observer mask (white = world, black = HUD/viewmodel) so static
        // observer pixels never lock feature matching or zero-parallax checks.
        let mask_path = observer_masks_dir.join(format!("{name}.png"));
        let mask = if mask_path.is_file() {
            std::fs::read(&mask_path)
                .ok()
                .and_then(|raw| image::load_from_memory(&raw).ok())
                .map(|m| {
                    m.resize_exact(sw as u32, sh as u32, FilterType::Nearest)
                        .to_luma8()
                        .into_raw()
                        .into_iter()
                        .map(|v| v >= 128)
                        .collect::<Vec<bool>>()
                })
        } else {
            let rgba = small.to_rgba8();
            let has_alpha_cutout = rgba.pixels().any(|p| p[3] < 128);
            has_alpha_cutout.then(|| rgba.pixels().map(|p| p[3] >= 128).collect())
        };
        world_masks.push(mask);
        frames.push((name.clone(), luma.into_raw()));
    }

    if certify {
        // 3-frame consistency: every pair's rotor is estimated independently,
        // then a pair that fails support is certified iff it agrees (within
        // 5 deg) with BOTH strong neighbours -- constant-velocity continuity.
        // This is a measurement of whether continuity can close the span; the
        // main chain is untouched.
        let gate = Gate { min_inliers: 120, min_ratio: 0.15 };
        let threshold = threshold_px / fx;
        // One estimator for any view pair (consecutive or skip-2).
        let estimate = |a: usize, b: usize| -> Option<Est> {
            let (w, h) = frame_size;
            // Two matcher families, unioned: subpixel flow/NCC (dense, local)
            // and SIFT-like descriptors (scale-aware, structure). A descriptor
            // point within 3 px of a flow source is a duplicate and is dropped;
            // the families are complementary, not alternative opinions.
            let mut correspondences = flow_correspondences_ncc(&frames[a].1, &frames[b].1, w, h);
            if rheo_env::var("RHEO_NO_DESCRIPTOR").is_err() {
                for c in descriptor_correspondences(&frames[a].1, &frames[b].1, w, h) {
                    if !correspondences.iter().any(|x| {
                        (x.from[0] - c.from[0]).abs() < 3.0 && (x.from[1] - c.from[1]).abs() < 3.0
                    }) {
                        correspondences.push(c);
                    }
                }
            }
            let cells_x = 12usize;
            let cells_y = 8usize;
            let per_cell = (max_points / (cells_x * cells_y)).max(8);
            let is_world = |view: usize, x: f32, y: f32| -> bool {
                let Some(mask) = world_masks[view].as_ref() else {
                    return true;
                };
                let xi = x.round() as isize;
                let yi = y.round() as isize;
                xi >= 0
                    && yi >= 0
                    && (xi as usize) < frame_size.0
                    && (yi as usize) < frame_size.1
                    && mask[yi as usize * frame_size.0 + xi as usize]
            };
            let mut buckets: Vec<Vec<(Correspondence, f32)>> = vec![Vec::new(); cells_x * cells_y];
            for c in correspondences.iter().filter(|c| {
                c.score > 1.0
                    && is_world(a, c.from[0], c.from[1])
                    && is_world(b, c.to[0], c.to[1])
            }) {
                let cx_i = ((c.from[0] as usize) * cells_x / frame_size.0).min(cells_x - 1);
                let cy_i = ((c.from[1] as usize) * cells_y / frame_size.1).min(cells_y - 1);
                buckets[cy_i * cells_x + cx_i].push((*c, c.score));
            }
            let mut scored: Vec<(Correspondence, f32)> = Vec::new();
            for bucket in buckets.iter_mut() {
                bucket.sort_by(|x, y| y.1.total_cmp(&x.1));
                scored.extend(bucket.iter().take(per_cell).copied());
            }
            scored.sort_by(|x, y| y.1.total_cmp(&x.1));
            scored.truncate(max_points);
            let pa: Vec<[f64; 2]> = scored
                .iter()
                .map(|(c, _)| [((c.from[0] as f64) - cx) / fx, ((c.from[1] as f64) - cy) / fy])
                .collect();
            let pb: Vec<[f64; 2]> = scored
                .iter()
                .map(|(c, _)| [((c.to[0] as f64) - cx) / fx, ((c.to[1] as f64) - cy) / fy])
                .collect();
            let result = ransac(&pa, &pb, threshold, 400);
            if result.count < 8 {
                return None;
            }
            decompose(result.essential, &pa, &pb).map(|(r, t)| {
                let (ia, ib): (Vec<[f64; 2]>, Vec<[f64; 2]>) = (0..pa.len())
                    .filter(|&k| result.inliers[k])
                    .map(|k| (pa[k], pb[k]))
                    .unzip();
                let cheirality = rheo_solver::motor::cheirality_fraction(r, t, &ia, &ib);
                Est {
                    r,
                    inliers: result.count,
                    matches: pa.len(),
                    cheirality,
                    pa: pa.clone(),
                    pb: pb.clone(),
                    mask: result.inliers.clone(),
                }
            })
        };
        let mut estimates: Vec<Option<Est>> = Vec::new();
        for index in 0..count - 1 {
            estimates.push(estimate(index, index + 1));
        }
        let mut skip2: Vec<Option<Est>> = Vec::new();
        for index in 0..count.saturating_sub(2) {
            skip2.push(estimate(index, index + 2));
        }
        // Longer skip edges (3, 4 views apart) exist to bridge clusters the
        // consecutive/skip-2 support cannot connect. They are edges of the
        // same kind: admitted only by the same support gate.
        let mut longs: Vec<(usize, usize, Est)> = Vec::new();
        for gap in 3..=8usize {
            for index in 0..count.saturating_sub(gap) {
                if let Some(est) = estimate(index, index + gap) {
                    if gate.admit(est.inliers, est.matches) && est.cheirality >= 0.60 {
                        longs.push((index, index + gap, est));
                    }
                }
            }
        }
        println!("long edges: {} admitted (skip 3-8)", longs.len());
        let strong: Vec<bool> = estimates
            .iter()
            .map(|e| {
                e.as_ref()
                    .map(|est| gate.admit(est.inliers, est.matches) && est.cheirality >= 0.60)
                    .unwrap_or(false)
            })
            .collect();
        // Independent closure: every skip-2 edge closes a triangle with its
        // two consecutive edges. The cycle residual is a chain-of-edges test -
        // it never uses a direct 0->N estimate, so it can certify a component
        // whose endpoints do not see each other.
        let mut cycles_certified = false;
        {
            let mut residuals: Vec<f64> = Vec::new();
            for index in 0..estimates.len().saturating_sub(1) {
                let a = estimates[index].as_ref();
                let b = estimates.get(index + 1).and_then(|e| e.as_ref());
                let c = skip2.get(index).and_then(|e| e.as_ref());
                if let (Some(a), Some(b), Some(c)) = (a, b, c) {
                    if gate.admit(a.inliers, a.matches)
                        && gate.admit(b.inliers, b.matches)
                        && gate.admit(c.inliers, c.matches)
                    {
                        let composed = compose(b.r, a.r);
                        residuals.push(rotation_error(composed, c.r));
                    }
                }
            }
            if residuals.len() >= 3 {
                residuals.sort_by(f64::total_cmp);
                let at = |q: f64| residuals[((residuals.len() - 1) as f64 * q) as usize];
                let (median, p90) = (at(0.5), at(0.9));
                println!(
                    "cycle certification: {} triangles, median {:.2} deg, p90 {:.2} deg -> {}",
                    residuals.len(),
                    median,
                    p90,
                    if p90 <= 3.0 { "CERTIFIED" } else { "REFUSED (p90 > 3 deg)" }
                );
                cycles_certified = p90 <= 3.0;
            } else {
                println!("cycle certification: fewer than 3 closed triangles (cannot certify)");
            }
        }

        // True joint estimation: rotation averaging over every supported
        // edge (consecutive + skip-2), instead of composing a chain and
        // patching weak links. Absolute rotors R_i (world -> camera_i) are
        // relaxed so each edge's measured relative rotor is best satisfied.
        // The endpoint closure is then tested against a direct estimate that
        // is NOT an edge of the average, so internal consistency cannot fake it.
        let mut edges: Vec<Edge> = Vec::new();
        for (index, est) in estimates.iter().enumerate() {
            if let Some(est) = est {
                if gate.admit(est.inliers, est.matches) && est.cheirality >= 0.60 {
                    edges.push(Edge {
                        i: index,
                        j: index + 1,
                        r: est.r,
                        w: est.cheirality,
                        pa: est.pa.clone(),
                        pb: est.pb.clone(),
                        mask: est.mask.clone(),
                    });
                }
            }
        }
        for (index, est) in skip2.iter().enumerate() {
            if let Some(est) = est {
                if gate.admit(est.inliers, est.matches) && est.cheirality >= 0.60 {
                    edges.push(Edge {
                        i: index,
                        j: index + 2,
                        r: est.r,
                        w: est.cheirality,
                        pa: est.pa.clone(),
                        pb: est.pb.clone(),
                        mask: est.mask.clone(),
                    });
                }
            }
        }
        for (i, j, est) in &longs {
            edges.push(Edge {
                i: *i,
                j: *j,
                r: est.r,
                w: est.cheirality,
                pa: est.pa.clone(),
                pb: est.pb.clone(),
                mask: est.mask.clone(),
            });
        }
        println!(
            "rotation-average: {} supported edges over {} views ({} consecutive, {} skip-2)",
            edges.len(),
            count,
            edges.iter().filter(|e| e.j - e.i == 1).count(),
            edges.iter().filter(|e| e.j - e.i == 2).count()
        );
        // Connectivity, not edge count, is what a graph average needs.
        let mut parent: Vec<usize> = (0..count).collect();
        fn find(parent: &mut Vec<usize>, x: usize) -> usize {
            let mut root = x;
            while parent[root] != root {
                root = parent[root];
            }
            let mut node = x;
            while parent[node] != root {
                let next = parent[node];
                parent[node] = root;
                node = next;
            }
            root
        }
        for edge in &edges {
            let (a, b) = (find(&mut parent, edge.i), find(&mut parent, edge.j));
            if a != b {
                parent[a] = b;
            }
        }
        let mut component_members: std::collections::BTreeMap<usize, Vec<usize>> = std::collections::BTreeMap::new();
        for index in 0..count {
            component_members.entry(find(&mut parent, index)).or_default().push(index);
        }
        let mut component: Vec<usize> = Vec::new();
        for members in component_members.values() {
            if members.len() > component.len()
                || (members.len() == component.len()
                    && !members.is_empty()
                    && (component.is_empty() || members[0] < component[0]))
            {
                component = members.clone();
            }
        }
        let largest = component.len();
        println!(
            "rotation-average: largest supported component {} of {} views ({}..{})",
            largest,
            count,
            component.first().copied().unwrap_or(0),
            component.last().copied().unwrap_or(0)
        );
        // The largest component is the world that the data supports; a stray
        // unlinked view must not forbid averaging and exporting the rest
        // (measured Q2 RTX: 17/20 connected with closed cycles and closure).
        if largest >= 16 && edges.len() + 1 >= largest {
            // Initialise by chaining consecutive edges (identity elsewhere).
            let mut abs: Vec<Mat3> = vec![identity(); count];
            for index in 0..count - 1 {
                if let Some(est) = estimates[index].as_ref() {
                    abs[index + 1] = compose(est.r, abs[index]);
                } else {
                    abs[index + 1] = abs[index];
                }
            }
            // Geodesic relaxation: pull each node toward its edge predictions.
            for _ in 0..120 {
                for edge in &edges {
                    let pred = compose(edge.r, abs[edge.i]);
                    let v = rotation_log(compose(transpose(abs[edge.j]), pred));
                    let step = [
                        0.25 * edge.w * v[0],
                        0.25 * edge.w * v[1],
                        0.25 * edge.w * v[2],
                    ];
                    abs[edge.j] = compose(abs[edge.j], rotation_exp(step));
                    // Symmetric pull on the leading node.
                    let pred_rev = compose(transpose(edge.r), abs[edge.j]);
                    let v2 = rotation_log(compose(transpose(abs[edge.i]), pred_rev));
                    let step2 = [
                        0.25 * edge.w * v2[0],
                        0.25 * edge.w * v2[1],
                        0.25 * edge.w * v2[2],
                    ];
                    abs[edge.i] = compose(abs[edge.i], rotation_exp(step2));
                }
            }
            // Oracle error of the averaged rotors over the longest connected
            // span, and endpoint closure vs a direct (non-edge) estimate.
            if !no_oracle {
                let mut worst = 0.0f64;
                let mut sum = 0.0f64;
                let mut n = 0usize;
                for &index in &component {
                    let r_or = compose(cameras_list[index].1.rotation, transpose(cameras_list[0].1.rotation));
                    let err = rotation_error(abs[index], r_or);
                    worst = worst.max(err);
                    sum += err;
                    n += 1;
                }
                println!(
                    "rotation-average vs oracle: mean {:.2} deg, worst {:.2} deg over {} component views",
                    sum / n.max(1) as f64,
                    worst,
                    n
                );
            }
            // The closure edge spans the whole run; it is never an edge of
            // the average (skip-2 only reaches 2), so this is independent.
            let component_set: std::collections::BTreeSet<usize> = component.iter().copied().collect();
            let component_edges: Vec<&Edge> = edges
                .iter()
                .filter(|edge| component_set.contains(&edge.i) && component_set.contains(&edge.j))
                .collect();
            let mut edge_residuals: Vec<f64> = component_edges
                .iter()
                .map(|edge| {
                    let predicted = compose(edge.r, abs[edge.i]);
                    rotation_error(abs[edge.j], predicted)
                })
                .collect();
            edge_residuals.sort_by(|a, b| a.total_cmp(b));
            let at = |q: f64| -> f64 {
                if edge_residuals.is_empty() {
                    0.0
                } else {
                    edge_residuals[((edge_residuals.len() - 1) as f64 * q) as usize]
                }
            };
            println!(
                "rotation-average edge residual: median {:.2} deg, p90 {:.2} deg, max {:.2} deg over {} edges",
                at(0.5),
                at(0.9),
                at(1.0),
                edge_residuals.len()
            );
            let first = component[0];
            let last = *component.last().unwrap_or(&first);
            // Cycle certification on the selected component only: disconnected
            // frames are labelled out of the world and must not poison its gate.
            let mut component_residuals: Vec<f64> = Vec::new();
            for index in 0..count.saturating_sub(2) {
                let tri = [index, index + 1, index + 2];
                if !tri.iter().all(|v| component_set.contains(v)) {
                    continue;
                }
                let a = estimates[index].as_ref();
                let b = estimates.get(index + 1).and_then(|e| e.as_ref());
                let c = skip2.get(index).and_then(|e| e.as_ref());
                if let (Some(a), Some(b), Some(c)) = (a, b, c) {
                    if gate.admit(a.inliers, a.matches)
                        && gate.admit(b.inliers, b.matches)
                        && gate.admit(c.inliers, c.matches)
                    {
                        component_residuals.push(rotation_error(compose(b.r, a.r), c.r));
                    }
                }
            }
            let mut component_cycles_certified = cycles_certified;
            if component_residuals.len() >= 3 {
                component_residuals.sort_by(f64::total_cmp);
                let at = |q: f64| component_residuals[((component_residuals.len() - 1) as f64 * q) as usize];
                let p90 = at(0.9);
                component_cycles_certified = p90 <= 3.0;
                println!(
                    "component cycle certification: {} triangles, median {:.2} deg, p90 {:.2} deg -> {}",
                    component_residuals.len(),
                    at(0.5),
                    p90,
                    if component_cycles_certified { "CERTIFIED" } else { "REFUSED (p90 > 3 deg)" }
                );
            }
            let direct = estimate(first, last);
            let mut closure_ok = true;
            let mut closure_verdict = "INCONCLUSIVE (weak closure support)";
            match &direct {
                Some(c) => {
                    let relative = compose(abs[last], transpose(abs[first]));
                    let residual = rotation_error(relative, c.r);
                    let admitted = gate.admit(c.inliers, c.matches) && c.cheirality >= 0.60;
                    if admitted {
                        closure_ok = residual <= 8.0;
                        closure_verdict = if closure_ok { "ACCEPT" } else { "REFUSE" };
                    }
                    println!(
                        "rotation-average closure (direct {first}->{last}): {residual:.2} deg, support {}/{} cheirality {:.2} admitted {} -> {}",
                        c.inliers,
                        c.matches,
                        c.cheirality,
                        admitted,
                        closure_verdict
                    );
                }
                None => println!("rotation-average closure: no direct estimate (cannot certify)"),
            }
            if rheo_env::var_os("RHEO_CLOSURE_DIAG").is_some() {
                for gap in [4usize, 8, 12, 16, 20, 24, 28, 32, 36, count.saturating_sub(1)] {
                    if gap == 0 || gap >= count { continue; }
                    if let Some(c) = estimate(0, gap) {
                        let residual = rotation_error(abs[gap], c.r);
                        println!(
                            "closure diag 0->{gap}: residual {residual:.2} deg, support {}/{} ({:.0}%), cheirality {:.2}, admitted {}",
                            c.inliers,
                            c.matches,
                            100.0 * c.inliers as f64 / c.matches.max(1) as f64,
                            c.cheirality,
                            gate.admit(c.inliers, c.matches) && c.cheirality >= 0.60
                        );
                    } else {
                        println!("closure diag 0->{gap}: no estimate");
                    }
                }
            }
            // Export native evidence from the certified component, not the
            // streaming chain: the averaged rotors plus depth-measured
            // baselines over a spanning tree of the supported edges.
            if let Some(path) = write_evidence.as_ref() {
                if component_cycles_certified && closure_ok {
                    // Export the certified connected component anchored at its
                    // own first view; disconnected frames are labelled out of
                    // the world rather than poisoning the certified subset.
                    let anchor_t = transpose(abs[first]);
                    let map: std::collections::BTreeMap<usize, usize> = component
                        .iter()
                        .enumerate()
                        .map(|(k, &index)| (index, k))
                        .collect();
                    let sub_abs: Vec<Mat3> = component
                        .iter()
                        .map(|&index| compose(abs[index], anchor_t))
                        .collect();
                    let sub_cameras: Vec<(String, Oracle)> = component
                        .iter()
                        .map(|&index| {
                            let (name, oracle) = &cameras_list[index];
                            (
                                name.clone(),
                                Oracle { rotation: oracle.rotation, center: oracle.center },
                            )
                        })
                        .collect();
                    let sub_edges: Vec<Edge> = component_edges
                        .iter()
                        .filter_map(|edge| {
                            let i = *map.get(&edge.i)?;
                            let j = *map.get(&edge.j)?;
                            Some(Edge {
                                i,
                                j,
                                r: edge.r,
                                w: edge.w,
                                pa: edge.pa.clone(),
                                pb: edge.pb.clone(),
                                mask: edge.mask.clone(),
                            })
                        })
                        .collect();
                    println!(
                        "certified component export: {largest}/{count} views ({}..{}), cycles closed, closure closed -> anchored at {}",
                        first, last, cameras_list[first].0
                    );
                    export_certified(
                        path,
                        &sub_abs,
                        &sub_edges,
                        &sub_cameras,
                        [fx, fy, cx, cy],
                        frame_size,
                        scale_used,
                        &depth_dir.clone().unwrap_or_else(|| work.join("dp2_depth")),
                        depth_gauge,
                        no_oracle,
                    )?;
                } else {
                    eprintln!(
                        "write-evidence: certified component {largest}/{count}, cycles {}, closure {}; refusing to export an uncertified world",
                        if component_cycles_certified { "closed" } else { "open" },
                        if closure_ok { "closed" } else { "open" }
                    );
                }
            }
        } else {
            println!("rotation-average: too few supported edges to average");
        }

        // Joint 3-view rotor: a weak pair i is replaced by R_{i-1->i+1} *
        // R_{i-1->i}^T when the leading pair and the skip-2 pair are both
        // strong. The middle pair's own (bad) estimate is discarded, so it
        // cannot poison the chain step.
        // A weak pair starts with no rotation; only a strong pair keeps its
        // own, or a joint 3-view solve supplies one. (Seeding weak pairs with
        // their own estimate made every run look contiguous.)
        let mut corrected: Vec<Option<Mat3>> = estimates
            .iter()
            .enumerate()
            .map(|(index, e)| {
                if strong[index] {
                    e.as_ref().map(|est| est.r)
                } else {
                    None
                }
            })
            .collect();
        let mut jointly = 0usize;
        for index in 1..estimates.len() {
            if strong[index] {
                continue;
            }
            let lead_strong = strong[index - 1] || corrected[index - 1].is_some();
            let lead = estimates[index - 1].as_ref();
            let jump = skip2.get(index - 1).and_then(|e| e.as_ref());
            if lead_strong && let (Some(lead), Some(jump)) = (lead, jump) {
                if gate.admit(jump.inliers, jump.matches) && jump.cheirality >= 0.60 {
                    let r = compose(jump.r, transpose(lead.r));
                    corrected[index] = Some(r);
                    jointly += 1;
                }
            }
        }
        // Longest run of corrected (admitted or jointly solved) pairs.
        let mut best_run = (0usize, 0usize);
        let mut run_start = 0usize;
        for index in 0..=corrected.len() {
            let on = index < corrected.len() && corrected[index].is_some();
            if on && (index == 0 || corrected[index - 1].is_none()) {
                run_start = index;
            }
            if !on && index > 0 && corrected[index - 1].is_some() {
                let len = index - run_start;
                if len > best_run.0 {
                    best_run = (len, run_start);
                }
            }
        }
        // Span is not correctness: a long run can drift. Gate it by a direct
        // estimate between the run's endpoints (a closure edge), oracle-free.
        let run_start = best_run.1;
        let run_end = best_run.1 + best_run.0;
        if best_run.0 >= 2 {
            let closure = estimate(run_start, run_end);
            let mut acc = identity();
            for index in run_start..run_end {
                if let Some(r) = corrected[index] {
                    acc = compose(r, acc);
                }
            }
            match closure {
                Some(c) => {
                    let residual = rotation_error(acc, c.r);
                    let admitted = gate.admit(c.inliers, c.matches) && c.cheirality >= 0.60;
                    let verdict = if !admitted {
                        "INCONCLUSIVE (weak closure support)"
                    } else if residual <= 8.0 {
                        "ACCEPT"
                    } else {
                        "REFUSE"
                    };
                    println!(
                        "joint-3view closure: {residual:.2} deg over {} views, support {}/{} cheirality {:.2} admitted {} (gate 8 deg) -> {}",
                        run_end - run_start + 1,
                        c.inliers,
                        c.matches,
                        c.cheirality,
                        admitted,
                        verdict
                    );
                }
                None => println!("joint-3view closure: no estimate (REFUSE)"),
            }
        }
        println!(
            "joint-3view: {} pairs, {} strong, {} jointly solved, longest run {} pairs ({} views) at pair {}",
            estimates.len(),
            strong.iter().filter(|s| **s).count(),
            jointly,
            best_run.0,
            best_run.0 + 1,
            best_run.1
        );
        // Composition over the run, scored against the oracle when present.
        let mut acc = identity();
        let mut oracle_acc = identity();
        let mut worst = 0.0f64;
        for index in best_run.1..best_run.1 + best_run.0 {
            if let Some(r) = corrected[index] {
                acc = compose(r, acc);
                let ra = cameras_list[index].1.rotation;
                let rb = cameras_list[index + 1].1.rotation;
                let r_or = compose(rb, transpose(ra));
                oracle_acc = compose(r_or, oracle_acc);
                if !no_oracle {
                    let err = rotation_error(acc, oracle_acc);
                    worst = worst.max(err);
                    println!(
                        "  {}->{}: step {:.2} deg, cumulative {:.2} deg vs oracle {:.2} deg{}",
                        cameras_list[index].0,
                        cameras_list[index + 1].0,
                        rotation_angle(r),
                        rotation_angle(acc),
                        err,
                        if strong[index] { "" } else { " [joint]" }
                    );
                }
            }
        }

        return Ok(());
    }

    let gate = Gate { min_inliers: 120, min_ratio: 0.15 };
    let mut segments: Vec<Segment> = Vec::new();
    let mut segment = Segment {
        start: cameras[0].0.clone(),
        views: 1,
        cumulative_error_deg: 0.0,
    };
    let mut est_cum = identity();
    let mut oracle_cum = identity();
    let mut admitted = 0usize;
    let mut refused = 0usize;
    // Metric translation: the chained motor keeps a rotor and a metric
    // baseline, anchored by the depth fields. Positions are then a claim, not
    // just a sequence of rotations.
    let depth_root = depth_dir.unwrap_or_else(|| work.join("dp2_depth"));
    let mut depth_cache: Vec<Option<Depth>> = (0..count).map(|_| None).collect();
    let mut t_cum = [0.0f64; 3];
    let mut est_abs: Vec<Mat3> = vec![identity()];
    let mut est_t: Vec<[f64; 3]> = vec![[0.0; 3]];
    let mut oracle_abs: Vec<Mat3> = vec![identity()];
    let mut scale_ratios: Vec<f64> = Vec::new();
    let mut position_errors: Vec<f64> = Vec::new();

    for index in 0..count - 1 {
        let (name_a, a) = &cameras[index];
        let (name_b, b) = &cameras[index + 1];
        let (w, h) = frame_size;
        // The oracle's own relative motor for this pair (independent of flow).
        let r_or = {
            let mut product = [[0.0f64; 3]; 3];
            for i in 0..3 {
                for j in 0..3 {
                    let mut sum = 0.0;
                    for k in 0..3 {
                        sum += b.rotation[i][k] * a.rotation[j][k];
                    }
                    product[i][j] = sum;
                }
            }
            product
        };
        let t_or = {
            let d = [
                a.center[0] - b.center[0],
                a.center[1] - b.center[1],
                a.center[2] - b.center[2],
            ];
            let mut out = [0.0f64; 3];
            for i in 0..3 {
                out[i] = b.rotation[i][0] * d[0] + b.rotation[i][1] * d[1] + b.rotation[i][2] * d[2];
            }
            out
        };
        oracle_cum = compose(r_or, oracle_cum);
        oracle_abs.push(oracle_cum);

        let threshold = threshold_px / fx;
        // Depth fields for the metric baseline (loaded once per view).
        let stem_a = name_a.rsplit_once('.').map_or(name_a.as_str(), |(s, _)| s);
        let stem_b = name_b.rsplit_once('.').map_or(name_b.as_str(), |(s, _)| s);
        if depth_cache[index].is_none() {
            depth_cache[index] = read_depth(&depth_root.join(format!("{stem_a}.npy"))).ok();
        }
        if depth_cache[index + 1].is_none() {
            depth_cache[index + 1] = read_depth(&depth_root.join(format!("{stem_b}.npy"))).ok();
        }

        // Adaptive basin: a fast capture moves farther than the fine +/-24 px
        // search can span. Try the fine flow, then the coarse-to-fine pyramid
        // (factor 2, then 3). A wider basin must earn admission through the
        // same support gate; if none clears it, the best fine result is kept
        // (and refused, as before).
        let mut cheirality = 0.0f64;
        let mut chosen: Option<(
            Vec<(Correspondence, f32)>,
            Vec<[f64; 2]>,
            Vec<[f64; 2]>,
            rheo_solver::motor::RansacResult,
            Option<(Mat3, [f64; 3], f64, f64)>,
            bool,
            usize,
        )> = None;
        for factor in [1usize, 2] {
            let correspondences = if factor == 1 {
                flow_correspondences_ncc(&frames[index].1, &frames[index + 1].1, w, h)
            } else {
                flow_correspondences_coarse(&frames[index].1, &frames[index + 1].1, w, h, factor)
            };
            let cells_x = 12usize;
            let cells_y = 8usize;
            let per_cell = (max_points / (cells_x * cells_y)).max(8);
            let is_world = |view: usize, x: f32, y: f32| -> bool {
                let Some(mask) = world_masks[view].as_ref() else {
                    return true;
                };
                let xi = x.round() as isize;
                let yi = y.round() as isize;
                xi >= 0
                    && yi >= 0
                    && (xi as usize) < frame_size.0
                    && (yi as usize) < frame_size.1
                    && mask[yi as usize * frame_size.0 + xi as usize]
            };
            let mut buckets: Vec<Vec<(Correspondence, f32)>> = vec![Vec::new(); cells_x * cells_y];
            for c in correspondences.iter().filter(|c| {
                c.score > 1.0
                    && is_world(index, c.from[0], c.from[1])
                    && is_world(index + 1, c.to[0], c.to[1])
            }) {
                let cx_i = ((c.from[0] as usize) * cells_x / frame_size.0).min(cells_x - 1);
                let cy_i = ((c.from[1] as usize) * cells_y / frame_size.1).min(cells_y - 1);
                buckets[cy_i * cells_x + cx_i].push((*c, c.score));
            }
            let mut scored: Vec<(Correspondence, f32)> = Vec::new();
            for bucket in buckets.iter_mut() {
                bucket.sort_by(|x, y| y.1.total_cmp(&x.1));
                scored.extend(bucket.iter().take(per_cell).copied());
            }
            scored.sort_by(|x, y| y.1.total_cmp(&x.1));
            scored.truncate(max_points);
            let pa: Vec<[f64; 2]> = scored
                .iter()
                .map(|(c, _)| [((c.from[0] as f64) - cx) / fx, ((c.from[1] as f64) - cy) / fy])
                .collect();
            let pb: Vec<[f64; 2]> = scored
                .iter()
                .map(|(c, _)| [((c.to[0] as f64) - cx) / fx, ((c.to[1] as f64) - cy) / fy])
                .collect();
            let result = ransac(&pa, &pb, threshold, 400);
            let estimate = if result.count >= 8 {
                decompose(result.essential, &pa, &pb).map(|(r, t)| (r, t, rotation_error(r, r_or), baseline_error(t, t_or)))
            } else {
                None
            };
            // Model quality: a motor must place its inliers in front of both
            // cameras. A high-consensus model that triangulates behind a
            // camera is an artefact of repetitive texture, not a motor.
            cheirality = estimate
                .as_ref()
                .map(|(r, t, _, _)| {
                    let (ia, ib): (Vec<[f64; 2]>, Vec<[f64; 2]>) = (0..pa.len())
                        .filter(|&k| result.inliers[k])
                        .map(|k| (pa[k], pb[k]))
                        .unzip();
                    rheo_solver::motor::cheirality_fraction(*r, *t, &ia, &ib)
                })
                .unwrap_or(0.0);
            let admitted_here = match &estimate {
                Some(_) => gate.admit(result.count, pa.len()) && cheirality >= 0.60,
                None => false,
            };
            if admitted_here || chosen.is_none() {
                chosen = Some((scored, pa, pb, result, estimate, admitted_here, factor));
            }
            if admitted_here {
                break;
            }
        }
        let Some((scored, pa, pb, result, estimate, admitted_here, flow_factor)) = chosen else {
            continue;
        };
        if flow_factor > 1 {
            println!("  (basin widened to 1/{flow_factor})");
        }
        if admitted_here {
            let (r, _, step, base) = estimate.as_ref().unwrap();
            est_cum = compose(*r, est_cum);
            est_abs.push(est_cum);
            est_t.push(t_cum);
            segment.views += 1;
            segment.cumulative_error_deg = rotation_error(est_cum, oracle_cum);
            admitted += 1;
            // Metric baseline from the two depth fields at the inliers.
            let mut metric = [0.0f64; 3];
            let mut metric_n = 0usize;
            let mut ts: Vec<[f64; 3]> = Vec::new();
            if let (Some(depth_a), Some(depth_b)) =
                (depth_cache[index].as_ref(), depth_cache[index + 1].as_ref())
            {
                let (w, h) = frame_size;
                for (k, inlier) in result.inliers.iter().enumerate() {
                    if !inlier {
                        continue;
                    }
                    let ca = scored[k].0;
                    let ua = ca.from[0] as f64 / w as f64;
                    let va = ca.from[1] as f64 / h as f64;
                    let ub = ca.to[0] as f64 / w as f64;
                    let vb = ca.to[1] as f64 / h as f64;
                    let (Some(da), Some(db)) = (sample_depth(depth_a, ua, va), sample_depth(depth_b, ub, vb)) else {
                        continue;
                    };
                    let pa3 = [
                        depth_gauge * da as f64 * pa[k][0],
                        depth_gauge * da as f64 * pa[k][1],
                        depth_gauge * da as f64,
                    ];
                    let pb3 = [
                        depth_gauge * db as f64 * pb[k][0],
                        depth_gauge * db as f64 * pb[k][1],
                        depth_gauge * db as f64,
                    ];
                    let rpa = mul_vec(*r, pa3);
                    ts.push([pb3[0] - rpa[0], pb3[1] - rpa[1], pb3[2] - rpa[2]]);
                    if ts.len() >= 300 {
                        break;
                    }
                }
                if !ts.is_empty() {
                    let mut each = [Vec::new(), Vec::new(), Vec::new()];
                    for t in &ts {
                        for c in 0..3 {
                            each[c].push(t[c]);
                        }
                    }
                    for c in 0..3 {
                        each[c].sort_by(f64::total_cmp);
                        metric[c] = each[c][each[c].len() / 2];
                    }
                    metric_n = ts.len();
                }
            }
            let metric_norm = (metric[0] * metric[0] + metric[1] * metric[1] + metric[2] * metric[2]).sqrt();
            let oracle_norm = (t_or[0] * t_or[0] + t_or[1] * t_or[1] + t_or[2] * t_or[2]).sqrt();
            let scale = if oracle_norm > 1e-9 { metric_norm / oracle_norm } else { 0.0 };
            if metric_n > 0 && oracle_norm > 1e-9 {
                scale_ratios.push(scale);
            }
            // Compose the metric motor: x_next = R x + t.
            let rt = mul_vec(*r, t_cum);
            t_cum = [rt[0] + metric[0], rt[1] + metric[1], rt[2] + metric[2]];
            // Camera centre in the first view's frame.
            let rt2 = mul_vec(transpose(*r), t_cum);
            let centre = [-rt2[0], -rt2[1], -rt2[2]];
            let r0t = transpose(cameras[0].1.rotation);
            let d0 = [
                cameras[index + 1].1.center[0] - cameras[0].1.center[0],
                cameras[index + 1].1.center[1] - cameras[0].1.center[1],
                cameras[index + 1].1.center[2] - cameras[0].1.center[2],
            ];
            let oracle_centre = mul_vec(r0t, d0);
            let position_error = ((centre[0] - oracle_centre[0]).powi(2)
                + (centre[1] - oracle_centre[1]).powi(2)
                + (centre[2] - oracle_centre[2]).powi(2))
            .sqrt();
            if !no_oracle {
                position_errors.push(position_error);
            }
            if no_oracle {
                println!(
                    "  {name_a}->{name_b}: flow {}, inliers {} ({:.0}%), step {:.2} deg (no oracle)",
                    pa.len(),
                    result.count,
                    100.0 * result.count as f64 / pa.len().max(1) as f64,
                    step
                );
                continue;
            }
            println!(
                "  {name_a}->{name_b}: flow {}, inliers {} ({:.0}%), step {:.2} deg, baseline {:.2} deg, cumulative {:.2} deg, metric {:.2} / oracle {:.2} ({:.2}x), pos err {:.2}",
                pa.len(),
                result.count,
                100.0 * result.count as f64 / pa.len().max(1) as f64,
                step,
                base,
                segment.cumulative_error_deg,
                metric_norm,
                oracle_norm,
                scale,
                position_error
            );
        } else {
            refused += 1;
            segments.push(segment);
            segment = Segment {
                start: name_b.clone(),
                views: 1,
                cumulative_error_deg: 0.0,
            };
            est_cum = identity();
            oracle_cum = identity();
            println!(
                "  {name_a}->{name_b}: REFUSED (inliers {}/{}, {:.0}%, cheirality {:.2}) -> new segment at {name_b}",
                result.count,
                pa.len(),
                100.0 * result.count as f64 / pa.len().max(1) as f64,
                cheirality
            );
        }
    }
    segments.push(segment);
    println!(
        "admitted {admitted}, refused {refused}, segments {}",
        segments.len()
    );
    for seg in &segments {
        if seg.views > 1 {
            if no_oracle {
                println!(
                    "  segment {}: {} views, total rotation {:.2} deg (no oracle)",
                    seg.start, seg.views, seg.cumulative_error_deg
                );
            } else {
                println!(
                    "  segment {}: {} views, cumulative {:.2} deg",
                    seg.start, seg.views, seg.cumulative_error_deg
                );
            }
        }
    }
    let longest = segments.iter().map(|s| s.views).max().unwrap_or(1);
    let best_error = segments
        .iter()
        .filter(|s| s.views > 1)
        .map(|s| s.cumulative_error_deg)
        .fold(f64::INFINITY, f64::min);
    if no_oracle {
        println!("gate: longest {longest} views (no oracle; cumulative is total rotation)");
    } else {
        println!("gate: longest {longest} views, best cumulative {best_error:.2} deg");
    }
    if !scale_ratios.is_empty() {
        let mut sorted = scale_ratios.clone();
        sorted.sort_by(f64::total_cmp);
        let at = |q: f64| sorted[((sorted.len() - 1) as f64 * q) as usize];
        println!(
            "metric scale vs oracle: p10 {:.2}x p50 {:.2}x p90 {:.2}x (n {})",
            at(0.1),
            at(0.5),
            at(0.9),
            sorted.len()
        );
    }
    if close_loop && segments.len() == 1 && est_abs.len() == count {
        let (name_a, _) = &cameras[0];
        let (name_b, _) = &cameras[count - 1];
        // Wide-baseline witness: a coarse-to-fine pyramid. The flow is solved
        // at 1/factor resolution, where the +/-24 px search basin spans
        // factor*24 px, then refined level by level to full resolution.
        let (cw, ch) = frame_size;
        let correspondences = flow_correspondences_coarse(
            &frames[0].1,
            &frames[count - 1].1,
            cw,
            ch,
            closure_factor,
        );
        let mut scored: Vec<(Correspondence, f32)> = correspondences
            .iter()
            .filter(|c| c.score > 1.0)
            .map(|c| (*c, c.score))
            .collect();
        scored.sort_by(|x, y| y.1.total_cmp(&x.1));
        scored.truncate(max_points);
        let pa: Vec<[f64; 2]> = scored
            .iter()
            .map(|(c, _)| [((c.from[0] as f64) - cx) / fx, ((c.from[1] as f64) - cy) / fy])
            .collect();
        let pb: Vec<[f64; 2]> = scored
            .iter()
            .map(|(c, _)| [((c.to[0] as f64) - cx) / fx, ((c.to[1] as f64) - cy) / fy])
            .collect();
        let result = ransac(&pa, &pb, threshold_px / fx, 400);
        // The closure edge obeys the same support law as the chain: a wide
        // baseline estimated on 9% of the flow is not a witness, and applying
        // its correction makes the chain worse (measured 0.23 -> 4.75 deg).
        // Support is counted in matches, not in resolution: a coarse pass with
        // 20 coherent of 45 is a witness when a fine pass with 143 of 1624 is
        // not (the fine flow cannot span the baseline).
        let closure_support = result.count >= 20
            && result.count as f64 / pa.len().max(1) as f64 >= 0.50;
        if result.count >= 8 && !closure_support {
            println!(
                "loop closure {name_a}->{name_b}: REFUSED (weak support {}/{}, {:.0}%)",
                result.count,
                pa.len(),
                100.0 * result.count as f64 / pa.len().max(1) as f64
            );
        } else if result.count >= 8 {
            if let Some((r_close, t_close)) = decompose(result.essential, &pa, &pb) {
                let chain_rel = *est_abs.last().unwrap();
                let residual = rotation_log(compose(r_close, transpose(chain_rel)));
                let degrees = norm(residual).to_degrees();
                let rms = |a: &[Mat3], b: &[Mat3]| {
                    let mut sum = 0.0;
                    for i in 0..a.len().min(b.len()) {
                        let e = rotation_error(a[i], b[i]);
                        sum += e * e;
                    }
                    (sum / a.len().max(1) as f64).sqrt()
                };
                let before = rms(&est_abs, &oracle_abs);
                let n = (est_abs.len() - 1).max(1) as f64;
                let step = [residual[0] / n, residual[1] / n, residual[2] / n];
                let mut corrected = Vec::with_capacity(est_abs.len());
                for (i, c) in est_abs.iter().enumerate() {
                    let u = rotation_exp([step[0] * i as f64, step[1] * i as f64, step[2] * i as f64]);
                    corrected.push(compose(u, *c));
                }
                let after = rms(&corrected, &oracle_abs);
                // A closure residual larger than the chain's own drift is a
                // failed witness, not a correction: refuse it.
                let apply = degrees < 3.0;
                println!(
                    "loop closure {name_a}->{name_b}: inliers {}/{}, baseline {:.2} (chain path {:.2}), residual {:.2} deg -> {}, RMS {:.2} -> {:.2} deg",
                    result.count,
                    pa.len(),
                    norm(t_close),
                    norm(t_cum),
                    degrees,
                    if apply { "APPLIED" } else { "REFUSED (residual > 3 deg)" },
                    before,
                    after
                );
            }
        } else {
            println!(
                "loop closure {name_a}->{name_b}: REFUSED (inliers {}/{})",
                result.count,
                pa.len()
            );
        }
    }
    if calibrate && !scale_ratios.is_empty() {
        let mut sorted = scale_ratios.clone();
        sorted.sort_by(f64::total_cmp);
        // The scale witness is admitted only inside a robust IQR: a pair whose
        // depth field disagrees with its neighbour's by metres is a measurement
        // failure, not a scale claim. The centre is the median of that core.
        let at = |q: f64| sorted[((sorted.len() - 1) as f64 * q) as usize];
        let (q1, q3) = (at(0.25), at(0.75));
        let iqr = (q3 - q1).max(1e-6);
        let (low, high) = (q1 - 1.5 * iqr, q3 + 1.5 * iqr);
        let mut core: Vec<f64> = sorted.iter().copied().filter(|v| *v >= low && *v <= high).collect();
        if core.len() < 3 {
            core = sorted.clone();
        }
        core.sort_by(f64::total_cmp);
        let median = core[(core.len() - 1) / 2];
        let calibrated = depth_gauge / median;
        println!(
            "scale witness: IQR {:.2}-{:.2} (Tukey {:.2}-{:.2}), core {}/{} pairs, centre {:.3}",
            q1,
            q3,
            low,
            high,
            core.len(),
            sorted.len(),
            median
        );
        let payload = serde_json::json!({
            "metric_gauge": calibrated,
            "previous": depth_gauge,
            "median_scale": median,
            "samples": sorted.len(),
            "provenance": "calibrated_oracle",
        });
        std::fs::write(
            work.join("metric_gauge.json"),
            serde_json::to_string_pretty(&payload).map_err(|e| format!("{e}"))?,
        )
        .map_err(|e| format!("{}: {e}", work.display()))?;
        println!(
            "calibrated metric gauge: {calibrated:.3} (depth gauge {depth_gauge:.3} / robust centre {median:.3}, core {}) -> metric_gauge.json",
            core.len()
        );
    }
    if let Some(path) = write_evidence.as_ref() {
        if segments.len() != 1 {
            eprintln!(
                "write-evidence: chain has {} segments; refusing to export a partial world (pick a contiguous span)",
                segments.len()
            );
        } else {
            // Evidence from the native chain: world = the first camera's frame.
            // R_cum maps world -> camera_i; centre = -R_cum^T t_cum.
            let quaternion = |m: Mat3| -> [f64; 4] {
                let trace = m[0][0] + m[1][1] + m[2][2];
                if trace > 0.0 {
                    let s = (trace + 1.0).sqrt() * 2.0;
                    [
                        0.25 * s,
                        (m[2][1] - m[1][2]) / s,
                        (m[0][2] - m[2][0]) / s,
                        (m[1][0] - m[0][1]) / s,
                    ]
                } else if m[0][0] > m[1][1] && m[0][0] > m[2][2] {
                    let s = (1.0 + m[0][0] - m[1][1] - m[2][2]).sqrt() * 2.0;
                    [
                        (m[2][1] - m[1][2]) / s,
                        0.25 * s,
                        (m[0][1] + m[1][0]) / s,
                        (m[0][2] + m[2][0]) / s,
                    ]
                } else if m[1][1] > m[2][2] {
                    let s = (1.0 + m[1][1] - m[0][0] - m[2][2]).sqrt() * 2.0;
                    [
                        (m[0][2] - m[2][0]) / s,
                        (m[0][1] + m[1][0]) / s,
                        0.25 * s,
                        (m[1][2] + m[2][1]) / s,
                    ]
                } else {
                    let s = (1.0 + m[2][2] - m[0][0] - m[1][1]).sqrt() * 2.0;
                    [
                        (m[1][0] - m[0][1]) / s,
                        (m[0][2] + m[2][0]) / s,
                        (m[1][2] + m[2][1]) / s,
                        0.25 * s,
                    ]
                }
            };
            let mut cameras = Vec::new();
            for (index, (name, _)) in cameras_list.iter().enumerate().take(est_abs.len()) {
                let r = est_abs[index];
                let rt = transpose(r);
                let t = est_t[index];
                let centre = {
                    let c = mul_vec(rt, t);
                    [-c[0], -c[1], -c[2]]
                };
                let flip = |m: Mat3| -> Mat3 {
                    [
                        [m[0][0], -m[0][1], m[0][2]],
                        [-m[1][0], m[1][1], -m[1][2]],
                        [m[2][0], -m[2][1], m[2][2]],
                    ]
                };
                cameras.push(serde_json::json!({
                    "name": name,
                    "split": "fit",
                    "center": [centre[0], -centre[1], centre[2]],
                    "quaternion": quaternion(flip(r)),
                    "covariance": null,
                    "provenance": if index == 0 { "observed" } else { "observed" },
                }));
            }
            let evidence = serde_json::json!({
                "intrinsics": {
                    "width": (frame_size.0 as f64 / scale_used),
                    "height": (frame_size.1 as f64 / scale_used),
                    "fx": fx / scale_used,
                    "fy": fy / scale_used,
                    "cx": cx / scale_used,
                    "cy": cy / scale_used,
                },
                "gauge": { "scale_m_per_unit": 1.0, "camera_height_m": 1.6 },
                "cameras": cameras,
                "points": [],
                "solver": { "name": "rheo-solver", "mode": "groupoid-chain", "oracle": !no_oracle },
            });
            std::fs::write(path, serde_json::to_string_pretty(&evidence).map_err(|e| format!("{e}"))?)
                .map_err(|e| format!("{path}: {e}"))?;
            println!(
                "wrote evidence {path} ({} cameras, intrinsics {:.1}x{:.1}, world = first camera)",
                evidence["cameras"].as_array().map(|a| a.len()).unwrap_or(0),
                evidence["intrinsics"]["width"].as_f64().unwrap_or(0.0),
                evidence["intrinsics"]["height"].as_f64().unwrap_or(0.0)
            );
        }
    }
    if !position_errors.is_empty() {
        let rms = (position_errors.iter().map(|e| e * e).sum::<f64>() / position_errors.len() as f64).sqrt();
        let last = *position_errors.last().unwrap();
        println!("position: RMS {rms:.2}, final {last:.2} (bundle units)");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_constant_depth(path: &Path, value: f32, width: usize, height: usize) {
        let header = format!(
            "{{'descr': '<f2', 'fortran_order': False, 'shape': ({height}, {width}), }}"
        );
        let mut header_bytes = header.into_bytes();
        let pad = (64 - (10 + header_bytes.len() + 1) % 64) % 64;
        header_bytes.extend(std::iter::repeat_n(b' ', pad));
        header_bytes.push(b'\n');
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"\x93NUMPY");
        bytes.push(1);
        bytes.push(0);
        bytes.extend_from_slice(&(header_bytes.len() as u16).to_le_bytes());
        bytes.extend_from_slice(&header_bytes);
        let half = half_from_f32(value);
        for _ in 0..width * height {
            bytes.extend_from_slice(&half.to_le_bytes());
        }
        std::fs::write(path, bytes).unwrap();
    }

    fn half_from_f32(value: f32) -> u16 {
        let bits = value.to_bits();
        let sign = ((bits >> 16) & 0x8000) as u16;
        let exp = (((bits >> 23) & 0xff) as i32) - 127 + 15;
        let mant = ((bits >> 13) & 0x3ff) as u16;
        sign | ((exp as u16) << 10) | mant
    }

    #[test]
    fn stitch_windows_aligns_overlap_scale_rotation_and_holds_out_tail() {
        // Base window: two shared frames plus one new frame from the second.
        // Transform window world -> base world: rotation 90deg y, scale 1.2, t=[2,0,-1].
        let a = rotation_exp([0.0, std::f64::consts::FRAC_PI_2, 0.0]);
        let a_transpose = transpose(a);
        let scale = 1.2f64;
        let translation = [2.0, 0.0, -1.0];
        let mut second_cameras = Vec::new();
        let shared_centers = [[0.5, 0.0, 0.0], [1.0, 0.0, 0.0]];
        for (offset, &center_base) in shared_centers.iter().enumerate() {
            let center_window = mul_vec(a_transpose, [
                (center_base[0] - translation[0]) / scale,
                (center_base[1] - translation[1]) / scale,
                (center_base[2] - translation[2]) / scale,
            ]);
            let r_base = if offset == 0 {
                quaternion_rotation(matrix_quaternion(rotation_exp([0.1, 0.2, -0.1])))
            } else {
                quaternion_rotation(matrix_quaternion(rotation_exp([0.3, 0.5, 0.2])))
            };
            let r_window = compose(r_base, a);
            second_cameras.push(serde_json::json!({
                "name": format!("shared_{offset}"),
                "split": "fit",
                "center": center_window,
                "quaternion": matrix_quaternion(r_window),
            }));
        }
        let new_center_base = [3.0, 0.4, 0.5];
        let new_center_window = mul_vec(a_transpose, [
            (new_center_base[0] - translation[0]) / scale,
            (new_center_base[1] - translation[1]) / scale,
            (new_center_base[2] - translation[2]) / scale,
        ]);
        let new_r_base = quaternion_rotation(matrix_quaternion(rotation_exp([0.0, 0.8, 0.1])));
        let new_r_window = compose(new_r_base, a);
        second_cameras.push(serde_json::json!({
            "name": "0004.jpg",
            "split": "fit",
            "center": new_center_window,
            "quaternion": matrix_quaternion(new_r_window),
        }));
        let second_point_window = mul_vec(a_transpose, [
            (4.0 - translation[0]) / scale,
            (0.5 - translation[1]) / scale,
            (6.0 - translation[2]) / scale,
        ]);
        let base_value = serde_json::json!({
            "schema": "ecrs/evidence/1", "source": "rheo-solver", "window": "a..c",
            "intrinsics": {"width": 8, "height": 6, "fx": 4.0, "fy": 4.0, "cx": 4.0, "cy": 3.0},
            "gauge": {"scale_m_per_unit": 1.0, "camera_height_m": 1.6},
            "cameras": [
                // Use the same shared names so the overlap matches.
                {"name":"shared_0","split":"fit","center":shared_centers[0],"quaternion":matrix_quaternion(quaternion_rotation(matrix_quaternion(rotation_exp([0.1,0.2,-0.1]))))},
                {"name":"shared_1","split":"fit","center":shared_centers[1],"quaternion":matrix_quaternion(quaternion_rotation(matrix_quaternion(rotation_exp([0.3,0.5,0.2]))))},
            ],
            "points": [],
        });
        let second_value = serde_json::json!({
            "schema": "ecrs/evidence/1", "source": "rheo-solver", "window": "b..d",
            "intrinsics": {"width": 8, "height": 6, "fx": 4.0, "fy": 4.0, "cx": 4.0, "cy": 3.0},
            "gauge": {"scale_m_per_unit": 1.0, "camera_height_m": 1.6},
            "cameras": second_cameras,
            "points": [{
                "xyz": second_point_window,
                "observations": [{"camera":"0004.jpg","uv":[0.0,0.0]}],
            }],
        });
        let stitched = stitch_window_values(&[base_value, second_value], false).unwrap();
        let cameras = stitched["cameras"].as_array().unwrap();
        assert_eq!(cameras.len(), 3);
        let added = cameras.iter().find(|c| c["name"] == "0004.jpg").unwrap();
        let center = vec3(added, "center").unwrap();
        for axis in 0..3 {
            assert!((center[axis] - new_center_base[axis]).abs() < 1.0e-5, "{center:?}");
        }
        let rotation = quaternion_rotation(quat4(added, "quaternion").unwrap());
        assert!(rotation_error(rotation, new_r_base) < 1.0e-4);
        let points = stitched["points"].as_array().unwrap();
        assert_eq!(points.len(), 1);
        let xyz = vec3(&points[0], "xyz").unwrap();
        for (got, want) in xyz.iter().zip([4.0, 0.5, 6.0]) {
            assert!((got - want).abs() < 1.0e-5, "{xyz:?}");
        }
        assert_eq!(cameras[2]["split"], "holdout");
    }

    #[test]
    fn export_certified_baseline_uses_rotation_average() {
        let root = std::env::temp_dir().join(format!(
            "rheo_motor_chain_baseline_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        let depth_dir = root.join("dp2_depth");
        std::fs::create_dir_all(&depth_dir).unwrap();
        write_constant_depth(&depth_dir.join("0001.npy"), 3.0, 4, 4);
        write_constant_depth(&depth_dir.join("0002.npy"), 3.0, 4, 4);
        let corners = [(0.05, 0.05), (0.15, 0.1), (-0.1, 0.08), (0.1, -0.12)];
        let pa: Vec<[f64; 2]> = corners.iter().map(|&(x, y)| [x, y]).collect();
        let pb = pa.clone();
        let edge = Edge {
            i: 0,
            j: 1,
            r: rotation_exp([0.0, 0.05, 0.0]),
            w: 1.0,
            pa,
            pb,
            mask: vec![true; 4],
        };
        let cameras = vec![
            ("0001.jpg".to_string(), Oracle { rotation: identity(), center: [0.0; 3] }),
            ("0002.jpg".to_string(), Oracle { rotation: identity(), center: [0.0; 3] }),
        ];
        let out = root.join("evidence.json");
        export_certified(
            out.to_str().unwrap(),
            &[identity(), identity()],
            &[edge],
            &cameras,
            [480.0, 480.0, 240.0, 135.0],
            (480, 270),
            1.0,
            &depth_dir,
            1.0,
            true,
        )
        .unwrap();
        let evidence: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&out).unwrap()).unwrap();
        let center = evidence["cameras"][1]["center"].as_array().unwrap();
        let offset = (center[0].as_f64().unwrap().powi(2)
            + center[1].as_f64().unwrap().powi(2)
            + center[2].as_f64().unwrap().powi(2))
        .sqrt();
        assert!(offset < 0.01, "stationary pair baseline drifted {offset:.3} m");
        let _ = std::fs::remove_dir_all(&root);
    }
    #[test]
    fn export_certified_calibrates_per_view_depth_scale_on_stationary_pair() {
        let root = std::env::temp_dir().join(format!(
            "rheo_motor_chain_scale_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        let depth_dir = root.join("dp2_depth");
        std::fs::create_dir_all(&depth_dir).unwrap();
        write_constant_depth(&depth_dir.join("0001.npy"), 3.0, 4, 4);
        write_constant_depth(&depth_dir.join("0002.npy"), 3.3, 4, 4);
        let mut corners = Vec::new();
        for y in [-0.12f64, 0.0, 0.12] {
            for x in [-0.14f64, 0.0, 0.14] {
                corners.push((x, y));
            }
        }
        let pa: Vec<[f64; 2]> = corners.iter().map(|&(x, y)| [x, y]).collect();
        let pb = pa.clone();
        let edge = Edge {
            i: 0,
            j: 1,
            r: identity(),
            w: 1.0,
            pa,
            pb,
            mask: vec![true; 9],
        };
        let cameras = vec![
            ("0001.jpg".to_string(), Oracle { rotation: identity(), center: [0.0; 3] }),
            ("0002.jpg".to_string(), Oracle { rotation: identity(), center: [0.0; 3] }),
        ];
        let out = root.join("evidence.json");
        export_certified(
            out.to_str().unwrap(),
            &[identity(), identity()],
            &[edge],
            &cameras,
            [480.0, 480.0, 240.0, 135.0],
            (480, 270),
            1.0,
            &depth_dir,
            1.0,
            true,
        )
        .unwrap();
        let evidence: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&out).unwrap()).unwrap();
        let center = evidence["cameras"][1]["center"].as_array().unwrap();
        let offset = (center[0].as_f64().unwrap().powi(2)
            + center[1].as_f64().unwrap().powi(2)
            + center[2].as_f64().unwrap().powi(2))
        .sqrt();
        assert!(offset < 0.02, "depth scale drift leaked into baseline {offset:.3} m");
        let _ = std::fs::remove_dir_all(&root);
    }

    fn write_depth_map(
        path: &Path,
        width: usize,
        height: usize,
        depth: impl Fn(usize, usize) -> f32,
    ) {
        let header = format!(
            "{{'descr': '<f2', 'fortran_order': False, 'shape': ({height}, {width}), }}"
        );
        let mut header_bytes = header.into_bytes();
        let pad = (64 - (10 + header_bytes.len() + 1) % 64) % 64;
        header_bytes.extend(std::iter::repeat_n(b' ', pad));
        header_bytes.push(b'\n');
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"\x93NUMPY");
        bytes.push(1);
        bytes.push(0);
        bytes.extend_from_slice(&(header_bytes.len() as u16).to_le_bytes());
        bytes.extend_from_slice(&header_bytes);
        for y in 0..height {
            for x in 0..width {
                bytes.extend_from_slice(&half_from_f32(depth(x, y)).to_le_bytes());
            }
        }
        std::fs::write(path, bytes).unwrap();
    }

    #[test]
    fn export_certified_locks_zero_parallax_baseline_to_zero() {
        let root = std::env::temp_dir().join(format!(
            "rheo_motor_chain_zero_parallax_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        let depth_dir = root.join("dp2_depth");
        std::fs::create_dir_all(&depth_dir).unwrap();
        write_depth_map(&depth_dir.join("0001.npy"), 8, 8, |_, _| 3.0);
        write_depth_map(&depth_dir.join("0002.npy"), 8, 8, |x, y| {
            let u = (x as f32 + 0.5) / 8.0 - 0.5;
            let v = (y as f32 + 0.5) / 8.0 - 0.5;
            3.0 + 6.0 * (u * u + v * v)
        });
        let mut corners = Vec::new();
        for y in [-0.12f64, 0.0, 0.12] {
            for x in [0.05f64, 0.15, 0.25] {
                corners.push((x, y));
            }
        }
        let pa: Vec<[f64; 2]> = corners.iter().map(|&(x, y)| [x, y]).collect();
        let pb = pa.clone();
        let edge = Edge {
            i: 0,
            j: 1,
            r: identity(),
            w: 1.0,
            pa,
            pb,
            mask: vec![true; 9],
        };
        let cameras = vec![
            ("0001.jpg".to_string(), Oracle { rotation: identity(), center: [0.0; 3] }),
            ("0002.jpg".to_string(), Oracle { rotation: identity(), center: [0.0; 3] }),
        ];
        let out = root.join("evidence.json");
        export_certified(
            out.to_str().unwrap(),
            &[identity(), identity()],
            &[edge],
            &cameras,
            [480.0, 480.0, 240.0, 135.0],
            (480, 270),
            1.0,
            &depth_dir,
            1.0,
            true,
        )
        .unwrap();
        let evidence: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&out).unwrap()).unwrap();
        let center = evidence["cameras"][1]["center"].as_array().unwrap();
        let offset = (center[0].as_f64().unwrap().powi(2)
            + center[1].as_f64().unwrap().powi(2)
            + center[2].as_f64().unwrap().powi(2))
        .sqrt();
        assert!(offset < 1.0e-9, "zero-parallax pair drifted {offset:.3} m");
        let _ = std::fs::remove_dir_all(&root);
    }

    fn write_png_named_jpg(path: &Path, color: [u8; 3]) {
        let image = image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(
            64,
            64,
            image::Rgb(color),
        ));
        let mut file = std::fs::File::create(path).unwrap();
        image.write_to(&mut file, image::ImageFormat::Png).unwrap();
    }

    #[test]
    fn export_certified_locks_visually_static_pair_baseline_to_zero() {
        let root = std::env::temp_dir().join(format!(
            "rheo_motor_chain_static_pair_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        let depth_dir = root.join("dp2_depth");
        let frames_dir = root.join("frames");
        std::fs::create_dir_all(&depth_dir).unwrap();
        std::fs::create_dir_all(&frames_dir).unwrap();
        write_constant_depth(&depth_dir.join("0001.npy"), 3.0, 4, 4);
        write_constant_depth(&depth_dir.join("0002.npy"), 3.0, 4, 4);
        write_png_named_jpg(&frames_dir.join("0001.jpg"), [120, 80, 40]);
        write_png_named_jpg(&frames_dir.join("0002.jpg"), [120, 80, 40]);
        let corners = [(0.05, 0.05), (0.15, 0.1), (-0.1, 0.08), (0.1, -0.12)];
        let pa: Vec<[f64; 2]> = corners.iter().map(|&(x, y)| [x, y]).collect();
        let pb: Vec<[f64; 2]> = corners.iter().map(|&(x, y)| [x + 0.02, y]).collect();
        let edge = Edge {
            i: 0,
            j: 1,
            r: identity(),
            w: 1.0,
            pa,
            pb,
            mask: vec![true; 4],
        };
        let cameras = vec![
            ("0001.jpg".to_string(), Oracle { rotation: identity(), center: [0.0; 3] }),
            ("0002.jpg".to_string(), Oracle { rotation: identity(), center: [0.0; 3] }),
        ];
        let out = root.join("evidence.json");
        export_certified(
            out.to_str().unwrap(),
            &[identity(), identity()],
            &[edge],
            &cameras,
            [480.0, 480.0, 240.0, 135.0],
            (480, 270),
            1.0,
            &depth_dir,
            1.0,
            true,
        )
        .unwrap();
        let evidence: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&out).unwrap()).unwrap();
        let center = evidence["cameras"][1]["center"].as_array().unwrap();
        let offset = (center[0].as_f64().unwrap().powi(2)
            + center[1].as_f64().unwrap().powi(2)
            + center[2].as_f64().unwrap().powi(2))
        .sqrt();
        assert!(offset < 1.0e-9, "visually static pair drifted {offset:.3} m");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn export_certified_collapses_visually_static_cluster_centres() {
        let root = std::env::temp_dir().join(format!(
            "rheo_motor_chain_static_cluster_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        let depth_dir = root.join("dp2_depth");
        let frames_dir = root.join("frames");
        std::fs::create_dir_all(&depth_dir).unwrap();
        std::fs::create_dir_all(&frames_dir).unwrap();
        for name in ["0001.npy", "0002.npy", "0003.npy"] {
            write_constant_depth(&depth_dir.join(name), 3.0, 4, 4);
        }
        write_png_named_jpg(&frames_dir.join("0001.jpg"), [120, 80, 40]);
        write_png_named_jpg(&frames_dir.join("0002.jpg"), [120, 80, 40]);
        write_png_named_jpg(&frames_dir.join("0003.jpg"), [20, 200, 60]);
        let corners = [(0.05, 0.05), (0.15, 0.1), (-0.1, 0.08), (0.1, -0.12)];
        let pa: Vec<[f64; 2]> = corners.iter().map(|&(x, y)| [x, y]).collect();
        let pb_plus: Vec<[f64; 2]> = corners.iter().map(|&(x, y)| [x + 0.02, y]).collect();
        let pb_minus: Vec<[f64; 2]> = corners.iter().map(|&(x, y)| [x - 0.02, y]).collect();
        let edges = vec![
            Edge { i: 0, j: 2, r: identity(), w: 1.0, pa: pa.clone(), pb: pb_plus, mask: vec![true; 4] },
            Edge { i: 1, j: 2, r: identity(), w: 1.0, pa: pa.clone(), pb: pb_minus, mask: vec![true; 4] },
        ];
        let cameras = vec![
            ("0001.jpg".to_string(), Oracle { rotation: identity(), center: [0.0; 3] }),
            ("0002.jpg".to_string(), Oracle { rotation: identity(), center: [0.0; 3] }),
            ("0003.jpg".to_string(), Oracle { rotation: identity(), center: [0.0; 3] }),
        ];
        let out = root.join("evidence.json");
        export_certified(
            out.to_str().unwrap(),
            &[identity(), identity(), identity()],
            &edges,
            &cameras,
            [480.0, 480.0, 240.0, 135.0],
            (480, 270),
            1.0,
            &depth_dir,
            1.0,
            true,
        )
        .unwrap();
        let evidence: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&out).unwrap()).unwrap();
        let c0 = evidence["cameras"][0]["center"].as_array().unwrap();
        let c1 = evidence["cameras"][1]["center"].as_array().unwrap();
        let gap = ((c0[0].as_f64().unwrap() - c1[0].as_f64().unwrap()).powi(2)
            + (c0[1].as_f64().unwrap() - c1[1].as_f64().unwrap()).powi(2)
            + (c0[2].as_f64().unwrap() - c1[2].as_f64().unwrap()).powi(2))
        .sqrt();
        assert!(gap < 1.0e-9, "visually static cluster centres differ {gap:.3} m");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn export_certified_does_not_collapse_distinct_frames() {
        let root = std::env::temp_dir().join(format!(
            "rheo_motor_chain_distinct_frames_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        let depth_dir = root.join("dp2_depth");
        let frames_dir = root.join("frames");
        std::fs::create_dir_all(&depth_dir).unwrap();
        std::fs::create_dir_all(&frames_dir).unwrap();
        for name in ["0001.npy", "0002.npy", "0003.npy"] {
            write_constant_depth(&depth_dir.join(name), 3.0, 4, 4);
        }
        write_png_named_jpg(&frames_dir.join("0001.jpg"), [100, 100, 100]);
        write_png_named_jpg(&frames_dir.join("0002.jpg"), [104, 104, 104]);
        write_png_named_jpg(&frames_dir.join("0003.jpg"), [20, 200, 60]);
        let corners = [(0.05, 0.05), (0.15, 0.1), (-0.1, 0.08), (0.1, -0.12)];
        let pa: Vec<[f64; 2]> = corners.iter().map(|&(x, y)| [x, y]).collect();
        let pb_plus: Vec<[f64; 2]> = corners.iter().map(|&(x, y)| [x + 0.02, y]).collect();
        let pb_minus: Vec<[f64; 2]> = corners.iter().map(|&(x, y)| [x - 0.02, y]).collect();
        let edges = vec![
            Edge { i: 0, j: 2, r: identity(), w: 1.0, pa: pa.clone(), pb: pb_plus, mask: vec![true; 4] },
            Edge { i: 1, j: 2, r: identity(), w: 1.0, pa: pa.clone(), pb: pb_minus, mask: vec![true; 4] },
        ];
        let cameras = vec![
            ("0001.jpg".to_string(), Oracle { rotation: identity(), center: [0.0; 3] }),
            ("0002.jpg".to_string(), Oracle { rotation: identity(), center: [0.0; 3] }),
            ("0003.jpg".to_string(), Oracle { rotation: identity(), center: [0.0; 3] }),
        ];
        let out = root.join("evidence.json");
        export_certified(
            out.to_str().unwrap(),
            &[identity(), identity(), identity()],
            &edges,
            &cameras,
            [480.0, 480.0, 240.0, 135.0],
            (480, 270),
            1.0,
            &depth_dir,
            1.0,
            true,
        )
        .unwrap();
        let evidence: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&out).unwrap()).unwrap();
        let c0 = evidence["cameras"][0]["center"].as_array().unwrap();
        let c1 = evidence["cameras"][1]["center"].as_array().unwrap();
        let gap = ((c0[0].as_f64().unwrap() - c1[0].as_f64().unwrap()).powi(2)
            + (c0[1].as_f64().unwrap() - c1[1].as_f64().unwrap()).powi(2)
            + (c0[2].as_f64().unwrap() - c1[2].as_f64().unwrap()).powi(2))
        .sqrt();
        assert!(gap > 0.05, "distinct frames were collapsed {gap:.3} m");
        let _ = std::fs::remove_dir_all(&root);
    }

}
