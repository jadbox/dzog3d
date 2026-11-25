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

use crate::material::MaterialForm;

/// Inverse-fitted procedural surface material from one masked RGB image patch.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SurfaceMaterialFit {
    pub form: MaterialForm,
    pub relief: ReliefClass,
    pub base: [f32; 3],
    pub accent: [f32; 3],
    pub roughness: f32,
    pub metallic: f32,
    pub pitch_m: f32,
    pub stats: OrientedStats,
}

/// sRGB display value to linear radiance. Observed pixels arrive
/// display-encoded; reflectance is linear. Treating `0.12` sRGB as an albedo
/// makes a dark surface about six times too reflective and leaves the engine's
/// own lights free to paint pools the footage never had.
pub fn srgb_to_linear(channel: f32) -> f32 {
    let channel = channel.clamp(0.0, 1.0);
    if channel <= 0.04045 {
        channel / 12.92
    } else {
        ((channel + 0.055) / 1.055).powf(2.4)
    }
}

/// Reflectance bounds. Below the floor is paint no surface has; above the ceil
/// is a retroreflector. Both would make the field's re-light diverge from the
/// observation it was fitted to.
const ALBEDO_FLOOR: f32 = 0.02;
const ALBEDO_CEIL: f32 = 0.94;

/// Observed display colour -> reflectance under an irradiance.
///
/// One law for every path that has an observation and a light field: the
/// surface is its own reflectance, and re-lighting it must reproduce the
/// observation. Non-SfM panel seeds have no measured light, so the seed's own
/// inferred light field is the irradiance; the result is labelled `inferred`
/// while the pixels stay `observed`.
pub fn reflectance(observed: [f32; 3], irradiance: f32) -> [f32; 3] {
    let inverse = 1.0 / irradiance.max(1.0e-3);
    [
        (srgb_to_linear(observed[0]) * inverse).clamp(ALBEDO_FLOOR, ALBEDO_CEIL),
        (srgb_to_linear(observed[1]) * inverse).clamp(ALBEDO_FLOOR, ALBEDO_CEIL),
        (srgb_to_linear(observed[2]) * inverse).clamp(ALBEDO_FLOOR, ALBEDO_CEIL),
    ]
}

/// Fit procedural `MaterialForm` + `(base, accent, roughness, metallic)` from an
/// observed RGB image region using Clifford structure-tensor `oriented_stats`.
pub fn fit_surface_material(
    rgb: &[[f32; 3]],
    width: usize,
    height: usize,
    mask: &[bool],
    px_per_metre: f32,
) -> Option<SurfaceMaterialFit> {
    fit_surface_material_lit(rgb, width, height, mask, px_per_metre, 1.0)
}

/// The same fit with the irradiance that produced the observation, so the
/// returned colour is a **reflectance** and not a radiance.
///
/// A fit is only self-consistent if re-lighting it reproduces the observation:
/// `shade(c, E) = observed`. That identity fixes the colour as
/// `srgb_linear(observed) / E`, with `E` the same direct term the field applies
/// (`sum_i intensity_i * ndotl_i / (0.6 + d_i^2)`). Fitting colour without
/// dividing by `E` double-counts light: a surface the footage showed in shade
/// becomes near-black paint, and the engine's own lights then paint a hot pool
/// on it that the footage never had — visible as a detached white blur.
pub fn fit_surface_material_lit(
    rgb: &[[f32; 3]],
    width: usize,
    height: usize,
    mask: &[bool],
    px_per_metre: f32,
    irradiance: f32,
) -> Option<SurfaceMaterialFit> {
    if rgb.len() != width * height || mask.len() != width * height || px_per_metre <= 1.0e-4 {
        return None;
    }
    let luma: Vec<f32> = rgb
        .iter()
        .map(|c| 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2])
        .collect();
    let stats = oriented_stats(&luma, width, height, mask).unwrap_or(OrientedStats {
        energy: 0.0,
        bivector: [0.0, 0.0],
        gradient_angle: 0.0,
        ridge_angle: 0.0,
        coherence: 0.0,
        pitch_px: 0.0,
        duty: 0.0,
        asymmetry: 0.0,
        fine_ratio: 0.0,
        samples: mask.iter().filter(|&&m| m).count(),
    });
    let relief = stats.relief_class();

    let mut samples: Vec<(f32, [f32; 3])> = mask
        .iter()
        .enumerate()
        .filter(|&(_, &m)| m)
        .map(|(i, _)| (luma[i], rgb[i]))
        .collect();
    if samples.is_empty() {
        return None;
    }
    samples.sort_by(|a, b| a.0.total_cmp(&b.0));
    let split = (samples.len() / 4).max(1);
    let mean_rgb = |slice: &[(f32, [f32; 3])]| -> [f32; 3] {
        let n = slice.len().max(1) as f32;
        let mut s = [0.0f32; 3];
        for &(_, c) in slice {
            s[0] += c[0];
            s[1] += c[1];
            s[2] += c[2];
        }
        [s[0] / n, s[1] / n, s[2] / n]
    };
    // De-light: reflectance = linear(observed radiance) / irradiance.
    let inverse_irradiance = 1.0 / irradiance.max(1.0e-3);
    let albedo = |colour: [f32; 3]| -> [f32; 3] {
        [
            (srgb_to_linear(colour[0]) * inverse_irradiance).clamp(ALBEDO_FLOOR, ALBEDO_CEIL),
            (srgb_to_linear(colour[1]) * inverse_irradiance).clamp(ALBEDO_FLOOR, ALBEDO_CEIL),
            (srgb_to_linear(colour[2]) * inverse_irradiance).clamp(ALBEDO_FLOOR, ALBEDO_CEIL),
        ]
    };
    let accent = albedo(mean_rgb(&samples[..split]));
    let base = albedo(mean_rgb(&samples[split..]));

    let pitch_m = if stats.pitch_px > 1.0 {
        stats.pitch_px / px_per_metre
    } else {
        0.5
    };
    let scale = (1.0 / pitch_m.max(0.05)).clamp(0.25, 16.0);
    let depth = (stats.energy.sqrt() * 2.5).clamp(0.0, 1.0);
    let (kind, roughness, metallic) = match relief {
        ReliefClass::Flat => (MaterialForm::NONE, 0.70, 0.0),
        ReliefClass::Corrugation => (MaterialForm::CORRUGATED, 0.42, (0.65 * stats.coherence).clamp(0.0, 0.85)),
        ReliefClass::Sheen => (MaterialForm::CORRUGATED, 0.26, (0.75 * stats.coherence).clamp(0.15, 0.90)),
        // A seam field is a *panel* field: its edges are a train of discrete
        // seams, which is what brick draws. The old coherence switch made a
        // seam field corrugated above 0.72 coherence, i.e. it contradicted the
        // class it had just measured (measured: the largest view of the film's
        // panel 2 is Seams at coherence 0.74 and was drawn corrugated, while the
        // render-side form instrument prefers brick there by 0.15).
        ReliefClass::Seams => (MaterialForm::BRICK, 0.78, 0.05),
        ReliefClass::Grain => (MaterialForm::CONCRETE, 0.84, 0.0),
    };

    Some(SurfaceMaterialFit {
        form: MaterialForm {
            kind,
            depth: if kind == MaterialForm::NONE { 0.0 } else { depth.max(0.15) },
            scale,
            anisotropy: stats.coherence.clamp(0.0, 1.0),
        },
        relief,
        base,
        accent,
        roughness,
        metallic,
        pitch_m,
        stats,
    })
}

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
    /// Fraction of the projected profile whose slope exceeds a quarter of the
    /// profile's peak slope. A continuous bump fills the profile; a sparse
    /// panel seam leaves long flat runs.
    pub duty: f32,
    /// Rise/fall imbalance of the projected profile in `[0, 1]`: a sinusoid is
    /// balanced, a one-sided step train is not.
    pub asymmetry: f32,
    /// High-pass variance over total variance. Fine sheen or micro-relief has
    /// a high ratio even when the profile has no clean periodic peak.
    pub fine_ratio: f32,
    /// Number of sampled pixels.
    pub samples: usize,
}

/// The relief relation a surface carries. This is form, not material identity:
/// a bump field and a panel train may share albedo and pitch and still bind to
/// different geometry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReliefClass {
    /// No measurable relief.
    Flat,
    /// Continuous periodic relief: corrugation, weave, brushed metal.
    Corrugation,
    /// Fine micro-relief on a sparse structure: glossy sheet, brushed metal.
    Sheen,
    /// Sparse one-sided edges: panel seams, ribs, grille bars.
    Seams,
    /// Isotropic or incoherent texture: aggregate, grain, paint wear.
    Grain,
}

impl OrientedStats {
    pub fn relief_class(&self) -> ReliefClass {
        if self.energy < 1.0e-5 || self.samples < 16 {
            return ReliefClass::Flat;
        }
        // Two axes: how continuous the structural profile is (`duty`) and how
        // much fine relief rides on it (`fine_ratio`). A glossy sheet is fine
        // relief on sparse structure; a panel train is sparse edges; a bump
        // field fills the profile.
        if self.coherence > 0.55 && self.duty > 0.35 && self.asymmetry < 0.50 {
            ReliefClass::Corrugation
        } else if self.coherence > 0.45 && self.duty < 0.15 {
            ReliefClass::Seams
        } else if self.coherence > 0.40
            && self.fine_ratio > 0.12
            && self.fine_ratio < 0.70
            && self.asymmetry < 0.75
        {
            ReliefClass::Sheen
        } else {
            ReliefClass::Grain
        }
    }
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
    let (pitch_px, duty, asymmetry) = projected_pitch(image, width, height, mask, gradient_angle);
    // High-pass variance: the 3x3 residual keeps micro-relief that the
    // projected profile may average away. Fine sheen lives here.
    let mut mean = 0.0f64;
    for y in 1..height - 1 {
        for x in 1..width - 1 {
            let index = y * width + x;
            if mask[index] {
                mean += image[index] as f64;
            }
        }
    }
    mean /= samples as f64;
    let mut total = 0.0f64;
    let mut high = 0.0f64;
    for y in 1..height - 1 {
        for x in 1..width - 1 {
            let index = y * width + x;
            if !mask[index] {
                continue;
            }
            let mut local = 0.0f64;
            for dy in 0..3isize {
                for dx in 0..3isize {
                    let offset = (dy - 1) * width as isize + (dx - 1);
                    local += image[(index as isize + offset) as usize] as f64;
                }
            }
            local /= 9.0;
            let deviation = image[index] as f64 - mean;
            total += deviation * deviation;
            let residual = image[index] as f64 - local;
            high += residual * residual;
        }
    }
    let fine_ratio = if total > 1.0e-12 {
        (high / total) as f32
    } else {
        0.0
    };
    Some(OrientedStats {
        energy: (trace / samples as f64) as f32,
        bivector: [((sxx - syy) / trace) as f32, (2.0 * sxy / trace) as f32],
        gradient_angle,
        ridge_angle,
        coherence,
        pitch_px,
        duty,
        asymmetry,
        fine_ratio,
        samples,
    })
}

/// Autocorrelation of the masked luminance projected along `angle`. The first
/// strong local maximum is the fundamental repeat, not its harmonics.
fn projected_pitch(
    image: &[f32],
    width: usize,
    height: usize,
    mask: &[bool],
    angle: f32,
) -> (f32, f32, f32) {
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
        return (0.0, 0.0, 0.0);
    }
    let bins = (t_max - t_min).ceil() as usize + 1;
    if bins < 6 || bins > 4096 {
        return (0.0, 0.0, 0.0);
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
    // Profile shape: a continuous bump spreads slope across the period; a
    // panel seam concentrates it in one direction. Both are measured on the
    // same projected profile that gives the pitch.
    let mut peak_slope = 0.0f32;
    let mut slopes = vec![0.0f32; bins];
    for index in 1..bins - 1 {
        let slope = profile[index + 1] - profile[index - 1];
        slopes[index] = slope;
        peak_slope = peak_slope.max(slope.abs());
    }
    let mut duty = 0.0f32;
    let mut rise = 0.0f32;
    let mut fall = 0.0f32;
    if peak_slope > 1.0e-8 {
        let threshold = peak_slope * 0.25;
        let mut above = 0usize;
        for slope in &slopes {
            if slope.abs() > threshold {
                above += 1;
                if *slope > 0.0 {
                    rise += slope * slope;
                } else {
                    fall += slope * slope;
                }
            }
        }
        duty = above as f32 / bins as f32;
    }
    let asymmetry = if rise + fall > 1.0e-8 {
        (rise - fall).abs() / (rise + fall)
    } else {
        0.0
    };
    let zero = profile.iter().map(|v| v * v).sum::<f32>();
    if zero <= 1.0e-8 {
        return (0.0, duty, asymmetry);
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
        return (0.0, duty, asymmetry);
    }
    // Prefer the fundamental: the smallest lag within 85% of the strongest
    // peak. A second harmonic is a peak too, but it is not the form pitch.
    let pitch = peaks
        .iter()
        .filter(|(_, value)| *value >= 0.85 * best)
        .map(|(lag, _)| *lag as f32)
        .next()
        .unwrap_or(0.0);
    (pitch, duty, asymmetry)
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

    fn seam_train(width: usize, height: usize, pitch: usize, duty: usize, angle: f32) -> Vec<f32> {
        let (sin, cos) = angle.sin_cos();
        let mut image = vec![0.12; width * height];
        for y in 0..height {
            for x in 0..width {
                let t = x as f32 * cos + y as f32 * sin;
                if (t as usize) % pitch < duty {
                    image[y * width + x] = 0.88;
                }
            }
        }
        image
    }

    fn noise(width: usize, height: usize) -> Vec<f32> {
        let mut state = 0x9e37_79b9u32;
        let mut image = vec![0.0; width * height];
        for value in &mut image {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            *value = state as f32 / u32::MAX as f32;
        }
        image
    }

    #[test]
    fn continuous_bump_is_corrugation_not_panels() {
        let image = stripes(128, 128, 8.0, 0.0);
        let mask = full_mask(128, 128);
        let stats = oriented_stats(&image, 128, 128, &mask).expect("stats");
        assert!(stats.duty > 0.35, "duty {}", stats.duty);
        assert!(stats.asymmetry < 0.35, "asymmetry {}", stats.asymmetry);
        assert_eq!(stats.relief_class(), ReliefClass::Corrugation);
    }

    #[test]
    fn sparse_seam_train_is_seams_not_a_bump_field() {
        let image = seam_train(192, 128, 24, 2, 0.0);
        let mask = full_mask(192, 128);
        let stats = oriented_stats(&image, 192, 128, &mask).expect("stats");
        assert!(stats.duty < 0.15, "duty {}", stats.duty);
        assert_eq!(stats.relief_class(), ReliefClass::Seams);
    }

    #[test]
    fn incoherent_paint_is_grain() {
        let image = noise(128, 128);
        let mask = full_mask(128, 128);
        let stats = oriented_stats(&image, 128, 128, &mask).expect("stats");
        assert_eq!(stats.relief_class(), ReliefClass::Grain);
    }

    #[test]
    fn fine_relief_on_sparse_bands_is_sheen() {
        let mut image = noise(160, 128);
        for value in &mut image {
            *value = 0.16 * *value + 0.4;
        }
        for y in 0..128 {
            for x in 0..160 {
                if x % 40 < 6 {
                    image[y * 160 + x] -= 0.32;
                }
            }
        }
        let mask = full_mask(160, 128);
        let stats = oriented_stats(&image, 160, 128, &mask).expect("stats");
        assert!(stats.coherence > 0.45, "coherence {}", stats.coherence);
        assert!(stats.duty < 0.30, "duty {}", stats.duty);
        assert_eq!(stats.relief_class(), ReliefClass::Sheen);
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

    #[test]
    fn surface_material_fit_separates_corrugated_concrete_and_flat() {
        let w = 128;
        let h = 128;
        let mask = full_mask(w, h);
        // Corrugated steel (pitch 8 px at 32 px/m -> 0.25 m -> scale 4.0)
        let s = stripes(w, h, 8.0, 0.0);
        let rgb_corr: Vec<[f32; 3]> = s.iter().map(|&v| [v * 0.4, v * 0.5, v * 0.6]).collect();
        let fit_corr = fit_surface_material(&rgb_corr, w, h, &mask, 32.0).expect("corr fit");
        assert_eq!(fit_corr.form.kind, MaterialForm::CORRUGATED);
        assert!((fit_corr.pitch_m - 0.25).abs() < 0.06, "pitch {}", fit_corr.pitch_m);
        assert!(fit_corr.base[2] > fit_corr.base[0], "blue tint preserved");

        // Flat negative control
        let rgb_flat = vec![[0.5, 0.5, 0.5]; w * h];
        let fit_flat = fit_surface_material(&rgb_flat, w, h, &mask, 32.0).expect("flat fit");
        assert_eq!(fit_flat.form.kind, MaterialForm::NONE);
        assert_eq!(fit_flat.form.depth, 0.0);

        // Isotropic grain -> concrete
        let n = noise(w, h);
        let rgb_conc: Vec<[f32; 3]> = n.iter().map(|&v| [v * 0.5, v * 0.48, v * 0.45]).collect();
        let fit_conc = fit_surface_material(&rgb_conc, w, h, &mask, 32.0).expect("conc fit");
        assert_eq!(fit_conc.form.kind, MaterialForm::CONCRETE);
        assert!(fit_conc.roughness > 0.75);
    }

    #[test]
    fn surface_material_fit_negative_controls_lose_on_heldout_parity() {
        // Fit pitch on even columns, then predict the *measured* pitch of the
        // odd columns. Describing the pixels you were fitted to is not a fit.
        let (w, h) = (192usize, 128usize);
        let mut image = stripes(w, h, 10.0, 0.0);
        for (i, v) in image.iter_mut().enumerate() {
            *v += 0.05 * ((i * 7919 % 101) as f32 / 101.0 - 0.5);
        }
        let rgb: Vec<[f32; 3]> = image.iter().map(|&v| [v * 0.5, v * 0.5, v * 0.55]).collect();
        let mut train = vec![false; w * h];
        let mut test = vec![false; w * h];
        for y in 1..h - 1 {
            for x in 1..w - 1 {
                if x % 2 == 0 {
                    train[y * w + x] = true;
                } else {
                    test[y * w + x] = true;
                }
            }
        }
        let px_per_m = 40.0f32;
        let fit = fit_surface_material(&rgb, w, h, &train, px_per_m).expect("fit");
        let held = oriented_stats(&image, w, h, &test).expect("held-out stats");
        assert!(
            held.pitch_px > 2.0,
            "held-out columns must carry a measurable pitch: {:.2}",
            held.pitch_px
        );
        let fitted_px = fit.pitch_m * px_per_m;
        let err = |p: f32| (held.pitch_px - p).abs();
        let fitted = err(fitted_px);
        let none = err(0.0);
        let wrong = err(fitted_px * 3.0);
        assert!(
            fitted < none,
            "zero-relief (NONE) control must lose: fitted {fitted:.2} px vs none {none:.2} px"
        );
        assert!(
            fitted < wrong,
            "wrong-pitch control must lose: fitted {fitted:.2} px vs wrong {wrong:.2} px"
        );
    }

    fn linear_to_srgb(channel: f32) -> f32 {
        if channel <= 0.0031308 {
            channel * 12.92
        } else {
            1.055 * channel.powf(1.0 / 2.4) - 0.055
        }
    }

    /// The fit is only meaningful if re-lighting it reproduces the observation.
    /// Fitting colour without dividing by the irradiance over-counts light by
    /// that factor, which is what turned a shaded surface into near-black paint
    /// and let the engine paint a pool the footage never had.
    #[test]
    fn de_lit_fit_round_trips_the_observation() {
        // Keep the observation unclipped: a saturated sample cannot carry a
        // reflectance, and the fit would legitimately report the ceiling value.
        let albedo = [0.30f32, 0.26, 0.22];
        let irradiance = 2.0f32;
        let width = 8usize;
        let height = 8usize;
        let rgb: Vec<[f32; 3]> = (0..width * height)
            .map(|_| {
                [
                    linear_to_srgb(albedo[0] * irradiance),
                    linear_to_srgb(albedo[1] * irradiance),
                    linear_to_srgb(albedo[2] * irradiance),
                ]
            })
            .collect();
        let mask = vec![true; width * height];

        let lit = fit_surface_material_lit(&rgb, width, height, &mask, 32.0, irradiance)
            .expect("de-lit fit");
        for k in 0..3 {
            assert!(
                (lit.base[k] - albedo[k]).abs() < 0.02,
                "channel {k}: reflectance {:.3} should recover {:.3}",
                lit.base[k],
                albedo[k]
            );
            // Re-lighting the fit reproduces the observed radiance.
            let shaded = linear_to_srgb(lit.base[k] * irradiance);
            assert!(
                (shaded - rgb[0][k]).abs() < 0.01,
                "channel {k}: re-lit {shaded:.3} should reproduce observed {:.3}",
                rgb[0][k]
            );
        }

        // The un-de-lit fit is the old behaviour: brighter by about the irradiance.
        let naive = fit_surface_material(&rgb, width, height, &mask, 32.0).expect("unit fit");
        assert!(
            naive.base[0] > lit.base[0] * 1.5,
            "unit-irradiance fit should over-estimate reflectance: {:.3} vs {:.3}",
            naive.base[0],
            lit.base[0]
        );
    }
}

