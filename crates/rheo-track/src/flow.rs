//! Per-pixel flow motion-form tracker.
//!
//! A coarse block search initializes a dense Lucas-Kanade field; a robust
//! quadratic model removes camera motion; residual flow components carry their
//! own mean vector, so motion form does not depend on centroid jitter.

use std::path::Path;

use image::imageops::FilterType;
use rheo_motion::{AgencyEvidence, MotionClass, TrackSample, agency, classify};

use crate::{
    Detection, Injection, TrackOptions, TrackReport, apply_injection, assemble, global_motion,
    solve_global,
};

const FLOW_STEP: usize = 4;
const BLOCK: usize = 24;
const BLOCK_STRIDE: usize = 12;
const SEARCH: i32 = 24;

pub fn track_flow_dir(
    dir: &Path,
    options: TrackOptions,
    injection: Injection,
) -> Result<TrackReport, String> {
    let mut paths: Vec<std::path::PathBuf> = std::fs::read_dir(dir)
        .map_err(|error| format!("{}: {error}", dir.display()))?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.extension().is_some_and(|extension| extension == "png"))
        .collect();
    paths.sort();
    if paths.len() < 2 {
        return Err("flow: at least two frames are required".into());
    }
    let mut frames = Vec::new();
    for (index, path) in paths.iter().enumerate() {
        let image = image::open(path)
            .map_err(|error| format!("{}: {error}", path.display()))?
            .to_luma8();
        let mut small =
            image::imageops::resize(&image, options.width, options.height, FilterType::Triangle);
        apply_injection(&mut small, injection, index);
        frames.push(small);
    }
    let width = options.width as usize;
    let height = options.height as usize;
    if std::env::var("RHEO_FLOW_DEBUG").is_ok() {
        eprintln!(
            "flow debug: injection {:?}, pixel {}",
            injection,
            frames[0].as_raw()[135 * width + 50]
        );
    }
    let mut detections = Vec::new();
    let mut valid_sum = 0.0f32;
    let mut residual_sum = 0.0f32;
    let mut residual_count = 0usize;
    for frame in 0..frames.len() - 1 {
        let (valid, residual_mean, mut frame_detections) = frame_flow(
            frames[frame].as_raw(),
            frames[frame + 1].as_raw(),
            width,
            height,
            options,
            frame,
        );
        valid_sum += valid;
        residual_sum += residual_mean;
        residual_count += 1;
        detections.append(&mut frame_detections);
    }
    Ok(assemble(
        frames.len(),
        valid_sum,
        residual_sum,
        residual_count,
        detections,
        options,
    ))
}

fn frame_flow(
    previous: &[u8],
    next: &[u8],
    width: usize,
    height: usize,
    options: TrackOptions,
    frame: usize,
) -> (f32, f32, Vec<Detection>) {
    let blocks = block_flow(previous, next, width, height);
    if blocks.is_empty() {
        return (0.0, 0.0, Vec::new());
    }
    let columns = (width - BLOCK) / BLOCK_STRIDE + 1;
    let mut flows: Vec<(f32, f32, f32, f32)> = Vec::new();
    let mut y = BLOCK / 2;
    while y < height - BLOCK / 2 {
        let mut x = BLOCK / 2;
        while x < width - BLOCK / 2 {
            let column = x / BLOCK_STRIDE;
            let row = y / BLOCK_STRIDE;
            let index = row.min(columns - 1) * columns + column.min(columns - 1);
            let (u, v) = blocks.get(index).copied().unwrap_or((0.0, 0.0));
            let refined = lk_refine(previous, next, width, height, x as f32, y as f32, u, v);
            flows.push((x as f32, y as f32, refined.0, refined.1));
            x += FLOW_STEP;
        }
        y += FLOW_STEP;
    }
    if flows.len() < 12 {
        return (0.0, 0.0, Vec::new());
    }
    let mut motions: Vec<(f32, f32, f32, f32, usize, usize)> = flows
        .iter()
        .map(|(x, y, u, v)| (*x, *y, *u, *v, 0, 0))
        .collect();
    let mut model = solve_global(&motions);
    for _ in 0..2 {
        let residuals: Vec<f32> = motions
            .iter()
            .map(|(x, y, u, v, _, _)| {
                let (pu, pv) = global_motion(&model, *x, *y);
                ((u - pu).powi(2) + (v - pv).powi(2)).sqrt()
            })
            .collect();
        let mut sorted = residuals.clone();
        sorted.sort_by(f32::total_cmp);
        let cutoff = sorted[(sorted.len() as f32 * 0.8) as usize];
        let kept: Vec<_> = motions
            .iter()
            .zip(&residuals)
            .filter(|(_, residual)| **residual <= cutoff)
            .map(|(motion, _)| *motion)
            .collect();
        if kept.len() < 12 {
            break;
        }
        model = solve_global(&kept);
        motions = kept;
    }
    let mut residual_points: Vec<(f32, f32, f32, f32)> = Vec::with_capacity(flows.len());
    let mut valid = 0usize;
    let mut residual_total = 0.0f32;
    for (x, y, u, v) in &flows {
        let (pu, pv) = global_motion(&model, *x, *y);
        let rx = u - pu;
        let ry = v - pv;
        residual_total += (rx * rx + ry * ry).sqrt();
        valid += 1;
        residual_points.push((*x, *y, rx, ry));
    }
    // Motion-consistent modes: dense residual-flow peaks, not spatial
    // connected components. The patch's +20 px/frame forms a strong peak even
    // when its cells are not adjacent to other flagged cells.
    let bin_size = 2.0f32;
    let mut bins: std::collections::BTreeMap<(i32, i32), Vec<usize>> =
        std::collections::BTreeMap::new();
    for (index, (_, _, rx, ry)) in residual_points.iter().enumerate() {
        if (rx * rx + ry * ry).sqrt() <= options.min_residual_px {
            continue;
        }
        let key = (
            (rx / bin_size).round() as i32,
            (ry / bin_size).round() as i32,
        );
        bins.entry(key).or_default().push(index);
    }
    let mut peaks: Vec<((i32, i32), Vec<usize>)> = bins
        .into_iter()
        .filter(|(key, members)| members.len() >= 12 && (key.0 * key.0 + key.1 * key.1) >= 4)
        .collect();
    peaks.sort_by_key(|(_, members)| std::cmp::Reverse(members.len()));
    let mut modes: Vec<((i32, i32), Vec<usize>)> = Vec::new();
    for peak in peaks {
        let duplicate = modes.iter().any(|(key, _)| {
            let du = (peak.0.0 - key.0) as f32 * bin_size;
            let dv = (peak.0.1 - key.1) as f32 * bin_size;
            (du * du + dv * dv).sqrt() < 5.0
        });
        if !duplicate {
            modes.push(peak);
        }
        if modes.len() >= 3 {
            break;
        }
    }
    let cell = 16usize;
    let grid_width = width / cell;
    let grid_height = height / cell;
    let mut detections = Vec::new();
    for (key, members) in modes {
        let mode = [key.0 as f32 * bin_size, key.1 as f32 * bin_size];
        let mut cells: Vec<(usize, f32, f32)> = vec![(0, 0.0, 0.0); grid_width * grid_height];
        for index in members {
            let (x, y, _, _) = residual_points[index];
            let gx = (x as usize / cell).min(grid_width - 1);
            let gy = (y as usize / cell).min(grid_height - 1);
            let entry = &mut cells[gy * grid_width + gx];
            entry.0 += 1;
            entry.1 += x;
            entry.2 += y;
        }
        let mut visited = vec![false; cells.len()];
        for seed in 0..cells.len() {
            if cells[seed].0 == 0 || visited[seed] {
                continue;
            }
            let mut queue = vec![seed];
            visited[seed] = true;
            let mut count = 0usize;
            let mut sum_x = 0.0f32;
            let mut sum_y = 0.0f32;
            while let Some(index) = queue.pop() {
                let (n, x, y) = cells[index];
                count += n;
                sum_x += x;
                sum_y += y;
                let gx = index % grid_width;
                let gy = index / grid_width;
                for (dx, dy) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)] {
                    let nx = gx as i32 + dx;
                    let ny = gy as i32 + dy;
                    if nx >= 0 && ny >= 0 && nx < grid_width as i32 && ny < grid_height as i32 {
                        let neighbour = ny as usize * grid_width + nx as usize;
                        if cells[neighbour].0 > 0 && !visited[neighbour] {
                            visited[neighbour] = true;
                            queue.push(neighbour);
                        }
                    }
                }
            }
            if count >= 12 {
                detections.push(Detection {
                    frame,
                    centroid: [sum_x / count as f32, sum_y / count as f32],
                    background: [0.0, 0.0],
                    template: [0u8; 1024],
                    residual: Some(mode),
                });
            }
        }
    }
    (
        valid as f32 / flows.len().max(1) as f32,
        residual_total / flows.len().max(1) as f32,
        detections,
    )
}

fn block_flow(previous: &[u8], next: &[u8], width: usize, height: usize) -> Vec<(f32, f32)> {
    let columns = (width - BLOCK) / BLOCK_STRIDE + 1;
    let rows = (height - BLOCK) / BLOCK_STRIDE + 1;
    let mut out = vec![(0.0f32, 0.0f32); columns * rows];
    for row in 0..rows {
        for column in 0..columns {
            let x0 = column * BLOCK_STRIDE;
            let y0 = row * BLOCK_STRIDE;
            let mut best = (f32::INFINITY, 0i32, 0i32);
            for dy in (-SEARCH..=SEARCH).step_by(2) {
                for dx in (-SEARCH..=SEARCH).step_by(2) {
                    let tx = x0 as i32 + dx;
                    let ty = y0 as i32 + dy;
                    if tx < 0
                        || ty < 0
                        || tx + BLOCK as i32 > width as i32
                        || ty + BLOCK as i32 > height as i32
                    {
                        continue;
                    }
                    let sad = sad(previous, next, width, x0, y0, dx, dy);
                    if sad < best.0 {
                        best = (sad, dx, dy);
                    }
                }
            }
            if best.0.is_finite() {
                let mut refined = best;
                for dy in (best.2 - 2)..=(best.2 + 2) {
                    for dx in (best.1 - 2)..=(best.1 + 2) {
                        let tx = x0 as i32 + dx;
                        let ty = y0 as i32 + dy;
                        if tx < 0
                            || ty < 0
                            || tx + BLOCK as i32 > width as i32
                            || ty + BLOCK as i32 > height as i32
                        {
                            continue;
                        }
                        let sad = sad(previous, next, width, x0, y0, dx, dy);
                        if sad < refined.0 {
                            refined = (sad, dx, dy);
                        }
                    }
                }
                out[row * columns + column] = (refined.1 as f32, refined.2 as f32);
            }
        }
    }
    out
}

fn sad(previous: &[u8], next: &[u8], width: usize, x0: usize, y0: usize, dx: i32, dy: i32) -> f32 {
    let mut total = 0.0f32;
    let mut count = 0.0f32;
    for y in (0..BLOCK).step_by(4) {
        for x in (0..BLOCK).step_by(4) {
            let a = previous[(y0 + y) * width + x0 + x] as f32;
            let b = next[((y0 as i32 + y as i32 + dy) as usize) * width
                + (x0 as i32 + x as i32 + dx) as usize] as f32;
            total += (a - b).abs();
            count += 1.0;
        }
    }
    total / count
}

fn lk_refine(
    previous: &[u8],
    next: &[u8],
    width: usize,
    height: usize,
    x: f32,
    y: f32,
    mut u: f32,
    mut v: f32,
) -> (f32, f32) {
    for _ in 0..3 {
        let mut a = 0.0f32;
        let mut b = 0.0f32;
        let mut c = 0.0f32;
        let mut bu = 0.0f32;
        let mut bv = 0.0f32;
        for dy in -3i32..=3 {
            for dx in -3i32..=3 {
                let px = x as i32 + dx;
                let py = y as i32 + dy;
                if px < 1 || py < 1 || px + 1 >= width as i32 || py + 1 >= height as i32 {
                    continue;
                }
                let ix = (previous[py as usize * width + (px + 1) as usize] as f32
                    - previous[py as usize * width + (px - 1) as usize] as f32)
                    * 0.5;
                let iy = (previous[(py + 1) as usize * width + px as usize] as f32
                    - previous[(py - 1) as usize * width + px as usize] as f32)
                    * 0.5;
                let sample = bilinear(next, width, height, px as f32 + u, py as f32 + v);
                let it = sample - previous[py as usize * width + px as usize] as f32;
                a += ix * ix;
                b += ix * iy;
                c += iy * iy;
                bu += -ix * it;
                bv += -iy * it;
            }
        }
        let det = a * c - b * b;
        if det.abs() < 1.0e-4 {
            break;
        }
        u += (c * bu - b * bv) / det;
        v += (a * bv - b * bu) / det;
        u = u.clamp(-48.0, 48.0);
        v = v.clamp(-48.0, 48.0);
    }
    (u, v)
}

fn bilinear(frame: &[u8], width: usize, height: usize, x: f32, y: f32) -> f32 {
    let x = x.clamp(0.0, width as f32 - 1.001);
    let y = y.clamp(0.0, height as f32 - 1.001);
    let x0 = x.floor() as usize;
    let y0 = y.floor() as usize;
    let fx = x - x0 as f32;
    let fy = y - y0 as f32;
    let at = |xx: usize, yy: usize| frame[yy * width + xx] as f32;
    at(x0, y0) * (1.0 - fx) * (1.0 - fy)
        + at(x0 + 1, y0) * fx * (1.0 - fy)
        + at(x0, y0 + 1) * (1.0 - fx) * fy
        + at(x0 + 1, y0 + 1) * fx * fy
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Injection, TrackOptions};



    #[test]
    fn block_flow_finds_the_injected_patch() {
        let mut first = image::GrayImage::from_pixel(480, 270, image::Luma([0]));
        let mut second = first.clone();
        crate::apply_injection(
            &mut first,
            Injection::Patch {
                size: 64,
                speed_px: 20.0,
            },
            0,
        );
        crate::apply_injection(
            &mut second,
            Injection::Patch {
                size: 64,
                speed_px: 20.0,
            },
            1,
        );
        let blocks = block_flow(first.as_raw(), second.as_raw(), 480, 270);
        let columns = (480 - BLOCK) / BLOCK_STRIDE + 1;
        let motion = blocks[11 * columns + 4];
        assert!((motion.0 - 20.0).abs() < 4.0, "{motion:?}");
    }

    #[test]
    fn flow_tracks_a_textured_mover() {
        let dir = std::env::temp_dir().join(format!("rheo-flow-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut paths = Vec::new();
        for index in 0..30 {
            let mut frame = image::GrayImage::from_pixel(480, 270, image::Luma([40]));
            for y in (0..270).step_by(12) {
                for x in (0..480).step_by(12) {
                    let value = if ((x / 12) + (y / 12)) % 2 == 0 {
                        90
                    } else {
                        20
                    };
                    for dy in 0..12 {
                        for dx in 0..12 {
                            if x + dx < 480 && y + dy < 270 {
                                frame.put_pixel(x + dx, y + dy, image::Luma([value]));
                            }
                        }
                    }
                }
            }
            let x0 = 40 + 6 * index;
            for y in 0..48 {
                for x in 0..48 {
                    let mut hash =
                        (x as u32).wrapping_mul(0x9e37_79b9) ^ (y as u32).wrapping_mul(0x85eb_ca6b);
                    hash ^= hash >> 16;
                    frame.put_pixel(x0 + x, 100 + y, image::Luma([(hash & 0xFF) as u8]));
                }
            }
            let path = dir.join(format!("{index:03}.png"));
            frame.save(&path).unwrap();
            paths.push(path);
        }
        let report = track_flow_dir(
            &dir,
            TrackOptions {
                fps: 10.0,
                ..Default::default()
            },
            Injection::None,
        )
        .unwrap();
        assert!(report.longest_track_samples >= 10, "{report:?}");
        assert!(report.max_path_px > 50.0, "{report:?}");
        let _ = std::fs::remove_dir_all(dir);
    }
}

/// One dense correspondence: the same surface seen in two frames.
#[derive(Clone, Copy, Debug)]
pub struct Correspondence {
    pub from: [f32; 2],
    pub to: [f32; 2],
    /// Local structure strength: how much the patch constrains the flow.
    pub score: f32,
}

/// Dense correspondences for a motion solve. This is the same per-pixel
/// Lucas-Kanade field the tracker measures, exported as observations rather
/// than classified as motion forms: a correspondence is a corpuscle seen
/// twice, and the motor that relates the views is what has to be solved.
pub fn flow_correspondences(
    previous: &[u8],
    next: &[u8],
    width: usize,
    height: usize,
) -> Vec<Correspondence> {
    if width < BLOCK * 2 || height < BLOCK * 2 || previous.len() < width * height {
        return Vec::new();
    }
    let blocks = block_flow(previous, next, width, height);
    let columns = (width.saturating_sub(BLOCK)) / BLOCK_STRIDE + 1;
    let grid_w = (width - BLOCK / 2) / FLOW_STEP + 1;
    let grid_h = (height - BLOCK / 2) / FLOW_STEP + 1;
    let mut cells: Vec<Option<(f32, f32, f32, f32, f32)>> = vec![None; grid_w * grid_h];
    let mut y = BLOCK / 2;
    let mut row = 0usize;
    while y < height - BLOCK / 2 {
        let mut x = BLOCK / 2;
        let mut column = 0usize;
        while x < width - BLOCK / 2 {
            let block_column = x / BLOCK_STRIDE;
            let block_row = y / BLOCK_STRIDE;
            let index = block_row.min(columns - 1) * columns + block_column.min(columns - 1);
            let (u0, v0) = blocks.get(index).copied().unwrap_or((0.0, 0.0));
            let (u, v) = lk_refine(previous, next, width, height, x as f32, y as f32, u0, v0);
            if !u.is_finite() || !v.is_finite() || u.abs() > 120.0 || v.abs() > 120.0 {
                x += FLOW_STEP;
                column += 1;
                continue;
            }
            // Structure tensor of the source patch (the correspondence is only
            // as good as the texture that holds it).
            let mut gxx = 0.0f32;
            let mut gyy = 0.0f32;
            let mut gxy = 0.0f32;
            for dy in -3i32..=3 {
                for dx in -3i32..=3 {
                    let px = x as i32 + dx;
                    let py = y as i32 + dy;
                    if px < 1 || py < 1 || px + 1 >= width as i32 || py + 1 >= height as i32 {
                        continue;
                    }
                    let ix = (previous[py as usize * width + (px + 1) as usize] as f32
                        - previous[py as usize * width + (px - 1) as usize] as f32)
                        * 0.5;
                    let iy = (previous[(py + 1) as usize * width + px as usize] as f32
                        - previous[(py - 1) as usize * width + px as usize] as f32)
                        * 0.5;
                    gxx += ix * ix;
                    gyy += iy * iy;
                    gxy += ix * iy;
                }
            }
            let score = (gxx * gyy - gxy * gxy).max(0.0).sqrt();
            // Cycle consistency: a correspondence is only as good as the
            // reverse flow agreeing with it. This drops aperture and occlusion
            // errors while keeping parallax (a global motion model would keep
            // only the plane at infinity, which cannot identify a motor).
            let (ub, vb) = lk_refine(
                next,
                previous,
                width,
                height,
                x as f32 + u,
                y as f32 + v,
                -u,
                -v,
            );
            if (u + ub).hypot(v + vb) <= 1.0 {
                cells[row.min(grid_h - 1) * grid_w + column.min(grid_w - 1)] =
                    Some((x as f32, y as f32, u, v, score));
            }
            x += FLOW_STEP;
            column += 1;
        }
        y += FLOW_STEP;
        row += 1;
    }
    // Non-maximum suppression: a corner, not a texture plateau. Without it a
    // leaf cluster supplies hundreds of near-identical votes and a coherent
    // wrong motor out-consensus the world.
    let score_at = |index: usize| cells[index].map(|c| c.4).unwrap_or(-1.0);
    let mut out = Vec::new();
    for row in 0..grid_h {
        for column in 0..grid_w {
            let index = row * grid_w + column;
            let Some((x, y, u, v, score)) = cells[index] else {
                continue;
            };
            if score <= 1.0 {
                continue;
            }
            let mut is_max = true;
            for dy in -1i32..=1 {
                for dx in -1i32..=1 {
                    if dx == 0 && dy == 0 {
                        continue;
                    }
                    let nx = column as i32 + dx;
                    let ny = row as i32 + dy;
                    if nx < 0 || ny < 0 || nx >= grid_w as i32 || ny >= grid_h as i32 {
                        continue;
                    }
                    if score_at(ny as usize * grid_w + nx as usize) > score {
                        is_max = false;
                    }
                }
            }
            if is_max {
                out.push(Correspondence {
                    from: [x, y],
                    to: [x + u, y + v],
                    score,
                });
            }
        }
    }
    out
}

/// Coarse-to-fine correspondences: the flow is solved at 1/factor resolution
/// (where the +/-24 px search basin spans factor*24 px of the full image) and
/// each match is refined at full resolution. This is the two-level form of a
/// KLT pyramid; it is what lets a wide baseline (a closure edge) be estimated
/// without changing the fine-scale precision.
pub fn flow_correspondences_coarse(
    previous: &[u8],
    next: &[u8],
    width: usize,
    height: usize,
    factor: usize,
) -> Vec<Correspondence> {
    let factor = factor.max(2);
    if width / factor < 40 || height / factor < 30 {
        return flow_correspondences(previous, next, width, height);
    }
    let (w, h) = (width / factor, height / factor);
    let downsample = |src: &[u8], sw: usize, sh: usize, f: usize| {
        let (dw, dh) = (sw / f, sh / f);
        let mut out = vec![0u8; dw * dh];
        for y in 0..dh {
            for x in 0..dw {
                let mut sum = 0u32;
                for dy in 0..f {
                    for dx in 0..f {
                        sum += src[(y * f + dy) * sw + x * f + dx] as u32;
                    }
                }
                out[y * dw + x] = (sum / (f * f) as u32) as u8;
            }
        }
        out
    };
    let coarse_prev = downsample(previous, width, height, factor);
    let coarse_next = downsample(next, width, height, factor);
    // Raw coarse grid: no NMS or cycle filtering here. The pyramid's whole
    // point is to *carry* every coarse location to full resolution; the
    // support laws (NMS, cycle) are applied once, at the finest level.
    let blocks = block_flow(&coarse_prev, &coarse_next, w, h);
    let columns = (w.saturating_sub(BLOCK)) / BLOCK_STRIDE + 1;
    let mut raw: Vec<(f32, f32, f32, f32, f32)> = Vec::new();
    let mut y = BLOCK / 2;
    while y < h - BLOCK / 2 {
        let mut x = BLOCK / 2;
        while x < w - BLOCK / 2 {
            let bc = x / BLOCK_STRIDE;
            let br = y / BLOCK_STRIDE;
            let index = br.min(columns.saturating_sub(1)) * columns + bc.min(columns.saturating_sub(1));
            let (u0, v0) = blocks.get(index).copied().unwrap_or((0.0, 0.0));
            let (u, v) = lk_refine(&coarse_prev, &coarse_next, w, h, x as f32, y as f32, u0, v0);
            if u.is_finite() && v.is_finite() && u.abs() < 120.0 && v.abs() < 120.0 {
                // Structure strength at the coarse point: the correspondence's
                // own support, used by the caller to rank it.
                raw.push((x as f32, y as f32, u, v, 1.0));
            }
            x += FLOW_STEP;
        }
        y += FLOW_STEP;
    }
    // Precompute every pyramid level once: downsampling inside the per-point
    // loop made this path O(points x image) (measured: 4 min for 20 pairs).
    let mut pyramid: Vec<(Vec<u8>, Vec<u8>, usize, usize)> = Vec::new();
    {
        let mut scale = factor;
        while scale > 1 {
            scale /= 2;
            let (pw, ph) = (width / scale, height / scale);
            pyramid.push((
                downsample(previous, width, height, scale),
                downsample(next, width, height, scale),
                pw,
                ph,
            ));
        }
    }
    let mut out = Vec::with_capacity(raw.len());
    for (cx, cy, cu, cv, _) in raw {
        let mut x = cx;
        let mut y = cy;
        let mut u = cu;
        let mut v = cv;
        for (pp, pn, pw, ph) in pyramid.iter() {
            let (rx, ry) = (x * 2.0, y * 2.0);
            let (ru, rv) = (u * 2.0, v * 2.0);
            let (nu, nv) = lk_refine(pp, pn, *pw, *ph, rx, ry, ru, rv);
            if !nu.is_finite() || !nv.is_finite() {
                break;
            }
            x = rx;
            y = ry;
            u = nu;
            v = nv;
        }
        if (x as usize) >= width || (y as usize) >= height {
            continue;
        }
        let (u, v) = lk_refine(previous, next, width, height, x, y, u, v);
        if !u.is_finite() || !v.is_finite() {
            continue;
        }
        let (ub, vb) = lk_refine(next, previous, width, height, x + u, y + v, -u, -v);
        if (u + ub).hypot(v + vb) > 1.0 {
            continue;
        }
        // Full-resolution structure score for ranking.
        let mut gxx = 0.0f32;
        let mut gyy = 0.0f32;
        let mut gxy = 0.0f32;
        for dy in -3i32..=3 {
            for dx in -3i32..=3 {
                let px = x as i32 + dx;
                let py = y as i32 + dy;
                if px < 1 || py < 1 || px + 1 >= width as i32 || py + 1 >= height as i32 {
                    continue;
                }
                let ix = (previous[py as usize * width + (px + 1) as usize] as f32
                    - previous[py as usize * width + (px - 1) as usize] as f32)
                    * 0.5;
                let iy = (previous[(py + 1) as usize * width + px as usize] as f32
                    - previous[(py - 1) as usize * width + px as usize] as f32)
                    * 0.5;
                gxx += ix * ix;
                gyy += iy * iy;
                gxy += ix * iy;
            }
        }
        let score = (gxx * gyy - gxy * gxy).max(0.0).sqrt();
        if score <= 1.0 {
            continue;
        }
        out.push(Correspondence {
            from: [x, y],
            to: [x + u, y + v],
            score,
        });
    }
    out
}

/// Gradient-normalised NCC refinement: the flow is only an initial guess.
/// Each correspondence is re-localised by maximising the correlation of the
/// *gradient vector field* (not raw intensity) in a small window, which is
/// insensitive to flat/repetitive regions where raw NCC locks onto the wrong
/// self-similar patch. Returns refined correspondences with `score` = NCC.
pub fn flow_correspondences_ncc(
    previous: &[u8],
    next: &[u8],
    width: usize,
    height: usize,
) -> Vec<Correspondence> {
    let mut base = flow_correspondences(previous, next, width, height);
    // NCC is the expensive step: keep the strongest correspondences only.
    base.sort_by(|a, b| b.score.total_cmp(&a.score));
    base.truncate(1200);
    let grad = |img: &[u8], x: i32, y: i32| -> (f32, f32) {
        let at = |xx: i32, yy: i32| img[yy as usize * width + xx as usize] as f32;
        (
            (at(x + 1, y) - at(x - 1, y)) * 0.5,
            (at(x, y + 1) - at(x, y - 1)) * 0.5,
        )
    };
    let radius = 4i32; // 9x9 patch
    let search = 3i32;
    let mut out = Vec::with_capacity(base.len());
    for c in base {
        let (px, py) = (c.from[0] as i32, c.from[1] as i32);
        if px < radius + 1 || py < radius + 1 || px >= width as i32 - radius - 2 || py >= height as i32 - radius - 2 {
            continue;
        }
        // Reference gradient vectors (zero-mean, unit norm).
        let mut ref_vec = Vec::with_capacity(((2 * radius + 1) * (2 * radius + 1) * 2) as usize);
        let mut mean = (0.0f32, 0.0f32);
        for dy in -radius..=radius {
            for dx in -radius..=radius {
                let (gx, gy) = grad(previous, px + dx, py + dy);
                mean.0 += gx;
                mean.1 += gy;
            }
        }
        let n = ((2 * radius + 1) * (2 * radius + 1)) as f32;
        mean.0 /= n;
        mean.1 /= n;
        let mut norm = 0.0f32;
        for dy in -radius..=radius {
            for dx in -radius..=radius {
                let (gx, gy) = grad(previous, px + dx, py + dy);
                let (gx, gy) = (gx - mean.0, gy - mean.1);
                ref_vec.push(gx);
                ref_vec.push(gy);
                norm += gx * gx + gy * gy;
            }
        }
        if norm.sqrt() < 1e-3 {
            continue;
        }
        let inv = 1.0 / norm.sqrt();
        for v in ref_vec.iter_mut() {
            *v *= inv;
        }
        let (cx, cy) = (c.to[0] as i32, c.to[1] as i32);
        let mut best = (-1.0f32, cx, cy);
        for oy in -search..=search {
            for ox in -search..=search {
                let (qx, qy) = (cx + ox, cy + oy);
                if qx < radius + 1 || qy < radius + 1 || qx >= width as i32 - radius - 2 || qy >= height as i32 - radius - 2 {
                    continue;
                }
                let mut mean_q = (0.0f32, 0.0f32);
                for dy in -radius..=radius {
                    for dx in -radius..=radius {
                        let (gx, gy) = grad(next, qx + dx, qy + dy);
                        mean_q.0 += gx;
                        mean_q.1 += gy;
                    }
                }
                mean_q.0 /= n;
                mean_q.1 /= n;
                let mut num = 0.0f32;
                let mut den = 0.0f32;
                let mut i = 0usize;
                for dy in -radius..=radius {
                    for dx in -radius..=radius {
                        let (gx, gy) = grad(next, qx + dx, qy + dy);
                        let (gx, gy) = (gx - mean_q.0, gy - mean_q.1);
                        num += ref_vec[i] * gx + ref_vec[i + 1] * gy;
                        den += gx * gx + gy * gy;
                        i += 2;
                    }
                }
                let score = if den > 1e-6 { num / den.sqrt() } else { -1.0 };
                if score > best.0 {
                    best = (score, qx, qy);
                }
            }
        }
        if best.0 < 0.55 {
            continue;
        }
        out.push(Correspondence {
            from: c.from,
            to: [best.1 as f32, best.2 as f32],
            // NCC correlation is in [0,1]; the shared support filter requires
            // > 1.0 (the flow path scores structure strength). Offset so NCC
            // matches pass the same filter and rank by correlation.
            score: 1.0 + best.0,
        });
    }
    out
}

/// Local contrast normalisation: subtract the 9x9 local mean and divide by the
/// local standard deviation. Separable box filters, O(pixels). This removes
/// exposure/tonemap differences between frames (dark corridors, shaded
/// foliage) that bias intensity-based matching.
fn local_normalise(src: &[u8], width: usize, height: usize) -> Vec<u8> {
    let r = 4i32;
    let mean = box_blur(src, width, height, r, false);
    let sq = box_blur(src, width, height, r, true);
    let mut out = vec![0u8; width * height];
    for index in 0..width * height {
        let m = mean[index];
        let v = (sq[index] - m * m).max(0.0).sqrt();
        let value = (src[index] as f32 - m) / (v + 4.0) * 42.0 + 128.0;
        out[index] = value.clamp(0.0, 255.0) as u8;
    }
    out
}

fn box_blur(src: &[u8], width: usize, height: usize, radius: i32, square: bool) -> Vec<f32> {
    let mut horizontal = vec![0.0f32; width * height];
    let mut out = vec![0.0f32; width * height];
    let at = |x: usize, y: usize| {
        let v = src[y * width + x] as f32;
        if square { v * v } else { v }
    };
    for y in 0..height {
        let mut sum = 0.0f32;
        let mut count = 0.0f32;
        for x in 0..width {
            let added = x as i32 + radius;
            if added < width as i32 {
                sum += at(added as usize, y);
                count += 1.0;
            }
            let removed = x as i32 - radius - 1;
            if removed >= 0 {
                sum -= at(removed as usize, y);
                count -= 1.0;
            }
            horizontal[y * width + x] = sum / count.max(1.0);
        }
    }
    for x in 0..width {
        let mut sum = 0.0f32;
        let mut count = 0.0f32;
        for y in 0..height {
            let added = y as i32 + radius;
            if added < height as i32 {
                sum += horizontal[added as usize * width + x];
                count += 1.0;
            }
            let removed = y as i32 - radius - 1;
            if removed >= 0 {
                sum -= horizontal[removed as usize * width + x];
                count -= 1.0;
            }
            out[y * width + x] = sum / count.max(1.0);
        }
    }
    out
}

/// Fuse two matchers by agreement: gradient-NCC on the raw frames and on
/// locally contrast-normalised frames. A correspondence is kept only where
/// both representations agree within 1.5 px, so exposure/tonemap differences
/// cannot vote a false match into the support set.
/// FALSIFIED (2026-12-09): exposure-normalised support filtering drops
/// support on Q2/film-run (12 -> 7 strong edges). Kept as a recorded
/// experiment, not used by the chain.
#[allow(dead_code)]
pub fn flow_correspondences_fused(
    previous: &[u8],
    next: &[u8],
    width: usize,
    height: usize,
) -> Vec<Correspondence> {
    let raw = flow_correspondences_ncc(previous, next, width, height);
    if raw.is_empty() {
        return raw;
    }
    // Agreement must be tested at the *same point*: two independent matchers
    // sample different strong points, so set intersection is meaningless
    // (measured: raw 759, normalised 325, agreed 7). Instead, refine each raw
    // displacement on the locally normalised pair: the normalised image must
    // support the same displacement within 1.5 px.
    let norm_prev = local_normalise(previous, width, height);
    let norm_next = local_normalise(next, width, height);
    let mut out = Vec::with_capacity(raw.len());
    for c in raw {
        let u = c.to[0] - c.from[0];
        let v = c.to[1] - c.from[1];
        let (nu, nv) = lk_refine(&norm_prev, &norm_next, width, height, c.from[0], c.from[1], u, v);
        if (nu - u).hypot(nv - v) <= 1.5 {
            out.push(c);
        }
    }
    if std::env::var("RHEO_FUSE_DEBUG").is_ok() {
        eprintln!("fuse: raw {}, normalised-supported {}", raw_len_of(&out), out.len());
    }
    out
}

fn raw_len_of(_out: &[Correspondence]) -> usize {
    _out.len()
}

/// Multi-scale Harris keypoints with a SIFT-like descriptor (4x4 cells x 8
/// orientation bins over a 20 px patch, L2-normalised). A different matcher
/// *family* from the flow/NCC path: it finds scale-aware structure rather
/// than tracking every pixel.
pub fn descriptor_correspondences(
    previous: &[u8],
    next: &[u8],
    width: usize,
    height: usize,
) -> Vec<Correspondence> {
    fn keypoints(img: &[u8], width: usize, height: usize) -> Vec<(f32, f32)> {
        let mut gx = vec![0.0f32; width * height];
        let mut gy = vec![0.0f32; width * height];
        for y in 1..height - 1 {
            for x in 1..width - 1 {
                let at = |xx: usize, yy: usize| img[yy * width + xx] as f32;
                gx[y * width + x] = (at(x + 1, y) - at(x - 1, y)) * 0.5;
                gy[y * width + x] = (at(x, y + 1) - at(x, y - 1)) * 0.5;
            }
        }
        let mut response = vec![0.0f32; width * height];
        let r = 2i32;
        for y in r as usize..height - r as usize {
            for x in r as usize..width - r as usize {
                let (mut sxx, mut syy, mut sxy) = (0.0f32, 0.0f32, 0.0f32);
                for dy in -r..=r {
                    for dx in -r..=r {
                        let i = (y as i32 + dy) as usize * width + (x as i32 + dx) as usize;
                        sxx += gx[i] * gx[i];
                        syy += gy[i] * gy[i];
                        sxy += gx[i] * gy[i];
                    }
                }
                response[y * width + x] = sxx * syy - sxy * sxy - 0.05 * (sxx + syy) * (sxx + syy);
            }
        }
        let mut best: Vec<(f32, usize, usize)> = Vec::new();
        for y in 3..height - 3 {
            for x in 3..width - 3 {
                let value = response[y * width + x];
                if value <= 0.0 {
                    continue;
                }
                let mut local = true;
                'nms: for dy in -2i32..=2 {
                    for dx in -2i32..=2 {
                        if dx == 0 && dy == 0 {
                            continue;
                        }
                        if response[((y as i32 + dy) as usize) * width + ((x as i32 + dx) as usize)] > value {
                            local = false;
                            break 'nms;
                        }
                    }
                }
                if local {
                    best.push((value, x, y));
                }
            }
        }
        best.sort_by(|a, b| b.0.total_cmp(&a.0));
        best.truncate(700);
        best.into_iter().map(|(_, x, y)| (x as f32, y as f32)).collect()
    }
    fn descriptor(img: &[u8], width: usize, height: usize, x: f32, y: f32) -> Option<[f32; 128]> {
        let half = 10i32;
        let (cx, cy) = (x as i32, y as i32);
        if cx < half + 1 || cy < half + 1 || cx >= width as i32 - half - 2 || cy >= height as i32 - half - 2 {
            return None;
        }
        let mut desc = [0.0f32; 128];
        let cell = 5i32; // 4 cells over 20 px
        for dy in -half..half {
            for dx in -half..half {
                let px = cx + dx;
                let py = cy + dy;
                let at = |xx: i32, yy: i32| img[yy as usize * width + xx as usize] as f32;
                let ix = (at(px + 1, py) - at(px - 1, py)) * 0.5;
                let iy = (at(px, py + 1) - at(px, py - 1)) * 0.5;
                let mag = (ix * ix + iy * iy).sqrt();
                if mag < 1e-3 {
                    continue;
                }
                let mut angle = iy.atan2(ix);
                if angle < 0.0 {
                    angle += std::f32::consts::TAU;
                }
                let bin = ((angle / std::f32::consts::TAU) * 8.0) as usize % 8;
                let cxi = ((dx + half) / cell).clamp(0, 3) as usize;
                let cyi = ((dy + half) / cell).clamp(0, 3) as usize;
                desc[(cyi * 4 + cxi) * 8 + bin] += mag;
            }
        }
        let norm: f32 = desc.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-6);
        for v in desc.iter_mut() {
            *v /= norm;
        }
        Some(desc)
    }

    let a = keypoints(previous, width, height);
    let b = keypoints(next, width, height);
    if a.is_empty() || b.is_empty() {
        return Vec::new();
    }
    let da: Vec<Option<[f32; 128]>> = a.iter().map(|(x, y)| descriptor(previous, width, height, *x, *y)).collect();
    let db: Vec<Option<[f32; 128]>> = b.iter().map(|(x, y)| descriptor(next, width, height, *x, *y)).collect();
    let dist = |p: &[f32; 128], q: &[f32; 128]| -> f32 {
        p.iter().zip(q.iter()).map(|(u, v)| (u - v) * (u - v)).sum::<f32>().sqrt()
    };
    let mut b_match: Vec<(usize, f32, f32)> = vec![(0, f32::INFINITY, f32::INFINITY); b.len()];
    for (bi, dbv) in db.iter().enumerate() {
        let Some(dv) = dbv else { continue };
        let mut first = (usize::MAX, f32::INFINITY);
        let mut second = (usize::MAX, f32::INFINITY);
        for (ai, dav) in da.iter().enumerate() {
            let Some(d) = dav else { continue };
            let value = dist(d, dv);
            if value < first.1 {
                second = first;
                first = (ai, value);
            } else if value < second.1 {
                second = (ai, value);
            }
        }
        if first.0 != usize::MAX && first.1 < 0.8 * second.1 {
            b_match[bi] = (first.0, first.1, second.1);
        }
    }
    // Mutual nearest neighbour.
    let mut a_best: Vec<(usize, f32)> = vec![(usize::MAX, f32::INFINITY); a.len()];
    for (bi, &(ai, first, _)) in b_match.iter().enumerate() {
        if ai != usize::MAX && first < a_best[ai].1 {
            a_best[ai] = (bi, first);
        }
    }
    let mut out = Vec::new();
    for (bi, &(ai, first, _)) in b_match.iter().enumerate() {
        if ai == usize::MAX || a_best[ai].0 != bi {
            continue;
        }
        let (ax, ay) = a[ai];
        let (bx, by) = b[bi];
        out.push(Correspondence {
            from: [ax, ay],
            to: [bx, by],
            score: 1.0 + (1.0 - first.min(1.0)),
        });
    }
    out
}
