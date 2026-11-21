//! Bounded residual pursuit: add one section where the current projection is
//! most wrong, and keep it only when the score improves without moving the
//! held-out band. The section is a thin patch on the first authored panel the
//! camera ray meets: observed colour, inferred depth, real occlusion.

use rheo_dzog_render::room::{Panel, RoomCamera, RoomScene};

use crate::corridor::{build, build_with_patches};
use crate::section::Patch;
use crate::image::Target;
use crate::render::Oracle;
use crate::seed::CorridorSeed;

const COLS: usize = 12;
const ROWS: usize = 7;
const MAX_SECTIONS: usize = 24;

#[derive(Clone, Debug)]
pub struct PursuitReport {
    pub initial_total: f64,
    pub final_total: f64,
    pub holdout_before: f64,
    pub holdout_after: f64,
    pub accepted: usize,
    pub attempted: usize,
    /// (cell, total, holdout) after each acceptance.
    pub history: Vec<(usize, f64, f64)>,
    pub patches: Vec<Patch>,
}

pub fn pursue(
    oracle: &mut Oracle,
    target: &Target,
    target_rgba: &[u8],
    width: u32,
    height: u32,
    seed: &CorridorSeed,
    max_sections: usize,
) -> Result<PursuitReport, String> {
    let max_sections = max_sections.min(MAX_SECTIONS).max(1);
    let base_scene = build(seed);
    let base_pixels = oracle.render_scene(&base_scene, width, height)?;
    let initial_total = target.score(&base_pixels, width, height).total;
    let holdout_before = band_error(
        &base_pixels,
        target_rgba,
        width,
        height,
        true,
    );
    let mut pixels = base_pixels;
    let mut total = initial_total;
    let mut holdout = holdout_before;
    let mut patches: Vec<Patch> = Vec::new();
    let mut attempted = vec![false; COLS * ROWS];
    let mut history = Vec::new();

    loop {
        if patches.len() >= max_sections {
            break;
        }
        let residual = cell_error(&pixels, target_rgba, width, height, false);
        let Some((cell, _)) = residual
            .iter()
            .enumerate()
            .filter(|(cell, value)| !attempted[*cell] && value.is_finite())
            .max_by(|a, b| a.1.total_cmp(b.1))
        else {
            break;
        };
        attempted[cell] = true;
        let Some(proposal) = propose(&base_scene, cell, target_rgba, width, height) else {
            continue;
        };
        let mut trial = patches.clone();
        trial.extend(proposal);
        let trial_scene = build_with_patches(seed, &trial);
        let trial_pixels = oracle.render_scene(&trial_scene, width, height)?;
        let trial_total = target.score(&trial_pixels, width, height).total;
        let trial_holdout = band_error(&trial_pixels, target_rgba, width, height, true);
        if trial_total < total - 1.0e-6 && trial_holdout <= holdout + 1.0e-6 {
            patches = trial;
            pixels = trial_pixels;
            total = trial_total;
            holdout = trial_holdout;
            history.push((cell, total, holdout));
        }
    }

    Ok(PursuitReport {
        initial_total,
        final_total: total,
        holdout_before,
        holdout_after: holdout,
        accepted: patches.len(),
        attempted: attempted.iter().filter(|value| **value).count(),
        history,
        patches,
    })
}

/// Mean absolute RGB error per cell. The held-out band uses every fourth
/// column, so a proposal can never be accepted by painting its own test set.
fn cell_error(
    pixels: &[u8],
    target: &[u8],
    width: u32,
    height: u32,
    holdout: bool,
) -> Vec<f64> {
    let mut errors = vec![0.0f64; COLS * ROWS];
    let mut counts = vec![0u32; COLS * ROWS];
    let w = width as usize;
    for y in 0..height as usize {
        let row = y * ROWS / height as usize;
        for x in 0..width as usize {
            let col = x * COLS / width as usize;
            if (col % 4 == 3) != holdout {
                continue;
            }
            let cell = row * COLS + col;
            let at = (y * w + x) * 4;
            let mut difference = 0.0f32;
            for channel in 0..3 {
                difference += (pixels[at + channel] as f32 - target[at + channel] as f32).abs();
            }
            errors[cell] += difference as f64 / (3.0 * 255.0);
            counts[cell] += 1;
        }
    }
    for (error, count) in errors.iter_mut().zip(counts) {
        if count > 0 {
            *error /= count as f64;
        } else {
            *error = f64::NAN;
        }
    }
    errors
}

fn band_error(
    pixels: &[u8],
    target: &[u8],
    width: u32,
    height: u32,
    holdout: bool,
) -> f64 {
    let errors = cell_error(pixels, target, width, height, holdout);
    let mut sum = 0.0;
    let mut count = 0;
    for value in errors {
        if value.is_finite() {
            sum += value;
            count += 1;
        }
    }
    if count == 0 { 0.0 } else { sum / count as f64 }
}

fn propose(
    scene: &RoomScene,
    cell: usize,
    target: &[u8],
    width: u32,
    height: u32,
) -> Option<Vec<Patch>> {
    let col = cell % COLS;
    let row = cell / COLS;
    let x0 = width as usize * col / COLS;
    let x1 = width as usize * (col + 1) / COLS;
    let y0 = height as usize * row / ROWS;
    let y1 = height as usize * (row + 1) / ROWS;
    let mut color = [0.0f32; 3];
    let mut count = 0u32;
    let mut gradient = [0.0f32; 2];
    for y in y0..y1 {
        for x in x0..x1 {
            let at = (y * width as usize + x) * 4;
            for channel in 0..3 {
                color[channel] += target[at + channel] as f32 / 255.0;
            }
            count += 1;
            let left = ((y * width as usize + x.saturating_sub(1)) * 4) as usize;
            let right = ((y * width as usize + (x + 1).min(width as usize - 1)) * 4) as usize;
            let up = (((y.saturating_sub(1)) * width as usize + x) * 4) as usize;
            let down = (((y + 1).min(height as usize - 1)) * width as usize + x) * 4;
            let luma = |at: usize| {
                0.2126 * target[at] as f32 + 0.7152 * target[at + 1] as f32 + 0.0722 * target[at + 2] as f32
            };
            gradient[0] += luma(right) - luma(left);
            gradient[1] += luma(down) - luma(up);
        }
    }
    if count == 0 {
        return None;
    }
    for channel in &mut color {
        *channel = (*channel / count as f32).clamp(0.0, 1.0);
    }
    gradient[0] /= count as f32 * 255.0;
    gradient[1] /= count as f32 * 255.0;
    let edge = (gradient[0] * gradient[0] + gradient[1] * gradient[1]).sqrt();
    let camera = scene.camera;
    let centre = [
        (x0 as f32 + x1 as f32) * 0.5,
        (y0 as f32 + y1 as f32) * 0.5,
    ];
    let (ray, right, up) = camera_ray(&camera, centre, width, height);
    let (distance, axis, normal, panel_index) = hit_scene(scene, camera.position, ray)?;
    let point = [
        camera.position[0] + ray[0] * distance,
        camera.position[1] + ray[1] * distance,
        camera.position[2] + ray[2] * distance,
    ];
    let tan = (camera.fov_deg.to_radians() * 0.5).tan();
    let aspect = width as f32 / height as f32;
    let cell_w = 2.0 * tan * aspect * distance / COLS as f32;
    let cell_h = 2.0 * tan * distance / ROWS as f32;
    let size = cell_w.max(cell_h) * 1.6;
    if edge <= 0.012 {
        let mut material = scene.panels[panel_index].material;
        material.albedo = color;
        let mut min = point;
        let mut max = point;
        for index in 0..3 {
            if index == axis {
                let a = point[index] + normal * 0.004;
                let b = point[index] + normal * 0.016;
                min[index] = a.min(b);
                max[index] = a.max(b);
            } else {
                min[index] = point[index] - size * 0.5;
                max[index] = point[index] + size * 0.5;
            }
        }
        return Some(vec![Patch {
            min,
            max,
            albedo: color,
            stroke: None,
            material: Some(material),
        }]);
    }
    {
        // Oriented strokes: the residual's edge direction, on the hit surface.
        let mut along = [0.0f32; 3];
        for index in 0..3 {
            along[index] = right[index] * gradient[0] + up[index] * gradient[1];
        }
        along[axis] = 0.0;
        let length = (along[0] * along[0] + along[1] * along[1] + along[2] * along[2]).sqrt();
        if length > 1.0e-5 {
            for index in 0..3 {
                along[index] /= length;
            }
            let mut across = [0.0f32; 3];
            across[axis] = normal;
            let mut perp = [
                across[1] * along[2] - across[2] * along[1],
                across[2] * along[0] - across[0] * along[2],
                across[0] * along[1] - across[1] * along[0],
            ];
            let perp_len =
                (perp[0] * perp[0] + perp[1] * perp[1] + perp[2] * perp[2]).sqrt();
            if perp_len > 1.0e-5 {
                for value in &mut perp {
                    *value /= perp_len;
                }
                let mut outward = [0.0f32; 3];
                outward[axis] = normal;
                let half = size * 0.5;
                let mut strokes = Vec::with_capacity(5);
                for slot in 0..5 {
                    let offset = (slot as f32 - 2.0) * size * 0.16;
                    let centre = [
                        point[0] + perp[0] * offset + outward[0] * 0.010,
                        point[1] + perp[1] * offset + outward[1] * 0.010,
                        point[2] + perp[2] * offset + outward[2] * 0.010,
                    ];
                    let shade = 0.92 + 0.04 * slot as f32;
                    strokes.push(Patch {
                        min: [0.0; 3],
                        max: [0.0; 3],
                        albedo: [
                            (color[0] * shade).min(1.0),
                            (color[1] * shade).min(1.0),
                            (color[2] * shade).min(1.0),
                        ],
                        material: None,
                        stroke: Some((
                            [
                                centre[0] - along[0] * half,
                                centre[1] - along[1] * half,
                                centre[2] - along[2] * half,
                            ],
                            [
                                centre[0] + along[0] * half,
                                centre[1] + along[1] * half,
                                centre[2] + along[2] * half,
                            ],
                            (size * 0.025).clamp(0.004, 0.030),
                        )),
                    });
                }
                return Some(strokes);
            }
        }
    }
    None
}


fn camera_ray(
    camera: &RoomCamera,
    pixel: [f32; 2],
    width: u32,
    height: u32,
) -> ([f32; 3], [f32; 3], [f32; 3]) {
    let (sy, cy) = camera.yaw.sin_cos();
    let (sp, cp) = camera.pitch.sin_cos();
    let forward = [sy * cp, sp, cy * cp];
    let right = [cy, 0.0, -sy];
    let up = [
        forward[1] * right[2] - forward[2] * right[1],
        forward[2] * right[0] - forward[0] * right[2],
        forward[0] * right[1] - forward[1] * right[0],
    ];
    let aspect = width as f32 / height as f32;
    let tan = (camera.fov_deg.to_radians() * 0.5).tan();
    let ndc_x = pixel[0] / width as f32 * 2.0 - 1.0;
    let ndc_y = 1.0 - 2.0 * pixel[1] / height as f32;
    let direction = [
        forward[0] + right[0] * ndc_x * tan * aspect + up[0] * ndc_y * tan,
        forward[1] + right[1] * ndc_x * tan * aspect + up[1] * ndc_y * tan,
        forward[2] + right[2] * ndc_x * tan * aspect + up[2] * ndc_y * tan,
    ];
    let length = (direction[0] * direction[0]
        + direction[1] * direction[1]
        + direction[2] * direction[2])
        .sqrt()
        .max(1.0e-6);
    (
        [direction[0] / length, direction[1] / length, direction[2] / length],
        right,
        up,
    )
}

fn hit_scene(
    scene: &RoomScene,
    origin: [f32; 3],
    direction: [f32; 3],
) -> Option<(f32, usize, f32, usize)> {
    let mut best = f32::INFINITY;
    let mut axis = 0;
    let mut normal = 1.0;
    let mut index = 0;
    for (panel_index, panel) in scene.panels.iter().enumerate() {
        if let Some((distance, hit_axis, hit_normal)) = hit_panel(panel, origin, direction)
            && distance < best
        {
            best = distance;
            axis = hit_axis;
            normal = hit_normal;
            index = panel_index;
        }
    }
    if best.is_finite() {
        Some((best, axis, normal, index))
    } else {
        None
    }
}

fn hit_panel(
    panel: &Panel,
    origin: [f32; 3],
    direction: [f32; 3],
) -> Option<(f32, usize, f32)> {
    let mut near = 0.05f32;
    let mut far = 1.0e6f32;
    let mut axis = 0;
    for index in 0..3 {
        if direction[index].abs() < 1.0e-8 {
            if origin[index] < panel.min[index] || origin[index] > panel.max[index] {
                return None;
            }
            continue;
        }
        let inverse = 1.0 / direction[index];
        let mut t1 = (panel.min[index] - origin[index]) * inverse;
        let mut t2 = (panel.max[index] - origin[index]) * inverse;
        if t1 > t2 {
            std::mem::swap(&mut t1, &mut t2);
        }
        if t1 > near {
            near = t1;
            axis = index;
        }
        far = far.min(t2);
        if near > far {
            return None;
        }
    }
    if near < far {
        // The entry face's outward normal points against the ray on that axis.
        let normal = if direction[axis] > 0.0 { -1.0 } else { 1.0 };
        Some((near, axis, normal))
    } else {
        None
    }
}
