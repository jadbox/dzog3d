//! One PGA versor between the evidence frame and the fitted scene frame.
//!
//! The seed's p-sets live in the observed camera frame; the fitted scene lives
//! in the render frame. A registration is a single even PGA element: a rotor
//! plus a translator. Applying it to the seed's atoms and motors moves the
//! whole evidence complex into the scene frame without a second transform
//! channel.

use rheo_algebra::Pga3;
use serde::{Deserialize, Serialize};

use crate::implicate::{ImplicateSeed, SeedBounds};

/// A camera pose in one frame: position, yaw and pitch.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct CameraPose {
    pub position: [f32; 3],
    pub yaw: f32,
    pub pitch: f32,
}

impl CameraPose {
    pub fn new(position: [f32; 3], yaw: f32, pitch: f32) -> Self {
        Self {
            position,
            yaw,
            pitch,
        }
    }

    pub fn basis(self) -> ([f32; 3], [f32; 3], [f32; 3]) {
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        let forward = [sy * cp, sp, cy * cp];
        let mut right = [forward[2], 0.0, -forward[0]];
        let length = (right[0] * right[0] + right[2] * right[2]).sqrt();
        if length > 1.0e-6 {
            right = [right[0] / length, 0.0, right[2] / length];
        }
        let up = cross(forward, right);
        (right, up, forward)
    }
}

/// The one registration: `x_scene = R x_evidence + t`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct FrameVersor {
    /// Quaternion `(x, y, z, w)`.
    pub rotor: [f32; 4],
    pub translation: [f32; 3],
}

impl Default for FrameVersor {
    fn default() -> Self {
        Self::identity()
    }
}

impl FrameVersor {
    pub fn identity() -> Self {
        Self {
            rotor: [0.0, 0.0, 0.0, 1.0],
            translation: [0.0; 3],
        }
    }

    /// Build the versor that carries the evidence camera to the scene camera.
    pub fn from_cameras(evidence: CameraPose, scene: CameraPose) -> Self {
        let (er, eu, ef) = evidence.basis();
        let (sr, su, sf) = scene.basis();
        // R = B_scene · B_evidenceᵀ. Row i is scene axis i dotted with each
        // evidence axis; this is the rotation, not its transpose.
        let rotation = [
            [
                sr[0] * er[0] + su[0] * eu[0] + sf[0] * ef[0],
                sr[0] * er[1] + su[0] * eu[1] + sf[0] * ef[1],
                sr[0] * er[2] + su[0] * eu[2] + sf[0] * ef[2],
            ],
            [
                sr[1] * er[0] + su[1] * eu[0] + sf[1] * ef[0],
                sr[1] * er[1] + su[1] * eu[1] + sf[1] * ef[1],
                sr[1] * er[2] + su[1] * eu[2] + sf[1] * ef[2],
            ],
            [
                sr[2] * er[0] + su[2] * eu[0] + sf[2] * ef[0],
                sr[2] * er[1] + su[2] * eu[1] + sf[2] * ef[1],
                sr[2] * er[2] + su[2] * eu[2] + sf[2] * ef[2],
            ],
        ];
        let rotor = quat_from_matrix(rotation);
        let rotated = rotate(rotor, evidence.position);
        let translation = [
            scene.position[0] - rotated[0],
            scene.position[1] - rotated[1],
            scene.position[2] - rotated[2],
        ];
        Self {
            rotor: normalize4(rotor),
            translation,
        }
    }

    pub fn apply_point(&self, point: [f32; 3]) -> [f32; 3] {
        let rotated = rotate(self.rotor, point);
        [
            rotated[0] + self.translation[0],
            rotated[1] + self.translation[1],
            rotated[2] + self.translation[2],
        ]
    }

    pub fn apply_normal(&self, normal: [f32; 3]) -> [f32; 3] {
        rotate(self.rotor, normal)
    }

    /// Transform a plane `n·x + d = 0`. The normal rotates; the offset picks up
    /// the translation: `d' = d - n'·t`.
    pub fn apply_plane(&self, normal: [f32; 3], offset: f32) -> ([f32; 3], f32) {
        let normal = self.apply_normal(normal);
        let offset = offset
            - (normal[0] * self.translation[0]
                + normal[1] * self.translation[1]
                + normal[2] * self.translation[2]);
        (normal, offset)
    }

    pub fn inverse(&self) -> Self {
        let rotor = [
            -self.rotor[0],
            -self.rotor[1],
            -self.rotor[2],
            self.rotor[3],
        ];
        let rotated = rotate(rotor, self.translation);
        Self {
            rotor,
            translation: [-rotated[0], -rotated[1], -rotated[2]],
        }
    }

    /// The same registration as an even PGA element `T · R`.
    pub fn as_pga(&self) -> Option<Pga3> {
        let [x, y, z, w] = self.rotor;
        let length = (x * x + y * y + z * z).sqrt();
        let rotor = if length <= 1.0e-8 {
            Pga3::identity()
        } else {
            let axis = [x / length, y / length, z / length];
            let angle = 2.0 * w.clamp(-1.0, 1.0).acos();
            Pga3::rotor(axis, angle)?
        };
        let translator = Pga3::translator(self.translation)?;
        Some(translator.geo_mul(&rotor))
    }

    /// Move one seed into the scene frame: atoms, planes, motors and bounds.
    pub fn apply_seed(&self, seed: &ImplicateSeed) -> ImplicateSeed {
        let mut out = seed.clone();
        for atom in &mut out.atoms {
            atom.position = self.apply_point(atom.position);
            let (normal, offset) = self.apply_plane(atom.plane.normal, atom.plane.offset);
            atom.plane.normal = normal;
            atom.plane.offset = offset;
        }
        for motor in &mut out.motors {
            motor.translation = self.apply_normal(motor.translation);
            motor.rotor = normalize4(quat_mul(
                self.rotor,
                quat_mul(
                    motor.rotor,
                    [
                        -self.rotor[0],
                        -self.rotor[1],
                        -self.rotor[2],
                        self.rotor[3],
                    ],
                ),
            ));
        }
        let mut min = [f32::INFINITY; 3];
        let mut max = [f32::NEG_INFINITY; 3];
        for corner in 0..8 {
            let point = [
                if corner & 1 == 0 {
                    seed.bounds.min[0]
                } else {
                    seed.bounds.max[0]
                },
                if corner & 2 == 0 {
                    seed.bounds.min[1]
                } else {
                    seed.bounds.max[1]
                },
                if corner & 4 == 0 {
                    seed.bounds.min[2]
                } else {
                    seed.bounds.max[2]
                },
            ];
            let point = self.apply_point(point);
            for axis in 0..3 {
                min[axis] = min[axis].min(point[axis]);
                max[axis] = max[axis].max(point[axis]);
            }
        }
        out.bounds = SeedBounds::new(min, max).unwrap_or(seed.bounds);
        out
    }
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn rotate(q: [f32; 4], v: [f32; 3]) -> [f32; 3] {
    let [x, y, z, w] = q;
    let t = [
        2.0 * (y * v[2] - z * v[1]),
        2.0 * (z * v[0] - x * v[2]),
        2.0 * (x * v[1] - y * v[0]),
    ];
    [
        v[0] + w * t[0] + (y * t[2] - z * t[1]),
        v[1] + w * t[1] + (z * t[0] - x * t[2]),
        v[2] + w * t[2] + (x * t[1] - y * t[0]),
    ]
}

fn quat_mul(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    [
        a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1],
        a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
        a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3],
        a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2],
    ]
}

fn normalize4(q: [f32; 4]) -> [f32; 4] {
    let length = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
    if !length.is_finite() || length <= 1.0e-9 {
        [0.0, 0.0, 0.0, 1.0]
    } else {
        [q[0] / length, q[1] / length, q[2] / length, q[3] / length]
    }
}

fn quat_from_matrix(m: [[f32; 3]; 3]) -> [f32; 4] {
    let trace = m[0][0] + m[1][1] + m[2][2];
    if trace > 0.0 {
        let s = (trace + 1.0).sqrt() * 2.0;
        [
            (m[2][1] - m[1][2]) / s,
            (m[0][2] - m[2][0]) / s,
            (m[1][0] - m[0][1]) / s,
            0.25 * s,
        ]
    } else if m[0][0] > m[1][1] && m[0][0] > m[2][2] {
        let s = (1.0 + m[0][0] - m[1][1] - m[2][2]).sqrt() * 2.0;
        [
            0.25 * s,
            (m[0][1] + m[1][0]) / s,
            (m[0][2] + m[2][0]) / s,
            (m[2][1] - m[1][2]) / s,
        ]
    } else if m[1][1] > m[2][2] {
        let s = (1.0 + m[1][1] - m[0][0] - m[2][2]).sqrt() * 2.0;
        [
            (m[0][1] + m[1][0]) / s,
            0.25 * s,
            (m[1][2] + m[2][1]) / s,
            (m[0][2] - m[2][0]) / s,
        ]
    } else {
        let s = (1.0 + m[2][2] - m[0][0] - m[1][1]).sqrt() * 2.0;
        [
            (m[0][2] + m[2][0]) / s,
            (m[1][2] + m[2][1]) / s,
            0.25 * s,
            (m[1][0] - m[0][1]) / s,
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::implicate::{ImplicateSeed, SeedAtom, SeedHeat, SeedMaterial, SeedPlane};
    use crate::provenance::Origin;

    #[test]
    fn identity_leaves_points_and_planes() {
        let frame = FrameVersor::identity();
        assert_eq!(frame.apply_point([1.0, 2.0, 3.0]), [1.0, 2.0, 3.0]);
        let (n, d) = frame.apply_plane([0.0, 1.0, 0.0], -1.0);
        assert_eq!(n, [0.0, 1.0, 0.0]);
        assert_eq!(d, -1.0);
    }

    #[test]
    fn translation_moves_plane_offset() {
        let frame = FrameVersor {
            rotor: [0.0, 0.0, 0.0, 1.0],
            translation: [0.0, 2.0, 0.0],
        };
        let (n, d) = frame.apply_plane([0.0, 1.0, 0.0], -1.0);
        assert_eq!(n, [0.0, 1.0, 0.0]);
        assert!((d + 3.0).abs() < 1.0e-5);
    }

    #[test]
    fn camera_registration_maps_evidence_camera_to_scene_camera() {
        let evidence = CameraPose::new([1.0, 0.5, -2.0], 0.4, -0.1);
        let scene = CameraPose::new([-3.0, 1.2, 4.0], 1.1, 0.05);
        let frame = FrameVersor::from_cameras(evidence, scene);
        let mapped = frame.apply_point(evidence.position);
        for axis in 0..3 {
            assert!((mapped[axis] - scene.position[axis]).abs() < 1.0e-4);
        }
        let ef = evidence.basis().2;
        let sf = scene.basis().2;
        let rotated = frame.apply_normal(ef);
        eprintln!(
            "ef {:?} sf {:?} rotated {:?} rotor {:?}",
            ef, sf, rotated, frame.rotor
        );
        for axis in 0..3 {
            assert!((rotated[axis] - sf[axis]).abs() < 1.0e-4);
        }
    }

    #[test]
    fn inverse_round_trips_points() {
        let frame = FrameVersor::from_cameras(
            CameraPose::new([1.0, 2.0, 3.0], 0.3, -0.2),
            CameraPose::new([-2.0, 0.5, 1.0], 1.4, 0.1),
        );
        let point = [0.5, -1.0, 2.0];
        let round = frame.inverse().apply_point(frame.apply_point(point));
        for axis in 0..3 {
            assert!((round[axis] - point[axis]).abs() < 1.0e-4);
        }
    }

    #[test]
    fn seed_atoms_and_motors_transform() {
        let bounds = SeedBounds::new([0.0; 3], [4.0; 3]).unwrap();
        let mut seed = ImplicateSeed::new(0.5, bounds, 3, [1u8; 32]).unwrap();
        let material = seed
            .push_material(SeedMaterial {
                albedo: [0.4, 0.4, 0.4],
                roughness: 0.8,
                form: 0,
                weight: 1.0,
            })
            .unwrap();
        seed.push_atom(SeedAtom {
            position: [1.0, 2.0, 3.0],
            plane: SeedPlane::new([0.0, 1.0, 0.0], -2.0, 1.0, 0.0).unwrap(),
            distinction: [1.0, 1.0, 0.0, 1.0],
            heat: SeedHeat::new(0.1, 0.1, 0.0, 0.1).unwrap(),
            scale: 0,
            material,
            provenance: Origin::Observed,
            observations: 3,
            residual: 0.01,
        })
        .unwrap();
        seed.push_motor(
            crate::implicate::SeedMotor::new([1.0, 0.0, 0.0], [0.0, 0.0, 0.0, 1.0], 2.0, 2)
                .unwrap(),
        )
        .unwrap();
        let frame = FrameVersor {
            rotor: [0.0, 0.0, 0.0, 1.0],
            translation: [1.0, 0.0, 0.0],
        };
        let moved = frame.apply_seed(&seed);
        assert_eq!(moved.atoms[0].position, [2.0, 2.0, 3.0]);
        assert_eq!(moved.motors[0].translation, [1.0, 0.0, 0.0]);
        assert_eq!(moved.bounds.min[0], 1.0);
    }

    #[test]
    fn pga_is_an_even_element() {
        let frame = FrameVersor::from_cameras(
            CameraPose::new([0.0; 3], 0.0, 0.0),
            CameraPose::new([1.0, 2.0, 3.0], 0.5, 0.1),
        );
        let pga = frame.as_pga().unwrap();
        assert!(pga.blades[0].is_finite());
        assert!(pga.norm() > 0.0);
    }
}
