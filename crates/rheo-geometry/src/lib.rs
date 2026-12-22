//! Geometric estimation for ECRS.
//!
//! The first slice is a **conditional** 6×6 camera-pose covariance from the
//! reprojection Hessian at fixed 3-D points. It is not a full BA covariance:
//! point uncertainty and the gauge are not marginalized. The label matters;
//! full Schur-complement covariance is the next step.

pub mod ba;
pub mod primitives;
pub mod scale;

use rheo_evidence::{Evidence, PoseCovariance};

/// Compute a conditional 6×6 pose covariance for one camera.
///
/// Parameter order is `[rotation(3), translation(3)]`. The camera is perturbed
/// as `R' = exp(δω) R`, `C' = C + δt`, so the reported rotation block is the
/// local camera rotation. Points are fixed at their evidence values.
pub fn pose_covariance(evidence: &Evidence, camera_name: &str) -> Result<PoseCovariance, String> {
    let intrinsics = evidence
        .intrinsics
        .ok_or("pose covariance: evidence has no intrinsics")?;
    let camera = evidence
        .cameras
        .iter()
        .find(|camera| camera.name == camera_name)
        .ok_or_else(|| format!("pose covariance: no camera {camera_name}"))?;
    let rotation = quaternion_rotation(camera.quaternion);
    let mut hessian = [[0.0f64; 6]; 6];
    let mut residual_sum = 0.0f64;
    let mut count = 0usize;
    for point in evidence.points.iter() {
        for observation in &point.observations {
            if observation.camera != camera_name {
                continue;
            }
            let delta = [
                point.xyz[0] - camera.center[0],
                point.xyz[1] - camera.center[1],
                point.xyz[2] - camera.center[2],
            ];
            let p = [
                rotation[0][0] * delta[0] + rotation[0][1] * delta[1] + rotation[0][2] * delta[2],
                rotation[1][0] * delta[0] + rotation[1][1] * delta[1] + rotation[1][2] * delta[2],
                rotation[2][0] * delta[0] + rotation[2][1] * delta[1] + rotation[2][2] * delta[2],
            ];
            if p[2] <= 1.0e-6 {
                continue;
            }
            let u = intrinsics.fx * p[0] / p[2] + intrinsics.cx;
            let v = intrinsics.fy * p[1] / p[2] + intrinsics.cy;
            let residual = [u - observation.uv[0], v - observation.uv[1]];
            let norm = residual[0].hypot(residual[1]) as f64;
            let weight = if norm <= 1.5 { 1.0 } else { 1.5 / norm };
            residual_sum += weight * norm * norm;
            count += 1;
            // d(u,v)/d(p)
            let du_dp = [
                intrinsics.fx / p[2],
                0.0,
                -intrinsics.fx * p[0] / (p[2] * p[2]),
            ];
            let dv_dp = [
                0.0,
                intrinsics.fy / p[2],
                -intrinsics.fy * p[1] / (p[2] * p[2]),
            ];
            // dp/dω = -[p]_x, dp/dt = -R
            let skew = [[0.0, -p[2], p[1]], [p[2], 0.0, -p[0]], [-p[1], p[0], 0.0]];
            for row in 0..2 {
                let gradient = if row == 0 { du_dp } else { dv_dp };
                let mut jacobian = [0.0f64; 6];
                for axis in 0..3 {
                    jacobian[axis] = -(gradient[0] * skew[0][axis]
                        + gradient[1] * skew[1][axis]
                        + gradient[2] * skew[2][axis]) as f64;
                }
                for axis in 0..3 {
                    jacobian[3 + axis] = -(gradient[0] * rotation[0][axis]
                        + gradient[1] * rotation[1][axis]
                        + gradient[2] * rotation[2][axis])
                        as f64;
                }
                for a in 0..6 {
                    for b in 0..6 {
                        hessian[a][b] += weight * jacobian[a] * jacobian[b];
                    }
                }
            }
        }
    }
    if count < 3 {
        return Err(format!(
            "pose covariance: only {count} observations for {camera_name}"
        ));
    }
    let sigma2 = (residual_sum / (2.0 * count as f64 - 6.0).max(1.0)).max(1.0);
    let inverse = invert6(&hessian).ok_or("pose covariance: singular Hessian")?;
    let mut covariance = [[0.0f32; 6]; 6];
    let scale = evidence.gauge.scale_m_per_unit as f64;
    for (row, output) in covariance.iter_mut().enumerate() {
        for (column, value) in output.iter_mut().enumerate() {
            let unit = if row >= 3 && column >= 3 {
                scale * scale
            } else if (row >= 3) != (column >= 3) {
                scale
            } else {
                1.0
            };
            *value = (inverse[row][column] * sigma2 * unit) as f32;
        }
    }
    Ok(PoseCovariance {
        rotation: [
            covariance[0][0],
            covariance[0][1],
            covariance[0][2],
            covariance[1][0],
            covariance[1][1],
            covariance[1][2],
            covariance[2][0],
            covariance[2][1],
            covariance[2][2],
        ],
        translation: [
            covariance[3][3],
            covariance[3][4],
            covariance[3][5],
            covariance[4][3],
            covariance[4][4],
            covariance[4][5],
            covariance[5][3],
            covariance[5][4],
            covariance[5][5],
        ],
        rotation_translation: [
            covariance[0][3],
            covariance[0][4],
            covariance[0][5],
            covariance[1][3],
            covariance[1][4],
            covariance[1][5],
            covariance[2][3],
            covariance[2][4],
            covariance[2][5],
        ],
    })
}

pub(crate) fn quaternion_rotation(q: [f32; 4]) -> [[f32; 3]; 3] {
    let [w, x, y, z] = q;
    [
        [
            1.0 - 2.0 * (y * y + z * z),
            2.0 * (x * y - w * z),
            2.0 * (x * z + w * y),
        ],
        [
            2.0 * (x * y + w * z),
            1.0 - 2.0 * (x * x + z * z),
            2.0 * (y * z - w * x),
        ],
        [
            2.0 * (x * z - w * y),
            2.0 * (y * z + w * x),
            1.0 - 2.0 * (x * x + y * y),
        ],
    ]
}

fn invert6(matrix: &[[f64; 6]; 6]) -> Option<[[f64; 6]; 6]> {
    let mut a = *matrix;
    let mut inverse = [[0.0; 6]; 6];
    for (index, row) in inverse.iter_mut().enumerate() {
        row[index] = 1.0;
    }
    for column in 0..6 {
        let pivot = (column..6).max_by(|&left, &right| {
            a[left][column]
                .abs()
                .partial_cmp(&a[right][column].abs())
                .unwrap()
        })?;
        if a[pivot][column].abs() < 1.0e-12 {
            return None;
        }
        if pivot != column {
            a.swap(pivot, column);
            inverse.swap(pivot, column);
        }
        let scale = a[column][column];
        for value in &mut a[column] {
            *value /= scale;
        }
        for value in &mut inverse[column] {
            *value /= scale;
        }
        for row in 0..6 {
            if row == column {
                continue;
            }
            let factor = a[row][column];
            for index in 0..6 {
                a[row][index] -= factor * a[column][index];
                inverse[row][index] -= factor * inverse[column][index];
            }
        }
    }
    Some(inverse)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rheo_evidence::{
        CameraIntrinsics, CameraPose, EvidenceObservation, EvidencePoint, Gauge, Provenance, Split,
    };

    fn evidence() -> Evidence {
        let mut evidence = Evidence::new(
            "test",
            "test",
            Gauge {
                scale_m_per_unit: 1.0,
                camera_height_m: 1.6,
            },
        );
        evidence.intrinsics = Some(CameraIntrinsics {
            width: 100,
            height: 100,
            fx: 100.0,
            fy: 100.0,
            cx: 50.0,
            cy: 50.0,
        });
        evidence.cameras.push(CameraPose {
            name: "fit".into(),
            split: Split::Fit,
            center: [0.0; 3],
            quaternion: [1.0, 0.0, 0.0, 0.0],
            covariance: None,
            provenance: Provenance::Observed,
        });
        for (x, y, z) in [
            (0.0, 0.0, 10.0),
            (1.0, 0.0, 10.0),
            (0.0, 1.0, 10.0),
            (1.0, 1.0, 11.0),
        ] {
            evidence.points.push(EvidencePoint {
                xyz: [x as f32, y as f32, z],
                rgb: [0; 3],
                covariance: None,
                observations: vec![EvidenceObservation {
                    camera: "fit".into(),
                    uv: [100.0 * x / z + 50.0, 100.0 * y / z + 50.0],
                }],
                reprojection_error: None,
                normal: None,
                provenance: Provenance::Observed,
            });
        }
        evidence
    }

    #[test]
    fn conditional_pose_covariance_is_finite() {
        let evidence = evidence();
        let covariance = pose_covariance(&evidence, "fit").unwrap();
        let trace = covariance.rotation.iter().step_by(4).sum::<f32>()
            + covariance.translation.iter().step_by(4).sum::<f32>();
        assert!(trace.is_finite() && trace > 0.0, "{trace}");
    }

    #[test]
    fn a_missing_camera_is_rejected() {
        assert!(pose_covariance(&evidence(), "missing").is_err());
    }
}
