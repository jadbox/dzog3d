//! Field-native refractive boundary chart for water and glass.
//!
//! The chart is a local relation: a boundary normal, IOR, absorption, a finite
//! emitter radius, and a precomputed caustic radiance. The frame loop samples
//! the chart; it does not trace photons or paths. The forward splat in the test
//! is a reference, not a runtime path.
//!
//! The caustic is RGB. A boundary focuses each source's spectrum; the sun and
//! any dynamic light above the water are summed into one chart. Charts are
//! disjoint water sections, composed by the renderer as an array.

use rheo_dzog::form::{self, FormSample};
use rheo_dzog::radiance::imaging_jacobian;

use crate::material::{water_section, MaterialSection};
use crate::q2::Q2Level;

pub const CAUSTIC_DIMS: [usize; 2] = [128, 128];
/// Which sources feed this chart. The chart is a source relation, not a
/// sun-only special case.
pub const CAUSTIC_SOURCE_SUN: u32 = 1;
pub const CAUSTIC_SOURCE_LIGHT: u32 = 2;
/// Upper bound of the chart array one frame can carry.
pub const MAX_CAUSTIC_CHARTS: usize = 8;
/// Presentation gain of the sun's caustic (the previous shader constant).
pub const SUN_CAUSTIC_GAIN: f32 = 0.8;

/// What the chart's boundary is, carried as provenance rather than inferred
/// from a magic radius: a heightfield surface or a glass lens volume.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChartBoundary {
    Surface,
    Lens,
    /// Precomputed 2D world-space field radiance grid (e.g. live
    /// `rheo_holomovement` wave/interference/`Q` floor projection). Skips
    /// boundary ray integration in `build()` and `set_lights()`.
    FieldGrid,
}

/// A triangular heightfield prism: a ridge with two planar slopes. It is a
/// profile record, not a second chart type; the same surface refraction and
/// receiver mapping carry the water wave.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PrismSection {
    /// Apex height above `plane_y`.
    pub apex: f32,
    /// Height drop per metre from the apex.
    pub slope: f32,
    /// 0: ridge along z (height varies with x); 1: ridge along x.
    pub ridge: usize,
    /// Apex offset in chart-local coordinates along the varying axis.
    pub offset: f32,
}

/// One refractive boundary chart. The plane is Y-up; `normal` is the mean
/// boundary normal, and the wave is a deterministic height perturbation.
#[derive(Clone, Debug, PartialEq)]
pub struct RefractiveChart {
    pub min: [f32; 3],
    pub max: [f32; 3],
    pub plane_y: f32,
    /// Receiver plane where the focused light lands. It is a section relation,
    /// not a hidden 64 m offset.
    pub receiver_y: f32,
    /// Use the normalized boundary form as the focus weight. The A/B can turn
    /// it off without changing the source amplitude.
    pub form_focus: bool,
    /// Use the normalized boundary form for the water normal projection.
    pub normal_form: bool,
    pub normal: [f32; 3],
    pub material: MaterialSection,
    pub emitter_radius: f32,
    pub sun_direction: [f32; 3],
    pub sun_color: [f32; 3],
    pub source_mask: u32,
    pub wave_amplitude: f32,
    pub wave_frequency: f32,
    pub phase: f32,
    /// Per-channel IOR. Water uses three equal values; a prism disperses.
    pub ior_rgb: [f32; 3],
    /// A triangular heightfield prism; `None` uses the wave profile.
    pub prism: Option<PrismSection>,
    /// The boundary relation. The old `lens_radius > 0` test was a type flag;
    /// the chart now states whether it is a surface or a lens volume.
    pub boundary: ChartBoundary,
    /// Finite-difference span for the receiver Jacobian, in metres. It must be
    /// small against the boundary's own form scale (a prism slope, a wave).
    pub jacobian_span: f32,
    /// A glass lens section: when `lens_radius > 0`, the chart is the sphere
    /// lens caustic on the receiver plane and the water wave is unused.
    pub lens_center: [f32; 3],
    pub lens_radius: f32,
    pub lens_ior: f32,
    pub lens_absorption: [f32; 3],
    pub lens_density: f32,
    pub lens_light: [f32; 3],
    pub lens_light_radius: f32,
    pub lens_light_color: [f32; 3],
    pub lens_light_intensity: f32,
    /// Dynamic lights above the boundary, rebuilt when the light section moves.
    pub lights: Vec<crate::room::RoomLight>,
    /// Focused radiance per texel, RGB, already scaled by each source.
    pub caustic: Vec<[f32; 3]>,
    /// Cached static focus grids from `build_focus`: the sun's grid and one
    /// grid per light (in `lights` order), unscaled by source colour/gain.
    /// Focus depends on boundary form + source geometry (both static per
    /// chart); only gains flicker. `refresh_gains` recombines these grids
    /// with current intensities instead of re-integrating the boundary
    /// (~177 ms measured per rebuild at 64x64x16 lights, ledger 8.61).
    /// Empty until the surface path builds; lens/prism charts never fill.
    pub focus_sun: Vec<[f32; 3]>,
    pub focus_lights: Vec<Vec<[f32; 3]>>,
}

impl RefractiveChart {
    /// One chart per connected water surface. Two pools separated by land are
    /// two sections, not one bounding rectangle with dry cells.
    pub fn from_level_all(
        level: &Q2Level,
        sun_direction: [f32; 3],
        sun_color: [f32; 3],
    ) -> Vec<Self> {
        let water: Vec<usize> = level
            .triangles
            .iter()
            .enumerate()
            .filter(|(_, triangle)| {
                let material = &level.materials[triangle.material as usize];
                material.watery && triangle.normal[1] > 0.5
            })
            .map(|(index, _)| index)
            .collect();
        if water.is_empty() {
            return Vec::new();
        }
        // Connectivity is a relation on overlapping ground footprints, not on
        // a page box. Brush faces of one pool often do not share vertices;
        // separate pools do not overlap in XZ.
        let margin = 0.05;
        let bounds: Vec<([f32; 2], [f32; 2])> = water
            .iter()
            .map(|&index| {
                let mut lo = [f32::INFINITY; 2];
                let mut hi = [f32::NEG_INFINITY; 2];
                for point in level.triangles[index].p {
                    for (axis, source) in [0usize, 2].into_iter().enumerate() {
                        lo[axis] = lo[axis].min(point[source]);
                        hi[axis] = hi[axis].max(point[source]);
                    }
                }
                (lo, hi)
            })
            .collect();
        let mut parent: Vec<usize> = (0..water.len()).collect();
        fn find(parent: &mut [usize], index: usize) -> usize {
            let mut root = index;
            while parent[root] != root {
                root = parent[root];
            }
            let mut cursor = index;
            while parent[cursor] != cursor {
                let next = parent[cursor];
                parent[cursor] = root;
                cursor = next;
            }
            root
        }
        let mut order: Vec<usize> = (0..water.len()).collect();
        order.sort_by(|a, b| bounds[*a].0[0].total_cmp(&bounds[*b].0[0]));
        for (position, &a) in order.iter().enumerate() {
            for &b in &order[position + 1..] {
                if bounds[b].0[0] > bounds[a].1[0] + margin {
                    break;
                }
                let overlap = bounds[a].1[1] + margin >= bounds[b].0[1]
                    && bounds[b].1[1] + margin >= bounds[a].0[1];
                if overlap {
                    let root_a = find(&mut parent, a);
                    let root_b = find(&mut parent, b);
                    if root_a != root_b {
                        parent[root_b] = root_a;
                    }
                }
            }
        }
        let mut groups: std::collections::BTreeMap<usize, Vec<usize>> =
            std::collections::BTreeMap::new();
        for slot in 0..water.len() {
            let root = find(&mut parent, slot);
            groups.entry(root).or_default().push(water[slot]);
        }
        let mut charts: Vec<Self> = groups
            .into_values()
            .map(|triangles| Self::from_triangles(level, &triangles, sun_direction, sun_color))
            .collect();
        // Stable order: the world's first corner leads.
        charts.sort_by(|a, b| {
            a.min[0]
                .total_cmp(&b.min[0])
                .then(a.min[2].total_cmp(&b.min[2]))
        });
        charts.truncate(MAX_CAUSTIC_CHARTS);
        charts
    }

    /// One chart over every watery face. Compatibility for single-pool levels.
    pub fn from_level(
        level: &Q2Level,
        sun_direction: [f32; 3],
        sun_color: [f32; 3],
    ) -> Option<Self> {
        Self::from_level_all(level, sun_direction, sun_color)
            .into_iter()
            .next()
    }

    fn from_triangles(
        level: &Q2Level,
        triangles: &[usize],
        sun_direction: [f32; 3],
        sun_color: [f32; 3],
    ) -> Self {
        let mut min = [f32::INFINITY; 3];
        let mut max = [f32::NEG_INFINITY; 3];
        for &index in triangles {
            for point in level.triangles[index].p {
                for axis in 0..3 {
                    min[axis] = min[axis].min(point[axis]);
                    max[axis] = max[axis].max(point[axis]);
                }
            }
        }
        let plane_y = max[1];
        // The receiver is the first horizontal surface below the pool, not a
        // fixed 64 m. A shallow lake's caustic belongs on its own bed.
        let mut receiver_y = f32::NEG_INFINITY;
        for triangle in &level.triangles {
            let material = &level.materials[triangle.material as usize];
            if material.watery || triangle.normal[1] <= 0.5 {
                continue;
            }
            if triangle.p.iter().all(|p| p[1] < plane_y - 0.01)
                && triangle.p.iter().any(|p| {
                    p[0] >= min[0] - 0.2
                        && p[0] <= max[0] + 0.2
                        && p[2] >= min[2] - 0.2
                        && p[2] <= max[2] + 0.2
                })
            {
                let y = triangle
                    .p
                    .iter()
                    .map(|p| p[1])
                    .fold(f32::NEG_INFINITY, f32::max);
                receiver_y = receiver_y.max(y);
            }
        }
        if !receiver_y.is_finite() {
            receiver_y = plane_y - 64.0;
        }
        let mut chart = Self {
            min,
            max,
            plane_y,
            receiver_y,
            form_focus: true,
            normal_form: true,
            normal: [0.0, 1.0, 0.0],
            material: water_section(),
            emitter_radius: 4.0,
            sun_direction: normalize(sun_direction),
            sun_color,
            source_mask: CAUSTIC_SOURCE_SUN,
            // A lake ripple, not the waterfall's long swell: 8 cm at a 7 m
            // wavelength focuses visibly across a terrace pool.
            wave_amplitude: 0.25,
            wave_frequency: 4.0,
            phase: 0.0,
            ior_rgb: [1.333; 3],
            prism: None,
            boundary: ChartBoundary::Surface,
            // Quarter-metre span against a 1.6 m ripple: the receiver
            // Jacobian must resolve the caustic fold, not average it away.
            jacobian_span: 0.25,
            lens_center: [0.0; 3],
            lens_radius: 0.0,
            lens_ior: 1.0,
            lens_absorption: [0.0; 3],
            lens_density: 0.0,
            lens_light: [0.0; 3],
            lens_light_radius: 0.0,
            lens_light_color: [0.0; 3],
            lens_light_intensity: 0.0,
            lights: Vec::new(),
            caustic: vec![[1.0; 3]; CAUSTIC_DIMS[0] * CAUSTIC_DIMS[1]],
            focus_sun: Vec::new(),
            focus_lights: Vec::new(),
        };
        chart.build();
        chart
    }

    /// The lens boundary form: the sphere's mean curvature, normalized by the
    /// same form operator the water chart uses for its height.
    pub fn lens_form(&self) -> FormSample {
        let curvature = 1.0 / self.lens_radius.max(1.0e-3);
        FormSample {
            value: self.lens_radius,
            gradient: [0.0; 3],
            laplacian: -2.0 / self.lens_radius.max(1.0e-3),
            curvature,
        }
    }

    /// The receiver patch a lens focuses onto the plane: the undeviated
    /// light -> lens centre ray is the centre, and the light's projected
    /// radius sizes it. A level source falls back to the lens footprint.
    pub fn lens_receiver_bounds(
        lens_center: [f32; 3],
        lens_radius: f32,
        light: [f32; 3],
        light_radius: f32,
        receiver_y: f32,
    ) -> ([f32; 3], [f32; 3]) {
        let ray = [
            lens_center[0] - light[0],
            lens_center[1] - light[1],
            lens_center[2] - light[2],
        ];
        let t = if ray[1].abs() > 1.0e-4 {
            (receiver_y - light[1]) / ray[1]
        } else {
            -1.0
        };
        let (cx, cz) = if t > 0.0 {
            (light[0] + ray[0] * t, light[2] + ray[2] * t)
        } else {
            (lens_center[0], lens_center[2])
        };
        let object = length(ray).max(1.0e-4);
        let travel = object * t.max(0.0);
        let half = (light_radius * 2.0 * travel / object)
            .max(lens_radius * 0.5)
            .clamp(0.6, 5.0);
        (
            [cx - half, receiver_y, cz - half],
            [cx + half, receiver_y, cz + half],
        )
    }

    /// A glass sphere as one local caustic chart. The receiver plane, lens,
    /// source and absorption are the same relation the water chart carries.
    /// The receiver patch is derived from the light-lens axis, not authored.
    pub fn from_lens(
        receiver_y: f32,
        lens_center: [f32; 3],
        lens_radius: f32,
        lens_ior: f32,
        lens_absorption: [f32; 3],
        lens_density: f32,
        lens_light: [f32; 3],
        lens_light_radius: f32,
        lens_light_color: [f32; 3],
        lens_light_intensity: f32,
    ) -> Self {
        let (min, max) = Self::lens_receiver_bounds(
            lens_center,
            lens_radius,
            lens_light,
            lens_light_radius,
            receiver_y,
        );
        let mut material = water_section();
        material.absorption = lens_absorption;
        let mut chart = Self {
            min,
            max,
            plane_y: lens_center[1] + lens_radius,
            receiver_y,
            form_focus: true,
            normal_form: false,
            normal: [0.0, 1.0, 0.0],
            material,
            emitter_radius: lens_light_radius,
            sun_direction: [0.0, 1.0, 0.0],
            sun_color: [0.0; 3],
            source_mask: 0,
            wave_amplitude: 0.0,
            wave_frequency: 0.0,
            phase: 0.0,
            ior_rgb: [lens_ior; 3],
            prism: None,
            boundary: ChartBoundary::Lens,
            jacobian_span: 1.0,
            lens_center,
            lens_radius,
            lens_ior,
            lens_absorption,
            lens_density,
            lens_light,
            lens_light_radius,
            lens_light_color,
            lens_light_intensity,
            lights: Vec::new(),
            caustic: vec![[0.0; 3]; CAUSTIC_DIMS[0] * CAUSTIC_DIMS[1]],
            focus_sun: Vec::new(),
            focus_lights: Vec::new(),
        };
        chart.build();
        chart
    }

    /// A triangular prism as one heightfield receiver chart. The three IORs
    /// are the same surface law sampled at three wavelengths; dispersion is
    /// the difference, not a separate chart or shader branch.
    #[allow(clippy::too_many_arguments)]
    pub fn from_prism(
        min: [f32; 3],
        max: [f32; 3],
        plane_y: f32,
        receiver_y: f32,
        prism: PrismSection,
        ior_rgb: [f32; 3],
        sun_direction: [f32; 3],
        sun_color: [f32; 3],
    ) -> Self {
        let mut material = water_section();
        material.ior = (ior_rgb[0] + ior_rgb[1] + ior_rgb[2]) / 3.0;
        material.absorption = [0.0; 3];
        let mut chart = Self {
            min: [min[0], plane_y, min[2]],
            max: [max[0], plane_y, max[2]],
            plane_y,
            receiver_y,
            form_focus: true,
            normal_form: false,
            normal: [0.0, 1.0, 0.0],
            material,
            emitter_radius: 0.0,
            sun_direction,
            sun_color,
            source_mask: CAUSTIC_SOURCE_SUN,
            wave_amplitude: 0.0,
            wave_frequency: 0.0,
            phase: 0.0,
            ior_rgb,
            prism: Some(prism),
            boundary: ChartBoundary::Surface,
            jacobian_span: 0.05,
            lens_center: [0.0; 3],
            lens_radius: 0.0,
            lens_ior: 1.0,
            lens_absorption: [0.0; 3],
            lens_density: 0.0,
            lens_light: [0.0; 3],
            lens_light_radius: 0.0,
            lens_light_color: [0.0; 3],
            lens_light_intensity: 0.0,
            lights: Vec::new(),
            caustic: vec![[0.0; 3]; CAUSTIC_DIMS[0] * CAUSTIC_DIMS[1]],
            focus_sun: Vec::new(),
            focus_lights: Vec::new(),
        };
        chart.build();
        chart
    }

    /// A prism is a translation of the surface grid, not a Jacobian at the
    /// same xz: the dispersive displacement is the caustic. Bake the forward
    /// splat per channel at the chart resolution; the test resolves it higher
    /// and compares the support.
    fn build_prism(&mut self) {
        let samples = CAUSTIC_DIMS[0] * CAUSTIC_DIMS[1] * 16;
        let center = [
            0.5 * (self.min[0] + self.max[0]),
            self.plane_y,
            0.5 * (self.min[2] + self.max[2]),
        ];
        let mut channels = vec![[0.0f32; CAUSTIC_DIMS[0] * CAUSTIC_DIMS[1]]; 3];
        for (axis, channel) in channels.iter_mut().enumerate() {
            let ior = self.ior_rgb[axis];
            let sun = self.reference_ior(self.receiver_y, samples, ior);
            let gain = self.sun_color[axis] * SUN_CAUSTIC_GAIN;
            for (value, bin) in channel.iter_mut().zip(sun.iter()) {
                *value = *bin * gain;
            }
            for light in &self.lights {
                let position = light.position;
                let bins = self.splat_ior(self.receiver_y, samples, ior, move |q| {
                    normalize([position[0] - q[0], position[1] - q[1], position[2] - q[2]])
                });
                let offset = [
                    light.position[0] - center[0],
                    light.position[1] - center[1],
                    light.position[2] - center[2],
                ];
                let d2 = offset[0] * offset[0] + offset[1] * offset[1] + offset[2] * offset[2];
                let light_gain = light.intensity / (0.6 + d2);
                for (value, bin) in channel.iter_mut().zip(bins.iter()) {
                    *value += light.color[axis] * light_gain * bin;
                }
            }
        }
        for (index, texel) in self.caustic.iter_mut().enumerate() {
            texel[0] = channels[0][index];
            texel[1] = channels[1][index];
            texel[2] = channels[2][index];
        }
    }

    /// A fine receiver chart where the coarse fold is smaller than its texel
    /// Nyquist limit. The fine chart is the same lens relation on a tighter
    /// receiver patch; the scene puts it ahead of the coarse chart so the
    /// shader's containment test selects it first.
    pub fn refine(&self) -> Option<Self> {
        if self.boundary == ChartBoundary::FieldGrid {
            return None;
        }
        if self.boundary != ChartBoundary::Lens {
            return None;
        }
        let luminance = |value: &[f32; 3]| value[0] + value[1] + value[2];
        let peak = self.caustic.iter().map(luminance).fold(0.0f32, f32::max);
        if peak <= 1.0e-4 {
            return None;
        }
        let threshold = peak * 0.01;
        let mut min_x = CAUSTIC_DIMS[0];
        let mut max_x = 0usize;
        let mut min_z = CAUSTIC_DIMS[1];
        let mut max_z = 0usize;
        for z in 0..CAUSTIC_DIMS[1] {
            for x in 0..CAUSTIC_DIMS[0] {
                if luminance(&self.caustic[z * CAUSTIC_DIMS[0] + x]) >= threshold {
                    min_x = min_x.min(x);
                    max_x = max_x.max(x);
                    min_z = min_z.min(z);
                    max_z = max_z.max(z);
                }
            }
        }
        if min_x > max_x || min_z > max_z {
            return None;
        }
        let sx = (self.max[0] - self.min[0]).max(1.0e-4);
        let sz = (self.max[2] - self.min[2]).max(1.0e-4);
        let support_x = (max_x - min_x + 1) as f32 / CAUSTIC_DIMS[0] as f32 * sx;
        let support_z = (max_z - min_z + 1) as f32 / CAUSTIC_DIMS[1] as f32 * sz;
        // Refine only where the fold is tighter than the coarse quarter: one
        // Nyquist level, not a second full-resolution chart.
        if support_x > sx * 0.25 || support_z > sz * 0.25 {
            return None;
        }
        let center_x = self.min[0] + (min_x + max_x + 1) as f32 * 0.5 / CAUSTIC_DIMS[0] as f32 * sx;
        let center_z = self.min[2] + (min_z + max_z + 1) as f32 * 0.5 / CAUSTIC_DIMS[1] as f32 * sz;
        let half_x = sx * 0.125;
        let half_z = sz * 0.125;
        let mut fine = self.clone();
        fine.min[0] = (center_x - half_x).max(self.min[0]);
        fine.max[0] = (center_x + half_x).min(self.max[0]);
        fine.min[2] = (center_z - half_z).max(self.min[2]);
        fine.max[2] = (center_z + half_z).min(self.max[2]);
        if fine.max[0] - fine.min[0] >= sx || fine.max[2] - fine.min[2] >= sz {
            return None;
        }
        fine.build();
        Some(fine)
    }

    fn build_lens(&mut self) {
        let sx = (self.max[0] - self.min[0]).max(1.0e-4);
        let sz = (self.max[2] - self.min[2]).max(1.0e-4);
        let center = self.lens_center;
        let radius = self.lens_radius.max(1.0e-4);
        let ior = self.lens_ior.max(1.0);
        let light = self.lens_light;
        let light_radius = self.lens_light_radius.max(1.0e-4);
        let form = if self.form_focus {
            self.lens_form().focus()
        } else {
            1.0
        };
        let object = length([
            light[0] - center[0],
            light[1] - center[1],
            light[2] - center[2],
        ]);
        for z in 0..CAUSTIC_DIMS[1] {
            for x in 0..CAUSTIC_DIMS[0] {
                let px = self.min[0] + (x as f32 + 0.5) / CAUSTIC_DIMS[0] as f32 * sx;
                let pz = self.min[2] + (z as f32 + 0.5) / CAUSTIC_DIMS[1] as f32 * sz;
                let p = [px, self.receiver_y, pz];
                let offset = [light[0] - p[0], light[1] - p[1], light[2] - p[2]];
                let distance = length(offset);
                if distance <= 1.0e-5 {
                    continue;
                }
                let dir = normalize(offset);
                let oc = [p[0] - center[0], p[1] - center[1], p[2] - center[2]];
                let b = dot(oc, dir);
                let c = dot(oc, oc) - radius * radius;
                let disc = b * b - c;
                if disc < 0.0 {
                    continue;
                }
                let entry = -b - disc.sqrt();
                if entry <= 0.0 || entry >= distance {
                    continue;
                }
                let p_entry = [
                    p[0] + dir[0] * entry,
                    p[1] + dir[1] * entry,
                    p[2] + dir[2] * entry,
                ];
                let n_entry = normalize([
                    p_entry[0] - center[0],
                    p_entry[1] - center[1],
                    p_entry[2] - center[2],
                ]);
                let inside = refract(dir, n_entry, 1.0 / ior);
                if dot(inside, inside) < 0.5 {
                    continue;
                }
                let oc2 = [
                    p_entry[0] - center[0],
                    p_entry[1] - center[1],
                    p_entry[2] - center[2],
                ];
                let b2 = dot(oc2, inside);
                let c2 = dot(oc2, oc2) - radius * radius;
                let disc2 = b2 * b2 - c2;
                if disc2 < 0.0 {
                    continue;
                }
                let exit = -b2 + disc2.sqrt();
                if exit <= 0.0 {
                    continue;
                }
                let p_exit = [
                    p_entry[0] + inside[0] * exit,
                    p_entry[1] + inside[1] * exit,
                    p_entry[2] + inside[2] * exit,
                ];
                let n_exit = normalize([
                    p_exit[0] - center[0],
                    p_exit[1] - center[1],
                    p_exit[2] - center[2],
                ]);
                let outside = refract(inside, n_exit, ior);
                if dot(outside, outside) < 0.5 {
                    continue;
                }
                let to_light = [
                    light[0] - p_exit[0],
                    light[1] - p_exit[1],
                    light[2] - p_exit[2],
                ];
                let t_light = dot(to_light, outside);
                if t_light <= 0.0 {
                    continue;
                }
                let miss = length([
                    p_exit[0] + outside[0] * t_light - light[0],
                    p_exit[1] + outside[1] * t_light - light[1],
                    p_exit[2] + outside[2] * t_light - light[2],
                ]);
                if miss > light_radius {
                    continue;
                }
                let absorb = [
                    (-self.lens_absorption[0] * self.lens_density * exit).exp(),
                    (-self.lens_absorption[1] * self.lens_density * exit).exp(),
                    (-self.lens_absorption[2] * self.lens_density * exit).exp(),
                ];
                let t = ((miss / light_radius - 0.35) / 0.65).clamp(0.0, 1.0);
                let focus = 1.0 - t * t * (3.0 - 2.0 * t);
                let image = length([p[0] - center[0], p[1] - center[1], p[2] - center[2]]);
                // One curvature law for parallel and finite conjugates: the
                // receiver's inverse magnification, not a peak gain stamped
                // across the whole patch.
                let gain = imaging_jacobian(radius, ior, object, image).clamp(1.0, 32.0);
                let falloff = self.lens_light_intensity / (0.6 + distance * distance);
                let scale = falloff * focus * gain * form;
                for axis in 0..3 {
                    self.caustic[z * CAUSTIC_DIMS[0] + x][axis] =
                        self.lens_light_color[axis] * absorb[axis] * scale;
                }
            }
        }
    }

    /// Attach the frame's caustic-light section. Rebuilding bakes the source
    /// spectrum into every texel, so the shader samples radiance directly.
    /// Build a precomputed floor-plane field radiance chart (e.g. `ψ`, `|ψ|²`,
    /// `Q`, or classical mixture `|ψ₁|²+|ψ₂|²` from `rheo_holomovement`) sampled
    /// directly by `room.wgsl`'s existing `receiver_caustic` path at zero extra
    /// shader/register cost. `tag` changes trigger GPU re-upload.
    pub fn from_field_grid(
        min_xz: [f32; 2],
        max_xz: [f32; 2],
        plane_y: f32,
        receiver_y: f32,
        tag: f32,
        caustic: Vec<[f32; 3]>,
    ) -> Self {
        let mut chart = Self {
            min: [min_xz[0], plane_y, min_xz[1]],
            max: [max_xz[0], plane_y, max_xz[1]],
            plane_y,
            receiver_y,
            form_focus: false,
            normal_form: false,
            normal: [0.0, 1.0, 0.0],
            material: water_section(),
            emitter_radius: 0.0,
            sun_direction: [0.0, 1.0, 0.0],
            sun_color: [1.0, 1.0, 1.0],
            source_mask: CAUSTIC_SOURCE_LIGHT,
            wave_amplitude: 0.0,
            wave_frequency: tag,
            phase: tag,
            ior_rgb: [1.0; 3],
            prism: None,
            boundary: ChartBoundary::FieldGrid,
            jacobian_span: 0.0,
            lens_center: [0.0; 3],
            lens_radius: 0.0,
            lens_ior: 1.0,
            lens_absorption: [0.0; 3],
            lens_density: 0.0,
            lens_light: [0.0; 3],
            lens_light_radius: 0.0,
            lens_light_color: [0.0; 3],
            lens_light_intensity: 0.0,
            lights: Vec::new(),
            caustic,
            focus_sun: Vec::new(),
            focus_lights: Vec::new(),
        };
        let expected = CAUSTIC_DIMS[0] * CAUSTIC_DIMS[1];
        if chart.caustic.len() != expected {
            chart.caustic.resize(expected, [0.0; 3]);
        }
        chart
    }

    pub fn set_lights(&mut self, lights: Vec<crate::room::RoomLight>) {
        if self.boundary == ChartBoundary::FieldGrid {
            return;
        }
        // Gains-only update: focus grids bake light positions/radii, so an
        // intensity/color change (lamp flicker) recombines gains instead
        // of re-integrating the boundary. Any geometry change rebuilds.
        let same_geom = self.lights.len() == lights.len()
            && !self.lights.is_empty()
            && self.lights.iter().zip(&lights).all(|(a, b)| {
                a.position == b.position
                    && a.radius == b.radius
                    && a.direction == b.direction
                    && a.outer_cos == b.outer_cos
                    && a.inner_cos == b.inner_cos
            });
        // Lens charts have no `focus_sun` cache; when only the single caustic
        // light's intensity/color flickers, linearly rescale the already-built
        // radiance grid in ~0.05 ms instead of re-tracing `build_lens()` (~1.1 s).
        if self.boundary == ChartBoundary::Lens && same_geom && self.lights.len() == 1 {
            let old = &self.lights[0];
            let new = &lights[0];
            let old_ok = old.intensity > 1.0e-6
                && old.color.iter().all(|&c| c > 1.0e-6);
            if old_ok && self.caustic.iter().any(|p| p[0] > 0.0 || p[1] > 0.0 || p[2] > 0.0) {
                let scale = [
                    (new.intensity * new.color[0]) / (old.intensity * old.color[0]),
                    (new.intensity * new.color[1]) / (old.intensity * old.color[1]),
                    (new.intensity * new.color[2]) / (old.intensity * old.color[2]),
                ];
                if scale.iter().all(|s| s.is_finite() && *s >= 0.0) {
                    for texel in &mut self.caustic {
                        texel[0] *= scale[0];
                        texel[1] *= scale[1];
                        texel[2] *= scale[2];
                    }
                    self.lights = lights;
                    self.source_mask |= CAUSTIC_SOURCE_LIGHT;
                    return;
                }
            }
        }
        let gains_only = !self.focus_sun.is_empty()
            && self.focus_lights.len() == lights.len()
            && self
                .lights
                .iter()
                .zip(&lights)
                .all(|(a, b)| a.position == b.position && a.radius == b.radius);
        self.lights = lights;
        if !self.lights.is_empty() {
            self.source_mask |= CAUSTIC_SOURCE_LIGHT;
        }
        if gains_only {
            self.refresh_gains();
        } else {
            self.build();
        }
    }

    pub fn build(&mut self) {
        if self.boundary == ChartBoundary::FieldGrid {
            return;
        }
        if self.boundary == ChartBoundary::Lens {
            self.build_lens();
            return;
        }
        if self.prism.is_some() {
            self.build_prism();
            return;
        }
        // Static part: per-source focus grids (boundary form x analytic
        // refraction). Gains are the only time-varying part and recombine
        // in refresh_gains; build() fills both and ends with a refresh, so
        // a rebuilt chart is pixel-identical to the pre-split build.
        let cells = CAUSTIC_DIMS[0] * CAUSTIC_DIMS[1];
        self.focus_sun = vec![[0.0; 3]; cells];
        self.focus_lights = vec![vec![[0.0; 3]; cells]; self.lights.len()];
        let sx = (self.max[0] - self.min[0]).max(1.0e-4);
        let sz = (self.max[2] - self.min[2]).max(1.0e-4);
        let receiver_y = self.receiver_y;
        for z in 0..CAUSTIC_DIMS[1] {
            for x in 0..CAUSTIC_DIMS[0] {
                let px = self.min[0] + (x as f32 + 0.5) / CAUSTIC_DIMS[0] as f32 * sx;
                let pz = self.min[2] + (z as f32 + 0.5) / CAUSTIC_DIMS[1] as f32 * sz;
                let p = [px, receiver_y, pz];
                let idx = z * CAUSTIC_DIMS[0] + x;
                let form = if self.form_focus {
                    self.boundary_form(px, pz).focus()
                } else {
                    1.0
                };
                let direction = self.sun_direction;
                let sun_incident = move |_| direction;
                for axis in 0..3 {
                    self.focus_sun[idx][axis] =
                        self.analytic_from_ior(p, 1.0, &sun_incident, self.ior_rgb[axis]) * form;
                }
                for (li, light) in self.lights.iter().enumerate() {
                    let position = light.position;
                    let radius = light.radius;
                    let incident = |q: [f32; 3]| {
                        normalize([position[0] - q[0], position[1] - q[1], position[2] - q[2]])
                    };
                    for axis in 0..3 {
                        self.focus_lights[li][idx][axis] =
                            form * self.analytic_from_ior(p, radius, &incident, self.ior_rgb[axis]);
                    }
                }
            }
        }
        self.refresh_gains();
    }

    /// Recombine the cached focus grids with the current lights' gains.
    /// Caller updates `lights` intensities first (the flicker path); source
    /// geometry must not change — positions/radii are baked into the focus
    /// grids, so a moved light requires a full `build()`. Falls back to
    /// `build()` when no focus grids exist (lens/prism charts).
    pub fn refresh_gains(&mut self) {
        if self.focus_sun.is_empty() || self.focus_lights.len() != self.lights.len() {
            self.build();
            return;
        }
        let center = [
            0.5 * (self.min[0] + self.max[0]),
            self.plane_y,
            0.5 * (self.min[2] + self.max[2]),
        ];
        let gains: Vec<f32> = self
            .lights
            .iter()
            .map(|light| {
                let offset = [
                    light.position[0] - center[0],
                    light.position[1] - center[1],
                    light.position[2] - center[2],
                ];
                let d2 = offset[0] * offset[0] + offset[1] * offset[1] + offset[2] * offset[2];
                light.intensity / (0.6 + d2)
            })
            .collect();
        for (idx, rgb) in self.caustic.iter_mut().enumerate() {
            let sun = self.focus_sun[idx];
            let mut acc = [
                self.sun_color[0] * SUN_CAUSTIC_GAIN * sun[0],
                self.sun_color[1] * SUN_CAUSTIC_GAIN * sun[1],
                self.sun_color[2] * SUN_CAUSTIC_GAIN * sun[2],
            ];
            for (li, light) in self.lights.iter().enumerate() {
                let focus = self.focus_lights[li][idx];
                for axis in 0..3 {
                    acc[axis] += light.color[axis] * gains[li] * focus[axis];
                }
            }
            *rgb = acc;
        }
    }

    /// The normalized form of the refractive boundary at a surface point:
    /// the same form operator the GPE probe uses, projected onto the chart
    /// height. It is a measurement; the caustic focus is its physical
    /// projection when a consumer needs it.
    pub fn boundary_form(&self, x: f32, z: f32) -> FormSample {
        form::sample_at([x, self.plane_y, z], [0.5, 0.0, 0.5], 1.0e-4, |p| {
            self.height(p[0], p[2])
        })
    }

    /// The normalized water-normal weight at a surface point. It is the same
    /// form focus the shader uses; the shader duplicates the analytic wave to
    /// avoid a texture fetch, so this is the CPU reference.
    pub fn normal_form_weight(&self, x: f32, z: f32) -> f32 {
        self.boundary_form(x, z).focus()
    }

    /// Bilinear caustic radiance at a world XZ position. Depth absorption is
    /// applied by [`Self::transport`].
    pub fn sample(&self, x: f32, z: f32) -> [f32; 3] {
        let sx = (self.max[0] - self.min[0]).max(1.0e-4);
        let sz = (self.max[2] - self.min[2]).max(1.0e-4);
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
        let mut value = [0.0; 3];
        for axis in 0..3 {
            let top = a[axis] + (b[axis] - a[axis]) * fx;
            let bottom = c[axis] + (d[axis] - c[axis]) * fx;
            value[axis] = top + (bottom - top) * fz;
        }
        value
    }

    pub fn transport(&self, p: [f32; 3]) -> [f32; 3] {
        if p[1] >= self.plane_y {
            return [0.0; 3];
        }
        let depth = (self.plane_y - p[1]).max(0.0);
        let value = self.sample(p[0], p[2]);
        [
            value[0] * (-self.material.absorption[0] * depth).exp(),
            value[1] * (-self.material.absorption[1] * depth).exp(),
            value[2] * (-self.material.absorption[2] * depth).exp(),
        ]
    }

    fn height(&self, x: f32, z: f32) -> f32 {
        // Chart-local coordinates: the profile must translate with the chart,
        // not with the world origin.
        let lx = x - self.min[0];
        let lz = z - self.min[2];
        if let Some(prism) = self.prism {
            let local = if prism.ridge == 0 { lx } else { lz };
            return self.plane_y + prism.apex - prism.slope * (local - prism.offset).abs();
        }
        // Two equal, orthogonal waves: one ridge gives bands; a caustic
        // network needs a diamond interference web. The axes are (1, 0.7)
        // and (0.7, -1). A low-frequency warp breaks the stamped regularity:
        // real ripple focus is an irregular web, not a lattice.
        let warp = 0.45 * (1.3 * lx + 0.4 * lz + self.phase).sin()
            + 0.35 * (0.5 * lx - 1.1 * lz + 2.0).sin();
        let primary =
            (self.wave_frequency * (lx + 0.7 * lz) + self.phase + warp).sin();
        let cross =
            (self.wave_frequency * (0.7 * lx - lz) + 1.3 + self.phase + 0.8 * warp).sin();
        self.plane_y + self.wave_amplitude * (primary + cross)
    }

    fn normal_at(&self, x: f32, z: f32) -> [f32; 3] {
        let e = 0.5;
        let dx = (self.height(x + e, z) - self.height(x - e, z)) / (2.0 * e);
        let dz = (self.height(x, z + e) - self.height(x, z - e)) / (2.0 * e);
        normalize([-dx, 1.0, -dz])
    }

    fn surface_refract(
        &self,
        x: f32,
        z: f32,
        incident: &impl Fn([f32; 3]) -> [f32; 3],
        ior: f32,
    ) -> [f32; 3] {
        let normal = self.normal_at(x, z);
        let q = [x, self.height(x, z), z];
        let to_source = incident(q);
        refract(
            [-to_source[0], -to_source[1], -to_source[2]],
            normal,
            1.0 / ior.max(1.0),
        )
    }

    fn receiver(
        &self,
        x: f32,
        z: f32,
        receiver_y: f32,
        incident: &impl Fn([f32; 3]) -> [f32; 3],
        ior: f32,
    ) -> Option<[f32; 3]> {
        let mut q = [x, self.height(x, z), z];
        let mut t = self.surface_refract(x, z, incident, ior);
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
            t = self.surface_refract(q[0], q[2], incident, ior);
        }
        let depth = q[1] - receiver_y;
        let travel = depth / -t[1];
        Some([q[0] + t[0] * travel, receiver_y, q[2] + t[2] * travel])
    }

    /// Area ratio of the refracted boundary mapping, softened by the finite
    /// source size. `incident` returns the direction to the source at a point
    /// on the surface, so the sun and a point light share one relation.
    fn analytic_from_ior(
        &self,
        p: [f32; 3],
        emitter_radius: f32,
        incident: impl Fn([f32; 3]) -> [f32; 3],
        ior: f32,
    ) -> f32 {
        let radius = self.emitter_radius * emitter_radius.max(1.0);
        let offsets = [
            [0.0, 0.0],
            [radius, 0.0],
            [-radius, 0.0],
            [0.0, radius],
            [0.0, -radius],
        ];
        let mut sum = 0.0;
        for offset in offsets {
            sum += self.analytic_point_with(
                [p[0] + offset[0], p[1], p[2] + offset[1]],
                &incident,
                ior,
            );
        }
        sum / offsets.len() as f32
    }

    fn analytic_from(
        &self,
        p: [f32; 3],
        emitter_radius: f32,
        incident: impl Fn([f32; 3]) -> [f32; 3],
    ) -> f32 {
        self.analytic_from_ior(p, emitter_radius, incident, self.material.ior)
    }

    /// Sun-only analytic caustic (compatibility and tests).
    pub fn analytic(&self, p: [f32; 3], emitter_radius: f32) -> f32 {
        let direction = self.sun_direction;
        self.analytic_from(p, emitter_radius, move |_| direction)
    }

    fn analytic_point_with(
        &self,
        p: [f32; 3],
        incident: &impl Fn([f32; 3]) -> [f32; 3],
        ior: f32,
    ) -> f32 {
        let e = self.jacobian_span.max(1.0e-3);
        let Some(r0) = self.receiver(p[0], p[2], p[1], incident, ior) else {
            return 0.0;
        };
        let Some(rx) = self.receiver(p[0] + e, p[2], p[1], incident, ior) else {
            return 0.0;
        };
        let Some(rz) = self.receiver(p[0], p[2] + e, p[1], incident, ior) else {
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
        self.reference_ior(receiver_y, samples, self.material.ior)
    }

    /// The same forward splat at one channel's IOR. A prism's red and blue
    /// refractions are two of these references, not a second chart.
    pub fn reference_ior(&self, receiver_y: f32, samples: usize, ior: f32) -> Vec<f32> {
        let direction = self.sun_direction;
        self.splat_ior(receiver_y, samples, ior, move |_| direction)
    }

    /// One forward splat from the surface grid through one IOR. The incident
    /// closure is the source relation: the sun is constant, a point light is
    /// a function of the surface point.
    fn splat_ior(
        &self,
        receiver_y: f32,
        samples: usize,
        ior: f32,
        incident: impl Fn([f32; 3]) -> [f32; 3],
    ) -> Vec<f32> {
        let mut bins = vec![0.0f32; CAUSTIC_DIMS[0] * CAUSTIC_DIMS[1]];
        let sx = (self.max[0] - self.min[0]).max(1.0e-4);
        let sz = (self.max[2] - self.min[2]).max(1.0e-4);
        let n = (samples as f32).sqrt().ceil() as usize;
        for z in 0..n {
            for x in 0..n {
                let px = self.min[0] + (x as f32 + 0.5) / n as f32 * sx;
                let pz = self.min[2] + (z as f32 + 0.5) / n as f32 * sz;
                let Some(r) = self.receiver(px, pz, receiver_y, &incident, ior) else {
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

    /// The glass chart's forward-splat reference: rays from the finite light
    /// aperture through the sphere onto the receiver plane. It is the physical
    /// path the backward bake approximates; only tests call it.
    pub fn lens_reference(&self, samples: usize) -> Vec<f32> {
        let mut bins = vec![0.0f32; CAUSTIC_DIMS[0] * CAUSTIC_DIMS[1]];
        let sx = (self.max[0] - self.min[0]).max(1.0e-4);
        let sz = (self.max[2] - self.min[2]).max(1.0e-4);
        let center = self.lens_center;
        let radius = self.lens_radius.max(1.0e-4);
        let ior = self.lens_ior.max(1.0);
        let light = self.lens_light;
        let light_radius = self.lens_light_radius.max(1.0e-4);
        let axis = normalize([
            center[0] - light[0],
            center[1] - light[1],
            center[2] - light[2],
        ]);
        let helper = if axis[1].abs() < 0.9 {
            [0.0, 1.0, 0.0]
        } else {
            [1.0, 0.0, 0.0]
        };
        let right = normalize(cross(axis, helper));
        let up = cross(right, axis);
        let n = (samples as f32).sqrt().ceil() as usize;
        for j in 0..n {
            for i in 0..n {
                let u = (i as f32 + 0.5) / n as f32 * 2.0 - 1.0;
                let v = (j as f32 + 0.5) / n as f32 * 2.0 - 1.0;
                if u * u + v * v > 1.0 {
                    continue;
                }
                let origin = [
                    light[0] + (right[0] * u + up[0] * v) * light_radius,
                    light[1] + (right[1] * u + up[1] * v) * light_radius,
                    light[2] + (right[2] * u + up[2] * v) * light_radius,
                ];
                let dir = normalize([
                    center[0] - origin[0],
                    center[1] - origin[1],
                    center[2] - origin[2],
                ]);
                let oc = [
                    origin[0] - center[0],
                    origin[1] - center[1],
                    origin[2] - center[2],
                ];
                let b = dot(oc, dir);
                let c = dot(oc, oc) - radius * radius;
                let disc = b * b - c;
                if disc <= 0.0 {
                    continue;
                }
                let entry = -b - disc.sqrt();
                if entry <= 0.0 {
                    continue;
                }
                let pe = [
                    origin[0] + dir[0] * entry,
                    origin[1] + dir[1] * entry,
                    origin[2] + dir[2] * entry,
                ];
                let ne = normalize([pe[0] - center[0], pe[1] - center[1], pe[2] - center[2]]);
                let inside = refract(dir, ne, 1.0 / ior);
                let oc2 = [pe[0] - center[0], pe[1] - center[1], pe[2] - center[2]];
                let b2 = dot(oc2, inside);
                let c2 = dot(oc2, oc2) - radius * radius;
                let disc2 = b2 * b2 - c2;
                if disc2 <= 0.0 {
                    continue;
                }
                let exit = -b2 + disc2.sqrt();
                if exit <= 0.0 {
                    continue;
                }
                let px = [
                    pe[0] + inside[0] * exit,
                    pe[1] + inside[1] * exit,
                    pe[2] + inside[2] * exit,
                ];
                let nx = normalize([px[0] - center[0], px[1] - center[1], px[2] - center[2]]);
                let outside = refract(inside, nx, ior);
                if outside[1].abs() <= 1.0e-6 {
                    continue;
                }
                let t = (self.receiver_y - px[1]) / outside[1];
                if t <= 0.0 {
                    continue;
                }
                let landing = [
                    px[0] + outside[0] * t,
                    self.receiver_y,
                    px[2] + outside[2] * t,
                ];
                if landing[0] < self.min[0]
                    || landing[0] > self.max[0]
                    || landing[2] < self.min[2]
                    || landing[2] > self.max[2]
                {
                    continue;
                }
                let u_bin = ((landing[0] - self.min[0]) / sx * (CAUSTIC_DIMS[0] - 1) as f32)
                    .clamp(0.0, (CAUSTIC_DIMS[0] - 1) as f32);
                let v_bin = ((landing[2] - self.min[2]) / sz * (CAUSTIC_DIMS[1] - 1) as f32)
                    .clamp(0.0, (CAUSTIC_DIMS[1] - 1) as f32);
                let index = v_bin.round() as usize * CAUSTIC_DIMS[0] + u_bin.round() as usize;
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

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn refract(incident: [f32; 3], normal: [f32; 3], eta: f32) -> [f32; 3] {
    // The normal faces the incident medium: entry uses the outward sphere
    // normal, exit uses the inward one. Orient once here so both surfaces
    // share the law and no caller has to remember which side it is on.
    let normal = if dot(incident, normal) > 0.0 {
        [-normal[0], -normal[1], -normal[2]]
    } else {
        normal
    };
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

fn length(v: [f32; 3]) -> f32 {
    dot(v, v).sqrt()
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
            receiver_y: -64.0,
            form_focus: true,
            normal_form: true,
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
            ior_rgb: [1.333; 3],
            prism: None,
            boundary: ChartBoundary::Surface,
            jacobian_span: 1.0,
            lens_center: [0.0; 3],
            lens_radius: 0.0,
            lens_ior: 1.0,
            lens_absorption: [0.0; 3],
            lens_density: 0.0,
            lens_light: [0.0; 3],
            lens_light_radius: 0.0,
            lens_light_color: [0.0; 3],
            lens_light_intensity: 0.0,
            lights: Vec::new(),
            caustic: vec![[1.0; 3]; CAUSTIC_DIMS[0] * CAUSTIC_DIMS[1]],
            focus_sun: Vec::new(),
            focus_lights: Vec::new(),
        };
        chart.build();
        chart
    }

    fn water_level(pools: &[([f32; 3], [f32; 3])]) -> Q2Level {
        let material = crate::q2::LevelMaterial {
            texture: "water".into(),
            flags: 0,
            albedo: [0.04, 0.12, 0.18],
            watery: true,
            sky: false,
        };
        let mut triangles = Vec::new();
        for (min, max) in pools {
            triangles.push(crate::q2::LevelTriangle {
                vertices: None,
                p: [
                    [min[0], min[1], min[2]],
                    [max[0], min[1], min[2]],
                    [max[0], min[1], max[2]],
                ],
                uv: [[0.0; 2]; 3],
                normal: [0.0, 1.0, 0.0],
                material: 0,
                face: 0,
                lightmap: None,
                page: 0,
            });
            triangles.push(crate::q2::LevelTriangle {
                vertices: None,
                p: [
                    [min[0], min[1], min[2]],
                    [max[0], min[1], max[2]],
                    [min[0], min[1], max[2]],
                ],
                uv: [[0.0; 2]; 3],
                normal: [0.0, 1.0, 0.0],
                material: 0,
                face: 0,
                lightmap: None,
                page: 0,
            });
        }
        Q2Level {
            name: "water".into(),
            triangles,
            materials: vec![material],
            bounds_min: [-16.0, 0.0, -16.0],
            bounds_max: [16.0, 0.0, 16.0],
            lighting: Vec::new(),
            entities: String::new(),
            leafs: Vec::new(),
            textures: std::collections::BTreeMap::new(),
        }
    }

    #[test]
    fn caustic_transport_is_linear_in_source_amplitude() {
        let mut chart = flat_chart();
        chart.sun_color = [0.5, 0.6, 0.7];
        chart.build();
        let p = [1.0, -3.0, 2.0];
        let a = chart.transport(p);
        chart.sun_color = [1.0, 1.2, 1.4];
        chart.build();
        let b = chart.transport(p);
        for axis in 0..3 {
            assert!((b[axis] - 2.0 * a[axis]).abs() < 1.0e-4, "{a:?} vs {b:?}");
        }
    }

    /// The gain split (ledger 8.61): refreshing cached focus grids with a
    /// changed light intensity must reproduce a full rebuild exactly —
    /// flicker recombines gains, it never re-integrates the boundary.
    #[test]
    fn refreshed_gains_match_a_full_rebuild() {
        let light = crate::room::RoomLight {
            position: [2.0, 6.0, -1.0],
            color: [1.0, 0.6, 0.3],
            intensity: 20.0,
            radius: 0.5,
            ..Default::default()
        };
        let mut chart = flat_chart();
        chart.set_lights(vec![light.clone()]);
        let before = chart.caustic.clone();
        let mut refreshed = chart.clone();
        refreshed.lights[0].intensity = 7.0;
        refreshed.refresh_gains();
        let mut rebuilt = chart;
        rebuilt.lights[0].intensity = 7.0;
        rebuilt.build();
        assert_eq!(refreshed.caustic.len(), rebuilt.caustic.len());
        for (a, b) in refreshed.caustic.iter().zip(&rebuilt.caustic) {
            for axis in 0..3 {
                assert!((a[axis] - b[axis]).abs() < 1.0e-6, "{a:?} vs {b:?}");
            }
        }
        // And the refresh actually changed the grid (intensity 20 -> 7).
        assert!(refreshed.caustic != before);
    }

    #[test]
    fn a_warm_light_adds_a_warm_focus() {
        let mut cold = flat_chart();
        cold.sun_color = [0.0; 3];
        cold.build();
        let mut warm = cold.clone();
        warm.set_lights(vec![crate::room::RoomLight {
            position: [0.0, 6.0, 0.0],
            color: [1.0, 0.2, 0.05],
            intensity: 20.0,
            radius: 0.5,
            ..Default::default()
        }]);
        let p = [1.0, -3.0, 2.0];
        let before = cold.transport(p);
        let after = warm.transport(p);
        assert!(after[0] > before[0] + 1.0e-3, "{before:?} vs {after:?}");
        assert!(
            after[0] > after[1] * 4.0,
            "the focus is not warm: {after:?}"
        );
        assert_eq!(
            warm.source_mask & CAUSTIC_SOURCE_LIGHT,
            CAUSTIC_SOURCE_LIGHT
        );
    }

    #[test]
    fn caustic_field_is_translation_invariant() {
        let mut chart = flat_chart();
        chart.wave_amplitude = 0.2;
        chart.wave_frequency = 0.5;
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
    fn two_pools_are_two_charts() {
        let level = water_level(&[
            ([-12.0, 0.0, -4.0], [-4.0, 0.0, 4.0]),
            ([4.0, 0.0, -4.0], [12.0, 0.0, 4.0]),
        ]);
        let charts = RefractiveChart::from_level_all(&level, [0.3, 0.9, 0.2], [1.0; 3]);
        assert_eq!(charts.len(), 2);
        assert!(charts[0].max[0] < charts[1].min[0]);
        assert!(charts[0].source_mask & CAUSTIC_SOURCE_SUN != 0);
        assert_eq!(charts[0].caustic.len(), CAUSTIC_DIMS[0] * CAUSTIC_DIMS[1]);
    }

    #[test]
    fn one_pool_is_one_chart_and_reads_the_shared_record() {
        let level = water_level(&[([-4.0, 0.0, -4.0], [4.0, 0.0, 4.0])]);
        let charts = RefractiveChart::from_level_all(&level, [0.3, 0.9, 0.2], [1.0; 3]);
        assert_eq!(charts.len(), 1);
        let section = level.materials[0].section();
        let chart = &charts[0];
        assert_eq!(chart.material.ior, section.ior);
        assert_eq!(chart.material.absorption, section.absorption);
        assert_eq!(chart.material.density, section.density);
        assert_eq!(chart.material.impedance, section.impedance);
        assert_eq!(chart.material.extinction(), section.extinction());
        assert!(chart.material.fresnel_reflectance(0.5, 1.0) > 0.0);
    }

    #[test]
    fn receiver_depth_is_a_section_relation() {
        let mut chart = flat_chart();
        chart.sun_color = [1.0; 3];
        chart.wave_amplitude = 0.2;
        chart.wave_frequency = 0.7;
        chart.receiver_y = -2.0;
        chart.build();
        let near = chart.transport([0.0, -2.0, 0.0]);
        chart.receiver_y = -64.0;
        chart.build();
        let far = chart.transport([0.0, -2.0, 0.0]);
        assert!(
            near.iter().zip(far).any(|(a, b)| (a - b).abs() > 1.0e-4),
            "receiver depth did not move the focus: {near:?} vs {far:?}"
        );
    }

    #[test]
    fn caustic_boundary_form_is_scale_invariant() {
        let mut chart = flat_chart();
        chart.wave_amplitude = 0.2;
        chart.wave_frequency = 0.7;
        chart.plane_y = 0.0;
        let a = chart.boundary_form(1.0, 2.0);
        let weight_a = chart.normal_form_weight(1.0, 2.0);
        chart.wave_amplitude *= 2.0;
        let b = chart.boundary_form(1.0, 2.0);
        let weight_b = chart.normal_form_weight(1.0, 2.0);
        assert!((a.curvature - b.curvature).abs() < 1.0e-4);
        assert!((a.direction()[0] - b.direction()[0]).abs() < 1.0e-5);
        assert!((weight_a - weight_b).abs() < 1.0e-5);
        chart.wave_amplitude = 0.0;
        assert_eq!(chart.boundary_form(1.0, 2.0).curvature, 0.0);
    }

    #[test]
    fn flat_water_is_unit_transmission() {
        let chart = flat_chart();
        let p = [0.0, -2.0, 0.0];
        assert!((chart.analytic(p, 0.0) - 1.0).abs() < 1.0e-4);
        assert!(
            (chart.transport(p)[0] - SUN_CAUSTIC_GAIN).abs() < 1.0e-4,
            "transport {:?}",
            chart.transport(p)
        );
    }

    fn lens_chart(receiver_y: f32) -> RefractiveChart {
        RefractiveChart::from_lens(
            receiver_y,
            [1.0, 2.3, 17.4],
            0.7,
            1.42,
            [2.2, 0.02, 0.80],
            1.0,
            [0.0, 4.65, 11.5],
            0.40,
            [1.0, 0.85, 0.65],
            24.0,
        )
    }

    fn support_centroid(bins: &[f32], threshold: f32) -> Option<(f32, f32)> {
        let peak = bins.iter().copied().fold(0.0f32, f32::max);
        if peak <= 0.0 {
            return None;
        }
        let mut sx = 0.0;
        let mut sz = 0.0;
        let mut count = 0.0;
        for (index, value) in bins.iter().enumerate() {
            if *value >= peak * threshold {
                sx += (index % CAUSTIC_DIMS[0]) as f32;
                sz += (index / CAUSTIC_DIMS[0]) as f32;
                count += 1.0;
            }
        }
        (count > 0.0).then_some((sx / count, sz / count))
    }

    #[test]
    fn lens_chart_on_the_floor_has_energy() {
        // The demo3d glass ball's chart: receiver on the floor (y=0), the
        // plane a camera sees. The footprint must land inside the chart
        // bounds with nonzero energy, or the showcase ball casts nothing.
        let chart = lens_chart(0.0);
        let mut lit = 0usize;
        let mut peak = [0.0f32; 3];
        for c in &chart.caustic {
            if c[0] + c[1] + c[2] > 1.0e-6 {
                lit += 1;
            }
            for axis in 0..3 {
                peak[axis] = peak[axis].max(c[axis]);
            }
        }
        println!(
            "floor lens chart: bounds {:?}..{:?} lit {lit} peak {peak:?}",
            chart.min, chart.max
        );
        assert!(lit > 0, "the floor lens chart baked no caustic");
    }

    #[test]
    fn lens_chart_behind_ball_spot_has_energy() {
        // The demo3d showcase geometry: spot behind/above the ball aimed
        // through it, receiver on the open floor in front. The chart must
        // bake a lit footprint inside its bounds at the shipped intensity.
        let chart = RefractiveChart::from_lens(
            0.0,
            [-2.2, 2.7, 17.4],
            0.7,
            1.42,
            [2.2, 0.02, 0.80],
            1.4,
            [-2.2, 4.9, 20.0],
            0.20,
            [1.0, 0.85, 0.65],
            120.0,
        );
        let mut lit = 0usize;
        let mut peak = [0.0f32; 3];
        for c in &chart.caustic {
            if c[0] + c[1] + c[2] > 1.0e-6 {
                lit += 1;
            }
            for axis in 0..3 {
                peak[axis] = peak[axis].max(c[axis]);
            }
        }
        let fine = chart.refine();
        let (fine_lit, fine_peak, fine_bounds) = match &fine {
            Some(f) => (
                f.caustic
                    .iter()
                    .filter(|c| c[0] + c[1] + c[2] > 1.0e-6)
                    .count(),
                f.caustic.iter().copied().fold([0.0f32; 3], |a, b| {
                    [a[0].max(b[0]), a[1].max(b[1]), a[2].max(b[2])]
                }),
                Some((f.min, f.max)),
            ),
            None => (0, [0.0; 3], None),
        };
        println!(
            "behind-ball lens chart: bounds {:?}..{:?} lit {lit} peak {peak:?} fine_lit {fine_lit} fine_peak {fine_peak:?} fine_bounds {fine_bounds:?}",
            chart.min, chart.max
        );
        assert!(lit > 0, "the behind-ball lens chart baked no caustic");
        assert!(
            fine.is_none() || fine_lit > 0,
            "the fine lens chart baked no caustic (it shadows the coarse chart in selection)"
        );
    }

    #[test]
    fn lens_caustic_footprint_is_inside_its_chart() {
        let chart = lens_chart(1.70);
        let mut lit = 0usize;
        let mut centroid = [0.0f64; 2];
        let mut total = 0.0f64;
        for z in 0..CAUSTIC_DIMS[1] {
            for x in 0..CAUSTIC_DIMS[0] {
                let c = chart.caustic[z * CAUSTIC_DIMS[0] + x];
                let weight = c[0] as f64 + c[1] as f64 + c[2] as f64;
                if weight > 1.0e-6 {
                    lit += 1;
                    centroid[0] += x as f64 * weight;
                    centroid[1] += z as f64 * weight;
                    total += weight;
                }
            }
        }
        if total > 0.0 {
            centroid[0] /= total;
            centroid[1] /= total;
        }
        println!(
            "lens chart: lit {lit} / {} centroid ({:.1}, {:.1}) peak {:?}",
            CAUSTIC_DIMS[0] * CAUSTIC_DIMS[1],
            centroid[0],
            centroid[1],
            chart.caustic.iter().copied().fold([0.0f32; 3], |a, b| [
                a[0].max(b[0]),
                a[1].max(b[1]),
                a[2].max(b[2])
            ])
        );
        assert!(lit > 0, "the lens chart baked no caustic");
        assert!(
            (0.1..0.9).contains(&(centroid[0] / CAUSTIC_DIMS[0] as f64)),
            "caustic centroid x {} is not in the chart",
            centroid[0]
        );
        assert!(
            (0.1..0.9).contains(&(centroid[1] / CAUSTIC_DIMS[1] as f64)),
            "caustic centroid z {} is not in the chart",
            centroid[1]
        );
    }

    #[test]
    fn lens_caustic_matches_the_forward_splat() {
        let chart = lens_chart(1.70);
        let reference = chart.lens_reference(512 * 512);
        let lit = reference.iter().filter(|value| **value > 0.0).count();
        assert!(lit > 10, "forward splat lit {lit} bins");
        let radiance: Vec<f32> = chart
            .caustic
            .iter()
            .map(|value| value[0] + value[1] + value[2])
            .collect();
        let chart_centre = support_centroid(&radiance, 0.01).expect("chart support");
        let reference_centre = support_centroid(&reference, 0.0).expect("reference support");
        assert!(
            (chart_centre.0 - reference_centre.0).abs() < 2.5,
            "x centroid chart {:?} reference {:?}",
            chart_centre,
            reference_centre
        );
        assert!(
            (chart_centre.1 - reference_centre.1).abs() < 2.5,
            "z centroid chart {:?} reference {:?}",
            chart_centre,
            reference_centre
        );
    }

    fn prism_chart() -> RefractiveChart {
        RefractiveChart::from_prism(
            [-1.5, 0.0, -1.0],
            [1.5, 0.0, 1.0],
            0.8,
            -2.0,
            PrismSection {
                apex: 0.5,
                slope: 0.8,
                ridge: 0,
                offset: 1.5,
            },
            [1.45, 1.55, 1.65],
            normalize([0.5, 0.8, 0.2]),
            [1.0; 3],
        )
    }

    #[test]
    fn adaptive_chart_refines_the_glass_focus() {
        let coarse = lens_chart(1.70);
        let fine = coarse.refine().expect("fine chart");
        assert!(fine.min[0] >= coarse.min[0] && fine.max[0] <= coarse.max[0]);
        assert!(fine.min[2] >= coarse.min[2] && fine.max[2] <= coarse.max[2]);
        assert!(fine.max[0] - fine.min[0] < coarse.max[0] - coarse.min[0]);
        assert!(fine.max[2] - fine.min[2] < coarse.max[2] - coarse.min[2]);
        let luminance = |value: &[f32; 3]| value[0] + value[1] + value[2];
        let peak = coarse.caustic.iter().map(luminance).fold(0.0f32, f32::max);
        let threshold = peak * 0.1;
        let coarse_lit = coarse
            .caustic
            .iter()
            .filter(|value| luminance(value) >= threshold)
            .count();
        let fine_peak = fine.caustic.iter().map(luminance).fold(0.0f32, f32::max);
        let fine_lit = fine
            .caustic
            .iter()
            .filter(|value| luminance(value) >= fine_peak * 0.1)
            .count();
        assert!(
            fine_lit > coarse_lit * 2,
            "fine {fine_lit} vs coarse {coarse_lit} texels"
        );
        let radiance: Vec<f32> = coarse
            .caustic
            .iter()
            .map(|value| luminance(value))
            .collect();
        let (px, pz) = peak_bin(&radiance);
        let wx =
            coarse.min[0] + (px + 0.5) / CAUSTIC_DIMS[0] as f32 * (coarse.max[0] - coarse.min[0]);
        let wz =
            coarse.min[2] + (pz + 0.5) / CAUSTIC_DIMS[1] as f32 * (coarse.max[2] - coarse.min[2]);
        assert!(
            wx >= fine.min[0] && wx <= fine.max[0] && wz >= fine.min[2] && wz <= fine.max[2],
            "coarse peak ({wx}, {wz}) outside fine bounds {:?}..{:?}",
            fine.min,
            fine.max
        );
    }

    #[test]
    fn prism_chart_separates_wavelengths() {
        let chart = prism_chart();
        let channel =
            |axis: usize| -> Vec<f32> { chart.caustic.iter().map(|value| value[axis]).collect() };
        let red = support_centroid(&channel(0), 0.01).expect("red support");
        let blue = support_centroid(&channel(2), 0.01).expect("blue support");
        let red_peak = peak_bin(&channel(0));
        let blue_peak = peak_bin(&channel(2));
        println!(
            "prism dispersion: red peak {red_peak:?} blue peak {blue_peak:?} centroid red {red:?} blue {blue:?}"
        );
        assert!(
            (red.0 - blue.0).abs() > 2.0,
            "dispersion x red {red:?} blue {blue:?}"
        );
    }

    fn peak_bin(bins: &[f32]) -> (f32, f32) {
        let (index, _) = bins
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .expect("non-empty bins");
        (
            (index % CAUSTIC_DIMS[0]) as f32,
            (index / CAUSTIC_DIMS[0]) as f32,
        )
    }

    #[test]
    fn prism_matches_the_forward_splat() {
        let chart = prism_chart();
        let channel =
            |axis: usize| -> Vec<f32> { chart.caustic.iter().map(|value| value[axis]).collect() };
        for axis in 0..3 {
            let reference = chart.reference_ior(-2.0, 512 * 512, chart.ior_rgb[axis]);
            let chart_peak = peak_bin(&channel(axis));
            let reference_peak = peak_bin(&reference);
            assert!(
                (chart_peak.0 - reference_peak.0).abs() <= 1.5,
                "channel {axis} x chart {chart_peak:?} reference {reference_peak:?}"
            );
            assert!(
                (chart_peak.1 - reference_peak.1).abs() <= 1.5,
                "channel {axis} z chart {chart_peak:?} reference {reference_peak:?}"
            );
        }
    }

    #[test]
    fn prism_point_light_matches_the_forward_splat() {
        let mut chart = prism_chart();
        chart.sun_color = [0.0; 3];
        let light = crate::room::RoomLight {
            position: [0.1, 2.6, 0.3],
            color: [1.0; 3],
            intensity: 24.0,
            radius: 0.4,
            caustics: true,
            ..Default::default()
        };
        chart.set_lights(vec![light]);
        let center = [
            0.5 * (chart.min[0] + chart.max[0]),
            chart.plane_y,
            0.5 * (chart.min[2] + chart.max[2]),
        ];
        let offset = [
            light.position[0] - center[0],
            light.position[1] - center[1],
            light.position[2] - center[2],
        ];
        let d2 = offset[0] * offset[0] + offset[1] * offset[1] + offset[2] * offset[2];
        let position = light.position;
        let reference = chart.splat_ior(chart.receiver_y, 512 * 512, chart.ior_rgb[1], move |q| {
            normalize([position[0] - q[0], position[1] - q[1], position[2] - q[2]])
        });
        let channel: Vec<f32> = chart.caustic.iter().map(|value| value[1]).collect();
        assert!(channel.iter().any(|value| *value > 0.0), "no light caustic");
        let chart_peak = peak_bin(&channel);
        let reference_peak = peak_bin(&reference);
        assert!(
            (chart_peak.0 - reference_peak.0).abs() <= 1.5,
            "light x chart {chart_peak:?} reference {reference_peak:?} gain {}",
            24.0 / (0.6 + d2)
        );
        assert!(
            (chart_peak.1 - reference_peak.1).abs() <= 1.5,
            "light z chart {chart_peak:?} reference {reference_peak:?}"
        );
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
