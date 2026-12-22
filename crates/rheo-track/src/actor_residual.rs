//! Temporal-residual actor separation.
//!
//! A moving entity (enemy, pedestrian, vehicle) occupies a surface in some
//! frames and leaves it in others. Aligning temporally separated reference
//! frames to a target frame via robust affine block flow makes static world
//! surfaces cancel out while transient/moving bodies stand out as compact
//! interior residual components.
//!
//! No game name, colour rule, or region box is assumed: the distinction is
//! purely temporal inconsistency on an unmasked interior support.

use image::RgbImage;

/// Named geometry witnesses for a depth-informative clip: an actor must be
/// seen against depth in at least this many temporally distant views, and its
/// observed surface must sit in front of the local static background. Flush
/// world surfaces whose monocular depth jitters (animated screens, wall
/// lights/panels) fail the foreground witness even when appearance changes.
pub const ACTOR_MIN_DEPTH_WITNESS: usize = 2;
pub const ACTOR_FOREGROUND_LOCAL_RADIUS: usize = 4;
pub const ACTOR_FOREGROUND_MIN_SAMPLES: usize = 8;
pub const ACTOR_FOREGROUND_MAX_DEPTH_RATIO: f32 = 0.90;

/// Per-frame actor masks. `true` means "moving/transient actor, exclude from
/// static world".
#[derive(Clone, Debug)]
pub struct ActorMasks {
    pub width: usize,
    pub height: usize,
    pub frames: Vec<Vec<bool>>,
}

impl ActorMasks {
    pub fn total_masked(&self) -> usize {
        self.frames.iter().flatten().filter(|&&m| m).count()
    }
}

/// 3D multi-view reprojection actor mask: back-project each unmasked pixel
/// through its measured depth and certified camera pose `(center, R_w2c)` into
/// temporally separated frames (`|i - j| >= 4`). Static 3D architecture
/// (walls, doorways, floor, wall lights) reprojects with zero parallax error;
/// moving/transient actors disagree across time and stand out as compact
/// interior residual components.
pub fn reprojected_actor_masks(
    frames: &[RgbImage],
    depths: &[Option<crate::observer::DepthField>],
    poses: &[Option<([f32; 3], [[f32; 3]; 3])>],
    hfov_deg: f32,
    observer_masks: &[Vec<bool>],
) -> Option<ActorMasks> {
    let n = frames.len();
    if n < 6 || depths.len() != n || poses.len() != n {
        return None;
    }
    let width = frames[0].width() as usize;
    let height = frames[0].height() as usize;
    if width < 32 || height < 32 {
        return None;
    }
    let scale = if width > 320 { 320.0 / width as f32 } else { 1.0 };
    let aw = ((width as f32 * scale).round() as usize).max(32);
    let ah = ((height as f32 * scale).round() as usize).max(24);
    let fx = (aw as f32 * 0.5) / (0.5 * hfov_deg.to_radians()).tan().max(1.0e-4);
    let fy = fx;
    let cx = aw as f32 * 0.5;
    let cy = ah as f32 * 0.5;

    let small_rgb: Vec<Vec<[f32; 3]>> = frames.iter().map(|f| downscale_rgb(f, aw, ah)).collect();
    let small_obs: Vec<Vec<bool>> = (0..n)
        .map(|i| match observer_masks.get(i) {
            Some(mask) if mask.len() == width * height => downscale_mask(mask, width, height, aw, ah),
            _ => vec![false; aw * ah],
        })
        .collect();
    let small_depth: Vec<Option<Vec<f32>>> = depths
        .iter()
        .map(|d| {
            d.as_ref().map(|df| {
                let mut out = vec![0.0f32; aw * ah];
                for y in 0..ah {
                    let sy = (y * df.height / ah).min(df.height - 1);
                    for x in 0..aw {
                        let sx = (x * df.width / aw).min(df.width - 1);
                        let v = df.depth[sy * df.width + sx];
                        out[y * aw + x] = if v.is_finite() && v > 0.05 { v } else { 0.0 };
                    }
                }
                out
            })
        })
        .collect();

    // Depth only separates actors from animated world textures when the
    // field actually carries geometry. A constant depth field is uninformative
    // (synthetic 2D actor tests), so appearance residual remains the witness.
    let depth_informative = small_depth.iter().flatten().any(|depth| {
        let mut lo = f32::INFINITY;
        let mut hi = 0.0f32;
        for &v in depth {
            if v > 0.1 {
                lo = lo.min(v);
                hi = hi.max(v);
            }
        }
        lo.is_finite() && (hi - lo) > 0.05 * lo.max(0.1)
    });

    // A flat/screen-space depth field has no 3-D structure to reproject:
    // lifting pixels onto a constant sheet under camera motion smears static
    // walls and classifies them as moving actors. With no depth witness and a
    // moving camera there is no lawful 3-D actor test, so keep the world.
    let mut max_rotation = 0.0f32;
    let mut max_translation = 0.0f32;
    let mut first_pose: Option<([f32; 3], [[f32; 3]; 3])> = None;
    for pose in poses.iter().flatten() {
        if let Some((c0, r0)) = first_pose {
            let d = [pose.0[0] - c0[0], pose.0[1] - c0[1], pose.0[2] - c0[2]];
            max_translation = max_translation.max((d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt());
            // Frobenius distance of the rotation difference bounds the angle.
            let mut sq = 0.0f32;
            for row in 0..3 {
                for col in 0..3 {
                    let v = r0[row][col] - pose.1[row][col];
                    sq += v * v;
                }
            }
            max_rotation = max_rotation.max(sq.sqrt());
        } else {
            first_pose = Some(*pose);
        }
    }
    if !depth_informative && (max_translation > 1.0e-3 || max_rotation > 1.0e-3) {
        return Some(ActorMasks {
            width,
            height,
            frames: vec![vec![false; width * height]; n],
        });
    }
    let min_gap = 4usize.min(n / 3).max(2);
    let max_gap = 18usize.min(n - 1).max(min_gap);
    let mut out_frames = Vec::with_capacity(n);

    for i in 0..n {
        let (Some((ci, ri)), Some(di)) = (poses[i], small_depth[i].as_ref()) else {
            out_frames.push(vec![false; width * height]);
            continue;
        };
        let mut refs: Vec<usize> = (0..n)
            .filter(|&j| {
                let gap = i.abs_diff(j);
                gap >= min_gap && gap <= max_gap && poses[j].is_some() && small_depth[j].is_some()
            })
            .collect();
        if refs.len() > 6 {
            let step = refs.len() as f32 / 6.0;
            refs = (0..6)
                .map(|k| refs[((k as f32 * step) as usize).min(refs.len() - 1)])
                .collect();
        }
        if refs.len() < 2 {
            out_frames.push(vec![false; width * height]);
            continue;
        }

        let mut med = vec![0.0f32; aw * ah];
        let mut scratch = Vec::with_capacity(refs.len());
        for y in 0..ah {
            for x in 0..aw {
                let idx = y * aw + x;
                if small_obs[i][idx] {
                    continue;
                }
                let d = di[idx];
                if d <= 0.1 || d > 40.0 {
                    continue;
                }
                // Skip sharp depth discontinuities (silhouette edges bleed
                // depth between foreground jamb and background courtyard).
                if x > 0 && x + 1 < aw && y > 0 && y + 1 < ah {
                    let dl = di[idx - 1];
                    let dr = di[idx + 1];
                    let du = di[idx - aw];
                    let dd = di[idx + aw];
                    let max_jump = (dl - d)
                        .abs()
                        .max((dr - d).abs())
                        .max((du - d).abs())
                        .max((dd - d).abs());
                    if max_jump > d * 0.15 {
                        continue;
                    }
                }
                // Evidence camera frames are y-up (motor_chain exports the
                // y-up camera convention matching camera_basis/renderer).
                // Image rows increase downward, so the camera y component is
                // negated when lifting a pixel ray into the y-up camera frame.
                let cam_i = [
                    d * (x as f32 + 0.5 - cx) / fx,
                    -d * (y as f32 + 0.5 - cy) / fy,
                    d,
                ];
                let world = [
                    ri[0][0] * cam_i[0] + ri[1][0] * cam_i[1] + ri[2][0] * cam_i[2] + ci[0],
                    ri[0][1] * cam_i[0] + ri[1][1] * cam_i[1] + ri[2][1] * cam_i[2] + ci[1],
                    ri[0][2] * cam_i[0] + ri[1][2] * cam_i[1] + ri[2][2] * cam_i[2] + ci[2],
                ];
                let ca = small_rgb[i][idx];
                scratch.clear();
                let mut depth_tested = 0usize;
                let mut depth_agree = 0usize;
                for &j in &refs {
                    let (Some((cj, rj)), Some(dj)) = (poses[j], small_depth[j].as_ref()) else {
                        continue;
                    };
                    let rel = [world[0] - cj[0], world[1] - cj[1], world[2] - cj[2]];
                    let cam_j = [
                        rj[0][0] * rel[0] + rj[0][1] * rel[1] + rj[0][2] * rel[2],
                        rj[1][0] * rel[0] + rj[1][1] * rel[1] + rj[1][2] * rel[2],
                        rj[2][0] * rel[0] + rj[2][1] * rel[1] + rj[2][2] * rel[2],
                    ];
                    if cam_j[2] <= 0.1 {
                        continue;
                    }
                    let u = (fx * cam_j[0] / cam_j[2] + cx).round() as i32;
                    let v = (cy - fy * cam_j[1] / cam_j[2]).round() as i32;
                    if u < 2 || v < 2 || u >= aw as i32 - 2 || v >= ah as i32 - 2 {
                        continue;
                    }
                    let jidx = v as usize * aw + u as usize;
                    if small_obs[j][jidx] {
                        continue;
                    }
                    // Skip points occluded by a closer foreground surface in view j.
                    let dj_val = dj[jidx];
                    if dj_val > 0.1 && cam_j[2] > dj_val * 1.18 + 0.25 {
                        continue;
                    }
                    if dj_val > 0.1 {
                        depth_tested += 1;
                        if (cam_j[2] - dj_val).abs() <= dj_val * 0.18 + 0.25 {
                            depth_agree += 1;
                        }
                    }
                    // ±2 px local search absorbs small monocular depth/pose jitter.
                    let mut best = f32::INFINITY;
                    for ny in (v - 2)..=(v + 2) {
                        let row = ny as usize * aw;
                        for nx in (u - 2)..=(u + 2) {
                            let nidx = row + nx as usize;
                            if small_obs[j][nidx] {
                                continue;
                            }
                            let cb = small_rgb[j][nidx];
                            let diff = ((ca[0] - cb[0]).abs()
                                + (ca[1] - cb[1]).abs()
                                + (ca[2] - cb[2]).abs())
                                / 3.0;
                            if diff < best {
                                best = diff;
                            }
                        }
                    }
                    if best.is_finite() {
                        scratch.push(best);
                    }
                }
                // A moving actor changes depth relative to the reprojected
                // static world. Appearance-only world changes (animated
                // computer screens, panel lights) keep the same depth and
                // belong to the world surface, not to an actor mask. When the
                // depth field is informative, require a depth witness from at
                // least two views: pixels projected out of bounds/occluded or
                // masked cannot become actors on appearance alone.
                let depth_witness = depth_informative && depth_tested >= ACTOR_MIN_DEPTH_WITNESS;
                let static_geometry = depth_witness && depth_agree * 2 >= depth_tested;
                let actor_witness = !depth_informative || (depth_witness && !static_geometry);
                if actor_witness && scratch.len() >= 2 {
                    scratch.sort_by(f32::total_cmp);
                    med[idx] = scratch[scratch.len() / 2];
                }
            }
        }

        let smoothed = box_blur(&med, aw, ah, 2);
        let cand: Vec<bool> = smoothed.iter().map(|&v| v > 18.0).collect();
        let foreground_depth = depth_informative.then_some(di.as_slice());
        let compact = select_actor_components(&cand, aw, ah, foreground_depth);
        let dilated = dilate(&compact, aw, ah, 3);
        let full = upsample_mask(&dilated, aw, ah, width, height);
        out_frames.push(full);
    }

    Some(ActorMasks {
        width,
        height,
        frames: out_frames,
    })
}

/// Detect moving/transient actors across a frame sequence by comparing each
/// frame against temporally distant reference frames.
///
/// `observer_masks` may be empty; when provided, observer pixels are excluded
/// from both flow estimation and residual scoring.
pub fn temporal_actor_masks(
    frames: &[RgbImage],
    observer_masks: &[Vec<bool>],
) -> Option<ActorMasks> {
    let n = frames.len();
    if n < 6 {
        return None;
    }
    let width = frames[0].width() as usize;
    let height = frames[0].height() as usize;
    if width < 32 || height < 32 {
        return None;
    }
    if frames
        .iter()
        .any(|f| f.width() as usize != width || f.height() as usize != height)
    {
        return None;
    }

    // Work at a compact analysis resolution (width <= 320) so affine block
    // matching stays fast on CPU.
    let scale = if width > 320 { 320.0 / width as f32 } else { 1.0 };
    let aw = ((width as f32 * scale).round() as usize).max(32);
    let ah = ((height as f32 * scale).round() as usize).max(24);

    let small_rgb: Vec<Vec<[f32; 3]>> = frames.iter().map(|f| downscale_rgb(f, aw, ah)).collect();
    let small_luma: Vec<Vec<f32>> = small_rgb
        .iter()
        .map(|rgb| {
            rgb.iter()
                .map(|c| 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2])
                .collect()
        })
        .collect();
    let small_obs: Vec<Vec<bool>> = (0..n)
        .map(|i| match observer_masks.get(i) {
            Some(mask) if mask.len() == width * height => downscale_mask(mask, width, height, aw, ah),
            _ => vec![false; aw * ah],
        })
        .collect();

    // Pick up to 5 temporally separated reference frames that still share the
    // same viewpoint (overlap-gated). Using `n / 3` fails on longer clips where
    // the camera walks into a new room before `n / 3` frames elapse.
    let min_gap = 3usize.min(n / 3).max(2);
    let max_gap = 16usize.min(n - 1).max(min_gap);
    let mut out_frames = Vec::with_capacity(n);

    for i in 0..n {
        let mut candidates: Vec<usize> = (0..n)
            .filter(|&j| {
                let gap = i.abs_diff(j);
                gap >= min_gap && gap <= max_gap
            })
            .collect();
        if candidates.len() > 8 {
            let step = candidates.len() as f32 / 8.0;
            candidates = (0..8)
                .map(|k| candidates[((k as f32 * step) as usize).min(candidates.len() - 1)])
                .collect();
        }

        let unmasked_a = small_obs[i].iter().filter(|&&m| !m).count().max(1);
        let mut scored: Vec<(f32, Vec<f32>)> = Vec::with_capacity(candidates.len());
        let mut bg_scratch: Vec<f32> = Vec::with_capacity(aw * ah / 4);
        for &j in &candidates {
            let Some(affine) = fit_affine(
                &small_luma[i],
                &small_luma[j],
                &small_obs[i],
                &small_obs[j],
                aw,
                ah,
            ) else {
                continue;
            };
            let res = warped_residual(
                &small_rgb[i],
                &small_rgb[j],
                &small_obs[i],
                &small_obs[j],
                &affine,
                aw,
                ah,
            );
            bg_scratch.clear();
            let mut valid = 0usize;
            for (idx, &v) in res.iter().enumerate() {
                if v.is_finite() {
                    valid += 1;
                    if idx % 4 == 0 {
                        bg_scratch.push(v);
                    }
                }
            }
            let valid_frac = valid as f32 / unmasked_a as f32;
            if valid_frac < 0.45 || bg_scratch.is_empty() {
                continue;
            }
            bg_scratch.sort_by(f32::total_cmp);
            let bg_med = bg_scratch[bg_scratch.len() / 2];
            if bg_med > 14.0 {
                continue;
            }
            scored.push((bg_med, res));
        }
        scored.sort_by(|a, b| a.0.total_cmp(&b.0));
        scored.truncate(5);
        let residuals: Vec<Vec<f32>> = scored.into_iter().map(|(_, r)| r).collect();

        if residuals.is_empty() {
            out_frames.push(vec![false; width * height]);
            continue;
        }

        // Pixel-wise median across reference frames suppresses one-off
        // occlusions while preserving persistent moving bodies.
        let mut med = vec![0.0f32; aw * ah];
        let mut scratch = Vec::with_capacity(residuals.len());
        for p in 0..aw * ah {
            scratch.clear();
            for r in &residuals {
                let v = r[p];
                if v.is_finite() {
                    scratch.push(v);
                }
            }
            if !scratch.is_empty() {
                scratch.sort_by(f32::total_cmp);
                med[p] = scratch[scratch.len() / 2];
            }
        }

        let smoothed = box_blur(&med, aw, ah, 2);
        let cand: Vec<bool> = smoothed.iter().map(|&v| v > 15.0).collect();
        let compact = select_actor_components(&cand, aw, ah, None);
        let dilated = dilate(&compact, aw, ah, 3);
        let full = upsample_mask(&dilated, aw, ah, width, height);
        out_frames.push(full);
    }

    Some(ActorMasks {
        width,
        height,
        frames: out_frames,
    })
}

fn downscale_rgb(image: &RgbImage, aw: usize, ah: usize) -> Vec<[f32; 3]> {
    let w = image.width() as usize;
    let h = image.height() as usize;
    let mut out = Vec::with_capacity(aw * ah);
    for y in 0..ah {
        let sy = (y * h / ah).min(h - 1);
        for x in 0..aw {
            let sx = (x * w / aw).min(w - 1);
            let p = image.get_pixel(sx as u32, sy as u32);
            out.push([p[0] as f32, p[1] as f32, p[2] as f32]);
        }
    }
    out
}

fn downscale_mask(mask: &[bool], w: usize, h: usize, aw: usize, ah: usize) -> Vec<bool> {
    let mut out = Vec::with_capacity(aw * ah);
    for y in 0..ah {
        let sy = (y * h / ah).min(h - 1);
        for x in 0..aw {
            let sx = (x * w / aw).min(w - 1);
            out.push(mask[sy * w + sx]);
        }
    }
    out
}

fn upsample_mask(mask: &[bool], aw: usize, ah: usize, w: usize, h: usize) -> Vec<bool> {
    let mut out = Vec::with_capacity(w * h);
    for y in 0..h {
        let sy = (y * ah / h).min(ah - 1);
        for x in 0..w {
            let sx = (x * aw / w).min(aw - 1);
            out.push(mask[sy * aw + sx]);
        }
    }
    out
}

/// Coarse-to-fine SAD block matching + IRLS 2D affine fit mapping frame `a`
/// coordinates to frame `b` coordinates.
fn fit_affine(
    a: &[f32],
    b: &[f32],
    ma: &[bool],
    mb: &[bool],
    w: usize,
    h: usize,
) -> Option<[f64; 6]> {
    let block = 6usize;
    let stride = 8usize;
    let search = (w / 6).clamp(12, 48) as i32;
    let mut pts: Vec<(f64, f64, f64, f64)> = Vec::new();

    let mut y0 = 0usize;
    while y0 + block <= h {
        let mut x0 = 0usize;
        while x0 + block <= w {
            let cx = x0 + block / 2;
            let cy = y0 + block / 2;
            if !ma[cy * w + cx] && !mb[cy * w + cx] {
                let mut mean = 0.0f32;
                for dy in 0..block {
                    for dx in 0..block {
                        mean += a[(y0 + dy) * w + (x0 + dx)];
                    }
                }
                mean /= (block * block) as f32;
                let mut var = 0.0f32;
                for dy in 0..block {
                    for dx in 0..block {
                        let d = a[(y0 + dy) * w + (x0 + dx)] - mean;
                        var += d * d;
                    }
                }
                if (var / (block * block) as f32).sqrt() >= 6.0 {
                    let mut best = (f32::INFINITY, 0i32, 0i32);
                    let mut dy = -search;
                    while dy <= search {
                        let mut dx = -search;
                        while dx <= search {
                            let tx = x0 as i32 + dx;
                            let ty = y0 as i32 + dy;
                            if tx >= 0
                                && ty >= 0
                                && tx + block as i32 <= w as i32
                                && ty + block as i32 <= h as i32
                            {
                                let sad = block_sad(a, b, w, x0, y0, tx as usize, ty as usize, block);
                                if sad < best.0 {
                                    best = (sad, dx, dy);
                                }
                            }
                            dx += 4;
                        }
                        dy += 4;
                    }
                    if best.0 < 22.0 {
                        let (bx, by) = (best.1, best.2);
                        let mut refined = best;
                        for dy in (by - 4)..=(by + 4) {
                            for dx in (bx - 4)..=(bx + 4) {
                                let tx = x0 as i32 + dx;
                                let ty = y0 as i32 + dy;
                                if tx >= 0
                                    && ty >= 0
                                    && tx + block as i32 <= w as i32
                                    && ty + block as i32 <= h as i32
                                {
                                    let sad = block_sad(a, b, w, x0, y0, tx as usize, ty as usize, block);
                                    if sad < refined.0 {
                                        refined = (sad, dx, dy);
                                    }
                                }
                            }
                        }
                        if refined.0 < 14.0 {
                            pts.push((
                                cx as f64,
                                cy as f64,
                                (cx as i32 + refined.1) as f64,
                                (cy as i32 + refined.2) as f64,
                            ));
                        }
                    }
                }
            }
            x0 += stride;
        }
        y0 += stride;
    }

    if pts.len() < 8 {
        return None;
    }

    let mut active = vec![true; pts.len()];
    let mut coef = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0];
    for _ in 0..6 {
        let Some(next) = solve_affine(&pts, &active) else {
            break;
        };
        coef = next;
        let mut errs: Vec<f64> = pts
            .iter()
            .map(|&(x, y, u, v)| {
                let pu = coef[0] * x + coef[1] * y + coef[2];
                let pv = coef[3] * x + coef[4] * y + coef[5];
                (pu - u).hypot(pv - v)
            })
            .collect();
        errs.sort_by(f64::total_cmp);
        let cutoff = errs[(errs.len() as f64 * 0.65) as usize].max(1.0);
        let mut kept = 0usize;
        for (idx, &(x, y, u, v)) in pts.iter().enumerate() {
            let pu = coef[0] * x + coef[1] * y + coef[2];
            let pv = coef[3] * x + coef[4] * y + coef[5];
            let ok = (pu - u).hypot(pv - v) <= cutoff;
            active[idx] = ok;
            if ok {
                kept += 1;
            }
        }
        if kept < 6 {
            break;
        }
    }
    Some(coef)
}

fn block_sad(
    a: &[f32],
    b: &[f32],
    w: usize,
    ax: usize,
    ay: usize,
    bx: usize,
    by: usize,
    block: usize,
) -> f32 {
    let mut sum = 0.0f32;
    for dy in 0..block {
        let ra = (ay + dy) * w + ax;
        let rb = (by + dy) * w + bx;
        for dx in 0..block {
            sum += (a[ra + dx] - b[rb + dx]).abs();
        }
    }
    sum / (block * block) as f32
}

fn solve_affine(pts: &[(f64, f64, f64, f64)], active: &[bool]) -> Option<[f64; 6]> {
    let mut ata = [[0.0f64; 3]; 3];
    let mut atu = [0.0f64; 3];
    let mut atv = [0.0f64; 3];
    for (&(x, y, u, v), &ok) in pts.iter().zip(active) {
        if !ok {
            continue;
        }
        let row = [x, y, 1.0];
        for r in 0..3 {
            atu[r] += row[r] * u;
            atv[r] += row[r] * v;
            for c in 0..3 {
                ata[r][c] += row[r] * row[c];
            }
        }
    }
    let cu = solve3(ata, atu)?;
    let cv = solve3(ata, atv)?;
    Some([cu[0], cu[1], cu[2], cv[0], cv[1], cv[2]])
}

fn solve3(mut a: [[f64; 3]; 3], mut b: [f64; 3]) -> Option<[f64; 3]> {
    for col in 0..3 {
        let pivot = (col..3).max_by(|&r1, &r2| a[r1][col].abs().total_cmp(&a[r2][col].abs()))?;
        if a[pivot][col].abs() < 1.0e-12 {
            return None;
        }
        if pivot != col {
            a.swap(pivot, col);
            b.swap(pivot, col);
        }
        let scale = a[col][col];
        for v in &mut a[col][col..] {
            *v /= scale;
        }
        b[col] /= scale;
        for row in 0..3 {
            if row == col {
                continue;
            }
            let f = a[row][col];
            for k in col..3 {
                a[row][k] -= f * a[col][k];
            }
            b[row] -= f * b[col];
        }
    }
    Some(b)
}

fn warped_residual(
    rgb_a: &[[f32; 3]],
    rgb_b: &[[f32; 3]],
    ma: &[bool],
    mb: &[bool],
    affine: &[f64; 6],
    w: usize,
    h: usize,
) -> Vec<f32> {
    let mut out = vec![f32::NAN; w * h];
    for y in 0..h {
        for x in 0..w {
            let idx = y * w + x;
            if ma[idx] {
                continue;
            }
            let bx = (affine[0] * x as f64 + affine[1] * y as f64 + affine[2]).round() as i32;
            let by = (affine[3] * x as f64 + affine[4] * y as f64 + affine[5]).round() as i32;
            if bx < 0 || by < 0 || bx >= w as i32 || by >= h as i32 {
                continue;
            }
            let ca = rgb_a[idx];
            // Local ±2 px search absorbs 3D parallax of static walls/lights
            // under a 2D affine warp, while the interior of a moving/absent
            // actor still has no nearby match and stays high-residual.
            let mut best = f32::INFINITY;
            let y0 = (by - 2).max(0) as usize;
            let y1 = (by + 2).min(h as i32 - 1) as usize;
            let x0 = (bx - 2).max(0) as usize;
            let x1 = (bx + 2).min(w as i32 - 1) as usize;
            for ny in y0..=y1 {
                let row = ny * w;
                for nx in x0..=x1 {
                    let bidx = row + nx;
                    if mb[bidx] {
                        continue;
                    }
                    let cb = rgb_b[bidx];
                    let diff = ((ca[0] - cb[0]).abs()
                        + (ca[1] - cb[1]).abs()
                        + (ca[2] - cb[2]).abs())
                        / 3.0;
                    if diff < best {
                        best = diff;
                    }
                }
            }
            if best.is_finite() {
                out[idx] = best;
            }
        }
    }
    out
}

fn box_blur(img: &[f32], w: usize, h: usize, radius: usize) -> Vec<f32> {
    let mut out = vec![0.0f32; w * h];
    for y in 0..h {
        let y0 = y.saturating_sub(radius);
        let y1 = (y + radius + 1).min(h);
        for x in 0..w {
            let x0 = x.saturating_sub(radius);
            let x1 = (x + radius + 1).min(w);
            let mut sum = 0.0f32;
            let mut count = 0.0f32;
            for yy in y0..y1 {
                for xx in x0..x1 {
                    sum += img[yy * w + xx];
                    count += 1.0;
                }
            }
            out[y * w + x] = if count > 0.0 { sum / count } else { 0.0 };
        }
    }
    out
}

fn median_depth(depths: &mut [f32]) -> Option<f32> {
    if depths.is_empty() {
        return None;
    }
    depths.sort_by(f32::total_cmp);
    Some(depths[depths.len() / 2])
}

fn select_actor_components(
    cand: &[bool],
    w: usize,
    h: usize,
    foreground_depth: Option<&[f32]>,
) -> Vec<bool> {
    let total = (w * h) as f32;
    let min_area = (total * 0.0005).max(8.0) as usize;
    let max_area = (total * 0.12) as usize;
    let mut labels = vec![0u32; w * h];
    let mut selected = vec![false; w * h];
    let mut comp = 0u32;
    let mut stack = Vec::new();
    let mut coords = Vec::new();
    let mut comp_depths = Vec::new();

    for sy in 0..h {
        for sx in 0..w {
            if !cand[sy * w + sx] || labels[sy * w + sx] != 0 {
                continue;
            }
            comp += 1;
            stack.clear();
            coords.clear();
            stack.push((sx, sy));
            labels[sy * w + sx] = comp;
            let (mut x0, mut x1, mut y0, mut y1) = (sx, sx, sy, sy);
            while let Some((x, y)) = stack.pop() {
                coords.push((x, y));
                x0 = x0.min(x);
                x1 = x1.max(x);
                y0 = y0.min(y);
                y1 = y1.max(y);
                for (dx, dy) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
                    let nx = x as i32 + dx;
                    let ny = y as i32 + dy;
                    if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 {
                        continue;
                    }
                    let idx = ny as usize * w + nx as usize;
                    if cand[idx] && labels[idx] == 0 {
                        labels[idx] = comp;
                        stack.push((nx as usize, ny as usize));
                    }
                }
            }
            let touches_border = x0 <= 1 || y0 <= 1 || x1 + 2 >= w || y1 + 2 >= h;
            if !touches_border && coords.len() >= min_area && coords.len() <= max_area {
                let mut keep = true;
                if let Some(depth) = foreground_depth {
                    // Per-pixel local background: for each candidate pixel with
                    // non-candidate neighbours in a small radius, compare its
                    // depth to the local background depth median. Using a local
                    // window avoids biasing tall world structures against the
                    // farther wall behind them.
                    let mut ratios = Vec::new();
                    let r = ACTOR_FOREGROUND_LOCAL_RADIUS as i32;
                    for &(x, y) in &coords {
                        let d = depth[y * w + x];
                        if !d.is_finite() || d <= 0.1 {
                            continue;
                        }
                        comp_depths.clear();
                        for dy in -r..=r {
                            let yy = y as i32 + dy;
                            if yy < 0 || yy >= h as i32 {
                                continue;
                            }
                            for dx in -r..=r {
                                let xx = x as i32 + dx;
                                if xx < 0 || xx >= w as i32 {
                                    continue;
                                }
                                let idx = yy as usize * w + xx as usize;
                                if cand[idx] {
                                    continue;
                                }
                                let bg = depth[idx];
                                if bg.is_finite() && bg > 0.1 {
                                    comp_depths.push(bg);
                                }
                            }
                        }
                        if comp_depths.len() >= 3 {
                            if let Some(bg) = median_depth(&mut comp_depths) {
                                ratios.push(d / bg);
                            }
                        }
                    }
                    let local_med = median_depth(&mut ratios);
                    keep = match local_med {
                        Some(ratio) if ratios.len() >= ACTOR_FOREGROUND_MIN_SAMPLES => {
                            ratio <= ACTOR_FOREGROUND_MAX_DEPTH_RATIO
                        }
                        _ => false,
                    };
                }
                if keep {
                    for &(x, y) in &coords {
                        selected[y * w + x] = true;
                    }
                }
            }
        }
    }
    selected
}

fn dilate(mask: &[bool], w: usize, h: usize, radius: usize) -> Vec<bool> {
    let mut out = vec![false; w * h];
    for y in 0..h {
        for x in 0..w {
            if !mask[y * w + x] {
                continue;
            }
            let y0 = y.saturating_sub(radius);
            let y1 = (y + radius + 1).min(h);
            let x0 = x.saturating_sub(radius);
            let x1 = (x + radius + 1).min(w);
            for yy in y0..y1 {
                for xx in x0..x1 {
                    out[yy * w + xx] = true;
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgb;

    #[test]
    fn moving_actor_is_masked_while_static_background_is_not() {
        let (w, h) = (96u32, 64u32);
        let frames: Vec<RgbImage> = (0..10)
            .map(|t| {
                let mut img = RgbImage::new(w, h);
                for y in 0..h {
                    for x in 0..w {
                        // Textured static world background (no pan for clean test).
                        let v = (((x * 13 + y * 7) ^ (x * 3)) % 90 + 40) as u8;
                        img.put_pixel(x, y, Rgb([v, v.saturating_sub(10), v / 2]));
                    }
                }
                // Compact bright actor present in frames 0..4, absent in 4..10.
                if t < 4 {
                    for y in 24..38 {
                        for x in (40 + t)..(52 + t) {
                            img.put_pixel(x, y, Rgb([230, 60, 40]));
                        }
                    }
                }
                img
            })
            .collect();

        let masks = temporal_actor_masks(&frames, &[]).expect("masks");
        assert!(
            masks.frames[0][30 * w as usize + 46],
            "actor centre in frame 0 must be masked"
        );
        assert!(
            !masks.frames[0][10 * w as usize + 10],
            "static background must not be masked"
        );
    }

    #[test]
    fn moving_actor_is_masked_in_long_clip_when_later_frames_change_scene() {
        let (w, h) = (96u32, 64u32);
        let frames: Vec<RgbImage> = (0..40)
            .map(|t| {
                let mut img = RgbImage::new(w, h);
                for y in 0..h {
                    for x in 0..w {
                        if t < 15 {
                            let v = (((x * 13 + y * 7) ^ (x * 3)) % 90 + 40) as u8;
                            img.put_pixel(x, y, Rgb([v, v.saturating_sub(10), v / 2]));
                        } else {
                            // Camera walked into a completely different room.
                            let v = (((x * 5 + y * 19) ^ (y * 11)) % 80 + 140) as u8;
                            img.put_pixel(x, y, Rgb([v / 2, v, v.saturating_sub(20)]));
                        }
                    }
                }
                // Actor present in frames 0..6, gone by frames 7..14.
                if t < 6 {
                    for y in 24..38 {
                        for x in (40 + t)..(52 + t) {
                            img.put_pixel(x, y, Rgb([230, 60, 40]));
                        }
                    }
                }
                img
            })
            .collect();

        let masks = temporal_actor_masks(&frames, &[]).expect("masks");
        assert!(
            masks.frames[0][30 * w as usize + 46],
            "actor in frame 0 must still be masked when late frames show another room"
        );
        assert!(
            !masks.frames[0][10 * w as usize + 10],
            "static background must not be masked"
        );
    }

    #[test]
    fn reprojected_actor_masks_separates_moving_actor_without_masking_static_wall() {
        let (w, h) = (96u32, 64u32);
        let ident = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        let frames: Vec<RgbImage> = (0..12)
            .map(|t| {
                let mut img = RgbImage::new(w, h);
                for y in 0..h {
                    for x in 0..w {
                        let v = (((x * 11 + y * 7) ^ (x * 5)) % 80 + 40) as u8;
                        img.put_pixel(x, y, Rgb([v, v, v]));
                    }
                }
                if t < 4 {
                    for y in 24..40 {
                        for x in 40..56 {
                            img.put_pixel(x, y, Rgb([230, 50, 40]));
                        }
                    }
                }
                img
            })
            .collect();
        let depths: Vec<Option<crate::observer::DepthField>> = (0..12)
            .map(|_| {
                Some(crate::observer::DepthField {
                    width: w as usize,
                    height: h as usize,
                    depth: vec![4.0; (w * h) as usize],
                })
            })
            .collect();
        let poses: Vec<Option<([f32; 3], [[f32; 3]; 3])>> = (0..12)
            .map(|_| Some(([0.0, 0.0, 0.0], ident)))
            .collect();

        let masks = reprojected_actor_masks(&frames, &depths, &poses, 90.0, &[]).expect("masks");
        assert!(
            masks.frames[0][32 * w as usize + 48],
            "moving actor must be masked in frame 0"
        );
        assert!(
            !masks.frames[0][8 * w as usize + 8],
            "static wall must not be masked"
        );
    }

    #[test]
    fn reprojected_actor_masks_keeps_animated_static_surface_out_of_actor_mask() {
        let (w, h) = (96u32, 64u32);
        let ident = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        let frames: Vec<RgbImage> = (0..12)
            .map(|t| {
                let mut img = RgbImage::new(w, h);
                for y in 0..h {
                    for x in 0..w {
                        let v = (((x * 11 + y * 7) ^ (x * 5)) % 80 + 40) as u8;
                        img.put_pixel(x, y, Rgb([v, v, v]));
                    }
                }
                // Animated screen texture on fixed geometry.
                for y in 12..24 {
                    for x in 20..36 {
                        let v = ((t * 37 + x * 9 + y * 5) % 200 + 40) as u8;
                        img.put_pixel(x, y, Rgb([v, (v / 2).wrapping_add(30), 255 - v]));
                    }
                }
                // Moving actor in front of the static surface for frames 0..4.
                if t < 4 {
                    for y in 36..48 {
                        for x in 48..64 {
                            img.put_pixel(x, y, Rgb([230, 50, 40]));
                        }
                    }
                }
                img
            })
            .collect();
        let depths: Vec<Option<crate::observer::DepthField>> = (0..12)
            .map(|t| {
                let mut depth = vec![4.0f32; (w * h) as usize];
                if t < 4 {
                    for y in 36..48 {
                        for x in 48..64 {
                            depth[y * w as usize + x] = 3.0;
                        }
                    }
                }
                Some(crate::observer::DepthField {
                    width: w as usize,
                    height: h as usize,
                    depth,
                })
            })
            .collect();
        let poses: Vec<Option<([f32; 3], [[f32; 3]; 3])>> = (0..12)
            .map(|_| Some(([0.0, 0.0, 0.0], ident)))
            .collect();

        let masks = reprojected_actor_masks(&frames, &depths, &poses, 90.0, &[]).expect("masks");
        assert!(
            masks.frames[0][42 * w as usize + 56],
            "moving actor must be masked"
        );
        assert!(
            !masks.frames[0][18 * w as usize + 28],
            "animated static screen must not be masked as an actor"
        );
    }

    #[test]
    fn reprojected_actor_masks_rejects_animated_screen_depth_jitter() {
        let (w, h) = (96u32, 64u32);
        let ident = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        let frames: Vec<RgbImage> = (0..12)
            .map(|t| {
                let mut img = RgbImage::new(w, h);
                for y in 0..h {
                    for x in 0..w {
                        let v = (((x * 11 + y * 7) ^ (x * 5)) % 80 + 40) as u8;
                        img.put_pixel(x, y, Rgb([v, v, v]));
                    }
                }
                // Animated world screen flush with the wall, content changing.
                for y in 12..24 {
                    for x in 20..36 {
                        let v = ((t * 37 + x * 9 + y * 5) % 200 + 40) as u8;
                        img.put_pixel(x, y, Rgb([v, (v / 2).wrapping_add(30), 255 - v]));
                    }
                }
                // Moving actor in front of the static surface for frames 0..4.
                if t < 4 {
                    for y in 36..48 {
                        for x in 48..64 {
                            img.put_pixel(x, y, Rgb([230, 50, 40]));
                        }
                    }
                }
                img
            })
            .collect();
        let depths: Vec<Option<crate::observer::DepthField>> = (0..12)
            .map(|t| {
                let mut depth = vec![4.0f32; (w * h) as usize];
                // Monocular depth responds to animated screen content and
                // jitters off the wall plane between frames.
                let screen_depth = if t % 2 == 0 { 4.0 } else { 5.4 };
                for y in 12..24 {
                    for x in 20..36 {
                        depth[y * w as usize + x] = screen_depth;
                    }
                }
                if t < 4 {
                    for y in 36..48 {
                        for x in 48..64 {
                            depth[y * w as usize + x] = 3.0;
                        }
                    }
                }
                Some(crate::observer::DepthField {
                    width: w as usize,
                    height: h as usize,
                    depth,
                })
            })
            .collect();
        let poses: Vec<Option<([f32; 3], [[f32; 3]; 3])>> = (0..12)
            .map(|_| Some(([0.0, 0.0, 0.0], ident)))
            .collect();

        let masks = reprojected_actor_masks(&frames, &depths, &poses, 90.0, &[]).expect("masks");
        assert!(
            masks.frames[0][42 * w as usize + 56],
            "foreground moving actor must be masked"
        );
        for (t, mask) in masks.frames.iter().enumerate() {
            assert!(
                !mask[18 * w as usize + 28],
                "depth-jittering flush screen must stay world in frame {t}"
            );
        }
    }
}
