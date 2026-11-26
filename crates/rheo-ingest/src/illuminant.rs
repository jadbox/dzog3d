//! The footage's illuminant chroma: what colour its light is, so far as an
//! auto-exposed video can say.
//!
//! A frame is radiance, not reflectance: the source colour and the light are
//! one product. The mean frame is not the light either — sky, speculars and the
//! HUD sit far above the lit material. The mid-luma band is the material's own
//! lit radiance, so its mean RGB is the best available statement of the
//! illuminant's colour. Only the ratio is reported (the brightest channel is 1),
//! and exposure is not identified, exactly as for a lamp: a generated source
//! inherits the hue, never a wattage.

use std::path::Path;

use rheo_evidence::{Evidence, Split};

/// The mid-luma band, as quantiles of display luma. Below it the capture's
/// blacks carry no colour; above it speculars and the sky are the room's
/// brightest faces, not its light.
const LOW_QUANTILE: f64 = 0.20;
const HIGH_QUANTILE: f64 = 0.90;

/// Mean RGB of the lit mid-tones over every readable fit frame, normalized so
/// the brightest channel is unity.
pub fn chroma(evidence: &Evidence, frames: &Path) -> Result<[f32; 3], String> {
    // One luma histogram, with each bin carrying its own RGB sum: the band is
    // chosen after the frame is read, so a second pass is not needed.
    let mut sums = [[0.0f64; 3]; 256];
    let mut counts = [0u64; 256];
    let mut readable = 0usize;
    for camera in evidence.cameras.iter().filter(|c| c.split == Split::Fit) {
        let Ok(image) = image::open(frames.join(&camera.name)) else {
            continue;
        };
        readable += 1;
        for pixel in image.to_rgb8().pixels() {
            let [r, g, b] = pixel.0;
            let luma = 0.2126 * r as f64 + 0.7152 * g as f64 + 0.0722 * b as f64;
            let bin = luma.round().clamp(0.0, 255.0) as usize;
            counts[bin] += 1;
            sums[bin][0] += r as f64;
            sums[bin][1] += g as f64;
            sums[bin][2] += b as f64;
        }
    }
    if readable == 0 {
        return Err("illuminant: no readable fit frame".into());
    }
    let total: u64 = counts.iter().sum();
    let threshold = |quantile: f64| -> usize {
        let target = quantile * total as f64;
        let mut seen = 0u64;
        for (bin, count) in counts.iter().enumerate() {
            seen += count;
            if seen as f64 >= target {
                return bin;
            }
        }
        255
    };
    let (low, high) = (threshold(LOW_QUANTILE), threshold(HIGH_QUANTILE));
    let mut mean = [0.0f64; 3];
    let mut band = 0u64;
    for bin in low..=high {
        band += counts[bin];
        for channel in 0..3 {
            mean[channel] += sums[bin][channel];
        }
    }
    if band == 0 {
        return Err("illuminant: the mid-luma band is empty".into());
    }
    let brightest = mean.iter().copied().fold(0.0f64, f64::max);
    if brightest <= 0.0 {
        return Err("illuminant: the lit band is black".into());
    }
    Ok([
        (mean[0] / brightest) as f32,
        (mean[1] / brightest) as f32,
        (mean[2] / brightest) as f32,
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    use rheo_evidence::{CameraPose, Evidence, Gauge, Provenance, Split};

    fn tinted_frames(tint: [u8; 3]) -> (std::path::PathBuf, Evidence) {
        let dir = std::env::temp_dir().join(format!(
            "rheo_illuminant_{}_{}_{}",
            tint[0], tint[1], tint[2]
        ));
        std::fs::create_dir_all(&dir).expect("temp dir");
        // A mid-grey ramp per channel: the band trims both ends, the ratio stays.
        let frame = image::RgbImage::from_fn(16, 16, |x, y| {
            let level = 40 + (x + y) * 5;
            image::Rgb([
                (level as u32 * tint[0] as u32 / 255) as u8,
                (level as u32 * tint[1] as u32 / 255) as u8,
                (level as u32 * tint[2] as u32 / 255) as u8,
            ])
        });
        frame.save(dir.join("00000.png")).expect("write frame");
        let mut evidence = Evidence::new("test", "one frame", Gauge { scale_m_per_unit: 1.0, camera_height_m: 1.6 });
        evidence.cameras.push(CameraPose {
            name: "00000.png".into(),
            split: Split::Fit,
            center: [0.0; 3],
            quaternion: [1.0, 0.0, 0.0, 0.0],
            covariance: None,
            provenance: Provenance::Observed,
        });
        (dir, evidence)
    }

    #[test]
    fn the_ratio_survives_the_exposure() {
        let (dir, evidence) = tinted_frames([255, 128, 51]);
        let chroma = chroma(&evidence, &dir).expect("chroma");
        assert!((chroma[0] - 1.0).abs() < 1.0e-6, "red is the brightest: {chroma:?}");
        assert!((chroma[1] - 0.502).abs() < 0.02, "green ratio: {chroma:?}");
        assert!((chroma[2] - 0.20).abs() < 0.02, "blue ratio: {chroma:?}");
    }

    #[test]
    fn a_missing_frame_is_a_refusal_not_a_guess() {
        let evidence = Evidence::new("test", "no frames", Gauge { scale_m_per_unit: 1.0, camera_height_m: 1.6 });
        let error = chroma(&evidence, Path::new("/nonexistent")).expect_err("refusal");
        assert!(error.contains("no readable fit frame"), "{error}");
    }
}
