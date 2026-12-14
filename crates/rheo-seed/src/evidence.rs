//! Observed evidence parsing for the enfolder.
//!
//! The seed reads the same `OBSV` appearance and `DNSV` dense sections the
//! player reads. It does not read the renderer, the mesh carrier or a page
//! atlas, so the enfolded record cannot smuggle a view-dependent surface into
//! the generator.

use std::collections::BTreeMap;
use std::io::Cursor;

use image::{DynamicImage, GenericImageView, ImageFormat, RgbImage, imageops};

/// One observed camera plus its decoded RGB frame.
#[derive(Clone, Debug)]
pub struct ObservedView {
    pub name: String,
    pub position: [f32; 3],
    pub yaw: f32,
    pub pitch: f32,
    pub fov_deg: f32,
    pub roll: f32,
    pub width: u32,
    pub height: u32,
    pub rgb: Vec<[u8; 3]>,
    /// Observer/actor alpha mask (255 = observed world, <128 = screen-attached
    /// observer or transient actor, not world evidence).
    pub alpha: Vec<u8>,
}

/// One observed range image.
#[derive(Clone, Debug)]
pub struct DepthView {
    pub width: u32,
    pub height: u32,
    /// Metres along the camera ray, row-major.
    pub depth: Vec<f32>,
}

impl DepthView {
    pub fn at(&self, x: usize, y: usize) -> f32 {
        let x = x.min(self.width as usize - 1);
        let y = y.min(self.height as usize - 1);
        self.depth[y * self.width as usize + x]
    }
}

fn read_u32(raw: &[u8], offset: &mut usize) -> Result<u32, String> {
    if *offset + 4 > raw.len() {
        return Err("evidence section ended inside a u32".into());
    }
    let value = u32::from_le_bytes(raw[*offset..*offset + 4].try_into().unwrap());
    *offset += 4;
    Ok(value)
}

fn read_f32(raw: &[u8], offset: &mut usize) -> Result<f32, String> {
    if *offset + 4 > raw.len() {
        return Err("evidence section ended inside an f32".into());
    }
    let value = f32::from_le_bytes(raw[*offset..*offset + 4].try_into().unwrap());
    *offset += 4;
    Ok(value)
}

fn read_name(raw: &[u8], offset: &mut usize) -> Result<String, String> {
    let length = read_u32(raw, offset)? as usize;
    if *offset + length > raw.len() {
        return Err("evidence section ended inside a view name".into());
    }
    let name = std::str::from_utf8(&raw[*offset..*offset + length])
        .map_err(|_| "evidence view name is not utf-8")?
        .to_string();
    *offset += length;
    Ok(name)
}

/// Parse an `OBSV` appearance section.
///
/// `OBSV` | count, then per view: position (3f), yaw/pitch/fov/roll (4f),
/// name length + name, width, height, PNG length, PNG bytes.
pub fn parse_obsv(raw: &[u8]) -> Result<Vec<ObservedView>, String> {
    if raw.len() < 8 || &raw[0..4] != b"OBSV" {
        return Err("appearance section is not OBSV".into());
    }
    let mut offset = 8;
    let count = u32::from_le_bytes(raw[4..8].try_into().unwrap()) as usize;
    let mut views = Vec::with_capacity(count);
    for _ in 0..count {
        let position = [
            read_f32(raw, &mut offset)?,
            read_f32(raw, &mut offset)?,
            read_f32(raw, &mut offset)?,
        ];
        let yaw = read_f32(raw, &mut offset)?;
        let pitch = read_f32(raw, &mut offset)?;
        let fov_deg = read_f32(raw, &mut offset)?;
        let roll = read_f32(raw, &mut offset)?;
        let name = read_name(raw, &mut offset)?;
        let width = read_u32(raw, &mut offset)?;
        let height = read_u32(raw, &mut offset)?;
        let length = read_u32(raw, &mut offset)? as usize;
        if offset + length > raw.len() {
            return Err(format!("OBSV view {name} PNG is truncated"));
        }
        let png = &raw[offset..offset + length];
        offset += length;
        let decoded = image::load_from_memory_with_format(png, ImageFormat::Png)
            .map_err(|error| format!("OBSV view {name} PNG did not decode: {error}"))?;
        if width == 0 || height == 0 {
            return Err(format!("OBSV view {name} has an empty frame"));
        }
        let (rgb, alpha) = resize_rgba(decoded, width, height)?;
        views.push(ObservedView {
            name,
            position,
            yaw,
            pitch,
            fov_deg,
            roll,
            width,
            height,
            rgb,
            alpha,
        });
    }
    Ok(views)
}

fn resize_rgba(
    image: DynamicImage,
    width: u32,
    height: u32,
) -> Result<(Vec<[u8; 3]>, Vec<u8>), String> {
    let image = if image.dimensions() == (width, height) {
        image.to_rgba8()
    } else {
        imageops::resize(
            &image.to_rgba8(),
            width,
            height,
            imageops::FilterType::Triangle,
        )
    };
    let mut rgb = Vec::with_capacity((width * height) as usize);
    let mut alpha = Vec::with_capacity((width * height) as usize);
    for pixel in image.pixels() {
        rgb.push([pixel[0], pixel[1], pixel[2]]);
        alpha.push(pixel[3]);
    }
    Ok((rgb, alpha))
}

/// Parse a `DNSV` dense range section.
///
/// `DNSV` | count, then per view: name length + name, width, height,
/// `f32[width * height]` metres.
pub fn parse_dnsv(raw: &[u8]) -> Result<BTreeMap<String, DepthView>, String> {
    if raw.len() < 8 || &raw[0..4] != b"DNSV" {
        return Err("dense section is not DNSV".into());
    }
    let mut offset = 8;
    let count = u32::from_le_bytes(raw[4..8].try_into().unwrap()) as usize;
    let mut views = BTreeMap::new();
    for _ in 0..count {
        let name = read_name(raw, &mut offset)?;
        let width = read_u32(raw, &mut offset)?;
        let height = read_u32(raw, &mut offset)?;
        if width == 0 || height == 0 {
            return Err(format!("DNSV view {name} has an empty range image"));
        }
        let pixels = width as usize * height as usize;
        let bytes = pixels
            .checked_mul(4)
            .ok_or("DNSV range image is too large")?;
        if offset + bytes > raw.len() {
            return Err(format!("DNSV view {name} range image is truncated"));
        }
        let depth = raw[offset..offset + bytes]
            .chunks_exact(4)
            .map(|chunk| f32::from_le_bytes(chunk.try_into().unwrap()))
            .collect::<Vec<_>>();
        offset += bytes;
        views.insert(
            name,
            DepthView {
                width,
                height,
                depth,
            },
        );
    }
    Ok(views)
}

/// Bilinear lift of a low-resolution range image onto the camera grid.
pub fn lift_depth(depth: &DepthView, width: u32, height: u32) -> Vec<f32> {
    if depth.width == width && depth.height == height {
        return depth.depth.clone();
    }
    let mut out = Vec::with_capacity(width as usize * height as usize);
    let sx = depth.width as f32 / width as f32;
    let sy = depth.height as f32 / height as f32;
    for y in 0..height {
        let fy = ((y as f32 + 0.5) * sy - 0.5).clamp(0.0, depth.height as f32 - 1.0);
        let y0 = fy.floor() as usize;
        let y1 = (y0 + 1).min(depth.height as usize - 1);
        let ty = fy - y0 as f32;
        for x in 0..width {
            let fx = ((x as f32 + 0.5) * sx - 0.5).clamp(0.0, depth.width as f32 - 1.0);
            let x0 = fx.floor() as usize;
            let x1 = (x0 + 1).min(depth.width as usize - 1);
            let tx = fx - x0 as f32;
            let a = depth.at(x0, y0) * (1.0 - tx) + depth.at(x1, y0) * tx;
            let b = depth.at(x0, y1) * (1.0 - tx) + depth.at(x1, y1) * tx;
            out.push(a * (1.0 - ty) + b * ty);
        }
    }
    out
}

/// Camera basis matching the engine's yaw/pitch convention.
pub fn camera_basis(view: &ObservedView) -> ([f32; 3], [f32; 3], [f32; 3]) {
    let (sy, cy) = view.yaw.sin_cos();
    let (sp, cp) = view.pitch.sin_cos();
    let forward = [sy * cp, sp, cy * cp];
    let mut right = [forward[2], 0.0, -forward[0]];
    let length = (right[0] * right[0] + right[2] * right[2]).sqrt();
    if length > 1.0e-6 {
        right = [right[0] / length, 0.0, right[2] / length];
    }
    let up = [
        forward[1] * right[2] - forward[2] * right[1],
        forward[2] * right[0] - forward[0] * right[2],
        forward[0] * right[1] - forward[1] * right[0],
    ];
    (forward, right, up)
}

/// True when the pixel at continuous image coordinates `(px, py)` is observed
/// world evidence (alpha >= 128), not a masked observer/actor pixel.
pub fn alpha_observed_at(view: &ObservedView, px: f32, py: f32) -> bool {
    let width = view.width as usize;
    let height = view.height as usize;
    if width == 0 || height == 0 || view.alpha.len() != width * height {
        return true;
    }
    let x = ((px / view.width as f32) * width as f32)
        .floor()
        .clamp(0.0, width as f32 - 1.0) as usize;
    let y = ((py / view.height as f32) * height as f32)
        .floor()
        .clamp(0.0, height as f32 - 1.0) as usize;
    view.alpha[y * width + x] >= 128
}

/// Project a world point into a view. Returns `(px, py, axial_z)` in the
/// view's continuous image coordinates; `None` when behind the camera.
pub fn project_point(view: &ObservedView, point: [f32; 3]) -> Option<[f32; 3]> {
    let (forward, right, up) = camera_basis(view);
    let delta = [
        point[0] - view.position[0],
        point[1] - view.position[1],
        point[2] - view.position[2],
    ];
    let z = delta[0] * forward[0] + delta[1] * forward[1] + delta[2] * forward[2];
    if z <= 1.0e-3 || !z.is_finite() {
        return None;
    }
    let tan_half = (0.5 * view.fov_deg.to_radians()).tan();
    let aspect = view.width as f32 / view.height.max(1) as f32;
    let sx = (delta[0] * right[0] + delta[1] * right[1] + delta[2] * right[2])
        / (z * tan_half * aspect);
    let sy = (delta[0] * up[0] + delta[1] * up[1] + delta[2] * up[2]) / (z * tan_half);
    let px = (sx * 0.5 + 0.5) * view.width as f32;
    let py = (0.5 - sy * 0.5) * view.height as f32;
    if px < 0.0 || py < 0.0 || px >= view.width as f32 || py >= view.height as f32 {
        return None;
    }
    Some([px, py, z])
}

/// One camera ray for a continuous image coordinate `(px, py)` in
/// `[0, width] × [0, height]` (pixel centre = index + 0.5), normalized.
pub fn camera_ray_at(view: &ObservedView, px: f32, py: f32) -> [f32; 3] {
    let (forward, right, up) = camera_basis(view);
    let tan_half = (0.5 * view.fov_deg.to_radians()).tan();
    let width = view.width.max(1) as f32;
    let height = view.height.max(1) as f32;
    let sx = (2.0 * px / width - 1.0) * tan_half * (width / height);
    let sy = (1.0 - 2.0 * py / height) * tan_half;
    let ray = [
        forward[0] + sx * right[0] + sy * up[0],
        forward[1] + sx * right[1] + sy * up[1],
        forward[2] + sx * right[2] + sy * up[2],
    ];
    let length = (ray[0] * ray[0] + ray[1] * ray[1] + ray[2] * ray[2]).sqrt();
    if length <= 1.0e-6 {
        forward
    } else {
        [ray[0] / length, ray[1] / length, ray[2] / length]
    }
}

/// One camera ray for a pixel centre, normalized.
pub fn camera_ray(view: &ObservedView, x: u32, y: u32) -> [f32; 3] {
    camera_ray_at(view, x as f32 + 0.5, y as f32 + 0.5)
}

/// Encode a tiny RGB frame as a PNG for tests and one-off probes.
pub fn encode_png(rgb: &[u8], width: u32, height: u32) -> Result<Vec<u8>, String> {
    let image = RgbImage::from_raw(width, height, rgb.to_vec())
        .ok_or("RGB buffer does not match the frame size")?;
    let mut out = Cursor::new(Vec::new());
    DynamicImage::ImageRgb8(image)
        .write_to(&mut out, ImageFormat::Png)
        .map_err(|error| error.to_string())?;
    Ok(out.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tiny_obsv() -> Vec<u8> {
        let png = encode_png(&[10, 20, 30, 40, 50, 60, 70, 80, 90, 100, 110, 120], 2, 2).unwrap();
        let mut raw = Vec::new();
        raw.extend_from_slice(b"OBSV");
        raw.extend_from_slice(&1u32.to_le_bytes());
        for value in [1.0f32, 2.0, 3.0, 0.1, -0.2, 64.0, 0.0] {
            raw.extend_from_slice(&value.to_le_bytes());
        }
        raw.extend_from_slice(&3u32.to_le_bytes());
        raw.extend_from_slice(b"v00");
        raw.extend_from_slice(&2u32.to_le_bytes());
        raw.extend_from_slice(&2u32.to_le_bytes());
        raw.extend_from_slice(&(png.len() as u32).to_le_bytes());
        raw.extend_from_slice(&png);
        raw
    }

    fn tiny_dnsv() -> Vec<u8> {
        let mut raw = Vec::new();
        raw.extend_from_slice(b"DNSV");
        raw.extend_from_slice(&1u32.to_le_bytes());
        raw.extend_from_slice(&3u32.to_le_bytes());
        raw.extend_from_slice(b"v00");
        raw.extend_from_slice(&2u32.to_le_bytes());
        raw.extend_from_slice(&2u32.to_le_bytes());
        for _ in 0..4 {
            raw.extend_from_slice(&2.0f32.to_le_bytes());
        }
        raw
    }

    #[test]
    fn obsv_and_dnsv_parse() {
        let views = parse_obsv(&tiny_obsv()).unwrap();
        assert_eq!(views.len(), 1);
        assert_eq!(views[0].name, "v00");
        assert_eq!(views[0].rgb[1], [40, 50, 60]);
        let depths = parse_dnsv(&tiny_dnsv()).unwrap();
        assert_eq!(depths["v00"].at(1, 1), 2.0);
    }

    #[test]
    fn wrong_magic_is_rejected() {
        assert!(parse_obsv(b"NOPE").is_err());
        assert!(parse_dnsv(b"NOPE").is_err());
    }

    #[test]
    fn truncated_sections_are_rejected() {
        let mut obsv = tiny_obsv();
        obsv.truncate(obsv.len() - 3);
        assert!(parse_obsv(&obsv).is_err());
        let mut dnsv = tiny_dnsv();
        dnsv.truncate(dnsv.len() - 2);
        assert!(parse_dnsv(&dnsv).is_err());
    }

    #[test]
    fn forward_ray_matches_yaw_pitch() {
        let views = parse_obsv(&tiny_obsv()).unwrap();
        let view = &views[0];
        let ray = camera_ray(view, 0, 0);
        assert!(ray[2] > 0.0);
        let (forward, _, _) = camera_basis(view);
        assert!((forward[0] - view.yaw.sin() * view.pitch.cos()).abs() < 1e-5);
    }
}
