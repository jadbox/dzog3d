//! Target image and the one comparison metric: RGB, edge, and chroma.
//!
//! The image is evidence, not a texture. The metric is deliberately small and
//! inspectable; a differentiable renderer is a later refinement, not a
//! requirement.

use image::imageops::FilterType;
use rheo_algebra::oriented::{OrientedStats, ReliefClass, oriented_stats};

/// One oriented region proposed by the analyzer. It carries the relation the
/// grammar binds (class, ridge, pitch), not a hand-named mask.
#[derive(Clone, Debug)]
pub struct RegionProposal {
    /// Pixel bounds `[x0, y0, x1, y1]`.
    pub bbox: [usize; 4],
    pub class: ReliefClass,
    pub ridge_angle: f32,
    pub pitch_px: f32,
    pub coherence: f32,
    pub fine_ratio: f32,
    pub duty: f32,
    pub tiles: usize,
}

/// Overlapping-tile oriented region proposals. The fixed rectangles are a
/// diagnostic convenience; this is the general decomposition the grammar can
/// bind. Tiles vote by ridge angle and class, then adjacent same-vote tiles
/// merge into one region.
pub fn propose_regions(rgba: &[u8], width: u32, height: u32) -> Vec<RegionProposal> {
    let width = width as usize;
    let height = height as usize;
    if rgba.len() != width * height * 4 || width < 32 || height < 32 {
        return Vec::new();
    }
    let mut gray = Vec::with_capacity(width * height);
    for pixel in rgba.chunks_exact(4) {
        gray.push(
            (0.2126 * pixel[0] as f32 + 0.7152 * pixel[1] as f32 + 0.0722 * pixel[2] as f32)
                / 255.0,
        );
    }
    let cols = 8usize;
    let rows = 6usize;
    let mut tiles = Vec::new();
    for row in 0..rows {
        for col in 0..cols {
            let x0 = width * col / cols;
            let x1 = width * (col + 1) / cols;
            let y0 = height * row / rows;
            let y1 = height * (row + 1) / rows;
            let mut mask = vec![false; width * height];
            for y in y0..y1 {
                for x in x0..x1 {
                    mask[y * width + x] = true;
                }
            }
            let Some(stats) = oriented_stats(&gray, width, height, &mask) else {
                continue;
            };
            if stats.samples < 64 || stats.energy < 2.0e-4 || stats.coherence < 0.25 {
                continue;
            }
            tiles.push((row, col, x0, y0, x1, y1, stats));
        }
    }
    // Vote bins: 15° ridge angle, plus the relief class.
    let bin = |angle: f32| -> i32 { (angle / (std::f32::consts::PI / 12.0)).round() as i32 };
    let mut clusters: Vec<((ReliefClass, i32), Vec<usize>)> = Vec::new();
    for (index, tile) in tiles.iter().enumerate() {
        let key = (tile.6.relief_class(), bin(tile.6.ridge_angle));
        if let Some((_, members)) = clusters.iter_mut().find(|(k, _)| *k == key) {
            members.push(index);
        } else {
            clusters.push((key, vec![index]));
        }
    }
    let mut proposals = Vec::new();
    for ((class, _), members) in clusters {
        let mut remaining: Vec<usize> = members;
        while let Some(seed) = remaining.pop() {
            let mut component = vec![seed];
            let mut cursor = 0;
            while cursor < component.len() {
                let current = component[cursor];
                let (r0, c0, ..) = (tiles[current].0, tiles[current].1);
                let mut next = 0;
                while next < remaining.len() {
                    let (r1, c1, ..) = (tiles[remaining[next]].0, tiles[remaining[next]].1);
                    if r0.abs_diff(r1) <= 1 && c0.abs_diff(c1) <= 1 {
                        component.push(remaining.swap_remove(next));
                    } else {
                        next += 1;
                    }
                }
                cursor += 1;
            }
            if component.len() < 2 {
                continue;
            }
            let mut bbox = [usize::MAX, usize::MAX, 0usize, 0usize];
            let mut best = component[0];
            for index in &component {
                let tile = &tiles[*index];
                bbox[0] = bbox[0].min(tile.2);
                bbox[1] = bbox[1].min(tile.3);
                bbox[2] = bbox[2].max(tile.4);
                bbox[3] = bbox[3].max(tile.5);
                if tile.6.coherence * tile.6.energy > tiles[best].6.coherence * tiles[best].6.energy
                {
                    best = *index;
                }
            }
            let stats = tiles[best].6;
            proposals.push(RegionProposal {
                bbox,
                class,
                ridge_angle: stats.ridge_angle,
                pitch_px: stats.pitch_px,
                coherence: stats.coherence,
                fine_ratio: stats.fine_ratio,
                duty: stats.duty,
                tiles: component.len(),
            });
        }
    }
    proposals.sort_by(|a, b| b.tiles.cmp(&a.tiles));
    proposals
}

pub const GRID_W: u32 = 96;
pub const GRID_H: u32 = 54;

#[derive(Clone, Debug)]
pub struct Target {
    rgb: Vec<[f32; 3]>,
    edge: Vec<f32>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Score {
    pub rgb: f64,
    pub edge: f64,
    pub chroma: f64,
    pub total: f64,
}

impl Target {
    /// Crop a source image to 16:9, then resample to the comparison grid.
    pub fn load(path: &str) -> Result<Self, String> {
        let image = image::open(path).map_err(|error| format!("target: {error}"))?;
        let rgba = image.to_rgba8();
        let (width, height) = rgba.dimensions();
        let target_aspect = 16.0 / 9.0;
        let source_aspect = width as f32 / height as f32;
        let (crop_w, crop_h) = if source_aspect > target_aspect {
            ((height as f32 * target_aspect) as u32, height)
        } else {
            (width, (width as f32 / target_aspect) as u32)
        };
        let x = (width - crop_w) / 2;
        let y = (height - crop_h) / 2;
        let cropped = image::imageops::crop_imm(&rgba, x, y, crop_w, crop_h).to_image();
        let resized = image::imageops::resize(&cropped, GRID_W, GRID_H, FilterType::Triangle);
        Ok(Self::from_grid(resized.as_raw()))
    }

    pub fn from_rgba(rgba: &[u8], width: u32, height: u32) -> Self {
        let source = image::RgbaImage::from_raw(width, height, rgba.to_vec())
            .expect("rgba buffer matches its dimensions");
        let resized = image::imageops::resize(&source, GRID_W, GRID_H, FilterType::Triangle);
        Self::from_grid(resized.as_raw())
    }

    fn from_grid(rgba: &[u8]) -> Self {
        let mut rgb = Vec::with_capacity((GRID_W * GRID_H) as usize);
        for pixel in rgba.chunks_exact(4) {
            rgb.push([
                pixel[0] as f32 / 255.0,
                pixel[1] as f32 / 255.0,
                pixel[2] as f32 / 255.0,
            ]);
        }
        let edge = sobel(&rgb);
        Self { rgb, edge }
    }

    /// Compare one rendered frame against the target grid.
    pub fn score(&self, rgba: &[u8], width: u32, height: u32) -> Score {
        let candidate = Self::from_rgba(rgba, width, height);
        let mut rgb = 0.0f64;
        let mut chroma = 0.0f64;
        for (a, b) in self.rgb.iter().zip(&candidate.rgb) {
            for channel in 0..3 {
                rgb += (a[channel] - b[channel]).abs() as f64;
            }
            chroma += ((a[0] - a[1]) - (b[0] - b[1])).abs() as f64;
            chroma += ((a[1] - a[2]) - (b[1] - b[2])).abs() as f64;
        }
        let count = self.rgb.len().max(1) as f64;
        let rgb = rgb / (count * 3.0);
        let chroma = chroma / (count * 2.0);
        let mut edge = 0.0f64;
        for (a, b) in self.edge.iter().zip(&candidate.edge) {
            edge += (a - b).abs() as f64;
        }
        let edge = edge / count;
        Score {
            rgb,
            edge,
            chroma,
            total: rgb + 0.7 * edge + 0.3 * chroma,
        }
    }
}

/// One surface's oriented evidence, with the local image calibration.
#[derive(Clone, Copy, Debug)]
pub struct SurfaceProbe {
    pub name: &'static str,
    pub stats: OrientedStats,
    pub pixels_per_metre: f32,
    pub pitch_m: f32,
}

impl SurfaceProbe {
    /// A glossy sheet: fine relief on sparse structure. The ceiling grammar
    /// binds the fine form, not a panel train, for this class.
    pub fn is_sheen(&self) -> bool {
        self.stats.relief_class() == rheo_algebra::oriented::ReliefClass::Sheen
    }
}

/// Metres per vertical image pixel for a horizontal plane. `plane_height` is
/// the plane's world height (room height for the ceiling, zero for the floor).
/// The projection is the one-point model the camera proposal already uses:
/// vertical fov, no roll.
fn horizontal_metres_per_pixel(
    row: f32,
    height: f32,
    camera_height: f32,
    camera_pitch: f32,
    fov_deg: f32,
    plane_height: f32,
) -> f32 {
    let focal = (height * 0.5) / (fov_deg.to_radians() * 0.5).tan();
    let u = (height * 0.5 - row) / focal;
    let elevation = camera_pitch + u.atan();
    let rise = plane_height - camera_height;
    if rise.abs() < 0.05 {
        return 0.0;
    }
    // The ray must actually meet the plane in front of the camera.
    if (rise > 0.0 && elevation <= 0.02) || (rise < 0.0 && elevation >= -0.02) {
        return 0.0;
    }
    let sin = elevation.sin();
    if sin.abs() < 1.0e-4 {
        return 0.0;
    }
    rise.abs() / (sin * sin) / (focal * (1.0 + u * u))
}

/// Probe the photograph's wall/floor/ceiling masks. The structure tensor is
/// Clifford-valued (scalar energy plus a bivector orientation); the pitch is a
/// projected autocorrelation in pixels, then calibrated by the visible surface
/// height. This is a proposal, not a fitted parameter.
pub fn surface_probes(
    rgba: &[u8],
    width: u32,
    height: u32,
    room_height: f32,
    camera_height: f32,
    camera_pitch: f32,
    fov_deg: f32,
) -> Vec<SurfaceProbe> {
    let width = width as usize;
    let height = height as usize;
    if rgba.len() != width * height * 4 || width < 8 || height < 8 {
        return Vec::new();
    }
    let mut gray = Vec::with_capacity(width * height);
    for pixel in rgba.chunks_exact(4) {
        gray.push(
            (0.2126 * pixel[0] as f32 + 0.7152 * pixel[1] as f32 + 0.0722 * pixel[2] as f32)
                / 255.0,
        );
    }
    let regions = [
        ("right wall", 0.64f32, 0.28f32, 0.97f32, 0.82f32),
        ("left wall", 0.00f32, 0.30f32, 0.30f32, 0.85f32),
        ("floor", 0.12f32, 0.62f32, 0.70f32, 0.94f32),
        ("ceiling", 0.12f32, 0.02f32, 0.85f32, 0.24f32),
    ];
    let mut probes = Vec::new();
    for (name, x0, y0, x1, y1) in regions {
        let px0 = (x0 * width as f32) as usize;
        let px1 = (x1 * width as f32).min(width as f32) as usize;
        let py0 = (y0 * height as f32) as usize;
        let py1 = (y1 * height as f32).min(height as f32) as usize;
        if px1 <= px0 + 2 || py1 <= py0 + 2 {
            continue;
        }
        let mut mask = vec![false; width * height];
        for y in py0..py1 {
            for x in px0..px1 {
                mask[y * width + x] = true;
            }
        }
        // A rectangular band can mix a surface with windows, sky, or a grille.
        // Keep the coherent tiles: the probe reports the surface's own relief,
        // not the average of everything the rectangle happens to cover.
        let cols = 4usize;
        let rows = 3usize;
        let mut tiles = Vec::new();
        let mut tiles_mask = Vec::new();
        for row in 0..rows {
            for col in 0..cols {
                let tx0 = px0 + (px1 - px0) * col / cols;
                let tx1 = px0 + (px1 - px0) * (col + 1) / cols;
                let ty0 = py0 + (py1 - py0) * row / rows;
                let ty1 = py0 + (py1 - py0) * (row + 1) / rows;
                let mut tile_mask = vec![false; width * height];
                for y in ty0..ty1 {
                    for x in tx0..tx1 {
                        tile_mask[y * width + x] = true;
                    }
                }
                let coherence = oriented_stats(&gray, width, height, &tile_mask)
                    .map(|stats| stats.coherence)
                    .unwrap_or(0.0);
                tiles.push(coherence);
                tiles_mask.push(tile_mask);
            }
        }
        let best_tile = tiles.iter().copied().fold(0.0f32, f32::max);
        if best_tile > 0.30 {
            let threshold = (best_tile * 0.55).max(0.30);
            let mut coherent = vec![false; width * height];
            let mut kept = 0usize;
            for (tile, tile_mask) in tiles.iter().zip(&tiles_mask) {
                if *tile >= threshold {
                    for (index, value) in tile_mask.iter().enumerate() {
                        coherent[index] |= *value;
                    }
                    kept += 1;
                }
            }
            if kept > 0 {
                mask = coherent;
            }
        }
        let Some(stats) = oriented_stats(&gray, width, height, &mask) else {
            continue;
        };
        // The wall mask's vertical pixel span is the visible room height; the
        // ceiling/floor use the horizon and the camera height.
        let pixels_per_metre = (py1 - py0) as f32 / room_height.max(0.5);
        let pitch_m = if stats.pitch_px <= 0.0 {
            0.0
        } else if name.ends_with("wall") {
            stats.pitch_px / pixels_per_metre
        } else {
            let plane_height = if name == "ceiling" { room_height } else { 0.0 };
            let row = 0.5 * (py0 + py1) as f32;
            let scale = horizontal_metres_per_pixel(
                row,
                height as f32,
                camera_height,
                camera_pitch,
                fov_deg,
                plane_height,
            );
            let pitch = stats.pitch_px * scale;
            if (0.02..=2.5).contains(&pitch) {
                pitch
            } else {
                0.0
            }
        };
        probes.push(SurfaceProbe {
            name,
            stats,
            pixels_per_metre,
            pitch_m,
        });
    }
    probes
}

/// The red sign proposal: find saturated-red pixels on the right of the
/// image, project them onto the right wall plane, and return the corridor
/// segment they occupy plus their mean colour. This is the image proposing a
/// generator node before any fitting.
pub fn red_segment(
    target: &Target,
    seed: &crate::seed::CorridorSeed,
) -> Option<(f32, f32, [f32; 3], f32)> {
    if target.rgb.len() != (GRID_W * GRID_H) as usize {
        return None;
    }
    let aspect = GRID_W as f32 / GRID_H as f32;
    let tan = (70.0f32.to_radians() * 0.5).tan();
    let (sy, cy) = seed.camera_yaw.sin_cos();
    let (sp, cp) = 0.015f32.sin_cos();
    let forward = [sy * cp, sp, cy * cp];
    let right = [cy, 0.0, -sy];
    let up = [
        forward[1] * right[2] - forward[2] * right[1],
        forward[2] * right[0] - forward[0] * right[2],
        forward[0] * right[1] - forward[1] * right[0],
    ];
    let camera = [seed.camera_x, seed.camera_height, 0.2];
    let wall = seed.width * 0.5;
    // Which wall owns the red region is observed, not assumed.
    let mut left_hits = 0usize;
    let mut right_hits = 0usize;
    for y in 0..GRID_H {
        for x in 0..GRID_W {
            let pixel = target.rgb[(y * GRID_W + x) as usize];
            if pixel[0] < 0.28 || pixel[0] < pixel[1] * 1.35 || pixel[0] < pixel[2] * 1.35 {
                continue;
            }
            if x * 2 < GRID_W {
                left_hits += 1;
            } else {
                right_hits += 1;
            }
        }
    }
    if left_hits + right_hits < 12 {
        return None;
    }
    let side = if left_hits as f32 > right_hits as f32 * 1.05 {
        -1.0
    } else {
        1.0
    };
    let wall_distance = side * wall - camera[0];
    if wall_distance.abs() <= 0.05 {
        return None;
    }
    let mut zs = Vec::new();
    let mut reds: Vec<(f32, [f32; 3])> = Vec::new();
    for y in 0..GRID_H {
        for x in 0..GRID_W {
            let u = (x as f32 + 0.5) / GRID_W as f32;
            let on_side = if side > 0.0 { u >= 0.45 } else { u <= 0.55 };
            if !on_side {
                continue;
            }
            let pixel = target.rgb[(y * GRID_W + x) as usize];
            if pixel[0] < 0.28 || pixel[0] < pixel[1] * 1.35 || pixel[0] < pixel[2] * 1.35 {
                continue;
            }
            let ndc_x = u * 2.0 - 1.0;
            let ndc_y = 1.0 - 2.0 * (y as f32 + 0.5) / GRID_H as f32;
            let dir = [
                forward[0] + right[0] * ndc_x * tan * aspect + up[0] * ndc_y * tan,
                forward[1] + right[1] * ndc_x * tan * aspect + up[1] * ndc_y * tan,
                forward[2] + right[2] * ndc_x * tan * aspect + up[2] * ndc_y * tan,
            ];
            if dir[0].abs() < 1.0e-4 {
                continue;
            }
            let t = wall_distance / dir[0];
            if t <= 0.0 {
                continue;
            }
            let z = camera[2] + dir[2] * t;
            if !(0.0..=seed.length).contains(&z) {
                continue;
            }
            zs.push(z);
            let redness = pixel[0] - 0.5 * (pixel[1] + pixel[2]);
            reds.push((redness, pixel));
        }
    }
    if zs.len() < 12 {
        return None;
    }
    // The sign's own enamel, not the gray frame/reflections around it: keep the
    // most saturated quartile before averaging the colour.
    reds.sort_by(|a, b| b.0.total_cmp(&a.0));
    let keep = (reds.len() / 4).max(1);
    let mut color = [0.0f32; 3];
    for (_, pixel) in &reds[..keep] {
        for channel in 0..3 {
            color[channel] += pixel[channel];
        }
    }
    let color = [
        (color[0] / keep as f32).min(0.8),
        (color[1] / keep as f32).min(0.25),
        (color[2] / keep as f32).min(0.25),
    ];
    zs.sort_by(f32::total_cmp);
    let lo = zs[((zs.len() as f32 * 0.05) as usize).min(zs.len() - 1)];
    let hi = zs[((zs.len() as f32 * 0.95) as usize).min(zs.len() - 1)];
    let start = lo.max(0.0);
    let length = (hi - start).max(1.0).min(seed.length - start);
    Some((start, length, color, side))
}

fn sobel(rgb: &[[f32; 3]]) -> Vec<f32> {
    let luma: Vec<f32> = rgb
        .iter()
        .map(|p| 0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2])
        .collect();
    let mut edges = vec![0.0f32; luma.len()];
    for y in 1..GRID_H as usize - 1 {
        for x in 1..GRID_W as usize - 1 {
            let at = |dx: isize, dy: isize| {
                let xx = (x as isize + dx) as usize;
                let yy = (y as isize + dy) as usize;
                luma[yy * GRID_W as usize + xx]
            };
            let gx = (at(1, -1) + 2.0 * at(1, 0) + at(1, 1))
                - (at(-1, -1) + 2.0 * at(-1, 0) + at(-1, 1));
            let gy = (at(-1, 1) + 2.0 * at(0, 1) + at(1, 1))
                - (at(-1, -1) + 2.0 * at(0, -1) + at(1, -1));
            edges[y * GRID_W as usize + x] = (gx.abs() + gy.abs()) / 4.0;
        }
    }
    edges
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plane_depth(
        row: f32,
        height: f32,
        camera_height: f32,
        camera_pitch: f32,
        fov_deg: f32,
        plane_height: f32,
    ) -> f32 {
        let focal = (height * 0.5) / (fov_deg.to_radians() * 0.5).tan();
        let u = (height * 0.5 - row) / focal;
        let elevation = camera_pitch + u.atan();
        (plane_height - camera_height).abs() / elevation.tan().abs()
    }

    #[test]
    fn horizontal_scale_matches_the_depth_derivative() {
        let params = (540.0f32, 1.17f32, -0.045f32, 70.0f32, 2.6f32);
        for row in [40.0f32, 120.0, 200.0] {
            let analytic =
                horizontal_metres_per_pixel(row, params.0, params.1, params.2, params.3, params.4);
            let near = plane_depth(row - 0.5, params.0, params.1, params.2, params.3, params.4);
            let far = plane_depth(row + 0.5, params.0, params.1, params.2, params.3, params.4);
            let numeric = (far - near).abs();
            assert!(
                (analytic - numeric).abs() < analytic * 0.02,
                "row {row}: analytic {analytic} numeric {numeric}"
            );
        }
    }

    #[test]
    fn region_proposals_separate_horizontal_and_vertical_seams() {
        let width = 192usize;
        let height = 128usize;
        let mut rgba = vec![0u8; width * height * 4];
        for y in 0..height {
            for x in 0..width {
                let value = if y < height / 2 {
                    if y % 12 < 2 { 230 } else { 30 }
                } else if x % 12 < 2 {
                    230
                } else {
                    30
                };
                let at = (y * width + x) * 4;
                rgba[at] = value;
                rgba[at + 1] = value;
                rgba[at + 2] = value;
                rgba[at + 3] = 255;
            }
        }
        let regions = propose_regions(&rgba, width as u32, height as u32);
        assert!(regions.len() >= 2, "regions {}", regions.len());
        let top = regions
            .iter()
            .find(|region| region.bbox[1] < 64 && region.bbox[3] <= 70);
        let bottom = regions
            .iter()
            .find(|region| region.bbox[1] >= 58 && region.bbox[3] > 70);
        let top = top.expect("top region");
        let bottom = bottom.expect("bottom region");
        let difference = (top.ridge_angle - bottom.ridge_angle).abs();
        assert!(difference > 0.6, "ridge difference {difference}");
    }

    #[test]
    fn identical_images_score_zero() {
        let pixels = vec![128u8; 8 * 8 * 4];
        let target = Target::from_rgba(&pixels, 8, 8);
        let score = target.score(&pixels, 8, 8);
        assert!(score.total < 1.0e-6);
    }

    #[test]
    fn a_colour_shift_costs_more() {
        let black = vec![0u8; 8 * 8 * 4];
        let mut red = vec![0u8; 8 * 8 * 4];
        for pixel in red.chunks_exact_mut(4) {
            pixel[0] = 200;
        }
        let target = Target::from_rgba(&black, 8, 8);
        let same = target.score(&black, 8, 8);
        let shifted = target.score(&red, 8, 8);
        assert!(shifted.total > same.total);
    }
}
