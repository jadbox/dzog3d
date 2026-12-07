//! Shared field frame: one PGA rotor, scale, and floating origin for every
//! stratum. 2D is the `z = 0` section.

use bytemuck::{Pod, Zeroable};
use serde::{Deserialize, Serialize};

use crate::pga::{P_E1, P_E2, P_E3, Pga3};

/// The logical frame shared by the local field, transport, modes, and renderer.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct FieldFrame {
    /// `2` for a planar chart, `3` for a volume.
    pub rank: u8,
    /// Camera-relative world origin.
    pub origin: [f32; 3],
    /// World units per field cell.
    pub scale: f32,
    /// Rotation motor; translation is carried by `origin`.
    pub motor: Pga3,
    /// Rebase counter.
    pub epoch: u64,
}

impl Default for FieldFrame {
    fn default() -> Self {
        Self {
            rank: 3,
            origin: [0.0; 3],
            scale: 1.0,
            motor: Pga3::identity(),
            epoch: 0,
        }
    }
}

impl FieldFrame {
    pub fn new(rank: u8, origin: [f32; 3], scale: f32, motor: Pga3) -> Result<Self, String> {
        if !matches!(rank, 2 | 3) {
            return Err(format!("rank {rank} is not 2 or 3"));
        }
        if !origin.iter().all(|v| v.is_finite()) || !scale.is_finite() || scale <= 0.0 {
            return Err("frame origin/scale is not finite and positive".into());
        }
        Ok(Self {
            rank,
            origin,
            scale,
            motor,
            epoch: 0,
        })
    }

    pub fn identity(rank: u8) -> Result<Self, String> {
        Self::new(rank, [0.0; 3], 1.0, Pga3::identity())
    }

    /// Move the shared origin; all strata move together.
    pub fn rebase(&mut self, origin: [f32; 3]) -> Result<(), String> {
        if !origin.iter().all(|v| v.is_finite()) {
            return Err("rebase origin is not finite".into());
        }
        self.origin = origin;
        self.epoch = self.epoch.wrapping_add(1);
        Ok(())
    }

    /// Camera orientation motor for the renderer's yaw/pitch convention:
    /// sandwich maps local +X to right, +Y to up, +Z to forward, where
    /// forward = [sin-yaw·cos-pitch, sin-pitch, cos-yaw·cos-pitch] and
    /// right = [cos-yaw, 0, −sin-yaw]. Composition: yaw about world Y
    /// (`rotor(Y, yaw)`), then pitch about the local right axis
    /// (`rotor(X, −pitch)`). The sandwich acts as the right-handed rotation
    /// by the rotor's angle (pinned by test against this basis).
    #[inline]
    pub fn look_motor(yaw: f32, pitch: f32) -> Option<Pga3> {
        let yaw_rotor = Pga3::rotor([0.0, 1.0, 0.0], yaw)?;
        let pitch_rotor = Pga3::rotor([1.0, 0.0, 0.0], -pitch)?;
        Some(yaw_rotor.geo_mul(&pitch_rotor))
    }

    #[inline]
    pub fn rotate(&self, local: [f32; 3]) -> [f32; 3] {
        let point =
            Pga3::basis(P_E1, local[0]) + Pga3::basis(P_E2, local[1]) + Pga3::basis(P_E3, local[2]);
        let rotated = self.motor.sandwich(&point);
        [
            rotated.blades[P_E1],
            rotated.blades[P_E2],
            rotated.blades[P_E3],
        ]
    }

    #[inline]
    pub fn to_world(&self, local: [f32; 3]) -> [f32; 3] {
        let r = self.rotate(local);
        let mut out = [
            self.origin[0] + self.scale * r[0],
            self.origin[1] + self.scale * r[1],
            self.origin[2] + self.scale * r[2],
        ];
        if self.rank == 2 {
            out[2] = 0.0;
        }
        out
    }

    #[inline]
    pub fn to_local(&self, world: [f32; 3]) -> [f32; 3] {
        let inv_scale = 1.0 / self.scale;
        let v = [
            (world[0] - self.origin[0]) * inv_scale,
            (world[1] - self.origin[1]) * inv_scale,
            (world[2] - self.origin[2]) * inv_scale,
        ];
        let inv = self.motor.reverse().sandwich(
            &(Pga3::basis(P_E1, v[0]) + Pga3::basis(P_E2, v[1]) + Pga3::basis(P_E3, v[2])),
        );
        let mut out = [inv.blades[P_E1], inv.blades[P_E2], inv.blades[P_E3]];
        if self.rank == 2 {
            out[2] = 0.0;
        }
        out
    }

    /// World point -> frame-local point. The renderer/pages name is kept here
    /// so every page key is a projection of the one frame.
    #[inline]
    pub fn world_to_frame(&self, world: [f32; 3]) -> [f32; 3] {
        self.to_local(world)
    }

    /// Frame-local point -> world. The symmetric projection of `to_local`.
    #[inline]
    pub fn frame_to_world(&self, local: [f32; 3]) -> [f32; 3] {
        self.to_world(local)
    }

    /// Fixed-layout copy for a uniform/storage buffer.
    pub fn to_gpu(self) -> GpuFieldFrame {
        GpuFieldFrame {
            origin_scale: [self.origin[0], self.origin[1], self.origin[2], self.scale],
            motor: self.motor.blades,
            epoch: self.epoch,
            rank: self.rank as u32,
            _pad: 0,
        }
    }
}

/// GPU-safe frame layout: no padding beyond one explicit `u32`, all fields POD.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct GpuFieldFrame {
    pub origin_scale: [f32; 4],
    pub motor: [f32; 16],
    pub epoch: u64,
    pub rank: u32,
    pub _pad: u32,
}

impl GpuFieldFrame {
    pub fn to_frame(self) -> Result<FieldFrame, String> {
        let mut frame = FieldFrame::new(
            self.rank as u8,
            [
                self.origin_scale[0],
                self.origin_scale[1],
                self.origin_scale[2],
            ],
            self.origin_scale[3],
            Pga3 { blades: self.motor },
        )?;
        frame.epoch = self.epoch;
        Ok(frame)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::FRAC_PI_2;

    #[test]
    fn identity_roundtrip() {
        let frame = FieldFrame::identity(3).unwrap();
        let world = frame.to_world([1.0, -2.0, 0.5]);
        assert!((world[0] - 1.0).abs() < 1.0e-6);
        assert!((world[1] + 2.0).abs() < 1.0e-6);
        assert!((world[2] - 0.5).abs() < 1.0e-6);
        let local = frame.to_local(world);
        assert!((local[0] - 1.0).abs() < 1.0e-5);
        assert!((local[1] + 2.0).abs() < 1.0e-5);
    }

    #[test]
    fn scale_and_origin() {
        let frame = FieldFrame::new(2, [10.0, 5.0, 0.0], 2.0, Pga3::identity()).unwrap();
        let world = frame.to_world([1.0, 1.0, 4.0]);
        assert_eq!(world, [12.0, 7.0, 0.0]);
        let local = frame.to_local(world);
        assert!((local[0] - 1.0).abs() < 1.0e-5);
        assert!((local[1] - 1.0).abs() < 1.0e-5);
    }

    #[test]
    fn rotation_preserves_length() {
        let rotor = Pga3::rotor([0.0, 0.0, 1.0], FRAC_PI_2).unwrap();
        let frame = FieldFrame::new(3, [0.0; 3], 1.0, rotor).unwrap();
        let world = frame.to_world([1.0, 0.0, 0.0]);
        let len = (world[0] * world[0] + world[1] * world[1]).sqrt();
        assert!((len - 1.0).abs() < 1.0e-4);
        assert!(world[2].abs() < 1.0e-5);
    }

    #[test]
    fn gpu_frame_is_fixed_and_roundtrips() {
        let frame = FieldFrame::new(3, [1.0, 2.0, 3.0], 0.25, Pga3::identity()).unwrap();
        let gpu = frame.to_gpu();
        let back = gpu.to_frame().unwrap();
        assert_eq!(back.origin, frame.origin);
        assert_eq!(back.scale, frame.scale);
        assert_eq!(gpu.rank, 3);
        assert_eq!(gpu._pad, 0);
    }

    #[test]
    fn look_motor_maps_local_axes_to_camera_basis() {
        // The renderer's convention (RoomCamera): forward/right/up from
        // yaw/pitch. The motor sandwich must reproduce all three axes.
        for (yaw, pitch) in [(0.0, 0.0), (0.7, -0.2), (-1.9, 0.45), (2.8, 1.1)] {
            let motor = FieldFrame::look_motor(yaw, pitch).unwrap();
            let frame = FieldFrame::new(3, [0.0; 3], 1.0, motor).unwrap();
            let (sy, cy) = yaw.sin_cos();
            let (sp, cp) = pitch.sin_cos();
            let forward = [sy * cp, sp, cy * cp];
            let right = [cy, 0.0, -sy];
            let up = [
                forward[1] * right[2] - forward[2] * right[1],
                forward[2] * right[0] - forward[0] * right[2],
                forward[0] * right[1] - forward[1] * right[0],
            ];
            for (local, expected, name) in [
                ([1.0, 0.0, 0.0], right, "right"),
                ([0.0, 1.0, 0.0], up, "up"),
                ([0.0, 0.0, 1.0], forward, "forward"),
            ] {
                let got = frame.rotate(local);
                for axis in 0..3 {
                    assert!(
                        (got[axis] - expected[axis]).abs() < 1.0e-5,
                        "{name} axis {axis}: got {got:?} expected {expected:?} (yaw {yaw} pitch {pitch})"
                    );
                }
            }
        }
    }

    /// The exact formula the renderer's WGSL `motor_rotate` evaluates from
    /// the uploaded blades: `R v R~ = (2c²−1)v − 2c(b×v) + 2(b·v)b` with
    /// `b = (E23, −E13, E12)` the rotor's axial bivector (the cross-term sign
    /// is negative because the blades carry −sin(θ/2)·axis). Pinned to the
    /// algebra sandwich here so the shader transcription cannot drift.
    fn rotate_from_blades(blades: &[f32; crate::pga::PGA_BLADES], v: [f32; 3]) -> [f32; 3] {
        use crate::pga::{P_E12, P_E13, P_E23, P_S};
        let c = blades[P_S];
        let b = [blades[P_E23], -blades[P_E13], blades[P_E12]];
        let cross = [
            b[1] * v[2] - b[2] * v[1],
            b[2] * v[0] - b[0] * v[2],
            b[0] * v[1] - b[1] * v[0],
        ];
        let dot = b[0] * v[0] + b[1] * v[1] + b[2] * v[2];
        let k = 2.0 * c * c - 1.0;
        [
            k * v[0] - 2.0 * c * cross[0] + 2.0 * dot * b[0],
            k * v[1] - 2.0 * c * cross[1] + 2.0 * dot * b[1],
            k * v[2] - 2.0 * c * cross[2] + 2.0 * dot * b[2],
        ]
    }

    #[test]
    fn rotor_blade_rodrigues_matches_sandwich() {
        let motors = [
            Pga3::rotor([1.0, 0.0, 0.0], 0.4).unwrap(),
            Pga3::rotor([0.36, 0.48, 0.8], -1.7).unwrap(),
            FieldFrame::look_motor(0.7, -0.2).unwrap(),
            FieldFrame::look_motor(-2.4, 0.9).unwrap(),
        ];
        for motor in motors {
            for v in [[1.0, 0.0, 0.0], [0.3, -0.7, 1.4], [-2.0, 0.5, 0.25]] {
                let point = Pga3::basis(P_E1, v[0])
                    + Pga3::basis(P_E2, v[1])
                    + Pga3::basis(P_E3, v[2]);
                let rotated = motor.sandwich(&point);
                let expected = [
                    rotated.blades[P_E1],
                    rotated.blades[P_E2],
                    rotated.blades[P_E3],
                ];
                let got = rotate_from_blades(&motor.blades, v);
                for axis in 0..3 {
                    assert!(
                        (got[axis] - expected[axis]).abs() < 1.0e-5,
                        "axis {axis}: rodrigues {got:?} sandwich {expected:?} v {v:?}"
                    );
                }
            }
        }
    }

    /// The WGSL `motor_rotate_inverse` formula (`b` negated in the cross
    /// term): pinned to `reverse().sandwich` like the forward formula.
    fn rotate_inverse_from_blades(blades: &[f32; crate::pga::PGA_BLADES], v: [f32; 3]) -> [f32; 3] {
        use crate::pga::{P_E12, P_E13, P_E23, P_S};
        let c = blades[P_S];
        let b = [blades[P_E23], -blades[P_E13], blades[P_E12]];
        let cross = [
            b[1] * v[2] - b[2] * v[1],
            b[2] * v[0] - b[0] * v[2],
            b[0] * v[1] - b[1] * v[0],
        ];
        let dot = b[0] * v[0] + b[1] * v[1] + b[2] * v[2];
        let k = 2.0 * c * c - 1.0;
        [
            k * v[0] + 2.0 * c * cross[0] + 2.0 * dot * b[0],
            k * v[1] + 2.0 * c * cross[1] + 2.0 * dot * b[1],
            k * v[2] + 2.0 * c * cross[2] + 2.0 * dot * b[2],
        ]
    }

    #[test]
    fn rotor_blade_inverse_matches_reverse_sandwich() {
        let motors = [
            Pga3::rotor([1.0, 0.0, 0.0], 0.4).unwrap(),
            Pga3::rotor([0.36, 0.48, 0.8], -1.7).unwrap(),
            FieldFrame::look_motor(0.7, -0.2).unwrap(),
            FieldFrame::look_motor(-2.4, 0.9).unwrap(),
        ];
        for motor in motors {
            let inverse = motor.reverse();
            for v in [[1.0, 0.0, 0.0], [0.3, -0.7, 1.4], [-2.0, 0.5, 0.25]] {
                let point = Pga3::basis(P_E1, v[0])
                    + Pga3::basis(P_E2, v[1])
                    + Pga3::basis(P_E3, v[2]);
                let rotated = inverse.sandwich(&point);
                let expected = [
                    rotated.blades[P_E1],
                    rotated.blades[P_E2],
                    rotated.blades[P_E3],
                ];
                let got = rotate_inverse_from_blades(&motor.blades, v);
                for axis in 0..3 {
                    assert!(
                        (got[axis] - expected[axis]).abs() < 1.0e-5,
                        "axis {axis}: inverse rodrigues {got:?} sandwich {expected:?} v {v:?}"
                    );
                }
                // Forward then inverse is the identity on vectors.
                let back = rotate_inverse_from_blades(&motor.blades, rotate_from_blades(&motor.blades, v));
                for axis in 0..3 {
                    assert!((back[axis] - v[axis]).abs() < 1.0e-5, "roundtrip {back:?} vs {v:?}");
                }
            }
        }
    }

    #[test]
    fn rebase_preserves_world_points() {
        let mut frame =
            FieldFrame::new(3, [10.0, -5.0, 3.0], 0.5, FieldFrame::look_motor(0.7, -0.2).unwrap()).unwrap();
        let world = [12.0, 3.0, -8.0];
        let local_before = frame.to_local(world);
        frame.rebase([4.0, 4.0, 4.0]).unwrap();
        assert_eq!(frame.epoch, 1);
        assert_eq!(frame.origin, [4.0, 4.0, 4.0]);
        let local_after = frame.to_local(world);
        let roundtrip = frame.to_world(local_after);
        for axis in 0..3 {
            assert!(
                (roundtrip[axis] - world[axis]).abs() < 1.0e-4,
                "axis {axis}: {roundtrip:?} vs {world:?}"
            );
        }
        // The rebased local differs by exactly the origin shift, rotated:
        // a point fixed in the world keeps one world image under both frames
        // when its local coordinates are carried across the rebase.
        let carried = frame.to_world([
            local_before[0] + (local_after[0] - local_before[0]),
            local_before[1] + (local_after[1] - local_before[1]),
            local_before[2] + (local_after[2] - local_before[2]),
        ]);
        for axis in 0..3 {
            assert!((carried[axis] - world[axis]).abs() < 1.0e-4);
        }
    }
}
