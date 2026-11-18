//! Isolated T3.2 geometry helpers: sector curtains and impact patches.
//!
//! Both stamp density into a [`Brick3Field`] and activate only the 8x8x8 bricks
//! they touch. A curtain is a thin, optionally apertured sheet: sectors remain
//! traversable, and because the shader derives normals from the density
//! gradient the same sheet shades from both sides. An impact patch only raises
//! cells that already carry density, so it cannot invent geometry in empty air.

use rheo_dzog::{Brick3Field, Brick3Key};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SheetAxis {
    X,
    Y,
    Z,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aabb {
    pub min: [f32; 3],
    pub max: [f32; 3],
}

impl Aabb {
    pub fn new(min: [f32; 3], max: [f32; 3]) -> Result<Self, String> {
        if !min.iter().chain(max.iter()).all(|value| value.is_finite())
            || (0..3).any(|axis| min[axis] > max[axis])
        {
            return Err("aperture bounds are invalid".into());
        }
        Ok(Self { min, max })
    }

    pub fn contains(&self, point: [f32; 3]) -> bool {
        (0..3).all(|axis| point[axis] >= self.min[axis] && point[axis] <= self.max[axis])
    }
}

/// Thin traversable sheet across a sector, with an optional aperture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SectorCurtain {
    pub axis: SheetAxis,
    pub plane: usize,
    pub thickness: usize,
    pub density: f32,
    pub opening: Option<Aabb>,
}

impl SectorCurtain {
    /// Stamp the curtain into the field. Returns the number of cells changed.
    pub fn stamp(&self, field: &mut Brick3Field) -> Result<usize, String> {
        if self.thickness == 0 {
            return Err("curtain thickness must be non-zero".into());
        }
        if !self.density.is_finite() || self.density < 0.0 {
            return Err("curtain density must be finite and non-negative".into());
        }
        if self.density == 0.0 {
            return Ok(0);
        }
        let dims = field.table.cell_dims();
        let axis = match self.axis {
            SheetAxis::X => 0,
            SheetAxis::Y => 1,
            SheetAxis::Z => 2,
        };
        if self.plane >= dims[axis] || self.plane + self.thickness > dims[axis] {
            return Err("curtain slab is outside the field".into());
        }
        let mut changed = 0;
        for z in 0..dims[2] {
            for y in 0..dims[1] {
                for x in 0..dims[0] {
                    let coordinate = match self.axis {
                        SheetAxis::X => x,
                        SheetAxis::Y => y,
                        SheetAxis::Z => z,
                    };
                    if coordinate < self.plane || coordinate >= self.plane + self.thickness {
                        continue;
                    }
                    if self.opening.is_some_and(|opening| {
                        opening.contains([x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5])
                    }) {
                        continue;
                    }
                    let index = (z * dims[1] + y) * dims[0] + x;
                    if field.values[index] >= self.density {
                        continue;
                    }
                    field.values[index] = self.density;
                    changed += 1;
                    field.activate(
                        Brick3Key {
                            x: (x / 8) as i32,
                            y: (y / 8) as i32,
                            z: (z / 8) as i32,
                        },
                        1.0,
                    )?;
                }
            }
        }
        Ok(changed)
    }
}

/// Local density bump applied to an existing surface.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ImpactPatch {
    pub center: [f32; 3],
    pub radius: f32,
    pub strength: f32,
}

impl ImpactPatch {
    /// Raise existing cells inside the sphere. Returns the number changed.
    pub fn apply(&self, field: &mut Brick3Field) -> Result<usize, String> {
        if !self.center.iter().all(|value| value.is_finite()) {
            return Err("impact center must be finite".into());
        }
        if !self.radius.is_finite() || self.radius <= 0.0 {
            return Err("impact radius must be positive and finite".into());
        }
        if !self.strength.is_finite() || self.strength < 0.0 {
            return Err("impact strength must be finite and non-negative".into());
        }
        if self.strength == 0.0 {
            return Ok(0);
        }
        let dims = field.table.cell_dims();
        let low = |axis: usize| {
            ((self.center[axis] - self.radius).floor().max(0.0) as usize).min(dims[axis] - 1)
        };
        let high = |axis: usize| {
            ((self.center[axis] + self.radius).ceil().max(0.0) as usize).min(dims[axis] - 1)
        };
        let mut changed = 0;
        for z in low(2)..=high(2) {
            for y in low(1)..=high(1) {
                for x in low(0)..=high(0) {
                    let offset = [
                        x as f32 + 0.5 - self.center[0],
                        y as f32 + 0.5 - self.center[1],
                        z as f32 + 0.5 - self.center[2],
                    ];
                    let distance =
                        (offset[0] * offset[0] + offset[1] * offset[1] + offset[2] * offset[2])
                            .sqrt();
                    if distance > self.radius {
                        continue;
                    }
                    let index = (z * dims[1] + y) * dims[0] + x;
                    if field.values[index] <= 0.0 {
                        continue;
                    }
                    let t = 1.0 - distance / self.radius;
                    let falloff = t * t * (3.0 - 2.0 * t);
                    let value = self.strength * falloff;
                    if value <= field.values[index] {
                        continue;
                    }
                    field.values[index] = value;
                    changed += 1;
                    field.activate(
                        Brick3Key {
                            x: (x / 8) as i32,
                            y: (y / 8) as i32,
                            z: (z / 8) as i32,
                        },
                        1.0,
                    )?;
                }
            }
        }
        Ok(changed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shade3d::{ShadeCamera, ShadeParams, shade_cpu};

    fn activate_all(field: &mut Brick3Field) {
        let bricks = field.table.bricks();
        for z in 0..bricks[2] {
            for y in 0..bricks[1] {
                for x in 0..bricks[0] {
                    field
                        .activate(
                            Brick3Key {
                                x: x as i32,
                                y: y as i32,
                                z: z as i32,
                            },
                            1.0,
                        )
                        .unwrap();
                }
            }
        }
    }

    fn wall_scene() -> Brick3Field {
        let dims = [24, 16, 24];
        let mut values = vec![0.0f32; dims[0] * dims[1] * dims[2]];
        for z in 8..10 {
            for y in 0..dims[1] {
                for x in 0..dims[0] {
                    let doorway = (10..14).contains(&x) && (4..12).contains(&y);
                    if !doorway {
                        values[(z * dims[1] + y) * dims[0] + x] = 1.0;
                    }
                }
            }
        }
        for z in 16..20 {
            for y in 4..12 {
                for x in 8..16 {
                    values[(z * dims[1] + y) * dims[0] + x] = 4.0;
                }
            }
        }
        let mut field = Brick3Field::new(dims, values).unwrap();
        activate_all(&mut field);
        field
    }

    fn camera(origin: [f32; 3], forward: [f32; 3]) -> ShadeCamera {
        ShadeCamera {
            origin,
            forward,
            right: [1.0, 0.0, 0.0],
            up: [0.0, 1.0, 0.0],
            tan_half_fov: 0.8,
        }
    }

    fn params(width: usize, height: usize, camera: ShadeCamera) -> ShadeParams {
        ShadeParams {
            width,
            height,
            camera,
            max_steps: 64,
            step: 0.5,
            density_scale: 1.0,
            light: [-0.4, 0.8, -0.2],
            background: [8, 12, 20, 255],
        }
    }

    #[test]
    fn curtain_tints_the_doorway_without_blocking_it() {
        let mut field = wall_scene();
        let params = params(160, 90, camera([12.0, 8.0, -2.0], [0.0, 0.0, 1.0]));
        let before = shade_cpu(&field, &params).unwrap();
        let center = 45 * 160 + 80;
        let edge = 45 * 160 + 40;

        let stamp = SectorCurtain {
            axis: SheetAxis::Z,
            plane: 8,
            thickness: 1,
            density: 0.2,
            opening: None,
        }
        .stamp(&mut field)
        .unwrap();
        assert_eq!(stamp, 32, "only the doorway cells are new");

        let after = shade_cpu(&field, &params).unwrap();
        assert!(after.field_bit[center]);
        assert_ne!(after.rgba[center], before.rgba[center]);
        assert_eq!(after.rgba[edge], before.rgba[edge]);
        assert_ne!(after.rgba[center], [8, 12, 20, 255]);
    }

    #[test]
    fn curtain_opening_is_a_real_aperture() {
        let dims = [24, 16, 24];
        let mut field = Brick3Field::new(dims, vec![0.0; dims[0] * dims[1] * dims[2]]).unwrap();
        SectorCurtain {
            axis: SheetAxis::Z,
            plane: 12,
            thickness: 1,
            density: 2.0,
            opening: Some(Aabb::new([10.0, 6.0, 11.5], [14.0, 10.0, 12.5]).unwrap()),
        }
        .stamp(&mut field)
        .unwrap();
        assert_eq!(field.values[(12 * dims[1] + 8) * dims[0] + 12], 0.0);
        assert_eq!(field.values[(12 * dims[1] + 8) * dims[0] + 4], 2.0);
        let params = params(96, 54, camera([12.0, 8.0, -2.0], [0.0, 0.0, 1.0]));
        let frame = shade_cpu(&field, &params).unwrap();
        let center = 27 * 96 + 48;
        assert!(!frame.field_bit[center]);
        assert_eq!(frame.rgba[center], [8, 12, 20, 255]);
        assert!(
            frame.field_bit.iter().any(|bit| *bit),
            "the sheet is visible"
        );
    }

    #[test]
    fn two_sided_shell_shades_from_both_sides() {
        let dims = [24, 16, 24];
        let mut field = Brick3Field::new(dims, vec![0.0; dims[0] * dims[1] * dims[2]]).unwrap();
        SectorCurtain {
            axis: SheetAxis::Z,
            plane: 12,
            thickness: 1,
            density: 2.0,
            opening: None,
        }
        .stamp(&mut field)
        .unwrap();
        let front = shade_cpu(
            &field,
            &params(96, 54, camera([12.0, 8.0, -2.0], [0.0, 0.0, 1.0])),
        )
        .unwrap();
        let back = shade_cpu(
            &field,
            &params(96, 54, camera([12.0, 8.0, 26.0], [0.0, 0.0, -1.0])),
        )
        .unwrap();
        let center = 27 * 96 + 48;
        assert!(front.field_bit[center]);
        assert!(back.field_bit[center]);
        assert_ne!(front.rgba[center], [8, 12, 20, 255]);
        assert_ne!(back.rgba[center], [8, 12, 20, 255]);
        assert_ne!(
            front.rgba[center], back.rgba[center],
            "the gradient normal must flip with the view"
        );
    }

    #[test]
    fn impact_patch_only_touches_existing_surface() {
        let mut field = wall_scene();
        let params = params(160, 90, camera([12.0, 8.0, -2.0], [0.0, 0.0, 1.0]));
        let before = shade_cpu(&field, &params).unwrap();
        let nonzero = field.values.iter().filter(|value| **value > 0.0).count();
        let center = 45 * 160 + 80;

        let patch = ImpactPatch {
            center: [4.5, 8.5, 8.5],
            radius: 2.0,
            strength: 3.0,
        };
        let changed = patch.apply(&mut field).unwrap();
        assert!(changed > 0);
        assert_eq!(
            field.values.iter().filter(|value| **value > 0.0).count(),
            nonzero,
            "an impact patch must not invent air geometry"
        );

        let after = shade_cpu(&field, &params).unwrap();
        let differing = before
            .rgba
            .iter()
            .zip(&after.rgba)
            .filter(|(a, b)| a != b)
            .count();
        assert!(differing > 0, "the patch must be visible");
        assert!(
            differing < 1000,
            "{differing} pixels changed; patch is not local"
        );
        assert_eq!(after.rgba[center], before.rgba[center]);
    }

    #[test]
    fn impact_patch_no_op_on_empty_cells() {
        let dims = [16, 16, 16];
        let mut field = Brick3Field::new(dims, vec![0.0; dims[0] * dims[1] * dims[2]]).unwrap();
        let changed = ImpactPatch {
            center: [8.0, 8.0, 8.0],
            radius: 3.0,
            strength: 2.0,
        }
        .apply(&mut field)
        .unwrap();
        assert_eq!(changed, 0);
    }

    #[test]
    fn invalid_curtains_and_patches_are_refused() {
        let mut field = wall_scene();
        assert!(
            SectorCurtain {
                axis: SheetAxis::Z,
                plane: 8,
                thickness: 0,
                density: 1.0,
                opening: None,
            }
            .stamp(&mut field)
            .is_err()
        );
        assert!(
            SectorCurtain {
                axis: SheetAxis::Z,
                plane: 23,
                thickness: 2,
                density: 1.0,
                opening: None,
            }
            .stamp(&mut field)
            .is_err()
        );
        assert!(
            SectorCurtain {
                axis: SheetAxis::Z,
                plane: 8,
                thickness: 1,
                density: f32::NAN,
                opening: None,
            }
            .stamp(&mut field)
            .is_err()
        );
        assert!(Aabb::new([1.0, 0.0, 0.0], [0.0, 1.0, 1.0]).is_err());
        assert!(
            ImpactPatch {
                center: [f32::NAN, 0.0, 0.0],
                radius: 1.0,
                strength: 1.0,
            }
            .apply(&mut field)
            .is_err()
        );
        assert!(
            ImpactPatch {
                center: [0.0, 0.0, 0.0],
                radius: 0.0,
                strength: 1.0,
            }
            .apply(&mut field)
            .is_err()
        );
        assert!(
            ImpactPatch {
                center: [0.0, 0.0, 0.0],
                radius: 1.0,
                strength: -1.0,
            }
            .apply(&mut field)
            .is_err()
        );
    }
}
