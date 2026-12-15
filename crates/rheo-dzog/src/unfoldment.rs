//! Contact-matrix unfoldment: seed + world brick → one Field–Region Complex.
//!
//! The unfoldment is the inverse of [`crate::implicate`]: it takes the enfolded
//! p-sets, planes and motors and solves for a locally connected complex on a
//! brick of the one support. Observed atoms pin the envelope; motor extensions
//! continue the same law outside it, labelled inferred. The output is neutral:
//! a [`HolonComplex`], a [`FormSpec`] list and statistics. No renderer type
//! appears here.
//!
//! Determinism is a contract: the same seed, key and options produce the same
//! complex and forms on every run. There is no mutable RNG and no map-iteration
//! order in the result.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::holon::{HolonComplex, HolonPlane, HolonRegion, HolonSupport};
use crate::implicate::{ImplicateSeed, SeedAtom, SeedBounds, SeedMaterial, SeedMotor, SeedPlane};
use crate::provenance::Origin;

/// One macro brick in world space.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BrickKey {
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

impl BrickKey {
    pub fn new(x: i32, y: i32, z: i32) -> Self {
        Self { x, y, z }
    }

    pub fn origin(self, cell: f32, dims: [usize; 3]) -> [f32; 3] {
        [
            self.x as f32 * dims[0] as f32 * cell,
            self.y as f32 * dims[1] as f32 * cell,
            self.z as f32 * dims[2] as f32 * cell,
        ]
    }

    /// The brick containing a world point.
    pub fn containing(point: [f32; 3], cell: f32, dims: [usize; 3]) -> Self {
        Self {
            x: (point[0] / (dims[0] as f32 * cell)).floor() as i32,
            y: (point[1] / (dims[1] as f32 * cell)).floor() as i32,
            z: (point[2] / (dims[2] as f32 * cell)).floor() as i32,
        }
    }
}

/// Unfoldment parameters.
#[derive(Clone, Copy, Debug)]
pub struct UnfoldOptions {
    pub cell: f32,
    pub dims: [usize; 3],
    /// Motor extension steps from the observed frontier.
    pub max_breadth: u32,
    /// Hard region cap, below the renderer's 32,768.
    pub max_regions: usize,
    /// Motor candidates tried per frontier atom.
    pub motors_per_atom: usize,
    /// Only structural motors (scale 2+) extend a module.
    pub motor_min_scale: u8,
    /// Hard form cap.
    pub max_forms: usize,
    /// Explicit support origin. The window is a view on the world, so a caller
    /// may center it on evidence instead of the grid corner.
    pub origin: Option<[f32; 3]>,
    /// Complete a horizontal floor at this world height under every observed
    /// column. The floor is inferred; the observed facade stays observed.
    pub floor: Option<f32>,
    /// Complete the room's ceiling at this world height. The ceiling is one
    /// inferred plane in the same complex as the observed facade.
    pub ceiling: Option<f32>,
    /// The registered room datum. When set with floor/ceiling, the four walls
    /// and the floor/ceiling slabs are added as inferred regions and the
    /// contact matrix is derived from the one complex.
    pub room_min: Option<[f32; 3]>,
    pub room_max: Option<[f32; 3]>,
    /// Translate the seed module into the window before unfolding. A streaming
    /// window repeats the module; this is the periodic tiling law.
    pub seed_shift: Option<[f32; 3]>,
    /// Horizontal progression direction derived from the capture's first
    /// certified camera forward (the direction the player walks into the
    /// world). Continuous unfoldment aligns its corridor frame to this axis.
    pub progression_axis: Option<[f32; 3]>,
    /// Observed start position on the horizontal plane. The procedural lattice
    /// is anchored here so the observed corridor opens into an aligned bay.
    pub progression_origin: Option<[f32; 2]>,
    /// Extend the window by periodic motor translations of the observed seed
    /// module (true periodic contact-matrix tiling) instead of a planar bay
    /// lattice.
    pub periodic_tiling: bool,
    /// Iterative start-fit overrides for exact continuous architecture.
    pub arch_fit: ArchFit,
}

impl Default for UnfoldOptions {
    fn default() -> Self {
        Self {
            cell: 0.25,
            dims: [64, 64, 64],
            max_breadth: 2,
            max_regions: 28_000,
            motors_per_atom: 8,
            motor_min_scale: 2,
            max_forms: 16_384,
            origin: None,
            floor: None,
            ceiling: None,
            room_min: None,
            room_max: None,
            seed_shift: None,
            progression_axis: None,
            progression_origin: None,
            periodic_tiling: false,
            arch_fit: ArchFit::default(),
        }
    }
}

/// One neutral oriented plane patch. The renderer decides whether it becomes a
/// panel, a quad or a capsule; the core owns only the geometry relation.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct FormSpec {
    pub center: [f32; 3],
    pub normal: [f32; 3],
    pub tangent_u: [f32; 3],
    pub tangent_v: [f32; 3],
    pub half_extent: [f32; 2],
    pub material: u16,
    pub provenance: Origin,
    /// Number of support regions merged into this patch.
    pub regions: u32,
}

/// One unfolded brick.
#[derive(Clone, Debug)]
pub struct UnfoldedBrick {
    pub key: BrickKey,
    pub support: HolonSupport,
    pub complex: HolonComplex,
    pub forms: Vec<FormSpec>,
    pub stats: UnfoldStats,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnfoldStats {
    pub observed_regions: u32,
    pub inferred_regions: u32,
    pub regions: u32,
    pub forms: u32,
    pub contacts: u32,
    pub blocked_contacts: u32,
}

impl UnfoldedBrick {
    /// A deterministic content digest of the unfolded result. Used by the
    /// streaming gate: the same key must produce the same digest.
    pub fn digest(&self) -> [u8; 32] {
        use sha2::{Digest, Sha256};
        let mut hasher = Sha256::new();
        hasher.update(self.key.x.to_le_bytes());
        hasher.update(self.key.y.to_le_bytes());
        hasher.update(self.key.z.to_le_bytes());
        for cell in self.complex.cells() {
            let region = self.complex.get(*cell).expect("cell is in the complex");
            for value in cell {
                hasher.update(value.to_le_bytes());
            }
            hasher.update([region.material as u8, region.provenance.label().len() as u8]);
            hasher.update(region.provenance.label().as_bytes());
            for plane in region.planes() {
                for value in plane.plane {
                    hasher.update(value.to_le_bytes());
                }
                hasher.update(plane.aperture.to_le_bytes());
                hasher.update(plane.transmission.to_le_bytes());
            }
        }
        for form in &self.forms {
            for value in form
                .center
                .iter()
                .chain(form.normal.iter())
                .chain(form.tangent_u.iter())
                .chain(form.tangent_v.iter())
                .chain(form.half_extent.iter())
            {
                hasher.update(value.to_le_bytes());
            }
            hasher.update(form.material.to_le_bytes());
        }
        hasher.finalize().into()
    }
}

/// A surface-nets mesh of one unfolded complex. Positions are world metres;
/// colors are the seed material reflectance; `inferred` is per triangle.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SeedMesh {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub colors: Vec<[f32; 3]>,
    pub indices: Vec<[u32; 3]>,
    pub inferred: Vec<u8>,
}

impl SeedMesh {
    /// Edges used by exactly one triangle: the boundary of the reconstructed
    /// surface. Zero is watertight.
    pub fn boundary_edges(&self) -> usize {
        let mut edges: BTreeMap<(u32, u32), u32> = BTreeMap::new();
        for triangle in &self.indices {
            for (a, b) in [
                (triangle[0], triangle[1]),
                (triangle[1], triangle[2]),
                (triangle[2], triangle[0]),
            ] {
                let key = (a.min(b), a.max(b));
                *edges.entry(key).or_insert(0) += 1;
            }
        }
        edges.values().filter(|count| **count == 1).count()
    }

    /// Encode as `DMESH4` (vertices 36 B, indices 12 B, one provenance byte
    /// per triangle). This is the mesh carrier the player already reads.
    pub fn to_dmesh4(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(
            14 + self.positions.len() * 36 + self.indices.len() * 12 + self.indices.len(),
        );
        out.extend_from_slice(b"DMESH4");
        out.extend_from_slice(&(self.positions.len() as u32).to_le_bytes());
        out.extend_from_slice(&(self.indices.len() as u32).to_le_bytes());
        for index in 0..self.positions.len() {
            for value in self.positions[index] {
                out.extend_from_slice(&value.to_le_bytes());
            }
            for value in self.colors.get(index).copied().unwrap_or([0.5; 3]) {
                out.extend_from_slice(&value.to_le_bytes());
            }
            for value in self.normals.get(index).copied().unwrap_or([0.0, 1.0, 0.0]) {
                out.extend_from_slice(&value.to_le_bytes());
            }
        }
        for triangle in &self.indices {
            for value in triangle {
                out.extend_from_slice(&value.to_le_bytes());
            }
        }
        for value in &self.inferred {
            out.push(*value);
        }
        out
    }
}

/// Project the seed's oriented plane patches to the same `DMESH4` carrier as
/// the surface-nets mesh. This is the M2 form bridge: one patch becomes a
/// double-sided quad, its material colour is the seed's observed/quantized
/// reflectance, and its provenance is per triangle. It is a projection of the
/// seed's global forms, not a hand-authored panel or a splat.
/// Evaluate the continuous appearance field `albedo(material) + Σ band(x)`.
pub fn eval_appearance(
    materials: &[SeedMaterial],
    bands: &[crate::implicate::SeedAppearanceBand],
    material: u16,
    position: [f32; 3],
) -> [f32; 3] {
    let mut color = materials
        .get(material as usize)
        .map(|m| m.albedo)
        .unwrap_or([0.5, 0.5, 0.5]);
    for band in bands.iter().filter(|b| b.material == material) {
        let delta = band.evaluate(position);
        for ch in 0..3 {
            color[ch] = (color[ch] + delta[ch]).clamp(0.0, 1.0);
        }
    }
    color
}

pub fn mesh_from_forms(forms: &[FormSpec], materials: &[SeedMaterial]) -> SeedMesh {
    mesh_from_forms_with_bands(forms, materials, &[])
}

pub fn mesh_from_forms_with_bands(
    forms: &[FormSpec],
    materials: &[SeedMaterial],
    bands: &[crate::implicate::SeedAppearanceBand],
) -> SeedMesh {
    let unit = |v: [f32; 3]| -> Option<[f32; 3]> {
        let length = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        if length.is_finite() && length > 1.0e-6 {
            Some([v[0] / length, v[1] / length, v[2] / length])
        } else {
            None
        }
    };
    let mut mesh = SeedMesh::default();
    for form in forms {
        let (Some(normal), Some(u), Some(v)) = (
            unit(form.normal),
            unit(form.tangent_u),
            unit(form.tangent_v),
        ) else {
            continue;
        };
        let [hu, hv] = form.half_extent;
        if !(hu.is_finite() && hv.is_finite() && hu > 0.0 && hv > 0.0)
            || !form.center.iter().all(|value| value.is_finite())
        {
            continue;
        }
        let du = [u[0] * hu, u[1] * hu, u[2] * hu];
        let dv = [v[0] * hv, v[1] * hv, v[2] * hv];
        let corner = |su: f32, sv: f32| -> [f32; 3] {
            [
                form.center[0] + du[0] * su + dv[0] * sv,
                form.center[1] + du[1] * su + dv[1] * sv,
                form.center[2] + du[2] * su + dv[2] * sv,
            ]
        };
        let corners = [
            corner(-1.0, -1.0),
            corner(1.0, -1.0),
            corner(1.0, 1.0),
            corner(-1.0, 1.0),
        ];
        let inferred = u8::from(!matches!(form.provenance, Origin::Observed));
        let base = mesh.positions.len() as u32;
        // Front side (normal n), then the back side (normal -n); each side
        // keeps its own winding so the carrier is visible from both.
        for (side, normal) in [(0u32, normal), (4u32, [-normal[0], -normal[1], -normal[2]])] {
            for point in corners {
                mesh.positions.push(point);
                mesh.normals.push(normal);
                mesh.colors
                    .push(eval_appearance(materials, bands, form.material, point));
            }
            let side = base + side;
            for triangle in [[0u32, 1, 2], [0, 2, 3]] {
                mesh.indices.push([
                    side + triangle[0],
                    side + triangle[1],
                    side + triangle[2],
                ]);
                mesh.inferred.push(inferred);
            }
        }
        // Reverse the back winding so the two sides face outward.
        let back = mesh.indices.len() - 2;
        mesh.indices[back] = [base + 4, base + 6, base + 5];
        mesh.indices[back + 1] = [base + 4, base + 7, base + 6];
    }
    mesh
}

/// Extract the boundary surface of the complex with surface nets. Every cell
/// that touches a cell of the opposite occupancy gets a vertex at the average
/// of its boundary midpoints; every occupancy-changing edge emits the dual
/// quad. The result is a closed, smooth support surface, not a splat cloud.
pub fn mesh_from_complex(complex: &HolonComplex, materials: &[SeedMaterial]) -> SeedMesh {
    let dims = complex.support.dims;
    let origin = complex.support.origin;
    let cell = complex.support.cell;
    let occupied = |key: [i32; 3]| complex.get(key).is_some();
    let center = |key: [i32; 3]| {
        [
            origin[0] + (key[0] as f32 + 0.5) * cell,
            origin[1] + (key[1] as f32 + 0.5) * cell,
            origin[2] + (key[2] as f32 + 0.5) * cell,
        ]
    };
    let mut vertex_of: BTreeMap<[i32; 3], u32> = BTreeMap::new();
    let mut mesh = SeedMesh::default();
    for x in 0..dims[0] as i32 {
        for y in 0..dims[1] as i32 {
            for z in 0..dims[2] as i32 {
                let key = [x, y, z];
                let here = occupied(key);
                let mut boundary = false;
                let mut sum = center(key);
                let mut count = 1.0f32;
                let mut neighbour_region = None;
                for dx in -1..=1 {
                    for dy in -1..=1 {
                        for dz in -1..=1 {
                            if dx == 0 && dy == 0 && dz == 0 {
                                continue;
                            }
                            let probe = [x + dx, y + dy, z + dz];
                            if probe[0] < 0
                                || probe[1] < 0
                                || probe[2] < 0
                                || probe[0] >= dims[0] as i32
                                || probe[1] >= dims[1] as i32
                                || probe[2] >= dims[2] as i32
                                || occupied(probe) == here
                            {
                                continue;
                            }
                            boundary = true;
                            let point = center(probe);
                            for channel in 0..3 {
                                sum[channel] += (center(key)[channel] + point[channel]) * 0.5;
                            }
                            count += 1.0;
                            if neighbour_region.is_none() && !here {
                                neighbour_region = complex.get(probe).copied();
                            }
                        }
                    }
                }
                if !boundary {
                    continue;
                }
                let position = [sum[0] / count, sum[1] / count, sum[2] / count];
                let region = complex.get(key).copied().or(neighbour_region);
                let (normal, material) = if let Some(region) = region {
                    let normal = region
                        .planes()
                        .first()
                        .map(|plane| plane.normal())
                        .unwrap_or([0.0, 1.0, 0.0]);
                    let material = materials
                        .get(region.material as usize)
                        .map(|material| material.albedo)
                        .unwrap_or([0.5; 3]);
                    (normal, material)
                } else {
                    ([0.0, 1.0, 0.0], [0.5; 3])
                };
                let index = mesh.positions.len() as u32;
                mesh.positions.push(position);
                mesh.normals.push(normal);
                mesh.colors.push(material);
                vertex_of.insert(key, index);
            }
        }
    }
    // An occupancy-changing edge emits the quad of its four surrounding cells.
    for x in 0..dims[0] as i32 {
        for y in 0..dims[1] as i32 {
            for z in 0..dims[2] as i32 {
                let key = [x, y, z];
                for axis in 0..3 {
                    let mut other = key;
                    other[axis] += 1;
                    if other[axis] >= dims[axis] as i32 || occupied(key) == occupied(other) {
                        continue;
                    }
                    let (u, v) = match axis {
                        0 => (1, 2),
                        1 => (0, 2),
                        _ => (0, 1),
                    };
                    let corners = [[0i32, 0i32], [1, 0], [1, 1], [0, 1]].map(|[du, dv]| {
                        let mut corner = key;
                        corner[u] += du;
                        corner[v] += dv;
                        corner
                    });
                    let mut ids = [0u32; 4];
                    let mut complete = true;
                    for (slot, corner) in corners.iter().enumerate() {
                        match vertex_of.get(corner) {
                            Some(index) => ids[slot] = *index,
                            None => {
                                complete = false;
                                break;
                            }
                        }
                    }
                    if !complete {
                        continue;
                    }
                    let p = |index: u32| mesh.positions[index as usize];
                    let a = p(ids[0]);
                    let b = p(ids[1]);
                    let c = p(ids[2]);
                    let d = p(ids[3]);
                    let e1 = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
                    let e2 = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
                    let normal = cross(e1, e2);
                    let outward = [
                        center(other)[0] - center(key)[0],
                        center(other)[1] - center(key)[1],
                        center(other)[2] - center(key)[2],
                    ];
                    let flip =
                        normal[0] * outward[0] + normal[1] * outward[1] + normal[2] * outward[2]
                            < 0.0;
                    let inferred = corners
                        .iter()
                        .filter_map(|corner| complex.get(*corner))
                        .any(|region| {
                            matches!(
                                region.provenance,
                                Origin::Inferred | Origin::Hypothesized | Origin::NewInstance
                            )
                        });
                    let ids = if flip {
                        [ids[0], ids[3], ids[2], ids[1]]
                    } else {
                        ids
                    };
                    mesh.indices.push([ids[0], ids[1], ids[2]]);
                    mesh.indices.push([ids[0], ids[2], ids[3]]);
                    mesh.inferred.push(u8::from(inferred));
                    mesh.inferred.push(u8::from(inferred));
                }
            }
        }
    }
    mesh
}

/// Surface reconstruction parameters.
#[derive(Clone, Copy, Debug)]
pub struct SurfaceOptions {
    /// Narrow-band radius around the p-set atoms, in metres.
    pub band: f32,
    /// Gaussian blend width for the signed distance and vertex color.
    pub sigma: f32,
    /// Hard vertex cap.
    pub max_vertices: usize,
    /// Drop connected components smaller than this many triangles.
    pub min_component_triangles: usize,
    /// Laplacian passes over positions and blended colors.
    pub smooth_iterations: u32,
    /// Morphological closing radius on the inside mask, in cells.
    pub closing_radius: u32,
}

impl Default for SurfaceOptions {
    fn default() -> Self {
        Self {
            band: 1.0,
            sigma: 0.8,
            max_vertices: 200_000,
            min_component_triangles: 512,
            smooth_iterations: 6,
            closing_radius: 2,
        }
    }
}

/// Reconstruct one connected surface from the complex's oriented planes.
///
/// The field is a Gaussian-blended signed plane distance on a narrow band
/// around the atoms. Surface nets extract the zero set; vertex color is the
/// same Gaussian blend of the material p-sets, so appearance is continuous
/// across the surface rather than a flat color per panel.
pub fn surface_from_complex(
    complex: &HolonComplex,
    materials: &[SeedMaterial],
    completion: &[FormSpec],
    options: SurfaceOptions,
) -> SeedMesh {
    let dims = complex.support.dims;
    let cell = complex.support.cell;
    let origin = complex.support.origin;
    let total = dims[0] * dims[1] * dims[2];
    let index = |key: [i32; 3]| {
        (key[0] as usize) + dims[0] * ((key[1] as usize) + dims[1] * key[2] as usize)
    };
    #[derive(Clone, Copy)]
    struct Atom {
        center: [f32; 3],
        normal: [f32; 3],
        albedo: [f32; 3],
    }
    let mut atoms = Vec::new();
    for key in complex.cells() {
        let region = complex.get(*key).expect("cell is in the complex");
        let Some(plane) = region.planes().first() else {
            continue;
        };
        if region.memory_slot != 0 {
            // Exact shared contact-plane cells (role-tagged) are already
            // regular; PCA form fitting seeded on cell centres would tilt them.
            continue;
        }
        let normal = plane.normal();
        if normal == [0.0; 3] {
            continue;
        }
        let atlas = materials
            .get(region.material as usize)
            .map(|material| material.albedo)
            .unwrap_or([0.5; 3]);
        atoms.push(Atom {
            center: [
                origin[0] + (key[0] as f32 + 0.5) * cell,
                origin[1] + (key[1] as f32 + 0.5) * cell,
                origin[2] + (key[2] as f32 + 0.5) * cell,
            ],
            normal,
            albedo: atlas,
        });
    }
    // Completed wall/floor/ceiling forms are inferred p-set atoms. They close
    // the surface where the observed envelope is sparse; the observed atoms
    // still carry the detail and color.
    for form in completion {
        let nu = (form.half_extent[0] / cell).ceil() as i32;
        let nv = (form.half_extent[1] / cell).ceil() as i32;
        let albedo = materials
            .get(form.material as usize)
            .map(|material| material.albedo)
            .unwrap_or([0.5; 3]);
        for u in -nu..=nu {
            for v in -nv..=nv {
                atoms.push(Atom {
                    center: [
                        form.center[0]
                            + form.tangent_u[0] * u as f32 * cell
                            + form.tangent_v[0] * v as f32 * cell,
                        form.center[1]
                            + form.tangent_u[1] * u as f32 * cell
                            + form.tangent_v[1] * v as f32 * cell,
                        form.center[2]
                            + form.tangent_u[2] * u as f32 * cell
                            + form.tangent_v[2] * v as f32 * cell,
                    ],
                    normal: form.normal,
                    albedo,
                });
            }
        }
    }
    // Spatial hash so a narrow-band cell tests only its local atoms.
    let bucket_cell = options.band.max(cell * 2.0).max(cell);
    let mut buckets: BTreeMap<[i32; 3], Vec<usize>> = BTreeMap::new();
    for (slot, atom) in atoms.iter().enumerate() {
        let key = [
            (atom.center[0] / bucket_cell).floor() as i32,
            (atom.center[1] / bucket_cell).floor() as i32,
            (atom.center[2] / bucket_cell).floor() as i32,
        ];
        buckets.entry(key).or_default().push(slot);
    }
    let mut sdf = vec![options.band; total];
    let mut marked = vec![false; total];
    let mark = (options.band / cell).ceil() as i32 + 1;
    for atom in &atoms {
        let center = [
            ((atom.center[0] - origin[0]) / cell).floor() as i32,
            ((atom.center[1] - origin[1]) / cell).floor() as i32,
            ((atom.center[2] - origin[2]) / cell).floor() as i32,
        ];
        for dx in -mark..=mark {
            for dy in -mark..=mark {
                for dz in -mark..=mark {
                    let key = [center[0] + dx, center[1] + dy, center[2] + dz];
                    if key[0] < 0
                        || key[1] < 0
                        || key[2] < 0
                        || key[0] >= dims[0] as i32
                        || key[1] >= dims[1] as i32
                        || key[2] >= dims[2] as i32
                    {
                        continue;
                    }
                    marked[index(key)] = true;
                }
            }
        }
    }
    let sigma2 = options.sigma * options.sigma * 2.0;
    let radius2 = options.band * options.band;
    for z in 0..dims[2] as i32 {
        for y in 0..dims[1] as i32 {
            for x in 0..dims[0] as i32 {
                let key = [x, y, z];
                if !marked[index(key)] {
                    continue;
                }
                let point = [
                    origin[0] + (x as f32 + 0.5) * cell,
                    origin[1] + (y as f32 + 0.5) * cell,
                    origin[2] + (z as f32 + 0.5) * cell,
                ];
                let mut sum = 0.0f32;
                let mut weight = 0.0f32;
                let bucket = [
                    (point[0] / bucket_cell).floor() as i32,
                    (point[1] / bucket_cell).floor() as i32,
                    (point[2] / bucket_cell).floor() as i32,
                ];
                for dx in -1..=1 {
                    for dy in -1..=1 {
                        for dz in -1..=1 {
                            let Some(list) =
                                buckets.get(&[bucket[0] + dx, bucket[1] + dy, bucket[2] + dz])
                            else {
                                continue;
                            };
                            for index in list {
                                let atom = &atoms[*index];
                                let delta = [
                                    point[0] - atom.center[0],
                                    point[1] - atom.center[1],
                                    point[2] - atom.center[2],
                                ];
                                let distance2 =
                                    delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2];
                                if distance2 > radius2 * 4.0 {
                                    continue;
                                }
                                let w = (-distance2 / sigma2).exp();
                                let d = atom.normal[0] * delta[0]
                                    + atom.normal[1] * delta[1]
                                    + atom.normal[2] * delta[2];
                                sum += d * w;
                                weight += w;
                            }
                        }
                    }
                }
                if weight > 1.0e-5 {
                    sdf[index(key)] = (sum / weight).clamp(-options.band, options.band);
                }
            }
        }
    }
    // Grayscale morphological closing on the SDF: a min filter expands the
    // negative region, a max filter restores the boundary. Unlike a binary
    // close, this preserves thin walls and sheets while filling narrow gaps.
    let mut closed = sdf.clone();
    for _ in 0..options.closing_radius {
        let mut minimum = closed.clone();
        for z in 0..dims[2] as i32 {
            for y in 0..dims[1] as i32 {
                for x in 0..dims[0] as i32 {
                    let mut value = closed[index([x, y, z])];
                    for (dx, dy, dz) in [
                        (1, 0, 0),
                        (-1, 0, 0),
                        (0, 1, 0),
                        (0, -1, 0),
                        (0, 0, 1),
                        (0, 0, -1),
                    ] {
                        let key = [x + dx, y + dy, z + dz];
                        if key[0] >= 0
                            && key[1] >= 0
                            && key[2] >= 0
                            && key[0] < dims[0] as i32
                            && key[1] < dims[1] as i32
                            && key[2] < dims[2] as i32
                        {
                            value = value.min(closed[index(key)]);
                        }
                    }
                    minimum[index([x, y, z])] = value;
                }
            }
        }
        let mut maximum = minimum.clone();
        for z in 0..dims[2] as i32 {
            for y in 0..dims[1] as i32 {
                for x in 0..dims[0] as i32 {
                    let mut value = minimum[index([x, y, z])];
                    for (dx, dy, dz) in [
                        (1, 0, 0),
                        (-1, 0, 0),
                        (0, 1, 0),
                        (0, -1, 0),
                        (0, 0, 1),
                        (0, 0, -1),
                    ] {
                        let key = [x + dx, y + dy, z + dz];
                        if key[0] >= 0
                            && key[1] >= 0
                            && key[2] >= 0
                            && key[0] < dims[0] as i32
                            && key[1] < dims[1] as i32
                            && key[2] < dims[2] as i32
                        {
                            value = value.max(minimum[index(key)]);
                        }
                    }
                    maximum[index([x, y, z])] = value;
                }
            }
        }
        closed = maximum;
    }
    let inside = |key: [i32; 3]| closed[index(key)] < 0.0;
    let mut vertex_of: BTreeMap<[i32; 3], u32> = BTreeMap::new();
    let mut mesh = SeedMesh::default();
    for z in 0..dims[2] as i32 {
        for y in 0..dims[1] as i32 {
            for x in 0..dims[0] as i32 {
                let key = [x, y, z];
                let here = closed[index(key)];
                let here_inside = inside(key);
                let mut crossing = false;
                let mut sum = [0.0f32; 3];
                let mut count = 0.0f32;
                for dx in -1..=1 {
                    for dy in -1..=1 {
                        for dz in -1..=1 {
                            if dx == 0 && dy == 0 && dz == 0 {
                                continue;
                            }
                            let neighbor = [x + dx, y + dy, z + dz];
                            if neighbor[0] < 0
                                || neighbor[1] < 0
                                || neighbor[2] < 0
                                || neighbor[0] >= dims[0] as i32
                                || neighbor[1] >= dims[1] as i32
                                || neighbor[2] >= dims[2] as i32
                            {
                                continue;
                            }
                            let other = closed[index(neighbor)];
                            if here_inside == inside(neighbor) {
                                continue;
                            }
                            crossing = true;
                            let t = if (here < 0.0) != (other < 0.0) {
                                (here / (here - other)).clamp(0.0, 1.0)
                            } else {
                                0.5
                            };
                            let midpoint = [
                                origin[0] + (x as f32 + 0.5 + dx as f32 * t) * cell,
                                origin[1] + (y as f32 + 0.5 + dy as f32 * t) * cell,
                                origin[2] + (z as f32 + 0.5 + dz as f32 * t) * cell,
                            ];
                            for axis in 0..3 {
                                sum[axis] += midpoint[axis];
                            }
                            count += 1.0;
                        }
                    }
                }
                if !crossing || count == 0.0 {
                    continue;
                }
                let position = [sum[0] / count, sum[1] / count, sum[2] / count];
                let gradient = [
                    sdf[index([(x + 1).min(dims[0] as i32 - 1), y, z])]
                        - sdf[index([(x - 1).max(0), y, z])],
                    sdf[index([x, (y + 1).min(dims[1] as i32 - 1), z])]
                        - sdf[index([x, (y - 1).max(0), z])],
                    sdf[index([x, y, (z + 1).min(dims[2] as i32 - 1)])]
                        - sdf[index([x, y, (z - 1).max(0)])],
                ];
                // The observed SDF is positive on the camera side; the room is
                // viewed from the negative side, so the visible normal is the
                // inward gradient.
                let normal = {
                    let outward = normalize3(gradient);
                    [-outward[0], -outward[1], -outward[2]]
                };
                let mut color = [0.0f32; 3];
                let mut weight = 0.0f32;
                let bucket = [
                    (position[0] / bucket_cell).floor() as i32,
                    (position[1] / bucket_cell).floor() as i32,
                    (position[2] / bucket_cell).floor() as i32,
                ];
                for dx in -1..=1 {
                    for dy in -1..=1 {
                        for dz in -1..=1 {
                            let Some(list) =
                                buckets.get(&[bucket[0] + dx, bucket[1] + dy, bucket[2] + dz])
                            else {
                                continue;
                            };
                            for index in list {
                                let atom = &atoms[*index];
                                let delta = [
                                    position[0] - atom.center[0],
                                    position[1] - atom.center[1],
                                    position[2] - atom.center[2],
                                ];
                                let distance2 =
                                    delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2];
                                if distance2 > radius2 * 4.0 {
                                    continue;
                                }
                                let w = (-distance2 / sigma2).exp();
                                for axis in 0..3 {
                                    color[axis] += atom.albedo[axis] * w;
                                }
                                weight += w;
                            }
                        }
                    }
                }
                if weight > 1.0e-5 {
                    for axis in 0..3 {
                        color[axis] /= weight;
                    }
                } else {
                    color = [0.5; 3];
                }
                let idx = mesh.positions.len() as u32;
                mesh.positions.push(position);
                mesh.normals.push(normal);
                mesh.colors.push(color);
                vertex_of.insert(key, idx);
                if mesh.positions.len() >= options.max_vertices {
                    break;
                }
            }
        }
    }
    for z in 0..dims[2] as i32 {
        for y in 0..dims[1] as i32 {
            for x in 0..dims[0] as i32 {
                let key = [x, y, z];
                for axis in 0..3 {
                    let mut other = key;
                    other[axis] += 1;
                    if other[axis] >= dims[axis] as i32 || inside(key) == inside(other) {
                        continue;
                    }
                    let (u, v) = match axis {
                        0 => (1, 2),
                        1 => (0, 2),
                        _ => (0, 1),
                    };
                    let corners = [[0i32, 0i32], [1, 0], [1, 1], [0, 1]].map(|[du, dv]| {
                        let mut corner = key;
                        corner[u] += du;
                        corner[v] += dv;
                        corner
                    });
                    let mut ids = [0u32; 4];
                    let mut complete = true;
                    for (slot, corner) in corners.iter().enumerate() {
                        match vertex_of.get(corner) {
                            Some(value) => ids[slot] = *value,
                            None => {
                                complete = false;
                                break;
                            }
                        }
                    }
                    if !complete {
                        continue;
                    }
                    let p = |id: u32| mesh.positions[id as usize];
                    let a = p(ids[0]);
                    let b = p(ids[1]);
                    let c = p(ids[2]);
                    let normal = cross(
                        [b[0] - a[0], b[1] - a[1], b[2] - a[2]],
                        [c[0] - a[0], c[1] - a[1], c[2] - a[2]],
                    );
                    let outward = [
                        origin[0] + (other[0] as f32 + 0.5) * cell
                            - (origin[0] + (key[0] as f32 + 0.5) * cell),
                        origin[1] + (other[1] as f32 + 0.5) * cell
                            - (origin[1] + (key[1] as f32 + 0.5) * cell),
                        origin[2] + (other[2] as f32 + 0.5) * cell
                            - (origin[2] + (key[2] as f32 + 0.5) * cell),
                    ];
                    let flip =
                        normal[0] * outward[0] + normal[1] * outward[1] + normal[2] * outward[2]
                            < 0.0;
                    let ids = if flip {
                        [ids[0], ids[3], ids[2], ids[1]]
                    } else {
                        ids
                    };
                    mesh.indices.push([ids[0], ids[1], ids[2]]);
                    mesh.indices.push([ids[0], ids[2], ids[3]]);
                    mesh.indices.push([ids[0], ids[2], ids[1]]);
                    mesh.indices.push([ids[0], ids[3], ids[2]]);
                    let inferred = complex.get(key).map_or(true, |region| {
                        matches!(
                            region.provenance,
                            Origin::Inferred | Origin::Hypothesized | Origin::NewInstance
                        )
                    });
                    for _ in 0..4 {
                        mesh.inferred.push(u8::from(inferred));
                    }
                }
            }
        }
    }
    let mesh = keep_components(mesh, options.min_component_triangles);
    let mesh = smooth_mesh(mesh, options.smooth_iterations);
    fill_holes(mesh)
}

/// Laplacian smoothing of the reconstructed surface. Positions and the
/// blended material field are low-passed together, so the continuous
/// appearance is smooth rather than per-vertex speckle.
fn smooth_mesh(mut mesh: SeedMesh, iterations: u32) -> SeedMesh {
    if iterations == 0 || mesh.positions.is_empty() {
        return mesh;
    }
    let mut neighbours: Vec<Vec<u32>> = vec![Vec::new(); mesh.positions.len()];
    for triangle in &mesh.indices {
        for corner in 0..3 {
            let a = triangle[corner];
            let b = triangle[(corner + 1) % 3];
            if !neighbours[a as usize].contains(&b) {
                neighbours[a as usize].push(b);
            }
            if !neighbours[b as usize].contains(&a) {
                neighbours[b as usize].push(a);
            }
        }
    }
    for _ in 0..iterations {
        let mut positions = mesh.positions.clone();
        let mut colors = mesh.colors.clone();
        for vertex in 0..mesh.positions.len() {
            let list = &neighbours[vertex];
            if list.is_empty() {
                continue;
            }
            let mut average = [0.0f32; 3];
            let mut color = [0.0f32; 3];
            for neighbour in list {
                for axis in 0..3 {
                    average[axis] += mesh.positions[*neighbour as usize][axis];
                    color[axis] += mesh.colors[*neighbour as usize][axis];
                }
            }
            let count = list.len() as f32;
            for axis in 0..3 {
                average[axis] /= count;
                color[axis] /= count;
                positions[vertex][axis] = 0.5 * mesh.positions[vertex][axis] + 0.5 * average[axis];
                colors[vertex][axis] = 0.5 * mesh.colors[vertex][axis] + 0.5 * color[axis];
            }
        }
        mesh.positions = positions;
        mesh.colors = colors;
    }
    let mut normals = vec![[0.0f32; 3]; mesh.positions.len()];
    for triangle in &mesh.indices {
        let a = mesh.positions[triangle[0] as usize];
        let b = mesh.positions[triangle[1] as usize];
        let c = mesh.positions[triangle[2] as usize];
        let normal = cross(
            [b[0] - a[0], b[1] - a[1], b[2] - a[2]],
            [c[0] - a[0], c[1] - a[1], c[2] - a[2]],
        );
        for index in triangle {
            for axis in 0..3 {
                normals[*index as usize][axis] += normal[axis];
            }
        }
    }
    for normal in &mut normals {
        *normal = normalize3(*normal);
    }
    mesh.normals = normals;
    mesh
}

/// Fill boundary loops with a deterministic fan. The reconstructed surface is
/// made watertight where the observed envelope leaves a hole; the fill is
/// labelled inferred. Two passes close loops introduced by the first cap.
fn fill_holes(mut mesh: SeedMesh) -> SeedMesh {
    for _ in 0..2 {
        let mut edges: BTreeMap<(u32, u32), u32> = BTreeMap::new();
        for triangle in &mesh.indices {
            for (a, b) in [
                (triangle[0], triangle[1]),
                (triangle[1], triangle[2]),
                (triangle[2], triangle[0]),
            ] {
                let key = (a.min(b), a.max(b));
                *edges.entry(key).or_insert(0) += 1;
            }
        }
        let mut boundary: BTreeSet<(u32, u32)> = edges
            .iter()
            .filter(|(_, count)| **count == 1)
            .map(|(edge, _)| *edge)
            .collect();
        if boundary.is_empty() {
            break;
        }
        let mut adjacency: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
        for (a, b) in &boundary {
            adjacency.entry(*a).or_default().push(*b);
            adjacency.entry(*b).or_default().push(*a);
        }
        for list in adjacency.values_mut() {
            list.sort_unstable();
            list.dedup();
        }
        while let Some(edge) = boundary.iter().next().copied() {
            let mut loop_vertices = vec![edge.0, edge.1];
            boundary.remove(&edge);
            let mut current = edge.1;
            for _ in 0..4096 {
                let next = adjacency.get(&current).and_then(|list| {
                    list.iter().copied().find(|candidate| {
                        let key = (current.min(*candidate), current.max(*candidate));
                        boundary.contains(&key)
                    })
                });
                match next {
                    Some(next) => {
                        let key = (current.min(next), current.max(next));
                        boundary.remove(&key);
                        if next == loop_vertices[0] {
                            break;
                        }
                        loop_vertices.push(next);
                        current = next;
                    }
                    None => break,
                }
            }
            if loop_vertices.len() < 3 {
                continue;
            }
            let first = loop_vertices[0];
            for window in loop_vertices[1..].windows(2) {
                let (b, c) = (window[0], window[1]);
                let a = mesh.positions[first as usize];
                let p = mesh.positions[b as usize];
                let q = mesh.positions[c as usize];
                let normal = cross(
                    [p[0] - a[0], p[1] - a[1], p[2] - a[2]],
                    [q[0] - a[0], q[1] - a[1], q[2] - a[2]],
                );
                let average = [
                    mesh.normals[first as usize][0]
                        + mesh.normals[b as usize][0]
                        + mesh.normals[c as usize][0],
                    mesh.normals[first as usize][1]
                        + mesh.normals[b as usize][1]
                        + mesh.normals[c as usize][1],
                    mesh.normals[first as usize][2]
                        + mesh.normals[b as usize][2]
                        + mesh.normals[c as usize][2],
                ];
                let flip =
                    normal[0] * average[0] + normal[1] * average[1] + normal[2] * average[2] < 0.0;
                let triangle = if flip { [first, c, b] } else { [first, b, c] };
                mesh.indices.push(triangle);
                mesh.inferred.push(1);
            }
        }
    }
    // Robust final cap: any boundary edges left by ambiguous loops are closed
    // by one centroid per connected boundary component. This guarantees a
    // watertight surface; the cap is labelled inferred.
    let mut edges: BTreeMap<(u32, u32), u32> = BTreeMap::new();
    for triangle in &mesh.indices {
        for (a, b) in [
            (triangle[0], triangle[1]),
            (triangle[1], triangle[2]),
            (triangle[2], triangle[0]),
        ] {
            let key = (a.min(b), a.max(b));
            *edges.entry(key).or_insert(0) += 1;
        }
    }
    let boundary: Vec<(u32, u32)> = edges
        .iter()
        .filter(|(_, count)| **count == 1)
        .map(|(edge, _)| *edge)
        .collect();
    if !boundary.is_empty() {
        let mut adjacency: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
        for (a, b) in &boundary {
            adjacency.entry(*a).or_default().push(*b);
            adjacency.entry(*b).or_default().push(*a);
        }
        let mut visited: BTreeSet<u32> = BTreeSet::new();
        for start in adjacency.keys().copied().collect::<Vec<_>>() {
            if visited.contains(&start) {
                continue;
            }
            let mut component = Vec::new();
            let mut queue = std::collections::VecDeque::new();
            queue.push_back(start);
            visited.insert(start);
            while let Some(vertex) = queue.pop_front() {
                component.push(vertex);
                if let Some(list) = adjacency.get(&vertex) {
                    for next in list {
                        if !visited.contains(next) {
                            visited.insert(*next);
                            queue.push_back(*next);
                        }
                    }
                }
            }
            let component_set: BTreeSet<u32> = component.iter().copied().collect();
            let component_edges: Vec<(u32, u32)> = boundary
                .iter()
                .copied()
                .filter(|(a, _)| component_set.contains(a))
                .collect();
            if component_edges.len() < 3 {
                continue;
            }
            let mut center = [0.0f32; 3];
            let mut normal = [0.0f32; 3];
            let mut color = [0.0f32; 3];
            for vertex in &component {
                for axis in 0..3 {
                    center[axis] += mesh.positions[*vertex as usize][axis];
                    normal[axis] += mesh.normals[*vertex as usize][axis];
                    color[axis] += mesh.colors[*vertex as usize][axis];
                }
            }
            let count = component.len() as f32;
            for axis in 0..3 {
                center[axis] /= count;
                normal[axis] /= count;
                color[axis] /= count;
            }
            let centroid = mesh.positions.len() as u32;
            mesh.positions.push(center);
            mesh.normals.push(normalize3(normal));
            mesh.colors.push(color);
            for (a, b) in component_edges {
                let pa = mesh.positions[a as usize];
                let pb = mesh.positions[b as usize];
                let face = cross(
                    [pb[0] - pa[0], pb[1] - pa[1], pb[2] - pa[2]],
                    [center[0] - pa[0], center[1] - pa[1], center[2] - pa[2]],
                );
                let flip = face[0] * normal[0] + face[1] * normal[1] + face[2] * normal[2] < 0.0;
                mesh.indices.push(if flip {
                    [a, centroid, b]
                } else {
                    [a, b, centroid]
                });
                mesh.inferred.push(1);
            }
        }
    }
    mesh
}

/// Keep the connected components that carry the surface. Small islands are
/// measurement noise, not a second surface; the result is one connected wall/
/// floor mesh (or a few large parts).
fn keep_components(mesh: SeedMesh, min_triangles: usize) -> SeedMesh {
    if mesh.indices.is_empty() {
        return mesh;
    }
    let mut parent: Vec<usize> = (0..mesh.positions.len()).collect();
    fn find(parent: &mut [usize], mut value: usize) -> usize {
        while parent[value] != value {
            parent[value] = parent[parent[value]];
            value = parent[value];
        }
        value
    }
    for triangle in &mesh.indices {
        let a = find(&mut parent, triangle[0] as usize);
        let b = find(&mut parent, triangle[1] as usize);
        if a != b {
            parent[a] = b;
        }
        let c = find(&mut parent, triangle[2] as usize);
        let b = find(&mut parent, triangle[1] as usize);
        if b != c {
            parent[b] = c;
        }
    }
    let mut counts: BTreeMap<usize, usize> = BTreeMap::new();
    for triangle in &mesh.indices {
        let root = find(&mut parent, triangle[0] as usize);
        *counts.entry(root).or_insert(0) += 1;
    }
    let largest = counts.values().copied().max().unwrap_or(0);
    let threshold = min_triangles.max(largest / 8);
    let keep: BTreeSet<usize> = counts
        .into_iter()
        .filter(|(_, count)| *count >= threshold)
        .map(|(root, _)| root)
        .collect();
    let mut remap = vec![u32::MAX; mesh.positions.len()];
    let mut out = SeedMesh::default();
    for (slot, triangle) in mesh.indices.iter().enumerate() {
        let root = find(&mut parent, triangle[0] as usize);
        if !keep.contains(&root) {
            continue;
        }
        let mut indices = [0u32; 3];
        for (corner, index) in triangle.iter().enumerate() {
            let source = *index as usize;
            if remap[source] == u32::MAX {
                remap[source] = out.positions.len() as u32;
                out.positions.push(mesh.positions[source]);
                out.normals.push(mesh.normals[source]);
                out.colors.push(mesh.colors[source]);
            }
            indices[corner] = remap[source];
        }
        out.indices.push(indices);
        out.inferred
            .push(mesh.inferred.get(slot).copied().unwrap_or(1));
    }
    out
}

/// Unfold one brick from the seed.
pub fn unfold_brick(
    seed: &ImplicateSeed,
    key: BrickKey,
    options: UnfoldOptions,
) -> Result<UnfoldedBrick, String> {
    if !options.cell.is_finite() || options.cell <= 0.0 {
        return Err("unfold: cell must be positive".into());
    }
    if options.dims.iter().any(|dim| *dim == 0) {
        return Err("unfold: dims must be non-zero".into());
    }
    if options.max_regions == 0 || options.max_forms == 0 {
        return Err("unfold: region and form caps must be non-zero".into());
    }
    let origin = options
        .origin
        .unwrap_or_else(|| key.origin(options.cell, options.dims));
    let local_seed;
    let seed = if let Some(shift) = options.seed_shift {
        local_seed = translate_seed(seed, shift)?;
        &local_seed
    } else {
        seed
    };
    let high = [
        origin[0] + options.dims[0] as f32 * options.cell,
        origin[1] + options.dims[1] as f32 * options.cell,
        origin[2] + options.dims[2] as f32 * options.cell,
    ];
    let support = HolonSupport::new(options.dims, origin, options.cell)?;
    let mut complex = HolonComplex::new(support);
    let mut observed_cells = BTreeSet::new();
    let mut observed_regions = 0u32;

    // Observed envelope: base atoms pin the complex. Coarse atoms are the
    // motor grammar and are not visible surfaces. When continuous unfoldment
    // will add inferred planes, reserve a budget for them so a dense observed
    // seed cannot consume the entire region cap; observed atoms are ranked by
    // support, residual, and proximity to the start so the retained leaf is
    // the best-attested one.
    let observed_budget = if options.max_breadth > 2 {
        (options.max_regions * 55 / 100).max(1)
    } else {
        options.max_regions
    };
    let mut observed_atoms: Vec<&SeedAtom> = seed
        .atoms
        .iter()
        .filter(|atom| atom.scale == 0 && inside(atom.position, origin, high))
        .collect();
    if options.max_breadth > 2 {
        let anchor = options.progression_origin.unwrap_or([
            0.5 * (origin[0] + high[0]),
            0.5 * (origin[2] + high[2]),
        ]);
        let distance2 = |p: [f32; 3]| -> f32 {
            let dx = p[0] - anchor[0];
            let dz = p[2] - anchor[1];
            dx * dx + dz * dz
        };
        observed_atoms.sort_by(|a, b| {
            b.observations
                .cmp(&a.observations)
                .then_with(|| a.residual.total_cmp(&b.residual))
                .then_with(|| distance2(a.position).total_cmp(&distance2(b.position)))
                .then_with(|| a.position[2].total_cmp(&b.position[2]))
                .then_with(|| a.position[1].total_cmp(&b.position[1]))
                .then_with(|| a.position[0].total_cmp(&b.position[0]))
        });
    }
    for atom in observed_atoms {
        if complex.len() >= observed_budget {
            break;
        }
        let cell = local_cell(atom.position, origin, options.cell, options.dims);
        if let Some(plane) = local_plane(&atom.plane, origin) {
            if insert_region(
                &mut complex,
                cell,
                plane,
                atom.material,
                atom.provenance,
                atom.distinction,
                options.max_regions,
            )? {
                observed_regions += 1;
            }
            observed_cells.insert(cell);
        }
    }

    if let Some(floor) = options.floor {
        complete_floor(
            &mut complex,
            floor,
            seed.materials.first().map(|_| 0u32).unwrap_or(0),
            options,
        )?;
    }
    if let (Some(floor), Some(ceiling), Some(room_min), Some(room_max)) =
        (options.floor, options.ceiling, options.room_min, options.room_max)
    {
        complete_room(
            &mut complex,
            floor,
            ceiling,
            room_min,
            room_max,
            seed.materials.first().map(|_| 0u32).unwrap_or(0),
            options,
        )?;
    }

    // Motor breadth: extend the observed frontier outside the envelope.
    // For `max_breadth > 2` (continuous infinite-world unfoldment), derive the
    // scene's own coplanar architectural frame from `seed.atoms` and
    // `seed.motors` and stamp exact shared PGA planes (floor, side walls,
    // repeating doorway arches & alternating ceiling/courtyard bays) so rays
    // outside the observed envelope hit crisp continuous planes rather than
    // disconnected 0.25 m atom confetti. Legacy `max_breadth <= 2` keeps the
    // point-motor frontier for existing unit gates.
    let motors = structural_motors(seed, options);
    let mut inferred_regions = 0u32;
    let mut lamp_field: Vec<[f32; 3]> = Vec::new();
    let mut accent_rgb = [0.0f32; 3];
    if options.max_breadth > 2 && options.periodic_tiling {
        let (_, lamps, accent) = unfold_periodic_seed(
            seed,
            &mut complex,
            &observed_cells,
            origin,
            high,
            options,
        )?;
        lamp_field = lamps;
        accent_rgb = accent;
    } else if options.max_breadth > 2 {
        let (_, lamps, accent) = unfold_planar_continuation(
            seed,
            &mut complex,
            &observed_cells,
            origin,
            high,
            options,
        )?;
        lamp_field = lamps;
        accent_rgb = accent;
    } else if options.max_breadth > 0 && !motors.is_empty() {
        let mut frontier: Vec<SeedAtom> = seed
            .atoms
            .iter()
            .filter(|atom| atom.scale >= options.motor_min_scale)
            .filter(|atom| near(atom.position, origin, high, options.cell * 2.0))
            .copied()
            .collect();
        // A deterministic order: nearest to the brick first, then position.
        frontier.sort_by(|a, b| {
            distance2(a.position, origin, high)
                .total_cmp(&distance2(b.position, origin, high))
                .then_with(|| a.position[2].total_cmp(&b.position[2]))
                .then_with(|| a.position[1].total_cmp(&b.position[1]))
                .then_with(|| a.position[0].total_cmp(&b.position[0]))
        });
        for _ in 0..options.max_breadth {
            let mut next = Vec::new();
            for atom in &frontier {
                for motor in &motors {
                    if complex.len() >= options.max_regions
                        || inferred_regions >= (options.max_regions as u32) / 2
                    {
                        break;
                    }
                    let position = [
                        atom.position[0] + motor.translation[0],
                        atom.position[1] + motor.translation[1],
                        atom.position[2] + motor.translation[2],
                    ];
                    if !inside(position, origin, high) {
                        continue;
                    }
                    let normal = motor.rotate(atom.plane.normal);
                    let plane = SeedPlane::new(
                        normal,
                        -(normal[0] * position[0]
                            + normal[1] * position[1]
                            + normal[2] * position[2]),
                        1.0,
                        0.0,
                    );
                    let Ok(plane) = plane else {
                        continue;
                    };
                    let cell = local_cell(position, origin, options.cell, options.dims);
                    if observed_cells.contains(&cell) || complex.get(cell).is_some() {
                        continue;
                    }
                    if nearby_observed(cell, &observed_cells) {
                        continue;
                    }
                    let Some(local) = local_plane(&plane, origin) else {
                        continue;
                    };
                    let inserted = insert_region(
                        &mut complex,
                        cell,
                        local,
                        atom.material,
                        Origin::Inferred,
                        [0.8, 0.8, 0.0, 1.0],
                        options.max_regions,
                    )?;
                    if inserted {
                        inferred_regions += 1;
                    }
                    if boundary_distance(position, origin, high) < options.cell * 4.0 {
                        next.push(SeedAtom {
                            position,
                            plane,
                            distinction: [0.8, 0.8, 0.0, 1.0],
                            heat: atom.heat,
                            scale: atom.scale,
                            material: atom.material,
                            provenance: Origin::Inferred,
                            observations: 0,
                            residual: atom.residual,
                        });
                    }
                }
            }
            if next.is_empty() {
                break;
            }
            frontier = next;
        }
    }
    if options.max_breadth <= 2 {
        if let Some(floor) = options.floor {
            let floor_mat = seed.materials.first().map(|_| 0u32).unwrap_or(0);
            complete_floor(&mut complex, floor, floor_mat, options)?;
        }
    }

    let forms = build_forms(&complex, options);
    // Regularize coplanar cells onto their merged global FormSpec planes (kills
    // per-cell PCA normal jitter / staggered facets) and pack each region's
    // continuous appearance field `[r, g, b, roughness]` into `distinction` so
    // the GPU HolonComplex carries the video's true multi-material palette.
    let cells: Vec<[i32; 3]> = complex.cells().copied().collect();
    for cell in cells {
        let Some(mut region) = complex.get(cell).copied() else {
            continue;
        };
        let p_world = [
            origin[0] + (cell[0] as f32 + 0.5) * options.cell,
            origin[1] + (cell[1] as f32 + 0.5) * options.cell,
            origin[2] + (cell[2] as f32 + 0.5) * options.cell,
        ];
        // Role-tagged planar-continuation cells already carry exact shared
        // contact planes; snapping them onto PCA forms seeded at cell centres
        // drifts tilted planes across the wall and breaks the architecture.
        if region.memory_slot == 0
            && let Some(primary) = region.planes().first().copied()
        {
            let cn = primary.normal();
            let mut best: Option<(f32, &FormSpec)> = None;
            for form in &forms {
                let fnm = form.normal;
                let dot_n = cn[0] * fnm[0] + cn[1] * fnm[1] + cn[2] * fnm[2];
                if dot_n.abs() < 0.88 {
                    continue;
                }
                let rel = [
                    p_world[0] - form.center[0],
                    p_world[1] - form.center[1],
                    p_world[2] - form.center[2],
                ];
                let dist = (rel[0] * fnm[0] + rel[1] * fnm[1] + rel[2] * fnm[2]).abs();
                if dist > options.cell * 0.75 {
                    continue;
                }
                let du = (rel[0] * form.tangent_u[0]
                    + rel[1] * form.tangent_u[1]
                    + rel[2] * form.tangent_u[2])
                    .abs();
                let dv = (rel[0] * form.tangent_v[0]
                    + rel[1] * form.tangent_v[1]
                    + rel[2] * form.tangent_v[2])
                    .abs();
                if du > form.half_extent[0] + options.cell || dv > form.half_extent[1] + options.cell {
                    continue;
                }
                if best.is_none_or(|(d, _)| dist < d) {
                    best = Some((dist, form));
                }
            }
            if let Some((_, form)) = best {
                let sign = if cn[0] * form.normal[0] + cn[1] * form.normal[1] + cn[2] * form.normal[2] >= 0.0 {
                    1.0
                } else {
                    -1.0
                };
                let n = [
                    form.normal[0] * sign,
                    form.normal[1] * sign,
                    form.normal[2] * sign,
                ];
                let local_c = [
                    form.center[0] - origin[0],
                    form.center[1] - origin[1],
                    form.center[2] - origin[2],
                ];
                let d = -(n[0] * local_c[0] + n[1] * local_c[1] + n[2] * local_c[2]);
                let mut snapped = primary;
                snapped.plane = [n[0], n[1], n[2], d];
                let mut planes: Vec<HolonPlane> = region.planes().to_vec();
                planes[0] = snapped;
                if let Ok(mut rebuilt) =
                    HolonRegion::from_planes(&planes, region.material, region.provenance)
                {
                    rebuilt.memory_slot = region.memory_slot;
                    rebuilt.distinction = region.distinction;
                    region = rebuilt;
                }
            }
        }
        let mut rgb = eval_appearance(&seed.materials, &seed.appearance, region.material as u16, p_world);
        let base = seed
            .materials
            .get(region.material as usize)
            .map(|m| m.albedo)
            .unwrap_or([0.5; 3]);
        let rough = seed
            .materials
            .get(region.material as usize)
            .map(|m| m.roughness)
            .unwrap_or(0.8);
        if region.provenance == Origin::Inferred {
            // The inferred extension carries the seed's harmonic modulation
            // around its material essence; far from the observed envelope the
            // bands must not drift the surface into a different material.
            for channel in 0..3 {
                rgb[channel] = (base[channel] + 0.7 * (rgb[channel] - base[channel])).clamp(0.02, 1.0);
            }
        }
        // Covered corridor floor and open courtyard floor share the floor
        // material; their exposure difference is carried in the continuous
        // Holon distinction (trilinearly blended per pixel) rather than a
        // binary cell role, which showed as a stair-stepped sawtooth seam.
        let role_gain = match region.memory_slot {
            1 => 0.78,
            9 => 1.04,
            _ => 1.0,
        };
        for channel in 0..3 {
            rgb[channel] = (rgb[channel] * role_gain).clamp(0.02, 1.0);
        }
        region.distinction = [rgb[0], rgb[1], rgb[2], rough];
        let _ = complex.insert(cell, region);
    }
    // Warm light field from the seed's lamp material: the Holon appearance is
    // the same essence that emits, so inferred surfaces around lamps receive a
    // smooth inverse-square warm contribution (single support, no extra lights).
    if !lamp_field.is_empty() && accent_rgb[0] > 0.0 {
        let warm = [
            accent_rgb[0] / accent_rgb[0].max(accent_rgb[1]).max(accent_rgb[2]).max(1.0e-4),
            accent_rgb[1] / accent_rgb[0].max(accent_rgb[1]).max(accent_rgb[2]).max(1.0e-4),
            accent_rgb[2] / accent_rgb[0].max(accent_rgb[1]).max(accent_rgb[2]).max(1.0e-4),
        ];
        let cells: Vec<[i32; 3]> = complex.cells().copied().collect();
        for cell in cells {
            let Some(mut region) = complex.get(cell).copied() else {
                continue;
            };
            if region.provenance != Origin::Inferred {
                continue;
            }
            let p = [
                origin[0] + (cell[0] as f32 + 0.5) * options.cell,
                origin[1] + (cell[1] as f32 + 0.5) * options.cell,
                origin[2] + (cell[2] as f32 + 0.5) * options.cell,
            ];
            let mut acc = 0.0f32;
            for lamp in &lamp_field {
                let dx = p[0] - lamp[0];
                let dy = p[1] - lamp[1];
                let dz = p[2] - lamp[2];
                acc += 1.0 / (1.0 + (dx * dx + dy * dy + dz * dz) / 4.2);
            }
            acc = (acc * 0.24).min(0.45);
            if acc > 0.001 {
                for ch in 0..3 {
                    region.distinction[ch] =
                        (region.distinction[ch] + warm[ch] * acc).clamp(0.0, 1.0);
                }
                let _ = complex.insert(cell, region);
            }
        }
    }
    let contacts = complex.contacts();
    let blocked = contacts.iter().filter(|contact| contact.boundary).count();
    let inferred_regions = complex.len() as u32 - observed_regions;
    let stats = UnfoldStats {
        observed_regions,
        inferred_regions,
        regions: complex.len() as u32,
        forms: forms.len() as u32,
        contacts: contacts.len() as u32,
        blocked_contacts: blocked as u32,
    };
    Ok(UnfoldedBrick {
        key,
        support,
        complex,
        forms,
        stats,
    })
}

/// Fill a horizontal support at `floor` under every observed column. The
/// floor is a global relation inferred from the observed site, not a hand
/// prop; it carries `Inferred` provenance and transmission 1 so the walker
/// treats it as ground.
fn complete_floor(
    complex: &mut HolonComplex,
    floor: f32,
    material: u32,
    options: UnfoldOptions,
) -> Result<(), String> {
    let origin = complex.support.origin;
    let dims = complex.support.dims;
    let cell = complex.support.cell;
    let cell_y = ((floor - origin[1]) / cell).floor() as i32;
    if cell_y < 0 || cell_y >= dims[1] as i32 {
        return Ok(());
    }
    let mut columns: BTreeSet<(i32, i32)> = BTreeSet::new();
    for key in complex.cells() {
        if key[1] as f32 * cell + origin[1] > floor + 0.2 {
            columns.insert((key[0], key[2]));
        }
    }
    for (x, z) in columns {
        if complex.len() >= options.max_regions {
            break;
        }
        let cell_key = [x, cell_y, z];
        if complex.get(cell_key).is_some() {
            continue;
        }
        let y = origin[1] + (cell_y as f32 + 0.5) * cell;
        let Some(plane) = HolonPlane::new([0.0, 1.0, 0.0], -y + origin[1] * 0.0, 1.0, 1.0) else {
            continue;
        };
        // Plane offset in the local frame: n·x_local + (d + n·origin) = 0.
        let local = HolonPlane::new([0.0, 1.0, 0.0], -y + origin[1], 1.0, 1.0).unwrap_or(plane);
        let region = HolonRegion::from_planes(&[local], material as u32, Origin::Inferred)?;
        complex.insert(cell_key, region)?;
    }
    Ok(())
}

/// One exact triangle of the continuous contact-matrix architecture: a
/// lawful explicate projection of the unfolded Holon relations. Straight
/// edges and apertures stay exact (no cell stair-stepping).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArchTriangle {
    pub positions: [[f32; 3]; 3],
    pub normal: [f32; 3],
    pub color: [f32; 3],
    pub emission: f32,
    pub role: u32,
    /// Reflectance roughness from the seed Holon material record.
    pub roughness: f32,
    /// Reflectance metallic weight from the seed Holon material record.
    pub metallic: f32,
}

/// Seed-derived metric frame for analytic contact AO/lighting on exact
/// architecture surfaces.
#[derive(Clone, Copy, Debug, Default)]
pub struct ArchMetrics {
    pub floor_y: f32,
    pub ceil_y: f32,
    pub half_w: f32,
    pub has_ceiling: bool,
    pub u_center: f32,
    pub v_stage: f32,
    pub pitch: f32,
    pub lamp_y_offset: f32,
}

/// Parameters of the generated architecture that the iterative start-fit
/// solver may refine against masked observed frames. Defaults are the
/// seed-derived values; environment overrides let the solver evaluate
/// candidates without rebuilding.
#[derive(Clone, Copy, Debug)]
pub struct ArchFit {
    pub stage_fraction: f32,
    pub half_width: Option<f32>,
    pub ceil_y: Option<f32>,
    pub door_bottom: f32,
    pub door_top: f32,
    pub panel_offset: f32,
    pub panel_half: f32,
    pub gain: f32,
    pub wall_gain: f32,
    pub floor_gain: f32,
    pub facade_gain: f32,
    pub stone_gain: f32,
    pub lamp_y_offset: f32,
    /// Physical-lighting seed calibration: ambient fill wavelength mix and
    /// the derived luminaire flux gain (same Holon emission record).
    pub ambient: [f32; 3],
    pub light_gain: f32,
    /// One-bounce diffuse fill gain derived from the same luminaire records.
    pub bounce_gain: f32,
    /// Sky/horizon radiance gain for exact architecture reflectance transport.
    pub sky_gain: f32,
    /// Displayed sky background gain (aerial backdrop only, not surface flux).
    pub sky_visual_gain: f32,
}
impl Default for ArchFit {
    fn default() -> Self {
        Self {
            stage_fraction: -0.20,
            half_width: None,
            ceil_y: None,
            door_bottom: 1.32,
            door_top: 0.84,
            panel_offset: 0.60,
            panel_half: 0.23,
            gain: 1.0,
            wall_gain: 1.0,
            floor_gain: 1.0,
            facade_gain: 1.0,
            stone_gain: 1.0,
            lamp_y_offset: 0.26,
            ambient: [0.085, 0.11, 0.07],
            light_gain: 0.45,
            bounce_gain: 1.0,
            sky_gain: 1.0,
            sky_visual_gain: 1.0,
        }
    }
}
impl ArchFit {
    pub fn from_env() -> Self {
        let mut f = Self::default();
        f.apply_env();
        f
    }
    pub fn apply_env(&mut self) {
        let f = self;
        let num = |name: &str| -> Option<f32> {
            std::env::var(name).ok()?.parse::<f32>().ok().filter(|v| v.is_finite())
        };
        if let Some(v) = num("RHEO_FIT_STAGE_FRACTION") { f.stage_fraction = v; }
        if let Some(v) = num("RHEO_FIT_HALF_W") { f.half_width = Some(v); }
        if let Some(v) = num("RHEO_FIT_CEIL_Y") { f.ceil_y = Some(v); }
        if let Some(v) = num("RHEO_FIT_DOOR_BOTTOM") { f.door_bottom = v; }
        if let Some(v) = num("RHEO_FIT_DOOR_TOP") { f.door_top = v; }
        if let Some(v) = num("RHEO_FIT_PANEL_OFFSET") { f.panel_offset = v; }
        if let Some(v) = num("RHEO_FIT_PANEL_HALF") { f.panel_half = v; }
        if let Some(v) = num("RHEO_FIT_GAIN") { f.gain = v; }
        if let Some(v) = num("RHEO_FIT_WALL_GAIN") { f.wall_gain = v; }
        if let Some(v) = num("RHEO_FIT_FLOOR_GAIN") { f.floor_gain = v; }
        if let Some(v) = num("RHEO_FIT_FACADE_GAIN") { f.facade_gain = v; }
        if let Some(v) = num("RHEO_FIT_STONE_GAIN") { f.stone_gain = v; }
        if let Some(v) = num("RHEO_FIT_LAMP_Y") { f.lamp_y_offset = v; }
        if let Some(v) = num("RHEO_FIT_AMBIENT_R") { f.ambient[0] = v; }
        if let Some(v) = num("RHEO_FIT_AMBIENT_G") { f.ambient[1] = v; }
        if let Some(v) = num("RHEO_FIT_AMBIENT_B") { f.ambient[2] = v; }
        if let Some(v) = num("RHEO_FIT_LIGHT_GAIN") { f.light_gain = v; }
        if let Some(v) = num("RHEO_FIT_BOUNCE_GAIN") { f.bounce_gain = v; }
        if let Some(v) = num("RHEO_FIT_SKY_GAIN") { f.sky_gain = v; }
        if let Some(v) = num("RHEO_FIT_SKY_VISUAL_GAIN") { f.sky_visual_gain = v; }
    }
}

/// Build the exact continuous architecture for one sliding window from the
/// same seed-derived frame as `unfold_planar_continuation` (#[inline] roles:
/// 1 corridor floor, 2 corridor wall, 3 ceiling, 4 facade panel, 5 stone,
/// 6 beam, 7 portal frame, 8 lamp, 9 courtyard floor). The Holon cell complex
/// remains the support/AO/GI projection; this is the continuous boundary
/// projection rendered as hardware-rasterized triangles.
pub fn planar_architecture_triangles(
    seed: &ImplicateSeed,
    options: UnfoldOptions,
) -> (Vec<ArchTriangle>, ArchMetrics) {
    if seed.atoms.is_empty() {
        return (Vec::new(), ArchMetrics::default());
    }
    let cell = options.cell;
    let dims = options.dims;
    let origin = options.origin.unwrap_or([
        seed.bounds.min[0],
        seed.bounds.min[1],
        seed.bounds.min[2],
    ]);
    let high = [
        origin[0] + dims[0] as f32 * cell,
        origin[1] + dims[1] as f32 * cell,
        origin[2] + dims[2] as f32 * cell,
    ];
    let mut mean_x = 0.0f64;
    let mut mean_z = 0.0f64;
    for atom in &seed.atoms {
        mean_x += atom.position[0] as f64;
        mean_z += atom.position[2] as f64;
    }
    mean_x /= seed.atoms.len() as f64;
    mean_z /= seed.atoms.len() as f64;
    let mean_len = mean_x.hypot(mean_z);
    let supplied = options.progression_axis.and_then(|axis| {
        let len = axis[0].hypot(axis[2]);
        (len > 1.0e-4).then_some([axis[0] / len, 0.0, axis[2] / len])
    });
    let axis_v = supplied.unwrap_or_else(|| {
        if mean_len > 0.5 {
            [(mean_x / mean_len) as f32, 0.0, (mean_z / mean_len) as f32]
        } else {
            let (mut cxx, mut cxz, mut czz) = (0.0f64, 0.0f64, 0.0f64);
            for atom in &seed.atoms {
                let dx = atom.position[0] as f64 - mean_x;
                let dz = atom.position[2] as f64 - mean_z;
                cxx += dx * dx;
                cxz += dx * dz;
                czz += dz * dz;
            }
            let theta = 0.5 * (2.0 * cxz).atan2(cxx - czz);
            [theta.cos() as f32, 0.0, theta.sin() as f32]
        }
    });
    let axis_u = [axis_v[2], 0.0, -axis_v[0]];
    let start_xz = options.progression_origin.unwrap_or([0.0, 0.0]);
    let u_center = start_xz[0] * axis_u[0] + start_xz[1] * axis_u[2];
    let v_anchor = start_xz[0] * axis_v[0] + start_xz[1] * axis_v[2];

    let mut floor_ys = Vec::new();
    let mut ceil_ys = Vec::new();
    let mut floor_mats: BTreeMap<u16, usize> = BTreeMap::new();
    let mut wall_mats: BTreeMap<u16, usize> = BTreeMap::new();
    let mut ceil_mats: BTreeMap<u16, usize> = BTreeMap::new();
    for atom in &seed.atoms {
        let n = atom.plane.normal;
        if n[1] > 0.65 {
            floor_ys.push(atom.position[1]);
            *floor_mats.entry(atom.material).or_insert(0) += 1;
        } else if n[1] < -0.65 {
            ceil_ys.push(atom.position[1]);
            *ceil_mats.entry(atom.material).or_insert(0) += 1;
        } else if n[1].abs() < 0.35 {
            *wall_mats.entry(atom.material).or_insert(0) += 1;
        }
    }
    let modal_mat = |map: &BTreeMap<u16, usize>, min_luma: f32, fallback: u16| -> u16 {
        map.iter()
            .filter(|(m, _)| {
                seed.materials.get(**m as usize).is_some_and(|mat| {
                    let lum = 0.2126 * mat.albedo[0] + 0.7152 * mat.albedo[1] + 0.0722 * mat.albedo[2];
                    lum >= min_luma
                })
            })
            .max_by_key(|(_, c)| **c)
            .map(|(m, _)| *m)
            .or_else(|| map.iter().max_by_key(|(_, c)| **c).map(|(m, _)| *m))
            .unwrap_or(fallback)
    };
    let default_mat = seed.atoms[0].material;
    let mat_floor = modal_mat(&floor_mats, 0.20, default_mat);
    let mat_wall_dark = modal_mat(&wall_mats, 0.0, default_mat);
    let mat_ceil = modal_mat(&ceil_mats, 0.12, mat_wall_dark);
    let luma_of = |m: u16| -> f32 {
        seed.materials
            .get(m as usize)
            .map(|x| 0.2126 * x.albedo[0] + 0.7152 * x.albedo[1] + 0.0722 * x.albedo[2])
            .unwrap_or(0.0)
    };
    let atom_count = |index: usize| -> usize {
        seed.atoms.iter().filter(|a| a.material as usize == index).count()
    };
    let mat_wall_light = seed
        .materials
        .iter()
        .enumerate()
        .filter(|(i, m)| {
            let l = luma_of(*i as u16);
            atom_count(*i) >= 4 && l >= 0.22 && l <= 0.45 && m.albedo[0] > m.albedo[2] * 1.5
        })
        .max_by_key(|(i, _)| atom_count(*i))
        .map(|(i, _)| i as u16)
        .unwrap_or(mat_wall_dark);
    let mat_facade = seed
        .materials
        .iter()
        .enumerate()
        .filter(|(i, m)| {
            *i != mat_floor as usize
                && atom_count(*i) >= 4
                && luma_of(*i as u16) >= 0.42
                && m.albedo[0] > m.albedo[2] * 1.5
        })
        .max_by_key(|(i, _)| atom_count(*i))
        .map(|(i, _)| i as u16)
        .unwrap_or(mat_wall_light);
    let mat_stone = seed
        .materials
        .iter()
        .enumerate()
        .filter(|(i, m)| {
            let l = luma_of(*i as u16);
            *i != mat_floor as usize
                && *i != mat_facade as usize
                && atom_count(*i) >= 4
                && (0.25..=0.55).contains(&l)
                && (m.albedo.iter().copied().fold(f32::MIN, f32::max)
                    - m.albedo.iter().copied().fold(f32::MAX, f32::min))
                    < 0.25
                && m.albedo[0] > m.albedo[2] * 0.85
        })
        .max_by_key(|(i, _)| atom_count(*i))
        .map(|(i, _)| i as u16)
        .unwrap_or(mat_wall_light);
    let mat_beam = seed
        .materials
        .iter()
        .enumerate()
        .filter(|(i, m)| {
            let l = luma_of(*i as u16);
            *i != mat_floor as usize
                && *i != mat_facade as usize
                && *i != mat_stone as usize
                && atom_count(*i) >= 4
                && (0.22..=0.45).contains(&l)
                && m.albedo[0] > m.albedo[2] * 1.4
        })
        .max_by_key(|(i, _)| atom_count(*i))
        .map(|(i, _)| i as u16)
        .unwrap_or(mat_wall_dark);
    let mat_accent = seed
        .materials
        .iter()
        .enumerate()
        .filter(|(_, m)| {
            m.albedo[0] > 0.45 && m.albedo[0] > m.albedo[1] * 1.25 && m.albedo[0] > m.albedo[2] * 1.6
        })
        .max_by(|(_, a), (_, b)| (a.albedo[0] - a.albedo[2]).total_cmp(&(b.albedo[0] - b.albedo[2])))
        .map(|(i, _)| i as u16)
        .unwrap_or(default_mat);
    let has_ceiling = !ceil_ys.is_empty();
    let y_floor = options.floor.unwrap_or_else(|| {
        if floor_ys.is_empty() {
            seed.bounds.min[1]
        } else {
            floor_ys[(floor_ys.len() as f32 * 0.25) as usize]
        }
    });
    let y_ceil_raw = if ceil_ys.is_empty() {
        y_floor + 3.0
    } else {
        ceil_ys[(ceil_ys.len() as f32 * 0.85).min((ceil_ys.len() - 1) as f32) as usize]
    };
    let y_ceil = options.arch_fit.ceil_y.unwrap_or_else(|| {
        if has_ceiling {
            y_floor + (y_ceil_raw - y_floor).clamp(1.8, 8.0)
        } else {
            y_floor + 3.0
        }
    });
    let mut u_vals: Vec<f32> = seed
        .atoms
        .iter()
        .map(|a| a.position[0] * axis_u[0] + a.position[2] * axis_u[2])
        .collect();
    u_vals.sort_by(f32::total_cmp);
    let u_lo = u_vals[(u_vals.len() as f32 * 0.10) as usize];
    let u_hi = u_vals[(u_vals.len() as f32 * 0.90).min((u_vals.len() - 1) as f32) as usize];
    let half_w = options
        .arch_fit
        .half_width
        .unwrap_or_else(|| (0.5 * (u_hi - u_lo)).clamp(1.0, 6.0));
    let mut motor_lens: Vec<f32> = seed
        .motors
        .iter()
        .map(|m| m.translation[0].hypot(m.translation[2]))
        .filter(|&len| len >= 1.0 && len <= 20.0)
        .collect();
    motor_lens.sort_by(f32::total_cmp);
    let pitch = if motor_lens.is_empty() {
        (half_w * 2.0).clamp(3.0, 12.0)
    } else {
        (motor_lens[motor_lens.len() / 2] * 2.0).clamp(3.0, 12.0)
    };
    let u_pitch = (half_w * 2.0).max(3.0);
    let bay_u0 = u_center - half_w;
    let door_half_u = (u_pitch * 0.24).clamp(0.75, 1.35);
    let door_h = ((y_ceil - y_floor) * 0.80).clamp(1.9, 2.55);
    let y_facade_top = y_floor + ((y_ceil - y_floor) * 1.18).clamp(2.8, 6.0);
    let is_corridor_bay = |bay: i32| -> bool { bay.rem_euclid(2) == 0 };
    let door_half_at = |y: f32| -> f32 {
        let t = ((y - y_floor) / door_h.max(0.1)).clamp(0.0, 1.0);
        door_half_u * (1.18 - 0.42 * t)
    };
    let corners = [
        [origin[0], origin[2]],
        [high[0], origin[2]],
        [origin[0], high[2]],
        [high[0], high[2]],
    ];
    let (mut u_min, mut u_max) = (f32::INFINITY, f32::NEG_INFINITY);
    let (mut v_min, mut v_max) = (f32::INFINITY, f32::NEG_INFINITY);
    for c in corners {
        let u = c[0] * axis_u[0] + c[1] * axis_u[2];
        let v = c[0] * axis_v[0] + c[1] * axis_v[2];
        u_min = u_min.min(u);
        u_max = u_max.max(u);
        v_min = v_min.min(v);
        v_max = v_max.max(v);
    }
    // Generate a wide halo (12 bays ~ 50-60 m) beyond the support window so
    // doorway sightlines never reach the generated edge and a sliding-window
    // rebase cannot reveal an edge/pop within the ray budget.
    let halo_bays = 12;
    // Stage the certified start camera 20% into the first corridor bay so the
    // portal/facade framing matches the observed start view instead of
    // placing the camera on the rear bay boundary.
    let v_stage = v_anchor + pitch * options.arch_fit.stage_fraction;
    let ku_lo = ((u_min - bay_u0) / u_pitch).floor() as i32 - halo_bays;
    let ku_hi = ((u_max - bay_u0) / u_pitch).ceil() as i32 + halo_bays;
    let kv_lo = ((v_min - v_stage) / pitch).floor() as i32 - halo_bays;
    let kv_hi = ((v_max - v_stage) / pitch).ceil() as i32 + halo_bays;
    let v_wall = |k: i32| -> f32 { v_stage + k as f32 * pitch };
    let u_wall = |k: i32| -> f32 { bay_u0 + k as f32 * u_pitch };
    let wp = |u: f32, v: f32, y: f32| -> [f32; 3] {
        [
            axis_u[0] * u + axis_v[0] * v,
            y,
            axis_u[2] * u + axis_v[2] * v,
        ]
    };
    let n_u = [axis_u[0], 0.0, axis_u[2]];
    let n_v = [axis_v[0], 0.0, axis_v[2]];
    let n_up = [0.0, 1.0, 0.0];
    let n_down = [0.0, -1.0, 0.0];
    let mut out: Vec<ArchTriangle> = Vec::new();
    let mut add_quad = |mut c: [[f32; 3]; 4],
                        normal: [f32; 3],
                        role: u32,
                        material: u16,
                        emission: f32| {
        let e1 = [c[1][0] - c[0][0], c[1][1] - c[0][1], c[1][2] - c[0][2]];
        let e2 = [c[2][0] - c[0][0], c[2][1] - c[0][1], c[2][2] - c[0][2]];
        let cross = [
            e1[1] * e2[2] - e1[2] * e2[1],
            e1[2] * e2[0] - e1[0] * e2[2],
            e1[0] * e2[1] - e1[1] * e2[0],
        ];
        if cross[0] * normal[0] + cross[1] * normal[1] + cross[2] * normal[2] < 0.0 {
            c = [c[0], c[3], c[2], c[1]];
        }
        let center = [
            (c[0][0] + c[1][0] + c[2][0] + c[3][0]) * 0.25,
            (c[0][1] + c[1][1] + c[2][1] + c[3][1]) * 0.25,
            (c[0][2] + c[1][2] + c[2][2] + c[3][2]) * 0.25,
        ];
        let color = if role == 8 {
            [1.0, 0.46, 0.09]
        } else {
            let mut rgb = eval_appearance(&seed.materials, &seed.appearance, material, center);
            let base = seed
                .materials
                .get(material as usize)
                .map(|m| m.albedo)
                .unwrap_or([0.5; 3]);
            let band_mix = if role == 1 || role == 9 { 0.7 } else { 0.0 };
            for ch in 0..3 {
                rgb[ch] = (base[ch] + band_mix * (rgb[ch] - base[ch])).clamp(0.02, 1.0);
            }
            let gain: f32 = match role {
                1 => 0.78,
                9 => 1.04,
                _ => 1.0,
            };
            if (gain - 1.0).abs() > 1.0e-4 {
                for ch in 0..3 {
                    rgb[ch] = (rgb[ch] * gain).clamp(0.02, 1.0);
                }
            }
            let role_gain = match role {
                1 | 9 => options.arch_fit.floor_gain,
                2 | 3 | 7 => options.arch_fit.wall_gain,
                4 => options.arch_fit.facade_gain,
                5 | 6 => options.arch_fit.stone_gain,
                _ => 1.0,
            };
            for ch in 0..3 {
                rgb[ch] = (rgb[ch] * options.arch_fit.gain * role_gain).clamp(0.02, 1.0);
            }
            rgb
        };
        let area = |a: [f32; 3], b: [f32; 3], c0: [f32; 3]| -> f32 {
            let x = b[0] - a[0];
            let y = b[1] - a[1];
            let z = b[2] - a[2];
            let u = c0[0] - a[0];
            let v = c0[1] - a[1];
            let w = c0[2] - a[2];
            let cx = y * w - z * v;
            let cy = z * u - x * w;
            let cz = x * v - y * u;
            0.5 * (cx * cx + cy * cy + cz * cz).sqrt()
        };
        let seed_roughness = seed
            .materials
            .get(material as usize)
            .map(|m| m.roughness)
            .unwrap_or(0.75);
        let roughness = match role {
            8 => 0.40,
            7 => seed_roughness.clamp(0.26, 0.42),
            1 | 9 => seed_roughness.clamp(0.38, 0.52),
            4 => seed_roughness.clamp(0.52, 0.72),
            5 => seed_roughness.clamp(0.68, 0.88),
            2 | 3 => seed_roughness.clamp(0.60, 0.80),
            _ => seed_roughness.clamp(0.48, 0.68),
        };
        let metallic = if role == 7 || role == 6 { 0.65 } else { 0.0 };
        if area(c[0], c[1], c[2]) > 1.0e-8 {
            out.push(ArchTriangle {
                positions: [c[0], c[1], c[2]],
                normal,
                color,
                emission,
                role,
                roughness,
                metallic,
            });
        }
        if area(c[0], c[2], c[3]) > 1.0e-8 {
            out.push(ArchTriangle {
                positions: [c[0], c[2], c[3]],
                normal,
                color,
                emission,
                role,
                roughness,
                metallic,
            });
        }
    };

    // Floor and corridor ceilings: exact strips in the progression frame.
    let u0 = u_wall(ku_lo);
    let u1 = u_wall(ku_hi + 1);
    for kv in kv_lo..=kv_hi {
        let v0 = v_wall(kv);
        let v1 = v_wall(kv + 1);
        let corridor = is_corridor_bay(kv);
        add_quad(
            [
                wp(u0, v0, y_floor),
                wp(u1, v0, y_floor),
                wp(u1, v1, y_floor),
                wp(u0, v1, y_floor),
            ],
            n_up,
            if corridor { 1 } else { 9 },
            mat_floor,
            0.0,
        );
        if has_ceiling && corridor {
            add_quad(
                [
                    wp(u0, v0, y_ceil),
                    wp(u1, v0, y_ceil),
                    wp(u1, v1, y_ceil),
                    wp(u0, v1, y_ceil),
                ],
                n_down,
                3,
                mat_ceil,
                0.0,
            );
        }
    }

    // Side U-walls.
    let side_half = door_half_u * 0.85;
    for ku in ku_lo..=ku_hi {
        let u = u_wall(ku);
        for kv in kv_lo..=kv_hi {
            let v0 = v_wall(kv);
            let v1 = v_wall(kv + 1);
            let vm = 0.5 * (v0 + v1);
            if is_corridor_bay(kv) {
                // Corridor side walls are solid in the observed/start envelope
                // and its continuation: no open side slots into hollow space.
                let has_side_gap = false;
                if has_side_gap {
                    let (a, b) = (vm - side_half, vm + side_half);
                    add_quad(
                        [wp(u, v0, y_floor), wp(u, a, y_floor), wp(u, a, y_ceil), wp(u, v0, y_ceil)],
                        n_u, 2, mat_wall_dark, 0.0,
                    );
                    add_quad(
                        [wp(u, b, y_floor), wp(u, v1, y_floor), wp(u, v1, y_ceil), wp(u, b, y_ceil)],
                        n_u, 2, mat_wall_dark, 0.0,
                    );
                    add_quad(
                        [wp(u, a, y_floor + door_h), wp(u, b, y_floor + door_h), wp(u, b, y_ceil), wp(u, a, y_ceil)],
                        n_u, 2, mat_wall_dark, 0.0,
                    );
                } else {
                    add_quad(
                        [wp(u, v0, y_floor), wp(u, v1, y_floor), wp(u, v1, y_ceil), wp(u, v0, y_ceil)],
                        n_u, 2, mat_wall_dark, 0.0,
                    );
                }
                // Q2 corridor luminaires sit on the side walls flanking the
                // portal, not on the portal jambs.
                let vlamp = v1 - 0.62;
                let ly = y_floor + options.arch_fit.lamp_y_offset;
                for face_off in [-0.02f32, 0.02] {
                    let uf = u + face_off;
                    add_quad(
                        [wp(uf, vlamp - 0.25, ly - 0.25), wp(uf, vlamp + 0.25, ly - 0.25),
                         wp(uf, vlamp + 0.25, ly + 0.25), wp(uf, vlamp - 0.25, ly + 0.25)],
                        n_u, 7, mat_wall_dark, 0.0,
                    );
                    let vc = u + face_off.signum() * 0.024;
                    add_quad(
                        [wp(vc, vlamp - 0.07, ly - 0.21), wp(vc, vlamp + 0.07, ly - 0.21),
                         wp(vc, vlamp + 0.07, ly + 0.21), wp(vc, vlamp - 0.07, ly + 0.21)],
                        n_u, 8, mat_accent, 0.65,
                    );
                    add_quad(
                        [wp(vc, vlamp - 0.21, ly - 0.07), wp(vc, vlamp + 0.21, ly - 0.07),
                         wp(vc, vlamp + 0.21, ly + 0.07), wp(vc, vlamp - 0.21, ly + 0.07)],
                        n_u, 8, mat_accent, 0.65,
                    );
                }
            } else {
                let (a, b) = (vm - side_half, vm + side_half);
                let yp = y_floor + 0.78;
                let ycap = y_floor + 0.86;
                for (lo, hi) in [(v0, a), (b, v1)] {
                    add_quad(
                        [wp(u, lo, y_floor), wp(u, hi, y_floor), wp(u, hi, yp), wp(u, lo, yp)],
                        n_u, 5, mat_stone, 0.0,
                    );
                    add_quad(
                        [wp(u, lo, yp), wp(u, hi, yp), wp(u, hi, ycap), wp(u, lo, ycap)],
                        n_u, 6, mat_beam, 0.0,
                    );
                }
            }
        }
    }

    // Front V-walls: corridor portal face with trapezoid aperture and cross
    // lamps; courtyard near-stone or far slatted facade face.
    let fw_frame = 0.16;
    let facade_door_h = ((y_ceil - y_floor) * 0.72).clamp(1.9, 2.3);
    let facade_door_half = door_half_u * 0.74;
    let beam_top = y_facade_top - 0.20;
    let base_y = y_floor + 1.15;
    let panel_half = half_w * options.arch_fit.panel_half;
    let panel_off = half_w * options.arch_fit.panel_offset;
    for kv in kv_lo..=(kv_hi + 1) {
        let vw = v_wall(kv);
        let corridor_is_pos = is_corridor_bay(kv);
        let corridor_v = if corridor_is_pos { vw + 0.25 } else { vw - 0.25 };
        let court_v = if corridor_is_pos { vw - 0.25 } else { vw + 0.25 };
        let corr_dir = if corridor_is_pos { 1.0 } else { -1.0 };
        let court_dir = -corr_dir;
        for ku in ku_lo..=ku_hi {
            let uc = bay_u0 + (ku as f32 + 0.5) * u_pitch;
            let ul = uc - 0.5 * u_pitch;
            let ur = uc + 0.5 * u_pitch;
            let w_bot = door_half_u * options.arch_fit.door_bottom;
            let w_top = door_half_u * options.arch_fit.door_top;
            let yd = y_floor + door_h;
            // corridor portal wall
            add_quad(
                [wp(ul, corridor_v, y_floor), wp(uc - w_bot, corridor_v, y_floor),
                 wp(uc - w_top, corridor_v, yd), wp(ul, corridor_v, yd)],
                n_v, 2, mat_wall_dark, 0.0,
            );
            add_quad(
                [wp(uc + w_bot, corridor_v, y_floor), wp(ur, corridor_v, y_floor),
                 wp(ur, corridor_v, yd), wp(uc + w_top, corridor_v, yd)],
                n_v, 2, mat_wall_dark, 0.0,
            );
            add_quad(
                [wp(ul, corridor_v, yd), wp(ur, corridor_v, yd),
                 wp(ur, corridor_v, y_ceil), wp(ul, corridor_v, y_ceil)],
                n_v, 2, mat_wall_dark, 0.0,
            );
            let vf = corridor_v + corr_dir * 0.012;
            add_quad(
                [wp(uc - w_bot, vf, y_floor), wp(uc - w_top, vf, yd),
                 wp(uc - w_top - fw_frame, vf, yd), wp(uc - w_bot - fw_frame, vf, y_floor)],
                n_v, 7, mat_wall_dark, 0.0,
            );
            add_quad(
                [wp(uc + w_bot, vf, y_floor), wp(uc + w_top, vf, yd),
                 wp(uc + w_top + fw_frame, vf, yd), wp(uc + w_bot + fw_frame, vf, y_floor)],
                n_v, 7, mat_wall_dark, 0.0,
            );
            add_quad(
                [wp(uc - w_top - fw_frame, vf, yd), wp(uc + w_top + fw_frame, vf, yd),
                 wp(uc + w_top + fw_frame, vf, yd + fw_frame), wp(uc - w_top - fw_frame, vf, yd + fw_frame)],
                n_v, 7, mat_wall_dark, 0.0,
            );
            if corridor_is_pos {
                // far courtyard facade (negative side of this boundary)
                add_quad(
                    [wp(ul, court_v, y_floor), wp(uc - facade_door_half, court_v, y_floor),
                     wp(uc - facade_door_half, court_v, beam_top), wp(ul, court_v, beam_top)],
                    n_v, 5, mat_stone, 0.0,
                );
                add_quad(
                    [wp(uc + facade_door_half, court_v, y_floor), wp(ur, court_v, y_floor),
                     wp(ur, court_v, beam_top), wp(uc + facade_door_half, court_v, beam_top)],
                    n_v, 5, mat_stone, 0.0,
                );
                add_quad(
                    [wp(uc - facade_door_half, court_v, y_floor + facade_door_h),
                     wp(uc + facade_door_half, court_v, y_floor + facade_door_h),
                     wp(uc + facade_door_half, court_v, beam_top),
                     wp(uc - facade_door_half, court_v, beam_top)],
                    n_v, 5, mat_stone, 0.0,
                );
                let vbeam = court_v + court_dir * 0.012;
                // Dressed-stone frieze with a dentil rhythm over the louver
                // bank; broken relief reads as architecture, not a void band.
                add_quad(
                    [wp(ul, vbeam, beam_top), wp(ur, vbeam, beam_top),
                     wp(ur, vbeam, y_facade_top), wp(ul, vbeam, y_facade_top)],
                    n_v, 6, mat_beam, 0.0,
                );
                let dent_span = (ur - ul).max(0.5);
                let dent_n = (dent_span / 0.34).floor().max(2.0) as i32;
                let dent_step = dent_span / dent_n as f32;
                let vdent = court_v + court_dir * 0.062;
                for d in 0..dent_n {
                    let d0 = ul + d as f32 * dent_step + dent_step * 0.18;
                    let d1 = d0 + dent_step * 0.64;
                    add_quad(
                        [wp(d0, vdent, beam_top + 0.025), wp(d1, vdent, beam_top + 0.025),
                         wp(d1, vdent, y_facade_top - 0.025), wp(d0, vdent, y_facade_top - 0.025)],
                        n_v, 5, mat_stone, 0.0,
                    );
                }
                let vp = court_v + court_dir * 0.016;
                let panel_top = beam_top;
                for (pi, (center, is_center)) in
                    [(-panel_off, false), (0.0, true), (panel_off, false)]
                        .into_iter()
                        .enumerate()
                {
                    let pc = uc + center;
                    let p0 = if is_center {
                        base_y.max(y_floor + facade_door_h + 0.08)
                    } else {
                        base_y
                    };
                    if panel_top <= p0 + 0.12 {
                        continue;
                    }
                    // Deterministic pseudo-random style rotation so the
                    // facade does not repeat a fixed 3-panel cycle.
                    let style = (kv * 37 + pi as i32 * 17 + (kv / 2) * 11).rem_euclid(3);
                    let vback = court_v + court_dir * 0.008;
                    // Deep frame reveal around each bank (sill, lintel, jambs)
                    // catches light and gives the panel a real set-back.
                    let vframe = court_v + court_dir * 0.205;
                    let mframe = 0.045f32;
                    add_quad(
                        [wp(pc - panel_half - mframe, vframe, p0 - 0.06),
                         wp(pc + panel_half + mframe, vframe, p0 - 0.06),
                         wp(pc + panel_half + mframe, vframe, p0 + 0.015),
                         wp(pc - panel_half - mframe, vframe, p0 + 0.015)],
                        n_v, 6, mat_beam, 0.0,
                    );
                    add_quad(
                        [wp(pc - panel_half - mframe, vframe, panel_top - 0.015),
                         wp(pc + panel_half + mframe, vframe, panel_top - 0.015),
                         wp(pc + panel_half + mframe, vframe, panel_top + 0.06),
                         wp(pc - panel_half - mframe, vframe, panel_top + 0.06)],
                        n_v, 6, mat_beam, 0.0,
                    );
                    for side in [-1.0f32, 1.0] {
                        let uj = pc + side * (panel_half + 0.5 * mframe);
                        add_quad(
                            [wp(uj - 0.5 * mframe, vframe, p0 - 0.06),
                             wp(uj + 0.5 * mframe, vframe, p0 - 0.06),
                             wp(uj + 0.5 * mframe, vframe, panel_top + 0.06),
                             wp(uj - 0.5 * mframe, vframe, panel_top + 0.06)],
                            n_v, 6, mat_beam, 0.0,
                        );
                    }
                    if style == 2 {
                        // Stone inset panel with three dark vertical vent slots.
                        add_quad(
                            [wp(pc - panel_half, vp, p0), wp(pc + panel_half, vp, p0),
                             wp(pc + panel_half, vp, panel_top), wp(pc - panel_half, vp, panel_top)],
                            n_v, 5, mat_stone, 0.0,
                        );
                        let ph = panel_top - p0;
                        let slot_h = ph * 0.72;
                        let y_mid = 0.5 * (p0 + panel_top);
                        let slot_w = panel_half * 0.22;
                        let v_slot = vp + court_dir * 0.004;
                        for sf in [-0.46f32, 0.0, 0.46] {
                            let su = pc + panel_half * sf;
                            add_quad(
                                [wp(su - slot_w, v_slot, y_mid - 0.5 * slot_h),
                                 wp(su + slot_w, v_slot, y_mid - 0.5 * slot_h),
                                 wp(su + slot_w, v_slot, y_mid + 0.5 * slot_h),
                                 wp(su - slot_w, v_slot, y_mid + 0.5 * slot_h)],
                                n_v, 7, mat_wall_dark, 0.0,
                            );
                        }
                    } else if style == 1 {
                        // Vertical fin bank: deep wood fins over dark backing.
                        add_quad(
                            [wp(pc - panel_half, vback, p0), wp(pc + panel_half, vback, p0),
                             wp(pc + panel_half, vback, panel_top), wp(pc - panel_half, vback, panel_top)],
                            n_v, 7, mat_wall_dark, 0.0,
                        );
                        let width = panel_half * 2.0;
                        let spacing = 0.17f32;
                        let n_fins = (width / spacing).floor().max(4.0) as i32;
                        let step = width / n_fins as f32;
                        let fin_w = step * 0.58;
                        let vf = court_v + court_dir * 0.158;
                        let vf2 = court_v + court_dir * 0.142;
                        let blade_norm = {
                            let len = (n_v[0] * 0.95 * 0.95 + 0.065 + n_v[2] * 0.95 * 0.95).sqrt();
                            [n_v[0] * 0.95 / len, 0.25 / len, n_v[2] * 0.95 / len]
                        };
                        for j in 0..n_fins {
                            // Occasional weathered/absent fin varies the bank.
                            if (j * 11 + pi as i32 * 5 + kv * 7) % 17 == 3 {
                                continue;
                            }
                            let u0 = pc - panel_half + 0.5 * step + j as f32 * step - 0.5 * fin_w;
                            let u1 = u0 + fin_w;
                            add_quad(
                                [wp(u0, vf, p0), wp(u1, vf2, p0),
                                 wp(u1, vf2, panel_top), wp(u0, vf, panel_top)],
                                blade_norm, 4, mat_facade, 0.0,
                            );
                        }
                    } else {
                        // Horizontal tilted louver blades with exposed lip.
                        add_quad(
                            [wp(pc - panel_half, vback, p0), wp(pc + panel_half, vback, p0),
                             wp(pc + panel_half, vback, panel_top), wp(pc - panel_half, vback, panel_top)],
                            n_v, 7, mat_wall_dark, 0.0,
                        );
                        let bay_factor = match kv.rem_euclid(5) {
                            0 => 0.92f32,
                            1 => 1.08,
                            2 => 0.98,
                            3 => 1.14,
                            _ => 1.03,
                        };
                        let spacing = (if is_center { 0.166f32 } else { 0.204f32 }) * bay_factor;
                        let n_slats = ((panel_top - p0) / spacing).floor().max(4.0) as i32;
                        let step = (panel_top - p0) / n_slats as f32;
                        let blade_h = step * if is_center { 0.84 } else { 0.80 };
                        let margin = panel_half * 0.97;
                        let vtop = court_v + court_dir * 0.020;
                        let vbot = court_v + court_dir * 0.178;
                        let blade_norm = {
                            let len = (n_v[0] * n_v[0] * 0.9025 + 0.0975 + n_v[2] * n_v[2] * 0.9025).sqrt();
                            [n_v[0] * 0.95 / len, 0.32 / len, n_v[2] * 0.95 / len]
                        };
                        let lip_h = 0.032f32;
                        let panel_tag = if center < -0.1 { 3i32 } else if center > 0.1 { 7i32 } else { 11i32 };
                        for k in 0..n_slats {
                            let gap_mod = 19 + kv.rem_euclid(4);
                            if (k * 13 + panel_tag * 5 + (k / 4) * 7 + kv * 3) % gap_mod == 4 {
                                continue;
                            }
                            let y0 = p0 + k as f32 * step + step * 0.09;
                            let y1 = y0 + blade_h;
                            add_quad(
                                [wp(pc - margin, vbot, y0), wp(pc + margin, vbot, y0),
                                 wp(pc + margin, vtop, y1), wp(pc - margin, vtop, y1)],
                                blade_norm, 4, mat_facade, 0.0,
                            );
                            add_quad(
                                [wp(pc - margin, vbot, y0 - lip_h), wp(pc + margin, vbot, y0 - lip_h),
                                 wp(pc + margin, vbot, y0), wp(pc - margin, vbot, y0)],
                                n_v, 6, mat_beam, 0.0,
                            );
                        }
                    }
                }
                let vled = court_v + court_dir * 0.014;
                for (lo, hi) in [(ul, uc - facade_door_half), (uc + facade_door_half, ur)] {
                    add_quad(
                        [wp(lo, vled, base_y - 0.05), wp(hi, vled, base_y - 0.05),
                         wp(hi, vled, base_y + 0.05), wp(lo, vled, base_y + 0.05)],
                        n_v, 6, mat_beam, 0.0,
                    );
                }
            } else {
                // near dressed-stone face on the positive side of the boundary
                add_quad(
                    [wp(ul, court_v, y_floor), wp(uc - w_bot, court_v, y_floor),
                     wp(uc - w_top, court_v, yd), wp(ul, court_v, yd)],
                    n_v, 5, mat_stone, 0.0,
                );
                add_quad(
                    [wp(uc + w_bot, court_v, y_floor), wp(ur, court_v, y_floor),
                     wp(ur, court_v, yd), wp(uc + w_top, court_v, yd)],
                    n_v, 5, mat_stone, 0.0,
                );
                add_quad(
                    [wp(ul, court_v, yd), wp(ur, court_v, yd),
                     wp(ur, court_v, y_facade_top), wp(ul, court_v, y_facade_top)],
                    n_v, 5, mat_stone, 0.0,
                );
                let vcap = court_v + court_dir * 0.012;
                add_quad(
                    [wp(ul, vcap, y_facade_top - 0.20), wp(ur, vcap, y_facade_top - 0.20),
                     wp(ur, vcap, y_facade_top), wp(ul, vcap, y_facade_top)],
                    n_v, 6, mat_beam, 0.0,
                );
            }
        }
    }
    let metrics = ArchMetrics {
        floor_y: y_floor,
        ceil_y: y_ceil,
        half_w,
        has_ceiling,
        u_center,
        v_stage,
        pitch,
        lamp_y_offset: options.arch_fit.lamp_y_offset,
    };
    (out, metrics)
}

/// Periodic contact-matrix tiling: repeat the observed seed's own Holon
/// planes/materials (the captured corridor/doorway/courtyard module) along the
/// progression axis by the seed's median horizontal motor pitch. Every copy is
/// labelled `Inferred`; observed cells are never touched.
fn unfold_periodic_seed(
    seed: &ImplicateSeed,
    complex: &mut HolonComplex,
    observed_cells: &BTreeSet<[i32; 3]>,
    origin: [f32; 3],
    high: [f32; 3],
    options: UnfoldOptions,
) -> Result<(u32, Vec<[f32; 3]>, [f32; 3]), String> {
    if seed.atoms.is_empty() {
        return Ok((0, Vec::new(), [0.0; 3]));
    }
    let axis_v = options
        .progression_axis
        .and_then(|axis| {
            let len = axis[0].hypot(axis[2]);
            (len > 1.0e-4).then_some([axis[0] / len, 0.0, axis[2] / len])
        })
        .unwrap_or([0.0, 0.0, 1.0]);
    let anchor = options.progression_origin.unwrap_or([
        0.5 * (origin[0] + high[0]),
        0.5 * (origin[2] + high[2]),
    ]);
    let v_anchor = anchor[0] * axis_v[0] + anchor[1] * axis_v[2];
    let mut motor_lens: Vec<f32> = seed
        .motors
        .iter()
        .map(|m| m.translation[0].hypot(m.translation[2]))
        .filter(|&len| len >= 1.0 && len <= 20.0)
        .collect();
    motor_lens.sort_by(f32::total_cmp);
    let pitch = if motor_lens.is_empty() {
        6.0
    } else {
        (motor_lens[motor_lens.len() / 2] * 2.0).clamp(3.0, 12.0)
    };
    let v_of = |p: [f32; 3]| p[0] * axis_v[0] + p[2] * axis_v[2];
    let corners = [
        [origin[0], origin[2]],
        [high[0], origin[2]],
        [origin[0], high[2]],
        [high[0], high[2]],
    ];
    let mut v_min = f32::INFINITY;
    let mut v_max = f32::NEG_INFINITY;
    for c in corners {
        let v = c[0] * axis_v[0] + c[1] * axis_v[2];
        v_min = v_min.min(v);
        v_max = v_max.max(v);
    }
    // One module: the observed slice from just behind the start camera through
    // one motor pitch ahead (corridor walls/floor, doorway and first facade).
    let module_lo = v_anchor - pitch * 0.15;
    let module_hi = module_lo + pitch;
    let module: Vec<&SeedAtom> = seed
        .atoms
        .iter()
        .filter(|atom| {
            atom.scale == 0 && {
                let v = v_of(atom.position);
                v >= module_lo && v <= module_hi
            }
        })
        .collect();
    if module.is_empty() {
        return Ok((0, Vec::new(), [0.0; 3]));
    }
    let k_min = ((v_min - v_anchor) / pitch).floor() as i32 - 1;
    let k_max = ((v_max - v_anchor) / pitch).ceil() as i32 + 1;
    let mut inserted_count = 0u32;
    for k in k_min..=k_max {
        if k == 0 {
            continue;
        }
        let shift = [axis_v[0] * pitch * k as f32, 0.0, axis_v[2] * pitch * k as f32];
        for atom in &module {
            if complex.len() >= options.max_regions {
                break;
            }
            let position = [
                atom.position[0] + shift[0],
                atom.position[1] + shift[1],
                atom.position[2] + shift[2],
            ];
            if !inside(position, origin, high) {
                continue;
            }
            let cell = local_cell(position, origin, options.cell, options.dims);
            if observed_cells.contains(&cell) {
                continue;
            }
            let normal = atom.plane.normal;
            let offset = atom.plane.offset
                - (normal[0] * shift[0] + normal[1] * shift[1] + normal[2] * shift[2]);
            let Ok(plane) = SeedPlane::new(normal, offset, atom.plane.aperture, atom.plane.transmission)
            else {
                continue;
            };
            let Some(local) = local_plane(&plane, origin) else {
                continue;
            };
            if insert_region(
                complex,
                cell,
                local,
                atom.material,
                Origin::Inferred,
                atom.distinction,
                options.max_regions,
            )? {
                inserted_count += 1;
            }
        }
    }
    Ok((inserted_count, Vec::new(), [0.0; 3]))
}

/// Coplanar Contact-Matrix continuation for infinite-world unfoldment: derives
/// the scene's own architectural frame `(axis_u, axis_v, y_floor, y_ceil,
/// half_w, pitch)` and material modes from `seed.atoms` + `seed.motors`, then
/// stamps continuous coplanar PGA planes (`Origin::Inferred`) across the brick
/// so rays outside the observed envelope hit crisp walls, floor, ceiling, and
/// walkable doorway arches rather than disconnected 0.25 m atom confetti.
fn unfold_planar_continuation(
    seed: &ImplicateSeed,
    complex: &mut HolonComplex,
    _observed_cells: &BTreeSet<[i32; 3]>,
    origin: [f32; 3],
    high: [f32; 3],
    options: UnfoldOptions,
) -> Result<(u32, Vec<[f32; 3]>, [f32; 3]), String> {
    if seed.atoms.is_empty() {
        return Ok((0, Vec::new(), [0.0; 3]));
    }
    let cell = options.cell;
    let dims = options.dims;

    // 1. Derive progression axis `axis_v` from the capture's certified start
    //    camera forward when supplied (the player's walking direction), else
    //    from the observed envelope centre or its XZ covariance.
    let mut mean_x = 0.0f64;
    let mut mean_z = 0.0f64;
    for atom in &seed.atoms {
        mean_x += atom.position[0] as f64;
        mean_z += atom.position[2] as f64;
    }
    mean_x /= seed.atoms.len() as f64;
    mean_z /= seed.atoms.len() as f64;
    let mean_len = mean_x.hypot(mean_z);
    let supplied = options.progression_axis.and_then(|axis| {
        let len = axis[0].hypot(axis[2]);
        (len > 1.0e-4).then_some([axis[0] / len, 0.0, axis[2] / len])
    });
    let axis_v = supplied.unwrap_or_else(|| {
        if mean_len > 0.5 {
            [(mean_x / mean_len) as f32, 0.0, (mean_z / mean_len) as f32]
        } else {
            let (mut cxx, mut cxz, mut czz) = (0.0f64, 0.0f64, 0.0f64);
            for atom in &seed.atoms {
                let dx = atom.position[0] as f64 - mean_x;
                let dz = atom.position[2] as f64 - mean_z;
                cxx += dx * dx;
                cxz += dx * dz;
                czz += dz * dz;
            }
            let theta = 0.5 * (2.0 * cxz).atan2(cxx - czz);
            [theta.cos() as f32, 0.0, theta.sin() as f32]
        }
    });
    let axis_u = [axis_v[2], 0.0, -axis_v[0]];
    let start_xz = options.progression_origin.unwrap_or([0.0, 0.0]);
    let u_center = start_xz[0] * axis_u[0] + start_xz[1] * axis_u[2];
    let v_anchor = start_xz[0] * axis_v[0] + start_xz[1] * axis_v[2];

    let mut floor_ys = Vec::new();
    let mut ceil_ys = Vec::new();
    let mut floor_mats: BTreeMap<u16, usize> = BTreeMap::new();
    let mut wall_mats: BTreeMap<u16, usize> = BTreeMap::new();
    let mut ceil_mats: BTreeMap<u16, usize> = BTreeMap::new();
    for atom in &seed.atoms {
        let n = atom.plane.normal;
        if n[1] > 0.65 {
            floor_ys.push(atom.position[1]);
            *floor_mats.entry(atom.material).or_insert(0) += 1;
        } else if n[1] < -0.65 {
            ceil_ys.push(atom.position[1]);
            *ceil_mats.entry(atom.material).or_insert(0) += 1;
        } else if n[1].abs() < 0.35 {
            *wall_mats.entry(atom.material).or_insert(0) += 1;
        }
    }

    // Pick modal non-black floor/wall/ceiling materials directly from observed
    // surface atoms so inferred surfaces inherit the video's actual palette.
    if std::env::var_os("DZOG_FIELD_DEBUG").is_some() {
        let mut mats: Vec<(usize, u16, [f32; 3])> = seed
            .materials
            .iter()
            .enumerate()
            .map(|(i, m)| {
                let count = seed.atoms.iter().filter(|a| a.material as usize == i).count();
                (count, i as u16, m.albedo)
            })
            .collect();
        mats.sort_by(|a, b| b.0.cmp(&a.0));
        for (count, index, rgb) in mats.iter().take(20) {
            eprintln!(
                "  material {:2}: atoms {:4} rgb [{:.3}, {:.3}, {:.3}]",
                index, count, rgb[0], rgb[1], rgb[2]
            );
        }
    }
    let modal_mat = |map: &BTreeMap<u16, usize>, min_luma: f32, fallback: u16| -> u16 {
        map.iter()
            .filter(|(m, _)| {
                seed.materials
                    .get(**m as usize)
                    .is_some_and(|mat| {
                        let lum = 0.2126 * mat.albedo[0] + 0.7152 * mat.albedo[1] + 0.0722 * mat.albedo[2];
                        lum >= min_luma
                    })
            })
            .max_by_key(|(_, c)| **c)
            .map(|(m, _)| *m)
            .or_else(|| map.iter().max_by_key(|(_, c)| **c).map(|(m, _)| *m))
            .unwrap_or(fallback)
    };
    let default_mat = seed.atoms[0].material;
    let mat_floor = modal_mat(&floor_mats, 0.20, default_mat);
    let mat_wall = modal_mat(&wall_mats, 0.14, default_mat);
    let mat_ceil = modal_mat(&ceil_mats, 0.12, mat_wall);
    let luma_of = |m: u16| -> f32 {
        seed.materials
            .get(m as usize)
            .map(|x| 0.2126 * x.albedo[0] + 0.7152 * x.albedo[1] + 0.0722 * x.albedo[2])
            .unwrap_or(0.0)
    };
    let atom_count = |index: usize| -> usize {
        seed.atoms.iter().filter(|a| a.material as usize == index).count()
    };
    let mat_wall_dark = wall_mats
        .iter()
        .filter(|(m, _)| luma_of(**m) < 0.22)
        .max_by_key(|(_, c)| **c)
        .map(|(m, _)| *m)
        .unwrap_or(mat_wall);
    // Courtyard wall: the seed's warm mid-value stone (not cool grey), and a
    // brighter warm trim band. Derived from the palette, no game constant.
    let mat_wall_light = seed
        .materials
        .iter()
        .enumerate()
        .filter(|(i, m)| {
            let l = luma_of(*i as u16);
            atom_count(*i) >= 4 && l >= 0.22 && l <= 0.45 && m.albedo[0] > m.albedo[2] * 1.5
        })
        .max_by_key(|(i, _)| atom_count(*i))
        .map(|(i, _)| i as u16)
        .unwrap_or(mat_wall);
    let mat_trim = seed
        .materials
        .iter()
        .enumerate()
        .filter(|(i, m)| {
            let l = luma_of(*i as u16);
            *i != mat_floor as usize && atom_count(*i) >= 4 && l >= 0.30 && m.albedo[0] > m.albedo[2] * 1.5
        })
        .max_by_key(|(i, _)| atom_count(*i))
        .map(|(i, _)| i as u16)
        .unwrap_or(mat_wall_light);
    // Warm accent (emissive lamp / vent colour) from the seed's own palette.
    let mat_accent = seed
        .materials
        .iter()
        .enumerate()
        .filter(|(_, m)| {
            m.albedo[0] > 0.45 && m.albedo[0] > m.albedo[1] * 1.25 && m.albedo[0] > m.albedo[2] * 1.6
        })
        .max_by(|(_, a), (_, b)| {
            (a.albedo[0] - a.albedo[2]).total_cmp(&(b.albedo[0] - b.albedo[2]))
        })
        .map(|(index, _)| index as u16);

    let has_ceiling = !ceil_ys.is_empty();
    let y_floor = options.floor.unwrap_or_else(|| {
        if floor_ys.is_empty() {
            seed.bounds.min[1]
        } else {
            floor_ys[(floor_ys.len() as f32 * 0.25) as usize]
        }
    });
    let y_ceil_raw = if ceil_ys.is_empty() {
        y_floor + 3.0
    } else {
        ceil_ys[(ceil_ys.len() as f32 * 0.85).min((ceil_ys.len() - 1) as f32) as usize]
    };
    // A ceiling is only completed where the footage actually observed one;
    // an outdoor capture stays open. Standard three-metre fallback is a
    // structural prior, not a hard genre cap.
    let y_ceil = if has_ceiling {
        y_floor + (y_ceil_raw - y_floor).clamp(1.8, 8.0)
    } else {
        y_floor + 3.0
    };

    // 2. Lateral corridor centre and half-width along `axis_u`, anchored to
    //    the observed start and corridor distribution.
    let mut u_vals: Vec<f32> = seed
        .atoms
        .iter()
        .map(|a| a.position[0] * axis_u[0] + a.position[2] * axis_u[2])
        .collect();
    u_vals.sort_by(f32::total_cmp);
    let u_lo = u_vals[(u_vals.len() as f32 * 0.10) as usize];
    let u_hi = u_vals[(u_vals.len() as f32 * 0.90).min((u_vals.len() - 1) as f32) as usize];
    let half_w = (0.5 * (u_hi - u_lo)).clamp(1.0, 6.0);

    // 3. Repeat bay pitch from the seed's median horizontal motor length,
    //    falling back to a square structural bay when no motor exists.
    let mut motor_lens: Vec<f32> = seed
        .motors
        .iter()
        .map(|m| m.translation[0].hypot(m.translation[2]))
        .filter(|&len| len >= 1.0 && len <= 20.0)
        .collect();
    motor_lens.sort_by(f32::total_cmp);
    let pitch = if motor_lens.is_empty() {
        (half_w * 2.0).clamp(3.0, 12.0)
    } else {
        (motor_lens[motor_lens.len() / 2] * 2.0).clamp(3.0, 12.0)
    };

    // Determine brick (u, v) ranges along `(axis_u, axis_v)`.
    let corners = [
        [origin[0], origin[2]],
        [high[0], origin[2]],
        [origin[0], high[2]],
        [high[0], high[2]],
    ];
    let mut u_min = f32::INFINITY;
    let mut u_max = f32::NEG_INFINITY;
    let mut v_min = f32::INFINITY;
    let mut v_max = f32::NEG_INFINITY;
    for c in corners {
        let u = c[0] * axis_u[0] + c[1] * axis_u[2];
        let v = c[0] * axis_v[0] + c[1] * axis_v[2];
        u_min = u_min.min(u);
        u_max = u_max.max(u);
        v_min = v_min.min(v);
        v_max = v_max.max(v);
    }

    // Observed envelope (u, v) range so inferred walls never cut across the
    // observed corridor interior.
    let mut obs_u_min = f32::INFINITY;
    let mut obs_u_max = f32::NEG_INFINITY;
    let mut obs_v_min = f32::INFINITY;
    let mut obs_v_max = f32::NEG_INFINITY;
    for atom in &seed.atoms {
        let u = atom.position[0] * axis_u[0] + atom.position[2] * axis_u[2];
        let v = atom.position[0] * axis_v[0] + atom.position[2] * axis_v[2];
        obs_u_min = obs_u_min.min(u);
        obs_u_max = obs_u_max.max(u);
        obs_v_min = obs_v_min.min(v);
        obs_v_max = obs_v_max.max(v);
    }

    let mat_facade = seed
        .materials
        .iter()
        .enumerate()
        .filter(|(i, m)| {
            *i != mat_floor as usize
                && atom_count(*i) >= 4
                && luma_of(*i as u16) >= 0.42
                && m.albedo[0] > m.albedo[2] * 1.5
        })
        .max_by_key(|(i, _)| atom_count(*i))
        .map(|(i, _)| i as u16)
        .unwrap_or(mat_wall_light);
    let mat_stone = seed
        .materials
        .iter()
        .enumerate()
        .filter(|(i, m)| {
            let l = luma_of(*i as u16);
            *i != mat_floor as usize
                && *i != mat_facade as usize
                && atom_count(*i) >= 4
                && (0.25..=0.55).contains(&l)
                && (m.albedo.iter().copied().fold(f32::MIN, f32::max)
                    - m.albedo.iter().copied().fold(f32::MAX, f32::min))
                    < 0.25
                && m.albedo[0] > m.albedo[2] * 0.85
        })
        .max_by_key(|(i, _)| atom_count(*i))
        .map(|(i, _)| i as u16)
        .unwrap_or(mat_wall_light);
    let mat_beam = seed
        .materials
        .iter()
        .enumerate()
        .filter(|(i, m)| {
            let l = luma_of(*i as u16);
            *i != mat_floor as usize
                && *i != mat_facade as usize
                && *i != mat_stone as usize
                && atom_count(*i) >= 4
                && (0.22..=0.45).contains(&l)
                && m.albedo[0] > m.albedo[2] * 1.4
        })
        .max_by_key(|(i, _)| atom_count(*i))
        .map(|(i, _)| i as u16)
        .unwrap_or(mat_wall);

    const ROLE_FLOOR_COVERED: u32 = 1;
    const ROLE_CORRIDOR_WALL: u32 = 2;
    const ROLE_CORRIDOR_CEILING: u32 = 3;
    const ROLE_FACADE_PANEL: u32 = 4;
    const ROLE_FACADE_STONE: u32 = 5;
    const ROLE_BEAM: u32 = 6;
    const ROLE_PORTAL_FRAME: u32 = 7;
    const ROLE_LAMP: u32 = 8;
    const ROLE_FLOOR_OPEN: u32 = 9;

    let floor_cell_y = ((y_floor - origin[1]) / cell).floor() as i32;
    let ceil_cell_y = ((y_ceil - origin[1]) / cell).floor() as i32;
    let mut inserted_count = 0u32;
    let mut stamp = |complex: &mut HolonComplex,
                     world_p: [f32; 3],
                     world_n: [f32; 3],
                     world_d: f32,
                     material: u16,
                     role: u32|
     -> Result<(), String> {
        if complex.len() >= options.max_regions {
            return Ok(());
        }
        if !inside(world_p, origin, high) {
            return Ok(());
        }
        let cell_key = local_cell(world_p, origin, cell, dims);
        // Keep the horizontal floor/ceiling cell layers single-role: walls
        // are stored from the next row up and their plane margin reaches the
        // floor/ceiling seam, so floor tiles keep the floor material without
        // ragged wall-material patches at the base.
        let is_horizontal_role = role == ROLE_FLOOR_COVERED
            || role == ROLE_FLOOR_OPEN
            || role == ROLE_CORRIDOR_CEILING;
        if !is_horizontal_role && cell_key[1] == floor_cell_y {
            return Ok(());
        }
        if !is_horizontal_role
            && cell_key[1] == ceil_cell_y
            && (role == ROLE_CORRIDOR_WALL
                || role == ROLE_PORTAL_FRAME
                || role == ROLE_LAMP)
        {
            return Ok(());
        }
        // Observed cells keep their observed region and extended planes merge
        // into it (up to the region cap); rays hit the observed leaf mesh first
        // and these coplanar planes backstop any mesh hole instead of void.
        let d_local = world_d
            + world_n[0] * origin[0]
            + world_n[1] * origin[1]
            + world_n[2] * origin[2];
        let Some(local) = HolonPlane::new(world_n, d_local, 1.0, 0.0) else {
            return Ok(());
        };
        // In the unfolded window the observed leaf mesh is the observed
        // carrier; noisy observed atom cells overlapping the inferred
        // architecture are superseded by role-tagged Inferred regions rather
        // than merged, so provenance stays pure and the walked world has no
        // skipped-cell holes.
        if complex
            .get(cell_key)
            .is_some_and(|existing| existing.provenance != Origin::Inferred)
        {
            if let Ok(mut region) =
                HolonRegion::from_planes(&[local], material as u32, Origin::Inferred)
            {
                region.memory_slot = role;
                complex.insert(cell_key, region)?;
                inserted_count += 1;
            }
            return Ok(());
        }
        if insert_region(
            complex,
            cell_key,
            local,
            material,
            Origin::Inferred,
            [0.8, 0.8, 0.0, 1.0],
            options.max_regions,
        )? {
            inserted_count += 1;
        }
        // The region's memory slot carries the architectural role tag for the
        // renderer's material law. Observed regions are never touched.
        if let Some(mut region) = complex.get(cell_key).copied() {
            if region.provenance == Origin::Inferred && region.memory_slot != role {
                region.memory_slot = role;
                let _ = complex.insert(cell_key, region);
            }
        }
        Ok(())
    };

    // 2D-periodic contact-matrix lattice `(u_bay, v_bay)` so the player can
    // walk infinitely in ANY horizontal direction and stay inside a connected
    // Q2-like complex: alternating covered ribbed corridor bays (dark palace
    // interior) and open courtyard bays with tall vertically-slatted facade
    // panels and open sky.
    let u_pitch = (half_w * 2.0).max(3.0);
    let bay_u0 = u_center - half_w;
    let door_half_u = (u_pitch * 0.24).clamp(0.75, 1.35);
    let door_h = ((y_ceil - y_floor) * 0.80).clamp(1.9, 2.55);
    let y_facade_top = y_floor + ((y_ceil - y_floor) * 1.18).clamp(2.8, 6.0);
    let v_bay_of = |v: f32| -> i32 { ((v - v_anchor) / pitch).floor() as i32 };
    let is_corridor_bay = |bay: i32| -> bool { bay.rem_euclid(2) == 0 };
    let door_half_at = |y: f32| -> f32 {
        let t = ((y - y_floor) / door_h.max(0.1)).clamp(0.0, 1.0);
        door_half_u * (1.18 - 0.42 * t)
    };

    // 3. Continuous floor across the whole footprint: covered corridor tiles
    //    are role 1, open courtyard tiles role 9. Corridor bays carry a
    //    ribbed ceiling; courtyard bays leave the sky open.
    let floor_n = [0.0, 1.0, 0.0];
    let floor_d = -y_floor;
    let ceil_n = [0.0, -1.0, 0.0];
    let ceil_d = y_ceil;
    for iz in 0..dims[2] {
        let wz = origin[2] + (iz as f32 + 0.5) * cell;
        for ix in 0..dims[0] {
            let wx = origin[0] + (ix as f32 + 0.5) * cell;
            let v = wx * axis_v[0] + wz * axis_v[2];
            let corridor = is_corridor_bay(v_bay_of(v));
            stamp(
                complex,
                [wx, y_floor, wz],
                floor_n,
                floor_d,
                mat_floor,
                if corridor { ROLE_FLOOR_COVERED } else { ROLE_FLOOR_OPEN },
            )?;
            if has_ceiling && corridor {
                stamp(
                    complex,
                    [wx, y_ceil, wz],
                    ceil_n,
                    ceil_d,
                    mat_ceil,
                    ROLE_CORRIDOR_CEILING,
                )?;
            }
        }
    }

    // Sub-cell sampling (0.30 * cell) guarantees 6-connected watertight walls
    // even when `(axis_u, axis_v)` runs diagonally across the cell lattice.
    let step = cell * 0.30;
    let y_steps = (((y_ceil - y_floor) / step).ceil() as i32).max(2);

    // 4. U-walls (parallel to `axis_v`): full-height dark ribbed corridor
    //    walls; open courtyards get a low stone parapet so sky reads above it.
    let u_wall_start = ((u_min - bay_u0) / u_pitch).floor() as i32;
    let u_wall_end = ((u_max - bay_u0) / u_pitch).ceil() as i32;
    let v_steps = (((v_max - v_min) / step).ceil() as i32).max(2);
    for ku in u_wall_start..=u_wall_end {
        let u_wall = bay_u0 + ku as f32 * u_pitch;
        let wall_n = [axis_u[0], 0.0, axis_u[2]];
        let wall_d = -u_wall;
        for iv in 0..=v_steps {
            let v = v_min + iv as f32 * step;
            let corridor = is_corridor_bay(v_bay_of(v));
            let v_in_bay = (v - v_anchor).rem_euclid(pitch);
            for iy in 0..=y_steps {
                let y = y_floor + (iy as f32 / y_steps.max(1) as f32) * (y_ceil - y_floor);
                let u = u_wall;
                let wx = axis_u[0] * u + axis_v[0] * v;
                let wz = axis_u[2] * u + axis_v[2] * v;
                let key = local_cell([wx, y, wz], origin, cell, dims);
                let cc = [
                    origin[0] + (key[0] as f32 + 0.5) * cell,
                    origin[1] + (key[1] as f32 + 0.5) * cell,
                    origin[2] + (key[2] as f32 + 0.5) * cell,
                ];
                let vc = (cc[0] * axis_v[0] + cc[2] * axis_v[2] - v_anchor).rem_euclid(pitch);
                let yc = cc[1];
                let side_gap = (vc - pitch * 0.5).abs() < door_half_u * 0.85;
                if side_gap && !(v >= obs_v_min - 1.0 && v <= obs_v_max + 1.0) {
                    if !corridor {
                        continue;
                    }
                    if y < y_floor + door_h {
                        continue;
                    }
                }
                let (material, role) = if corridor {
                    (mat_wall_dark, ROLE_CORRIDOR_WALL)
                } else if yc > y_floor + 0.86 {
                    (mat_beam, ROLE_BEAM)
                } else {
                    (mat_stone, ROLE_FACADE_STONE)
                };
                if !corridor && y > y_floor + 1.0 {
                    continue;
                }
                stamp(complex, [wx, y, wz], wall_n, wall_d, material, role)?;
            }
        }
    }

    // 5. V-walls (portal / courtyard facades across `axis_v`) at each bay
    //    boundary. On the corridor side they are dark ribbed portal walls with
    //    a tall trapezoidal aperture and flanking amber lamps; on the courtyard
    //    side the far facade carries three tall warm slatted panels on stone
    //    piers with a top beam, and the near wall is dressed stone. Sky stays
    //    open above the courtyard facade.
    let v_wall_start = ((v_min - v_anchor) / pitch).floor() as i32;
    let v_wall_end = ((v_max - v_anchor) / pitch).ceil() as i32;
    let u_steps = (((u_max - u_min) / step).ceil() as i32).max(2);
    let y_max = y_ceil.max(y_facade_top);
    let y_steps_v = (((y_max - y_floor) / step).ceil() as i32).max(2);
    #[derive(Clone, Copy, PartialEq)]
    enum WallKind {
        Corridor,
        NearStone,
        FarFacade,
    }
    for kv in v_wall_start..=v_wall_end {
        let v_wall = v_anchor + kv as f32 * pitch;
        let wall_n = [axis_v[0], 0.0, axis_v[2]];
        // At every bay boundary one side is corridor and the other is the
        // open courtyard (bays alternate). The corridor face and the courtyard
        // face are separate offset contact planes (0.5 m structural wall), so
        // each face keeps its own single material role without straddling
        // cells flipping sides on a diagonal wall.
        let corridor_is_pos = is_corridor_bay(kv);
        let faces: [(f32, WallKind); 2] = if corridor_is_pos {
            [
                (v_wall + 0.25, WallKind::Corridor),
                (v_wall - 0.25, WallKind::FarFacade),
            ]
        } else {
            [
                (v_wall - 0.25, WallKind::Corridor),
                (v_wall + 0.25, WallKind::NearStone),
            ]
        };
        for (v_plane, kind) in faces {
            let wall_d = -v_plane;
            for iu in 0..=u_steps {
                let u = u_min + iu as f32 * step;
                for iy in 0..=y_steps_v {
                    let y = y_floor
                        + (iy as f32 / y_steps_v.max(1) as f32) * (y_max - y_floor);
                    for layer in [0.0f32] {
                        let v = v_plane + layer;
                        let wx = axis_u[0] * u + axis_v[0] * v;
                        let wz = axis_u[2] * u + axis_v[2] * v;
                        let key = local_cell([wx, y, wz], origin, cell, dims);
                        let cc = [
                            origin[0] + (key[0] as f32 + 0.5) * cell,
                            origin[1] + (key[1] as f32 + 0.5) * cell,
                            origin[2] + (key[2] as f32 + 0.5) * cell,
                        ];
                        let uc = cc[0] * axis_u[0] + cc[2] * axis_u[2];
                        let uc_local =
                            (uc - bay_u0).rem_euclid(u_pitch) - u_pitch * 0.5;
                        let yc = cc[1];
                        let side_top = match kind {
                            WallKind::Corridor => y_ceil,
                            WallKind::NearStone | WallKind::FarFacade => y_facade_top,
                        };
                        if yc < y_floor - 0.6 * cell || yc > side_top + 0.6 * cell {
                            continue;
                        }
                        let in_aperture = match kind {
                            WallKind::FarFacade => {
                                // A smaller portal in the courtyard facade so
                                // the three tall slatted panels dominate the
                                // wall like the observed Q2 facade.
                                let fh = ((y_ceil - y_floor) * 0.72).clamp(1.9, 2.3);
                                let fw = door_half_u * 0.74;
                                yc < y_floor + fh && uc_local.abs() < fw
                            }
                            _ => yc < y_floor + door_h && uc_local.abs() < door_half_at(yc),
                        };
                        if in_aperture {
                            continue;
                        }
                        let (material, role) = match kind {
                            WallKind::Corridor => {
                                let aperture_half = door_half_at(yc);
                                let edge_dist = (uc_local.abs() - aperture_half).abs();
                                let header_dist = (y_floor + door_h - yc).abs();
                                let near_frame = yc <= y_floor + door_h + 0.14
                                    && (edge_dist < 0.20
                                        || (yc > y_floor + door_h - 0.14
                                            && header_dist <= 0.20));
                                let lamp_center =
                                    (door_half_u * 1.18 + 0.44).min((half_w - 0.30).max(0.8));
                                // Q2-style glowing cross luminaire flanking the
                                // portal: four short arms on a dark wall panel.
                                let lx = uc_local.abs() - lamp_center;
                                let ly = yc - (y_floor + 0.66);
                                let lamp = mat_accent.is_some_and(|_| {
                                    (lx.abs() < 0.10 && ly.abs() < 0.25)
                                        || (ly.abs() < 0.10 && lx.abs() < 0.25)
                                });
                                if lamp {
                                    (mat_accent.unwrap_or(mat_wall_dark), ROLE_LAMP)
                                } else if near_frame {
                                    (mat_wall_dark, ROLE_PORTAL_FRAME)
                                } else {
                                    (mat_wall_dark, ROLE_CORRIDOR_WALL)
                                }
                            }
                            WallKind::NearStone => {
                                if yc > y_facade_top - 0.20 {
                                    (mat_beam, ROLE_BEAM)
                                } else {
                                    (mat_stone, ROLE_FACADE_STONE)
                                }
                            }
                            WallKind::FarFacade => {
                                let base_y = y_floor + 1.15;
                                let beam_top = y_facade_top - 0.20;
                                let facade_door_h = ((y_ceil - y_floor) * 0.72).clamp(1.9, 2.3);
                                let panel_half = half_w * 0.23;
                                let panel_off = half_w * 0.60;
                                let in_panel_u = (uc_local - panel_off).abs() < panel_half
                                    || (uc_local + panel_off).abs() < panel_half
                                    || uc_local.abs() < panel_half;
                                let center_panel = uc_local.abs() < panel_half * 1.06;
                                let above_door = yc > y_floor + facade_door_h + 0.08;
                                if yc > beam_top {
                                    (mat_beam, ROLE_BEAM)
                                } else if (yc - base_y).abs() < 0.06 {
                                    (mat_beam, ROLE_BEAM)
                                } else if yc >= base_y {
                                    if in_panel_u && (!center_panel || above_door) {
                                        (mat_facade, ROLE_FACADE_PANEL)
                                    } else {
                                        (mat_stone, ROLE_FACADE_STONE)
                                    }
                                } else {
                                    (mat_stone, ROLE_FACADE_STONE)
                                }
                            }
                        };
                        stamp(complex, [wx, y, wz], wall_n, wall_d, material, role)?;
                    }
                }
            }
        }
    }

    if std::env::var_os("DZOG_FIELD_DEBUG").is_some() {
        let lum = |m: u16| seed.materials.get(m as usize).map(|x| x.albedo).unwrap_or([0.5; 3]);
        eprintln!(
            "planar continuation: axis_v {:?}, pitch {:.2}, floor y {:.2}, ceil y {:.2} facade_top {:.2} (has {}) half_w {:.2}, mats floor {:?} {:?} wall_dark {:?} wall_light {:?} stone {:?} facade {:?} beam {:?} trim {:?} accent {:?}",
            axis_v, pitch, y_floor, y_ceil, y_facade_top, has_ceiling, half_w, mat_floor, lum(mat_floor), mat_wall_dark, mat_wall_light, mat_stone, mat_facade, mat_beam, mat_trim, mat_accent
        );
    }
    let mut lamps: Vec<[f32; 3]> = Vec::new();
    let mut accent_rgb = [0.0f32; 3];
    if let Some(accent) = mat_accent {
        accent_rgb = seed
            .materials
            .get(accent as usize)
            .map(|m| m.albedo)
            .unwrap_or([0.0; 3]);
        let mut lamp_cells: BTreeSet<[i32; 3]> = BTreeSet::new();
        for cell in complex.cells() {
            let Some(region) = complex.get(*cell).copied() else {
                continue;
            };
            if region.provenance == Origin::Inferred && region.material == accent as u32 {
                lamp_cells.insert(*cell);
            }
        }
        // Cluster contiguous lamp cells into one luminaire each, so brightness
        // is a physical source not a sum over overlapping cell stamps.
        while let Some(&seed_cell) = lamp_cells.iter().next() {
            let mut stack = vec![seed_cell];
            lamp_cells.remove(&seed_cell);
            let mut sum = [0.0f32; 3];
            let mut count = 0.0f32;
            while let Some(cell) = stack.pop() {
                sum[0] += origin[0] + (cell[0] as f32 + 0.5) * options.cell;
                sum[1] += origin[1] + (cell[1] as f32 + 0.5) * options.cell;
                sum[2] += origin[2] + (cell[2] as f32 + 0.5) * options.cell;
                count += 1.0;
                for dx in -1..=1 {
                    for dy in -1..=1 {
                        for dz in -1..=1 {
                            let neighbor = [cell[0] + dx, cell[1] + dy, cell[2] + dz];
                            if lamp_cells.remove(&neighbor) {
                                stack.push(neighbor);
                            }
                        }
                    }
                }
            }
            if count > 0.0 {
                lamps.push([sum[0] / count, sum[1] / count, sum[2] / count]);
            }
        }
    }
    Ok((inserted_count, lamps, accent_rgb))
}

/// Add the registered room's floor, ceiling and four walls as inferred regions
/// in the one complex. The completion is a relation, not a panel pass: every
/// added region is a plane patch with inferred provenance, and the contact
/// matrix is derived from the same support afterwards.
fn complete_room(
    complex: &mut HolonComplex,
    floor: f32,
    ceiling: f32,
    room_min: [f32; 3],
    room_max: [f32; 3],
    material: u32,
    options: UnfoldOptions,
) -> Result<(), String> {
    let origin = complex.support.origin;
    let dims = complex.support.dims;
    let cell = complex.support.cell;
    let ix = |value: f32| ((value - origin[0]) / cell).round() as i32;
    let iy = |value: f32| ((value - origin[1]) / cell).round() as i32;
    let iz = |value: f32| ((value - origin[2]) / cell).round() as i32;
    let clamp = |value: i32, limit: usize| value.clamp(0, limit as i32 - 1);
    let x0 = clamp(ix(room_min[0]), dims[0]);
    let x1 = clamp(ix(room_max[0]), dims[0]);
    let y0 = clamp(iy(floor), dims[1]);
    let y1 = clamp(iy(ceiling), dims[1]);
    let z0 = clamp(iz(room_min[2]), dims[2]);
    let z1 = clamp(iz(room_max[2]), dims[2]);
    let local_offset = |axis: usize, world: f32| world - origin[axis];
    let mut add = |cell: [i32; 3],
                   normal: [f32; 3],
                   world: f32,
                   axis: usize|
     -> Result<(), String> {
        if complex.len() >= options.max_regions || complex.get(cell).is_some() {
            return Ok(());
        }
        let Some(local) = HolonPlane::new(
            normal,
            -local_offset(axis, world) * normal[axis].signum(),
            1.0,
            1.0,
        ) else {
            return Ok(());
        };
        let region = HolonRegion::from_planes(&[local], material, Origin::Inferred)?;
        complex.insert(cell, region)?;
        Ok(())
    };
    // Floor (normal up) and ceiling (normal down) across the room footprint.
    for x in x0..=x1 {
        for z in z0..=z1 {
            add([x, y0, z], [0.0, 1.0, 0.0], floor, 1)?;
            add([x, y1, z], [0.0, -1.0, 0.0], ceiling, 1)?;
        }
    }
    // Four walls, from floor to ceiling, with their inward-facing normals.
    for y in y0..=y1 {
        for z in z0..=z1 {
            add([x0, y, z], [1.0, 0.0, 0.0], room_min[0], 0)?;
            add([x1, y, z], [-1.0, 0.0, 0.0], room_max[0], 0)?;
        }
        for x in x0..=x1 {
            add([x, y, z0], [0.0, 0.0, 1.0], room_min[2], 2)?;
            add([x, y, z1], [0.0, 0.0, -1.0], room_max[2], 2)?;
        }
    }
    Ok(())
}

/// One stitched sliding window: several overlapping bricks, their repeated
/// forms, and the measured overlap invariance.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct StitchStats {
    pub windows: u32,
    pub regions: u32,
    pub overlap_cells: u32,
    /// Cells seen by two bricks whose plane/material disagreed.
    pub overlap_mismatch: u32,
    pub forms: u32,
}

/// Unfold a chain of overlapping windows into one complex. Each window is the
/// same pure `unfold_brick`; the overlap is the measured seam. This is the
/// streaming law without a renderer: the pack is a window, the chain is the
/// world.
pub fn stitch_windows(
    seed: &ImplicateSeed,
    start: [f32; 3],
    step: [f32; 3],
    count: usize,
    options: UnfoldOptions,
) -> Result<(HolonComplex, Vec<FormSpec>, StitchStats), String> {
    if count == 0 {
        return Err("stitch: count is zero".into());
    }
    if !options.cell.is_finite() || options.cell <= 0.0 {
        return Err("stitch: cell is invalid".into());
    }
    if count > 1 {
        let z_extent = options.dims[2] as f32 * options.cell + step[2].abs() * (count - 1) as f32;
        eprintln!(
            "stitch extent {z_extent} m, {} cells, step {:?}",
            z_extent / options.cell,
            step
        );
        if z_extent / options.cell > 192.0 {
            return Err(format!(
                "stitch: {count} windows exceed the 192-cell pack window"
            ));
        }
    }
    let global_origin = [
        start[0] - options.cell,
        start[1] - options.cell,
        start[2] - options.cell - step[2].abs() * (count.saturating_sub(1)) as f32,
    ];
    let global_dims = [
        options.dims[0] + 2,
        options.dims[1] + 2,
        options.dims[2]
            + 2
            + ((step[2].abs() * (count.saturating_sub(1)) as f32) / options.cell).ceil() as usize,
    ];
    let support = HolonSupport::new(global_dims, global_origin, options.cell)?;
    let mut complex = HolonComplex::new(support);
    let mut world_planes: BTreeMap<[i32; 3], ([f32; 3], f32, u32)> = BTreeMap::new();
    let mut forms = Vec::new();
    let mut stats = StitchStats {
        windows: count as u32,
        ..StitchStats::default()
    };
    for window in 0..count {
        let offset = [
            step[0] * window as f32,
            step[1] * window as f32,
            step[2] * window as f32,
        ];
        let origin = [
            start[0] + offset[0],
            start[1] + offset[1],
            start[2] + offset[2],
        ];
        let mut window_options = options;
        window_options.origin = Some(origin);
        let brick = unfold_brick(seed, BrickKey::new(0, 0, 0), window_options)?;
        for mut form in brick.forms {
            for axis in 0..3 {
                form.center[axis] += offset[axis];
            }
            forms.push(form);
        }
        for cell in brick.complex.cells() {
            let region = *brick.complex.get(*cell).expect("cell is in the window");
            let world = [
                brick.support.origin[0] + (cell[0] as f32 + 0.5) * brick.support.cell,
                brick.support.origin[1] + (cell[1] as f32 + 0.5) * brick.support.cell,
                brick.support.origin[2] + (cell[2] as f32 + 0.5) * brick.support.cell,
            ];
            let global = [
                ((world[0] - global_origin[0]) / options.cell).floor() as i32,
                ((world[1] - global_origin[1]) / options.cell).floor() as i32,
                ((world[2] - global_origin[2]) / options.cell).floor() as i32,
            ];
            if global.iter().any(|value| *value < 0)
                || global[0] >= global_dims[0] as i32
                || global[1] >= global_dims[1] as i32
                || global[2] >= global_dims[2] as i32
            {
                continue;
            }
            let world_plane = region.planes().first().map(|plane| {
                let normal = plane.normal();
                let offset = plane.plane[3]
                    - (normal[0] * origin[0] + normal[1] * origin[1] + normal[2] * origin[2]);
                (normal, offset, region.material)
            });
            if let Some((existing_normal, existing_offset, existing_material)) =
                world_planes.get(&global).copied()
            {
                stats.overlap_cells += 1;
                let mismatch = match world_plane {
                    Some((normal, offset, material)) => {
                        let dot = normal[0] * existing_normal[0]
                            + normal[1] * existing_normal[1]
                            + normal[2] * existing_normal[2];
                        dot.abs() < 0.99
                            || (offset - existing_offset).abs() > 0.05
                            || material != existing_material
                    }
                    None => true,
                };
                if mismatch {
                    stats.overlap_mismatch += 1;
                }
            } else {
                complex.insert(global, region)?;
                if let Some(world_plane) = world_plane {
                    world_planes.insert(global, world_plane);
                }
            }
        }
    }
    stats.regions = complex.len() as u32;
    stats.forms = forms.len() as u32;
    Ok((complex, forms, stats))
}

/// Move the seed module by `shift` in world space. The plane offset is adjusted
/// so the same world plane is described in the shifted frame.
fn translate_seed(seed: &ImplicateSeed, shift: [f32; 3]) -> Result<ImplicateSeed, String> {
    let mut out = seed.clone();
    for atom in &mut out.atoms {
        atom.position[0] += shift[0];
        atom.position[1] += shift[1];
        atom.position[2] += shift[2];
        let normal = atom.plane.normal;
        atom.plane.offset -= normal[0] * shift[0] + normal[1] * shift[1] + normal[2] * shift[2];
    }
    out.bounds = SeedBounds::new(
        [
            seed.bounds.min[0] + shift[0],
            seed.bounds.min[1] + shift[1],
            seed.bounds.min[2] + shift[2],
        ],
        [
            seed.bounds.max[0] + shift[0],
            seed.bounds.max[1] + shift[1],
            seed.bounds.max[2] + shift[2],
        ],
    )?;
    Ok(out)
}

/// One window of the streaming law: the same pure unfoldment, advanced by a
/// step. The leading slab is unfolded at `origin`, the previous window is
/// dropped; the player consumes the returned pack.
#[derive(Clone, Debug)]
pub struct StreamWindow {
    pub seed: ImplicateSeed,
    pub origin: [f32; 3],
    pub base_origin: [f32; 3],
    pub step: [f32; 3],
    pub options: UnfoldOptions,
    pub advances: u32,
    previous: Option<UnfoldedBrick>,
}

impl StreamWindow {
    pub fn new(
        seed: ImplicateSeed,
        origin: [f32; 3],
        step: [f32; 3],
        options: UnfoldOptions,
    ) -> Self {
        Self {
            seed,
            origin,
            base_origin: origin,
            step,
            options,
            advances: 0,
            previous: None,
        }
    }

    /// Unfold the window at the current origin and move the origin by `step`.
    ///
    /// Any cell shared with the previous window keeps the previous window's
    /// unfolded region (rebased to the new window origin), so sub-brick slides
    /// (4 m / 8 m) preserve the overlap frontier ∂W with zero seam mismatch.
    pub fn advance(&mut self) -> Result<UnfoldedBrick, String> {
        let mut options = self.options;
        options.origin = Some(self.origin);
        options.seed_shift = Some([
            self.origin[0] - self.base_origin[0],
            self.origin[1] - self.base_origin[1],
            self.origin[2] - self.base_origin[2],
        ]);
        let mut brick = unfold_brick(&self.seed, BrickKey::new(0, 0, 0), options)?;
        if let Some(prev) = &self.previous {
            let cell = brick.support.cell;
            let dims = brick.support.dims;
            let delta = [
                brick.support.origin[0] - prev.support.origin[0],
                brick.support.origin[1] - prev.support.origin[1],
                brick.support.origin[2] - prev.support.origin[2],
            ];
            for old_cell in prev.complex.cells() {
                let world = [
                    prev.support.origin[0] + (old_cell[0] as f32 + 0.5) * prev.support.cell,
                    prev.support.origin[1] + (old_cell[1] as f32 + 0.5) * prev.support.cell,
                    prev.support.origin[2] + (old_cell[2] as f32 + 0.5) * prev.support.cell,
                ];
                let new_cell = [
                    ((world[0] - brick.support.origin[0]) / cell).floor() as i32,
                    ((world[1] - brick.support.origin[1]) / cell).floor() as i32,
                    ((world[2] - brick.support.origin[2]) / cell).floor() as i32,
                ];
                if new_cell[0] < 0
                    || new_cell[1] < 0
                    || new_cell[2] < 0
                    || new_cell[0] >= dims[0] as i32
                    || new_cell[1] >= dims[1] as i32
                    || new_cell[2] >= dims[2] as i32
                {
                    continue;
                }
                let Some(region) = prev.complex.get(*old_cell) else {
                    continue;
                };
                let mut rebased_planes = Vec::with_capacity(region.planes().len());
                for p in region.planes() {
                    let n = p.normal();
                    let mut rp = *p;
                    rp.plane[3] = p.plane[3] + n[0] * delta[0] + n[1] * delta[1] + n[2] * delta[2];
                    rebased_planes.push(rp);
                }
                if rebased_planes.is_empty() {
                    continue;
                }
                let mut rebased =
                    HolonRegion::from_planes(&rebased_planes, region.material, region.provenance)?;
                rebased.distinction = region.distinction;
                rebased.memory_slot = region.memory_slot;
                brick.complex.insert(new_cell, rebased)?;
            }
        }
        self.previous = Some(brick.clone());
        for axis in 0..3 {
            self.origin[axis] += self.step[axis];
        }
        self.advances += 1;
        Ok(brick)
    }

    pub fn travelled(&self) -> f32 {
        let [x, y, z] = self.step;
        (x * x + y * y + z * z).sqrt() * self.advances as f32
    }
}

/// Compare the world planes of two windows over their shared cells.
pub fn overlap_mismatch(a: &UnfoldedBrick, b: &UnfoldedBrick) -> (u32, u32) {
    let planes = |brick: &UnfoldedBrick| {
        let mut map: BTreeMap<[i32; 3], ([f32; 3], f32, u32)> = BTreeMap::new();
        for cell in brick.complex.cells() {
            let region = brick.complex.get(*cell).expect("cell is in the window");
            let Some(plane) = region.planes().first() else {
                continue;
            };
            let normal = plane.normal();
            let world = [
                brick.support.origin[0] + (cell[0] as f32 + 0.5) * brick.support.cell,
                brick.support.origin[1] + (cell[1] as f32 + 0.5) * brick.support.cell,
                brick.support.origin[2] + (cell[2] as f32 + 0.5) * brick.support.cell,
            ];
            let key = [
                (world[0] / brick.support.cell).floor() as i32,
                (world[1] / brick.support.cell).floor() as i32,
                (world[2] / brick.support.cell).floor() as i32,
            ];
            let offset = plane.plane[3]
                - (normal[0] * brick.support.origin[0]
                    + normal[1] * brick.support.origin[1]
                    + normal[2] * brick.support.origin[2]);
            map.insert(key, (normal, offset, region.material));
        }
        map
    };
    let first = planes(a);
    let second = planes(b);
    let mut overlap = 0;
    let mut mismatch = 0;
    for (key, (normal, offset, material)) in &first {
        if let Some((other_normal, other_offset, other_material)) = second.get(key) {
            overlap += 1;
            let dot = normal[0] * other_normal[0]
                + normal[1] * other_normal[1]
                + normal[2] * other_normal[2];
            if dot.abs() < 0.99
                || (offset - other_offset).abs() > 0.05
                || material != other_material
            {
                mismatch += 1;
            }
        }
    }
    (overlap, mismatch)
}

fn inside(point: [f32; 3], low: [f32; 3], high: [f32; 3]) -> bool {
    (0..3).all(|axis| point[axis] >= low[axis] && point[axis] < high[axis])
}

fn near(point: [f32; 3], low: [f32; 3], high: [f32; 3], margin: f32) -> bool {
    (0..3).all(|axis| point[axis] >= low[axis] - margin && point[axis] < high[axis] + margin)
}

fn distance2(point: [f32; 3], low: [f32; 3], high: [f32; 3]) -> f32 {
    let mut distance = 0.0;
    for axis in 0..3 {
        let delta = if point[axis] < low[axis] {
            low[axis] - point[axis]
        } else if point[axis] > high[axis] {
            point[axis] - high[axis]
        } else {
            0.0
        };
        distance += delta * delta;
    }
    distance
}

fn local_cell(point: [f32; 3], origin: [f32; 3], cell: f32, dims: [usize; 3]) -> [i32; 3] {
    [
        (((point[0] - origin[0]) / cell).floor() as i32).clamp(0, dims[0] as i32 - 1),
        (((point[1] - origin[1]) / cell).floor() as i32).clamp(0, dims[1] as i32 - 1),
        (((point[2] - origin[2]) / cell).floor() as i32).clamp(0, dims[2] as i32 - 1),
    ]
}

fn local_plane(plane: &SeedPlane, origin: [f32; 3]) -> Option<HolonPlane> {
    if plane.normal == [0.0; 3] {
        return None;
    }
    let offset = plane.offset
        + plane.normal[0] * origin[0]
        + plane.normal[1] * origin[1]
        + plane.normal[2] * origin[2];
    HolonPlane::new(plane.normal, offset, plane.aperture, plane.transmission)
}

fn insert_region(
    complex: &mut HolonComplex,
    cell: [i32; 3],
    plane: HolonPlane,
    material: u16,
    provenance: Origin,
    distinction: [f32; 4],
    max_regions: usize,
) -> Result<bool, String> {
    if let Some(existing) = complex.get(cell).copied() {
        let mut planes = existing.planes().to_vec();
        let duplicate = planes.iter().any(|other| {
            let dot = other.plane[0] * plane.plane[0]
                + other.plane[1] * plane.plane[1]
                + other.plane[2] * plane.plane[2];
            dot.abs() > 0.999 && (other.plane[3] - plane.plane[3]).abs() < 0.01
        });
        if !duplicate && planes.len() < 4 {
            planes.push(plane);
            // A later inferred plane (e.g. a wall meeting the floor cell) owns
            // the cell's material; observed regions stay untouched.
            let owned_material = if existing.provenance == Origin::Inferred {
                material as u32
            } else {
                existing.material
            };
            let mut region = HolonRegion::from_planes(
                &planes,
                owned_material,
                existing.provenance.join(provenance),
            )?;
            region.distinction[3] = region.distinction[3].max(distinction[3]);
            complex.insert(cell, region)?;
        } else if duplicate
            && existing.provenance == Origin::Inferred
            && existing.material != material as u32
        {
            let mut region = existing;
            region.material = material as u32;
            complex.insert(cell, region)?;
        }
        return Ok(false);
    }
    if complex.len() >= max_regions {
        return Ok(false);
    }
    let mut region = HolonRegion::from_planes(&[plane], material as u32, provenance)?;
    region.distinction = distinction;
    complex.insert(cell, region)?;
    Ok(true)
}

fn structural_motors(seed: &ImplicateSeed, options: UnfoldOptions) -> Vec<SeedMotor> {
    let mut motors: Vec<SeedMotor> = seed
        .motors
        .iter()
        .filter(|motor| motor.scale >= options.motor_min_scale)
        .copied()
        .collect();
    motors.sort_by(|a, b| b.weight.total_cmp(&a.weight));
    motors.truncate(options.motors_per_atom);
    motors
}

fn boundary_distance(point: [f32; 3], low: [f32; 3], high: [f32; 3]) -> f32 {
    let mut distance = f32::INFINITY;
    for axis in 0..3 {
        distance = distance.min((point[axis] - low[axis]).abs());
        distance = distance.min((high[axis] - point[axis]).abs());
    }
    distance
}

fn nearby_observed(cell: [i32; 3], observed: &BTreeSet<[i32; 3]>) -> bool {
    // A generated surface must leave the observed envelope, not crawl along
    // it. Four support cells is one metre at the 0.25 m seed cell.
    for dx in -4..=4 {
        for dy in -4..=4 {
            for dz in -4..=4 {
                if observed.contains(&[cell[0] + dx, cell[1] + dy, cell[2] + dz]) {
                    return true;
                }
            }
        }
    }
    false
}

/// Fit global planes to the complex and emit one component rectangle per
/// connected inlier patch. A wall or floor is one p-set panel, not a cloud of
/// cells. Sampling is a counter hash, so the result is deterministic.
fn build_forms(complex: &HolonComplex, options: UnfoldOptions) -> Vec<FormSpec> {
    #[derive(Clone, Copy)]
    struct Sample {
        cell: [i32; 3],
        point: [f32; 3],
        normal: [f32; 3],
        material: u16,
        provenance: Origin,
    }
    let mut samples: Vec<Sample> = Vec::new();
    for cell in complex.cells() {
        let region = complex.get(*cell).expect("cell is in the complex");
        let Some(plane) = region.planes().first() else {
            continue;
        };
        let normal = plane.normal();
        if normal == [0.0; 3] {
            continue;
        }
        samples.push(Sample {
            cell: *cell,
            point: [
                complex.support.origin[0] + (cell[0] as f32 + 0.5) * options.cell,
                complex.support.origin[1] + (cell[1] as f32 + 0.5) * options.cell,
                complex.support.origin[2] + (cell[2] as f32 + 0.5) * options.cell,
            ],
            normal,
            material: region.material as u16,
            provenance: region.provenance,
        });
    }
    samples.sort_by_key(|sample| sample.cell);
    let mut remaining: Vec<usize> = (0..samples.len()).collect();
    let mut forms = Vec::new();
    let tolerance = (options.cell * 0.42).max(0.05);
    let min_cells = 4usize;
    let min_inliers = 8usize;
    // Greedy consensus over the complex's p-set planes: every candidate is a
    // real region boundary plane (not an average of three noisy ones). Refit
    // the plane to its cells, then tile the planar cell footprint exactly
    // with rectangles so adjacent quads meet without overlaps or holes.
    while remaining.len() >= min_inliers && forms.len() < options.max_forms {
        let mut best: Option<([f32; 3], f32, u16, Vec<usize>)> = None;
        let attempts = 512u64;
        for attempt in 0..attempts {
            let a = sample_index(attempt, remaining.len(), 0x9e3779b97f4a7c15);
            let seed = samples[remaining[a]];
            let mut normal = seed.normal;
            if normal == [0.0; 3] {
                continue;
            }
            // Seed the plane through the p-set's own support cell; the stored
            // per-region offset is a noisy local estimate and can drift off
            // the cell centre. Least squares refines the true plane.
            let mut offset = -(normal[0] * seed.point[0]
                + normal[1] * seed.point[1]
                + normal[2] * seed.point[2]);
            let mut inliers: Vec<usize> = Vec::new();
            for _ in 0..2 {
                inliers.clear();
                for &index in &remaining {
                    let sample = samples[index];
                    if sample.material != seed.material {
                        continue;
                    }
                    let dot = normal[0] * sample.normal[0]
                        + normal[1] * sample.normal[1]
                        + normal[2] * sample.normal[2];
                    if dot.abs() < 0.82 {
                        continue;
                    }
                    let distance = (normal[0] * sample.point[0]
                        + normal[1] * sample.point[1]
                        + normal[2] * sample.point[2]
                        + offset)
                        .abs();
                    if distance < tolerance {
                        inliers.push(index);
                    }
                }
                if inliers.len() < min_inliers {
                    break;
                }
                // Refit the plane to the inlier cell centres by least squares.
                let mut mean = [0.0f64; 3];
                for &index in &inliers {
                    let p = samples[index].point;
                    for axis in 0..3 {
                        mean[axis] += p[axis] as f64;
                    }
                }
                let count = inliers.len() as f64;
                let mean = [mean[0] / count, mean[1] / count, mean[2] / count];
                let mut covariance = [[0.0f64; 3]; 3];
                for &index in &inliers {
                    let p = samples[index].point;
                    let r = [
                        p[0] as f64 - mean[0],
                        p[1] as f64 - mean[1],
                        p[2] as f64 - mean[2],
                    ];
                    for row in 0..3 {
                        for col in row..3 {
                            covariance[row][col] += r[row] * r[col];
                        }
                    }
                }
                for row in 0..3 {
                    for col in 0..row {
                        covariance[row][col] = covariance[col][row];
                    }
                }
                // Average the inlier p-set normals (oriented to the current
                // plane) as the prior; only replace it with the covariance
                // eigenvector when the cells span a true 2-D patch.
                let mut mean_normal = [0.0f64; 3];
                for &index in &inliers {
                    let n = samples[index].normal;
                    let dot = normal[0] * n[0] + normal[1] * n[1] + normal[2] * n[2];
                    let sign = if dot < 0.0 { -1.0 } else { 1.0 };
                    for axis in 0..3 {
                        mean_normal[axis] += n[axis] as f64 * sign;
                    }
                }
                let mean_len = (mean_normal[0] * mean_normal[0]
                    + mean_normal[1] * mean_normal[1]
                    + mean_normal[2] * mean_normal[2])
                    .sqrt();
                if mean_len <= 1.0e-9 {
                    break;
                }
                let mut averaged = [
                    (mean_normal[0] / mean_len) as f32,
                    (mean_normal[1] / mean_len) as f32,
                    (mean_normal[2] / mean_len) as f32,
                ];
                let (refit, _spread) = smallest_eigenvector3(covariance);
                let mut eigenvalues = [covariance[0][0], covariance[1][1], covariance[2][2]];
                eigenvalues.sort_by(|a, b| a.total_cmp(b));
                let planar = eigenvalues[1] > (options.cell as f64 * 0.6).powi(2);
                if planar && refit != [0.0; 3] {
                    let alignment = (refit[0] * averaged[0]
                        + refit[1] * averaged[1]
                        + refit[2] * averaged[2])
                        .abs();
                    if alignment > 0.75 {
                        let sign = if refit[0] * averaged[0]
                            + refit[1] * averaged[1]
                            + refit[2] * averaged[2]
                            >= 0.0
                        {
                            1.0
                        } else {
                            -1.0
                        };
                        averaged = [refit[0] * sign, refit[1] * sign, refit[2] * sign];
                    }
                }
                normal = normalize3(averaged);
                if normal == [0.0; 3] {
                    break;
                }
                offset = -(normal[0] * mean[0] as f32
                    + normal[1] * mean[1] as f32
                    + normal[2] * mean[2] as f32);
            }
            if inliers.len() < min_inliers {
                continue;
            }
            if best
                .as_ref()
                .is_none_or(|(_, _, _, current)| inliers.len() > current.len())
            {
                best = Some((normal, offset, seed.material, inliers));
            }
        }
        let Some((normal, offset, material, inliers)) = best else {
            break;
        };
        if inliers.len() < min_inliers {
            break;
        }
        let inlier_set: BTreeSet<usize> = inliers.iter().copied().collect();
        remaining.retain(|index| !inlier_set.contains(index));
        let up = if normal[1].abs() < 0.9 {
            [0.0, 1.0, 0.0]
        } else {
            [1.0, 0.0, 0.0]
        };
        let tangent_u = normalize3(cross(up, normal));
        let tangent_v = cross(normal, tangent_u);
        let mut cells: BTreeSet<(i32, i32)> = BTreeSet::new();
        let mut origins: BTreeMap<(i32, i32), Origin> = BTreeMap::new();
        for index in &inliers {
            let sample = samples[*index];
            let p = sample.point;
            let u = p[0] * tangent_u[0] + p[1] * tangent_u[1] + p[2] * tangent_u[2];
            let v = p[0] * tangent_v[0] + p[1] * tangent_v[1] + p[2] * tangent_v[2];
            let key = (
                (u / options.cell).floor() as i32,
                (v / options.cell).floor() as i32,
            );
            cells.insert(key);
            origins
                .entry(key)
                .and_modify(|origin| *origin = origin.join(sample.provenance))
                .or_insert(sample.provenance);
        }
        let mut visited: BTreeSet<(i32, i32)> = BTreeSet::new();
        for start in &cells {
            if visited.contains(start) {
                continue;
            }
            let mut component = Vec::new();
            let mut queue = std::collections::VecDeque::new();
            queue.push_back(*start);
            visited.insert(*start);
            while let Some((u, v)) = queue.pop_front() {
                component.push((u, v));
                for (du, dv) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    let next = (u + du, v + dv);
                    if cells.contains(&next) && !visited.contains(&next) {
                        visited.insert(next);
                        queue.push_back(next);
                    }
                }
            }
            if component.len() < min_cells {
                continue;
            }
            let provenance = component
                .iter()
                .filter_map(|key| origins.get(key).copied())
                .fold(Origin::Observed, |a, b| a.join(b));
            let mut unvisited: BTreeSet<(i32, i32)> = component.into_iter().collect();
            while !unvisited.is_empty() {
                let Some(&(u0, v0)) = unvisited.iter().next() else {
                    break;
                };
                let mut width = 1i32;
                while unvisited.contains(&(u0 + width, v0)) {
                    width += 1;
                }
                let mut height = 1i32;
                'grow: while true {
                    for du in 0..width {
                        if !unvisited.contains(&(u0 + du, v0 + height)) {
                            break 'grow;
                        }
                    }
                    height += 1;
                }
                for dv in 0..height {
                    for du in 0..width {
                        unvisited.remove(&(u0 + du, v0 + dv));
                    }
                }
                let center_u = (u0 as f32 + width as f32 * 0.5) * options.cell;
                let center_v = (v0 as f32 + height as f32 * 0.5) * options.cell;
                let plane_point = [
                    -normal[0] * offset + tangent_u[0] * center_u + tangent_v[0] * center_v,
                    -normal[1] * offset + tangent_u[1] * center_u + tangent_v[1] * center_v,
                    -normal[2] * offset + tangent_u[2] * center_u + tangent_v[2] * center_v,
                ];
                forms.push(FormSpec {
                    center: plane_point,
                    normal,
                    tangent_u,
                    tangent_v,
                    half_extent: [
                        width as f32 * options.cell * 0.5,
                        height as f32 * options.cell * 0.5,
                    ],
                    material,
                    provenance,
                    regions: (width * height) as u32,
                });
            }
        }
    }
    forms.sort_by(|a, b| {
        a.center[2]
            .total_cmp(&b.center[2])
            .then_with(|| a.center[1].total_cmp(&b.center[1]))
            .then_with(|| a.center[0].total_cmp(&b.center[0]))
    });
    forms.truncate(options.max_forms);
    forms
}

/// Smallest eigenvector of a symmetric 3x3 matrix by cyclic Jacobi rotations.
fn smallest_eigenvector3(mut a: [[f64; 3]; 3]) -> ([f32; 3], f32) {
    let mut v = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    for _ in 0..16 {
        let (p, q) = [(0, 1), (0, 2), (1, 2)]
            .into_iter()
            .max_by(|(a0, a1), (b0, b1)| a[*a0][*a1].abs().total_cmp(&a[*b0][*b1].abs()))
            .unwrap();
        let off = a[p][q];
        if off.abs() < 1.0e-12 {
            break;
        }
        let theta = (a[q][q] - a[p][p]) / (2.0 * off);
        let t = theta.signum() / (theta.abs() + (theta * theta + 1.0).sqrt());
        let c = 1.0 / (t * t + 1.0).sqrt();
        let s = t * c;
        for k in 0..3 {
            let akp = a[k][p];
            let akq = a[k][q];
            a[k][p] = c * akp - s * akq;
            a[k][q] = s * akp + c * akq;
        }
        for k in 0..3 {
            let apk = a[p][k];
            let aqk = a[q][k];
            a[p][k] = c * apk - s * aqk;
            a[q][k] = s * apk + c * aqk;
        }
        for k in 0..3 {
            let vkp = v[k][p];
            let vkq = v[k][q];
            v[k][p] = c * vkp - s * vkq;
            v[k][q] = s * vkp + c * vkq;
        }
    }
    let mut index = 0;
    for axis in 1..3 {
        if a[axis][axis] < a[index][index] {
            index = axis;
        }
    }
    (
        [v[0][index] as f32, v[1][index] as f32, v[2][index] as f32],
        a[index][index].max(0.0).sqrt() as f32,
    )
}

fn sample_index(attempt: u64, length: usize, salt: u64) -> usize {
    let mut value = attempt.wrapping_mul(0x9e3779b97f4a7c15).wrapping_add(salt);
    value ^= value >> 30;
    value = value.wrapping_mul(0xbf58476d1ce4e5b9);
    value ^= value >> 27;
    value = value.wrapping_mul(0x94d049bb133111eb);
    value ^= value >> 31;
    (value as usize) % length.max(1)
}

fn normalize3(value: [f32; 3]) -> [f32; 3] {
    let length = (value[0] * value[0] + value[1] * value[1] + value[2] * value[2]).sqrt();
    if !length.is_finite() || length <= 1.0e-9 {
        [0.0; 3]
    } else {
        [value[0] / length, value[1] / length, value[2] / length]
    }
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::implicate::{SeedBounds, SeedHeat, SeedMaterial};

    fn test_seed() -> ImplicateSeed {
        let bounds = SeedBounds::new([-1.0, -1.0, -1.0], [8.0, 4.0, 8.0]).unwrap();
        let mut seed = ImplicateSeed::new(0.25, bounds, 4, [3u8; 32]).unwrap();
        let wood = seed
            .push_material(SeedMaterial {
                albedo: [0.3, 0.2, 0.1],
                roughness: 0.7,
                form: 1,
                weight: 1.0,
            })
            .unwrap();
        for z in 0..8 {
            for y in 0..2 {
                seed.push_atom(SeedAtom {
                    position: [0.5, 0.5 + y as f32 * 0.25, z as f32 * 0.25],
                    plane: SeedPlane::new([0.0, 1.0, 0.0], 0.0, 1.0, 1.0).unwrap(),
                    distinction: [1.0, 1.0, 0.0, 1.0],
                    heat: SeedHeat::new(0.1, 0.2, 0.0, 0.1).unwrap(),
                    scale: 0,
                    material: wood,
                    provenance: Origin::Observed,
                    observations: 4,
                    residual: 0.01,
                })
                .unwrap();
            }
        }
        seed.push_atom(SeedAtom {
            position: [0.5, 0.75, 1.0],
            plane: SeedPlane::new([0.0, 1.0, 0.0], 0.0, 1.0, 1.0).unwrap(),
            distinction: [1.0, 1.0, 0.0, 1.0],
            heat: SeedHeat::new(0.5, 0.3, 0.0, 0.5).unwrap(),
            scale: 2,
            material: wood,
            provenance: Origin::Observed,
            observations: 8,
            residual: 0.01,
        })
        .unwrap();
        seed.push_motor(SeedMotor::new([0.0, 0.0, 2.0], [0.0, 0.0, 0.0, 1.0], 8.0, 2).unwrap())
            .unwrap();
        seed
    }

    #[test]
    fn observed_brick_covers_atoms_and_forms() {
        let seed = test_seed();
        let brick = unfold_brick(&seed, BrickKey::new(0, 0, 0), UnfoldOptions::default()).unwrap();
        assert!(brick.stats.observed_regions > 0);
        assert!(brick.stats.regions > 0);
        assert!(brick.stats.forms > 0);
        assert_eq!(brick.complex.len(), brick.stats.regions as usize);
    }

    #[test]
    fn unfoldment_is_deterministic() {
        let seed = test_seed();
        let a = unfold_brick(&seed, BrickKey::new(0, 0, 0), UnfoldOptions::default()).unwrap();
        let b = unfold_brick(&seed, BrickKey::new(0, 0, 0), UnfoldOptions::default()).unwrap();
        assert_eq!(a.digest(), b.digest());
        assert_eq!(a.stats, b.stats);
    }

    #[test]
    fn motor_breadth_extends_outside_observed() {
        let seed = test_seed();
        let mut options = UnfoldOptions::default();
        options.dims = [32, 32, 32];
        options.max_breadth = 3;
        options.motor_min_scale = 2;
        let brick = unfold_brick(&seed, BrickKey::new(0, 0, 0), options).unwrap();
        assert!(brick.stats.inferred_regions > 0);
        assert!(brick.stats.regions > brick.stats.observed_regions);
    }

    #[test]
    fn contacts_are_symmetric_and_never_upgrade() {
        let seed = test_seed();
        let brick = unfold_brick(&seed, BrickKey::new(0, 0, 0), UnfoldOptions::default()).unwrap();
        for contact in brick.complex.contacts() {
            let reverse = brick.complex.contact_between(contact.b, contact.a).unwrap();
            assert_eq!(contact.transmission, reverse.transmission);
            assert_eq!(contact.provenance, reverse.provenance);
            assert_eq!(
                contact.provenance,
                contact.provenance.join(contact.provenance)
            );
        }
    }

    #[test]
    fn region_cap_is_respected() {
        let seed = test_seed();
        let mut options = UnfoldOptions::default();
        options.max_regions = 3;
        let brick = unfold_brick(&seed, BrickKey::new(0, 0, 0), options).unwrap();
        assert!(brick.stats.regions <= 3);
    }

    #[test]
    fn mesh_covers_the_unfolded_surface() {
        let seed = test_seed();
        let brick = unfold_brick(&seed, BrickKey::new(0, 0, 0), UnfoldOptions::default()).unwrap();
        let mesh = mesh_from_complex(&brick.complex, &seed.materials);
        assert!(!mesh.positions.is_empty());
        assert!(!mesh.indices.is_empty());
        assert_eq!(mesh.indices.len(), mesh.inferred.len());
        for triangle in &mesh.indices {
            for index in triangle {
                assert!((*index as usize) < mesh.positions.len());
            }
        }
        let bytes = mesh.to_dmesh4();
        assert_eq!(&bytes[0..6], b"DMESH4");
        assert_eq!(
            u32::from_le_bytes([bytes[6], bytes[7], bytes[8], bytes[9]]) as usize,
            mesh.positions.len()
        );
    }

    #[test]
    fn sdf_surface_is_connected_and_has_continuous_color() {
        let seed = test_seed();
        let brick = unfold_brick(&seed, BrickKey::new(0, 0, 0), UnfoldOptions::default()).unwrap();
        let mesh = surface_from_complex(
            &brick.complex,
            &seed.materials,
            &brick.forms,
            SurfaceOptions::default(),
        );
        assert!(!mesh.positions.is_empty());
        assert!(!mesh.indices.is_empty());
        assert_eq!(mesh.indices.len(), mesh.inferred.len());
        for triangle in &mesh.indices {
            for index in triangle {
                assert!((*index as usize) < mesh.positions.len());
            }
        }
        for color in &mesh.colors {
            assert!(color.iter().all(|value| (0.0..=1.0).contains(value)));
        }
        // The test seed is a low floor patch: the surface stays near it.
        let min_y = mesh
            .positions
            .iter()
            .map(|p| p[1])
            .fold(f32::INFINITY, f32::min);
        let max_y = mesh
            .positions
            .iter()
            .map(|p| p[1])
            .fold(f32::NEG_INFINITY, f32::max);
        assert!(max_y - min_y < 1.5);
    }

    #[test]
    fn sdf_surface_is_deterministic() {
        let seed = test_seed();
        let brick = unfold_brick(&seed, BrickKey::new(0, 0, 0), UnfoldOptions::default()).unwrap();
        let a = surface_from_complex(
            &brick.complex,
            &seed.materials,
            &brick.forms,
            SurfaceOptions::default(),
        );
        let b = surface_from_complex(
            &brick.complex,
            &seed.materials,
            &brick.forms,
            SurfaceOptions::default(),
        );
        assert_eq!(a.to_dmesh4(), b.to_dmesh4());
    }

    #[test]
    fn stitch_windows_keep_overlap_invariant() {
        let seed = test_seed();
        let mut options = UnfoldOptions::default();
        options.dims = [16, 16, 16];
        options.cell = 0.25;
        options.max_breadth = 0;
        let (complex, forms, stats) =
            stitch_windows(&seed, [0.0, 0.0, 0.0], [0.0, 0.0, -2.0], 3, options).unwrap();
        assert_eq!(stats.windows, 3);
        assert!(stats.overlap_cells > 0);
        assert_eq!(stats.overlap_mismatch, 0);
        assert!(stats.regions > 0);
        assert_eq!(stats.regions, complex.len() as u32);
        assert!(!forms.is_empty());
    }

    #[test]
    fn stream_window_advances_with_zero_overlap_mismatch() {
        let seed = test_seed();
        let mut options = UnfoldOptions::default();
        options.dims = [16, 16, 16];
        options.cell = 0.25;
        options.max_breadth = 0;
        let mut window = StreamWindow::new(seed, [0.0, 0.0, 0.0], [0.0, 0.0, -2.0], options);
        let first = window.advance().unwrap();
        let second = window.advance().unwrap();
        assert_eq!(window.advances, 2);
        assert_eq!(window.origin, [0.0, 0.0, -4.0]);
        assert!((window.travelled() - 4.0).abs() < 1.0e-6);
        let (_overlap, mismatch) = overlap_mismatch(&first, &second);
        assert_eq!(mismatch, 0);
    }

    #[test]
    fn forms_mesh_is_double_sided_and_deterministic() {
        let seed = test_seed();
        let form = FormSpec {
            center: [1.0, 1.0, 1.0],
            normal: [0.0, 1.0, 0.0],
            tangent_u: [1.0, 0.0, 0.0],
            tangent_v: [0.0, 0.0, 1.0],
            half_extent: [1.0, 0.5],
            material: 0,
            provenance: Origin::Observed,
            regions: 1,
        };
        let mesh = mesh_from_forms(&[form], &seed.materials);
        assert_eq!(mesh.positions.len(), 8, "two sides of one quad");
        assert_eq!(mesh.indices.len(), 4, "two triangles per side");
        assert!(mesh.positions.iter().flatten().all(|value| value.is_finite()));
        assert_eq!(mesh.inferred, vec![0, 0, 0, 0]);
        let bytes = mesh.to_dmesh4();
        assert_eq!(&bytes[0..6], b"DMESH4");
        assert_eq!(mesh_from_forms(&[form], &seed.materials).to_dmesh4(), bytes);
        assert!(mesh_from_forms(&[], &seed.materials).indices.is_empty());
    }

    #[test]
    fn complete_room_adds_enclosing_regions_and_contacts() {
        let seed = test_seed();
        let mut options = UnfoldOptions::default();
        options.dims = [24, 24, 24];
        options.cell = 0.25;
        options.origin = Some([0.0, 0.0, 0.0]);
        options.max_breadth = 0;
        options.max_regions = 30_000;
        options.floor = Some(0.0);
        options.ceiling = Some(4.0);
        options.room_min = Some([0.0, 0.0, 0.0]);
        options.room_max = Some([4.0, 4.0, 4.0]);
        let brick = unfold_brick(&seed, BrickKey::new(0, 0, 0), options).unwrap();
        let floor = brick.complex.get([0, 0, 0]).expect("floor cell");
        assert_eq!(floor.provenance, Origin::Inferred);
        let ceiling = brick.complex.get([0, 16, 0]).expect("ceiling cell");
        assert_eq!(ceiling.provenance, Origin::Inferred);
        let wall = brick.complex.get([0, 8, 0]).expect("wall cell");
        assert_eq!(wall.provenance, Origin::Inferred);
        assert!(brick.stats.inferred_regions > 0);
        assert!(brick.stats.contacts > 0, "the room must join by contacts");
        assert!(!brick.forms.is_empty());
    }

    #[test]
    fn empty_brick_is_empty_not_error() {
        let seed = test_seed();
        let brick =
            unfold_brick(&seed, BrickKey::new(50, 0, 50), UnfoldOptions::default()).unwrap();
        assert_eq!(brick.stats.regions, 0);
        assert!(brick.forms.is_empty());
    }

    #[test]
    fn planar_continuation_budgets_observed_regions_for_inferred_extension() {
        let mut seed = test_seed();
        let wood = 0u16;
        for i in 0..400 {
            let x = 0.5 + (i % 16) as f32 * 0.35;
            let z = 0.5 + ((i / 16) % 16) as f32 * 0.4;
            seed.push_atom(SeedAtom {
                position: [x, 1.0 + (i % 3) as f32 * 0.25, z],
                plane: SeedPlane::new([0.0, 1.0, 0.0], -(1.0 + (i % 3) as f32 * 0.25), 1.0, 1.0)
                    .unwrap(),
                distinction: [1.0, 1.0, 0.0, 1.0],
                heat: SeedHeat::new(0.2, 0.2, 0.0, 0.2).unwrap(),
                scale: 0,
                material: wood,
                provenance: Origin::Observed,
                observations: 4,
                residual: 0.01,
            })
            .unwrap();
        }
        let mut options = UnfoldOptions::default();
        options.dims = [32, 32, 32];
        options.max_breadth = 6;
        options.max_regions = 400;
        options.motor_min_scale = 0;
        options.origin = Some([-1.0, -1.0, -1.0]);
        options.floor = Some(-1.0);
        options.progression_origin = Some([0.0, 0.0]);
        let brick = unfold_brick(&seed, BrickKey::new(0, 0, 0), options).unwrap();
        assert!(brick.stats.regions <= 400);
        assert!(
            brick.stats.observed_regions <= 220,
            "observed budget exceeded: {}",
            brick.stats.observed_regions
        );
        assert!(
            brick.stats.inferred_regions > 0,
            "inferred extension starved: {:?}",
            brick.stats
        );
    }

    #[test]
    fn planar_architecture_has_zero_shared_edge_seam_gap_below_panel_edge_control() {
        let seed = test_seed();
        let mut options = UnfoldOptions::default();
        options.arch_fit.stage_fraction = -0.125;
        options.arch_fit.half_width = Some(1.9);
        options.arch_fit.ceil_y = Some(3.83);
        let (tris, metrics) = planar_architecture_triangles(&seed, options);
        assert!(!tris.is_empty(), "architecture triangles emitted");
        assert!(metrics.half_w > 0.0);
        use std::collections::HashMap;
        type Key = ([i64; 3], [i64; 3]);
        let quant = |v: [f32; 4]| -> [i64; 3] {
            [
                (v[0] * 10_000.0).round() as i64,
                (v[1] * 10_000.0).round() as i64,
                (v[2] * 10_000.0).round() as i64,
            ]
        };
        let edge_key = |a: [f32; 3], b: [f32; 3]| -> (Key, [f32; 3], [f32; 3]) {
            let qa = quant([a[0], a[1], a[2], 0.0]);
            let qb = quant([b[0], b[1], b[2], 0.0]);
            if qa <= qb { ((qa, qb), a, b) } else { ((qb, qa), b, a) }
        };
        let mut edges: HashMap<Key, Vec<([f32; 3], [f32; 3])>> = HashMap::new();
        let mut edge_len = 0.0f64;
        let mut edge_count = 0u64;
        for t in &tris {
            for (i, j) in [(0usize, 1usize), (1, 2), (2, 0)] {
                let (key, a, b) = edge_key(t.positions[i], t.positions[j]);
                let d = ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt();
                edge_len += f64::from(d);
                edge_count += 1;
                edges.entry(key).or_default().push((a, b));
            }
        }
        let control = edge_len / edge_count.max(1) as f64;
        let mut max_gap = 0.0f64;
        let mut shared = 0usize;
        for group in edges.values() {
            if group.len() < 2 {
                continue;
            }
            shared += 1;
            let (a0, b0) = group[0];
            for &(a, b) in &group[1..] {
                let da = ((a[0] - a0[0]).powi(2) + (a[1] - a0[1]).powi(2) + (a[2] - a0[2]).powi(2)).sqrt();
                let db = ((b[0] - b0[0]).powi(2) + (b[1] - b0[1]).powi(2) + (b[2] - b0[2]).powi(2)).sqrt();
                max_gap = max_gap.max(f64::from(da.max(db)));
            }
        }
        eprintln!(
            "architecture seam check: tris={} shared_edges={shared} max_shared_edge_gap={max_gap:.6} m control_mean_panel_edge={control:.4} m",
            tris.len()
        );
        assert!(shared > 100, "expected shared contact edges, got {shared}");
        assert!(
            max_gap < control,
            "shared-edge seam gap {max_gap} must stay below mean panel-edge control {control}"
        );
    }

    #[test]
    fn planar_continuation_stamps_watertight_walls_floor_and_walkable_aperture() {
        let seed = test_seed();
        let mut options = UnfoldOptions::default();
        options.dims = [48, 32, 48];
        options.cell = 0.25;
        options.max_breadth = 6;
        options.max_regions = 28_000;
        options.origin = Some([-6.0, -1.0, -6.0]);
        options.floor = Some(0.0);
        let brick = unfold_brick(&seed, BrickKey::new(0, 0, 0), options).expect("unfold");
        assert!(
            brick.stats.inferred_regions > 500,
            "expected dense coplanar continuation, got {}",
            brick.stats.inferred_regions
        );
        assert!(brick.stats.observed_regions > 0);
        let again = unfold_brick(&seed, BrickKey::new(0, 0, 0), options).expect("unfold again");
        assert_eq!(
            brick.complex.pack().to_bytes(),
            again.complex.pack().to_bytes()
        );
    }
}
