//! A lamp from its pool: the observed ground radiance, corrected for the
//! surface's own smooth shading, leaves a compact excess where a light lands.
//!
//! The pool is the light's only face on a surface: its centre is the lamp's
//! ground position, its half-max area fixes the spill radius, and its amplitude
//! against the local background fixes the lamp's share of the illumination.
//! Absolute intensity is not identified from an auto-exposed video (albedo and
//! exposure are unknown), so the estimate reports the ratio, never a wattage.

use std::path::Path;

use rheo_evidence::{Evidence, Split};

/// A light pool recovered from the footage's own ground radiance.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LampEstimate {
    /// Centre of the pool on the floor plane, in evidence coordinates.
    pub position: [f32; 3],
    /// Radius where the excess falls to half its peak, in metres.
    pub radius_m: f32,
    /// Peak excess over the local background, in display luma.
    pub amplitude: f32,
    /// Peak excess divided by the map's own residual spread.
    pub contrast: f32,
    /// Ground cells that carried the fit.
    pub samples: usize,
}

/// Infer a lamp from the strongest compact pool on the floor.
///
/// `floor` is a point on the floor plane and `up` the gravity axis; the pool is
/// accumulated in the floor's own two-dimensional basis, so a tilted capture
/// needs no separate rectification.
pub fn infer(
    evidence: &Evidence,
    frames: &Path,
    floor: [f32; 3],
    up: [f32; 3],
) -> Result<LampEstimate, String> {
    const CELL: f32 = 0.25;
    let up = normalize(up).ok_or("lamp: no gravity axis")?;
    let intrinsics = evidence.intrinsics.ok_or("lamp: evidence has no intrinsics")?;
    let helper = if up[0].abs() < 0.9 {
        [1.0f32, 0.0, 0.0]
    } else {
        [0.0f32, 0.0, 1.0]
    };
    let right = normalize(cross(helper, up)).ok_or("lamp: degenerate floor basis")?;
    let back = cross(right, up);
    // The floor plane: one point on it and its normal (the gravity axis).
    let floor_offset = dot(up, floor);

    // The pool lives on a floor the reconstruction *observed*. Points near the
    // floor plane are that support; a ray landing beyond it is another surface
    // (distant ground, a table top), not this floor's radiance.
    let mut support: std::collections::BTreeSet<(i32, i32)> = std::collections::BTreeSet::new();
    for point in &evidence.points {
        if (dot(up, point.xyz) - floor_offset).abs() <= 0.15 {
            support.insert((
                (dot(point.xyz, right) / CELL).floor() as i32,
                (dot(point.xyz, back) / CELL).floor() as i32,
            ));
        }
    }
    // With no reconstructed floor at all, the visible map is the only floor
    // there is; with one, it bounds where a surface's radiance may be read.
    let support_bounded = support.len() >= 8;
    let mut cells: std::collections::BTreeMap<(i32, i32), (f32, u32)> =
        std::collections::BTreeMap::new();
    let mut unreadable = 0usize;
    for camera in evidence.cameras.iter().filter(|c| c.split == Split::Fit) {
        let Ok(image) = image::open(frames.join(&camera.name)) else {
            unreadable += 1;
            continue;
        };
        let image = image.to_rgb8();
        let (width, height) = image.dimensions();
        let q = camera.quaternion;
        let rotation = crate::colmap::quaternion_rotation([
            q[0] as f64,
            q[1] as f64,
            q[2] as f64,
            q[3] as f64,
        ]);
        let origin = camera.center;
        let stride = (((width * height) as f32 / 20_000.0).sqrt().ceil() as u32).max(2);
        let mut y = 0u32;
        while y < height {
            let mut x = 0u32;
            while x < width {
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
                    let denominator = dot(direction, up);
                    // Only rays that actually reach the floor from above.
                    if denominator < -0.05 {
                        let t = (floor_offset - dot(up, origin)) / denominator;
                        if t > 0.0 && t < 20.0 {
                            let point = [
                                origin[0] + direction[0] * t,
                                origin[1] + direction[1] * t,
                                origin[2] + direction[2] * t,
                            ];
                            let pixel = image.get_pixel(x, y);
                            let luma = 0.2126 * pixel[0] as f32
                                + 0.7152 * pixel[1] as f32
                                + 0.0722 * pixel[2] as f32;
                            let cell = (
                                (dot(point, right) / CELL).floor() as i32,
                                (dot(point, back) / CELL).floor() as i32,
                            );
                            // One cell of dilation: a pool's edge may reach
                            // past the last reconstructed point.
                            let reached = !support_bounded
                                || (-1..=1).any(|dy| {
                                    (-1..=1)
                                        .any(|dx| support.contains(&(cell.0 + dx, cell.1 + dy)))
                                });
                            if !reached {
                                x += stride;
                                continue;
                            }
                            let entry = cells.entry(cell).or_insert((0.0, 0));
                            entry.0 += luma;
                            entry.1 += 1;
                        }
                    }
                }
                x += stride;
            }
            y += stride;
        }
    }
    if unreadable == evidence.cameras.len() {
        return Err("lamp: no frames could be read".into());
    }
    if cells.len() < 16 {
        return Err("lamp: too few floor cells".into());
    }
    // The floor's own shading is a smooth field; a lamp is a compact departure.
    // The background is a plane through the cell means (not a local mean: a
    // pool wider than the window would be partly subtracted with it), so a
    // broad pool keeps its own shape.
    let mut ata = [[0.0f64; 3]; 3];
    let mut atb = [0.0f64; 3];
    for (key, (sum, n)) in &cells {
        let u = key.0 as f64 * CELL as f64;
        let v = key.1 as f64 * CELL as f64;
        let value = (*sum / *n as f32) as f64;
        let row = [1.0, u, v];
        for i in 0..3 {
            for j in 0..3 {
                ata[i][j] += row[i] * row[j];
            }
            atb[i] += row[i] * value;
        }
    }
    let background = solve3(ata, atb);
    let mut residual: Vec<((i32, i32), f32)> = Vec::with_capacity(cells.len());
    for (key, (sum, n)) in &cells {
        let u = key.0 as f64 * CELL as f64;
        let v = key.1 as f64 * CELL as f64;
        let plane = background[0] + background[1] * u + background[2] * v;
        residual.push((*key, (*sum / *n as f32) - plane as f32));
    }
    let peak = residual
        .iter()
        .copied()
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .ok_or("lamp: empty residual")?;
    // The map's own spread is the detection scale: a pool must stand clear of
    // the dappled field, not merely be the brightest cell.
    let mut values: Vec<f32> = residual.iter().map(|(_, v)| *v).collect();
    values.sort_by(f32::total_cmp);
    let median = values[values.len() / 2];
    let deviations: Vec<f32> = values.iter().map(|v| (v - median).abs()).collect();
    let spread = {
        let mut sorted = deviations;
        sorted.sort_by(f32::total_cmp);
        sorted[sorted.len() / 2].max(1.0e-4)
    };
    let contrast = (peak.1 - median) / spread;
    // Half-maximum area fixes the spill radius: a pool's own shape, not a
    // fitted parameter.
    let half = median + 0.5 * (peak.1 - median);
    let mut area = 0.0f32;
    for (key, value) in &residual {
        if *value >= half {
            area += CELL * CELL;
            let _ = key;
        }
    }
    let radius = (area / std::f32::consts::PI).sqrt();
    if contrast < 4.0 || !(0.05..=3.0).contains(&radius) {
        return Err(format!(
            "lamp: no compact pool (contrast {contrast:.1}, radius {radius:.2} m)"
        ));
    }
    let u = (peak.0.0 as f32 + 0.5) * CELL;
    let v = (peak.0.1 as f32 + 0.5) * CELL;
    let position = [
        right[0] * u + back[0] * v + up[0] * floor_offset,
        right[1] * u + back[1] * v + up[1] * floor_offset,
        right[2] * u + back[2] * v + up[2] * floor_offset,
    ];
    Ok(LampEstimate {
        position,
        radius_m: radius,
        amplitude: peak.1 - median,
        contrast,
        samples: cells.len(),
    })
}

/// Small dense solve for the background plane `a + b u + c v`.
fn solve3(mut m: [[f64; 3]; 3], b: [f64; 3]) -> [f64; 3] {
    let mut r = [[0.0f64; 4]; 3];
    for i in 0..3 {
        r[i][..3].copy_from_slice(&m[i]);
        r[i][3] = b[i];
    }
    for col in 0..3 {
        let pivot = (col..3)
            .max_by(|a, b| r[*a][col].abs().total_cmp(&r[*b][col].abs()))
            .unwrap_or(col);
        r.swap(col, pivot);
        if r[col][col].abs() < 1.0e-12 {
            continue;
        }
        for row in 0..3 {
            if row == col {
                continue;
            }
            let factor = r[row][col] / r[col][col];
            for j in col..4 {
                r[row][j] -= factor * r[col][j];
            }
        }
    }
    let mut out = [0.0f64; 3];
    for i in 0..3 {
        out[i] = if r[i][i].abs() > 1.0e-12 {
            r[i][3] / r[i][i]
        } else {
            0.0
        };
    }
    let _ = &mut m;
    out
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
        CameraIntrinsics, CameraPose, Evidence, Gauge, Provenance, Split,
    };

    fn workspace(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("rheo_lamp_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    /// A camera above a floor looking straight down, frames painted with a
    /// ground pool at `pool` of radius `sigma` metres. The forward model is the
    /// pinhole projection of the floor point under each pixel — independent of
    /// the estimator's accumulation.
    fn capture(
        dir: &Path,
        pool: Option<([f32; 2], f32)>,
        cameras: &[([f32; 3], f32)],
    ) -> Evidence {
        let (width, height) = (96u32, 96u32);
        let (fx, fy) = (80.0f32, 80.0);
        let (cx, cy) = (width as f32 / 2.0, height as f32 / 2.0);
        std::fs::create_dir_all(dir).unwrap();
        let mut evidence = Evidence::new(
            "synthetic lamp",
            "analytic",
            Gauge {
                scale_m_per_unit: 1.0,
                camera_height_m: 2.0,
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
        for (index, (center, yaw)) in cameras.iter().enumerate() {
            // World-to-camera: yaw about up, then pitch 90 deg down.
            let (sy, cyaw) = yaw.sin_cos();
            let (sp, cp) = (-std::f32::consts::FRAC_PI_2).sin_cos();
            let rotation = [
                [cyaw, 0.0, sy],
                [sy * sp, cp, -cyaw * sp],
                [-sy * cp, sp, cyaw * cp],
            ];
            let mut frame = image::RgbImage::new(width, height);
            for y in 0..height {
                for x in 0..width {
                    let ray = [(x as f32 - cx) / fx, (y as f32 - cy) / fy, 1.0];
                    let p = [
                        rotation[0][0] * ray[0] + rotation[1][0] * ray[1] + rotation[2][0] * ray[2],
                        rotation[0][1] * ray[0] + rotation[1][1] * ray[1] + rotation[2][1] * ray[2],
                        rotation[0][2] * ray[0] + rotation[1][2] * ray[1] + rotation[2][2] * ray[2],
                    ];
                    let t = -center[1] / p[1];
                    let point = [
                        center[0] + p[0] * t,
                        center[1] + p[1] * t,
                        center[2] + p[2] * t,
                    ];
                    let mut luma = 40.0;
                    if let Some((centre, sigma)) = pool {
                        let d = ((point[0] - centre[0]).powi(2)
                            + (point[2] - centre[1]).powi(2))
                        .sqrt();
                        luma += 170.0 * (-d * d / (2.0 * sigma * sigma)).exp();
                    }
                    frame.put_pixel(x, y, image::Rgb([luma as u8; 3]));
                }
            }
            let name = format!("l_{index:02}.png");
            frame.save(dir.join(&name)).unwrap();
            evidence.cameras.push(CameraPose {
                name,
                split: if index % 2 == 0 { Split::Fit } else { Split::Holdout },
                center: *center,
                quaternion: quaternion(rotation),
                covariance: None,
                provenance: Provenance::Observed,
            });
        }
        evidence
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

    #[test]
    fn a_ground_pool_gives_its_lamp_position_and_radius() {
        let dir = workspace("pool");
        let pool = ([0.3f32, -0.2f32], 0.6f32);
        let evidence = capture(
            &dir,
            Some(pool),
            &[
                ([0.0, 2.0, 0.0], 0.0),
                ([0.6, 2.0, 0.4], 0.3),
                ([-0.4, 2.0, 0.2], -0.4),
            ],
        );
        let estimate = infer(&evidence, &dir, [0.0, 0.0, 0.0], [0.0, 1.0, 0.0])
            .expect("a pool is a lamp");
        let distance = ((estimate.position[0] - pool.0[0]).powi(2)
            + (estimate.position[2] - pool.0[1]).powi(2))
        .sqrt();
        assert!(distance < 0.8, "centre off by {distance} m: {estimate:?}");
        assert!(
            (estimate.radius_m - pool.1).abs() < 0.4,
            "radius {} vs {}: {estimate:?}",
            estimate.radius_m,
            pool.1
        );
        assert!(estimate.contrast > 4.0, "{estimate:?}");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_flat_floor_has_no_lamp() {
        let dir = workspace("flat");
        let evidence = capture(
            &dir,
            None,
            &[([0.0, 2.0, 0.0], 0.0), ([0.5, 2.0, 0.3], 0.2), ([-0.3, 2.0, 0.1], -0.2)],
        );
        let error = infer(&evidence, &dir, [0.0, 0.0, 0.0], [0.0, 1.0, 0.0])
            .expect_err("a flat floor is not a lamp");
        assert!(error.contains("no compact pool"), "{error}");
        let _ = std::fs::remove_dir_all(dir);
    }
}
