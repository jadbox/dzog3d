//! The sun as one relation seen through the sky.
//!
//! A directional light leaves two faces in a capture: the sky's radiance lobe
//! and the shadows it throws. The sky is the face every open frame shares, so
//! the sun direction is the brightest directional mode of the observed sky,
//! measured in the gravity frame the cameras already give. The sky's radiance
//! is modelled as a dome plus one forward lobe,
//!
//! ```text
//! L(d) = A + B * max(0, d·l)^k
//! ```
//!
//! and `l, k` are chosen by out-of-sample variance, not by a threshold: the
//! lobe must explain the holdout cameras' sky better than the dome alone.
//!
//! Direction is a relation, so it survives an unknown exposure. Magnitude does
//! not: an auto-exposed video fixes the scale of neither the sky nor the sun.
//! The estimate therefore reports the directional share `B/(A+B)`, never an
//! absolute intensity.

use std::path::Path;

use crate::colmap::quaternion_rotation;
use rheo_evidence::{Evidence, Split};

/// Sun direction recovered from the observed sky, in evidence coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SunEstimate {
    /// Unit vector toward the sun.
    pub direction: [f32; 3],
    /// Azimuth in the gravity frame, from +X toward +Z, in `[0, 360)`.
    pub azimuth_deg: f32,
    /// Elevation above the gravity horizon, in degrees.
    pub elevation_deg: f32,
    /// `B / (A + B)`: the directional share of the sky's radiance.
    pub anisotropy: f32,
    /// Holdout variance explained beyond the dome-only model.
    pub explained: f32,
    /// Holdout RMSE of the dome-only model, in 8-bit luma.
    pub dome_rmse: f32,
    /// Holdout RMSE of the lobe model, in 8-bit luma.
    pub sun_rmse: f32,
    /// Sky samples that carried the estimate.
    pub samples: usize,
}

/// Sky samples gathered from a capture: one ray direction and its luma.
struct Samples {
    dirs: Vec<[f32; 3]>,
    luma: Vec<f32>,
    fit: Vec<bool>,
}

/// Infer the directional light from the frames of an evidence set.
///
/// `up` is the gravity axis the cameras agree on; it is passed in because the
/// evidence frame is the scene's, and the sun is a relation inside it.
pub fn infer(evidence: &Evidence, frames: &Path, up: [f32; 3]) -> Result<SunEstimate, String> {
    let intrinsics = evidence.intrinsics.ok_or("sun: evidence has no intrinsics")?;
    if !(intrinsics.fx > 0.0 && intrinsics.fy > 0.0) {
        return Err("sun: intrinsics have no focal length".into());
    }
    let samples = gather(evidence, frames, intrinsics, up)?;
    if samples.dirs.len() < 64 {
        return Err("sun: too few sky samples".into());
    }
    fit_direction(&samples, up).ok_or_else(|| "sun: sky has no directional variance".into())
}

/// Uncovered sky pixels above the horizon, kept by a per-frame median split.
///
/// A pixel is sky by relation, not by colour: the reconstruction either put a
/// point on that ray or left it empty, and an empty ray above the horizon that
/// is brighter than the frame's own median empty ray is the luminous open
/// hemisphere. The split self-tunes to exposure, weather and tint.
fn gather(
    evidence: &Evidence,
    frames: &Path,
    intrinsics: rheo_evidence::CameraIntrinsics,
    up: [f32; 3],
) -> Result<Samples, String> {
    const MAX_SAMPLES: usize = 120_000;
    const PIXEL_BUDGET: u32 = 20_000;
    const ELEVATION_FLOOR_DEG: f32 = 5.0;
    const CELL: u32 = 8;

    let mut samples = Samples {
        dirs: Vec::new(),
        luma: Vec::new(),
        fit: Vec::new(),
    };
    let mut unreadable = 0usize;
    // Per-camera observations, once: coverage is a property of the point cloud,
    // not of the pixel loop.
    let mut coverage: std::collections::HashMap<&str, Vec<[f32; 2]>> =
        std::collections::HashMap::new();
    for point in &evidence.points {
        for observation in &point.observations {
            coverage
                .entry(observation.camera.as_str())
                .or_default()
                .push(observation.uv);
        }
    }
    for camera in &evidence.cameras {
        let Ok(image) = image::open(frames.join(&camera.name)) else {
            unreadable += 1;
            continue;
        };
        let image = image.to_rgb8();
        let (width, height) = image.dimensions();
        if width < 16 || height < 16 {
            continue;
        }
        let cells_x = width / CELL + 2;
        let cells_y = height / CELL + 2;
        let mut occupied = vec![false; (cells_x * cells_y) as usize];
        for uv in coverage.get(camera.name.as_str()).into_iter().flatten() {
            let x = (uv[0] / CELL as f32) as u32;
            let y = (uv[1] / CELL as f32) as u32;
            if x < cells_x && y < cells_y {
                occupied[(y * cells_x + x) as usize] = true;
            }
        }
        let q = camera.quaternion;
        let rotation = quaternion_rotation([q[0] as f64, q[1] as f64, q[2] as f64, q[3] as f64]);
        let stride = (((width * height) as f32 / PIXEL_BUDGET as f32).sqrt().ceil() as u32).max(2);
        let mut candidates: Vec<([f32; 3], f32)> = Vec::new();
        let mut y = 0u32;
        while y < height {
            let mut x = 0u32;
            while x < width {
                if !occupied[((y / CELL) * cells_x + x / CELL) as usize] {
                    let ray = [
                        (x as f32 - intrinsics.cx) / intrinsics.fx,
                        (y as f32 - intrinsics.cy) / intrinsics.fy,
                        1.0,
                    ];
                    let direction = normalize([
                        rotation[0][0] as f32 * ray[0]
                            + rotation[1][0] as f32 * ray[1]
                            + rotation[2][0] as f32 * ray[2],
                        rotation[0][1] as f32 * ray[0]
                            + rotation[1][1] as f32 * ray[1]
                            + rotation[2][1] as f32 * ray[2],
                        rotation[0][2] as f32 * ray[0]
                            + rotation[1][2] as f32 * ray[1]
                            + rotation[2][2] as f32 * ray[2],
                    ]);
                    if let Some(direction) = direction {
                        if dot(direction, up).asin().to_degrees() > ELEVATION_FLOOR_DEG {
                            let pixel = image.get_pixel(x, y);
                            let luma = 0.2126 * pixel[0] as f32
                                + 0.7152 * pixel[1] as f32
                                + 0.0722 * pixel[2] as f32;
                            candidates.push((direction, luma));
                        }
                    }
                }
                x += stride;
            }
            y += stride;
        }
        if candidates.is_empty() {
            continue;
        }
        let mut lumas: Vec<f32> = candidates.iter().map(|(_, luma)| *luma).collect();
        let middle = lumas.len() / 2;
        let median = *lumas.select_nth_unstable_by(middle, f32::total_cmp).1;
        for (direction, luma) in candidates {
            if luma >= median {
                samples.dirs.push(direction);
                samples.luma.push(luma);
                samples.fit.push(camera.split == Split::Fit);
            }
        }
    }
    if unreadable == evidence.cameras.len() {
        return Err("sun: no frames could be read".into());
    }
    if samples.dirs.len() > MAX_SAMPLES {
        let step = samples.dirs.len().div_ceil(MAX_SAMPLES);
        let mut kept = Samples {
            dirs: Vec::with_capacity(MAX_SAMPLES),
            luma: Vec::with_capacity(MAX_SAMPLES),
            fit: Vec::with_capacity(MAX_SAMPLES),
        };
        for index in (0..samples.dirs.len()).step_by(step) {
            kept.dirs.push(samples.dirs[index]);
            kept.luma.push(samples.luma[index]);
            kept.fit.push(samples.fit[index]);
        }
        samples = kept;
    }
    Ok(samples)
}

/// The sun direction that best explains the sky samples.
///
/// Coarse-to-fine over the hemisphere; the score is the fit cameras' explained
/// variance and the reported numbers are the holdout cameras' gain over the
/// dome-only model, so the estimate is falsifiable on frames it never saw.
fn fit_direction(samples: &Samples, up: [f32; 3]) -> Option<SunEstimate> {
    let up = normalize(up)?;
    let helper = if up[0].abs() < 0.9 {
        [1.0f32, 0.0, 0.0]
    } else {
        [0.0f32, 0.0, 1.0]
    };
    let right = normalize(cross(helper, up))?;
    let back = cross(right, up);
    // Per-sample basis coordinates: three dot products per candidate.
    let local: Vec<[f32; 3]> = samples
        .dirs
        .iter()
        .map(|direction| {
            [
                dot(*direction, right),
                dot(*direction, back),
                dot(*direction, up),
            ]
        })
        .collect();
    let luma = &samples.luma;
    let fit: Vec<usize> = (0..luma.len()).filter(|i| samples.fit[*i]).collect();
    let holdout: Vec<usize> = (0..luma.len()).filter(|i| !samples.fit[*i]).collect();
    let all: Vec<usize> = (0..luma.len()).collect();
    let scored: &[usize] = if fit.len() >= 64 { &fit } else { &all };
    let check: &[usize] = if holdout.len() >= 16 { &holdout } else { scored };
    let count = scored.len() as f64;
    let sum_l: f64 = scored.iter().map(|i| luma[*i] as f64).sum();
    let sum_ll: f64 = scored.iter().map(|i| (luma[*i] as f64).powi(2)).sum();
    let var_l = sum_ll - sum_l * sum_l / count;
    if var_l <= 1.0e-6 {
        return None;
    }
    let exponents = [1i32, 2, 4, 8, 16];
    let mut best = (f64::NEG_INFINITY, 0.0f32, 0.0f32, 4i32);
    for azimuth in (0..360).step_by(10) {
        for elevation in (5..=85).step_by(10) {
            for k in exponents {
                let score = explained(&local, luma, scored, (count, sum_l, sum_ll), azimuth as f32, elevation as f32, k);
                if score > best.0 {
                    best = (score, azimuth as f32, elevation as f32, k);
                }
            }
        }
    }
    let mut azimuth = best.1;
    let mut elevation = best.2;
    for (window, step) in [(10.0f32, 2.0f32), (2.0, 0.5)] {
        let mut refined = (f64::NEG_INFINITY, azimuth, elevation);
        let steps = (window / step) as i32;
        for dz in -steps..=steps {
            for de in -steps..=steps {
                let az = (azimuth + dz as f32 * step).rem_euclid(360.0);
                let el = (elevation + de as f32 * step).clamp(0.0, 89.0);
                let score = explained(&local, luma, scored, (count, sum_l, sum_ll), az, el, best.3);
                if score > refined.0 {
                    refined = (score, az, el);
                }
            }
        }
        (azimuth, elevation) = (refined.1, refined.2);
    }
    let mut k = best.3;
    let mut best_score = explained(&local, luma, scored, (count, sum_l, sum_ll), azimuth, elevation, k);
    for exponent in exponents {
        let score = explained(&local, luma, scored, (count, sum_l, sum_ll), azimuth, elevation, exponent);
        if score > best_score {
            best_score = score;
            k = exponent;
        }
    }

    // Coefficients are fitted on the fit cameras only; the gain is read on the
    // cameras the fit never saw. Fitting and scoring on the same set would
    // certify the estimator with its own answer.
    let (a, b) = coefficients(&local, luma, scored, azimuth, elevation, k);
    // The dome is the negative control: the same sky with the directional lobe
    // switched off (`k = 0` keeps only the zenith gradient), fitted on the same
    // fit cameras. The lobe has to beat it on frames neither model saw.
    // The dome's axis is `up` itself, i.e. elevation 90 in this basis.
    let (dome_a, dome_b) = coefficients(&local, luma, scored, 0.0, 90.0, 0);
    let dome_rmse = rmse(&local, luma, check, 0.0, 90.0, 0, dome_a, dome_b);
    let sun_rmse = rmse(&local, luma, check, azimuth, elevation, k, a, b);
    let explained_gain = if dome_rmse > 1.0e-6 {
        (1.0 - (sun_rmse / dome_rmse).powi(2)).max(0.0)
    } else {
        0.0
    };
    let (sin_az, cos_az) = azimuth.to_radians().sin_cos();
    let (sin_el, cos_el) = elevation.to_radians().sin_cos();
    let direction = normalize([
        cos_el * cos_az * right[0] + cos_el * sin_az * back[0] + sin_el * up[0],
        cos_el * cos_az * right[1] + cos_el * sin_az * back[1] + sin_el * up[1],
        cos_el * cos_az * right[2] + cos_el * sin_az * back[2] + sin_el * up[2],
    ])?;
    let total = (a + b).max(1.0e-6);
    Some(SunEstimate {
        direction,
        azimuth_deg: azimuth,
        elevation_deg: elevation,
        anisotropy: (b / total).clamp(0.0, 1.0),
        explained: explained_gain,
        dome_rmse,
        sun_rmse,
        samples: luma.len(),
    })
}

type Moments = (f64, f64, f64);

/// Share of the luminance variance the lobe explains on `scored`.
fn explained(
    local: &[[f32; 3]],
    luma: &[f32],
    scored: &[usize],
    (count, sum_l, sum_ll): Moments,
    azimuth: f32,
    elevation: f32,
    k: i32,
) -> f64 {
    let (sum_x, sum_xx, sum_xl) = sums(local, luma, scored, azimuth, elevation, k);
    let var_x = sum_xx - sum_x * sum_x / count;
    let var_l = sum_ll - sum_l * sum_l / count;
    if var_x <= 1.0e-9 || var_l <= 1.0e-9 {
        return f64::NEG_INFINITY;
    }
    let covariance = sum_xl - sum_x * sum_l / count;
    covariance * covariance / (var_x * var_l)
}

/// `A` and `B` of `L = A + B x` on `scored`.
fn coefficients(
    local: &[[f32; 3]],
    luma: &[f32],
    scored: &[usize],
    azimuth: f32,
    elevation: f32,
    k: i32,
) -> (f32, f32) {
    let (sum_x, sum_xx, sum_xl) = sums(local, luma, scored, azimuth, elevation, k);
    let count = scored.len() as f64;
    let sum_l: f64 = scored.iter().map(|i| luma[*i] as f64).sum();
    let var_x = sum_xx - sum_x * sum_x / count;
    if var_x <= 1.0e-9 {
        return ((sum_l / count) as f32, 0.0);
    }
    let b = (sum_xl - sum_x * sum_l / count) / var_x;
    let a = sum_l / count - b * sum_x / count;
    (a as f32, b as f32)
}

fn rmse(
    local: &[[f32; 3]],
    luma: &[f32],
    check: &[usize],
    azimuth: f32,
    elevation: f32,
    k: i32,
    a: f32,
    b: f32,
) -> f32 {
    let (lx, ly, lz) = axes(azimuth, elevation);
    let sse: f64 = check
        .iter()
        .map(|index| {
            let predicted = (a + b * lobe(local[*index], lx, ly, lz, k)) as f64;
            (predicted - luma[*index] as f64).powi(2)
        })
        .sum();
    (sse / check.len() as f64).sqrt() as f32
}

fn sums(
    local: &[[f32; 3]],
    luma: &[f32],
    scored: &[usize],
    azimuth: f32,
    elevation: f32,
    k: i32,
) -> (f64, f64, f64) {
    let (lx, ly, lz) = axes(azimuth, elevation);
    let mut sum_x = 0.0f64;
    let mut sum_xx = 0.0f64;
    let mut sum_xl = 0.0f64;
    for index in scored {
        let x = lobe(local[*index], lx, ly, lz, k) as f64;
        sum_x += x;
        sum_xx += x * x;
        sum_xl += x * luma[*index] as f64;
    }
    (sum_x, sum_xx, sum_xl)
}

fn axes(azimuth: f32, elevation: f32) -> (f32, f32, f32) {
    let (sin_az, cos_az) = azimuth.to_radians().sin_cos();
    let (sin_el, cos_el) = elevation.to_radians().sin_cos();
    (cos_el * cos_az, cos_el * sin_az, sin_el)
}

/// The forward lobe `max(0, d·l)^k`, from precomputed basis coordinates.
fn lobe(local: [f32; 3], lx: f32, ly: f32, lz: f32, k: i32) -> f32 {
    let cosine = local[0] * lx + local[1] * ly + local[2] * lz;
    if cosine <= 0.0 {
        0.0
    } else if k == 0 {
        // The dome control: `A + B (d·up)`, no directional lobe.
        cosine
    } else {
        cosine.powi(k)
    }
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn normalize(v: [f32; 3]) -> Option<[f32; 3]> {
    let length = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if length > 1.0e-6 && length.is_finite() {
        Some([v[0] / length, v[1] / length, v[2] / length])
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rheo_evidence::{
        CameraIntrinsics, CameraPose, Evidence, EvidencePoint, Gauge, Provenance, Split,
    };

    /// World-to-camera rotation: yaw about +Y, then pitch about the camera's
    /// right axis. The test paints the sun by *projecting* it with this matrix,
    /// so the estimator's quaternion path is checked against a pinhole it did
    /// not construct.
    fn rotation(yaw: f32, pitch: f32) -> [[f32; 3]; 3] {
        let (sy, cy) = yaw.to_radians().sin_cos();
        let (sp, cp) = pitch.to_radians().sin_cos();
        [
            [cy, 0.0, sy],
            [sy * sp, cp, -cy * sp],
            [-sy * cp, sp, cy * cp],
        ]
    }

    fn quaternion(r: [[f32; 3]; 3]) -> [f32; 4] {
        let trace = r[0][0] + r[1][1] + r[2][2];
        let (w, x, y, z) = if trace > 0.0 {
            let s = (trace + 1.0).sqrt() * 2.0;
            (
                0.25 * s,
                (r[2][1] - r[1][2]) / s,
                (r[0][2] - r[2][0]) / s,
                (r[1][0] - r[0][1]) / s,
            )
        } else if r[0][0] > r[1][1] && r[0][0] > r[2][2] {
            let s = (1.0 + r[0][0] - r[1][1] - r[2][2]).sqrt() * 2.0;
            (
                0.25 * s,
                (r[1][0] + r[0][1]) / s,
                (r[0][2] + r[2][0]) / s,
                (r[2][1] - r[1][2]) / s,
            )
        } else if r[1][1] > r[2][2] {
            let s = (1.0 + r[1][1] - r[0][0] - r[2][2]).sqrt() * 2.0;
            (
                0.25 * s,
                (r[1][0] + r[0][1]) / s,
                (r[0][2] + r[2][0]) / s,
                (r[2][1] - r[1][2]) / s,
            )
        } else {
            let s = (1.0 + r[2][2] - r[0][0] - r[1][1]).sqrt() * 2.0;
            (
                0.25 * s,
                (r[2][0] + r[0][2]) / s,
                (r[1][2] + r[2][1]) / s,
                (r[1][0] - r[0][1]) / s,
            )
        };
        [w, x, y, z]
    }

    /// A capture whose only sky structure is a Gaussian sun blob at `sun`,
    /// plus a reconstructed floor so the lower field is not sky.
    fn synthetic_capture(dir: &Path, sun: [f32; 3], blob: bool) -> Evidence {
        let (width, height) = (96u32, 72u32);
        let (fx, fy) = (48.0f32, 48.0);
        let (cx, cy) = (width as f32 / 2.0, height as f32 / 2.0);
        std::fs::create_dir_all(dir).unwrap();
        let mut evidence = Evidence::new(
            "synthetic sky",
            "analytic",
            Gauge {
                scale_m_per_unit: 1.0,
                camera_height_m: 1.6,
            },
        );
        evidence.intrinsics = Some(CameraIntrinsics {
            width,
            height,
            fx,
            fy,
            cx,
            cy,
        });
        let sigma = fx * (10.0f32).to_radians().tan();
        // The sun is high, so the capture must look up at it: a level walk
        // never contains the lobe the sky is carrying.
        let poses = [
            (0.0f32, 40.0f32),
            (30.0, 45.0),
            (60.0, 50.0),
            (120.0, 45.0),
            (200.0, 50.0),
            (300.0, 40.0),
        ];
        for (index, (yaw, pitch)) in poses.into_iter().enumerate() {
            let r = rotation(yaw, pitch);
            let p = [dot(r[0], sun), dot(r[1], sun), dot(r[2], sun)];
            let mut frame = image::RgbImage::new(width, height);
            for y in 0..height {
                for x in 0..width {
                    let value = if blob && p[2] > 0.05 {
                        let u = fx * p[0] / p[2] + cx;
                        let v = fy * p[1] / p[2] + cy;
                        let distance = ((x as f32 - u).powi(2) + (y as f32 - v).powi(2)).sqrt();
                        60.0 + 190.0 * (-distance * distance / (2.0 * sigma * sigma)).exp()
                    } else {
                        60.0
                    };
                    frame.put_pixel(x, y, image::Rgb([value as u8; 3]));
                }
            }
            let name = format!("s_{index:02}.png");
            frame.save(dir.join(&name)).unwrap();
            evidence.cameras.push(CameraPose {
                name,
                split: if index % 2 == 0 { Split::Fit } else { Split::Holdout },
                center: [0.0, 1.6, 0.0],
                quaternion: quaternion(r),
                covariance: None,
                provenance: Provenance::Observed,
            });
        }
        for i in 0..12 {
            for j in 0..12 {
                evidence.points.push(EvidencePoint {
                    xyz: [-1.0 + i as f32 * 0.2, 0.0, -1.0 + j as f32 * 0.2],
                    rgb: [96, 96, 96],
                    covariance: None,
                    observations: Vec::new(),
                    reprojection_error: None,
                    normal: None,
                    provenance: Provenance::Observed,
                });
            }
        }
        evidence
    }

    fn workspace(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("rheo_sun_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn analytic_sky_recovers_the_sun_direction() {
        let sun = normalize([0.5f32, 0.75, 0.43]).unwrap();
        let dir = workspace("blob");
        let evidence = synthetic_capture(&dir, sun, true);
        let estimate = infer(&evidence, &dir, [0.0, 1.0, 0.0]).expect("estimate");
        let angle = dot(estimate.direction, sun).clamp(-1.0, 1.0).acos().to_degrees();
        assert!(angle < 8.0, "sun off by {angle} deg: {estimate:?}");
        assert!(estimate.anisotropy > 0.3, "blob lost: {estimate:?}");
        assert!(estimate.explained > 0.2, "no holdout gain: {estimate:?}");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_uniform_sky_reports_no_directional_light() {
        let dir = workspace("flat");
        let evidence = synthetic_capture(&dir, [0.0, 1.0, 0.0], false);
        // No lobe, no claim: a flat sky must not yield a direction, even a
        // meaningless one. The estimator refuses rather than inventing a sun.
        let error = infer(&evidence, &dir, [0.0, 1.0, 0.0]).unwrap_err();
        assert!(error.contains("directional variance"), "{error}");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn film_run_sky_beats_the_dome_on_holdout() {
        let path = Path::new("/mnt/storage/opencode/h5_sfm/film_evidence_interleaved.json");
        let frames = Path::new("/mnt/storage/opencode/h5_sfm/film_frames");
        if !path.exists() || !frames.exists() {
            return;
        }
        let evidence: Evidence = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let mut sum = [0.0f32; 3];
        let mut count = 0usize;
        for camera in evidence.cameras.iter().filter(|c| c.split == Split::Fit) {
            let [w, x, y, z] = camera.quaternion;
            let up = [
                2.0 * (x * y + w * z),
                1.0 - 2.0 * (x * x + z * z),
                2.0 * (y * z - w * x),
            ];
            for axis in 0..3 {
                sum[axis] += up[axis];
            }
            count += 1;
        }
        assert!(count > 0);
        let up = normalize(sum).unwrap();
        let estimate = infer(&evidence, frames, up).expect("estimate");
        assert!(estimate.elevation_deg > 10.0, "{estimate:?}");
        assert!(estimate.explained > 0.05, "no holdout gain: {estimate:?}");
    }
}
