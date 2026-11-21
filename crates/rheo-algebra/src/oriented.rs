//! Oriented surface evidence from one image.
//!
//! The structure tensor is a Clifford-valued object: its scalar part is the
//! total gradient energy, and its trace-free part is a bivector whose angle is
//! the local orientation. Coherence is the bivector/scalar ratio. A projected
//! autocorrelation along the gradient direction supplies the dominant pitch.
//!
//! This is classical Clifford analysis, not a quantum claim. The generator uses
//! it to propose `MaterialForm.scale` and corrugation pitch; the fit still owns
//! the final choice.

use std::f32::consts::PI;

/// One surface's oriented evidence. Angles are radians in image space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OrientedStats {
    /// Mean squared gradient energy per sampled pixel.
    pub energy: f32,
    /// Trace-free bivector `(Sxx-Syy, 2Sxy) / trace`; its angle is the
    /// gradient orientation and its length is the coherence.
    pub bivector: [f32; 2],
    /// Gradient direction (across the stripes/ribs), in `[-π/2, π/2]`.
    pub gradient_angle: f32,
    /// Ridge direction (along the stripes/ribs), perpendicular to the gradient.
    pub ridge_angle: f32,
    /// Bivector magnitude / scalar trace, in `[0, 1]`.
    pub coherence: f32,
    /// Dominant repeat distance along the gradient direction, in pixels.
    pub pitch_px: f32,
    /// Number of sampled pixels.
    pub samples: usize,
}

/// Measure one masked region. `image` is a normalized grayscale buffer; `mask`
/// is row-major and must have `width * height` entries.
pub fn oriented_stats(
    image: &[f32],
    width: usize,
    height: usize,
    mask: &[bool],
) -> Option<OrientedStats> {
    if width < 3 || height < 3 || image.len() != width * height || mask.len() != width * height {
        return None;
    }
    let mut sxx = 0.0f64;
    let mut syy = 0.0f64;
    let mut sxy = 0.0f64;
    let mut samples = 0usize;
    for y in 1..height - 1 {
        for x in 1..width - 1 {
            let index = y * width + x;
            if !mask[index] {
                continue;
            }
            let gx = 0.5 * (image[index + 1] - image[index - 1]) as f64;
            let gy = 0.5 * (image[index + width] - image[index - width]) as f64;
            sxx += gx * gx;
            syy += gy * gy;
            sxy += gx * gy;
            samples += 1;
        }
    }
    if samples < 16 {
        return None;
    }
    let trace = sxx + syy;
    if trace <= 1.0e-12 {
        return None;
    }
    let bivector = ((sxx - syy) * (sxx - syy) + 4.0 * sxy * sxy).sqrt();
    let coherence = (bivector / trace) as f32;
    let gradient_angle = 0.5 * (2.0 * sxy).atan2(sxx - syy) as f32;
    let ridge_angle = gradient_angle + PI * 0.5;
    let pitch_px = projected_pitch(image, width, height, mask, gradient_angle);
    Some(OrientedStats {
        energy: (trace / samples as f64) as f32,
        bivector: [((sxx - syy) / trace) as f32, (2.0 * sxy / trace) as f32],
        gradient_angle,
        ridge_angle,
        coherence,
        pitch_px,
        samples,
    })
}

/// Autocorrelation of the masked luminance projected along `angle`. The first
/// strong local maximum is the fundamental repeat, not its harmonics.
fn projected_pitch(image: &[f32], width: usize, height: usize, mask: &[bool], angle: f32) -> f32 {
    let (sin, cos) = angle.sin_cos();
    let mut t_min = f32::MAX;
    let mut t_max = f32::MIN;
    for y in 0..height {
        for x in 0..width {
            if !mask[y * width + x] {
                continue;
            }
            let t = x as f32 * cos + y as f32 * sin;
            t_min = t_min.min(t);
            t_max = t_max.max(t);
        }
    }
    if !t_min.is_finite() || t_max - t_min < 3.0 {
        return 0.0;
    }
    let bins = (t_max - t_min).ceil() as usize + 1;
    if bins < 6 || bins > 4096 {
        return 0.0;
    }
    let mut sums = vec![0.0f32; bins];
    let mut counts = vec![0u32; bins];
    for y in 0..height {
        for x in 0..width {
            let index = y * width + x;
            if !mask[index] {
                continue;
            }
            let t = x as f32 * cos + y as f32 * sin;
            let bin = (t - t_min).floor() as usize;
            if bin < bins {
                sums[bin] += image[index];
                counts[bin] += 1;
            }
        }
    }
    // Fill gaps from the nearest occupied bin so the lag axis stays in pixels.
    let mut profile = vec![0.0f32; bins];
    let mut last = 0.0f32;
    let mut have_last = false;
    for bin in 0..bins {
        if counts[bin] > 0 {
            last = sums[bin] / counts[bin] as f32;
            have_last = true;
            profile[bin] = last;
        } else if have_last {
            profile[bin] = last;
        }
    }
    let mut next = 0.0f32;
    let mut have_next = false;
    for bin in (0..bins).rev() {
        if counts[bin] > 0 {
            next = sums[bin] / counts[bin] as f32;
            have_next = true;
        } else if have_next && profile[bin] == 0.0 {
            profile[bin] = next;
        }
    }
    let mean = profile.iter().sum::<f32>() / bins as f32;
    for value in &mut profile {
        *value -= mean;
    }
    // Suppress pixel-level paint noise: the corrugation is a multi-pixel
    // relation, not the first hash cell. Two short box blurs are enough.
    for _ in 0..2 {
        let mut smoothed = profile.clone();
        for index in 2..bins.saturating_sub(2) {
            smoothed[index] = (profile[index - 2]
                + profile[index - 1]
                + profile[index]
                + profile[index + 1]
                + profile[index + 2])
                / 5.0;
        }
        profile = smoothed;
    }
    let zero = profile.iter().map(|v| v * v).sum::<f32>();
    if zero <= 1.0e-8 {
        return 0.0;
    }
    let max_lag = (bins / 3).min(96).max(5);
    let mut correlation = vec![0.0f32; max_lag + 2];
    for lag in 2..=max_lag {
        let mut dot = 0.0f32;
        let mut norm = 0.0f32;
        for index in 0..bins - lag {
            dot += profile[index] * profile[index + lag];
            norm += profile[index] * profile[index];
        }
        if norm > 1.0e-8 {
            correlation[lag] = dot / norm;
        }
    }
    let mut peaks = Vec::new();
    for lag in 5..=max_lag {
        if correlation[lag] > correlation[lag - 1]
            && correlation[lag] >= correlation[lag + 1]
            && correlation[lag] > 0.10
        {
            peaks.push((lag, correlation[lag]));
        }
    }
    let best = peaks.iter().map(|(_, value)| *value).fold(0.0, f32::max);
    if best < 0.08 {
        return 0.0;
    }
    // Prefer the fundamental: the smallest lag within 85% of the strongest
    // peak. A second harmonic is a peak too, but it is not the form pitch.
    peaks
        .iter()
        .filter(|(_, value)| *value >= 0.85 * best)
        .map(|(lag, _)| *lag as f32)
        .next()
        .unwrap_or(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stripes(width: usize, height: usize, pitch: f32, angle: f32) -> Vec<f32> {
        let (sin, cos) = angle.sin_cos();
        let mut image = vec![0.0; width * height];
        for y in 0..height {
            for x in 0..width {
                let t = x as f32 * cos + y as f32 * sin;
                image[y * width + x] = 0.5 + 0.4 * (t * std::f32::consts::TAU / pitch).sin();
            }
        }
        image
    }

    fn full_mask(width: usize, height: usize) -> Vec<bool> {
        let mut mask = vec![true; width * height];
        for y in 0..height {
            for x in 0..width {
                if x == 0 || y == 0 || x + 1 == width || y + 1 == height {
                    mask[y * width + x] = false;
                }
            }
        }
        mask
    }

    #[test]
    fn vertical_stripes_recover_orientation_and_pitch() {
        let image = stripes(96, 96, 8.0, 0.0);
        let mask = full_mask(96, 96);
        let stats = oriented_stats(&image, 96, 96, &mask).expect("stats");
        assert!(stats.coherence > 0.9, "coherence {}", stats.coherence);
        assert!((stats.bivector[0] - stats.coherence).abs() < 0.05);
        assert!(
            stats.gradient_angle.abs() < 0.08,
            "angle {}",
            stats.gradient_angle
        );
        assert!((stats.ridge_angle - PI * 0.5).abs() < 0.08);
        assert!(
            (stats.pitch_px - 8.0).abs() <= 1.0,
            "pitch {}",
            stats.pitch_px
        );
    }

    #[test]
    fn diagonal_stripes_rotate_the_gradient() {
        let image = stripes(96, 96, 10.0, std::f32::consts::FRAC_PI_4);
        let mask = full_mask(96, 96);
        let stats = oriented_stats(&image, 96, 96, &mask).expect("stats");
        assert!(stats.coherence > 0.8, "coherence {}", stats.coherence);
        assert!(
            (stats.gradient_angle - std::f32::consts::FRAC_PI_4).abs() < 0.12,
            "angle {}",
            stats.gradient_angle
        );
        assert!(
            (stats.pitch_px - 10.0).abs() <= 1.5,
            "pitch {}",
            stats.pitch_px
        );
    }

    #[test]
    fn isotropic_noise_has_low_coherence() {
        let width = 64;
        let height = 64;
        let mut image = vec![0.0; width * height];
        for y in 0..height {
            for x in 0..width {
                let n = x * 73 + y * 151 + (x * y) % 17;
                image[y * width + x] = (n % 29) as f32 / 29.0;
            }
        }
        let mask = full_mask(width, height);
        let stats = oriented_stats(&image, width, height, &mask).expect("stats");
        assert!(stats.coherence < 0.5, "coherence {}", stats.coherence);
    }
}
