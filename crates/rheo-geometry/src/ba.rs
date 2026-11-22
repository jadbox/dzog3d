//! Full BA Schur-complement covariance on fit-only evidence.
//!
//! Variables are camera poses (6 local DOF) and points (3). The gauge is
//! explicit: the first fit camera and the first point are fixed. Point blocks
//! are marginalized with the Schur complement, so the camera covariance
//! includes point uncertainty in that gauge. This is a Gauss-Newton/Laplace
//! covariance, not a posterior sample.

use std::collections::BTreeMap;

use rheo_evidence::{Evidence, PoseCovariance, Split};

use crate::quaternion_rotation;

/// One camera's covariance; the gauge camera is `None`.
#[derive(Clone, Debug)]
pub struct CameraCovariance {
    pub name: String,
    pub covariance: Option<PoseCovariance>,
}

/// BA covariance result.
#[derive(Clone, Debug)]
pub struct BaCovariance {
    pub gauge_camera: String,
    pub gauge_point: usize,
    pub cameras: Vec<CameraCovariance>,
    pub points: usize,
    pub observations: usize,
}

/// Compute the full BA camera covariance with point blocks marginalized.
pub fn ba_covariance(evidence: &Evidence) -> Result<BaCovariance, String> {
    let intrinsics = evidence
        .intrinsics
        .ok_or("ba covariance: evidence has no intrinsics")?;
    let fit_cameras: Vec<_> = evidence
        .cameras
        .iter()
        .filter(|camera| camera.split == Split::Fit)
        .collect();
    if fit_cameras.len() < 2 {
        return Err("ba covariance: at least two fit cameras are required".into());
    }
    if evidence.points.is_empty() {
        return Err("ba covariance: no points".into());
    }
    let gauge_camera = fit_cameras[0].name.clone();
    let mut camera_var = BTreeMap::new();
    for (index, camera) in fit_cameras.iter().enumerate().skip(1) {
        camera_var.insert(camera.name.as_str(), index - 1);
    }
    let camera_count = fit_cameras.len() - 1;
    let points = evidence.points.len();
    let mut hcc = vec![[[0.0f64; 6]; 6]; camera_count];
    let mut hpp = vec![[[0.0f64; 3]; 3]; points];
    let mut hcp: Vec<Vec<(usize, [[f64; 3]; 6])>> = vec![Vec::new(); points];
    let mut residual_sum = 0.0f64;
    let mut observations = 0usize;

    for (point_index, point) in evidence.points.iter().enumerate() {
        for observation in &point.observations {
            let Some(camera) = fit_cameras
                .iter()
                .find(|camera| camera.name == observation.camera)
            else {
                continue;
            };
            let Some((pose_jacobian, point_jacobian, residual)) =
                observation_jacobian(camera, point.xyz, intrinsics, observation.uv)
            else {
                continue;
            };
            let norm = residual[0].hypot(residual[1]) as f64;
            let weight = if norm <= 1.5 { 1.0 } else { 1.5 / norm };
            residual_sum += weight * norm * norm;
            observations += 1;
            if let Some(&variable) = camera_var.get(camera.name.as_str()) {
                for row in 0..6 {
                    for column in 0..6 {
                        hcc[variable][row][column] +=
                            weight * pose_jacobian[0][row] * pose_jacobian[0][column]
                                + weight * pose_jacobian[1][row] * pose_jacobian[1][column];
                    }
                }
            }
            if point_index == 0 {
                continue;
            }
            for row in 0..3 {
                for column in 0..3 {
                    hpp[point_index][row][column] +=
                        weight * point_jacobian[0][row] * point_jacobian[0][column]
                            + weight * point_jacobian[1][row] * point_jacobian[1][column];
                }
            }
            if let Some(&variable) = camera_var.get(camera.name.as_str()) {
                let mut block = [[0.0f64; 3]; 6];
                for row in 0..6 {
                    for column in 0..3 {
                        block[row][column] = weight
                            * (pose_jacobian[0][row] * point_jacobian[0][column]
                                + pose_jacobian[1][row] * point_jacobian[1][column]);
                    }
                }
                hcp[point_index].push((variable, block));
            }
        }
    }
    if observations < 7 {
        return Err("ba covariance: fewer than 7 fit observations".into());
    }
    let mut schur = vec![vec![0.0f64; camera_count * 6]; camera_count * 6];
    for (variable, block) in hcc.iter().enumerate() {
        for row in 0..6 {
            for column in 0..6 {
                schur[variable * 6 + row][variable * 6 + column] = block[row][column];
            }
        }
    }
    for point_index in 1..points {
        let Some(inverse) =
            invert3(&hpp[point_index]).ok_or("ba covariance: singular point block")?
        else {
            continue;
        };
        let terms = &hcp[point_index];
        for (variable_a, block_a) in terms {
            let mut left = [[0.0f64; 3]; 6];
            for row in 0..6 {
                for column in 0..3 {
                    left[row][column] = (0..3).map(|k| block_a[row][k] * inverse[k][column]).sum();
                }
            }
            for (variable_b, block_b) in terms {
                for row in 0..6 {
                    for column in 0..6 {
                        let value = (0..3)
                            .map(|k| left[row][k] * block_b[column][k])
                            .sum::<f64>();
                        schur[variable_a * 6 + row][variable_b * 6 + column] -= value;
                    }
                }
            }
        }
    }
    let scale = evidence.gauge.scale_m_per_unit as f64;
    let sigma2 = (residual_sum / (2.0 * observations as f64 - 7.0).max(1.0)).max(1.0);
    let inverse = invert_dense(&schur).ok_or("ba covariance: singular Schur complement")?;
    let mut cameras = Vec::new();
    for camera in &evidence.cameras {
        if camera.split != Split::Fit {
            continue;
        }
        if camera.name == gauge_camera {
            cameras.push(CameraCovariance {
                name: camera.name.clone(),
                covariance: None,
            });
            continue;
        }
        let variable = *camera_var
            .get(camera.name.as_str())
            .ok_or("ba covariance: camera index")?;
        let mut block = [[0.0f64; 6]; 6];
        for row in 0..6 {
            for column in 0..6 {
                block[row][column] = inverse[variable * 6 + row][variable * 6 + column];
            }
        }
        cameras.push(CameraCovariance {
            name: camera.name.clone(),
            covariance: Some(build_covariance(block, sigma2, scale)),
        });
    }
    Ok(BaCovariance {
        gauge_camera,
        gauge_point: 0,
        cameras,
        points,
        observations,
    })
}

fn observation_jacobian(
    camera: &rheo_evidence::CameraPose,
    xyz: [f32; 3],
    intrinsics: rheo_evidence::CameraIntrinsics,
    uv: [f32; 2],
) -> Option<([[f64; 6]; 2], [[f64; 3]; 2], [f32; 2])> {
    let rotation = quaternion_rotation(camera.quaternion);
    let delta = [
        xyz[0] - camera.center[0],
        xyz[1] - camera.center[1],
        xyz[2] - camera.center[2],
    ];
    let p = [
        rotation[0][0] * delta[0] + rotation[0][1] * delta[1] + rotation[0][2] * delta[2],
        rotation[1][0] * delta[0] + rotation[1][1] * delta[1] + rotation[1][2] * delta[2],
        rotation[2][0] * delta[0] + rotation[2][1] * delta[1] + rotation[2][2] * delta[2],
    ];
    if p[2] <= 1.0e-6 {
        return None;
    }
    let u = intrinsics.fx * p[0] / p[2] + intrinsics.cx;
    let v = intrinsics.fy * p[1] / p[2] + intrinsics.cy;
    let residual = [u - uv[0], v - uv[1]];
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
    let skew = [[0.0, -p[2], p[1]], [p[2], 0.0, -p[0]], [-p[1], p[0], 0.0]];
    let mut pose = [[0.0f64; 6]; 2];
    let mut point = [[0.0f64; 3]; 2];
    for row in 0..2 {
        let gradient = if row == 0 { du_dp } else { dv_dp };
        for axis in 0..3 {
            pose[row][axis] = -(gradient[0] * skew[0][axis]
                + gradient[1] * skew[1][axis]
                + gradient[2] * skew[2][axis]) as f64;
            pose[row][3 + axis] = -(gradient[0] * rotation[0][axis]
                + gradient[1] * rotation[1][axis]
                + gradient[2] * rotation[2][axis]) as f64;
            point[row][axis] = (gradient[0] * rotation[0][axis]
                + gradient[1] * rotation[1][axis]
                + gradient[2] * rotation[2][axis]) as f64;
        }
    }
    Some((pose, point, residual))
}

fn build_covariance(block: [[f64; 6]; 6], sigma2: f64, scale: f64) -> PoseCovariance {
    let value = |row: usize, column: usize| {
        let unit = if row >= 3 && column >= 3 {
            scale * scale
        } else if (row >= 3) != (column >= 3) {
            scale
        } else {
            1.0
        };
        (block[row][column] * sigma2 * unit) as f32
    };
    PoseCovariance {
        rotation: [
            value(0, 0),
            value(0, 1),
            value(0, 2),
            value(1, 0),
            value(1, 1),
            value(1, 2),
            value(2, 0),
            value(2, 1),
            value(2, 2),
        ],
        translation: [
            value(3, 3),
            value(3, 4),
            value(3, 5),
            value(4, 3),
            value(4, 4),
            value(4, 5),
            value(5, 3),
            value(5, 4),
            value(5, 5),
        ],
        rotation_translation: [
            value(0, 3),
            value(0, 4),
            value(0, 5),
            value(1, 3),
            value(1, 4),
            value(1, 5),
            value(2, 3),
            value(2, 4),
            value(2, 5),
        ],
    }
}

fn invert3(matrix: &[[f64; 3]; 3]) -> Option<Option<[[f64; 3]; 3]>> {
    let determinant = matrix[0][0] * (matrix[1][1] * matrix[2][2] - matrix[1][2] * matrix[2][1])
        - matrix[0][1] * (matrix[1][0] * matrix[2][2] - matrix[1][2] * matrix[2][0])
        + matrix[0][2] * (matrix[1][0] * matrix[2][1] - matrix[1][1] * matrix[2][0]);
    if determinant.abs() < 1.0e-12 {
        return Some(None);
    }
    let inverse = [
        [
            (matrix[1][1] * matrix[2][2] - matrix[1][2] * matrix[2][1]) / determinant,
            (matrix[0][2] * matrix[2][1] - matrix[0][1] * matrix[2][2]) / determinant,
            (matrix[0][1] * matrix[1][2] - matrix[0][2] * matrix[1][1]) / determinant,
        ],
        [
            (matrix[1][2] * matrix[2][0] - matrix[1][0] * matrix[2][2]) / determinant,
            (matrix[0][0] * matrix[2][2] - matrix[0][2] * matrix[2][0]) / determinant,
            (matrix[0][2] * matrix[1][0] - matrix[0][0] * matrix[1][2]) / determinant,
        ],
        [
            (matrix[1][0] * matrix[2][1] - matrix[1][1] * matrix[2][0]) / determinant,
            (matrix[0][1] * matrix[2][0] - matrix[0][0] * matrix[2][1]) / determinant,
            (matrix[0][0] * matrix[1][1] - matrix[0][1] * matrix[1][0]) / determinant,
        ],
    ];
    Some(Some(inverse))
}

fn invert_dense(matrix: &[Vec<f64>]) -> Option<Vec<Vec<f64>>> {
    let n = matrix.len();
    let mut a: Vec<Vec<f64>> = matrix.to_vec();
    let mut inverse = vec![vec![0.0; n]; n];
    for (index, row) in inverse.iter_mut().enumerate() {
        row[index] = 1.0;
    }
    for column in 0..n {
        let pivot = (column..n).max_by(|&left, &right| {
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
        for row in 0..n {
            if row == column {
                continue;
            }
            let factor = a[row][column];
            for index in 0..n {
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

    #[test]
    fn dense_inverse_is_identity_for_identity() {
        let identity = vec![
            vec![1.0, 0.0, 0.0],
            vec![0.0, 1.0, 0.0],
            vec![0.0, 0.0, 1.0],
        ];
        assert_eq!(invert_dense(&identity).unwrap(), identity);
    }

    #[test]
    fn point_block_inverse_is_correct() {
        let matrix = [[4.0, 1.0, 0.0], [1.0, 3.0, 1.0], [0.0, 1.0, 2.0]];
        let inverse = invert3(&matrix).unwrap().unwrap();
        let mut product = [[0.0; 3]; 3];
        for row in 0..3 {
            for column in 0..3 {
                product[row][column] = (0..3).map(|k| matrix[row][k] * inverse[k][column]).sum();
            }
        }
        for row in 0..3 {
            for column in 0..3 {
                let expected = if row == column { 1.0 } else { 0.0 };
                assert!((product[row][column] - expected).abs() < 1.0e-9);
            }
        }
    }
}
