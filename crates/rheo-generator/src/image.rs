//! Target image and the one comparison metric: RGB, edge, and chroma.
//!
//! The image is evidence, not a texture. The metric is deliberately small and
//! inspectable; a differentiable renderer is a later refinement, not a
//! requirement.

use image::imageops::FilterType;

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
