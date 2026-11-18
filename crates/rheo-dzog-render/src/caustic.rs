//! Field-native refractive boundary chart for water and glass.
//!
//! The chart is a local relation: a boundary normal, IOR, absorption, a finite
//! emitter radius, and a precomputed caustic intensity. The frame loop samples
//! the chart; it does not trace photons or paths. The forward splat in the test
//! is a reference, not a runtime path.

use crate::material::{MaterialSection, water_section};
use crate::q2::Q2Level;

pub const CAUSTIC_DIMS: [usize; 2] = [64, 64];
/// Which sources feed this chart. The chart is a source relation, not a
/// sun-only special case; `from_level` currently records the sun.
pub const CAUSTIC_SOURCE_SUN: u32 = 1;
pub const CAUSTIC_SOURCE_LIGHT: u32 = 2;

/// One refractive boundary chart. The plane is Y-up; `normal` is the mean
/// boundary normal, and the wave is a deterministic height perturbation.
#[derive(Clone, Debug, PartialEq)]
pub struct RefractiveChart {
    pub min: [f32; 3],
    pub max: [f32; 3],
    pub plane_y: f32,
    pub normal: [f32; 3],
    pub material: MaterialSection,
    pub emitter_radius: f32,
    pub sun_direction: [f32; 3],
    pub sun_color: [f32; 3],
    pub source_mask: u32,
    pub wave_amplitude: f32,
    pub wave_frequency: f32,
    pub phase: f32,
    pub caustic: Vec<f32>,
}

impl RefractiveChart {
    /// Build a chart from an observed level's watery upward faces. Returns
    /// `None` when the level has no water boundary.
    pub fn from_level(
        level: &Q2Level,
        sun_direction: [f32; 3],
        sun_color: [f32; 3],
    ) -> Option<Self> {
        let mut min = [f32::INFINITY; 3];
        let mut max = [f32::NEG_INFINITY; 3];
        let mut found = false;
        for triangle in &level.triangles {
            let material = &level.materials[triangle.material as usize];
            if !material.watery || triangle.normal[1] <= 0.5 {
                continue;
            }
            found = true;
            for point in triangle.p {
                for axis in 0..3 {
                    min[axis] = min[axis].min(point[axis]);
                    max[axis] = max[axis].max(point[axis]);
                }
            }
        }
        if !found {
            return None;
        }
        let plane_y = max[1];
        let mut chart = Self {
            min,
            max,
            plane_y,
            normal: [0.0, 1.0, 0.0],
            material: water_section(),
            emitter_radius: 4.0,
            sun_direction: normalize(sun_direction),
            sun_color,
            source_mask: CAUSTIC_SOURCE_SUN,
            wave_amplitude: 1.6,
            wave_frequency: 0.035,
            phase: 0.0,
            caustic: vec![1.0; CAUSTIC_DIMS[0] * CAUSTIC_DIMS[1]],
        };
        chart.build();
        Some(chart)
    }

    pub fn build(&mut self) {
        let sx = (self.max[0] - self.min[0]).max(1.0);
        let sz = (self.max[2] - self.min[2]).max(1.0);
        let receiver_y = self.min[1] - 64.0;
        for z in 0..CAUSTIC_DIMS[1] {
            for x in 0..CAUSTIC_DIMS[0] {
                let px = self.min[0] + (x as f32 + 0.5) / CAUSTIC_DIMS[0] as f32 * sx;
                let pz = self.min[2] + (z as f32 + 0.5) / CAUSTIC_DIMS[1] as f32 * sz;
                let value = self.analytic([px, receiver_y, pz], 1.0);
                self.caustic[z * CAUSTIC_DIMS[0] + x] = value;
            }
        }
    }

    /// Bilinear caustic intensity at a world XZ position. Depth absorption is
    /// applied by [`Self::transport`].
    pub fn sample(&self, x: f32, z: f32) -> f32 {
        let sx = (self.max[0] - self.min[0]).max(1.0);
        let sz = (self.max[2] - self.min[2]).max(1.0);
        let u = ((x - self.min[0]) / sx * (CAUSTIC_DIMS[0] - 1) as f32)
            .clamp(0.0, (CAUSTIC_DIMS[0] - 1) as f32);
        let v = ((z - self.min[2]) / sz * (CAUSTIC_DIMS[1] - 1) as f32)
            .clamp(0.0, (CAUSTIC_DIMS[1] - 1) as f32);
        let x0 = u.floor() as usize;
        let z0 = v.floor() as usize;
        let x1 = (x0 + 1).min(CAUSTIC_DIMS[0] - 1);
        let z1 = (z0 + 1).min(CAUSTIC_DIMS[1] - 1);
        let fx = u - x0 as f32;
        let fz = v - z0 as f32;
        let a = self.caustic[z0 * CAUSTIC_DIMS[0] + x0];
        let b = self.caustic[z0 * CAUSTIC_DIMS[0] + x1];
        let c = self.caustic[z1 * CAUSTIC_DIMS[0] + x0];
        let d = self.caustic[z1 * CAUSTIC_DIMS[0] + x1];
        (a + (b - a) * fx) + ((c + (d - c) * fx) - (a + (b - a) * fx)) * fz
    }

    /// Analytic local caustic. `emitter_radius` is in world units; the result
    /// is the area ratio of the refracted boundary mapping, softened by the
    /// finite source size.
    pub fn analytic(&self, p: [f32; 3], emitter_radius: f32) -> f32 {
        let radius = self.emitter_radius * emitter_radius;
        let samples = if radius > 0.01 {
            let offsets = [
                [0.0, 0.0],
                [radius, 0.0],
                [-radius, 0.0],
                [0.0, radius],
                [0.0, -radius],
            ];
            offsets
        } else {
            [[0.0, 0.0]; 5]
        };
        let mut sum = 0.0;
        for offset in samples {
            sum += self.analytic_point([p[0] + offset[0], p[1], p[2] + offset[1]]);
        }
        sum / samples.len() as f32
    }

    pub fn transport(&self, p: [f32; 3]) -> [f32; 3] {
        if p[1] >= self.plane_y {
            return [0.0; 3];
        }
        let depth = (self.plane_y - p[1]).max(0.0);
        let value = self.sample(p[0], p[2]);
        [
            self.sun_color[0] * value * (-self.material.absorption[0] * depth).exp(),
            self.sun_color[1] * value * (-self.material.absorption[1] * depth).exp(),
            self.sun_color[2] * value * (-self.material.absorption[2] * depth).exp(),
        ]
    }

    fn height(&self, x: f32, z: f32) -> f32 {
        // Chart-local coordinates: the wave pattern must translate with the
        // chart, not with the world origin.
        let lx = x - self.min[0];
        let lz = z - self.min[2];
        self.plane_y
            + self.wave_amplitude * (self.wave_frequency * (lx + 0.7 * lz) + self.phase).sin()
    }

    fn normal_at(&self, x: f32, z: f32) -> [f32; 3] {
        let e = 0.5;
        let dx = (self.height(x + e, z) - self.height(x - e, z)) / (2.0 * e);
        let dz = (self.height(x, z + e) - self.height(x, z - e)) / (2.0 * e);
        normalize([-dx, 1.0, -dz])
    }

    fn surface_refract(&self, x: f32, z: f32) -> [f32; 3] {
        let normal = self.normal_at(x, z);
        let incident = [
            -self.sun_direction[0],
            -self.sun_direction[1],
            -self.sun_direction[2],
        ];
        refract(incident, normal, 1.0 / self.material.ior)
    }

    fn receiver(&self, x: f32, z: f32, receiver_y: f32) -> Option<[f32; 3]> {
        let q = [x, self.height(x, z), z];
        let mut t = self.surface_refract(x, z);
        let mut q = q;
        // The surface normal varies; solve the height intersection twice.
        for _ in 0..2 {
            let depth = q[1] - receiver_y;
            if t[1].abs() < 1.0e-5 {
                return None;
            }
            let travel = depth / -t[1];
            if travel <= 0.0 {
                return None;
            }
            q = [x, self.height(x, z), z];
            t = self.surface_refract(q[0], q[2]);
        }
        let depth = q[1] - receiver_y;
        let travel = depth / -t[1];
        Some([q[0] + t[0] * travel, receiver_y, q[2] + t[2] * travel])
    }

    fn analytic_point(&self, p: [f32; 3]) -> f32 {
        let e = 1.0;
        let Some(r0) = self.receiver(p[0], p[2], p[1]) else {
            return 0.0;
        };
        let Some(rx) = self.receiver(p[0] + e, p[2], p[1]) else {
            return 0.0;
        };
        let Some(rz) = self.receiver(p[0], p[2] + e, p[1]) else {
            return 0.0;
        };
        let ax = [rx[0] - r0[0], 0.0, rx[2] - r0[2]];
        let az = [rz[0] - r0[0], 0.0, rz[2] - r0[2]];
        let det = (ax[0] * az[2] - ax[2] * az[0]) / (e * e);
        if det.abs() < 1.0e-3 {
            return 8.0;
        }
        (1.0 / det.abs()).clamp(0.0, 8.0)
    }

    /// A forward splat reference, used only by the test. It is the physical
    /// caustic the chart approximates; the frame loop never calls it.
    pub fn reference(&self, receiver_y: f32, samples: usize) -> Vec<f32> {
        let mut bins = vec![0.0f32; CAUSTIC_DIMS[0] * CAUSTIC_DIMS[1]];
        let sx = (self.max[0] - self.min[0]).max(1.0);
        let sz = (self.max[2] - self.min[2]).max(1.0);
        let n = (samples as f32).sqrt().ceil() as usize;
        for z in 0..n {
            for x in 0..n {
                let px = self.min[0] + (x as f32 + 0.5) / n as f32 * sx;
                let pz = self.min[2] + (z as f32 + 0.5) / n as f32 * sz;
                let Some(r) = self.receiver(px, pz, receiver_y) else {
                    continue;
                };
                let u = ((r[0] - self.min[0]) / sx * (CAUSTIC_DIMS[0] - 1) as f32)
                    .clamp(0.0, (CAUSTIC_DIMS[0] - 1) as f32);
                let v = ((r[2] - self.min[2]) / sz * (CAUSTIC_DIMS[1] - 1) as f32)
                    .clamp(0.0, (CAUSTIC_DIMS[1] - 1) as f32);
                let index = v.round() as usize * CAUSTIC_DIMS[0] + u.round() as usize;
                bins[index] += 1.0;
            }
        }
        let sum: f32 = bins.iter().sum();
        let norm = if sum > 0.0 {
            bins.len() as f32 / sum
        } else {
            0.0
        };
        for value in &mut bins {
            *value *= norm;
        }
        bins
    }
}

fn refract(incident: [f32; 3], normal: [f32; 3], eta: f32) -> [f32; 3] {
    let cosi = -dot(incident, normal);
    let k = 1.0 - eta * eta * (1.0 - cosi * cosi);
    if k < 0.0 {
        return [0.0, -1.0, 0.0];
    }
    let scale = eta * cosi - k.sqrt();
    normalize([
        eta * incident[0] + scale * normal[0],
        eta * incident[1] + scale * normal[1],
        eta * incident[2] + scale * normal[2],
    ])
}

fn normalize(v: [f32; 3]) -> [f32; 3] {
    let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1.0e-9);
    [v[0] / len, v[1] / len, v[2] / len]
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat_chart() -> RefractiveChart {
        let mut chart = RefractiveChart {
            min: [-8.0, -2.0, -8.0],
            max: [8.0, 2.0, 8.0],
            plane_y: 0.0,
            normal: [0.0, 1.0, 0.0],
            material: MaterialSection {
                absorption: [0.0; 3],
                ..water_section()
            },
            emitter_radius: 0.0,
            sun_direction: normalize([0.3, 0.8, 0.2]),
            sun_color: [1.0; 3],
            source_mask: CAUSTIC_SOURCE_SUN,
            wave_amplitude: 0.0,
            wave_frequency: 0.0,
            phase: 0.0,
            caustic: vec![1.0; CAUSTIC_DIMS[0] * CAUSTIC_DIMS[1]],
        };
        chart.build();
        chart
    }

    #[test]
    fn caustic_transport_is_linear_in_source_amplitude() {
        let mut chart = flat_chart();
        chart.sun_color = [0.5, 0.6, 0.7];
        let p = [1.0, -3.0, 2.0];
        let a = chart.transport(p);
        chart.sun_color = [1.0, 1.2, 1.4];
        let b = chart.transport(p);
        for axis in 0..3 {
            assert!((b[axis] - 2.0 * a[axis]).abs() < 1.0e-5);
        }
    }

    #[test]
    fn caustic_field_is_translation_invariant() {
        let mut chart = flat_chart();
        chart.wave_amplitude = 0.2;
        chart.wave_frequency = 0.5;
        chart.caustic = vec![1.0; CAUSTIC_DIMS[0] * CAUSTIC_DIMS[1]];
        chart.build();
        let p = [1.0, -3.0, 2.0];
        let before = chart.analytic(p, 0.0);
        let shift = [120.0, 40.0, -75.0];
        chart.min = [
            chart.min[0] + shift[0],
            chart.min[1] + shift[1],
            chart.min[2] + shift[2],
        ];
        chart.max = [
            chart.max[0] + shift[0],
            chart.max[1] + shift[1],
            chart.max[2] + shift[2],
        ];
        chart.plane_y += shift[1];
        chart.build();
        let after = chart.analytic([p[0] + shift[0], p[1] + shift[1], p[2] + shift[2]], 0.0);
        assert!((after - before).abs() < 1.0e-4, "{before} vs {after}");
    }

    #[test]
    fn chart_records_its_source_mask() {
        let material = crate::q2::LevelMaterial {
            texture: "water".into(),
            flags: 0,
            albedo: [0.04, 0.12, 0.18],
            watery: true,
            sky: false,
        };
        let level = Q2Level {
            name: "water".into(),
            triangles: vec![crate::q2::LevelTriangle {
                p: [[-4.0, 0.0, -4.0], [4.0, 0.0, -4.0], [0.0, 0.0, 4.0]],
                uv: [[0.0; 2]; 3],
                normal: [0.0, 1.0, 0.0],
                material: 0,
                face: 0,
                lightmap: None,
                page: 0,
            }],
            materials: vec![material],
            bounds_min: [-4.0, 0.0, -4.0],
            bounds_max: [4.0, 0.0, 4.0],
            lighting: Vec::new(),
            entities: String::new(),
            leafs: Vec::new(),
            textures: std::collections::BTreeMap::new(),
        };
        let chart = RefractiveChart::from_level(&level, [0.3, 0.9, 0.2], [1.0; 3]).expect("chart");
        assert_eq!(chart.source_mask & CAUSTIC_SOURCE_SUN, CAUSTIC_SOURCE_SUN);
        assert_eq!(chart.source_mask & CAUSTIC_SOURCE_LIGHT, 0);
    }

    #[test]
    fn chart_and_observed_material_read_one_section() {
        let material = crate::q2::LevelMaterial {
            texture: "water".into(),
            flags: 0,
            albedo: [0.04, 0.12, 0.18],
            watery: true,
            sky: false,
        };
        let level = Q2Level {
            name: "water".into(),
            triangles: vec![crate::q2::LevelTriangle {
                p: [[-4.0, 0.0, -4.0], [4.0, 0.0, -4.0], [0.0, 0.0, 4.0]],
                uv: [[0.0; 2]; 3],
                normal: [0.0, 1.0, 0.0],
                material: 0,
                face: 0,
                lightmap: None,
                page: 0,
            }],
            materials: vec![material.clone()],
            bounds_min: [-4.0, 0.0, -4.0],
            bounds_max: [4.0, 0.0, 4.0],
            lighting: Vec::new(),
            entities: String::new(),
            leafs: Vec::new(),
            textures: std::collections::BTreeMap::new(),
        };
        let chart =
            RefractiveChart::from_level(&level, [0.3, 0.9, 0.2], [1.0; 3]).expect("water chart");
        let section = material.section();
        assert_eq!(chart.material.ior, section.ior);
        assert_eq!(chart.material.absorption, section.absorption);
        assert_eq!(chart.material.density, section.density);
        assert_eq!(chart.material.impedance, section.impedance);
        assert_eq!(chart.material.extinction(), section.extinction());
        // The caustic is a boundary projection of that record, not a second law.
        assert!(chart.material.fresnel_reflectance(0.5, 1.0) > 0.0);
    }

    #[test]
    fn flat_water_is_unit_transmission() {
        let chart = flat_chart();
        let p = [0.0, -2.0, 0.0];
        assert!((chart.analytic(p, 0.0) - 1.0).abs() < 1.0e-4);
        assert!((chart.transport(p)[0] - 1.0).abs() < 1.0e-4);
    }

    #[test]
    fn wavy_water_matches_the_forward_reference() {
        let mut chart = flat_chart();
        chart.wave_amplitude = 0.18;
        chart.wave_frequency = 0.7;
        chart.emitter_radius = 0.4;
        chart.build();
        let reference = chart.reference(-4.0, 512 * 512);
        let mut sum = 0.0;
        let mut count = 0usize;
        for (index, expected) in reference.iter().enumerate() {
            if *expected <= 0.0 {
                continue;
            }
            let x = index % CAUSTIC_DIMS[0];
            let z = index / CAUSTIC_DIMS[0];
            let px = chart.min[0]
                + (x as f32 + 0.5) / CAUSTIC_DIMS[0] as f32 * (chart.max[0] - chart.min[0]);
            let pz = chart.min[2]
                + (z as f32 + 0.5) / CAUSTIC_DIMS[1] as f32 * (chart.max[2] - chart.min[2]);
            let actual = chart.analytic([px, -4.0, pz], 1.0);
            sum += (actual - expected).abs();
            count += 1;
        }
        let error = sum / count.max(1) as f32;
        assert!(error < 1.5, "caustic reference mean error {error}");
    }
}
