//! A holon blueprint: the level generator's structural output before
//! projection.
//!
//! A blueprint is not a mesh and not a scene graph. It is a sparse list of
//! forms with one distinction, one material, and one provenance per part. The
//! projector expands scatters, builds leaf geometry for exact visibility,
//! inserts the same parts into the one [`HolonComplex`], and projects the
//! complex into the coarse support that GI reads. One source, several lawful
//! projections.
//!
//! The first shot carries form enough to block the support: ground cells,
//! capsule cells, and sphere cells. A curved form's precise boundary plane set
//! is a later refinement; the coarse projection is conservative today.

use crate::room::{Capsule, Panel, PanelKind, RoomLight, Sphere};
use rheo_dzog::holon::{HolonComplex, HolonPlane, HolonRegion, HolonSupport};
use rheo_dzog::projection::{FieldSupport, Occupancy};
use rheo_dzog::provenance::Origin;

/// The appearance a part projects into the renderer's one material record.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlueprintMaterial {
    pub albedo: [f32; 3],
    pub roughness: f32,
    pub emission: f32,
    /// Appearance pattern relation (0 wood, 1 weave, 2 plain, 3 brick, 4 tile,
    /// 5 water). A pattern is appearance, not a transport law.
    pub pattern: u32,
    /// The analytic micro-form the material projects; identity is the form,
    /// never a branch on the object.
    pub form: rheo_dzog::material::MaterialForm,
    /// Dielectric boundary: 0 is opaque, 1 is a full dielectric.
    pub transmission: f32,
    pub ior: f32,
    pub optical_density: f32,
    pub absorption: [f32; 3],
}

impl Default for BlueprintMaterial {
    fn default() -> Self {
        Self {
            albedo: [0.5, 0.5, 0.5],
            roughness: 0.8,
            emission: 0.0,
            pattern: 2,
            form: rheo_dzog::material::MaterialForm::default(),
            transmission: 0.0,
            ior: 1.0,
            optical_density: 0.0,
            absorption: [0.0; 3],
        }
    }
}

impl BlueprintMaterial {
    /// The one projection of a blueprint material into the renderer's record.
    pub fn project(self, panel: &mut Panel) {
        panel.material.form = self.form;
        panel.material.pattern = self.pattern;
        panel.material.roughness = self.roughness;
        panel.material.emission = self.emission;
        panel.material.transmission = self.transmission;
        panel.material.ior = self.ior;
        panel.material.optical_density = self.optical_density;
        panel.material.absorption = self.absorption;
    }
}

/// One authoring form. A form is a nominal shape plus the distribution
/// parameters a scatter needs; it is not tessellated here.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HolonForm {
    /// A flat support patch over an XZ rectangle at `y`.
    Ground {
        min: [f32; 2],
        max: [f32; 2],
        y: f32,
        thickness: f32,
    },
    /// A solid axis-aligned section: wall, roof, siding lap, hedge or bench.
    /// The visible panel is the leaf; the complex gets one opaque plane per
    /// cell so the same volume is the support boundary.
    Box { min: [f32; 3], max: [f32; 3] },
    /// One neutral oriented plane patch. The seed's global form; the renderer
    /// projects it as a thin panel and inserts the same plane into the one
    /// complex. `sample` is present only when the patch is observed.
    Panel {
        center: [f32; 3],
        normal: [f32; 3],
        tangent_u: [f32; 3],
        tangent_v: [f32; 3],
        half_extent: [f32; 2],
        /// Observed RGB texel; `None` keeps the patch inferred.
        sample: Option<[u8; 3]>,
    },
    /// A field-grown hedge segment: a relaxed 2D contact field over an XZ
    /// footprint, projected as tapered columns and crown clumps. The barrier
    /// is the field boundary, not a box seam.
    ContactHedge {
        min: [f32; 2],
        max: [f32; 2],
        y: f32,
        height: f32,
        /// Contact grid, clamped to 2..16 per axis.
        cells: [u32; 2],
        seed: u64,
        /// Column radius range at the base.
        radius: [f32; 2],
        /// Crown clump radius range.
        crown: [f32; 2],
        /// Observed p-set heat in [0, 1].
        heat: f32,
        /// Normalized observed p-sets: `[u, v, heat, r, g, b]`, u/v in [0,1].
        p_sets: [[f32; 6]; 8],
        p_set_count: u32,
    },
    /// A solid tapered capsule.
    Capsule {
        a: [f32; 3],
        b: [f32; 3],
        radius: f32,
        radius_b: f32,
        /// Smooth-union radius in metres; 0 is a rigid analytic capsule.
        blend: f32,
        /// Bark/wood relief in metres; only field bodies carry it.
        relief: f32,
    },
    /// A solid sphere.
    Sphere { center: [f32; 3], radius: f32 },
    /// A free foliage clump: visible leaf geometry whose support cell stays
    /// free, like grass. A hedge or bush already blocks the walk; a clump of
    /// leaves on it must not close the path.
    Foliage { center: [f32; 3], radius: f32 },
    /// A free foliage patch: a short thick capsule (a leaf clump/ellipsoid)
    /// with a free support cell. It uses the capsule budget instead of the
    /// sphere window, so residual growth can continue past MAX_SPHERES.
    FoliagePatch {
        a: [f32; 3],
        b: [f32; 3],
        radius: f32,
        radius_b: f32,
    },
    /// A free foliage card: a thin panel leaf patch with a free support cell.
    /// It uses the panel budget when the capsule window is full.
    FoliageCard { min: [f32; 3], max: [f32; 3] },
    /// A recursive tree: one part, a branching skeleton, many leaf clusters.
    Tree {
        base: [f32; 3],
        height: [f32; 2],
        radius: [f32; 2],
        /// Branching depth; 2 = trunk, two branch levels, leaf tips.
        depth: u32,
        seed: u64,
        lean: f32,
        /// Foliage clump radius range.
        foliage: [f32; 2],
        /// Clumps per leaf tip.
        clumps: u32,
        foliage_material: BlueprintMaterial,
        foliage_material_id: u32,
        /// Smooth-union radius for the wood skeleton.
        blend: f32,
        /// Bark relief in metres.
        relief: f32,
    },
    /// A climbing vine: one motor-grown filament, branching tendrils and leaf
    /// clumps. The same growth law as a tree, seeded on a surface and given a
    /// direction instead of a vertical trunk.
    Vine {
        base: [f32; 3],
        direction: [f32; 3],
        length: f32,
        radius: f32,
        depth: u32,
        seed: u64,
        /// Lateral bend per segment, in metres per metre of growth.
        curl: f32,
        foliage: [f32; 2],
        clumps: u32,
        foliage_material: BlueprintMaterial,
        foliage_material_id: u32,
        relief: f32,
    },
    /// A grass patch: one distribution, many blades.
    Grass {
        min: [f32; 2],
        max: [f32; 2],
        y: f32,
        count: u32,
        seed: u64,
        height: [f32; 2],
        radius: [f32; 2],
        /// Tip radius as a fraction of the base radius; 0 keeps a uniform blade.
        tip: f32,
        lean: f32,
        color: [f32; 3],
        color_jitter: [f32; 3],
    },
    /// A firefly swarm: one distribution, many bodies and a bounded light set.
    Fireflies {
        min: [f32; 3],
        max: [f32; 3],
        count: u32,
        seed: u64,
        color: [f32; 3],
        intensity: [f32; 2],
        radius: f32,
        lights: u32,
    },
    /// One explicit light.
    Light {
        position: [f32; 3],
        color: [f32; 3],
        intensity: f32,
        radius: f32,
        shadows: bool,
    },
}

/// One blueprint part: form, appearance, provenance, and the two-sided
/// distinction the region carries.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HolonPart {
    pub form: HolonForm,
    /// Material index in the complex namespace, not the renderer's.
    pub material_id: u32,
    pub material: BlueprintMaterial,
    pub provenance: Origin,
    /// `[coherence A, coherence B, curvature, aperture]`.
    pub distinction: [f32; 4],
    pub memory_slot: u32,
}

impl HolonPart {
    pub fn new(form: HolonForm, material_id: u32, material: BlueprintMaterial) -> Self {
        Self {
            form,
            material_id,
            material,
            provenance: Origin::NewInstance,
            distinction: [1.0, 1.0, 0.0, 1.0],
            memory_slot: 0,
        }
    }
}

/// One visible firefly body, before billboard expansion.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlueprintFirefly {
    pub base: [f32; 3],
    pub speed: f32,
    pub phase: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BlueprintStats {
    pub parts: usize,
    pub regions: usize,
    pub capsules: usize,
    pub spheres: usize,
    pub panels: usize,
    pub lights: usize,
    pub fireflies: usize,
    pub support_blocked: usize,
    pub support_apertures: usize,
    pub complex_bytes: usize,
}

/// The one projection of a blueprint: exact leaves, structural regions, and
/// the coarse support GI reads. The complex is the structural authority; the
/// support is its coarse sampling, not a second record.
#[derive(Clone, Debug)]
pub struct BlueprintProjection {
    pub capsules: Vec<Capsule>,
    pub spheres: Vec<Sphere>,
    pub panels: Vec<Panel>,
    pub lights: Vec<RoomLight>,
    pub fireflies: Vec<BlueprintFirefly>,
    /// The first `firefly_lights` lights are firefly sources, in firefly order.
    pub firefly_lights: usize,
    pub complex: HolonComplex,
    pub support: FieldSupport,
    pub stats: BlueprintStats,
}

/// A sparse level description before projection.
#[derive(Clone, Debug)]
pub struct HolonBlueprint {
    pub min: [f32; 3],
    pub max: [f32; 3],
    pub support_cell: f32,
    pub parts: Vec<HolonPart>,
}

impl HolonBlueprint {
    pub fn new(min: [f32; 3], max: [f32; 3], support_cell: f32) -> Result<Self, String> {
        if !min.iter().all(|value| value.is_finite())
            || !max.iter().all(|value| value.is_finite())
            || (0..3).any(|axis| min[axis] >= max[axis])
            || !support_cell.is_finite()
            || support_cell <= 0.0
        {
            return Err("holon blueprint bounds are invalid".into());
        }
        Ok(Self {
            min,
            max,
            support_cell,
            parts: Vec::new(),
        })
    }

    pub fn push(&mut self, part: HolonPart) {
        self.parts.push(part);
    }

    fn dims(&self) -> [usize; 3] {
        [
            ((self.max[0] - self.min[0]) / self.support_cell)
                .ceil()
                .max(1.0) as usize,
            ((self.max[1] - self.min[1]) / self.support_cell)
                .ceil()
                .max(1.0) as usize,
            ((self.max[2] - self.min[2]) / self.support_cell)
                .ceil()
                .max(1.0) as usize,
        ]
    }

    /// Project the blueprint into leaves, the one complex, and the coarse
    /// support. The complex is packed and projected; the support is not a
    /// second geometry store.
    pub fn project(&self) -> Result<BlueprintProjection, String> {
        let dims = self.dims();
        let support = HolonSupport::new(dims, self.min, self.support_cell)?;
        let mut complex = HolonComplex::new(support);
        let mut capsules = Vec::new();
        let mut spheres = Vec::new();
        let mut panels = Vec::new();
        let mut lights = Vec::new();
        let mut fireflies = Vec::new();
        let mut firefly_lights = 0usize;

        for part in &self.parts {
            match part.form {
                HolonForm::Ground {
                    min,
                    max,
                    y,
                    thickness,
                } => {
                    let thickness = thickness.max(1.0e-4);
                    let mut panel = Panel::new(
                        [min[0], y - thickness, min[1]],
                        [max[0], y, max[1]],
                        PanelKind::Plain,
                        part.material.albedo,
                        part.material.albedo,
                        0.0,
                    );
                    part.material.project(&mut panel);
                    panels.push(panel);
                    let style = RegionStyle::of(part);
                    // A floor is a support, not a blocking wall. Transmission
                    // 1 keeps the support cell free for walkers and GI while
                    // the region still carries the plane distinction.
                    let plane = HolonPlane::new([0.0, 1.0, 0.0], -y, 1.0, 1.0)
                        .ok_or("holon blueprint ground plane is invalid")?;
                    let cell_y = ((y - self.min[1]) / self.support_cell).floor() as i32;
                    let x0 = (((min[0] - self.min[0]) / self.support_cell).floor() as i32)
                        .clamp(0, dims[0] as i32 - 1);
                    let x1 = ((((max[0] - self.min[0]) / self.support_cell).ceil() as i32) - 1)
                        .clamp(0, dims[0] as i32 - 1);
                    let z0 = (((min[1] - self.min[2]) / self.support_cell).floor() as i32)
                        .clamp(0, dims[2] as i32 - 1);
                    let z1 = ((((max[1] - self.min[2]) / self.support_cell).ceil() as i32) - 1)
                        .clamp(0, dims[2] as i32 - 1);
                    for z in z0..=z1 {
                        for x in x0..=x1 {
                            insert_boundary(
                                &mut complex,
                                dims,
                                [x, cell_y, z],
                                &[plane],
                                style,
                                0,
                            )?;
                        }
                    }
                }
                HolonForm::Box { min, max } => {
                    if (0..3).any(|axis| !(max[axis] > min[axis])) {
                        return Err("holon blueprint box is degenerate".into());
                    }
                    let leaf = panels.len() as u32;
                    let mut panel = Panel::new(
                        min,
                        max,
                        PanelKind::Plain,
                        part.material.albedo,
                        part.material.albedo,
                        0.0,
                    );
                    part.material.project(&mut panel);;
                    panels.push(panel);
                    self.insert_box_regions(
                        dims,
                        &mut complex,
                        RegionStyle::of(part),
                        leaf,
                        min,
                        max,
                    )?;
                }
                HolonForm::Panel {
                    center,
                    normal,
                    tangent_u,
                    tangent_v,
                    half_extent,
                    sample,
                } => {
                    let [hu, hv] = half_extent;
                    if !(hu.is_finite() && hv.is_finite() && hu > 0.0 && hv > 0.0) {
                        continue;
                    }
                    let extent = |axis: usize| {
                        tangent_u[axis].abs() * hu + tangent_v[axis].abs() * hv
                    };
                    let min = [
                        center[0] - extent(0),
                        center[1] - extent(1),
                        center[2] - extent(2),
                    ];
                    let max = [
                        center[0] + extent(0),
                        center[1] + extent(1),
                        center[2] + extent(2),
                    ];
                    let leaf = panels.len() as u32;
                    let mut panel = Panel::new(
                        min,
                        max,
                        PanelKind::Plain,
                        part.material.albedo,
                        part.material.albedo,
                        0.0,
                    );
                    part.material.project(&mut panel);
                    if let Some(rgb) = sample {
                        panel.sample = Some(crate::room::ObservedSample {
                            width: 1,
                            height: 1,
                            rgba: std::sync::Arc::new(vec![rgb[0], rgb[1], rgb[2], 0]),
                        });
                    }
                    panels.push(panel);
                    let d = -(normal[0] * center[0]
                        + normal[1] * center[1]
                        + normal[2] * center[2]);
                    let Some(plane) = HolonPlane::new(
                        normal,
                        d,
                        part.distinction[3].clamp(0.0, 1.0),
                        1.0,
                    ) else {
                        continue;
                    };
                    // A plane has zero extent on its normal axis. A plain
                    // floor(ceil-1) range is empty there; keep the centre cell
                    // so the plane is still a region on the one support.
                    let span = |low: f32, high: f32, axis: usize| -> (i32, i32) {
                        let first = (((low - self.min[axis]) / self.support_cell).floor() as i32)
                            .clamp(0, dims[axis] as i32 - 1);
                        let last = ((((high - self.min[axis]) / self.support_cell).ceil() as i32)
                            - 1)
                            .clamp(0, dims[axis] as i32 - 1);
                        if last < first {
                            (first, first)
                        } else {
                            (first, last)
                        }
                    };
                    let (x0, x1) = span(min[0], max[0], 0);
                    let (y0, y1) = span(min[1], max[1], 1);
                    let (z0, z1) = span(min[2], max[2], 2);
                    for y in y0..=y1 {
                        for z in z0..=z1 {
                            for x in x0..=x1 {
                                insert_boundary(
                                    &mut complex,
                                    dims,
                                    [x, y, z],
                                    &[plane],
                                    RegionStyle::of(part),
                                    leaf,
                                )?;
                            }
                        }
                    }
                    if std::env::var_os("RHEO_PANEL_DEBUG").is_some() {
                        eprintln!(
                            "panel debug center {:?} plane {:?} x {}..{} y {}..{} z {}..{} complex {}",
                            center,
                            plane.plane,
                            x0,
                            x1,
                            y0,
                            y1,
                            z0,
                            z1,
                            complex.len()
                        );
                    }
                }
                HolonForm::ContactHedge {
                    min,
                    max,
                    y,
                    height,
                    cells,
                    seed,
                    radius,
                    crown,
                    heat,
                    p_sets,
                    p_set_count,
                } => {
                    if (0..2).any(|axis| !(max[axis] > min[axis])) || height <= 0.0 {
                        return Err("holon contact hedge is degenerate".into());
                    }
                    let nx = cells[0].clamp(2, 32) as usize;
                    let nz = cells[1].clamp(2, 32) as usize;
                    let dx = (max[0] - min[0]) / nx as f32;
                    let dz = (max[1] - min[1]) / nz as f32;
                    // A hedge segment is solid along its run. The gate and
                    // floor are boundary conditions outside this footprint;
                    // the field only shapes the top and density. Clamped
                    // neighbors keep the run dense instead of a porous mound.
                    let mut phi = vec![1.0f32; nx * nz];
                    for i in 0..nx {
                        for j in 0..nz {
                            let phase = (i as u64 * 31 + j as u64 * 17 + seed) % 11;
                            phi[i * nz + j] = 0.84 + 0.16 * (phase as f32 / 10.0);
                        }
                    }
                    // Observed hedge p-sets: positions are normalized to the
                    // footprint, so the observed distribution transfers by
                    // contact to the generated run.
                    for k in 0..(p_set_count.min(8) as usize) {
                        let p_set = p_sets[k];
                        let u = p_set[0].clamp(0.0, 1.0);
                        let v = p_set[1].clamp(0.0, 1.0);
                        let weight = p_set[2].clamp(0.0, 1.0) * 0.45;
                        for i in 0..nx {
                            for j in 0..nz {
                                let du = (i as f32 + 0.5) / nx as f32 - u;
                                let dv = (j as f32 + 0.5) / nz as f32 - v;
                                let d2 = du * du + dv * dv;
                                phi[i * nz + j] += weight * (-d2 / (2.0 * 0.16 * 0.16)).exp();
                            }
                        }
                    }
                    for _ in 0..6 {
                        let old = phi.clone();
                        for i in 0..nx {
                            for j in 0..nz {
                                let at = i * nz + j;
                                let left = old[i.saturating_sub(1) * nz + j];
                                let right = old[(i + 1).min(nx - 1) * nz + j];
                                let up = old[i * nz + j.saturating_sub(1)];
                                let down = old[i * nz + (j + 1).min(nz - 1)];
                                phi[at] = 0.5 * old[at] + 0.125 * (left + right + up + down);
                            }
                        }
                    }
                    let heat = heat.clamp(0.15, 1.0);
                    for i in 0..nx {
                        for j in 0..nz {
                            let at = i * nz + j;
                            let value = phi[at] * heat;
                            if value <= 0.08 {
                                continue;
                            }
                            let x = min[0] + (i as f32 + 0.5) * dx;
                            let z = min[1] + (j as f32 + 0.5) * dz;
                            let top = y + height * (0.80 + 0.20 * value);
                            let column = radius[0] + radius[1] * value;
                            let mut tint = part.material.albedo;
                            let mut tint_weight = 0.0;
                            for k in 0..(p_set_count.min(8) as usize) {
                                let p_set = p_sets[k];
                                let du = (i as f32 + 0.5) / nx as f32 - p_set[0].clamp(0.0, 1.0);
                                let dv = (j as f32 + 0.5) / nz as f32 - p_set[1].clamp(0.0, 1.0);
                                let w = (-(du * du + dv * dv) / (2.0 * 0.22 * 0.22)).exp()
                                    * p_set[2].clamp(0.0, 1.0);
                                tint[0] += (p_set[3] - tint[0]) * w * 0.35;
                                tint[1] += (p_set[4] - tint[1]) * w * 0.35;
                                tint[2] += (p_set[5] - tint[2]) * w * 0.35;
                                tint_weight += w;
                            }
                            let _ = tint_weight;
                            let material = BlueprintMaterial {
                                albedo: [
                                    tint[0] * (0.78 + 0.22 * value),
                                    tint[1] * (0.78 + 0.22 * value),
                                    tint[2] * (0.78 + 0.22 * value),
                                ],
                                ..part.material
                            };
                            let leaf = capsules.len() as u32;
                            capsules.push(capsule(
                                [x, y, z],
                                [x, top, z],
                                column,
                                column * 0.7,
                                material,
                                0.02,
                                0.006,
                            ));
                            self.insert_capsule_regions(
                                dims,
                                &mut complex,
                                RegionStyle::of(part),
                                leaf,
                                [x, y, z],
                                [x, top, z],
                            )?;
                            let crown_radius = crown[0] + crown[1] * value;
                            let crown_leaf = spheres.len() as u32;
                            spheres.push(sphere([x, top, z], crown_radius, material)?);
                            if let Some(cell) = self.cell_of(dims, [x, top, z]) {
                                insert_free(&mut complex, cell, RegionStyle::of(part), crown_leaf)?;
                            }
                        }
                    }
                }
                HolonForm::Capsule {
                    a,
                    b,
                    radius,
                    radius_b,
                    blend,
                    relief,
                } => {
                    let leaf = capsules.len() as u32;
                    capsules.push(capsule(
                        a,
                        b,
                        radius,
                        radius_b,
                        part.material,
                        blend,
                        relief,
                    ));
                    self.insert_capsule_regions(
                        dims,
                        &mut complex,
                        RegionStyle::of(part),
                        leaf,
                        a,
                        b,
                    )?;
                }
                HolonForm::Sphere { center, radius } => {
                    let leaf = spheres.len() as u32;
                    spheres.push(sphere(center, radius, part.material)?);
                    self.insert_sphere_regions(
                        dims,
                        &mut complex,
                        RegionStyle::of(part),
                        leaf,
                        center,
                        radius,
                    )?;
                }
                HolonForm::Foliage { center, radius } => {
                    let leaf = spheres.len() as u32;
                    spheres.push(sphere(center, radius, part.material)?);
                    if let Some(cell) = self.cell_of(dims, center) {
                        insert_free(&mut complex, cell, RegionStyle::of(part), leaf)?;
                    }
                }
                HolonForm::FoliagePatch {
                    a,
                    b,
                    radius,
                    radius_b,
                } => {
                    let leaf = capsules.len() as u32;
                    capsules.push(capsule(a, b, radius, radius_b, part.material, 0.0, 0.004));
                    let center = [
                        (a[0] + b[0]) * 0.5,
                        (a[1] + b[1]) * 0.5,
                        (a[2] + b[2]) * 0.5,
                    ];
                    if let Some(cell) = self.cell_of(dims, center) {
                        insert_free(&mut complex, cell, RegionStyle::of(part), leaf)?;
                    }
                }
                HolonForm::FoliageCard { min, max } => {
                    let leaf = panels.len() as u32;
                    let mut panel = Panel::new(
                        min,
                        max,
                        PanelKind::Plain,
                        part.material.albedo,
                        part.material.albedo,
                        0.0,
                    );
                    part.material.project(&mut panel);
                    panel.material.pattern = 2;
                    panels.push(panel);
                    let center = [
                        (min[0] + max[0]) * 0.5,
                        (min[1] + max[1]) * 0.5,
                        (min[2] + max[2]) * 0.5,
                    ];
                    if let Some(cell) = self.cell_of(dims, center) {
                        insert_free(&mut complex, cell, RegionStyle::of(part), leaf)?;
                    }
                }
                HolonForm::Tree {
                    base,
                    height,
                    radius,
                    depth,
                    seed,
                    lean,
                    foliage,
                    clumps,
                    foliage_material,
                    foliage_material_id,
                    blend,
                    relief,
                } => {
                    let mut rng = Rng::new(seed);
                    let h = rng.range(height[0], height[1]);
                    let r = rng.range(radius[0], radius[1]);
                    let direction =
                        normalize([rng.range(-lean, lean), 1.0, rng.range(-lean, lean)]);
                    let foliage_style = RegionStyle {
                        material_id: foliage_material_id,
                        provenance: part.provenance,
                        distinction: [0.65, 0.65, 0.0, 1.0],
                        memory_slot: 0,
                    };
                    self.grow_tree(
                        dims,
                        &mut complex,
                        &mut capsules,
                        &mut spheres,
                        RegionStyle::of(part),
                        part.material,
                        foliage_style,
                        foliage_material,
                        base,
                        direction,
                        h * 0.55,
                        r,
                        depth,
                        &mut rng,
                        foliage,
                        clumps,
                        true,
                        blend,
                        relief,
                    )?;
                    // Fill the crown: the recursive tips leave the trunk top
                    // open, which reads as a hole in the canopy.
                    let top = [
                        base[0] + direction[0] * h * 0.55,
                        base[1] + direction[1] * h * 0.55,
                        base[2] + direction[2] * h * 0.55,
                    ];
                    let center = [top[0], top[1] + 0.35, top[2]];
                    let crown_radius = rng.range(foliage[0], foliage[1]);
                    let leaf = spheres.len() as u32;
                    spheres.push(sphere(center, crown_radius, foliage_material)?);
                    self.insert_sphere_regions(
                        dims,
                        &mut complex,
                        foliage_style,
                        leaf,
                        center,
                        crown_radius,
                    )?;
                }
                HolonForm::Vine {
                    base,
                    direction,
                    length,
                    radius,
                    depth,
                    seed,
                    curl,
                    foliage,
                    clumps,
                    foliage_material,
                    foliage_material_id,
                    relief,
                } => {
                    let mut rng = Rng::new(seed);
                    let foliage_style = RegionStyle {
                        material_id: foliage_material_id,
                        provenance: part.provenance,
                        distinction: [0.65, 0.65, 0.0, 1.0],
                        memory_slot: 0,
                    };
                    self.grow_vine(
                        dims,
                        &mut complex,
                        &mut capsules,
                        &mut spheres,
                        RegionStyle::of(part),
                        part.material,
                        foliage_style,
                        foliage_material,
                        base,
                        direction,
                        length,
                        radius,
                        depth,
                        &mut rng,
                        curl,
                        foliage,
                        clumps,
                        relief,
                    )?;
                }
                HolonForm::Grass {
                    min,
                    max,
                    y,
                    count,
                    seed,
                    height,
                    radius,
                    tip,
                    lean,
                    color,
                    color_jitter,
                } => {
                    let style = RegionStyle::of(part);
                    let mut rng = Rng::new(seed);
                    for _ in 0..count {
                        let x = rng.range(min[0], max[0]);
                        let z = rng.range(min[1], max[1]);
                        let h = rng.range(height[0], height[1]);
                        let r = rng.range(radius[0], radius[1]);
                        let lx = rng.range(-lean, lean);
                        let lz = rng.range(-lean, lean);
                        let tint = [
                            color[0] + (rng.next() - 0.5) * color_jitter[0],
                            color[1] + (rng.next() - 0.5) * color_jitter[1],
                            color[2] + (rng.next() - 0.5) * color_jitter[2],
                        ];
                        let leaf = capsules.len() as u32;
                        capsules.push(capsule(
                            [x, y - 0.04, z],
                            [x + lx, y + h, z + lz],
                            r,
                            if tip > 0.0 { r * tip } else { r },
                            BlueprintMaterial {
                                albedo: tint,
                                roughness: part.material.roughness,
                                emission: part.material.emission,
                                ..Default::default()
                            },
                            0.0,
                            0.0,
                        ));
                        if let Some(cell) = self.cell_of(dims, [x, y, z]) {
                            insert_free(&mut complex, cell, style, leaf)?;
                        }
                    }
                }
                HolonForm::Fireflies {
                    min,
                    max,
                    count,
                    seed,
                    color,
                    intensity,
                    radius: light_radius,
                    lights: light_count,
                } => {
                    let style = RegionStyle::of(part);
                    let mut rng = Rng::new(seed);
                    for index in 0..count {
                        let base = [
                            rng.range(min[0], max[0]),
                            rng.range(min[1], max[1]),
                            rng.range(min[2], max[2]),
                        ];
                        let speed = rng.range(0.6, 1.4);
                        let phase = rng.range(0.0, 6.28);
                        let leaf = fireflies.len() as u32;
                        fireflies.push(BlueprintFirefly { base, speed, phase });
                        if index < light_count {
                            lights.push(RoomLight {
                                position: base,
                                color,
                                intensity: rng.range(intensity[0], intensity[1]),
                                radius: light_radius,
                                shadows: false,
                                caustics: false,
                                ..Default::default()
                            });
                            firefly_lights += 1;
                        }
                        if let Some(cell) = self.cell_of(dims, base) {
                            insert_free(&mut complex, cell, style, leaf)?;
                        }
                    }
                }
                HolonForm::Light {
                    position,
                    color,
                    intensity,
                    radius,
                    shadows,
                } => {
                    let style = RegionStyle::of(part);
                    let leaf = lights.len() as u32;
                    lights.push(RoomLight {
                        position,
                        color,
                        intensity,
                        radius,
                        shadows,
                        ..Default::default()
                    });
                    if let Some(cell) = self.cell_of(dims, position) {
                        insert_free(&mut complex, cell, style, leaf)?;
                    }
                }
            }
        }

        let pack = complex.pack();
        let cells = dims[0] * dims[1] * dims[2];
        let mut support_bytes = vec![1u8; cells];
        let mut aperture = vec![1.0f32; cells];
        pack.project_support(dims, self.min, self.max, &mut support_bytes, &mut aperture)?;
        let mut blocked = 0usize;
        let mut apertures = 0usize;
        let occupancy = support_bytes
            .iter()
            .zip(aperture.iter())
            .map(|(&code, &fraction)| match code {
                0 => {
                    blocked += 1;
                    Occupancy::Blocked
                }
                2 => {
                    apertures += 1;
                    Occupancy::Aperture(fraction.clamp(0.0, 1.0))
                }
                _ => Occupancy::Free,
            })
            .collect();
        let stats = BlueprintStats {
            parts: self.parts.len(),
            regions: complex.len(),
            capsules: capsules.len(),
            spheres: spheres.len(),
            panels: panels.len(),
            lights: lights.len(),
            fireflies: fireflies.len(),
            support_blocked: blocked,
            support_apertures: apertures,
            complex_bytes: pack.cells.len() + pack.headers.len() + pack.planes.len(),
        };
        Ok(BlueprintProjection {
            capsules,
            spheres,
            panels,
            lights,
            fireflies,
            firefly_lights,
            complex,
            support: FieldSupport {
                dims,
                origin: self.min,
                cell: self.support_cell,
                cells: occupancy,
            },
            stats,
        })
    }

    fn cell_of(&self, dims: [usize; 3], p: [f32; 3]) -> Option<[i32; 3]> {
        let cell = [
            ((p[0] - self.min[0]) / self.support_cell).floor() as i32,
            ((p[1] - self.min[1]) / self.support_cell).floor() as i32,
            ((p[2] - self.min[2]) / self.support_cell).floor() as i32,
        ];
        (0..3)
            .all(|axis| cell[axis] >= 0 && (cell[axis] as usize) < dims[axis])
            .then_some(cell)
    }

    fn cell_center(&self, cell: [i32; 3]) -> [f32; 3] {
        [
            self.min[0] + (cell[0] as f32 + 0.5) * self.support_cell,
            self.min[1] + (cell[1] as f32 + 0.5) * self.support_cell,
            self.min[2] + (cell[2] as f32 + 0.5) * self.support_cell,
        ]
    }

    fn insert_box_regions(
        &self,
        dims: [usize; 3],
        complex: &mut HolonComplex,
        style: RegionStyle,
        leaf: u32,
        min: [f32; 3],
        max: [f32; 3],
    ) -> Result<(), String> {
        let cell = self.support_cell.max(1.0e-4);
        let extents = [max[0] - min[0], max[1] - min[1], max[2] - min[2]];
        let axis = (0..3)
            .min_by(|a, b| extents[*a].total_cmp(&extents[*b]))
            .unwrap_or(0);
        let mut normal = [0.0; 3];
        normal[axis] = 1.0;
        let center = 0.5 * (min[axis] + max[axis]);
        let plane = HolonPlane::new(normal, -center, 1.0, 0.0)
            .ok_or("holon blueprint box plane is invalid")?;
        let mut low = [0i32; 3];
        let mut high = [0i32; 3];
        for axis in 0..3 {
            let lo = (((min[axis] - self.min[axis]) / cell).floor() as i32)
                .clamp(0, dims[axis] as i32 - 1);
            let hi = ((((max[axis] - self.min[axis]) / cell).ceil() as i32) - 1)
                .clamp(0, dims[axis] as i32 - 1);
            if hi < lo {
                return Ok(());
            }
            low[axis] = lo;
            high[axis] = hi;
        }
        for z in low[2]..=high[2] {
            for y in low[1]..=high[1] {
                for x in low[0]..=high[0] {
                    insert_boundary(complex, dims, [x, y, z], &[plane], style, leaf)?;
                }
            }
        }
        Ok(())
    }

    fn insert_capsule_regions(
        &self,
        dims: [usize; 3],
        complex: &mut HolonComplex,
        style: RegionStyle,
        leaf: u32,
        a: [f32; 3],
        b: [f32; 3],
    ) -> Result<(), String> {
        let axis = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let length = (axis[0] * axis[0] + axis[1] * axis[1] + axis[2] * axis[2]).sqrt();
        let normal = if length > 1.0e-6 {
            [axis[0] / length, axis[1] / length, axis[2] / length]
        } else {
            [0.0, 1.0, 0.0]
        };
        let steps = (length / (self.support_cell * 0.75)).ceil().max(1.0) as usize;
        for step in 0..=steps {
            let t = step as f32 / steps as f32;
            let p = [
                a[0] + (b[0] - a[0]) * t,
                a[1] + (b[1] - a[1]) * t,
                a[2] + (b[2] - a[2]) * t,
            ];
            let Some(cell) = self.cell_of(dims, p) else {
                continue;
            };
            let offset = -(normal[0] * p[0] + normal[1] * p[1] + normal[2] * p[2]);
            if let Some(plane) = HolonPlane::new(normal, offset, 1.0, 0.0) {
                insert_boundary(complex, dims, cell, &[plane], style, leaf)?;
            }
        }
        Ok(())
    }

    fn insert_sphere_regions(
        &self,
        dims: [usize; 3],
        complex: &mut HolonComplex,
        style: RegionStyle,
        leaf: u32,
        center: [f32; 3],
        radius: f32,
    ) -> Result<(), String> {
        let reach = radius + self.support_cell * 0.5;
        let low = self.cell_of(
            dims,
            [center[0] - reach, center[1] - reach, center[2] - reach],
        );
        let high = self.cell_of(
            dims,
            [center[0] + reach, center[1] + reach, center[2] + reach],
        );
        let (Some(low), Some(high)) = (low, high) else {
            return Ok(());
        };
        for z in low[2]..=high[2] {
            for y in low[1]..=high[1] {
                for x in low[0]..=high[0] {
                    let p = self.cell_center([x, y, z]);
                    let d = [p[0] - center[0], p[1] - center[1], p[2] - center[2]];
                    let length = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
                    if length > radius + self.support_cell * 0.75 {
                        continue;
                    }
                    let normal = if length > 1.0e-6 {
                        [d[0] / length, d[1] / length, d[2] / length]
                    } else {
                        [0.0, 1.0, 0.0]
                    };
                    let surface = [
                        center[0] + normal[0] * radius,
                        center[1] + normal[1] * radius,
                        center[2] + normal[2] * radius,
                    ];
                    let offset =
                        -(normal[0] * surface[0] + normal[1] * surface[1] + normal[2] * surface[2]);
                    if let Some(plane) = HolonPlane::new(normal, offset, 1.0, 0.0) {
                        insert_boundary(complex, dims, [x, y, z], &[plane], style, leaf)?;
                    }
                }
            }
        }
        Ok(())
    }

    /// Grow one recursive branch. The leaf tip spawns foliage clumps; every
    /// other tip spawns two or three children. One tree part becomes a
    /// skeleton of capsules and a cloud of small spheres, not one trunk and
    /// three blobs.
    #[allow(clippy::too_many_arguments)]
    fn grow_vine(
        &self,
        dims: [usize; 3],
        complex: &mut HolonComplex,
        capsules: &mut Vec<Capsule>,
        spheres: &mut Vec<Sphere>,
        wood_style: RegionStyle,
        wood_material: BlueprintMaterial,
        foliage_style: RegionStyle,
        foliage_material: BlueprintMaterial,
        base: [f32; 3],
        direction: [f32; 3],
        length: f32,
        radius: f32,
        depth: u32,
        rng: &mut Rng,
        curl: f32,
        foliage: [f32; 2],
        clumps: u32,
        relief: f32,
    ) -> Result<(), String> {
        let direction = normalize(direction);
        let (u, v) = orthonormal(direction);
        let azimuth = rng.range(0.0, std::f32::consts::TAU);
        let side = [
            u[0] * azimuth.cos() + v[0] * azimuth.sin(),
            u[1] * azimuth.cos() + v[1] * azimuth.sin(),
            u[2] * azimuth.cos() + v[2] * azimuth.sin(),
        ];
        let bend = rng.range(-curl, curl) * length;
        let mid = [
            base[0] + direction[0] * length * 0.5 + side[0] * bend,
            base[1] + direction[1] * length * 0.5 + side[1] * bend,
            base[2] + direction[2] * length * 0.5 + side[2] * bend,
        ];
        let tip = [
            base[0] + direction[0] * length + side[0] * bend * 0.5,
            base[1] + direction[1] * length + side[1] * bend * 0.5,
            base[2] + direction[2] * length + side[2] * bend * 0.5,
        ];
        for (a, b, r1, r2) in [
            (base, mid, radius, radius * 0.80),
            (mid, tip, radius * 0.80, radius * 0.55),
        ] {
            let leaf = capsules.len() as u32;
            capsules.push(capsule(a, b, r1, r2, wood_material, 0.0, relief));
            self.insert_capsule_regions(dims, complex, wood_style, leaf, a, b)?;
        }
        // Cover the stem as it grows: a vine reads as foliage, not wire.
        for (at, scale) in [(mid, 0.85), (tip, 0.70)] {
            let center = [
                at[0] + rng.range(-0.25, 0.25) * foliage[1],
                at[1] + rng.range(-0.15, 0.25) * foliage[1],
                at[2] + rng.range(-0.25, 0.25) * foliage[1],
            ];
            let clump_radius = foliage[0] * scale + rng.next() * foliage[1] * 0.25;
            let tint = 0.68 + rng.next() * 0.58;
            let clump_material = BlueprintMaterial {
                albedo: [
                    foliage_material.albedo[0] * tint,
                    foliage_material.albedo[1] * tint,
                    foliage_material.albedo[2] * tint,
                ],
                ..foliage_material
            };
            let leaf = spheres.len() as u32;
            spheres.push(sphere(center, clump_radius, clump_material)?);
            self.insert_sphere_regions(dims, complex, foliage_style, leaf, center, clump_radius)?;
        }
        // Leaves grow along the branch, not only at its end: the crown is a
        // volume, not a handful of baubles on the tips.
        let along = [
            tip[0] + rng.range(-0.35, 0.35) * foliage[1],
            tip[1] + rng.range(-0.15, 0.30) * foliage[1],
            tip[2] + rng.range(-0.35, 0.35) * foliage[1],
        ];
        let along_radius = foliage[0] * 0.85 + rng.next() * foliage[1] * 0.25;
        let along_tint = 0.68 + rng.next() * 0.58;
        let along_material = BlueprintMaterial {
            albedo: [
                foliage_material.albedo[0] * along_tint,
                foliage_material.albedo[1] * along_tint,
                foliage_material.albedo[2] * along_tint,
            ],
            ..foliage_material
        };
        let along_leaf = spheres.len() as u32;
        spheres.push(sphere(along, along_radius, along_material)?);
        self.insert_sphere_regions(
            dims,
            complex,
            foliage_style,
            along_leaf,
            along,
            along_radius,
        )?;
        if depth == 0 {
            for _ in 0..clumps.max(1) {
                let center = [
                    tip[0] + rng.range(-0.7, 0.7) * foliage[1],
                    tip[1] + rng.range(-0.2, 0.5) * foliage[1],
                    tip[2] + rng.range(-0.7, 0.7) * foliage[1],
                ];
                let clump_radius = rng.range(foliage[0], foliage[1]);
                let tint = 0.68 + rng.next() * 0.58;
                let clump_material = BlueprintMaterial {
                    albedo: [
                        foliage_material.albedo[0] * tint,
                        foliage_material.albedo[1] * tint,
                        foliage_material.albedo[2] * tint,
                    ],
                    ..foliage_material
                };
                let leaf = spheres.len() as u32;
                spheres.push(sphere(center, clump_radius, clump_material)?);
                self.insert_sphere_regions(
                    dims,
                    complex,
                    foliage_style,
                    leaf,
                    center,
                    clump_radius,
                )?;
            }
            return Ok(());
        }
        let children = 1 + (rng.next() * 2.0) as u32;
        for _ in 0..children {
            let azimuth = rng.range(0.0, std::f32::consts::TAU);
            let angle = rng.range(0.25, 0.80);
            let lateral = [
                u[0] * azimuth.cos() + v[0] * azimuth.sin(),
                u[1] * azimuth.cos() + v[1] * azimuth.sin(),
                u[2] * azimuth.cos() + v[2] * azimuth.sin(),
            ];
            let child = normalize([
                direction[0] + lateral[0] * angle,
                direction[1] + lateral[1] * angle + 0.06,
                direction[2] + lateral[2] * angle,
            ]);
            self.grow_vine(
                dims,
                complex,
                capsules,
                spheres,
                wood_style,
                wood_material,
                foliage_style,
                foliage_material,
                tip,
                child,
                length * 0.62,
                radius * 0.65,
                depth - 1,
                rng,
                curl,
                foliage,
                clumps,
                relief,
            )?;
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn grow_tree(
        &self,
        dims: [usize; 3],
        complex: &mut HolonComplex,
        capsules: &mut Vec<Capsule>,
        spheres: &mut Vec<Sphere>,
        wood: RegionStyle,
        wood_material: BlueprintMaterial,
        foliage_style: RegionStyle,
        foliage_material: BlueprintMaterial,
        base: [f32; 3],
        direction: [f32; 3],
        length: f32,
        radius: f32,
        depth: u32,
        rng: &mut Rng,
        foliage: [f32; 2],
        clumps: u32,
        curved: bool,
        blend: f32,
        relief: f32,
    ) -> Result<(), String> {
        let tip = [
            base[0] + direction[0] * length,
            base[1] + direction[1] * length,
            base[2] + direction[2] * length,
        ];
        if curved {
            let (side, _) = orthonormal(direction);
            let bend = rng.range(-0.16, 0.16) * length;
            let mid = [
                base[0] + direction[0] * length * 0.5 + side[0] * bend,
                base[1] + direction[1] * length * 0.5 + side[1] * bend,
                base[2] + direction[2] * length * 0.5 + side[2] * bend,
            ];
            let leaf = capsules.len() as u32;
            capsules.push(capsule(
                base,
                mid,
                radius,
                radius * 0.80,
                wood_material,
                blend,
                relief,
            ));
            self.insert_capsule_regions(dims, complex, wood, leaf, base, mid)?;
            let leaf = capsules.len() as u32;
            capsules.push(capsule(
                mid,
                tip,
                radius * 0.80,
                radius * 0.62,
                wood_material,
                blend,
                relief,
            ));
            self.insert_capsule_regions(dims, complex, wood, leaf, mid, tip)?;
        } else {
            let leaf = capsules.len() as u32;
            capsules.push(capsule(
                base,
                tip,
                radius,
                radius * 0.62,
                wood_material,
                blend,
                relief,
            ));
            self.insert_capsule_regions(dims, complex, wood, leaf, base, tip)?;
        }
        if depth == 0 {
            for _ in 0..clumps.max(1) {
                let center = [
                    tip[0] + rng.range(-0.8, 0.8) * foliage[1],
                    tip[1] + 0.2 + rng.range(-0.4, 0.6) * foliage[1],
                    tip[2] + rng.range(-0.8, 0.8) * foliage[1],
                ];
                let clump_radius = rng.range(foliage[0], foliage[1]);
                let tint = 0.68 + rng.next() * 0.58;
                let clump_material = BlueprintMaterial {
                    albedo: [
                        foliage_material.albedo[0] * tint,
                        foliage_material.albedo[1] * tint,
                        foliage_material.albedo[2] * tint,
                    ],
                    roughness: foliage_material.roughness,
                    emission: foliage_material.emission,
                    ..Default::default()
                };
                let leaf = spheres.len() as u32;
                spheres.push(sphere(center, clump_radius, clump_material)?);
                self.insert_sphere_regions(
                    dims,
                    complex,
                    foliage_style,
                    leaf,
                    center,
                    clump_radius,
                )?;
            }
            return Ok(());
        }
        let (u, v) = orthonormal(direction);
        let children = 2 + (rng.next() * 1.4) as u32;
        for _ in 0..children {
            let azimuth = rng.range(0.0, std::f32::consts::TAU);
            let angle = rng.range(0.45, 0.85);
            let lateral = [
                u[0] * azimuth.cos() + v[0] * azimuth.sin(),
                u[1] * azimuth.cos() + v[1] * azimuth.sin(),
                u[2] * azimuth.cos() + v[2] * azimuth.sin(),
            ];
            let mut child = [
                direction[0] * angle.cos() + lateral[0] * angle.sin(),
                direction[1] * angle.cos() + lateral[1] * angle.sin(),
                direction[2] * angle.cos() + lateral[2] * angle.sin(),
            ];
            child[1] += 0.12;
            let child = normalize(child);
            let start_t = rng.range(0.6, 1.0);
            let start = [
                base[0] + (tip[0] - base[0]) * start_t,
                base[1] + (tip[1] - base[1]) * start_t,
                base[2] + (tip[2] - base[2]) * start_t,
            ];
            self.grow_tree(
                dims,
                complex,
                capsules,
                spheres,
                wood,
                wood_material,
                foliage_style,
                foliage_material,
                start,
                child,
                length * 0.68,
                radius * 0.58,
                depth - 1,
                rng,
                foliage,
                clumps,
                false,
                blend,
                relief,
            )?;
        }
        Ok(())
    }
}

/// The region fields shared by every leaf projection of one part.
#[derive(Clone, Copy)]
struct RegionStyle {
    material_id: u32,
    provenance: Origin,
    distinction: [f32; 4],
    memory_slot: u32,
}

impl RegionStyle {
    fn of(part: &HolonPart) -> Self {
        Self {
            material_id: part.material_id,
            provenance: part.provenance,
            distinction: part.distinction,
            memory_slot: part.memory_slot,
        }
    }
}

fn insert_boundary(
    complex: &mut HolonComplex,
    dims: [usize; 3],
    cell: [i32; 3],
    planes: &[HolonPlane],
    style: RegionStyle,
    leaf: u32,
) -> Result<(), String> {
    if (0..3).any(|axis| cell[axis] < 0 || (cell[axis] as usize) >= dims[axis]) {
        return Ok(());
    }
    let mut region = HolonRegion::from_planes(planes, style.material_id, style.provenance)?;
    region.distinction = style.distinction;
    region.memory_slot = style.memory_slot;
    region.leaf = leaf;
    complex.insert(cell, region)?;
    Ok(())
}

/// A free-space part is a record, not a block: it never displaces an existing
/// boundary region in the same cell.
fn insert_free(
    complex: &mut HolonComplex,
    cell: [i32; 3],
    style: RegionStyle,
    leaf: u32,
) -> Result<(), String> {
    if complex.get(cell).is_some() {
        return Ok(());
    }
    let mut region = HolonRegion::free_space(style.material_id, style.provenance);
    region.distinction = style.distinction;
    region.memory_slot = style.memory_slot;
    region.leaf = leaf;
    complex.insert(cell, region)?;
    Ok(())
}

fn normalize(v: [f32; 3]) -> [f32; 3] {
    let length = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if length <= 1.0e-6 {
        [0.0, 1.0, 0.0]
    } else {
        [v[0] / length, v[1] / length, v[2] / length]
    }
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// A stable basis perpendicular to `direction`; the branch azimuth is sampled
/// in this basis so children spread around the parent instead of collapsing
/// into one plane.
fn orthonormal(direction: [f32; 3]) -> ([f32; 3], [f32; 3]) {
    let up = if direction[1].abs() < 0.95 {
        [0.0, 1.0, 0.0]
    } else {
        [1.0, 0.0, 0.0]
    };
    let u = normalize(cross(direction, up));
    let v = normalize(cross(direction, u));
    (u, v)
}

fn capsule(
    a: [f32; 3],
    b: [f32; 3],
    radius: f32,
    radius_b: f32,
    material: BlueprintMaterial,
    blend: f32,
    relief: f32,
) -> Capsule {
    let mut capsule = Capsule::new(a, b, radius, material.albedo, material.emission);
    capsule.radius_b = if radius_b > 0.0 { radius_b } else { radius };
    capsule.blend = blend.max(0.0);
    capsule.relief = relief.max(0.0);
    capsule.material.roughness = material.roughness;
    capsule.material.emission = material.emission;
    capsule.material.form = material.form;
    capsule
}

fn sphere(center: [f32; 3], radius: f32, material: BlueprintMaterial) -> Result<Sphere, String> {
    let sphere = Sphere {
        center,
        radius,
        material: crate::room::PhysicalMaterial {
            albedo: material.albedo,
            emission: material.emission,
            roughness: material.roughness,
            ..Default::default()
        },
        surface: None,
    };
    sphere.validate()?;
    Ok(sphere)
}

/// A small deterministic RNG for scrubbed scatters. The seed is the only
/// hidden input; projection twice gives the same level.
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed | 1)
    }

    fn next(&mut self) -> f32 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.0 >> 33) as f32) / ((1u64 << 31) as f32)
    }

    fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.next()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ground() -> HolonPart {
        HolonPart::new(
            HolonForm::Ground {
                min: [-4.0, -4.0],
                max: [4.0, 4.0],
                y: -1.0,
                thickness: 0.05,
            },
            0,
            BlueprintMaterial {
                albedo: [0.02, 0.04, 0.02],
                roughness: 0.95,
                emission: 0.0,
                ..Default::default()
            },
        )
    }

    #[test]
    fn ground_projects_a_panel_and_keeps_its_cell_free() {
        let mut blueprint = HolonBlueprint::new([-4.0, -2.0, -4.0], [4.0, 2.0, 4.0], 1.0).unwrap();
        blueprint.push(ground());
        let projection = blueprint.project().unwrap();
        assert_eq!(projection.panels.len(), 1);
        assert!(projection.complex.len() > 0);
        // A floor is a support, not a wall: the ground region stays in the
        // complex but its plane transmission is open.
        assert!(!projection.support.blocked([4, 1, 4]));
        assert!(!projection.support.blocked([4, 3, 4]));
        assert_eq!(projection.stats.support_blocked, 0);
    }

    #[test]
    fn capsule_and_sphere_add_leaves_and_block_cells() {
        let mut blueprint = HolonBlueprint::new([-4.0, -2.0, -4.0], [4.0, 4.0, 4.0], 1.0).unwrap();
        blueprint.push(ground());
        blueprint.push(HolonPart::new(
            HolonForm::Capsule {
                a: [0.0, 0.0, 0.0],
                b: [0.0, 2.0, 0.0],
                radius: 0.2,
                radius_b: 0.2,
                blend: 0.0,
                relief: 0.0,
            },
            1,
            BlueprintMaterial::default(),
        ));
        blueprint.push(HolonPart::new(
            HolonForm::Sphere {
                center: [0.0, 3.0, 0.0],
                radius: 0.5,
            },
            2,
            BlueprintMaterial::default(),
        ));
        let projection = blueprint.project().unwrap();
        assert_eq!(projection.capsules.len(), 1);
        assert_eq!(projection.spheres.len(), 1);
        assert!(projection.support.blocked([4, 4, 4]));
    }

    #[test]
    fn contact_hedge_is_a_field_shell_not_a_box() {
        let mut blueprint = HolonBlueprint::new([-4.0, -2.0, -4.0], [4.0, 2.0, 4.0], 0.5).unwrap();
        blueprint.push(HolonPart::new(
            HolonForm::ContactHedge {
                min: [-2.5, -2.0],
                max: [0.0, -0.5],
                y: -1.0,
                height: 1.2,
                cells: [6, 4],
                seed: 7,
                radius: [0.20, 0.08],
                crown: [0.14, 0.08],
                heat: 0.8,
                p_sets: [[0.0; 6]; 8],
                p_set_count: 0,
            },
            5,
            BlueprintMaterial::default(),
        ));
        let projection = blueprint.project().unwrap();
        assert_eq!(projection.stats.panels, 0, "no box panel");
        assert!(projection.stats.capsules > 0, "{:?}", projection.stats);
        assert!(projection.stats.spheres > 0, "{:?}", projection.stats);
        let cell = |point: [f32; 3]| {
            let support = &projection.support;
            [
                ((point[0] - support.origin[0]) / support.cell).floor() as i32,
                ((point[1] - support.origin[1]) / support.cell).floor() as i32,
                ((point[2] - support.origin[2]) / support.cell).floor() as i32,
            ]
        };
        eprintln!(
            "support {:?} {:?} stats {:?}",
            projection.support.origin, projection.support.dims, projection.stats
        );
        for y in [-1.0, -0.75, -0.5, -0.25, 0.0] {
            eprintln!(
                "cell {:?} blocked {}",
                cell([-2.29, y, -1.81]),
                projection.support.blocked(cell([-2.29, y, -1.81]))
            );
        }
        assert!(
            projection.support.blocked(cell([-2.29, -0.5, -1.81])),
            "hedge column must block"
        );
        assert!(
            !projection.support.blocked(cell([1.0, -0.5, 1.0])),
            "path must stay free"
        );
        let mut covered = 0;
        let mut total = 0;
        for ix in 0..12 {
            for iz in 0..8 {
                let x = -2.4 + ix as f32 * 0.2;
                let z = -1.9 + iz as f32 * 0.2;
                total += 1;
                if projection.support.blocked(cell([x, -0.5, z])) {
                    covered += 1;
                }
            }
        }
        let coverage = covered as f32 / total as f32;
        eprintln!("contact hedge support coverage {coverage:.2}");
        assert!(
            coverage >= 0.60,
            "contact hedge support coverage {coverage:.2} below 0.60"
        );
    }

    #[test]
    fn tree_expands_recursively() {
        let mut blueprint = HolonBlueprint::new([-8.0, -1.0, -8.0], [8.0, 14.0, 8.0], 1.0).unwrap();
        blueprint.push(HolonPart::new(
            HolonForm::Tree {
                base: [0.0, 0.0, 0.0],
                height: [6.0, 8.0],
                radius: [0.2, 0.3],
                depth: 2,
                seed: 9,
                lean: 0.2,
                foliage: [0.6, 1.0],
                clumps: 1,
                foliage_material: BlueprintMaterial {
                    albedo: [0.05, 0.16, 0.07],
                    roughness: 0.9,
                    emission: 0.0,
                    ..Default::default()
                },
                foliage_material_id: 2,
                blend: 0.02,
                relief: 0.008,
            },
            1,
            BlueprintMaterial {
                albedo: [0.10, 0.07, 0.04],
                roughness: 0.9,
                emission: 0.0,
                ..Default::default()
            },
        ));
        let first = blueprint.project().unwrap();
        let second = blueprint.project().unwrap();
        assert!(
            first.capsules.len() >= 7,
            "tree skeleton: {}",
            first.capsules.len()
        );
        assert!(!first.spheres.is_empty());
        assert!(first.spheres.len() <= 9);
        assert_eq!(first.capsules.len(), second.capsules.len());
        assert_eq!(first.spheres.len(), second.spheres.len());
        assert!(first.stats.regions > 0);
    }

    #[test]
    fn scatters_expand_deterministically() {
        let mut blueprint = HolonBlueprint::new([-4.0, -2.0, -4.0], [4.0, 4.0, 4.0], 1.0).unwrap();
        blueprint.push(HolonPart::new(
            HolonForm::Grass {
                min: [-2.0, -2.0],
                max: [2.0, 2.0],
                y: -1.0,
                count: 8,
                seed: 7,
                height: [0.3, 0.6],
                radius: [0.01, 0.02],
                tip: 0.2,
                lean: 0.1,
                color: [0.1, 0.2, 0.06],
                color_jitter: [0.05, 0.08, 0.0],
            },
            3,
            BlueprintMaterial::default(),
        ));
        blueprint.push(HolonPart::new(
            HolonForm::Fireflies {
                min: [-2.0, 0.0, -2.0],
                max: [2.0, 2.0, 2.0],
                count: 5,
                seed: 11,
                color: [0.65, 1.0, 0.35],
                intensity: [1.0, 2.0],
                radius: 0.05,
                lights: 2,
            },
            4,
            BlueprintMaterial::default(),
        ));
        let first = blueprint.project().unwrap();
        let second = blueprint.project().unwrap();
        assert_eq!(first.capsules.len(), 8);
        assert_eq!(first.fireflies.len(), 5);
        assert_eq!(first.lights.len(), 2);
        assert_eq!(first.firefly_lights, 2);
        assert_eq!(first.fireflies, second.fireflies);
        assert_eq!(
            first.capsules[0].material.albedo,
            second.capsules[0].material.albedo
        );
    }

    #[test]
    fn invalid_bounds_are_rejected() {
        assert!(HolonBlueprint::new([1.0, 0.0, 0.0], [0.0, 1.0, 1.0], 1.0).is_err());
        assert!(HolonBlueprint::new([0.0, 0.0, 0.0], [1.0, 1.0, 1.0], 0.0).is_err());
    }
}
