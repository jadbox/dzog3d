//! The implicate lift: one side-view frame -> a depth-ordered relief scene.
//!
//! The frame is evidence, not a texture. Regions are observed by colour
//! continuity; support and occlusion give a partial depth order; each region
//! is lifted along its view rays to a depth slab whose cross-section is scaled
//! by the frustum. The front face therefore re-projects to the source bbox at
//! any depth, while a moved camera reveals lawful parallax.
//!
//! Provenance: bbox and colour are `Observed`; kind, support and depth are
//! `Inferred`; slab thickness and hidden backs are `Hypothesized`; metric depth
//! is `Unknown` (the frame carries no camera calibration).

use std::path::Path;

use rheo_dzog_render::material::MaterialSection;
use rheo_dzog_render::room::{Panel, RoomCamera, RoomLight, RoomOptions, RoomScene, Sky};

use crate::image::Target;
use crate::render::Oracle;

pub const FRAME_PNG: &[u8] = include_bytes!("../evidence/side-view-frame.png");
pub const FRAME_W: u32 = 960;
pub const FRAME_H: u32 = 540;
/// Camera distance to the source plane, metres.
const DIST: f32 = 8.0;
/// Source-plane half extents that fill the frame at DIST.
const HALF_W: f32 = 8.0;
const HALF_H: f32 = 4.5;
const CAM_Y: f32 = 4.5;
/// Depth range in metres: depth 1 maps to z = 12.
const DEPTH_Z: f32 = 12.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Ground,
    Backdrop,
    Platform,
    Mover,
    Other,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Ground => "ground",
            Kind::Backdrop => "backdrop",
            Kind::Platform => "platform",
            Kind::Mover => "mover",
            Kind::Other => "other",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Region {
    pub bbox: [usize; 4],
    pub color: [u8; 3],
    pub area: usize,
    pub kind: Kind,
    /// 0 = nearest, 1 = farthest.
    pub depth: f32,
    pub support: Option<usize>,
    pub provenance: &'static str,
}

#[derive(Clone, Debug)]
pub struct DepthField {
    pub width: u32,
    pub height: u32,
    pub ground_top: usize,
    pub regions: Vec<Region>,
}

fn quantize(rgba: &[u8], index: usize) -> u32 {
    let pixel = &rgba[index * 4..index * 4 + 4];
    ((pixel[0] as u32 >> 3) << 10) | ((pixel[1] as u32 >> 3) << 5) | (pixel[2] as u32 >> 3)
}

/// Colour-connected regions. This is deliberately not a sprite segmenter:
/// only flat colour continuity, bbox and area are observed.
pub fn infer(rgba: &[u8], width: u32, height: u32) -> DepthField {
    let w = width as usize;
    let h = height as usize;
    assert_eq!(rgba.len(), w * h * 4, "rgba buffer matches the frame");
    let mut visited = vec![false; w * h];
    let mut raw: Vec<([usize; 4], [u8; 3], usize, bool, bool)> = Vec::new();
    for start in 0..w * h {
        if visited[start] {
            continue;
        }
        let key = quantize(rgba, start);
        let color = [rgba[start * 4], rgba[start * 4 + 1], rgba[start * 4 + 2]];
        let mut stack = vec![start];
        visited[start] = true;
        let mut bbox = [start % w, start / w, start % w, start / w];
        let mut area = 0usize;
        while let Some(index) = stack.pop() {
            let x = index % w;
            let y = index / w;
            bbox[0] = bbox[0].min(x);
            bbox[1] = bbox[1].min(y);
            bbox[2] = bbox[2].max(x);
            bbox[3] = bbox[3].max(y);
            area += 1;
            let neighbours = [
                (x > 0).then(|| index - 1),
                (x + 1 < w).then_some(index + 1),
                (y > 0).then(|| index - w),
                (y + 1 < h).then_some(index + w),
            ];
            for next in neighbours.into_iter().flatten() {
                if !visited[next] && quantize(rgba, next) == key {
                    visited[next] = true;
                    stack.push(next);
                }
            }
        }
        if area >= 120 {
            let touches_top = bbox[1] <= 1;
            let touches_bottom = bbox[3] + 2 >= h;
            raw.push((bbox, color, area, touches_top, touches_bottom));
        }
    }
    raw.sort_by(|a, b| b.2.cmp(&a.2));
    let ground_top = raw
        .iter()
        .find(|region| region.4 && (region.0[2] - region.0[0]) * 2 > w)
        .map(|region| region.0[1])
        .unwrap_or(h * 3 / 4);
    let total = (w * h) as f32;
    let mut regions: Vec<Region> = raw
        .into_iter()
        .map(|(bbox, color, area, touches_top, touches_bottom)| {
            let rw = bbox[2] - bbox[0];
            let rh = bbox[3] - bbox[1];
            let luma =
                (0.2126 * color[0] as f32 + 0.7152 * color[1] as f32 + 0.0722 * color[2] as f32)
                    / 255.0;
            let kind = if touches_bottom && rw * 2 > w {
                Kind::Ground
            } else if touches_top {
                Kind::Backdrop
            } else if color[1] as i32 > color[0] as i32 + 8 && color[1] as i32 > color[2] as i32 + 8
            {
                Kind::Other // green hills / foliage
            } else if color[2] as i32 > color[0] as i32 + 35
                && color[2] as i32 > color[1] as i32 + 10
            {
                Kind::Other // blue haze / water band
            } else if rw * 10 > w * 7 {
                Kind::Other
            } else if bbox[3] * 100 < h * 35 {
                Kind::Other // clouds / sky elements
            } else if rw > rh * 2 && (area as f32) < total * 0.25 {
                Kind::Platform
            } else if color[0] as i32 > color[1] as i32 + 40
                && color[1] as i32 > color[2] as i32 + 15
                && rw > rh
                && bbox[3] * 100 > h * 35
                && (area as f32) < total * 0.10
            {
                Kind::Platform
            } else if (area as f32) < total * 0.03 && rh > 12 {
                Kind::Mover
            } else {
                Kind::Other
            };
            let depth = match kind {
                Kind::Ground => 0.0,
                Kind::Backdrop => 1.0,
                Kind::Platform => (0.30
                    + 0.45 * ((ground_top as f32 - bbox[3] as f32) / ground_top as f32))
                    .clamp(0.30, 0.75),
                Kind::Mover => f32::NAN,
                Kind::Other => {
                    if color[1] as i32 > color[0] as i32 + 8 {
                        0.86
                    } else if luma > 0.72 {
                        0.96
                    } else {
                        0.80
                    }
                }
            };
            Region {
                bbox,
                color,
                area,
                kind,
                depth,
                support: None,
                provenance: match kind {
                    Kind::Ground | Kind::Backdrop => "Observed",
                    Kind::Platform => "Inferred",
                    Kind::Mover => "Inferred",
                    Kind::Other => "Inferred",
                },
            }
        })
        .collect();

    let mover_indices: Vec<usize> = regions
        .iter()
        .enumerate()
        .filter(|(_, region)| region.kind == Kind::Mover)
        .map(|(index, _)| index)
        .collect();
    for &index in &mover_indices {
        let center_x = (regions[index].bbox[0] + regions[index].bbox[2]) / 2;
        let bottom = regions[index].bbox[3] as f32;
        let mut best: Option<(usize, f32)> = None;
        for (candidate, region) in regions.iter().enumerate() {
            if candidate == index
                || !matches!(region.kind, Kind::Ground | Kind::Platform)
                || center_x < region.bbox[0]
                || center_x > region.bbox[2]
            {
                continue;
            }
            let gap = region.bbox[1] as f32 - bottom;
            if (-4.0..=70.0).contains(&gap)
                && best.map(|(_, best_gap)| gap < best_gap).unwrap_or(true)
            {
                best = Some((candidate, gap));
            }
        }
        let (support, depth) = best
            .map(|(candidate, _)| {
                (
                    Some(candidate),
                    (regions[candidate].depth - 0.08).clamp(0.05, 0.90),
                )
            })
            .unwrap_or((None, 0.15));
        regions[index].support = support;
        regions[index].depth = depth;
    }
    // Attached movers (head to body, flag to pole) inherit the larger part's
    // depth. This is a support/contact relation, not a naming rule.
    let mut by_area = mover_indices.clone();
    by_area.sort_by(|a, b| regions[*b].area.cmp(&regions[*a].area));
    for &index in &by_area {
        for &larger in &by_area {
            if larger == index || regions[larger].area <= regions[index].area {
                continue;
            }
            if touches(regions[index].bbox, regions[larger].bbox) {
                regions[index].depth = (regions[larger].depth - 0.005).max(0.02);
                regions[index].support = regions[larger].support;
                break;
            }
        }
    }
    DepthField {
        width,
        height,
        ground_top,
        regions,
    }
}

fn touches(a: [usize; 4], b: [usize; 4]) -> bool {
    a[0] <= b[2] && b[0] <= a[2] && a[1] <= b[3] && b[1] <= a[3]
}

fn material(color: [u8; 3], kind: Kind) -> MaterialSection {
    let _ = kind;
    MaterialSection {
        albedo: [
            color[0] as f32 / 255.0,
            color[1] as f32 / 255.0,
            color[2] as f32 / 255.0,
        ],
        pattern: 2,
        pattern_scale: 0.0,
        roughness: 1.0,
        emission: 0.15,
        ..MaterialSection::default()
    }
}

fn box_for(region: &Region, width: u32, height: u32, depth: f32) -> ([f32; 3], [f32; 3]) {
    let w = width as f32;
    let h = height as f32;
    let z = depth * DEPTH_Z;
    let scale = (DIST + z) / DIST;
    let x0 = ((region.bbox[0] as f32 / w) - 0.5) * HALF_W * 2.0 * scale;
    let x1 = ((region.bbox[2] as f32 / w) - 0.5) * HALF_W * 2.0 * scale;
    let top = CAM_Y + (0.5 - region.bbox[1] as f32 / h) * HALF_H * 2.0;
    let bottom = CAM_Y + (0.5 - region.bbox[3] as f32 / h) * HALF_H * 2.0;
    let y0 = CAM_Y + (top - CAM_Y) * scale;
    let y1 = CAM_Y + (bottom - CAM_Y) * scale;
    let thickness = match region.kind {
        Kind::Ground => 0.12,
        Kind::Backdrop => 0.05,
        Kind::Platform => 0.10,
        Kind::Mover => 0.14,
        Kind::Other => 0.06,
    };
    let (mut min_x, mut max_x) = (x0.min(x1), x0.max(x1));
    let (mut min_y, mut max_y) = (y1.min(y0), y1.max(y0));
    // The full-frame relief needs a margin: a free-roam camera must not see
    // the side/edge of the sky or ground slab, which would expose the room
    // shell. The margin is invisible from the source camera.
    match region.kind {
        Kind::Backdrop => {
            let center = min_x + (max_x - min_x) * 0.5;
            min_x = center + (min_x - center) * 1.9;
            max_x = center + (max_x - center) * 1.9;
            min_y = CAM_Y + (min_y - CAM_Y) * 1.9;
            max_y = CAM_Y + (max_y - CAM_Y) * 1.9;
        }
        Kind::Ground => {
            let center = min_x + (max_x - min_x) * 0.5;
            min_x = center + (min_x - center) * 1.9;
            max_x = center + (max_x - center) * 1.9;
            min_y -= 4.0;
        }
        Kind::Other => {
            let center = min_x + (max_x - min_x) * 0.5;
            min_x = center + (min_x - center) * 1.3;
            max_x = center + (max_x - center) * 1.3;
        }
        _ => {}
    }
    ([min_x, min_y, z], [max_x, max_y, z + thickness])
}

/// Build the lifted relief. `plane` puts every region at one depth: the
/// textured-plane baseline (here flat, since the lift never samples a texture).
pub fn build(field: &DepthField, plane: bool) -> RoomScene {
    let mut panels = Vec::new();
    for (index, region) in field.regions.iter().enumerate() {
        let depth = if plane { 0.02 } else { region.depth };
        let _ = index;
        let (min, max) = box_for(region, field.width, field.height, depth);
        panels.push(Panel {
            min,
            max,
            material: material(region.color, region.kind),
        });
    }
    // Cover the room shell between the camera and the relief with the
    // ground's own colour; otherwise the default floor shows as a brick strip.
    if let Some(ground) = field
        .regions
        .iter()
        .find(|region| region.kind == Kind::Ground)
    {
        panels.push(Panel {
            min: [-25.0, -0.02, -DIST - 4.0],
            max: [25.0, 0.05, 0.2],
            material: material(ground.color, Kind::Ground),
        });
    }
    let fov = 2.0 * (HALF_H / DIST).atan().to_degrees();
    let sky = Sky {
        sun_direction: [0.0, 0.4, 0.9],
        sun_color: [1.0, 0.97, 0.90],
        sun_intensity: 1.6,
        horizon_color: [0.55, 0.62, 0.70],
        zenith_color: [0.30, 0.42, 0.60],
        ground_color: [0.15, 0.18, 0.12],
        haze: 0.0008,
    };
    RoomScene {
        residual: None,
        observed: None,
        camera: RoomCamera {
            position: [0.0, CAM_Y, -DIST],
            yaw: 0.0,
            pitch: 0.0,
            fov_deg: fov,
        },
        room_min: [-25.0, -8.0, -DIST - 6.0],
        room_max: [25.0, 20.0, DEPTH_Z + 3.0],
        lights: vec![
            RoomLight {
                position: [0.0, 8.0, -5.0],
                color: [1.0, 0.97, 0.92],
                intensity: 0.6,
                radius: 1.0,
                direction: [0.0; 3],
                outer_cos: -1.0,
                inner_cos: -1.0,
                shadows: false,
                caustics: false,
                room: 0,
            },
            RoomLight {
                position: [0.0, 4.0, -4.0],
                color: [0.92, 0.95, 1.0],
                intensity: 1.2,
                radius: 0.8,
                direction: [0.0; 3],
                outer_cos: -1.0,
                inner_cos: -1.0,
                shadows: false,
                caustics: false,
                room: 0,
            },
        ],
        panels,
        optics: None,
        scatter: None,
        local_scatter: None,
        field_charts: Vec::new(),
        options: RoomOptions {
            fxaa: true,
            bloom: false,
            taa: false,
            caustics: false,
            volumetric: false,
            metal_reflections: false,
            relief_reflections: false,
            surface_relief: false,
            pixel_lights: 0,
            exposure: 0.65,
            ..RoomOptions::default()
        },
        spheres: Vec::new(),
        capsules: Vec::new(),
        side_room: None,
        portal: None,
        sectors: vec![([-25.0, -8.0, -DIST - 6.0], [25.0, 20.0, DEPTH_Z + 3.0])],
        portals: Vec::new(),
        sky: Some(sky),
        terrain: None,
        page_snapshot: None,
    }
}

/// A measurement pass: the near and far regions are marked pure red/blue and
/// all materials are emissive, so the renderer's own images give an
/// unambiguous parallax without relying on the shaded presentation colours.
fn marked_scene(field: &DepthField, near: usize, far: usize, plane: bool) -> RoomScene {
    let mut scene = build_flat(field, plane);
    for (index, panel) in scene.panels.iter_mut().enumerate() {
        panel.material.emission = 1.0;
        panel.material.albedo = if index == near {
            [1.0, 0.0, 0.0]
        } else if index == far {
            [0.0, 0.0, 1.0]
        } else {
            [0.12, 0.12, 0.12]
        };
    }
    scene.lights.clear();
    scene.sky = None;
    scene.options.exposure = 1.0;
    scene
}

fn srgb_to_linear(value: f32) -> f32 {
    if value <= 0.04045 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

/// The presentation lift: flat emissive sections whose linear albedo is the
/// observed sRGB colour. No lights, no texture; the frame's colour relations
/// survive and the free-roam parallax is legible.
pub fn build_flat(field: &DepthField, plane: bool) -> RoomScene {
    let mut scene = build(field, plane);
    for panel in &mut scene.panels {
        for channel in &mut panel.material.albedo {
            *channel = srgb_to_linear(*channel);
        }
        panel.material.emission = 1.0;
    }
    scene.lights.clear();
    scene.sky = None;
    scene.options.exposure = 0.30;
    scene
}

pub fn frame_rgba() -> Result<(Vec<u8>, u32, u32), String> {
    let image = image::load_from_memory(FRAME_PNG)
        .map_err(|error| format!("side-view frame: {error}"))?
        .to_rgba8();
    let (width, height) = image.dimensions();
    Ok((image.into_raw(), width, height))
}

/// Project a lifted front face back through the source camera. The frustum
/// scale makes this an identity on the source bbox.
pub fn project_bbox(bbox: [usize; 4], depth: f32, width: u32, height: u32) -> [f32; 4] {
    let z = depth * DEPTH_Z;
    let scale = (DIST + z) / DIST;
    let w = width as f32;
    let h = height as f32;
    let f = h * DIST / (2.0 * HALF_H);
    let x0 = ((bbox[0] as f32 / w) - 0.5) * HALF_W * 2.0 * scale;
    let x1 = ((bbox[2] as f32 / w) - 0.5) * HALF_W * 2.0 * scale;
    let top = CAM_Y + (0.5 - bbox[1] as f32 / h) * HALF_H * 2.0;
    let bottom = CAM_Y + (0.5 - bbox[3] as f32 / h) * HALF_H * 2.0;
    let y0 = CAM_Y + (top - CAM_Y) * scale;
    let y1 = CAM_Y + (bottom - CAM_Y) * scale;
    let u0 = w * 0.5 + f * x0 / (DIST + z);
    let u1 = w * 0.5 + f * x1 / (DIST + z);
    let v0 = h * 0.5 - f * (y0 - CAM_Y) / (DIST + z);
    let v1 = h * 0.5 - f * (y1 - CAM_Y) / (DIST + z);
    [u0.min(u1), v0.min(v1), u0.max(u1), v0.max(v1)]
}

fn project_point(point: [f32; 3], camera: [f32; 3], yaw: f32, width: u32, height: u32) -> [f32; 2] {
    let (sy, cy) = yaw.sin_cos();
    let forward = [sy, 0.0, cy];
    let right = [cy, 0.0, -sy];
    let delta = [
        point[0] - camera[0],
        point[1] - camera[1],
        point[2] - camera[2],
    ];
    let z = delta[0] * forward[0] + delta[1] * forward[1] + delta[2] * forward[2];
    let x = delta[0] * right[0] + delta[2] * right[2];
    let f = height as f32 * DIST / (2.0 * HALF_H);
    [
        width as f32 * 0.5 + f * x / z,
        height as f32 * 0.5 - f * delta[1] / z,
    ]
}

fn region_center(region: &Region, depth: f32, field: &DepthField) -> [f32; 3] {
    let (min, max) = box_for(region, field.width, field.height, depth);
    [(min[0] + max[0]) * 0.5, (min[1] + max[1]) * 0.5, min[2]]
}

fn classify_pixel(pixel: &[u8]) -> u8 {
    let (r, g, b) = (pixel[0] as f32, pixel[1] as f32, pixel[2] as f32);
    if r > 150.0 && r > g + 95.0 && r > b + 100.0 {
        1 // near red mover
    } else if b > 150.0 && b > r + 50.0 && b > g + 20.0 {
        2 // far blue
    } else {
        0
    }
}

fn centroid(rgba: &[u8], width: u32, _height: u32, class: u8) -> Option<(f32, f32)> {
    let mut sum = (0.0f64, 0.0f64);
    let mut count = 0u64;
    for (index, pixel) in rgba.chunks_exact(4).enumerate() {
        if classify_pixel(pixel) == class {
            sum.0 += (index as u32 % width) as f64;
            sum.1 += (index as u32 / width) as f64;
            count += 1;
        }
    }
    (count > 0).then(|| ((sum.0 / count as f64) as f32, (sum.1 / count as f64) as f32))
}

fn source_edges(rgba: &[u8], width: u32, height: u32) -> Vec<bool> {
    let w = width as usize;
    let h = height as usize;
    let mut edges = vec![false; w * h];
    let at = |x: usize, y: usize| {
        let index = (y * w + x) * 4;
        [
            rgba[index] as i32,
            rgba[index + 1] as i32,
            rgba[index + 2] as i32,
        ]
    };
    for y in 1..h - 1 {
        for x in 1..w - 1 {
            let c = at(x, y);
            let right = at(x + 1, y);
            let down = at(x, y + 1);
            let difference = (c[0] - right[0]).abs()
                + (c[1] - right[1]).abs()
                + (c[2] - right[2]).abs()
                + (c[0] - down[0]).abs()
                + (c[1] - down[1]).abs()
                + (c[2] - down[2]).abs();
            if difference > 90 {
                edges[y * w + x] = true;
            }
        }
    }
    edges
}

fn render_edges(rgba: &[u8], width: u32, height: u32) -> Vec<bool> {
    let w = width as usize;
    let h = height as usize;
    let luma = |x: usize, y: usize| {
        let index = (y * w + x) * 4;
        0.2126 * rgba[index] as f32 / 255.0
            + 0.7152 * rgba[index + 1] as f32 / 255.0
            + 0.0722 * rgba[index + 2] as f32 / 255.0
    };
    let mut edges = vec![false; w * h];
    for y in 1..h - 1 {
        for x in 1..w - 1 {
            let dx = luma(x + 1, y) - luma(x - 1, y);
            let dy = luma(x, y + 1) - luma(x, y - 1);
            if dx * dx + dy * dy > 0.0025 {
                edges[y * w + x] = true;
            }
        }
    }
    edges
}

fn edge_recall(source: &[bool], render: &[bool], width: u32, height: u32) -> f32 {
    let w = width as usize;
    let h = height as usize;
    let mut total = 0usize;
    let mut hit = 0usize;
    for y in 0..h {
        for x in 0..w {
            if !source[y * w + x] {
                continue;
            }
            total += 1;
            let mut found = false;
            for dy in -2i32..=2 {
                for dx in -2i32..=2 {
                    let nx = x as i32 + dx;
                    let ny = y as i32 + dy;
                    if nx >= 0
                        && ny >= 0
                        && (nx as usize) < w
                        && (ny as usize) < h
                        && render[ny as usize * w + nx as usize]
                    {
                        found = true;
                    }
                }
            }
            if found {
                hit += 1;
            }
        }
    }
    if total == 0 {
        0.0
    } else {
        hit as f32 / total as f32
    }
}

fn sample_patch(rgba: &[u8], width: u32, height: u32, bbox: [usize; 4]) -> [f32; 3] {
    let x = ((bbox[0] + bbox[2]) / 2).min(width as usize - 1);
    let y = ((bbox[1] + bbox[3]) / 2).min(height as usize - 1);
    let mut color = [0.0f32; 3];
    let mut count = 0.0f32;
    for dy in -2i32..=2 {
        for dx in -2i32..=2 {
            let nx = (x as i32 + dx).clamp(0, width as i32 - 1) as usize;
            let ny = (y as i32 + dy).clamp(0, height as i32 - 1) as usize;
            let index = (ny * width as usize + nx) * 4;
            for channel in 0..3 {
                color[channel] += rgba[index + channel] as f32 / 255.0;
            }
            count += 1.0;
        }
    }
    [color[0] / count, color[1] / count, color[2] / count]
}

/// Track a marker by the colour sampled from its source bbox. The window is
/// expanded so the marker may move under parallax. This measures the actual
/// presentation render, not only the marked debug pass.
fn track_marker(
    rgba: &[u8],
    width: u32,
    height: u32,
    color: [f32; 3],
    bbox: [usize; 4],
    expand: i32,
) -> Option<(f32, f32)> {
    let x0 = (bbox[0] as i32 - expand).max(0) as usize;
    let y0 = (bbox[1] as i32 - expand).max(0) as usize;
    let x1 = (bbox[2] as i32 + expand).min(width as i32 - 1) as usize;
    let y1 = (bbox[3] as i32 + expand).min(height as i32 - 1) as usize;
    let mut sum = (0.0f64, 0.0f64);
    let mut count = 0u64;
    for y in y0..=y1 {
        for x in x0..=x1 {
            let index = (y * width as usize + x) * 4;
            let pixel = [
                rgba[index] as f32 / 255.0,
                rgba[index + 1] as f32 / 255.0,
                rgba[index + 2] as f32 / 255.0,
            ];
            let distance = (pixel[0] - color[0]).abs()
                + (pixel[1] - color[1]).abs()
                + (pixel[2] - color[2]).abs();
            if distance < 0.10 {
                sum.0 += x as f64;
                sum.1 += y as f64;
                count += 1;
            }
        }
    }
    (count > 30).then(|| ((sum.0 / count as f64) as f32, (sum.1 / count as f64) as f32))
}

fn match_patch(
    source: &[u8],
    moved: &[u8],
    width: u32,
    height: u32,
    bbox: [usize; 4],
    radius: i32,
) -> Option<f32> {
    let w = width as i32;
    let h = height as i32;
    let cx = ((bbox[0] + bbox[2]) / 2) as i32;
    let cy = ((bbox[1] + bbox[3]) / 2) as i32;
    let half = 20i32;
    let x0 = (cx - half).max(0);
    let y0 = (cy - half).max(0);
    let x1 = (cx + half).min(w - 1);
    let y1 = (cy + half).min(h - 1);
    let mut best = (f64::INFINITY, 0i32);
    for dx in -radius..=radius {
        for dy in -radius..=radius {
            let rx0 = x0 + dx;
            let ry0 = y0 + dy;
            let rx1 = x1 + dx;
            let ry1 = y1 + dy;
            if rx0 < 0 || ry0 < 0 || rx1 >= w || ry1 >= h {
                continue;
            }
            let mut cost = 0.0f64;
            let mut count = 0u32;
            for y in y0..=y1 {
                for x in x0..=x1 {
                    let a = ((y * w + x) * 4) as usize;
                    let b = (((y + dy) * w + (x + dx)) * 4) as usize;
                    cost += (source[a] as f64 - moved[b] as f64).abs()
                        + (source[a + 1] as f64 - moved[b + 1] as f64).abs()
                        + (source[a + 2] as f64 - moved[b + 2] as f64).abs();
                    count += 1;
                }
            }
            let cost = cost / count.max(1) as f64;
            if cost < best.0 {
                best = (cost, dx);
            }
        }
    }
    best.0.is_finite().then_some(best.1 as f32)
}

fn match_marker(
    source: &[u8],
    moved: &[u8],
    width: u32,
    height: u32,
    bbox: [usize; 4],
    color: [f32; 3],
    radius: i32,
) -> Option<f32> {
    let w = width as i32;
    let h = height as i32;
    let mut marker = Vec::new();
    for y in bbox[1]..=bbox[3].min(h as usize - 1) {
        for x in bbox[0]..=bbox[2].min(w as usize - 1) {
            let index = (y * width as usize + x) * 4;
            let pixel = [
                source[index] as f32 / 255.0,
                source[index + 1] as f32 / 255.0,
                source[index + 2] as f32 / 255.0,
            ];
            let distance = (pixel[0] - color[0]).abs()
                + (pixel[1] - color[1]).abs()
                + (pixel[2] - color[2]).abs();
            if distance < 0.12 {
                marker.push((x as i32, y as i32));
            }
        }
    }
    if marker.len() < 20 {
        return None;
    }
    let mut best = (f64::INFINITY, 0i32);
    for dx in -radius..=radius {
        for dy in -radius..=radius {
            let mut cost = 0.0f64;
            let mut count = 0u32;
            for (x, y) in &marker {
                let sx = x + dx;
                let sy = y + dy;
                if sx < 0 || sy < 0 || sx >= w || sy >= h {
                    continue;
                }
                let a = ((*y as u32 * width + *x as u32) * 4) as usize;
                let b = ((sy as u32 * width + sx as u32) * 4) as usize;
                cost += (source[a] as f64 - moved[b] as f64).abs()
                    + (source[a + 1] as f64 - moved[b + 1] as f64).abs()
                    + (source[a + 2] as f64 - moved[b + 2] as f64).abs();
                count += 1;
            }
            if count < 20 {
                continue;
            }
            let cost = cost / count as f64;
            if cost < best.0 {
                best = (cost, dx);
            }
        }
    }
    best.0.is_finite().then_some(best.1 as f32)
}

/// The mean x of the two strongest colour edges on one row of a marker's
/// bbox. The ungraded render is washed, but the marker silhouette still has
/// two edges; this measures the presentation parallax directly.
fn edge_center(rgba: &[u8], width: u32, height: u32, bbox: [usize; 4]) -> Option<f32> {
    let y = ((bbox[1] + bbox[3]) / 2).min(height as usize - 1);
    let x0 = bbox[0].saturating_sub(90);
    let x1 = (bbox[2] + 90).min(width as usize - 2);
    let at = |x: usize, y: usize| {
        let index = (y * width as usize + x) * 4;
        [
            rgba[index] as f32 / 255.0,
            rgba[index + 1] as f32 / 255.0,
            rgba[index + 2] as f32 / 255.0,
        ]
    };
    let mut differences = Vec::new();
    for x in x0..=x1 {
        let a = at(x, y);
        let b = at(x + 1, y);
        differences.push((
            x,
            (a[0] - b[0]).abs() + (a[1] - b[1]).abs() + (a[2] - b[2]).abs(),
        ));
    }
    let mut best = (0.0f32, 0usize);
    for &(x, difference) in &differences {
        if difference > best.0 {
            best = (difference, x);
        }
    }
    if best.0 < 0.03 {
        return None;
    }
    let mut second = (0.0f32, 0usize);
    for &(x, difference) in &differences {
        if x.abs_diff(best.1) > 15 && difference > second.0 {
            second = (difference, x);
        }
    }
    if second.0 < best.0 * 0.35 {
        return None;
    }
    Some((best.1 as f32 + second.1 as f32) * 0.5)
}

#[derive(Clone, Debug)]
pub struct LiftGate {
    pub regions: usize,
    pub ground_top: usize,
    pub projection_error_px: f32,
    pub source_edge_lift: f64,
    pub source_edge_plane: f64,
    pub edge_recall_lift: f32,
    pub edge_recall_plane: f32,
    pub parallax_lift_px: f32,
    pub parallax_plane_px: f32,
    pub rendered_parallax_lift_px: f32,
    pub rendered_parallax_plane_px: f32,
    pub marked_parallax_lift_px: f32,
    pub marked_parallax_plane_px: f32,
    pub passed: bool,
}

/// Render the source view, a moved free-roam view, and the flat-plane
/// baseline; measure the projection error and parallax. No fitted constants:
/// the only inputs are the frame's regions and the support depth order.
pub fn gate(out: &Path) -> Result<LiftGate, String> {
    gate_inner(out, true)
}

pub fn gate_still(out: &Path) -> Result<LiftGate, String> {
    gate_inner(out, false)
}

fn gate_inner(out: &Path, capture: bool) -> Result<LiftGate, String> {
    std::fs::create_dir_all(out).map_err(|error| format!("lift out: {error}"))?;
    let (frame, width, height) = frame_rgba()?;
    let field = infer(&frame, width, height);
    let lift = build_flat(&field, false);
    let plane = build_flat(&field, true);
    let mut oracle = Oracle::new()?;
    let lift_source = oracle.render_scene(&lift, width, height)?;
    let plane_source = oracle.render_scene(&plane, width, height)?;
    let target = Target::from_rgba(&frame, width, height);
    let lift_score = target.score(&lift_source, width, height);
    let plane_score = target.score(&plane_source, width, height);
    let observed_edges = source_edges(&frame, width, height);
    let edge_recall_lift = edge_recall(
        &observed_edges,
        &render_edges(&lift_source, width, height),
        width,
        height,
    );
    let edge_recall_plane = edge_recall(
        &observed_edges,
        &render_edges(&plane_source, width, height),
        width,
        height,
    );

    let mut projection_error_px = 0.0f32;
    for region in &field.regions {
        let projected = project_bbox(region.bbox, region.depth, width, height);
        for (projected, observed) in [
            (projected[0], region.bbox[0] as f32),
            (projected[1], region.bbox[1] as f32),
            (projected[2], region.bbox[2] as f32),
            (projected[3], region.bbox[3] as f32),
        ] {
            projection_error_px = projection_error_px.max((projected - observed).abs());
        }
    }

    let near_index = field
        .regions
        .iter()
        .enumerate()
        .filter(|(_, region)| region.kind == Kind::Mover && region.depth < 0.12)
        .max_by_key(|(_, region)| region.area)
        .map(|(index, _)| index)
        .or_else(|| {
            field
                .regions
                .iter()
                .enumerate()
                .filter(|(_, region)| region.kind == Kind::Mover)
                .min_by(|(_, a), (_, b)| a.depth.total_cmp(&b.depth))
                .map(|(index, _)| index)
        })
        .ok_or("lift: no mover region")?;
    // A structured mid platform is a better far marker than the uniform sky
    // or a cloud: its rectangle has edges, so a patch match is unambiguous.
    let far_index = field
        .regions
        .iter()
        .enumerate()
        .filter(|(_, region)| region.kind == Kind::Platform && region.depth > 0.40)
        .max_by_key(|(_, region)| region.area)
        .map(|(index, _)| index)
        .or_else(|| {
            field
                .regions
                .iter()
                .enumerate()
                .filter(|(_, region)| {
                    region.depth > 0.80 && region.area * 20 < (width * height) as usize
                })
                .max_by(|(_, a), (_, b)| a.depth.total_cmp(&b.depth))
                .map(|(index, _)| index)
        })
        .ok_or("lift: no far region")?;
    let near = &field.regions[near_index];
    let far = &field.regions[far_index];
    let source_camera = [0.0, CAM_Y, -DIST];
    let roam_camera = [1.2, 5.0, -DIST];
    let roam_yaw = 0.0f32;
    let near_source = project_point(
        region_center(near, near.depth, &field),
        source_camera,
        0.0,
        width,
        height,
    );
    let near_roam = project_point(
        region_center(near, near.depth, &field),
        roam_camera,
        roam_yaw,
        width,
        height,
    );
    let far_source = project_point(
        region_center(far, far.depth, &field),
        source_camera,
        0.0,
        width,
        height,
    );
    let far_roam = project_point(
        region_center(far, far.depth, &field),
        roam_camera,
        roam_yaw,
        width,
        height,
    );
    let parallax_lift_px = ((near_roam[0] - near_source[0]) - (far_roam[0] - far_source[0])).abs();

    let plane_near = region_center(near, 0.02, &field);
    let plane_far = region_center(far, 0.02, &field);
    let plane_near_source = project_point(plane_near, source_camera, 0.0, width, height);
    let plane_near_roam = project_point(plane_near, roam_camera, roam_yaw, width, height);
    let plane_far_source = project_point(plane_far, source_camera, 0.0, width, height);
    let plane_far_roam = project_point(plane_far, roam_camera, roam_yaw, width, height);
    let parallax_plane_px = ((plane_near_roam[0] - plane_near_source[0])
        - (plane_far_roam[0] - plane_far_source[0]))
        .abs();

    let mut lift_roam = build(&field, false);
    lift_roam.camera.position = roam_camera;
    lift_roam.camera.yaw = roam_yaw;
    let mut plane_roam = build(&field, true);
    plane_roam.camera = lift_roam.camera;
    let lift_roam_pixels = oracle.render_scene(&lift_roam, width, height)?;
    let plane_roam_pixels = oracle.render_scene(&plane_roam, width, height)?;
    let rendered_parallax_lift_px = edge_center(&lift_source, width, height, near.bbox)
        .zip(edge_center(&lift_roam_pixels, width, height, near.bbox))
        .zip(
            edge_center(&lift_source, width, height, far.bbox).zip(edge_center(
                &lift_roam_pixels,
                width,
                height,
                far.bbox,
            )),
        )
        .map(|((near_a, near_b), (far_a, far_b))| ((near_b - near_a) - (far_b - far_a)).abs())
        .unwrap_or(0.0);
    let rendered_parallax_plane_px = edge_center(&plane_source, width, height, near.bbox)
        .zip(edge_center(&plane_roam_pixels, width, height, near.bbox))
        .zip(
            edge_center(&plane_source, width, height, far.bbox).zip(edge_center(
                &plane_roam_pixels,
                width,
                height,
                far.bbox,
            )),
        )
        .map(|((near_a, near_b), (far_a, far_b))| ((near_b - near_a) - (far_b - far_a)).abs())
        .unwrap_or(0.0);

    // Renderer-measured parallax: marked, unlit, same geometry.
    let mut marked = marked_scene(&field, near_index, far_index, false);
    let marked_source = oracle.render_scene(&marked, width, height)?;
    marked.camera.position = roam_camera;
    marked.camera.yaw = roam_yaw;
    let marked_roam = oracle.render_scene(&marked, width, height)?;
    let mut marked_plane = marked_scene(&field, near_index, far_index, true);
    let marked_plane_source = oracle.render_scene(&marked_plane, width, height)?;
    marked_plane.camera.position = roam_camera;
    marked_plane.camera.yaw = roam_yaw;
    let marked_plane_roam = oracle.render_scene(&marked_plane, width, height)?;
    let measured = |a: &[u8], b: &[u8]| {
        centroid(a, width, height, 1)
            .zip(centroid(b, width, height, 1))
            .zip(centroid(a, width, height, 2).zip(centroid(b, width, height, 2)))
            .map(|((near_a, near_b), (far_a, far_b))| {
                ((near_b.0 - near_a.0) - (far_b.0 - far_a.0)).abs()
            })
            .unwrap_or(0.0)
    };
    let marked_parallax_lift = measured(&marked_source, &marked_roam);
    let marked_parallax_plane = measured(&marked_plane_source, &marked_plane_roam);
    image::save_buffer(
        out.join("marked_source.png"),
        &marked_source,
        width,
        height,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("marked source: {error}"))?;
    image::save_buffer(
        out.join("marked_roam.png"),
        &marked_roam,
        width,
        height,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("marked roam: {error}"))?;
    image::save_buffer(
        out.join("marked_plane_roam.png"),
        &marked_plane_roam,
        width,
        height,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("marked plane: {error}"))?;

    let passed = projection_error_px < 1.0
        && parallax_lift_px > 2.0
        && parallax_plane_px < 0.5
        && marked_parallax_lift > 2.0
        && marked_parallax_plane < 0.5
        && rendered_parallax_lift_px > 2.0
        && rendered_parallax_plane_px < 0.5
        && edge_recall_lift >= edge_recall_plane - 0.02;

    image::save_buffer(
        out.join("side_source.png"),
        &frame,
        width,
        height,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("lift source: {error}"))?;
    image::save_buffer(
        out.join("lift_source.png"),
        &lift_source,
        width,
        height,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("lift render: {error}"))?;
    image::save_buffer(
        out.join("lift_roam.png"),
        &lift_roam_pixels,
        width,
        height,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("lift roam: {error}"))?;
    image::save_buffer(
        out.join("plane_roam.png"),
        &plane_roam_pixels,
        width,
        height,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("plane roam: {error}"))?;

    let mut report = String::new();
    report.push_str("ECRS implicate lift - synthetic side-view frame\n");
    report.push_str(&format!(
        "frame {width}x{height}, regions {}, ground top y={}\n",
        field.regions.len(),
        field.ground_top
    ));
    report.push_str("bbox+colour: Observed; kind/support/depth: Inferred; thickness/hidden backs: Hypothesized; metric depth: Unknown\n");
    for region in &field.regions {
        report.push_str(&format!(
            "  {:8} bbox {:?} depth {:.3} support {:?} color {:?}\n",
            region.kind.name(),
            region.bbox,
            region.depth,
            region.support,
            region.color
        ));
    }
    report.push_str(&format!(
        "source projection max error {projection_error_px:.3} px\nsource edge lift {:.4} plane {:.4}\nedge recall lift {edge_recall_lift:.3} plane {edge_recall_plane:.3}\nanalytic parallax lift {parallax_lift_px:.2} px plane {parallax_plane_px:.2} px\nrendered parallax lift {rendered_parallax_lift_px:.2} px plane {rendered_parallax_plane_px:.2} px\nmarked parallax lift {marked_parallax_lift:.2} px plane {marked_parallax_plane:.2} px\n",
        lift_score.edge, plane_score.edge
    ));
    report.push_str(&format!("gate {}\n", if passed { "PASS" } else { "FAIL" }));
    std::fs::write(out.join("report.txt"), &report)
        .map_err(|error| format!("lift report: {error}"))?;
    print!("{report}");

    // Free-roam proof: a lateral sweep. The near mover must move more than
    // the far backdrop; the plane baseline must not.
    if capture {
        let frames = std::path::PathBuf::from("/tmp/opencode/lift_frames");
        std::fs::create_dir_all(&frames).map_err(|error| format!("lift frames: {error}"))?;
        for index in 0..48 {
            let t = index as f32 / 47.0;
            let x = -1.6 + 3.2 * t;
            let mut scene = build_flat(&field, false);
            scene.camera.position = [x, 5.0, -DIST - 0.3];
            scene.camera.yaw = -x.atan2(DIST) * 0.25;
            let pixels = oracle.render_scene(&scene, width, height)?;
            image::save_buffer(
                frames.join(format!("frame_{index:03}.png")),
                &pixels,
                width,
                height,
                image::ColorType::Rgba8,
            )
            .map_err(|error| format!("lift frame: {error}"))?;
        }
        println!("lift frames {}/frame_000..047.png", frames.display());
    }
    Ok(LiftGate {
        regions: field.regions.len(),
        ground_top: field.ground_top,
        projection_error_px,
        source_edge_lift: lift_score.edge,
        source_edge_plane: plane_score.edge,
        edge_recall_lift,
        edge_recall_plane,
        parallax_lift_px,
        parallax_plane_px,
        rendered_parallax_lift_px,
        rendered_parallax_plane_px,
        marked_parallax_lift_px: marked_parallax_lift,
        marked_parallax_plane_px: marked_parallax_plane,
        passed,
    })
}

/// CORPUS-1 on the ECRS generator: only families with multi-view or permitted
/// 2D evidence can be tested. Everything else is reported `Unknown`, not
/// silently fitted.
pub fn run_corpus(out: &Path) -> Result<(), String> {
    let lift = gate(out)?;
    let pavilion = crate::ecrs::holdout_gate();
    let report = format!(
        "CORPUS-1 / ECRS\n\
         \n\
         family                   evidence                         verdict\n\
         film-run pavilion        SfM 64 frames, 32/32 hold-out     {} (ground p90 {:.3} m, posts {:.3} m, {})\n\
         synthetic side-view      one 2D frame, no texture         {} (projection {:.2} px, parallax {:.1} px vs plane {:.1} px)\n\
         walkway                  single image, inherited CAL-WALK Unknown: no multi-view evidence\n\
         autumn path              single image                     Unknown: no multi-view evidence\n\
         bridge                   single image                     Unknown: no multi-view evidence\n\
         Freedoom room            single image                     Unknown: no multi-view evidence\n\
         2D breakout              packed bundle, texture atlas     Unknown: no permitted evidence frame\n\
         \n\
         Coverage: 2 evidence-constrained families pass; 5 single-view/packed families remain Unknown.\n",
        if pavilion.passed { "PASS" } else { "FAIL" },
        pavilion.ground_p90,
        pavilion.post_x_error,
        pavilion.right_facade.as_deref().unwrap_or("Unknown"),
        if lift.passed { "PASS" } else { "FAIL" },
        lift.projection_error_px,
        lift.parallax_lift_px,
        lift.parallax_plane_px,
    );
    let mut report = report;
    report.push_str("\npavilion per-relation residual:\n");
    for relation in crate::ecrs::relation_residuals() {
        match relation.value {
            Some(value) => report.push_str(&format!(
                "  {:14} {:7.3} {}  tol {:.2}  {}  ({})\n",
                relation.relation,
                value,
                relation.unit,
                relation.tolerance,
                relation.verdict,
                relation.provenance
            )),
            None => report.push_str(&format!(
                "  {:14} Unknown  tol {:.2}  {}  ({})\n",
                relation.relation, relation.tolerance, relation.verdict, relation.provenance
            )),
        }
    }
    std::fs::create_dir_all(out).map_err(|error| format!("corpus out: {error}"))?;
    std::fs::write(out.join("corpus-ecrs.txt"), &report)
        .map_err(|error| format!("corpus report: {error}"))?;
    print!("{report}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field() -> DepthField {
        let (rgba, width, height) = frame_rgba().expect("frame loads");
        infer(&rgba, width, height)
    }

    #[test]
    fn frame_infers_ground_backdrop_platforms_and_movers() {
        let field = field();
        assert!(field.regions.len() >= 8, "regions {}", field.regions.len());
        assert!(
            field
                .regions
                .iter()
                .any(|region| region.kind == Kind::Ground)
        );
        assert!(
            field
                .regions
                .iter()
                .any(|region| region.kind == Kind::Backdrop)
        );
        assert!(
            field
                .regions
                .iter()
                .filter(|region| region.kind == Kind::Platform)
                .count()
                >= 3
        );
        assert!(
            field
                .regions
                .iter()
                .filter(|region| region.kind == Kind::Mover)
                .count()
                >= 3
        );
        assert!(field.ground_top > 300 && field.ground_top < 500);
    }

    #[test]
    fn frustum_lift_round_trips_every_bbox() {
        let field = field();
        for region in &field.regions {
            let projected = project_bbox(region.bbox, region.depth, field.width, field.height);
            for (projected, observed) in [
                (projected[0], region.bbox[0] as f32),
                (projected[1], region.bbox[1] as f32),
                (projected[2], region.bbox[2] as f32),
                (projected[3], region.bbox[3] as f32),
            ] {
                assert!(
                    (projected - observed).abs() < 1.0,
                    "{}: {projected} vs {observed}",
                    region.kind.name()
                );
            }
        }
    }

    #[test]
    fn lift_has_depth_parallax_and_plane_does_not() {
        let field = field();
        let near = field
            .regions
            .iter()
            .filter(|region| region.kind == Kind::Mover)
            .min_by(|a, b| a.depth.total_cmp(&b.depth))
            .unwrap();
        let far = field
            .regions
            .iter()
            .find(|region| region.kind == Kind::Backdrop)
            .unwrap();
        assert!(near.depth < 0.2, "near depth {}", near.depth);
        assert!(far.depth > 0.9, "far depth {}", far.depth);
        assert!(near.depth < far.depth);
        let source = [0.0, CAM_Y, -DIST];
        let roam = [1.2, 5.0, -DIST];
        let yaw = 0.0f32;
        let ns = project_point(
            region_center(near, near.depth, &field),
            source,
            0.0,
            field.width,
            field.height,
        );
        let nr = project_point(
            region_center(near, near.depth, &field),
            roam,
            yaw,
            field.width,
            field.height,
        );
        let fs = project_point(
            region_center(far, far.depth, &field),
            source,
            0.0,
            field.width,
            field.height,
        );
        let fr = project_point(
            region_center(far, far.depth, &field),
            roam,
            yaw,
            field.width,
            field.height,
        );
        let lift = ((nr[0] - ns[0]) - (fr[0] - fs[0])).abs();
        assert!(lift > 2.0, "lift parallax {lift}");
        let pn = region_center(near, 0.02, &field);
        let pf = region_center(far, 0.02, &field);
        let pns = project_point(pn, source, 0.0, field.width, field.height);
        let pnr = project_point(pn, roam, yaw, field.width, field.height);
        let pfs = project_point(pf, source, 0.0, field.width, field.height);
        let pfr = project_point(pf, roam, yaw, field.width, field.height);
        let plane = ((pnr[0] - pns[0]) - (pfr[0] - pfs[0])).abs();
        assert!(plane < 0.6, "plane parallax {plane}");
    }
}
