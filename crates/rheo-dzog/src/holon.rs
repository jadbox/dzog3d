//! The v2 Field–Region Complex: one sparse support for geometry, light, and
//! matter.
//!
//! This is the schema foundation, not the renderer integration. A `HolonRegion`
//! carries the distinctions the later passes will share:
//!
//! - a bounded **plane set** (2–4 planes at coarse scale, so a corner is not
//!   collapsed into one averaged normal),
//! - a **two-sided** aperture/transmission distinction `[A, B]`,
//! - one material index, one provenance label, one residual-memory slot,
//! - a leaf/cluster handle into the exact observed or dynamic geometry.
//!
//! The renderer may keep the exact observed BVH as its leaf authority; this
//! complex is the one index and the one aggregate, not a second geometry store.
//! The support is the same in 2D (`d_z = 0`, one cell in z) and 3D.

use std::collections::BTreeMap;

use crate::provenance::{Origin, ProducerRelation, ProvenanceRecord};

/// The maximum plane set a coarse region may carry. One plane is the leaf
/// distinction; a corner, a wall plus floor, or a thin wall with free space on
/// both sides needs more than one.
pub const MAX_HOLON_PLANES: usize = 4;

/// One PGA boundary plane and its two-sided transmission.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HolonPlane {
    /// Plane coefficients `(nx, ny, nz, d)` in the region frame. The normal is
    /// normalized; a zero normal is free space, not a boundary.
    pub plane: [f32; 4],
    /// Occupancy/opacity in `[0, 1]` across the plane.
    pub aperture: f32,
    /// Transmission in `[0, 1]`: 0 opaque, 1 open. Applied on both sides.
    pub transmission: f32,
}

impl HolonPlane {
    pub fn new(normal: [f32; 3], offset: f32, aperture: f32, transmission: f32) -> Option<Self> {
        let length = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
        if !length.is_finite() || length <= 1.0e-6 {
            return None;
        }
        if !offset.is_finite()
            || !aperture.is_finite()
            || !transmission.is_finite()
            || !(0.0..=1.0).contains(&aperture)
            || !(0.0..=1.0).contains(&transmission)
        {
            return None;
        }
        Some(Self {
            plane: [
                normal[0] / length,
                normal[1] / length,
                normal[2] / length,
                offset,
            ],
            aperture,
            transmission,
        })
    }

    pub fn normal(&self) -> [f32; 3] {
        [self.plane[0], self.plane[1], self.plane[2]]
    }
}

/// One region of the complex. The same record is used at leaf and coarse
/// levels; only the plane-set size and the leaf handle differ.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HolonRegion {
    planes: [HolonPlane; MAX_HOLON_PLANES],
    plane_count: u8,
    /// Two-sided distinction: `[coherence A, coherence B, curvature, aperture]`.
    pub distinction: [f32; 4],
    pub material: u32,
    pub provenance: Origin,
    /// Producer relation of this region (same provenance law as carriers).
    pub producer: ProducerRelation,
    /// Derivation generation/counter of this region record.
    pub generation: u32,
    /// Sparse handle into the one residual store; 0 is ambient.
    pub memory_slot: u32,
    /// Leaf/cluster handle into the exact observed or dynamic geometry.
    pub leaf: u32,
}

impl HolonRegion {
    /// A free-space region: no boundary, one material/leaf.
    pub fn free_space(material: u32, provenance: Origin) -> Self {
        Self {
            planes: [HolonPlane {
                plane: [0.0; 4],
                aperture: 0.0,
                transmission: 1.0,
            }; MAX_HOLON_PLANES],
            plane_count: 0,
            distinction: [0.0, 0.0, 0.0, 1.0],
            material,
            provenance,
            producer: producer_for_origin(provenance),
            generation: 0,
            memory_slot: 0,
            leaf: 0,
        }
    }

    /// Explicit provenance record of this region.
    pub fn provenance_record(&self) -> ProvenanceRecord {
        ProvenanceRecord::new(self.provenance, self.producer, self.generation)
    }

    /// Set and validate the region's explicit provenance record.
    pub fn set_provenance_record(&mut self, record: ProvenanceRecord) -> Result<(), String> {
        record.validate()?;
        self.provenance = record.origin;
        self.producer = record.producer;
        self.generation = record.generation;
        Ok(())
    }

    /// A region with an explicit plane set. More than `MAX_HOLON_PLANES` is
    /// rejected rather than silently dropped: the caller must split the
    /// region.
    pub fn from_planes(
        planes: &[HolonPlane],
        material: u32,
        provenance: Origin,
    ) -> Result<Self, String> {
        if planes.len() > MAX_HOLON_PLANES {
            return Err(format!(
                "holon region carries {} planes; the bound is {MAX_HOLON_PLANES}",
                planes.len()
            ));
        }
        let mut region = Self::free_space(material, provenance);
        region.plane_count = planes.len() as u8;
        for (slot, plane) in planes.iter().enumerate() {
            region.planes[slot] = *plane;
        }
        // The distinction's aperture is the strongest opacity in the set.
        region.distinction[3] = planes
            .iter()
            .map(|plane| plane.aperture)
            .fold(0.0f32, f32::max);
        Ok(region)
    }

    pub fn planes(&self) -> &[HolonPlane] {
        &self.planes[..self.plane_count as usize]
    }

    /// Transmission along a direction: every plane the direction crosses scales
    /// the result. A plane the direction is parallel to does not block it. An
    /// opaque wall blocks both orientations, so a thin wall cannot leak.
    pub fn transmission_along(&self, direction: [f32; 3]) -> f32 {
        let length = (direction[0] * direction[0]
            + direction[1] * direction[1]
            + direction[2] * direction[2])
            .sqrt();
        if length <= 1.0e-9 {
            return 1.0;
        }
        let direction = [
            direction[0] / length,
            direction[1] / length,
            direction[2] / length,
        ];
        let mut transmission = 1.0f32;
        for plane in self.planes() {
            let normal = plane.normal();
            let facing =
                normal[0] * direction[0] + normal[1] * direction[1] + normal[2] * direction[2];
            if facing.abs() > 1.0e-6 {
                transmission *= plane.transmission;
            }
        }
        transmission
    }

    /// True when the region carries a two-sided boundary distinction.
    pub fn is_boundary(&self) -> bool {
        self.plane_count > 0
    }
}

/// Magnitude of the bivector wedge `|P_i ∧ P_j|` between two unit plane
/// normals: zero for parallel/coincident planes, one for orthogonal planes.
pub fn plane_wedge(a: &HolonPlane, b: &HolonPlane) -> f32 {
    let n = a.normal();
    let m = b.normal();
    let cross = [
        n[1] * m[2] - n[2] * m[1],
        n[2] * m[0] - n[0] * m[2],
        n[0] * m[1] - n[1] * m[0],
    ];
    (cross[0] * cross[0] + cross[1] * cross[1] + cross[2] * cross[2])
        .sqrt()
        .clamp(0.0, 1.0)
}

/// Maximum contact wedge between the plane sets of two adjacent regions.
pub fn region_contact_wedge(a: &HolonRegion, b: &HolonRegion) -> f32 {
    let mut worst = 0.0f32;
    for p in a.planes() {
        for q in b.planes() {
            worst = worst.max(plane_wedge(p, q));
        }
    }
    worst
}

/// Coarse-to-fine subdivision operator `ℓ -> ℓ - 1` for one coarse region,
/// conditioned on the child distinction heat `h_i = [geometry, material,
/// aperture, scale]` and its contact wedge `|P_i ∧ P_j|`. High geometry heat,
/// high scale heat, or a strong contact wedge preserves the coarse plane set
/// (corners, ribs, steps); high aperture heat projects to the transmissive/
/// opening planes only (a closed wall opens into a free-space aperture);
/// otherwise the child is the minimal dominant-plane region. Material,
/// provenance, generation, memory and leaf handles inherit from the parent;
/// observed never upgrades.
pub fn subdivide_region(
    parent: &HolonRegion,
    heat: [f32; 4],
    wedge: f32,
) -> Result<HolonRegion, String> {
    if heat.iter().any(|value| !value.is_finite() || !(0.0..=1.0).contains(value)) {
        return Err("subdivision heat is outside [0, 1]".into());
    }
    if !wedge.is_finite() {
        return Err("subdivision contact wedge is not finite".into());
    }
    let wedge = wedge.clamp(0.0, 1.0);
    let parent_planes = parent.planes();
    let planes: Vec<HolonPlane> = if heat[2] > 0.5 {
        parent_planes
            .iter()
            .filter(|plane| plane.transmission > 0.5 || plane.aperture < 0.5)
            .copied()
            .collect()
    } else if heat[0] > 0.5 || heat[3] > 0.5 || wedge > 0.5 {
        parent_planes.to_vec()
    } else {
        parent_planes.iter().take(1).copied().collect()
    };
    let mut child = HolonRegion::from_planes(&planes, parent.material, parent.provenance)?;
    child.producer = parent.producer;
    child.generation = parent.generation;
    child.memory_slot = parent.memory_slot;
    child.leaf = parent.leaf;
    child.distinction = [
        (parent.distinction[0] * (1.0 - 0.35 * wedge)).clamp(0.0, 1.0),
        parent.distinction[1].max(heat[1]),
        parent.distinction[2].max(heat[3]).max(wedge),
        parent.distinction[3].max(heat[2]),
    ];
    Ok(child)
}

/// One contact between two adjacent regions. This is the explicit relation
/// the coarse plane sets already carry: the shared face axis, the attenuation
/// across it, and whether either side is a boundary. It is derived from the
/// one complex, never stored as a second graph.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HolonContact {
    pub a: [i32; 3],
    pub b: [i32; 3],
    pub axis: usize,
    /// Minimum transmission of the two regions across the shared face.
    pub transmission: f32,
    /// True when either region carries a boundary distinction.
    pub boundary: bool,
    /// The weaker evidence of the two regions; never upgrades.
    pub provenance: Origin,
}

/// The support the complex samples. A two-dimensional world is the `d_z = 0`
/// section of the same support, not a second grid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HolonSupport {
    pub dims: [usize; 3],
    pub origin: [f32; 3],
    pub cell: f32,
}

impl HolonSupport {
    pub fn new(dims: [usize; 3], origin: [f32; 3], cell: f32) -> Result<Self, String> {
        if dims.iter().any(|value| *value == 0) {
            return Err("holon support dims must be non-zero".into());
        }
        if !origin.iter().all(|value| value.is_finite()) || !cell.is_finite() || cell <= 0.0 {
            return Err("holon support is invalid".into());
        }
        Ok(Self { dims, origin, cell })
    }

    pub fn is_2d(&self) -> bool {
        self.dims[2] == 1
    }
}

/// Residency is separate from provenance: eviction marks a region stale, but an
/// observed region remains observed. This is the v1 `Stale` rule on the one
/// complex.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HolonResidency {
    Active,
    Stale,
}

/// One packed upload record set. The cell table says where; the header says what;
/// the plane table carries the 2–4 plane set. The renderer uploads the three
/// arrays into one buffer group; the future resolve pass indexes them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HolonPack {
    pub cells: Vec<u8>,
    pub headers: Vec<u8>,
    pub planes: Vec<u8>,
    /// Dense cell -> header index; 0 means empty, otherwise header index + 1.
    pub index: Vec<u32>,
    pub dims: [u32; 3],
    pub support_origin: [f32; 3],
    pub support_cell: f32,
    pub region_count: u32,
    pub plane_count: u32,
}

pub const HOLON_CELL_BYTES: usize = 16;
pub const HOLON_HEADER_BYTES: usize = 64;
pub const HOLON_PLANE_BYTES: usize = 32;

fn provenance_code(origin: Origin) -> u32 {
    match origin {
        Origin::Observed => 0,
        Origin::Mirrored => 1,
        Origin::Inferred => 2,
        Origin::Hypothesized => 3,
        Origin::Relit => 4,
        Origin::Hybrid => 5,
        Origin::Imported => 6,
        Origin::NewInstance => 7,
        Origin::Unsupported => 8,
        Origin::Unknown => 9,
    }
}

fn producer_for_origin(origin: Origin) -> ProducerRelation {
    match origin {
        Origin::Observed | Origin::Mirrored => ProducerRelation::ObservedEvidence,
        Origin::Inferred | Origin::Hypothesized | Origin::NewInstance => {
            ProducerRelation::InferredClosure
        }
        _ => ProducerRelation::InferredClosure,
    }
}

/// The one complex: a sparse cell-keyed store, one clock, one residency map.
#[derive(Clone, Debug)]
pub struct HolonComplex {
    pub support: HolonSupport,
    /// One clock for every stratum on the complex.
    pub clock: u64,
    pub time: f32,
    regions: BTreeMap<[i32; 3], HolonRegion>,
    residency: BTreeMap<[i32; 3], HolonResidency>,
}

impl HolonComplex {
    pub fn new(support: HolonSupport) -> Self {
        Self {
            support,
            clock: 0,
            time: 0.0,
            regions: BTreeMap::new(),
            residency: BTreeMap::new(),
        }
    }

    /// Insert or replace one active region. A 2D complex accepts only `z = 0`.
    pub fn insert(&mut self, cell: [i32; 3], region: HolonRegion) -> Result<usize, String> {
        if self.support.is_2d() && cell[2] != 0 {
            return Err("a 2D complex uses z = 0".into());
        }
        let dims = self.support.dims;
        if (0..3).any(|axis| cell[axis] < 0 || cell[axis] as usize >= dims[axis]) {
            return Err(format!("cell {cell:?} is outside the support"));
        }
        self.regions.insert(cell, region);
        self.residency.insert(cell, HolonResidency::Active);
        Ok(self.regions.len())
    }

    /// Clear a shell component's cells from the complex. The renderer's
    /// resident pack follows the same delta as the physics support; the shell
    /// is the source, not a second geometry record.
    pub fn clear_shell_component(
        &mut self,
        shell: &crate::shell::Shell,
        component: &[usize],
    ) -> usize {
        let radius = (shell.thickness * 0.5).max(self.support.cell * 0.55);
        let cell = self.support.cell.max(1.0e-4);
        let origin = self.support.origin;
        let dims = self.support.dims;
        let mut cleared = 0usize;
        for &sample in component {
            let point = shell.positions[sample];
            let low = [
                (((point[0] - radius - origin[0]) / cell).floor() as i32).max(0) as usize,
                (((point[1] - radius - origin[1]) / cell).floor() as i32).max(0) as usize,
                (((point[2] - radius - origin[2]) / cell).floor() as i32).max(0) as usize,
            ];
            let high = [
                (((point[0] + radius - origin[0]) / cell).floor() as i32)
                    .min(dims[0] as i32 - 1)
                    .max(0) as usize,
                (((point[1] + radius - origin[1]) / cell).floor() as i32)
                    .min(dims[1] as i32 - 1)
                    .max(0) as usize,
                (((point[2] + radius - origin[2]) / cell).floor() as i32)
                    .min(dims[2] as i32 - 1)
                    .max(0) as usize,
            ];
            for z in low[2]..=high[2] {
                for y in low[1]..=high[1] {
                    for x in low[0]..=high[0] {
                        let key = [x as i32, y as i32, z as i32];
                        if self.regions.remove(&key).is_some() {
                            cleared += 1;
                        }
                        self.residency.remove(&key);
                    }
                }
            }
        }
        cleared
    }

    /// Stamp a shell's surface triangles into the complex at the support
    /// cell. The support projection then derives the occupancy from these
    /// regions; the shell geometry is the source, not a second support.
    pub fn stamp_shell(
        &mut self,
        shell: &crate::shell::Shell,
        material: u32,
        provenance: Origin,
    ) -> Result<usize, String> {
        let radius = (shell.thickness * 0.5).max(self.support.cell * 0.55);
        let cell = self.support.cell.max(1.0e-4);
        let origin = self.support.origin;
        let dims = self.support.dims;
        let mut added = 0usize;
        for (_, triangles, _) in shell.piece_tris_keyed() {
            for triangle in triangles {
                let e1 = [
                    triangle[1][0] - triangle[0][0],
                    triangle[1][1] - triangle[0][1],
                    triangle[1][2] - triangle[0][2],
                ];
                let e2 = [
                    triangle[2][0] - triangle[0][0],
                    triangle[2][1] - triangle[0][1],
                    triangle[2][2] - triangle[0][2],
                ];
                let normal = [
                    e1[1] * e2[2] - e1[2] * e2[1],
                    e1[2] * e2[0] - e1[0] * e2[2],
                    e1[0] * e2[1] - e1[1] * e2[0],
                ];
                let length =
                    (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
                let normal = if length > 1.0e-6 {
                    [normal[0] / length, normal[1] / length, normal[2] / length]
                } else {
                    [0.0, 1.0, 0.0]
                };
                let Some(plane) = HolonPlane::new(normal, 0.0, 1.0, 0.0) else {
                    continue;
                };
                let region = HolonRegion::from_planes(&[plane], material, provenance)?;
                let mut low = [0usize; 3];
                let mut high = [0usize; 3];
                for axis in 0..3 {
                    let min = triangle
                        .iter()
                        .map(|point| point[axis])
                        .fold(f32::INFINITY, f32::min);
                    let max = triangle
                        .iter()
                        .map(|point| point[axis])
                        .fold(f32::NEG_INFINITY, f32::max);
                    let first = ((min - radius - origin[axis]) / cell).floor().max(0.0) as usize;
                    let last = ((max + radius - origin[axis]) / cell)
                        .ceil()
                        .min(dims[axis] as f32 - 1.0) as usize;
                    low[axis] = first.min(dims[axis] - 1);
                    high[axis] = last.max(low[axis]).min(dims[axis] - 1);
                }
                for z in low[2]..=high[2] {
                    for y in low[1]..=high[1] {
                        for x in low[0]..=high[0] {
                            let center = [
                                origin[0] + (x as f32 + 0.5) * cell,
                                origin[1] + (y as f32 + 0.5) * cell,
                                origin[2] + (z as f32 + 0.5) * cell,
                            ];
                            if crate::projection::point_triangle_distance(center, triangle)
                                <= radius
                            {
                                let cell_key = [x as i32, y as i32, z as i32];
                                if self.get(cell_key).is_none() {
                                    added += 1;
                                }
                                self.insert(cell_key, region)?;
                            }
                        }
                    }
                }
            }
        }
        Ok(added)
    }

    /// Every face-adjacent pair in the complex. Contacts are the derived
    /// relation between regions; the complex remains the only authority.
    pub fn contacts(&self) -> Vec<HolonContact> {
        let mut contacts = Vec::new();
        for (&a, region_a) in &self.regions {
            for axis in 0..3 {
                let mut b = a;
                b[axis] += 1;
                let Some(region_b) = self.regions.get(&b) else {
                    continue;
                };
                let mut direction = [0.0f32; 3];
                direction[axis] = 1.0;
                let mut back = [0.0f32; 3];
                back[axis] = -1.0;
                let transmission = region_a
                    .transmission_along(direction)
                    .min(region_b.transmission_along(back));
                contacts.push(HolonContact {
                    a,
                    b,
                    axis,
                    transmission,
                    boundary: region_a.is_boundary() || region_b.is_boundary(),
                    provenance: region_a.provenance.join(region_b.provenance),
                });
            }
        }
        contacts
    }

    /// One contact between face-adjacent regions, in either order.
    pub fn contact_between(&self, a: [i32; 3], b: [i32; 3]) -> Option<HolonContact> {
        let delta = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let axis = (0..3).find(|axis| {
            delta[*axis].abs() == 1 && delta.iter().filter(|value| **value != 0).count() == 1
        })?;
        let forward = self.regions.get(&a)?;
        let backward = self.regions.get(&b)?;
        let mut direction = [0.0f32; 3];
        direction[axis] = delta[axis] as f32;
        let transmission = forward
            .transmission_along(direction)
            .min(backward.transmission_along([-direction[0], -direction[1], -direction[2]]));
        Some(HolonContact {
            a,
            b,
            axis,
            transmission,
            boundary: forward.is_boundary() || backward.is_boundary(),
            provenance: forward.provenance.join(backward.provenance),
        })
    }

    /// The same contact relation at a coarser block scale. Fine contacts are
    /// aggregated by `floor(cell / scale)`: transmission is the minimum over
    /// the shared block face, boundary is any, provenance is the weaker join.
    /// This is a projection of the one relation, not a second contact graph.
    pub fn contacts_at(&self, scale: usize) -> Vec<HolonContact> {
        if scale <= 1 {
            return self.contacts();
        }
        let block =
            |cell: [i32; 3]| -> [i32; 3] { cell.map(|value| value.div_euclid(scale as i32)) };
        let mut coarse: BTreeMap<([i32; 3], [i32; 3], usize), HolonContact> = BTreeMap::new();
        for contact in self.contacts() {
            let a = block(contact.a);
            let b = block(contact.b);
            if a == b {
                continue;
            }
            coarse
                .entry((a, b, contact.axis))
                .and_modify(|existing| {
                    existing.transmission = existing.transmission.min(contact.transmission);
                    existing.boundary |= contact.boundary;
                    existing.provenance = existing.provenance.join(contact.provenance);
                })
                .or_insert(HolonContact {
                    a,
                    b,
                    axis: contact.axis,
                    transmission: contact.transmission,
                    boundary: contact.boundary,
                    provenance: contact.provenance,
                });
        }
        coarse.into_values().collect()
    }

    /// A local edit at a legal cell. An edit may weaken evidence (a region
    /// becomes stale/inferred) but may not upgrade it: observed never upgrades.
    pub fn edit(&mut self, cell: [i32; 3], region: HolonRegion) -> Result<usize, String> {
        if let Some(existing) = self.regions.get(&cell)
            && region.provenance.rank() < existing.provenance.rank()
        {
            return Err(format!(
                "local edit at {cell:?} upgrades {} to {}",
                existing.provenance.label(),
                region.provenance.label()
            ));
        }
        self.insert(cell, region)
    }

    pub fn get(&self, cell: [i32; 3]) -> Option<&HolonRegion> {
        self.regions.get(&cell)
    }

    pub fn len(&self) -> usize {
        self.regions.len()
    }

    pub fn is_empty(&self) -> bool {
        self.regions.is_empty()
    }

    pub fn cells(&self) -> impl Iterator<Item = &[i32; 3]> {
        self.regions.keys()
    }

    /// A region leaving the active set keeps its state; only the residency label
    /// changes. The provenance is untouched.
    pub fn evict(&mut self, cell: [i32; 3]) {
        if self.regions.contains_key(&cell) {
            self.residency.insert(cell, HolonResidency::Stale);
        }
    }

    pub fn activate(&mut self, cell: [i32; 3]) {
        if self.regions.contains_key(&cell) {
            self.residency.insert(cell, HolonResidency::Active);
        }
    }

    pub fn residency(&self, cell: [i32; 3]) -> Option<HolonResidency> {
        self.residency.get(&cell).copied()
    }

    pub fn is_stale(&self, cell: [i32; 3]) -> bool {
        self.residency.get(&cell) == Some(&HolonResidency::Stale)
    }

    /// Advance the one clock. Every stratum reads this same time; no stratum
    /// owns a private timer.
    pub fn advance(&mut self, dt: f32) {
        if dt.is_finite() && dt > 0.0 {
            self.time += dt;
            self.clock = self.clock.wrapping_add(1);
        }
    }

    /// Pack the sparse store for the renderer. The layout is deterministic by
    /// cell: cells, 64-byte headers, then the 32-byte plane side table.
    pub fn pack(&self) -> HolonPack {
        let dims = [
            self.support.dims[0] as u32,
            self.support.dims[1] as u32,
            self.support.dims[2] as u32,
        ];
        let mut pack = HolonPack {
            cells: Vec::with_capacity(self.regions.len() * HOLON_CELL_BYTES),
            headers: Vec::with_capacity(self.regions.len() * HOLON_HEADER_BYTES),
            planes: Vec::new(),
            index: vec![0u32; self.support.dims[0] * self.support.dims[1] * self.support.dims[2]],
            dims,
            support_origin: self.support.origin,
            support_cell: self.support.cell,
            region_count: self.regions.len() as u32,
            plane_count: 0,
        };
        let mut region_index = 0u32;
        for (cell, region) in &self.regions {
            let linear = (cell[2] as usize * self.support.dims[1] + cell[1] as usize)
                * self.support.dims[0]
                + cell[0] as usize;
            pack.index[linear] = region_index + 1;
            region_index += 1;
            let plane_offset = (pack.planes.len() / HOLON_PLANE_BYTES) as u32;
            let dominant = region
                .planes()
                .first()
                .map(|plane| plane.plane)
                .unwrap_or([0.0; 4]);
            let residency = self
                .residency
                .get(cell)
                .copied()
                .unwrap_or(HolonResidency::Active);

            for value in cell.iter().copied().chain([0]) {
                pack.cells.extend_from_slice(&value.to_le_bytes());
            }
            for value in dominant {
                pack.headers.extend_from_slice(&value.to_le_bytes());
            }
            for value in region.distinction {
                pack.headers.extend_from_slice(&value.to_le_bytes());
            }
            for value in [
                u32::from(region.plane_count),
                region.material,
                provenance_code(region.provenance),
                region.memory_slot,
                region.leaf,
                plane_offset,
                match residency {
                    HolonResidency::Active => 0,
                    HolonResidency::Stale => 1,
                },
                u32::from(region.producer.code() & 0x07)
                    | (region.generation.min(0x1fff_ffff) << 3),
            ] {
                pack.headers.extend_from_slice(&value.to_le_bytes());
            }
            for plane in region.planes() {
                for value in plane.plane {
                    pack.planes.extend_from_slice(&value.to_le_bytes());
                }
                pack.planes.extend_from_slice(&plane.aperture.to_le_bytes());
                pack.planes
                    .extend_from_slice(&plane.transmission.to_le_bytes());
                pack.planes.extend_from_slice(&[0u8; 8]);
                pack.plane_count += 1;
            }
        }
        pack
    }
}

impl HolonPack {
    /// Project every boundary region into a coarse support grid. The grid is
    /// the complex at another resolution, not a second structure: a region's
    /// distinction blocks the GI cells its fine cell overlaps. A transmissive
    /// boundary writes the aperture fraction instead of a hard wall.
    ///
    /// `support`: 1 free, 0 closed boundary, 2 transmissive boundary.
    /// `aperture`: 1 free, 0 wall, `(0, 1)` partial transmission.
    /// Returns the number of cells touched, for evidence.
    pub fn project_support(
        &self,
        dims: [usize; 3],
        room_min: [f32; 3],
        room_max: [f32; 3],
        support: &mut [u8],
        aperture: &mut [f32],
    ) -> Result<usize, String> {
        self.project_support_filtered(dims, room_min, room_max, support, aperture, true)
    }

    /// Project the support of the inferred continuation, skipping observed-
    /// evidence boundaries. A strongly planar sheet capture's observed leaf
    /// is a single planar projection withheld from the carrier as soon as the
    /// walker moves; its regions remain evidence, never collision walls in the
    /// inferred world.
    pub fn project_support_inferred(
        &self,
        dims: [usize; 3],
        room_min: [f32; 3],
        room_max: [f32; 3],
        support: &mut [u8],
        aperture: &mut [f32],
    ) -> Result<usize, String> {
        self.project_support_filtered(dims, room_min, room_max, support, aperture, false)
    }

    fn project_support_filtered(
        &self,
        dims: [usize; 3],
        room_min: [f32; 3],
        room_max: [f32; 3],
        support: &mut [u8],
        aperture: &mut [f32],
        include_observed: bool,
    ) -> Result<usize, String> {
        let cells = dims[0] * dims[1] * dims[2];
        if dims.contains(&0) || support.len() != cells || aperture.len() != cells {
            return Err("holon support projection grid is invalid".into());
        }
        if (0..3).any(|axis| !(room_max[axis] > room_min[axis])) {
            return Err("holon support projection bounds are invalid".into());
        }
        let regions = self.region_count as usize;
        if self.cells.len() < regions * HOLON_CELL_BYTES
            || self.headers.len() < regions * HOLON_HEADER_BYTES
        {
            return Err("holon pack tables are shorter than the region count".into());
        }
        let u32_at = |bytes: &[u8], offset: usize| -> u32 {
            u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap())
        };
        let f32_at = |bytes: &[u8], offset: usize| -> f32 {
            f32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap())
        };
        let grid = [
            (room_max[0] - room_min[0]) / dims[0] as f32,
            (room_max[1] - room_min[1]) / dims[1] as f32,
            (room_max[2] - room_min[2]) / dims[2] as f32,
        ];
        let fine = self.support_cell.max(1.0e-4);
        let observed_code = provenance_code(Origin::Observed);
        let mirrored_code = provenance_code(Origin::Mirrored);
        let mut touched = 0usize;
        for region in 0..regions {
            let header = region * HOLON_HEADER_BYTES;
            let plane_count = u32_at(&self.headers, header + 32) as usize;
            if plane_count == 0 {
                continue;
            }
            if !include_observed {
                let provenance = u32_at(&self.headers, header + 40);
                if provenance == observed_code || provenance == mirrored_code {
                    continue;
                }
            }
            let plane_offset = u32_at(&self.headers, header + 52) as usize;
            if self.planes.len() < (plane_offset + plane_count) * HOLON_PLANE_BYTES {
                return Err("holon pack plane table is short".into());
            }
            // The strongest attenuation in the 2-4 plane set is the projection.
            let mut transmission = 1.0f32;
            for plane in 0..plane_count {
                let offset = (plane_offset + plane) * HOLON_PLANE_BYTES;
                transmission = transmission.min(f32_at(&self.planes, offset + 20));
            }
            if transmission >= 1.0 - 1.0e-6 {
                continue;
            }
            let cell = region * HOLON_CELL_BYTES;
            let mut low = [0usize; 3];
            let mut high = [0usize; 3];
            let mut inside = true;
            for axis in 0..3 {
                let index = i32::from_le_bytes(
                    self.cells[cell + axis * 4..cell + axis * 4 + 4]
                        .try_into()
                        .unwrap(),
                ) as f32;
                let min = self.support_origin[axis] + index * fine;
                let max = min + fine;
                let lo = ((min - room_min[axis]) / grid[axis]).floor();
                let hi = (((max - room_min[axis]) / grid[axis]).ceil() - 1.0).floor();
                let lo = lo.max(0.0);
                let hi = hi.min(dims[axis] as f32 - 1.0);
                if hi < lo {
                    inside = false;
                    break;
                }
                low[axis] = lo as usize;
                high[axis] = hi as usize;
            }
            if !inside {
                continue;
            }
            for z in low[2]..=high[2] {
                for y in low[1]..=high[1] {
                    for x in low[0]..=high[0] {
                        let index = (z * dims[1] + y) * dims[0] + x;
                        if transmission <= 1.0e-4 {
                            if support[index] != 0 {
                                touched += 1;
                            }
                            support[index] = 0;
                            aperture[index] = 0.0;
                        } else if support[index] != 0 {
                            if support[index] == 1 {
                                touched += 1;
                            }
                            support[index] = 2;
                            aperture[index] = aperture[index].min(transmission);
                        }
                    }
                }
            }
        }
        Ok(touched)
    }

    /// Sub-cell aperture projection of the same fine complex. Each packed
    /// region stamps its transmission into the sub-cell grid its world cell
    /// overlaps; the coarse support and aperture are then derived as the
    /// average of their sub-cells. This is one projection at finer sampling,
    /// not a third occupancy authority.
    pub fn project_support_sub(
        &self,
        dims: [usize; 3],
        room_min: [f32; 3],
        room_max: [f32; 3],
        sub: usize,
        support: &mut [u8],
        aperture: &mut [f32],
        aperture_sub: &mut [f32],
    ) -> Result<usize, String> {
        if dims.contains(&0) || sub == 0 {
            return Err("holon support projection grid is invalid".into());
        }
        let cells = dims[0] * dims[1] * dims[2];
        let sub_dims = [dims[0] * sub, dims[1] * sub, dims[2] * sub];
        let sub_cells = sub_dims[0] * sub_dims[1] * sub_dims[2];
        if support.len() != cells
            || aperture.len() != cells
            || aperture_sub.len() != sub_cells
        {
            return Err("holon support projection grid is invalid".into());
        }
        if (0..3).any(|axis| !(room_max[axis] > room_min[axis])) {
            return Err("holon support projection bounds are invalid".into());
        }
        let regions = self.region_count as usize;
        if self.cells.len() < regions * HOLON_CELL_BYTES
            || self.headers.len() < regions * HOLON_HEADER_BYTES
        {
            return Err("holon pack tables are shorter than the region count".into());
        }
        let u32_at = |bytes: &[u8], offset: usize| -> u32 {
            u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap())
        };
        let f32_at = |bytes: &[u8], offset: usize| -> f32 {
            f32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap())
        };
        // Seed the fine grid from the current coarse authority so an overlay
        // never opens what the base support closed.
        for z in 0..dims[2] {
            for y in 0..dims[1] {
                for x in 0..dims[0] {
                    let index = (z * dims[1] + y) * dims[0] + x;
                    let value = if support[index] == 0 {
                        0.0
                    } else {
                        aperture[index].clamp(0.0, 1.0)
                    };
                    for sz in 0..sub {
                        for sy in 0..sub {
                            for sx in 0..sub {
                                let fx = x * sub + sx;
                                let fy = y * sub + sy;
                                let fz = z * sub + sz;
                                aperture_sub[(fz * sub_dims[1] + fy) * sub_dims[0] + fx] = value;
                            }
                        }
                    }
                }
            }
        }
        let sub_grid = [
            (room_max[0] - room_min[0]) / sub_dims[0] as f32,
            (room_max[1] - room_min[1]) / sub_dims[1] as f32,
            (room_max[2] - room_min[2]) / sub_dims[2] as f32,
        ];
        let fine = self.support_cell.max(1.0e-4);
        let mut touched = 0usize;
        for region in 0..regions {
            let header = region * HOLON_HEADER_BYTES;
            let plane_count = u32_at(&self.headers, header + 32) as usize;
            if plane_count == 0 {
                continue;
            }
            let plane_offset = u32_at(&self.headers, header + 52) as usize;
            if self.planes.len() < (plane_offset + plane_count) * HOLON_PLANE_BYTES {
                return Err("holon pack plane table is short".into());
            }
            let mut transmission = 1.0f32;
            for plane in 0..plane_count {
                let offset = (plane_offset + plane) * HOLON_PLANE_BYTES;
                transmission = transmission.min(f32_at(&self.planes, offset + 20));
            }
            if transmission >= 1.0 - 1.0e-6 {
                continue;
            }
            let cell = region * HOLON_CELL_BYTES;
            let mut low = [0usize; 3];
            let mut high = [0usize; 3];
            let mut inside = true;
            for axis in 0..3 {
                let index = i32::from_le_bytes(
                    self.cells[cell + axis * 4..cell + axis * 4 + 4]
                        .try_into()
                        .unwrap(),
                ) as f32;
                let min = self.support_origin[axis] + index * fine;
                let max = min + fine;
                if max <= room_min[axis] || min >= room_max[axis] {
                    inside = false;
                    break;
                }
                // Sample the sub-cells whose centres lie inside the region's
                // world cell; the fallback keeps a sub-cell-thin region present.
                let mut lo = ((min - room_min[axis]) / sub_grid[axis] - 0.5).ceil();
                let mut hi = ((max - room_min[axis]) / sub_grid[axis] - 0.5).floor();
                if hi < lo {
                    let middle = 0.5 * (min + max);
                    lo = ((middle - room_min[axis]) / sub_grid[axis]).floor();
                    hi = lo;
                }
                lo = lo.max(0.0);
                hi = hi.min(sub_dims[axis] as f32 - 1.0);
                if hi < lo {
                    inside = false;
                    break;
                }
                low[axis] = lo as usize;
                high[axis] = hi as usize;
            }
            if !inside {
                continue;
            }
            for fz in low[2]..=high[2] {
                for fy in low[1]..=high[1] {
                    for fx in low[0]..=high[0] {
                        let index = (fz * sub_dims[1] + fy) * sub_dims[0] + fx;
                        if transmission <= 1.0e-4 {
                            aperture_sub[index] = 0.0;
                        } else if aperture_sub[index] > 0.0 {
                            aperture_sub[index] = aperture_sub[index].min(transmission);
                        }
                    }
                }
            }
        }
        // Coarse support and aperture are derived from the fine grid: a cell
        // with mixed blocked/free sub-cells is an aperture of the open fraction.
        let per_cell = sub * sub * sub;
        for z in 0..dims[2] {
            for y in 0..dims[1] {
                for x in 0..dims[0] {
                    let index = (z * dims[1] + y) * dims[0] + x;
                    let mut sum = 0.0f32;
                    for sz in 0..sub {
                        for sy in 0..sub {
                            for sx in 0..sub {
                                let fx = x * sub + sx;
                                let fy = y * sub + sy;
                                let fz = z * sub + sz;
                                sum += aperture_sub
                                    [(fz * sub_dims[1] + fy) * sub_dims[0] + fx];
                            }
                        }
                    }
                    let average = (sum / per_cell as f32).clamp(0.0, 1.0);
                    // A fully blocked sub-cell layer perpendicular to any axis
                    // is a separating wall sheet, not an open cell with average
                    // transmission: keep the coarse cell closed like the wall
                    // strata it projects. A hole in the sheet leaves the layer
                    // incomplete, so the cell becomes a sub-cell aperture.
                    let mut barrier = false;
                    if average > 1.0e-6 && average < 1.0 - 1.0e-6 {
                        for axis in 0..3 {
                            for slab in 0..sub {
                                let mut plane_blocked = true;
                                'slab: for b in 0..sub {
                                    for a in 0..sub {
                                        let mut coord = [x * sub, y * sub, z * sub];
                                        let other = match axis {
                                            0 => (1usize, 2usize),
                                            1 => (0usize, 2usize),
                                            _ => (0usize, 1usize),
                                        };
                                        coord[axis] += slab;
                                        coord[other.0] += a;
                                        coord[other.1] += b;
                                        let value = aperture_sub
                                            [(coord[2] * sub_dims[1] + coord[1])
                                                * sub_dims[0]
                                                + coord[0]];
                                        if value > 1.0e-4 {
                                            plane_blocked = false;
                                            break 'slab;
                                        }
                                    }
                                }
                                if plane_blocked {
                                    barrier = true;
                                    break;
                                }
                            }
                            if barrier {
                                break;
                            }
                        }
                    }
                    let value = if average <= 1.0e-6 || barrier {
                        0u8
                    } else if average >= 1.0 - 1.0e-6 {
                        1u8
                    } else {
                        2u8
                    };
                    let average = if value == 0 { 0.0 } else { average };
                    if support[index] == 1 && value != 1 {
                        touched += 1;
                    }
                    support[index] = value;
                    aperture[index] = average;
                }
            }
        }
        Ok(touched)
    }

    /// Serialize the pack for a bundle section. One header, then the four
    /// tables; the format is transport, not a second structure.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(
            64 + self.cells.len() + self.headers.len() + self.planes.len() + self.index.len() * 4,
        );
        out.extend_from_slice(b"HOLN");
        out.extend_from_slice(&1u32.to_le_bytes());
        for value in self.dims {
            out.extend_from_slice(&value.to_le_bytes());
        }
        for value in self.support_origin {
            out.extend_from_slice(&value.to_le_bytes());
        }
        out.extend_from_slice(&self.support_cell.to_le_bytes());
        out.extend_from_slice(&self.region_count.to_le_bytes());
        out.extend_from_slice(&self.plane_count.to_le_bytes());
        for len in [
            self.cells.len(),
            self.headers.len(),
            self.planes.len(),
            self.index.len(),
        ] {
            out.extend_from_slice(&(len as u32).to_le_bytes());
        }
        // 60 bytes used; four reserved keep the header one aligned cache line.
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&self.cells);
        out.extend_from_slice(&self.headers);
        out.extend_from_slice(&self.planes);
        for value in &self.index {
            out.extend_from_slice(&value.to_le_bytes());
        }
        out
    }

    /// Read a pack written by [`HolonPack::to_bytes`]. Rejects truncation and
    /// any table whose length disagrees with the region/dimension counts.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() < 64 || &bytes[0..4] != b"HOLN" {
            return Err("holon pack: missing HOLN header".into());
        }
        let at = |offset: usize| -> u32 {
            u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap())
        };
        let version = at(4);
        if version != 1 {
            return Err(format!("holon pack: unsupported version {version}"));
        }
        let dims = [at(8), at(12), at(16)];
        if dims.contains(&0) {
            return Err("holon pack: zero dimension".into());
        }
        let support_origin = [
            f32::from_le_bytes(bytes[20..24].try_into().unwrap()),
            f32::from_le_bytes(bytes[24..28].try_into().unwrap()),
            f32::from_le_bytes(bytes[28..32].try_into().unwrap()),
        ];
        let support_cell = f32::from_le_bytes(bytes[32..36].try_into().unwrap());
        let region_count = at(36);
        let plane_count = at(40);
        let cells_len = at(44) as usize;
        let headers_len = at(48) as usize;
        let planes_len = at(52) as usize;
        let index_len = at(56) as usize;
        let expected_cells = region_count as usize * HOLON_CELL_BYTES;
        let expected_headers = region_count as usize * HOLON_HEADER_BYTES;
        let expected_planes = plane_count as usize * HOLON_PLANE_BYTES;
        let expected_index = dims[0] as usize * dims[1] as usize * dims[2] as usize;
        if cells_len != expected_cells
            || headers_len != expected_headers
            || planes_len != expected_planes
            || index_len != expected_index
        {
            return Err("holon pack: table lengths disagree with counts".into());
        }
        let total = 64 + cells_len + headers_len + planes_len + index_len * 4;
        if bytes.len() < total {
            return Err("holon pack: truncated tables".into());
        }
        let cells = bytes[64..64 + cells_len].to_vec();
        let mut offset = 64 + cells_len;
        let headers = bytes[offset..offset + headers_len].to_vec();
        offset += headers_len;
        let planes = bytes[offset..offset + planes_len].to_vec();
        offset += planes_len;
        let mut index = Vec::with_capacity(index_len);
        for i in 0..index_len {
            let start = offset + i * 4;
            index.push(u32::from_le_bytes(
                bytes[start..start + 4].try_into().unwrap(),
            ));
        }
        Ok(Self {
            cells,
            headers,
            planes,
            index,
            dims,
            support_origin,
            support_cell,
            region_count,
            plane_count,
        })
    }
}

/// The conservative provenance join for a parent aggregate: an observed child
/// keeps the parent observed; eviction is residency, not provenance.
fn provenance_rank(origin: Origin) -> u8 {
    match origin {
        Origin::Observed => 9,
        Origin::Mirrored => 8,
        Origin::Inferred => 7,
        Origin::Hypothesized => 6,
        Origin::Relit => 5,
        Origin::Hybrid => 4,
        Origin::Imported => 3,
        Origin::NewInstance => 2,
        Origin::Unsupported => 1,
        Origin::Unknown => 0,
    }
}

fn join_origin(a: Origin, b: Origin) -> Origin {
    if provenance_rank(a) >= provenance_rank(b) {
        a
    } else {
        b
    }
}

/// One dirty-brick parent level: a 2x2x2 aggregate of child regions. The plane
/// set is the union of the children's distinct planes (bounded at four); the
/// provenance is the conservative join; the material/leaf/memory come from the
/// most opaque child.
#[derive(Clone, Debug, Default)]
pub struct HolonMip {
    pub level: u32,
    pub regions: BTreeMap<[i32; 3], HolonRegion>,
}

impl HolonMip {
    pub fn len(&self) -> usize {
        self.regions.len()
    }

    pub fn is_empty(&self) -> bool {
        self.regions.is_empty()
    }

    pub fn get(&self, cell: [i32; 3]) -> Option<&HolonRegion> {
        self.regions.get(&cell)
    }

    pub fn regions(&self) -> impl Iterator<Item = (&[i32; 3], &HolonRegion)> {
        self.regions.iter()
    }
}

impl HolonComplex {
    /// One bottom-up parent pass. Every 2x2x2 child block becomes one parent
    /// region. The pass is idempotent: rebuilding from the same children yields
    /// the same parents.
    pub fn build_mip(&self) -> HolonMip {
        // A dense parent index, not a map of vectors: the support dimensions are
        // known, and the 2x2x2 grouping is an integer division. The output stays
        // cell-keyed (sparse) for the caller.
        let pdims = [
            self.support.dims[0].div_ceil(2),
            self.support.dims[1].div_ceil(2),
            self.support.dims[2].div_ceil(2),
        ];
        let mut groups: Vec<Vec<&HolonRegion>> = (0..pdims[0] * pdims[1] * pdims[2])
            .map(|_| Vec::new())
            .collect();
        for (cell, region) in &self.regions {
            let px = cell[0].max(0) as usize / 2;
            let py = cell[1].max(0) as usize / 2;
            let pz = cell[2].max(0) as usize / 2;
            groups[(pz * pdims[1] + py) * pdims[0] + px].push(region);
        }
        let mut mip = HolonMip {
            level: 1,
            regions: BTreeMap::new(),
        };
        for (index, children) in groups.iter().enumerate() {
            if children.is_empty() {
                continue;
            }
            let px = index % pdims[0];
            let py = (index / pdims[0]) % pdims[1];
            let pz = index / (pdims[0] * pdims[1]);
            let cell = [(px * 2) as i32, (py * 2) as i32, (pz * 2) as i32];
            let mut planes: Vec<HolonPlane> = Vec::with_capacity(MAX_HOLON_PLANES);
            for child in children {
                for plane in child.planes() {
                    let normal = plane.normal();
                    let duplicate = planes.iter().any(|kept| {
                        let other = kept.normal();
                        normal[0] * other[0] + normal[1] * other[1] + normal[2] * other[2] > 0.999
                    });
                    if !duplicate && planes.len() < MAX_HOLON_PLANES {
                        planes.push(*plane);
                    }
                }
            }
            let representative = children
                .iter()
                .max_by(|a, b| {
                    let a_opacity = a
                        .planes()
                        .iter()
                        .map(|plane| plane.aperture * (1.0 - plane.transmission))
                        .fold(0.0f32, f32::max);
                    let b_opacity = b
                        .planes()
                        .iter()
                        .map(|plane| plane.aperture * (1.0 - plane.transmission))
                        .fold(0.0f32, f32::max);
                    a_opacity.total_cmp(&b_opacity)
                })
                .map(|region| **region)
                .unwrap_or_else(|| HolonRegion::free_space(0, Origin::Unknown));
            let provenance = children
                .iter()
                .map(|child| child.provenance)
                .fold(Origin::Unknown, join_origin);
            let mut region = HolonRegion::from_planes(&planes, representative.material, provenance)
                .unwrap_or_else(|_| HolonRegion::free_space(representative.material, provenance));
            region.producer = representative.producer;
            region.generation = representative.generation;
            region.distinction = [
                representative.distinction[0].max(
                    children
                        .iter()
                        .map(|child| child.distinction[0])
                        .fold(0.0f32, f32::max),
                ),
                representative.distinction[1],
                representative.distinction[2],
                planes
                    .iter()
                    .map(|plane| plane.aperture)
                    .fold(0.0f32, f32::max),
            ];
            region.memory_slot = representative.memory_slot;
            region.leaf = representative.leaf;
            mip.regions.insert(cell, region);
        }
        mip
    }
}

/// The one generative pair as a contract: transport (conservation) and form
/// (eikonal/degree-0) over the same complex. The numerical kernel is the
/// stratum's own — one pair, many effective laws.
pub trait Stratum {
    fn transport(&mut self, dt: f32, complex: &mut HolonComplex);
    fn form(&self) -> [f32; 4];
    fn provenance(&self) -> Origin;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn support() -> HolonSupport {
        HolonSupport::new([8, 8, 8], [0.0; 3], 0.25).expect("support")
    }

    fn wall(normal: [f32; 3], transmission: f32) -> HolonPlane {
        HolonPlane::new(normal, 0.0, 1.0, transmission).expect("plane")
    }

    #[test]
    fn an_opaque_thin_wall_blocks_both_sides() {
        let region = HolonRegion::from_planes(&[wall([0.0, 0.0, 1.0], 0.0)], 0, Origin::Observed)
            .expect("region");
        assert_eq!(region.plane_count, 1);
        assert_eq!(region.transmission_along([0.0, 0.0, 1.0]), 0.0);
        assert_eq!(region.transmission_along([0.0, 0.0, -1.0]), 0.0);
        // A direction parallel to the wall does not cross it.
        assert_eq!(region.transmission_along([1.0, 0.0, 0.0]), 1.0);
    }

    #[test]
    fn a_corner_keeps_two_orthogonal_planes() {
        let region = HolonRegion::from_planes(
            &[wall([1.0, 0.0, 0.0], 0.0), wall([0.0, 0.0, 1.0], 0.0)],
            0,
            Origin::Observed,
        )
        .expect("region");
        assert_eq!(region.plane_count, 2);
        let planes = region.planes();
        let dot = planes[0].normal()[0] * planes[1].normal()[0]
            + planes[0].normal()[1] * planes[1].normal()[1]
            + planes[0].normal()[2] * planes[1].normal()[2];
        assert!(dot.abs() < 1.0e-6, "corner planes are not independent");
        assert_eq!(region.transmission_along([1.0, 0.0, 1.0]), 0.0);
    }

    #[test]
    fn the_plane_set_is_bounded_and_not_silently_truncated() {
        let planes = [
            wall([1.0, 0.0, 0.0], 0.0),
            wall([0.0, 1.0, 0.0], 0.0),
            wall([0.0, 0.0, 1.0], 0.0),
            wall([1.0, 1.0, 0.0], 0.0),
            wall([1.0, 0.0, 1.0], 0.0),
        ];
        let error = HolonRegion::from_planes(&planes, 0, Origin::Observed).unwrap_err();
        assert!(error.contains("bound"), "{error}");
    }

    #[test]
    fn a_two_dimensional_world_is_the_z_section() {
        let support = HolonSupport::new([16, 16, 1], [0.0; 3], 0.25).expect("support");
        assert!(support.is_2d());
        let complex = HolonComplex::new(support);
        assert_eq!(complex.support.dims[2], 1);
    }

    #[test]
    fn the_complex_is_sparse_and_cell_keyed() {
        let mut complex = HolonComplex::new(support());
        let region = HolonRegion::free_space(3, Origin::Observed);
        assert_eq!(complex.insert([1, 2, 3], region).expect("insert"), 1);
        assert_eq!(complex.insert([4, 5, 6], region).expect("insert"), 2);
        assert_eq!(complex.len(), 2);
        assert_eq!(complex.get([1, 2, 3]).map(|r| r.material), Some(3));
        assert!(complex.get([0, 0, 0]).is_none());
    }

    #[test]
    fn eviction_marks_stale_without_changing_provenance() {
        let mut complex = HolonComplex::new(support());
        complex
            .insert([2, 2, 2], HolonRegion::free_space(0, Origin::Observed))
            .expect("insert");
        complex.evict([2, 2, 2]);
        assert!(complex.is_stale([2, 2, 2]));
        assert_eq!(
            complex.get([2, 2, 2]).map(|region| region.provenance),
            Some(Origin::Observed),
            "eviction must not upgrade or downgrade observed provenance"
        );
        complex.activate([2, 2, 2]);
        assert!(!complex.is_stale([2, 2, 2]));
    }

    #[test]
    fn a_two_dimensional_complex_rejects_z() {
        let support = HolonSupport::new([8, 8, 1], [0.0; 3], 0.25).expect("support");
        let mut complex = HolonComplex::new(support);
        let region = HolonRegion::free_space(0, Origin::Observed);
        assert!(complex.insert([0, 0, 0], region).is_ok());
        assert!(complex.insert([0, 0, 1], region).is_err());
    }

    #[test]
    fn a_packed_wall_projects_into_the_coarse_support() {
        let support = HolonSupport::new([8, 8, 8], [0.0; 3], 0.5).expect("support");
        let mut complex = HolonComplex::new(support);
        let opaque = HolonPlane::new([0.0, 1.0, 0.0], 0.0, 1.0, 0.0).expect("opaque");
        let region = HolonRegion::from_planes(&[opaque], 0, Origin::Observed).expect("region");
        for x in 0..8 {
            for z in 0..8 {
                complex.insert([x, 3, z], region).expect("insert");
            }
        }
        let pack = complex.pack();
        let dims = [8, 8, 8];
        let mut cells = vec![1u8; 512];
        let mut aperture = vec![1.0f32; 512];
        let touched = pack
            .project_support(dims, [0.0; 3], [4.0; 3], &mut cells, &mut aperture)
            .expect("project");
        assert_eq!(touched, 64, "one GI layer of 8x8 cells");
        for x in 0..8 {
            for z in 0..8 {
                let index = (z * 8 + 3) * 8 + x;
                assert_eq!(cells[index], 0, "wall layer {x},{z}");
                assert_eq!(aperture[index], 0.0);
            }
        }
        assert_eq!(cells[0], 1, "open cell");
        assert_eq!(aperture[0], 1.0);

        // A transmissive boundary writes its fraction, not a wall.
        let glass = HolonPlane::new([0.0, 1.0, 0.0], 0.0, 1.0, 0.4).expect("glass");
        let glass_region = HolonRegion::from_planes(&[glass], 0, Origin::Observed).expect("region");
        complex.insert([0, 5, 0], glass_region).expect("insert");
        let pack = complex.pack();
        let mut cells = vec![1u8; 512];
        let mut aperture = vec![1.0f32; 512];
        pack.project_support(dims, [0.0; 3], [4.0; 3], &mut cells, &mut aperture)
            .expect("project");
        let index = (0 * 8 + 5) * 8 + 0;
        assert_eq!(cells[index], 2);
        assert!((aperture[index] - 0.4).abs() < 1.0e-6);
    }

    #[test]
    fn inferred_projection_skips_observed_boundaries() {
        let support = HolonSupport::new([4, 4, 4], [0.0; 3], 0.5).expect("support");
        let mut complex = HolonComplex::new(support);
        let opaque = HolonPlane::new([1.0, 0.0, 0.0], 0.0, 1.0, 0.0).expect("opaque");
        let observed = HolonRegion::from_planes(&[opaque], 0, Origin::Observed).expect("observed");
        let inferred = HolonRegion::from_planes(&[opaque], 0, Origin::Inferred).expect("inferred");
        complex.insert([1, 1, 1], observed).expect("insert observed");
        complex.insert([2, 2, 2], inferred).expect("insert inferred");
        let pack = complex.pack();
        let dims = [4, 4, 4];
        let observed_cell = (1 * 4 + 1) * 4 + 1;
        let inferred_cell = (2 * 4 + 2) * 4 + 2;
        let mut all = vec![1u8; 64];
        let mut all_aperture = vec![1.0f32; 64];
        pack.project_support(dims, [0.0; 3], [2.0; 3], &mut all, &mut all_aperture)
            .expect("project all");
        assert_eq!(all[observed_cell], 0);
        assert_eq!(all[inferred_cell], 0);
        let mut inferred_only = vec![1u8; 64];
        let mut inferred_aperture = vec![1.0f32; 64];
        pack.project_support_inferred(
            dims,
            [0.0; 3],
            [2.0; 3],
            &mut inferred_only,
            &mut inferred_aperture,
        )
        .expect("project inferred");
        assert_eq!(
            inferred_only[observed_cell], 1,
            "observed boundary is evidence, not an inferred collision wall"
        );
        assert_eq!(inferred_only[inferred_cell], 0);
    }

    #[test]
    fn subcell_projection_keeps_a_hole_inside_a_coarse_cell() {
        let support = HolonSupport::new([8, 8, 8], [0.0; 3], 0.5).expect("support");
        let mut complex = HolonComplex::new(support);
        let opaque = HolonPlane::new([0.0, 1.0, 0.0], 0.0, 1.0, 0.0).expect("opaque");
        let region = HolonRegion::from_planes(&[opaque], 0, Origin::Observed).expect("region");
        complex.insert([0, 0, 0], region).expect("insert");
        let pack = complex.pack();
        let dims = [2, 2, 2];
        let sub = 4usize;
        let mut cells = vec![1u8; 8];
        let mut aperture = vec![1.0f32; 8];
        let mut fine = vec![1.0f32; 8 * sub * sub * sub];
        pack.project_support_sub(
            dims,
            [0.0; 3],
            [4.0; 3],
            sub,
            &mut cells,
            &mut aperture,
            &mut fine,
        )
        .expect("project");
        // The coarse cell contains one blocked 0.5m sub-cell and 63 free
        // sub-cells: the derived coarse record is a partial aperture, not a wall.
        assert_eq!(cells[0], 2);
        assert!((aperture[0] - 63.0 / 64.0).abs() < 1.0e-5);
        assert_eq!(fine[0], 0.0);
        assert_eq!(fine[1], 1.0, "adjacent sub-cell stays free");
        assert_eq!(cells[1], 1, "untouched coarse cell stays free");
    }

    #[test]
    fn a_pack_round_trips_through_the_bundle_bytes() {
        let support = HolonSupport::new([8, 8, 8], [0.0; 3], 0.5).expect("support");
        let mut complex = HolonComplex::new(support);
        let plane = HolonPlane::new([0.0, 1.0, 0.0], 0.0, 1.0, 0.0).expect("plane");
        let region = HolonRegion::from_planes(&[plane], 3, Origin::Inferred).expect("region");
        complex.insert([1, 2, 3], region).expect("insert");
        let pack = complex.pack();
        let bytes = pack.to_bytes();
        let read = HolonPack::from_bytes(&bytes).expect("round trip");
        assert_eq!(read.dims, pack.dims);
        assert_eq!(read.support_origin, pack.support_origin);
        assert_eq!(read.support_cell, pack.support_cell);
        assert_eq!(read.region_count, pack.region_count);
        assert_eq!(read.plane_count, pack.plane_count);
        assert_eq!(read.cells, pack.cells);
        assert_eq!(read.headers, pack.headers);
        assert_eq!(read.planes, pack.planes);
        assert_eq!(read.index, pack.index);
        assert!(HolonPack::from_bytes(&bytes[..bytes.len() - 1]).is_err());
    }

    #[test]
    fn the_pack_is_cell_addressed_with_a_plane_side_table() {
        let mut complex = HolonComplex::new(support());
        complex
            .insert(
                [1, 1, 1],
                HolonRegion::from_planes(&[wall([0.0, 0.0, 1.0], 0.0)], 1, Origin::Observed)
                    .expect("wall"),
            )
            .expect("insert wall");
        complex
            .insert(
                [2, 2, 2],
                HolonRegion::from_planes(
                    &[wall([1.0, 0.0, 0.0], 0.0), wall([0.0, 0.0, 1.0], 0.0)],
                    2,
                    Origin::Inferred,
                )
                .expect("corner"),
            )
            .expect("insert corner");
        complex.evict([2, 2, 2]);
        let pack = complex.pack();
        assert_eq!(pack.region_count, 2);
        assert_eq!(pack.plane_count, 3);
        assert_eq!(pack.dims, [8, 8, 8]);
        assert_eq!(pack.index.len(), 8 * 8 * 8);
        let cell_index = (1 * 8 + 1) * 8 + 1;
        assert_eq!(pack.index[cell_index], 1, "first header index");
        let corner_index = (2 * 8 + 2) * 8 + 2;
        assert_eq!(pack.index[corner_index], 2, "second header index");
        assert_eq!(pack.index[0], 0, "empty cell");
        assert_eq!(pack.cells.len(), 2 * HOLON_CELL_BYTES);
        assert_eq!(pack.headers.len(), 2 * HOLON_HEADER_BYTES);
        assert_eq!(pack.planes.len(), 3 * HOLON_PLANE_BYTES);
        let first = &pack.headers[..HOLON_HEADER_BYTES];
        let plane_count = u32::from_le_bytes(first[32..36].try_into().expect("plane count"));
        let provenance = u32::from_le_bytes(first[40..44].try_into().expect("provenance"));
        assert_eq!(plane_count, 1);
        assert_eq!(provenance, 0, "Observed code");
        let second = &pack.headers[HOLON_HEADER_BYTES..];
        let stale = u32::from_le_bytes(second[56..60].try_into().expect("stale"));
        assert_eq!(stale, 1, "evicted region packs as stale");
    }

    #[test]
    fn a_parent_mip_unions_the_plane_set_and_joins_provenance() {
        let mut complex = HolonComplex::new(support());
        let opaque = HolonRegion::from_planes(&[wall([0.0, 0.0, 1.0], 0.0)], 2, Origin::Observed)
            .expect("wall");
        let open = HolonRegion::free_space(3, Origin::Inferred);
        for x in 0..2 {
            for y in 0..2 {
                for z in 0..2 {
                    let region = if (x, y, z) == (0, 0, 0) { opaque } else { open };
                    complex.insert([x, y, z], region).expect("insert");
                }
            }
        }
        let mip = complex.build_mip();
        assert_eq!(mip.len(), 1);
        let parent = mip.get([0, 0, 0]).expect("parent");
        assert_eq!(parent.planes().len(), 1);
        assert_eq!(parent.provenance, Origin::Observed);
        assert_eq!(parent.transmission_along([0.0, 0.0, 1.0]), 0.0);
    }

    #[test]
    fn a_cut_updates_the_parent_in_one_pass() {
        let mut complex = HolonComplex::new(support());
        let walled = HolonRegion::from_planes(&[wall([0.0, 0.0, 1.0], 0.0)], 0, Origin::Observed)
            .expect("wall");
        complex.insert([0, 0, 0], walled).expect("insert");
        let before = complex.build_mip();
        assert_eq!(
            before
                .get([0, 0, 0])
                .expect("parent")
                .transmission_along([0.0, 0.0, 1.0]),
            0.0
        );
        let cut = HolonRegion::from_planes(&[wall([0.0, 0.0, 1.0], 1.0)], 0, Origin::Observed)
            .expect("cut");
        complex.insert([0, 0, 0], cut).expect("cut insert");
        let after = complex.build_mip();
        assert_eq!(
            after
                .get([0, 0, 0])
                .expect("parent")
                .transmission_along([0.0, 0.0, 1.0]),
            1.0,
            "the parent did not observe the cut in one pass"
        );
    }

    #[test]
    fn a_dirty_brick_mip_pass_is_bounded() {
        use std::time::Instant;
        let support = HolonSupport::new([16, 16, 16], [0.0; 3], 0.25).expect("support");
        let mut complex = HolonComplex::new(support);
        let region = HolonRegion::from_planes(&[wall([0.0, 0.0, 1.0], 0.0)], 0, Origin::Observed)
            .expect("region");
        for x in 0..16 {
            for y in 0..16 {
                for z in 0..16 {
                    complex.insert([x, y, z], region).expect("insert");
                }
            }
        }
        let started = Instant::now();
        let mip = complex.build_mip();
        let elapsed = started.elapsed().as_secs_f64() * 1000.0;
        println!(
            "holon mip: {} children -> {} parents in {elapsed:.3} ms",
            complex.len(),
            mip.len()
        );
        assert_eq!(mip.len(), 8 * 8 * 8);
        assert!(elapsed < 50.0, "one mip pass took {elapsed:.3} ms");
    }

    /// One clock, two very different effective laws: a radiative decay and a
    /// mechanical relaxation. They share the complex and keep their kernels.
    #[test]
    fn one_pair_carries_many_effective_laws_on_one_clock() {
        struct Decay {
            value: f32,
        }
        struct Spring {
            stretch: f32,
        }
        impl Stratum for Decay {
            fn transport(&mut self, dt: f32, _complex: &mut HolonComplex) {
                self.value *= (-(dt) / 8.0f32).exp();
            }
            fn form(&self) -> [f32; 4] {
                [self.value, 0.0, 0.0, 0.0]
            }
            fn provenance(&self) -> Origin {
                Origin::Inferred
            }
        }
        impl Stratum for Spring {
            fn transport(&mut self, dt: f32, _complex: &mut HolonComplex) {
                self.stretch *= (-(dt) / 0.5f32).exp();
            }
            fn form(&self) -> [f32; 4] {
                [0.0, self.stretch, 0.0, 0.0]
            }
            fn provenance(&self) -> Origin {
                Origin::Observed
            }
        }

        let mut complex = HolonComplex::new(support());
        let mut decay = Decay { value: 1.0 };
        let mut spring = Spring { stretch: 1.0 };
        for _ in 0..10 {
            complex.advance(1.0 / 60.0);
            decay.transport(1.0 / 60.0, &mut complex);
            spring.transport(1.0 / 60.0, &mut complex);
        }
        assert_eq!(complex.clock, 10);
        assert!(decay.value > spring.stretch, "the two laws must differ");
        assert_eq!(decay.provenance(), Origin::Inferred);
        assert_eq!(spring.provenance(), Origin::Observed);
    }

    #[test]
    fn contacts_are_face_adjacent_and_symmetric() {
        let mut complex = HolonComplex::new(HolonSupport::new([4, 1, 1], [0.0; 3], 1.0).unwrap());
        complex
            .insert([0, 0, 0], HolonRegion::free_space(0, Origin::Observed))
            .unwrap();
        let wall = HolonPlane::new([1.0, 0.0, 0.0], 0.0, 1.0, 0.0).unwrap();
        complex
            .insert(
                [1, 0, 0],
                HolonRegion::from_planes(&[wall], 1, Origin::Inferred).unwrap(),
            )
            .unwrap();
        complex
            .insert([2, 0, 0], HolonRegion::free_space(0, Origin::Observed))
            .unwrap();
        let contacts = complex.contacts();
        assert_eq!(contacts.len(), 2, "two shared faces");
        assert_eq!(contacts[0].transmission, 0.0, "the wall blocks the contact");
        assert!(contacts[0].boundary);
        assert_eq!(
            contacts[0].provenance,
            Origin::Inferred,
            "the contact keeps the weaker evidence"
        );
        let reverse = complex.contact_between([1, 0, 0], [0, 0, 0]).unwrap();
        assert_eq!(reverse.transmission, contacts[0].transmission);
        assert_eq!(reverse.axis, 0);
        let coarse = complex.contacts_at(2);
        assert_eq!(coarse.len(), 1, "one coarse block face");
        assert_eq!(coarse[0].transmission, 0.0);
        assert_eq!(coarse[0].provenance, Origin::Inferred);
        assert!(
            complex
                .insert([9, 0, 0], HolonRegion::free_space(0, Origin::Observed))
                .is_err(),
            "a local edit outside the one support must be rejected"
        );
        complex
            .edit([3, 0, 0], HolonRegion::free_space(0, Origin::Inferred))
            .unwrap();
        assert!(
            complex
                .edit([3, 0, 0], HolonRegion::free_space(0, Origin::Observed))
                .is_err(),
            "a local edit may not upgrade inferred to observed"
        );
        assert!(
            complex
                .edit([3, 0, 0], HolonRegion::free_space(0, Origin::Unknown))
                .is_ok(),
            "a weaker local edit is lawful"
        );
    }
    #[test]
    fn region_provenance_record_packs_producer_and_generation() {
        let support = HolonSupport::new([4, 4, 4], [0.0; 3], 0.25).unwrap();
        let mut complex = HolonComplex::new(support);
        let plane = HolonPlane::new([0.0, 1.0, 0.0], 0.0, 1.0, 0.0).unwrap();
        let mut region = HolonRegion::from_planes(&[plane], 3, Origin::Inferred).unwrap();
        region
            .set_provenance_record(ProvenanceRecord::new(
                Origin::Observed,
                ProducerRelation::SeedContact,
                17,
            ))
            .unwrap();
        assert_eq!(region.provenance, Origin::Observed);
        assert_eq!(region.producer, ProducerRelation::SeedContact);
        assert_eq!(region.generation, 17);
        complex.insert([1, 1, 1], region).unwrap();
        let pack = complex.pack();
        let meta = u32::from_le_bytes(pack.headers[60..64].try_into().unwrap());
        assert_eq!(meta & 0x7, u32::from(ProducerRelation::SeedContact.code()));
        assert_eq!(meta >> 3, 17);
        assert!(region
            .set_provenance_record(ProvenanceRecord::new(
                Origin::Observed,
                ProducerRelation::TemplateGrammar,
                0,
            ))
            .is_err());
    }
    #[test]
    fn subdivision_operator_conditions_on_heat_and_contact_wedge() {
        let wall_x = HolonPlane::new([1.0, 0.0, 0.0], -1.0, 1.0, 0.0).unwrap();
        let wall_z = HolonPlane::new([0.0, 0.0, 1.0], -2.0, 1.0, 0.0).unwrap();
        let glass = HolonPlane::new([0.0, 1.0, 0.0], 0.0, 0.5, 1.0).unwrap();
        let mut parent = HolonRegion::from_planes(&[wall_x, wall_z, glass], 7, Origin::Observed).unwrap();
        parent.generation = 3;
        parent.memory_slot = 9;
        parent.leaf = 42;
        parent.distinction = [0.8, 0.4, 0.2, 0.9];
        assert!((plane_wedge(&wall_x, &wall_z) - 1.0).abs() < 1e-6);
        assert!(plane_wedge(&wall_x, &wall_x).abs() < 1e-6);
        let neighbor = HolonRegion::from_planes(&[wall_x], 7, Origin::Inferred).unwrap();
        assert!((region_contact_wedge(&parent, &neighbor) - 1.0).abs() < 1e-6);

        // Smooth low-heat child keeps only the minimal dominant plane.
        let smooth = subdivide_region(&parent, [0.1, 0.1, 0.1, 0.1], 0.1).unwrap();
        assert_eq!(smooth.planes().len(), 1);
        assert_eq!(smooth.material, 7);
        assert_eq!(smooth.provenance, Origin::Observed);
        assert_eq!((smooth.generation, smooth.memory_slot, smooth.leaf), (3, 9, 42));

        // High geometry heat preserves the full plane set (corner/ribs/steps).
        let geometry = subdivide_region(&parent, [0.9, 0.1, 0.1, 0.1], 0.1).unwrap();
        assert_eq!(geometry.planes().len(), 3);

        // A strong contact wedge preserves the corner planes even at low heat.
        let wedged = subdivide_region(&parent, [0.1, 0.1, 0.1, 0.1], 0.8).unwrap();
        assert_eq!(wedged.planes().len(), 3);
        assert!(wedged.distinction[2] >= 0.8);
        assert!(wedged.distinction[0] < smooth.distinction[0]);

        // High aperture heat projects to the transmissive opening plane only.
        let opening = subdivide_region(&parent, [0.1, 0.1, 0.9, 0.1], 0.1).unwrap();
        assert_eq!(opening.planes().len(), 1);
        assert!(opening.transmission_along([0.0, 1.0, 0.0]) >= 1.0 - 1e-6);
        assert!(opening.distinction[3] >= 0.9);

        // Opaque-only parent under high aperture opens into free space.
        let opaque = HolonRegion::from_planes(&[wall_x, wall_z], 7, Origin::Inferred).unwrap();
        let free = subdivide_region(&opaque, [0.1, 0.1, 0.9, 0.1], 0.0).unwrap();
        assert!(!free.is_boundary());
        assert!(matches!(
            subdivide_region(&parent, [1.5, 0.1, 0.1, 0.1], 0.1),
            Err(_)
        ));
        assert!(matches!(
            subdivide_region(&parent, [0.1, 0.1, 0.1, 0.1], f32::NAN),
            Err(_)
        ));
    }

}
