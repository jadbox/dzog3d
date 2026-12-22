//! Observer separation: the held viewmodel, HUD and crosshair are the
//! observer's own face, not world surfaces.
//!
//! Two measured distinctions, both generic:
//!
//! * **Screen-stable UI.** Over a moving capture the world's pixels change; a
//!   status strip, its glyphs and a central crosshair retain their luma. The
//!   detector reads the bottom display band (a labelled convention, not a
//!   game rule) and a compact central cluster, never a named rectangle.
//! * **Near-depth viewmodel.** A first-person weapon is the compact depth
//!   foreground that touches the bottom of the image, much nearer than the
//!   local quadratic inverse-depth background. The component is selected by
//!   geometry, not by colour or a game-specific shape.
//!
//! The mask excludes those pixels from the seed's colour and depth p-sets.

use std::path::Path;

use image::{RgbImage, RgbaImage};

/// One measured per-view depth field, in metres, row-major.
#[derive(Clone, Debug)]
pub struct DepthField {
    pub width: usize,
    pub height: usize,
    pub depth: Vec<f32>,
}

impl DepthField {
    pub fn new(width: usize, height: usize, depth: Vec<f32>) -> Option<Self> {
        (width > 0 && height > 0 && depth.len() == width * height).then_some(Self {
            width,
            height,
            depth,
        })
    }

    fn at(&self, x: usize, y: usize) -> f32 {
        let value = self.depth[y.min(self.height - 1) * self.width + x.min(self.width - 1)];
        if value.is_finite() && value > 0.05 {
            value
        } else {
            0.0
        }
    }
}

/// Per-frame observer masks. `true` means "screen-attached, exclude".
#[derive(Clone, Debug)]
pub struct ObserverMasks {
    pub width: usize,
    pub height: usize,
    pub frames: Vec<Vec<bool>>,
}

impl ObserverMasks {
    pub fn coverage(&self) -> f32 {
        let pixels = self.width * self.height;
        if pixels == 0 || self.frames.is_empty() {
            return 0.0;
        }
        let covered: usize = self.frames.iter().flatten().filter(|&&m| m).count();
        covered as f32 / (pixels * self.frames.len()) as f32
    }
}

/// Compute one observer mask per frame.
///
/// `depth` may be shorter than `frames` or contain `None`: the screen-stable
/// UI laws still apply, only the depth-foreground viewmodel needs a field.
pub fn observer_masks(frames: &[RgbImage], depth: &[Option<DepthField>]) -> Option<ObserverMasks> {
    if frames.is_empty() {
        return None;
    }
    let width = frames[0].width() as usize;
    let height = frames[0].height() as usize;
    if width < 16 || height < 16 {
        return None;
    }
    if frames
        .iter()
        .any(|frame| frame.width() as usize != width || frame.height() as usize != height)
    {
        return None;
    }

    let lumas: Vec<Vec<f32>> = frames.iter().map(luma).collect();
    let (mean, deviation) = temporal_moments(&lumas);

    // HUD status strip: screen-stable bright pixels in the bottom 12%. The
    // band is a display convention (a HUD has to be readable), labelled here
    // instead of assumed per game.
    let band_y = (height as f32 * 0.88) as usize;
    let mut stable_hud = vec![false; width * height];
    for y in band_y..height {
        let up = y.saturating_sub(1) * width;
        let down = (y + 1).min(height - 1) * width;
        let row = y * width;
        for x in 0..width {
            let index = row + x;
            // A status glyph is temporally fixed AND has a spatial edge. A
            // low-texture floor under a slow pan is also nearly static; its
            // luma gradient is near zero and it is world, not UI. Requiring
            // the measured gradient keeps the mask on readable icons/glyphs
            // instead of the whole bottom band.
            let gx = 0.5
                * (mean[row + (x + 1).min(width - 1)] - mean[row + x.saturating_sub(1)]);
            let gy = 0.5 * (mean[down + x] - mean[up + x]);
            let gradient = (gx * gx + gy * gy).sqrt();
            stable_hud[index] =
                deviation[index] < 6.0 && mean[index] > 30.0 && gradient > 15.0;
        }
    }
    let hud = hud_rect(&stable_hud, width, height);

    // Crosshair: a compact screen-stable bright cluster near the frame centre.
    let crosshair = crosshair_mask(&stable_hud, &mean, &deviation, width, height);

    let mut out = Vec::with_capacity(frames.len());
    for (index, _) in frames.iter().enumerate() {
        let mut mask = combine(&hud, &crosshair);
        if let Some(field) = depth.get(index).and_then(Option::as_ref) {
            if field.width == width && field.height == height {
                if let Some(weapon) = depth_foreground(field, width, height) {
                    for (masked, near) in mask.iter_mut().zip(&weapon) {
                        *masked |= *near;
                    }
                }
            }
        }
        out.push(mask);
    }
    Some(ObserverMasks {
        width,
        height,
        frames: out,
    })
}

fn luma(frame: &RgbImage) -> Vec<f32> {
    frame
        .pixels()
        .map(|pixel| 0.2126 * pixel[0] as f32 + 0.7152 * pixel[1] as f32 + 0.0722 * pixel[2] as f32)
        .collect()
}

fn temporal_moments(lumas: &[Vec<f32>]) -> (Vec<f32>, Vec<f32>) {
    let pixels = lumas[0].len();
    let count = lumas.len() as f32;
    let mut sum = vec![0.0f64; pixels];
    let mut square = vec![0.0f64; pixels];
    for luma in lumas {
        for (index, value) in luma.iter().enumerate() {
            let value = *value as f64;
            sum[index] += value;
            square[index] += value * value;
        }
    }
    let mut mean = vec![0.0f32; pixels];
    let mut deviation = vec![0.0f32; pixels];
    for index in 0..pixels {
        let m = sum[index] / count as f64;
        mean[index] = m as f32;
        deviation[index] = (square[index] / count as f64 - m * m).max(0.0).sqrt() as f32;
    }
    (mean, deviation)
}

fn hud_rect(stable: &[bool], width: usize, height: usize) -> Vec<bool> {
    let (mut x0, mut x1, mut y0, mut y1) = (width, 0usize, height, 0usize);
    for y in 0..height {
        for x in 0..width {
            if stable[y * width + x] {
                x0 = x0.min(x);
                x1 = x1.max(x + 1);
                y0 = y0.min(y);
                y1 = y1.max(y + 1);
            }
        }
    }
    if x0 >= x1 || y0 >= y1 {
        return vec![false; width * height];
    }
    let pad_x = 4usize;
    let pad_y = 4usize;
    let rx0 = x0.saturating_sub(pad_x);
    let rx1 = (x1 + pad_x).min(width);
    let ry0 = y0.saturating_sub(pad_y);
    let ry1 = (y1 + pad_y).min(height);
    let mut rect = vec![false; width * height];
    // A HUD is a status strip, not a sparse selection of stable glyph pixels.
    // Fill the measured rows between the measured column extents so animated
    // digits cannot leak a game state into the world.
    for y in ry0..ry1 {
        for x in rx0..rx1 {
            rect[y * width + x] = true;
        }
    }
    rect
}

fn crosshair_mask(
    stable_hud: &[bool],
    mean: &[f32],
    deviation: &[f32],
    width: usize,
    height: usize,
) -> Vec<bool> {
    let mut mask = vec![false; width * height];
    let x0 = (width as f32 * 0.25) as usize;
    let x1 = (width as f32 * 0.75) as usize;
    let y0 = (height as f32 * 0.25) as usize;
    let y1 = (height as f32 * 0.75) as usize;
    let cx = width as f32 * 0.5;
    let cy = height as f32 * 0.5;
    let mut best: Option<(f32, usize, usize)> = None;
    for y in y0..y1 {
        for x in x0..x1 {
            let index = y * width + x;
            if stable_hud[index] || deviation[index] > 6.0 || mean[index] < 60.0 {
                continue;
            }
            let distance = (x as f32 - cx).powi(2) + (y as f32 - cy).powi(2);
            if best.is_none_or(|(best, _, _)| distance < best) {
                best = Some((distance, x, y));
            }
        }
    }
    let Some((_, bx, by)) = best else {
        return mask;
    };
    for y in by.saturating_sub(6)..=(by + 6).min(height - 1) {
        for x in bx.saturating_sub(6)..=(bx + 6).min(width - 1) {
            mask[y * width + x] = true;
        }
    }
    mask
}

fn combine(a: &[bool], b: &[bool]) -> Vec<bool> {
    a.iter().zip(b).map(|(a, b)| *a || *b).collect()
}

/// Fit a quadratic inverse-depth background to the lower image region and
/// return the compact foreground connected to the bottom edge.
fn depth_foreground(field: &DepthField, width: usize, height: usize) -> Option<Vec<bool>> {
    let start_y = (height as f32 * 0.35) as usize;
    let mut samples = Vec::new();
    let mut y = start_y;
    while y < height {
        let mut x = 0;
        while x < width {
            let d = field.at(x, y);
            if d > 0.0 {
                samples.push((x as f64 / width as f64 - 0.5, y as f64 / height as f64 - 0.5, 1.0 / d as f64));
            }
            x += 8;
        }
        y += 8;
    }
    if samples.len() < 24 {
        return None;
    }
    let basis = |sx: f64, sy: f64| [1.0, sx, sy, sx * sx, sx * sy, sy * sy];
    let mut matrix = [[0.0f64; 6]; 6];
    let mut rhs = [0.0f64; 6];
    for (sx, sy, value) in &samples {
        let row = basis(*sx, *sy);
        for a in 0..6 {
            rhs[a] += row[a] * value;
            for b in 0..6 {
                matrix[a][b] += row[a] * row[b];
            }
        }
    }
    let mut coefficients = solve6(matrix, rhs)?;
    // Iteratively reject the foreground (larger inverse depth than the floor
    // model). The model is the background; a held object is the positive tail.
    for _ in 0..8 {
        let mut residuals: Vec<f64> = samples
            .iter()
            .map(|(sx, sy, value)| {
                let row = basis(*sx, *sy);
                let predicted: f64 = (0..6).map(|k| row[k] * coefficients[k]).sum();
                value - predicted
            })
            .collect();
        residuals.sort_by(f64::total_cmp);
        let cutoff = residuals[(residuals.len() as f64 * 0.75) as usize];
        let mut next = [[0.0f64; 6]; 6];
        let mut next_rhs = [0.0f64; 6];
        let mut kept = 0usize;
        for (sx, sy, value) in &samples {
            let row = basis(*sx, *sy);
            let predicted: f64 = (0..6).map(|k| row[k] * coefficients[k]).sum();
            if value - predicted > cutoff {
                continue;
            }
            kept += 1;
            for a in 0..6 {
                next_rhs[a] += row[a] * value;
                for b in 0..6 {
                    next[a][b] += row[a] * row[b];
                }
            }
        }
        if kept < 12 {
            break;
        }
        if let Some(solved) = solve6(next, next_rhs) {
            coefficients = solved;
        } else {
            break;
        }
    }

    let mut candidate = vec![false; width * height];
    for y in start_y..height {
        for x in 0..width {
            let d = field.at(x, y);
            if d <= 0.0 {
                continue;
            }
            let sx = x as f64 / width as f64 - 0.5;
            let sy = y as f64 / height as f64 - 0.5;
            let row = basis(sx, sy);
            let predicted: f64 = (0..6).map(|k| row[k] * coefficients[k]).sum();
            if predicted <= 0.0 {
                continue;
            }
            let inverse = 1.0 / d as f64;
            if inverse > predicted * 1.35 {
                candidate[y * width + x] = true;
            }
        }
    }

    // Connected components at half resolution: a held object is compact and
    // touches the bottom edge; walls and floor gradients do not.
    let half_w = width.div_ceil(2);
    let half_h = height.div_ceil(2);
    let mut small = vec![false; half_w * half_h];
    for y in 0..height {
        for x in 0..width {
            if candidate[y * width + x] {
                small[(y / 2) * half_w + x / 2] = true;
            }
        }
    }
    let mut labels = vec![0u32; half_w * half_h];
    let mut selected = vec![false; half_w * half_h];
    let mut component = 0u32;
    let mut stack = Vec::new();
    let area_floor = (0.005 * (half_w * half_h) as f32).max(8.0);
    for sy in 0..half_h {
        for sx in 0..half_w {
            if !small[sy * half_w + sx] || labels[sy * half_w + sx] != 0 {
                continue;
            }
            component += 1;
            stack.clear();
            stack.push((sx, sy));
            labels[sy * half_w + sx] = component;
            let (mut min_x, mut max_x, mut min_y, mut max_y) = (sx, sx, sy, sy);
            let mut count = 0usize;
            while let Some((x, y)) = stack.pop() {
                count += 1;
                min_x = min_x.min(x);
                max_x = max_x.max(x);
                min_y = min_y.min(y);
                max_y = max_y.max(y);
                for (dx, dy) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
                    let nx = x as i32 + dx;
                    let ny = y as i32 + dy;
                    if nx < 0 || ny < 0 || nx >= half_w as i32 || ny >= half_h as i32 {
                        continue;
                    }
                    let index = ny as usize * half_w + nx as usize;
                    if small[index] && labels[index] == 0 {
                        labels[index] = component;
                        stack.push((nx as usize, ny as usize));
                    }
                }
            }
            if count as f32 >= area_floor && max_y * 2 >= height * 9 / 10 && min_y * 2 >= start_y {
                for y in min_y..=max_y {
                    for x in min_x..=max_x {
                        if labels[y * half_w + x] == component {
                            selected[y * half_w + x] = true;
                        }
                    }
                }
            }
        }
    }
    if !selected.iter().any(|&selected| selected) {
        return None;
    }
    let mut mask = vec![false; width * height];
    for y in 0..height {
        for x in 0..width {
            if selected[(y / 2) * half_w + x / 2] {
                mask[y * width + x] = true;
            }
        }
    }
    Some(dilate(&mask, width, height, 4))
}

fn solve6(mut matrix: [[f64; 6]; 6], mut rhs: [f64; 6]) -> Option<[f64; 6]> {
    for column in 0..6 {
        let pivot = (column..6).max_by(|&a, &b| {
            matrix[a][column].abs().total_cmp(&matrix[b][column].abs())
        })?;
        if matrix[pivot][column].abs() < 1.0e-12 {
            return None;
        }
        if pivot != column {
            matrix.swap(pivot, column);
            rhs.swap(pivot, column);
        }
        let scale = matrix[column][column];
        for value in &mut matrix[column][column..] {
            *value /= scale;
        }
        rhs[column] /= scale;
        for row in 0..6 {
            if row == column {
                continue;
            }
            let factor = matrix[row][column];
            if factor == 0.0 {
                continue;
            }
            for k in column..6 {
                matrix[row][k] -= factor * matrix[column][k];
            }
            rhs[row] -= factor * rhs[column];
        }
    }
    Some(rhs)
}

fn dilate(mask: &[bool], width: usize, height: usize, radius: usize) -> Vec<bool> {
    let mut out = vec![false; width * height];
    for y in 0..height {
        for x in 0..width {
            if !mask[y * width + x] {
                continue;
            }
            for dy in -(radius as i32)..=radius as i32 {
                let ty = y as i32 + dy;
                if ty < 0 || ty >= height as i32 {
                    continue;
                }
                for dx in -(radius as i32)..=radius as i32 {
                    let tx = x as i32 + dx;
                    if tx < 0 || tx >= width as i32 {
                        continue;
                    }
                    out[ty as usize * width + tx as usize] = true;
                }
            }
        }
    }
    out
}

/// Read a 2-D `.npy` depth field (`<f2` or `<f4`, C order).
pub fn read_depth_npy(path: &Path) -> Result<DepthField, String> {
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
    if header_start + header_len > bytes.len() {
        return Err(format!("{}: truncated npy header", path.display()));
    }
    let header = std::str::from_utf8(&bytes[header_start..header_start + header_len])
        .map_err(|error| format!("{}: header {error}", path.display()))?;
    let shape_at = header.find("'shape'").ok_or("npy shape")?;
    let open = header[shape_at..].find('(').ok_or("npy shape (")? + shape_at;
    let close = header[open..].find(')').ok_or("npy shape )")? + open;
    let dims: Vec<usize> = header[open + 1..close]
        .split(',')
        .filter_map(|value| value.trim().parse().ok())
        .collect();
    if dims.len() != 2 {
        return Err(format!("{}: depth must be 2-D", path.display()));
    }
    let (height, width) = (dims[0], dims[1]);
    let data_at = header_start + header_len;
    let count = width * height;
    let mut depth = Vec::with_capacity(count);
    if header.contains("<f2") || header.contains("f2") {
        if bytes.len() < data_at + count * 2 {
            return Err(format!("{}: truncated depth", path.display()));
        }
        for index in 0..count {
            let offset = data_at + index * 2;
            depth.push(half_to_f32(u16::from_le_bytes([bytes[offset], bytes[offset + 1]])));
        }
    } else if header.contains("<f4") || header.contains("f4") {
        if bytes.len() < data_at + count * 4 {
            return Err(format!("{}: truncated depth", path.display()));
        }
        for index in 0..count {
            let offset = data_at + index * 4;
            depth.push(f32::from_le_bytes([
                bytes[offset],
                bytes[offset + 1],
                bytes[offset + 2],
                bytes[offset + 3],
            ]));
        }
    } else {
        return Err(format!("{}: unsupported depth dtype", path.display()));
    }
    DepthField::new(width, height, depth).ok_or_else(|| format!("{}: empty depth", path.display()))
}

/// Zero masked depth samples in place. A zero sample is not evidence, so the
/// metric chain skips it rather than lifting the observer into the world.
pub fn zero_masked_depth(path: &Path, mask: &[bool], width: usize, height: usize) -> Result<(), String> {
    if mask.len() != width * height {
        return Err(format!("{}: mask size", path.display()));
    }
    let mut bytes = std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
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
    let element = if header.contains("<f2") || header.contains("f2") {
        2usize
    } else if header.contains("<f4") || header.contains("f4") {
        4usize
    } else {
        return Err(format!("{}: unsupported depth dtype", path.display()));
    };
    let data_at = header_start + header_len;
    if bytes.len() < data_at + width * height * element {
        return Err(format!("{}: truncated depth", path.display()));
    }
    for (index, &masked) in mask.iter().enumerate() {
        if !masked {
            continue;
        }
        let offset = data_at + index * element;
        for byte in &mut bytes[offset..offset + element] {
            *byte = 0;
        }
    }
    std::fs::write(path, bytes).map_err(|error| format!("{}: {error}", path.display()))
}

fn npy_layout(bytes: &[u8]) -> Result<(usize, usize, usize, usize), String> {
    if bytes.len() < 10 || &bytes[..6] != b"\x93NUMPY" {
        return Err("not npy".into());
    }
    let major = bytes[6];
    let (header_start, header_len) = if major == 1 {
        (10usize, u16::from_le_bytes([bytes[8], bytes[9]]) as usize)
    } else {
        (12usize, u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]) as usize)
    };
    let header = std::str::from_utf8(&bytes[header_start..header_start + header_len])
        .map_err(|error| format!("header {error}"))?;
    let shape_at = header.find("'shape'").ok_or("npy shape")?;
    let open = header[shape_at..].find('(').ok_or("npy shape (")? + shape_at;
    let close = header[open..].find(')').ok_or("npy shape )")? + open;
    let dims: Vec<usize> = header[open + 1..close]
        .split(',')
        .filter_map(|value| value.trim().parse().ok())
        .collect();
    if dims.len() != 2 {
        return Err("depth must be 2-D".into());
    }
    let element = if header.contains("<f2") || header.contains("f2") {
        2usize
    } else if header.contains("<f4") || header.contains("f4") {
        4usize
    } else {
        return Err("unsupported depth dtype".into());
    };
    Ok((header_start + header_len, element, dims[1], dims[0]))
}

/// Fill masked depth samples from the measured world around them.
///
/// The observer's depth is zeroed before the metric chain; after SfM the same
/// region is filled from the surrounding inverse-depth field so the renderer's
/// contact surface stays continuous behind the mask. Filled samples are
/// inference, never observed: the frame's alpha stays 0, so observed pages do
/// not use them.
pub fn fill_masked_depth(
    path: &Path,
    mask: &[bool],
    width: usize,
    height: usize,
) -> Result<(), String> {
    if mask.len() != width * height {
        return Err(format!("{}: mask size", path.display()));
    }
    let mut bytes = std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let (data_at, element, w, h) = npy_layout(&bytes).map_err(|error| format!("{}: {error}", path.display()))?;
    if w != width || h != height {
        return Err(format!("{}: depth is {w}x{h}, expected {width}x{height}", path.display()));
    }
    let count = width * height;
    if bytes.len() < data_at + count * element {
        return Err(format!("{}: truncated depth", path.display()));
    }
    let mut inverse = vec![0.0f32; count];
    for (index, value) in inverse.iter_mut().enumerate() {
        let offset = data_at + index * element;
        let d = if element == 2 {
            half_to_f32(u16::from_le_bytes([bytes[offset], bytes[offset + 1]]))
        } else {
            f32::from_le_bytes([bytes[offset], bytes[offset + 1], bytes[offset + 2], bytes[offset + 3]])
        };
        *value = if d > 0.05 && d.is_finite() { 1.0 / d } else { 0.0 };
    }
    let invalid: Vec<bool> = mask
        .iter()
        .zip(&inverse)
        .map(|(&masked, &value)| masked || value <= 0.0)
        .collect();
    fill_rows(&mut inverse, &invalid, width, height, 1);
    // A fully masked row has no horizontal boundary; fill it from the nearest
    // valid rows along its column (floor depth continues behind a status strip).
    for x in 0..width {
        let valid: Vec<usize> = (0..height)
            .filter(|&y| inverse[y * width + x] > 0.0)
            .collect();
        if valid.is_empty() {
            continue;
        }
        for y in 0..height {
            if inverse[y * width + x] > 0.0 {
                continue;
            }
            let at = valid.partition_point(|&vy| vy < y);
            let value = if at == 0 {
                inverse[valid[0] * width + x]
            } else if at == valid.len() {
                inverse[valid[valid.len() - 1] * width + x]
            } else {
                let a = valid[at - 1];
                let b = valid[at];
                let t = (y - a) as f32 / (b - a) as f32;
                inverse[a * width + x] * (1.0 - t) + inverse[b * width + x] * t
            };
            inverse[y * width + x] = value;
        }
    }
    blur_masked(&mut inverse, &invalid, width, height, 1, 2);
    for (index, value) in inverse.iter().enumerate() {
        let d = if *value > 1.0e-6 { 1.0 / *value } else { 0.0 };
        let offset = data_at + index * element;
        if element == 2 {
            let bits = f32_to_half(d);
            bytes[offset..offset + 2].copy_from_slice(&bits.to_le_bytes());
        } else {
            bytes[offset..offset + 4].copy_from_slice(&d.to_le_bytes());
        }
    }
    std::fs::write(path, bytes).map_err(|error| format!("{}: {error}", path.display()))
}

/// 2D harmonic (Laplace) fill for masked RGB regions: initializes from the
/// average of horizontal (left/right) and vertical (above/below) boundary
/// interpolation, then runs 16 Gauss-Seidel relaxation passes inside the mask.
/// This eliminates horizontal scanline streaks on bottom-edge viewmodels by
/// pulling the unoccluded floor colour smoothly downward from above.
#[allow(dead_code)]
fn fill_2d_harmonic(data: &mut [f32], mask: &[bool], width: usize, height: usize, channels: usize) {
    let mut horiz = data.to_vec();
    fill_rows(&mut horiz, mask, width, height, channels);

    let mut vert = data.to_vec();
    for x in 0..width {
        let valid: Vec<usize> = (0..height).filter(|&y| !mask[y * width + x]).collect();
        if valid.is_empty() {
            continue;
        }
        for y in 0..height {
            if !mask[y * width + x] {
                continue;
            }
            let below_at = valid.partition_point(|&vy| vy < y);
            let (top, bot) = if below_at == 0 {
                (valid[0], valid[0])
            } else if below_at == valid.len() {
                (valid[valid.len() - 1], valid[valid.len() - 1])
            } else {
                (valid[below_at - 1], valid[below_at])
            };
            let weight = if bot == top {
                0.0
            } else {
                (y - top) as f32 / (bot - top) as f32
            };
            for ch in 0..channels {
                let a = vert[(top * width + x) * channels + ch];
                let b = vert[(bot * width + x) * channels + ch];
                vert[(y * width + x) * channels + ch] = a * (1.0 - weight) + b * weight;
            }
        }
    }

    // Blend vertical (weight 0.65 — pulls floor down) and horizontal (0.35).
    for i in 0..width * height {
        if !mask[i] {
            continue;
        }
        for ch in 0..channels {
            let idx = i * channels + ch;
            data[idx] = 0.65 * vert[idx] + 0.35 * horiz[idx];
        }
    }
    blur_masked(data, mask, width, height, channels, 12);
}

fn fill_rows(data: &mut [f32], mask: &[bool], width: usize, height: usize, channels: usize) {
    for y in 0..height {
        let row = y * width;
        let valid: Vec<usize> = (0..width).filter(|&x| !mask[row + x]).collect();
        if valid.is_empty() {
            continue;
        }
        for x in 0..width {
            if !mask[row + x] {
                continue;
            }
            let right_at = valid.partition_point(|&valid_x| valid_x < x);
            let (left, right) = if right_at == 0 {
                (valid[0], valid[0])
            } else if right_at == valid.len() {
                (valid[valid.len() - 1], valid[valid.len() - 1])
            } else {
                (valid[right_at - 1], valid[right_at])
            };
            let weight = if right == left {
                0.0
            } else {
                (x - left) as f32 / (right - left) as f32
            };
            for channel in 0..channels {
                let a = data[(row + left) * channels + channel];
                let b = data[(row + right) * channels + channel];
                data[(row + x) * channels + channel] = a * (1.0 - weight) + b * weight;
            }
        }
    }
}

fn blur_masked(
    data: &mut [f32],
    mask: &[bool],
    width: usize,
    height: usize,
    channels: usize,
    passes: usize,
) {
    for _ in 0..passes {
        let previous = data.to_vec();
        for y in 0..height {
            for x in 0..width {
                if !mask[y * width + x] {
                    continue;
                }
                for channel in 0..channels {
                    let mut sum = previous[(y * width + x) * channels + channel];
                    let mut count = 1.0f32;
                    if x > 0 {
                        sum += previous[(y * width + x - 1) * channels + channel];
                        count += 1.0;
                    }
                    if x + 1 < width {
                        sum += previous[(y * width + x + 1) * channels + channel];
                        count += 1.0;
                    }
                    if y > 0 {
                        sum += previous[((y - 1) * width + x) * channels + channel];
                        count += 1.0;
                    }
                    if y + 1 < height {
                        sum += previous[((y + 1) * width + x) * channels + channel];
                        count += 1.0;
                    }
                    data[(y * width + x) * channels + channel] = sum / count;
                }
            }
        }
    }
}

fn f32_to_half(value: f32) -> u16 {
    let bits = value.to_bits();
    let sign = ((bits >> 16) & 0x8000) as u16;
    let exponent = ((bits >> 23) & 0xff) as i32 - 127 + 15;
    let mantissa = bits & 0x7f_ffff;
    if exponent <= 0 {
        sign
    } else if exponent >= 31 {
        sign | 0x7c00
    } else {
        sign | ((exponent as u16) << 10) | ((mantissa >> 13) as u16)
    }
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

/// Mask the observer pixels of a frame: alpha 0 for observed-page provenance,
/// measured RGB kept intact. The original filename is preserved; the file is
/// written as RGBA PNG (format is explicit, extension is only a label), so
/// observed views can carry the mask without renaming evidence. Filling the
/// masked RGB harmonically smeared HUD/viewmodel and actor masks into every
/// observed-pose render; depth continuity is filled separately.
pub fn mask_frame_file(path: &Path, mask: &[bool], width: usize, height: usize) -> Result<(), String> {
    if mask.len() != width * height {
        return Err(format!("{}: mask size", path.display()));
    }
    let bytes = std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let image = image::load_from_memory(&bytes)
        .map_err(|error| format!("{}: {error}", path.display()))?;
    if image.width() as usize != width || image.height() as usize != height {
        return Err(format!("{}: frame size", path.display()));
    }
    // Alpha is the evidence gate: masked pixels are not observed world.
    // Keep their measured RGB intact in the observed frame; harmonic filling
    // here blurred the HUD/viewmodel and actor false positives into every
    // direct observed-pose blit. Depth continuity is filled separately.
    let mut rgba = image.to_rgba8();
    for (index, &masked) in mask.iter().enumerate() {
        if masked {
            let x = (index % width) as u32;
            let y = (index / width) as u32;
            rgba.get_pixel_mut(x, y)[3] = 0;
        }
    }
    rgba.save_with_format(path, image::ImageFormat::Png)
        .map_err(|error| format!("{}: {error}", path.display()))
}

/// Load a per-frame actor mask PNG (black = actor, white = world), resized to
/// the analysis dimensions if needed.
pub fn read_bool_mask(path: &Path, width: usize, height: usize) -> Result<Vec<bool>, String> {
    let image = image::open(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let gray = image.to_luma8();
    let mut out = Vec::with_capacity(width * height);
    for y in 0..height {
        let sy = (y * gray.height() as usize / height).min(gray.height() as usize - 1);
        for x in 0..width {
            let sx = (x * gray.width() as usize / width).min(gray.width() as usize - 1);
            out.push(gray.get_pixel(sx as u32, sy as u32)[0] < 128);
        }
    }
    Ok(out)
}

/// Save a mask as an 8-bit PNG (black = observer, white = world).
pub fn write_mask_png(path: &Path, mask: &[bool], width: usize, height: usize) -> Result<(), String> {
    let pixels: Vec<u8> = mask.iter().map(|&masked| if masked { 0 } else { 255 }).collect();
    let image = image::GrayImage::from_raw(width as u32, height as u32, pixels)
        .ok_or_else(|| format!("{}: mask buffer", path.display()))?;
    image.save(path).map_err(|error| format!("{}: {error}", path.display()))
}

/// Save an RGBA crop of the observer's own appearance for the renderer.
pub fn write_overlay_png(
    path: &Path,
    frame: &RgbImage,
    mask: &[bool],
    width: usize,
    height: usize,
) -> Result<(), String> {
    if mask.len() != width * height || frame.width() as usize != width || frame.height() as usize != height {
        return Err(format!("{}: overlay size", path.display()));
    }
    let mut rgba = RgbaImage::new(width as u32, height as u32);
    for y in 0..height {
        for x in 0..width {
            let index = y * width + x;
            if !mask[index] {
                continue;
            }
            let pixel = frame.get_pixel(x as u32, y as u32);
            rgba.put_pixel(x as u32, y as u32, image::Rgba([pixel[0], pixel[1], pixel[2], 255]));
        }
    }
    rgba.save(path).map_err(|error| format!("{}: {error}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgb;

    fn frame(width: u32, height: u32, top: u8, bottom: u8) -> RgbImage {
        let mut image = RgbImage::new(width, height);
        for y in 0..height {
            for x in 0..width {
                let value = if y + 4 >= height { top } else { bottom };
                image.put_pixel(x, y, Rgb([value, value, value]));
            }
        }
        image
    }

    #[test]
    fn screen_stable_hud_is_masked_and_world_is_not() {
        let frames: Vec<RgbImage> = (0..12)
            .map(|index| {
                let mut image = frame(64, 48, 40, 40);
                // The world changes each frame (including the bottom band,
                // like a pan over a floor); the HUD glyphs do not.
                for y in 0..48 {
                    for x in 0..64 {
                        let value = ((x + index * 3 + y) % 80) as u8;
                        image.put_pixel(x, y, Rgb([value, value / 2, 0]));
                    }
                }
                for y in 43..48 {
                    for x in 4..12 {
                        image.put_pixel(x, y, Rgb([220, 220, 220]));
                    }
                }
                image
            })
            .collect();
        let masks = observer_masks(&frames, &[]).expect("mask");
        let hud_y = 45usize;
        let hud_x = 6usize;
        assert!(masks.frames[0][hud_y * 64 + hud_x], "the status glyphs are observer");
        assert!(!masks.frames[0][46 * 64 + 40], "static floor is world, not HUD");
        assert!(!masks.frames[0][10 * 64 + 32], "moving world is not masked");
    }

    #[test]
    fn depth_foreground_weapon_is_masked() {
        // A flat floor plus a near compact object touching the bottom edge.
        let mut image = RgbImage::new(64, 48);
        for y in 0..48 {
            for x in 0..64 {
                image.put_pixel(x, y, Rgb([50 + x as u8, 50, 50]));
            }
        }
        let mut depth = vec![5.0f32; 64 * 48];
        for y in 30..48 {
            for x in 34..60 {
                depth[y * 64 + x] = 1.2;
            }
        }
        let field = DepthField::new(64, 48, depth).unwrap();
        let masks = observer_masks(&[image], &[Some(field)]).expect("mask");
        assert!(masks.frames[0][40 * 64 + 48], "the near weapon is observer");
        assert!(!masks.frames[0][10 * 64 + 10], "the floor is world");
    }

    #[test]
    fn fully_masked_row_fills_depth_vertically() {
        let dir = std::env::temp_dir().join(format!("rheo_observer_row_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("depth.npy");
        let depth = DepthField::new(2, 3, vec![1.0, 1.0, 2.0, 2.0, 0.0, 0.0]).unwrap();
        let header = "{'descr': '<f4', 'fortran_order': False, 'shape': (3, 2), }";
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"\x93NUMPY\x01\x00");
        bytes.extend_from_slice(&(header.len() as u16).to_le_bytes());
        bytes.extend_from_slice(header.as_bytes());
        for value in &depth.depth {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        std::fs::write(&path, &bytes).unwrap();
        fill_masked_depth(&path, &[false, false, false, false, true, true], 2, 3).unwrap();
        let read = read_depth_npy(&path).unwrap();
        assert!((read.depth[4] - 2.0).abs() < 1.0e-3);
        assert!((read.depth[5] - 2.0).abs() < 1.0e-3);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn npy_depth_round_trip_zeros_only_masked_samples() {
        let dir = std::env::temp_dir().join(format!("rheo_observer_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("depth.npy");
        let depth = DepthField::new(2, 2, vec![1.0, 2.0, 3.0, 4.0]).unwrap();
        // Write a minimal float32 npy through the public reader contract.
        let header = "{'descr': '<f4', 'fortran_order': False, 'shape': (2, 2), }";
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"\x93NUMPY\x01\x00");
        bytes.extend_from_slice(&(header.len() as u16).to_le_bytes());
        bytes.extend_from_slice(header.as_bytes());
        for value in &depth.depth {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        std::fs::write(&path, &bytes).unwrap();
        let read = read_depth_npy(&path).unwrap();
        assert_eq!(read.depth, vec![1.0, 2.0, 3.0, 4.0]);
        zero_masked_depth(&path, &[false, true, false, false], 2, 2).unwrap();
        let read = read_depth_npy(&path).unwrap();
        assert_eq!(read.depth, vec![1.0, 0.0, 3.0, 4.0]);
        // Filling interpolates the masked inverse depth from the row; the
        // observed samples stay exactly as measured.
        fill_masked_depth(&path, &[false, true, false, false], 2, 2).unwrap();
        let read = read_depth_npy(&path).unwrap();
        assert!((read.depth[0] - 1.0).abs() < 1.0e-3);
        assert!((read.depth[1] - 1.5).abs() < 1.0e-3);
        assert!((read.depth[2] - 3.0).abs() < 1.0e-3);
        assert!((read.depth[3] - 4.0).abs() < 1.0e-3);
        std::fs::remove_dir_all(&dir).ok();
    }
}
