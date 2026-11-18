//! Colored optical media and shadow transmittance.
//!
//! A field of per-cell RGB extinction. Shadows are Beer-Lambert integrals
//! through this field: no shadow map, no per-game occlusion branch. The demo's
//! wavy glass sphere is just a time-varying optical field plus a refractive
//! surface.

use serde::{Deserialize, Serialize};

/// Direction of the surface/density wave. Shared by the CPU stamp and the
/// renderer so the visible boundary and its optical shadow describe one
/// relation.
pub const WAVE_AXIS: [f32; 3] = [1.7, 1.1, 1.3];

/// Boundary modulation of a primitive. v1 is a directional wave; the same
/// detail displaces the visible surface and the optical medium it bounds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SurfaceDetail {
    pub axis: [f32; 3],
    pub amplitude: f32,
    pub frequency: f32,
    pub phase: f32,
}

impl SurfaceDetail {
    pub fn validate(&self) -> Result<(), String> {
        if !self.axis.iter().all(|value| value.is_finite())
            || !self.amplitude.is_finite()
            || self.amplitude.abs() >= 1.0
            || !self.frequency.is_finite()
            || self.frequency < 0.0
            || !self.phase.is_finite()
        {
            return Err("surface detail input is invalid".into());
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OpticalField {
    pub dims: [usize; 3],
    pub min: [f32; 3],
    pub max: [f32; 3],
    /// Per-cell RGB extinction coefficient (1/m).
    pub sigma: Vec<[f32; 3]>,
}

impl OpticalField {
    pub fn new(min: [f32; 3], max: [f32; 3], dims: [usize; 3]) -> Result<Self, String> {
        if !min.iter().chain(max.iter()).all(|value| value.is_finite())
            || (0..3).any(|axis| min[axis] >= max[axis])
        {
            return Err("optical bounds must be finite and min < max".into());
        }
        if dims.contains(&0) || dims.iter().any(|size| *size > 64) {
            return Err("optical dims must be in 1..=64".into());
        }
        Ok(Self {
            dims,
            min,
            max,
            sigma: vec![[0.0; 3]; dims[0] * dims[1] * dims[2]],
        })
    }

    pub fn clear(&mut self) {
        self.sigma.fill([0.0; 3]);
    }

    fn cell(&self, x: usize, y: usize, z: usize) -> usize {
        (z * self.dims[1] + y) * self.dims[0] + x
    }

    fn point(&self, x: usize, y: usize, z: usize) -> [f32; 3] {
        [
            self.min[0] + (x as f32 + 0.5) / self.dims[0] as f32 * (self.max[0] - self.min[0]),
            self.min[1] + (y as f32 + 0.5) / self.dims[1] as f32 * (self.max[1] - self.min[1]),
            self.min[2] + (z as f32 + 0.5) / self.dims[2] as f32 * (self.max[2] - self.min[2]),
        ]
    }

    /// Stamp one sphere-shaped optical medium. `surface` is the same boundary
    /// detail the renderer uses for the visible primitive.
    ///
    /// Stamping writes only the cells the medium occupies; it does not clear
    /// cells outside it. A caller that re-stamps a moving medium must call
    /// [`Self::clear`] first.
    pub fn stamp_sphere(
        &mut self,
        center: [f32; 3],
        radius: f32,
        tint: [f32; 3],
        density: f32,
        surface: Option<SurfaceDetail>,
    ) -> Result<usize, String> {
        if !center.iter().all(|value| value.is_finite())
            || !radius.is_finite()
            || radius <= 0.0
            || !tint.iter().all(|value| value.is_finite() && *value >= 0.0)
            || !density.is_finite()
            || density < 0.0
        {
            return Err("optical sphere input is invalid".into());
        }
        if let Some(detail) = surface {
            detail.validate()?;
        }
        let mut changed = 0;
        for z in 0..self.dims[2] {
            for y in 0..self.dims[1] {
                for x in 0..self.dims[0] {
                    let p = self.point(x, y, z);
                    let offset = [p[0] - center[0], p[1] - center[1], p[2] - center[2]];
                    let distance =
                        (offset[0] * offset[0] + offset[1] * offset[1] + offset[2] * offset[2])
                            .sqrt();
                    let local = match surface {
                        Some(detail) => {
                            let wave = 1.0
                                + detail.amplitude
                                    * (detail.frequency * dot(p, detail.axis) + detail.phase).sin();
                            radius * wave.max(0.05)
                        }
                        None => radius,
                    };
                    if distance > local {
                        continue;
                    }
                    let index = self.cell(x, y, z);
                    self.sigma[index] = [tint[0] * density, tint[1] * density, tint[2] * density];
                    changed += 1;
                }
            }
        }
        Ok(changed)
    }

    /// Portion of `from -> to` that lies inside the field bounds.
    fn segment_interval(&self, from: [f32; 3], to: [f32; 3]) -> Option<(f32, f32)> {
        let mut start = 0.0f32;
        let mut end = 1.0f32;
        for axis in 0..3 {
            let delta = to[axis] - from[axis];
            if delta.abs() <= 1.0e-9 {
                if from[axis] < self.min[axis] || from[axis] > self.max[axis] {
                    return None;
                }
                continue;
            }
            let inverse = 1.0 / delta;
            let first = (self.min[axis] - from[axis]) * inverse;
            let second = (self.max[axis] - from[axis]) * inverse;
            let (near, far) = if first <= second {
                (first, second)
            } else {
                (second, first)
            };
            start = start.max(near);
            end = end.min(far);
        }
        (end > start).then_some((start, end))
    }

    /// Beer-Lambert transmittance from `from` to `to`.
    pub fn transmittance(&self, from: [f32; 3], to: [f32; 3], steps: usize) -> [f32; 3] {
        if steps == 0 {
            return [1.0; 3];
        }
        let delta = [to[0] - from[0], to[1] - from[1], to[2] - from[2]];
        let length = (delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]).sqrt();
        if length <= 1.0e-9 {
            return [1.0; 3];
        }
        let Some((start, end)) = self.segment_interval(from, to) else {
            return [1.0; 3];
        };
        let span = end - start;
        let ds = span * length / steps as f32;
        let mut optical = [0.0f32; 3];
        for step in 0..steps {
            let t = start + span * (step as f32 + 0.5) / steps as f32;
            let p = [
                from[0] + delta[0] * t,
                from[1] + delta[1] * t,
                from[2] + delta[2] * t,
            ];
            let normalized = [
                (p[0] - self.min[0]) / (self.max[0] - self.min[0]),
                (p[1] - self.min[1]) / (self.max[1] - self.min[1]),
                (p[2] - self.min[2]) / (self.max[2] - self.min[2]),
            ];
            let x = ((normalized[0] * self.dims[0] as f32) as usize).min(self.dims[0] - 1);
            let y = ((normalized[1] * self.dims[1] as f32) as usize).min(self.dims[1] - 1);
            let z = ((normalized[2] * self.dims[2] as f32) as usize).min(self.dims[2] - 1);
            let sigma = self.sigma[self.cell(x, y, z)];
            for channel in 0..3 {
                optical[channel] += sigma[channel] * ds;
            }
        }
        optical.map(|value| (-value).exp())
    }

    pub fn energy(&self) -> f64 {
        self.sigma
            .iter()
            .map(|value| f64::from(value[0] + value[1] + value[2]))
            .sum()
    }

    /// RGBA8 extinction encoding; `scale` maps full intensity to 255.
    /// Encode one page-aligned brick of the medium. `start` and `end` are
    /// cell indices (end exclusive); the renderer uploads only active bricks.
    pub fn brick_bytes(
        &self,
        scale: f32,
        start: [usize; 3],
        end: [usize; 3],
    ) -> Result<Vec<u8>, String> {
        if !scale.is_finite() || scale <= 0.0 {
            return Err("optical scale must be positive and finite".into());
        }
        for axis in 0..3 {
            if start[axis] >= end[axis] || end[axis] > self.dims[axis] {
                return Err("optical brick range is outside the field".into());
            }
        }
        let count = (end[0] - start[0]) * (end[1] - start[1]) * (end[2] - start[2]);
        let mut bytes = Vec::with_capacity(count * 4);
        for z in start[2]..end[2] {
            for y in start[1]..end[1] {
                for x in start[0]..end[0] {
                    let index = x + self.dims[0] * (y + self.dims[1] * z);
                    for channel in &self.sigma[index][..3] {
                        bytes.push(((channel / scale).clamp(0.0, 1.0) * 255.0).round() as u8);
                    }
                    bytes.push(255);
                }
            }
        }
        Ok(bytes)
    }

    pub fn bytes(&self, scale: f32) -> Result<Vec<u8>, String> {
        if !scale.is_finite() || scale <= 0.0 {
            return Err("optical scale must be positive and finite".into());
        }
        let mut bytes = Vec::with_capacity(self.sigma.len() * 4);
        for value in &self.sigma {
            for channel in &value[..3] {
                bytes.push(((channel / scale).clamp(0.0, 1.0) * 255.0).round() as u8);
            }
            bytes.push(255);
        }
        Ok(bytes)
    }
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field() -> OpticalField {
        OpticalField::new([-1.5, 0.0, 11.0], [1.5, 3.0, 14.0], [24, 12, 24]).unwrap()
    }

    #[test]
    fn empty_field_is_transparent() {
        let field = field();
        let t = field.transmittance([-1.0, 1.5, 11.5], [1.0, 1.5, 13.5], 32);
        assert_eq!(t, [1.0; 3]);
    }

    #[test]
    fn brick_bytes_cover_only_their_range() {
        let mut field = field();
        field.sigma[0] = [1.0, 0.5, 0.25];
        let full = field.bytes(1.0).unwrap();
        let brick = field.brick_bytes(1.0, [0, 0, 0], [2, 1, 1]).unwrap();
        assert_eq!(brick.len(), 8);
        assert_eq!(&brick[..4], &full[..4]);
        assert!(field.brick_bytes(1.0, [0, 0, 0], [25, 1, 1]).is_err());
    }

    #[test]
    fn colored_sphere_absorbs_its_tint() {
        let mut field = field();
        field
            .stamp_sphere([0.0, 1.5, 12.5], 0.8, [4.0, 0.2, 0.2], 1.0, None)
            .unwrap();
        let t = field.transmittance([0.0, 1.5, 11.4], [0.0, 1.5, 13.6], 64);
        assert!(t[0] < 0.1, "red channel {t:?}");
        assert!(t[1] > 0.5, "green channel {t:?}");
        assert!(t[2] > 0.5, "blue channel {t:?}");
    }

    #[test]
    fn wave_changes_transmittance_and_is_deterministic() {
        let mut a = field();
        let mut b = field();
        let wave = Some(SurfaceDetail {
            axis: WAVE_AXIS,
            amplitude: 0.6,
            frequency: 6.0,
            phase: 0.0,
        });
        a.stamp_sphere([0.0, 1.5, 12.5], 0.8, [1.0, 1.0, 1.0], 1.0, wave)
            .unwrap();
        b.stamp_sphere([0.0, 1.5, 12.5], 0.8, [1.0, 1.0, 1.0], 1.0, wave)
            .unwrap();
        assert_eq!(a, b);
        let before = a.sigma.clone();
        b.stamp_sphere(
            [0.0, 1.5, 12.5],
            0.8,
            [1.0, 1.0, 1.0],
            1.0,
            Some(SurfaceDetail {
                axis: WAVE_AXIS,
                amplitude: 0.6,
                frequency: 6.0,
                phase: 1.5,
            }),
        )
        .unwrap();
        assert_ne!(before, b.sigma);
        let mut differs = false;
        for step in 0..12 {
            let x = -1.1 + step as f32 * 0.2;
            let phase_t = a.transmittance([x, 1.5, 11.6], [x, 1.5, 13.4], 64);
            let moved = b.transmittance([x, 1.5, 11.6], [x, 1.5, 13.4], 64);
            if (0..3).any(|channel| (phase_t[channel] - moved[channel]).abs() > 1.0e-4) {
                differs = true;
            }
        }
        assert!(differs, "no sampled ray changed with the phase");
    }

    #[test]
    fn stamping_preserves_other_media() {
        let mut field = field();
        field
            .stamp_sphere([-0.9, 1.5, 12.5], 0.2, [1.0; 3], 1.0, None)
            .unwrap();
        let first = field.energy();
        assert!(first > 0.0);
        field
            .stamp_sphere([0.9, 1.5, 12.5], 0.2, [1.0; 3], 1.0, None)
            .unwrap();
        assert!(
            field.energy() > first * 1.5,
            "second stamp erased the first medium"
        );
    }

    #[test]
    fn transmittance_ignores_segments_outside_the_bounds() {
        let mut field = field();
        field
            .stamp_sphere([0.0, 1.5, 12.5], 1.2, [4.0; 3], 1.0, None)
            .unwrap();
        let outside = field.transmittance([0.0, 1.5, 0.0], [0.0, 1.5, 8.0], 32);
        assert_eq!(outside, [1.0; 3]);
        let segment = field.segment_interval([0.0, 1.5, 10.0], [0.0, 1.5, 15.0]);
        assert!(segment.is_some());
    }

    #[test]
    fn invalid_optical_inputs_are_refused() {
        assert!(OpticalField::new([0.0; 3], [0.0; 3], [8, 8, 8]).is_err());
        assert!(OpticalField::new([0.0; 3], [1.0; 3], [0, 8, 8]).is_err());
        let mut field = field();
        assert!(
            field
                .stamp_sphere([0.0; 3], 0.0, [1.0; 3], 1.0, None)
                .is_err()
        );
        assert!(
            field
                .stamp_sphere(
                    [0.0; 3],
                    1.0,
                    [1.0; 3],
                    1.0,
                    Some(SurfaceDetail {
                        axis: WAVE_AXIS,
                        amplitude: 1.0,
                        frequency: 1.0,
                        phase: 0.0,
                    }),
                )
                .is_err()
        );
        assert!(field.bytes(0.0).is_err());
    }
}
