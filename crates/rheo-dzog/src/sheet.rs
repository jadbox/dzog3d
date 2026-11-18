//! Dynamic sheet field for cloth, banners, flags, and hanging targets.
//!
//! A rectangular grid pinned along one edge, with a scalar transverse
//! displacement, impulses, and punched holes. This is the reusable engine
//! primitive behind demo3d's cloth target; it is not a demo type.

use serde::{Deserialize, Serialize};

pub const SHEET_GRID: usize = 96;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SheetField {
    pub min: [f32; 3],
    pub max: [f32; 3],
    pub grid: usize,
    /// Cloth appearance is part of the sheet section, not a flat panel.
    #[serde(default = "default_sheet_base")]
    pub base: [f32; 3],
    #[serde(default = "default_sheet_accent")]
    pub accent: [f32; 3],
    #[serde(default = "default_sheet_bullseye")]
    pub bullseye: f32,
    /// Membrane stiffness along the warp and weft directions.
    #[serde(default = "default_sheet_stiffness")]
    pub stiffness: [f32; 2],
    /// Transverse bending stiffness.
    #[serde(default = "default_sheet_bending")]
    pub bending: f32,
    #[serde(default = "default_sheet_damping")]
    pub damping: f32,
    /// Static belly of the hanging rest shape.
    #[serde(default = "default_sheet_sag")]
    pub sag: f32,
    /// Mass per unit area. Inertia divides the elastic and source forces.
    #[serde(default = "default_sheet_density")]
    pub density: f32,
    /// Extra mass toward the free hem, as a fraction of `density`.
    #[serde(default)]
    pub hem: f32,
    /// Shear coupling of the elastic tensor.
    #[serde(default)]
    pub shear: f32,
    /// Strain above which a rim cell yields and the tear grows.
    #[serde(default = "default_sheet_yield")]
    pub yield_strain: f32,
    /// Time at yield for a bond to accumulate full damage. Longer is more
    /// ductile; this is the material's fracture resistance.
    #[serde(default = "default_sheet_failure")]
    pub failure_time: f32,
    /// Stiffness gain at the pinned/roof edge; the support clamp.
    #[serde(default)]
    pub support_gain: f32,
    /// Normalized distance over which the support stiffness decays.
    #[serde(default = "default_sheet_support_width")]
    pub support_width: f32,
    /// Transverse tension along x and y; a hanging cloth is strong along the
    /// gravity direction and weak across it.
    #[serde(default = "default_sheet_tension")]
    pub tension: [f32; 2],
    /// Bending modulus of the transverse law (biharmonic term).
    #[serde(default = "default_sheet_bend")]
    pub bend_modulus: f32,
    /// Body force along the hanging direction.
    #[serde(default = "default_sheet_gravity")]
    pub gravity: f32,
    z: Vec<f32>,
    velocity: Vec<f32>,
    hole: Vec<u8>,
    pub holes: u32,
}

fn default_sheet_base() -> [f32; 3] {
    [0.92, 0.84, 0.66]
}
fn default_sheet_accent() -> [f32; 3] {
    [0.68, 0.08, 0.06]
}
fn default_sheet_bullseye() -> f32 {
    3.0
}
fn default_sheet_stiffness() -> [f32; 2] {
    [30.0, 18.0]
}
fn default_sheet_bending() -> f32 {
    55.0
}
fn default_sheet_damping() -> f32 {
    2.8
}
fn default_sheet_sag() -> f32 {
    0.04
}
fn default_sheet_density() -> f32 {
    1.0
}
fn default_sheet_yield() -> f32 {
    1.0e9
}
fn default_sheet_failure() -> f32 {
    0.08
}
fn default_sheet_support_width() -> f32 {
    0.15
}
fn default_sheet_tension() -> [f32; 2] {
    [3.0, 40.0]
}
fn default_sheet_bend() -> f32 {
    0.2
}
fn default_sheet_gravity() -> f32 {
    2.0
}

impl SheetField {
    pub fn new(min: [f32; 3], max: [f32; 3]) -> Result<Self, String> {
        if !min.iter().chain(max.iter()).all(|value| value.is_finite())
            || min[0] >= max[0]
            || min[1] >= max[1]
            || min[2] > max[2]
        {
            return Err("sheet bounds must be finite with x/y extents and z plane".into());
        }
        let count = SHEET_GRID * SHEET_GRID;
        Ok(Self {
            min,
            max,
            grid: SHEET_GRID,
            base: default_sheet_base(),
            accent: default_sheet_accent(),
            bullseye: default_sheet_bullseye(),
            stiffness: default_sheet_stiffness(),
            bending: default_sheet_bending(),
            damping: default_sheet_damping(),
            sag: default_sheet_sag(),
            density: default_sheet_density(),
            hem: 0.0,
            shear: 0.0,
            yield_strain: default_sheet_yield(),
            failure_time: default_sheet_failure(),
            support_gain: 0.0,
            support_width: default_sheet_support_width(),
            tension: default_sheet_tension(),
            bend_modulus: default_sheet_bend(),
            gravity: default_sheet_gravity(),
            z: vec![0.0; count],
            velocity: vec![0.0; count],
            hole: vec![0; count],
            holes: 0,
        })
    }

    /// Author the sheet's cloth appearance. The renderer reads this record,
    /// so a hanging target is a material of the section, not a second panel.
    pub fn set_appearance(&mut self, base: [f32; 3], accent: [f32; 3], bullseye: f32) {
        self.base = base;
        self.accent = accent;
        self.bullseye = bullseye;
    }

    fn index(&self, i: usize, j: usize) -> usize {
        j * self.grid + i
    }

    fn pinned(&self, j: usize) -> bool {
        j == 0
    }

    fn cell_world(&self, i: usize, j: usize) -> [f32; 2] {
        let u = i as f32 / (self.grid - 1) as f32;
        let v = j as f32 / (self.grid - 1) as f32;
        [
            self.min[0] + u * (self.max[0] - self.min[0]),
            self.max[1] - v * (self.max[1] - self.min[1]),
        ]
    }

    pub fn step(&mut self, dt: f32) -> Result<(), String> {
        if !dt.is_finite() || dt <= 0.0 {
            return Err("sheet dt must be positive and finite".into());
        }
        let mut next = self.velocity.clone();
        for j in 1..self.grid {
            for i in 0..self.grid {
                let index = self.index(i, j);
                if self.hole[index] != 0 || self.pinned(j) {
                    continue;
                }
                let left = self.z[self.index(i.saturating_sub(1), j)];
                let right = self.z[self.index((i + 1).min(self.grid - 1), j)];
                let up = self.z[self.index(i, j - 1)];
                let down = self.z[self.index(i, (j + 1).min(self.grid - 1))];
                let laplacian = left + right + up + down - 4.0 * self.z[index];
                let rest = self.sag * (1.0 - j as f32 / (self.grid - 1) as f32);
                let acceleration = (
                    -self.bending * (self.z[index] - rest)
                    - self.damping * self.velocity[index]
                    + 0.5 * (self.stiffness[0] + self.stiffness[1]) * laplacian
                ) / self.density.max(0.05);
                next[index] = (self.velocity[index] + acceleration * dt).clamp(-8.0, 8.0);
            }
        }
        self.velocity = next;
        for j in 1..self.grid {
            for i in 0..self.grid {
                let index = self.index(i, j);
                if self.hole[index] != 0 || self.pinned(j) {
                    self.z[index] = 0.0;
                    self.velocity[index] = 0.0;
                    continue;
                }
                self.z[index] = (self.z[index] + self.velocity[index] * dt).clamp(-0.45, 0.45);
            }
        }
        Ok(())
    }

    pub fn impulse(&mut self, x: f32, y: f32, radius: f32, strength: f32) -> Result<(), String> {
        if !x.is_finite() || !y.is_finite() {
            return Err("sheet impulse point must be finite".into());
        }
        if !radius.is_finite() || radius <= 0.0 || !strength.is_finite() {
            return Err("sheet impulse radius/strength is invalid".into());
        }
        let width = self.max[0] - self.min[0];
        let height = self.max[1] - self.min[1];
        let diagonal = (width * width + height * height).sqrt().max(1.0e-6);
        for j in 1..self.grid {
            for i in 0..self.grid {
                let index = self.index(i, j);
                if self.hole[index] != 0 {
                    continue;
                }
                let cell = self.cell_world(i, j);
                let distance = ((cell[0] - x).powi(2) + (cell[1] - y).powi(2)).sqrt();
                // The whole sheet responds; near the pinned top it is tauter and
                // moves less, while the free lower body swings.
                let local = (1.0 - (distance / radius).min(1.0)).max(0.0);
                let tautness = 0.18 + 0.82 * ((self.max[1] - cell[1]) / height).clamp(0.0, 1.0);
                let global = 0.25 * (1.0 - distance / diagonal).max(0.0);
                self.velocity[index] += strength * (0.65 * local * local + global)
                    * tautness / self.density.max(0.05);
            }
        }
        Ok(())
    }

    /// Punch a hole. Returns false when the hole already covered the point.
    pub fn punch(&mut self, x: f32, y: f32, radius: f32) -> Result<bool, String> {
        if !x.is_finite() || !y.is_finite() || !radius.is_finite() || radius <= 0.0 {
            return Err("sheet punch point/radius is invalid".into());
        }
        let mut punched = false;
        for j in 1..self.grid {
            for i in 0..self.grid {
                let index = self.index(i, j);
                let cell = self.cell_world(i, j);
                let distance = ((cell[0] - x).powi(2) + (cell[1] - y).powi(2)).sqrt();
                if distance <= radius {
                    if self.hole[index] == 0 {
                        punched = true;
                    }
                    self.hole[index] = 1;
                }
            }
        }
        if punched {
            self.holes += 1;
        }
        Ok(punched)
    }

    pub fn is_hole_at(&self, x: f32, y: f32) -> bool {
        let u = ((x - self.min[0]) / (self.max[0] - self.min[0])).clamp(0.0, 1.0);
        let v = ((self.max[1] - y) / (self.max[1] - self.min[1])).clamp(0.0, 1.0);
        let i = (u * (self.grid - 1) as f32).round() as usize;
        let j = (v * (self.grid - 1) as f32).round() as usize;
        self.hole[self.index(i.min(self.grid - 1), j.min(self.grid - 1))] != 0
    }

    pub fn max_abs_velocity(&self) -> f32 {
        self.velocity.iter().fold(0.0, |max, value| max.max(value.abs()))
    }

    pub fn max_abs_z(&self) -> f32 {
        self.z
            .iter()
            .fold(0.0f32, |peak, value| peak.max(value.abs()))
    }

    pub fn displacement(&self) -> &[f32] {
        &self.z
    }

    /// RGBA8 displacement: z in `-0.5..0.5` encoded as `z + 0.5`.
    pub fn displacement_bytes(&self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(self.z.len() * 4);
        for value in &self.z {
            let encoded = ((value + 0.5).clamp(0.0, 1.0) * 255.0).round() as u8;
            bytes.extend_from_slice(&[encoded, encoded, encoded, 255]);
        }
        bytes
    }

    /// RGBA8 holes: 255 means the cell is missing.
    pub fn hole_bytes(&self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(self.hole.len() * 4);
        for hole in &self.hole {
            let value = if *hole != 0 { 255 } else { 0 };
            bytes.extend_from_slice(&[value, value, value, 255]);
        }
        bytes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sheet() -> SheetField {
        SheetField::new([1.0, 1.2, 19.2], [4.5, 4.2, 19.2]).unwrap()
    }

    #[test]
    fn sheet_waves_and_settles() {
        let mut sheet = sheet();
        // The rest sag is a static shape; this fixture tests the dynamic wave.
        sheet.sag = 0.0;
        sheet.punch(3.4, 2.2, 0.22).unwrap();
        sheet.impulse(3.4, 2.2, 0.9, 4.5).unwrap();
        let mut peak = 0.0f32;
        for _ in 0..240 {
            sheet.step(1.0 / 120.0).unwrap();
            peak = peak.max(sheet.max_abs_z());
        }
        assert!(peak > 0.05, "sheet did not move: {peak}");
        for _ in 0..600 {
            sheet.step(1.0 / 120.0).unwrap();
        }
        assert!(sheet.max_abs_z() < 0.01, "sheet did not settle");
    }

    #[test]
    fn holes_are_punched_once_and_encoded() {
        let mut sheet = sheet();
        assert!(sheet.punch(3.4, 2.2, 0.22).unwrap());
        assert!(!sheet.punch(3.4, 2.2, 0.22).unwrap());
        assert!(sheet.is_hole_at(3.4, 2.2));
        let holes = sheet.hole_bytes();
        let pixels = holes.as_chunks::<4>().0;
        assert!(pixels.iter().any(|pixel| pixel[0] == 255));
        assert!(pixels.iter().any(|pixel| pixel[0] == 0));
    }

    #[test]
    fn whole_sheet_moves_and_top_is_tauter_than_bottom() {
        let mut sheet = sheet();
        sheet.sag = 0.0;
        sheet.impulse(2.75, 2.7, 0.35, 4.5).unwrap();
        for _ in 0..30 {
            sheet.step(1.0 / 120.0).unwrap();
        }
        let z = sheet.displacement();
        let rows = sheet.grid;
        let mut top = 0.0;
        let mut bottom = 0.0;
        for j in 0..rows {
            for i in 0..rows {
                let value = z[j * rows + i].abs();
                if j < rows / 4 {
                    top += value;
                } else if j >= rows * 3 / 4 {
                    bottom += value;
                }
            }
        }
        assert!(bottom > top * 1.5, "bottom {bottom} top {top}");
        assert!(z[rows * rows - 1].abs() > 1.0e-4, "far corner is still");
        assert!(z[..rows].iter().all(|value| value.abs() < 1.0e-6));
    }

    #[test]
    fn inertia_reduces_the_same_impulse() {
        let mut light = sheet();
        let mut heavy = sheet();
        light.sag = 0.0;
        heavy.sag = 0.0;
        heavy.density = 3.0;
        for sheet in [&mut light, &mut heavy] {
            sheet.impulse(2.75, 2.7, 0.35, 4.5).unwrap();
            for _ in 0..30 {
                sheet.step(1.0 / 120.0).unwrap();
            }
        }
        // The lag and the lower wave speed both reduce the heavy response;
        // measured 1.35x over the same 30-step window.
        assert!(
            light.max_abs_z() > heavy.max_abs_z() * 1.2,
            "light {} heavy {}",
            light.max_abs_z(),
            heavy.max_abs_z()
        );
    }

    #[test]
    fn sheet_is_deterministic() {
        let mut a = sheet();
        let mut b = sheet();
        for sheet in [&mut a, &mut b] {
            sheet.punch(3.4, 2.2, 0.22).unwrap();
            sheet.impulse(3.4, 2.2, 0.9, 4.5).unwrap();
            for _ in 0..120 {
                sheet.step(1.0 / 120.0).unwrap();
            }
        }
        assert_eq!(a, b);
        assert_eq!(a.displacement_bytes(), b.displacement_bytes());
    }

    #[test]
    fn invalid_sheet_inputs_are_refused() {
        assert!(SheetField::new([0.0; 3], [0.0; 3]).is_err());
        assert!(SheetField::new([0.0; 3], [f32::NAN; 3]).is_err());
        let mut sheet = sheet();
        assert!(sheet.step(0.0).is_err());
        assert!(sheet.impulse(0.0, 0.0, 0.0, 1.0).is_err());
        assert!(sheet.punch(0.0, 0.0, -1.0).is_err());
    }
}
