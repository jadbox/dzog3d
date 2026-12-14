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

    // Pick up to 5 temporally distant reference frames for each target frame
    // (separated by at least n/3 frames).
    let min_gap = (n / 3).max(2);
    let mut out_frames = Vec::with_capacity(n);

    for i in 0..n {
        let mut refs: Vec<usize> = (0..n)
            .filter(|&j| i.abs_diff(j) >= min_gap)
            .collect();
        if refs.len() > 5 {
            let step = refs.len() as f32 / 5.0;
            refs = (0..5)
                .map(|k| refs[((k as f32 * step) as usize).min(refs.len() - 1)])
                .collect();
        }

        let mut residuals: Vec<Vec<f32>> = Vec::with_capacity(refs.len());
        for &j in &refs {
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
            residuals.push(res);
        }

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
        let compact = select_actor_components(&cand, aw, ah);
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
            let bidx = by as usize * w + bx as usize;
            if mb[bidx] {
                continue;
            }
            let ca = rgb_a[idx];
            let cb = rgb_b[bidx];
            out[idx] = ((ca[0] - cb[0]).abs() + (ca[1] - cb[1]).abs() + (ca[2] - cb[2]).abs()) / 3.0;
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

fn select_actor_components(cand: &[bool], w: usize, h: usize) -> Vec<bool> {
    let total = (w * h) as f32;
    let min_area = (total * 0.0005).max(8.0) as usize;
    let max_area = (total * 0.12) as usize;
    let mut labels = vec![0u32; w * h];
    let mut selected = vec![false; w * h];
    let mut comp = 0u32;
    let mut stack = Vec::new();
    let mut coords = Vec::new();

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
                for &(x, y) in &coords {
                    selected[y * w + x] = true;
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
}
