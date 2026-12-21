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

use crate::capture::{ProjectionSubspace, ProjectionSubspaceKind};
use crate::holon::{MAX_HOLON_PLANES, HolonComplex, HolonPlane, HolonRegion, HolonSupport};
use crate::implicate::{ImplicateSeed, SeedAtom, SeedBounds, SeedFeature, SeedMaterial, SeedMotor, SeedPlane, SeedRoom};
use crate::observed_world::{MeasuredRadiance, SpatialFormStats};
use crate::provenance::{Origin, ProducerRelation, ProvenanceRecord};
use crate::implicate::SeedBiomeMethods as _;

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
    /// Toroidal continuation period along the progression axis (metres).
    /// When set, the seed's inferred contact-closure grammar repeats modulo
    /// this period as labelled inferred copies so sliding windows keep a
    /// world-fixed, constant-memory leading slab.
    pub toroidal_period_m: Option<f32>,
    /// Observed start position on the horizontal plane. The procedural lattice
    /// is anchored here so the observed corridor opens into an aligned bay.
    pub progression_origin: Option<[f32; 2]>,
    /// Extend the window by periodic motor translations of the observed seed
    /// module (true periodic contact-matrix tiling) instead of a planar bay
    /// lattice.
    pub periodic_tiling: bool,
    /// Production observed-projection path (default true). False selects the
    /// archived grammar baseline only in `cfg(test)` diagnostics; production
    /// ignores it and uses observed contacts/features + inferred closure.
    pub observed_projection: bool,
    /// Negative-control option: keep only observed carriers; no inferred
    /// motor extension or inferred closure is generated or retained.
    pub observed_only: bool,
    /// Seed-feature-driven inferred dressing (console banks, monitor stacks,
    /// banners, plinths, beams). Default true; a runtime appearance option may
    /// disable it to isolate measured feature carriers.
    pub closure_dressing: bool,
    /// Measured feature/luminaire carriers (diagnostic isolation toggle).
    pub feature_carriers: bool,
    /// Maximum protrusion for wall feature carriers (metres).
    pub feature_wall_depth: f32,
    /// Iterative start-fit overrides for exact continuous architecture.
    pub arch_fit: ArchFit,
    /// Optional measured capture subspace (A4). `None` keeps the seed-derived
    /// frame; `OrthogonalExtrusion` aligns the continuation axis to the
    /// measured extrusion span; `Refused` suppresses inferred closure.
    pub capture_subspace: Option<ProjectionSubspace>,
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
            toroidal_period_m: None,
            periodic_tiling: false,
            observed_projection: true,
            observed_only: false,
            closure_dressing: true,
            feature_carriers: true,
            feature_wall_depth: 0.06,
            arch_fit: ArchFit::default(),
            capture_subspace: None,
        }
    }
}

/// Optional appearance closure carried by a support patch when the source
/// projection already determined material, emission and measured spatial form.
/// Neutral geometry remains `FormSpec`; renderer/carrier code may consume this
/// dual face without re-deriving it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct FormAppearance {
    pub role: u32,
    pub color: [f32; 3],
    pub emission: f32,
    pub roughness: f32,
    pub metallic: f32,
    pub form_scale: f32,
    pub form: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spatial: Option<SpatialFormStats>,
    pub provenance: ProvenanceRecord,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_corners: Option<[[f32; 3]; 4]>,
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
    /// Optional appearance closure from a richer source projection.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub appearance: Option<FormAppearance>,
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
    let observed_budget = if options.max_breadth > 2 && !options.observed_only {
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

    if !options.observed_only {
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
    if options.observed_only {
        // Observed-only control: no inferred motor extension.
    } else if options.max_breadth > 2 && options.periodic_tiling {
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
        let (_, lamps, accent) = unfold_contact_closure(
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
        if options.toroidal_period_m.is_none()
            && region.memory_slot == 0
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
    /// Seed material index carried from the projected `ArchQuad`.
    pub material: u16,
    /// Reflectance roughness from the seed Holon material record.
    pub roughness: f32,
    /// Reflectance metallic weight from the seed Holon material record.
    pub metallic: f32,
    /// Measured FormSpec micro-form scale (cycles/m); 0 keeps the authored
    /// fallback pitch per whitepaper §3.4.
    pub form_scale: f32,
    /// Observed wall micro-form kind (MaterialForm::WOOD etc.); 0 falls back
    /// to the running-bond masonry law.
    pub form: u32,
    /// Measured support spatial form carried from the observed material
    /// p-set; `None` keeps the named descriptor prior.
    pub spatial: Option<SpatialFormStats>,
    /// Explicit producer provenance of this carrier primitive. Grammar-built
    /// geometry is labelled `Inferred`; an observed-contact projection must
    /// carry `Observed` from its seed records.
    pub provenance: ProvenanceRecord,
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
    /// Seed closure phase selected the enclosed room-level projection
    /// (`H_a < H_m * H_s`) rather than the open-bay corridor/courtyard
    /// projection.
    pub masonry: bool,
}

/// Parameters of the generated architecture that the iterative start-fit
/// solver may refine against masked observed frames. Defaults are the
/// seed-derived values; environment overrides let the solver evaluate
/// candidates without rebuilding.
#[derive(Clone, Copy, Debug)]
pub struct ArchFit {
    pub stage_fraction: f32,
    pub half_width: Option<f32>,
    pub floor_y: Option<f32>,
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
            floor_y: None,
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
            ambient: [0.04, 0.05, 0.035],
            light_gain: 0.75,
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
            rheo_env::var(name).ok()?.parse::<f32>().ok().filter(|v| v.is_finite())
        };
        if let Some(v) = num("RHEO_FIT_STAGE_FRACTION") { f.stage_fraction = v; }
        if let Some(v) = num("RHEO_FIT_HALF_W") { f.half_width = Some(v); }
        if let Some(v) = num("RHEO_FIT_FLOOR_Y") { f.floor_y = Some(v); }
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
/// One exact continuous boundary quad: the common primitive that projects to
/// both the renderer's triangle carrier and the Holon support/contact complex
/// (whitepaper §3.1.4).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArchQuad {
    pub corners: [[f32; 3]; 4],
    pub normal: [f32; 3],
    pub color: [f32; 3],
    pub emission: f32,
    /// Material-family indexing hint; never a renderer type branch.
    pub role: u32,
    pub material: u16,
    pub roughness: f32,
    pub metallic: f32,
    pub form_scale: f32,
    /// Observed wall micro-form kind; 0 falls back to the masonry wall law.
    pub form: u32,
    /// Measured support spatial form carried from the observed material
    /// p-set; `None` keeps the named descriptor prior.
    pub spatial: Option<SpatialFormStats>,
    /// Explicit producer provenance on the common projection primitive.
    pub provenance: ProvenanceRecord,
}

/// Explicit material/surface form descriptors carried by architecture quads.
/// The one descriptor/prior table lives in `surface_form`; these names are
/// compatibility aliases for existing callers and tests.
pub use crate::surface_form::{
    SURFACE_FORM_DESCRIPTOR_ACCENT as ARCH_FORM_ACCENT,
    SURFACE_FORM_DESCRIPTOR_CEILING as ARCH_FORM_CEILING,
    SURFACE_FORM_DESCRIPTOR_CROWN_TRIM as ARCH_FORM_CROWN_TRIM,
    SURFACE_FORM_DESCRIPTOR_DARK_REVEAL as ARCH_FORM_DARK_REVEAL,
    SURFACE_FORM_DESCRIPTOR_DECAL as ARCH_FORM_DECAL,
    SURFACE_FORM_DESCRIPTOR_DOOR as ARCH_FORM_DOOR,
    SURFACE_FORM_DESCRIPTOR_FLOOR as ARCH_FORM_FLOOR,
    SURFACE_FORM_DESCRIPTOR_LAMP as ARCH_FORM_LAMP,
    SURFACE_FORM_DESCRIPTOR_MACHINE as ARCH_FORM_MACHINE,
    SURFACE_FORM_DESCRIPTOR_RIB as ARCH_FORM_RIB,
    SURFACE_FORM_DESCRIPTOR_SCREEN as ARCH_FORM_SCREEN,
    SURFACE_FORM_DESCRIPTOR_VENT as ARCH_FORM_VENT,
    SURFACE_FORM_DESCRIPTOR_WALL_MASONRY as ARCH_FORM_WALL_MASONRY,
    SURFACE_FORM_DESCRIPTOR_WALL_PANEL as ARCH_FORM_WALL_PANEL,
    SURFACE_FORM_DESCRIPTOR_WALL_TIMBER as ARCH_FORM_WALL_TIMBER,
};

/// Canonical descriptor for a measured seed material form.
pub use crate::surface_form::material_form_descriptor;

/// Carrier-class fallback prior id for an unmeasured material form; measured
/// forms keep their canonical material-form descriptor.
fn surface_carrier_descriptor(material_form: u32, fallback: u32) -> u32 {
    if material_form == 0 {
        fallback
    } else {
        material_form_descriptor(material_form)
    }
}

/// Explicit wall-stock descriptor from measured wall material form.
fn wall_carrier_descriptor(material_form: u32) -> u32 {
    match material_form {
        1 => ARCH_FORM_WALL_TIMBER,
        9 => ARCH_FORM_WALL_PANEL,
        10 => ARCH_FORM_DOOR,
        _ => ARCH_FORM_WALL_MASONRY,
    }
}

/// Compile one architecture carrier row through the one `SurfaceForm` law.
/// Measured albedo/roughness/metallic/emission propagate; unmeasured scale and
/// spatial basis come from the named descriptor prior.
#[allow(clippy::too_many_arguments)]
fn arch_surface_form(
    material: u16,
    role: u32,
    material_form: u32,
    descriptor: Option<u32>,
    albedo: [f32; 3],
    roughness: f32,
    metallic: f32,
    emission: f32,
    form_scale: f32,
    provenance: ProvenanceRecord,
) -> crate::surface_form::SurfaceForm {
    arch_surface_form_spatial(
        material,
        role,
        material_form,
        descriptor,
        albedo,
        roughness,
        metallic,
        emission,
        form_scale,
        None,
        provenance,
    )
}

#[allow(clippy::too_many_arguments)]
fn arch_surface_form_spatial(
    material: u16,
    role: u32,
    material_form: u32,
    descriptor: Option<u32>,
    albedo: [f32; 3],
    roughness: f32,
    metallic: f32,
    emission: f32,
    form_scale: f32,
    spatial: Option<SpatialFormStats>,
    provenance: ProvenanceRecord,
) -> crate::surface_form::SurfaceForm {
    crate::surface_form::SurfaceForm::from_carrier(&crate::surface_form::SurfaceCarrierSample {
        slot: material,
        role,
        material_form,
        descriptor,
        albedo,
        roughness,
        metallic,
        emission,
        form_scale,
        spatial,
        order: None,
        appearance: None,
        coverage: None,
        confidence: None,
        provenance,
    })
}

fn descriptor_material_form(descriptor: u32) -> u32 {
    crate::surface_form::surface_form_prior(descriptor)
        .map_or(descriptor, |prior| prior.material_form)
}

impl ArchTriangle {
    /// Compile the unified `SurfaceForm` this carrier carries. Accepted as-is:
    /// descriptor/roughness/metallic/emission/scale/provenance are measured
    /// carrier fields; unmeasured spatial basis comes from the named prior.
    pub fn surface_form(&self) -> crate::surface_form::SurfaceForm {
        let material_form = descriptor_material_form(self.form);
        arch_surface_form_spatial(
            self.form.min(u16::MAX as u32) as u16,
            self.role,
            material_form,
            Some(self.form),
            self.color,
            self.roughness,
            self.metallic,
            self.emission,
            self.form_scale,
            self.spatial,
            self.provenance,
        )
    }

    /// Compile the unified `SurfaceForm` with the owning seed material's form
    /// identity (exact descriptor and material-identity seed).
    pub fn surface_form_with_material(
        &self,
        material: &SeedMaterial,
    ) -> crate::surface_form::SurfaceForm {
        arch_surface_form_spatial(
            self.form.min(u16::MAX as u32) as u16,
            self.role,
            material.form,
            Some(self.form),
            self.color,
            self.roughness,
            self.metallic,
            self.emission,
            self.form_scale,
            self.spatial,
            self.provenance,
        )
    }
}

impl ArchQuad {
    /// Project this exact boundary quad into a support patch, preserving both
    /// neutral patch geometry and its appearance closure.
    pub fn to_form_spec(&self) -> Option<FormSpec> {
        let unit = |v: [f32; 3]| -> Option<[f32; 3]> {
            let length = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
            (length.is_finite() && length > 1.0e-6)
                .then_some([v[0] / length, v[1] / length, v[2] / length])
        };
        let normal = unit(self.normal)?;
        let mut center = [0.0f32; 3];
        for corner in self.corners {
            for axis in 0..3 {
                center[axis] += corner[axis] * 0.25;
            }
        }
        let edge_u = [
            self.corners[1][0] - self.corners[0][0],
            self.corners[1][1] - self.corners[0][1],
            self.corners[1][2] - self.corners[0][2],
        ];
        let edge_v = [
            self.corners[3][0] - self.corners[0][0],
            self.corners[3][1] - self.corners[0][1],
            self.corners[3][2] - self.corners[0][2],
        ];
        let tangent_u = unit(edge_u)?;
        let tangent_v = unit(edge_v)?;
        let mut min_u = f32::INFINITY;
        let mut max_u = f32::NEG_INFINITY;
        let mut min_v = f32::INFINITY;
        let mut max_v = f32::NEG_INFINITY;
        for corner in self.corners {
            let rel = [
                corner[0] - center[0],
                corner[1] - center[1],
                corner[2] - center[2],
            ];
            let u = rel[0] * tangent_u[0]
                + rel[1] * tangent_u[1]
                + rel[2] * tangent_u[2];
            let v = rel[0] * tangent_v[0]
                + rel[1] * tangent_v[1]
                + rel[2] * tangent_v[2];
            min_u = min_u.min(u);
            max_u = max_u.max(u);
            min_v = min_v.min(v);
            max_v = max_v.max(v);
        }
        let half_u = 0.5 * (max_u - min_u);
        let half_v = 0.5 * (max_v - min_v);
        if !(half_u.is_finite() && half_v.is_finite() && half_u > 1.0e-6 && half_v > 1.0e-6) {
            return None;
        }
        let mid_u = 0.5 * (min_u + max_u);
        let mid_v = 0.5 * (min_v + max_v);
        for axis in 0..3 {
            center[axis] += tangent_u[axis] * mid_u + tangent_v[axis] * mid_v;
        }
        Some(FormSpec {
            center,
            normal,
            tangent_u,
            tangent_v,
            half_extent: [half_u, half_v],
            material: self.material,
            provenance: self.provenance.origin,
            regions: 1,
            appearance: Some(FormAppearance {
                role: self.role,
                color: self.color,
                emission: self.emission,
                roughness: self.roughness,
                metallic: self.metallic,
                form_scale: self.form_scale,
                form: self.form,
                spatial: self.spatial,
                provenance: self.provenance,
                source_corners: Some(self.corners),
            }),
        })
    }

    /// Compile the unified `SurfaceForm` this carrier carries.
    pub fn surface_form(&self) -> crate::surface_form::SurfaceForm {
        let material_form = descriptor_material_form(self.form);
        arch_surface_form_spatial(
            self.material,
            self.role,
            material_form,
            Some(self.form),
            self.color,
            self.roughness,
            self.metallic,
            self.emission,
            self.form_scale,
            self.spatial,
            self.provenance,
        )
    }

    /// Compile the unified `SurfaceForm` with the owning seed material's form
    /// identity (exact descriptor and material-identity seed).
    pub fn surface_form_with_material(
        &self,
        material: &SeedMaterial,
    ) -> crate::surface_form::SurfaceForm {
        arch_surface_form_spatial(
            self.material,
            self.role,
            material.form,
            Some(self.form),
            self.color,
            self.roughness,
            self.metallic,
            self.emission,
            self.form_scale,
            self.spatial,
            self.provenance,
        )
    }
}

/// Seed-derived metric frame shared by the Holon complex projection and the
/// exact continuous boundary projection. One law, one frame.
#[derive(Clone, Copy, Debug)]
pub struct SeedFrame {
    pub origin: [f32; 3],
    pub high: [f32; 3],
    pub axis_u: [f32; 3],
    pub axis_v: [f32; 3],
    pub u_center: f32,
    pub v_anchor: f32,
    pub floor_y: f32,
    pub ceil_y: f32,
    pub has_ceiling: bool,
    pub half_w: f32,
    pub pitch: f32,
    pub u_pitch: f32,
    pub bay_u0: f32,
    pub u_min: f32,
    pub u_max: f32,
    pub v_min: f32,
    pub v_max: f32,
    pub door_half_u: f32,
    pub door_h: f32,
    pub y_facade_top: f32,
    pub mat_floor: u16,
    pub mat_wall_dark: u16,
    pub mat_wall_light: u16,
    pub mat_ceil: u16,
    pub mat_facade: u16,
    pub mat_stone: u16,
    pub mat_beam: u16,
    pub mat_accent: u16,
    pub enclosed: bool,
}

/// Serialisable diagnostics from one observed-projection/closure decision.
/// Gates and `world report` consume this instead of parsing stderr text.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct MixedDiagnostics {
    pub observed_quads: usize,
    pub inferred_quads: usize,
    pub observed_area: f32,
    pub envelope_area: f32,
    pub residual_atoms: usize,
    pub observed_atoms: usize,
}

/// One chamber in the inferential closure, with the exact invariants that
/// determine its emitted structure (for the diversity debug gate).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ClosureChamberReport {
    pub k: i32,
    pub region: usize,
    pub predecessor: Option<usize>,
    pub transition_weight: f32,
    pub form: u32,
    pub style: String,
    pub variant: u8,
    pub width: f32,
    pub length: f32,
    pub height: f32,
    pub openness: f32,
    pub light: [f32; 2],
    pub portal_kind: u8,
    pub opening: f32,
    pub door_half: f32,
    pub door_top: f32,
    pub annex: bool,
    pub annex_depth: f32,
    pub feature_count: usize,
    pub features_by_support: [usize; 3],
    pub observed_luminaire: bool,
    pub signature: String,
    #[serde(default)]
    pub node: usize,
    #[serde(default)]
    pub parent: Option<usize>,
    #[serde(default)]
    pub layer: i32,
    #[serde(default)]
    pub floor_y: f32,
    #[serde(default)]
    pub floor_level: Option<f32>,
    #[serde(default)]
    pub measured_floor_level: Option<f32>,
    #[serde(default)]
    pub ceiling_openness: f32,
    #[serde(default)]
    pub sky_openness: f32,
    #[serde(default)]
    pub measured_openness: f32,
    #[serde(default)]
    pub portal_width: f32,
    #[serde(default)]
    pub contact_count: usize,
    #[serde(default)]
    pub measured: bool,
    #[serde(default)]
    pub wall: u16,
    #[serde(default)]
    pub accent: u16,
    #[serde(default)]
    pub floor: u16,
    #[serde(default)]
    pub ceiling: u16,
    #[serde(default)]
    pub aspect: f32,
    #[serde(default)]
    pub extent: [f32; 3],
    #[serde(default)]
    pub object_count: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ClosureReport {
    pub chambers: Vec<ClosureChamberReport>,
    #[serde(default)]
    pub edges: Vec<ClosureEdgeReport>,
    #[serde(default)]
    pub branches: usize,
    #[serde(default)]
    pub loops: usize,
    #[serde(default)]
    pub components: usize,
    #[serde(default)]
    pub levels: usize,
    pub distinct_signatures: usize,
    pub repeated_ratio: f32,
    pub style_counts: BTreeMap<String, usize>,
    pub variant_counts: [usize; 3],
    pub digest: String,
}

impl ClosureReport {
    fn from_chambers_with_graph(
        chambers: Vec<ClosureChamberReport>,
        edges: Vec<ClosureEdgeReport>,
        branches: usize,
        loops: usize,
        components: usize,
        levels: usize,
    ) -> Self {
        let mut distinct = BTreeSet::new();
        let mut style_counts = BTreeMap::new();
        let mut variant_counts = [0usize; 3];
        let mut hasher = sha2::Sha256::new();
        use sha2::Digest as _;
        for chamber in &chambers {
            distinct.insert(chamber.signature.clone());
            *style_counts.entry(chamber.style.clone()).or_insert(0) += 1;
            variant_counts[(chamber.variant as usize).min(2)] += 1;
            hasher.update(chamber.signature.as_bytes());
        }
        for edge in &edges {
            hasher.update(serde_json::to_vec(edge).unwrap_or_default().as_slice());
        }
        let digest: String = hasher
            .finalize()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        let count = chambers.len();
        ClosureReport {
            chambers,
            edges,
            branches,
            loops,
            components,
            levels,
            distinct_signatures: distinct.len(),
            repeated_ratio: if count > 0 {
                1.0 - distinct.len() as f32 / count as f32
            } else {
                0.0
            },
            style_counts,
            variant_counts,
            digest,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ProjectionDiagnostics {
    pub supports: Option<usize>,
    pub residual_fraction: Option<f32>,
    pub residual_atoms: Option<usize>,
    pub observed_atoms: Option<usize>,
    pub residual_ok: bool,
    pub planar_rejection: Option<String>,
    pub feature_rejection: Option<String>,
    pub contact_coherent: bool,
    pub contact_area: f32,
    pub contact_max: f32,
    pub contact_ref: f32,
    pub contact_patches: usize,
    pub atoms: usize,
    pub surface_quads: usize,
    pub feature_quads: usize,
    pub projection_path: Option<String>,
    pub mixed: Option<MixedDiagnostics>,
    pub mixed_refusal: Option<String>,
    pub closure: Option<ClosureReport>,
    /// Pure contact-graph region-complex plan for this window, when available.
    #[serde(default)]
    pub plan: Option<RegionComplexPlan>,
    /// Inferred closure quads added only in unobserved region-complex nodes.
    #[serde(default)]
    pub inferred_extension_quads: usize,
    /// Region-complex nodes owned by observed contact surfaces.
    #[serde(default)]
    pub observed_nodes: usize,
    /// Region-complex nodes filled by inferred closure.
    #[serde(default)]
    pub unobserved_nodes: usize,
}

struct ArchPlan {
    quads: Vec<ArchQuad>,
    metrics: ArchMetrics,
    diagnostics: ProjectionDiagnostics,
}

/// Pure structured diagnostics for the same architecture-plan decision used by
/// unfoldment (no stderr parsing). `origin`/`high` must match the brick call.
pub fn projection_diagnostics(
    seed: &ImplicateSeed,
    options: UnfoldOptions,
    origin: [f32; 3],
    high: [f32; 3],
) -> ProjectionDiagnostics {
    architecture_plan(seed, options, origin, high, 1).diagnostics
}

/// Triangulate exact boundary quads for the raster/renderer carrier.
fn triangulate_quads(quads: &[ArchQuad]) -> Vec<ArchTriangle> {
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
    let mut out = Vec::with_capacity(quads.len() * 2);
    for quad in quads {
        let c = quad.corners;
        for tri in [[c[0], c[1], c[2]], [c[0], c[2], c[3]]] {
            if area(tri[0], tri[1], tri[2]) > 1.0e-8 {
                out.push(ArchTriangle {
                    positions: tri,
                    normal: quad.normal,
                    color: quad.color,
                    emission: quad.emission,
                    role: quad.role,
                    material: quad.material,
                    roughness: quad.roughness,
                    metallic: quad.metallic,
                    form_scale: quad.form_scale,
                    form: quad.form,
                    spatial: quad.spatial,
                    provenance: quad.provenance,
                });
            }
        }
    }
    out
}

/// Exact continuous orthogonal room-level continuation derived from the
/// seed's Holon frame and observed room set: enclosed rooms with doorways,
/// ceiling luminaires and connectors. When the seed carries observed rooms the
/// whole ordered room set (`SeedRoom`) repeats as the level motif across the
/// cell lattice, each cell with its own wall/accent/floor/ceiling materials;
/// otherwise the seed frame's single role palette is used. Purely a contact-
/// plane projection of the seed, never selected by a game name.
fn cell_hash01(seed: &ImplicateSeed, i: i32, j: i32, salt: i32) -> f32 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in &seed.source_digest[..seed.source_digest.len().min(8)] {
        h ^= *byte as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h ^= (i as i64 as u64).rotate_left(17)
        ^ (j as i64 as u64).rotate_left(41)
        ^ (salt as i64 as u64).rotate_left(7);
    h ^= h >> 30;
    h = h.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    h ^= h >> 27;
    h = h.wrapping_mul(0x94d0_49bb_1331_11eb);
    h ^= h >> 31;
    ((h >> 11) as f64 / (1u64 << 53) as f64) as f32
}

fn boundary_jitter(seed: &ImplicateSeed, boundary: i32, axis: i32, amplitude: f32) -> f32 {
    if amplitude <= 0.0 {
        return 0.0;
    }
    (cell_hash01(seed, boundary, axis, 71) * 2.0 - 1.0) * amplitude
}

fn observed_amplitude(seed: &ImplicateSeed, axis: u8) -> f32 {
    if seed.rooms.is_empty() {
        return 0.0;
    }
    let mean = seed
        .rooms
        .iter()
        .map(|room| {
            let scale = match axis {
                0 => room.width_scale,
                1 => room.depth_scale,
                _ => room.height_scale,
            };
            (scale - 1.0).abs()
        })
        .sum::<f32>()
        / seed.rooms.len() as f32;
    mean.clamp(0.0, 0.30)
}

/// Observed room selection for a world cell: deterministic counter-keyed
/// maximum-entropy sampling over the observed room weights.
fn room_theme_index(seed: &ImplicateSeed, i: i32, j: i32) -> Option<usize> {
    let n = seed.rooms.len();
    if n == 0 {
        return None;
    }
    let phase = cell_hash01(seed, 0, 0, 99);
    let sequence = phase + 0.618_034 * i as f32 + 0.414_214 * j as f32;
    let jitter = 0.16 * (cell_hash01(seed, i, j, 0) - 0.5);
    let unit = (sequence + jitter).rem_euclid(1.0);
    let total: f64 = seed
        .rooms
        .iter()
        .map(|room| f64::from(room.weight.max(1.0e-6)))
        .sum();
    let mut cursor = 0.0f64;
    for (index, room) in seed.rooms.iter().enumerate() {
        cursor += f64::from(room.weight.max(1.0e-6)) / total.max(1.0e-9);
        if f64::from(unit) < cursor {
            return Some(index);
        }
    }
    Some(n - 1)
}

#[cfg(test)]
#[derive(Clone, Copy)]
struct MasonryStyle {
    wall_mat: u16,
    accent_mat: u16,
    floor_mat: u16,
    ceil_mat: u16,
    wall_rgb: [f32; 3],
    accent_rgb: [f32; 3],
    floor_rgb: [f32; 3],
    ceil_rgb: [f32; 3],
    wall_form: u32,
    ceil_y: f32,
    door_half: f32,
    width_scale: f32,
    depth_scale: f32,
}

/// Observed-vs-generated level parity report (geometry, theme share, feature
/// support rate and video-swap sensitivity). Used by the level-closure parity
/// gate; measures adaptation rather than only visual plausibility.
#[derive(Clone, Debug, Default)]
pub struct LevelParity {
    pub theme_total_variation: f32,
    pub observed_theme_share: Vec<f32>,
    pub generated_theme_share: Vec<f32>,
    pub observed_width_range: [f32; 2],
    pub generated_width_range: [f32; 2],
    pub observed_height_range: [f32; 2],
    pub generated_height_range: [f32; 2],
    pub observed_features_per_room: f32,
    pub generated_features_per_cell: f32,
    pub video_swap_changed_quads: usize,
    pub long_sequence_longest_theme_run: usize,
    pub long_sequence_theme_transitions: usize,
    pub long_sequence_distinct_modules: usize,
}

impl LevelParity {
    pub fn summary(&self) -> String {
        format!(
            "theme TV {:.3} | width obs {:?} gen {:?} | height obs {:?} gen {:?} | features/room obs {:.2} gen {:.2} | video-swap changed quads {} | long-seq longest run {} transitions {} distinct modules {}",
            self.theme_total_variation,
            self.observed_width_range,
            self.generated_width_range,
            self.observed_height_range,
            self.generated_height_range,
            self.observed_features_per_room,
            self.generated_features_per_cell,
            self.video_swap_changed_quads,
            self.long_sequence_longest_theme_run,
            self.long_sequence_theme_transitions,
            self.long_sequence_distinct_modules
        )
    }
}

/// Measure observed-vs-generated level parity and video-swap sensitivity for
/// an observed room/feature seed. Returns an empty report for room-less seeds.
pub fn measure_level_parity(
    seed: &ImplicateSeed,
    options: UnfoldOptions,
    origin: [f32; 3],
    high: [f32; 3],
) -> LevelParity {
    let n = seed.rooms.len();
    if n == 0 {
        return LevelParity::default();
    }
    let total: f32 = seed.rooms.iter().map(|r| r.weight.max(1.0e-6)).sum();
    let observed_share: Vec<f32> = seed
        .rooms
        .iter()
        .map(|r| r.weight.max(1.0e-6) / total.max(1.0e-9))
        .collect();
    let mut counts = vec![0usize; n];
    let mut samples = 0usize;
    let mut gen_features = 0.0f32;
    for i in -16..16 {
        for j in -16..16 {
            if let Some(index) = room_theme_index(seed, i, j) {
                counts[index] += 1;
                samples += 1;
                for feature in seed.features.iter().filter(|f| f.room as usize == index) {
                    gen_features += (feature.weight * 10.0).clamp(0.18, 0.85);
                }
            }
        }
    }
    let generated_share: Vec<f32> = counts
        .iter()
        .map(|c| *c as f32 / samples.max(1) as f32)
        .collect();
    let tv = 0.5
        * observed_share
            .iter()
            .zip(&generated_share)
            .map(|(a, b)| (a - b).abs())
            .sum::<f32>();
    let range = |values: &mut Vec<f32>| -> [f32; 2] {
        values.sort_by(f32::total_cmp);
        [
            values.first().copied().unwrap_or(1.0),
            values.last().copied().unwrap_or(1.0),
        ]
    };
    let observed_width_range = range(&mut seed.rooms.iter().map(|r| r.width_scale).collect());
    let observed_height_range = range(&mut seed.rooms.iter().map(|r| r.height_scale).collect());
    let mut generated_widths = Vec::new();
    let mut generated_heights = Vec::new();
    for i in -16..16 {
        for j in -16..16 {
            if let Some(index) = room_theme_index(seed, i, j) {
                generated_widths.push(seed.rooms[index].width_scale);
                generated_heights.push(seed.rooms[index].height_scale);
            }
        }
    }
    let generated_width_range = range(&mut generated_widths);
    let generated_height_range = range(&mut generated_heights);
    let observed_features_per_room = seed.features.len() as f32 / n as f32;
    let generated_features_per_cell = gen_features / samples.max(1) as f32;
    let plan_a = architecture_plan(seed, options, origin, high, 1);
    let mut swapped = seed.clone();
    swapped.source_digest[0] ^= 0x5a;
    let plan_b = architecture_plan(&swapped, options, origin, high, 1);
    let mut changed = plan_a.quads.len().abs_diff(plan_b.quads.len());
    for (a, b) in plan_a.quads.iter().zip(&plan_b.quads) {
        if a.corners != b.corners
            || a.normal != b.normal
            || a.material != b.material
            || a.role != b.role
        {
            changed += 1;
        }
    }
    // Longer-sequence repetition check: walk 64 cells along the progression
    // axis and count theme runs/transitions and distinct room modules
    // (theme + footprint jitter + feature survival signature).
    let mut last_theme: Option<usize> = None;
    let mut run = 0usize;
    let mut longest_run = 0usize;
    let mut transitions_count = 0usize;
    let mut modules: BTreeSet<(usize, i32, i32, u64)> = BTreeSet::new();
    let amp_u = observed_amplitude(seed, 0).min(0.12);
    let amp_v = observed_amplitude(seed, 1).min(0.25);
    for j in 0..64 {
        if let Some(index) = room_theme_index(seed, 0, j) {
            if last_theme == Some(index) {
                run += 1;
            } else {
                if last_theme.is_some() {
                    transitions_count += 1;
                }
                last_theme = Some(index);
                run = 1;
            }
            longest_run = longest_run.max(run);
            let du = (boundary_jitter(seed, j + 1, 0, amp_u)
                - boundary_jitter(seed, j, 0, amp_u))
                .mul_add(100.0, 0.5)
                .round() as i32;
            let dv = (boundary_jitter(seed, j + 1, 1, amp_v)
                - boundary_jitter(seed, j, 1, amp_v))
                .mul_add(100.0, 0.5)
                .round() as i32;
            let mut feature_mask = 0u64;
            for (fi, feature) in seed
                .features
                .iter()
                .enumerate()
                .filter(|(_, f)| f.room as usize == index)
            {
                let survive = (feature.weight * 10.0).clamp(0.18, 0.85);
                if cell_hash01(seed, 0, j, 100 + fi as i32) <= survive {
                    feature_mask |= 1u64 << (fi.min(63));
                }
            }
            modules.insert((index, du, dv, feature_mask));
        }
    }
    LevelParity {
        theme_total_variation: tv,
        observed_theme_share: observed_share,
        generated_theme_share: generated_share,
        observed_width_range,
        generated_width_range,
        observed_height_range,
        generated_height_range,
        observed_features_per_room,
        generated_features_per_cell,
        video_swap_changed_quads: changed,
        long_sequence_longest_theme_run: longest_run,
        long_sequence_theme_transitions: transitions_count,
        long_sequence_distinct_modules: modules.len(),
    }
}

#[cfg(test)]
fn plan_masonry(
    seed: &ImplicateSeed,
    options: UnfoldOptions,
    frame: &SeedFrame,
) -> (Vec<ArchQuad>, ArchMetrics) {
    let SeedFrame {
        floor_y: y_floor,
        ceil_y: y_ceil,
        half_w,
        u_center,
        v_anchor,
        pitch,
        axis_u,
        axis_v,
        u_min,
        u_max,
        v_min,
        v_max,
        ..
    } = *frame;
    let lamp_y_offset = options.arch_fit.lamp_y_offset;
    // Roles come from the seed's spatial material p-sets: modal vertical
    // p-set -> wall; upward/downward p-set -> floor/ceiling; material heat
    // p-set -> luminaire (and reflectances); no palette-hue thresholds.
    let mat_albedo = |index: u16| {
        seed.materials
            .get(index as usize)
            .map(|m| m.albedo)
            .unwrap_or([0.42, 0.42, 0.42])
    };
    // Fallback single-room style for seeds without an observed level motif
    // (e.g. the Q2 corridor seed). A seed carrying `rooms` cycles the whole
    // observed room set across the level lattice.
    let wall_mat = frame.mat_wall_dark;
    let wall_rgb = mat_albedo(wall_mat);
    let neutral_mat = frame.mat_floor;
    let neutral_rgb = mat_albedo(neutral_mat);
    let frame_mat = frame.mat_floor;
    let frame_rgb = neutral_rgb;
    let fallback_style = MasonryStyle {
        wall_mat,
        accent_mat: frame_mat,
        floor_mat: neutral_mat,
        ceil_mat: neutral_mat,
        wall_rgb,
        accent_rgb: frame_rgb,
        floor_rgb: neutral_rgb,
        ceil_rgb: neutral_rgb,
        wall_form: seed
            .materials
            .get(wall_mat as usize)
            .map(|m| m.form)
            .unwrap_or(0),
        ceil_y: y_ceil,
        door_half: (pitch * 0.122).clamp(0.42, 0.85),
        width_scale: 1.0,
        depth_scale: 1.0,
    };
    let lamp_mat = frame.mat_accent;
    let lamp_rgb = {
        let c = mat_albedo(lamp_mat);
        let mx = c[0].max(c[1]).max(c[2]).max(0.08);
        [
            0.90 + 0.10 * c[0] / mx,
            0.90 + 0.10 * c[1] / mx,
            0.90 + 0.10 * c[2] / mx,
        ]
    };
    let room_style = |i: i32, j: i32| -> MasonryStyle {
        let Some(index) = room_theme_index(seed, i, j) else {
            return fallback_style;
        };
        let room = seed.rooms[index];
        let base_door_half = (pitch * 0.122).clamp(0.42, 0.85);
        let opening = room.opening_share.clamp(0.0, 0.6);
        MasonryStyle {
            wall_mat: room.wall,
            accent_mat: room.accent,
            floor_mat: room.floor,
            ceil_mat: room.ceiling,
            wall_rgb: mat_albedo(room.wall),
            accent_rgb: mat_albedo(room.accent),
            floor_rgb: mat_albedo(room.floor),
            ceil_rgb: mat_albedo(room.ceiling),
            wall_form: seed
                .materials
                .get(room.wall as usize)
                .map(|m| m.form)
                .unwrap_or(0),
            ceil_y: y_floor + (y_ceil - y_floor) * room.height_scale.clamp(0.75, 1.25),
            door_half: (base_door_half * (0.78 + 1.8 * opening)).clamp(0.34, 1.05),
            width_scale: room.width_scale.clamp(0.75, 1.25),
            depth_scale: room.depth_scale.clamp(0.75, 1.25),
        }
    };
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
    let mut out: Vec<ArchQuad> = Vec::new();
    let mut push_quad = |mut c: [[f32; 3]; 4],
                         normal: [f32; 3],
                         role: u32,
                         material: u16,
                         color: [f32; 3],
                         emission: f32,
                         roughness: f32,
                         metallic: f32,
                         form: u32| {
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
        let surface = arch_surface_form(
            material,
            role,
            form,
            None,
            color,
            roughness,
            metallic,
            emission,
            0.0,
            ProvenanceRecord::template_grammar(0),
        );
        out.push(ArchQuad {
            corners: c,
            normal,
            color: surface.albedo,
            emission: surface.emission,
            role,
            material,
            roughness: surface.roughness,
            metallic: surface.metallic,
            form_scale: surface.form_scale,
            form: surface.form,
            spatial: None,
            provenance: surface.provenance,
        });
    };
    let hsh = |a: i32, b: i32, c: i32| -> f32 {
        let mut x = (a as u32)
            .wrapping_mul(0x9e37_79b1)
            ^ (b as u32).wrapping_mul(0x85eb_ca6b)
            ^ (c as u32).wrapping_mul(0xc2b2_ae35);
        x ^= x >> 16;
        x = x.wrapping_mul(0x7feb_352d);
        x ^= x >> 15;
        ((x & 0xffff) as f32) / 65535.0
    };
    let cell_u = (2.0 * half_w).clamp(2.6, 4.6);
    let cell_v = pitch.clamp(2.6, 5.2);
    // Cell (0,0) is centred on the certified start (u_center, v_anchor).
    let amp_u = observed_amplitude(seed, 0).min(0.12) * cell_u;
    let amp_v = observed_amplitude(seed, 1).min(0.25) * cell_v;
    let ub = |k: i32| u_center + (k as f32 - 0.5) * cell_u + boundary_jitter(seed, k, 0, amp_u);
    let vb = |k: i32| v_anchor + (k as f32 - 0.5) * cell_v + boundary_jitter(seed, k, 1, amp_v);
    let ku_lo = ((u_min - u_center) / cell_u + 0.5).floor() as i32 - 4;
    let ku_hi = ((u_max - u_center) / cell_u + 0.5).ceil() as i32 + 4;
    let kv_lo = ((v_min - v_anchor) / cell_v + 0.5).floor() as i32 - 4;
    let kv_hi = ((v_max - v_anchor) / cell_v + 0.5).ceil() as i32 + 4;
    let inset = 0.006f32;
    // Floors, ceilings and ceiling luminaires take each cell's observed room
    // theme; the room lattice repeats the whole observed room set.
    for i in ku_lo..=ku_hi {
        for j in kv_lo..=kv_hi {
            let style = room_style(i, j);
            let (u0, u1) = (ub(i), ub(i + 1));
            let (v0, v1) = (vb(j), vb(j + 1));
            push_quad(
                [
                    wp(u0, v0, y_floor),
                    wp(u1, v0, y_floor),
                    wp(u1, v1, y_floor),
                    wp(u0, v1, y_floor),
                ],
                n_up,
                1,
                style.floor_mat,
                style.floor_rgb,
                0.0,
                0.78,
                0.0,
                0,
            );
            let ceil_y = style.ceil_y;
            push_quad(
                [
                    wp(u0, v0, ceil_y),
                    wp(u1, v0, ceil_y),
                    wp(u1, v1, ceil_y),
                    wp(u0, v1, ceil_y),
                ],
                n_down,
                3,
                style.ceil_mat,
                style.ceil_rgb,
                0.0,
                0.85,
                0.0,
                0,
            );
            let cu = 0.5 * (u0 + u1);
            let cv = 0.5 * (v0 + v1);
            let ly = ceil_y - 0.035;
            let hs = (0.045 * cell_u).clamp(0.12, 0.24);
            push_quad(
                [
                    wp(cu - hs, cv - hs, ly),
                    wp(cu + hs, cv - hs, ly),
                    wp(cu + hs, cv + hs, ly),
                    wp(cu - hs, cv + hs, ly),
                ],
                n_down,
                8,
                lamp_mat,
                lamp_rgb,
                2.0,
                0.45,
                0.0,
                0,
            );
            // Observed support-anchored features (decals, props, fixtures)
            // render through the same quad carrier/material record.
            if let Some(room_index) = room_theme_index(seed, i, j) {
                let room_h = (ceil_y - y_floor).max(1.4);
                for (feature_index, feature) in seed
                    .features
                    .iter()
                    .enumerate()
                    .filter(|(_, f)| f.room as usize == room_index)
                {
                    let survive = (feature.weight * 8.0).clamp(0.08, 0.55);
                    if cell_hash01(seed, i, j, 100 + feature_index as i32) > survive {
                        continue;
                    }
                    let colour = mat_albedo(feature.material);
                    let scale_var = 0.70 + 0.60 * cell_hash01(seed, i, j, 500 + feature_index as i32);
                    let du = feature.half_extent[0].clamp(0.015, 0.40) * cell_u * style.width_scale * scale_var;
                    let dv = feature.half_extent[1].clamp(0.015, 0.35) * room_h * scale_var;
                    let jitter_u = (cell_hash01(seed, i, j, 200 + feature_index as i32) - 0.5) * 0.36;
                    let jitter_y = (cell_hash01(seed, i, j, 300 + feature_index as i32) - 0.5) * 0.20;
                    let jitter_v = (cell_hash01(seed, i, j, 400 + feature_index as i32) - 0.5) * 0.36;
                    let fu = (cu
                        + (feature.anchor[0].clamp(-0.42, 0.42) + jitter_u) * cell_u)
                        .clamp(u0 + du + inset, u1 - du - inset);
                    match feature.support {
                        1 => {
                            // Wall decal/emblem on a side wall (clear of the
                            // central doorway), at the observed height/anchor.
                            let on_positive = feature.anchor[0] >= 0.0;
                            let u_face = if on_positive {
                                u1 - inset - 0.02
                            } else {
                                u0 + inset + 0.02
                            };
                            let fv = (cv
                                + (feature.anchor[0].abs() * 0.6 + 0.1)
                                    .clamp(0.05, 0.42)
                                    * (if on_positive { -1.0 } else { 1.0 })
                                    * cell_v)
                                .clamp(v0 + dv + inset, v1 - dv - inset);
                            let fy = (y_floor
                                + (feature.anchor[1].clamp(0.08, 0.92) + jitter_y) * room_h)
                                .clamp(y_floor + dv + 0.05, ceil_y - dv - 0.05);
                            push_quad(
                                [
                                    wp(u_face, fv - dv, fy - dv),
                                    wp(u_face, fv + dv, fy - dv),
                                    wp(u_face, fv + dv, fy + dv),
                                    wp(u_face, fv - dv, fy + dv),
                                ],
                                n_u,
                                6,
                                feature.material,
                                colour,
                                feature.emission,
                                0.55,
                                0.0,
                                0,
                            );
                        }
                        2 => {
                            // Ceiling fixture/panel.
                            let fv = (cv + ((feature.anchor[1] - 0.5).clamp(-0.35, 0.35) + jitter_v)
                                * cell_v
                                * style.depth_scale)
                                .clamp(v0 + dv + inset, v1 - dv - inset);
                            let fy = ceil_y - 0.04;
                            let role = if feature.emission > 0.1 { 8 } else { 6 };
                            push_quad(
                                [
                                    wp(fu - du, fv - dv, fy),
                                    wp(fu + du, fv - dv, fy),
                                    wp(fu + du, fv + dv, fy),
                                    wp(fu - du, fv + dv, fy),
                                ],
                                n_down,
                                role,
                                feature.material,
                                colour,
                                feature.emission,
                                0.5,
                                0.0,
                                0,
                            );
                        }
                        _ => {
                            // Floor prop slab: top + four sides from observed
                            // footprint, resting on the floor support.
                            let fv = (cv + ((feature.anchor[1] - 0.5).clamp(-0.38, 0.38) + jitter_v)
                                * cell_v
                                * style.depth_scale)
                                .clamp(v0 + dv + inset, v1 - dv - inset);
                            let height = (feature.half_extent[1] * room_h * 1.8).clamp(0.08, 0.38);
                            let top = y_floor + height;
                            push_quad(
                                [
                                    wp(fu - du, fv - dv, top),
                                    wp(fu + du, fv - dv, top),
                                    wp(fu + du, fv + dv, top),
                                    wp(fu - du, fv + dv, top),
                                ],
                                n_up,
                                6,
                                feature.material,
                                colour,
                                feature.emission,
                                0.65,
                                0.0,
                                0,
                            );
                            for normal in [n_u, [-n_u[0], 0.0, -n_u[2]], n_v, [-n_v[0], 0.0, -n_v[2]]] {
                                let along_u = normal[0].abs() > normal[2].abs();
                                let (c0, c1, c2, c3) = if along_u {
                                    let u_edge = if normal[0] * axis_u[0] + normal[2] * axis_u[2] > 0.0 {
                                        fu + du
                                    } else {
                                        fu - du
                                    };
                                    (
                                        wp(u_edge, fv - dv, y_floor),
                                        wp(u_edge, fv + dv, y_floor),
                                        wp(u_edge, fv + dv, top),
                                        wp(u_edge, fv - dv, top),
                                    )
                                } else {
                                    let v_edge = if normal[0] * axis_v[0] + normal[2] * axis_v[2] > 0.0 {
                                        fv + dv
                                    } else {
                                        fv - dv
                                    };
                                    (
                                        wp(fu - du, v_edge, y_floor),
                                        wp(fu + du, v_edge, y_floor),
                                        wp(fu + du, v_edge, top),
                                        wp(fu - du, v_edge, top),
                                    )
                                };
                                push_quad(
                                    [c0, c1, c2, c3],
                                    normal,
                                    6,
                                    feature.material,
                                    colour,
                                    feature.emission,
                                    0.65,
                                    0.0,
                                    0,
                                );
                            }
                        }
                    }
                }
            }
            // Crown trim/cornice band around the ceiling-wall junction:
            // 3-band beveled molding in a brightened trim material.
            let trim_h = (0.42f32).min((ceil_y - y_floor) * 0.32);
            let trim_w = (0.28f32).min(cell_u * 0.16).max(0.10);
            let accent_c = mat_albedo(style.accent_mat);
            let wall_c = style.wall_rgb;
            let trim_colour = [
                (accent_c[0] * 0.45 + wall_c[0] * 0.35 + 0.20).clamp(0.05, 0.90),
                (accent_c[1] * 0.45 + wall_c[1] * 0.35 + 0.20).clamp(0.05, 0.90),
                (accent_c[2] * 0.45 + wall_c[2] * 0.35 + 0.20).clamp(0.05, 0.90),
            ];
            let ty = ceil_y - 0.012;
            let (tu0, tu1) = (u0 + inset, u1 - inset);
            let (tv0, tv1) = (v0 + inset, v1 - inset);
            for (a, b, c, d) in [
                (wp(tu0, tv0, ty), wp(tu0 + trim_w, tv0, ty), wp(tu0 + trim_w, tv1, ty), wp(tu0, tv1, ty)),
                (wp(tu1 - trim_w, tv0, ty), wp(tu1, tv0, ty), wp(tu1, tv1, ty), wp(tu1 - trim_w, tv1, ty)),
                (wp(tu0, tv0, ty), wp(tu1, tv0, ty), wp(tu1, tv0 + trim_w, ty), wp(tu0, tv0 + trim_w, ty)),
                (wp(tu0, tv1 - trim_w, ty), wp(tu1, tv1 - trim_w, ty), wp(tu1, tv1, ty), wp(tu0, tv1, ty)),
            ] {
                push_quad([a, b, c, d], n_down, 11, style.accent_mat, trim_colour, 0.0, 0.55, 0.0, 0);
            }
            let ty0 = ceil_y - trim_h;
            let tyc = ceil_y - 0.034;
            let wall_face = 0.008f32;
            push_quad([wp(tu0 + wall_face, tv0, ty0), wp(tu0 + wall_face, tv1, ty0), wp(tu0 + wall_face, tv1, tyc), wp(tu0 + wall_face, tv0, tyc)], n_u, 11, style.accent_mat, trim_colour, 0.0, 0.55, 0.0, 0);
            push_quad([wp(tu1 - wall_face, tv0, ty0), wp(tu1 - wall_face, tv1, ty0), wp(tu1 - wall_face, tv1, tyc), wp(tu1 - wall_face, tv0, tyc)], n_u, 11, style.accent_mat, trim_colour, 0.0, 0.55, 0.0, 0);
            push_quad([wp(tu0, tv0 + wall_face, ty0), wp(tu1, tv0 + wall_face, ty0), wp(tu1, tv0 + wall_face, tyc), wp(tu0, tv0 + wall_face, tyc)], n_v, 11, style.accent_mat, trim_colour, 0.0, 0.55, 0.0, 0);
            push_quad([wp(tu0, tv1 - wall_face, ty0), wp(tu1, tv1 - wall_face, ty0), wp(tu1, tv1 - wall_face, tyc), wp(tu0, tv1 - wall_face, tyc)], n_v, 11, style.accent_mat, trim_colour, 0.0, 0.55, 0.0, 0);
            push_quad([wp(tu0 + wall_face, tv0, tyc), wp(tu0 + trim_w, tv0, ty), wp(tu0 + trim_w, tv1, ty), wp(tu0 + wall_face, tv1, tyc)], n_down, 11, style.accent_mat, trim_colour, 0.0, 0.55, 0.0, 0);
            push_quad([wp(tu1 - trim_w, tv0, ty), wp(tu1 - wall_face, tv0, tyc), wp(tu1 - wall_face, tv1, tyc), wp(tu1 - trim_w, tv1, ty)], n_down, 11, style.accent_mat, trim_colour, 0.0, 0.55, 0.0, 0);
            push_quad([wp(tu0, tv0 + wall_face, tyc), wp(tu0, tv0 + trim_w, ty), wp(tu1, tv0 + trim_w, ty), wp(tu1, tv0 + wall_face, tyc)], n_down, 11, style.accent_mat, trim_colour, 0.0, 0.55, 0.0, 0);
            push_quad([wp(tu0, tv1 - trim_w, ty), wp(tu0, tv1 - wall_face, tyc), wp(tu1, tv1 - wall_face, tyc), wp(tu1, tv1 - trim_w, ty)], n_down, 11, style.accent_mat, trim_colour, 0.0, 0.55, 0.0, 0);
            push_quad([wp(tu0 + trim_w, tv0, ty), wp(tu0 + trim_w, tv1, ty), wp(tu0 + trim_w, tv1, tyc), wp(tu0 + trim_w, tv0, tyc)], n_u, 11, style.accent_mat, trim_colour, 0.0, 0.55, 0.0, 0);
            push_quad([wp(tu1 - trim_w, tv0, ty), wp(tu1 - trim_w, tv1, ty), wp(tu1 - trim_w, tv1, tyc), wp(tu1 - trim_w, tv0, tyc)], n_u, 11, style.accent_mat, trim_colour, 0.0, 0.55, 0.0, 0);
            push_quad([wp(tu0, tv0 + trim_w, ty), wp(tu1, tv0 + trim_w, ty), wp(tu1, tv0 + trim_w, tyc), wp(tu0, tv0 + trim_w, tyc)], n_v, 11, style.accent_mat, trim_colour, 0.0, 0.55, 0.0, 0);
            push_quad([wp(tu0, tv1 - trim_w, ty), wp(tu1, tv1 - trim_w, ty), wp(tu1, tv1 - trim_w, tyc), wp(tu0, tv1 - trim_w, tyc)], n_v, 11, style.accent_mat, trim_colour, 0.0, 0.55, 0.0, 0);
            let tyd = ty0 - 0.12;
            let dark_c = [0.05, 0.045, 0.04];
            push_quad([wp(tu0 + wall_face, tv0, tyd), wp(tu0 + wall_face, tv1, tyd), wp(tu0 + wall_face, tv1, ty0), wp(tu0 + wall_face, tv0, ty0)], n_u, 12, style.accent_mat, dark_c, 0.0, 0.6, 0.0, 0);
            push_quad([wp(tu1 - wall_face, tv0, tyd), wp(tu1 - wall_face, tv1, tyd), wp(tu1 - wall_face, tv1, ty0), wp(tu1 - wall_face, tv0, ty0)], n_u, 12, style.accent_mat, dark_c, 0.0, 0.6, 0.0, 0);
            push_quad([wp(tu0, tv0 + wall_face, tyd), wp(tu1, tv0 + wall_face, tyd), wp(tu1, tv0 + wall_face, ty0), wp(tu0, tv0 + wall_face, ty0)], n_v, 12, style.accent_mat, dark_c, 0.0, 0.6, 0.0, 0);
            push_quad([wp(tu0, tv1 - wall_face, tyd), wp(tu1, tv1 - wall_face, tyd), wp(tu1, tv1 - wall_face, ty0), wp(tu0, tv1 - wall_face, ty0)], n_v, 12, style.accent_mat, dark_c, 0.0, 0.6, 0.0, 0);
        }
    }
    // Helper to emit a wall segment with optional centered doorway + accent
    // frame, in the projection axis U (u constant) or V (v constant).
    let mut emit_wall = |is_u: bool, fixed: f32, l0: f32, l1: f32, open: bool, style: MasonryStyle, door_shift: f32, portal_ceil: f32, inward: f32, alcove: Option<(f32, f32, f32)>| {
        let normal = if is_u { n_u } else { n_v };
        // Extend wall ends 1-2 cm into floor/ceiling slabs so oblique junction
        // pixels never show a gap or clip through the ceiling plane.
        let y_floor = y_floor - 0.012;
        let y_ceil = style.ceil_y + 0.018;
        let door_half = style.door_half;
        let portal_h = (portal_ceil.min(y_ceil) - y_floor).max(1.4);
        let door_top = y_floor + (portal_h * 0.78).clamp(1.75, 2.25).min(portal_h - 0.30);
        let pt = |l: f32, y: f32| -> [f32; 3] {
            if is_u { wp(fixed, l, y) } else { wp(l, fixed, y) }
        };
        let n_off = |s: f32| -> [f32; 3] {
            if is_u {
                wp(fixed + s * axis_u[0], 0.0, 0.0)
            } else {
                wp(0.0, fixed + s * axis_v[2], 0.0)
            }
        };
        let _ = n_off;
        let frame_pt = |l: f32, y: f32, d: f32| -> [f32; 3] {
            let p = pt(l, y);
            // off returns a world x/z delta only because fixed is a line
            // coordinate; compute properly through wp instead.
            let _ = p;
            if is_u {
                wp(fixed + d, l, y)
            } else {
                wp(l, fixed + d, y)
            }
        };
        let _ = frame_pt;
        if open && (l1 - l0) > 2.0 * door_half + 0.30 {
            let max_shift = ((l1 - l0) * 0.5 - door_half - 0.18).max(0.0);
            let lc = 0.5 * (l0 + l1) + door_shift.clamp(-max_shift, max_shift);
            let a = lc - door_half;
            let b = lc + door_half;
            // Brick wall segments around opening.
            push_quad(
                [pt(l0, y_floor), pt(a, y_floor), pt(a, y_ceil), pt(l0, y_ceil)],
                normal,
                10,
                style.wall_mat,
                style.wall_rgb,
                0.0,
                0.82,
                0.0,
                style.wall_form,
            );
            push_quad(
                [pt(b, y_floor), pt(l1, y_floor), pt(l1, y_ceil), pt(b, y_ceil)],
                normal,
                10,
                style.wall_mat,
                style.wall_rgb,
                0.0,
                0.82,
                0.0,
                style.wall_form,
            );
            push_quad(
                [pt(a, door_top), pt(b, door_top), pt(b, y_ceil), pt(a, y_ceil)],
                normal,
                10,
                style.wall_mat,
                style.wall_rgb,
                0.0,
                0.82,
                0.0,
                style.wall_form,
            );
            // Painted accent reveals (red seed material) stand proud 1.5 cm.
            let d = 0.018f32;
            let fa = if is_u { wp(fixed + d, a - 0.07, y_floor) } else { wp(a - 0.07, fixed + d, y_floor) };
            let _ = fa;
            let qpt = |l: f32, y: f32| -> [f32; 3] {
                if is_u { wp(fixed + d, l, y) } else { wp(l, fixed + d, y) }
            };
            for (x0, x1) in [(a - 0.07, a), (b, b + 0.07)] {
                push_quad(
                    [qpt(x0, y_floor), qpt(x1, y_floor), qpt(x1, door_top), qpt(x0, door_top)],
                    normal,
                    5,
                    style.accent_mat,
                    style.accent_rgb,
                    0.0,
                    0.55,
                    0.0,
                    0,
                );
            }
            push_quad(
                [qpt(a - 0.07, door_top), qpt(b + 0.07, door_top),
                 qpt(b + 0.07, door_top + 0.07), qpt(a - 0.07, door_top + 0.07)],
                normal,
                5,
                style.accent_mat,
                style.accent_rgb,
                0.0,
                0.55,
                0.0,
                0,
            );
        } else if let Some((recess, centre, width_frac)) = alcove {
            let span = l1 - l0;
            let w = (span * width_frac).clamp(0.35, span * 0.62);
            let mid = l0 + span * centre.clamp(0.25, 0.75);
            let a = (mid - 0.5 * w).max(l0 + 0.12);
            let b = (mid + 0.5 * w).min(l1 - 0.12);
            let fixed2 = fixed - inward * recess;
            let p = |pos: f32, l: f32, y: f32| -> [f32; 3] {
                if is_u { wp(pos, l, y) } else { wp(l, pos, y) }
            };
            let side_normal = if is_u { n_v } else { n_u };
            push_quad(
                [p(fixed, l0, y_floor), p(fixed, a, y_floor), p(fixed, a, y_ceil), p(fixed, l0, y_ceil)],
                normal, 10, style.wall_mat, style.wall_rgb, 0.0, 0.82, 0.0, style.wall_form,
            );
            push_quad(
                [p(fixed, b, y_floor), p(fixed, l1, y_floor), p(fixed, l1, y_ceil), p(fixed, b, y_ceil)],
                normal, 10, style.wall_mat, style.wall_rgb, 0.0, 0.82, 0.0, style.wall_form,
            );
            push_quad(
                [p(fixed2, a, y_floor), p(fixed2, b, y_floor), p(fixed2, b, y_ceil), p(fixed2, a, y_ceil)],
                normal, 10, style.wall_mat, style.wall_rgb, 0.0, 0.82, 0.0, style.wall_form,
            );
            push_quad(
                [p(fixed, a, y_floor), p(fixed2, a, y_floor), p(fixed2, a, y_ceil), p(fixed, a, y_ceil)],
                side_normal, 10, style.wall_mat, style.wall_rgb, 0.0, 0.82, 0.0, style.wall_form,
            );
            push_quad(
                [p(fixed, b, y_floor), p(fixed2, b, y_floor), p(fixed2, b, y_ceil), p(fixed, b, y_ceil)],
                side_normal, 10, style.wall_mat, style.wall_rgb, 0.0, 0.82, 0.0, style.wall_form,
            );
        } else {
            push_quad(
                [pt(l0, y_floor), pt(l1, y_floor), pt(l1, y_ceil), pt(l0, y_ceil)],
                normal,
                10,
                style.wall_mat,
                style.wall_rgb,
                0.0,
                0.82,
                0.0,
                style.wall_form,
            );
        }
    };
    // Every room cell emits its own four faces (inset by a hairline from the
    // shared grid line), so each observed room keeps one coherent material
    // theme on all walls as well as floor/ceiling/lamp. Doorways stay aligned
    // on the cell boundaries.
    let side_probability = if seed.rooms.is_empty() {
        0.34
    } else {
        let mean = seed
            .rooms
            .iter()
            .map(|room| room.opening_share)
            .sum::<f32>()
            / seed.rooms.len() as f32;
        (mean * 1.6).clamp(0.06, 0.50)
    };
    let side_open = |ku: i32, j: i32| -> bool {
        let open = if seed.rooms.is_empty() {
            hsh(ku, j, 7) < 0.34
        } else {
            let left_room = room_theme_index(seed, ku - 1, j);
            let right_room = room_theme_index(seed, ku, j);
            let linked = match (left_room, right_room) {
                (Some(a), Some(b)) if a != b => {
                    seed.rooms[a].neighbors.contains(&(b as u16))
                        || seed.rooms[b].neighbors.contains(&(a as u16))
                }
                _ => false,
            };
            let probability = if linked {
                (side_probability + 0.40).clamp(0.20, 0.85)
            } else {
                side_probability * 0.5
            };
            cell_hash01(seed, ku, j, 7) < probability
        };
        open || (ku == 0 || ku == 1) && j == 0
    };
    let inset = 0.006f32;
    for i in ku_lo..=ku_hi {
        for j in kv_lo..=kv_hi {
            let style = room_style(i, j);
            let (u0, u1) = (ub(i), ub(i + 1));
            let (v0, v1) = (vb(j), vb(j + 1));
            // V walls at the back and front of the cell, each with the room's
            // own doorway opening (central) around the progression route.
            let span_u = (u1 - u0).max(0.1);
            let span_v = (v1 - v0).max(0.1);
            let shift_scale = if seed.rooms.is_empty() { 0.0 } else { 0.35 };
            let back_ceil = room_style(i, j - 1).ceil_y;
            let front_ceil = room_style(i, j + 1).ceil_y;
            let left_ceil = room_style(i - 1, j).ceil_y;
            let right_ceil = room_style(i + 1, j).ceil_y;
            let _ = (span_u, span_v);
            // Main progression doorways stay centred on the walking lane
            // (laterally shifting them made a straight walk clip the jamb) and
            // share a portal height with the adjacent room.
            emit_wall(false, v0 + inset, u0, u1, true, style, 0.0, back_ceil, 0.0, None);
            emit_wall(false, v1 - inset, u0, u1, true, style, 0.0, front_ceil, 0.0, None);
            let left_open = side_open(i, j);
            let right_open = side_open(i + 1, j);
            let alcove = |salt: i32| -> Option<(f32, f32, f32)> {
                if seed.rooms.is_empty() || cell_hash01(seed, i, j, salt) > 0.62 {
                    return None;
                }
                let recess = ((0.09 + 0.18 * cell_hash01(seed, i, j, salt + 1))
                    * cell_u
                    * style.width_scale)
                    .clamp(0.05, 0.24 * cell_u);
                Some((
                    recess,
                    0.34 + 0.32 * cell_hash01(seed, i, j, salt + 2),
                    0.30 + 0.18 * cell_hash01(seed, i, j, salt + 3),
                ))
            };
            let left_alcove = if left_open { None } else { alcove(51) };
            let right_alcove = if right_open { None } else { alcove(61) };
            emit_wall(
                true,
                u0 + inset,
                v0 + inset,
                v1 - inset,
                left_open,
                style,
                (cell_hash01(seed, i, j, 23) - 0.5) * shift_scale * span_v,
                left_ceil,
                1.0,
                left_alcove,
            );
            emit_wall(
                true,
                u1 - inset,
                v0 + inset,
                v1 - inset,
                right_open,
                style,
                (cell_hash01(seed, i + 1, j, 23) - 0.5) * shift_scale * span_v,
                right_ceil,
                -1.0,
                right_alcove,
            );
        }
    }
    let metrics = ArchMetrics {
        floor_y: y_floor,
        ceil_y: y_ceil,
        // The masonry room grid has U walls every cell_u and V walls every
        // cell_v, with walls at v_anchor + (k - 0.5) * cell_v and
        // u_center + (k - 0.5) * cell_u; align the contact-AO metric frame.
        half_w: 0.5 * cell_u,
        has_ceiling: true,
        u_center,
        v_stage: v_anchor - 0.5 * cell_v,
        pitch: cell_v,
        lamp_y_offset,
        masonry: true,
    };
    (out, metrics)
}

/// Coherence of the seed's recurrent motors: motors sharing a scale and
/// observed weight describe one recurrence; their horizontal translations
/// close when they cancel. Returns the weight-weighted mean closure in [0,1]
/// (1 for singleton or zero-horizontal groups).
fn motor_closure_coherence(seed: &ImplicateSeed) -> f32 {
    let mut groups: BTreeMap<(u8, u32), Vec<[f64; 2]>> = BTreeMap::new();
    for motor in &seed.motors {
        let dx = f64::from(motor.translation[0]);
        let dz = f64::from(motor.translation[2]);
        if !dx.is_finite() || !dz.is_finite() {
            continue;
        }
        groups
            .entry((motor.scale, motor.weight.to_bits()))
            .or_default()
            .push([dx, dz]);
    }
    let mut weighted = 0.0f64;
    let mut total = 0.0f64;
    for ((_scale, weight_bits), translations) in groups {
        let weight = f64::from(f32::from_bits(weight_bits));
        if !weight.is_finite() || weight <= 0.0 {
            continue;
        }
        let sum_len: f64 = translations
            .iter()
            .map(|t| t[0].hypot(t[1]))
            .sum();
        let coherence = if translations.len() < 2 || sum_len <= 0.5 {
            1.0
        } else {
            // A group is coherent when its motors share a common forward
            // half-space (aligned transport) or balance reciprocally. A mixed
            // direction distribution drifts between the two modes and lowers
            // closure; the max closure is 1 and the mixed mode is 0.
            let aligned = translations.iter().enumerate().all(|(i, a)| {
                translations
                    .iter()
                    .skip(i + 1)
                    .all(|b| a[0] * b[0] + a[1] * b[1] >= 0.0)
            });
            if aligned {
                1.0
            } else {
                let sum_x: f64 = translations.iter().map(|t| t[0]).sum();
                let sum_z: f64 = translations.iter().map(|t| t[1]).sum();
                let drift = (sum_x * sum_x + sum_z * sum_z).sqrt() / sum_len;
                (1.0 - 4.0 * drift * (1.0 - drift)).clamp(0.0, 1.0)
            }
        };
        weighted += coherence * weight;
        total += weight;
    }
    if total <= 1.0e-9 {
        1.0
    } else {
        (weighted / total) as f32
    }
}

/// Whether any atom carries a measured heat distinction. A flat-heat seed
/// (all channels zero) has no measured heat evidence, so the inferred bay
/// period cannot be trusted beyond the minimum clamp.
fn seed_heat_measured(seed: &ImplicateSeed) -> bool {
    seed.atoms.iter().any(|atom| {
        let heat = atom.heat.as_array();
        heat.iter().any(|value| *value > 0.0)
    })
}

/// Derive the one seed metric frame shared by exact boundary projection and
/// Holon complex/support projection.
fn derive_seed_frame(
    seed: &ImplicateSeed,
    options: UnfoldOptions,
    origin: [f32; 3],
    high: [f32; 3],
) -> SeedFrame {
    let mut mean_x = 0.0f64;
    let mut mean_z = 0.0f64;
    for atom in &seed.atoms {
        mean_x += atom.position[0] as f64;
        mean_z += atom.position[2] as f64;
    }
    mean_x /= seed.atoms.len() as f64;
    mean_z /= seed.atoms.len() as f64;
    let mean_len = mean_x.hypot(mean_z);
    let subspace_axis = options.capture_subspace.as_ref().and_then(|subspace| {
        if subspace.kind != ProjectionSubspaceKind::OrthogonalExtrusion {
            return None;
        }
        let axis = subspace.extrusion_axis;
        let len = axis[0].hypot(axis[2]);
        (len > 1.0e-4).then_some([axis[0] / len, 0.0, axis[2] / len])
    });
    let supplied = subspace_axis.or_else(|| {
        options.progression_axis.and_then(|axis| {
            let len = axis[0].hypot(axis[2]);
            (len > 1.0e-4).then_some([axis[0] / len, 0.0, axis[2] / len])
        })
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
    floor_ys.sort_by(f32::total_cmp);
    ceil_ys.sort_by(f32::total_cmp);
    let default_mat = seed.atoms.first().map(|a| a.material).unwrap_or(0);
    let n_mats = seed.materials.len();
    let mut mat_count = vec![0usize; n_mats];
    let mut up_count = vec![0usize; n_mats];
    let mut down_count = vec![0usize; n_mats];
    let mut wall_count = vec![0usize; n_mats];
    let mut heat_material_sum = vec![0.0f64; n_mats];
    let mut heat_aperture_sum = 0.0f64;
    let mut heat_material_total = 0.0f64;
    let mut heat_scale_total = 0.0f64;
    let mut heat_weight_sum = 0.0f64;
    for atom in &seed.atoms {
        let index = atom.material as usize;
        if index >= n_mats {
            continue;
        }
        mat_count[index] += 1;
        heat_material_sum[index] += f64::from(atom.heat.material);
        let n = atom.plane.normal;
        if n[1] > 0.65 {
            up_count[index] += 1;
        } else if n[1] < -0.65 {
            down_count[index] += 1;
        } else if n[1].abs() < 0.35 {
            wall_count[index] += 1;
        }
        let weight = f64::from(atom.observations.max(1));
        heat_aperture_sum += f64::from(atom.heat.aperture) * weight;
        heat_material_total += f64::from(atom.heat.material) * weight;
        heat_scale_total += f64::from(atom.heat.scale) * weight;
        heat_weight_sum += weight;
    }
    let heat_aperture_mean = if heat_weight_sum > 0.0 { heat_aperture_sum / heat_weight_sum } else { 0.0 };
    let heat_material_mean = if heat_weight_sum > 0.0 { heat_material_total / heat_weight_sum } else { 0.0 };
    let heat_scale_mean = if heat_weight_sum > 0.0 { heat_scale_total / heat_weight_sum } else { 0.0 };
    // The seed's material p-set partition: modal wall p-set by orientation
    // density; floor/ceiling by orientation purity (count^2 / material count);
    // accent/emissive by mean material-distinction heat; remaining roles by
    // material p-set weight. No hue/luma/chroma thresholds.
    let weighted_mode = |counts: &[usize], excluded: &[u16]| -> Option<u16> {
        (0..n_mats)
            .filter(|i| counts[*i] > 0 && !excluded.contains(&(*i as u16)))
            .max_by(|a, b| {
                counts[*a]
                    .cmp(&counts[*b])
                    .then_with(|| seed.materials[*a].weight.total_cmp(&seed.materials[*b].weight))
                    .then_with(|| b.cmp(a))
            })
            .map(|i| i as u16)
    };
    let orientation_pure = |counts: &[usize], excluded: &[u16]| -> Option<u16> {
        (0..n_mats)
            .filter(|i| counts[*i] > 0 && !excluded.contains(&(*i as u16)))
            .max_by(|a, b| {
                let sa = (counts[*a] as f32).powi(2) / mat_count[*a].max(1) as f32;
                let sb = (counts[*b] as f32).powi(2) / mat_count[*b].max(1) as f32;
                sa.total_cmp(&sb).then_with(|| b.cmp(a))
            })
            .map(|i| i as u16)
    };
    let mat_wall_dark = weighted_mode(&wall_count, &[]).unwrap_or(default_mat);
    let mat_floor = orientation_pure(&up_count, &[mat_wall_dark])
        .or_else(|| orientation_pure(&up_count, &[]))
        .unwrap_or(mat_wall_dark);
    let mat_ceil = orientation_pure(&down_count, &[mat_wall_dark, mat_floor])
        .or_else(|| orientation_pure(&down_count, &[mat_wall_dark]))
        .unwrap_or(mat_floor);
    let mat_accent = (0..n_mats)
        .filter(|i| mat_count[*i] > 0)
        .max_by(|a, b| {
            let ha = heat_material_sum[*a] / mat_count[*a] as f64;
            let hb = heat_material_sum[*b] / mat_count[*b] as f64;
            ha.total_cmp(&hb).then_with(|| b.cmp(a))
        })
        .map(|i| i as u16)
        .unwrap_or(mat_wall_dark);
    let mut used = vec![mat_wall_dark, mat_floor, mat_ceil, mat_accent];
    let next_by_weight = |used: &mut Vec<u16>| -> u16 {
        let next = (0..n_mats)
            .filter(|i| !used.contains(&(*i as u16)))
            .max_by(|a, b| {
                seed.materials[*a].weight.total_cmp(&seed.materials[*b].weight)
                    .then_with(|| b.cmp(a))
            })
            .map(|i| i as u16)
            .unwrap_or(mat_wall_dark);
        used.push(next);
        next
    };
    let mat_facade = mat_accent;
    let mat_stone = next_by_weight(&mut used);
    let mat_beam = next_by_weight(&mut used);
    let mat_wall_light = next_by_weight(&mut used);
    // Closure phase from the seed's three distinction p-sets: enclosed when
    // the aperture distinction H_a is weaker than the coupled material-scale
    // distinction H_m * H_s; otherwise the seed carries open-bay closure.
    // No hand-set axis/palette threshold selects the projection.
    let enclosed = heat_aperture_mean < heat_material_mean * heat_scale_mean;
    // A ceiling is observed when horizontal down-facing atoms exist, the
    // enclosure distinction selects an interior closure, or observed ceiling
    // features were measured. Flat-depth captures (Wolf3D) can lose all
    // down-facing atoms while still carrying observed ceiling features/rooms;
    // without this evidence the inferred closure left an open sky above walls.
    let has_ceiling = !ceil_ys.is_empty()
        || enclosed
        || seed.features.iter().any(|feature| feature.support == 2);
    let y_floor = options.arch_fit.floor_y.unwrap_or_else(|| {
        options.floor.unwrap_or_else(|| {
            if floor_ys.is_empty() {
                seed.bounds.min[1]
            } else {
                // Lower envelope of horizontal support p-sets: the floor is the
                // lowest coherent horizontal stratum, not the median of noisy
                // up-facing normals (which can sit far above the ground).
                floor_ys[(floor_ys.len() as f32 * 0.02) as usize]
            }
        })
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
    let motor_pitch = if motor_lens.is_empty() {
        half_w * 2.0
    } else {
        motor_lens[motor_lens.len() / 2] * 2.0 * motor_closure_coherence(seed)
    };
    let pitch = if seed_heat_measured(seed) {
        motor_pitch.clamp(3.0, 12.0)
    } else {
        3.0
    };
    let u_pitch = (half_w * 2.0).max(3.0);
    let bay_u0 = u_center - half_w;
    let door_half_u = (u_pitch * 0.24).clamp(0.75, 1.35);
    let door_h = ((y_ceil - y_floor) * 0.80).clamp(1.9, 2.55);
    let y_facade_top = y_floor + ((y_ceil - y_floor) * 1.18).clamp(2.8, 6.0);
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

    SeedFrame {
        origin, high, axis_u, axis_v, u_center, v_anchor,
        floor_y: y_floor, ceil_y: y_ceil, has_ceiling,
        half_w, pitch, u_pitch, bay_u0,
        u_min, u_max, v_min, v_max,
        door_half_u, door_h, y_facade_top,
        mat_floor, mat_wall_dark, mat_wall_light, mat_ceil,
        mat_facade, mat_stone, mat_beam,
        mat_accent, enclosed,
    }
}

#[cfg(test)]
fn plan_corridor(
    seed: &ImplicateSeed,
    options: UnfoldOptions,
    frame: &SeedFrame,
    halo_bays: i32,
) -> (Vec<ArchQuad>, ArchMetrics) {
    let SeedFrame {
        axis_u, axis_v, u_center, v_anchor,
        floor_y: y_floor, ceil_y: y_ceil, has_ceiling,
        half_w, pitch, u_pitch, bay_u0,
        u_min, u_max, v_min, v_max,
        door_half_u, door_h, y_facade_top,
        mat_floor, mat_wall_dark, mat_ceil,
        mat_facade, mat_stone, mat_beam, mat_accent, ..
    } = *frame;
    let is_corridor_bay = |bay: i32| -> bool { bay.rem_euclid(2) == 0 };
    let mut out: Vec<ArchQuad> = Vec::new();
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
            let c = seed.materials.get(material as usize).map(|m| m.albedo).unwrap_or([0.62, 0.4, 0.2]);
            let mx = c[0].max(c[1]).max(c[2]).max(0.08);
            [0.90 + 0.10 * c[0] / mx, 0.90 + 0.10 * c[1] / mx, 0.90 + 0.10 * c[2] / mx]
        } else {
            let mut rgb = eval_appearance(&seed.materials, &seed.appearance, material, center);
            let base = seed.materials.get(material as usize).map(|m| m.albedo).unwrap_or([0.5; 3]);
            let band_mix = if role == 1 || role == 9 { 0.7 } else { 0.0 };
            for ch in 0..3 {
                rgb[ch] = (base[ch] + band_mix * (rgb[ch] - base[ch])).clamp(0.02, 1.0);
            }
            let gain: f32 = match role { 1 => 0.78, 9 => 1.04, _ => 1.0 };
            if (gain - 1.0).abs() > 1.0e-4 {
                for ch in 0..3 { rgb[ch] = (rgb[ch] * gain).clamp(0.02, 1.0); }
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
        let seed_roughness = seed.materials.get(material as usize).map(|m| m.roughness).unwrap_or(0.75);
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
        let form = seed
            .materials
            .get(material as usize)
            .map(|m| m.form)
            .unwrap_or(0);
        let surface = arch_surface_form(
            material,
            role,
            form,
            None,
            color,
            roughness,
            metallic,
            emission,
            0.0,
            ProvenanceRecord::template_grammar(0),
        );
        out.push(ArchQuad {
            corners: c,
            normal,
            color: surface.albedo,
            emission: surface.emission,
            role,
            material,
            roughness: surface.roughness,
            metallic: surface.metallic,
            form_scale: surface.form_scale,
            form: surface.form,
            spatial: None,
            provenance: surface.provenance,
        });
    };
    // Stage the certified start camera 20% into the first corridor bay so the
    // portal/facade framing matches the observed start view instead of
    // placing the camera on the rear bay boundary.
    let v_stage = v_anchor + pitch * options.arch_fit.stage_fraction;
    let ku_lo = ((u_min - bay_u0) / u_pitch).floor() as i32 - halo_bays;
    let ku_hi = ((u_max - bay_u0) / u_pitch).ceil() as i32 + halo_bays;
    let kv_lo = ((v_min - v_stage) / pitch).floor() as i32 - halo_bays;
    let kv_hi = ((v_max - v_stage) / pitch).ceil() as i32 + halo_bays;
    let amp_v = observed_amplitude(seed, 1).min(0.18) * pitch;
    let amp_u = observed_amplitude(seed, 0).min(0.10) * u_pitch;
    let v_wall = |k: i32| -> f32 { v_stage + k as f32 * pitch + boundary_jitter(seed, k, 1, amp_v) };
    let u_wall = |k: i32| -> f32 { bay_u0 + k as f32 * u_pitch + boundary_jitter(seed, k, 0, amp_u) };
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
        if let Some(room_index) = room_theme_index(seed, kv, 0) {
            let room_h = (y_ceil - y_floor).max(1.6);
            for (feature_index, feature) in seed
                .features
                .iter()
                .enumerate()
                .filter(|(_, f)| f.room as usize == room_index)
            {
                let survive = (feature.weight * 8.0).clamp(0.15, 0.75);
                if cell_hash01(seed, kv, feature_index as i32, 131) > survive {
                    continue;
                }
                let colour_u = (u0 + u1) * 0.5
                    + feature.anchor[0].clamp(-0.42, 0.42) * (u_pitch * 1.2);
                let colour_v = (v0 + v1) * 0.5;
                let du = feature.half_extent[0].clamp(0.015, 0.30) * u_pitch;
                let dv_y = feature.half_extent[1].clamp(0.015, 0.25) * room_h;
                let dv = feature.half_extent[1].clamp(0.015, 0.35) * (v1 - v0);
                match feature.support {
                    1 => {
                        let fu = if feature.anchor[0] >= 0.0 { u1 - 0.03 } else { u0 + 0.03 };
                        let fv = (colour_v + feature.anchor[0].clamp(-0.3, 0.3) * (v1 - v0))
                            .clamp(v0 + dv + 0.05, v1 - dv - 0.05);
                        let fy = (y_floor + feature.anchor[1].clamp(0.1, 0.9) * room_h)
                            .clamp(y_floor + dv_y + 0.05, y_ceil - dv_y - 0.05);
                        add_quad(
                            [wp(fu, fv - dv, fy - dv_y), wp(fu, fv + dv, fy - dv_y),
                             wp(fu, fv + dv, fy + dv_y), wp(fu, fv - dv, fy + dv_y)],
                            n_u, 6, feature.material, feature.emission,
                        );
                    }
                    2 => {
                        if corridor {
                            let fy = y_ceil - 0.04;
                            add_quad(
                                [wp(colour_u - du, colour_v - dv, fy),
                                 wp(colour_u + du, colour_v - dv, fy),
                                 wp(colour_u + du, colour_v + dv, fy),
                                 wp(colour_u - du, colour_v + dv, fy)],
                                n_down, if feature.emission > 0.1 { 8 } else { 6 },
                                feature.material, feature.emission,
                            );
                        }
                    }
                    _ => {
                        let fy = y_floor + 0.015;
                        add_quad(
                            [wp(colour_u - du, colour_v - dv, fy),
                             wp(colour_u + du, colour_v - dv, fy),
                             wp(colour_u + du, colour_v + dv, fy),
                             wp(colour_u - du, colour_v + dv, fy)],
                            n_up, 6, feature.material, feature.emission,
                        );
                    }
                }
            }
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
        floor_y: y_floor, ceil_y: y_ceil, half_w, has_ceiling,
        u_center, v_stage, pitch,
        lamp_y_offset: options.arch_fit.lamp_y_offset, masonry: false,
    };
    (out, metrics)
}

/// Build one seed-unfoldment boundary plan: the same quads project to the
/// exact renderer carrier and to the Holon complex support/contact field.
/// First observed-contact projection slice: group observed seed plane atoms by
/// material and canonical plane bucket and project one exact planar patch per
/// connected observed support extent. Produces `ArchQuad`s labelled
/// `Observed` + `SeedContact`; production grammar selection is not switched
/// yet (A/B diagnostic path for Workstream 0.1).
/// Named prior: maximal spatial span of one observed-contact patch in units
/// of the seed support cell. Bounds clusters into local connected patches so
/// scattered atoms cannot form oversized projective planes that fill openings.
pub const OBSERVED_PATCH_MAX_SPAN_CELLS: f32 = 8.0;
/// Named priors for planar-support observed surface extraction: occupancy
/// cell size relative to the seed support cell, minimum inliers per support,
/// cap on supports, and deterministic RANSAC trials/seed.
pub const OBSERVED_SURFACE_CELL_SCALE: f32 = 0.75;
pub const OBSERVED_SURFACE_MIN_INLIERS: usize = 8;
pub const OBSERVED_SURFACE_MAX_PLANES: usize = 64;
pub const OBSERVED_SURFACE_RANSAC_TRIALS: usize = 320;
pub const OBSERVED_SURFACE_RANSAC_SEED: u64 = 0x5eed_c0de_9a3c_4d11;
/// Named prior: half-side of one residual-atom cell quad relative to the seed
/// support cell (each uncovered atom gets one small observed cell, never a
/// padded cluster bounding box).
pub const OBSERVED_RESIDUAL_QUAD_HALF_SCALE: f32 = 0.25;
/// Named prior: observed p-set atoms below this plane support aperture or
/// above this aperture-heat are free-space/opening p-sets, cut from the
/// observed contact surface instead of carried as closed wall quads.
pub const OBSERVED_APERTURE_CUT: f32 = 0.5;
pub const OBSERVED_APERTURE_HEAT_CUT: f32 = 0.8;

/// True when an observed atom is a free-space/opening p-set (zero normal,
/// low support aperture, or high aperture-heat) and must be cut from closed
/// observed contact surfaces.
fn observed_atom_is_open(atom: &crate::implicate::SeedAtom) -> bool {
    atom.plane.is_free_space()
        || atom.plane.aperture < OBSERVED_APERTURE_CUT
        || atom.heat.aperture > OBSERVED_APERTURE_HEAT_CUT
        || (atom.plane.transmission > OBSERVED_APERTURE_CUT
            && atom.heat.aperture > OBSERVED_APERTURE_HEAT_CUT)
}
/// Named prior: maximum fraction of observed atoms allowed to remain off
/// planar supports before the observed planar carrier is rejected in favour
/// of the labelled inferred closure (coherent closed observed surfaces must
/// explain the delivered observation cloud, not sprinkle small residuals).
pub const OBSERVED_SURFACE_MAX_RESIDUAL_FRACTION: f32 = 0.05;
/// Named prior for mixed observed + inferred closure: minimum support-atom
/// fraction of observed atoms required to keep a planar observed support.
pub const MIXED_SUPPORT_MIN_FRACTION: f32 = 0.05;
/// Named prior for observed/inferred spatial composition: a region-complex
/// node is owned by the observed carrier when observed contact area covers at
/// least this fraction of its shell; inferred closure fills only the rest.
pub const OBSERVED_NODE_MIN_SHELL_FRACTION: f32 = 0.05;
/// Named priors for free-slot inferred fill inside observed-owned nodes:
/// sub-tile edge (m) and clearance radius (m) from observed contact atoms.
pub const OBSERVED_FREE_SLOT_TILE_M: f32 = 0.50;
pub const OBSERVED_FREE_SLOT_CLEARANCE_M: f32 = 0.38;
/// Named prior: a node is observed-owned only while overlapping observed
/// support quads occupy at most this fraction of its sampled spatial voxels;
/// more conflicted observed carriers fall back to clean labelled inferred
/// closure.
pub const OBSERVED_NODE_MAX_SUPPORT_CONFLICT: f32 = 0.38;
pub const OBSERVED_NODE_CONFLICT_VOXEL_CELLS: f32 = 0.6;
/// Named prior: an observed-owned node's contact quads must form coherent
/// surfaces rather than fragmented confetti shards (mean quad area in m²);
/// fragmented clouds fall back to clean labelled inferred closure.
pub const OBSERVED_NODE_MIN_MEAN_QUAD_AREA_M2: f32 = 0.25;
/// Named prior: observed support area budget relative to seed envelope area.
pub const MIXED_OBSERVED_AREA_BUDGET: f32 = 1.0;
/// Named priors for mixed-closure envelope consonance: observed support quads
/// must lie on an inferred envelope surface (normal alignment cosine, plane
/// distance budget in support cells, and in-plane extent pad in support cells).
pub const MIXED_ENVELOPE_ALIGN_COS: f32 = 0.95;
pub const MIXED_ENVELOPE_PLANE_TOL_CELLS: f32 = 0.3;
pub const MIXED_ENVELOPE_EXTENT_PAD_CELLS: f32 = 0.5;
/// Named prior: whether planar support tiling closes 1-cell gaps between
/// occupied cells on the same plane so coherent observed surfaces stay
/// rectangular instead of speckled fragments.
pub const OBSERVED_SURFACE_CLOSE_1_CELL_GAPS: bool = true;
/// Named priors for consolidating overlapping near-coplanar observed supports:
/// minimum normal cosine, shared coarse-cell footprint overlap, and centroid
/// plane gap in support cells. Consolidation may spend only the measured
/// residual-atom budget (`OBSERVED_SURFACE_MAX_RESIDUAL_FRACTION`).
pub const OBSERVED_SUPPORT_CONSOLIDATE_COSINE: f32 = 0.99;
pub const OBSERVED_SUPPORT_CONSOLIDATE_COARSE_CELLS: f32 = 2.0;
pub const OBSERVED_SUPPORT_CONSOLIDATE_GAP_CELLS: f32 = 2.0;
/// Named priors for inferred side-wall luminaires in the underdetermined
/// no-room/no-feature closure (geometry/emission labelled InferredClosure).
pub const INFERRED_LUMINAIRE_WIDTH_FRAC: f32 = 0.07;
pub const INFERRED_LUMINAIRE_HEIGHT_FRAC: f32 = 0.10;
pub const INFERRED_LUMINAIRE_EMISSION: f32 = 0.75;
pub const INFERRED_CEILING_LUMINAIRE_EMISSION: f32 = 0.40;
pub const INFERRED_CEILING_WIDTH_FRAC: f32 = 0.14;
pub const INFERRED_CEILING_PITCH_FRAC: f32 = 0.10;

pub fn observed_contact_projection_plan(
    seed: &ImplicateSeed,
) -> Result<Vec<ArchQuad>, String> {
    observed_contact_projection_plan_filtered(seed, None)
}

fn observed_contact_projection_plan_filtered(
    seed: &ImplicateSeed,
    only_atoms: Option<&std::collections::HashSet<usize>>,
) -> Result<Vec<ArchQuad>, String> {
    use std::collections::HashMap;
    let scale = seed.support_cell.max(1.0e-4);
    let noise = seed.stats().plane_rms_median.max(0.0);
    let plane_tol = (scale * 0.05).max(noise * 1.5);
    struct AtomPlane {
        material: u16,
        position: [f32; 3],
        normal: [f32; 3],
    }
    let mut planes = Vec::new();
    for (atom_index, atom) in seed.atoms.iter().enumerate() {
        if atom.provenance != Origin::Observed
            || atom.scale != 0
            || atom.observations == 0
            || observed_atom_is_open(atom)
        {
            continue;
        }
        if only_atoms.is_some_and(|filter| !filter.contains(&atom_index)) {
            continue;
        }
        let n = atom.plane.normal;
        let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        if len <= 1.0e-6 || !len.is_finite() {
            continue;
        }
        let mut normal = [n[0] / len, n[1] / len, n[2] / len];
        for axis in 0..3 {
            if normal[axis].abs() > 1.0e-4 {
                if normal[axis] < 0.0 {
                    normal = [-normal[0], -normal[1], -normal[2]];
                }
                break;
            }
        }
        planes.push(AtomPlane {
            material: atom.material,
            position: atom.position,
            normal,
        });
    }
    struct Cluster {
        material: u16,
        members: Vec<usize>,
        normal_sum: [f64; 3],
        center_sum: [f64; 3],
    }
    let merge_radius = (scale * 2.0).max(0.25);
    let max_patch_span = (scale * OBSERVED_PATCH_MAX_SPAN_CELLS).max(1.0);
    let grid_cell = merge_radius;
    let key_of = |p: [f32; 3]| -> (i32, i32, i32) {
        (
            (p[0] / grid_cell).floor() as i32,
            (p[1] / grid_cell).floor() as i32,
            (p[2] / grid_cell).floor() as i32,
        )
    };
    // Robust local plane clustering: raw per-atom normals are noisy, so
    // candidate merges are checked by a PCA plane fit over member positions
    // (two-point pairs use the existing cluster normal projected perpendicular
    // to the segment). Plane residual, not raw normal similarity, decides.
    let fit_members = |members: &[usize], fallback: [f32; 3]| -> Option<([f32; 3], f32, [f32; 3])> {
        let points: Vec<[f32; 3]> = members.iter().map(|m| planes[*m].position).collect();
        let hint = if members.len() == 2 {
            fallback
        } else {
            let mut sum = [0.0f32; 3];
            for point in &points {
                let _ = point;
            }
            for &m in members {
                sum[0] += planes[m].normal[0];
                sum[1] += planes[m].normal[1];
                sum[2] += planes[m].normal[2];
            }
            if sum[0] * sum[0] + sum[1] * sum[1] + sum[2] * sum[2] > 1.0e-6 {
                sum
            } else {
                fallback
            }
        };
        crate::plane_fit::fit_plane_positions(&points, Some(hint))
    };
    let mut clusters: Vec<Cluster> = Vec::new();
    let mut grid: HashMap<(i32, i32, i32), Vec<usize>> = HashMap::new();
    for i in 0..planes.len() {
        let point = &planes[i];
        let key = key_of(point.position);
        let mut candidates = Vec::new();
        for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    if let Some(bucket) = grid.get(&(key.0 + dx, key.1 + dy, key.2 + dz)) {
                        for &cid in bucket {
                            if !candidates.contains(&cid) {
                                candidates.push(cid);
                            }
                        }
                    }
                }
            }
        }
        let mut best: Option<usize> = None;
        let mut best_center = [0.0f64; 3];
        let mut best_normal = [0.0f32; 3];
        for cid in candidates {
            let cluster = &clusters[cid];
            if cluster.material != point.material {
                continue;
            }
            let normal_len = (cluster.normal_sum[0] * cluster.normal_sum[0]
                + cluster.normal_sum[1] * cluster.normal_sum[1]
                + cluster.normal_sum[2] * cluster.normal_sum[2])
                .sqrt();
            if normal_len <= 1.0e-6 {
                continue;
            }
            let cluster_normal = [
                (cluster.normal_sum[0] / normal_len) as f32,
                (cluster.normal_sum[1] / normal_len) as f32,
                (cluster.normal_sum[2] / normal_len) as f32,
            ];
            let mut members = cluster.members.clone();
            members.push(i);
            // Bound the patch spatial span: chain merging beyond this would
            // cover openings and produce projective overshoot.
            let mut min_pos = [f32::INFINITY; 3];
            let mut max_pos = [f32::NEG_INFINITY; 3];
            for &member in &members {
                let p = planes[member].position;
                for axis in 0..3 {
                    min_pos[axis] = min_pos[axis].min(p[axis]);
                    max_pos[axis] = max_pos[axis].max(p[axis]);
                }
            }
            let span_sq: f32 = (0..3)
                .map(|axis| {
                    let extent = max_pos[axis] - min_pos[axis];
                    extent * extent
                })
                .sum();
            if span_sq > max_patch_span * max_patch_span {
                continue;
            }
            let Some((normal, offset, center)) =
                fit_members(&members, cluster_normal)
            else {
                continue;
            };
            let mut compatible = true;
            for &member in &members {
                let q = &planes[member];
                let d = ((q.position[0] as f64 - center[0] as f64) * normal[0] as f64
                    + (q.position[1] as f64 - center[1] as f64) * normal[1] as f64
                    + (q.position[2] as f64 - center[2] as f64) * normal[2] as f64)
                    .abs() as f32;
                if d > plane_tol {
                    compatible = false;
                    break;
                }
            }
            let _ = offset;
            if !compatible {
                continue;
            }
            match best {
                Some(existing) if clusters[existing].members.len() >= cluster.members.len() => {}
                _ => {
                    best = Some(cid);
                    best_center = [center[0] as f64, center[1] as f64, center[2] as f64];
                    best_normal = normal;
                }
            }
        }
        if let Some(cid) = best {
            let cluster = &mut clusters[cid];
            cluster.members.push(i);
            cluster.center_sum = [
                best_center[0] * cluster.members.len() as f64,
                best_center[1] * cluster.members.len() as f64,
                best_center[2] * cluster.members.len() as f64,
            ];
            cluster.normal_sum = [
                best_normal[0] as f64 * cluster.members.len() as f64,
                best_normal[1] as f64 * cluster.members.len() as f64,
                best_normal[2] as f64 * cluster.members.len() as f64,
            ];
            let bucket = grid.entry(key).or_default();
            if !bucket.contains(&cid) {
                bucket.push(cid);
            }
        } else {
            let cid = clusters.len();
            clusters.push(Cluster {
                material: point.material,
                members: vec![i],
                normal_sum: [
                    point.normal[0] as f64,
                    point.normal[1] as f64,
                    point.normal[2] as f64,
                ],
                center_sum: [
                    point.position[0] as f64,
                    point.position[1] as f64,
                    point.position[2] as f64,
                ],
            });
            grid.entry(key).or_default().push(cid);
        }
    }
    let mut quads = Vec::with_capacity(clusters.len());
    for cluster in &clusters {
        let material = cluster.material;
        let Some(material_record) = seed.materials.get(material as usize) else {
            continue;
        };
        let inv = 1.0 / cluster.members.len() as f64;
        let center = [
            (cluster.center_sum[0] * inv) as f32,
            (cluster.center_sum[1] * inv) as f32,
            (cluster.center_sum[2] * inv) as f32,
        ];
        let mut normal = [
            (cluster.normal_sum[0] * inv) as f32,
            (cluster.normal_sum[1] * inv) as f32,
            (cluster.normal_sum[2] * inv) as f32,
        ];
        let nlen = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
        if nlen <= 1.0e-6 || !nlen.is_finite() {
            continue;
        }
        normal = [normal[0] / nlen, normal[1] / nlen, normal[2] / nlen];
        for axis in 0..3 {
            if normal[axis].abs() > 1.0e-4 {
                if normal[axis] < 0.0 {
                    normal = [-normal[0], -normal[1], -normal[2]];
                }
                break;
            }
        }
        let helper = if normal[1].abs() < 0.8 {
            [0.0, 1.0, 0.0]
        } else {
            [1.0, 0.0, 0.0]
        };
        let mut u = [
            normal[1] * helper[2] - normal[2] * helper[1],
            normal[2] * helper[0] - normal[0] * helper[2],
            normal[0] * helper[1] - normal[1] * helper[0],
        ];
        let ulen = (u[0] * u[0] + u[1] * u[1] + u[2] * u[2]).sqrt();
        if ulen <= 1.0e-6 {
            continue;
        }
        u = [u[0] / ulen, u[1] / ulen, u[2] / ulen];
        let v = [
            normal[1] * u[2] - normal[2] * u[1],
            normal[2] * u[0] - normal[0] * u[2],
            normal[0] * u[1] - normal[1] * u[0],
        ];
        let mut min_u = f32::INFINITY;
        let mut max_u = f32::NEG_INFINITY;
        let mut min_v = f32::INFINITY;
        let mut max_v = f32::NEG_INFINITY;
        for &member in &cluster.members {
            let d = [
                planes[member].position[0] - center[0],
                planes[member].position[1] - center[1],
                planes[member].position[2] - center[2],
            ];
            let cu = d[0] * u[0] + d[1] * u[1] + d[2] * u[2];
            let cv = d[0] * v[0] + d[1] * v[1] + d[2] * v[2];
            min_u = min_u.min(cu);
            max_u = max_u.max(cu);
            min_v = min_v.min(cv);
            max_v = max_v.max(cv);
        }
        let pad = scale * 0.25;
        min_u -= pad;
        max_u += pad;
        min_v -= pad;
        max_v += pad;
        let corner = |cu: f32, cv: f32| -> [f32; 3] {
            [
                center[0] + u[0] * cu + v[0] * cv,
                center[1] + u[1] * cu + v[1] * cv,
                center[2] + u[2] * cu + v[2] * cv,
            ]
        };
        let corners = oriented_quad(
            [
                corner(min_u, min_v),
                corner(max_u, min_v),
                corner(max_u, max_v),
                corner(min_u, max_v),
            ],
            normal,
        );
        let (role, descriptor) = if normal[1] > 0.65 {
            (1, surface_carrier_descriptor(material_record.form, ARCH_FORM_FLOOR))
        } else if normal[1] < -0.65 {
            (3, surface_carrier_descriptor(material_record.form, ARCH_FORM_CEILING))
        } else {
            (10, wall_carrier_descriptor(material_record.form))
        };
        let provenance = ProvenanceRecord::new(
            Origin::Observed,
            ProducerRelation::SeedContact,
            1,
        );
        let surface = arch_surface_form(
            material,
            role,
            material_record.form,
            Some(descriptor),
            material_record.albedo,
            material_record.roughness,
            0.0,
            0.0,
            0.0,
            provenance,
        );
        quads.push(ArchQuad {
            corners,
            normal,
            color: surface.albedo,
            emission: surface.emission,
            role,
            material,
            roughness: surface.roughness,
            metallic: surface.metallic,
            form_scale: surface.form_scale,
            form: surface.form,
            spatial: None,
            provenance: surface.provenance,
        });
    }
    Ok(quads)
}

/// Extract coherent planar support surfaces from observed atom positions:
/// deterministic RANSAC plane supports over positions only (raw atom normals
/// are noise-dominated), then tile each support's occupied in-plane cells with
/// material-preserving merged rectangles. Atoms not on any support fall back
/// to local contact patches so every observed atom stays certified. All quads
/// remain `Observed` + `SeedContact`; no grammar or inferred geometry enters.
pub struct ObservedSurfacePlan {
    pub quads: Vec<ArchQuad>,
    /// Number of leading quads that are planar support quads (the rest are
    /// residual per-atom cell quads).
    pub support_quads: usize,
    pub supports: usize,
    pub observed_atoms: usize,
    pub residual_atoms: usize,
}

impl ObservedSurfacePlan {
    /// Fraction of observed atoms not explained by any planar support.
    pub fn residual_fraction(&self) -> f32 {
        if self.observed_atoms == 0 {
            1.0
        } else {
            self.residual_atoms as f32 / self.observed_atoms as f32
        }
    }
}

/// Cells on a support plane crossed by an observed open/aperture atom. Gap
/// closing must not fill these cells or an observed doorway/window closes.
fn support_aperture_cells(
    open_positions: &[[f32; 3]],
    p0: [f32; 3],
    normal: [f32; 3],
    u: [f32; 3],
    v: [f32; 3],
    cell: f32,
    plane_tol: f32,
) -> std::collections::BTreeSet<(i32, i32)> {
    let mut cells = std::collections::BTreeSet::new();
    for &position in open_positions {
        let rel = [
            position[0] - p0[0],
            position[1] - p0[1],
            position[2] - p0[2],
        ];
        let distance = (rel[0] * normal[0] + rel[1] * normal[1] + rel[2] * normal[2]).abs();
        if distance > plane_tol {
            continue;
        }
        let cu = rel[0] * u[0] + rel[1] * u[1] + rel[2] * u[2];
        let cv = rel[0] * v[0] + rel[1] * v[1] + rel[2] * v[2];
        cells.insert(((cu / cell).floor() as i32, (cv / cell).floor() as i32));
    }
    cells
}

/// One atom-local observed microquad on the atom's measured plane. Used for
/// residual atoms and for mixed-material support cells that cannot share one
/// coincident quads-per-material row without z-fighting.
fn observed_atom_microquad(
    seed: &ImplicateSeed,
    atom_index: usize,
    half: f32,
) -> Option<ArchQuad> {
    let atom = seed.atoms.get(atom_index)?;
    let material_record = seed.materials.get(atom.material as usize)?;
    let n = atom.plane.normal;
    let nlen = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    if nlen <= 1.0e-6 || !nlen.is_finite() {
        return None;
    }
    let normal = [n[0] / nlen, n[1] / nlen, n[2] / nlen];
    let helper = if normal[1].abs() < 0.8 {
        [0.0, 1.0, 0.0]
    } else {
        [1.0, 0.0, 0.0]
    };
    let mut u = [
        normal[1] * helper[2] - normal[2] * helper[1],
        normal[2] * helper[0] - normal[0] * helper[2],
        normal[0] * helper[1] - normal[1] * helper[0],
    ];
    let ulen = (u[0] * u[0] + u[1] * u[1] + u[2] * u[2]).sqrt();
    if ulen <= 1.0e-6 {
        return None;
    }
    u = [u[0] / ulen, u[1] / ulen, u[2] / ulen];
    let v = [
        normal[1] * u[2] - normal[2] * u[1],
        normal[2] * u[0] - normal[0] * u[2],
        normal[0] * u[1] - normal[1] * u[0],
    ];
    let corner = |cu: f32, cv: f32| -> [f32; 3] {
        [
            atom.position[0] + u[0] * cu + v[0] * cv,
            atom.position[1] + u[1] * cu + v[1] * cv,
            atom.position[2] + u[2] * cu + v[2] * cv,
        ]
    };
    let corners = oriented_quad(
        [
            corner(-half, -half),
            corner(half, -half),
            corner(half, half),
            corner(-half, half),
        ],
        normal,
    );
    let (role, descriptor) = if normal[1] > 0.65 {
        (1, surface_carrier_descriptor(material_record.form, ARCH_FORM_FLOOR))
    } else if normal[1] < -0.65 {
        (3, surface_carrier_descriptor(material_record.form, ARCH_FORM_CEILING))
    } else {
        (10, wall_carrier_descriptor(material_record.form))
    };
    let provenance = ProvenanceRecord::new(Origin::Observed, ProducerRelation::SeedContact, 1);
    let surface = arch_surface_form(
        atom.material,
        role,
        material_record.form,
        Some(descriptor),
        material_record.albedo,
        material_record.roughness,
        0.0,
        0.0,
        0.0,
        provenance,
    );
    Some(ArchQuad {
        corners,
        normal,
        color: surface.albedo,
        emission: surface.emission,
        role,
        material: atom.material,
        roughness: surface.roughness,
        metallic: surface.metallic,
        form_scale: surface.form_scale,
        form: surface.form,
        spatial: None,
        provenance: surface.provenance,
    })
}

/// One splice gallery bridging the finite region-complex plan around the
/// progression axis. The connector is cloned from the high-boundary room's
/// contact invariants (materials, height, aperture, floor) and attaches to the
/// farthest-upstream matching room of the next tile, so the tiled world
/// carries the same grammar instead of a generic room/box.
struct ToroidalSplice {
    node: RegionComplexNode,
    high: usize,
    low: usize,
    high_edge: RegionComplexEdge,
    low_edge: RegionComplexEdge,
}

fn toroidal_edge_template(
    plan: &RegionComplexPlan,
    high: &RegionComplexNode,
    low: &RegionComplexNode,
) -> RegionComplexEdge {
    let template = high
        .parent_edge
        .and_then(|id| plan.edges.get(id))
        .or_else(|| plan.edges.iter().find(|edge| edge.physical))
        .or_else(|| plan.edges.first());
    let aperture = (0.5 * (high.aperture + low.aperture)).clamp(0.06, 0.5);
    RegionComplexEdge {
        id: 0,
        a: high.id,
        b: low.id,
        a_region: high.region,
        b_region: low.region,
        weight: template.map_or(0.25, |edge| edge.weight).clamp(0.05, 1.0),
        aperture,
        transmission: template.map_or(0.9, |edge| edge.transmission),
        portal: RegionPortalRelation::default(),
        dihedral: None,
        level_delta: None,
        motor: None,
        confidence: 0.5,
        measured: false,
        provenance: ProvenanceRecord::inferred_closure(0),
        physical: true,
        tree: false,
        portal_kind: template.map_or(0, |edge| edge.portal_kind),
    }
}

fn build_toroidal_splices(
    plan: &RegionComplexPlan,
    frame: &SeedFrame,
    period: f32,
) -> Vec<ToroidalSplice> {
    if plan.nodes.is_empty() {
        return Vec::new();
    }
    let v_max = plan
        .nodes
        .iter()
        .map(|node| node.v1)
        .fold(f32::NEG_INFINITY, f32::max);
    let tolerance = 0.75f32.max(plan.wall_thickness * 2.0);
    let mut highs: Vec<usize> = plan
        .nodes
        .iter()
        .enumerate()
        .filter(|(_, node)| node.v1 >= v_max - tolerance)
        .map(|(index, _)| index)
        .collect();
    highs.sort_by(|a, b| {
        plan.nodes[*b]
            .v1
            .total_cmp(&plan.nodes[*a].v1)
            .then_with(|| a.cmp(b))
    });
    let mut splices: Vec<ToroidalSplice> = Vec::new();
    for high_index in highs {
        let high = &plan.nodes[high_index];
        let mut best: Option<(usize, f32, f32)> = None;
        for (low_index, low) in plan.nodes.iter().enumerate() {
            let start = low.v0 + period;
            let gap = start - high.v1;
            let u0 = high.u0.max(low.u0);
            let u1 = high.u1.min(low.u1);
            let overlap = u1 - u0;
            if gap <= 0.05 || overlap < 1.0 {
                continue;
            }
            let better = match best {
                None => true,
                Some((best_index, best_start, best_overlap)) => {
                    if (start - best_start).abs() > 1.0e-4 {
                        start < best_start
                    } else if (overlap - best_overlap).abs() > 1.0e-4 {
                        overlap > best_overlap
                    } else {
                        low_index < best_index
                    }
                }
            };
            if better {
                best = Some((low_index, start, overlap));
            }
        }
        let Some((low_index, _start, _overlap)) = best else {
            continue;
        };
        let low = &plan.nodes[low_index];
        let u0 = high.u0.max(low.u0);
        let u1 = high.u1.min(low.u1);
        let v0 = high.v1;
        let v1 = low.v0 + period;
        let overlaps_existing = splices.iter().any(|splice| {
            let other = &splice.node;
            let u_overlap = other.u1.min(u1) - other.u0.max(u0);
            let v_overlap = other.v1.min(v1) - other.v0.max(v0);
            u_overlap > 0.05 && v_overlap > 0.05
        });
        if overlaps_existing {
            continue;
        }
        let mut node = high.clone();
        node.id = 0;
        node.region = high.region;
        node.parent = Some(high.id);
        node.parent_edge = None;
        node.u0 = u0;
        node.u1 = u1;
        node.v0 = v0;
        node.v1 = v1;
        node.u_center = 0.5 * (u0 + u1);
        node.v_mid = 0.5 * (v0 + v1);
        node.width = u1 - u0;
        node.length = v1 - v0;
        node.half_width = 0.5 * node.width;
        node.height = (high.ceil_y - high.floor_y).max(1.0);
        node.extent = [node.width, node.length, node.height];
        node.features.clear();
        node.objects.clear();
        node.observed_luminaire = false;
        node.measured = false;
        node.provenance = ProvenanceRecord::inferred_closure(0);
        node.portal_width = high.portal_width;
        node.portal_height = high.portal_height;
        node.portal_offset = high.portal_offset;
        let high_edge = toroidal_edge_template(plan, high, &node);
        let low_edge = toroidal_edge_template(plan, &node, low);
        splices.push(ToroidalSplice {
            node,
            high: high_index,
            low: low_index,
            high_edge,
            low_edge,
        });
    }
    let _ = frame;
    splices
}

/// Tile the finite region-complex plan with period `period` along the
/// progression axis and return the tiled plan plus observed-ownership flags.
/// Only tile 0 keeps observed ownership; all translated copies and splice
/// galleries are labelled inferred closure.
fn tiled_toroidal_plan(
    plan: &RegionComplexPlan,
    frame: &SeedFrame,
    period: f32,
    origin: [f32; 3],
    high: [f32; 3],
    base_observed: &[bool],
) -> (RegionComplexPlan, Vec<bool>) {
    use std::collections::BTreeMap;
    let splices = build_toroidal_splices(plan, frame, period);
    let v_of = |p: [f32; 3]| p[0] * frame.axis_v[0] + p[2] * frame.axis_v[2];
    let corners = [
        [origin[0], origin[1], origin[2]],
        [high[0], origin[1], origin[2]],
        [origin[0], origin[1], high[2]],
        [high[0], origin[1], high[2]],
    ];
    let window_v: Vec<f32> = corners.iter().map(|p| v_of(*p)).collect();
    let window_lo = window_v.iter().copied().fold(f32::INFINITY, f32::min);
    let window_hi = window_v.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let margin = 2.0f32;
    let mut extent_min = plan
        .nodes
        .iter()
        .map(|node| node.v0)
        .fold(f32::INFINITY, f32::min);
    let mut extent_max = plan
        .nodes
        .iter()
        .map(|node| node.v1)
        .fold(f32::NEG_INFINITY, f32::max);
    for splice in &splices {
        extent_min = extent_min.min(splice.node.v0);
        extent_max = extent_max.max(splice.node.v1);
    }
    let raw_min = ((window_lo - margin - extent_max) / period).floor() as i32;
    let raw_max = ((window_hi + margin - extent_min) / period).ceil() as i32;
    // Keep one full period of neighbor tiles on both sides in the plan even
    // when their geometry is outside the window: wall openings, interior
    // bounds and portal spans for active nodes depend on adjacent nodes.
    // Far tiles stay in the graph but their own emission is skipped below.
    let k_min = raw_min - 2;
    let k_max = raw_max + 2;
    let tiles: Vec<i32> = (k_min..=k_max).collect();
    let mut nodes: Vec<RegionComplexNode> = Vec::new();
    let mut node_maps: BTreeMap<i32, Vec<usize>> = BTreeMap::new();
    let mut conn_maps: BTreeMap<i32, Vec<usize>> = BTreeMap::new();
    for &k in &tiles {
        let shift = period * k as f32;
        let mut map = Vec::with_capacity(plan.nodes.len());
        for base in &plan.nodes {
            let mut node = base.clone();
            node.id = nodes.len();
            node.v0 += shift;
            node.v1 += shift;
            node.v_mid += shift;
            map.push(node.id);
            nodes.push(node);
        }
        node_maps.insert(k, map);
    }
    for &k in &tiles {
        let shift = period * k as f32;
        let map = &node_maps[&k];
        let mut conn_ids = Vec::with_capacity(splices.len());
        for splice in &splices {
            let mut node = splice.node.clone();
            node.id = nodes.len();
            node.v0 += shift;
            node.v1 += shift;
            node.v_mid += shift;
            node.parent = Some(map[splice.high]);
            conn_ids.push(node.id);
            nodes.push(node);
        }
        conn_maps.insert(k, conn_ids);
    }
    let mut edges: Vec<RegionComplexEdge> = Vec::new();
    for &k in &tiles {
        let map = &node_maps[&k];
        for edge in &plan.edges {
            let mut copy = edge.clone();
            copy.id = edges.len();
            copy.a = map[edge.a];
            copy.b = map[edge.b];
            edges.push(copy);
        }
    }
    for &k in &tiles {
        let map = &node_maps[&k];
        let next_map = node_maps.get(&(k + 1));
        for (splice_index, splice) in splices.iter().enumerate() {
            let conn_id = conn_maps[&k][splice_index];
            let mut high_edge = splice.high_edge.clone();
            high_edge.id = edges.len();
            high_edge.a = map[splice.high];
            high_edge.b = conn_id;
            high_edge.a_region = nodes[high_edge.a].region;
            high_edge.b_region = nodes[high_edge.b].region;
            let parent_edge_id = high_edge.id;
            edges.push(high_edge);
            nodes[conn_id].parent_edge = Some(parent_edge_id);
            if let Some(next) = next_map {
                let mut low_edge = splice.low_edge.clone();
                low_edge.id = edges.len();
                low_edge.a = conn_id;
                low_edge.b = next[splice.low];
                low_edge.a_region = nodes[low_edge.a].region;
                low_edge.b_region = nodes[low_edge.b].region;
                edges.push(low_edge);
            }
        }
    }
    for (tile_index, &k) in tiles.iter().enumerate() {
        let offset = tile_index * plan.edges.len();
        for (base_index, &node_id) in node_maps[&k].iter().enumerate() {
            nodes[node_id].parent_edge = plan.nodes[base_index]
                .parent_edge
                .map(|old| old + offset);
            nodes[node_id].parent = plan.nodes[base_index]
                .parent
                .and_then(|parent| node_maps[&k].get(parent).copied());
        }
    }
    let mut observed = vec![false; nodes.len()];
    for &k in &tiles {
        for &node_id in &node_maps[&k] {
            let node = &nodes[node_id];
            let active = node.v1 >= window_lo - margin && node.v0 <= window_hi + margin;
            if !active {
                observed[node_id] = true;
            }
        }
        for &node_id in &conn_maps[&k] {
            let node = &nodes[node_id];
            let active = node.v1 >= window_lo - margin && node.v0 <= window_hi + margin;
            if !active {
                observed[node_id] = true;
            }
        }
    }
    if let Some(map) = node_maps.get(&0) {
        for (base_index, &node_id) in map.iter().enumerate() {
            if base_observed.get(base_index).copied().unwrap_or(false) {
                observed[node_id] = true;
            }
        }
    }
    let root = node_maps
        .get(&0)
        .and_then(|map| map.get(plan.root).copied())
        .unwrap_or(0);
    let tiled = RegionComplexPlan {
        schema: plan.schema.clone(),
        nodes,
        edges,
        wall_thickness: plan.wall_thickness,
        lamp_material: plan.lamp_material,
        root,
        components: plan.components,
        branches: plan.branches,
        loops: plan.loops,
        levels: plan.levels,
    };
    (tiled, observed)
}

/// Fill unobserved slots inside observed-owned nodes with labelled inferred
/// closure microtiles. Observed contact surfaces own their local clearance
/// radius; cells beyond it receive inferred fill so observed nodes do not show
/// open voids while inferred geometry never claims observed pages.
fn observed_free_slot_closure_fill(
    seed: &ImplicateSeed,
    options: UnfoldOptions,
    frame: &SeedFrame,
    plan: &RegionComplexPlan,
    observed_nodes: &[bool],
) -> Vec<ArchQuad> {
    use std::collections::BTreeMap;
    let observed_positions: Vec<[f32; 3]> = seed
        .atoms
        .iter()
        .filter(|atom| {
            atom.provenance == Origin::Observed
                && atom.scale == 0
                && atom.observations > 0
                && !observed_atom_is_open(atom)
                && atom.position.iter().all(|v| v.is_finite())
        })
        .map(|atom| atom.position)
        .collect();
    if observed_positions.is_empty() {
        return Vec::new();
    }
    let hash_cell = frame.pitch.max(0.25);
    let cell_key = |point: [f32; 3]| -> [i32; 3] {
        [
            (point[0] / hash_cell).floor() as i32,
            (point[1] / hash_cell).floor() as i32,
            (point[2] / hash_cell).floor() as i32,
        ]
    };
    let mut grid: BTreeMap<[i32; 3], Vec<[f32; 3]>> = BTreeMap::new();
    for &position in &observed_positions {
        grid.entry(cell_key(position)).or_default().push(position);
    }
    let clearance2 = OBSERVED_FREE_SLOT_CLEARANCE_M * OBSERVED_FREE_SLOT_CLEARANCE_M;
    let near_observed = |point: [f32; 3]| -> bool {
        let key = cell_key(point);
        for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    if let Some(list) = grid.get(&[key[0] + dx, key[1] + dy, key[2] + dz]) {
                        for &pos in list {
                            let d = [
                                pos[0] - point[0],
                                pos[1] - point[1],
                                pos[2] - point[2],
                            ];
                            if d[0] * d[0] + d[1] * d[1] + d[2] * d[2] <= clearance2 {
                                return true;
                            }
                        }
                    }
                }
            }
        }
        false
    };
    let in_observed_node = |point: [f32; 3]| -> bool {
        let u = point[0] * frame.axis_u[0] + point[2] * frame.axis_u[2];
        let v = point[0] * frame.axis_v[0] + point[2] * frame.axis_v[2];
        plan.nodes.iter().enumerate().any(|(index, node)| {
            observed_nodes.get(index).copied().unwrap_or(false)
                && u >= node.u0
                && u <= node.u1
                && v >= node.v0
                && v <= node.v1
                && point[1] >= node.floor_y
                && point[1] <= node.ceil_y
        })
    };
    let full = inferred_surface_closure(seed, options, frame);
    let split = OBSERVED_FREE_SLOT_TILE_M;
    let mut out = Vec::new();
    for quad in full {
        let center = [
            (quad.corners[0][0]
                + quad.corners[1][0]
                + quad.corners[2][0]
                + quad.corners[3][0])
                * 0.25,
            (quad.corners[0][1]
                + quad.corners[1][1]
                + quad.corners[2][1]
                + quad.corners[3][1])
                * 0.25,
            (quad.corners[0][2]
                + quad.corners[1][2]
                + quad.corners[2][2]
                + quad.corners[3][2])
                * 0.25,
        ];
        if !in_observed_node(center) {
            continue;
        }
        let cu = [
            quad.corners[1][0] - quad.corners[0][0],
            quad.corners[1][1] - quad.corners[0][1],
            quad.corners[1][2] - quad.corners[0][2],
        ];
        let cv = [
            quad.corners[3][0] - quad.corners[0][0],
            quad.corners[3][1] - quad.corners[0][1],
            quad.corners[3][2] - quad.corners[0][2],
        ];
        let len_u = (cu[0] * cu[0] + cu[1] * cu[1] + cu[2] * cu[2]).sqrt();
        let len_v = (cv[0] * cv[0] + cv[1] * cv[1] + cv[2] * cv[2]).sqrt();
        if len_u <= 1.0e-3 || len_v <= 1.0e-3 {
            continue;
        }
        let nu = (len_u / split).ceil().clamp(1.0, 64.0) as usize;
        let nv = (len_v / split).ceil().clamp(1.0, 64.0) as usize;
        let at = |s: f32, t: f32| -> [f32; 3] {
            let a = (1.0 - s) * (1.0 - t);
            let b = s * (1.0 - t);
            let cc = s * t;
            let d = (1.0 - s) * t;
            [
                quad.corners[0][0] * a
                    + quad.corners[1][0] * b
                    + quad.corners[2][0] * cc
                    + quad.corners[3][0] * d,
                quad.corners[0][1] * a
                    + quad.corners[1][1] * b
                    + quad.corners[2][1] * cc
                    + quad.corners[3][1] * d,
                quad.corners[0][2] * a
                    + quad.corners[1][2] * b
                    + quad.corners[2][2] * cc
                    + quad.corners[3][2] * d,
            ]
        };
        for iu in 0..nu {
            let s0 = iu as f32 / nu as f32;
            let s1 = (iu + 1) as f32 / nu as f32;
            for iv in 0..nv {
                let t0 = iv as f32 / nv as f32;
                let t1 = (iv + 1) as f32 / nv as f32;
                let p00 = at(s0, t0);
                let p10 = at(s1, t0);
                let p11 = at(s1, t1);
                let p01 = at(s0, t1);
                let sub_center = [
                    (p00[0] + p10[0] + p11[0] + p01[0]) * 0.25,
                    (p00[1] + p10[1] + p11[1] + p01[1]) * 0.25,
                    (p00[2] + p10[2] + p11[2] + p01[2]) * 0.25,
                ];
                if near_observed(sub_center) {
                    continue;
                }
                let mut sub = quad;
                sub.corners = oriented_quad([p00, p10, p11, p01], quad.normal);
                out.push(sub);
            }
        }
    }
    out
}

/// Consolidate overlapping near-coplanar observed supports by pruning the
/// smaller neighbour onto the dominant plane (or a joint refit when cheaper),
/// spending only residual atoms allowed by the observed residual budget. The
/// returned supports have disjoint, deterministic sample ownership.
fn consolidate_observed_supports(
    supports: Vec<crate::plane_fit::PlaneFit>,
    samples: &[crate::plane_fit::PlaneSample],
    atom_indices: &[usize],
    seed: &ImplicateSeed,
    plane_tol: f32,
) -> Vec<crate::plane_fit::PlaneFit> {
    use std::collections::BTreeSet;
    if supports.is_empty() || samples.is_empty() {
        return supports;
    }
    let scale = seed.support_cell.max(1.0e-4);
    let coarse = (scale * OBSERVED_SUPPORT_CONSOLIDATE_COARSE_CELLS).max(1.0e-3);
    let gap_limit = scale * OBSERVED_SUPPORT_CONSOLIDATE_GAP_CELLS;
    let cell_of = |p: [f32; 3]| -> [i32; 3] {
        [
            (p[0] / coarse).floor() as i32,
            (p[1] / coarse).floor() as i32,
            (p[2] / coarse).floor() as i32,
        ]
    };
    let tol_for = |sample_index: usize| -> f32 {
        let atom = &seed.atoms[atom_indices[sample_index]];
        plane_tol.max(crate::plane_fit::PLANE_SIGMA_SCALE * atom.residual.max(0.0))
    };
    let cells_for = |indices: &[usize]| -> BTreeSet<[i32; 3]> {
        indices.iter().map(|&index| cell_of(samples[index].xyz)).collect()
    };
    let centroid_for = |indices: &[usize]| -> [f32; 3] {
        if indices.is_empty() {
            return [0.0; 3];
        }
        let mut sum = [0.0f64; 3];
        for &index in indices {
            for axis in 0..3 {
                sum[axis] += samples[index].xyz[axis] as f64;
            }
        }
        let inv = 1.0 / indices.len() as f64;
        [
            (sum[0] * inv) as f32,
            (sum[1] * inv) as f32,
            (sum[2] * inv) as f32,
        ]
    };
    let mut claimed = vec![false; samples.len()];
    let mut owned: Vec<Vec<usize>> = Vec::with_capacity(supports.len());
    for support in &supports {
        let mut members = Vec::new();
        for &index in &support.inliers {
            if index < samples.len() && !claimed[index] {
                claimed[index] = true;
                members.push(index);
            }
        }
        owned.push(members);
    }
    let supported_baseline = claimed.iter().filter(|value| **value).count();
    let max_residual =
        (samples.len() as f32 * OBSERVED_SURFACE_MAX_RESIDUAL_FRACTION).floor() as usize;
    let baseline_residual = samples.len().saturating_sub(supported_baseline);
    let mut budget = max_residual.saturating_sub(baseline_residual);
    struct Cluster {
        inliers: Vec<usize>,
        normal: [f32; 3],
        offset: f32,
        centroid: [f32; 3],
        cells: BTreeSet<[i32; 3]>,
        template: usize,
    }
    let mut clusters: Vec<Cluster> = Vec::new();
    for (index, support) in supports.iter().enumerate() {
        let inliers: Vec<usize> = owned[index]
            .iter()
            .copied()
            .filter(|&sample_index| {
                let p = samples[sample_index].xyz;
                (support.normal[0] * p[0]
                    + support.normal[1] * p[1]
                    + support.normal[2] * p[2]
                    + support.offset)
                    .abs()
                    <= tol_for(sample_index)
            })
            .collect();
        if inliers.is_empty() {
            continue;
        }
        clusters.push(Cluster {
            cells: cells_for(&inliers),
            centroid: centroid_for(&inliers),
            inliers,
            normal: support.normal,
            offset: support.offset,
            template: index,
        });
    }
    struct Candidate {
        i: usize,
        j: usize,
        cost: usize,
        normal: [f32; 3],
        offset: f32,
        centroid: [f32; 3],
        accepted: Vec<usize>,
        shared: usize,
        combined: usize,
    }
    while budget > 0 && clusters.len() > 1 {
        let mut best: Option<Candidate> = None;
        for i in 0..clusters.len() {
            if clusters[i].inliers.is_empty() {
                continue;
            }
            for j in (i + 1)..clusters.len() {
                if clusters[j].inliers.is_empty() {
                    continue;
                }
                let ci = &clusters[i];
                let cj = &clusters[j];
                let dot = (ci.normal[0] * cj.normal[0]
                    + ci.normal[1] * cj.normal[1]
                    + ci.normal[2] * cj.normal[2])
                    .abs();
                if dot < OBSERVED_SUPPORT_CONSOLIDATE_COSINE {
                    continue;
                }
                let shared = ci.cells.iter().filter(|cell| cj.cells.contains(*cell)).count();
                if shared == 0 {
                    continue;
                }
                let gap_i = (ci.normal[0] * cj.centroid[0]
                    + ci.normal[1] * cj.centroid[1]
                    + ci.normal[2] * cj.centroid[2]
                    + ci.offset)
                    .abs();
                let gap_j = (cj.normal[0] * ci.centroid[0]
                    + cj.normal[1] * ci.centroid[1]
                    + cj.normal[2] * ci.centroid[2]
                    + cj.offset)
                    .abs();
                if gap_i.min(gap_j) > gap_limit {
                    continue;
                }
                let combined: Vec<usize> = ci
                    .inliers
                    .iter()
                    .chain(cj.inliers.iter())
                    .copied()
                    .collect();
                let evaluate = |normal: [f32; 3], offset: f32| -> (usize, Vec<usize>) {
                    let accepted: Vec<usize> = combined
                        .iter()
                        .copied()
                        .filter(|&index| {
                            let p = samples[index].xyz;
                            (normal[0] * p[0]
                                + normal[1] * p[1]
                                + normal[2] * p[2]
                                + offset)
                                .abs()
                                <= tol_for(index)
                        })
                        .collect();
                    (combined.len() - accepted.len(), accepted)
                };
                let points: Vec<[f32; 3]> =
                    combined.iter().map(|&index| samples[index].xyz).collect();
                let mut choices = vec![
                    (ci.normal, ci.offset, evaluate(ci.normal, ci.offset)),
                    (cj.normal, cj.offset, evaluate(cj.normal, cj.offset)),
                ];
                if let Some((normal, offset, _)) =
                    crate::plane_fit::fit_plane_positions(&points, Some(ci.normal))
                {
                    choices.push((normal, offset, evaluate(normal, offset)));
                }
                let Some((normal, offset, (cost, accepted))) = choices
                    .into_iter()
                    .min_by_key(|(_, _, (cost, accepted))| (*cost, usize::MAX - accepted.len()))
                else {
                    continue;
                };
                if cost > budget || accepted.len() < OBSERVED_SURFACE_MIN_INLIERS {
                    continue;
                }
                let candidate = Candidate {
                    i,
                    j,
                    cost,
                    normal,
                    offset,
                    centroid: centroid_for(&accepted),
                    accepted,
                    shared,
                    combined: combined.len(),
                };
                let better = match &best {
                    None => true,
                    Some(current) => {
                        (candidate.cost, usize::MAX - candidate.shared, usize::MAX - candidate.combined)
                            < (current.cost, usize::MAX - current.shared, usize::MAX - current.combined)
                    }
                };
                if better {
                    best = Some(candidate);
                }
            }
        }
        let Some(candidate) = best else {
            break;
        };
        clusters[candidate.i].inliers = candidate.accepted;
        clusters[candidate.i].normal = candidate.normal;
        clusters[candidate.i].offset = candidate.offset;
        clusters[candidate.i].centroid = candidate.centroid;
        clusters[candidate.i].cells = cells_for(&clusters[candidate.i].inliers);
        clusters[candidate.j].inliers.clear();
        clusters[candidate.j].cells.clear();
        budget = budget.saturating_sub(candidate.cost);
    }
    let mut out = Vec::with_capacity(clusters.len());
    for cluster in clusters {
        if cluster.inliers.is_empty() {
            continue;
        }
        let mut support = supports[cluster.template].clone();
        support.normal = cluster.normal;
        support.offset = cluster.offset;
        support.centroid = cluster.centroid;
        support.inliers = cluster.inliers;
        out.push(support);
    }
    out
}

pub fn observed_planar_surface_projection_plan(
    seed: &ImplicateSeed,
) -> Result<ObservedSurfacePlan, String> {
    observed_planar_surface_projection_plan_with_threshold(seed, 0.0, false)
}

fn observed_planar_surface_projection_plan_with_threshold(
    seed: &ImplicateSeed,
    min_support_fraction: f32,
    consolidate_support_material: bool,
) -> Result<ObservedSurfacePlan, String> {
    use std::collections::{BTreeMap, BTreeSet, HashSet};
    let scale = seed.support_cell.max(1.0e-4);
    let noise = seed.stats().plane_rms_median.max(0.0);
    let plane_tol = (scale * 0.05).max(noise * 1.5);
    let cell = (scale * OBSERVED_SURFACE_CELL_SCALE).max(1.0e-3);
    let mut atom_indices = Vec::new();
    let mut samples = Vec::new();
    for (index, atom) in seed.atoms.iter().enumerate() {
        if atom.provenance != Origin::Observed
            || atom.scale != 0
            || atom.observations == 0
            || observed_atom_is_open(atom)
        {
            continue;
        }
        if atom.position.iter().any(|v| !v.is_finite()) {
            continue;
        }
        atom_indices.push(index);
        samples.push(crate::plane_fit::PlaneSample {
            xyz: atom.position,
            normal: Some(atom.plane.normal),
            sigma: atom.residual.max(0.0),
        });
    }
    let open_positions: Vec<[f32; 3]> = seed
        .atoms
        .iter()
        .filter(|atom| {
            atom.provenance == Origin::Observed
                && atom.scale == 0
                && atom.observations > 0
                && observed_atom_is_open(atom)
                && atom.position.iter().all(|v| v.is_finite())
        })
        .map(|atom| atom.position)
        .collect();
    if samples.len() < OBSERVED_SURFACE_MIN_INLIERS {
        let quads = observed_contact_projection_plan_filtered(seed, None)?;
        let support_quads = quads.len();
        return Ok(ObservedSurfacePlan {
            quads,
            support_quads,
            supports: 0,
            observed_atoms: samples.len(),
            residual_atoms: 0,
        });
    }
    let options = crate::plane_fit::PlaneFitOptions {
        inlier_tol_m: plane_tol,
        sigma_scale: 2.5,
        min_inliers: OBSERVED_SURFACE_MIN_INLIERS,
        max_planes: OBSERVED_SURFACE_MAX_PLANES,
        trials: OBSERVED_SURFACE_RANSAC_TRIALS,
        seed: OBSERVED_SURFACE_RANSAC_SEED,
    };
    let supports = consolidate_observed_supports(
        crate::plane_fit::fit_planes(&samples, &options)?,
        &samples,
        &atom_indices,
        seed,
        plane_tol,
    );
    let min_support_count = if min_support_fraction > 0.0 {
        ((samples.len() as f32 * min_support_fraction).ceil() as usize).max(1)
    } else {
        0
    };
    let mut covered = HashSet::new();
    let mut out: Vec<ArchQuad> = Vec::new();
    let mut mixed_cell_atoms: Vec<usize> = Vec::new();
    for support in &supports {
        // Count unclaimed atoms for this support before tiling; mixed closure
        // keeps only supports with substantial observed-atom backing.
        let mut proposed = BTreeSet::new();
        for &sample_index in &support.inliers {
            let atom_index = atom_indices[sample_index];
            if !covered.contains(&atom_index) {
                proposed.insert(atom_index);
            }
        }
        if proposed.len() < min_support_count {
            continue;
        }
        let mut normal = support.normal;
        let mut offset = support.offset;
        let nlen = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
        if nlen <= 1.0e-6 || !nlen.is_finite() {
            continue;
        }
        normal = [normal[0] / nlen, normal[1] / nlen, normal[2] / nlen];
        let mut side_sum = [0.0f64; 3];
        for &atom_index in &proposed {
            let n = seed.atoms[atom_index].plane.normal;
            let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            if len > 1.0e-6 && len.is_finite() {
                for axis in 0..3 {
                    side_sum[axis] += (n[axis] / len) as f64;
                }
            }
        }
        let side = [
            side_sum[0] as f32,
            side_sum[1] as f32,
            side_sum[2] as f32,
        ];
        let side_dot = side[0] * normal[0] + side[1] * normal[1] + side[2] * normal[2];
        if side_dot < 0.0
            || (side_dot == 0.0
                && normal
                    .iter()
                    .position(|v| v.abs() > 1.0e-4)
                    .is_some_and(|axis| normal[axis] < 0.0))
        {
            normal = [-normal[0], -normal[1], -normal[2]];
            offset = -offset;
        }
        let helper = if normal[1].abs() < 0.8 {
            [0.0, 1.0, 0.0]
        } else {
            [1.0, 0.0, 0.0]
        };
        let mut u = [
            normal[1] * helper[2] - normal[2] * helper[1],
            normal[2] * helper[0] - normal[0] * helper[2],
            normal[0] * helper[1] - normal[1] * helper[0],
        ];
        let ulen = (u[0] * u[0] + u[1] * u[1] + u[2] * u[2]).sqrt();
        if ulen <= 1.0e-6 {
            continue;
        }
        u = [u[0] / ulen, u[1] / ulen, u[2] / ulen];
        let v = [
            normal[1] * u[2] - normal[2] * u[1],
            normal[2] * u[0] - normal[0] * u[2],
            normal[0] * u[1] - normal[1] * u[0],
        ];
        let p0 = [-normal[0] * offset, -normal[1] * offset, -normal[2] * offset];
        let mut rows: BTreeMap<u16, BTreeMap<i32, BTreeSet<i32>>> = BTreeMap::new();
        if consolidate_support_material {
            let mut material_counts: BTreeMap<u16, usize> = BTreeMap::new();
            for &atom_index in &proposed {
                if let Some(atom) = seed.atoms.get(atom_index) {
                    *material_counts.entry(atom.material).or_default() += 1;
                }
            }
            let Some(support_material) = material_counts
                .iter()
                .max_by(|a, b| a.1.cmp(b.1).then_with(|| b.0.cmp(a.0)))
                .map(|(material, _)| *material)
            else {
                continue;
            };
            let mut cells: BTreeSet<(i32, i32)> = BTreeSet::new();
            for atom_index in proposed {
                if !covered.insert(atom_index) {
                    continue;
                }
                let atom = &seed.atoms[atom_index];
                let rel = [
                    atom.position[0] - p0[0],
                    atom.position[1] - p0[1],
                    atom.position[2] - p0[2],
                ];
                let cu = rel[0] * u[0] + rel[1] * u[1] + rel[2] * u[2];
                let cv = rel[0] * v[0] + rel[1] * v[1] + rel[2] * v[2];
                cells.insert(((cu / cell).floor() as i32, (cv / cell).floor() as i32));
            }
            if OBSERVED_SURFACE_CLOSE_1_CELL_GAPS {
                let mut fill = Vec::new();
                let mut by_row: BTreeMap<i32, Vec<i32>> = BTreeMap::new();
                let mut by_col: BTreeMap<i32, Vec<i32>> = BTreeMap::new();
                for &(ci, cj) in &cells {
                    by_row.entry(cj).or_default().push(ci);
                    by_col.entry(ci).or_default().push(cj);
                }
                for (cj, mut cols) in by_row {
                    cols.sort_unstable();
                    for pair in cols.windows(2) {
                        if pair[1] - pair[0] == 2 {
                            fill.push((pair[0] + 1, cj));
                        }
                    }
                }
                for (ci, mut rows_y) in by_col {
                    rows_y.sort_unstable();
                    for pair in rows_y.windows(2) {
                        if pair[1] - pair[0] == 2 {
                            fill.push((ci, pair[0] + 1));
                        }
                    }
                }
                let aperture_cells = support_aperture_cells(
                    &open_positions,
                    p0,
                    normal,
                    u,
                    v,
                    cell,
                    plane_tol,
                );
                for cell in fill {
                    if !aperture_cells.contains(&cell) {
                        cells.insert(cell);
                    }
                }
            }
            let row_map = rows.entry(support_material).or_default();
            for (ci, cj) in cells {
                row_map.entry(cj).or_default().insert(ci);
            }
        } else {
            let mut union_cells: BTreeSet<(i32, i32)> = BTreeSet::new();
            let mut cell_materials: BTreeMap<(i32, i32), BTreeSet<u16>> = BTreeMap::new();
            let mut cell_atoms: BTreeMap<(i32, i32), Vec<usize>> = BTreeMap::new();
            let mut material_counts: BTreeMap<u16, usize> = BTreeMap::new();
            for atom_index in proposed {
                if !covered.insert(atom_index) {
                    continue;
                }
                let atom = &seed.atoms[atom_index];
                *material_counts.entry(atom.material).or_default() += 1;
                let rel = [
                    atom.position[0] - p0[0],
                    atom.position[1] - p0[1],
                    atom.position[2] - p0[2],
                ];
                let cu = rel[0] * u[0] + rel[1] * u[1] + rel[2] * u[2];
                let cv = rel[0] * v[0] + rel[1] * v[1] + rel[2] * v[2];
                let ci = (cu / cell).floor() as i32;
                let cj = (cv / cell).floor() as i32;
                rows.entry(atom.material)
                    .or_default()
                    .entry(cj)
                    .or_default()
                    .insert(ci);
                union_cells.insert((ci, cj));
                cell_materials.entry((ci, cj)).or_default().insert(atom.material);
                cell_atoms.entry((ci, cj)).or_default().push(atom_index);
            }
            // A cell carrying multiple materials cannot emit one coincident
            // quad per material row (exact coplanar z-fighting). Keep the cell
            // occupied for gap closing, remove it from material tiling, and
            // emit atom-local microquads on each atom's measured plane.
            let mixed_cells: BTreeSet<(i32, i32)> = cell_materials
                .iter()
                .filter(|(_, materials)| materials.len() > 1)
                .map(|(cell, _)| *cell)
                .collect();
            if !mixed_cells.is_empty() {
                for cell in &mixed_cells {
                    if let Some(atoms) = cell_atoms.get(cell) {
                        mixed_cell_atoms.extend(atoms.iter().copied());
                    }
                }
                for rowmap in rows.values_mut() {
                    for (cj, cols) in rowmap.iter_mut() {
                        cols.retain(|ci| !mixed_cells.contains(&(*ci, *cj)));
                    }
                    rowmap.retain(|_, cols| !cols.is_empty());
                }
                rows.retain(|_, rowmap| !rowmap.is_empty());
            }
            if OBSERVED_SURFACE_CLOSE_1_CELL_GAPS {
                let aperture_cells = support_aperture_cells(
                    &open_positions,
                    p0,
                    normal,
                    u,
                    v,
                    cell,
                    plane_tol,
                );
                let mut fill: BTreeSet<(i32, i32)> = BTreeSet::new();
                let mut by_row: BTreeMap<i32, Vec<i32>> = BTreeMap::new();
                let mut by_col: BTreeMap<i32, Vec<i32>> = BTreeMap::new();
                for &(ci, cj) in &union_cells {
                    by_row.entry(cj).or_default().push(ci);
                    by_col.entry(ci).or_default().push(cj);
                }
                for (cj, mut cols) in by_row {
                    cols.sort_unstable();
                    for pair in cols.windows(2) {
                        if pair[1] - pair[0] == 2 {
                            fill.insert((pair[0] + 1, cj));
                        }
                    }
                }
                for (ci, mut rows_y) in by_col {
                    rows_y.sort_unstable();
                    for pair in rows_y.windows(2) {
                        if pair[1] - pair[0] == 2 {
                            fill.insert((ci, pair[0] + 1));
                        }
                    }
                }
                let fallback = material_counts
                    .iter()
                    .max_by(|(ma, ca), (mb, cb)| ca.cmp(cb).then_with(|| mb.cmp(ma)))
                    .map(|(material, _)| *material)
                    .unwrap_or(0);
                for (ci, cj) in fill {
                    if union_cells.contains(&(ci, cj)) || aperture_cells.contains(&(ci, cj)) {
                        continue;
                    }
                    let mut votes: BTreeMap<u16, usize> = BTreeMap::new();
                    for (di, dj) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                        if let Some(materials) = cell_materials.get(&(ci + di, cj + dj)) {
                            for &material in materials {
                                *votes.entry(material).or_default() += 1;
                            }
                        }
                    }
                    let owner = votes
                        .iter()
                        .max_by(|(ma, ca), (mb, cb)| ca.cmp(cb).then_with(|| mb.cmp(ma)))
                        .map(|(material, _)| *material)
                        .unwrap_or(fallback);
                    rows.entry(owner)
                        .or_default()
                        .entry(cj)
                        .or_default()
                        .insert(ci);
                }
            }
        }
        let mut rects: Vec<(u16, i32, i32, i32, i32)> = Vec::new();
        for (material, rowmap) in rows {
            let mut active: BTreeMap<(i32, i32), i32> = BTreeMap::new();
            let mut prev_j: Option<i32> = None;
            for (j, cols) in rowmap {
                if prev_j.is_some_and(|p| j != p + 1) {
                    for ((i0, i1), j0) in std::mem::take(&mut active) {
                        rects.push((material, i0, i1, j0, prev_j.unwrap_or(j0)));
                    }
                }
                let mut runs: Vec<(i32, i32)> = Vec::new();
                let mut iter = cols.into_iter();
                if let Some(first) = iter.next() {
                    let (mut lo, mut hi) = (first, first);
                    for c in iter {
                        if c == hi + 1 {
                            hi = c;
                        } else {
                            runs.push((lo, hi));
                            lo = c;
                            hi = c;
                        }
                    }
                    runs.push((lo, hi));
                }
                let mut next_active: BTreeMap<(i32, i32), i32> = BTreeMap::new();
                for (run, j0) in active {
                    if runs.contains(&run) {
                        next_active.insert(run, j0);
                    } else {
                        rects.push((material, run.0, run.1, j0, prev_j.unwrap_or(j0)));
                    }
                }
                for run in runs {
                    next_active.entry(run).or_insert(j);
                }
                active = next_active;
                prev_j = Some(j);
            }
            for ((i0, i1), j0) in active {
                rects.push((material, i0, i1, j0, prev_j.unwrap_or(j0)));
            }
        }
        for (material, i0, i1, j0, j1) in rects {
            let Some(material_record) = seed.materials.get(material as usize) else {
                continue;
            };
            let corner = |ci: f32, cj: f32| -> [f32; 3] {
                let cu = ci * cell;
                let cv = cj * cell;
                [
                    p0[0] + u[0] * cu + v[0] * cv,
                    p0[1] + u[1] * cu + v[1] * cv,
                    p0[2] + u[2] * cu + v[2] * cv,
                ]
            };
            let corners = oriented_quad(
                [
                    corner(i0 as f32, j0 as f32),
                    corner((i1 + 1) as f32, j0 as f32),
                    corner((i1 + 1) as f32, (j1 + 1) as f32),
                    corner(i0 as f32, (j1 + 1) as f32),
                ],
                normal,
            );
            let (role, descriptor) = if normal[1] > 0.65 {
                (1, surface_carrier_descriptor(material_record.form, ARCH_FORM_FLOOR))
            } else if normal[1] < -0.65 {
                (3, surface_carrier_descriptor(material_record.form, ARCH_FORM_CEILING))
            } else {
                (10, wall_carrier_descriptor(material_record.form))
            };
            let provenance = ProvenanceRecord::new(
                Origin::Observed,
                ProducerRelation::SeedContact,
                1,
            );
            let surface = arch_surface_form(
                material,
                role,
                material_record.form,
                Some(descriptor),
                material_record.albedo,
                material_record.roughness,
                0.0,
                0.0,
                0.0,
                provenance,
            );
            out.push(ArchQuad {
                corners,
                normal,
                color: surface.albedo,
                emission: surface.emission,
                role,
                material,
                roughness: surface.roughness,
                metallic: surface.metallic,
                form_scale: surface.form_scale,
                form: surface.form,
                spatial: None,
                provenance: surface.provenance,
            });
        }
    }
    let residual: BTreeSet<usize> = atom_indices
        .iter()
        .copied()
        .filter(|index| !covered.contains(index))
        .collect();
    let half = (scale * OBSERVED_RESIDUAL_QUAD_HALF_SCALE).max(1.0e-3);
    let mut support_microquads = 0usize;
    let mixed_unique: BTreeSet<usize> = mixed_cell_atoms.into_iter().collect();
    for &atom_index in &mixed_unique {
        if let Some(quad) = observed_atom_microquad(seed, atom_index, half) {
            out.push(quad);
            support_microquads += 1;
        }
    }
    let support_quads = out.len();
    let mut residual_quads = 0usize;
    for &atom_index in &residual {
        if let Some(quad) = observed_atom_microquad(seed, atom_index, half) {
            out.push(quad);
            residual_quads += 1;
        }
    }
    let _ = support_microquads;
    let observed_atoms = atom_indices.len();
    if rheo_env::var_os("RHEO_OBSERVED_DEBUG").is_some() {
        eprintln!(
            "planar support surface: {} supports, {} support quads + {} residual cell quads ({} residual atoms / {} observed)",
            supports.len(),
            out.len() - residual_quads,
            residual_quads,
            residual.len(),
            observed_atoms
        );
    }
    Ok(ObservedSurfacePlan {
        quads: out,
        support_quads,
        supports: supports.len(),
        observed_atoms,
        residual_atoms: residual.len(),
    })
}

/// Summary of the mixed observed-support + inferred-gap closure plan.
#[derive(Clone, Debug, PartialEq)]
pub struct MixedClosureSummary {
    pub observed_quads: usize,
    pub inferred_quads: usize,
    pub observed_supports: usize,
    pub observed_atoms: usize,
    pub residual_atoms: usize,
    pub observed_area: f32,
    pub inferred_area: f32,
    pub envelope_area: f32,
    pub gate_ok: bool,
    pub provenance: Origin,
}

/// Mixed closure plan: coherent observed planar supports where available,
/// labelled InferredClosure envelope quads filling the remaining gaps.
#[derive(Clone, Debug, PartialEq)]
pub struct MixedClosurePlan {
    pub quads: Vec<ArchQuad>,
    pub summary: MixedClosureSummary,
}

/// Provenance/material/form/area parity gate for mixed close plans. Accepts
/// only `Observed`+`SeedContact` observed supports and
/// `Inferred`+`InferredClosure` gap quads (never TemplateGrammar/observer
/// geometry), requires both classes present, and enforces the observed-area
/// budget relative to the seed envelope.
pub fn mixed_closure_parity(
    seed: &ImplicateSeed,
    quads: &[ArchQuad],
) -> Result<(usize, usize, f32, f32, f32), String> {
    let size = seed.bounds.size();
    let envelope_area = (2.0
        * ((size[0] * size[1]).max(0.0)
            + (size[1] * size[2]).max(0.0)
            + (size[0] * size[2]).max(0.0)))
    .max(1.0e-3);
    let mut observed_quads = 0usize;
    let mut inferred_quads = 0usize;
    let mut observed_area = 0.0f32;
    let mut inferred_area = 0.0f32;
    for quad in quads {
        let valid_provenance = quad.provenance.validate().is_ok();
        if !valid_provenance {
            return Err("mixed closure parity: invalid provenance record".into());
        }
        let is_observed = quad.provenance.origin == Origin::Observed
            && quad.provenance.producer == ProducerRelation::SeedContact;
        let is_inferred = quad.provenance.origin == Origin::Inferred
            && quad.provenance.producer == ProducerRelation::InferredClosure;
        if !is_observed && !is_inferred {
            return Err(format!(
                "mixed closure parity: illegal provenance {:?}/{:?}",
                quad.provenance.origin,
                quad.provenance.producer
            ));
        }
        let Some(material) = seed.materials.get(quad.material as usize) else {
            return Err("mixed closure parity: unknown material".into());
        };
        let expected = crate::surface_form::material_form_descriptor(material.form);
        if quad.form != expected && crate::surface_form::surface_form_prior(quad.form).is_none() {
            return Err("mixed closure parity: material/form descriptor mismatch".into());
        }
        let c = quad.corners;
        let e1 = [c[1][0] - c[0][0], c[1][1] - c[0][1], c[1][2] - c[0][2]];
        let e2 = [c[3][0] - c[0][0], c[3][1] - c[0][1], c[3][2] - c[0][2]];
        let cross = [
            e1[1] * e2[2] - e1[2] * e2[1],
            e1[2] * e2[0] - e1[0] * e2[2],
            e1[0] * e2[1] - e1[1] * e2[0],
        ];
        let area = (cross[0] * cross[0] + cross[1] * cross[1] + cross[2] * cross[2]).sqrt();
        if !area.is_finite() || area <= 0.0 {
            return Err("mixed closure parity: non-finite/zero quad area".into());
        }
        if is_observed {
            observed_quads += 1;
            observed_area += area;
        } else {
            inferred_quads += 1;
            inferred_area += area;
        }
    }
    if observed_quads == 0 {
        return Err("mixed closure parity: no observed planar supports".into());
    }
    if inferred_quads == 0 {
        return Err("mixed closure parity: no inferred gap quads".into());
    }
    if observed_area > envelope_area * MIXED_OBSERVED_AREA_BUDGET {
        return Err(format!(
            "mixed closure parity: observed area {observed_area:.2} exceeds envelope budget {:.2}",
            envelope_area * MIXED_OBSERVED_AREA_BUDGET
        ));
    }
    Ok((
        observed_quads,
        inferred_quads,
        observed_area,
        inferred_area,
        envelope_area,
    ))
}

fn mixed_observed_support_conforms(
    scale: f32,
    observed: &ArchQuad,
    inferred: &[ArchQuad],
) -> bool {
    let plane_tol = scale * MIXED_ENVELOPE_PLANE_TOL_CELLS;
    let pad = scale * MIXED_ENVELOPE_EXTENT_PAD_CELLS;
    // A split closure (floor strips, thresholds, wall panels around openings)
    // may cover one observed support with several coplanar quads. Sample the
    // observed quad on a 3x3 grid and require every sample to fall inside a
    // coplanar inferred quad, rejecting holes such as open portals.
    for si in 0..3 {
        for ti in 0..3 {
            let s = si as f32 * 0.5;
            let t = ti as f32 * 0.5;
            let corner = |p: [f32; 3], q: [f32; 3], r: f32| -> [f32; 3] {
                [
                    p[0] + (q[0] - p[0]) * r,
                    p[1] + (q[1] - p[1]) * r,
                    p[2] + (q[2] - p[2]) * r,
                ]
            };
            let bottom = corner(observed.corners[0], observed.corners[1], s);
            let top = corner(observed.corners[3], observed.corners[2], s);
            // Mixed c0..c3 may be oriented either way; the bilinear two-edge
            // interpolation is insensitive to the winding order for coverage.
            let p = [
                bottom[0] + (top[0] - bottom[0]) * t,
                bottom[1] + (top[1] - bottom[1]) * t,
                bottom[2] + (top[2] - bottom[2]) * t,
            ];
            let mut covered = false;
            for base in inferred {
                let dot_n = observed.normal[0] * base.normal[0]
                    + observed.normal[1] * base.normal[1]
                    + observed.normal[2] * base.normal[2];
                if dot_n.abs() < MIXED_ENVELOPE_ALIGN_COS {
                    continue;
                }
                let base_offset = -(base.normal[0] * base.corners[0][0]
                    + base.normal[1] * base.corners[0][1]
                    + base.normal[2] * base.corners[0][2]);
                let plane_distance = (base.normal[0] * p[0]
                    + base.normal[1] * p[1]
                    + base.normal[2] * p[2]
                    + base_offset)
                    .abs();
                if plane_distance > plane_tol {
                    continue;
                }
                let edge_u = [
                    base.corners[1][0] - base.corners[0][0],
                    base.corners[1][1] - base.corners[0][1],
                    base.corners[1][2] - base.corners[0][2],
                ];
                let edge_v = [
                    base.corners[3][0] - base.corners[0][0],
                    base.corners[3][1] - base.corners[0][1],
                    base.corners[3][2] - base.corners[0][2],
                ];
                let len_u =
                    (edge_u[0] * edge_u[0] + edge_u[1] * edge_u[1] + edge_u[2] * edge_u[2]).sqrt();
                let len_v =
                    (edge_v[0] * edge_v[0] + edge_v[1] * edge_v[1] + edge_v[2] * edge_v[2]).sqrt();
                if len_u <= 1.0e-6 || len_v <= 1.0e-6 {
                    continue;
                }
                let u = [edge_u[0] / len_u, edge_u[1] / len_u, edge_u[2] / len_u];
                let v = [edge_v[0] / len_v, edge_v[1] / len_v, edge_v[2] / len_v];
                let rel = [
                    p[0] - base.corners[0][0],
                    p[1] - base.corners[0][1],
                    p[2] - base.corners[0][2],
                ];
                let cu = rel[0] * u[0] + rel[1] * u[1] + rel[2] * u[2];
                let cv = rel[0] * v[0] + rel[1] * v[1] + rel[2] * v[2];
                if cu >= -pad && cu <= len_u + pad && cv >= -pad && cv <= len_v + pad {
                    covered = true;
                    break;
                }
            }
            if !covered {
                return false;
            }
        }
    }
    true
}

/// Build the mixed observed + labelled-inferred closure plan: coherent planar/// Build the mixed observed + labelled-inferred closure plan: coherent planar
/// observed supports above `MIXED_SUPPORT_MIN_FRACTION`, with inferred
/// envelope quads supplying the gaps. Gate failures return an error (callers
/// fall back to the labelled inferred envelope).
pub fn mixed_surface_closure_plan(
    seed: &ImplicateSeed,
    options: UnfoldOptions,
    frame: &SeedFrame,
) -> Result<MixedClosurePlan, String> {
    let observed_plan =
        observed_planar_surface_projection_plan_with_threshold(seed, MIXED_SUPPORT_MIN_FRACTION, true)?;
    let support_end = observed_plan.support_quads.min(observed_plan.quads.len());
    let inferred_quads = inferred_surface_closure(seed, options, frame);
    let scale = seed.support_cell.max(1.0e-4);
    let observed_quads: Vec<ArchQuad> = observed_plan.quads[..support_end]
        .iter()
        .copied()
        .filter(|quad| mixed_observed_support_conforms(scale, quad, &inferred_quads))
        .collect();
    let mut quads = Vec::with_capacity(observed_quads.len() + inferred_quads.len());
    quads.extend(observed_quads.iter().copied());
    quads.extend(inferred_quads.iter().copied());
    let (observed_count, inferred_count, observed_area, inferred_area, envelope_area) =
        mixed_closure_parity(seed, &quads)?;
    let summary = MixedClosureSummary {
        observed_quads: observed_count,
        inferred_quads: inferred_count,
        observed_supports: observed_plan.supports,
        observed_atoms: observed_plan.observed_atoms,
        residual_atoms: observed_plan.residual_atoms,
        observed_area,
        inferred_area,
        envelope_area,
        gate_ok: true,
        provenance: Origin::Inferred,
    };
    Ok(MixedClosurePlan { quads, summary })
}

/// Parity metrics for the seed feature/lamp projection (observed feature/// Parity metrics for the seed feature/lamp projection (observed feature
/// closure: every seed feature/lamp record becomes one matching quad).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ObservedFeatureParity {
    pub features: usize,
    pub projected_quads: usize,
    pub material_mismatch: usize,
    pub form_mismatch: usize,
    pub provenance_mismatch: usize,
    pub emission_mismatch: usize,
    pub lamp_mismatch: usize,
}

fn oriented_quad(mut corners: [[f32; 3]; 4], normal: [f32; 3]) -> [[f32; 3]; 4] {
    let e1 = [
        corners[1][0] - corners[0][0],
        corners[1][1] - corners[0][1],
        corners[1][2] - corners[0][2],
    ];
    let e2 = [
        corners[2][0] - corners[0][0],
        corners[2][1] - corners[0][1],
        corners[2][2] - corners[0][2],
    ];
    let cross = [
        e1[1] * e2[2] - e1[2] * e2[1],
        e1[2] * e2[0] - e1[0] * e2[2],
        e1[0] * e2[1] - e1[1] * e2[0],
    ];
    if cross[0] * normal[0] + cross[1] * normal[1] + cross[2] * normal[2] < 0.0 {
        corners = [corners[0], corners[3], corners[2], corners[1]];
    }
    corners
}

/// Project every seed feature/lamp closure record with its recorded
/// provenance (observed features stay Observed; inferred feature closures
/// stay InferredClosure): a measured biome object emits the generic
/// support-attached volume carrier, while legacy seeds keep the single-quad
/// fallback. Placement uses the observed seed bounds and the feature's
/// normalized anchor/extent, never grammar ratios.
/// Named prior for the inferred luminaire flux closure: observed feature
/// emission values are normalized evidence cues; ceiling fixtures use this
/// gain so the emitted light participates in localized transport/shadows.
pub const OBSERVED_LUMINAIRE_EMISSION_GAIN: f32 = 4.0;
/// Cue saturation for projected luminaire flux: observed feature emission is
/// a normalized evidence cue (support-1 bright fixtures now measure up to
/// `0.30` so they clear the luminaire rule); closure flux saturates at the
/// calibrated `0.18` cue so brighter classification never over-lights a room.
pub const OBSERVED_LUMINAIRE_EMISSION_CUE_MAX: f32 = 0.18;

fn feature_is_luminaire(feature: &SeedFeature) -> bool {
    // Ceiling fixtures are direct luminaires; wall/floor emission needs a
    // stronger measured cue within `FEATURE_EMISSION_MAX` (0.18 in
    // `observed_level.rs`, where 0.14 corresponds to mean_luma >= ~0.60) so
    // bright wall beacons/screens can actually be promoted.
    (feature.support == 2 && feature.emission > 0.1)
        || (feature.support != 2 && feature.emission > 0.14)
}

fn projected_feature_emission(feature: &SeedFeature) -> f32 {
    let raw = feature.emission.max(0.0);
    if feature_is_luminaire(feature) {
        raw.min(OBSERVED_LUMINAIRE_EMISSION_CUE_MAX) * OBSERVED_LUMINAIRE_EMISSION_GAIN
    } else {
        raw
    }
}

/// One support-plane carrier envelope in the derived horizontal frame. Object
/// carriers are clamped inside this envelope and stay attached to their
/// support plane.
#[derive(Clone, Copy)]
struct CarrierEnvelope {
    axis_u: [f32; 3],
    axis_v: [f32; 3],
    u_min: f32,
    u_max: f32,
    v_min: f32,
    v_max: f32,
    y_min: f32,
    y_max: f32,
}

/// World-surface object p-sets only: free actors and observer-attached layers
/// never enter world geometry.
fn world_surface_biome_object(object: &crate::implicate::BiomeObject) -> bool {
    object.attachment == crate::observed_world::ObjectAttachment::Surface
        && !object.observer_attached
}

fn biome_room_offset(seed: &ImplicateSeed) -> usize {
    let biome_regions = seed.biome.as_ref().map_or(0, |biome| biome.regions.len());
    seed.rooms.len().saturating_sub(biome_regions)
}

fn feature_biome_region(seed: &ImplicateSeed, feature_room: u16) -> Option<usize> {
    let biome = seed.biome.as_ref()?;
    let region = (feature_room as usize).checked_sub(biome_room_offset(seed))?;
    (region < biome.regions.len()).then_some(region)
}

/// Resolve the measured object p-set owned by a seed feature. Matching is
/// one-to-one and deterministic (nearest anchor, then weight, then seed order)
/// within the same biome region/support/material; legacy seeds without biome
/// objects return `None` and keep the compact feature fallback.
fn match_feature_biome_object_index(
    seed: &ImplicateSeed,
    feature: &SeedFeature,
    biome_region: usize,
    used: &mut [bool],
) -> Option<usize> {
    let biome = seed.biome.as_ref()?;
    let anchor = feature.anchor;
    let (index, _) = biome
        .objects
        .iter()
        .enumerate()
        .filter(|(index, object)| {
            !used.get(*index).copied().unwrap_or(true)
                && world_surface_biome_object(object)
                && object.region as usize == biome_region
                && object.support == feature.support
                && object.material == feature.material
        })
        .min_by(|a, b| {
            let da = (a.1.anchor[0] - anchor[0]).abs() + (a.1.anchor[1] - anchor[1]).abs();
            let db = (b.1.anchor[0] - anchor[0]).abs() + (b.1.anchor[1] - anchor[1]).abs();
            da.total_cmp(&db)
                .then_with(|| b.1.weight.total_cmp(&a.1.weight))
                .then_with(|| a.0.cmp(&b.0))
        })?;
    used[index] = true;
    Some(index)
}

fn feature_biome_object<'a>(
    seed: &'a ImplicateSeed,
    feature: &SeedFeature,
    used: &mut [bool],
) -> Option<&'a crate::implicate::BiomeObject> {
    let region = feature_biome_region(seed, feature.room)?;
    let index = match_feature_biome_object_index(seed, feature, region, used)?;
    seed.biome.as_ref()?.objects.get(index)
}

fn carrier_local(p: [f32; 3], bounds: &CarrierEnvelope) -> [f32; 3] {
    [
        p[0] * bounds.axis_u[0] + p[2] * bounds.axis_u[2],
        p[0] * bounds.axis_v[0] + p[2] * bounds.axis_v[2],
        p[1],
    ]
}

/// Maximum half-extent of a surface-feature carrier. Observed source blobs
/// refine a fixture, but never inflate into room-filling slabs in a generated
/// chamber.
const FEATURE_CARRIER_MAX_HALF: f32 = 0.32;

/// Merge contiguous occupied cells of one silhouette mask row into horizontal
/// runs `(row, col_start, col_end_inclusive)`. Front faces are emitted from
/// these runs so carrier occupancy matches the measured mask exactly.
pub fn feature_silhouette_runs(mask: [u8; 8]) -> Vec<(u8, u8, u8)> {
    let mut runs = Vec::new();
    for (row, &bits) in mask.iter().enumerate() {
        let mut col = 0usize;
        while col < 8 {
            if bits & (1u8 << (7 - col)) == 0 {
                col += 1;
                continue;
            }
            let start = col;
            while col < 8 && bits & (1u8 << (7 - col)) != 0 {
                col += 1;
            }
            runs.push((row as u8, start as u8, (col - 1) as u8));
        }
    }
    runs
}

/// One generic object carrier from a measured `ObjectDetail` (or compact
/// feature fallback): an oriented, support-attached volume with a front face
/// and extruded bevel sides. The back face sits on the support plane, corners
/// are clamped inside the room envelope, and every face carries the feature
/// record's provenance/material/form/emission unchanged.
fn feature_object_quads(
    seed: &ImplicateSeed,
    feature: &SeedFeature,
    object: Option<&crate::implicate::BiomeObject>,
    base_center: [f32; 3],
    normal: [f32; 3],
    tangent_u: [f32; 3],
    tangent_v: [f32; 3],
    half_u: f32,
    half_v: f32,
    role: u32,
    material: &SeedMaterial,
    emission: f32,
    bounds: Option<CarrierEnvelope>,
    wall_depth_cap: Option<f32>,
) -> Vec<ArchQuad> {
    let normal = closure_normalize(normal);
    let mut tu = closure_normalize(tangent_u);
    let mut tv = closure_normalize(tangent_v);
    let mut hu = half_u;
    let mut hv = half_v;
    let mut thickness = 0.015;
    if let Some(object) = object {
        // A wall-mounted fixture stays plumb and wall-aligned: projecting a
        // 3-D source orientation into the wall plane rotated tall panels into
        // overlapping diamond blobs. Horizontal floor/ceiling features keep
        // their measured in-plane orientation.
        if normal[1].abs() >= 0.5
            && let Some(orientation) = object.orientation
        {
            let ou = closure_dot(orientation, tu);
            let ov = closure_dot(orientation, tv);
            let len = (ou * ou + ov * ov).sqrt();
            if len > 0.25 {
                let c = ou / len;
                let s = ov / len;
                let rotated_u = [
                    tu[0] * c + tv[0] * s,
                    tu[1] * c + tv[1] * s,
                    tu[2] * c + tv[2] * s,
                ];
                let rotated_v = [
                    -tu[0] * s + tv[0] * c,
                    -tu[1] * s + tv[1] * c,
                    -tu[2] * s + tv[2] * c,
                ];
                tu = closure_normalize(rotated_u);
                tv = closure_normalize(rotated_v);
            }
        }
        if let Some(extent) = object.extent_world {
            let extent_along = |direction: [f32; 3]| -> f32 {
                extent[0].abs() * direction[0].abs()
                    + extent[1].abs() * direction[1].abs()
                    + extent[2].abs() * direction[2].abs()
            };
            let extent_u = extent_along(tu);
            let extent_v = extent_along(tv);
            let normal_extent = extent_along(normal);
            // The measured source extent refines the normalized feature
            // blob, not supersize it: a 2.5x blow-up turned a wall fixture
            // into a room-filling slab in front of the camera.
            if extent_u.is_finite() && extent_u > 0.0 {
                hu = extent_u.clamp(0.02, (hu * 1.25).max(0.05));
            }
            if extent_v.is_finite() && extent_v > 0.0 {
                hv = extent_v.clamp(0.02, (hv * 1.25).max(0.05));
            }
            let cap = if normal[1].abs() < 0.5 { 0.06 } else { 0.18 };
            if normal_extent.is_finite() && normal_extent > 0.0 {
                thickness = normal_extent.clamp(0.015, cap);
            }
        }
        if let Some(relief) = object.relief {
            let cap = if normal[1].abs() < 0.5 { 0.06 } else { 0.18 };
            thickness = thickness.max((0.015 + relief.clamp(0.0, 1.0) * 0.12).min(cap));
        }
        if let Some(depth) = object.depth {
            // Stereo depth varies across the object; use it only to bound a
            // measured protrusion, never as a floating offset.
            thickness = thickness.max((depth * 0.015).clamp(0.015, 0.25));
        }
    }
    let mut base_center = base_center;
    if let Some(bounds) = bounds {
        let local_u = carrier_local(tu, &bounds);
        let local_v = carrier_local(tv, &bounds);
        let local_n = carrier_local(normal, &bounds);
        let mut local_c = carrier_local(base_center, &bounds);
        let bmin = [bounds.u_min, bounds.v_min, bounds.y_min];
        let bmax = [bounds.u_max, bounds.v_max, bounds.y_max];
        let mut hu_l = hu.max(0.0);
        let mut hv_l = hv.max(0.0);
        for _ in 0..3 {
            let mut adjusted = false;
            for axis in 0..3 {
                let avail = 0.5 * (bmax[axis] - bmin[axis]).max(0.0);
                let a = local_u[axis].abs();
                let b = local_v[axis].abs();
                let spread = a * hu_l + b * hv_l;
                if spread > avail + 1.0e-6 {
                    if a <= 1.0e-6 && b > 1.0e-6 {
                        hv_l = (avail / b).max(0.0);
                    } else if b <= 1.0e-6 && a > 1.0e-6 {
                        hu_l = (avail / a).max(0.0);
                    } else if spread > 0.0 {
                        let scale = (avail / spread).max(0.0);
                        hu_l *= scale;
                        hv_l *= scale;
                    }
                    adjusted = true;
                }
            }
            if !adjusted {
                break;
            }
        }
        hu = hu_l;
        hv = hv_l;
        for axis in 0..3 {
            let spread = local_u[axis].abs() * hu + local_v[axis].abs() * hv;
            let lo = bmin[axis] + spread;
            let hi = bmax[axis] - spread;
            local_c[axis] = if lo <= hi {
                local_c[axis].clamp(lo, hi)
            } else {
                0.5 * (bmin[axis] + bmax[axis])
            };
        }
        for axis in 0..3 {
            let spread = local_u[axis].abs() * hu + local_v[axis].abs() * hv;
            if local_n[axis] > 1.0e-4 {
                let upper = bmax[axis] - (local_c[axis] + spread);
                let allowed = (upper / local_n[axis] - 0.001).max(0.0);
                thickness = thickness.min(allowed);
            } else if local_n[axis] < -1.0e-4 {
                let lower = (local_c[axis] - spread) - bmin[axis];
                let allowed = (lower / -local_n[axis] - 0.001).max(0.0);
                thickness = thickness.min(allowed);
            }
        }
        base_center = [
            bounds.axis_u[0] * local_c[0] + bounds.axis_v[0] * local_c[1],
            local_c[2],
            bounds.axis_u[2] * local_c[0] + bounds.axis_v[2] * local_c[1],
        ];
    }
    hu = hu.clamp(0.02, FEATURE_CARRIER_MAX_HALF);
    hv = hv.clamp(0.02, FEATURE_CARRIER_MAX_HALF);
    let mut thickness = thickness.max(0.001);
    if normal[1].abs() < 0.5 {
        if let Some(cap) = wall_depth_cap {
            thickness = thickness.min(cap.clamp(0.001, 0.25));
        }
    }
    let silhouette = object.and_then(|object| object.silhouette);
    let wall_cap = if normal[1].abs() < 0.5 {
        wall_depth_cap.map(|cap| cap.clamp(0.001, 0.25))
    } else {
        None
    };
    let silhouette_offset = silhouette.map(|silhouette| {
        // Declared silhouette depth and measured bevel bound the seated
        // offset; a wall cap may tighten it further but never loosen it.
        let declared = silhouette
            .attachment_depth
            .abs()
            .max(0.001)
            .min(silhouette.bevel.max(0.001));
        let cap = wall_cap.map_or(declared, |wall| wall.min(declared));
        silhouette.attachment_depth.clamp(-cap, cap)
    });
    let thickness = thickness;
    let color = if feature_is_luminaire(feature) {
        seed_lamp_color(seed)
    } else {
        material.albedo
    };
    let descriptor = if feature_is_luminaire(feature) && material.form == 0 {
        Some(ARCH_FORM_LAMP)
    } else if !feature_is_luminaire(feature) && material.form == 0 {
        Some(ARCH_FORM_DECAL)
    } else {
        None
    };
    let provenance = feature.provenance;
    let surface = arch_surface_form(
        feature.material,
        role,
        material.form,
        descriptor,
        color,
        material.roughness,
        0.0,
        emission,
        0.0,
        provenance,
    );
    let du = closure_scale(tu, hu);
    let dv = closure_scale(tv, hv);
    let (front, back) = if let (Some(_), Some(offset)) = (silhouette, silhouette_offset) {
        // The carrier face sits at the signed attachment depth from the
        // support plane; sides connect it back to the seated support plane.
        let offset = if offset.abs() < 0.001 { 0.001 } else { offset };
        let front = [
            base_center[0] + normal[0] * offset,
            base_center[1] + normal[1] * offset,
            base_center[2] + normal[2] * offset,
        ];
        (front, base_center)
    } else {
        (
            [
                base_center[0] + normal[0] * thickness,
                base_center[1] + normal[1] * thickness,
                base_center[2] + normal[2] * thickness,
            ],
            [
                base_center[0] + normal[0] * 0.001,
                base_center[1] + normal[1] * 0.001,
                base_center[2] + normal[2] * 0.001,
            ],
        )
    };
    let corner = |center: [f32; 3], su: f32, sv: f32| -> [f32; 3] {
        [
            center[0] + du[0] * su + dv[0] * sv,
            center[1] + du[1] * su + dv[1] * sv,
            center[2] + du[2] * su + dv[2] * sv,
        ]
    };
    let mut quads = Vec::with_capacity(5);
    let mut push = |corners: [[f32; 3]; 4], quad_normal: [f32; 3]| {
        quads.push(ArchQuad {
            corners: oriented_quad(corners, quad_normal),
            normal: quad_normal,
            color: surface.albedo,
            emission: surface.emission,
            role,
            material: feature.material,
            roughness: surface.roughness,
            metallic: surface.metallic,
            form_scale: surface.form_scale,
            form: surface.form,
            spatial: None,
            provenance: surface.provenance,
        });
    };
    if let Some(silhouette) = silhouette {
        let runs = feature_silhouette_runs(silhouette.mask);
        if !runs.is_empty() {
            let contour_inset = (2.0 / 8.0) * 0.20 * silhouette.outline.clamp(0.0, 1.0);
            let side_quad = |back_a: [f32; 3],
                             back_b: [f32; 3],
                             front_b: [f32; 3],
                             front_a: [f32; 3],
                             hint: [f32; 3]|
             -> ([[f32; 3]; 4], [f32; 3]) {
                let mut side_normal = closure_normalize(closure_cross(
                    closure_sub(back_b, back_a),
                    closure_sub(front_a, back_a),
                ));
                if closure_dot(side_normal, hint) < 0.0 {
                    side_normal = closure_scale(side_normal, -1.0);
                }
                ([back_a, back_b, front_b, front_a], side_normal)
            };
            for (row, col_start, col_end) in runs {
                let sv_top = 1.0 - 2.0 * row as f32 / 8.0;
                let sv_bot = 1.0 - 2.0 * (row as f32 + 1.0) / 8.0;
                let su_left = -1.0 + 2.0 * col_start as f32 / 8.0;
                let su_right = -1.0 + 2.0 * (col_end as f32 + 1.0) / 8.0;
                let inset_u = contour_inset.min((su_right - su_left) * 0.20);
                let inset_v = contour_inset.min((sv_top - sv_bot) * 0.20);
                let fu0 = su_left + inset_u;
                let fu1 = su_right - inset_u;
                let fv0 = sv_bot + inset_v;
                let fv1 = sv_top - inset_v;
                push(
                    [
                        corner(front, fu0, fv0),
                        corner(front, fu1, fv0),
                        corner(front, fu1, fv1),
                        corner(front, fu0, fv1),
                    ],
                    normal,
                );
                let edges = [
                    (
                        corner(back, su_left, sv_bot),
                        corner(back, su_right, sv_bot),
                        corner(front, fu1, fv0),
                        corner(front, fu0, fv0),
                        closure_scale(tv, -1.0),
                    ),
                    (
                        corner(back, su_right, sv_bot),
                        corner(back, su_right, sv_top),
                        corner(front, fu1, fv1),
                        corner(front, fu1, fv0),
                        tu,
                    ),
                    (
                        corner(back, su_right, sv_top),
                        corner(back, su_left, sv_top),
                        corner(front, fu0, fv1),
                        corner(front, fu1, fv1),
                        tv,
                    ),
                    (
                        corner(back, su_left, sv_top),
                        corner(back, su_left, sv_bot),
                        corner(front, fu0, fv0),
                        corner(front, fu0, fv1),
                        closure_scale(tu, -1.0),
                    ),
                ];
                for (back_a, back_b, front_b, front_a, hint) in edges {
                    let (corners, side_normal) =
                        side_quad(back_a, back_b, front_b, front_a, hint);
                    push(corners, side_normal);
                }
            }
            return quads;
        }
    }
    push(
        [
            corner(front, -1.0, -1.0),
            corner(front, 1.0, -1.0),
            corner(front, 1.0, 1.0),
            corner(front, -1.0, 1.0),
        ],
        normal,
    );
    let edges = [
        (-1.0f32, -1.0f32, 1.0, -1.0, closure_scale(tv, -1.0)),
        (1.0, -1.0, 1.0, 1.0, tu),
        (1.0, 1.0, -1.0, 1.0, tv),
        (-1.0, 1.0, -1.0, -1.0, closure_scale(tu, -1.0)),
    ];
    for (su0, sv0, su1, sv1, hint) in edges {
        let back_a = corner(back, su0, sv0);
        let back_b = corner(back, su1, sv1);
        let front_b = corner(front, su1, sv1);
        let front_a = corner(front, su0, sv0);
        let mut side_normal = closure_normalize(closure_cross(
            closure_sub(back_b, back_a),
            closure_sub(front_a, back_a),
        ));
        if closure_dot(side_normal, hint) < 0.0 {
            side_normal = closure_scale(side_normal, -1.0);
        }
        push([back_a, back_b, front_b, front_a], side_normal);
    }
    quads
}

/// Neutral seed-derived luminaire colour: the weighted mean material
/// chromaticity mixed 10% into white, scaled to the brightest observed
/// material luminance. Removes saturated HUD/accent materials from the
/// lighting rig while keeping the emitted luminance budget.
fn seed_lamp_color(seed: &ImplicateSeed) -> [f32; 3] {
    let brightness = |c: [f32; 3]| 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    let mut sum = [0.0f32; 3];
    let mut weight = 0.0f32;
    let mut max_luma = 0.0f32;
    for material in &seed.materials {
        let w = material.weight.max(1.0e-3);
        for axis in 0..3 {
            sum[axis] += material.albedo[axis] * w;
        }
        weight += w;
        max_luma = max_luma.max(brightness(material.albedo).max(0.0));
    }
    if weight <= 0.0 || max_luma <= 0.0 {
        return [0.55, 0.55, 0.55];
    }
    let mean = [sum[0] / weight, sum[1] / weight, sum[2] / weight];
    let peak = mean[0].max(mean[1]).max(mean[2]).max(1.0e-3);
    let tint = [mean[0] / peak, mean[1] / peak, mean[2] / peak];
    let neutral = [
        0.90 + 0.10 * tint[0],
        0.90 + 0.10 * tint[1],
        0.90 + 0.10 * tint[2],
    ];
    let neutral_level = brightness(neutral).max(1.0e-3);
    let scale = max_luma / neutral_level;
    [neutral[0] * scale, neutral[1] * scale, neutral[2] * scale]
}

pub fn observed_feature_projection_plan(
    seed: &ImplicateSeed,
) -> Result<Vec<ArchQuad>, String> {
    observed_feature_projection_plan_in_frame(seed, None)
}

fn observed_feature_projection_plan_in_frame(
    seed: &ImplicateSeed,
    frame: Option<&SeedFrame>,
) -> Result<Vec<ArchQuad>, String> {
    let bounds = seed.bounds;
    let size = bounds.size();
    let width = size[0].max(1.0e-3);
    let depth = size[2].max(1.0e-3);
    let height = size[1].max(1.0e-3);
    let mid_x = 0.5 * (bounds.min[0] + bounds.max[0]);
    let mid_z = 0.5 * (bounds.min[2] + bounds.max[2]);
    let mut quads = Vec::with_capacity(seed.features.len());
    let lamp_color = seed_lamp_color(seed);
    let mut used_objects = vec![
        false;
        seed.biome.as_ref().map_or(0, |biome| biome.objects.len())
    ];
    let carrier_bounds = frame.map(|frame| CarrierEnvelope {
        axis_u: frame.axis_u,
        axis_v: frame.axis_v,
        u_min: frame.u_center - frame.half_w,
        u_max: frame.u_center + frame.half_w,
        // World-fixed room envelope around the progression anchor. Using the
        // moving window bounds here clamped observed fixtures to the leading
        // edge and made carrier geometry slide with the window.
        v_min: frame.v_anchor - frame.pitch,
        v_max: frame.v_anchor + frame.pitch,
        y_min: frame.floor_y,
        y_max: frame.ceil_y,
    });
    for (feature_index, feature) in seed.features.iter().enumerate() {
        feature.validate(seed.rooms.len(), seed.materials.len())?;
        let material = seed
            .materials
            .get(feature.material as usize)
            .ok_or_else(|| format!("feature material {} is unavailable", feature.material))?;
        let provenance = feature.provenance;
        provenance.validate()?;
        let anchor_x = feature.anchor[0].clamp(-0.5, 0.5);
        let anchor_v = feature.anchor[1].clamp(0.0, 1.0);
        let luminaire = feature_is_luminaire(feature);
        let (center, normal, tangent_u, tangent_v, hu, hv, role) = if let Some(frame) = frame {
            let axis_u = frame.axis_u;
            let axis_v = frame.axis_v;
            let wp = |u: f32, v: f32, y: f32| -> [f32; 3] {
                [
                    axis_u[0] * u + axis_v[0] * v,
                    y,
                    axis_u[2] * u + axis_v[2] * v,
                ]
            };
            let width = (2.0 * frame.half_w).max(0.5);
            let height = (frame.ceil_y - frame.floor_y).max(0.5);
            // Distinct rooms of the observed motif own distinct longitudinal
            // slots within the motif pitch; otherwise wall decals/lamps from
            // every room overlap at the same v and z-fight into a mosaic.
            let rooms = seed.rooms.len().max(1) as f32;
            let room_v = if seed.rooms.len() > 1 {
                (feature.room as f32 / (rooms - 1.0) - 0.5) * frame.pitch * 0.8
            } else {
                0.0
            };
            match feature.support {
                0 => {
                    let u = frame.u_center + anchor_x * width * 0.8;
                    let v = frame.v_anchor + room_v + (anchor_v - 0.5) * frame.pitch * 0.5;
                    let role = if luminaire { 8 } else { 6 };
                    (
                        wp(u, v, frame.floor_y + 0.02),
                        [0.0, 1.0, 0.0],
                        axis_u,
                        axis_v,
                        (feature.half_extent[0].clamp(0.02, 0.45) * width).max(0.02),
                        (feature.half_extent[1].clamp(0.02, 0.45) * frame.pitch).max(0.02),
                        role,
                    )
                }
                1 => {
                    let positive = feature.anchor[0] >= 0.0;
                    let u = frame.u_center
                        + (if positive { 1.0 } else { -1.0 })
                            * (frame.half_w - 0.025).max(0.05);
                    let v = frame.v_anchor + room_v + anchor_x * frame.pitch * 0.5;
                    let y = frame.floor_y
                        + anchor_v.clamp(0.05, 0.95) * height;
                    let normal = if positive {
                        [-axis_u[0], 0.0, -axis_u[2]]
                    } else {
                        axis_u
                    };
                    let role = if luminaire { 8 } else { 6 };
                    let hu = (feature.half_extent[0].clamp(0.02, 0.45) * frame.pitch).max(0.02);
                    let hv = (feature.half_extent[1].clamp(0.02, 0.35) * height).max(0.02);
                    (wp(u, v, y), normal, axis_v, [0.0, 1.0, 0.0], hu, hv, role)
                }
                _ => {
                    if !frame.has_ceiling {
                        // No ceiling plane exists to anchor this feature; a
                        // floating decal in open sky is not projected.
                        continue;
                    }
                    let emissive = luminaire;
                    let u = frame.u_center + anchor_x * width * 0.8;
                    let v = frame.v_anchor + room_v + (anchor_v - 0.5) * frame.pitch * 0.5;
                    let role = if emissive { 8 } else { 6 };
                    let y = if emissive {
                        frame.ceil_y - 0.10
                    } else {
                        frame.ceil_y - 0.025
                    };
                    (
                        wp(u, v, y),
                        [0.0, -1.0, 0.0],
                        axis_u,
                        axis_v,
                        (feature.half_extent[0].clamp(0.02, 0.45) * width).max(0.02),
                        (feature.half_extent[1].clamp(0.02, 0.45) * frame.pitch).max(0.02),
                        role,
                    )
                }
            }
        } else {
            match feature.support {
                0 => {
                    let center = [
                        mid_x + anchor_x * width,
                        bounds.min[1] + 0.02,
                        mid_z + (anchor_v - 0.5) * depth,
                    ];
                    let hu = (feature.half_extent[0].clamp(0.005, 0.45) * width).max(0.01);
                    let hv = (feature.half_extent[1].clamp(0.005, 0.45) * depth).max(0.01);
                    (center, [0.0, 1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0], hu, hv, 6)
                }
                1 => {
                    let positive = feature.anchor[0] >= 0.0;
                    let z = if positive { bounds.max[2] - 0.02 } else { bounds.min[2] + 0.02 };
                    let center = [
                        mid_x + anchor_x * width,
                        bounds.min[1] + (anchor_v * height).clamp(0.05 * height, 0.95 * height),
                        z,
                    ];
                    let normal = if positive { [0.0, 0.0, -1.0] } else { [0.0, 0.0, 1.0] };
                    let hu = (feature.half_extent[0].clamp(0.005, 0.45) * width).max(0.01);
                    let hv = (feature.half_extent[1].clamp(0.005, 0.35) * height).max(0.01);
                    (center, normal, [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], hu, hv, 6)
                }
                _ => {
                    let center = [
                        mid_x + anchor_x * width,
                        bounds.max[1] - 0.02,
                        mid_z + (anchor_v - 0.5) * depth,
                    ];
                    let hu = (feature.half_extent[0].clamp(0.005, 0.45) * width).max(0.01);
                    let hv = (feature.half_extent[1].clamp(0.005, 0.45) * depth).max(0.01);
                    let role = if luminaire { 8 } else { 6 };
                    (center, [0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0], hu, hv, role)
                }
            }
        };
        let color = if luminaire {
            lamp_color
        } else {
            material.albedo
        };
        if let Some(object) = feature_biome_object(seed, feature, &mut used_objects) {
            let carrier_center = match feature.support {
                0 => [
                    center[0],
                    frame.map_or(bounds.min[1], |frame| frame.floor_y),
                    center[2],
                ],
                1 => [
                    center[0] - normal[0] * 0.025,
                    center[1],
                    center[2] - normal[2] * 0.025,
                ],
                _ => [
                    center[0],
                    frame.map_or(bounds.max[1], |frame| frame.ceil_y),
                    center[2],
                ],
            };
            let carrier = feature_object_quads(
                seed,
                feature,
                Some(object),
                carrier_center,
                normal,
                tangent_u,
                tangent_v,
                hu,
                hv,
                role,
                material,
                projected_feature_emission(feature),
                carrier_bounds,
                None,
            );
            quads.extend(carrier);
            continue;
        }
        // Non-emissive observed colour patches are surface detail, not
        // props: keep them small and lift each one a hair off its support
        // plane so overlapping patches/planes cannot z-fight.
        let (hu, hv) = if !luminaire {
            (hu * 0.55, hv * 0.55)
        } else {
            (hu, hv)
        };
        let lift = if !luminaire {
            0.002 + 0.001 * (feature_index % 8) as f32
        } else {
            0.0
        };
        let center = [
            center[0] + normal[0] * lift,
            center[1] + normal[1] * lift,
            center[2] + normal[2] * lift,
        ];
        let du = [tangent_u[0] * hu, tangent_u[1] * hu, tangent_u[2] * hu];
        let dv = [tangent_v[0] * hv, tangent_v[1] * hv, tangent_v[2] * hv];
        let pt = |su: f32, sv: f32| -> [f32; 3] {
            [
                center[0] + du[0] * su + dv[0] * sv,
                center[1] + du[1] * su + dv[1] * sv,
                center[2] + du[2] * su + dv[2] * sv,
            ]
        };
        let corners = oriented_quad(
            [pt(-1.0, -1.0), pt(1.0, -1.0), pt(1.0, 1.0), pt(-1.0, 1.0)],
            normal,
        );
        let descriptor = if luminaire {
            Some(surface_carrier_descriptor(material.form, ARCH_FORM_LAMP))
        } else if material.form != crate::observed_level::MATERIAL_FORM_DOOR {
            Some(ARCH_FORM_DECAL)
        } else {
            None
        };
        let surface = arch_surface_form(
            feature.material,
            role,
            material.form,
            descriptor,
            color,
            material.roughness,
            0.0,
            projected_feature_emission(feature),
            0.0,
            provenance,
        );
        // Lamps use a seed-tinted warm-white core (same relation as the
        // architecture luminaire law) so an emissive feature reads as a
        // fixture, not a grey decal; emission parity stays the raw record.
        quads.push(ArchQuad {
            corners,
            normal,
            color: surface.albedo,
            emission: surface.emission,
            role,
            material: feature.material,
            roughness: surface.roughness,
            metallic: surface.metallic,
            form_scale: surface.form_scale,
            form: surface.form,
            spatial: None,
            provenance: surface.provenance,
        });
    }
    Ok(quads)
}

/// Certify feature/lamp closure parity: every seed feature has one matching
/// quad with the same material/form/provenance/emission and lamp role.
pub fn observed_feature_projection_gate(
    seed: &ImplicateSeed,
    quads: &[ArchQuad],
) -> Result<ObservedFeatureParity, String> {
    observed_feature_projection_gate_in_frame(seed, quads, true)
}

fn observed_feature_projection_gate_in_frame(
    seed: &ImplicateSeed,
    quads: &[ArchQuad],
    _has_ceiling: bool,
) -> Result<ObservedFeatureParity, String> {
    let mut parity = ObservedFeatureParity {
        features: seed.features.len(),
        projected_quads: quads.len(),
        material_mismatch: 0,
        form_mismatch: 0,
        provenance_mismatch: 0,
        emission_mismatch: 0,
        lamp_mismatch: 0,
    };
    for quad in quads {
        if quad.provenance.validate().is_err() {
            parity.provenance_mismatch += 1;
        }
        match seed.materials.get(quad.material as usize) {
            Some(material) => {
                let descriptor = crate::surface_form::material_form_descriptor(material.form);
                if quad.form != descriptor
                    && crate::surface_form::surface_form_prior(quad.form).is_none()
                {
                    parity.form_mismatch += 1;
                }
            }
            None => parity.material_mismatch += 1,
        }
    }
    for feature in &seed.features {
        feature.validate(seed.rooms.len(), seed.materials.len())?;
        let expected_role = if feature_is_luminaire(feature) { 8 } else { 6 };
        let matching = quads.iter().any(|quad| {
            quad.material == feature.material
                && quad.provenance == feature.provenance
                && (quad.emission - projected_feature_emission(feature)).abs() <= 1.0e-5
                && quad.role == expected_role
        });
        if !matching {
            parity.emission_mismatch += 1;
            if expected_role == 8 {
                parity.lamp_mismatch += 1;
            }
        }
    }
    for quad in quads {
        let matches = seed.features.iter().any(|feature| {
            quad.material == feature.material
                && quad.provenance == feature.provenance
                && (quad.emission - projected_feature_emission(feature)).abs() <= 1.0e-5
        });
        if !matches {
            parity.provenance_mismatch += 1;
        }
    }
    if parity.material_mismatch > 0
        || parity.form_mismatch > 0
        || parity.provenance_mismatch > 0
        || parity.emission_mismatch > 0
        || parity.lamp_mismatch > 0
    {
        return Err(format!(
            "observed feature projection parity failed: material {} form {} provenance {} emission {} lamp {}",
            parity.material_mismatch,
            parity.form_mismatch,
            parity.provenance_mismatch,
            parity.emission_mismatch,
            parity.lamp_mismatch
        ));
    }
    Ok(parity)
}

/// Parity metrics for the observed-contact projection against the observed
/// seed atoms and their boundary/material records (Workstream 0.1 gate).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ObservedProjectionParity {
    pub observed_atoms: usize,
    pub projected_quads: usize,
    pub covered_atoms: usize,
    pub plane_rms: f32,
    pub material_mismatch: usize,
    pub form_mismatch: usize,
    pub provenance_mismatch: usize,
    pub inferred_leak: usize,
    /// Quads inconsistent with the selected capture projection subspace.
    pub subspace_mismatch: usize,
}

/// Measure observed-projection coverage, plane residual and provenance/material
/// consistency, then reject a projection that does not certify the observed
/// seed support.
pub fn observed_projection_gate(
    seed: &ImplicateSeed,
    quads: &[ArchQuad],
) -> Result<ObservedProjectionParity, String> {
    observed_projection_gate_with_subspace(seed, quads, None)
}

/// Observed-seed projection parity gated against the measured capture
/// projection subspace: `Planar` requires all observed contact quads to share
/// the assessed plane normal; `OrthogonalExtrusion` requires each normal to
/// be either orthogonal to the extrusion span or aligned with the base plane
/// normal; `Full3D` imposes no orientation restriction; `Refused` rejects any
/// observed projection.
pub fn observed_projection_gate_with_subspace(
    seed: &ImplicateSeed,
    quads: &[ArchQuad],
    subspace: Option<&ProjectionSubspace>,
) -> Result<ObservedProjectionParity, String> {
    let scale = seed.support_cell.max(1.0e-4);
    let plane_tol = (scale * 0.05).max(seed.stats().plane_rms_median.max(0.0) * 1.5);
    let bounds_tol = scale * 0.55;
    let mut parity = ObservedProjectionParity {
        observed_atoms: 0,
        projected_quads: quads.len(),
        covered_atoms: 0,
        plane_rms: 0.0,
        material_mismatch: 0,
        form_mismatch: 0,
        provenance_mismatch: 0,
        inferred_leak: 0,
        subspace_mismatch: 0,
    };
    if let Some(subspace) = subspace {
        let normal = subspace.plane_normal;
        let normal_len = (normal[0] * normal[0]
            + normal[1] * normal[1]
            + normal[2] * normal[2])
            .sqrt();
        let normal = if normal_len > 1.0e-6 {
            [normal[0] / normal_len, normal[1] / normal_len, normal[2] / normal_len]
        } else {
            [0.0, 0.0, 1.0]
        };
        let axis = subspace.extrusion_axis;
        let axis_len = (axis[0] * axis[0] + axis[1] * axis[1] + axis[2] * axis[2]).sqrt();
        let axis = if axis_len > 1.0e-6 {
            [axis[0] / axis_len, axis[1] / axis_len, axis[2] / axis_len]
        } else {
            normal
        };
        match subspace.kind {
            ProjectionSubspaceKind::Refused => {
                parity.subspace_mismatch = quads.len();
            }
            ProjectionSubspaceKind::Planar => {
                for quad in quads {
                    let facing = (quad.normal[0] * normal[0]
                        + quad.normal[1] * normal[1]
                        + quad.normal[2] * normal[2])
                        .abs();
                    if facing < 0.98 {
                        parity.subspace_mismatch += 1;
                    }
                }
            }
            ProjectionSubspaceKind::OrthogonalExtrusion => {
                for quad in quads {
                    let along_axis = (quad.normal[0] * axis[0]
                        + quad.normal[1] * axis[1]
                        + quad.normal[2] * axis[2])
                        .abs();
                    let along_normal = (quad.normal[0] * normal[0]
                        + quad.normal[1] * normal[1]
                        + quad.normal[2] * normal[2])
                        .abs();
                    if along_axis > 0.05 && along_normal < 0.98 {
                        parity.subspace_mismatch += 1;
                    }
                }
            }
            ProjectionSubspaceKind::Full3D => {}
        }
    }
    for quad in quads {
        let valid_provenance = quad.provenance.validate().is_ok()
            && quad.provenance.origin == Origin::Observed
            && quad.provenance.producer == ProducerRelation::SeedContact;
        if !valid_provenance {
            parity.provenance_mismatch += 1;
        }
        if quad.provenance.origin != Origin::Observed {
            parity.inferred_leak += 1;
        }
        match seed.materials.get(quad.material as usize) {
            Some(material) => {
                let expected = crate::surface_form::material_form_descriptor(material.form);
                if quad.form != expected && crate::surface_form::surface_form_prior(quad.form).is_none() {
                    parity.form_mismatch += 1;
                }
            }
            None => parity.material_mismatch += 1,
        }
    }
    let mut squared_sum = 0.0f64;
    let mut normalized_squared_sum = 0.0f64;
    let mut covered = 0usize;
    let mut observed = 0usize;
    for atom in &seed.atoms {
        if atom.provenance != Origin::Observed
            || atom.scale != 0
            || atom.observations == 0
            || observed_atom_is_open(atom)
        {
            continue;
        }
        observed += 1;
        let atom_tol = plane_tol.max(
            crate::plane_fit::PLANE_SIGMA_SCALE * atom.residual.max(0.0),
        );
        let mut best_distance = f32::INFINITY;
        let mut hit = false;
        for quad in quads {
            if quad.material != atom.material {
                continue;
            }
            let offset = -(quad.normal[0] * quad.corners[0][0]
                + quad.normal[1] * quad.corners[0][1]
                + quad.normal[2] * quad.corners[0][2]);
            let distance = (quad.normal[0] * atom.position[0]
                + quad.normal[1] * atom.position[1]
                + quad.normal[2] * atom.position[2]
                + offset)
                .abs();
            best_distance = best_distance.min(distance);
            if distance > atom_tol {
                continue;
            }
            let edge_u = [
                quad.corners[1][0] - quad.corners[0][0],
                quad.corners[1][1] - quad.corners[0][1],
                quad.corners[1][2] - quad.corners[0][2],
            ];
            let edge_v = [
                quad.corners[3][0] - quad.corners[0][0],
                quad.corners[3][1] - quad.corners[0][1],
                quad.corners[3][2] - quad.corners[0][2],
            ];
            let len_u = (edge_u[0] * edge_u[0] + edge_u[1] * edge_u[1] + edge_u[2] * edge_u[2]).sqrt();
            let len_v = (edge_v[0] * edge_v[0] + edge_v[1] * edge_v[1] + edge_v[2] * edge_v[2]).sqrt();
            if len_u <= 1.0e-6 || len_v <= 1.0e-6 {
                continue;
            }
            let u = (edge_u[0] / len_u, edge_u[1] / len_u, edge_u[2] / len_u);
            let v = (edge_v[0] / len_v, edge_v[1] / len_v, edge_v[2] / len_v);
            let rel = [
                atom.position[0] - quad.corners[0][0],
                atom.position[1] - quad.corners[0][1],
                atom.position[2] - quad.corners[0][2],
            ];
            let cu = rel[0] * u.0 + rel[1] * u.1 + rel[2] * u.2;
            let cv = rel[0] * v.0 + rel[1] * v.1 + rel[2] * v.2;
            if cu >= -bounds_tol
                && cu <= len_u + bounds_tol
                && cv >= -bounds_tol
                && cv <= len_v + bounds_tol
            {
                hit = true;
                break;
            }
        }
        if hit {
            covered += 1;
            squared_sum += (best_distance as f64) * (best_distance as f64);
            let ratio = (best_distance as f64) / (atom_tol as f64).max(1.0e-9);
            normalized_squared_sum += ratio * ratio;
        }
    }
    parity.observed_atoms = observed;
    parity.covered_atoms = covered;
    parity.plane_rms = if covered > 0 {
        (squared_sum / covered as f64).sqrt() as f32
    } else if observed == 0 {
        0.0
    } else {
        f32::INFINITY
    };
    if parity.inferred_leak > 0 {
        return Err(format!(
            "observed projection leaks {} inferred/origin-mismatched quads",
            parity.inferred_leak
        ));
    }
    if parity.subspace_mismatch > 0 {
        return Err(format!(
            "observed projection has {} quads inconsistent with the capture subspace",
            parity.subspace_mismatch
        ));
    }
    if parity.provenance_mismatch > 0 {
        return Err(format!(
            "observed projection has {} provenance mismatches",
            parity.provenance_mismatch
        ));
    }
    if parity.material_mismatch > 0 || parity.form_mismatch > 0 {
        return Err(format!(
            "observed projection has {} material / {} form mismatches",
            parity.material_mismatch, parity.form_mismatch
        ));
    }
    if parity.covered_atoms != parity.observed_atoms {
        return Err(format!(
            "observed projection covers {}/{} observed atoms",
            parity.covered_atoms, parity.observed_atoms
        ));
    }
    let plane_rms_ratio = if covered > 0 {
        (normalized_squared_sum / covered as f64).sqrt() as f32
    } else if observed == 0 {
        0.0
    } else {
        f32::INFINITY
    };
    if plane_rms_ratio > 1.0 {
        return Err(format!(
            "observed projection normalized plane rms {:.4} exceeds 1.0 (plane rms {:.4} m, base tol {:.4} m)",
            plane_rms_ratio, parity.plane_rms, plane_tol
        ));
    }
    Ok(parity)
}

/// Coherence check for observed contact patches: a valid closed observed
/// surface carrier has bounded total/maximum quad area relative to the seed
/// bounding envelope. Scattered noisy atoms can cluster into large projective
/// planes that cover empty space; those are rejected to the labelled inferred
/// envelope instead of claiming a closed observed surface.
fn observed_contact_coherence(seed: &ImplicateSeed, quads: &[ArchQuad]) -> (bool, f32, f32, f32) {
    let size = seed.bounds.size();
    let reference = 2.0
        * ((size[0] * size[1]).max(0.0)
            + (size[1] * size[2]).max(0.0)
            + (size[0] * size[2]).max(0.0));
    let reference = reference.max(1.0e-3);
    let mut total_area = 0.0f32;
    let mut max_area = 0.0f32;
    for quad in quads {
        let c = quad.corners;
        let e1 = [c[1][0] - c[0][0], c[1][1] - c[0][1], c[1][2] - c[0][2]];
        let e2 = [c[3][0] - c[0][0], c[3][1] - c[0][1], c[3][2] - c[0][2]];
        let cross = [
            e1[1] * e2[2] - e1[2] * e2[1],
            e1[2] * e2[0] - e1[0] * e2[2],
            e1[0] * e2[1] - e1[1] * e2[0],
        ];
        let area = (cross[0] * cross[0] + cross[1] * cross[1] + cross[2] * cross[2]).sqrt();
        total_area += area;
        max_area = max_area.max(area);
    }
    let coherent = total_area <= reference && max_area <= reference * 0.05;
    (coherent, total_area, max_area, reference)
}

/// Explicit seed-invariant surface envelope closure used when observed atom
/// contacts are too sparse/noisy to determine closed surfaces. Reads only the
/// derived seed frame (floor/ceiling/wall extents, progression pitch/axis,
/// observed opening share and seed materials) and emits labelled
/// `InferredClosure` quads; it never calls the archived template grammar
/// builders (`plan_masonry`/`plan_corridor`).
fn closure_wp(frame: &SeedFrame, u: f32, v: f32, y: f32) -> [f32; 3] {
    [
        frame.axis_u[0] * u + frame.axis_v[0] * v,
        y,
        frame.axis_u[2] * u + frame.axis_v[2] * v,
    ]
}

fn closure_n_u(frame: &SeedFrame) -> [f32; 3] {
    [frame.axis_u[0], 0.0, frame.axis_u[2]]
}

fn closure_n_v(frame: &SeedFrame) -> [f32; 3] {
    [frame.axis_v[0], 0.0, frame.axis_v[2]]
}

fn closure_cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn closure_normalize(v: [f32; 3]) -> [f32; 3] {
    let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1.0e-5);
    [v[0] / len, v[1] / len, v[2] / len]
}

fn closure_sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn closure_add(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn closure_scale(a: [f32; 3], s: f32) -> [f32; 3] {
    [a[0] * s, a[1] * s, a[2] * s]
}

fn closure_dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn closure_emit_colored(
    out: &mut Vec<ArchQuad>,
    seed: &ImplicateSeed,
    mut c: [[f32; 3]; 4],
    normal: [f32; 3],
    role: u32,
    material: u16,
    emission: f32,
    color: [f32; 3],
    descriptor: Option<u32>,
) {
    c = oriented_quad(c, normal);
    let mat = seed.materials.get(material as usize);
    let surface = arch_surface_form(
        material,
        role,
        mat.map(|m| m.form).unwrap_or(0),
        descriptor,
        color,
        mat.map(|m| m.roughness).unwrap_or(f32::NAN),
        0.0,
        emission,
        0.0,
        ProvenanceRecord::inferred_closure(0),
    );
    out.push(ArchQuad {
        corners: c,
        normal,
        color: surface.albedo,
        emission: surface.emission,
        role,
        material,
        roughness: surface.roughness,
        metallic: surface.metallic,
        form_scale: surface.form_scale,
        form: surface.form,
        spatial: None,
        provenance: surface.provenance,
    });
}

fn closure_emit(
    out: &mut Vec<ArchQuad>,
    seed: &ImplicateSeed,
    c: [[f32; 3]; 4],
    normal: [f32; 3],
    role: u32,
    material: u16,
    emission: f32,
    descriptor: Option<u32>,
) {
    let color = seed
        .materials
        .get(material as usize)
        .map(|m| m.albedo)
        .unwrap_or([0.45; 3]);
    closure_emit_colored(out, seed, c, normal, role, material, emission, color, descriptor);
}

/// Emissive luminaire closure uses the seed lamp closure colour; its emission
/// and carrier shape are still the measured/generic closure fields.
fn closure_emit_lamp(
    out: &mut Vec<ArchQuad>,
    seed: &ImplicateSeed,
    c: [[f32; 3]; 4],
    normal: [f32; 3],
    material: u16,
    emission: f32,
) {
    let form = seed
        .materials
        .get(material as usize)
        .map(|material| material.form)
        .unwrap_or(0);
    closure_emit_colored(
        out,
        seed,
        c,
        normal,
        8,
        material,
        emission,
        seed_lamp_color(seed),
        Some(surface_carrier_descriptor(form, ARCH_FORM_LAMP)),
    );
}

fn closure_quad_hint(
    out: &mut Vec<ArchQuad>,
    seed: &ImplicateSeed,
    corners: [[f32; 3]; 4],
    hint: [f32; 3],
    role: u32,
    material: u16,
    emission: f32,
    descriptor: Option<u32>,
) {
    let mut normal = closure_normalize(closure_cross(
        closure_sub(corners[1], corners[0]),
        closure_sub(corners[2], corners[0]),
    ));
    if closure_dot(normal, hint) < 0.0 {
        normal = closure_scale(normal, -1.0);
    }
    closure_emit(out, seed, corners, normal, role, material, emission, descriptor);
}

const CLOSURE_BOX_FACE_NEG_V: u8 = 1 << 0;
const CLOSURE_BOX_FACE_POS_V: u8 = 1 << 1;
const CLOSURE_BOX_FACE_NEG_U: u8 = 1 << 2;
const CLOSURE_BOX_FACE_POS_U: u8 = 1 << 3;
const CLOSURE_BOX_FACE_TOP: u8 = 1 << 4;
const CLOSURE_BOX_FACE_BOTTOM: u8 = 1 << 5;
const CLOSURE_BOX_FACES_ALL: u8 = CLOSURE_BOX_FACE_NEG_V
    | CLOSURE_BOX_FACE_POS_V
    | CLOSURE_BOX_FACE_NEG_U
    | CLOSURE_BOX_FACE_POS_U
    | CLOSURE_BOX_FACE_TOP
    | CLOSURE_BOX_FACE_BOTTOM;

fn closure_box_masked(
    out: &mut Vec<ArchQuad>,
    seed: &ImplicateSeed,
    frame: &SeedFrame,
    u0: f32,
    u1: f32,
    v0: f32,
    v1: f32,
    y0: f32,
    y1: f32,
    material: u16,
    role: u32,
    emission: f32,
    faces: u8,
    descriptor: Option<u32>,
) {
    let wp = |u: f32, v: f32, y: f32| closure_wp(frame, u, v, y);
    let n_u = closure_n_u(frame);
    let n_v = closure_n_v(frame);
    let neg_u = closure_scale(n_u, -1.0);
    let neg_v = closure_scale(n_v, -1.0);
    if faces & CLOSURE_BOX_FACE_NEG_V != 0 {
        closure_emit(out, seed, [wp(u0, v0, y0), wp(u1, v0, y0), wp(u1, v0, y1), wp(u0, v0, y1)], neg_v, role, material, emission, descriptor);
    }
    if faces & CLOSURE_BOX_FACE_POS_V != 0 {
        closure_emit(out, seed, [wp(u0, v1, y0), wp(u1, v1, y0), wp(u1, v1, y1), wp(u0, v1, y1)], n_v, role, material, emission, descriptor);
    }
    if faces & CLOSURE_BOX_FACE_NEG_U != 0 {
        closure_emit(out, seed, [wp(u0, v0, y0), wp(u0, v1, y0), wp(u0, v1, y1), wp(u0, v0, y1)], neg_u, role, material, emission, descriptor);
    }
    if faces & CLOSURE_BOX_FACE_POS_U != 0 {
        closure_emit(out, seed, [wp(u1, v0, y0), wp(u1, v1, y0), wp(u1, v1, y1), wp(u1, v0, y1)], n_u, role, material, emission, descriptor);
    }
    if faces & CLOSURE_BOX_FACE_TOP != 0 {
        closure_emit(out, seed, [wp(u0, v0, y1), wp(u1, v0, y1), wp(u1, v1, y1), wp(u0, v1, y1)], [0.0, 1.0, 0.0], role, material, emission, descriptor);
    }
    if faces & CLOSURE_BOX_FACE_BOTTOM != 0 {
        closure_emit(out, seed, [wp(u0, v0, y0), wp(u1, v0, y0), wp(u1, v1, y0), wp(u0, v1, y0)], [0.0, -1.0, 0.0], role, material, emission, descriptor);
    }
}

fn closure_box(
    out: &mut Vec<ArchQuad>,
    seed: &ImplicateSeed,
    frame: &SeedFrame,
    u0: f32,
    u1: f32,
    v0: f32,
    v1: f32,
    y0: f32,
    y1: f32,
    material: u16,
    role: u32,
    emission: f32,
    descriptor: Option<u32>,
) {
    closure_box_masked(out, seed, frame, u0, u1, v0, v1, y0, y1, material, role, emission, CLOSURE_BOX_FACES_ALL, descriptor);
}

/// Extrude a feature/relief carrier from a back plane to its front decal
/// plane: four side quads with outward normals, one provenance law.
#[cfg(test)]
fn closure_relief_frame(
    out: &mut Vec<ArchQuad>,
    seed: &ImplicateSeed,
    front_center: [f32; 3],
    back_center: [f32; 3],
    tangent_u: [f32; 3],
    tangent_v: [f32; 3],
    hu: f32,
    hv: f32,
    material: u16,
    role: u32,
) {
    let du = closure_scale(tangent_u, hu);
    let dv = closure_scale(tangent_v, hv);
    let corner = |center: [f32; 3], su: f32, sv: f32| -> [f32; 3] {
        [
            center[0] + du[0] * su + dv[0] * sv,
            center[1] + du[1] * su + dv[1] * sv,
            center[2] + du[2] * su + dv[2] * sv,
        ]
    };
    let edges = [
        (-1.0f32, -1.0f32, 1.0f32, -1.0f32, closure_scale(tangent_v, -1.0)),
        (1.0, -1.0, 1.0, 1.0, tangent_u),
        (1.0, 1.0, -1.0, 1.0, tangent_v),
        (-1.0, 1.0, -1.0, -1.0, closure_scale(tangent_u, -1.0)),
    ];
    for (su0, sv0, su1, sv1, hint) in edges {
        let back_a = corner(back_center, su0, sv0);
        let back_b = corner(back_center, su1, sv1);
        let front_b = corner(front_center, su1, sv1);
        let front_a = corner(front_center, su0, sv0);
        closure_quad_hint(
            out,
            seed,
            [back_a, back_b, front_b, front_a],
            hint,
            role,
            material,
            0.0, None
        );
    }
}

fn closure_tube(
    out: &mut Vec<ArchQuad>,
    seed: &ImplicateSeed,
    a: [f32; 3],
    b: [f32; 3],
    radius: f32,
    sides: usize,
    material: u16,
    role: u32,
    emission: f32,
    descriptor: Option<u32>,
) {
    let dir = closure_normalize(closure_sub(b, a));
    let hint = if dir[1].abs() < 0.9 {
        [0.0, 1.0, 0.0]
    } else {
        [1.0, 0.0, 0.0]
    };
    let u_axis = closure_normalize(closure_cross(dir, hint));
    let v_axis = closure_normalize(closure_cross(dir, u_axis));
    let ring = |base: [f32; 3], angle: f32| {
        closure_add(
            base,
            closure_add(
                closure_scale(u_axis, angle.cos() * radius),
                closure_scale(v_axis, angle.sin() * radius),
            ),
        )
    };
    for side in 0..sides {
        let a0 = std::f32::consts::TAU * side as f32 / sides as f32;
        let a1 = std::f32::consts::TAU * (side + 1) as f32 / sides as f32;
        let p0 = ring(a, a0);
        let p1 = ring(a, a1);
        let p2 = ring(b, a1);
        let p3 = ring(b, a0);
        let amid = 0.5 * (a0 + a1);
        let normal = closure_normalize(closure_add(
            closure_scale(u_axis, amid.cos()),
            closure_scale(v_axis, amid.sin()),
        ));
        closure_quad_hint(out, seed, [p0, p1, p2, p3], normal, role, material, emission, descriptor);
    }
    let mut cap = |center: [f32; 3], normal: [f32; 3]| {
        let p0 = closure_add(center, closure_add(closure_scale(u_axis, radius), closure_scale(v_axis, radius)));
        let p1 = closure_add(center, closure_add(closure_scale(u_axis, -radius), closure_scale(v_axis, radius)));
        let p2 = closure_add(center, closure_add(closure_scale(u_axis, -radius), closure_scale(v_axis, -radius)));
        let p3 = closure_add(center, closure_add(closure_scale(u_axis, radius), closure_scale(v_axis, -radius)));
        closure_emit(out, seed, [p0, p1, p2, p3], normal, role, material, emission, descriptor);
    };
    cap(a, closure_scale(dir, -1.0));
    cap(b, dir);
}

fn closure_detail_material(seed: &ImplicateSeed, ordinal: i32) -> u16 {
    let count = seed.materials.len().max(1);
    let pick = (cell_hash01(seed, ordinal, 29, 73) * count as f32).floor() as usize;
    pick.min(count - 1) as u16
}

/// Tall stacked wall display: dark ribbed frame with a column of sampled
/// seed-material monitors and small indicator lamps.
fn closure_monitor_stack(
    out: &mut Vec<ArchQuad>,
    seed: &ImplicateSeed,
    frame: &SeedFrame,
    wall_u: f32,
    inward: f32,
    v_center: f32,
    floor_y: f32,
    ceil_y: f32,
    mat_rib: u16,
    ordinal: i32,
) {
    let wp = |u: f32, v: f32, y: f32| closure_wp(frame, u, v, y);
    let n_u = closure_n_u(frame);
    let inward_n = closure_scale(n_u, inward);
    let half_w = 0.53;
    let bottom = floor_y + 1.15;
    let top = (ceil_y - 0.65).min(bottom + 2.45);
    if top - bottom < 1.2 {
        return;
    }
    let frame_u = wall_u + inward * 0.18;
    let (fu0, fu1) = if wall_u <= frame_u { (wall_u, frame_u) } else { (frame_u, wall_u) };
    closure_box(out, seed, frame, fu0, fu1, v_center - half_w, v_center + half_w, bottom - 0.08, top + 0.08, mat_rib, 17, 0.0, Some(ARCH_FORM_MACHINE));
    let face_u = frame_u + inward * 0.015;
    let rows = 4usize;
    let row_h = (top - bottom) / rows as f32;
    for row in 0..rows {
        let y0 = bottom + row as f32 * row_h + 0.07;
        let y1 = bottom + (row + 1) as f32 * row_h - 0.07;
        let mat = closure_detail_material(seed, ordinal * 67 + 19 + row as i32);
        closure_emit(
            out,
            seed,
            [
                wp(face_u, v_center - half_w + 0.11, y0),
                wp(face_u, v_center + half_w - 0.11, y0),
                wp(face_u, v_center + half_w - 0.11, y1),
                wp(face_u, v_center - half_w + 0.11, y1),
            ],
            inward_n,
            13,
            mat,
            0.20, Some(ARCH_FORM_SCREEN)
        );
    }
    // Small lamp/status bar at the bottom of the stack.
    let y_stat = bottom - 0.12;
    closure_box(
        out,
        seed,
        frame,
        fu0,
        fu1,
        v_center - half_w * 0.7,
        v_center + half_w * 0.7,
        y_stat - 0.05,
        y_stat + 0.05,
        mat_rib,
        17,
        0.0, Some(ARCH_FORM_MACHINE)
    );
    let stat_u = frame_u + inward * 0.02;
    closure_emit(
        out,
        seed,
        [
            wp(stat_u, v_center - half_w * 0.55, y_stat - 0.025),
            wp(stat_u, v_center + half_w * 0.55, y_stat - 0.025),
            wp(stat_u, v_center + half_w * 0.55, y_stat + 0.025),
            wp(stat_u, v_center - half_w * 0.55, y_stat + 0.025),
        ],
        inward_n,
        13,
        closure_detail_material(seed, ordinal * 71 + 5),
        0.14, Some(ARCH_FORM_SCREEN)
    );
}

/// Wall-mounted industrial console station: stepped cabinet, sloped
/// monitor/control deck, tall ribbed service pylon and sampled seed-material
/// indicator strips. Built entirely from seed material p-sets and inferred
/// closure provenance; no game-specific asset path.
fn closure_console_bank(
    out: &mut Vec<ArchQuad>,
    seed: &ImplicateSeed,
    frame: &SeedFrame,
    wall_u: f32,
    inward: f32,
    v_center: f32,
    bank_len: f32,
    floor_y: f32,
    ceil_y: f32,
    mat_rib: u16,
    mat_accent: u16,
    ordinal: i32,
    depth_scale: f32,
) {
    let wp = |u: f32, v: f32, y: f32| closure_wp(frame, u, v, y);
    let depth_scale = depth_scale.clamp(0.22, 1.0);
    let n_u = closure_n_u(frame);
    let n_v = closure_n_v(frame);
    let neg_v = closure_scale(n_v, -1.0);
    let inward_n = closure_scale(n_u, inward);
    let v0 = v_center - 0.5 * bank_len;
    let v1 = v_center + 0.5 * bank_len;
    let front_u = wall_u + inward * 1.02 * depth_scale;
    let base_top = floor_y + 0.92;
    let tower_front = wall_u + inward * 0.62 * depth_scale;
    let (u_min, u_max) = if wall_u <= front_u { (wall_u, front_u) } else { (front_u, wall_u) };
    closure_box(out, seed, frame, u_min, u_max, v0, v1, floor_y, base_top, mat_rib, 17, 0.0, Some(ARCH_FORM_MACHINE));
    // Front kick/control panels on the cabinet face.
    let panel_u = front_u + inward * 0.012;
    for slot in 0..3 {
        let frac = (slot as f32 + 0.5) / 3.0;
        let vc = v0 + bank_len * frac;
        let half = bank_len * 0.10;
        let yc = floor_y + 0.52;
        closure_emit(
            out,
            seed,
            [
                wp(panel_u, vc - half, yc - 0.16),
                wp(panel_u, vc + half, yc - 0.16),
                wp(panel_u, vc + half, yc + 0.16),
                wp(panel_u, vc - half, yc + 0.16),
            ],
            inward_n,
            13,
            closure_detail_material(seed, ordinal * 17 + slot as i32),
            0.16, Some(ARCH_FORM_SCREEN)
        );
    }
    // Sloped control deck from the front edge up to the pylon face, closed
    // as a solid wedge over the cabinet (no floating thin slab).
    let u_back = tower_front + inward * 0.02;
    let u_front = wall_u + inward * 1.06 * depth_scale;
    let y_back = floor_y + 1.50;
    let y_front = floor_y + 1.06;
    let deck = [
        wp(u_back, v0, y_back),
        wp(u_front, v0, y_front),
        wp(u_front, v1, y_front),
        wp(u_back, v1, y_back),
    ];
    let deck_hint = closure_add(inward_n, [0.0, 0.65, 0.0]);
    closure_quad_hint(out, seed, deck, deck_hint, 17, mat_accent, 0.0, Some(ARCH_FORM_MACHINE));
    // Wedge cheeks, back riser, front fascia and underside close the deck
    // onto the cabinet base so no open gap or overhang shows from eye level.
    let wedge_side_l = [
        wp(u_back, v0, base_top),
        wp(u_front, v0, base_top),
        wp(u_front, v0, y_front),
        wp(u_back, v0, y_back),
    ];
    let wedge_side_r = [
        wp(u_back, v1, base_top),
        wp(u_front, v1, base_top),
        wp(u_front, v1, y_front),
        wp(u_back, v1, y_back),
    ];
    closure_emit(out, seed, wedge_side_l, neg_v, 17, mat_rib, 0.0, Some(ARCH_FORM_MACHINE));
    closure_emit(out, seed, wedge_side_r, n_v, 17, mat_rib, 0.0, Some(ARCH_FORM_MACHINE));
    closure_emit(
        out,
        seed,
        [
            wp(u_back, v0, y_back),
            wp(u_back, v1, y_back),
            wp(u_back, v1, base_top),
            wp(u_back, v0, base_top),
        ],
        inward_n,
        17,
        mat_rib,
        0.0, Some(ARCH_FORM_MACHINE)
    );
    closure_emit(
        out,
        seed,
        [
            wp(u_front, v0, base_top),
            wp(u_front, v1, base_top),
            wp(u_front, v1, y_front),
            wp(u_front, v0, y_front),
        ],
        inward_n,
        17,
        mat_rib,
        0.0, Some(ARCH_FORM_MACHINE)
    );
    closure_emit(
        out,
        seed,
        [
            wp(u_back, v0, y_back),
            wp(u_back, v1, y_back),
            wp(u_front, v1, y_front),
            wp(u_front, v0, y_front),
        ],
        {
            let raw = closure_normalize(closure_cross(
                closure_sub(deck[1], deck[0]),
                closure_sub(deck[2], deck[0]),
            ));
            closure_scale(if closure_dot(raw, deck_hint) < 0.0 { closure_scale(raw, -1.0) } else { raw }, -1.0)
        },
        17,
        mat_rib,
        0.0, Some(ARCH_FORM_MACHINE)
    );
    // Thin painted accent lip along the cabinet top edge.
    let lip_u = front_u + inward * 0.014;
    closure_emit(
        out,
        seed,
        [
            wp(lip_u, v0 + 0.04, base_top - 0.07),
            wp(lip_u, v1 - 0.04, base_top - 0.07),
            wp(lip_u, v1 - 0.04, base_top),
            wp(lip_u, v0 + 0.04, base_top),
        ],
        inward_n,
        15,
        mat_accent,
        0.0, Some(ARCH_FORM_ACCENT)
    );
    // Two or three displays on the sloped deck.
    let slots = ((bank_len / 1.05).floor() as usize).clamp(1, 3);
    let deck_normal = closure_normalize(closure_cross(
        closure_sub(deck[1], deck[0]),
        closure_sub(deck[2], deck[0]),
    ));
    let deck_normal = if closure_dot(deck_normal, deck_hint) < 0.0 {
        closure_scale(deck_normal, -1.0)
    } else {
        deck_normal
    };
    for slot in 0..slots {
        let f0 = slot as f32 / slots as f32 + 0.08 / slots as f32;
        let f1 = (slot + 1) as f32 / slots as f32 - 0.08 / slots as f32;
        let va = v0 + bank_len * f0;
        let vb = v0 + bank_len * f1;
        let t0 = 0.14f32;
        let t1 = 0.86f32;
        let lerp_u = |t: f32| u_front + (u_back - u_front) * t;
        let lerp_y = |t: f32| y_front + (y_back - y_front) * t;
        let off = closure_scale(deck_normal, 0.022);
        let p = |t: f32, v: f32| {
            closure_add(
                wp(lerp_u(t), v, lerp_y(t)),
                off,
            )
        };
        // Raised dark bezel frame around the deck display.
        let f0v = va - 0.045;
        let f1v = vb + 0.045;
        let ft0 = (t0 - 0.035).max(0.02);
        let ft1 = (t1 + 0.035).min(0.98);
        let foff = closure_scale(deck_normal, 0.012);
        let pf = |t: f32, v: f32| closure_add(wp(lerp_u(t), v, lerp_y(t)), foff);
        closure_emit(
            out,
            seed,
            [pf(ft0, f0v), pf(ft0, f1v), pf(ft1, f1v), pf(ft1, f0v)],
            deck_normal,
            17,
            mat_rib,
            0.0, Some(ARCH_FORM_MACHINE)
        );
        let mat = closure_detail_material(seed, ordinal * 37 + 11 + slot as i32);
        closure_emit(
            out,
            seed,
            [p(t0, va), p(t0, vb), p(t1, vb), p(t1, va)],
            deck_normal,
            13,
            mat,
            0.20, Some(ARCH_FORM_SCREEN)
        );
    }
    // Tall ribbed service pylon rising to the ceiling behind the deck.
    let tower_w = (bank_len * 0.42).clamp(0.85, 1.55);
    let tv0 = v_center - 0.5 * tower_w;
    let tv1 = v_center + 0.5 * tower_w;
    let tower_top = (ceil_y - 0.02).max(floor_y + 2.4);
    let (tu_min, tu_max) = if wall_u <= tower_front { (wall_u, tower_front) } else { (tower_front, wall_u) };
    closure_box(out, seed, frame, tu_min, tu_max, tv0, tv1, floor_y, tower_top, mat_rib, 14, 0.0, Some(ARCH_FORM_RIB));
    // Angular painted collar bands break the pylon into service sections.
    for band_y in [floor_y + 1.38, (floor_y + tower_top) * 0.68] {
        if band_y + 0.08 < tower_top {
            closure_box(
                out,
                seed,
                frame,
                tu_min - 0.025,
                tu_max + 0.025,
                tv0 - 0.025,
                tv1 + 0.025,
                band_y,
                band_y + 0.11,
                mat_rib,
                17,
                0.0, Some(ARCH_FORM_MACHINE)
            );
        }
    }
    // Colored indicator bands on the pylon face.
    let face_u = tower_front + inward * 0.015;
    for row in 0..4 {
        let y = floor_y + 1.55 + row as f32 * 0.34;
        if y + 0.08 >= tower_top {
            break;
        }
        let vc = 0.5 * (tv0 + tv1);
        let half = tower_w * 0.30;
        closure_emit(
            out,
            seed,
            [
                wp(face_u, vc - half, y - 0.055),
                wp(face_u, vc + half, y - 0.055),
                wp(face_u, vc + half, y + 0.055),
                wp(face_u, vc - half, y + 0.055),
            ],
            inward_n,
            13,
            closure_detail_material(seed, ordinal * 53 + 3 + row),
            0.16, Some(ARCH_FORM_SCREEN)
        );
    }
    // Curved service tubes flanking the pylon.
    for sign in [-1.0f32, 1.0] {
        let pv = v_center + sign * (0.5 * tower_w + 0.17);
        let pu = wall_u + inward * 0.22;
        let a = closure_wp(frame, pu, pv, floor_y + 0.05);
        let b = closure_wp(frame, pu, pv, tower_top - 0.18);
        closure_tube(out, seed, a, b, 0.075, 10, mat_rib, 17, 0.0, Some(ARCH_FORM_MACHINE));
    }
}

/// Deterministic counter-keyed maximum-entropy theme sequence over an
/// observed contact graph. Walk forward from the anchor via observed
/// contact-matrix neighbours (weighted by region weight and keyed by
/// `source_digest`), and backward via reverse edges. Used by the production
/// inference closure; exposed through `biome_continuation_report` for gates.
fn biome_theme_sequence(
    seed: &ImplicateSeed,
    themes: &[SeedRoom],
    k_lo: i32,
    k_hi: i32,
) -> Vec<usize> {
    if themes.is_empty() || k_lo > 0 || k_hi < 0 || k_lo > k_hi {
        return Vec::new();
    }
    let weighted_theme = |ordinal: i32| -> usize {
        if themes.len() == 1 {
            return 0;
        }
        let total: f32 = themes.iter().map(|t| t.weight.max(1.0e-6)).sum();
        let phase = cell_hash01(seed, 0, 0, 211);
        let unit = (ordinal as f32 * 0.61803399 + phase).rem_euclid(1.0) * total;
        let mut cursor = 0.0f32;
        for (index, theme) in themes.iter().enumerate() {
            cursor += theme.weight.max(1.0e-6);
            if unit < cursor {
                return index;
            }
        }
        themes.len().saturating_sub(1)
    };
    let seq_len = (k_hi - k_lo + 1) as usize;
    let mut theme_seq = vec![0usize; seq_len];
    let seq_idx = |k: i32| (k - k_lo) as usize;
    // Region 0 is the first observed room in temporal order; start the
    // continuation at the observed level's first room and traverse the
    // contact graph in observation order.
    let start_theme = if themes.len() == 1 { 0 } else { 0 };
    theme_seq[seq_idx(0)] = start_theme;
    // Whole-level visitation: prefer the least-visited contact neighbour so
    // the continuation walks through the entire observed level motif (all
    // observed rooms / temporal states) instead of looping the dominant room.
    // Ties use the seed-keyed weighted choice; the sequence stays deterministic
    // and aperiodic for >=3 rooms.
    let mut visits = vec![0u32; themes.len()];
    visits[start_theme] += 1;
    let choose_from = |seed: &ImplicateSeed,
                       candidates: &[usize],
                       themes: &[SeedRoom],
                       visits: &[u32],
                       k: i32,
                       salt: i32|
     -> usize {
        if candidates.len() == 1 {
            return candidates[0];
        }
        let least = candidates
            .iter()
            .map(|index| visits[*index])
            .min()
            .unwrap_or(0);
        let mut pool: Vec<usize> = candidates
            .iter()
            .copied()
            .filter(|index| visits[*index] == least)
            .collect();
        pool.sort_unstable();
        if pool.len() == 1 {
            return pool[0];
        }
        // First pass: visit unvisited observed rooms in observation order
        // (region ids are first-appearance order along the source video).
        if least == 0 {
            return pool[0];
        }
        let total: f32 = pool
            .iter()
            .map(|index| themes[*index].weight.max(1.0e-6))
            .sum();
        let mut cursor = cell_hash01(seed, k, salt, 29) * total;
        let mut pick = pool[0];
        for index in pool {
            cursor -= themes[index].weight.max(1.0e-6);
            if cursor <= 0.0 {
                pick = index;
                break;
            }
        }
        pick
    };
    for k in 1..=k_hi {
        let prev = theme_seq[seq_idx(k - 1)];
        let mut candidates: Vec<usize> = (0..themes.len())
            .filter(|index| {
                *index != prev
                    && (themes[prev].neighbors.contains(&(*index as u16))
                        || themes[*index].neighbors.contains(&(prev as u16)))
            })
            .collect();
        candidates.sort_unstable();
        candidates.dedup();
        let chosen = if candidates.is_empty() {
            weighted_theme(k)
        } else {
            choose_from(seed, &candidates, themes, &visits, k, 11)
        };
        theme_seq[seq_idx(k)] = chosen;
        visits[chosen] += 1;
    }
    for k in (k_lo..0).rev() {
        let current = theme_seq[seq_idx(k + 1)];
        let mut candidates: Vec<usize> = (0..themes.len())
            .filter(|index| {
                *index != current
                    && (themes[*index].neighbors.contains(&(current as u16))
                        || themes[current].neighbors.contains(&(*index as u16)))
            })
            .collect();
        candidates.sort_unstable();
        candidates.dedup();
        let chosen = if candidates.is_empty() {
            weighted_theme(k)
        } else {
            choose_from(seed, &candidates, themes, &visits, k, 13)
        };
        theme_seq[seq_idx(k)] = chosen;
        visits[chosen] += 1;
    }
    theme_seq
}

/// Measured biome continuation over a held-out bay range: the projected
/// region sequence plus contact-graph order and repetition diagnostics.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct BiomeContinuationReport {
    pub regions: usize,
    pub k_lo: i32,
    pub k_hi: i32,
    /// Region ids per bay index `k_lo..=k_hi`.
    pub sequence: Vec<u16>,
    pub distinct_regions: usize,
    pub transitions: usize,
    pub contact_followed: usize,
    pub contact_breaks: usize,
    pub max_run: usize,
    /// Smallest exact period of the sequence, if periodic.
    pub period: Option<usize>,
    pub region_materials: Vec<[u16; 4]>,
    pub region_contacts: Vec<[u16; 4]>,
    /// Digest of the deterministic inferred bay layout (depth/width/height
    /// jitter keyed by the seed source digest and region sequence). Changes on
    /// a video swap even when a two-region contact graph forces the same room
    /// alternation.
    pub layout_digest: String,
}

/// Extract the ordered biome region themes from the seed (biome invariants
/// first, then legacy rooms). Empty when the seed has neither.
fn seed_biome_themes(seed: &ImplicateSeed) -> Vec<SeedRoom> {
    if let Some(biome) = seed.biome.as_ref().filter(|b| !b.regions.is_empty()) {
        return biome
            .regions
            .iter()
            .map(|region| SeedRoom {
                wall: region.materials[0],
                accent: region.materials[1],
                floor: region.materials[2],
                ceiling: region.materials[3],
                weight: region.weight,
                width_scale: region.extent[0],
                depth_scale: region.extent[1],
                height_scale: region.extent[2],
                opening_share: region.aperture,
                neighbors: region.contact,
            })
            .collect();
    }
    seed.rooms.clone()
}

/// Public C3/C5 diagnostic: project the seed's `SeedBiome` through the same
/// inference closure continuation for a held-out bay range `k_lo..=k_hi`.
pub fn biome_continuation_report(
    seed: &ImplicateSeed,
    k_lo: i32,
    k_hi: i32,
) -> Result<BiomeContinuationReport, String> {
    if k_lo > 0 || k_hi < 0 || k_lo > k_hi {
        return Err("biome continuation range must satisfy k_lo <= 0 <= k_hi".into());
    }
    if (k_hi as i64 - k_lo as i64) > 8192 {
        return Err("biome continuation range exceeds 8192 bays".into());
    }
    let themes = seed_biome_themes(seed);
    if themes.is_empty() {
        return Err("seed carries no biome regions or observed rooms".into());
    }
    let raw = biome_theme_sequence(seed, &themes, k_lo, k_hi);
    let sequence: Vec<u16> = raw.iter().map(|index| *index as u16).collect();
    let mut distinct = std::collections::BTreeSet::new();
    let mut transitions = 0usize;
    let mut followed = 0usize;
    let mut breaks = 0usize;
    let mut max_run = 0usize;
    let mut run = 0usize;
    for (position, &index) in raw.iter().enumerate() {
        distinct.insert(index);
        if position > 0 {
            let prev = raw[position - 1];
            if prev != index {
                transitions += 1;
                run = 1;
            } else {
                run += 1;
            }
            let prev_theme = &themes[prev];
            let linked = prev_theme.neighbors.iter().any(|neighbor| {
                *neighbor != u16::MAX
                    && (*neighbor as usize) < themes.len()
                    && *neighbor as usize == index
            }) || themes[index].neighbors.iter().any(|neighbor| {
                *neighbor != u16::MAX
                    && (*neighbor as usize) < themes.len()
                    && *neighbor as usize == prev
            });
            if linked {
                followed += 1;
            } else {
                breaks += 1;
            }
        } else {
            run = 1;
        }
        max_run = max_run.max(run);
    }
    let n = sequence.len();
    let mut period = None;
    for p in 1..=n / 2 {
        if (0..n - p).all(|i| sequence[i] == sequence[i + p]) {
            period = Some(p);
            break;
        }
    }
    let region_materials = if let Some(biome) = seed.biome.as_ref().filter(|b| !b.regions.is_empty()) {
        biome.regions.iter().map(|r| r.materials).collect()
    } else {
        themes
            .iter()
            .map(|room| [room.wall, room.accent, room.floor, room.ceiling])
            .collect()
    };
    let region_contacts = themes.iter().map(|room| room.neighbors).collect();
    let mut layout = sha2::Sha256::new();
    use sha2::Digest as _;
    let seq_idx = |k: i32| (k - k_lo) as usize;
    for k in k_lo..=k_hi {
        let theme = &themes[raw[seq_idx(k)]];
        let bay = theme.depth_scale
            * (1.0 + (cell_hash01(seed, k, 43, 19) - 0.5) * 0.14);
        let width = theme.width_scale
            * (1.0 + (cell_hash01(seed, k, 47, 23) - 0.5) * 0.10);
        let height = theme.height_scale
            * (1.0 + (cell_hash01(seed, k, 53, 29) - 0.5) * 0.10);
        for value in [bay, width, height] {
            layout.update(value.to_le_bytes());
        }
        layout.update([raw[seq_idx(k)] as u8]);
    }
    let layout_digest = format!("{:x}", layout.finalize());
    Ok(BiomeContinuationReport {
        regions: themes.len(),
        k_lo,
        k_hi,
        sequence,
        distinct_regions: distinct.len(),
        transitions,
        contact_followed: followed,
        contact_breaks: breaks,
        max_run,
        period,
        region_materials,
        region_contacts,
        layout_digest,
    })
}

/// The generated level's chamber spine: its floor starts at the certified
/// origin and runs along the seed's progression axis through the centers of
/// the portal sequence (`u_center`, `v_anchor`). Used by source-paced walk
/// showcases to traverse the whole observed/biome level when the collision
/// support only exposes a small observed pocket.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChamberSpine {
    pub origin: [f32; 3],
    pub axis_v: [f32; 3],
    pub axis_u: [f32; 3],
    pub yaw: f32,
    pub floor_y: f32,
}

/// Compute the seed's chamber spine in the same frame as the inference
/// closure. Pure and deterministic; no game/style branch.
pub fn chamber_spine(
    seed: &ImplicateSeed,
    options: UnfoldOptions,
    origin: [f32; 3],
    high: [f32; 3],
) -> Option<ChamberSpine> {
    if seed.atoms.is_empty() {
        return None;
    }
    let frame = derive_seed_frame(seed, options, origin, high);
    // Start inside the first chamber, clear of the entry partition slab:
    // v_anchor is the chamber boundary where the partition/end wall stands.
    // Half the slab thickness plus a body margin puts the observer in the
    // open chamber volume so the first frame is not inside a wall header.
    let wall_thickness = (frame.pitch * 0.065).clamp(0.34, 0.48);
    let entry_inset = wall_thickness * 0.5 + 0.35;
    let point = closure_wp(
        &frame,
        frame.u_center,
        frame.v_anchor + entry_inset,
        frame.floor_y,
    );
    let yaw = frame.axis_v[0].atan2(frame.axis_v[2]);
    Some(ChamberSpine {
        origin: point,
        axis_v: frame.axis_v,
        axis_u: frame.axis_u,
        yaw,
        floor_y: frame.floor_y,
    })
}

/// Measured portal/aperture relation carried by one contact edge.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct RegionPortalRelation {
    pub width_share: f32,
    pub height_share: f32,
    pub offset_share: f32,
    pub open_sky_share: f32,
    pub measured: bool,
}

/// One region volume of the contact-graph level plan. Every geometric value
/// is derived from the measured biome region invariants and the contact graph;
/// unobserved closure is labelled `InferredClosure`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RegionComplexNode {
    pub id: usize,
    pub k: i32,
    pub region: usize,
    pub parent: Option<usize>,
    pub parent_edge: Option<usize>,
    pub layer: i32,
    pub u0: f32,
    pub u1: f32,
    pub v0: f32,
    pub v1: f32,
    pub u_center: f32,
    pub v_mid: f32,
    pub width: f32,
    pub length: f32,
    pub height: f32,
    pub half_width: f32,
    pub floor_y: f32,
    pub ceil_y: f32,
    pub floor_level: Option<f32>,
    pub ceiling_level: Option<f32>,
    pub openness: f32,
    pub aperture: f32,
    pub ceiling_openness: f32,
    pub sky_openness: f32,
    pub portal_width: f32,
    pub portal_height: f32,
    pub portal_offset: f32,
    pub aspect: f32,
    pub extent: [f32; 3],
    pub material_form: u32,
    pub wall: u16,
    pub accent: u16,
    pub floor: u16,
    pub ceiling: u16,
    pub light: [f32; 2],
    pub features: Vec<usize>,
    pub objects: Vec<usize>,
    pub observed_luminaire: bool,
    pub has_ceiling: bool,
    pub sky: bool,
    pub measured: bool,
    pub provenance: ProvenanceRecord,
    /// Measured world-space support radiance (floor, wall, ceiling).
    #[serde(default, skip_serializing_if = "support_radiance_absent")]
    pub support_radiance: [Option<MeasuredRadiance>; 3],
    /// Measured support spatial form statistics (floor, wall, ceiling).
    #[serde(default, skip_serializing_if = "support_spatial_absent")]
    pub support_spatial: [Option<SpatialFormStats>; 3],
}

fn support_radiance_absent(value: &[Option<MeasuredRadiance>; 3]) -> bool {
    value.iter().all(Option::is_none)
}

fn support_spatial_absent(value: &[Option<SpatialFormStats>; 3]) -> bool {
    value.iter().all(Option::is_none)
}

impl RegionComplexNode {
    pub fn has_ceiling(&self) -> bool {
        self.has_ceiling
    }

    pub fn center(&self) -> [f32; 3] {
        [self.u_center, self.floor_y, self.v_mid]
    }
}

/// One contact/gateway edge of the region complex. All contact weights,
/// portal/aperture geometry, transition motors, dihedral/level deltas and
/// confidence survive into the plan; observed relations are pinned, inferred
/// relations are labelled.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RegionComplexEdge {
    pub id: usize,
    pub a: usize,
    pub b: usize,
    pub a_region: usize,
    pub b_region: usize,
    pub weight: f32,
    pub aperture: f32,
    pub transmission: f32,
    pub portal: RegionPortalRelation,
    pub dihedral: Option<f32>,
    pub level_delta: Option<f32>,
    pub motor: Option<crate::implicate::BiomeTransitionMotor>,
    pub confidence: f32,
    pub measured: bool,
    pub provenance: ProvenanceRecord,
    pub physical: bool,
    pub tree: bool,
    pub portal_kind: u8,
}

/// Pure deterministic region-complex level plan over the world/biome
/// region/contact graph. Nodes are measured region volumes; edges are contact
/// relations. Branches, loops, multi-level steps and open-sky regions arise
/// from the contact graph and region invariants, never from a hash kit.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RegionComplexPlan {
    pub schema: String,
    pub nodes: Vec<RegionComplexNode>,
    pub edges: Vec<RegionComplexEdge>,
    pub wall_thickness: f32,
    pub lamp_material: u16,
    pub root: usize,
    pub components: usize,
    pub branches: usize,
    pub loops: usize,
    pub levels: usize,
}

impl Default for RegionComplexPlan {
    fn default() -> Self {
        Self {
            schema: "rheo-region-complex-plan/1".into(),
            nodes: Vec::new(),
            edges: Vec::new(),
            wall_thickness: 0.4,
            lamp_material: 0,
            root: 0,
            components: 0,
            branches: 0,
            loops: 0,
            levels: 0,
        }
    }
}

impl RegionComplexPlan {
    pub fn empty(&self) -> bool {
        self.nodes.is_empty()
    }

    pub fn node(&self, id: usize) -> Option<&RegionComplexNode> {
        self.nodes.get(id)
    }

    pub fn edge(&self, id: usize) -> Option<&RegionComplexEdge> {
        self.edges.get(id)
    }

    pub fn incident_edges(&self, node: usize) -> impl Iterator<Item = &RegionComplexEdge> {
        self.edges.iter().filter(move |edge| edge.a == node || edge.b == node)
    }

    pub fn primary_edge(&self, node: usize) -> Option<&RegionComplexEdge> {
        let node = self.nodes.get(node)?;
        node.parent_edge.and_then(|edge| self.edges.get(edge))
    }

    pub fn child_count(&self, node: usize) -> usize {
        self.nodes.iter().filter(|child| child.parent == Some(node)).count()
    }
}

#[derive(Clone, Debug)]
struct RegionInput {
    planar_capture: bool,
    materials: [u16; 4],
    extent: [f32; 3],
    aperture: f32,
    form: u32,
    weight: f32,
    light: [f32; 2],
    openness: f32,
    ceiling_openness: f32,
    sky_openness: f32,
    portal_width: f32,
    portal_height: f32,
    portal_offset: f32,
    aspect: f32,
    confidence: f32,
    floor_level: Option<f32>,
    ceiling_level: Option<f32>,
    provenance: ProvenanceRecord,
    measured: bool,
    neighbors: Vec<usize>,
    contact_weights: [f32; 4],
    support_radiance: [Option<MeasuredRadiance>; 3],
    support_spatial: [Option<SpatialFormStats>; 3],
}

#[derive(Clone, Debug)]
struct EdgeDraft {
    a_region: usize,
    b_region: usize,
    weight: f32,
    aperture: f32,
    transmission: f32,
    portal: RegionPortalRelation,
    dihedral: Option<f32>,
    level_delta: Option<f32>,
    motor: Option<crate::implicate::BiomeTransitionMotor>,
    confidence: f32,
    measured: bool,
    provenance: ProvenanceRecord,
}

#[derive(Clone, Copy, Debug)]
struct PlacedRegion {
    u0: f32,
    u1: f32,
    v0: f32,
    v1: f32,
    parent: Option<usize>,
    parent_edge: Option<usize>,
    floor_y: f32,
    ceil_y: f32,
}

fn region_observed_provenance(origin: Origin, measured: bool) -> ProvenanceRecord {
    if measured && origin == Origin::Observed {
        ProvenanceRecord::new(Origin::Observed, ProducerRelation::ObservedEvidence, 0)
    } else if origin == Origin::Observed {
        ProvenanceRecord::new(Origin::Observed, ProducerRelation::SeedContact, 1)
    } else {
        ProvenanceRecord::inferred_closure(0)
    }
}

/// Area-weighted measured open-sky share from observed biome region details.
/// Returns None when the seed carries no measured region details (legacy
/// worlds); closing the sky is then left to the legacy fallback.
pub fn measured_open_sky_share(seed: &ImplicateSeed) -> Option<f32> {
    let biome = seed.biome.as_ref()?;
    let mut weighted = 0.0f32;
    let mut total = 0.0f32;
    let mut count = 0usize;
    for region in &biome.regions {
        let Some(detail) = region.detail.as_ref() else {
            continue;
        };
        let sky = detail.sky_openness.clamp(0.0, 1.0);
        let weight = region.weight.max(0.0);
        weighted += sky * weight;
        total += weight;
        count += 1;
    }
    if count == 0 {
        return None;
    }
    if total > 1.0e-6 {
        Some((weighted / total).clamp(0.0, 1.0))
    } else {
        let mean: f32 = biome
            .regions
            .iter()
            .filter_map(|region| region.detail.as_ref())
            .map(|detail| detail.sky_openness.clamp(0.0, 1.0))
            .sum();
        Some((mean / count as f32).clamp(0.0, 1.0))
    }
}

fn plan_region_inputs(seed: &ImplicateSeed, frame: &SeedFrame) -> Vec<RegionInput> {
    let mat_form = |material: u16| -> u32 {
        seed.materials
            .get(material as usize)
            .map(|material| material.form)
            .unwrap_or(0)
    };
    let planar_capture = flat_planar_capture(seed);
    let biome = seed.biome.as_ref().filter(|biome| !biome.regions.is_empty());
    if let Some(biome) = biome {
        let mut inputs = Vec::with_capacity(biome.regions.len());
        for (index, region) in biome.regions.iter().enumerate() {
            let detail = region.detail.as_ref();
            let openness = detail
                .map(|detail| detail.openness)
                .unwrap_or(region.aperture)
                .clamp(0.0, 1.0);
            let ceiling_openness = detail
                .map(|detail| detail.ceiling_openness)
                .unwrap_or(if frame.has_ceiling { 0.0 } else { 1.0 })
                .clamp(0.0, 1.0);
            let sky_openness = detail
                .map(|detail| detail.sky_openness)
                .unwrap_or(ceiling_openness)
                .clamp(0.0, 1.0);
            let aspect = detail
                .map(|detail| detail.aspect)
                .filter(|aspect| aspect.is_finite() && *aspect > 0.0)
                .unwrap_or(region.extent[0] / region.extent[1].max(1.0e-4));
            let provenance = detail
                .map(|detail| detail.provenance)
                .unwrap_or_else(|| region_observed_provenance(region.provenance, false));
            let mut neighbors = Vec::new();
            for neighbor in region.contact {
                if neighbor != u16::MAX
                    && (neighbor as usize) < biome.regions.len()
                    && neighbor as usize != index
                    && !neighbors.contains(&(neighbor as usize))
                {
                    neighbors.push(neighbor as usize);
                }
            }
            inputs.push(RegionInput {
                planar_capture,
                materials: region.materials,
                extent: region.extent,
                aperture: region.aperture.clamp(0.0, 1.0),
                form: region.form,
                weight: region.weight.max(0.0),
                light: [
                    region.light[0].max(0.0),
                    region.light[1].max(0.0),
                ],
                openness,
                ceiling_openness,
                sky_openness,
                portal_width: detail.map(|detail| detail.portal_width).unwrap_or(0.0),
                portal_height: detail.map(|detail| detail.portal_height).unwrap_or(0.0),
                portal_offset: detail.map(|detail| detail.portal_offset).unwrap_or(0.0),
                aspect,
                confidence: detail.map(|detail| detail.confidence).unwrap_or(0.0),
                floor_level: detail
                    .and_then(|detail| detail.floor_level)
                    .filter(|level| level.is_finite()),
                ceiling_level: detail
                    .and_then(|detail| detail.ceiling_level)
                    .filter(|level| level.is_finite()),
                provenance,
                measured: detail.is_some(),
                neighbors,
                contact_weights: detail.map(|detail| detail.contact_weights).unwrap_or([0.0; 4]),
                support_radiance: detail.map(|detail| detail.support_radiance).unwrap_or([None; 3]),
                support_spatial: detail.map(|detail| detail.support_spatial).unwrap_or([None; 3]),
            });
        }
        return inputs;
    }
    if !seed.rooms.is_empty() {
        let mut inputs = Vec::with_capacity(seed.rooms.len());
        for (index, room) in seed.rooms.iter().enumerate() {
            let mut neighbors = Vec::new();
            for neighbor in room.neighbors {
                if neighbor != u16::MAX
                    && (neighbor as usize) < seed.rooms.len()
                    && neighbor as usize != index
                    && !neighbors.contains(&(neighbor as usize))
                {
                    neighbors.push(neighbor as usize);
                }
            }
            let mut light = [0.0f32; 2];
            let mut total_weight = 0.0f32;
            let mut weighted_emission = 0.0f32;
            for feature in &seed.features {
                if feature.room as usize == index {
                    total_weight += feature.weight.max(0.0);
                    weighted_emission += feature.emission.max(0.0) * feature.weight.max(0.0);
                }
            }
            light[1] = total_weight;
            light[0] = if total_weight > 1.0e-6 {
                weighted_emission / total_weight
            } else {
                0.0
            };
            let open_fallback = if frame.has_ceiling { 0.0 } else { 1.0 };
            inputs.push(RegionInput {
                planar_capture: false,
                materials: [room.wall, room.accent, room.floor, room.ceiling],
                extent: [room.width_scale, room.depth_scale, room.height_scale],
                aperture: room.opening_share.clamp(0.0, 1.0),
                form: mat_form(room.wall),
                weight: room.weight.max(0.0),
                light,
                openness: room.opening_share.clamp(0.0, 1.0),
                ceiling_openness: open_fallback,
                sky_openness: open_fallback,
                portal_width: 0.0,
                portal_height: 0.0,
                portal_offset: 0.0,
                aspect: room.width_scale / room.depth_scale.max(1.0e-4),
                confidence: 1.0,
                floor_level: None,
                ceiling_level: None,
                provenance: ProvenanceRecord::new(Origin::Observed, ProducerRelation::SeedContact, 1),
                measured: false,
                neighbors,
                contact_weights: [0.0; 4],
                support_radiance: [None; 3],
                support_spatial: [None; 3],
            });
        }
        return inputs;
    }
    let open_fallback = if frame.has_ceiling { 0.0 } else { 1.0 };
    vec![RegionInput {
        planar_capture: false,
        materials: [frame.mat_wall_dark, frame.mat_wall_dark, frame.mat_floor, frame.mat_ceil],
        extent: [1.0, 1.0, 1.0],
        aperture: 0.12,
        form: mat_form(frame.mat_wall_dark),
        weight: 1.0,
        light: [0.0, 0.0],
        openness: 0.12,
        ceiling_openness: open_fallback,
        sky_openness: open_fallback,
        portal_width: 0.0,
        portal_height: 0.0,
        portal_offset: 0.0,
        aspect: 1.0,
        confidence: 0.0,
        floor_level: None,
        ceiling_level: None,
        provenance: ProvenanceRecord::inferred_closure(0),
        measured: false,
        neighbors: Vec::new(),
        contact_weights: [0.0; 4],
        support_radiance: [None; 3],
        support_spatial: [None; 3],
    }]
}

fn region_pair(a: usize, b: usize) -> (usize, usize) {
    if a <= b { (a, b) } else { (b, a) }
}

fn plan_edge_drafts(seed: &ImplicateSeed, inputs: &[RegionInput]) -> Vec<EdgeDraft> {
    let mut drafts: Vec<EdgeDraft> = Vec::new();
    let mut seen: BTreeMap<(usize, usize), usize> = BTreeMap::new();
    let biome = seed.biome.as_ref().filter(|biome| !biome.regions.is_empty());
    if let Some(biome) = biome {
        for contact in &biome.contacts {
            let a = contact.a as usize;
            let b = contact.b as usize;
            if a >= inputs.len() || b >= inputs.len() || a == b {
                continue;
            }
            let key = region_pair(a, b);
            if seen.contains_key(&key) {
                continue;
            }
            let detail = contact.detail.as_ref();
            let mut weight = contact.weight.max(0.0);
            if let Some(detail) = detail {
                weight = weight.max(detail.measured_weight);
            }
            let slot_a = inputs[key.0]
                .neighbors
                .iter()
                .position(|neighbor| *neighbor == key.1)
                .map(|slot| inputs[key.0].contact_weights[slot])
                .unwrap_or(0.0);
            let slot_b = inputs[key.1]
                .neighbors
                .iter()
                .position(|neighbor| *neighbor == key.0)
                .map(|slot| inputs[key.1].contact_weights[slot])
                .unwrap_or(0.0);
            weight = weight.max(slot_a).max(slot_b);
            let region_portal_measured = inputs[key.0].measured || inputs[key.1].measured;
            let portal = if let Some(detail) = detail {
                let mut width_share = detail.portal_width.max(0.0);
                let mut height_share = detail.portal_height.max(0.0);
                let mut offset_share = detail.portal_offset;
                let open_sky_share = detail.open_sky_share.clamp(0.0, 1.0);
                if width_share <= 0.0 && height_share <= 0.0 && region_portal_measured {
                    width_share =
                        0.5 * (inputs[key.0].portal_width + inputs[key.1].portal_width);
                    height_share =
                        0.5 * (inputs[key.0].portal_height + inputs[key.1].portal_height);
                    offset_share =
                        0.5 * (inputs[key.0].portal_offset + inputs[key.1].portal_offset);
                }
                RegionPortalRelation {
                    width_share,
                    height_share,
                    offset_share,
                    open_sky_share,
                    measured: width_share > 0.0
                        || height_share > 0.0
                        || open_sky_share > 0.0,
                }
            } else if region_portal_measured {
                RegionPortalRelation {
                    width_share: 0.5
                        * (inputs[key.0].portal_width + inputs[key.1].portal_width),
                    height_share: 0.5
                        * (inputs[key.0].portal_height + inputs[key.1].portal_height),
                    offset_share: 0.5
                        * (inputs[key.0].portal_offset + inputs[key.1].portal_offset),
                    open_sky_share: 0.0,
                    measured: true,
                }
            } else {
                RegionPortalRelation::default()
            };
            let provenance = detail
                .map(|detail| detail.provenance)
                .unwrap_or_else(|| {
                    region_observed_provenance(contact.provenance, false)
                });
            let confidence = detail
                .map(|detail| detail.confidence)
                .unwrap_or_else(|| {
                    if region_portal_measured {
                        0.5 * (inputs[key.0].confidence + inputs[key.1].confidence)
                    } else {
                        0.0
                    }
                });
            let index = drafts.len();
            seen.insert(key, index);
            drafts.push(EdgeDraft {
                a_region: key.0,
                b_region: key.1,
                weight: weight.clamp(0.0, 1.0),
                aperture: contact.aperture.clamp(0.0, 1.0),
                transmission: contact.transmission.clamp(0.0, 1.0),
                portal,
                dihedral: detail.and_then(|detail| detail.dihedral),
                level_delta: detail.and_then(|detail| detail.level_delta),
                motor: detail.and_then(|detail| detail.motor),
                confidence: confidence.clamp(0.0, 1.0),
                measured: detail.is_some(),
                provenance,
            });
        }
    }
    for (index, input) in inputs.iter().enumerate() {
        for (slot, neighbor) in input.neighbors.iter().enumerate() {
            let other = *neighbor;
            if other >= inputs.len() || other == index {
                continue;
            }
            let key = region_pair(index, other);
            if seen.contains_key(&key) {
                continue;
            }
            let aperture = 0.5 * (inputs[key.0].aperture + inputs[key.1].aperture);
            let weight = inputs[key.0]
                .weight
                .min(inputs[key.1].weight)
                .max(input.contact_weights.get(slot).copied().unwrap_or(0.0));
            let portal_measured = inputs[key.0].measured || inputs[key.1].measured;
            let portal = if portal_measured {
                RegionPortalRelation {
                    width_share: 0.5
                        * (inputs[key.0].portal_width + inputs[key.1].portal_width),
                    height_share: 0.5
                        * (inputs[key.0].portal_height + inputs[key.1].portal_height),
                    offset_share: 0.5
                        * (inputs[key.0].portal_offset + inputs[key.1].portal_offset),
                    open_sky_share: 0.0,
                    measured: true,
                }
            } else {
                RegionPortalRelation::default()
            };
            let provenance = inputs[key.0]
                .provenance
                .origin
                .join(inputs[key.1].provenance.origin);
            let provenance = if provenance == Origin::Observed {
                ProvenanceRecord::new(Origin::Observed, ProducerRelation::SeedContact, 1)
            } else {
                ProvenanceRecord::inferred_closure(0)
            };
            let index = drafts.len();
            seen.insert(key, index);
            drafts.push(EdgeDraft {
                a_region: key.0,
                b_region: key.1,
                weight: weight.clamp(0.0, 1.0),
                aperture: aperture.clamp(0.0, 1.0),
                transmission: (1.0 - aperture).clamp(0.0, 1.0),
                portal,
                dihedral: None,
                level_delta: None,
                motor: None,
                confidence: if portal_measured {
                    0.5 * (inputs[key.0].confidence + inputs[key.1].confidence)
                } else {
                    0.0
                },
                measured: false,
                provenance,
            });
        }
    }
    drafts
}

fn plan_adjacency(inputs: &[RegionInput], drafts: &[EdgeDraft]) -> Vec<Vec<(usize, usize)>> {
    let mut adjacency = vec![Vec::new(); inputs.len()];
    for (index, draft) in drafts.iter().enumerate() {
        adjacency[draft.a_region].push((draft.b_region, index));
        adjacency[draft.b_region].push((draft.a_region, index));
    }
    for neighbors in &mut adjacency {
        neighbors.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| a.0.cmp(&b.0)));
    }
    adjacency
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WallDir {
    NegU,
    PosU,
    NegV,
    PosV,
}

impl WallDir {
    const ALL: [WallDir; 4] = [WallDir::PosV, WallDir::PosU, WallDir::NegU, WallDir::NegV];

    fn axis(self) -> u8 {
        match self {
            Self::NegU | Self::PosU => 0,
            Self::NegV | Self::PosV => 1,
        }
    }
}

fn side_preference(draft: &EdgeDraft, frame: &SeedFrame) -> [WallDir; 4] {
    let mut order = WallDir::ALL;
    let preferred = if let Some(motor) = draft.motor {
        let tu = motor.translation[0] * frame.axis_u[0]
            + motor.translation[2] * frame.axis_u[2];
        let tv = motor.translation[0] * frame.axis_v[0]
            + motor.translation[2] * frame.axis_v[2];
        if tu.abs() >= tv.abs() && tu.abs() > 1.0e-4 {
            Some(if tu >= 0.0 { WallDir::PosU } else { WallDir::NegU })
        } else if tv.abs() > 1.0e-4 {
            Some(if tv >= 0.0 { WallDir::PosV } else { WallDir::NegV })
        } else {
            None
        }
    } else if let Some(dihedral) = draft.dihedral {
        let (su, sv) = (dihedral.cos(), dihedral.sin());
        if su.abs() >= sv.abs() {
            Some(if su >= 0.0 { WallDir::PosU } else { WallDir::NegU })
        } else {
            Some(if sv >= 0.0 { WallDir::PosV } else { WallDir::NegV })
        }
    } else {
        None
    };
    if let Some(first) = preferred {
        let mut rest: Vec<WallDir> = WallDir::ALL
            .into_iter()
            .filter(|dir| *dir != first)
            .collect();
        let mut out = [first; 4];
        for (slot, dir) in rest.drain(..).enumerate() {
            out[slot + 1] = dir;
        }
        order = out;
    }
    order
}

const PLAN_MIN_PORTAL_OVERLAP: f32 = 1.45;

/// Flat planar captures (no metric depth planes, measured ceiling openness
/// high) carry an ungauged horizontal atom cloud; masonry wall-form chambers
/// use a wall-height-relative footprint so floor/ceiling bands and walls keep
/// source chamber proportions. Door/panel rooms keep measured tight extents.
pub const PLANAR_MASONRY_FOOTPRINT_SCALE: f32 = 4.5;

/// True when every measured biome region lies in the flat horizontal support
/// plane (no metric-depth plane family), i.e. the capture has no 3-D footprint
/// gauge of its own. Metric captures keep their measured depth footprint even
/// when an individual planar-ish room matches the masonry openness bounds.
fn flat_planar_capture(seed: &ImplicateSeed) -> bool {
    let Some(biome) = seed.biome.as_ref() else {
        return false;
    };
    let mut total = 0.0f32;
    let mut planar = 0.0f32;
    for region in &biome.regions {
        let weight = region.weight.max(0.0);
        total += weight;
        if let Some(detail) = region.detail.as_ref()
            && detail.plane_family[2].abs() > 0.95
        {
            planar += weight;
        }
    }
    total > 0.0 && (planar - total).abs() <= total * 1.0e-4
}

fn planar_masonry_capture(seed: &ImplicateSeed) -> bool {
    if !flat_planar_capture(seed) {
        return false;
    }
    let Some(biome) = seed.biome.as_ref() else {
        return false;
    };
    let mut total = 0.0f32;
    let mut matched = 0.0f32;
    for region in &biome.regions {
        let Some(detail) = region.detail.as_ref() else {
            continue;
        };
        let weight = region.weight.max(0.0);
        total += weight;
        if region.form == 0 && detail.ceiling_openness > 0.85 && detail.openness > 0.75 {
            matched += weight;
        }
    }
    total > 0.0 && matched > 0.5 * total
}

/// World-level route pacing gauge matching the planar masonry footprint scale:
/// flat planar masonry worlds scale their source-paced walk by the same gauge
/// so the same salience route is traversed in the source clip duration.
pub fn planar_flat_footprint_scale(seed: &ImplicateSeed) -> f32 {
    if planar_masonry_capture(seed) {
        PLANAR_MASONRY_FOOTPRINT_SCALE
    } else {
        1.0
    }
}

fn extent_t(scale: f32) -> f32 {
    if !scale.is_finite() {
        return 0.5;
    }
    ((scale.clamp(0.82, 1.18) - 0.82) / 0.36).clamp(0.0, 1.0)
}

fn region_dims(input: &RegionInput, frame: &SeedFrame) -> (f32, f32, f32) {
    let width_scale = extent_t(input.extent[0]);
    let depth_scale = extent_t(input.extent[1]);
    let height_scale = extent_t(input.extent[2]);
    let half_width = (frame.half_w * (0.32 + 0.48 * width_scale)).clamp(1.25, 5.8);
    let width = half_width * 2.0;
    let length = (frame.pitch * 1.15 * (0.55 + 0.95 * depth_scale)).clamp(2.8, 12.0);
    let base_h = (frame.ceil_y - frame.floor_y).clamp(3.0, 3.8);
    let height = (base_h * (0.80 + 0.55 * height_scale)).clamp(3.0, 6.0);
    // Measured footprint aspect projects the frame-derived axes while
    // preserving footprint area: square aspect keeps the prior square
    // footprint, elongated metric rooms keep their corridor proportion.
    let aspect = if input.aspect.is_finite() && input.aspect > 0.0 {
        input.aspect.clamp(0.5, 2.5)
    } else {
        1.0
    };
    let area = width * length;
    let plan_w = (area * aspect).sqrt().clamp(2.5, 11.6);
    let plan_l = (area / plan_w).clamp(2.8, 12.0);
    let plan_w = (area / plan_l).clamp(2.5, 11.6);
    let flat_planar_scale = if input.planar_capture
        && input.form == 0
        && input.ceiling_openness > 0.85
        && input.openness > 0.75
    {
        PLANAR_MASONRY_FOOTPRINT_SCALE
    } else {
        1.0
    };
    (
        plan_w * flat_planar_scale,
        plan_l * flat_planar_scale,
        height,
    )
}

/// Mean-preserving height-spread calibration to measured region heights: keeps
/// width/length/framing and mean height unchanged while matching measured
/// height coefficient of variation (seed-control-safe extent refinement).
fn plan_region_dims(inputs: &[RegionInput], frame: &SeedFrame) -> Vec<(f32, f32, f32)> {
    let mut dims: Vec<(f32, f32, f32)> = inputs
        .iter()
        .map(|input| region_dims(input, frame))
        .collect();
    let n = dims.len().max(1) as f32;
    let mean_h0 = dims.iter().map(|d| d.2).sum::<f32>() / n;
    let cv_h0 = (dims.iter().map(|d| (d.2 - mean_h0).powi(2)).sum::<f32>() / n).sqrt()
        / mean_h0.max(1.0e-4);
    let h_m: Vec<f32> = inputs
        .iter()
        .map(|input| input.extent[2].max(1.0e-4))
        .collect();
    let mean_hm = h_m.iter().sum::<f32>() / n;
    let cv_hm =
        (h_m.iter().map(|h| (h - mean_hm).powi(2)).sum::<f32>() / n).sqrt() / mean_hm.max(1.0e-4);
    let k = if cv_h0 > 1.0e-4 && cv_hm > 1.0e-4 {
        (cv_hm / cv_h0).clamp(0.70, 1.30)
    } else {
        1.0
    };
    for dim in &mut dims {
        dim.2 = (mean_h0 + k * (dim.2 - mean_h0)).clamp(3.0, 6.0);
    }
    dims
}

fn rect_overlaps(
    a: (f32, f32, f32, f32),
    b: (f32, f32, f32, f32),
    eps: f32,
) -> bool {
    a.1.min(b.1) - a.0.max(b.0) > eps && a.3.min(b.3) - a.2.max(b.2) > eps
}

fn candidate_offsets(
    parent_start: f32,
    parent_end: f32,
    child_span: f32,
    placed_rects: &[(f32, f32, f32, f32)],
    along_u: bool,
) -> Vec<f32> {
    let min_overlap = PLAN_MIN_PORTAL_OVERLAP;
    let lo = parent_start - child_span + min_overlap;
    let hi = parent_end - min_overlap;
    if lo > hi + 1.0e-4 {
        return Vec::new();
    }
    let center = 0.5 * (parent_start + parent_end) - 0.5 * child_span;
    let mut raw = vec![
        center,
        parent_start,
        parent_end - child_span,
        lo,
        hi,
        0.5 * (lo + hi),
    ];
    for step in 1..8 {
        let t = step as f32 / 8.0;
        raw.push(lo + (hi - lo) * t);
    }
    for rect in placed_rects {
        let (start, end) = if along_u {
            (rect.0, rect.1)
        } else {
            (rect.2, rect.3)
        };
        raw.push(start);
        raw.push(end - child_span);
        raw.push(end);
        raw.push(start - child_span);
    }
    let mut offsets = Vec::new();
    for raw in raw {
        let offset = if lo <= hi {
            raw.clamp(lo, hi)
        } else {
            0.5 * (lo + hi)
        };
        if offsets
            .iter()
            .all(|existing: &f32| (existing - offset).abs() > 1.0e-3)
        {
            offsets.push(offset);
        }
    }
    offsets
}

fn try_place_child(
    parent: PlacedRegion,
    child_width: f32,
    child_length: f32,
    side: WallDir,
    placed: &[Option<PlacedRegion>],
    placed_rects: &[(f32, f32, f32, f32)],
) -> Option<PlacedRegion> {
    let eps = 1.0e-3;
    let mut candidates: Vec<(f32, f32, f32, f32)> = Vec::new();
    match side {
        WallDir::PosV => {
            let v0 = parent.v1;
            let v1 = v0 + child_length;
            for u0 in candidate_offsets(parent.u0, parent.u1, child_width, placed_rects, true) {
                candidates.push((u0, u0 + child_width, v0, v1));
            }
        }
        WallDir::NegV => {
            let v1 = parent.v0;
            let v0 = v1 - child_length;
            for u0 in candidate_offsets(parent.u0, parent.u1, child_width, placed_rects, true) {
                candidates.push((u0, u0 + child_width, v0, v1));
            }
        }
        WallDir::PosU => {
            let u0 = parent.u1;
            let u1 = u0 + child_width;
            for v0 in candidate_offsets(parent.v0, parent.v1, child_length, placed_rects, false) {
                candidates.push((u0, u1, v0, v0 + child_length));
            }
        }
        WallDir::NegU => {
            let u1 = parent.u0;
            let u0 = u1 - child_width;
            for v0 in candidate_offsets(parent.v0, parent.v1, child_length, placed_rects, false) {
                candidates.push((u0, u1, v0, v0 + child_length));
            }
        }
    }
    for (u0, u1, v0, v1) in candidates {
        let overlap = match side {
            WallDir::PosV | WallDir::NegV => {
                parent.u1.min(u1) - parent.u0.max(u0)
            }
            WallDir::PosU | WallDir::NegU => {
                parent.v1.min(v1) - parent.v0.max(v0)
            }
        };
        if overlap < PLAN_MIN_PORTAL_OVERLAP - 1.0e-3 {
            continue;
        }
        if placed_rects
            .iter()
            .any(|rect| rect_overlaps((u0, u1, v0, v1), *rect, eps))
        {
            continue;
        }
        let _ = placed;
        return Some(PlacedRegion {
            u0,
            u1,
            v0,
            v1,
            parent: None,
            parent_edge: None,
            floor_y: 0.0,
            ceil_y: 0.0,
        });
    }
    None
}

fn resolve_floor(
    input: &RegionInput,
    parent_floor: Option<f32>,
    draft: Option<&EdgeDraft>,
    frame: &SeedFrame,
) -> f32 {
    if let Some(level) = input.floor_level {
        level
    } else if let (Some(parent), Some(draft)) = (parent_floor, draft) {
        if let Some(delta) = draft.level_delta.filter(|delta| delta.is_finite()) {
            parent + delta
        } else {
            parent
        }
    } else {
        frame.floor_y
    }
}

/// Build the pure region-complex plan for a derived seed frame. Deterministic:
/// region order, contact order, layout and floor assignment are functions of
/// the biome contact graph and measured region invariants only.
/// World-space spatial bounds of each observed region plan node. Used by the
/// HM5 gated core pre-space radiance path to locate a hit point's region on
/// the same chart quadrature geometry the carrier renders.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RegionSpatialBound {
    pub region: u16,
    pub min: [f32; 3],
    pub max: [f32; 3],
}

pub fn region_spatial_bounds(
    seed: &ImplicateSeed,
    options: UnfoldOptions,
    origin: [f32; 3],
    high: [f32; 3],
) -> Vec<RegionSpatialBound> {
    if seed.atoms.is_empty() {
        return Vec::new();
    }
    let frame = derive_seed_frame(seed, options, origin, high);
    let Some(plan) = region_complex_plan_for_frame(seed, &frame) else {
        return Vec::new();
    };
    let mut out = Vec::with_capacity(plan.nodes.len());
    for node in &plan.nodes {
        if node.region > u16::MAX as usize {
            continue;
        }
        let a = closure_wp(&frame, node.u0, node.v0, node.floor_y);
        let b = closure_wp(&frame, node.u1, node.v1, node.ceil_y);
        out.push(RegionSpatialBound {
            region: node.region as u16,
            min: [a[0].min(b[0]), a[1].min(b[1]), a[2].min(b[2])],
            max: [a[0].max(b[0]), a[1].max(b[1]), a[2].max(b[2])],
        });
    }
    out
}

pub fn region_complex_plan_for_frame(
    seed: &ImplicateSeed,
    frame: &SeedFrame,
) -> Option<RegionComplexPlan> {
    if seed.atoms.is_empty() {
        return None;
    }
    let inputs = plan_region_inputs(seed, frame);
    if inputs.is_empty() {
        return None;
    }
    let drafts = plan_edge_drafts(seed, &inputs);
    let adjacency = plan_adjacency(&inputs, &drafts);
    let dims: Vec<(f32, f32, f32)> = plan_region_dims(&inputs, frame);
    let wall_thickness = (frame.pitch * 0.065).clamp(0.34, 0.48);
    let mut placed: Vec<Option<PlacedRegion>> = vec![None; inputs.len()];
    let n = inputs.len();

    // Root region is the first observed region (source contact order) and is
    // anchored at the certified progression anchor.
    let (root_width, root_length, _) = dims[0];
    let root_rect = PlacedRegion {
        u0: frame.u_center - 0.5 * root_width,
        u1: frame.u_center + 0.5 * root_width,
        v0: frame.v_anchor,
        v1: frame.v_anchor + root_length,
        parent: None,
        parent_edge: None,
        floor_y: resolve_floor(&inputs[0], None, None, frame),
        ceil_y: 0.0,
    };
    placed[0] = Some(root_rect);
    let mut placed_count = 1usize;
    let mut components = 1usize;
    let mut max_iterations = n * n + 8;
    while placed_count < n && max_iterations > 0 {
        max_iterations -= 1;
        let placed_rects: Vec<(f32, f32, f32, f32)> = placed
            .iter()
            .flatten()
            .map(|region| (region.u0, region.u1, region.v0, region.v1))
            .collect();
        let mut candidates: Vec<(usize, usize, usize)> = Vec::new();
        for (edge_index, draft) in drafts.iter().enumerate() {
            let a_placed = placed[draft.a_region].is_some();
            let b_placed = placed[draft.b_region].is_some();
            if a_placed && !b_placed {
                candidates.push((draft.a_region, draft.b_region, edge_index));
            } else if b_placed && !a_placed {
                candidates.push((draft.b_region, draft.a_region, edge_index));
            }
        }
        let neighbor_rank = |parent: usize, child: usize| -> usize {
            inputs[parent]
                .neighbors
                .iter()
                .position(|neighbor| *neighbor == child)
                .unwrap_or(usize::MAX)
        };
        candidates.sort_by(|lhs, rhs| {
            let placed_neighbors = |region: usize| -> usize {
                adjacency[region]
                    .iter()
                    .filter(|(neighbor, _)| placed[*neighbor].is_some())
                    .count()
            };
            placed_neighbors(rhs.1)
                .cmp(&placed_neighbors(lhs.1))
                .then_with(|| neighbor_rank(lhs.0, lhs.1).cmp(&neighbor_rank(rhs.0, rhs.1)))
                .then_with(|| lhs.2.cmp(&rhs.2))
                .then_with(|| lhs.0.cmp(&rhs.0))
                .then_with(|| lhs.1.cmp(&rhs.1))
        });
        let mut placed_any = false;
        for (parent_region, child_region, edge_index) in candidates {
            let Some(parent) = placed[parent_region] else {
                continue;
            };
            let (child_width, child_length, _) = dims[child_region];
            for side in side_preference(&drafts[edge_index], frame) {
                if let Some(mut child) = try_place_child(
                    parent,
                    child_width,
                    child_length,
                    side,
                    &placed,
                    &placed_rects,
                ) {
                    child.parent = Some(parent_region);
                    child.parent_edge = Some(edge_index);
                    child.floor_y = resolve_floor(
                        &inputs[child_region],
                        Some(parent.floor_y),
                        Some(&drafts[edge_index]),
                        frame,
                    );
                    placed[child_region] = Some(child);
                    placed_count += 1;
                    placed_any = true;
                    break;
                }
            }
            if placed_any {
                break;
            }
        }
        if placed_any {
            continue;
        }
        // Disconnected graph component: place the next region at a
        // deterministic free slot to the side of the existing cluster.
        let Some(region) = (0..n).find(|region| placed[*region].is_none()) else {
            break;
        };
        let (width, length, _) = dims[region];
        let max_u = placed_rects
            .iter()
            .map(|rect| rect.1)
            .fold(f32::NEG_INFINITY, f32::max);
        let min_v = placed_rects
            .iter()
            .map(|rect| rect.2)
            .fold(f32::INFINITY, f32::min);
        let mut v0 = min_v;
        let mut rect = (max_u + 4.0, max_u + 4.0 + width, v0, v0 + length);
        let mut guard = 0;
        while placed_rects
            .iter()
            .any(|existing| rect_overlaps(rect, *existing, 1.0e-3))
            && guard < n * 4
        {
            v0 += length + 2.0;
            rect = (max_u + 4.0, max_u + 4.0 + width, v0, v0 + length);
            guard += 1;
        }
        placed[region] = Some(PlacedRegion {
            u0: rect.0,
            u1: rect.1,
            v0: rect.2,
            v1: rect.3,
            parent: None,
            parent_edge: None,
            floor_y: resolve_floor(&inputs[region], None, None, frame),
            ceil_y: 0.0,
        });
        placed_count += 1;
        components += 1;
    }
    if placed_count == 0 {
        return None;
    }

    // Resolve elevations and heights after every floor is pinned.
    for region in 0..n {
        let Some(base) = placed[region] else {
            continue;
        };
        let (_, _, inferred_height) = dims[region];
        let measured_ceiling = inputs[region]
            .ceiling_level
            .filter(|ceiling| *ceiling > base.floor_y + 1.2);
        let ceil_y = measured_ceiling.unwrap_or(base.floor_y + inferred_height);
        placed[region] = Some(PlacedRegion {
            ceil_y,
            ..base
        });
    }

    // Spanning-tree order: depth-first preorder over the observed contact
    // graph. Node ids follow this order; the route path walks the same tree.
    let mut children: Vec<Vec<(usize, usize)>> = vec![Vec::new(); n];
    let mut roots: Vec<usize> = Vec::new();
    for (region, placed_region) in placed.iter().enumerate() {
        if let Some(placed_region) = placed_region {
            if let (Some(parent), Some(edge)) = (placed_region.parent, placed_region.parent_edge) {
                children[parent].push((edge, region));
            } else {
                roots.push(region);
            }
        }
    }
    for list in &mut children {
        // Follow the strongest observed contact relation first (C_ij weight),
        // tie-broken deterministically by edge index and region id.
        list.sort_by(|a, b| {
            drafts[b.0]
                .weight
                .total_cmp(&drafts[a.0].weight)
                .then_with(|| a.0.cmp(&b.0))
                .then_with(|| a.1.cmp(&b.1))
        });
    }
    roots.sort_by_key(|region| if *region == 0 { (0usize, 0usize) } else { (1usize, *region) });
    let mut preorder: Vec<usize> = Vec::with_capacity(n);
    fn visit(
        region: usize,
        children: &[Vec<(usize, usize)>],
        visited: &mut [bool],
        preorder: &mut Vec<usize>,
    ) {
        if visited[region] {
            return;
        }
        visited[region] = true;
        preorder.push(region);
        for &(edge, child) in &children[region] {
            let _ = edge;
            visit(child, children, visited, preorder);
        }
    }
    let mut visited = vec![false; n];
    for root in &roots {
        visit(*root, &children, &mut visited, &mut preorder);
    }
    for region in 0..n {
        if placed[region].is_some() && !visited[region] {
            visit(region, &children, &mut visited, &mut preorder);
        }
    }
    let mut region_to_node = vec![usize::MAX; n];
    for (node_id, region) in preorder.iter().enumerate() {
        region_to_node[*region] = node_id;
    }

    // Feature/object ownership by biome region.
    let mut features_by_region: Vec<Vec<usize>> = vec![Vec::new(); n];
    let room_offset = seed.rooms.len().saturating_sub(n);
    for (index, feature) in seed.features.iter().enumerate() {
        if let Some(region) = (feature.room as usize)
            .checked_sub(room_offset)
            .filter(|region| *region < n)
        {
            features_by_region[region].push(index);
        }
    }
    let mut objects_by_region: Vec<Vec<usize>> = vec![Vec::new(); n];
    if let Some(biome) = seed.biome.as_ref().filter(|biome| !biome.regions.is_empty()) {
        for (index, object) in biome.objects.iter().enumerate() {
            let region = object.region as usize;
            if region < n {
                objects_by_region[region].push(index);
            }
        }
    }

    // Floor strata: distinct placed floor levels become ordered layers.
    let mut floor_keys: Vec<i32> = (0..n)
        .filter_map(|region| placed[region].map(|placed| (placed.floor_y * 20.0).round() as i32))
        .collect();
    floor_keys.sort_unstable();
    floor_keys.dedup();
    let levels = floor_keys.len().max(1);

    let lamp_material = seed
        .materials
        .iter()
        .enumerate()
        .max_by(|(a, ma), (b, mb)| {
            ma.weight
                .total_cmp(&mb.weight)
                .then_with(|| b.cmp(a))
        })
        .map(|(index, _)| index as u16)
        .unwrap_or(frame.mat_wall_dark);

    let mut nodes = Vec::with_capacity(n);
    for (node_id, region) in preorder.iter().enumerate() {
        let Some(placed_region) = placed[*region] else {
            continue;
        };
        let input = &inputs[*region];
        let (width, length, _) = dims[*region];
        let layer = floor_keys
            .iter()
            .position(|key| *key == (placed_region.floor_y * 20.0).round() as i32)
            .unwrap_or(0) as i32;
        // Only measured unbounded overhead depth (sky_openness) or a truly
        // open frame can remove an observed roof; the screen top-band
        // ceiling_openness heuristic never overrides observed ceiling evidence.
        let sky = input.sky_openness >= 0.5 || !frame.has_ceiling;
        let has_ceiling = frame.has_ceiling && !sky;
        let features = features_by_region[*region].clone();
        let observed_luminaire = features
            .iter()
            .any(|index| feature_is_luminaire(&seed.features[*index]));
        let parent_node = placed_region
            .parent
            .map(|parent| region_to_node[parent])
            .filter(|parent| *parent != usize::MAX);
        let parent_edge = placed_region.parent_edge;
        nodes.push(RegionComplexNode {
            id: node_id,
            k: node_id as i32,
            region: *region,
            parent: parent_node,
            parent_edge,
            layer,
            u0: placed_region.u0,
            u1: placed_region.u1,
            v0: placed_region.v0,
            v1: placed_region.v1,
            u_center: 0.5 * (placed_region.u0 + placed_region.u1),
            v_mid: 0.5 * (placed_region.v0 + placed_region.v1),
            width,
            length,
            height: (placed_region.ceil_y - placed_region.floor_y).max(1.0),
            half_width: 0.5 * width,
            floor_y: placed_region.floor_y,
            ceil_y: placed_region.ceil_y,
            floor_level: input.floor_level,
            ceiling_level: input.ceiling_level,
            openness: input.openness,
            aperture: input.aperture,
            ceiling_openness: input.ceiling_openness,
            sky_openness: input.sky_openness,
            portal_width: input.portal_width,
            portal_height: input.portal_height,
            portal_offset: input.portal_offset,
            aspect: input.aspect,
            extent: input.extent,
            material_form: input.form,
            wall: input.materials[0],
            accent: input.materials[1],
            floor: input.materials[2],
            ceiling: input.materials[3],
            light: input.light,
            features,
            objects: objects_by_region[*region].clone(),
            observed_luminaire,
            has_ceiling,
            sky,
            measured: input.measured,
            provenance: input.provenance,
            support_radiance: input.support_radiance,
            support_spatial: input.support_spatial,
        });
    }
    let mut edges = Vec::with_capacity(drafts.len());
    for (edge_id, draft) in drafts.iter().enumerate() {
        let a = region_to_node[draft.a_region];
        let b = region_to_node[draft.b_region];
        if a == usize::MAX || b == usize::MAX {
            continue;
        }
        let mut edge = RegionComplexEdge {
            id: edge_id,
            a,
            b,
            a_region: draft.a_region,
            b_region: draft.b_region,
            weight: draft.weight,
            aperture: draft.aperture,
            transmission: draft.transmission,
            portal: draft.portal,
            dihedral: draft.dihedral,
            level_delta: draft.level_delta,
            motor: draft.motor,
            confidence: draft.confidence,
            measured: draft.measured,
            provenance: draft.provenance,
            physical: false,
            tree: false,
            portal_kind: 0,
        };
        edge.tree = nodes
            .get(a)
            .is_some_and(|node| node.parent_edge == Some(edge_id))
            || nodes
                .get(b)
                .is_some_and(|node| node.parent_edge == Some(edge_id));
        if let (Some(node_a), Some(node_b)) = (nodes.get(a), nodes.get(b)) {
            edge.physical = shared_boundary(node_a, node_b)
                .is_some_and(|(_, _, s0, s1)| s1 - s0 >= PLAN_MIN_PORTAL_OVERLAP - 0.05);
        }
        edge.portal_kind = edge_portal_kind(&edge);
        edges.push(edge);
    }
    let node_count = nodes.len();
    let edge_count = edges.len();
    let branches = (0..node_count)
        .filter(|node| {
            nodes
                .iter()
                .filter(|child| child.parent == Some(*node))
                .count()
                >= 2
        })
        .count();
    let loops = (edge_count + components).saturating_sub(node_count);
    Some(RegionComplexPlan {
        schema: "rheo-region-complex-plan/1".into(),
        nodes,
        edges,
        wall_thickness,
        lamp_material,
        root: 0,
        components,
        branches,
        loops,
        levels,
    })
}

/// Pure region-complex plan for an architecture window.
pub fn region_complex_plan(
    seed: &ImplicateSeed,
    options: UnfoldOptions,
    origin: [f32; 3],
    high: [f32; 3],
) -> Option<RegionComplexPlan> {
    let frame = derive_seed_frame(seed, options, origin, high);
    region_complex_plan_for_frame(seed, &frame)
}

/// One aperture-to-opening-width law shared by portal relation derivation and
/// portal geometry.
fn opening_width_share(aperture: f32) -> f32 {
    (2.0 * aperture.clamp(0.0, 0.9)).sqrt().clamp(0.25, 0.68)
}

fn edge_portal_kind(edge: &RegionComplexEdge) -> u8 {
    let direct_width = edge.portal.width_share;
    let width = if direct_width > 1.0e-4 {
        direct_width
    } else {
        opening_width_share(edge.aperture)
    };
    let open = edge.aperture >= 0.65
        || edge.portal.open_sky_share >= 0.5
        || (edge.portal.measured
            && direct_width > 1.0e-4
            && edge.portal.height_share >= 0.65
            && direct_width >= 0.45);
    let wide = !open && (width >= 0.45 || edge.aperture >= 0.30);
    if open {
        1
    } else if wide {
        2
    } else {
        0
    }
}

/// Shared boundary between two region rectangles: `(axis, boundary, s0, s1)`
/// where axis 0 is a constant-U wall and axis 1 a constant-V wall.
fn shared_boundary(
    a: &RegionComplexNode,
    b: &RegionComplexNode,
) -> Option<(u8, f32, f32, f32)> {
    let eps = 0.05;
    let mut best: Option<(u8, f32, f32, f32, f32)> = None;
    let mut consider = |axis: u8, boundary: f32, s0: f32, s1: f32| {
        let overlap = s1 - s0;
        if overlap > 1.0e-3
            && best.is_none_or(|existing| overlap > existing.4)
        {
            best = Some((axis, boundary, s0, s1, overlap));
        }
    };
    if (a.u1 - b.u0).abs() <= eps {
        consider(0, 0.5 * (a.u1 + b.u0), a.v0.max(b.v0), a.v1.min(b.v1));
    }
    if (b.u1 - a.u0).abs() <= eps {
        consider(0, 0.5 * (b.u1 + a.u0), a.v0.max(b.v0), a.v1.min(b.v1));
    }
    if (a.v1 - b.v0).abs() <= eps {
        consider(1, 0.5 * (a.v1 + b.v0), a.u0.max(b.u0), a.u1.min(b.u1));
    }
    if (b.v1 - a.v0).abs() <= eps {
        consider(1, 0.5 * (b.v1 + a.v0), a.u0.max(b.u0), a.u1.min(b.u1));
    }
    best.map(|(axis, boundary, s0, s1, _)| (axis, boundary, s0, s1))
}

#[derive(Clone, Copy, Debug)]
struct PortalBuild {
    axis: u8,
    boundary: f32,
    s0: f32,
    s1: f32,
    o0: f32,
    o1: f32,
    door_half: f32,
    door_top: f32,
    shoulder: f32,
    arch_rise: f32,
    bottom_y: f32,
    kind: u8,
    opening: f32,
    is_open: bool,
    wide: bool,
    partition_top: f32,
    min_cy: f32,
    min_floor: f32,
    max_floor: f32,
    wall_thickness: f32,
}

fn portal_build(
    plan: &RegionComplexPlan,
    edge: &RegionComplexEdge,
    _frame: &SeedFrame,
) -> Option<PortalBuild> {
    let node_a = plan.nodes.get(edge.a)?;
    let node_b = plan.nodes.get(edge.b)?;
    let (axis, boundary, s0, s1) = shared_boundary(node_a, node_b)?;
    let overlap_len = s1 - s0;
    if overlap_len < 1.0 {
        return None;
    }
    let measured_width = edge.portal.measured && edge.portal.width_share > 1.0e-4;
    let legacy_frac = opening_width_share(edge.aperture);
    let frac = if measured_width {
        edge.portal.width_share.clamp(0.10, 0.95)
    } else {
        legacy_frac
    };
    let reference_dim = if axis == 1 {
        node_a.width.min(node_b.width)
    } else {
        node_a.length.min(node_b.length)
    };
    let max_half = (0.5 * overlap_len - 0.08).max(0.15);
    let min_half = 0.55f32.min(max_half);
    let door_half = (0.5 * reference_dim * frac).clamp(min_half, max_half);
    let opening = edge.aperture.clamp(0.02, 0.8);
    let kind = edge.portal_kind;
    let wide = kind == 2;
    let is_open = kind == 1;
    let min_floor = node_a.floor_y.min(node_b.floor_y);
    let max_floor = node_a.floor_y.max(node_b.floor_y);
    let min_cy = node_a.ceil_y.min(node_b.ceil_y);
    let partition_top = node_a.ceil_y.max(node_b.ceil_y);
    let avail_h = (min_cy - max_floor).max(0.5);
    let door_top = if is_open {
        min_cy
    } else {
        let clearance = 2.35f32.min((avail_h - 0.08).max(0.5));
        let measured_height = edge.portal.measured && edge.portal.height_share > 1.0e-4;
        let raw = max_floor
            + if measured_height {
                avail_h * edge.portal.height_share.clamp(0.15, 0.98)
            } else {
                avail_h * (1.0 - opening - 0.16).clamp(0.55, 0.82)
            };
        raw.max(max_floor + clearance)
            .min((min_cy - 0.02).max(max_floor + 0.4))
    };
    // One portal law for every seed: post-and-lintel openings with measured
    // width/offset/headroom; no material-form arch branch.
    let arch_rise = 0.0f32;
    let shoulder = door_top;
    let free = (overlap_len - 2.0 * door_half).max(0.0);
    let desired = 0.5 * (s0 + s1) + edge.portal.offset_share.clamp(-1.0, 1.0) * 0.5 * free;
    let lower = s0 + door_half;
    let upper = s1 - door_half;
    let mid = if lower <= upper {
        desired.clamp(lower, upper)
    } else {
        0.5 * (s0 + s1)
    };
    let o0 = mid - door_half;
    let o1 = mid + door_half;
    Some(PortalBuild {
        axis,
        boundary,
        s0,
        s1,
        o0,
        o1,
        door_half,
        door_top,
        shoulder,
        arch_rise,
        bottom_y: max_floor,
        kind,
        opening,
        is_open,
        wide,
        partition_top,
        min_cy,
        min_floor,
        max_floor,
        wall_thickness: plan.wall_thickness,
    })
}

fn plan_portal_builds(
    plan: &RegionComplexPlan,
    frame: &SeedFrame,
) -> Vec<Option<PortalBuild>> {
    plan.edges
        .iter()
        .map(|edge| {
            if edge.physical || edge.tree {
                portal_build(plan, edge, frame)
            } else {
                None
            }
        })
        .collect()
}

/// Portal relation of one chamber (compatibility projection of the plan's
/// primary ingress edge). Width/offset/headroom/arch form derive from the
/// measured transition relation, never from `k`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChamberPortalSpec {
    pub kind: u8,
    pub opening: f32,
    pub half_width: f32,
    pub door_top: f32,
    pub arch_rise: f32,
    pub shoulder: f32,
    pub is_open: bool,
    pub wide_arch: bool,
    pub u_lo: f32,
    pub u_hi: f32,
    pub partition_top: f32,
    pub min_cy: f32,
    pub v_wall: f32,
    pub wall_thickness: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChamberAnnexSpec {
    pub side: f32,
    pub v0: f32,
    pub v1: f32,
    pub open_top: f32,
    pub annex_ceil: f32,
    pub wall_u: f32,
    pub outer_u: f32,
    pub far_u: f32,
}

/// Compatibility view of one plan node. Emitted geometry, reports and routes
/// read [`RegionComplexPlan`] directly; this projection exists for callers of
/// the older diagnostic API.
#[derive(Clone, Debug, PartialEq)]
pub struct ChamberSpec {
    pub k: i32,
    pub region: usize,
    pub predecessor: Option<usize>,
    pub transition_weight: f32,
    pub width: f32,
    pub length: f32,
    pub height: f32,
    pub half_width: f32,
    pub f0: f32,
    pub f1: f32,
    pub v0: f32,
    pub v1: f32,
    pub u_lo: f32,
    pub u_hi: f32,
    pub u_center: f32,
    pub v_mid: f32,
    pub floor_y: f32,
    pub ceil_y: f32,
    pub openness: f32,
    pub aperture: f32,
    pub material_form: u32,
    pub variant: usize,
    pub wall: u16,
    pub accent: u16,
    pub floor: u16,
    pub ceiling: u16,
    pub portal: Option<ChamberPortalSpec>,
    pub annex: Option<ChamberAnnexSpec>,
    pub observed_luminaire: bool,
    pub features: Vec<usize>,
    pub light: [f32; 2],
    pub pylon_side: f32,
}

fn material_form_style(material_form: u32) -> &'static str {
    if material_form == crate::observed_level::MATERIAL_FORM_PANEL {
        "panel"
    } else {
        "stone"
    }
}

fn node_variant(plan: &RegionComplexPlan, node: &RegionComplexNode) -> u8 {
    match plan.child_count(node.id) {
        0 => 0,
        1 => 1,
        _ => 2,
    }
}

fn node_pylon_side(seed: &ImplicateSeed, node: &RegionComplexNode) -> f32 {
    let mut wall_bias = 0.0f32;
    for index in &node.features {
        if let Some(feature) = seed.features.get(*index)
            && feature.support == 1
            && feature.anchor[0].abs() > 0.05
        {
            wall_bias += feature.anchor[0].signum();
        }
    }
    if wall_bias.abs() > 1.0e-4 {
        return wall_bias.signum();
    }
    if node.region % 2 == 0 {
        1.0
    } else {
        -1.0
    }
}

impl ChamberSpec {
    pub fn style_label(&self) -> &'static str {
        material_form_style(self.material_form)
    }
}

fn chamber_spec_from_plan(
    seed: &ImplicateSeed,
    plan: &RegionComplexPlan,
    frame: &SeedFrame,
    portal_builds: &[Option<PortalBuild>],
    node: &RegionComplexNode,
) -> ChamberSpec {
    let primary_edge = node.parent_edge.and_then(|edge| plan.edges.get(edge));
    let primary_build = node
        .parent_edge
        .and_then(|edge| portal_builds.get(edge).copied().flatten());
    let portal = primary_build.map(|build| ChamberPortalSpec {
        kind: build.kind,
        opening: build.opening,
        half_width: build.door_half,
        door_top: build.door_top,
        arch_rise: build.arch_rise,
        shoulder: build.shoulder,
        is_open: build.is_open,
        wide_arch: build.wide,
        u_lo: if build.axis == 1 { build.s0 } else { node.u0 },
        u_hi: if build.axis == 1 { build.s1 } else { node.u1 },
        partition_top: build.partition_top,
        min_cy: build.min_cy,
        v_wall: build.boundary,
        wall_thickness: plan.wall_thickness,
    });
    let (iu0, iu1, iv0, iv1) = node_interior_bounds_for_node(plan, node);
    let _ = frame;
    ChamberSpec {
        k: node.k,
        region: node.region,
        predecessor: node.parent.map(|parent| plan.nodes[parent].region),
        transition_weight: primary_edge.map(|edge| edge.weight).unwrap_or(0.0),
        width: node.width,
        length: node.length,
        height: node.height,
        half_width: node.half_width,
        f0: iv0,
        f1: iv1,
        v0: node.v0,
        v1: node.v1,
        u_lo: iu0,
        u_hi: iu1,
        u_center: node.u_center,
        v_mid: node.v_mid,
        floor_y: node.floor_y,
        ceil_y: node.ceil_y,
        openness: node.aperture,
        aperture: node.aperture,
        material_form: node.material_form,
        variant: node_variant(plan, node) as usize,
        wall: node.wall,
        accent: node.accent,
        floor: node.floor,
        ceiling: node.ceiling,
        portal,
        annex: None,
        observed_luminaire: node.observed_luminaire,
        features: node.features.clone(),
        light: node.light,
        pylon_side: node_pylon_side(seed, node),
    }
}

/// Physical downward-facing skylight aperture emitted for an open-sky
/// `RegionComplexNode` (`!has_ceiling && sky`). Lives in the same active
/// light set and exact architecture shadow BVH as corridor luminaires —
/// no opaque sky-blocking ceiling slab, no second transport path.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OpenSkyApertureLight {
    pub position: [f32; 3],
    pub color: [f32; 3],
    pub power: f32,
    pub radius: f32,
}

/// Derive open-sky aperture lights for every plan node without a ceiling.
pub fn open_sky_aperture_lights(
    seed: &ImplicateSeed,
    options: UnfoldOptions,
    origin: [f32; 3],
    high: [f32; 3],
) -> Vec<OpenSkyApertureLight> {
    let frame = derive_seed_frame(seed, options, origin, high);
    let Some(plan) = region_complex_plan_for_frame(seed, &frame) else {
        return Vec::new();
    };
    plan.nodes
        .iter()
        .filter(|node| !node.has_ceiling && node.sky)
        .map(|node| {
            let half_u = (node.half_width * 0.45).clamp(0.35, 1.2);
            let half_v = (node.length * 0.40).clamp(0.35, 1.2);
            let area = (4.0 * half_u * half_v).min(2.5);
            let emission = INFERRED_CEILING_LUMINAIRE_EMISSION * node.sky_openness.clamp(0.5, 1.0);
            let power = area * emission;
            let radius = (area / std::f32::consts::PI).sqrt().max(0.1);
            let raw = seed
                .materials
                .get(node.ceiling as usize)
                .map(|m| m.albedo)
                .unwrap_or([1.0, 1.0, 1.0]);
            let peak = raw[0].max(raw[1]).max(raw[2]);
            let color = if peak > 1.0e-3 {
                [raw[0] / peak, raw[1] / peak, raw[2] / peak]
            } else {
                [1.0, 1.0, 1.0]
            };
            OpenSkyApertureLight {
                position: closure_wp(&frame, node.u_center, node.v_mid, node.ceil_y - 0.14),
                color,
                power,
                radius,
            }
        })
        .collect()
}

/// Measured ceiling luminance field law: a ceiling support materially brighter
/// and more varied than the wall support implies a luminous/reflective ceiling
/// field (light grids, skylit panels, bright coffers). Returns the inferred
/// panel emission when the measured contrast warrants it.
fn measured_ceiling_emission(ceil: MeasuredRadiance, wall: MeasuredRadiance) -> Option<f32> {
    let ratio = ceil.luma_mean / wall.luma_mean.max(1.0e-3);
    (ratio > 1.15 && ceil.luma_mean > 0.25 && ceil.luma_std > 0.03).then(|| {
        ((ratio - 1.0) * 0.42 + ceil.luma_std * 0.35).clamp(0.06, 0.50)
    })
}

/// Pure chamber specs projected from the region-complex plan for the current
/// closure frame (diagnostic/tests).
pub fn chamber_specs_for_frame(seed: &ImplicateSeed, frame: &SeedFrame) -> Vec<ChamberSpec> {
    let Some(plan) = region_complex_plan_for_frame(seed, frame) else {
        return Vec::new();
    };
    let portal_builds = plan_portal_builds(&plan, frame);
    plan.nodes
        .iter()
        .map(|node| chamber_spec_from_plan(seed, &plan, frame, &portal_builds, node))
        .collect()
}

/// Pure chamber specs for an architecture window.
pub fn chamber_specs(
    seed: &ImplicateSeed,
    options: UnfoldOptions,
    origin: [f32; 3],
    high: [f32; 3],
) -> Vec<ChamberSpec> {
    let frame = derive_seed_frame(seed, options, origin, high);
    chamber_specs_for_frame(seed, &frame)
}

/// One contact edge in the closure report.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ClosureEdgeReport {
    pub id: usize,
    pub a: usize,
    pub b: usize,
    pub a_region: usize,
    pub b_region: usize,
    pub weight: f32,
    pub aperture: f32,
    pub transmission: f32,
    pub portal_kind: u8,
    pub portal_width: f32,
    pub portal_height: f32,
    pub portal_offset: f32,
    pub open_sky_share: f32,
    pub door_half: f32,
    pub door_top: f32,
    pub dihedral: Option<f32>,
    pub level_delta: Option<f32>,
    pub floor_delta: f32,
    pub confidence: f32,
    pub measured: bool,
    pub physical: bool,
    pub tree: bool,
    pub provenance: ProvenanceRecord,
    #[serde(default)]
    pub motor: Option<crate::implicate::BiomeTransitionMotor>,
}

fn closure_edge_report(
    plan: &RegionComplexPlan,
    edge: &RegionComplexEdge,
    portal: Option<&PortalBuild>,
) -> ClosureEdgeReport {
    let floor_delta = plan
        .nodes
        .get(edge.b)
        .map(|node| node.floor_y)
        .unwrap_or(0.0)
        - plan
            .nodes
            .get(edge.a)
            .map(|node| node.floor_y)
            .unwrap_or(0.0);
    ClosureEdgeReport {
        id: edge.id,
        a: edge.a,
        b: edge.b,
        a_region: edge.a_region,
        b_region: edge.b_region,
        weight: edge.weight,
        aperture: edge.aperture,
        transmission: edge.transmission,
        portal_kind: edge.portal_kind,
        portal_width: edge.portal.width_share,
        portal_height: edge.portal.height_share,
        portal_offset: edge.portal.offset_share,
        open_sky_share: edge.portal.open_sky_share,
        door_half: portal.map(|portal| portal.door_half).unwrap_or(0.0),
        door_top: portal.map(|portal| portal.door_top).unwrap_or(0.0),
        dihedral: edge.dihedral,
        level_delta: edge.level_delta,
        floor_delta,
        confidence: edge.confidence,
        measured: edge.measured,
        physical: edge.physical,
        tree: edge.tree,
        provenance: edge.provenance,
        motor: edge.motor,
    }
}

fn chamber_report_row(
    seed: &ImplicateSeed,
    plan: &RegionComplexPlan,
    node: &RegionComplexNode,
    portal: Option<&PortalBuild>,
) -> ClosureChamberReport {
    let mut report_support = [0usize; 3];
    let mut report_features = 0usize;
    for &feature_index in &node.features {
        if let Some(feature) = seed.features.get(feature_index) {
            report_features += 1;
            report_support[(feature.support as usize).min(2)] += 1;
        }
    }
    let primary_edge = node.parent_edge.and_then(|edge| plan.edges.get(edge));
    let portal_kind = portal.map(|portal| portal.kind).unwrap_or(0);
    let opening = portal.map(|portal| portal.opening).unwrap_or(0.0);
    let door_half = portal.map(|portal| portal.door_half).unwrap_or(0.0);
    let door_top = portal
        .map(|portal| portal.door_top)
        .unwrap_or(node.floor_y);
    let style = material_form_style(node.material_form);
    let variant = node_variant(plan, node);
    let predecessor_region = node.parent.map(|parent| plan.nodes[parent].region);
    let contact_count = plan
        .edges
        .iter()
        .filter(|edge| edge.a == node.id || edge.b == node.id)
        .count();
    let signature = format!(
        "n{}:r{}:p{}:f{}:s{}:v{}:w{:.2}:l{:.2}:h{:.2}:y{:.2}:c{:.2}:k{:.2}:p{}:{:.2}:{:.2}:{:.2}:a{}:ft{}:{:?}:lv{}:ct{}",
        node.id,
        node.region,
        predecessor_region.map(|p| p as i32).unwrap_or(-1),
        node.material_form,
        style,
        variant,
        node.half_width,
        node.length,
        node.height,
        node.floor_y,
        node.ceiling_openness,
        node.sky_openness,
        portal_kind,
        opening,
        door_half,
        door_top,
        false,
        report_features,
        report_support,
        node.layer,
        contact_count,
    );
    let signature = {
        use sha2::Digest as _;
        let mut h = sha2::Sha256::new();
        h.update(signature.as_bytes());
        h.finalize()
            .iter()
            .take(8)
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
    };
    ClosureChamberReport {
        k: node.k,
        region: node.region,
        predecessor: predecessor_region,
        transition_weight: primary_edge.map(|edge| edge.weight).unwrap_or(0.0),
        form: node.material_form,
        style: style.to_string(),
        variant,
        width: node.width,
        length: node.length,
        height: node.height,
        openness: node.aperture,
        light: node.light,
        portal_kind,
        opening,
        door_half,
        door_top,
        annex: false,
        annex_depth: 0.0,
        feature_count: report_features,
        features_by_support: report_support,
        observed_luminaire: node.observed_luminaire,
        signature,
        node: node.id,
        parent: node.parent,
        layer: node.layer,
        floor_y: node.floor_y,
        floor_level: Some(node.floor_y),
        measured_floor_level: node.floor_level,
        ceiling_openness: node.ceiling_openness,
        sky_openness: node.sky_openness,
        measured_openness: node.openness,
        portal_width: node.portal_width,
        contact_count,
        measured: node.measured,
        wall: node.wall,
        accent: node.accent,
        floor: node.floor,
        ceiling: node.ceiling,
        aspect: node.aspect,
        extent: node.extent,
        object_count: node.objects.len(),
    }
}

fn closure_report_from_plan(
    seed: &ImplicateSeed,
    _frame: &SeedFrame,
    plan: &RegionComplexPlan,
    portal_builds: &[Option<PortalBuild>],
) -> ClosureReport {
    let chambers = plan
        .nodes
        .iter()
        .map(|node| {
            let portal = node
                .parent_edge
                .and_then(|edge| portal_builds.get(edge).copied().flatten());
            chamber_report_row(seed, plan, node, portal.as_ref())
        })
        .collect();
    let edges = plan
        .edges
        .iter()
        .map(|edge| {
            let portal = portal_builds.get(edge.id).and_then(|portal| portal.as_ref());
            closure_edge_report(plan, edge, portal)
        })
        .collect();
    ClosureReport::from_chambers_with_graph(
        chambers,
        edges,
        plan.branches,
        plan.loops,
        plan.components,
        plan.levels,
    )
}

/// Pure closure report from the same region-complex plan used by the emit path.
pub fn closure_report(
    seed: &ImplicateSeed,
    options: UnfoldOptions,
    origin: [f32; 3],
    high: [f32; 3],
) -> ClosureReport {
    let frame = derive_seed_frame(seed, options, origin, high);
    let Some(plan) = region_complex_plan_for_frame(seed, &frame) else {
        return ClosureReport::default();
    };
    let portal_builds = plan_portal_builds(&plan, &frame);
    closure_report_from_plan(seed, &frame, &plan, &portal_builds)
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct FaceOpening {
    s0: f32,
    s1: f32,
    bottom_y: f32,
    door_top: f32,
    shoulder: f32,
    arch_rise: f32,
}

fn wall_point(
    frame: &SeedFrame,
    axis: u8,
    fixed: f32,
    s: f32,
    y: f32,
) -> [f32; 3] {
    if axis == 0 {
        closure_wp(frame, fixed, s, y)
    } else {
        closure_wp(frame, s, fixed, y)
    }
}

fn wall_normal(frame: &SeedFrame, axis: u8, sign: f32) -> [f32; 3] {
    if axis == 0 {
        closure_scale(closure_n_u(frame), sign)
    } else {
        closure_scale(closure_n_v(frame), sign)
    }
}

fn emit_flat_wall(
    out: &mut Vec<ArchQuad>,
    seed: &ImplicateSeed,
    frame: &SeedFrame,
    axis: u8,
    fixed: f32,
    s0: f32,
    s1: f32,
    y0: f32,
    y1: f32,
    normal: [f32; 3],
    material: u16,
) {
    if s1 <= s0 + 1.0e-4 || y1 <= y0 + 1.0e-4 {
        return;
    }
    let p0 = wall_point(frame, axis, fixed, s0, y0);
    let p1 = wall_point(frame, axis, fixed, s1, y0);
    let p2 = wall_point(frame, axis, fixed, s1, y1);
    let p3 = wall_point(frame, axis, fixed, s0, y1);
    let form = seed
        .materials
        .get(material as usize)
        .map(|material| material.form)
        .unwrap_or(0);
    closure_emit(
        out,
        seed,
        [p0, p1, p2, p3],
        normal,
        10,
        material,
        0.0,
        Some(wall_carrier_descriptor(form)),
    );
}

#[allow(clippy::too_many_arguments)]
fn emit_wall_segment(
    out: &mut Vec<ArchQuad>,
    seed: &ImplicateSeed,
    frame: &SeedFrame,
    axis: u8,
    fixed: f32,
    seg_s0: f32,
    seg_s1: f32,
    y0: f32,
    y1: f32,
    normal: [f32; 3],
    material: u16,
    opening: Option<FaceOpening>,
) {
    if seg_s1 <= seg_s0 + 1.0e-4 || y1 <= y0 + 1.0e-4 {
        return;
    }
    let Some(opening) = opening else {
        emit_flat_wall(out, seed, frame, axis, fixed, seg_s0, seg_s1, y0, y1, normal, material);
        return;
    };
    let o0 = opening.s0.max(seg_s0);
    let o1 = opening.s1.min(seg_s1);
    if o1 <= o0 + 1.0e-4 {
        emit_flat_wall(out, seed, frame, axis, fixed, seg_s0, seg_s1, y0, y1, normal, material);
        return;
    }
    if o0 > seg_s0 + 1.0e-4 {
        emit_flat_wall(out, seed, frame, axis, fixed, seg_s0, o0, y0, y1, normal, material);
    }
    if seg_s1 > o1 + 1.0e-4 {
        emit_flat_wall(out, seed, frame, axis, fixed, o1, seg_s1, y0, y1, normal, material);
    }
    let bottom = opening.bottom_y.clamp(y0, y1);
    if bottom > y0 + 1.0e-4 {
        emit_flat_wall(out, seed, frame, axis, fixed, o0, o1, y0, bottom, normal, material);
    }
    if y1 - opening.door_top > 1.0e-4 {
        emit_flat_wall(
            out,
            seed,
            frame,
            axis,
            fixed,
            o0,
            o1,
            opening.door_top.min(y1),
            y1,
            normal,
            material,
        );
    }
}

fn node_has_ceiling_for_walls(node: &RegionComplexNode) -> bool {
    node.has_ceiling
}

fn geometric_side_neighbors(
    plan: &RegionComplexPlan,
    node: &RegionComplexNode,
    dir: WallDir,
) -> Vec<(usize, f32, f32)> {
    let eps = 0.03;
    let mut out = Vec::new();
    for other in &plan.nodes {
        if other.id == node.id {
            continue;
        }
        let overlap = match dir {
            WallDir::NegU if (other.u1 - node.u0).abs() <= eps => {
                Some((node.v0.max(other.v0), node.v1.min(other.v1)))
            }
            WallDir::PosU if (other.u0 - node.u1).abs() <= eps => {
                Some((node.v0.max(other.v0), node.v1.min(other.v1)))
            }
            WallDir::NegV if (other.v1 - node.v0).abs() <= eps => {
                Some((node.u0.max(other.u0), node.u1.min(other.u1)))
            }
            WallDir::PosV if (other.v0 - node.v1).abs() <= eps => {
                Some((node.u0.max(other.u0), node.u1.min(other.u1)))
            }
            _ => None,
        };
        if let Some((s0, s1)) = overlap
            && s1 - s0 > 0.02
        {
            out.push((other.id, s0, s1));
        }
    }
    out.sort_by(|a, b| a.1.total_cmp(&b.1).then_with(|| a.0.cmp(&b.0)));
    out
}

fn node_side_has_neighbor(
    plan: &RegionComplexPlan,
    node: &RegionComplexNode,
    dir: WallDir,
) -> bool {
    !geometric_side_neighbors(plan, node, dir).is_empty()
}

fn node_interior_bounds_for_node(
    plan: &RegionComplexPlan,
    node: &RegionComplexNode,
) -> (f32, f32, f32, f32) {
    let inset = plan.wall_thickness * 0.5;
    let iu0 = node.u0
        + if node_side_has_neighbor(plan, node, WallDir::NegU) {
            inset
        } else {
            0.0
        };
    let iu1 = node.u1
        - if node_side_has_neighbor(plan, node, WallDir::PosU) {
            inset
        } else {
            0.0
        };
    let iv0 = node.v0
        + if node_side_has_neighbor(plan, node, WallDir::NegV) {
            inset
        } else {
            0.0
        };
    let iv1 = node.v1
        - if node_side_has_neighbor(plan, node, WallDir::PosV) {
            inset
        } else {
            0.0
        };
    (
        iu0.min(iu1 - 0.05),
        iu1.max(iu0 + 0.05),
        iv0.min(iv1 - 0.05),
        iv1.max(iv0 + 0.05),
    )
}

fn find_physical_edge(
    plan: &RegionComplexPlan,
    a: usize,
    b: usize,
) -> Option<&RegionComplexEdge> {
    plan.edges.iter().find(|edge| {
        edge.physical
            && ((edge.a == a && edge.b == b) || (edge.a == b && edge.b == a))
    })
}

fn face_opening_from_portal(portal: &PortalBuild) -> FaceOpening {
    FaceOpening {
        s0: portal.o0,
        s1: portal.o1,
        bottom_y: portal.bottom_y,
        door_top: portal.door_top,
        shoulder: portal.shoulder,
        arch_rise: portal.arch_rise,
    }
}

fn emit_node_shell_and_walls(
    out: &mut Vec<ArchQuad>,
    seed: &ImplicateSeed,
    frame: &SeedFrame,
    plan: &RegionComplexPlan,
    node: &RegionComplexNode,
    portal_builds: &[Option<PortalBuild>],
) {
    let (iu0, iu1, iv0, iv1) = node_interior_bounds_for_node(plan, node);
    let wp = |u: f32, v: f32, y: f32| closure_wp(frame, u, v, y);
    let push_desc = |out: &mut Vec<ArchQuad>,
                     c: [[f32; 3]; 4],
                     normal: [f32; 3],
                     role: u32,
                     material: u16,
                     emission: f32,
                     descriptor: Option<u32>| {
        closure_emit(out, seed, c, normal, role, material, emission, descriptor);
    };
    if iu1 > iu0 + 1.0e-4 && iv1 > iv0 + 1.0e-4 {
        let floor_descriptor = surface_carrier_descriptor(
            seed.materials
                .get(node.floor as usize)
                .map(|material| material.form)
                .unwrap_or(0),
            ARCH_FORM_FLOOR,
        );
        push_desc(
            out,
            [wp(iu0, iv0, node.floor_y), wp(iu1, iv0, node.floor_y), wp(iu1, iv1, node.floor_y), wp(iu0, iv1, node.floor_y)],
            [0.0, 1.0, 0.0],
            1,
            node.floor,
            0.0,
            Some(floor_descriptor),
        );
        if node.has_ceiling {
            let ceiling_descriptor = surface_carrier_descriptor(
                seed.materials
                    .get(node.ceiling as usize)
                    .map(|material| material.form)
                    .unwrap_or(0),
                ARCH_FORM_CEILING,
            );
            push_desc(
                out,
                [wp(iu0, iv0, node.ceil_y), wp(iu1, iv0, node.ceil_y), wp(iu1, iv1, node.ceil_y), wp(iu0, iv1, node.ceil_y)],
                [0.0, -1.0, 0.0],
                3,
                node.ceiling,
                0.0,
                Some(ceiling_descriptor),
            );
        }
    }
    let ext_thick = (frame.pitch * 0.07).clamp(0.26, 0.42);
    let half_t = plan.wall_thickness * 0.5;
    for dir in [WallDir::NegU, WallDir::PosU, WallDir::NegV, WallDir::PosV] {
        let axis = dir.axis();
        let inward_sign = match dir {
            WallDir::NegU => 1.0,
            WallDir::PosU => -1.0,
            WallDir::NegV => 1.0,
            WallDir::PosV => -1.0,
        };
        let (s_lo, s_hi) = if axis == 0 { (iv0, iv1) } else { (iu0, iu1) };
        let fixed = match dir {
            WallDir::NegU => iu0,
            WallDir::PosU => iu1,
            WallDir::NegV => iv0,
            WallDir::PosV => iv1,
        };
        let boundary = match dir {
            WallDir::NegU => node.u0,
            WallDir::PosU => node.u1,
            WallDir::NegV => node.v0,
            WallDir::PosV => node.v1,
        };
        let outer_fixed = match dir {
            WallDir::NegU => boundary - ext_thick,
            WallDir::PosU => boundary + ext_thick,
            WallDir::NegV => boundary - ext_thick,
            WallDir::PosV => boundary + ext_thick,
        };
        let normal = wall_normal(frame, axis, inward_sign);
        let outer_normal = closure_scale(normal, -1.0);
        let neighbors = geometric_side_neighbors(plan, node, dir);
        let neighbor_spans: Vec<(f32, f32)> = neighbors
            .iter()
            .map(|(_, raw_a, raw_b)| (raw_a.max(s_lo), raw_b.min(s_hi)))
            .filter(|(a, b)| *b > *a + 1.0e-4)
            .collect();
        let mut cursor = s_lo;
        let emit_exterior = |out: &mut Vec<ArchQuad>, a: f32, b: f32| {
            if b <= a + 1.0e-4 {
                return;
            }
            emit_wall_segment(
                out,
                seed,
                frame,
                axis,
                fixed,
                a,
                b,
                node.floor_y,
                node.ceil_y,
                normal,
                node.wall,
                None,
            );
            emit_wall_segment(
                out,
                seed,
                frame,
                axis,
                outer_fixed,
                a,
                b,
                node.floor_y,
                node.ceil_y,
                outer_normal,
                node.wall,
                None,
            );
        };
        for (neighbor_id, raw_a, raw_b) in neighbors {
            let a = raw_a.max(s_lo);
            let b = raw_b.min(s_hi);
            if b <= s_lo + 1.0e-4 || a >= s_hi - 1.0e-4 || b <= cursor + 1.0e-4 {
                continue;
            }
            if a > cursor + 1.0e-4 {
                emit_exterior(out, cursor, a);
            }
            let start = cursor.max(a);
            let opening = find_physical_edge(plan, node.id, neighbor_id)
                .and_then(|edge| portal_builds.get(edge.id).copied().flatten())
                .map(|portal| face_opening_from_portal(&portal));
            emit_wall_segment(
                out,
                seed,
                frame,
                axis,
                fixed,
                start,
                b,
                node.floor_y,
                node.ceil_y,
                normal,
                node.wall,
                opening,
            );
            cursor = cursor.max(b);
        }
        if cursor < s_hi - 1.0e-4 {
            emit_exterior(out, cursor, s_hi);
        }
        // Measured accent panel/door leaf on the longest solid wall span,
        // clear of portal openings. This places the observed accent p-set
        // (cyan door/trim, rusted panel, timber bay) on a wall face instead
        // of only a ceiling cornice strip.
        let mut free_spans: Vec<(f32, f32)> = Vec::new();
        let mut free_cursor = s_lo;
        for &(a, b) in &neighbor_spans {
            if a > free_cursor + 1.0e-4 {
                free_spans.push((free_cursor, a));
            }
            free_cursor = free_cursor.max(b);
        }
        if free_cursor < s_hi - 1.0e-4 {
            free_spans.push((free_cursor, s_hi));
        }
        if let Some(&(span_a, span_b)) = free_spans
            .iter()
            .max_by(|a, b| (a.1 - a.0).total_cmp(&(b.1 - b.0)))
        {
            let span = span_b - span_a;
            if span >= 0.65 && node.height >= 1.0 && node.accent != node.wall {
                // Measured door-form walls carry full-height accent door
                // leaves; panel/masonry/timber walls keep a smaller inset
                // accent panel so the wall mass stays dominant.
                let door_fabric = seed
                    .materials
                    .get(node.wall as usize)
                    .is_some_and(|material| material.form == 10);
                let (panel_w, panel_h) = if door_fabric {
                    (
                        (span * 0.72).clamp(1.2, 4.6).min(span - 0.12),
                        (node.height * 0.90).clamp(1.4, (node.height - 0.12).max(1.4)),
                    )
                } else {
                    (
                        (span * 0.38).clamp(0.45, 1.35).min(span - 0.12),
                        (node.height * 0.62).clamp(0.9, 2.15),
                    )
                };
                let bottom = node.floor_y + 0.02;
                let top = (bottom + panel_h).min(node.ceil_y - 0.06).max(bottom + 0.4);
                let mid = 0.5 * (span_a + span_b);
                let a = mid - 0.5 * panel_w;
                let b = mid + 0.5 * panel_w;
                let face = fixed + inward_sign * 0.014;
                let quad = if axis == 0 {
                    [
                        wp(face, a, bottom),
                        wp(face, b, bottom),
                        wp(face, b, top),
                        wp(face, a, top),
                    ]
                } else {
                    [
                        wp(a, face, bottom),
                        wp(b, face, bottom),
                        wp(b, face, top),
                        wp(a, face, top),
                    ]
                };
                push_desc(out, quad, normal, 15, node.accent, 0.0, Some(ARCH_FORM_ACCENT));
            }
        }
        let _ = half_t;
    }
    // Crown trim band around the room perimeter near the ceiling.
    let trim_h = (node.height
        * (0.09 + 0.25 * node.aperture.clamp(0.02, 0.6)))
        .clamp(0.08, 0.42);
    let trim_y0 = (node.ceil_y - trim_h).max(node.floor_y + trim_h * 0.25);
    if node_has_ceiling_for_walls(node) && trim_y0 < node.ceil_y - 1.0e-4 {
        // Crown trim is architectural wall stock; the measured accent p-set
        // belongs on vertical door/panel leaves so its spatial placement does
        // not read as an invented colored cornice band.
        let trim_material = node.wall;
        let n_u = closure_n_u(frame);
        let n_v = closure_n_v(frame);
        let neg_u = closure_scale(n_u, -1.0);
        let neg_v = closure_scale(n_v, -1.0);
        let trim_inset = 0.012f32;
        let trim_proj = (trim_h * 0.65).clamp(0.05, 0.16);
        let u_l = iu0 + trim_inset;
        let u_r = iu1 - trim_inset;
        let u_out_l = u_l + trim_proj;
        let u_out_r = u_r - trim_proj;
        let v_lo = iv0 + trim_inset;
        let v_hi = iv1 - trim_inset;
        let cy = node.ceil_y;
        let f0 = iv0;
        let f1 = iv1;
        push_desc(out, [wp(u_l, f0, trim_y0), wp(u_l, f1, trim_y0), wp(u_l, f1, cy), wp(u_l, f0, cy)], n_u, 11, trim_material, 0.0, Some(ARCH_FORM_CROWN_TRIM));
        push_desc(out, [wp(u_r, f0, trim_y0), wp(u_r, f1, trim_y0), wp(u_r, f1, cy), wp(u_r, f0, cy)], neg_u, 11, trim_material, 0.0, Some(ARCH_FORM_CROWN_TRIM));
        push_desc(out, [wp(u_l, f0, trim_y0), wp(u_l, f1, trim_y0), wp(u_out_l, f1, trim_y0), wp(u_out_l, f0, trim_y0)], [0.0, -1.0, 0.0], 11, trim_material, 0.0, Some(ARCH_FORM_CROWN_TRIM));
        push_desc(out, [wp(u_r, f0, trim_y0), wp(u_r, f1, trim_y0), wp(u_out_r, f1, trim_y0), wp(u_out_r, f0, trim_y0)], [0.0, -1.0, 0.0], 11, trim_material, 0.0, Some(ARCH_FORM_CROWN_TRIM));
        push_desc(out, [wp(u_out_l, f0, trim_y0), wp(u_out_l, f1, trim_y0), wp(u_out_l, f1, cy), wp(u_out_l, f0, cy)], neg_u, 11, trim_material, 0.0, Some(ARCH_FORM_CROWN_TRIM));
        push_desc(out, [wp(u_out_r, f0, trim_y0), wp(u_out_r, f1, trim_y0), wp(u_out_r, f1, cy), wp(u_out_r, f0, cy)], n_u, 11, trim_material, 0.0, Some(ARCH_FORM_CROWN_TRIM));
        push_desc(out, [wp(u_l, v_lo, trim_y0), wp(u_r, v_lo, trim_y0), wp(u_r, v_lo, cy), wp(u_l, v_lo, cy)], n_v, 11, trim_material, 0.0, Some(ARCH_FORM_CROWN_TRIM));
        push_desc(out, [wp(u_l, v_hi, trim_y0), wp(u_r, v_hi, trim_y0), wp(u_r, v_hi, cy), wp(u_l, v_hi, cy)], neg_v, 11, trim_material, 0.0, Some(ARCH_FORM_CROWN_TRIM));
    }
}

fn emit_portal_geometry(
    out: &mut Vec<ArchQuad>,
    seed: &ImplicateSeed,
    frame: &SeedFrame,
    plan: &RegionComplexPlan,
    edge: &RegionComplexEdge,
    portal: &PortalBuild,
) {
    let Some(node_a) = plan.nodes.get(edge.a) else {
        return;
    };
    let Some(node_b) = plan.nodes.get(edge.b) else {
        return;
    };
    let wp = |u: f32, v: f32, y: f32| closure_wp(frame, u, v, y);
    let push_desc = |out: &mut Vec<ArchQuad>,
                     c: [[f32; 3]; 4],
                     normal: [f32; 3],
                     role: u32,
                     material: u16,
                     emission: f32,
                     descriptor: Option<u32>| {
        closure_emit(out, seed, c, normal, role, material, emission, descriptor);
    };
    let n_u = closure_n_u(frame);
    let n_v = closure_n_v(frame);
    let half_t = portal.wall_thickness * 0.5;
    let reveal_role = 10;
    let reveal_mat = node_b.wall;
    let wall_descriptor = wall_carrier_descriptor(
        seed.materials
            .get(reveal_mat as usize)
            .map(|material| material.form)
            .unwrap_or(0),
    );
    let jamb_top = portal.door_top;
    let bottom = portal.bottom_y;
    // Jamb reveals across the partition thickness.
    if portal.axis == 1 {
        push_desc(
            out,
            [
                wp(portal.o0, portal.boundary - half_t, bottom),
                wp(portal.o0, portal.boundary + half_t, bottom),
                wp(portal.o0, portal.boundary + half_t, jamb_top),
                wp(portal.o0, portal.boundary - half_t, jamb_top),
            ],
            n_u,
            reveal_role,
            reveal_mat,
            0.0,
            Some(wall_descriptor),
        );
        push_desc(
            out,
            [
                wp(portal.o1, portal.boundary - half_t, bottom),
                wp(portal.o1, portal.boundary + half_t, bottom),
                wp(portal.o1, portal.boundary + half_t, jamb_top),
                wp(portal.o1, portal.boundary - half_t, jamb_top),
            ],
            closure_scale(n_u, -1.0),
            reveal_role,
            reveal_mat,
            0.0,
            Some(wall_descriptor),
        );
    } else {
        push_desc(
            out,
            [
                wp(portal.boundary - half_t, portal.o0, bottom),
                wp(portal.boundary + half_t, portal.o0, bottom),
                wp(portal.boundary + half_t, portal.o0, jamb_top),
                wp(portal.boundary - half_t, portal.o0, jamb_top),
            ],
            n_v,
            reveal_role,
            reveal_mat,
            0.0,
            Some(wall_descriptor),
        );
        push_desc(
            out,
            [
                wp(portal.boundary - half_t, portal.o1, bottom),
                wp(portal.boundary + half_t, portal.o1, bottom),
                wp(portal.boundary + half_t, portal.o1, jamb_top),
                wp(portal.boundary - half_t, portal.o1, jamb_top),
            ],
            closure_scale(n_v, -1.0),
            reveal_role,
            reveal_mat,
            0.0,
            Some(wall_descriptor),
        );
    }
    // Intrados under the lintel or segmental arch.
    if !portal.is_open {
        let top = portal.door_top;
        if portal.axis == 1 {
            push_desc(
                out,
                [
                    wp(portal.o0, portal.boundary - half_t, top),
                    wp(portal.o1, portal.boundary - half_t, top),
                    wp(portal.o1, portal.boundary + half_t, top),
                    wp(portal.o0, portal.boundary + half_t, top),
                ],
                [0.0, -1.0, 0.0],
                reveal_role,
                reveal_mat,
                0.0,
                Some(wall_descriptor),
            );
        } else {
            push_desc(
                out,
                [
                    wp(portal.boundary - half_t, portal.o0, top),
                    wp(portal.boundary - half_t, portal.o1, top),
                    wp(portal.boundary + half_t, portal.o1, top),
                    wp(portal.boundary + half_t, portal.o0, top),
                ],
                [0.0, -1.0, 0.0],
                reveal_role,
                reveal_mat,
                0.0,
                Some(wall_descriptor),
            );
        }
    }
    // Threshold floor across the partition slab.
    let threshold = |out: &mut Vec<ArchQuad>, y: f32, material: u16| {
        let descriptor = surface_carrier_descriptor(
            seed.materials
                .get(material as usize)
                .map(|material| material.form)
                .unwrap_or(0),
            ARCH_FORM_FLOOR,
        );
        if portal.axis == 1 {
            push_desc(
                out,
                [
                    wp(portal.o0, portal.boundary - half_t, y),
                    wp(portal.o1, portal.boundary - half_t, y),
                    wp(portal.o1, portal.boundary + half_t, y),
                    wp(portal.o0, portal.boundary + half_t, y),
                ],
                [0.0, 1.0, 0.0],
                1,
                material,
                0.0,
                Some(descriptor),
            );
        } else {
            push_desc(
                out,
                [
                    wp(portal.boundary - half_t, portal.o0, y),
                    wp(portal.boundary - half_t, portal.o1, y),
                    wp(portal.boundary + half_t, portal.o1, y),
                    wp(portal.boundary + half_t, portal.o0, y),
                ],
                [0.0, 1.0, 0.0],
                1,
                material,
                0.0,
                Some(descriptor),
            );
        }
    };
    let floor_delta = portal.max_floor - portal.min_floor;
    if floor_delta <= 0.02 {
        threshold(out, portal.max_floor, node_a.floor);
        return;
    }
    let (low, high) = if node_a.floor_y <= node_b.floor_y {
        (node_a, node_b)
    } else {
        (node_b, node_a)
    };
    threshold(out, portal.max_floor, high.floor);
    let (low_iu0, low_iu1, low_iv0, low_iv1) = node_interior_bounds_for_node(plan, low);
    let (dir, inner_wall, available) = if portal.axis == 1 {
        if (low.v1 - portal.boundary).abs() <= (low.v0 - portal.boundary).abs() {
            (
                -1.0f32,
                portal.boundary - half_t,
                (portal.boundary - half_t - low_iv0).max(0.2),
            )
        } else {
            (
                1.0f32,
                portal.boundary + half_t,
                (low_iv1 - (portal.boundary + half_t)).max(0.2),
            )
        }
    } else if (low.u1 - portal.boundary).abs() <= (low.u0 - portal.boundary).abs() {
        (
            -1.0f32,
            portal.boundary - half_t,
            (portal.boundary - half_t - low_iu0).max(0.2),
        )
    } else {
        (
            1.0f32,
            portal.boundary + half_t,
            (low_iu1 - (portal.boundary + half_t)).max(0.2),
        )
    };
    let delta = floor_delta;
    let steps = ((delta / 0.21).ceil() as usize).max(1);
    let rise = delta / steps as f32;
    let run = (delta / 0.55)
        .min((available * 0.85).max(0.25))
        .max(0.25);
    let tread = run / steps as f32;
    let s0 = portal.o0 + 0.02;
    let s1 = (portal.o1 - 0.02).max(s0 + 0.05);
    for index in 0..steps {
        let top_y = portal.min_floor + (index as f32 + 1.0) * rise;
        let d0 = (steps - 1 - index) as f32 * tread;
        let d1 = (steps - index) as f32 * tread;
        let q0 = inner_wall + dir * d0;
        let q1 = inner_wall + dir * d1;
        let (u0, u1, v0, v1) = if portal.axis == 1 {
            (s0, s1, q0.min(q1), q0.max(q1))
        } else {
            (q0.min(q1), q0.max(q1), s0, s1)
        };
        closure_box(
            out,
            seed,
            frame,
            u0,
            u1,
            v0,
            v1,
            low.floor_y,
            top_y,
            low.floor,
            1,
            0.0,
            Some(surface_carrier_descriptor(
                seed.materials
                    .get(low.floor as usize)
                    .map(|material| material.form)
                    .unwrap_or(0),
                ARCH_FORM_FLOOR,
            )),
        );
    }
}

/// Choose at most one floor feature per wall side for console-bank dressing.
/// Repeated observed floor features in one region (e.g. the same obstacle
/// sampled twice) must not stamp overlapping console decks into each other;
/// the heaviest feature on each side owns the site.
fn console_bank_features_by_side<'a>(
    features: &[&'a SeedFeature],
    bank_side: f32,
) -> Vec<(f32, &'a SeedFeature)> {
    let mut chosen: [Option<(f32, &'a SeedFeature)>; 2] = [None, None];
    for feature in features {
        let side = if feature.anchor[0].abs() > 0.05 {
            feature.anchor[0].signum()
        } else {
            bank_side
        };
        let slot = if side > 0.0 { 1 } else { 0 };
        let replace = match chosen[slot] {
            None => true,
            Some((_, best)) => feature.weight > best.weight,
        };
        if replace {
            chosen[slot] = Some((side, *feature));
        }
    }
    let mut out = Vec::new();
    for entry in chosen.into_iter().flatten() {
        out.push(entry);
    }
    out
}

/// Maximum inward depth for a console bank against its wall: bounded by the
/// room width so a feature-driven cabinet never reaches the opposite wall.
fn console_bank_depth_limit(width: f32) -> f32 {
    (width - 0.30).clamp(0.30, 1.06)
}

/// Portal openings on a node's side walls, as (side, v0, v1) spans. Console
/// banks on a u wall must clear these so a doorway is never sealed by a pylon.
fn console_bank_portal_spans(
    plan: &RegionComplexPlan,
    portal_builds: &[Option<PortalBuild>],
    node_index: usize,
    node: &RegionComplexNode,
) -> Vec<(f32, f32, f32)> {
    let mut spans = Vec::new();
    for edge in &plan.edges {
        if edge.a != node_index && edge.b != node_index {
            continue;
        }
        let Some(portal) = portal_builds.get(edge.id).copied().flatten() else {
            continue;
        };
        if portal.axis != 0 {
            continue;
        }
        let side = if portal.boundary >= node.u_center {
            1.0
        } else {
            -1.0
        };
        spans.push((side, portal.o0, portal.o1));
    }
    spans
}

/// Fit a console bank of `bank_len` near `desired_v` in the free wall intervals
/// left by portal openings on the same side. Returns the shifted center and
/// possibly shortened length, or None when no clear span can hold a cabinet.
fn console_bank_site_with_portals(
    f0: f32,
    f1: f32,
    desired_v: f32,
    bank_len: f32,
    side: f32,
    portal_spans: &[(f32, f32, f32)],
) -> Option<(f32, f32)> {
    let mut free = vec![(f0 + 0.20, f1 - 0.20)];
    for &(portal_side, o0, o1) in portal_spans {
        if portal_side * side < 0.0 {
            continue;
        }
        let cut0 = o0 - 0.25;
        let cut1 = o1 + 0.25;
        let mut next = Vec::new();
        for (lo, hi) in free {
            if cut1 <= lo || cut0 >= hi {
                next.push((lo, hi));
                continue;
            }
            if cut0 > lo {
                next.push((lo, cut0));
            }
            if cut1 < hi {
                next.push((cut1, hi));
            }
        }
        free = next;
    }
    let mut best: Option<(f32, f32, f32)> = None;
    for (lo, hi) in free {
        let span = hi - lo;
        if span < 1.10 {
            continue;
        }
        let len = bank_len.min(span);
        let lower = lo + 0.5 * len;
        let upper = hi - 0.5 * len;
        let center = if lower <= upper {
            desired_v.clamp(lower, upper)
        } else {
            0.5 * (lo + hi)
        };
        let distance = (center - desired_v).abs();
        if best.is_none_or(|(best_distance, _, _)| distance < best_distance) {
            best = Some((distance, center, len));
        }
    }
    best.map(|(_, center, len)| (center, len))
}

/// Fit a wall-attached span within free intervals left by obstacles (pilaster
/// or portal projections), shrinking only when the free interval is narrower
/// than the requested span. Returns (center, fitted length).
fn wall_clear_site(
    lo: f32,
    hi: f32,
    desired_v: f32,
    span_len: f32,
    obstacles: &[(f32, f32)],
) -> Option<(f32, f32)> {
    if hi <= lo + 1.0e-4 {
        return None;
    }
    let mut free = vec![(lo, hi)];
    for &(cut0, cut1) in obstacles {
        let mut next = Vec::new();
        for (f0, f1) in free {
            if cut1 <= f0 || cut0 >= f1 {
                next.push((f0, f1));
                continue;
            }
            if cut0 > f0 {
                next.push((f0, cut0));
            }
            if cut1 < f1 {
                next.push((cut1, f1));
            }
        }
        free = next;
    }
    let mut best: Option<(f32, f32, f32)> = None;
    for (f0, f1) in free {
        let span = f1 - f0;
        if span <= 1.0e-4 {
            continue;
        }
        let len = span_len.min(span);
        let lower = f0 + 0.5 * len;
        let upper = f1 - 0.5 * len;
        let center = if lower <= upper {
            desired_v.clamp(lower, upper)
        } else {
            0.5 * (f0 + f1)
        };
        let distance = (center - desired_v).abs();
        if best.is_none_or(|(best_distance, _, _)| distance < best_distance) {
            best = Some((distance, center, len));
        }
    }
    best.map(|(_, center, len)| (center, len))
}

fn inferred_surface_closure(
    seed: &ImplicateSeed,
    options: UnfoldOptions,
    frame: &SeedFrame,
) -> Vec<ArchQuad> {
    inferred_surface_closure_impl(seed, options, frame, false, None).0
}

/// Inferred closure plus each region's own observed feature records projected
/// onto that region's walls/floor/ceiling. Features never tile across
/// regions.
fn inferred_surface_closure_with_features(
    seed: &ImplicateSeed,
    options: UnfoldOptions,
    frame: &SeedFrame,
    include_features: bool,
) -> (Vec<ArchQuad>, usize, ClosureReport) {
    inferred_surface_closure_impl(seed, options, frame, include_features, None)
}

/// Inferred closure extended only into unobserved slots: nodes owned by the
/// observed carrier are skipped (shell, details, portals, inferred features),
/// leaving one carrier authority per spatial node.
fn inferred_surface_closure_for_unobserved_nodes(
    seed: &ImplicateSeed,
    options: UnfoldOptions,
    frame: &SeedFrame,
    include_features: bool,
    observed_nodes: &[bool],
) -> (Vec<ArchQuad>, usize, ClosureReport) {
    inferred_surface_closure_impl(
        seed,
        options,
        frame,
        include_features,
        Some(observed_nodes),
    )
}

/// Exact plane-intersection shell for one `RegionComplexNode` (X6.2):
/// for each inward room face (`-u/+u/-v/+v/floor[/ceiling]`), pick the best
/// fitted `PlaneFit` whose centroid falls inside the node and clip that plane
/// against the four perpendicular node boundaries (P_i ∧ P_j) into one large
/// watertight `Observed` + `SeedContact` quad instead of fragmented voxel
/// patches.
pub fn observed_node_shell_quads(
    seed: &ImplicateSeed,
    frame: &SeedFrame,
    node: &RegionComplexNode,
    planes: &[crate::plane_fit::PlaneFit],
    sample_materials: &[u16],
) -> Vec<ArchQuad> {
    use std::collections::BTreeMap;
    let n_u = closure_n_u(frame);
    let n_v = closure_n_v(frame);
    let neg_u = closure_scale(n_u, -1.0);
    let neg_v = closure_scale(n_v, -1.0);
    let pad = 0.50f32;
    let (u0, u1, v0, v1, y0, y1) = (
        node.u0, node.u1, node.v0, node.v1, node.floor_y, node.ceil_y,
    );
    let center_room = closure_wp(frame, node.u_center, node.v_mid, 0.5 * (y0 + y1));
    // (inward_dir, role, free_axis: 0=u, 1=v, 2=y, lo, hi, tangent_a_min, tangent_a_max, tangent_b_min, tangent_b_max)
    let mut faces: Vec<([f32; 3], u32, usize)> = vec![
        (n_u, 10, 0),
        (neg_u, 10, 0),
        (n_v, 10, 1),
        (neg_v, 10, 1),
        ([0.0, 1.0, 0.0], 1, 2),
    ];
    if node.has_ceiling {
        faces.push(([0.0, -1.0, 0.0], 3, 2));
    }
    let dot3 = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let wp = |u: f32, v: f32, y: f32| closure_wp(frame, u, v, y);
    let mut out = Vec::new();
    for (want_inward, role, free_axis) in faces {
        let best = planes
            .iter()
            .filter_map(|plane| {
                let cu = dot3(plane.centroid, n_u);
                let cv = dot3(plane.centroid, n_v);
                let cy = plane.centroid[1];
                if cu < u0 - pad
                    || cu > u1 + pad
                    || cv < v0 - pad
                    || cv > v1 + pad
                    || cy < y0 - pad
                    || cy > y1 + pad
                {
                    return None;
                }
                let mut n = plane.normal;
                let mut d = plane.offset;
                let to_center = [
                    center_room[0] - plane.centroid[0],
                    center_room[1] - plane.centroid[1],
                    center_room[2] - plane.centroid[2],
                ];
                if dot3(n, to_center) < 0.0 {
                    n = [-n[0], -n[1], -n[2]];
                    d = -d;
                }
                let align = dot3(n, want_inward);
                (align >= 0.70).then_some((plane, n, d, align * plane.inliers.len() as f32))
            })
            .max_by(|a, b| a.3.total_cmp(&b.3));
        let Some((plane, normal, offset, _score)) = best else {
            continue;
        };
        let solve_corner = |u_val: f32, v_val: f32, y_val: f32| -> [f32; 3] {
            match free_axis {
                0 => {
                    let base = wp(0.0, v_val, y_val);
                    let denom = dot3(normal, n_u);
                    let u_hit = if denom.abs() > 1.0e-3 {
                        (-(dot3(normal, base) + offset) / denom).clamp(u0 - pad, u1 + pad)
                    } else if dot3(want_inward, n_u) > 0.0 {
                        u0
                    } else {
                        u1
                    };
                    wp(u_hit, v_val, y_val)
                }
                1 => {
                    let base = wp(u_val, 0.0, y_val);
                    let denom = dot3(normal, n_v);
                    let v_hit = if denom.abs() > 1.0e-3 {
                        (-(dot3(normal, base) + offset) / denom).clamp(v0 - pad, v1 + pad)
                    } else if dot3(want_inward, n_v) > 0.0 {
                        v0
                    } else {
                        v1
                    };
                    wp(u_val, v_hit, y_val)
                }
                _ => {
                    let base = wp(u_val, v_val, 0.0);
                    let denom = normal[1];
                    let y_hit = if denom.abs() > 1.0e-3 {
                        (-(dot3(normal, base) + offset) / denom).clamp(y0 - pad, y1 + pad)
                    } else if want_inward[1] > 0.0 {
                        y0
                    } else {
                        y1
                    };
                    wp(u_val, v_val, y_hit)
                }
            }
        };
        let raw_corners = match free_axis {
            0 => [
                solve_corner(0.0, v0, y0),
                solve_corner(0.0, v1, y0),
                solve_corner(0.0, v1, y1),
                solve_corner(0.0, v0, y1),
            ],
            1 => [
                solve_corner(u0, 0.0, y0),
                solve_corner(u1, 0.0, y0),
                solve_corner(u1, 0.0, y1),
                solve_corner(u0, 0.0, y1),
            ],
            _ => [
                solve_corner(u0, v0, 0.0),
                solve_corner(u1, v0, 0.0),
                solve_corner(u1, v1, 0.0),
                solve_corner(u0, v1, 0.0),
            ],
        };
        let corners = oriented_quad(raw_corners, normal);
        let mut counts: BTreeMap<u16, usize> = BTreeMap::new();
        for &si in &plane.inliers {
            if let Some(&mat) = sample_materials.get(si) {
                *counts.entry(mat).or_default() += 1;
            }
        }
        let material = counts
            .into_iter()
            .max_by(|a, b| a.1.cmp(&b.1).then_with(|| b.0.cmp(&a.0)))
            .map(|(m, _)| m)
            .unwrap_or(node.wall);
        let mat_rec = seed
            .materials
            .get(material as usize)
            .copied()
            .unwrap_or(crate::implicate::SeedMaterial {
                albedo: [0.5, 0.5, 0.5],
                roughness: 0.75,
                form: 0,
                weight: 1.0,
            });
        let provenance = ProvenanceRecord::new(Origin::Observed, ProducerRelation::SeedContact, 1);
        let spatial = closure_support_spatial(node, normal);
        let surface = arch_surface_form_spatial(
            material,
            role,
            mat_rec.form,
            None,
            mat_rec.albedo,
            mat_rec.roughness,
            0.0,
            0.0,
            0.0,
            spatial,
            provenance,
        );
        out.push(ArchQuad {
            corners,
            normal,
            color: surface.albedo,
            emission: surface.emission,
            role,
            material,
            roughness: surface.roughness,
            metallic: surface.metallic,
            form_scale: surface.form_scale,
            form: surface.form,
            spatial,
            provenance: surface.provenance,
        });
    }
    out
}

/// Extract watertight plane-intersection observed shell quads across a seed's
/// `RegionComplexPlan` using `plane_fit::fit_planes` over fine observed atoms.
/// Returns `(quads, observed_flags)` aligned with `plan.nodes`.
pub fn observed_shell_quads_for_world(
    seed: &ImplicateSeed,
    options: UnfoldOptions,
    origin: [f32; 3],
    high: [f32; 3],
) -> Result<(Vec<ArchQuad>, Vec<bool>), String> {
    let frame = derive_seed_frame(seed, options, origin, high);
    let Some(plan) = region_complex_plan_for_frame(seed, &frame) else {
        return Ok((Vec::new(), Vec::new()));
    };
    let mut samples = Vec::new();
    let mut sample_materials = Vec::new();
    for atom in &seed.atoms {
        if atom.provenance != Origin::Observed
            || atom.scale != 0
            || atom.observations == 0
            || observed_atom_is_open(atom)
            || atom.position.iter().any(|v| !v.is_finite())
        {
            continue;
        }
        samples.push(crate::plane_fit::PlaneSample {
            xyz: atom.position,
            normal: Some(atom.plane.normal),
            sigma: atom.residual.max(0.0),
        });
        sample_materials.push(atom.material);
    }
    if samples.len() < OBSERVED_SURFACE_MIN_INLIERS {
        return Ok((Vec::new(), vec![false; plan.nodes.len()]));
    }
    let scale = seed.support_cell.max(1.0e-4);
    let noise = seed.stats().plane_rms_median.max(0.0);
    let plane_tol = (scale * 0.05).max(noise * 1.5);
    let fit_opts = crate::plane_fit::PlaneFitOptions {
        inlier_tol_m: plane_tol,
        sigma_scale: 2.5,
        min_inliers: OBSERVED_SURFACE_MIN_INLIERS,
        max_planes: OBSERVED_SURFACE_MAX_PLANES,
        trials: OBSERVED_SURFACE_RANSAC_TRIALS,
        seed: OBSERVED_SURFACE_RANSAC_SEED,
    };
    let planes = crate::plane_fit::fit_planes(&samples, &fit_opts)?;
    let mut quads = Vec::new();
    let mut owned = Vec::with_capacity(plan.nodes.len());
    for node in &plan.nodes {
        let node_quads = observed_node_shell_quads(seed, &frame, node, &planes, &sample_materials);
        let min_faces = if node.has_ceiling { 4 } else { 3 };
        if node_quads.len() >= min_faces {
            owned.push(true);
            quads.extend(node_quads);
        } else {
            owned.push(false);
        }
    }
    Ok((quads, owned))
}

/// A region node is observed-owned when measured observed contact area inside
/// its shell reaches `OBSERVED_NODE_MIN_SHELL_FRACTION` of the shell area.
fn observed_node_ownership<'a>(
    frame: &SeedFrame,
    plan: &RegionComplexPlan,
    observed: impl Iterator<Item = &'a ArchQuad>,
    voxel: f32,
) -> Vec<bool> {
    use std::collections::{BTreeMap, BTreeSet};
    let quad_area = |q: &ArchQuad| -> f32 {
        let c = q.corners;
        let e1 = [c[1][0] - c[0][0], c[1][1] - c[0][1], c[1][2] - c[0][2]];
        let e2 = [c[3][0] - c[0][0], c[3][1] - c[0][1], c[3][2] - c[0][2]];
        let cr = [
            e1[1] * e2[2] - e1[2] * e2[1],
            e1[2] * e2[0] - e1[0] * e2[2],
            e1[0] * e2[1] - e1[1] * e2[0],
        ];
        (cr[0] * cr[0] + cr[1] * cr[1] + cr[2] * cr[2]).sqrt()
    };
    let quads: Vec<&ArchQuad> = observed.collect();
    let mut areas = vec![0.0f32; plan.nodes.len()];
    let mut quad_counts = vec![0usize; plan.nodes.len()];
    let mut voxels: Vec<BTreeMap<[i32; 3], BTreeSet<usize>>> =
        (0..plan.nodes.len()).map(|_| BTreeMap::new()).collect();
    let voxel = voxel.max(1.0e-3);
    let node_of = |center: [f32; 3]| -> Option<usize> {
        let u = center[0] * frame.axis_u[0] + center[2] * frame.axis_u[2];
        let v = center[0] * frame.axis_v[0] + center[2] * frame.axis_v[2];
        plan.nodes.iter().position(|node| {
            u >= node.u0
                && u <= node.u1
                && v >= node.v0
                && v <= node.v1
                && center[1] >= node.floor_y
                && center[1] <= node.ceil_y
        })
    };
    for (quad_index, quad) in quads.iter().enumerate() {
        let center = [
            quad.corners.iter().map(|p| p[0]).sum::<f32>() * 0.25,
            quad.corners.iter().map(|p| p[1]).sum::<f32>() * 0.25,
            quad.corners.iter().map(|p| p[2]).sum::<f32>() * 0.25,
        ];
        let Some(node_index) = node_of(center) else {
            continue;
        };
        areas[node_index] += quad_area(quad);
        quad_counts[node_index] += 1;
        let c = quad.corners;
        for su in [0.1f32, 0.5, 0.9] {
            for sv in [0.1f32, 0.5, 0.9] {
                let a = (1.0 - su) * (1.0 - sv);
                let b = su * (1.0 - sv);
                let cc = su * sv;
                let d = (1.0 - su) * sv;
                let point = [
                    c[0][0] * a + c[1][0] * b + c[2][0] * cc + c[3][0] * d,
                    c[0][1] * a + c[1][1] * b + c[2][1] * cc + c[3][1] * d,
                    c[0][2] * a + c[1][2] * b + c[2][2] * cc + c[3][2] * d,
                ];
                let key = [
                    (point[0] / voxel).floor() as i32,
                    (point[1] / voxel).floor() as i32,
                    (point[2] / voxel).floor() as i32,
                ];
                voxels[node_index]
                    .entry(key)
                    .or_default()
                    .insert(quad_index);
            }
        }
    }
    plan.nodes
        .iter()
        .enumerate()
        .map(|(index, node)| {
            let shell = 2.0
                * (node.width * node.length
                    + node.width * node.height
                    + node.length * node.height);
            let occupied = voxels[index].len();
            let conflict = voxels[index]
                .values()
                .filter(|owners| owners.len() > 1)
                .count();
            let conflict_fraction = if occupied > 0 {
                conflict as f32 / occupied as f32
            } else {
                0.0
            };
            let mean_quad_area = if quad_counts[index] > 0 {
                areas[index] / quad_counts[index] as f32
            } else {
                0.0
            };
            shell > 0.0
                && areas[index] >= shell * OBSERVED_NODE_MIN_SHELL_FRACTION
                && mean_quad_area >= OBSERVED_NODE_MIN_MEAN_QUAD_AREA_M2
                && conflict_fraction <= OBSERVED_NODE_MAX_SUPPORT_CONFLICT
        })
        .collect()
}

/// Clamp within a room span `[f0 + margin, f1 - margin]`, falling back to
/// the span midpoint when the margins meet, cross, or round past each other.
/// `f32::clamp` panics on reversed bounds, which a narrow observed room can
/// hit by one ULP at the margin boundary.
fn room_span_clamp(value: f32, f0: f32, f1: f32, margin: f32) -> f32 {
    let lo = f0 + margin;
    let hi = f1 - margin;
    if lo <= hi {
        value.clamp(lo, hi)
    } else {
        0.5 * (f0 + f1)
    }
}

fn inferred_surface_closure_impl(
    seed: &ImplicateSeed,
    options: UnfoldOptions,
    frame: &SeedFrame,
    include_features: bool,
    observed_nodes: Option<&[bool]>,
) -> (Vec<ArchQuad>, usize, ClosureReport) {
    let Some(plan) = region_complex_plan_for_frame(seed, frame) else {
        return (Vec::new(), 0, ClosureReport::default());
    };
    inferred_surface_closure_on_plan(
        seed,
        options,
        frame,
        &plan,
        include_features,
        observed_nodes,
    )
}

fn closure_support_slot(normal: [f32; 3]) -> usize {
    // Support slot follows measured carrier orientation: up-facing floor,
    // down-facing ceiling/lamp, vertical wall/dressing.
    if normal[1] > 0.5 {
        0
    } else if normal[1] < -0.5 {
        2
    } else {
        1
    }
}

/// Support slot spatial form for a closure carrier role: floor/ceiling roles
/// take their own support, lamp quads take the ceiling when downward-facing
/// and the wall otherwise, and walls/trim/portals/dressing use the wall slot.
fn closure_support_spatial(
    node: &RegionComplexNode,
    normal: [f32; 3],
) -> Option<SpatialFormStats> {
    node.support_spatial[closure_support_slot(normal)]
}

/// Per-region measured luminance prior: source display-referred region light
/// (already stored on the observed world) weighted by region coverage, scaled
/// relative to the world mean. The albedo modulation keeps the inferred
/// closure's dark/bright region distribution faithful to the seed without
/// projecting observed pixels. Lamps stay full flux so dark rooms keep pools.
fn measured_region_luma_factors(seed: &ImplicateSeed) -> Vec<f32> {
    let Some(biome) = seed.biome.as_ref() else {
        return Vec::new();
    };
    let mut lumas: Vec<Option<f32>> = Vec::with_capacity(biome.regions.len());
    let mut sum = 0.0f64;
    let mut weight_sum = 0.0f64;
    for region in &biome.regions {
        let luma = region
            .detail
            .as_ref()
            .map(|detail| detail.measured_light[0])
            .filter(|luma| luma.is_finite() && *luma >= 0.0);
        lumas.push(luma);
        if let Some(luma) = luma {
            let weight = region.weight.max(0.0) as f64;
            if weight > 0.0 {
                sum += weight * luma as f64;
                weight_sum += weight;
            }
        }
    }
    if weight_sum <= 1.0e-6 || sum <= 1.0e-6 {
        return Vec::new();
    }
    let mean = (sum / weight_sum) as f32;
    lumas
        .into_iter()
        .map(|luma| {
            luma.map_or(1.0, |luma| (luma / mean).clamp(0.30, 2.75))
        })
        .collect()
}

fn scale_inferred_luminance(quads: &mut [ArchQuad], factor: f32) {
    if !factor.is_finite() || (factor - 1.0).abs() <= 1.0e-3 {
        return;
    }
    for quad in quads {
        if quad.role == 8 || quad.emission > 0.0 {
            continue;
        }
        for channel in &mut quad.color {
            *channel = (*channel * factor).clamp(0.0, 1.0);
        }
    }
}

fn luminance_of(rgb: [f32; 3]) -> f32 {
    0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2]
}

/// Consume the measured world-space support radiance (X6.4b) on inferred
/// closure quads: preserve each quad's luminance (already set by the measured
/// region light factor) while pulling its chromaticity toward the measured
/// wall/floor/ceiling radiance. Emissive/lamp carriers keep their own colour;
/// low-sample or dark measurements are ignored.
fn tint_inferred_support_radiance(
    quads: &mut [ArchQuad],
    radiance: &[Option<MeasuredRadiance>; 3],
) {
    for quad in quads {
        if quad.role == 8 || quad.emission > 0.0 {
            continue;
        }
        let slot = closure_support_slot(quad.normal);
        let Some(measured) = radiance[slot] else {
            continue;
        };
        if measured.samples < 32
            || !measured.luma_mean.is_finite()
            || measured.luma_mean < 0.03
            || measured
                .mean_rgb
                .iter()
                .any(|value| !value.is_finite() || *value <= 0.0)
        {
            continue;
        }
        let target_luma = luminance_of(measured.mean_rgb);
        let current_luma = luminance_of(quad.color);
        if target_luma <= 1.0e-4 || current_luma <= 1.0e-4 {
            continue;
        }
        let mut target = [
            (measured.mean_rgb[0] / target_luma).clamp(0.25, 2.75),
            (measured.mean_rgb[1] / target_luma).clamp(0.25, 2.75),
            (measured.mean_rgb[2] / target_luma).clamp(0.25, 2.75),
        ];
        let norm = luminance_of(target).max(1.0e-4);
        for channel in &mut target {
            *channel /= norm;
        }
        let weight = (measured.samples as f32 / 1024.0).clamp(0.25, 0.65);
        for channel in 0..3 {
            let current = quad.color[channel] / current_luma;
            let mixed = current * (1.0 - weight) + target[channel] * weight;
            quad.color[channel] = (mixed * current_luma).clamp(0.0, 1.0);
        }
    }
}

/// Measured lamp chromaticity for a closure node: the node's most chromatic
/// measured support p-set carries the room's observed illumination hue, while
/// total lamp brightness stays on the seed lamp record. No hue is authored
/// per game or role.
fn measured_lamp_color(seed: &ImplicateSeed, node: &RegionComplexNode) -> [f32; 3] {
    let base = seed_lamp_color(seed);
    let base_luma = 0.2126 * base[0] + 0.7152 * base[1] + 0.0722 * base[2];
    let mut best = None;
    let mut best_spread = -1.0f32;
    for material in [node.wall, node.accent, node.floor, node.ceiling] {
        let Some(mat) = seed.materials.get(material as usize) else {
            continue;
        };
        let luma = 0.2126 * mat.albedo[0] + 0.7152 * mat.albedo[1] + 0.0722 * mat.albedo[2];
        if !luma.is_finite() || luma <= 1.0e-3 {
            continue;
        }
        let rgb = [
            mat.albedo[0] / luma,
            mat.albedo[1] / luma,
            mat.albedo[2] / luma,
        ];
        let spread = rgb[0].max(rgb[1]).max(rgb[2]) - rgb[0].min(rgb[1]).min(rgb[2]);
        if spread > best_spread {
            best_spread = spread;
            best = Some(rgb);
        }
    }
    let Some(mean) = best else {
        return base;
    };
    if base_luma <= 1.0e-4 {
        return base;
    }
    let peak = mean[0].max(mean[1]).max(mean[2]).max(1.0e-3);
    let neutral = [mean[0] / peak, mean[1] / peak, mean[2] / peak];
    let scale = base_luma
        / (0.2126 * neutral[0] + 0.7152 * neutral[1] + 0.0722 * neutral[2]).max(1.0e-4);
    [
        (neutral[0] * scale).clamp(0.0, 1.0),
        (neutral[1] * scale).clamp(0.0, 1.0),
        (neutral[2] * scale).clamp(0.0, 1.0),
    ]
}

fn inferred_surface_closure_on_plan(
    seed: &ImplicateSeed,
    options: UnfoldOptions,
    frame: &SeedFrame,
    plan: &RegionComplexPlan,
    include_features: bool,
    observed_nodes: Option<&[bool]>,
) -> (Vec<ArchQuad>, usize, ClosureReport) {
    let SeedFrame {
        axis_u,
        axis_v,
        mat_wall_dark,
        ..
    } = *frame;
    let wp = |u: f32, v: f32, y: f32| closure_wp(frame, u, v, y);
    let n_u = closure_n_u(frame);
    let n_v = closure_n_v(frame);
    let neg_u = closure_scale(n_u, -1.0);
    let neg_v = closure_scale(n_v, -1.0);
    let push_desc = |out: &mut Vec<ArchQuad>,
                     c: [[f32; 3]; 4],
                     normal: [f32; 3],
                     role: u32,
                     material: u16,
                     emission: f32,
                     descriptor: Option<u32>| {
        closure_emit(out, seed, c, normal, role, material, emission, descriptor);
    };
    let push_lamp = |out: &mut Vec<ArchQuad>,
                     c: [[f32; 3]; 4],
                     normal: [f32; 3],
                     material: u16,
                     emission: f32| {
        closure_emit_lamp(out, seed, c, normal, material, emission);
    };
    let mut out = Vec::new();
    let portal_builds = plan_portal_builds(plan, frame);
    let node_observed = |index: usize| {
        observed_nodes.is_some_and(|flags| flags.get(index).copied().unwrap_or(false))
    };
    let rib_material = mat_wall_dark;
    let lamp_material = plan.lamp_material;
    let feature_dressing = options.closure_dressing;
    let luma_factors = measured_region_luma_factors(seed);
    let node_luma_factor = |node: &RegionComplexNode| -> f32 {
        luma_factors.get(node.region).copied().unwrap_or(1.0)
    };

    for (node_index, node) in plan.nodes.iter().enumerate() {
        if node_observed(node_index) {
            continue;
        }
        let start = out.len();
        emit_node_shell_and_walls(&mut out, seed, frame, plan, node, &portal_builds);
        scale_inferred_luminance(&mut out[start..], node_luma_factor(node));
        tint_inferred_support_radiance(&mut out[start..], &node.support_radiance);
        for quad in &mut out[start..] {
            quad.spatial = closure_support_spatial(node, quad.normal);
        }
    }
    for edge in &plan.edges {
        if !edge.physical || node_observed(edge.a) || node_observed(edge.b) {
            continue;
        }
        let Some(portal) = portal_builds.get(edge.id).copied().flatten() else {
            continue;
        };
        let start = out.len();
        emit_portal_geometry(&mut out, seed, frame, plan, edge, &portal);
        let portal_factor = 0.5
            * (plan
                .nodes
                .get(edge.a)
                .map(&node_luma_factor)
                .unwrap_or(1.0)
                + plan
                    .nodes
                    .get(edge.b)
                    .map(&node_luma_factor)
                    .unwrap_or(1.0));
        scale_inferred_luminance(&mut out[start..], portal_factor);
        let spatial = plan
            .nodes
            .get(edge.b)
            .or_else(|| plan.nodes.get(edge.a))
            .and_then(|node| node.support_spatial[1]);
        for quad in &mut out[start..] {
            quad.spatial = spatial;
        }
    }

    let mut emitted_features = 0usize;
    for (node_index, node) in plan.nodes.iter().enumerate() {
        if node_observed(node_index) {
            continue;
        }
        let node_quad_start = out.len();
        // Door-form chambers carry the measured accent door and measured
        // feature carriers only; synthesized console/beam dressing would
        // occlude the door leaf.
        let door_form_node = seed
            .materials
            .get(node.wall as usize)
            .is_some_and(|material| material.form == 10);
        let feature_dressing = feature_dressing && !door_form_node;
        let theme = SeedRoom {
            wall: node.wall,
            accent: node.accent,
            floor: node.floor,
            ceiling: node.ceiling,
            weight: 0.0,
            width_scale: 1.0,
            depth_scale: 1.0,
            height_scale: 1.0,
            opening_share: node.aperture,
            neighbors: [u16::MAX; 4],
        };
        // A node whose observed region carries world-space support radiance
        // relabels its feature/object carriers InferredClosure; geometry and
        // dressing are always driven by the seed's own invariants.
        let measured_node = node.support_radiance.iter().any(Option::is_some);
        let k = node.k;
        let (u_lo, u_hi, f0, f1) = node_interior_bounds_for_node(plan, node);
        let v_mid = 0.5 * (f0 + f1);
        let hw = node.half_width;
        let cy = node.ceil_y;
        let floor_y = node.floor_y;
        let room_len = (f1 - f0).max(0.5);
        let room_h = node.height;
        let has_ceiling = node.has_ceiling;
        let room_observed_luminaire = node.observed_luminaire;
        let bank_side = node_pylon_side(seed, node);
        // One generic structural cross beam per ceilinged room.
        if feature_dressing && has_ceiling && room_h > 1.2 {
            let beam_depth = (room_h * 0.045).clamp(0.18, 0.36);
            let beam_y_bot = cy - beam_depth;
            let beam_half_v = (room_len * 0.045).clamp(0.18, 0.34);
            let bv0 = v_mid - beam_half_v;
            let bv1 = v_mid + beam_half_v;
            push_desc(&mut out, [wp(u_lo, bv0, beam_y_bot), wp(u_hi, bv0, beam_y_bot), wp(u_hi, bv1, beam_y_bot), wp(u_lo, bv1, beam_y_bot)], [0.0, -1.0, 0.0], 14, rib_material, 0.0, Some(ARCH_FORM_RIB));
            push_desc(&mut out, [wp(u_lo, bv0, beam_y_bot), wp(u_hi, bv0, beam_y_bot), wp(u_hi, bv0, cy), wp(u_lo, bv0, cy)], neg_v, 14, rib_material, 0.0, Some(ARCH_FORM_RIB));
            push_desc(&mut out, [wp(u_lo, bv1, beam_y_bot), wp(u_hi, bv1, beam_y_bot), wp(u_hi, bv1, cy), wp(u_lo, bv1, cy)], n_v, 14, rib_material, 0.0, Some(ARCH_FORM_RIB));
        }
        let floor_features: Vec<&SeedFeature> = node
            .features
            .iter()
            .filter_map(|&index| {
                seed.features
                    .get(index)
                    .filter(|feature| feature.support == 0)
            })
            .collect();
        let wall_features: Vec<&SeedFeature> = node
            .features
            .iter()
            .filter_map(|&index| {
                seed.features
                    .get(index)
                    .filter(|feature| feature.support == 1)
            })
            .collect();
        let mut placed_wall_spans: Vec<(f32, f32, f32)> = Vec::new();
        if feature_dressing {
            let max_bank_len = |feature: &SeedFeature| -> f32 {
                let extent_scale =
                    (0.80 + 2.4 * feature.half_extent[0].clamp(0.02, 0.20)).clamp(0.80, 1.25);
                let available_bank = (f1 - f0 - 0.8).max(0.8);
                ((room_len * 0.40).clamp(2.4, 3.5) * extent_scale)
                    .clamp(1.4, 3.8)
                    .min(available_bank)
            };
            let bank_v_for = |feature: &SeedFeature, bank_len: f32| -> f32 {
                let margin = bank_len * 0.5 + 0.25;
                room_span_clamp(
                    f0 + feature.anchor[1].clamp(0.18, 0.82) * room_len,
                    f0,
                    f1,
                    margin,
                )
            };
            let portal_spans =
                console_bank_portal_spans(plan, &portal_builds, node_index, node);
            // Floor features drive wall-attached console banks for every material
            // form. Remaining floor features on the same side drive low feature
            // plinths; with no floor feature the seed fabricates no furniture.
            let bank_features = console_bank_features_by_side(&floor_features, bank_side);
            let bank_ids: Vec<usize> = bank_features
                .iter()
                .map(|(_, f)| (*f as *const SeedFeature) as usize)
                .collect();
            if !bank_features.is_empty() {
                let bank_sites: Vec<(f32, f32, f32, u16, i32)> = bank_features
                    .into_iter()
                    .enumerate()
                    .map(|(slot, (side, f))| {
                        let bank_len = max_bank_len(f);
                        let v = bank_v_for(f, bank_len);
                        let accent = if (f.material as usize) < seed.materials.len() {
                            f.material
                        } else {
                            theme.accent
                        };
                        (v, bank_len, side, accent, k * 97 + 3 + slot as i32 * 7)
                    })
                    .collect();
                for (bank_v, bank_len, side, accent_mat, ordinal) in bank_sites {
                    let Some((bank_v, bank_len)) = console_bank_site_with_portals(
                        f0,
                        f1,
                        bank_v,
                        bank_len,
                        side,
                        &portal_spans,
                    ) else {
                        continue;
                    };
                    let bank_inward = -side;
                    let bank_wall_u = if side > 0.0 { u_hi } else { u_lo };
                    let depth_limit = console_bank_depth_limit((u_hi - u_lo).max(0.4));
                    let depth_scale = (depth_limit / 1.06).clamp(0.22, 1.0);
                    closure_console_bank(
                        &mut out,
                        seed,
                        frame,
                        bank_wall_u,
                        bank_inward,
                        bank_v,
                        bank_len,
                        floor_y,
                        cy,
                        rib_material,
                        accent_mat,
                        ordinal,
                        depth_scale,
                    );
                    placed_wall_spans.push((
                        side,
                        bank_v - 0.5 * bank_len,
                        bank_v + 0.5 * bank_len,
                    ));
                }
            }
            for feature in &floor_features {
                let id = (*feature as *const SeedFeature) as usize;
                if bank_ids.contains(&id) {
                    continue;
                }
                let side = if feature.anchor[0].abs() > 0.05 {
                    feature.anchor[0].signum()
                } else {
                    bank_side
                };
                let wall_u = if side > 0.0 { u_hi } else { u_lo };
                let inward = -side;
                let desired_v = f0 + feature.anchor[1].clamp(0.22, 0.78) * room_len;
                let requested_half_v = (room_len * 0.10).clamp(0.26, 0.44);
                let mut obstacles: Vec<(f32, f32)> = Vec::new();
                for &(portal_side, o0, o1) in &portal_spans {
                    if portal_side * side > 0.0 {
                        obstacles.push((o0 - 0.06, o1 + 0.06));
                    }
                }
                for &(placed_side, b0, b1) in &placed_wall_spans {
                    if placed_side * side > 0.0 {
                        obstacles.push((b0 - 0.06, b1 + 0.06));
                    }
                }
                let Some((pv, fitted_len)) = wall_clear_site(
                    f0 + 0.11,
                    f1 - 0.11,
                    desired_v,
                    requested_half_v * 2.0,
                    &obstacles,
                ) else {
                    continue;
                };
                if fitted_len < requested_half_v * 2.0 - 1.0e-4 {
                    continue;
                }
                let half_v = 0.5 * fitted_len;
                let depth = (hw * 0.22).clamp(0.32, 0.55);
                let u0 = wall_u;
                let u1 = wall_u + inward * depth;
                let (umin, umax) = if u0 <= u1 { (u0, u1) } else { (u1, u0) };
                let wall_face = if inward > 0.0 {
                    CLOSURE_BOX_FACE_NEG_U
                } else {
                    CLOSURE_BOX_FACE_POS_U
                };
                let faces = CLOSURE_BOX_FACES_ALL & !wall_face & !CLOSURE_BOX_FACE_BOTTOM;
                closure_box_masked(
                    &mut out,
                    seed,
                    frame,
                    umin,
                    umax,
                    pv - half_v,
                    pv + half_v,
                    floor_y,
                    floor_y + 0.72,
                    theme.wall,
                    10,
                    0.0,
                    faces,
                    Some(wall_carrier_descriptor(
                        seed.materials
                            .get(theme.wall as usize)
                            .map(|material| material.form)
                            .unwrap_or(0),
                    )),
                );
                let front_u = wall_u + inward * (depth + 0.004);
                let bn = closure_scale(n_u, inward);
                push_desc(
                    &mut out,
                    [
                        wp(front_u, pv - half_v * 0.65, floor_y + 0.12),
                        wp(front_u, pv + half_v * 0.65, floor_y + 0.12),
                        wp(front_u, pv + half_v * 0.65, floor_y + 0.62),
                        wp(front_u, pv - half_v * 0.65, floor_y + 0.62),
                    ],
                    bn,
                    15,
                    feature.material,
                    0.0,
                    Some(ARCH_FORM_ACCENT),
                );
                placed_wall_spans.push((side, pv - half_v, pv + half_v));
            }
            // Wall features drive banner + emblem dressing for every material form;
            // only portals and already placed spans are obstacles.
            if !wall_features.is_empty() {
                let obstacles_for_side =
                    |side: f32, pad: f32, placed: &[(f32, f32, f32)]| -> Vec<(f32, f32)> {
                        let mut obstacles: Vec<(f32, f32)> = Vec::new();
                        for &(portal_side, o0, o1) in &portal_spans {
                            if portal_side * side > 0.0 {
                                obstacles.push((o0 - pad, o1 + pad));
                            }
                        }
                        for &(placed_side, b0, b1) in placed {
                            if placed_side * side > 0.0 {
                                obstacles.push((b0 - pad, b1 + pad));
                            }
                        }
                        obstacles
                    };
                let is_screen_feature = |f: &SeedFeature| -> bool {
                    seed.materials
                        .get(f.material as usize)
                        .is_none_or(|m| {
                            m.form == 0 || m.form == crate::observed_level::MATERIAL_FORM_PANEL
                        })
                };
                // Form-unmeasured/panel wall features drive stacked monitor
                // displays; measured door/timber/other feature forms keep the
                // portal-safe banner/emblem dressing.
                for (slot, feature) in wall_features.iter().enumerate() {
                    if !is_screen_feature(feature) {
                        continue;
                    }
                    let side = if feature.anchor[0] >= 0.0 { 1.0 } else { -1.0 };
                    let desired_v =
                        f0 + (0.5 + feature.anchor[0].clamp(-0.35, 0.35) * 0.85) * room_len;
                    let obstacles = obstacles_for_side(side, 0.06, &placed_wall_spans);
                    let Some((stack_v, stack_len)) =
                        wall_clear_site(f0 + 0.30, f1 - 0.30, desired_v, 1.06, &obstacles)
                    else {
                        continue;
                    };
                    if stack_len < 1.06 - 1.0e-4 {
                        continue;
                    }
                    placed_wall_spans.push((side, stack_v - 0.5 * stack_len, stack_v + 0.5 * stack_len));
                    let stack_wall_u = if side > 0.0 { u_hi } else { u_lo };
                    closure_monitor_stack(
                        &mut out,
                        seed,
                        frame,
                        stack_wall_u,
                        -side,
                        stack_v,
                        floor_y,
                        cy,
                        rib_material,
                        k * 101 + 7 + slot as i32 * 11,
                    );
                }
                let banner_sites: Vec<(f32, f32, u16)> = wall_features
                    .iter()
                    .filter(|f| !is_screen_feature(f))
                    .map(|f| {
                        let side = if f.anchor[0] >= 0.0 { 1.0 } else { -1.0 };
                        let v = f0 + (0.5 + f.anchor[0].clamp(-0.35, 0.35) * 0.85) * room_len;
                        let material = if (f.material as usize) < seed.materials.len() {
                            f.material
                        } else {
                            theme.accent
                        };
                        (v, side, material)
                    })
                    .collect();
                for (banner_v, side, banner_mat) in banner_sites {
                    let wall_u = if side > 0.0 { u_hi } else { u_lo };
                    let inward = -side;
                    let banner_half = (room_len * 0.12).clamp(0.22, 0.48);
                    let banner_h = (room_h * 0.22).clamp(0.45, 1.15);
                    let banner_y = floor_y + room_h * 0.45;
                    let bu = wall_u + inward * 0.020;
                    let bn = closure_scale(n_u, inward);
                    let obstacles = obstacles_for_side(side, 0.06, &placed_wall_spans);
                    let Some((banner_v, banner_len)) = wall_clear_site(
                        f0 + 0.28,
                        f1 - 0.28,
                        banner_v,
                        banner_half * 2.0,
                        &obstacles,
                    ) else {
                        continue;
                    };
                    let b0 = banner_v - 0.5 * banner_len;
                    let b1 = banner_v + 0.5 * banner_len;
                    if b1 - b0 > 0.25 {
                        placed_wall_spans.push((side, b0, b1));
                        push_desc(
                            &mut out,
                            [
                                wp(bu, b0, banner_y - banner_h),
                                wp(bu, b1, banner_y - banner_h),
                                wp(bu, b1, banner_y + banner_h),
                                wp(bu, b0, banner_y + banner_h),
                            ],
                            bn,
                            15,
                            banner_mat,
                            0.0,
                            Some(ARCH_FORM_ACCENT),
                        );
                        let ec = 0.5 * (b0 + b1);
                        let eh_u = ((b1 - b0) * 0.28).clamp(0.12, 0.28);
                        let eh_y = (banner_h * 0.28).clamp(0.16, 0.36);
                        let eu = bu + inward * 0.012;
                        push_desc(
                            &mut out,
                            [
                                wp(eu, ec - eh_u, banner_y - eh_y),
                                wp(eu, ec + eh_u, banner_y - eh_y),
                                wp(eu, ec + eh_u, banner_y + eh_y),
                                wp(eu, ec - eh_u, banner_y + eh_y),
                            ],
                            bn,
                            15,
                            theme.accent,
                            0.0,
                            Some(ARCH_FORM_ACCENT),
                        );
                    }
                }
            }
            // Ceiling features drive shallow recessed bezel frames at their
            // measured anchors; frames sit just below the ceiling and never
            // extend beyond the chamber interior.
            if has_ceiling {
                for &index in &node.features {
                    let Some(feature) = seed.features.get(index) else {
                        continue;
                    };
                    if feature.support != 2 {
                        continue;
                    }
                    let width = (u_hi - u_lo).max(0.2);
                    let u = node.u_center
                        + feature.anchor[0].clamp(-0.45, 0.45) * width * 0.80;
                    let v = room_span_clamp(
                        f0 + feature.anchor[1].clamp(0.05, 0.95) * room_len,
                        f0,
                        f1,
                        0.12,
                    );
                    let max_hu = (u - (u_lo + 0.06))
                        .min((u_hi - 0.06) - u)
                        .max(0.0);
                    let max_hv = (v - (f0 + 0.06))
                        .min((f1 - 0.06) - v)
                        .max(0.0);
                    let hu = (feature.half_extent[0].clamp(0.02, 0.45) * width)
                        .max(0.06)
                        .min(max_hu);
                    let hv = (feature.half_extent[1].clamp(0.02, 0.45) * room_len)
                        .max(0.06)
                        .min(max_hv);
                    if hu < 0.04 || hv < 0.04 {
                        continue;
                    }
                    let bw = (hu.min(hv) * 0.12).clamp(0.025, 0.06);
                    let y = cy - 0.025;
                    push_desc(
                        &mut out,
                        [
                            wp(u - hu, v - hv, y),
                            wp(u - hu + bw, v - hv, y),
                            wp(u - hu + bw, v + hv, y),
                            wp(u - hu, v + hv, y),
                        ],
                        [0.0, -1.0, 0.0],
                        14,
                        rib_material,
                        0.0,
                        Some(ARCH_FORM_RIB),
                    );
                    push_desc(
                        &mut out,
                        [
                            wp(u + hu - bw, v - hv, y),
                            wp(u + hu, v - hv, y),
                            wp(u + hu, v + hv, y),
                            wp(u + hu - bw, v + hv, y),
                        ],
                        [0.0, -1.0, 0.0],
                        14,
                        rib_material,
                        0.0,
                        Some(ARCH_FORM_RIB),
                    );
                    push_desc(
                        &mut out,
                        [
                            wp(u - hu + bw, v - hv, y),
                            wp(u + hu - bw, v - hv, y),
                            wp(u + hu - bw, v - hv + bw, y),
                            wp(u - hu + bw, v - hv + bw, y),
                        ],
                        [0.0, -1.0, 0.0],
                        14,
                        rib_material,
                        0.0,
                        Some(ARCH_FORM_RIB),
                    );
                    push_desc(
                        &mut out,
                        [
                            wp(u - hu + bw, v + hv - bw, y),
                            wp(u + hu - bw, v + hv - bw, y),
                            wp(u + hu - bw, v + hv, y),
                            wp(u - hu + bw, v + hv, y),
                        ],
                        [0.0, -1.0, 0.0],
                        14,
                        rib_material,
                        0.0,
                        Some(ARCH_FORM_RIB),
                    );
                }
            }
        }
        // An observed ceiling luminaire only suppresses the inferred lamp when
        // that fixture can actually be projected; in an open-sky stone chamber
        // it is skipped, and suppressing inferred light too leaves the room
        // black.
        let observed_luminaire_projected = node.features.iter().any(|&index| {
            seed.features.get(index).is_some_and(|feature| {
                feature_is_luminaire(feature) && (feature.support != 2 || has_ceiling)
            })
        });
        let suppress_for_observed = room_observed_luminaire
            && (observed_luminaire_projected
                || !include_features
                || !options.feature_carriers);
        if !suppress_for_observed {
            let lamp_half_w = (room_len * INFERRED_LUMINAIRE_WIDTH_FRAC).clamp(0.14, 0.34);
            let lamp_half_h = (room_h * INFERRED_LUMINAIRE_HEIGHT_FRAC).clamp(0.14, 0.34);
            let lamp_y = floor_y + room_h * 0.58;
            let inset = 0.018;
            let v_side = f0 + room_len * 0.80;
            let portal_spans =
                console_bank_portal_spans(plan, &portal_builds, node_index, node);
            // Generic side-wall luminaires are an open/underdetermined-space
            // fallback; roofed rooms use observed luminaires or ceiling fixtures.
            for (wall_u, inward, wall_side) in if !has_ceiling {
                vec![(u_lo, 1.0f32, -1.0f32), (u_hi, -1.0f32, 1.0f32)]
            } else {
                Vec::new()
            } {
                let mut obstacles: Vec<(f32, f32)> = Vec::new();
                for &(portal_side, o0, o1) in &portal_spans {
                    if portal_side * wall_side > 0.0 {
                        obstacles.push((o0 - 0.08, o1 + 0.08));
                    }
                }
                for &(banner_side, b0, b1) in &placed_wall_spans {
                    if banner_side * wall_side > 0.0 {
                        obstacles.push((b0 - 0.08, b1 + 0.08));
                    }
                }
                let Some((lamp_v, lamp_len)) = wall_clear_site(
                    f0 + 0.10,
                    f1 - 0.10,
                    v_side,
                    lamp_half_w * 2.0,
                    &obstacles,
                ) else {
                    continue;
                };
                if lamp_len < lamp_half_w * 2.0 - 1.0e-4 {
                    continue;
                }
                let v0l = lamp_v - lamp_half_w;
                let v1l = lamp_v + lamp_half_w;
                let y0 = lamp_y - lamp_half_h;
                let y1 = lamp_y + lamp_half_h;
                let lamp_u = wall_u + inward * inset;
                let lamp_normal = closure_scale(n_u, inward);
                push_lamp(&mut out, [wp(lamp_u, v0l, y0), wp(lamp_u, v1l, y0), wp(lamp_u, v1l, y1), wp(lamp_u, v0l, y1)], lamp_normal, lamp_material, INFERRED_LUMINAIRE_EMISSION);
            }
            if has_ceiling {
                let ceil_half_u = (hw * 0.12).clamp(0.22, 0.46);
                let ceil_half_v = (room_len * 0.07).clamp(0.22, 0.42);
                let frac = if node.k % 2 == 0 { 0.32f32 } else { 0.68f32 };
                let v_lamp = f0 + room_len * frac;
                if v_lamp >= f0 + ceil_half_v && v_lamp <= f1 - ceil_half_v {
                    let suspend = (room_h * 0.10).clamp(0.60, 1.10);
                    let lamp_quad_y = cy - suspend;
                    push_lamp(
                        &mut out,
                        [
                            wp(node.u_center - ceil_half_u, v_lamp - ceil_half_v, lamp_quad_y),
                            wp(node.u_center + ceil_half_u, v_lamp - ceil_half_v, lamp_quad_y),
                            wp(node.u_center + ceil_half_u, v_lamp + ceil_half_v, lamp_quad_y),
                            wp(node.u_center - ceil_half_u, v_lamp + ceil_half_v, lamp_quad_y),
                        ],
                        [0.0, -1.0, 0.0],
                        lamp_material,
                        INFERRED_CEILING_LUMINAIRE_EMISSION,
                    );
                    let stem = 0.065f32;
                    let su0 = node.u_center - stem;
                    let su1 = node.u_center + stem;
                    let sv0 = v_lamp - stem;
                    let sv1 = v_lamp + stem;
                    let sy0 = lamp_quad_y + 0.03;
                    let sy1 = cy;
                    push_desc(&mut out, [wp(su0, sv0, sy0), wp(su1, sv0, sy0), wp(su1, sv0, sy1), wp(su0, sv0, sy1)], neg_v, 14, rib_material, 0.0, Some(ARCH_FORM_RIB));
                    push_desc(&mut out, [wp(su0, sv1, sy0), wp(su1, sv1, sy0), wp(su1, sv1, sy1), wp(su0, sv1, sy1)], n_v, 14, rib_material, 0.0, Some(ARCH_FORM_RIB));
                    push_desc(&mut out, [wp(su0, sv0, sy0), wp(su0, sv1, sy0), wp(su0, sv1, sy1), wp(su0, sv0, sy1)], neg_u, 14, rib_material, 0.0, Some(ARCH_FORM_RIB));
                    push_desc(&mut out, [wp(su1, sv0, sy0), wp(su1, sv1, sy0), wp(su1, sv1, sy1), wp(su1, sv0, sy1)], n_u, 14, rib_material, 0.0, Some(ARCH_FORM_RIB));
                }
            }
        }
        // Measured support-radiance law (X6.4b): when the observed ceiling is
        // materially brighter and more varied than the observed wall, the
        // source scene has a luminous/reflective ceiling field (light grids,
        // skylit panels, bright coffers). Emit inferred ceiling light panels
        // whose layout and emission follow measured ceiling/wall contrast
        // instead of only one fixed pendant.
        if has_ceiling {
            if let (Some(ceil), Some(wall)) = (node.support_radiance[2], node.support_radiance[1])
            {
                if let Some(emission) = measured_ceiling_emission(ceil, wall) {
                    let cols = (((u_hi - u_lo) / 2.2).round() as i32).clamp(1, 3) as usize;
                    let rows = ((f1 - f0) / 1.8).round().clamp(1.0, 4.0) as usize;
                    let margin_u = (u_hi - u_lo) * 0.12;
                    let margin_v = (f1 - f0) * 0.08;
                    let span_u = (u_hi - u_lo - 2.0 * margin_u).max(0.2);
                    let span_v = (f1 - f0 - 2.0 * margin_v).max(0.2);
                    let cell_u = span_u / cols as f32;
                    let cell_v = span_v / rows as f32;
                    let gap_u = (cell_u * 0.18).clamp(0.04, 0.20);
                    let gap_v = (cell_v * 0.18).clamp(0.04, 0.20);
                    let panel_y = cy - 0.02;
                    for row in 0..rows {
                        for col in 0..cols {
                            let pu0 = u_lo + margin_u + col as f32 * cell_u + gap_u * 0.5;
                            let pu1 =
                                u_lo + margin_u + (col + 1) as f32 * cell_u - gap_u * 0.5;
                            let pv0 = f0 + margin_v + row as f32 * cell_v + gap_v * 0.5;
                            let pv1 =
                                f0 + margin_v + (row + 1) as f32 * cell_v - gap_v * 0.5;
                            if pu1 > pu0 + 0.05 && pv1 > pv0 + 0.05 {
                                push_lamp(
                                    &mut out,
                                    [
                                        wp(pu0, pv0, panel_y),
                                        wp(pu1, pv0, panel_y),
                                        wp(pu1, pv1, panel_y),
                                        wp(pu0, pv1, panel_y),
                                    ],
                                    [0.0, -1.0, 0.0],
                                    lamp_material,
                                    emission,
                                );
                            }
                        }
                    }
                }
            }
        }
        if include_features && options.feature_carriers {
            let room_len = (f1 - f0).max(0.5);
            let width = (u_hi - u_lo).max(0.5);
            let height = (cy - floor_y).max(0.5);
            let carrier_bounds = CarrierEnvelope {
                axis_u: frame.axis_u,
                axis_v: frame.axis_v,
                u_min: u_lo,
                u_max: u_hi,
                v_min: f0,
                v_max: f1,
                y_min: floor_y,
                y_max: cy,
            };
            let mut used_objects = vec![
                false;
                seed.biome.as_ref().map_or(0, |biome| biome.objects.len())
            ];
            let mut sites: Vec<(SeedFeature, Option<usize>)> = Vec::new();
            for &feature_index in &node.features {
                let Some(feature) = seed.features.get(feature_index) else {
                    continue;
                };
                let object_index = match_feature_biome_object_index(
                    seed,
                    feature,
                    node.region,
                    &mut used_objects,
                );
                let mut site = *feature;
                if measured_node {
                    // Measured-world closure carriers live on inferred
                    // architecture: label them InferredClosure and never
                    // inherit observed origin.
                    site.provenance = ProvenanceRecord::inferred_closure(0);
                }
                sites.push((site, object_index));
            }
            if let Some(biome) = seed.biome.as_ref() {
                for &object_index in &node.objects {
                    if used_objects.get(object_index).copied().unwrap_or(true) {
                        continue;
                    }
                    let Some(object) = biome.objects.get(object_index) else {
                        continue;
                    };
                    if !world_surface_biome_object(object)
                        || object.region as usize != node.region
                    {
                        continue;
                    }
                    used_objects[object_index] = true;
                    sites.push((
                        SeedFeature {
                            room: node.region as u16,
                            support: object.support,
                            material: object.material,
                            anchor: object.anchor,
                            half_extent: object.half_extent,
                            emission: object.emission,
                            weight: object.weight,
                            provenance: if measured_node {
                                ProvenanceRecord::inferred_closure(0)
                            } else {
                                object.provenance
                            },
                        },
                        Some(object_index),
                    ));
                }
            }
            let fallback_material = SeedMaterial {
                albedo: [0.45; 3],
                roughness: 0.75,
                form: 0,
                weight: 0.0,
            };
            for (feature, object_index) in sites {
                let object = object_index
                    .and_then(|index| seed.biome.as_ref()?.objects.get(index));
                let material = seed
                    .materials
                    .get(feature.material as usize)
                    .unwrap_or(&fallback_material);
                let luminaire = feature_is_luminaire(&feature);
                let role = if luminaire { 8 } else { 6 };
                let anchor_x = feature.anchor[0].clamp(-0.5, 0.5);
                let anchor_v = feature.anchor[1].clamp(0.0, 1.0);
                let (center, normal, tangent_u, tangent_v, hu, hv) = match feature.support {
                    0 => {
                        let u = node.u_center + anchor_x * width * 0.8;
                        let v = room_span_clamp(f0 + anchor_v * room_len, f0, f1, 0.0);
                        (
                            wp(u, v, floor_y),
                            [0.0, 1.0, 0.0],
                            axis_u,
                            axis_v,
                            (feature.half_extent[0].clamp(0.02, 0.45) * width).max(0.02),
                            (feature.half_extent[1].clamp(0.02, 0.45) * room_len).max(0.02),
                        )
                    }
                    1 => {
                        let positive = feature.anchor[0] >= 0.0;
                        let u = if positive { u_hi } else { u_lo };
                        let v = room_span_clamp(
                            f0 + (0.5 + anchor_x * 0.85) * room_len,
                            f0,
                            f1,
                            0.20,
                        );
                        let y = floor_y + anchor_v * height;
                        let normal = if positive { neg_u } else { n_u };
                        (
                            wp(u, v, y),
                            normal,
                            axis_v,
                            [0.0, 1.0, 0.0],
                            (feature.half_extent[0].clamp(0.02, 0.45) * room_len).max(0.02),
                            (feature.half_extent[1].clamp(0.02, 0.35) * height).max(0.02),
                        )
                    }
                    _ => {
                        // A measured top-band feature in an open-sky node is an
                        // overhead fixture/p-set, not nothing: emit its carrier
                        // at the measured overhead height inside the node.
                        let u = node.u_center + anchor_x * width * 0.8;
                        let v = room_span_clamp(f0 + anchor_v * room_len, f0, f1, 0.0);
                        (
                            wp(u, v, cy),
                            [0.0, -1.0, 0.0],
                            axis_u,
                            axis_v,
                            (feature.half_extent[0].clamp(0.02, 0.45) * width).max(0.02),
                            (feature.half_extent[1].clamp(0.02, 0.45) * room_len).max(0.02),
                        )
                    }
                };
                let mut carrier = feature_object_quads(
                    seed,
                    &feature,
                    object,
                    center,
                    normal,
                    tangent_u,
                    tangent_v,
                    hu,
                    hv,
                    role,
                    material,
                    projected_feature_emission(&feature),
                    Some(carrier_bounds),
                    Some(options.feature_wall_depth),
                );
                let feature_spatial = node
                    .support_spatial
                    .get(feature.support as usize)
                    .copied()
                    .flatten();
                for quad in &mut carrier {
                    quad.spatial = feature_spatial;
                }
                out.extend(carrier);
                emitted_features += 1;
            }
        }
        scale_inferred_luminance(&mut out[node_quad_start..], node_luma_factor(node));
        let lamp_color = measured_lamp_color(seed, node);
        for quad in &mut out[node_quad_start..] {
            if quad.role == 8 && quad.emission > 0.0 {
                quad.color = lamp_color;
            }
            if quad.spatial.is_none() {
                quad.spatial = closure_support_spatial(node, quad.normal);
            }
        }
    }
    let report = closure_report_from_plan(seed, frame, plan, &portal_builds);
    (out, emitted_features, report)
}

const ROUTE_LANDMARK_SALIENCE_MIN: f32 = 0.45;

/// Luma-normalized chroma spread `(max - min) / max`. Invariant to RGB channel
/// permutation and uniform luma scaling; no hue gate.
pub fn material_chroma_spread(albedo: [f32; 3]) -> f32 {
    let hi = albedo[0].max(albedo[1]).max(albedo[2]).max(0.0);
    let lo = albedo[0].min(albedo[1]).min(albedo[2]).max(0.0);
    if hi <= 1.0e-5 {
        0.0
    } else {
        ((hi - lo) / hi).clamp(0.0, 1.0)
    }
}

fn region_salience_row(seed: &ImplicateSeed, node: &RegionComplexNode) -> (f32, f32, bool) {
    let chroma = [node.wall, node.accent, node.floor, node.ceiling]
        .into_iter()
        .filter_map(|material| seed.materials.get(material as usize))
        .map(|material| material_chroma_spread(material.albedo))
        .fold(0.0f32, f32::max)
        .clamp(0.0, 1.0);
    let features = (node.features.len() as f32 / 3.0).clamp(0.0, 1.0);
    let objects = (node.objects.len() as f32 / 2.0).clamp(0.0, 1.0);
    let landmark_signal = if node.observed_luminaire {
        1.0
    } else {
        (0.6 * features + 0.4 * objects).clamp(0.0, 1.0)
    };
    let mut contrast = node.light[1].abs().clamp(0.0, 1.0);
    for spatial in node.support_spatial.iter().flatten() {
        contrast = contrast.max(spatial.contrast.clamp(0.0, 1.0));
    }
    for radiance in node.support_radiance.iter().flatten() {
        contrast = contrast.max((radiance.luma_std * 2.5).clamp(0.0, 1.0));
    }
    let salience = (0.55 * chroma + 0.25 * landmark_signal + 0.20 * contrast).clamp(0.0, 1.0);
    let landmark = salience >= ROUTE_LANDMARK_SALIENCE_MIN || node.observed_luminaire;
    (chroma, salience, landmark)
}

fn route_salience_rows(
    seed: &ImplicateSeed,
    plan: &RegionComplexPlan,
) -> Vec<(f32, f32, bool)> {
    plan.nodes
        .iter()
        .map(|node| region_salience_row(seed, node))
        .collect()
}

/// One ordered region stop along the route, carrying the closure
/// signature/portal/lights/features it visits.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RouteStop {
    pub order: usize,
    pub k: i32,
    pub region: usize,
    pub predecessor: Option<usize>,
    pub transition_weight: f32,
    pub style: String,
    pub variant: u8,
    pub signature: String,
    pub center: [f32; 3],
    pub portal_kind: Option<u8>,
    pub portal_open: bool,
    pub portal_door_top: Option<f32>,
    pub annex: bool,
    pub observed_luminaire: bool,
    pub feature_count: usize,
    pub features_by_support: [usize; 3],
    pub light: [f32; 2],
    #[serde(default)]
    pub node: usize,
    #[serde(default)]
    pub layer: i32,
    #[serde(default)]
    pub floor_y: f32,
    #[serde(default)]
    pub ceiling_openness: f32,
    #[serde(default)]
    pub sky_openness: f32,
    /// Measured material chroma spread (0..1) for this region.
    #[serde(default)]
    pub chroma: f32,
    /// Measured material/landmark/contact salience ordering score (0..1).
    #[serde(default)]
    pub salience: f32,
    /// Whether this region is a measured landmark/high-chroma stop.
    #[serde(default)]
    pub landmark: bool,
}

/// One step of the tree walk traversed by the route. Consecutive steps with
/// `via_edge: Some(_)` are adjacent plan nodes connected by that portal.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RoutePathStep {
    pub order: usize,
    pub node: usize,
    pub k: i32,
    pub region: usize,
    pub center: [f32; 3],
    pub floor_y: f32,
    pub via_edge: Option<usize>,
    pub level_delta: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RouteReport {
    pub schema: String,
    pub stops: Vec<RouteStop>,
    #[serde(default)]
    pub path: Vec<RoutePathStep>,
    #[serde(default)]
    pub edges: Vec<ClosureEdgeReport>,
    pub biome_sequence: Vec<usize>,
    pub distinct_regions: usize,
    pub biome_regions: usize,
    pub route_theme_coverage: f32,
    pub portal_count: usize,
    pub observed_luminaires: usize,
    pub feature_count: usize,
    pub walk_speed_mps: f32,
    pub source_frames: usize,
    pub digest: String,
    #[serde(default)]
    pub branches: usize,
    #[serde(default)]
    pub loops: usize,
    #[serde(default)]
    pub components: usize,
    #[serde(default)]
    pub levels: usize,
    #[serde(default)]
    pub mean_salience: f32,
    #[serde(default)]
    pub landmark_regions: usize,
}

fn route_path_steps_with_salience(
    plan: &RegionComplexPlan,
    frame: &SeedFrame,
    salience: &[f32],
) -> Vec<RoutePathStep> {
    let mut children: Vec<Vec<usize>> = vec![Vec::new(); plan.nodes.len()];
    let mut roots = Vec::new();
    for node in &plan.nodes {
        if let Some(parent) = node.parent {
            if parent < children.len() {
                children[parent].push(node.id);
            }
        } else {
            roots.push(node.id);
        }
    }
    // Branch priority is the strongest observed transition anywhere in the
    // child's subtree, not only the parent-edge weight: a branch whose inner
    // contact relation is strongest carries the clearest measured place
    // pairing and is traversed first (deterministic edge/node tie-breaks).
    fn branch_strength(
        node: usize,
        children: &[Vec<usize>],
        plan: &RegionComplexPlan,
        memo: &mut [Option<f32>],
    ) -> f32 {
        if let Some(value) = memo[node] {
            return value;
        }
        memo[node] = Some(0.0);
        let mut best = 0.0f32;
        for &child in children.get(node).map(Vec::as_slice).unwrap_or(&[]) {
            let edge = plan.nodes[child].parent_edge;
            let own = edge.and_then(|id| plan.edges.get(id)).map_or(0.0, |e| e.weight);
            best = best.max(own).max(branch_strength(child, children, plan, memo));
        }
        memo[node] = Some(best);
        best
    }
    let mut strengths = vec![None; plan.nodes.len()];
    for node in 0..plan.nodes.len() {
        branch_strength(node, &children, plan, &mut strengths);
    }
    let strength = |node: usize| strengths.get(node).and_then(|v| *v).unwrap_or(0.0);
    fn branch_salience(
        node: usize,
        children: &[Vec<usize>],
        salience: &[f32],
        memo: &mut [Option<f32>],
    ) -> f32 {
        if let Some(value) = memo[node] {
            return value;
        }
        let mut best = salience.get(node).copied().unwrap_or(0.0);
        memo[node] = Some(best);
        for &child in children.get(node).map(Vec::as_slice).unwrap_or(&[]) {
            best = best.max(branch_salience(child, children, salience, memo));
        }
        memo[node] = Some(best);
        best
    }
    let mut salience_memo = vec![None; plan.nodes.len()];
    for node in 0..plan.nodes.len() {
        branch_salience(node, &children, salience, &mut salience_memo);
    }
    let branch_sal = |node: usize| {
        salience_memo
            .get(node)
            .and_then(|value| *value)
            .unwrap_or(0.0)
    };
    let snapshot = children.clone();
    for list in &mut children {
        list.sort_by(|&a, &b| {
            let edge_a = plan.nodes[a].parent_edge.unwrap_or(usize::MAX);
            let edge_b = plan.nodes[b].parent_edge.unwrap_or(usize::MAX);
            let w_a = plan.edges.get(edge_a).map_or(0.0, |e| e.weight);
            let w_b = plan.edges.get(edge_b).map_or(0.0, |e| e.weight);
            let sa = if snapshot.get(a).is_some_and(|c| !c.is_empty()) {
                strength(a)
            } else {
                w_a
            };
            let sb = if snapshot.get(b).is_some_and(|c| !c.is_empty()) {
                strength(b)
            } else {
                w_b
            };
            branch_sal(b)
                .total_cmp(&branch_sal(a))
                .then_with(|| sb.total_cmp(&sa))
                .then_with(|| w_b.total_cmp(&w_a))
                .then_with(|| edge_a.cmp(&edge_b))
                .then_with(|| a.cmp(&b))
        });
    }
    roots.sort_by_key(|id| if *id == plan.root { (0usize, *id) } else { (1usize, *id) });
    let center = |node: &RegionComplexNode| closure_wp(frame, node.u_center, node.v_mid, node.floor_y);
    let mut steps = Vec::new();
    fn visit(
        node: usize,
        via_edge: Option<usize>,
        plan: &RegionComplexPlan,
        children: &[Vec<usize>],
        center: &dyn Fn(&RegionComplexNode) -> [f32; 3],
        steps: &mut Vec<RoutePathStep>,
    ) {
        let Some(plan_node) = plan.nodes.get(node) else {
            return;
        };
        let previous_floor = steps.last().map(|step| step.floor_y);
        steps.push(RoutePathStep {
            order: steps.len(),
            node,
            k: plan_node.k,
            region: plan_node.region,
            center: center(plan_node),
            floor_y: plan_node.floor_y,
            via_edge,
            level_delta: previous_floor
                .map(|floor| plan_node.floor_y - floor)
                .unwrap_or(0.0),
        });
        for &child in &children[node] {
            let edge = plan.nodes[child].parent_edge;
            visit(child, edge, plan, children, center, steps);
            if let Some(plan_node) = plan.nodes.get(node) {
                let previous_floor = steps.last().map(|step| step.floor_y);
                steps.push(RoutePathStep {
                    order: steps.len(),
                    node,
                    k: plan_node.k,
                    region: plan_node.region,
                    center: center(plan_node),
                    floor_y: plan_node.floor_y,
                    via_edge: edge,
                    level_delta: previous_floor
                        .map(|floor| plan_node.floor_y - floor)
                        .unwrap_or(0.0),
                });
            }
        }
    }
    for root in roots {
        visit(root, None, plan, &children, &center, &mut steps);
    }
    steps
}

/// Contact-strength-only tree walk (salience-free compatibility surface).
fn route_path_steps(
    plan: &RegionComplexPlan,
    frame: &SeedFrame,
) -> Vec<RoutePathStep> {
    let salience = vec![0.0f32; plan.nodes.len()];
    route_path_steps_with_salience(plan, frame, &salience)
}

/// Route report consumed by `dzog-play` and diagnostics: stops are the plan
/// nodes in contact-tree order, `path` is the full tree walk with portals,
/// and the same edges/levels drive walking.
pub fn route_report(
    seed: &ImplicateSeed,
    options: UnfoldOptions,
    origin: [f32; 3],
    high: [f32; 3],
    observer: Option<&crate::observer::ObserverRecord>,
) -> RouteReport {
    let frame = derive_seed_frame(seed, options, origin, high);
    let Some(plan) = region_complex_plan_for_frame(seed, &frame) else {
        return RouteReport {
            schema: "rheo-route-report/1".into(),
            stops: Vec::new(),
            path: Vec::new(),
            edges: Vec::new(),
            biome_sequence: Vec::new(),
            distinct_regions: 0,
            biome_regions: 0,
            route_theme_coverage: 0.0,
            portal_count: 0,
            observed_luminaires: 0,
            feature_count: 0,
            walk_speed_mps: observer
                .map(crate::observer::observer_walk_speed)
                .unwrap_or(crate::observer::SOURCE_WALK_FALLBACK_SPEED),
            source_frames: observer.map_or(0, |record| record.frames.len()),
            digest: String::new(),
            branches: 0,
            loops: 0,
            components: 0,
            levels: 0,
            mean_salience: 0.0,
            landmark_regions: 0,
        };
    };
    let portal_builds = plan_portal_builds(&plan, &frame);
    let rows: Vec<ClosureChamberReport> = plan
        .nodes
        .iter()
        .map(|node| {
            let portal = node
                .parent_edge
                .and_then(|edge| portal_builds.get(edge).copied().flatten());
            chamber_report_row(seed, &plan, node, portal.as_ref())
        })
        .collect();
    let salience_rows = route_salience_rows(seed, &plan);
    let stops: Vec<RouteStop> = plan
        .nodes
        .iter()
        .zip(rows.iter())
        .enumerate()
        .map(|(order, (node, row))| {
            let (chroma, salience, landmark) = salience_rows.get(order).copied().unwrap_or_default();
            let primary = node
                .parent_edge
                .and_then(|edge| plan.edges.get(edge))
                .zip(
                    node.parent_edge
                        .and_then(|edge| portal_builds.get(edge).copied().flatten()),
                );
            RouteStop {
                order,
                k: node.k,
                region: node.region,
                predecessor: node.parent.map(|parent| plan.nodes[parent].region),
                transition_weight: primary.map(|(edge, _)| edge.weight).unwrap_or(0.0),
                style: row.style.clone(),
                variant: row.variant,
                signature: row.signature.clone(),
                center: closure_wp(&frame, node.u_center, node.v_mid, node.floor_y),
                portal_kind: primary.map(|(edge, _)| edge.portal_kind),
                portal_open: primary.is_some_and(|(_, portal)| portal.is_open),
                portal_door_top: primary.map(|(_, portal)| portal.door_top),
                annex: false,
                observed_luminaire: node.observed_luminaire,
                feature_count: row.feature_count,
                features_by_support: row.features_by_support,
                light: node.light,
                node: node.id,
                layer: node.layer,
                floor_y: node.floor_y,
                ceiling_openness: node.ceiling_openness,
                sky_openness: node.sky_openness,
                chroma,
                salience,
                landmark,
            }
        })
        .collect();
    let edges: Vec<ClosureEdgeReport> = plan
        .edges
        .iter()
        .map(|edge| {
            let portal = portal_builds.get(edge.id).and_then(|portal| portal.as_ref());
            closure_edge_report(&plan, edge, portal)
        })
        .collect();
    let salience_values: Vec<f32> = salience_rows.iter().map(|row| row.1).collect();
    let path = route_path_steps_with_salience(&plan, &frame, &salience_values);
    let biome_sequence: Vec<usize> = stops.iter().map(|stop| stop.region).collect();
    let mut distinct: Vec<usize> = biome_sequence.clone();
    distinct.sort_unstable();
    distinct.dedup();
    let biome_regions = seed
        .biome
        .as_ref()
        .map(|biome| biome.regions.len())
        .unwrap_or(0);
    let portal_count = stops.iter().filter(|stop| stop.portal_kind.is_some()).count();
    let observed_luminaires = stops.iter().filter(|stop| stop.observed_luminaire).count();
    let feature_count: usize = stops.iter().map(|stop| stop.feature_count).sum();
    let mean_salience = if stops.is_empty() {
        0.0
    } else {
        stops.iter().map(|stop| stop.salience).sum::<f32>() / stops.len() as f32
    };
    let landmark_regions = stops.iter().filter(|stop| stop.landmark).count();
    let walk_speed_mps = observer
        .map(crate::observer::observer_walk_speed)
        .unwrap_or(crate::observer::SOURCE_WALK_FALLBACK_SPEED);
    let digest = {
        use sha2::Digest as _;
        let bytes = serde_json::to_vec(&(
            &biome_sequence,
            &stops,
            &edges,
            &path,
            walk_speed_mps,
        ))
        .unwrap_or_default();
        sha2::Sha256::digest(&bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
    };
    RouteReport {
        schema: "rheo-route-report/1".into(),
        stops,
        path,
        edges,
        biome_sequence,
        distinct_regions: distinct.len(),
        biome_regions,
        route_theme_coverage: if biome_regions > 0 {
            distinct.len() as f32 / biome_regions as f32
        } else {
            0.0
        },
        portal_count,
        observed_luminaires,
        feature_count,
        walk_speed_mps,
        source_frames: observer.map_or(0, |record| record.frames.len()),
        digest,
        branches: plan.branches,
        loops: plan.loops,
        components: plan.components,
        levels: plan.levels,
        mean_salience,
        landmark_regions,
    }
}

/// One floor-following waypoint on the walk path through the plan graph.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RouteWalkWaypoint {
    pub node: usize,
    pub region: usize,
    pub position: [f32; 3],
    pub floor_y: f32,
    pub via_edge: Option<usize>,
    /// Measured accent door focus point for a door-form chamber center.
    pub focus: Option<[f32; 3]>,
    /// Chamber-center radius (m) where the observer frames the door focus.
    pub focus_radius: f32,
}

/// Measured accent door focus for a chamber whose wall material is door form:
/// the longest portal-free wall span carrying the accent p-set, returned as a
/// world-space point plus a short center framing radius.
fn node_accent_focus(
    seed: &ImplicateSeed,
    plan: &RegionComplexPlan,
    frame: &SeedFrame,
    node: &RegionComplexNode,
) -> Option<([f32; 3], f32)> {
    if node.accent == node.wall
        || node.height < 1.0
        || !seed
            .materials
            .get(node.wall as usize)
            .is_some_and(|material| material.form == 10)
    {
        return None;
    }
    let (iu0, iu1, iv0, iv1) = node_interior_bounds_for_node(plan, node);
    let mut best: Option<(f32, [f32; 3])> = None;
    for dir in [WallDir::NegU, WallDir::PosU, WallDir::NegV, WallDir::PosV] {
        let axis = dir.axis();
        let inward_sign = match dir {
            WallDir::NegU => 1.0,
            WallDir::PosU => -1.0,
            WallDir::NegV => 1.0,
            WallDir::PosV => -1.0,
        };
        let (s_lo, s_hi) = if axis == 0 { (iv0, iv1) } else { (iu0, iu1) };
        let fixed = match dir {
            WallDir::NegU => iu0,
            WallDir::PosU => iu1,
            WallDir::NegV => iv0,
            WallDir::PosV => iv1,
        };
        let neighbors = geometric_side_neighbors(plan, node, dir);
        let mut spans: Vec<(f32, f32)> = neighbors
            .iter()
            .map(|(_, raw_a, raw_b)| (raw_a.max(s_lo), raw_b.min(s_hi)))
            .filter(|(a, b)| *b > *a + 1.0e-4)
            .collect();
        spans.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut free: Vec<(f32, f32)> = Vec::new();
        let mut cursor = s_lo;
        for (a, b) in spans {
            if a > cursor + 1.0e-4 {
                free.push((cursor, a));
            }
            cursor = cursor.max(b);
        }
        if cursor < s_hi - 1.0e-4 {
            free.push((cursor, s_hi));
        }
        let Some((span_a, span_b)) = free
            .into_iter()
            .max_by(|a, b| (a.1 - a.0).total_cmp(&(b.1 - b.0)))
        else {
            continue;
        };
        let span = span_b - span_a;
        if span < 0.65 {
            continue;
        }
        let mid = 0.5 * (span_a + span_b);
        let face = fixed + inward_sign * 0.08;
        let y = node.floor_y + node.height * 0.5;
        let point = if axis == 0 {
            closure_wp(frame, face, mid, y)
        } else {
            closure_wp(frame, mid, face, y)
        };
        if best.is_none_or(|(best_span, _)| span > best_span) {
            best = Some((span, point));
        }
    }
    let point = best?.1;
    let radius = (0.55 * node.width.min(node.length)).clamp(1.2, 1.6);
    Some((point, radius))
}

fn node_floor(plan: &RegionComplexPlan, id: usize) -> f32 {
    plan.nodes.get(id).map(|node| node.floor_y).unwrap_or(0.0)
}
/// Continuous floor-following walk path through the region graph: room
/// centers connected through their physical portals, including stair/ramp
/// waypoints where contact level deltas are measured. Pure and deterministic;
/// no teleport or falling.
pub fn route_walk_path(
    seed: &ImplicateSeed,
    options: UnfoldOptions,
    origin: [f32; 3],
    high: [f32; 3],
) -> Vec<RouteWalkWaypoint> {
    let frame = derive_seed_frame(seed, options, origin, high);
    let Some(plan) = region_complex_plan_for_frame(seed, &frame) else {
        return Vec::new();
    };
    let portal_builds = plan_portal_builds(&plan, &frame);
    let Some(root_node) = plan.nodes.get(plan.root).or_else(|| plan.nodes.first()) else {
        return Vec::new();
    };
    let mut waypoints = Vec::new();
    let start_v = root_node.v_mid - 0.22 * root_node.length;
    let root_focus = node_accent_focus(seed, &plan, &frame, root_node);
    waypoints.push(RouteWalkWaypoint {
        node: root_node.id,
        region: root_node.region,
        position: closure_wp(&frame, root_node.u_center, start_v, root_node.floor_y),
        floor_y: root_node.floor_y,
        via_edge: None,
        focus: None,
        focus_radius: 0.0,
    });
    waypoints.push(RouteWalkWaypoint {
        node: root_node.id,
        region: root_node.region,
        position: closure_wp(&frame, root_node.u_center, root_node.v_mid, root_node.floor_y),
        floor_y: root_node.floor_y,
        via_edge: None,
        focus: root_focus.map(|(p, _)| p),
        focus_radius: root_focus.map_or(0.0, |(_, r)| r),
    });
    let salience: Vec<f32> = route_salience_rows(seed, &plan)
        .into_iter()
        .map(|row| row.1)
        .collect();
    let path = route_path_steps_with_salience(&plan, &frame, &salience);
    for pair in path.windows(2) {
        let from = &pair[0];
        let to = &pair[1];
        let Some(edge_id) = to.via_edge else {
            continue;
        };
        let Some(edge) = plan.edges.get(edge_id) else {
            continue;
        };
        let Some(to_node) = plan.nodes.get(to.node) else {
            continue;
        };
        if edge.physical
            && let Some(portal) = portal_builds.get(edge.id).copied().flatten()
        {
            let (portal_u, portal_v) = if portal.axis == 1 {
                (0.5 * (portal.o0 + portal.o1), portal.boundary)
            } else {
                (portal.boundary, 0.5 * (portal.o0 + portal.o1))
            };
            let portal_pos = if portal.axis == 1 {
                closure_wp(&frame, portal_u, portal_v, portal.max_floor)
            } else {
                closure_wp(&frame, portal_u, portal_v, portal.max_floor)
            };
            let portal_node = if from.node == edge.a { edge.b } else { edge.a };
            let portal_waypoint = RouteWalkWaypoint {
                node: portal_node,
                region: plan
                    .nodes
                    .get(portal_node)
                    .map(|node| node.region)
                    .unwrap_or(to.region),
                position: portal_pos,
                floor_y: portal.max_floor,
                via_edge: Some(edge.id),
                focus: None,
                focus_radius: 0.0,
            };
            let stair_waypoint = if (portal.max_floor - portal.min_floor).abs() > 0.02 {
                if portal.axis == 1 {
                    let low = if node_floor(&plan, edge.a) <= node_floor(&plan, edge.b) {
                        &plan.nodes[edge.a]
                    } else {
                        &plan.nodes[edge.b]
                    };
                    let (_, _, low_iv0, low_iv1) = node_interior_bounds_for_node(&plan, low);
                    let (dir, inner_wall, available) =
                        if (low.v1 - portal.boundary).abs() <= (low.v0 - portal.boundary).abs() {
                            (
                                -1.0f32,
                                portal.boundary - portal.wall_thickness * 0.5,
                                (portal.boundary - portal.wall_thickness * 0.5 - low_iv0).max(0.2),
                            )
                        } else {
                            (
                                1.0f32,
                                portal.boundary + portal.wall_thickness * 0.5,
                                (low_iv1 - (portal.boundary + portal.wall_thickness * 0.5)).max(0.2),
                            )
                        };
                    let delta = portal.max_floor - portal.min_floor;
                    let run = (delta / 0.55)
                        .min((available * 0.85).max(0.25))
                        .max(0.25);
                    Some(RouteWalkWaypoint {
                        node: low.id,
                        region: low.region,
                        position: closure_wp(
                            &frame,
                            0.5 * (portal.o0 + portal.o1),
                            inner_wall + dir * run,
                            low.floor_y,
                        ),
                        floor_y: low.floor_y,
                        via_edge: Some(edge.id),
                        focus: None,
                        focus_radius: 0.0,
                    })
                } else {
                    let low = if node_floor(&plan, edge.a) <= node_floor(&plan, edge.b) {
                        &plan.nodes[edge.a]
                    } else {
                        &plan.nodes[edge.b]
                    };
                    let (low_iu0, low_iu1, _, _) = node_interior_bounds_for_node(&plan, low);
                    let (dir, inner_wall, available) =
                        if (low.u1 - portal.boundary).abs() <= (low.u0 - portal.boundary).abs() {
                            (
                                -1.0f32,
                                portal.boundary - portal.wall_thickness * 0.5,
                                (portal.boundary - portal.wall_thickness * 0.5 - low_iu0).max(0.2),
                            )
                        } else {
                            (
                                1.0f32,
                                portal.boundary + portal.wall_thickness * 0.5,
                                (low_iu1 - (portal.boundary + portal.wall_thickness * 0.5)).max(0.2),
                            )
                        };
                    let delta = portal.max_floor - portal.min_floor;
                    let run = (delta / 0.55)
                        .min((available * 0.85).max(0.25))
                        .max(0.25);
                    Some(RouteWalkWaypoint {
                        node: low.id,
                        region: low.region,
                        position: closure_wp(
                            &frame,
                            inner_wall + dir * run,
                            0.5 * (portal.o0 + portal.o1),
                            low.floor_y,
                        ),
                        floor_y: low.floor_y,
                        via_edge: Some(edge.id),
                        focus: None,
                        focus_radius: 0.0,
                    })
                }
            } else {
                None
            };
            let ascending = to.floor_y >= from.floor_y;
            match (ascending, stair_waypoint) {
                (true, Some(stair)) => {
                    waypoints.push(stair);
                    waypoints.push(portal_waypoint);
                }
                (false, Some(stair)) => {
                    waypoints.push(portal_waypoint);
                    waypoints.push(stair);
                }
                (_, None) => waypoints.push(portal_waypoint),
            }
        } else {
            let focus = plan
                .nodes
                .get(to.node)
                .and_then(|node| node_accent_focus(seed, &plan, &frame, node));
            waypoints.push(RouteWalkWaypoint {
                node: to.node,
                region: to.region,
                position: to.center,
                floor_y: to.floor_y,
                via_edge: Some(edge_id),
                focus: focus.map(|(p, _)| p),
                focus_radius: focus.map_or(0.0, |(_, r)| r),
            });
            continue;
        }
        let to_focus = node_accent_focus(seed, &plan, &frame, to_node);
        waypoints.push(RouteWalkWaypoint {
            node: to_node.id,
            region: to_node.region,
            position: to.center,
            floor_y: to_node.floor_y,
            via_edge: Some(edge_id),
            focus: to_focus.map(|(p, _)| p),
            focus_radius: to_focus.map_or(0.0, |(_, r)| r),
        });
    }
    waypoints
}


/// Archived grammar baseline, compiled only for parity/regression tests.
/// Production `architecture_plan` never calls this quarantined builder path.
#[cfg(test)]
fn architecture_plan_grammar(
    seed: &ImplicateSeed,
    options: UnfoldOptions,
    origin: [f32; 3],
    high: [f32; 3],
    halo_bays: i32,
) -> ArchPlan {
    if seed.atoms.is_empty() {
        return ArchPlan { quads: Vec::new(), metrics: ArchMetrics::default(), diagnostics: ProjectionDiagnostics::default() };
    }
    let frame = derive_seed_frame(seed, options, origin, high);
    let (quads, metrics) = if frame.enclosed {
        plan_masonry(seed, options, &frame)
    } else {
        plan_corridor(seed, options, &frame, halo_bays)
    };
    ArchPlan { quads, metrics, diagnostics: ProjectionDiagnostics::default() }
}

fn architecture_plan(
    seed: &ImplicateSeed,
    options: UnfoldOptions,
    origin: [f32; 3],
    high: [f32; 3],
    halo_bays: i32,
) -> ArchPlan {
    let mut diagnostics = ProjectionDiagnostics {
        atoms: seed.atoms.len(),
        ..ProjectionDiagnostics::default()
    };
    if seed.atoms.is_empty()
        || options
            .capture_subspace
            .as_ref()
            .is_some_and(|subspace| subspace.kind == ProjectionSubspaceKind::Refused)
    {
        return ArchPlan { quads: Vec::new(), metrics: ArchMetrics::default(), diagnostics: ProjectionDiagnostics::default() };
    }
    let frame = derive_seed_frame(seed, options, origin, high);
    if options.observed_only {
        let mut contact_quads = Vec::new();
        match observed_planar_surface_projection_plan(seed) {
            Ok(plan) => {
                diagnostics.supports = Some(plan.supports);
                diagnostics.residual_fraction = Some(plan.residual_fraction());
                diagnostics.residual_atoms = Some(plan.residual_atoms);
                diagnostics.observed_atoms = Some(plan.observed_atoms);
                diagnostics.residual_ok =
                    plan.residual_fraction() <= OBSERVED_SURFACE_MAX_RESIDUAL_FRACTION;
                contact_quads = plan.quads;
            }
            Err(error) => diagnostics.planar_rejection = Some(error),
        }
        let mut feature_quads = if options.feature_carriers {
            match observed_feature_projection_plan_in_frame(seed, Some(&frame)) {
                Ok(features) => features,
                Err(error) => {
                    diagnostics.feature_rejection = Some(error);
                    Vec::new()
                }
            }
        } else {
            Vec::new()
        };
        // Observed-only control: keep only explicitly observed carriers; no
        // residual-subspace certification and no inferred closure extension.
        contact_quads.retain(|quad| quad.provenance.origin == Origin::Observed);
        feature_quads.retain(|quad| quad.provenance.origin == Origin::Observed);
        diagnostics.projection_path = Some("observed_only".into());
        diagnostics.surface_quads = contact_quads.len();
        diagnostics.feature_quads = feature_quads.len();
        let mut quads = contact_quads;
        quads.extend(feature_quads);
        let metrics = ArchMetrics {
            floor_y: frame.floor_y,
            ceil_y: frame.ceil_y,
            half_w: frame.half_w,
            has_ceiling: frame.has_ceiling,
            u_center: frame.u_center,
            v_stage: frame.v_anchor,
            pitch: frame.pitch,
            lamp_y_offset: options.arch_fit.lamp_y_offset,
            masonry: frame.enclosed,
        };
        return ArchPlan { quads, metrics, diagnostics };
    }
    #[cfg(test)]
    if !options.observed_projection {
        return architecture_plan_grammar(seed, options, origin, high, halo_bays);
    }
    diagnostics.plan = region_complex_plan_for_frame(seed, &frame);
    #[cfg(not(test))]
    let _ = (halo_bays, options.observed_projection);
    if true {
        // Observed feature/lamp closure is always projected and parity-gated.
        // Observed contact atom planes are certified by their gate; when they
        // form a compact connected surface envelope (few patches covering many
        // atoms, e.g. coherent observed modules) they are the exact carrier.
        // Sparse, noisy observed atom clouds that do not determine closed
        // surfaces fall back to a labelled inferred surface closure (Workstream
        // 0.3), never a TemplateGrammar claim.
        let (contact_quads, contact_residual_ok, contact_supports) =
            match observed_planar_surface_projection_plan(seed).and_then(|plan| {
                observed_projection_gate_with_subspace(
                    seed,
                    &plan.quads,
                    options.capture_subspace.as_ref(),
                )?;
                let residual_ok = plan.residual_fraction()
                    <= OBSERVED_SURFACE_MAX_RESIDUAL_FRACTION;
                diagnostics.supports = Some(plan.supports);
                diagnostics.residual_fraction = Some(plan.residual_fraction());
                diagnostics.residual_atoms = Some(plan.residual_atoms);
                diagnostics.observed_atoms = Some(plan.observed_atoms);
                diagnostics.residual_ok = residual_ok;
                if rheo_env::var_os("RHEO_OBSERVED_DEBUG").is_some() {
                    eprintln!(
                        "observed planar surface: supports {} residual {:.3} ({} / {}) residual_ok {}",
                        plan.supports,
                        plan.residual_fraction(),
                        plan.residual_atoms,
                        plan.observed_atoms,
                        residual_ok
                    );
                }
                Ok((plan.quads, residual_ok, plan.supports))
            }) {
                Ok((contact, residual_ok, supports)) => (contact, residual_ok, supports),
                Err(error) => {
                    diagnostics.planar_rejection = Some(error.clone());
                    if rheo_env::var_os("RHEO_OBSERVED_DEBUG").is_some() {
                        eprintln!("observed projection rejected: {error}");
                    }
                    (Vec::new(), false, 0)
                }
            };
        let (feature_quads, feature_ok) = if options.feature_carriers {
            match observed_feature_projection_plan_in_frame(seed, Some(&frame)).and_then(|features| {
                observed_feature_projection_gate_in_frame(seed, &features, frame.has_ceiling)?;
                Ok(features)
            }) {
                Ok(features) => (features, true),
                Err(error) => {
                    diagnostics.feature_rejection = Some(error.clone());
                    if rheo_env::var_os("RHEO_OBSERVED_DEBUG").is_some() {
                        eprintln!("observed feature projection rejected: {error}");
                    }
                    (Vec::new(), false)
                }
            }
        } else {
            (Vec::new(), true)
        };
        // A coherent observed contact carrier must have at most one patch per
        // observed atom and bounded total/maximum quad area relative to the
        // envelope; sparse atom clouds whose patches inflate past the envelope
        // still fall back to the labelled inferred closure for walls/floor/
        // ceiling.
        let (contact_coherent, contact_area, contact_max, contact_ref) =
            observed_contact_coherence(seed, &contact_quads);
        diagnostics.contact_coherent = contact_coherent;
        diagnostics.contact_area = contact_area;
        diagnostics.contact_max = contact_max;
        diagnostics.contact_ref = contact_ref;
        diagnostics.contact_patches = contact_quads.len();
        if rheo_env::var_os("RHEO_OBSERVED_DEBUG").is_some() {
            eprintln!(
                "observed contact coherence: total {:.2} max {:.2} ref {:.2} coherent {}",
                contact_area, contact_max, contact_ref, contact_coherent
            );
        }
        let patch_count_ok = if contact_supports > 0 {
            contact_quads.len() <= seed.atoms.len().max(1)
        } else {
            contact_quads.len() * 4 <= seed.atoms.len().max(1)
        };
        let contact_connected = feature_ok
            && contact_residual_ok
            && !contact_quads.is_empty()
            && patch_count_ok
            && (contact_coherent
                || rheo_env::var_os("RHEO_OBSERVED_FORCE_CONTACT").is_some());
        let quads = if contact_connected {
            // Observed atoms already span the captured window; do not replicate
            // them along the module axis (that would duplicate observed
            // surfaces into overlapping shifted copies).
            let observed_nodes = diagnostics
                .plan
                .as_ref()
                .map(|plan| {
                    observed_node_ownership(
                        &frame,
                        plan,
                        contact_quads.iter().chain(feature_quads.iter()),
                        seed.support_cell.max(1.0e-4)
                            * OBSERVED_NODE_CONFLICT_VOXEL_CELLS,
                    )
                })
                .unwrap_or_default();
            let toroidal_period = options
                .toroidal_period_m
                .filter(|period| period.is_finite() && *period > 1.0);
            let mut extension_features = 0usize;
            let mut extension = if let Some(period) = toroidal_period {
                match diagnostics.plan.as_ref() {
                    Some(plan) => {
                        let (tiled, observed) = tiled_toroidal_plan(
                            plan,
                            &frame,
                            period,
                            origin,
                            high,
                            &observed_nodes,
                        );
                        let (quads, features, _) = inferred_surface_closure_on_plan(
                            seed,
                            options,
                            &frame,
                            &tiled,
                            false,
                            Some(&observed),
                        );
                        extension_features += features;
                        quads
                    }
                    None => Vec::new(),
                }
            } else if observed_nodes.is_empty() {
                Vec::new()
            } else {
                let has_measured_radiance = seed.biome.as_ref().is_some_and(|biome| {
                    biome.regions.iter().any(|region| {
                        region.detail.as_ref().is_some_and(|detail| {
                            detail.support_radiance.iter().any(Option::is_some)
                        })
                    })
                });
                let (quads, features, _) = inferred_surface_closure_for_unobserved_nodes(
                    seed,
                    options,
                    &frame,
                    has_measured_radiance || !seed.features.is_empty(),
                    &observed_nodes,
                );
                extension_features += features;
                quads
            };
            if let Some(plan) = diagnostics.plan.as_ref()
                && observed_nodes.iter().any(|owned| *owned)
            {
                extension.extend(observed_free_slot_closure_fill(
                    seed,
                    options,
                    &frame,
                    plan,
                    &observed_nodes,
                ));
            }
            // An unobserved/zero-owned extension is inferred continuation even
            // when it carries a seed feature p-set: relabel every carrier so
            // observed provenance never leaks onto inferred closure geometry.
            for quad in &mut extension {
                if quad.provenance.origin != Origin::Inferred
                    || quad.provenance.producer != ProducerRelation::InferredClosure
                {
                    quad.provenance = crate::provenance::ProvenanceRecord::inferred_closure(
                        quad.provenance.generation,
                    );
                }
            }
            diagnostics.observed_nodes =
                observed_nodes.iter().filter(|owned| **owned).count();
            diagnostics.unobserved_nodes = observed_nodes.len() - diagnostics.observed_nodes;
            diagnostics.inferred_extension_quads = extension.len();
            let mut observed = contact_quads;
            observed.extend(feature_quads.iter().copied());
            // Spatial carrier ownership: observed quads render only inside
            // observed-owned nodes; conflicted or out-of-node observed support
            // -- including plans with zero observed-owned nodes -- falls back
            // to the clean labelled inferred closure.
            if let Some(plan) = diagnostics.plan.as_ref()
                && !observed_nodes.is_empty()
            {
                observed.retain(|quad| {
                    let center = [
                        quad.corners.iter().map(|p| p[0]).sum::<f32>() * 0.25,
                        quad.corners.iter().map(|p| p[1]).sum::<f32>() * 0.25,
                        quad.corners.iter().map(|p| p[2]).sum::<f32>() * 0.25,
                    ];
                    let u = center[0] * frame.axis_u[0] + center[2] * frame.axis_u[2];
                    let v = center[0] * frame.axis_v[0] + center[2] * frame.axis_v[2];
                    plan.nodes.iter().enumerate().any(|(index, node)| {
                        observed_nodes.get(index).copied().unwrap_or(false)
                            && u >= node.u0
                            && u <= node.u1
                            && v >= node.v0
                            && v <= node.v1
                            && center[1] >= node.floor_y
                            && center[1] <= node.ceil_y
                    })
                });
            }
            diagnostics.projection_path = Some("observed_contact".into());
            diagnostics.surface_quads = observed.len() + extension.len();
            diagnostics.feature_quads = observed
                .iter()
                .filter(|quad| {
                    quad.provenance.origin == Origin::Observed
                        && quad.provenance.producer != ProducerRelation::SeedContact
                })
                .count()
                + extension_features;
            let observed_kept = observed.len();
            let extension_count = extension.len();
            observed.extend(extension);
            if let Some(plan) = diagnostics.plan.as_ref() {
                let portal_builds = plan_portal_builds(plan, &frame);
                diagnostics.closure =
                    Some(closure_report_from_plan(seed, &frame, plan, &portal_builds));
            }
            if rheo_env::var_os("RHEO_OBSERVED_DEBUG").is_some() {
                eprintln!(
                    "observed projection: connected contact {} patches + {} feature quads ({} observed kept + {} inferred extension, {} total)",
                    diagnostics.contact_patches,
                    feature_quads.len(),
                    observed_kept,
                    extension_count,
                    observed.len()
                );
            }
            observed
        } else {
            let mixed_enabled = rheo_env::var_os("RHEO_MIXED_CLOSURE").is_some();
            let mut closure_report = None;
            let (surfaces, emitted_features) = if mixed_enabled {
                let surfaces = match mixed_surface_closure_plan(seed, options, &frame) {
                    Ok(plan) => {
                        diagnostics.mixed = Some(MixedDiagnostics {
                            observed_quads: plan.summary.observed_quads,
                            inferred_quads: plan.summary.inferred_quads,
                            observed_area: plan.summary.observed_area,
                            envelope_area: plan.summary.envelope_area,
                            residual_atoms: plan.summary.residual_atoms,
                            observed_atoms: plan.summary.observed_atoms,
                        });
                        if rheo_env::var_os("RHEO_OBSERVED_DEBUG").is_some() {
                            eprintln!(
                                "mixed closure: {} observed + {} inferred quads, observed area {:.2} / envelope {:.2}, residual atoms {} / {}",
                                plan.summary.observed_quads,
                                plan.summary.inferred_quads,
                                plan.summary.observed_area,
                                plan.summary.envelope_area,
                                plan.summary.residual_atoms,
                                plan.summary.observed_atoms
                            );
                        }
                        plan.quads
                    }
                    Err(error) => {
                        diagnostics.mixed_refusal = Some(error.clone());
                        if rheo_env::var_os("RHEO_OBSERVED_DEBUG").is_some() {
                            eprintln!("mixed closure refused: {error}");
                        }
                        inferred_surface_closure(seed, options, &frame)
                    }
                };
                (surfaces, 0usize)
            } else {
                let (surfaces, emitted_features, report) =
                    inferred_surface_closure_with_features(seed, options, &frame, feature_ok);
                closure_report = Some(report);
                (surfaces, emitted_features)
            };
            diagnostics.closure = closure_report;
            diagnostics.projection_path = Some(
                if mixed_enabled && diagnostics.mixed.is_some() {
                    "mixed_closure"
                } else {
                    "inferred_surface_closure"
                }
                .into(),
            );
            diagnostics.surface_quads = surfaces.len();
            diagnostics.feature_quads = emitted_features;
            if rheo_env::var_os("RHEO_OBSERVED_DEBUG").is_some() {
                eprintln!(
                    "observed projection: contact {} patches / {} atoms -> inferred surface closure {} + {} feature/lamp quads",
                    contact_quads.len(),
                    seed.atoms.len(),
                    surfaces.len(),
                    emitted_features,
                );
            }
            surfaces
        };
        let metrics = ArchMetrics {
            floor_y: frame.floor_y,
            ceil_y: frame.ceil_y,
            half_w: frame.half_w,
            has_ceiling: frame.has_ceiling,
            u_center: frame.u_center,
            v_stage: frame.v_anchor,
            pitch: frame.pitch,
            lamp_y_offset: options.arch_fit.lamp_y_offset,
            masonry: frame.enclosed,
        };
        return ArchPlan { quads, metrics, diagnostics };
    }
    unreachable!("observed production branch returns above")
}

/// Project neutral support `FormSpec` patches into exact planar triangles for
/// the renderer carrier path. Each patch keeps its seed material and producer
/// provenance; degenerate patches are refused.
pub fn support_form_triangles(seed: &ImplicateSeed, forms: &[FormSpec]) -> Vec<ArchTriangle> {
    let unit = |v: [f32; 3]| -> Option<[f32; 3]> {
        let length = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        (length.is_finite() && length > 1.0e-6)
            .then_some([v[0] / length, v[1] / length, v[2] / length])
    };
    let mut out = Vec::with_capacity(forms.len() * 2);
    for form in forms {
        if let Some(appearance) = form.appearance {
            let corners = appearance.source_corners.unwrap_or_else(|| {
                let u = unit(form.tangent_u).unwrap_or([1.0, 0.0, 0.0]);
                let v = unit(form.tangent_v).unwrap_or([0.0, 1.0, 0.0]);
                let du = [u[0] * form.half_extent[0], u[1] * form.half_extent[0], u[2] * form.half_extent[0]];
                let dv = [v[0] * form.half_extent[1], v[1] * form.half_extent[1], v[2] * form.half_extent[1]];
                let corner = |su: f32, sv: f32| -> [f32; 3] {
                    [
                        form.center[0] + du[0] * su + dv[0] * sv,
                        form.center[1] + du[1] * su + dv[1] * sv,
                        form.center[2] + du[2] * su + dv[2] * sv,
                    ]
                };
                [corner(-1.0, -1.0), corner(1.0, -1.0), corner(1.0, 1.0), corner(-1.0, 1.0)]
            });
            let quad = ArchQuad {
                corners,
                normal: unit(form.normal).unwrap_or([0.0, 0.0, 1.0]),
                color: appearance.color,
                emission: appearance.emission,
                role: appearance.role,
                material: form.material,
                roughness: appearance.roughness,
                metallic: appearance.metallic,
                form_scale: appearance.form_scale,
                form: appearance.form,
                spatial: appearance.spatial,
                provenance: appearance.provenance,
            };
            out.extend(triangulate_quads(&[quad]));
            continue;
        }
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
        let cross_normal = cross(
            [
                corners[1][0] - corners[0][0],
                corners[1][1] - corners[0][1],
                corners[1][2] - corners[0][2],
            ],
            [
                corners[2][0] - corners[0][0],
                corners[2][1] - corners[0][1],
                corners[2][2] - corners[0][2],
            ],
        );
        let winding = if cross_normal[0] * normal[0]
            + cross_normal[1] * normal[1]
            + cross_normal[2] * normal[2]
            >= 0.0
        {
            [[corners[0], corners[1], corners[2]], [corners[0], corners[2], corners[3]]]
        } else {
            [[corners[0], corners[2], corners[1]], [corners[0], corners[3], corners[2]]]
        };
        let material = seed
            .materials
            .get(form.material as usize)
            .copied()
            .unwrap_or(SeedMaterial {
                albedo: [0.5; 3],
                roughness: 0.7,
                form: 0,
                weight: 0.0,
            });
        let provenance = region_observed_provenance(form.provenance, true);
        for positions in winding {
            let area = cross(
                [
                    positions[1][0] - positions[0][0],
                    positions[1][1] - positions[0][1],
                    positions[1][2] - positions[0][2],
                ],
                [
                    positions[2][0] - positions[0][0],
                    positions[2][1] - positions[0][1],
                    positions[2][2] - positions[0][2],
                ],
            );
            if area[0] * area[0] + area[1] * area[1] + area[2] * area[2] <= 1.0e-12 {
                continue;
            }
            out.push(ArchTriangle {
                positions,
                normal,
                color: material.albedo,
                emission: 0.0,
                role: 0,
                material: form.material,
                roughness: material.roughness,
                metallic: 0.0,
                form_scale: 0.0,
                form: material.form,
                spatial: None,
                provenance,
            });
        }
    }
    out
}

/// Add a chamfered raised-panel profile to inferred vertical architecture
/// quads. Observed/evidenced and horizontal supports stay exact so measured
/// lanes, floors and contact planes never shift or swap depth; vertical quads
/// keep their outer boundary so adjacent quads still meet, while the interior
/// face lifts along the normal and four bevel strips connect it back.
fn bevel_architecture_quads(quads: Vec<ArchQuad>) -> Vec<ArchQuad> {
    const MIN_EDGE: f32 = 0.18;
    const MIN_AREA: f32 = 0.03;
    const BEVEL_FRACTION: f32 = 0.055;
    const MAX_BEVEL: f32 = 0.04;
    const LIFT_FRACTION: f32 = 0.45;
    let unit = |v: [f32; 3]| -> Option<[f32; 3]> {
        let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        (l.is_finite() && l > 1.0e-6).then_some([v[0] / l, v[1] / l, v[2] / l])
    };
    let mut out = Vec::with_capacity(quads.len());
    for quad in quads {
        if quad.provenance.origin.writes_evidence()
            || quad.emission > 1.0e-4
            || quad.normal[1].abs() > 0.5
        {
            out.push(quad);
            continue;
        }
        let c = quad.corners;
        let edge_u = [c[1][0] - c[0][0], c[1][1] - c[0][1], c[1][2] - c[0][2]];
        let edge_v = [c[3][0] - c[0][0], c[3][1] - c[0][1], c[3][2] - c[0][2]];
        let len_u = (edge_u[0] * edge_u[0] + edge_u[1] * edge_u[1] + edge_u[2] * edge_u[2]).sqrt();
        let len_v = (edge_v[0] * edge_v[0] + edge_v[1] * edge_v[1] + edge_v[2] * edge_v[2]).sqrt();
        let min_edge = len_u.min(len_v);
        if !(min_edge >= MIN_EDGE && len_u * len_v >= MIN_AREA) {
            out.push(quad);
            continue;
        }
        let (Some(normal), Some(u), Some(v)) = (
            unit(quad.normal),
            unit(edge_u),
            unit(edge_v),
        ) else {
            out.push(quad);
            continue;
        };
        let bevel = (min_edge * BEVEL_FRACTION).clamp(0.006, MAX_BEVEL);
        if bevel * 2.5 >= min_edge {
            out.push(quad);
            continue;
        }
        let lift = bevel * LIFT_FRACTION;
        let mut center = [0.0f32; 3];
        for corner in c {
            for axis in 0..3 {
                center[axis] += corner[axis] * 0.25;
            }
        }
        let mut inner = [[0.0f32; 3]; 4];
        for (index, corner) in c.iter().enumerate() {
            let rel = [
                corner[0] - center[0],
                corner[1] - center[1],
                corner[2] - center[2],
            ];
            let su = if rel[0] * u[0] + rel[1] * u[1] + rel[2] * u[2] >= 0.0 { 1.0 } else { -1.0 };
            let sv = if rel[0] * v[0] + rel[1] * v[1] + rel[2] * v[2] >= 0.0 { 1.0 } else { -1.0 };
            for axis in 0..3 {
                inner[index][axis] = corner[axis] - u[axis] * su * bevel - v[axis] * sv * bevel
                    + normal[axis] * lift;
            }
        }
        let mut face = quad;
        face.corners = oriented_quad(inner, normal);
        face.normal = normal;
        out.push(face);
        for edge in 0..4 {
            let next = (edge + 1) % 4;
            let a = c[edge];
            let b = c[next];
            let a_in = inner[edge];
            let b_in = inner[next];
            let e0 = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            let e1 = [a_in[0] - a[0], a_in[1] - a[1], a_in[2] - a[2]];
            let mut n = closure_normalize(closure_cross(e0, e1));
            if n == [0.0; 3] {
                continue;
            }
            if closure_dot(n, normal) < 0.0 {
                n = closure_scale(n, -1.0);
            }
            out.push(ArchQuad {
                corners: oriented_quad([a, b, b_in, a_in], n),
                normal: n,
                color: quad.color,
                emission: 0.0,
                role: quad.role,
                material: quad.material,
                roughness: (quad.roughness + 0.04).min(1.0),
                metallic: quad.metallic,
                form_scale: quad.form_scale,
                form: quad.form,
                spatial: quad.spatial,
                provenance: quad.provenance,
            });
        }
    }
    out
}

pub fn planar_architecture_quads(
    seed: &ImplicateSeed,
    options: UnfoldOptions,
) -> (Vec<ArchQuad>, ArchMetrics) {
    if seed.atoms.is_empty() {
        return (Vec::new(), ArchMetrics::default());
    }
    let cell = options.cell;
    let dims = options.dims;
    let origin = options.origin.unwrap_or(seed.bounds.min);
    let high = [
        origin[0] + dims[0] as f32 * cell,
        origin[1] + dims[1] as f32 * cell,
        origin[2] + dims[2] as f32 * cell,
    ];
    let plan = architecture_plan(seed, options, origin, high, 12);
    let mut quads = plan.quads;
    if options.observed_only {
        quads.retain(|quad| quad.provenance.origin == Origin::Observed);
    }
    (bevel_architecture_quads(quads), plan.metrics)
}

pub fn triangulate_architecture_quads(quads: &[ArchQuad]) -> Vec<ArchTriangle> {
    triangulate_quads(quads)
}

/// Rich support patches projected from the same exact boundary quads the
/// renderer consumes. Geometry and appearance closure ride together.
pub fn support_forms_from_quads(quads: &[ArchQuad]) -> Vec<FormSpec> {
    quads.iter().filter_map(ArchQuad::to_form_spec).collect()
}

pub fn planar_architecture_triangles(
    seed: &ImplicateSeed,
    options: UnfoldOptions,
) -> (Vec<ArchTriangle>, ArchMetrics) {
    let (quads, metrics) = planar_architecture_quads(seed, options);
    (triangulate_architecture_quads(&quads), metrics)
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
    let motor_pitch = if motor_lens.is_empty() {
        6.0
    } else {
        motor_lens[motor_lens.len() / 2] * 2.0 * motor_closure_coherence(seed)
    };
    let pitch = if seed_heat_measured(seed) {
        motor_pitch.clamp(3.0, 12.0)
    } else {
        3.0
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
fn unfold_contact_closure(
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
    // HM6 contact closure: project the observed biome p-set/contact record
    // through the core observer before stamping inferred surfaces. The core
    // projection sets the inferred luminaire material gain; an invalid biome
    // refuses inferred closure instead of silently inventing geometry.
    let core_material_gain = if let Some(biome) = seed.biome.as_ref().filter(|b| !b.regions.is_empty()) {
        let pre = crate::holomovement_bridge::pre_space_from_biome(seed, biome)?;
        let observer = rheo_holomovement::pre_space_display_observer(&pre)?;
        let projection = rheo_holomovement::project_observer_display(&pre, &observer)?;
        (0.5 + projection.material_luma as f32).clamp(0.5, 1.5)
    } else {
        1.0
    };
    // One seed-unfoldment plan: the exact boundary quads and the Holon complex
    // support/contact field are projections of the same plan (§3.1.4).
    let plan = architecture_plan(seed, options, origin, high, 1);
    let cell = options.cell;
    let dims = options.dims;
    let floor_cell_y = ((plan.metrics.floor_y - origin[1]) / cell).floor() as i32;
    let ceil_cell_y = ((plan.metrics.ceil_y - origin[1]) / cell).floor() as i32;
    const ROLE_FLOOR_COVERED: u32 = 1;
    const ROLE_CORRIDOR_CEILING: u32 = 3;
    const ROLE_FLOOR_OPEN: u32 = 9;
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
        let is_horizontal_role = role == ROLE_FLOOR_COVERED
            || role == ROLE_FLOOR_OPEN
            || role == ROLE_CORRIDOR_CEILING;
        let d_local = world_d
            + world_n[0] * origin[0]
            + world_n[1] * origin[1]
            + world_n[2] * origin[2];
        let Some(local) = HolonPlane::new(world_n, d_local, 1.0, 0.0) else {
            return Ok(());
        };
        if !is_horizontal_role && (cell_key[1] == floor_cell_y || cell_key[1] == ceil_cell_y) {
            // Keep the horizontal layer's material/role but append the wall
            // plane so the cell carries the floor/ceiling-wall contact wedge
            // for field-surface wedge AO (holon_wedge_ao). Exact architecture
            // uses arch-BVH contact rays instead.
            if let Some(existing) = complex.get(cell_key).copied() {
                if existing.provenance == Origin::Inferred
                    && matches!(existing.memory_slot, 1 | 2 | 3 | 9)
                {
                    let mut planes: Vec<HolonPlane> = existing.planes().to_vec();
                    let duplicate = planes.iter().any(|other| {
                        planes_coincide(*other, local, cell_key, cell)
                    });
                    if !duplicate && planes.len() < MAX_HOLON_PLANES {
                        planes.push(local);
                        if let Ok(mut rebuilt) = HolonRegion::from_planes(
                            &planes,
                            existing.material,
                            existing.provenance,
                        ) {
                            rebuilt.memory_slot = existing.memory_slot;
                            rebuilt.distinction = existing.distinction;
                            complex.insert(cell_key, rebuilt)?;
                        }
                    }
                    return Ok(());
                }
            }
            // No horizontal layer here (e.g. an open courtyard facade above
            // the corridor ceiling): fall through to normal wall stamping.
        }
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
        if let Some(mut region) = complex.get(cell_key).copied() {
            if region.provenance == Origin::Inferred && region.memory_slot != role {
                region.memory_slot = role;
                let _ = complex.insert(cell_key, region);
            }
        }
        Ok(())
    };
    let point_in_quad_xz = |p: [f32; 2], c: &[[f32; 3]; 4]| -> bool {
        let mut sign = 0.0f32;
        for i in 0..4 {
            let a = c[i];
            let b = c[(i + 1) % 4];
            let cross = (b[0] - a[0]) * (p[1] - a[2]) - (b[2] - a[2]) * (p[0] - a[0]);
            if cross.abs() < 1.0e-7 {
                continue;
            }
            if sign == 0.0 {
                sign = cross.signum();
            } else if cross.signum() != sign {
                return false;
            }
        }
        true
    };
    let distance = |a: [f32; 3], b: [f32; 3]| -> f32 {
        ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
    };
    for quad in &plan.quads {
        if complex.len() >= options.max_regions {
            break;
        }
        let c = quad.corners;
        let n = quad.normal;
        let d = -(n[0] * c[0][0] + n[1] * c[0][1] + n[2] * c[0][2]);
        if n[1].abs() > 0.65 {
            // Horizontal floor/ceiling quad: iterate the window cells inside
            // its xz extent and stamp the plane once per cell.
            let min_x = c.iter().map(|p| p[0]).fold(f32::INFINITY, f32::min);
            let max_x = c.iter().map(|p| p[0]).fold(f32::NEG_INFINITY, f32::max);
            let min_z = c.iter().map(|p| p[2]).fold(f32::INFINITY, f32::min);
            let max_z = c.iter().map(|p| p[2]).fold(f32::NEG_INFINITY, f32::max);
            let ix0 = ((min_x - origin[0]) / cell).floor() as i32 - 1;
            let ix1 = ((max_x - origin[0]) / cell).ceil() as i32 + 1;
            let iz0 = ((min_z - origin[2]) / cell).floor() as i32 - 1;
            let iz1 = ((max_z - origin[2]) / cell).ceil() as i32 + 1;
            for ix in ix0.max(0)..=ix1.min(dims[0] as i32 - 1) {
                for iz in iz0.max(0)..=iz1.min(dims[2] as i32 - 1) {
                    let wx = origin[0] + (ix as f32 + 0.5) * cell;
                    let wz = origin[2] + (iz as f32 + 0.5) * cell;
                    if !point_in_quad_xz([wx, wz], &c) {
                        continue;
                    }
                    let y = -(n[0] * wx + n[2] * wz + d) / n[1];
                    let p = [wx, y, wz];
                    if !inside(p, origin, high) {
                        continue;
                    }
                    stamp(complex, p, n, d, quad.material, quad.role)?;
                }
            }
        } else {
            // Vertical/tilted quad: dense sub-cell samples along both edges so
            // diagonal/yawed walls stay watertight on the Holon lattice.
            let step = (cell * 0.30).max(1.0e-4);
            let n1 = (distance(c[0], c[1]) / step).ceil().max(1.0) as i32;
            let n2 = (distance(c[0], c[3]) / step).ceil().max(1.0) as i32;
            for i in 0..=n1 {
                for j in 0..=n2 {
                    let s = i as f32 / n1 as f32;
                    let t = j as f32 / n2 as f32;
                    let w0 = (1.0 - s) * (1.0 - t);
                    let w1 = s * (1.0 - t);
                    let w2 = s * t;
                    let w3 = (1.0 - s) * t;
                    let p = [
                        w0 * c[0][0] + w1 * c[1][0] + w2 * c[2][0] + w3 * c[3][0],
                        w0 * c[0][1] + w1 * c[1][1] + w2 * c[2][1] + w3 * c[3][1],
                        w0 * c[0][2] + w1 * c[1][2] + w2 * c[2][2] + w3 * c[3][2],
                    ];
                    if !inside(p, origin, high) {
                        continue;
                    }
                    stamp(complex, p, n, d, quad.material, quad.role)?;
                    if complex.len() >= options.max_regions {
                        break;
                    }
                }
                if complex.len() >= options.max_regions {
                    break;
                }
            }
        }
    }
    // Lamps derive from the plan's emissive quads (same primitives used by the
    // renderer lights), clustered within one luminaire radius.
    let mut centers: Vec<[f32; 3]> = Vec::new();
    let mut accent_mat: Option<u16> = None;
    for quad in &plan.quads {
        if quad.emission > 0.0 {
            let c = quad.corners;
            centers.push([
                (c[0][0] + c[1][0] + c[2][0] + c[3][0]) * 0.25,
                (c[0][1] + c[1][1] + c[2][1] + c[3][1]) * 0.25,
                (c[0][2] + c[1][2] + c[2][2] + c[3][2]) * 0.25,
            ]);
            accent_mat.get_or_insert(quad.material);
        }
    }
    let mut used = vec![false; centers.len()];
    let mut lamps: Vec<[f32; 3]> = Vec::new();
    for i in 0..centers.len() {
        if used[i] {
            continue;
        }
        used[i] = true;
        let mut sum = centers[i];
        let mut count = 1.0f32;
        for j in (i + 1)..centers.len() {
            if !used[j] && distance(centers[i], centers[j]) < 0.55 {
                used[j] = true;
                sum[0] += centers[j][0];
                sum[1] += centers[j][1];
                sum[2] += centers[j][2];
                count += 1.0;
            }
        }
        lamps.push([sum[0] / count, sum[1] / count, sum[2] / count]);
    }
    let mut accent_rgb = accent_mat
        .and_then(|m| seed.materials.get(m as usize).map(|m| m.albedo))
        .unwrap_or([0.0; 3]);
    for channel in &mut accent_rgb {
        *channel = (*channel * core_material_gain).clamp(0.0, 1.0);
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
    pub last_seam: Option<SeamReport>,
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
            last_seam: None,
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
        // World-fixed seed: sliding the window must not translate observed
        // evidence or create observed copies; leading slabs come from the
        // seed-derived closure grammar (and its toroidal period when set).
        options.seed_shift = None;
        let mut brick = unfold_brick(&self.seed, BrickKey::new(0, 0, 0), options)?;
        self.last_seam = self.previous.as_ref().map(|prev| seam_report(prev, &brick));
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

/// Measured world-plane agreement over the shared overlap frontier ∂W.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SeamReport {
    pub overlap_cells: u32,
    pub mismatch_cells: u32,
    pub material_mismatch_cells: u32,
    pub max_offset_error_m: f32,
    pub max_normal_angle_rad: f32,
}

/// Compare the world planes of two windows over their shared cells, returning
/// both the mismatch count and the worst world-plane seam error.
pub fn seam_report(a: &UnfoldedBrick, b: &UnfoldedBrick) -> SeamReport {
    let canonical = |mut normal: [f32; 3], mut offset: f32| -> ([f32; 3], f32) {
        for axis in 0..3 {
            if normal[axis].abs() > 1.0e-6 {
                if normal[axis] < 0.0 {
                    normal = [-normal[0], -normal[1], -normal[2]];
                    offset = -offset;
                }
                break;
            }
        }
        (normal, offset)
    };
    let planes = |brick: &UnfoldedBrick| {
        let mut map: BTreeMap<
            [i32; 3],
            (Vec<([f32; 3], f32)>, u32, u32, Origin),
        > = BTreeMap::new();
        for cell in brick.complex.cells() {
            let region = brick.complex.get(*cell).expect("cell is in the window");
            if region.planes().is_empty() {
                continue;
            }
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
            let local_planes: Vec<([f32; 3], f32)> = region
                .planes()
                .iter()
                .map(|plane| {
                    let normal = plane.normal();
                    let offset = plane.plane[3]
                        - (normal[0] * brick.support.origin[0]
                            + normal[1] * brick.support.origin[1]
                            + normal[2] * brick.support.origin[2]);
                    canonical(normal, offset)
                })
                .collect();
            map.insert(
                key,
                (
                    local_planes,
                    region.material,
                    region.memory_slot,
                    region.provenance,
                ),
            );
        }
        map
    };
    let first = planes(a);
    let second = planes(b);
    let mut report = SeamReport::default();
    for (key, (first_planes, material, memory_slot, provenance)) in &first {
        if let Some((second_planes, other_material, other_slot, other_provenance)) =
            second.get(key)
        {
            report.overlap_cells += 1;
            let material_mismatch = material != other_material
                || memory_slot != other_slot
                || provenance != other_provenance;
            if material_mismatch {
                report.material_mismatch_cells += 1;
            }
            let mut mismatch = material_mismatch || first_planes.len() != second_planes.len();
            let mut used = vec![false; second_planes.len()];
            for (normal, offset) in first_planes {
                let mut best: Option<(usize, f32, f32)> = None;
                for (index, (other_normal, other_offset)) in
                    second_planes.iter().enumerate()
                {
                    if used[index] {
                        continue;
                    }
                    let dot = normal[0] * other_normal[0]
                        + normal[1] * other_normal[1]
                        + normal[2] * other_normal[2];
                    let sign = if dot >= 0.0 { 1.0 } else { -1.0 };
                    let offset_error = (offset - sign * other_offset).abs();
                    let angle = dot.abs().clamp(0.0, 1.0).acos();
                    if best.is_none_or(|(_, best_error, _)| offset_error < best_error) {
                        best = Some((index, offset_error, angle));
                    }
                }
                if let Some((index, offset_error, angle)) = best {
                    used[index] = true;
                    report.max_offset_error_m = report.max_offset_error_m.max(offset_error);
                    report.max_normal_angle_rad = report.max_normal_angle_rad.max(angle);
                    if angle > 0.99f32.acos() || offset_error > 0.05 {
                        mismatch = true;
                    }
                } else {
                    mismatch = true;
                }
            }
            if mismatch {
                report.mismatch_cells += 1;
            }
        }
    }
    report
}

/// Compare the world planes of two windows over their shared cells.
pub fn overlap_mismatch(a: &UnfoldedBrick, b: &UnfoldedBrick) -> (u32, u32) {
    let report = seam_report(a, b);
    (report.overlap_cells, report.mismatch_cells)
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

/// Compare two local planes at the shared cell centre. Normalizing at a
/// window-local point keeps deduplication independent of the window origin;
/// comparing stored local offsets directly made the tolerance drift by
/// `(n_a - n_b) · origin` across slides.
fn planes_coincide(
    mut a: HolonPlane,
    mut b: HolonPlane,
    cell: [i32; 3],
    cell_size: f32,
) -> bool {
    let canonical = |plane: &mut HolonPlane| {
        let n = plane.normal();
        if let Some(axis) = (0..3).find(|axis| n[*axis].abs() > 1.0e-6)
            && n[axis] < 0.0
        {
            for value in &mut plane.plane {
                *value = -*value;
            }
        }
    };
    canonical(&mut a);
    canonical(&mut b);
    let na = a.normal();
    let nb = b.normal();
    let dot = na[0] * nb[0] + na[1] * nb[1] + na[2] * nb[2];
    if dot <= 0.999 {
        return false;
    }
    let center = [
        (cell[0] as f32 + 0.5) * cell_size,
        (cell[1] as f32 + 0.5) * cell_size,
        (cell[2] as f32 + 0.5) * cell_size,
    ];
    let va = na[0] * center[0] + na[1] * center[1] + na[2] * center[2] + a.plane[3];
    let vb = nb[0] * center[0] + nb[1] * center[1] + nb[2] * center[2] + b.plane[3];
    (va - vb).abs() < 0.001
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
        let cell_size = complex.support.cell;
        let duplicate = planes
            .iter()
            .any(|other| planes_coincide(*other, plane, cell, cell_size));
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
                'grow: loop {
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
                    appearance: None,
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
    use crate::implicate::{SeedBounds, SeedFeature, SeedHeat, SeedMaterial, SeedRoom};

    fn default_options() -> UnfoldOptions {
        let mut options = UnfoldOptions::default();
        options.observed_projection = false;
        options
    }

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
                    heat: SeedHeat::new(0.1, 0.2, 0.5, 0.1).unwrap(),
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
    fn bevel_architecture_quads_preserves_outer_boundary_and_lifts_inner_face() {
        let quad = ArchQuad {
            corners: [
                [0.0, 0.0, 0.0],
                [2.0, 0.0, 0.0],
                [2.0, 1.0, 0.0],
                [0.0, 1.0, 0.0],
            ],
            normal: [0.0, 0.0, 1.0],
            color: [0.4, 0.4, 0.4],
            emission: 0.0,
            role: 2,
            material: 0,
            roughness: 0.6,
            metallic: 0.0,
            form_scale: 0.4,
            form: 1,
            spatial: None,
            provenance: ProvenanceRecord::inferred_closure(1),
        };
        let beveled = bevel_architecture_quads(vec![quad]);
        assert_eq!(beveled.len(), 5);
        let inner = beveled[0];
        assert!(inner.corners.iter().all(|c| c[2] > 0.01));
        assert!(beveled[1..]
            .iter()
            .all(|q| (q.normal[0] - inner.normal[0]).abs()
                + (q.normal[1] - inner.normal[1]).abs()
                + (q.normal[2] - inner.normal[2]).abs() > 0.01));
        for corner in quad.corners {
            assert!(beveled[1..]
                .iter()
                .any(|q| q.corners.iter().any(|c| {
                    (c[0] - corner[0]).abs() < 1.0e-6
                        && (c[1] - corner[1]).abs() < 1.0e-6
                        && (c[2] - corner[2]).abs() < 1.0e-6
                })));
        }
        let mut observed = quad;
        observed.provenance = ProvenanceRecord::new(
            Origin::Observed,
            crate::provenance::ProducerRelation::ObservedEvidence,
            0,
        );
        let observed_kept = bevel_architecture_quads(vec![observed]);
        assert_eq!(observed_kept.len(), 1);
        assert_eq!(observed_kept[0].corners, quad.corners);
        let mut floor = quad;
        floor.normal = [0.0, 1.0, 0.0];
        let floor_kept = bevel_architecture_quads(vec![floor]);
        assert_eq!(floor_kept.len(), 1);
        assert_eq!(floor_kept[0].corners, quad.corners);
        let mut step = quad;
        step.corners = [
            [0.0, 0.0, 0.0],
            [0.25, 0.0, 0.0],
            [0.25, 0.25, 0.0],
            [0.0, 0.25, 0.0],
        ];
        assert_eq!(bevel_architecture_quads(vec![step]).len(), 5);
        let mut small = quad;
        small.corners = [
            [0.0, 0.0, 0.0],
            [0.1, 0.0, 0.0],
            [0.1, 0.1, 0.0],
            [0.0, 0.1, 0.0],
        ];
        assert_eq!(bevel_architecture_quads(vec![small]).len(), 1);
    }

    #[test]
    fn support_form_triangles_keep_material_provenance_and_winding() {
        let mut seed = test_seed();
        let material = seed.materials[0];
        let form = |center: [f32; 3], normal: [f32; 3], provenance: Origin| FormSpec {
            center,
            normal,
            tangent_u: [1.0, 0.0, 0.0],
            tangent_v: [0.0, 1.0, 0.0],
            half_extent: [0.5, 0.25],
            material: 0,
            provenance,
            regions: 1,
            appearance: None,
        };
        let forms = vec![
            form([0.0, 0.0, 2.0], [0.0, 0.0, 1.0], Origin::Observed),
            form([0.0, 0.0, 3.0], [0.0, 0.0, 1.0], Origin::Inferred),
            form([0.0, 0.0, 4.0], [0.0, 0.0, 0.0], Origin::Inferred),
        ];
        let tris = support_form_triangles(&seed, &forms);
        assert_eq!(tris.len(), 4);
        assert!(tris[..2].iter().all(|t| t.provenance.origin == Origin::Observed));
        assert!(tris[2..].iter().all(|t| t.provenance.origin == Origin::Inferred));
        assert!(tris.iter().all(|t| t.material == 0
            && t.color == material.albedo
            && (t.roughness - material.roughness).abs() < 1.0e-6
            && t.form == material.form));
        for tri in &tris {
            let cross_normal = cross(
                [
                    tri.positions[1][0] - tri.positions[0][0],
                    tri.positions[1][1] - tri.positions[0][1],
                    tri.positions[1][2] - tri.positions[0][2],
                ],
                [
                    tri.positions[2][0] - tri.positions[0][0],
                    tri.positions[2][1] - tri.positions[0][1],
                    tri.positions[2][2] - tri.positions[0][2],
                ],
            );
            assert!(cross_normal[2] > 0.0);
        }
    }

    #[test]
    fn architecture_quad_support_form_roundtrip_preserves_appearance() {
        let quad = ArchQuad {
            corners: [
                [0.0, -1.0, 1.0],
                [2.0, -1.0, 1.0],
                [2.0, 1.0, 1.0],
                [0.0, 1.0, 1.0],
            ],
            normal: [0.0, 0.0, 1.0],
            color: [0.25, 0.5, 0.75],
            emission: 0.4,
            role: 8,
            material: 0,
            roughness: 0.42,
            metallic: 0.3,
            form_scale: 0.25,
            form: 123,
            spatial: None,
            provenance: ProvenanceRecord::inferred_closure(0),
        };
        let form = quad.to_form_spec().expect("support form");
        assert!(form.appearance.is_some());
        let seed = test_seed();
        let tris = support_form_triangles(&seed, &[form]);
        let expected = triangulate_quads(&[quad]);
        assert_eq!(tris.len(), expected.len());
        for (actual, expected) in tris.iter().zip(&expected) {
            assert_eq!(actual, expected);
        }
    }

    #[test]
    fn observed_only_control_excludes_inferred_extension() {
        let seed = test_seed();
        let mut options = default_options();
        options.observed_only = true;
        options.dims = [32, 24, 32];
        options.cell = 0.25;
        options.max_regions = 4096;
        options.max_breadth = 3;
        options.origin = Some([-1.0, -1.0, -1.0]);
        let brick = unfold_brick(&seed, BrickKey::new(0, 0, 0), options).unwrap();
        assert_eq!(brick.stats.inferred_regions, 0);
        assert!(brick.stats.observed_regions > 0);
        let (triangles, _) = planar_architecture_triangles(&seed, options);
        assert!(
            triangles
                .iter()
                .all(|triangle| triangle.provenance.origin == Origin::Observed),
            "observed-only control emitted non-observed carriers"
        );
    }

    #[test]
    fn synthetic_2d_2p5d_3d_captures_unfold_through_one_function() {
        let seed = test_seed();
        let origin = [-1.0, -1.0, -1.0];
        let high = [8.0, 4.0, 8.0];
        let reference = ProjectionSubspace {
            kind: ProjectionSubspaceKind::Planar,
            confidence: 0.9,
            plane_normal: [0.0, 0.0, 1.0],
            extrusion_axis: [0.0, 0.0, 1.0],
            plane_rank: 1,
            geometry_rank: 2,
            motion_rank: 0,
        };
        let extrusion = ProjectionSubspace {
            kind: ProjectionSubspaceKind::OrthogonalExtrusion,
            extrusion_axis: [1.0, 0.0, 0.0],
            motion_rank: 1,
            ..reference.clone()
        };
        let full = ProjectionSubspace {
            kind: ProjectionSubspaceKind::Full3D,
            geometry_rank: 3,
            plane_rank: 3,
            motion_rank: 2,
            ..reference.clone()
        };
        let refused = ProjectionSubspace {
            kind: ProjectionSubspaceKind::Refused,
            confidence: 0.0,
            ..reference
        };

        let mut non_empty = 0usize;
        for subspace in [reference, extrusion, full, refused] {
            let options = UnfoldOptions {
                capture_subspace: Some(subspace.clone()),
                ..UnfoldOptions::default()
            };
            let plan = architecture_plan(&seed, options, origin, high, 0);
            if subspace.kind == ProjectionSubspaceKind::Refused {
                assert!(plan.quads.is_empty());
            } else {
                assert!(!plan.quads.is_empty(), "subspace {:?}", subspace.kind);
                non_empty += 1;
            }
            let brick = unfold_brick(&seed, BrickKey::new(0, 0, 0), options).unwrap();
            assert!(!brick.complex.is_empty());
        }
        assert_eq!(non_empty, 3);
        // The extrusion subspace drives the same seed frame axis.
        let options = UnfoldOptions {
            capture_subspace: Some(ProjectionSubspace {
                kind: ProjectionSubspaceKind::OrthogonalExtrusion,
                extrusion_axis: [1.0, 0.0, 0.0],
                ..reference
            }),
            ..UnfoldOptions::default()
        };
        let frame = derive_seed_frame(&seed, options, origin, high);
        assert!(frame.axis_v[0].abs() > 0.99, "{:?}", frame.axis_v);
    }

    #[test]
    fn observed_brick_covers_atoms_and_forms() {
        let seed = test_seed();
        let brick = unfold_brick(&seed, BrickKey::new(0, 0, 0), default_options()).unwrap();
        assert!(brick.stats.observed_regions > 0);
        assert!(brick.stats.regions > 0);
        assert!(brick.stats.forms > 0);
        assert_eq!(brick.complex.len(), brick.stats.regions as usize);
    }

    #[test]
    fn unfoldment_is_deterministic() {
        let seed = test_seed();
        let a = unfold_brick(&seed, BrickKey::new(0, 0, 0), default_options()).unwrap();
        let b = unfold_brick(&seed, BrickKey::new(0, 0, 0), default_options()).unwrap();
        assert_eq!(a.digest(), b.digest());
        assert_eq!(a.stats, b.stats);
    }

    #[test]
    fn motor_breadth_extends_outside_observed() {
        let seed = test_seed();
        let mut options = default_options();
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
        let brick = unfold_brick(&seed, BrickKey::new(0, 0, 0), default_options()).unwrap();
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
        let mut options = default_options();
        options.max_regions = 3;
        let brick = unfold_brick(&seed, BrickKey::new(0, 0, 0), options).unwrap();
        assert!(brick.stats.regions <= 3);
    }

    #[test]
    fn mesh_covers_the_unfolded_surface() {
        let seed = test_seed();
        let brick = unfold_brick(&seed, BrickKey::new(0, 0, 0), default_options()).unwrap();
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
        let brick = unfold_brick(&seed, BrickKey::new(0, 0, 0), default_options()).unwrap();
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
        let brick = unfold_brick(&seed, BrickKey::new(0, 0, 0), default_options()).unwrap();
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
        let mut options = default_options();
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
        let mut options = default_options();
        options.dims = [16, 16, 16];
        options.cell = 0.25;
        options.max_breadth = 0;
        let mut window = StreamWindow::new(seed, [0.0, 0.0, 0.0], [0.0, 0.0, -2.0], options);
        let first = window.advance().unwrap();
        let second = window.advance().unwrap();
        assert_eq!(window.advances, 2);
        assert_eq!(window.origin, [0.0, 0.0, -4.0]);
        assert!((window.travelled() - 4.0).abs() < 1.0e-6);
        let (overlap, mismatch) = overlap_mismatch(&first, &second);
        assert_eq!(mismatch, 0);
        let seam = seam_report(&first, &second);
        assert_eq!(seam.overlap_cells, overlap);
        assert_eq!(seam.mismatch_cells, 0);
        assert!(seam.max_offset_error_m <= 0.00579);
        assert!(seam.max_normal_angle_rad <= 0.01);
    }

    #[test]
    fn q2_toroidal_48m_window_is_world_fixed_deterministic_and_control_aware() {
        let path = std::path::Path::new(
            "/mnt/storage/opencode/tmp/pack_q2_rtx/sections/implicate.bin",
        );
        let Ok(bytes) = std::fs::read(path) else {
            return;
        };
        let seed = ImplicateSeed::decode(&bytes).unwrap();
        let mut options = UnfoldOptions::default();
        options.dims = [96, 48, 96];
        options.cell = 0.5;
        options.max_breadth = 6;
        options.max_regions = 80_000;
        options.origin = Some([-2.0, -1.4257804, -5.962393]);
        options.progression_axis = Some([0.99904966, 0.0, -0.04358703]);
        options.progression_origin = Some([0.0, 0.0]);
        options.toroidal_period_m = Some(48.0);
        let origin = options.origin.unwrap();
        let mut window = StreamWindow::new(seed.clone(), origin, [8.0, 0.0, 0.0], options);
        let first = window.advance().unwrap();
        let second = window.advance().unwrap();
        let seam = window.last_seam.expect("overlap frontier measured");
        assert!(seam.overlap_cells > 1000, "overlap {}", seam.overlap_cells);
        assert_eq!(seam.mismatch_cells, 0);
        assert!(seam.max_offset_error_m <= 0.00579);
        assert!(seam.max_normal_angle_rad <= 0.01);
        let world_cells = |brick: &UnfoldedBrick| -> BTreeSet<[i32; 3]> {
            let cell = brick.support.cell;
            brick
                .complex
                .cells()
                .map(|key| {
                    let world = [
                        brick.support.origin[0] + (key[0] as f32 + 0.5) * cell,
                        brick.support.origin[1] + (key[1] as f32 + 0.5) * cell,
                        brick.support.origin[2] + (key[2] as f32 + 0.5) * cell,
                    ];
                    [
                        (world[0] / cell).floor() as i32,
                        (world[1] / cell).floor() as i32,
                        (world[2] / cell).floor() as i32,
                    ]
                })
                .collect()
        };
        let first_cells = world_cells(&first);
        let second_cells = world_cells(&second);
        assert!(second_cells.difference(&first_cells).count() > 0, "leading slab");
        assert!(first_cells.difference(&second_cells).count() > 0, "evicted slab");
        assert!(first.stats.observed_regions > 0);
        assert!(second.stats.inferred_regions > 0);
        let _third = window.advance().unwrap();
        let fourth = window.advance().unwrap();
        assert_eq!(fourth.stats.observed_regions, 0, "observed stays at true position");
        assert!(fourth.stats.inferred_regions > 0, "inferred continuation persists");
        let mut repeat = StreamWindow::new(seed.clone(), origin, [8.0, 0.0, 0.0], options);
        assert_eq!(repeat.advance().unwrap().digest(), first.digest());
        let mut observed_only = options;
        observed_only.observed_only = true;
        let mut ol = StreamWindow::new(seed, origin, [8.0, 0.0, 0.0], observed_only);
        let brick = ol.advance().unwrap();
        assert_eq!(brick.stats.inferred_regions, 0);
        assert_eq!(brick.stats.regions, brick.stats.observed_regions);
        assert!(!brick.complex.is_empty());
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
            appearance: None,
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
        let mut options = default_options();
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
            unfold_brick(&seed, BrickKey::new(50, 0, 50), default_options()).unwrap();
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
        let mut options = default_options();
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
        let mut options = default_options();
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

    fn masonry_test_seed() -> ImplicateSeed {
        let bounds = SeedBounds::new([-1.0, -1.0, -1.0], [8.0, 4.0, 8.0]).unwrap();
        let mut seed = ImplicateSeed::new(0.25, bounds, 4, [5u8; 32]).unwrap();
        let cool = seed
            .push_material(SeedMaterial {
                albedo: [0.05, 0.65, 0.63],
                roughness: 0.75,
                form: 0,
                weight: 1.0,
            })
            .unwrap();
        let mut push = |pos: [f32; 3], normal: [f32; 3]| {
            seed.push_atom(SeedAtom {
                position: pos,
                plane: SeedPlane::new(normal, -normal[0] * pos[0] - normal[1] * pos[1] - normal[2] * pos[2], 1.0, 1.0)
                    .unwrap(),
                distinction: [1.0, 1.0, 0.0, 1.0],
                heat: SeedHeat::new(0.2, 0.5, 0.0, 0.2).unwrap(),
                scale: 0,
                material: cool,
                provenance: Origin::Observed,
                observations: 4,
                residual: 0.01,
            })
            .unwrap();
        };
        for ix in 0..8 {
            for iz in 0..8 {
                let x = 0.5 + ix as f32 * 0.25;
                let z = 0.5 + iz as f32 * 0.25;
                push([x, 0.7, z], [0.0, 1.0, 0.0]);
                push([x, 3.08, z], [0.0, -1.0, 0.0]);
            }
        }
        for iy in 0..8 {
            let y = 0.7 + iy as f32 * 0.25;
            for iz in 0..8 {
                push([0.5, y, 0.5 + iz as f32 * 0.25], [1.0, 0.0, 0.0]);
            }
            for ix in 0..8 {
                push([0.5 + ix as f32 * 0.25, y, 0.5], [0.0, 0.0, 1.0]);
            }
        }
        seed.push_motor(SeedMotor::new([0.0, 0.0, 3.0], [0.0, 0.0, 0.0, 1.0], 4.0, 2).unwrap())
            .unwrap();
        seed
    }

    fn plan_vs_complex_mismatches(seed: &ImplicateSeed, options: UnfoldOptions) -> (usize, usize) {
        let brick = unfold_brick(seed, BrickKey::new(0, 0, 0), options).expect("unfold");
        let origin = options.origin.unwrap_or(seed.bounds.min);
        let high = [
            origin[0] + options.dims[0] as f32 * options.cell,
            origin[1] + options.dims[1] as f32 * options.cell,
            origin[2] + options.dims[2] as f32 * options.cell,
        ];
        let plan = architecture_plan(seed, options, origin, high, 1);
        let floor_row = ((plan.metrics.floor_y - origin[1]) / options.cell).floor() as i32;
        let ceil_row = ((plan.metrics.ceil_y - origin[1]) / options.cell).floor() as i32;
        let mut checked = 0usize;
        let mut mismatches = 0usize;
        for quad in &plan.quads {
            let c = quad.corners;
            let (n1, n2) = if quad.normal[1].abs() > 0.65 { (2, 2) } else { (2, 3) };
            for i in 0..n1 {
                for j in 0..n2 {
                    let s = (i as f32 + 0.5) / n1 as f32;
                    let t = (j as f32 + 0.5) / n2 as f32;
                    let w0 = (1.0 - s) * (1.0 - t);
                    let w1 = s * (1.0 - t);
                    let w2 = s * t;
                    let w3 = (1.0 - s) * t;
                    let p = [
                        w0 * c[0][0] + w1 * c[1][0] + w2 * c[2][0] + w3 * c[3][0],
                        w0 * c[0][1] + w1 * c[1][1] + w2 * c[2][1] + w3 * c[3][1],
                        w0 * c[0][2] + w1 * c[1][2] + w2 * c[2][2] + w3 * c[3][2],
                    ];
                    if !inside(p, origin, high) {
                        continue;
                    }
                    let cell = local_cell(p, origin, options.cell, options.dims);
                    let horizontal_role = matches!(quad.role, 1 | 3 | 9);
                    if !horizontal_role && (cell[1] == floor_row || cell[1] == ceil_row) {
                        continue;
                    }
                    let Some(region) = brick.complex.get(cell) else {
                        mismatches += 1;
                        checked += 1;
                        continue;
                    };
                    checked += 1;
                    // Primary structural families must store the exact plane;
                    // sub-cell decorative blades may share a capped four-plane
                    // region, so their cell only needs an opaque boundary.
                    let primary = matches!(quad.role, 1 | 2 | 3 | 5 | 9 | 10);
                    let plane_ok = |candidate: &HolonRegion| -> bool {
                        candidate.planes().iter().any(|plane| {
                            if !primary {
                                return plane.transmission <= 0.02;
                            }
                            let n = plane.normal();
                            let dot = n[0] * quad.normal[0]
                                + n[1] * quad.normal[1]
                                + n[2] * quad.normal[2];
                            dot.abs() > 0.99
                        })
                    };
                    let mut aligned = plane_ok(region);
                    if !aligned {
                        // A quad sliver touching a cell at its rim may land in
                        // an adjacent cell within the quantisation bound.
                        for (dx, dy, dz) in [(1,0,0),(-1,0,0),(0,1,0),(0,-1,0),(0,0,1),(0,0,-1)] {
                            let nb = [cell[0] + dx, cell[1] + dy, cell[2] + dz];
                            if let Some(found) = brick.complex.get(nb)
                                && plane_ok(found)
                            {
                                aligned = true;
                                break;
                            }
                        }
                    }
                    if !aligned {
                        mismatches += 1;
                    }
                }
            }
        }
        (checked, mismatches)
    }

    #[test]
    fn holon_complex_carries_contact_wedges_for_ao() {
        for seed in [test_seed(), masonry_test_seed()] {
            let mut options = default_options();
            options.dims = [32, 32, 32];
            options.cell = 0.25;
            options.max_breadth = 6;
            options.max_regions = 28_000;
            options.origin = Some([-1.0, -1.0, -1.0]);
            options.floor = Some(0.0);
            let brick = unfold_brick(&seed, BrickKey::new(0, 0, 0), options).expect("unfold");
            let wedged = brick
                .complex
                .cells()
                .filter_map(|cell| brick.complex.get(*cell))
                .filter(|region| region.planes().len() >= 2)
                .count();
            assert!(wedged > 0, "Holon complex must carry multi-plane contact wedges");
            let floor_wall_contact = brick
                .complex
                .cells()
                .filter_map(|cell| brick.complex.get(*cell))
                .any(|region| {
                    let planes = region.planes();
                    planes.len() >= 2
                        && planes.iter().any(|p| p.normal()[1].abs() > 0.65)
                        && planes.iter().any(|p| p.normal()[1].abs() < 0.65)
                });
            assert!(
                floor_wall_contact,
                "floor/ceiling-wall seam cells must carry both planes for contact AO"
            );
            assert!(
                !brick.complex.contacts().is_empty(),
                "Holon complex must carry face contacts"
            );
        }
    }

    #[test]
    fn architecture_quads_project_into_holon_complex_without_drift() {
        let mut options = default_options();
        options.dims = [32, 32, 32];
        options.cell = 0.25;
        options.max_breadth = 6;
        options.max_regions = 28_000;
        options.origin = Some([-1.0, -1.0, -1.0]);
        options.floor = Some(0.0);
        let (checked, mismatches) = plan_vs_complex_mismatches(&test_seed(), options);
        assert!(checked > 50, "expected sampled plan cells, got {checked}");
        assert_eq!(mismatches, 0, "plan quads did not project into Holon support");

        let masonry_seed = masonry_test_seed();
        let mut mopts = options;
        mopts.origin = Some([-1.0, -1.0, -1.0]);
        let (checked, mismatches) = plan_vs_complex_mismatches(&masonry_seed, mopts);
        assert!(checked > 50, "expected sampled masonry cells, got {checked}");
        assert_eq!(mismatches, 0, "masonry quads did not project into Holon support");
    }

    #[test]
    fn architecture_frame_tracks_seed_motor_and_material_invariants() {
        let seed = masonry_test_seed();
        let options = default_options();
        let origin = [-1.0, -1.0, -1.0];
        let high = [7.0, 7.0, 7.0];
        let frame_a = derive_seed_frame(&seed, options, origin, high);
        assert!(frame_a.enclosed);
        let mut seed_longer = seed.clone();
        seed_longer
            .push_motor(SeedMotor::new([0.0, 0.0, 6.0], [0.0, 0.0, 0.0, 1.0], 100.0, 2).unwrap())
            .unwrap();
        let frame_b = derive_seed_frame(&seed_longer, options, origin, high);
        assert_ne!(
            frame_a.pitch, frame_b.pitch,
            "motor lattice must set the seed frame pitch"
        );
        let corridor = derive_seed_frame(&test_seed(), options, origin, high);
        assert!(!corridor.enclosed, "muted seed keeps the open-bay closure");
        assert_ne!(
            corridor.floor_y, frame_a.floor_y,
            "seed horizontal p-sets must shape the frame floor datum"
        );
    }

    #[test]
    fn observed_room_set_repeats_as_the_whole_level_motif() {
        let mut seed = masonry_test_seed();
        let base = 0u16;
        let mut walls = Vec::new();
        for albedo in [
            [0.03, 0.03, 0.85],
            [0.82, 0.42, 0.03],
            [0.42, 0.42, 0.42],
        ] {
            walls.push(
                seed.push_material(SeedMaterial {
                    albedo,
                    roughness: 0.75,
                    form: 0,
                    weight: 0.25,
                })
                .unwrap(),
            );
        }
        for (index, wall) in walls.iter().enumerate() {
            seed.rooms.push(SeedRoom {
                wall: *wall,
                accent: base,
                floor: base,
                ceiling: base,
                weight: 0.25 + 0.10 * index as f32,
                width_scale: 0.9 + 0.1 * index as f32,
                depth_scale: 1.0,
                height_scale: 0.9 + 0.08 * index as f32,
                opening_share: 0.15 + 0.05 * index as f32,
                neighbors: [u16::MAX; 4],
            });
        }
        let feature_material = seed
            .push_material(SeedMaterial {
                albedo: [0.85, 0.80, 0.30],
                roughness: 0.5,
                form: 0,
                weight: 0.1,
            })
            .unwrap();
        seed.features.push(SeedFeature {
            room: 1,
            support: 1,
            material: feature_material,
            anchor: [0.0, 0.55],
            half_extent: [0.12, 0.16],
            emission: 0.2,
            weight: 0.2,
            provenance: ProvenanceRecord::inferred_closure(0),
        });
        // Deterministic weighted sampling: repeated queries are stable, every
        // observed room occurs across the lattice, and the sequence is not a
        // rigid modulo cycle.
        let sample: Vec<usize> = (0..64)
            .map(|j| room_theme_index(&seed, 0, j).unwrap())
            .collect();
        assert_eq!(sample[0], room_theme_index(&seed, 0, 0).unwrap());
        let unique: BTreeSet<usize> = sample.iter().copied().collect();
        assert_eq!(unique.len(), 3, "all observed rooms must occur");
        let cycle: Vec<usize> = (0..6).map(|j| j % 3).collect();
        assert_ne!(&sample[..6], &cycle[..]);
        for window in sample.windows(6) {
            assert!(
                !window.iter().enumerate().all(|(k, v)| *v == k % 3),
                "room sequence must not be a rigid modulo colour cycle"
            );
        }

        let mut options = default_options();
        options.dims = [32, 32, 32];
        options.cell = 0.25;
        options.origin = Some([-1.0, -1.0, -1.0]);
        options.max_regions = 28_000;
        options.max_breadth = 6;
        let plan = architecture_plan(&seed, options, [-1.0; 3], [7.0; 3], 1);
        let wall_materials: BTreeSet<u16> = plan
            .quads
            .iter()
            .filter(|q| q.role == 10)
            .map(|q| q.material)
            .collect();
        for wall in &walls {
            assert!(
                wall_materials.contains(wall),
                "plan must render every observed room material"
            );
        }
        let feature_quads = plan
            .quads
            .iter()
            .filter(|q| q.material == feature_material)
            .count();
        assert!(feature_quads > 0, "observed feature must project into the plan");
        let brick = unfold_brick(&seed, BrickKey::new(0, 0, 0), options).unwrap();
        let complex_walls: BTreeSet<u16> = brick
            .complex
            .cells()
            .filter_map(|cell| brick.complex.get(*cell))
            .filter(|region| region.memory_slot == 10 || region.memory_slot == 0)
            .map(|region| region.material as u16)
            .collect();
        assert!(
            complex_walls.is_superset(&wall_materials),
            "Holon support projection must carry all observed room themes"
        );

        // Seed-swap control: reordering the observed room set changes the plan.
        let mut swapped = seed.clone();
        swapped.rooms.reverse();
        let swapped_plan = architecture_plan(&swapped, options, [-1.0; 3], [7.0; 3], 1);
        let original_wall_order: Vec<u16> = plan
            .quads
            .iter()
            .filter(|q| q.role == 10)
            .map(|q| q.material)
            .collect();
        let swapped_wall_order: Vec<u16> = swapped_plan
            .quads
            .iter()
            .filter(|q| q.role == 10)
            .map(|q| q.material)
            .collect();
        assert_ne!(original_wall_order, swapped_wall_order);
    }

    #[test]
    fn observed_level_closure_adapts_footprints_features_and_source_swap() {
        let mut seed = masonry_test_seed();
        let base = 0u16;
        let mut walls = Vec::new();
        for albedo in [[0.05, 0.05, 0.8], [0.8, 0.45, 0.05]] {
            walls.push(
                seed.push_material(SeedMaterial {
                    albedo,
                    roughness: 0.75,
                    form: 0,
                    weight: 0.5,
                })
                .unwrap(),
            );
        }
        for (index, wall) in walls.iter().enumerate() {
            seed.rooms.push(SeedRoom {
                wall: *wall,
                accent: base,
                floor: base,
                ceiling: base,
                weight: 0.5,
                width_scale: 0.84 + 0.32 * index as f32,
                depth_scale: 0.86 + 0.28 * index as f32,
                height_scale: 0.85 + 0.30 * index as f32,
                opening_share: 0.08 + 0.12 * index as f32,
                neighbors: [(index as u16 + 1) % 2, u16::MAX, u16::MAX, u16::MAX],
            });
        }
        let feature_mat = seed
            .push_material(SeedMaterial {
                albedo: [0.85, 0.80, 0.30],
                roughness: 0.5,
                form: 0,
                weight: 0.1,
            })
            .unwrap();
        seed.features.push(SeedFeature {
            room: 0,
            support: 1,
            material: feature_mat,
            anchor: [0.0, 0.5],
            half_extent: [0.06, 0.06],
            emission: 0.0,
            weight: 0.05,
            provenance: ProvenanceRecord::inferred_closure(0),
        });
        let mut options = default_options();
        options.dims = [32, 32, 32];
        options.cell = 0.25;
        options.origin = Some([-1.0, -1.0, -1.0]);
        options.max_regions = 28_000;
        options.max_breadth = 6;
        let plan = architecture_plan(&seed, options, [-1.0; 3], [7.0; 3], 1);
        // Variable footprints: wall-plane coordinates are not a constant grid.
        let mut x_coords: Vec<f32> = plan
            .quads
            .iter()
            .filter(|q| q.role == 10)
            .flat_map(|q| q.corners.iter().map(|c| c[0]))
            .collect();
        x_coords.sort_by(f32::total_cmp);
        x_coords.dedup_by(|a, b| (*a - *b).abs() < 1.0e-4);
        assert!(x_coords.len() > 4);
        let spacings: Vec<f32> = x_coords.windows(2).map(|w| w[1] - w[0]).collect();
        let min_space = spacings.iter().copied().fold(f32::INFINITY, f32::min);
        let max_space = spacings.iter().copied().fold(0.0f32, f32::max);
        assert!(max_space - min_space > 1.0e-3, "footprint spacing must vary");
        // Variable heights: ceilings do not all lie at one datum.
        let mut ceiling_ys: Vec<f32> = plan
            .quads
            .iter()
            .filter(|q| q.role == 3)
            .map(|q| q.corners[0][1])
            .collect();
        ceiling_ys.sort_by(f32::total_cmp);
        ceiling_ys.dedup_by(|a, b| (*a - *b).abs() < 1.0e-3);
        assert!(ceiling_ys.len() >= 2, "room heights must follow observed modules");
        // Support-rate feature placement: features appear and their placement
        // varies across cells rather than copying one fixed block position.
        let mut feature_centers: Vec<(f32, f32)> = plan
            .quads
            .iter()
            .filter(|q| q.material == feature_mat)
            .map(|q| {
                let cx = q.corners.iter().map(|c| c[0]).sum::<f32>() / 4.0;
                let cz = q.corners.iter().map(|c| c[2]).sum::<f32>() / 4.0;
                (cx, cz)
            })
            .collect();
        feature_centers.sort_by(|a, b| a.0.total_cmp(&b.0));
        feature_centers.dedup_by(|a, b| (*a).0 == (*b).0 && (*a).1 == (*b).1);
        assert!(feature_centers.len() >= 2, "features must place with cell variation");
        // Video-swap control: same room records, different source video digest
        // re-keys room/feature selection and footprints.
        let mut swapped_video = seed.clone();
        swapped_video.source_digest[0] ^= 0x5a;
        let swapped_plan = architecture_plan(&swapped_video, options, [-1.0; 3], [7.0; 3], 1);
        let original_order: Vec<(u16, f32)> = plan
            .quads
            .iter()
            .filter(|q| q.role == 10)
            .map(|q| (q.material, q.corners[0][0]))
            .collect();
        let swapped_order: Vec<(u16, f32)> = swapped_plan
            .quads
            .iter()
            .filter(|q| q.role == 10)
            .map(|q| (q.material, q.corners[0][0]))
            .collect();
        assert_ne!(original_order, swapped_order);
    }

    #[test]
    fn observed_level_geometry_and_feature_parity_gate() {
        let mut seed = masonry_test_seed();
        let base = 0u16;
        let weights = [0.17, 0.15, 0.49, 0.19];
        for (index, weight) in weights.into_iter().enumerate() {
            let wall = seed
                .push_material(SeedMaterial {
                    albedo: [
                        0.1 + 0.2 * index as f32,
                        0.5 - 0.08 * index as f32,
                        0.8 - 0.15 * index as f32,
                    ],
                    roughness: 0.75,
                    form: if index == 2 { 1 } else { 0 },
                    weight,
                })
                .unwrap();
            seed.rooms.push(SeedRoom {
                wall,
                accent: base,
                floor: base,
                ceiling: base,
                weight,
                width_scale: [0.82, 0.9, 1.0, 1.18][index],
                depth_scale: [0.86, 0.96, 1.02, 1.14][index],
                height_scale: [0.85, 0.95, 1.02, 1.12][index],
                opening_share: [0.06, 0.1, 0.12, 0.18][index],
                neighbors: [
                    ((index + 1) % 4) as u16,
                    ((index + 3) % 4) as u16,
                    u16::MAX,
                    u16::MAX,
                ],
            });
        }
        let fm = seed
            .push_material(SeedMaterial {
                albedo: [0.8, 0.75, 0.3],
                roughness: 0.5,
                form: 0,
                weight: 0.1,
            })
            .unwrap();
        for (room, weight) in [(0u16, 0.03f32), (1, 0.02), (2, 0.04), (3, 0.015)] {
            seed.features.push(SeedFeature {
                room,
                support: (room % 3) as u16,
                material: fm,
                anchor: [0.0, 0.5],
                half_extent: [0.05, 0.05],
                emission: 0.0,
                weight,
            provenance: ProvenanceRecord::inferred_closure(0),
            });
        }
        let mut options = default_options();
        options.dims = [28, 32, 28];
        options.cell = 0.25;
        options.origin = Some([-1.0, -1.0, -1.0]);
        options.max_regions = 28_000;
        options.max_breadth = 6;
        let report = measure_level_parity(&seed, options, [-1.0; 3], [6.0; 3]);
        println!("level parity: {}", report.summary());
        assert!(report.theme_total_variation < 0.12);
        assert_eq!(report.observed_width_range, report.generated_width_range);
        assert_eq!(report.observed_height_range, report.generated_height_range);
        assert!(report.generated_features_per_cell > 0.0);
        assert!(report.generated_features_per_cell <= report.observed_features_per_room);
        assert!(report.video_swap_changed_quads > 0);
        assert!(report.long_sequence_longest_theme_run <= 8);
        assert!(report.long_sequence_theme_transitions >= 12);
        assert!(report.long_sequence_distinct_modules >= seed.rooms.len());
    }

    #[test]
    fn seed_p_set_roles_ignore_palette_hue_permutations() {
        let mut seed = masonry_test_seed();
        let floor_mat = seed
            .push_material(SeedMaterial {
                albedo: [0.20, 0.32, 0.86],
                roughness: 0.75,
                form: 0,
                weight: 0.8,
            })
            .unwrap();
        for atom in &mut seed.atoms {
            if atom.plane.normal[1].abs() > 0.65 {
                atom.material = floor_mat;
            }
        }
        let accent_mat = seed
            .push_material(SeedMaterial {
                albedo: [0.91, 0.12, 0.18],
                roughness: 0.45,
                form: 0,
                weight: 0.05,
            })
            .unwrap();
        let mut accent_atom = seed.atoms[0].clone();
        accent_atom.material = accent_mat;
        accent_atom.heat = SeedHeat::new(0.2, 0.95, 0.05, 0.2).unwrap();
        seed.push_atom(accent_atom).unwrap();

        let options = default_options();
        let origin = [-1.0, -1.0, -1.0];
        let high = [7.0, 7.0, 7.0];
        let a = derive_seed_frame(&seed, options, origin, high);
        assert_ne!(a.mat_wall_dark, a.mat_floor);
        assert_eq!(a.mat_floor, a.mat_ceil);
        assert_eq!(a.mat_accent, accent_mat);
        // Permute material albedos while keeping every p-set atom unchanged:
        // spatial role selection must be hue-blind.
        let mut permuted = seed.clone();
        let albedos: Vec<_> = permuted.materials.iter().map(|m| m.albedo).rev().collect();
        for (material, albedo) in permuted.materials.iter_mut().zip(albedos) {
            material.albedo = albedo;
        }
        let b = derive_seed_frame(&permuted, options, origin, high);
        assert_eq!(a.mat_wall_dark, b.mat_wall_dark);
        assert_eq!(a.mat_floor, b.mat_floor);
        assert_eq!(a.mat_ceil, b.mat_ceil);
        assert_eq!(a.mat_accent, b.mat_accent);
        assert_eq!(a.mat_facade, b.mat_facade);
        assert_eq!(a.mat_stone, b.mat_stone);
        assert_eq!(a.mat_beam, b.mat_beam);
    }

    #[test]
    fn seed_aperture_heat_switches_closure_phase_and_motor_control_changes_plan() {
        let seed = masonry_test_seed();
        let options = default_options();
        let origin = [-1.0, -1.0, -1.0];
        let high = [7.0, 7.0, 7.0];
        let closed = derive_seed_frame(&seed, options, origin, high);
        assert!(closed.enclosed, "low aperture-heat p-set selects enclosed rooms");
        let mut open_seed = seed.clone();
        for atom in &mut open_seed.atoms {
            atom.heat = SeedHeat::new(0.2, 0.4, 0.9, 0.2).unwrap();
        }
        let open = derive_seed_frame(&open_seed, options, origin, high);
        assert!(!open.enclosed, "high aperture-heat p-set selects open bays");
        let closed_plan = architecture_plan(&seed, options, origin, high, 1);
        let open_plan = architecture_plan(&open_seed, options, origin, high, 1);
        assert_ne!(closed_plan.metrics.masonry, open_plan.metrics.masonry);
        assert!(!closed_plan.quads.is_empty() && !open_plan.quads.is_empty());

        // Motor-blind control: changing the seed's motor lattice must change the
        // continuation plan, not leave it invariant.
        let mut motored = seed.clone();
        motored
            .push_motor(SeedMotor::new([0.0, 0.0, 6.0], [0.0, 0.0, 0.0, 1.0], 100.0, 2).unwrap())
            .unwrap();
        let motored_frame = derive_seed_frame(&motored, options, origin, high);
        let motored_plan = architecture_plan(&motored, options, origin, high, 1);
        assert_ne!(
            closed.pitch, motored_frame.pitch,
            "motor lattice must change continuation pitch"
        );
        let differs = closed_plan.quads.len() != motored_plan.quads.len()
            || closed_plan
                .quads
                .iter()
                .zip(motored_plan.quads.iter())
                .any(|(a, b)| a.corners != b.corners);
        assert!(
            differs,
            "motor-blind control must alter the emitted plan"
        );
    }

    #[test]
    fn production_motor_coherence_and_flat_heat_weight_the_frame() {
        let mut seed = masonry_test_seed();
        seed.motors.clear();
        for (translation, weight) in [
            ([2.0, 0.0, 0.0], 6.0),
            ([-2.0, 0.0, 0.0], 6.0),
            ([4.0, 0.0, 0.0], 8.0),
            ([-4.0, 0.0, 0.0], 8.0),
        ] {
            seed.push_motor(
                SeedMotor::new(translation, [0.0, 0.0, 0.0, 1.0], weight, 2).unwrap(),
            )
            .unwrap();
        }
        let mut options = default_options();
        options.observed_projection = true;
        let origin = [-1.0, -1.0, -1.0];
        let high = [7.0, 7.0, 7.0];
        let coherent = derive_seed_frame(&seed, options, origin, high);
        assert!(
            (coherent.pitch - 8.0).abs() < 1.0e-4,
            "coherent motor groups keep the median pitch: {}",
            coherent.pitch
        );
        let coherent_plan = architecture_plan(&seed, options, origin, high, 1);

        // Shuffle-like control: keep each scale's length histogram but move
        // translations across weight groups so the closures no longer cancel.
        let mut scrambled = seed.clone();
        scrambled.motors[1].translation = [-4.0, 0.0, 0.0];
        scrambled.motors[3].translation = [-2.0, 0.0, 0.0];
        let scrambled_frame = derive_seed_frame(&scrambled, options, origin, high);
        assert!(
            scrambled_frame.pitch < coherent.pitch - 0.05,
            "incoherent motor weights must reduce the closure pitch: {} vs {}",
            scrambled_frame.pitch,
            coherent.pitch
        );
        let scrambled_plan = architecture_plan(&scrambled, options, origin, high, 1);
        assert_ne!(
            coherent_plan.metrics.pitch, scrambled_plan.metrics.pitch,
            "motor relation must reach the production closure metrics"
        );

        // Flat heat control: zeroed heat distinctions remove measured form
        // evidence; the inferred bay period falls to the minimum clamp.
        let mut flat = seed.clone();
        for atom in &mut flat.atoms {
            atom.heat = SeedHeat::new(0.0, 0.0, 0.0, 0.0).unwrap();
            atom.plane.transmission = 0.0;
        }
        let flat_frame = derive_seed_frame(&flat, options, origin, high);
        assert_eq!(flat_frame.pitch, 3.0);
        let flat_plan = architecture_plan(&flat, options, origin, high, 1);
        assert_eq!(flat_plan.metrics.pitch, 3.0);
        assert_ne!(
            coherent_plan.metrics.pitch, flat_plan.metrics.pitch,
            "flat heat must reach the production closure pitch"
        );
    }

    #[test]
    fn holon_support_projection_contains_closed_boundary_quads() {
        let seed = masonry_test_seed();
        let mut options = default_options();
        options.dims = [32, 32, 32];
        options.cell = 0.25;
        options.max_breadth = 6;
        options.max_regions = 28_000;
        options.origin = Some([-1.0, -1.0, -1.0]);
        options.floor = Some(0.7);
        let brick = unfold_brick(&seed, BrickKey::new(0, 0, 0), options).expect("unfold");
        let pack = brick.complex.pack();
        let dims = [32, 24, 32];
        let room_min = [-1.0, -1.0, -1.0];
        let room_max = [7.0, 7.0, 7.0];
        let cells = dims[0] * dims[1] * dims[2];
        let mut support = vec![1u8; cells];
        let mut aperture = vec![1.0f32; cells];
        let touched = pack
            .project_support(dims, room_min, room_max, &mut support, &mut aperture)
            .expect("project support");
        assert!(touched > 0, "projected Holon support must carry geometry");
        let solid = support.iter().filter(|value| **value == 0).count();
        assert!(
            solid > dims[0] * dims[2],
            "closed masonry must mark at least a floor layer solid, got {solid}"
        );
        // Every exact boundary quad center inside the grid must land on/lock a
        // support cell: the visible carrier is contained by the cascade support.
        let origin = [-1.0, -1.0, -1.0];
        let high = [
            origin[0] + options.dims[0] as f32 * options.cell,
            origin[1] + options.dims[1] as f32 * options.cell,
            origin[2] + options.dims[2] as f32 * options.cell,
        ];
        let plan = architecture_plan(&seed, options, origin, high, 1);
        let mut checked = 0usize;
        for quad in &plan.quads {
            let c = quad.corners;
            let p = [
                (c[0][0] + c[1][0] + c[2][0] + c[3][0]) * 0.25,
                (c[0][1] + c[1][1] + c[2][1] + c[3][1]) * 0.25,
                (c[0][2] + c[1][2] + c[2][2] + c[3][2]) * 0.25,
            ];
            if p.iter().any(|v| *v < 0.3 || *v > 6.7) {
                continue;
            }
            checked += 1;
            let ix = (((p[0] - room_min[0]) / (room_max[0] - room_min[0]) * dims[0] as f32).floor() as usize)
                .min(dims[0] - 1);
            let iy = (((p[1] - room_min[1]) / (room_max[1] - room_min[1]) * dims[1] as f32).floor() as usize)
                .min(dims[1] - 1);
            let iz = (((p[2] - room_min[2]) / (room_max[2] - room_min[2]) * dims[2] as f32).floor() as usize)
                .min(dims[2] - 1);
            let index = (iz * dims[1] + iy) * dims[0] + ix;
            assert_eq!(support[index], 0, "quad center {p:?} is not in projected support");
        }
        assert!(checked > 10, "expected interior boundary quads, got {checked}");
    }

    #[test]
    fn planar_continuation_stamps_watertight_walls_floor_and_walkable_aperture() {
        let seed = test_seed();
        let mut options = default_options();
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
    #[test]
    fn architecture_primitives_carry_explicit_inferred_provenance() {
        let seed = masonry_test_seed();
        let mut options = default_options();
        options.dims = [32, 32, 32];
        options.cell = 0.25;
        options.origin = Some([-1.0, -1.0, -1.0]);
        options.max_regions = 28_000;
        options.max_breadth = 6;
        let plan = architecture_plan(&seed, options, [-1.0; 3], [7.0; 3], 1);
        assert!(!plan.quads.is_empty());
        assert!(plan.quads.iter().all(|quad| {
            quad.provenance.origin == Origin::Inferred
                && quad.provenance.producer == ProducerRelation::TemplateGrammar
                && quad.provenance.validate().is_ok()
        }));
        let triangles = triangulate_quads(&plan.quads);
        assert!(!triangles.is_empty());
        assert!(triangles.iter().all(|triangle| {
            triangle.provenance.origin == Origin::Inferred
                && triangle.provenance.producer == ProducerRelation::TemplateGrammar
                && triangle.provenance.validate().is_ok()
        }));
    }
    fn observed_projection_seed() -> (ImplicateSeed, u16) {
        let bounds = SeedBounds::new([-2.0; 3], [2.0; 3]).unwrap();
        let mut seed = ImplicateSeed::new(0.25, bounds, 1, [7u8; 32]).unwrap();
        let material = seed
            .push_material(SeedMaterial {
                albedo: [0.6, 0.55, 0.5],
                roughness: 0.7,
                form: 1,
                weight: 1.0,
            })
            .unwrap();
        for (x, y) in [(0.0, 0.0), (0.5, 0.0), (0.0, 0.5), (0.5, 0.5)] {
            seed.push_atom(SeedAtom {
                position: [x, y, 1.0],
                plane: SeedPlane::new([0.0, 0.0, 1.0], -1.0, 1.0, 0.0).unwrap(),
                distinction: [0.8, 0.4, 0.2, 0.8],
                heat: SeedHeat::new(0.7, 0.5, 0.2, 0.4).unwrap(),
                scale: 0,
                material,
                provenance: Origin::Observed,
                observations: 3,
                residual: 0.01,
            })
            .unwrap();
        }
        seed.push_atom(SeedAtom {
            position: [1.0, 1.0, 2.0],
            plane: SeedPlane::new([0.0, 1.0, 0.0], -2.0, 1.0, 0.0).unwrap(),
            distinction: [0.5, 0.5, 0.0, 0.8],
            heat: SeedHeat::new(0.5, 0.5, 0.2, 0.4).unwrap(),
            scale: 0,
            material,
            provenance: Origin::Inferred,
            observations: 0,
            residual: 0.0,
        })
        .unwrap();
        (seed, material)
    }

    #[test]
    fn observed_projection_gate_passes_and_rejects_tampered_provenance() {
        let (seed, _) = observed_projection_seed();
        let quads = observed_contact_projection_plan(&seed).unwrap();
        let parity = observed_projection_gate(&seed, &quads).unwrap();
        assert_eq!(parity.observed_atoms, 4);
        assert_eq!(parity.covered_atoms, 4);
        assert_eq!(parity.projected_quads, 1);
        assert!(parity.plane_rms < 1.0e-4, "rms={}", parity.plane_rms);
        assert_eq!(parity.material_mismatch, 0);
        assert_eq!(parity.form_mismatch, 0);
        assert_eq!(parity.provenance_mismatch, 0);
        assert_eq!(parity.inferred_leak, 0);

        let mut tampered = quads.clone();
        tampered[0].provenance = ProvenanceRecord::template_grammar(0);
        assert!(observed_projection_gate(&seed, &tampered).is_err());
        let mut bad_form = quads.clone();
        bad_form[0].form = 9;
        assert!(observed_projection_gate(&seed, &bad_form).is_err());

        // Projection subspace parity: planar normal z accepts the z-facing
        // observed contact; a rotated plane normal and a refused subspace fail.
        let planar = ProjectionSubspace {
            kind: ProjectionSubspaceKind::Planar,
            confidence: 0.9,
            plane_normal: [0.0, 0.0, 1.0],
            extrusion_axis: [0.0, 0.0, 1.0],
            plane_rank: 1,
            geometry_rank: 2,
            motion_rank: 0,
        };
        let parity = observed_projection_gate_with_subspace(&seed, &quads, Some(&planar)).unwrap();
        assert_eq!(parity.subspace_mismatch, 0);
        let wrong_plane = ProjectionSubspace {
            plane_normal: [1.0, 0.0, 0.0],
            extrusion_axis: [1.0, 0.0, 0.0],
            ..planar
        };
        assert!(
            observed_projection_gate_with_subspace(&seed, &quads, Some(&wrong_plane)).is_err()
        );
        let extrusion = ProjectionSubspace {
            kind: ProjectionSubspaceKind::OrthogonalExtrusion,
            plane_normal: [0.0, 0.0, 1.0],
            extrusion_axis: [1.0, 0.0, 0.0],
            motion_rank: 1,
            ..planar
        };
        let parity =
            observed_projection_gate_with_subspace(&seed, &quads, Some(&extrusion)).unwrap();
        assert_eq!(parity.subspace_mismatch, 0);
        let full = ProjectionSubspace {
            kind: ProjectionSubspaceKind::Full3D,
            plane_rank: 3,
            geometry_rank: 3,
            motion_rank: 2,
            ..planar
        };
        let parity = observed_projection_gate_with_subspace(&seed, &quads, Some(&full)).unwrap();
        assert_eq!(parity.subspace_mismatch, 0);
        let refused = ProjectionSubspace {
            kind: ProjectionSubspaceKind::Refused,
            confidence: 0.0,
            ..planar
        };
        assert!(
            observed_projection_gate_with_subspace(&seed, &quads, Some(&refused)).is_err()
        );
    }

    #[test]
    fn conformance_observed_projection_cuts_apertures_and_tracks_planes() {
        let (seed, _) = observed_projection_seed();
        let base = observed_contact_projection_plan(&seed).unwrap();
        assert_eq!(base.len(), 1);
        let parity = observed_projection_gate(&seed, &base).unwrap();
        assert_eq!((parity.observed_atoms, parity.covered_atoms), (4, 4));

        // Moving the seed planes moves the projected quad corners.
        let mut moved = seed.clone();
        for atom in &mut moved.atoms {
            if atom.provenance == Origin::Observed {
                atom.position[2] = 1.25;
                atom.plane.offset = -1.25;
            }
        }
        let moved_quads = observed_contact_projection_plan(&moved).unwrap();
        assert_ne!(base, moved_quads, "seed plane change must change observed quads");
        observed_projection_gate(&moved, &moved_quads).unwrap();

        // Cutting a row of atoms as free-space/opening p-sets shrinks the
        // observed surface; the projection is recomputed and parity certifies
        // the remaining observed atoms only.
        let mut cut_aperture = seed.clone();
        cut_aperture.atoms[0].plane.aperture = 0.0;
        cut_aperture.atoms[1].plane.aperture = 0.0;
        let cut = observed_contact_projection_plan(&cut_aperture).unwrap();
        assert_ne!(base, cut, "low plane aperture cuts the observed patch");
        let parity = observed_projection_gate(&cut_aperture, &cut).unwrap();
        assert_eq!((parity.observed_atoms, parity.covered_atoms), (2, 2));

        // High aperture heat + transmission is an opening p-set.
        let mut cut_heat = seed.clone();
        for index in [2usize, 3usize] {
            cut_heat.atoms[index].heat = SeedHeat::new(0.7, 0.5, 0.95, 0.4).unwrap();
            cut_heat.atoms[index].plane.transmission = 1.0;
        }
        let cut = observed_contact_projection_plan(&cut_heat).unwrap();
        assert_ne!(base, cut, "high aperture-heat atoms are cut from walls");
        let parity = observed_projection_gate(&cut_heat, &cut).unwrap();
        assert_eq!((parity.observed_atoms, parity.covered_atoms), (2, 2));
    }

    #[test]
    fn conformance_inferred_closure_only_underdetermined_and_seed_swapped() {
        let seed = feature_closure_seed();
        let observed = observed_contact_projection_plan(&seed).unwrap();
        assert!(!observed.is_empty());
        // Observed geometry is a pure function of observed seed p-sets: a
        // different source digest / inferred-room set cannot alter it.
        let mut different_seed = seed.clone();
        different_seed.source_digest[0] ^= 0x5a;
        different_seed.rooms[0].weight = 0.2;
        different_seed.rooms[0].opening_share = 0.45;
        let observed_other = observed_contact_projection_plan(&different_seed).unwrap();
        assert_eq!(observed, observed_other, "observed geometry is seed-invariant");

        let options = UnfoldOptions {
            observed_projection: false,
            ..default_options()
        };
        let origin = [-1.0, -1.0, -1.0];
        let high = [8.0, 4.0, 8.0];
        let frame = derive_seed_frame(&seed, options, origin, high);
        let inferred_a = inferred_surface_closure(&seed, options, &frame);
        let inferred_b = inferred_surface_closure(&seed, options, &frame);
        assert_eq!(inferred_a, inferred_b, "unobserved closure is deterministic");
        assert!(!inferred_a.is_empty());
        assert!(inferred_a.iter().all(|quad| {
            quad.provenance.origin == Origin::Inferred
                && quad.provenance.producer == ProducerRelation::InferredClosure
                && quad.provenance.validate().is_ok()
        }));
        let swapped = inferred_surface_closure(&different_seed, options, &frame);
        assert_ne!(inferred_a, swapped, "video/seed swap changes inferred world");

        // Production-plan primitive provenance is explicit on every quad and
        // triangle (no missing or grammar provenance).
        let plan = architecture_plan(&seed, UnfoldOptions::default(), origin, high, 1);
        assert!(plan.quads.iter().all(|q| q.provenance.validate().is_ok()));
        assert!(plan.quads.iter().all(|q| {
            q.provenance.producer != ProducerRelation::TemplateGrammar
        }));
        let triangles = triangulate_quads(&plan.quads);
        assert!(triangles.iter().all(|t| t.provenance.validate().is_ok()));
    }

    #[test]
    fn observed_seed_subspace_projection_parity_matches_holon_complex() {
        let (seed, _) = observed_projection_seed();
        let planar = ProjectionSubspace {
            kind: ProjectionSubspaceKind::Planar,
            confidence: 0.9,
            plane_normal: [0.0, 0.0, 1.0],
            extrusion_axis: [0.0, 0.0, 1.0],
            plane_rank: 1,
            geometry_rank: 3,
            motion_rank: 0,
        };
        let options = UnfoldOptions {
            capture_subspace: Some(planar),
            dims: [16, 16, 16],
            max_regions: 4096,
            max_breadth: 3,
            origin: Some([-2.0, -2.0, -2.0]),
            observed_projection: true,
            ..UnfoldOptions::default()
        };
        let (checked, mismatches) = plan_vs_complex_mismatches(&seed, options);
        assert!(checked > 0, "observed projection must hit complex cells");
        assert_eq!(mismatches, 0, "subspace-gated plan must match the Holon complex");
    }

    #[test]
    fn observed_contact_projection_emits_observed_seed_contact_quads() {
        let bounds = SeedBounds::new([-2.0; 3], [2.0; 3]).unwrap();
        let mut seed = ImplicateSeed::new(0.25, bounds, 1, [7u8; 32]).unwrap();
        let material = seed
            .push_material(SeedMaterial {
                albedo: [0.6, 0.55, 0.5],
                roughness: 0.7,
                form: 1,
                weight: 1.0,
            })
            .unwrap();
        for (x, y) in [(0.0, 0.0), (0.5, 0.0), (0.0, 0.5), (0.5, 0.5)] {
            seed.push_atom(SeedAtom {
                position: [x, y, 1.0],
                plane: SeedPlane::new([0.0, 0.0, 1.0], -1.0, 1.0, 0.0).unwrap(),
                distinction: [0.8, 0.4, 0.2, 0.8],
                heat: SeedHeat::new(0.7, 0.5, 0.2, 0.4).unwrap(),
                scale: 0,
                material,
                provenance: Origin::Observed,
                observations: 3,
                residual: 0.01,
            })
            .unwrap();
        }
        // Inferred atom must not enter the observed-contact projection.
        seed.push_atom(SeedAtom {
            position: [1.0, 1.0, 2.0],
            plane: SeedPlane::new([0.0, 1.0, 0.0], -2.0, 1.0, 0.0).unwrap(),
            distinction: [0.5, 0.5, 0.0, 0.8],
            heat: SeedHeat::new(0.5, 0.5, 0.2, 0.4).unwrap(),
            scale: 0,
            material,
            provenance: Origin::Inferred,
            observations: 0,
            residual: 0.0,
        })
        .unwrap();
        let quads = observed_contact_projection_plan(&seed).unwrap();
        assert_eq!(quads.len(), 1);
        let quad = quads[0];
        assert_eq!(quad.provenance.origin, Origin::Observed);
        assert_eq!(quad.provenance.producer, ProducerRelation::SeedContact);
        assert!(quad.provenance.validate().is_ok());
        assert_eq!(quad.material, material);
        assert_eq!(quad.role, 10);
        assert_eq!(quad.form, ARCH_FORM_WALL_TIMBER);
        for corner in quad.corners {
            assert!((corner[2] - 1.0).abs() < 1.0e-4, "corner off observed plane: {corner:?}");
        }
    }
    #[test]
    fn observed_projection_ab_path_culls_unowned_observed_quads() {
        let (seed, _) = observed_projection_seed();
        let mut options = default_options();
        options.dims = [16, 16, 16];
        options.cell = 0.25;
        options.max_regions = 4096;
        options.max_breadth = 3;
        options.origin = Some([-2.0, -2.0, -2.0]);
        options.observed_projection = true;
        let origin = options.origin.unwrap();
        let high = [origin[0] + 4.0, origin[1] + 4.0, origin[2] + 4.0];
        let plan = architecture_plan(&seed, options, origin, high, 1);
        let expected = observed_contact_projection_plan(&seed).unwrap();
        assert_eq!(expected.len(), 1);
        assert_eq!(expected[0].provenance.origin, Origin::Observed);
        assert_eq!(expected[0].provenance.producer, ProducerRelation::SeedContact);
        assert_eq!(plan.diagnostics.projection_path.as_deref(), Some("observed_contact"));
        assert_eq!(plan.diagnostics.observed_nodes, 0);
        let observed: Vec<ArchQuad> = plan
            .quads
            .iter()
            .copied()
            .filter(|quad| quad.provenance.origin == Origin::Observed)
            .collect();
        assert!(
            observed.is_empty(),
            "zero-owned nodes must fall back to inferred closure without observed shards"
        );
        assert!(plan.quads.iter().all(|quad| {
            quad.provenance.validate().is_ok()
                && quad.provenance.origin == Origin::Inferred
                && quad.provenance.producer == ProducerRelation::InferredClosure
        }));
        let brick = unfold_brick(&seed, BrickKey::new(0, 0, 0), options).unwrap();
        assert!(brick.complex.len() > 0, "closure quads must stamp Holon support");
        let (checked, mismatches) = plan_vs_complex_mismatches(&seed, options);
        assert!(checked > 0, "inferred fallback projection must hit complex cells");
        assert_eq!(mismatches, 0, "closure projection must agree with complex planes");
    }
    fn feature_closure_seed() -> ImplicateSeed {
        let (mut seed, material) = observed_projection_seed();
        seed.rooms.push(SeedRoom {
            wall: material,
            accent: material,
            floor: material,
            ceiling: material,
            weight: 1.0,
            width_scale: 1.0,
            depth_scale: 1.0,
            height_scale: 1.0,
            opening_share: 0.1,
            neighbors: [u16::MAX; 4],
        });
        seed.features.push(SeedFeature {
            room: 0,
            support: 2,
            material,
            anchor: [0.05, 0.5],
            half_extent: [0.08, 0.06],
            emission: 0.8,
            weight: 1.0,
            provenance: ProvenanceRecord::inferred_closure(0),
        });
        seed.features.push(SeedFeature {
            room: 0,
            support: 1,
            material,
            anchor: [-0.2, 0.55],
            half_extent: [0.05, 0.12],
            emission: 0.0,
            weight: 1.0,
            provenance: ProvenanceRecord::inferred_closure(0),
        });
        seed
    }

    #[test]
    fn room_feature_decals_separate_longitudinally_and_use_panel_descriptor() {
        let mut seed = feature_closure_seed();
        let base_room = seed.rooms[0].clone();
        for _ in 1..4 {
            seed.rooms.push(base_room.clone());
        }
        // Four rooms with overlapping wall-decal anchors must project to
        // distinct longitudinal slots and use the decal panel descriptor.
        seed.features.clear();
        for room in 0..4u16 {
            seed.features.push(SeedFeature {
                room,
                support: 1,
                material: 0,
                anchor: [0.08, 0.5],
                half_extent: [0.05, 0.08],
                emission: 0.0,
                weight: 1.0,
                provenance: ProvenanceRecord::inferred_closure(0),
            });
        }
        let options = default_options();
        let origin = [-2.0, -2.0, -2.0];
        let high = [2.0, 5.0, 3.0];
        let frame = derive_seed_frame(&seed, options, origin, high);
        let quads = observed_feature_projection_plan_in_frame(&seed, Some(&frame)).unwrap();
        assert_eq!(quads.len(), 4);
        assert!(quads.iter().all(|quad| quad.form == ARCH_FORM_DECAL));
        let v_of = |center: [f32; 3]| -> f32 {
            center[0] * frame.axis_v[0] + center[2] * frame.axis_v[2]
        };
        let mut v_slots: Vec<f32> = quads
            .iter()
            .map(|quad| {
                let c = quad.corners;
                v_of([
                    (c[0][0] + c[1][0] + c[2][0] + c[3][0]) * 0.25,
                    0.0,
                    (c[0][2] + c[1][2] + c[2][2] + c[3][2]) * 0.25,
                ])
            })
            .collect();
        v_slots.sort_by(f32::total_cmp);
        for pair in v_slots.windows(2) {
            assert!(
                pair[1] - pair[0] > 0.2 * frame.pitch,
                "room decals overlap: {v_slots:?}"
            );
        }
    }

    #[test]
    fn observed_feature_lamp_closure_projects_every_record_with_parity() {
        let seed = feature_closure_seed();
        let quads = observed_feature_projection_plan(&seed).unwrap();
        assert_eq!(quads.len(), seed.features.len());
        let parity = observed_feature_projection_gate(&seed, &quads).unwrap();
        assert_eq!(parity.features, 2);
        assert_eq!(parity.projected_quads, 2);
        assert_eq!(parity.material_mismatch, 0);
        assert_eq!(parity.form_mismatch, 0);
        assert_eq!(parity.provenance_mismatch, 0);
        assert_eq!(parity.emission_mismatch, 0);
        assert_eq!(parity.lamp_mismatch, 0);
        let lamp = quads.iter().find(|quad| quad.role == 8).expect("lamp closure");
        assert!(
            (lamp.emission
                - 0.8f32.min(OBSERVED_LUMINAIRE_EMISSION_CUE_MAX)
                    * OBSERVED_LUMINAIRE_EMISSION_GAIN)
                .abs()
                < 1.0e-6
        );
        assert_eq!(lamp.material, seed.features[0].material);
        assert_eq!(lamp.provenance, seed.features[0].provenance);
        assert_eq!(lamp.provenance.validate().unwrap(), ());

        let mut tampered = quads.clone();
        tampered[0].emission = 0.0;
        assert!(observed_feature_projection_gate(&seed, &tampered).is_err());
        let mut wrong_provenance = quads.clone();
        wrong_provenance[0].provenance =
            ProvenanceRecord::new(Origin::Observed, ProducerRelation::SeedContact, 1);
        assert!(observed_feature_projection_gate(&seed, &wrong_provenance).is_err());
    }

    #[test]
    fn observed_object_carrier_is_support_attached_volume_with_provenance_and_no_actor_leak() {
        use crate::implicate::{BiomeObject, BiomeRegion, SeedBiome};
        use crate::observed_world::{ObjectAttachment, TemporalMode};
        use crate::provenance::{Origin, ProducerRelation, ProvenanceRecord};

        let mut seed = feature_closure_seed();
        let material = seed.features[1].material;
        let observed = ProvenanceRecord::new(Origin::Observed, ProducerRelation::ObservedEvidence, 0);
        seed.features[1].provenance = observed;
        let object = BiomeObject {
            region: 0,
            support: 1,
            material,
            anchor: seed.features[1].anchor,
            half_extent: seed.features[1].half_extent,
            emission: 0.0,
            weight: 1.0,
            support_count: 8,
            confidence: 0.9,
            anchor_world: None,
            orientation: Some([1.0, 0.0, 0.0]),
            extent_world: Some([0.10, 0.55, 0.12]),
            depth: Some(2.0),
            relief: Some(0.6),
            attachment: ObjectAttachment::Surface,
            temporal: TemporalMode::Static,
            lifetime_s: Some([0.0, 4.0]),
            cadence_hz: None,
            observer_attached: false,
            provenance: observed,
            silhouette: None,
        };
        let region = BiomeRegion {
            id: 0,
            materials: [material; 4],
            plane_family: [0.0, 0.0, 1.0],
            extent: [1.0, 1.0, 1.0],
            contact: [u16::MAX; 4],
            form: 0,
            aperture: 0.1,
            light: [0.0, 1.0],
            weight: 1.0,
            provenance: Origin::Observed,
            detail: None,
        };
        let mut observer = object;
        observer.anchor = seed.features[0].anchor;
        observer.support = seed.features[0].support;
        observer.attachment = ObjectAttachment::CameraHeld;
        observer.temporal = TemporalMode::ObserverAttached;
        observer.observer_attached = true;
        let mut free = object;
        free.anchor = seed.features[0].anchor;
        free.support = seed.features[0].support;
        free.attachment = ObjectAttachment::Free;
        free.temporal = TemporalMode::Moving;
        seed.biome = Some(SeedBiome {
            source_digest: [0; 32],
            observer_digest: [0; 32],
            regions: vec![region],
            contacts: Vec::new(),
            motors: Vec::new(),
            objects: vec![object, observer, free],
            world_merge: None,
            frame: None,
        });
        let frame = derive_seed_frame(&seed, default_options(), [-2.0; 3], [2.0, 5.0, 3.0]);
        let quads = observed_feature_projection_plan_in_frame(&seed, Some(&frame)).unwrap();
        let carrier: Vec<&ArchQuad> = quads
            .iter()
            .filter(|quad| quad.material == material && quad.provenance == observed)
            .collect();
        assert_eq!(carrier.len(), 5, "one front + four bevel sides");
        assert!(carrier.iter().all(|quad| {
            quad.provenance.origin == Origin::Observed
                && quad.provenance.validate().is_ok()
                && quad.role == 6
                && quad.normal.iter().all(|v| v.is_finite())
        }));
        // Observer-attached and free actor objects never enter world geometry:
        // the ceiling feature stays a single legacy quad.
        assert_eq!(quads.len(), 6);
        let floor_y = frame.floor_y;
        let ceil_y = frame.ceil_y;
        for quad in &carrier {
            for corner in &quad.corners {
                assert!(corner[0].is_finite() && corner[1].is_finite() && corner[2].is_finite());
                assert!(
                    corner[1] >= floor_y - 1.0e-3 && corner[1] <= ceil_y + 1.0e-3,
                    "object corner outside room envelope: {corner:?}"
                );
            }
        }
        assert_eq!(
            observed_feature_projection_plan_in_frame(&seed, Some(&frame)).unwrap(),
            quads,
            "object carrier must be deterministic"
        );
    }

    #[test]
    fn feature_silhouette_mask_drives_outline_and_bounds_attachment_depth() {
        use crate::implicate::BiomeObject;
        use crate::observed_world::{
            FeatureSilhouette, ObjectAttachment, TemporalMode,
        };
        use crate::provenance::{Origin, ProducerRelation, ProvenanceRecord};

        let seed = feature_closure_seed();
        let feature = seed.features[1];
        let material = seed.materials[feature.material as usize].clone();
        let mask = [
            0b00011000u8,
            0b00111100,
            0b01111110,
            0b11111111,
            0b01111110,
            0b00111100,
            0b00011000,
            0b00000000,
        ];
        let silhouette = FeatureSilhouette {
            mask,
            occupancy: FeatureSilhouette::occupancy_of(&mask),
            aspect: 0.8,
            orientation: 0.0,
            attachment_depth: 0.02,
            bevel: 0.024,
            outline: FeatureSilhouette::outline_of(&mask),
        };
        silhouette.validate().expect("valid silhouette");
        let observed = ProvenanceRecord::new(
            Origin::Observed,
            ProducerRelation::ObservedEvidence,
            0,
        );
        let object = BiomeObject {
            region: 0,
            support: 1,
            material: feature.material,
            anchor: feature.anchor,
            half_extent: feature.half_extent,
            emission: 0.0,
            weight: 1.0,
            support_count: 8,
            confidence: 0.9,
            anchor_world: None,
            orientation: Some([1.0, 0.0, 0.0]),
            extent_world: None,
            depth: Some(2.0),
            relief: Some(0.6),
            attachment: ObjectAttachment::Surface,
            temporal: TemporalMode::Static,
            lifetime_s: Some([0.0, 4.0]),
            cadence_hz: None,
            observer_attached: false,
            silhouette: Some(silhouette),
            provenance: observed,
        };
        let make_quads = |wall_cap: Option<f32>| {
            feature_object_quads(
                &seed,
                &feature,
                Some(&object),
                [0.0, 0.0, 0.0],
                [0.0, 0.0, 1.0],
                [1.0, 0.0, 0.0],
                [0.0, 1.0, 0.0],
                0.20,
                0.20,
                6,
                &material,
                0.0,
                None,
                wall_cap,
            )
        };
        let quads = make_quads(Some(0.06));
        let mut runs: Vec<(u8, u8, u8)> = Vec::new();
        for (row, &bits) in mask.iter().enumerate() {
            let mut col = 0usize;
            while col < 8 {
                if bits & (1u8 << (7 - col)) == 0 {
                    col += 1;
                    continue;
                }
                let start = col;
                while col < 8 && bits & (1u8 << (7 - col)) != 0 {
                    col += 1;
                }
                runs.push((row as u8, start as u8, (col - 1) as u8));
            }
        }
        assert_eq!(runs.len(), 7);
        assert_eq!(quads.len(), runs.len() * 5, "one front + four bevel sides per run");
        assert_eq!(
            runs.iter()
                .map(|(_, start, end)| (*end - *start + 1) as u32)
                .sum::<u32>(),
            FeatureSilhouette::occupied_cells(&mask)
        );
        let front: Vec<&ArchQuad> = quads.iter().step_by(5).collect();
        assert_eq!(front.len(), runs.len());
        for row in 0..FeatureSilhouette::SIDE {
            for col in 0..FeatureSilhouette::SIDE {
                let su = -1.0 + 2.0 * (col as f32 + 0.5) / 8.0;
                let sv = 1.0 - 2.0 * (row as f32 + 0.5) / 8.0;
                let covered = front.iter().any(|quad| {
                    let min_x = quad.corners.iter().map(|p| p[0]).fold(f32::INFINITY, f32::min);
                    let max_x = quad.corners.iter().map(|p| p[0]).fold(f32::NEG_INFINITY, f32::max);
                    let min_y = quad.corners.iter().map(|p| p[1]).fold(f32::INFINITY, f32::min);
                    let max_y = quad.corners.iter().map(|p| p[1]).fold(f32::NEG_INFINITY, f32::max);
                    su * 0.20 >= min_x - 1.0e-5
                        && su * 0.20 <= max_x + 1.0e-5
                        && sv * 0.20 >= min_y - 1.0e-5
                        && sv * 0.20 <= max_y + 1.0e-5
                });
                assert_eq!(
                    covered,
                    silhouette.cell_occupied(row, col),
                    "front occupancy mismatch at row {row} col {col}"
                );
            }
        }
        let max_z = quads
            .iter()
            .flat_map(|quad| quad.corners.iter().map(|p| p[2]))
            .fold(f32::NEG_INFINITY, f32::max);
        let min_z = quads
            .iter()
            .flat_map(|quad| quad.corners.iter().map(|p| p[2]))
            .fold(f32::INFINITY, f32::min);
        assert!(max_z <= 0.02 + 1.0e-5, "protrusion {max_z} exceeds declared depth");
        assert!(min_z >= -1.0e-5, "positive silhouette must stay seated on support");
        // A tighter wall cap bounds the absolute protrusion too.
        let capped = make_quads(Some(0.01));
        let capped_max = capped
            .iter()
            .flat_map(|quad| quad.corners.iter().map(|p| p[2]))
            .fold(f32::NEG_INFINITY, f32::max);
        assert!(capped_max <= 0.01 + 1.0e-5, "wall cap protrusion {capped_max}");
        // A recessed silhouette sits behind the support plane and stays inside
        // its declared+bevel depth envelope.
        let mut recessed = object;
        let mut recessed_silhouette = silhouette;
        recessed_silhouette.attachment_depth = -0.018;
        recessed.silhouette = Some(recessed_silhouette);
        let deep = feature_object_quads(
            &seed,
            &feature,
            Some(&recessed),
            [0.0, 0.0, 0.0],
            [0.0, 0.0, 1.0],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            0.20,
            0.20,
            6,
            &material,
            0.0,
            None,
            Some(0.06),
        );
        let deep_max = deep
            .iter()
            .step_by(5)
            .flat_map(|quad| quad.corners.iter().map(|p| p[2]))
            .fold(f32::NEG_INFINITY, f32::max);
        let deep_min = deep
            .iter()
            .flat_map(|quad| quad.corners.iter().map(|p| p[2]))
            .fold(f32::INFINITY, f32::min);
        assert!(deep_max <= -0.018 + 1.0e-5);
        assert!(deep_min >= -0.024 - 1.0e-5);
    }

    #[test]
    fn observed_object_carriers_attach_to_every_support_with_emission_and_no_actor_leak() {
        use crate::implicate::{BiomeObject, BiomeRegion, SeedBiome};
        use crate::observed_world::{ObjectAttachment, TemporalMode};
        use crate::provenance::{Origin, ProducerRelation, ProvenanceRecord};

        let mut seed = feature_closure_seed();
        let base = seed.materials[0];
        let floor_material = 0u16;
        let wall_material = seed
            .push_material(SeedMaterial {
                albedo: [0.55, 0.38, 0.26],
                ..base
            })
            .unwrap();
        let ceiling_material = seed
            .push_material(SeedMaterial {
                albedo: [0.72, 0.68, 0.55],
                ..base
            })
            .unwrap();
        seed.features.clear();
        let observed =
            ProvenanceRecord::new(Origin::Observed, ProducerRelation::ObservedEvidence, 0);
        for (support, material, anchor, emission) in [
            (0u16, floor_material, [0.05f32, 0.35f32], 0.0f32),
            (1, wall_material, [-0.22, 0.55], 0.0),
            (2, ceiling_material, [0.10, 0.50], 0.80),
        ] {
            seed.features.push(SeedFeature {
                room: 0,
                support,
                material,
                anchor,
                half_extent: [0.06, 0.08],
                emission,
                weight: 0.5,
                provenance: observed,
            });
        }
        let object = |support: u16,
                      material: u16,
                      anchor: [f32; 2],
                      emission: f32,
                      extent_world: [f32; 3],
                      attachment: ObjectAttachment,
                      temporal: TemporalMode,
                      observer_attached: bool,
                      weight: f32,
                      provenance: ProvenanceRecord| BiomeObject {
            region: 0,
            support,
            material,
            anchor,
            half_extent: [0.06, 0.08],
            emission,
            weight,
            support_count: 8,
            confidence: 0.9,
            anchor_world: None,
            orientation: None,
            extent_world: Some(extent_world),
            depth: Some(1.0),
            relief: Some(0.4),
            attachment,
            temporal,
            lifetime_s: Some([0.0, 4.0]),
            cadence_hz: None,
            observer_attached,
            provenance,
            silhouette: None,
        };
        let surface = |support, material, anchor, emission, extent_world| {
            object(
                support,
                material,
                anchor,
                emission,
                extent_world,
                ObjectAttachment::Surface,
                TemporalMode::Static,
                false,
                1.0,
                observed,
            )
        };
        // Competing actor/observer objects carry huge extents and higher weight:
        // only surface objects may own observed world geometry.
        let wall_free = object(
            1,
            wall_material,
            [-0.22, 0.55],
            0.0,
            [0.90, 0.90, 0.90],
            ObjectAttachment::Free,
            TemporalMode::Moving,
            false,
            100.0,
            observed,
        );
        let ceiling_observer = object(
            2,
            ceiling_material,
            [0.10, 0.50],
            0.80,
            [0.90, 0.90, 0.90],
            ObjectAttachment::CameraHeld,
            TemporalMode::ObserverAttached,
            true,
            100.0,
            observed,
        );
        let region = BiomeRegion {
            id: 0,
            materials: [floor_material; 4],
            plane_family: [0.0, 0.0, 1.0],
            extent: [1.0, 1.0, 1.0],
            contact: [u16::MAX; 4],
            form: base.form,
            aperture: 0.1,
            light: [0.0, 1.0],
            weight: 1.0,
            provenance: Origin::Observed,
            detail: None,
        };
        seed.biome = Some(SeedBiome {
            source_digest: [0; 32],
            observer_digest: [0; 32],
            regions: vec![region],
            contacts: Vec::new(),
            motors: Vec::new(),
            objects: vec![
                surface(0, floor_material, [0.05, 0.35], 0.0, [0.05, 0.04, 0.05]),
                surface(1, wall_material, [-0.22, 0.55], 0.0, [0.07, 0.28, 0.07]),
                surface(2, ceiling_material, [0.10, 0.50], 0.80, [0.05, 0.04, 0.05]),
                wall_free,
                ceiling_observer,
            ],
            world_merge: None,
            frame: None,
        });
        let frame = derive_seed_frame(&seed, default_options(), [-2.0; 3], [2.0, 5.0, 3.0]);
        let quads = observed_feature_projection_plan_in_frame(&seed, Some(&frame)).unwrap();
        assert_eq!(quads.len(), 15, "three support-attached object carriers");
        let parity = observed_feature_projection_gate_in_frame(&seed, &quads, frame.has_ceiling)
            .unwrap();
        assert_eq!((parity.features, parity.projected_quads), (3, 15));
        assert_eq!(
            (
                parity.material_mismatch,
                parity.form_mismatch,
                parity.provenance_mismatch,
                parity.emission_mismatch,
                parity.lamp_mismatch
            ),
            (0, 0, 0, 0, 0)
        );
        let axis_u = frame.axis_u;
        let axis_v = frame.axis_v;
        let local = |p: [f32; 3]| -> [f32; 3] {
            [
                p[0] * axis_u[0] + p[2] * axis_u[2],
                p[0] * axis_v[0] + p[2] * axis_v[2],
                p[1],
            ]
        };
        let u_min = frame.u_center - frame.half_w;
        let u_max = frame.u_center + frame.half_w;
        for (material, role, emission, support) in [
            (floor_material, 6u32, 0.0f32, 0u16),
            (wall_material, 6, 0.0, 1),
            (
                ceiling_material,
                8,
                0.80f32.min(OBSERVED_LUMINAIRE_EMISSION_CUE_MAX)
                    * OBSERVED_LUMINAIRE_EMISSION_GAIN,
                2,
            ),
        ] {
            let carrier: Vec<&ArchQuad> = quads
                .iter()
                .filter(|quad| quad.material == material)
                .collect();
            assert_eq!(carrier.len(), 5, "one front + four bevel side quads");
            assert!(carrier.iter().all(|quad| {
                quad.role == role
                    && (quad.emission - emission).abs() <= 1.0e-5
                    && quad.provenance == observed
                    && quad.provenance.validate().is_ok()
                    && quad
                        .provenance
                        .producer
                        != ProducerRelation::InferredClosure
                    && quad.form == crate::surface_form::material_form_descriptor(base.form)
            }));
            let mut y_span = (f32::INFINITY, f32::NEG_INFINITY);
            let mut v_span = (f32::INFINITY, f32::NEG_INFINITY);
            for quad in &carrier {
                for corner in &quad.corners {
                    let p = local(*corner);
                    assert!(
                        p[0] >= u_min - 1.0e-3
                            && p[0] <= u_max + 1.0e-3
                            && p[1] >= frame.v_min - 1.0e-3
                            && p[1] <= frame.v_max + 1.0e-3
                            && p[2] >= frame.floor_y - 1.0e-3
                            && p[2] <= frame.ceil_y + 1.0e-3,
                        "carrier corner outside observed envelope: {p:?}"
                    );
                    y_span.0 = y_span.0.min(p[2]);
                    y_span.1 = y_span.1.max(p[2]);
                    v_span.0 = v_span.0.min(p[1]);
                    v_span.1 = v_span.1.max(p[1]);
                }
            }
            match support {
                0 => assert!(
                    (y_span.0 - frame.floor_y).abs() <= 0.01,
                    "floor carrier floats: {:?}",
                    y_span
                ),
                1 => {
                    let back = carrier
                        .iter()
                        .flat_map(|quad| quad.corners)
                        .map(local)
                        .map(|p| (p[0] - u_min).abs())
                        .fold(f32::INFINITY, f32::min);
                    assert!(back <= 0.01, "wall carrier floats: {back}");
                    assert!(
                        y_span.1 - y_span.0 < 1.0,
                        "free actor leaked into wall carrier: {:?}",
                        y_span
                    );
                }
                _ => {
                    assert!(
                        (y_span.1 - frame.ceil_y).abs() <= 0.01,
                        "ceiling carrier floats: {:?}",
                        y_span
                    );
                    let v_extent = v_span.1 - v_span.0;
                    assert!(
                        v_extent < 0.5,
                        "observer layer leaked into ceiling carrier: {v_extent}"
                    );
                }
            }
        }
        assert_eq!(
            observed_feature_projection_plan_in_frame(&seed, Some(&frame)).unwrap(),
            quads,
            "observed object carriers must be deterministic"
        );
    }

    #[test]
    fn inferred_object_carriers_cover_features_objects_provenance_and_no_actor_leak() {
        use crate::implicate::{BiomeObject, BiomeRegion, SeedBiome};
        use crate::observed_world::{ObjectAttachment, TemporalMode};
        use crate::provenance::{Origin, ProducerRelation, ProvenanceRecord};

        let mut seed = feature_closure_seed();
        seed.features.clear();
        let material = 0u16;
        let observed =
            ProvenanceRecord::new(Origin::Observed, ProducerRelation::ObservedEvidence, 0);
        let inferred_feature = ProvenanceRecord::inferred_closure(1);
        let inferred_extra = ProvenanceRecord::inferred_closure(2);
        seed.features.push(SeedFeature {
            room: 0,
            support: 1,
            material,
            anchor: [-0.25, 0.40],
            half_extent: [0.05, 0.08],
            emission: 0.0,
            weight: 0.3,
            provenance: observed,
        });
        // Higher weight than the first feature: old max-feature selection lost
        // the lower-weight object.
        seed.features.push(SeedFeature {
            room: 0,
            support: 1,
            material,
            anchor: [0.25, 0.65],
            half_extent: [0.05, 0.08],
            emission: 0.35,
            weight: 2.0,
            provenance: inferred_feature,
        });
        let object = |anchor: [f32; 2],
                      half_extent: [f32; 2],
                      emission: f32,
                      extent_world: [f32; 3],
                      attachment: ObjectAttachment,
                      temporal: TemporalMode,
                      observer_attached: bool,
                      weight: f32,
                      provenance: ProvenanceRecord| BiomeObject {
            region: 0,
            support: 1,
            material,
            anchor,
            half_extent,
            emission,
            weight,
            support_count: 6,
            confidence: 0.9,
            anchor_world: None,
            orientation: None,
            extent_world: Some(extent_world),
            depth: Some(1.0),
            relief: Some(0.4),
            attachment,
            temporal,
            lifetime_s: Some([0.0, 5.0]),
            cadence_hz: None,
            observer_attached,
            provenance,
            silhouette: None,
        };
        let region = BiomeRegion {
            id: 0,
            materials: [material; 4],
            plane_family: [0.0, 0.0, 1.0],
            extent: [1.0, 1.0, 1.0],
            contact: [u16::MAX; 4],
            form: seed.materials[material as usize].form,
            aperture: 0.1,
            light: [0.0, 1.0],
            weight: 1.0,
            provenance: Origin::Observed,
            detail: None,
        };
        seed.biome = Some(SeedBiome {
            source_digest: [0; 32],
            observer_digest: [0; 32],
            regions: vec![region],
            contacts: Vec::new(),
            motors: Vec::new(),
            objects: vec![
                object(
                    [-0.25, 0.40],
                    [0.05, 0.08],
                    0.0,
                    [0.08, 0.25, 0.08],
                    ObjectAttachment::Surface,
                    TemporalMode::Static,
                    false,
                    1.0,
                    observed,
                ),
                object(
                    [0.25, 0.65],
                    [0.05, 0.08],
                    0.35,
                    [0.10, 0.22, 0.06],
                    ObjectAttachment::Surface,
                    TemporalMode::Static,
                    false,
                    2.0,
                    inferred_feature,
                ),
                // Surface object without a matching seed feature: still emitted
                // from the object list with its own provenance.
                object(
                    [0.0, 0.30],
                    [0.05, 0.08],
                    0.0,
                    [0.06, 0.18, 0.06],
                    ObjectAttachment::Surface,
                    TemporalMode::Static,
                    false,
                    1.0,
                    inferred_extra,
                ),
                object(
                    [-0.25, 0.40],
                    [0.05, 0.08],
                    0.0,
                    [0.90, 0.90, 0.90],
                    ObjectAttachment::Free,
                    TemporalMode::Moving,
                    false,
                    100.0,
                    observed,
                ),
                object(
                    [0.25, 0.65],
                    [0.05, 0.08],
                    0.35,
                    [0.90, 0.90, 0.90],
                    ObjectAttachment::CameraHeld,
                    TemporalMode::ObserverAttached,
                    true,
                    100.0,
                    observed,
                ),
            ],
            world_merge: None,
            frame: None,
        });
        let options = UnfoldOptions {
            observed_projection: false,
            ..UnfoldOptions::default()
        };
        let origin = [-1.0, -1.0, -1.0];
        let high = [8.0, 4.0, 8.0];
        let frame = derive_seed_frame(&seed, options, origin, high);
        let (quads, emitted, report) =
            inferred_surface_closure_with_features(&seed, options, &frame, true);
        assert_eq!(
            emitted, 3,
            "two features plus one object-only surface object; actors excluded"
        );
        let carriers: Vec<&ArchQuad> = quads
            .iter()
            .filter(|quad| quad.role == 6 || quad.role == 8)
            .collect();
        assert_eq!(carriers.len(), 15, "no max-feature loss and no actor leak");
        let observed_quads: Vec<&ArchQuad> = carriers
            .iter()
            .copied()
            .filter(|quad| quad.provenance == observed)
            .collect();
        let inferred_feature_quads: Vec<&ArchQuad> = carriers
            .iter()
            .copied()
            .filter(|quad| quad.provenance == inferred_feature)
            .collect();
        let inferred_extra_quads: Vec<&ArchQuad> = carriers
            .iter()
            .copied()
            .filter(|quad| quad.provenance == inferred_extra)
            .collect();
        assert_eq!(observed_quads.len(), 5, "observed feature stays observed");
        assert_eq!(inferred_feature_quads.len(), 5);
        assert_eq!(inferred_extra_quads.len(), 5);
        assert!(observed_quads.iter().all(|quad| {
            quad.role == 6
                && quad.emission == 0.0
                && quad.provenance.validate().is_ok()
                && quad.provenance.origin == Origin::Observed
        }));
        let expected_luminaire = 0.35f32.min(OBSERVED_LUMINAIRE_EMISSION_CUE_MAX)
            * OBSERVED_LUMINAIRE_EMISSION_GAIN;
        assert!(inferred_feature_quads.iter().all(|quad| {
            quad.role == 8
                && (quad.emission - expected_luminaire).abs() <= 1.0e-5
                && quad.provenance.origin == Origin::Inferred
                && quad.provenance.producer == ProducerRelation::InferredClosure
                && quad.provenance.validate().is_ok()
        }));
        assert!(inferred_extra_quads.iter().all(|quad| {
            quad.role == 6
                && quad.emission == 0.0
                && quad.provenance.origin == Origin::Inferred
                && quad.provenance.producer == ProducerRelation::InferredClosure
        }));
        // All observed quads in inferred closure come from the observed feature
        // record, never from observer/free actors.
        assert_eq!(
            quads
                .iter()
                .filter(|quad| quad.provenance.origin == Origin::Observed)
                .count(),
            5
        );
        assert!(quads
            .iter()
            .all(|quad| quad.provenance.validate().is_ok()
                && quad.provenance.producer != ProducerRelation::TemplateGrammar));
        let plan = region_complex_plan_for_frame(&seed, &frame).unwrap();
        assert_eq!(plan.nodes.len(), 1);
        let node = &plan.nodes[0];
        let (u_lo, u_hi, f0, f1) = node_interior_bounds_for_node(&plan, node);
        let axis_u = frame.axis_u;
        let axis_v = frame.axis_v;
        let local = |p: [f32; 3]| -> [f32; 3] {
            [
                p[0] * axis_u[0] + p[2] * axis_u[2],
                p[0] * axis_v[0] + p[2] * axis_v[2],
                p[1],
            ]
        };
        for (group, wall_u) in [
            (&observed_quads, u_lo),
            (&inferred_feature_quads, u_hi),
            (&inferred_extra_quads, u_hi),
        ] {
            let mut back_distance = f32::INFINITY;
            let mut v_center = 0.0;
            let mut v_count = 0.0;
            for quad in group {
                for corner in &quad.corners {
                    let p = local(*corner);
                    assert!(
                        p[0] >= u_lo - 1.0e-3
                            && p[0] <= u_hi + 1.0e-3
                            && p[1] >= f0 - 1.0e-3
                            && p[1] <= f1 + 1.0e-3
                            && p[2] >= node.floor_y - 1.0e-3
                            && p[2] <= node.ceil_y + 1.0e-3,
                        "inferred carrier corner outside room envelope: {p:?}"
                    );
                    back_distance = back_distance.min((p[0] - wall_u).abs());
                    v_center += p[1];
                    v_count += 1.0;
                }
            }
            assert!(
                back_distance <= 0.01,
                "inferred object carrier floats off its support plane: {back_distance}"
            );
            assert!(v_center / v_count > f0);
        }
        let centroid_v = |group: &[&ArchQuad]| -> f32 {
            let sum: f32 = group
                .iter()
                .flat_map(|quad| quad.corners)
                .map(|p| local(p)[1])
                .sum();
            sum / (group.len() * 4) as f32
        };
        let v_obs = centroid_v(&observed_quads);
        let v_inf = centroid_v(&inferred_feature_quads);
        let v_extra = centroid_v(&inferred_extra_quads);
        assert!(
            v_obs < v_extra && v_extra < v_inf,
            "each feature/object must be placed by its own anchor: {v_obs} {v_extra} {v_inf}"
        );
        // Each of the two wall features drives its own banner dressing rather
        // than a single max-weight representative.
        assert!(
            quads.iter().filter(|quad| quad.role == 15).count() >= 4,
            "per-object wall dressing covers both features"
        );
        let (quads_again, emitted_again, report_again) =
            inferred_surface_closure_with_features(&seed, options, &frame, true);
        assert_eq!(quads, quads_again);
        assert_eq!(emitted, emitted_again);
        assert_eq!(report, report_again);
    }

    #[test]
    fn inferred_object_carriers_stay_in_own_region_without_cross_room_tiling() {
        use crate::implicate::{BiomeObject, SeedBiome};
        use crate::observed_world::{ObjectAttachment, TemporalMode};
        use crate::provenance::{Origin, ProvenanceRecord};

        let mut seed = feature_closure_seed();
        let material = seed.rooms[0].wall;
        seed.rooms[0].weight = 0.5;
        seed.rooms[0].neighbors = [1, u16::MAX, u16::MAX, u16::MAX];
        seed.rooms.push(SeedRoom {
            wall: material,
            accent: material,
            floor: material,
            ceiling: material,
            weight: 0.5,
            width_scale: 1.1,
            depth_scale: 0.95,
            height_scale: 1.05,
            opening_share: 0.2,
            neighbors: [0, u16::MAX, u16::MAX, u16::MAX],
        });
        seed.features.clear();
        let mut add = |room: u16,
                       anchor: [f32; 2],
                       emission: f32,
                       weight: f32,
                       generation: u32| {
            seed.features.push(SeedFeature {
                room,
                support: 1,
                material,
                anchor,
                half_extent: [0.05, 0.08],
                emission,
                weight,
                provenance: ProvenanceRecord::inferred_closure(generation),
            });
        };
        add(0, [-0.22, 0.40], 0.0, 0.4, 10);
        add(0, [0.22, 0.62], 0.35, 0.9, 10);
        add(1, [-0.22, 0.45], 0.0, 0.5, 11);
        add(1, [0.22, 0.66], 0.35, 0.8, 11);
        let mut biome = SeedBiome::from_implicate(&seed, [3u8; 32]).unwrap();
        let object = |region: u16,
                      anchor: [f32; 2],
                      emission: f32,
                      provenance: ProvenanceRecord| BiomeObject {
            region,
            support: 1,
            material,
            anchor,
            half_extent: [0.05, 0.08],
            emission,
            weight: 1.0,
            support_count: 6,
            confidence: 0.9,
            anchor_world: None,
            orientation: None,
            extent_world: Some([0.08, 0.22, 0.07]),
            depth: Some(1.0),
            relief: Some(0.35),
            attachment: ObjectAttachment::Surface,
            temporal: TemporalMode::Static,
            lifetime_s: None,
            cadence_hz: None,
            observer_attached: false,
            provenance,
            silhouette: None,
        };
        let provenance = |generation| ProvenanceRecord::inferred_closure(generation);
        biome.objects = vec![
            object(0, [-0.22, 0.40], 0.0, provenance(10)),
            object(0, [0.22, 0.62], 0.35, provenance(10)),
            object(1, [-0.22, 0.45], 0.0, provenance(11)),
            object(1, [0.22, 0.66], 0.35, provenance(11)),
            // Free actor object owned by region 0 must not tile into either room.
            BiomeObject {
                attachment: ObjectAttachment::Free,
                temporal: TemporalMode::Moving,
                weight: 100.0,
                extent_world: Some([0.9, 0.9, 0.9]),
                ..object(0, [-0.22, 0.40], 0.0, provenance(10))
            },
        ];
        seed.biome = Some(biome);
        let options = UnfoldOptions {
            observed_projection: false,
            ..UnfoldOptions::default()
        };
        let origin = [-1.0, -1.0, -1.0];
        let high = [8.0, 4.0, 8.0];
        let frame = derive_seed_frame(&seed, options, origin, high);
        let (quads, emitted, _) =
            inferred_surface_closure_with_features(&seed, options, &frame, true);
        assert_eq!(emitted, 4, "two features per region, no actor leak");
        let plan = region_complex_plan_for_frame(&seed, &frame).unwrap();
        assert_eq!(plan.nodes.len(), 2);
        let axis_u = frame.axis_u;
        let axis_v = frame.axis_v;
        let local = |p: [f32; 3]| -> [f32; 3] {
            [
                p[0] * axis_u[0] + p[2] * axis_u[2],
                p[0] * axis_v[0] + p[2] * axis_v[2],
                p[1],
            ]
        };
        for node in &plan.nodes {
            let (u_lo, u_hi, f0, f1) = node_interior_bounds_for_node(&plan, node);
            let feature_generation = 10 + node.region as u32;
            let group: Vec<&ArchQuad> = quads
                .iter()
                .filter(|quad| {
                    quad.provenance.origin == Origin::Inferred
                        && quad.provenance.producer
                            == ProducerRelation::InferredClosure
                        && quad.provenance.generation == feature_generation
                })
                .collect();
            assert_eq!(
                group.len(),
                10,
                "region {} owns exactly its two object carriers",
                node.region
            );
            for quad in group {
                for corner in &quad.corners {
                    let p = local(*corner);
                    assert!(
                        p[0] >= u_lo - 1.0e-3
                            && p[0] <= u_hi + 1.0e-3
                            && p[1] >= f0 - 1.0e-3
                            && p[1] <= f1 + 1.0e-3
                            && p[2] >= node.floor_y - 1.0e-3
                            && p[2] <= node.ceil_y + 1.0e-3,
                        "region {} carrier leaked outside its room: {p:?}",
                        node.region
                    );
                }
            }
        }
        assert_eq!(
            inferred_surface_closure_with_features(&seed, options, &frame, true).0,
            quads,
            "multi-region inferred object carriers are deterministic"
        );
    }

    #[test]
    fn observed_default_path_keeps_feature_closure_and_no_template_grammar() {
        let mut seed = feature_closure_seed();
        // Non-luminaire feature fixture: keep inferred wall lamp closure active
        // instead of suppressing it for a measured ceiling luminaire.
        for feature in &mut seed.features {
            if feature.support == 2 {
                feature.emission = 0.0;
            }
        }
        let mut options = default_options();
        options.dims = [16, 16, 16];
        options.cell = 0.25;
        options.max_regions = 4096;
        options.max_breadth = 3;
        options.origin = Some([-2.0, -2.0, -2.0]);
        options.observed_projection = true;
        let origin = options.origin.unwrap();
        let high = [2.0, 5.0, 3.0];
        let plan = architecture_plan(&seed, options, origin, high, 1);
        assert!(plan.quads.iter().any(|quad| quad.role == 8 && quad.provenance.validate().is_ok()), "roles {:?}", plan.quads.iter().map(|q| q.role).collect::<Vec<_>>());
        assert!(plan.quads.iter().all(|quad| {
            quad.provenance.validate().is_ok()
                && quad.provenance.producer != ProducerRelation::TemplateGrammar
        }));
    }
    #[test]
    fn observed_default_inferred_envelope_is_seed_invariant_and_not_template() {
        let mut seed = feature_closure_seed();
        // Add atoms that split the contact projection into disconnected
        // patches so the default path uses the inferred surface envelope.
        for (index, normal) in [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0], [-1.0, 0.0, 0.0]]
            .into_iter()
            .enumerate()
        {
            seed.push_atom(SeedAtom {
                position: [0.4 + index as f32 * 0.05, 1.0, 0.2],
                plane: SeedPlane::new(normal, -0.5 * (0.4 + index as f32 * 0.05 + normal[0]), 1.0, 0.0).unwrap(),
                distinction: [0.8, 0.4, 0.2, 0.8],
                heat: SeedHeat::new(0.7, 0.5, 0.2, 0.4).unwrap(),
                scale: 0,
                material: 0,
                provenance: Origin::Observed,
                observations: 3,
                residual: 0.01,
            }).unwrap();
        }
        let mut options = default_options();
        options.dims = [16, 16, 16];
        options.cell = 0.25;
        options.max_regions = 4096;
        options.max_breadth = 3;
        options.origin = Some([-2.0, -2.0, -2.0]);
        options.observed_projection = true;
        let origin = [-2.0, -2.0, -2.0];
        let high = [2.0, 5.0, 3.0];
        let frame = derive_seed_frame(&seed, options, origin, high);
        let closure = inferred_surface_closure(&seed, options, &frame);
        assert!(closure.len() >= 3);
        assert!(closure.iter().all(|quad| {
            quad.provenance.origin == Origin::Inferred
                && quad.provenance.producer == ProducerRelation::InferredClosure
                && quad.provenance.validate().is_ok()
        }));
        assert!(closure.iter().any(|quad| quad.role == 1));
        if frame.has_ceiling {
            assert!(closure.iter().any(|quad| quad.role == 3));
        }
        assert!(closure.iter().any(|quad| quad.role == 10));
        assert!(closure.iter().any(|quad| quad.role == 11));
        let plan = architecture_plan(&seed, options, origin, high, 1);
        assert!(plan.quads.iter().any(|quad| quad.role == 8));
        assert!(plan.quads.iter().all(|quad| {
            quad.provenance.validate().is_ok()
                && quad.provenance.producer != ProducerRelation::TemplateGrammar
        }));
        // Changing the seed opening share changes the derived opening closure.
        seed.rooms[0].opening_share = 0.5;
        let changed = derive_seed_frame(&seed, options, origin, high);
        let changed_closure = inferred_surface_closure(&seed, options, &changed);
        assert_ne!(closure, changed_closure);
    }
    #[test]
    fn roofed_closure_uses_ceiling_fixtures_not_invented_wall_lamps() {
        let mut seed = test_seed();
        seed.features.push(SeedFeature {
            room: 0,
            support: 2,
            anchor: [0.0, 0.5],
            half_extent: [0.1, 0.1],
            material: 0,
            weight: 0.5,
            emission: 0.0,
            provenance: ProvenanceRecord::new(
                Origin::Observed,
                ProducerRelation::ObservedEvidence,
                0,
            ),
        });
        let options = UnfoldOptions {
            observed_projection: false,
            ..UnfoldOptions::default()
        };
        let origin = [-1.0, -1.0, -1.0];
        let high = [8.0, 4.0, 8.0];
        let frame = derive_seed_frame(&seed, options, origin, high);
        assert!(frame.has_ceiling);
        let closure = inferred_surface_closure(&seed, options, &frame);
        let lamps: Vec<&ArchQuad> = closure.iter().filter(|q| q.role == 8).collect();
        assert!(!lamps.is_empty(), "roofed node keeps ceiling fixture");
        assert!(
            lamps.iter().all(|q| q.normal[1].abs() > 0.5),
            "roofed rooms must not emit invented vertical wall-lamp panels"
        );
    }

    #[test]
    fn inferred_closure_adds_inferred_side_luminaires_when_rooms_features_absent() {
        let seed = test_seed();
        assert!(seed.rooms.is_empty() && seed.features.is_empty());
        let options = default_options();
        let origin = [-1.0, -1.0, -1.0];
        let high = [8.0, 4.0, 8.0];
        let frame = derive_seed_frame(&seed, options, origin, high);
        let closure = inferred_surface_closure(&seed, options, &frame);
        let lamps: Vec<&ArchQuad> = closure.iter().filter(|q| q.role == 8).collect();
        assert!(!lamps.is_empty(), "underdetermined closure adds inferred luminaires");
        assert!(lamps.iter().all(|q| {
            q.provenance.origin == Origin::Inferred
                && q.provenance.producer == ProducerRelation::InferredClosure
                && (q.emission - INFERRED_LUMINAIRE_EMISSION).abs() < 1.0e-6
        }));
        let seeded = feature_closure_seed();
        let frame = derive_seed_frame(&seeded, options, origin, high);
        let closure = inferred_surface_closure(&seeded, options, &frame);
        assert!(closure.iter().all(|q| q.role != 8), "observed features own lamps");
    }

    #[test]
    fn observed_contact_projection_clusters_adjacent_coplanar_atoms() {
        let (mut seed, material) = observed_projection_seed();
        // Six additional nearby atoms in the same plane belong to the same
        // connected patch; one atom rotated 90 degrees remains a separate
        // patch. Connectivity raises atoms per patch without dropping parity.
        for (index, (x, y)) in [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75), (0.5, 0.5), (0.1, 0.9)]
            .into_iter()
            .enumerate()
        {
            seed.push_atom(SeedAtom {
                position: [x, y, 1.0],
                plane: SeedPlane::new([0.0, 0.0, 1.0], -1.0, 1.0, 0.0).unwrap(),
                distinction: [0.8, 0.4, 0.2, 0.8],
                heat: SeedHeat::new(0.7, 0.5, 0.2, 0.4).unwrap(),
                scale: 0,
                material,
                provenance: Origin::Observed,
                observations: 3,
                residual: 0.01,
            }).unwrap_or_else(|e| panic!("atom {index}: {e}"));
        }
        seed.push_atom(SeedAtom {
            position: [0.5, 0.5, 1.5],
            plane: SeedPlane::new([1.0, 0.0, 0.0], -0.5, 1.0, 0.0).unwrap(),
            distinction: [0.8, 0.4, 0.2, 0.8],
            heat: SeedHeat::new(0.7, 0.5, 0.2, 0.4).unwrap(),
            scale: 0,
            material,
            provenance: Origin::Observed,
            observations: 3,
            residual: 0.01,
        }).unwrap();
        let quads = observed_contact_projection_plan(&seed).unwrap();
        assert_eq!(quads.len(), 2, "coplanar cluster + off-plane patch");
        let parity = observed_projection_gate(&seed, &quads).unwrap();
        assert_eq!(parity.observed_atoms, 11);
        assert_eq!(parity.covered_atoms, 11);
        assert!(parity.plane_rms < 0.05);
        let (coherent, _, _, _) = observed_contact_coherence(&seed, &quads);
        assert!(coherent, "small coherent observed patches pass coherence");
        let mut inflated = quads.clone();
        for corner in &mut inflated[0].corners {
            for axis in 0..3 {
                corner[axis] *= 8.0;
            }
        }
        let (coherent, _, max_area, reference) =
            observed_contact_coherence(&seed, &inflated);
        assert!(
            !coherent && max_area > reference * 0.05,
            "oversized projective patch must reject closed observed claim"
        );
    }

    #[test]
    fn mixed_closure_consolidates_support_material_and_closes_one_cell_gaps() {
        let bounds = SeedBounds::new([-1.0; 3], [3.0; 3]).unwrap();
        let mut seed = ImplicateSeed::new(0.25, bounds, 1, [7u8; 32]).unwrap();
        for index in 0..2 {
            seed.push_material(SeedMaterial {
                albedo: if index == 0 { [0.5, 0.5, 0.5] } else { [0.6, 0.4, 0.3] },
                roughness: 0.7,
                form: 1,
                weight: 1.0,
            })
            .unwrap();
        }
        // Plane y=0; occupied cells skip one middle column/row so the
        // 1-cell gap closer adds area. Materials are skewed to material 0.
        let xs = [0.0f32, 0.1875, 0.5625, 0.75];
        let zs = [0.0f32, 0.1875, 0.375, 0.5625];
        let mut count = 0usize;
        for &x in &xs {
            for &z in &zs {
                let material = if count % 4 == 0 { 1 } else { 0 };
                count += 1;
                seed.push_atom(SeedAtom {
                    position: [x, 0.001, z],
                    plane: SeedPlane::new([0.0, 1.0, 0.0], 0.0, 1.0, 0.0).unwrap(),
                    distinction: [0.8, 0.4, 0.2, 0.8],
                    heat: SeedHeat::new(0.7, 0.5, 0.2, 0.4).unwrap(),
                    scale: 0,
                    material,
                    provenance: Origin::Observed,
                    observations: 3,
                    residual: 0.01,
                })
                .unwrap();
            }
        }
        let base = observed_planar_surface_projection_plan_with_threshold(&seed, 0.0, false).unwrap();
        let consolidated =
            observed_planar_surface_projection_plan_with_threshold(&seed, 0.0, true).unwrap();
        assert_eq!(base.residual_atoms, 0);
        assert_eq!(consolidated.residual_atoms, 0);
        let base_materials: std::collections::BTreeSet<u16> =
            base.quads.iter().map(|q| q.material).collect();
        let consolidated_materials: std::collections::BTreeSet<u16> =
            consolidated.quads.iter().map(|q| q.material).collect();
        assert!(base_materials.len() >= 2, "base quads keep per-atom materials");
        assert_eq!(consolidated_materials.len(), 1);
        assert!(consolidated.quads.len() < base.quads.len());
        let quad_area = |q: &ArchQuad| -> f32 {
            let c = q.corners;
            let e1 = [c[1][0] - c[0][0], c[1][1] - c[0][1], c[1][2] - c[0][2]];
            let e2 = [c[3][0] - c[0][0], c[3][1] - c[0][1], c[3][2] - c[0][2]];
            let cr = [
                e1[1] * e2[2] - e1[2] * e2[1],
                e1[2] * e2[0] - e1[0] * e2[2],
                e1[0] * e2[1] - e1[1] * e2[0],
            ];
            (cr[0] * cr[0] + cr[1] * cr[1] + cr[2] * cr[2]).sqrt()
        };
        let base_area: f32 = base.quads.iter().map(quad_area).sum();
        let consolidated_area: f32 = consolidated.quads.iter().map(quad_area).sum();
        assert!(
            (consolidated_area - base_area).abs() < 1.0e-4,
            "both carriers close the same gap: {base_area} vs {consolidated_area}"
        );
        // Envelope consonance requires every observed corner inside the base.
        let mk = |cx: f32, half: f32| ArchQuad {
            corners: [
                [cx - half, 0.0, -half],
                [cx + half, 0.0, -half],
                [cx + half, 0.0, half],
                [cx - half, 0.0, half],
            ],
            normal: [0.0, 1.0, 0.0],
            color: [0.5; 3],
            emission: 0.0,
            role: 1,
            material: 0,
            roughness: 0.7,
            metallic: 0.0,
            form_scale: 0.0,
            form: 0,
            spatial: None,
            provenance: ProvenanceRecord::new(Origin::Inferred, ProducerRelation::InferredClosure, 1),
        };
        let base_quad = mk(0.0, 1.0);
        assert!(mixed_observed_support_conforms(1.0, &mk(0.0, 0.5), std::slice::from_ref(&base_quad)));
        assert!(!mixed_observed_support_conforms(1.0, &mk(0.0, 1.7), &[base_quad]));
    }

    #[test]
    fn observed_support_normals_follow_measured_side_and_gap_fill_preserves_apertures() {
        let build = |with_aperture: bool| -> ImplicateSeed {
            let bounds = SeedBounds::new([-1.0; 3], [4.0; 3]).unwrap();
            let mut seed = ImplicateSeed::new(0.25, bounds, 1, [11u8; 32]).unwrap();
            seed.push_material(SeedMaterial {
                albedo: [0.5, 0.5, 0.5],
                roughness: 0.7,
                form: 1,
                weight: 1.0,
            })
            .unwrap();
            let cell = 0.1875f32;
            let push = |seed: &mut ImplicateSeed,
                        position: [f32; 3],
                        normal: [f32; 3],
                        aperture: f32| {
                let nlen = (normal[0] * normal[0]
                    + normal[1] * normal[1]
                    + normal[2] * normal[2])
                    .sqrt();
                let n = [normal[0] / nlen, normal[1] / nlen, normal[2] / nlen];
                let offset = -(n[0] * position[0] + n[1] * position[1] + n[2] * position[2]);
                seed.push_atom(SeedAtom {
                    position,
                    plane: SeedPlane::new(n, offset, aperture, 0.0).unwrap(),
                    distinction: [0.8, 0.4, 0.2, 0.8],
                    heat: SeedHeat::new(0.7, 0.5, 0.2, 0.4).unwrap(),
                    scale: 0,
                    material: 0,
                    provenance: Origin::Observed,
                    observations: 3,
                    residual: 0.01,
                })
                .unwrap();
            };
            for ci in 0..4 {
                for cj in 0..4 {
                    if ci == 1 && cj == 1 {
                        continue;
                    }
                    push(
                        &mut seed,
                        [(ci as f32 + 0.5) * cell, 0.001, (cj as f32 + 0.5) * cell],
                        [0.0, 1.0, 0.0],
                        1.0,
                    );
                }
            }
            // A side wall measured from the interior: its front face looks -z.
            for ci in 0..4 {
                for cj in 0..4 {
                    push(
                        &mut seed,
                        [(ci as f32 + 0.5) * cell, 1.0 + (cj as f32 + 0.5) * cell, 2.0],
                        [0.0, 0.0, -1.0],
                        1.0,
                    );
                }
            }
            if with_aperture {
                push(
                    &mut seed,
                    [1.5 * cell, 0.001, 1.5 * cell],
                    [0.0, 1.0, 0.0],
                    0.0,
                );
            }
            seed
        };
        let quad_area = |q: &ArchQuad| -> f32 {
            let c = q.corners;
            let e1 = [c[1][0] - c[0][0], c[1][1] - c[0][1], c[1][2] - c[0][2]];
            let e2 = [c[3][0] - c[0][0], c[3][1] - c[0][1], c[3][2] - c[0][2]];
            let cr = [
                e1[1] * e2[2] - e1[2] * e2[1],
                e1[2] * e2[0] - e1[0] * e2[2],
                e1[0] * e2[1] - e1[1] * e2[0],
            ];
            (cr[0] * cr[0] + cr[1] * cr[1] + cr[2] * cr[2]).sqrt()
        };
        let plan = observed_planar_surface_projection_plan(&build(false)).unwrap();
        assert_eq!(plan.residual_atoms, 0, "all planar atoms must be covered");
        let floor: Vec<&ArchQuad> = plan
            .quads
            .iter()
            .filter(|q| q.normal[1] > 0.65)
            .collect();
        assert!(!floor.is_empty(), "up-facing observed floor must keep role floor");
        assert!(floor.iter().all(|q| q.role == 1), "floor role must follow measured +y side");
        let wall: Vec<&ArchQuad> = plan
            .quads
            .iter()
            .filter(|q| q.normal[2].abs() > 0.9)
            .collect();
        assert!(!wall.is_empty(), "observed side wall must be present");
        assert!(
            wall.iter().all(|q| q.normal[2] < -0.9),
            "wall normal must follow the measured interior-facing atom side"
        );
        let cell_area = 0.1875f32 * 0.1875f32;
        let closed_floor: f32 = floor.iter().map(|q| quad_area(q)).sum();
        assert!(
            closed_floor > 15.5 * cell_area,
            "one-cell floor gap must close on the union grid: {closed_floor} vs {}",
            15.5 * cell_area
        );
        let aperture_plan = observed_planar_surface_projection_plan(&build(true)).unwrap();
        let aperture_floor: f32 = aperture_plan
            .quads
            .iter()
            .filter(|q| q.normal[1] > 0.65)
            .map(quad_area)
            .sum();
        assert!(
            aperture_floor < 15.5 * cell_area && aperture_floor > 14.0 * cell_area,
            "open aperture atom must block the gap fill: {aperture_floor} vs {cell_area}"
        );
    }

    #[test]
    fn observed_planar_surface_plan_tiles_noisy_walls_with_bounded_area() {
        let bounds = SeedBounds::new([-1.0; 3], [2.0; 3]).unwrap();
        let mut seed = ImplicateSeed::new(0.25, bounds, 1, [9u8; 32]).unwrap();
        let mut mat = [0u16; 2];
        for index in 0..2 {
            mat[index] = seed
                .push_material(SeedMaterial {
                    albedo: if index == 0 { [0.5, 0.5, 0.5] } else { [0.6, 0.4, 0.3] },
                    roughness: 0.7,
                    form: 1,
                    weight: 1.0,
                })
                .unwrap();
        }
        let mut push = |position: [f32; 3], normal: [f32; 3], material: u16| {
            let nlen = (normal[0] * normal[0]
                + normal[1] * normal[1]
                + normal[2] * normal[2])
                .sqrt();
            let n = [normal[0] / nlen, normal[1] / nlen, normal[2] / nlen];
            let offset = -(n[0] * position[0] + n[1] * position[1] + n[2] * position[2]);
            seed.push_atom(SeedAtom {
                position,
                plane: SeedPlane::new(n, offset, 1.0, 0.0).unwrap(),
                distinction: [0.8, 0.4, 0.2, 0.8],
                heat: SeedHeat::new(0.7, 0.5, 0.2, 0.4).unwrap(),
                scale: 0,
                material,
                provenance: Origin::Observed,
                observations: 3,
                residual: 0.01,
            })
            .unwrap();
        };
        // Floor y ~ 0 and side wall z ~ 0 with deterministic depth noise.
        for ix in 0..12 {
            for iz in 0..9 {
                let noise = ((ix * 17 + iz * 31) % 7) as f32 * 0.0015;
                push([ix as f32 * 0.1, noise, iz as f32 * 0.12], [0.02, 1.0, 0.01], mat[0]);
            }
        }
        for ix in 0..12 {
            for iy in 1..11 {
                let noise = ((ix * 13 + iy * 29) % 5) as f32 * 0.0015;
                push([ix as f32 * 0.1, iy as f32 * 0.09, noise], [0.01, 0.02, 1.0], mat[1]);
            }
        }
        let total_atoms = seed.atoms.len();
        let plan = observed_planar_surface_projection_plan(&seed).unwrap();
        assert!(plan.supports >= 2, "expected two planar supports, got {}", plan.supports);
        assert!(
            plan.residual_fraction() <= OBSERVED_SURFACE_MAX_RESIDUAL_FRACTION,
            "residual fraction {} ({} / {})",
            plan.residual_fraction(),
            plan.residual_atoms,
            plan.observed_atoms
        );
        let parity = observed_projection_gate(&seed, &plan.quads).unwrap();
        assert_eq!(parity.observed_atoms, total_atoms);
        assert_eq!(parity.covered_atoms, total_atoms);
        assert!(plan.quads.len() <= total_atoms);
        let (coherent, total_area, max_area, reference) =
            observed_contact_coherence(&seed, &plan.quads);
        assert!(coherent, "planar closure must stay inside envelope area: {total_area} / {reference}");
        assert!(max_area <= reference * 0.05);
        assert!(plan.quads.iter().all(|quad| {
            quad.provenance.origin == Origin::Observed
                && quad.provenance.producer == ProducerRelation::SeedContact
        }));
        let options = default_options();
        let origin = [-1.0, -1.0, -1.0];
        let high = [2.0, 2.0, 2.0];
        let frame = derive_seed_frame(&seed, options, origin, high);
        let mixed = mixed_surface_closure_plan(&seed, options, &frame).unwrap();
        assert!(mixed.summary.gate_ok);
        assert!(mixed.summary.observed_quads > 0);
        assert!(mixed.summary.inferred_quads > 0);
        assert!(mixed.summary.observed_area <= mixed.summary.envelope_area);
        let mut observed_seen = false;
        let mut inferred_seen = false;
        for quad in &mixed.quads {
            match (quad.provenance.origin, quad.provenance.producer) {
                (Origin::Observed, ProducerRelation::SeedContact) => observed_seen = true,
                (Origin::Inferred, ProducerRelation::InferredClosure) => inferred_seen = true,
                other => panic!("unexpected mixed provenance {other:?}"),
            }
        }
        assert!(observed_seen && inferred_seen);
        // Tampered provenance is rejected by the mixed parity gate.
        let mut tampered = mixed.quads.clone();
        tampered[0].provenance =
            ProvenanceRecord::new(Origin::Inferred, ProducerRelation::SeedContact, 1);
        assert!(mixed_closure_parity(&seed, &tampered).is_err());
        // Inflated observed geometry violates envelope area budget.
        let mut inflated = mixed.quads.clone();
        for corner in &mut inflated[0].corners {
            for axis in 0..3 {
                corner[axis] *= 100.0;
            }
        }
        assert!(mixed_closure_parity(&seed, &inflated).is_err());
    }

    #[test]
    fn observed_projection_gate_uses_per_atom_residual_uncertainty() {
        let bounds = SeedBounds::new([-1.0; 3], [3.0; 3]).unwrap();
        let mut seed = ImplicateSeed::new(0.25, bounds, 1, [12u8; 32]).unwrap();
        let material = seed
            .push_material(SeedMaterial {
                albedo: [0.5, 0.5, 0.5],
                roughness: 0.7,
                form: 1,
                weight: 1.0,
            })
            .unwrap();
        let mut push = |position: [f32; 3], offset: f32| {
            seed.push_atom(SeedAtom {
                position,
                plane: SeedPlane::new([0.0, 0.0, 1.0], offset, 1.0, 0.0).unwrap(),
                distinction: [0.8, 0.4, 0.2, 0.8],
                heat: SeedHeat::new(0.7, 0.5, 0.2, 0.4).unwrap(),
                scale: 0,
                material,
                provenance: Origin::Observed,
                observations: 3,
                residual: 0.02,
            })
            .unwrap();
        };
        for i in 0..10 {
            push([i as f32 * 0.1, 0.0, 1.04], -1.04);
        }
        push([0.0, 0.5, 1.0], -1.0);
        let role = 10;
        let quad = ArchQuad {
            corners: [
                [-0.05, -0.3, 1.0],
                [1.05, -0.3, 1.0],
                [1.05, 0.8, 1.0],
                [-0.05, 0.8, 1.0],
            ],
            normal: [0.0, 0.0, 1.0],
            color: [0.5; 3],
            emission: 0.0,
            role,
            material,
            roughness: 0.7,
            metallic: 0.0,
            form_scale: 0.0,
            form: ARCH_FORM_WALL_TIMBER,
            spatial: None,
            provenance: ProvenanceRecord::new(
                Origin::Observed,
                ProducerRelation::SeedContact,
                1,
            ),
        };
        let parity = observed_projection_gate(&seed, &[quad]).unwrap();
        assert_eq!(parity.observed_atoms, 11);
        assert_eq!(parity.covered_atoms, 11);
    }

    #[test]
    fn observed_planar_support_uses_measured_atom_residual_as_uncertainty() {
        let bounds = SeedBounds::new([-1.0; 3], [4.0; 3]).unwrap();
        let mut seed = ImplicateSeed::new(0.25, bounds, 1, [11u8; 32]).unwrap();
        let material = seed
            .push_material(SeedMaterial {
                albedo: [0.5, 0.5, 0.5],
                roughness: 0.7,
                form: 1,
                weight: 1.0,
            })
            .unwrap();
        let residual = 0.04f32;
        for ix in 0..12 {
            for iz in 0..12 {
                let y = 0.16 * (((ix * 37 + iz * 53) % 17) as f32) / 16.0;
                let position = [ix as f32 * 0.1, y, iz as f32 * 0.1];
                seed.push_atom(SeedAtom {
                    position,
                    plane: SeedPlane::new([0.0, 1.0, 0.0], -y, 1.0, 0.0).unwrap(),
                    distinction: [0.8, 0.4, 0.2, 0.8],
                    heat: SeedHeat::new(0.7, 0.5, 0.2, 0.4).unwrap(),
                    scale: 0,
                    material,
                    provenance: Origin::Observed,
                    observations: 3,
                    residual,
                })
                .unwrap();
            }
        }
        let plan = observed_planar_surface_projection_plan(&seed).unwrap();
        assert!(
            plan.residual_fraction() <= OBSERVED_SURFACE_MAX_RESIDUAL_FRACTION,
            "residual fraction {} ({} / {}) supports {}",
            plan.residual_fraction(),
            plan.residual_atoms,
            plan.observed_atoms,
            plan.supports
        );
    }

    #[test]
    fn observed_contact_projection_reports_closure_chambers() {
        let path = std::path::Path::new(
            "/mnt/storage/opencode/truth_closure/controls/q2_console/raw.seed",
        );
        let Ok(bytes) = std::fs::read(path) else {
            return;
        };
        let seed = ImplicateSeed::decode(&bytes).unwrap();
        let plan = architecture_plan(
            &seed,
            UnfoldOptions::default(),
            seed.bounds.min,
            seed.bounds.max,
            12,
        );
        assert_eq!(
            plan.diagnostics.projection_path.as_deref(),
            Some("observed_contact")
        );
        let closure = plan
            .diagnostics
            .closure
            .expect("observed_contact diagnostics carry the closure chamber report");
        assert!(!closure.chambers.is_empty());
    }

    #[test]
    fn q2_observed_contact_composes_inferred_closure_only_in_unobserved_nodes() {
        let path = std::path::Path::new(
            "/mnt/storage/opencode/tmp/pack_q2_rtx/sections/implicate.bin",
        );
        let Ok(bytes) = std::fs::read(path) else {
            return;
        };
        let seed = ImplicateSeed::decode(&bytes).unwrap();
        let plan = architecture_plan(
            &seed,
            UnfoldOptions::default(),
            seed.bounds.min,
            seed.bounds.max,
            12,
        );
        assert_eq!(
            plan.diagnostics.projection_path.as_deref(),
            Some("observed_contact")
        );
        assert!(plan.diagnostics.observed_nodes > 0);
        assert!(plan.diagnostics.unobserved_nodes > 0);
        assert!(plan.diagnostics.inferred_extension_quads > 0);
        let observed = plan
            .quads
            .iter()
            .filter(|quad| {
                quad.provenance.origin == Origin::Observed
                    && quad.provenance.producer == ProducerRelation::SeedContact
            })
            .count();
        let inferred = plan
            .quads
            .iter()
            .filter(|quad| {
                quad.provenance.origin == Origin::Inferred
                    && quad.provenance.producer == ProducerRelation::InferredClosure
            })
            .count();
        assert_eq!(inferred, plan.diagnostics.inferred_extension_quads);
        assert!(observed > 0 && inferred > 0);
        let options = UnfoldOptions::default();
        let frame = derive_seed_frame(&seed, options, seed.bounds.min, seed.bounds.max);
        let plan_nodes = plan
            .diagnostics
            .plan
            .as_ref()
            .expect("region-complex plan");
        let observed_quads_for_ownership: Vec<ArchQuad> = plan
            .quads
            .iter()
            .filter(|q| q.provenance.origin == Origin::Observed)
            .copied()
            .collect();
        let observed_flags = observed_node_ownership(
            &frame,
            plan_nodes,
            observed_quads_for_ownership.iter(),
            seed.support_cell.max(1.0e-4) * OBSERVED_NODE_CONFLICT_VOXEL_CELLS,
        );
        assert!(observed_flags.iter().any(|owned| *owned));
        assert!(observed_flags.iter().any(|owned| !*owned));
        let mut inferred_in_observed_node = 0usize;
        for quad in plan
            .quads
            .iter()
            .filter(|q| q.provenance.origin == Origin::Inferred)
        {
            assert_eq!(quad.provenance.producer, ProducerRelation::InferredClosure);
            let center = [
                (quad.corners[0][0]
                    + quad.corners[1][0]
                    + quad.corners[2][0]
                    + quad.corners[3][0])
                    * 0.25,
                (quad.corners[0][1]
                    + quad.corners[1][1]
                    + quad.corners[2][1]
                    + quad.corners[3][1])
                    * 0.25,
                (quad.corners[0][2]
                    + quad.corners[1][2]
                    + quad.corners[2][2]
                    + quad.corners[3][2])
                    * 0.25,
            ];
            let u = center[0] * frame.axis_u[0] + center[2] * frame.axis_u[2];
            let v = center[0] * frame.axis_v[0] + center[2] * frame.axis_v[2];
            if plan_nodes.nodes.iter().enumerate().any(|(index, node)| {
                observed_flags.get(index).copied().unwrap_or(false)
                    && u >= node.u0
                    && u <= node.u1
                    && v >= node.v0
                    && v <= node.v1
                    && center[1] >= node.floor_y
                    && center[1] <= node.ceil_y
            }) {
                inferred_in_observed_node += 1;
            }
        }
        assert!(
            inferred_in_observed_node > 0,
            "observed-owned nodes need labelled free-slot inferred fill"
        );
        // Conflicted observed nodes fall back cleanly: final observed quads
        // live only inside observed-owned nodes and keep SeedContact
        // provenance; the full observed contact subset was already parity-gated
        // by the production carrier plan before node composition.
        let observed_quads: Vec<ArchQuad> = plan
            .quads
            .iter()
            .filter(|quad| {
                quad.provenance.origin == Origin::Observed
                    && quad.provenance.producer == ProducerRelation::SeedContact
            })
            .copied()
            .collect();
        assert!(!observed_quads.is_empty());
        for quad in &observed_quads {
            let center = [
                quad.corners.iter().map(|p| p[0]).sum::<f32>() * 0.25,
                quad.corners.iter().map(|p| p[1]).sum::<f32>() * 0.25,
                quad.corners.iter().map(|p| p[2]).sum::<f32>() * 0.25,
            ];
            let u = center[0] * frame.axis_u[0] + center[2] * frame.axis_u[2];
            let v = center[0] * frame.axis_v[0] + center[2] * frame.axis_v[2];
            assert!(plan_nodes.nodes.iter().enumerate().any(|(index, node)| {
                observed_flags.get(index).copied().unwrap_or(false)
                    && u >= node.u0
                    && u <= node.u1
                    && v >= node.v0
                    && v <= node.v1
                    && center[1] >= node.floor_y
                    && center[1] <= node.ceil_y
            }));
        }
    }

    #[test]
    fn observed_planar_projection_ignores_coarse_motor_scale_atoms() {
        let bounds = SeedBounds::new([-1.0; 3], [4.0; 3]).unwrap();
        let mut seed = ImplicateSeed::new(0.25, bounds, 2, [13u8; 32]).unwrap();
        let material = seed
            .push_material(SeedMaterial {
                albedo: [0.5, 0.5, 0.5],
                roughness: 0.7,
                form: 1,
                weight: 1.0,
            })
            .unwrap();
        let mut fine = 0usize;
        for ix in 0..12 {
            for iz in 0..12 {
                seed.push_atom(SeedAtom {
                    position: [ix as f32 * 0.1, 0.001, iz as f32 * 0.1],
                    plane: SeedPlane::new([0.0, 1.0, 0.0], -0.001, 1.0, 0.0).unwrap(),
                    distinction: [0.8, 0.4, 0.2, 0.8],
                    heat: SeedHeat::new(0.7, 0.5, 0.2, 0.4).unwrap(),
                    scale: 0,
                    material,
                    provenance: Origin::Observed,
                    observations: 3,
                    residual: 0.01,
                })
                .unwrap();
                fine += 1;
            }
        }
        // Coarse atoms are the motor grammar, not visible surfaces; even a
        // coherent coarse sheet must stay out of the observed contact carrier.
        for ix in 0..12 {
            for iz in 0..12 {
                seed.push_atom(SeedAtom {
                    position: [ix as f32 * 0.1, 0.5, iz as f32 * 0.1],
                    plane: SeedPlane::new([0.0, 1.0, 0.0], -0.5, 1.0, 0.0).unwrap(),
                    distinction: [0.8, 0.4, 0.2, 0.8],
                    heat: SeedHeat::new(0.7, 0.5, 0.2, 0.4).unwrap(),
                    scale: 1,
                    material,
                    provenance: Origin::Observed,
                    observations: 3,
                    residual: 0.01,
                })
                .unwrap();
            }
        }
        let plan = observed_planar_surface_projection_plan(&seed).unwrap();
        assert_eq!(plan.observed_atoms, fine);
        let parity = observed_projection_gate(&seed, &plan.quads).unwrap();
        assert_eq!(parity.observed_atoms, fine);
        assert_eq!(parity.covered_atoms, fine);
    }

    #[test]
    fn observed_mixed_material_cell_does_not_emit_coincident_duplicate_quads() {
        let bounds = SeedBounds::new([-1.0; 3], [2.0; 3]).unwrap();
        let mut seed = ImplicateSeed::new(0.25, bounds, 1, [14u8; 32]).unwrap();
        let mut materials = Vec::new();
        for index in 0..2 {
            materials.push(
                seed.push_material(SeedMaterial {
                    albedo: if index == 0 {
                        [0.5, 0.5, 0.5]
                    } else {
                        [0.6, 0.3, 0.2]
                    },
                    roughness: 0.7,
                    form: 1,
                    weight: 1.0,
                })
                .unwrap(),
            );
        }
        // Ten atoms inside one 0.1875 m support cell on one plane, alternating
        // materials: old tiling emitted two coincident full-cell quads.
        for index in 0..10 {
            let x = 0.05 + 0.004 * index as f32;
            let z = 0.05 + 0.004 * ((index * 3) % 10) as f32;
            seed.push_atom(SeedAtom {
                position: [x, 0.001, z],
                plane: SeedPlane::new([0.0, 1.0, 0.0], -0.001, 1.0, 0.0).unwrap(),
                distinction: [0.8, 0.4, 0.2, 0.8],
                heat: SeedHeat::new(0.7, 0.5, 0.2, 0.4).unwrap(),
                scale: 0,
                material: materials[index % 2],
                provenance: Origin::Observed,
                observations: 3,
                residual: 0.01,
            })
            .unwrap();
        }
        let plan = observed_planar_surface_projection_plan(&seed).unwrap();
        assert_eq!(plan.residual_atoms, 0);
        let parity = observed_projection_gate(&seed, &plan.quads).unwrap();
        assert_eq!(parity.observed_atoms, 10);
        assert_eq!(parity.covered_atoms, 10);
        let mut coincident_cross_material = 0usize;
        for (i, a) in plan.quads.iter().enumerate() {
            for b in &plan.quads[i + 1..] {
                if a.material == b.material {
                    continue;
                }
                if a.normal == b.normal
                    && a.corners
                        .iter()
                        .zip(b.corners.iter())
                        .all(|(pa, pb)| {
                            (0..3).all(|axis| (pa[axis] - pb[axis]).abs() <= 1.0e-4)
                        })
                {
                    coincident_cross_material += 1;
                }
            }
        }
        assert_eq!(
            coincident_cross_material, 0,
            "mixed-material cell emitted coincident quads on one plane"
        );
    }

    #[test]
    fn q2_observed_supports_consolidate_scale_zero_atoms_within_residual_budget() {
        let path = std::path::Path::new(
            "/mnt/storage/opencode/tmp/pack_q2_rtx/sections/implicate.bin",
        );
        let Ok(bytes) = std::fs::read(path) else {
            return;
        };
        let seed = ImplicateSeed::decode(&bytes).unwrap();
        let expected = seed
            .atoms
            .iter()
            .filter(|atom| {
                atom.provenance == Origin::Observed
                    && atom.scale == 0
                    && atom.observations > 0
                    && !observed_atom_is_open(atom)
                    && atom.position.iter().all(|v| v.is_finite())
            })
            .count();
        let plan = observed_planar_surface_projection_plan(&seed).unwrap();
        assert_eq!(plan.observed_atoms, expected);
        assert!(
            plan.supports < OBSERVED_SURFACE_MAX_PLANES,
            "near-coplanar overlap consolidation must prune supports: {}",
            plan.supports
        );
        assert!(
            plan.residual_fraction() <= OBSERVED_SURFACE_MAX_RESIDUAL_FRACTION,
            "consolidation exceeded residual budget: {} ({} / {})",
            plan.residual_fraction(),
            plan.residual_atoms,
            plan.observed_atoms
        );
        let parity = observed_projection_gate(&seed, &plan.quads).unwrap();
        assert_eq!(parity.observed_atoms, expected);
        assert_eq!(parity.covered_atoms, expected);
        let (coherent, _, _, _) = observed_contact_coherence(&seed, &plan.quads);
        assert!(coherent);
    }

    #[test]
    fn q2_observed_planar_support_residual_meets_gate() {
        let path = std::path::Path::new(
            "/mnt/storage/opencode/truth_closure/controls/q2_console/raw.seed",
        );
        let Ok(bytes) = std::fs::read(path) else {
            return;
        };
        let seed = crate::implicate::ImplicateSeed::decode(&bytes).unwrap();
        let plan = observed_planar_surface_projection_plan(&seed).unwrap();
        assert!(
            plan.supports > 32,
            "support budget must cover more than the old 32 facets, got {}",
            plan.supports
        );
        assert!(
            plan.residual_fraction() <= OBSERVED_SURFACE_MAX_RESIDUAL_FRACTION,
            "residual fraction {} ({} / {}) supports {}",
            plan.residual_fraction(),
            plan.residual_atoms,
            plan.observed_atoms,
            plan.supports
        );
    }

    #[test]
    fn observed_contact_patches_are_spatially_bounded_and_preserve_gaps() {
        let (mut seed, material) = observed_projection_seed();
        // Clear the base four atoms' coplanar chain by using distant points:
        // two short chains separated by a gap larger than max_patch_span.
        seed.bounds = SeedBounds::new([-2.0, -2.0, -2.0], [8.0, 2.0, 2.0]).unwrap();
        seed.atoms.clear();
        let mut add = |x: f32, y: f32| {
            seed.push_atom(SeedAtom {
                position: [x, y, 1.0],
                plane: SeedPlane::new([0.0, 0.0, 1.0], -1.0, 1.0, 0.0).unwrap(),
                distinction: [0.8, 0.4, 0.2, 0.8],
                heat: SeedHeat::new(0.7, 0.5, 0.2, 0.4).unwrap(),
                scale: 0,
                material,
                provenance: Origin::Observed,
                observations: 3,
                residual: 0.01,
            })
            .unwrap();
        };
        // Long chain of 7 atoms at 0.4 m spacing (2.4 m overall) must split
        // into bounded patches, while an isolated pair across a 2.6 m gap
        // stays a separate patch (opening preserved).
        for i in 0..7 {
            add(i as f32 * 0.4, 0.0);
        }
        add(5.0, 0.0);
        add(5.2, 0.0);
        let quads = observed_contact_projection_plan(&seed).unwrap();
        let max_span = (seed.support_cell * OBSERVED_PATCH_MAX_SPAN_CELLS).max(1.0);
        assert!(quads.len() >= 3, "expected bounded split patches, got {}", quads.len());
        for quad in &quads {
            let c = quad.corners;
            let mut min_c = [f32::INFINITY; 3];
            let mut max_c = [f32::NEG_INFINITY; 3];
            for corner in c {
                for axis in 0..3 {
                    min_c[axis] = min_c[axis].min(corner[axis]);
                    max_c[axis] = max_c[axis].max(corner[axis]);
                }
            }
            let diagonal = (0..3)
                .map(|axis| {
                    let extent = max_c[axis] - min_c[axis];
                    extent * extent
                })
                .sum::<f32>()
                .sqrt();
            // Padding adds at most 2 * pad per axis (pad = support_cell*0.25).
            let tolerance = max_span + seed.support_cell;
            assert!(
                diagonal <= tolerance,
                "patch diagonal {diagonal} exceeds bounded span {tolerance}"
            );
        }
        let parity = observed_projection_gate(&seed, &quads).unwrap();
        assert_eq!(parity.covered_atoms, 9);
    }

    #[test]
    fn seed_biome_drives_inferred_closure_and_changes_with_biome_invariants() {
        let mut seed = test_seed();
        let wood = 0u16;
        seed.rooms.push(SeedRoom {
            wall: wood,
            accent: wood,
            floor: wood,
            ceiling: wood,
            weight: 1.0,
            width_scale: 1.0,
            depth_scale: 1.0,
            height_scale: 1.0,
            opening_share: 0.2,
            neighbors: [u16::MAX; 4],
        });
        seed.features.push(SeedFeature {
            room: 0,
            support: 1,
            material: wood,
            anchor: [0.0, 0.5],
            half_extent: [0.1, 0.15],
            emission: 0.0,
            weight: 0.5,
            provenance: ProvenanceRecord::inferred_closure(0),
        });
        let biome = crate::implicate::SeedBiome::from_implicate(&seed, [4u8; 32]).unwrap();
        seed.biome = Some(biome);
        let origin = [-1.0, -1.0, -1.0];
        let high = [8.0, 4.0, 8.0];
        let options = UnfoldOptions {
            observed_projection: false,
            ..UnfoldOptions::default()
        };
        let frame = derive_seed_frame(&seed, options, origin, high);
        let base = inferred_surface_closure(&seed, options, &frame);
        assert_eq!(base, inferred_surface_closure(&seed, options, &frame));
        let mut changed = seed.clone();
        changed.biome.as_mut().unwrap().regions[0].aperture = 0.58;
        changed.biome.as_mut().unwrap().regions[0].extent = [1.3, 0.8, 1.15];
        let changed_quads = inferred_surface_closure(&changed, options, &frame);
        assert!(!base.is_empty());
        assert_ne!(base, changed_quads);
    }

    #[test]
    fn c5_biome_contact_order_projects_through_inferred_closure() {
        let mut seed = feature_closure_seed();
        let mat_b = seed
            .push_material(SeedMaterial {
                albedo: [0.25, 0.55, 0.3],
                roughness: 0.7,
                form: 0,
                weight: 1.0,
            })
            .unwrap();
        let mat_c = seed
            .push_material(SeedMaterial {
                albedo: [0.55, 0.3, 0.25],
                roughness: 0.7,
                form: 0,
                weight: 1.0,
            })
            .unwrap();
        let base_room = seed.rooms[0];
        seed.rooms = vec![
            SeedRoom {
                wall: base_room.wall,
                accent: base_room.accent,
                floor: base_room.floor,
                ceiling: base_room.ceiling,
                weight: 0.5,
                width_scale: 1.0,
                depth_scale: 1.0,
                height_scale: 1.0,
                opening_share: 0.12,
                neighbors: [1, u16::MAX, u16::MAX, u16::MAX],
            },
            SeedRoom {
                wall: mat_b,
                accent: mat_b,
                floor: mat_b,
                ceiling: base_room.ceiling,
                weight: 0.3,
                width_scale: 1.1,
                depth_scale: 0.95,
                height_scale: 1.05,
                opening_share: 0.2,
                neighbors: [0, 2, u16::MAX, u16::MAX],
            },
            SeedRoom {
                wall: mat_c,
                accent: mat_c,
                floor: mat_c,
                ceiling: base_room.ceiling,
                weight: 0.2,
                width_scale: 0.9,
                depth_scale: 1.08,
                height_scale: 0.95,
                opening_share: 0.28,
                neighbors: [1, u16::MAX, u16::MAX, u16::MAX],
            },
        ];
        seed.biome = Some(crate::implicate::SeedBiome::from_implicate(&seed, [5u8; 32]).unwrap());
        let origin = [-1.0, -1.0, -1.0];
        let high = [8.0, 4.0, 8.0];
        let options = UnfoldOptions {
            observed_projection: false,
            ..UnfoldOptions::default()
        };
        let frame = derive_seed_frame(&seed, options, origin, high);
        let closure = inferred_surface_closure(&seed, options, &frame);
        assert!(!closure.is_empty());
        let floor_materials: std::collections::BTreeSet<u16> = closure
            .iter()
            .filter(|q| q.role == 1)
            .map(|q| q.material)
            .collect();
        assert!(floor_materials.len() >= 2, "biome rooms must reach chambers: {floor_materials:?}");
        // Changing the observed contact order changes the unfolded chamber
        // sequence (global biome order, not a repeated palette/room grammar).
        let mut reordered = seed.clone();
        let regions = &mut reordered.biome.as_mut().unwrap().regions;
        regions[1].contact = [2, 0, u16::MAX, u16::MAX];
        regions[0].contact = [2, 1, u16::MAX, u16::MAX];
        let changed = inferred_surface_closure(&reordered, options, &frame);
        assert_ne!(closure, changed);
    }

    #[test]
    fn biome_continuation_projects_contact_order_and_rejects_periodic_grammar() {
        let mut seed = feature_closure_seed();
        let m1 = seed
            .push_material(SeedMaterial {
                albedo: [0.2, 0.5, 0.3],
                roughness: 0.7,
                form: 0,
                weight: 1.0,
            })
            .unwrap();
        let m2 = seed
            .push_material(SeedMaterial {
                albedo: [0.5, 0.3, 0.2],
                roughness: 0.7,
                form: 0,
                weight: 1.0,
            })
            .unwrap();
        let base = seed.rooms[0];
        seed.rooms = vec![
            SeedRoom {
                wall: base.wall,
                accent: base.accent,
                floor: base.floor,
                ceiling: base.ceiling,
                weight: 0.5,
                width_scale: 1.0,
                depth_scale: 1.0,
                height_scale: 1.0,
                opening_share: 0.12,
                neighbors: [1, 2, u16::MAX, u16::MAX],
            },
            SeedRoom {
                wall: m1,
                accent: m1,
                floor: base.floor,
                ceiling: base.ceiling,
                weight: 0.3,
                width_scale: 1.1,
                depth_scale: 0.95,
                height_scale: 1.05,
                opening_share: 0.2,
                neighbors: [0, 2, u16::MAX, u16::MAX],
            },
            SeedRoom {
                wall: m2,
                accent: m2,
                floor: base.floor,
                ceiling: base.ceiling,
                weight: 0.2,
                width_scale: 0.9,
                depth_scale: 1.08,
                height_scale: 0.95,
                opening_share: 0.28,
                neighbors: [0, 1, u16::MAX, u16::MAX],
            },
        ];
        seed.biome = Some(crate::implicate::SeedBiome::from_implicate(&seed, [5u8; 32]).unwrap());
        let report = biome_continuation_report(&seed, -32, 64).unwrap();
        assert_eq!(report.regions, 3);
        assert_eq!(report.distinct_regions, 3, "held-out bays visit every source region");
        assert_eq!(report.contact_breaks, 0, "every transition follows the contact graph");
        assert!(report.contact_followed > 60);
        assert!(report.transitions > 20);
        assert!(report.max_run <= 4, "no repeated single-region room block: {}", report.max_run);
        assert_eq!(report.period, None, "not a periodic room grammar");
        // Every adjacent pair is an observed contact-matrix edge.
        for pair in report.sequence.windows(2) {
            let (a, b) = (pair[0] as usize, pair[1] as usize);
            if a != b {
                assert!(
                    report.region_contacts[a].contains(&(b as u16))
                        || report.region_contacts[b].contains(&(a as u16)),
                    "transition {a}->{b} must be an observed contact"
                );
            }
        }
        // Video-swap control: only the source digest changes; observed biome
        // regions/contacts stay identical while inferred continuation changes.
        let mut swapped = seed.clone();
        swapped.source_digest[0] ^= 0x5a;
        let swapped_report = biome_continuation_report(&swapped, -32, 64).unwrap();
        assert_eq!(report.region_materials, swapped_report.region_materials);
        assert_eq!(report.region_contacts, swapped_report.region_contacts);
        assert_ne!(report.sequence, swapped_report.sequence);
        assert_ne!(report.layout_digest, swapped_report.layout_digest);
        // Contact topology is authoritative: removing the 0-2 edge changes
        // the projected chamber order (a path 0-1-2, not the triangle).
        let mut reordered = seed.clone();
        reordered.biome.as_mut().unwrap().regions[0].contact = [1, u16::MAX, u16::MAX, u16::MAX];
        reordered.biome.as_mut().unwrap().regions[1].contact = [0, 2, u16::MAX, u16::MAX];
        reordered.biome.as_mut().unwrap().regions[2].contact = [1, u16::MAX, u16::MAX, u16::MAX];
        let reordered_report = biome_continuation_report(&reordered, -32, 64).unwrap();
        assert_ne!(report.sequence, reordered_report.sequence);
    }

    #[test]
    fn surface_form_descriptor_maps_observed_panel_wall() {
        use crate::surface_form::material_form_descriptor;
        assert_eq!(
            material_form_descriptor(crate::observed_level::MATERIAL_FORM_PANEL),
            ARCH_FORM_WALL_PANEL
        );
        assert_eq!(
            material_form_descriptor(crate::observed_level::MATERIAL_FORM_DOOR),
            ARCH_FORM_DOOR
        );
        assert_eq!(material_form_descriptor(0), ARCH_FORM_WALL_MASONRY);
        assert_ne!(ARCH_FORM_DOOR, ARCH_FORM_WALL_PANEL);
        assert_ne!(ARCH_FORM_DOOR, ARCH_FORM_WALL_MASONRY);
        // Carrier-specific descriptors are explicit data values, not role lookups.
        for descriptor in [
            ARCH_FORM_DECAL,
            ARCH_FORM_SCREEN,
            ARCH_FORM_RIB,
            ARCH_FORM_ACCENT,
            ARCH_FORM_VENT,
            ARCH_FORM_MACHINE,
        ] {
            assert!(crate::surface_form::surface_form_prior(descriptor).is_some());
        }
    }

    #[test]
    fn observed_door_form_projects_to_explicit_descriptor_and_keeps_roughness() {
        let bounds = SeedBounds::new([-2.0; 3], [2.0; 3]).unwrap();
        let mut seed = ImplicateSeed::new(0.25, bounds, 1, [7u8; 32]).unwrap();
        let material = seed
            .push_material(SeedMaterial {
                albedo: [0.42, 0.42, 0.42],
                roughness: 0.41,
                form: crate::observed_level::MATERIAL_FORM_DOOR,
                weight: 1.0,
            })
            .unwrap();
        for (x, y) in [(0.0, 0.0), (0.5, 0.0), (0.0, 0.5), (0.5, 0.5)] {
            seed.push_atom(SeedAtom {
                position: [x, y, 1.0],
                plane: SeedPlane::new([0.0, 0.0, 1.0], -1.0, 1.0, 0.0).unwrap(),
                distinction: [0.8, 0.4, 0.2, 0.8],
                heat: SeedHeat::new(0.7, 0.5, 0.2, 0.4).unwrap(),
                scale: 0,
                material,
                provenance: Origin::Observed,
                observations: 3,
                residual: 0.01,
            })
            .unwrap();
        }
        let quads = observed_contact_projection_plan(&seed).unwrap();
        assert_eq!(quads.len(), 1);
        assert_eq!(quads[0].role, 10);
        assert_eq!(quads[0].form, ARCH_FORM_DOOR);
        assert!((quads[0].roughness - 0.41).abs() < 1.0e-6);
        assert_eq!(quads[0].provenance.origin, Origin::Observed);
        assert_eq!(quads[0].provenance.producer, ProducerRelation::SeedContact);

        // The observed feature carrier path keeps the same door descriptor
        // instead of overwriting it with a generic decal form.
        let mut feature_seed = feature_closure_seed();
        let door = feature_seed
            .push_material(SeedMaterial {
                albedo: [0.42, 0.42, 0.42],
                roughness: 0.41,
                form: crate::observed_level::MATERIAL_FORM_DOOR,
                weight: 1.0,
            })
            .unwrap();
        feature_seed.features.clear();
        feature_seed.features.push(SeedFeature {
            room: 0,
            support: 1,
            material: door,
            anchor: [0.0, 0.5],
            half_extent: [0.08, 0.18],
            emission: 0.0,
            weight: 1.0,
            provenance: ProvenanceRecord::new(
                Origin::Observed,
                ProducerRelation::ObservedEvidence,
                0,
            ),
        });
        let feature_quads = observed_feature_projection_plan(&feature_seed).unwrap();
        assert_eq!(feature_quads.len(), 1);
        assert_eq!(feature_quads[0].role, 6);
        assert_eq!(feature_quads[0].form, ARCH_FORM_DOOR);
        assert_ne!(feature_quads[0].form, ARCH_FORM_DECAL);
        assert!((feature_quads[0].roughness - 0.41).abs() < 1.0e-6);
        observed_feature_projection_gate(&feature_seed, &feature_quads).unwrap();
    }

    #[test]
    fn inferred_closure_masonry_uses_lintels_and_no_industrial_dressing() {
        let seed = feature_closure_seed();
        let mut options = UnfoldOptions {
            observed_projection: false,
            ..UnfoldOptions::default()
        };
        options.arch_fit.half_width = Some(3.2);
        let origin = [-1.0, -1.0, -1.0];
        let high = [8.0, 4.0, 8.0];
        let frame = derive_seed_frame(&seed, options, origin, high);
        let closure = inferred_surface_closure(&seed, options, &frame);
        assert!(!closure.is_empty());
        // Stone/wood material-form worlds carry no industrial consoles,
        // screens, vents or sloped arch intrados; openings are post-and-lintel.
        assert!(!closure.iter().any(|q| q.role == 13));
        assert!(!closure.iter().any(|q| q.role == 16 || q.role == 17));
        // No sloped arch-intrados faces (beam/lintel undersides stay flat).
        let sloped: Vec<_> = closure
            .iter()
            .filter(|q| {
                q.role == 14 && q.normal[1].abs() > 0.08 && q.normal[1].abs() < 0.92
            })
            .map(|q| (q.normal, q.corners[0], q.material))
            .collect();
        assert!(sloped.is_empty(), "sloped role-14 quads: {sloped:?}");
        // Feature-driven banners/pilasters/plinth still dress the masonry room.
        assert!(closure.iter().any(|q| q.role == 15 && q.form == ARCH_FORM_ACCENT));
    }

    #[test]
    fn inferred_closure_builds_seed_feature_driven_machinery_forms() {
        let mut seed = feature_closure_seed();
        for material in &mut seed.materials {
            material.form = crate::observed_level::MATERIAL_FORM_PANEL;
        }
        seed.features.push(SeedFeature {
            room: 0,
            support: 0,
            material: 0,
            anchor: [0.15, 0.32],
            half_extent: [0.08, 0.06],
            emission: 0.0,
            weight: 1.0,
            provenance: ProvenanceRecord::inferred_closure(0),
        });
        let options = UnfoldOptions {
            observed_projection: false,
            ..UnfoldOptions::default()
        };
        let origin = [-1.0, -1.0, -1.0];
        let high = [8.0, 4.0, 8.0];
        let frame = derive_seed_frame(&seed, options, origin, high);
        let closure = inferred_surface_closure(&seed, options, &frame);
        assert!(closure.iter().any(|q| q.role == 17 && q.form == ARCH_FORM_MACHINE));
        assert!(closure.iter().any(|q| q.role == 13 && q.form == ARCH_FORM_SCREEN));
        assert!(
            !closure.iter().any(|q| q.role == 16),
            "template vent branch must be deleted"
        );
        // Feature-driven closure: moving the observed floor feature anchor
        // changes machinery placement rather than a fixed template.
        let mut moved = seed.clone();
        if let Some(feature) = moved.features.iter_mut().find(|feature| feature.support == 0) {
            feature.anchor = [-0.25, 0.25];
        }
        let moved_closure = inferred_surface_closure(&moved, options, &frame);
        assert_ne!(closure, moved_closure);
        assert!(moved_closure.iter().all(|q| q.provenance.origin == Origin::Inferred
            && q.provenance.producer == ProducerRelation::InferredClosure));
    }

    #[test]
    fn ceiling_band_heuristic_never_overrides_observed_ceiling() {
        let mut seed = topology_seed();
        seed.features.push(SeedFeature {
            room: 0,
            support: 2,
            anchor: [0.0, 0.5],
            half_extent: [0.1, 0.1],
            material: 0,
            weight: 0.5,
            emission: 0.0,
            provenance: ProvenanceRecord::new(
                Origin::Observed,
                ProducerRelation::ObservedEvidence,
                0,
            ),
        });
        if let Some(biome) = seed.biome.as_mut() {
            for region in &mut biome.regions {
                if let Some(detail) = region.detail.as_mut() {
                    detail.ceiling_openness = 1.0;
                    detail.sky_openness = 0.0;
                }
            }
            for contact in &mut biome.contacts {
                if let Some(detail) = contact.detail.as_mut() {
                    detail.open_sky_share = 0.0;
                }
            }
        }
        let options = UnfoldOptions {
            observed_projection: false,
            ..UnfoldOptions::default()
        };
        let origin = [-1.0, -1.0, -1.0];
        let high = [8.0, 4.0, 8.0];
        let frame = derive_seed_frame(&seed, options, origin, high);
        assert!(frame.has_ceiling, "fixture frame has an observed ceiling");
        let plan = region_complex_plan_for_frame(&seed, &frame).expect("plan");
        assert!(
            plan.nodes.iter().all(|node| node.has_ceiling && !node.sky),
            "screen-space ceiling heuristic must not remove observed roofs"
        );
        assert!(plan.edges.iter().all(|edge| edge.portal_kind != 1));
    }

    #[test]
    fn measured_lamp_color_preserves_brightness_and_follows_node_chroma() {
        let seed = feature_closure_seed();
        let options = UnfoldOptions {
            observed_projection: false,
            ..UnfoldOptions::default()
        };
        let frame = derive_seed_frame(&seed, options, [-1.0; 3], [8.0, 4.0, 8.0]);
        let plan = region_complex_plan_for_frame(&seed, &frame).expect("plan");
        let node = &plan.nodes[0];
        let base = seed_lamp_color(&seed);
        let luma = |c: [f32; 3]| 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
        let color = measured_lamp_color(&seed, node);
        assert!((luma(color) - luma(base)).abs() < 1.0e-3);
        assert!(color.iter().all(|v| v.is_finite() && (0.0..=1.0).contains(v)));
        let mut tinted = seed.clone();
        if let Some(material) = tinted.materials.get_mut(0) {
            material.albedo = [0.55, 0.40, 0.30];
        }
        let tinted_color = measured_lamp_color(&tinted, node);
        assert_ne!(color, tinted_color);
        assert!((luma(tinted_color) - luma(seed_lamp_color(&tinted))).abs() < 1.0e-3);
    }

    #[test]
    fn measured_region_luma_factors_follow_weighted_world_light() {
        let mut seed = feature_closure_seed();
        let second_room = seed.rooms[0].clone();
        seed.rooms.push(second_room);
        seed.biome = Some(crate::implicate::SeedBiome::from_implicate(&seed, [5u8; 32]).unwrap());
        let observed = ProvenanceRecord::new(
            Origin::Observed,
            ProducerRelation::ObservedEvidence,
            0,
        );
        let make_detail = |light: [f32; 2], materials: [u16; 4]| {
            crate::implicate::BiomeRegionDetail {
                openness: 0.1,
                ceiling_openness: 0.0,
                sky_openness: 0.0,
                portal_width: 0.2,
                portal_height: 0.3,
                portal_offset: 0.0,
                aspect: 1.0,
                confidence: 0.8,
                support_count: 4,
                contact_weights: [0.0; 4],
                forms: [0, 0, 0, 0],
                support_materials: [materials[2], materials[0], materials[3]],
                floor_level: None,
                ceiling_level: None,
                measured_light: light,
                features_by_support: [0, 0, 0],
                max_feature_emission: 0.0,
                plane_family: [0.0, 0.0, 1.0],
                provenance: observed,
                support_radiance: [None; 3],
                support_spatial: [None; 3],
                support_frames: [None; 3],
            }
        };
        let biome = seed.biome.as_mut().unwrap();
        assert!(biome.regions.len() >= 2);
        biome.regions[0].weight = 0.75;
        biome.regions[0].detail = Some(make_detail([0.3, 0.1], biome.regions[0].materials));
        biome.regions[1].weight = 0.25;
        biome.regions[1].detail = Some(make_detail([0.1, 0.1], biome.regions[1].materials));
        let factors = measured_region_luma_factors(&seed);
        assert!((factors[0] - 1.2).abs() < 1.0e-3, "bright factor {}", factors[0]);
        assert!((factors[1] - 0.4).abs() < 1.0e-3, "dark factor {}", factors[1]);
        let mut closure = inferred_surface_closure(&seed, UnfoldOptions::default(), &derive_seed_frame(&seed, UnfoldOptions::default(), [-1.0; 3], [8.0, 4.0, 8.0]));
        let original: Vec<[f32; 3]> = closure.iter().map(|q| q.color).collect();
        scale_inferred_luminance(&mut closure, 2.0);
        for (before, after) in original.iter().zip(&closure) {
            if after.role == 8 || after.emission > 0.0 {
                assert_eq!(after.color, *before, "lamps keep flux");
            } else {
                let expected = [
                    (before[0] * 2.0).clamp(0.0, 1.0),
                    (before[1] * 2.0).clamp(0.0, 1.0),
                    (before[2] * 2.0).clamp(0.0, 1.0),
                ];
                for axis in 0..3 {
                    assert!((after.color[axis] - expected[axis]).abs() < 1.0e-5);
                }
            }
        }
    }

    #[test]
    fn measured_node_closure_keeps_seed_feature_driven_dressing() {
        let mut seed = feature_closure_seed();
        for material in &mut seed.materials {
            material.form = crate::observed_level::MATERIAL_FORM_PANEL;
        }
        // Add a floor feature so the panel console-bank law is driven by the
        // seed's own feature anchors rather than the legacy template fallback.
        seed.features.push(SeedFeature {
            room: 0,
            support: 0,
            material: 0,
            anchor: [0.15, 0.32],
            half_extent: [0.08, 0.06],
            emission: 0.0,
            weight: 1.0,
            provenance: ProvenanceRecord::inferred_closure(0),
        });
        seed.biome = Some(crate::implicate::SeedBiome::from_implicate(&seed, [9u8; 32]).unwrap());
        let measured = MeasuredRadiance {
            mean_rgb: [0.41, 0.43, 0.31],
            luma_mean: 0.42,
            luma_std: 0.14,
            samples: 256,
        };
        let measured_spatial = SpatialFormStats {
            band_energy: [0.13, 0.21, 0.30, 0.36],
            orientation_anisotropy: 0.03,
            edge_density: 0.024,
            contrast: 0.098,
            periodicity_scale: 0.62,
            component_size_mean: 0.02,
            relief: 0.25,
            roughness: 0.44,
        };
        let observed = ProvenanceRecord::new(
            Origin::Observed,
            ProducerRelation::ObservedEvidence,
            0,
        );
        if let Some(biome) = seed.biome.as_mut() {
            for region in &mut biome.regions {
                let materials = region.materials;
                region.detail = Some(crate::implicate::BiomeRegionDetail {
                    openness: region.aperture.clamp(0.0, 1.0),
                    ceiling_openness: 0.0,
                    sky_openness: 0.0,
                    portal_width: 0.2,
                    portal_height: 0.3,
                    portal_offset: 0.0,
                    aspect: 1.0,
                    confidence: 0.8,
                    support_count: 4,
                    contact_weights: [0.5; 4],
                    forms: [0, 9, 0, 0],
                    support_materials: [materials[2], materials[0], materials[3]],
                    floor_level: None,
                    ceiling_level: None,
                    measured_light: [0.3, 0.5],
                    features_by_support: [1, 1, 0],
                    max_feature_emission: 0.2,
                    plane_family: [0.0, 0.0, 1.0],
                    provenance: observed,
                    support_radiance: [Some(measured), Some(measured), Some(measured)],
                    support_spatial: [Some(measured_spatial); 3],
                    support_frames: [None; 3],
                });
            }
        }
        let options = UnfoldOptions {
            observed_projection: false,
            ..UnfoldOptions::default()
        };
        let origin = [-1.0, -1.0, -1.0];
        let high = [8.0, 4.0, 8.0];
        let frame = derive_seed_frame(&seed, options, origin, high);
        let plan = region_complex_plan_for_frame(&seed, &frame).expect("plan");
        assert!(
            plan.nodes
                .iter()
                .all(|node| node.support_radiance.iter().any(Option::is_some)),
            "plan nodes must carry measured support radiance"
        );
        assert!(
            plan.nodes
                .iter()
                .all(|node| node.support_spatial.iter().all(|s| *s == Some(measured_spatial))),
            "plan nodes must carry measured support spatial form"
        );
        let closure = inferred_surface_closure(&seed, options, &frame);
        assert!(
            closure
                .iter()
                .all(|quad| quad.spatial == Some(measured_spatial)),
            "inferred closure carriers must inherit measured support spatial form"
        );
        assert!(
            closure.iter().any(|q| q.role == 17 && q.form == ARCH_FORM_MACHINE),
            "measured node closure must keep seed-feature-driven machinery"
        );
        assert!(
            closure.iter().any(|q| q.role == 13),
            "measured node wall/floor features drive console screens"
        );
        let mut bare = seed.clone();
        bare.features.retain(|feature| feature.support == 2);
        let bare_closure = inferred_surface_closure(&bare, options, &frame);
        assert!(
            !bare_closure.iter().any(|q| q.role == 13 || q.role == 17),
            "measured node without wall/floor features must not fabricate template machinery"
        );
    }

    #[test]
    fn inferred_closure_dressing_uses_seed_materials_and_inferred_provenance() {
        let mut seed = feature_closure_seed();
        for material in &mut seed.materials {
            material.form = crate::observed_level::MATERIAL_FORM_PANEL;
        }
        seed.features.push(SeedFeature {
            room: 0,
            support: 0,
            material: 0,
            anchor: [0.15, 0.32],
            half_extent: [0.08, 0.06],
            emission: 0.0,
            weight: 1.0,
            provenance: ProvenanceRecord::inferred_closure(0),
        });
        let mut options = UnfoldOptions {
            observed_projection: false,
            ..UnfoldOptions::default()
        };
        options.arch_fit.half_width = Some(3.2);
        let origin = [-1.0, -1.0, -1.0];
        let high = [8.0, 4.0, 8.0];
        let frame = derive_seed_frame(&seed, options, origin, high);
        let closure = inferred_surface_closure(&seed, options, &frame);
        assert!(closure.iter().all(|quad| {
            quad.provenance.origin == Origin::Inferred
                && quad.provenance.producer == ProducerRelation::InferredClosure
                && quad.provenance.validate().is_ok()
                && (quad.material as usize) < seed.materials.len()
        }));
        let screens: Vec<_> = closure.iter().filter(|q| q.role == 13).collect();
        assert!(!screens.is_empty(), "feature-driven closure dresses screens");
        assert!(screens.iter().all(|q| q.emission > 0.0 && q.form == ARCH_FORM_SCREEN));
        assert!(closure.iter().any(|q| q.role == 14 && q.form == ARCH_FORM_RIB));
        assert!(closure.iter().any(|q| q.role == 15 && q.form == ARCH_FORM_ACCENT));
        assert!(
            !closure.iter().any(|q| q.role == 16),
            "template vents must be deleted from all seeds"
        );
    }

    #[test]
    fn chamber_specs_are_pure_biome_transition_plans_with_headroom_and_owned_features() {
        let mut seed = feature_closure_seed();
        let material = seed.rooms[0].wall;
        seed.rooms[0].weight = 0.5;
        seed.rooms[0].width_scale = 0.9;
        seed.rooms[0].depth_scale = 1.1;
        seed.rooms[0].height_scale = 0.95;
        seed.rooms[0].neighbors = [1, u16::MAX, u16::MAX, u16::MAX];
        seed.rooms.push(SeedRoom {
            wall: material,
            accent: material,
            floor: material,
            ceiling: material,
            weight: 0.5,
            width_scale: 1.15,
            depth_scale: 0.9,
            height_scale: 1.1,
            opening_share: 0.28,
            neighbors: [0, u16::MAX, u16::MAX, u16::MAX],
        });
        seed.features.push(SeedFeature {
            room: 1,
            support: 1,
            material,
            anchor: [0.12, 0.55],
            half_extent: [0.06, 0.10],
            emission: 0.0,
            weight: 1.0,
            provenance: ProvenanceRecord::inferred_closure(0),
        });
        seed.biome = Some(crate::implicate::SeedBiome::from_implicate(&seed, [9u8; 32]).unwrap());
        let options = UnfoldOptions {
            observed_projection: false,
            ..UnfoldOptions::default()
        };
        let origin = [-1.0, -1.0, -1.0];
        let high = [8.0, 4.0, 8.0];
        let specs = chamber_specs(&seed, options, origin, high);
        assert!(specs.len() >= 2, "closure spans multiple chambers");
        assert!(specs.iter().any(|spec| spec.portal.is_some()));
        for spec in &specs {
            assert!(spec.width > 0.0 && spec.length > 0.0 && spec.height > 0.0);
            assert!(spec.openness >= 0.0 && spec.openness <= 1.0);
            assert!(spec.material_form == seed.materials[spec.wall as usize].form);
            assert!(spec.features.iter().all(|&index| {
                seed.features[index].room as usize == spec.region
            }));
            if let Some(portal) = spec.portal {
                if !portal.is_open {
                    assert!(
                        portal.door_top - spec.floor_y >= 2.35 - 1.0e-3,
                        "portal lacks observer headroom: {}",
                        portal.door_top - spec.floor_y
                    );
                }
                assert!(portal.partition_top >= portal.door_top);
            }
        }
        for spec in &specs {
            let expected: Vec<usize> = seed
                .features
                .iter()
                .enumerate()
                .filter(|(_, feature)| feature.room as usize == spec.region)
                .map(|(index, _)| index)
                .collect();
            assert_eq!(spec.features, expected, "feature ownership follows the biome region");
        }
        assert!(specs.iter().any(|spec| spec.region == 1 && spec.features.len() == 1));
        assert!(specs.iter().any(|spec| spec.region == 0 && spec.features.len() == 2));
        // Biome invariants drive the specs: changing a region extent changes
        // derived dimensions, so the closure plan follows the biome seed.
        let mut changed = seed.clone();
        changed.biome.as_mut().unwrap().regions[0].extent = [1.3, 1.0, 1.3];
        let changed_specs = chamber_specs(&changed, options, origin, high);
        assert_ne!(specs, changed_specs);
        let frame = derive_seed_frame(&seed, options, origin, high);
        let (quads, emitted, report) =
            inferred_surface_closure_with_features(&seed, options, &frame, true);
        assert_eq!(report.chambers.len(), specs.len());
        let expected_emitted: usize = report
            .chambers
            .iter()
            .map(|chamber| chamber.feature_count)
            .sum();
        assert_eq!(emitted, expected_emitted);
        assert!(emitted > 0 && !quads.is_empty());
        assert_eq!(
            report.chambers.iter().map(|c| c.k).collect::<Vec<_>>(),
            specs.iter().map(|s| s.k).collect::<Vec<_>>()
        );
        assert!(report.chambers.iter().all(|c| c.openness >= 0.0));
    }

    #[test]
    fn feature_relief_carriers_are_inferred_and_surface_attached() {
        let seed = feature_closure_seed();
        let mut out = Vec::new();
        closure_relief_frame(
            &mut out,
            &seed,
            [0.2, 1.5, 0.5],
            [0.2, 1.5, 0.45],
            [0.0, 0.0, 1.0],
            [0.0, 1.0, 0.0],
            0.22,
            0.30,
            0,
            15,
        );
        assert_eq!(out.len(), 4, "relief carrier emits four side quads");
        for quad in &out {
            assert_eq!(quad.role, 15);
            assert_eq!(quad.emission, 0.0);
            assert_eq!(quad.provenance.origin, Origin::Inferred);
            assert_eq!(quad.provenance.producer, ProducerRelation::InferredClosure);
            assert!(quad.provenance.validate().is_ok());
            // Side normals are perpendicular to the feature normal (no flat
            // coplanar duplicate of the decal face).
            assert!(quad.normal[2].abs() < 0.2);
        }
        // Full closure emits decal features plus their relief carriers, and
        // the emitted feature count matches the owned feature records.
        let options = UnfoldOptions {
            observed_projection: false,
            ..UnfoldOptions::default()
        };
        let origin = [-1.0, -1.0, -1.0];
        let high = [8.0, 4.0, 8.0];
        let frame = derive_seed_frame(&seed, options, origin, high);
        let (quads, emitted, report) =
            inferred_surface_closure_with_features(&seed, options, &frame, true);
        assert_eq!(
            emitted,
            report.chambers.iter().map(|c| c.feature_count).sum::<usize>(),
            "every owned feature emits on its own chamber"
        );
        assert!(emitted >= 2, "both seed features emit in the repeated motif");
        let decals = quads.iter().filter(|q| q.role == 6).count();
        assert!(decals >= 1, "non-luminaire wall feature decal present");
        assert!(quads.iter().any(|q| q.role == 15 && q.emission == 0.0));
    }


    #[test]
    fn route_report_matches_closure_order_and_biome_coverage() {
        let mut seed = feature_closure_seed();
        let material = seed.rooms[0].wall;
        seed.rooms[0].weight = 0.5;
        seed.rooms[0].neighbors = [1, u16::MAX, u16::MAX, u16::MAX];
        seed.rooms.push(SeedRoom {
            wall: material,
            accent: material,
            floor: material,
            ceiling: material,
            weight: 0.5,
            width_scale: 1.15,
            depth_scale: 0.9,
            height_scale: 1.1,
            opening_share: 0.28,
            neighbors: [0, u16::MAX, u16::MAX, u16::MAX],
        });
        seed.biome = Some(crate::implicate::SeedBiome::from_implicate(&seed, [9u8; 32]).unwrap());
        let options = UnfoldOptions {
            observed_projection: false,
            ..UnfoldOptions::default()
        };
        let origin = [-1.0, -1.0, -1.0];
        let high = [8.0, 4.0, 8.0];
        let closure = closure_report(&seed, options, origin, high);
        let route = route_report(&seed, options, origin, high, None);
        assert_eq!(route.schema, "rheo-route-report/1");
        assert_eq!(route.stops.len(), closure.chambers.len());
        assert!(!closure.chambers.is_empty());
        for (stop, chamber) in route.stops.iter().zip(&closure.chambers) {
            assert_eq!(stop.k, chamber.k);
            assert_eq!(stop.region, chamber.region);
            assert_eq!(stop.signature, chamber.signature);
            assert_eq!(stop.style, chamber.style);
            assert_eq!(stop.variant, chamber.variant);
        }
        assert_eq!(
            route.biome_sequence,
            closure.chambers.iter().map(|c| c.region).collect::<Vec<_>>()
        );
        assert!(route.distinct_regions >= 1);
        assert!(route.route_theme_coverage > 0.0);
        assert_eq!(
            route.portal_count,
            route.stops.iter().filter(|s| s.portal_kind.is_some()).count()
        );
        assert_eq!(route.digest.len(), 64);
        assert_eq!(
            route,
            route_report(&seed, options, origin, high, None),
            "route report is deterministic"
        );
    }

    fn topology_seed() -> ImplicateSeed {
        let mut seed = feature_closure_seed();
        seed.biome = None;
        seed.rooms.clear();
        seed.features.clear();
        while seed.materials.len() < 4 {
            let form = match seed.materials.len() {
                1 => 0,
                2 => crate::observed_level::MATERIAL_FORM_PANEL,
                _ => 0,
            };
            let weight = match seed.materials.len() {
                1 => 0.4,
                2 => 0.3,
                _ => 0.2,
            };
            seed.materials.push(SeedMaterial {
                albedo: [0.25 + 0.15 * seed.materials.len() as f32, 0.35, 0.4],
                roughness: 0.7,
                form,
                weight,
            });
        }
        let observed = ProvenanceRecord::new(
            Origin::Observed,
            ProducerRelation::ObservedEvidence,
            0,
        );
        let region_detail = |openness: f32,
                             ceiling_openness: f32,
                             sky_openness: f32,
                             portal_width: f32,
                             portal_height: f32,
                             portal_offset: f32,
                             floor_level: Option<f32>,
                             ceiling_level: Option<f32>,
                             aspect: f32| {
            crate::implicate::BiomeRegionDetail {
                openness,
                ceiling_openness,
                sky_openness,
                portal_width,
                portal_height,
                portal_offset,
                aspect,
                confidence: 0.85,
                support_count: 3,
                contact_weights: [0.8, 0.6, 0.4, 0.2],
                forms: [1, 0, 0, 1],
                support_materials: [0, 0, 0],
                floor_level,
                ceiling_level,
                measured_light: [0.2, 0.3],
                features_by_support: [1, 1, 0],
                max_feature_emission: 0.2,
                plane_family: [0.0, 0.0, 1.0],
                provenance: observed,
                support_radiance: [None; 3],
                support_spatial: [None; 3],
                support_frames: [None; 3],
            }
        };
        let region = |id: u16,
                      materials: [u16; 4],
                      extent: [f32; 3],
                      contact: [u16; 4],
                      form: u32,
                      aperture: f32,
                      detail: crate::implicate::BiomeRegionDetail| {
            crate::implicate::BiomeRegion {
                id,
                materials,
                plane_family: [0.0, 0.0, 1.0],
                extent,
                contact,
                form,
                aperture,
                light: [0.2, 0.3],
                weight: 0.2,
                provenance: Origin::Observed,
                detail: Some(detail),
            }
        };
        let max = u16::MAX;
        seed.biome = Some(crate::implicate::SeedBiome {
            source_digest: [7u8; 32],
            observer_digest: [8u8; 32],
            regions: vec![
                region(0, [0, 1, 3, 0], [0.9, 1.0, 1.0], [1, 2, max, max], 1, 0.10,
                    region_detail(0.10, 0.0, 0.0, 0.20, 0.40, 0.0, None, None, 0.9)),
                region(1, [2, 1, 3, 0], [1.15, 0.9, 1.05], [0, 3, 2, max], 9, 0.22,
                    region_detail(0.22, 0.1, 0.1, 0.35, 0.55, 0.05, None, None, 1.1)),
                region(2, [1, 0, 3, 0], [1.0, 1.1, 1.0], [1, 4, 0, max], 0, 0.18,
                    region_detail(0.18, 0.0, 0.0, 0.30, 0.45, 0.0, None, None, 0.9)),
                region(3, [0, 1, 3, 0], [0.85, 1.0, 0.9], [1, max, max, max], 1, 0.08,
                    region_detail(0.08, 0.0, 0.0, 0.18, 0.35, 0.0, None, None, 0.8)),
                region(4, [2, 1, 3, 0], [1.1, 1.15, 1.1], [2, max, max, max], 9, 0.20,
                    region_detail(0.20, 0.9, 0.9, 0.40, 0.50, 0.0, None, None, 1.0)),
            ],
            contacts: vec![
                crate::implicate::BiomeContact {
                    a: 0, b: 1, aperture: 0.20, transmission: 0.80, weight: 0.8,
                    provenance: Origin::Observed,
                    detail: Some(crate::implicate::BiomeContactDetail {
                        transitions: 3, measured_weight: 0.8, confidence: 0.9,
                        portal_width: 0.25, portal_height: 0.50, portal_offset: 0.0,
                        open_sky_share: 0.0, dihedral: None, level_delta: None, motor: None,
                        provenance: observed,
                    }),
                },
                crate::implicate::BiomeContact {
                    a: 1, b: 2, aperture: 0.22, transmission: 0.78, weight: 0.7,
                    provenance: Origin::Observed,
                    detail: Some(crate::implicate::BiomeContactDetail {
                        transitions: 2, measured_weight: 0.7, confidence: 0.85,
                        portal_width: 0.30, portal_height: 0.45, portal_offset: 0.0,
                        open_sky_share: 0.0, dihedral: Some(1.0), level_delta: None,
                        motor: Some(crate::implicate::BiomeTransitionMotor {
                            rotor: [0.0, 0.0, 0.0, 1.0],
                            translation: [0.0, 0.0, 4.0],
                            scale: 1.0,
                        }),
                        provenance: observed,
                    }),
                },
                crate::implicate::BiomeContact {
                    a: 1, b: 3, aperture: 0.12, transmission: 0.88, weight: 0.4,
                    provenance: Origin::Observed,
                    detail: Some(crate::implicate::BiomeContactDetail {
                        transitions: 1, measured_weight: 0.4, confidence: 0.8,
                        portal_width: 0.18, portal_height: 0.40, portal_offset: 0.0,
                        open_sky_share: 0.0, dihedral: None, level_delta: None, motor: None,
                        provenance: observed,
                    }),
                },
                crate::implicate::BiomeContact {
                    a: 0, b: 2, aperture: 0.16, transmission: 0.84, weight: 0.3,
                    provenance: Origin::Observed,
                    detail: Some(crate::implicate::BiomeContactDetail {
                        transitions: 1, measured_weight: 0.3, confidence: 0.7,
                        portal_width: 0.22, portal_height: 0.42, portal_offset: 0.0,
                        open_sky_share: 0.0, dihedral: None, level_delta: None, motor: None,
                        provenance: observed,
                    }),
                },
                crate::implicate::BiomeContact {
                    a: 2, b: 4, aperture: 0.25, transmission: 0.75, weight: 0.6,
                    provenance: Origin::Observed,
                    detail: Some(crate::implicate::BiomeContactDetail {
                        transitions: 2, measured_weight: 0.6, confidence: 0.8,
                        portal_width: 0.35, portal_height: 0.50, portal_offset: 0.0,
                        open_sky_share: 0.30, dihedral: Some(1.57), level_delta: Some(0.5),
                        motor: None, provenance: observed,
                    }),
                },
            ],
            motors: Vec::new(),
            objects: vec![crate::implicate::BiomeObject {
                region: 1,
                support: 1,
                material: 2,
                anchor: [0.1, 0.5],
                half_extent: [0.05, 0.1],
                emission: 0.2,
                weight: 1.0,
                support_count: 2,
                confidence: 0.8,
                anchor_world: None,
                orientation: None,
                extent_world: None,
                depth: None,
                relief: None,
                attachment: crate::observed_world::ObjectAttachment::Surface,
                temporal: crate::observed_world::TemporalMode::Static,
                lifetime_s: None,
                cadence_hz: None,
                observer_attached: false,
                provenance: observed,
                silhouette: None,
            }],
            world_merge: None,
            frame: None,
        });
        let contacts = [[1u16, 2, max, max], [0, 3, 2, max], [1, 4, 0, max], [1, max, max, max], [2, max, max, max]];
        for (index, region) in seed.biome.as_ref().unwrap().regions.iter().enumerate() {
            seed.rooms.push(SeedRoom {
                wall: region.materials[0],
                accent: region.materials[1],
                floor: region.materials[2],
                ceiling: region.materials[3],
                weight: region.weight,
                width_scale: region.extent[0],
                depth_scale: region.extent[1],
                height_scale: region.extent[2],
                opening_share: region.aperture,
                neighbors: contacts[index],
            });
        }
        for (room, support) in [(0u16, 0u16), (1, 1), (2, 0), (3, 1), (4, 1)] {
            seed.features.push(SeedFeature {
                room,
                support,
                material: seed.biome.as_ref().unwrap().regions[room as usize].materials[0],
                anchor: [0.05, 0.5],
                half_extent: [0.06, 0.10],
                emission: 0.0,
                weight: 0.8,
                provenance: observed,
            });
        }
        seed
    }

    #[test]
    fn plan_region_dims_calibrates_height_cv_without_moving_framing() {
        let seed = topology_seed();
        let options = UnfoldOptions {
            observed_projection: false,
            ..UnfoldOptions::default()
        };
        let origin = [-1.0, -1.0, -1.0];
        let high = [8.0, 4.0, 8.0];
        let frame = derive_seed_frame(&seed, options, origin, high);
        let inputs = plan_region_inputs(&seed, &frame);
        let base: Vec<(f32, f32, f32)> = inputs
            .iter()
            .map(|input| region_dims(input, &frame))
            .collect();
        let tuned = plan_region_dims(&inputs, &frame);
        assert_eq!(base.len(), tuned.len());
        let mean = |values: &[f32]| values.iter().sum::<f32>() / values.len().max(1) as f32;
        let cv = |values: &[f32]| {
            let m = mean(values);
            (values.iter().map(|v| (v - m).powi(2)).sum::<f32>() / values.len().max(1) as f32)
                .sqrt()
                / m.max(1.0e-6)
        };
        let base_h: Vec<f32> = base.iter().map(|d| d.2).collect();
        let tuned_h: Vec<f32> = tuned.iter().map(|d| d.2).collect();
        let measured_h: Vec<f32> = inputs.iter().map(|i| i.extent[2].max(1.0e-4)).collect();
        for (a, b) in base.iter().zip(&tuned) {
            assert_eq!(a.0, b.0, "width framing stays fixed");
            assert_eq!(a.1, b.1, "length framing stays fixed");
            assert!((3.0..=6.0).contains(&b.2));
        }
        assert!((mean(&base_h) - mean(&tuned_h)).abs() < 1.0e-3);
        let expected_cv = cv(&base_h) * (cv(&measured_h) / cv(&base_h)).clamp(0.70, 1.30);
        assert!((cv(&tuned_h) - expected_cv).abs() < 1.0e-3);
    }

    #[test]
    fn portal_kind_law_derives_width_from_aperture_without_fabricating_open() {
        let seed = topology_seed();
        let options = UnfoldOptions {
            observed_projection: false,
            ..UnfoldOptions::default()
        };
        let origin = [-1.0, -1.0, -1.0];
        let high = [8.0, 4.0, 8.0];
        let frame = derive_seed_frame(&seed, options, origin, high);
        let plan = region_complex_plan_for_frame(&seed, &frame).expect("plan");
        // Portal kind law derives effective opening width from measured
        // aperture when the relation has no direct width; only direct width
        // can mark an open portal.
        let mut edge = plan.edges[0].clone();
        edge.portal.width_share = 0.0;
        edge.portal.measured = true;
        edge.aperture = 0.10;
        assert_eq!(edge_portal_kind(&edge), 0);
        edge.aperture = 0.50;
        assert_eq!(edge_portal_kind(&edge), 2);
        edge.aperture = 0.70;
        assert_eq!(edge_portal_kind(&edge), 1);
        assert!((opening_width_share(0.10) - 0.4472136).abs() < 1.0e-5);
        assert!((opening_width_share(0.70) - 0.68).abs() < 1.0e-6);
    }

    #[test]
    fn region_complex_plan_supports_branches_loops_levels_sky_and_ownership() {
        let seed = topology_seed();
        let options = UnfoldOptions {
            observed_projection: false,
            ..UnfoldOptions::default()
        };
        let origin = [-1.0, -1.0, -1.0];
        let high = [8.0, 4.0, 8.0];
        let frame = derive_seed_frame(&seed, options, origin, high);
        let plan = region_complex_plan_for_frame(&seed, &frame).unwrap();
        assert_eq!(plan.schema, "rheo-region-complex-plan/1");
        assert_eq!(plan.nodes.len(), 5);
        assert_eq!(plan.edges.len(), 5);
        assert_eq!(plan.components, 1);
        assert!(plan.branches >= 1, "contact graph has a branch");
        assert!(plan.loops >= 1, "contact graph has an independent loop");
        assert!(plan.levels >= 2, "measured level delta creates levels");
        assert!(plan.nodes.iter().any(|node| {
            node.sky && !node.has_ceiling && node.sky_openness >= 0.5 && node.ceiling_openness >= 0.5
        }));
        for node in &plan.nodes {
            assert_eq!(node.id, node.k as usize);
            assert!(node.width > 0.0 && node.length > 0.0 && node.height >= 1.0);
            assert!((0.0..=1.0).contains(&node.openness));
            assert!((0.0..=1.0).contains(&node.aperture));
            assert!(node.provenance.validate().is_ok());
            let expected_features: Vec<usize> = seed
                .features
                .iter()
                .enumerate()
                .filter(|(_, feature)| feature.room as usize == node.region)
                .map(|(index, _)| index)
                .collect();
            assert_eq!(node.features, expected_features, "feature ownership follows region");
            if let Some(parent) = node.parent {
                let edge = plan.primary_edge(node.id).expect("tree node has ingress edge");
                assert!(edge.tree && edge.physical);
                assert!(
                    (edge.a == node.id && edge.b == parent)
                        || (edge.b == node.id && edge.a == parent)
                );
                assert!(parent < node.id, "preorder ids put parents before children");
            } else {
                assert!(node.parent_edge.is_none());
            }
        }
        let region1 = plan.nodes.iter().find(|node| node.region == 1).unwrap();
        assert_eq!(region1.objects.len(), 1);
        let region2 = plan.nodes.iter().find(|node| node.region == 2).unwrap();
        let region4 = plan.nodes.iter().find(|node| node.region == 4).unwrap();
        assert!((region4.floor_y - region2.floor_y - 0.5).abs() < 1.0e-3);
        assert!(region4.layer > region2.layer);
        let level_edge = plan
            .edges
            .iter()
            .find(|edge| {
                (edge.a_region == 2 && edge.b_region == 4)
                    || (edge.a_region == 4 && edge.b_region == 2)
            })
            .unwrap();
        assert_eq!(level_edge.level_delta, Some(0.5));
        assert!(level_edge.physical && level_edge.tree);
        let motor_edge = plan
            .edges
            .iter()
            .find(|edge| {
                (edge.a_region == 1 && edge.b_region == 2)
                    || (edge.a_region == 2 && edge.b_region == 1)
            })
            .unwrap();
        assert!(motor_edge.motor.is_some());
        assert!(motor_edge.measured && motor_edge.confidence > 0.0);
        assert!(plan.edges.iter().all(|edge| {
            edge.provenance.validate().is_ok() && edge.portal_kind <= 2 && edge.weight >= 0.0
        }));
        assert_eq!(
            plan,
            region_complex_plan_for_frame(&seed, &frame).unwrap(),
            "plan is deterministic"
        );
        // Hue permutation cannot alter structure, provenance or ownership.
        let mut hue = seed.clone();
        let albedos: Vec<_> = hue.materials.iter().map(|material| material.albedo).rev().collect();
        for (material, albedo) in hue.materials.iter_mut().zip(albedos) {
            material.albedo = albedo;
        }
        let hue_frame = derive_seed_frame(&hue, options, origin, high);
        assert_eq!(
            plan,
            region_complex_plan_for_frame(&hue, &hue_frame).unwrap(),
            "no palette-hue branch in the plan"
        );
    }

    #[test]
    fn route_salience_prefers_high_chroma_and_landmark_regions() {
        let mut seed = topology_seed();
        if let Some(biome) = seed.biome.as_mut() {
            // Region 1 neutral sibling; region 2 saturated blue + ceiling
            // luminaire landmark. Same weights/contacts keep contact-only
            // ordering tied; salience must visit region 2 first.
            biome.regions[1].materials = [3, 3, 3, 3];
            biome.regions[2].materials = [1, 1, 1, 1];
        }
        seed.materials[1].albedo = [0.08, 0.08, 0.65];
        seed.materials[3].albedo = [0.41, 0.41, 0.41];
        if let Some(feature) = seed.features.last_mut() {
            feature.room = 2;
            feature.support = 2;
            feature.emission = 0.8;
        }
        let options = UnfoldOptions {
            observed_projection: false,
            ..UnfoldOptions::default()
        };
        let origin = [-1.0, -1.0, -1.0];
        let high = [8.0, 4.0, 8.0];
        let route = route_report(&seed, options, origin, high, None);
        let landmark = route
            .stops
            .iter()
            .find(|stop| stop.region == 2)
            .expect("region 2 stop");
        let neutral = route
            .stops
            .iter()
            .find(|stop| stop.region == 1)
            .expect("region 1 stop");
        assert!(landmark.chroma > 0.6, "blue region chroma {}", landmark.chroma);
        assert!(neutral.chroma < 0.1, "neutral region chroma {}", neutral.chroma);
        assert!(landmark.salience > neutral.salience + 0.2);
        assert!(landmark.landmark && route.landmark_regions >= 1);
        assert!(route.mean_salience > 0.0 && route.mean_salience <= 1.0);
        // First route branch after the root must be the salient region 2.
        let root = route.path.first().expect("route start");
        let first_child = route
            .path
            .iter()
            .skip(1)
            .find(|step| step.node != root.node)
            .expect("first branch");
        assert_eq!(first_child.region, 2, "salient branch must be chosen first");
        // Channel permutation and uniform luma scale preserve salience ordering.
        let base_order: Vec<f32> = route.stops.iter().map(|stop| stop.salience).collect();
        let mut permuted = seed.clone();
        for material in &mut permuted.materials {
            material.albedo = [material.albedo[2], material.albedo[0], material.albedo[1]];
        }
        let route_permuted = route_report(&permuted, options, origin, high, None);
        for (a, b) in base_order
            .iter()
            .zip(route_permuted.stops.iter().map(|stop| stop.salience))
        {
            assert!((a - b).abs() < 1.0e-5, "salience changed under channel permutation");
        }
        assert_eq!(route, route_report(&seed, options, origin, high, None));
    }

    #[test]
    fn region_dims_use_measured_footprint_aspect_preserving_area() {
        let seed = topology_seed();
        let options = UnfoldOptions {
            observed_projection: false,
            ..UnfoldOptions::default()
        };
        let frame = derive_seed_frame(&seed, options, [-1.0; 3], [8.0, 4.0, 8.0]);
        let mut inputs = plan_region_inputs(&seed, &frame);
        inputs[0].aspect = 1.0;
        let square = region_dims(&inputs[0], &frame);
        let area = square.0 * square.1;
        inputs[0].aspect = 2.0;
        let elongated = region_dims(&inputs[0], &frame);
        assert!((elongated.0 * elongated.1 - area).abs() < 2.0);
        assert!(
            elongated.0 > elongated.1 && elongated.0 > square.0,
            "measured aspect must elongate footprint: square {square:?} elongated {elongated:?}"
        );
        inputs[0].aspect = 0.5;
        let reversed = region_dims(&inputs[0], &frame);
        assert!((reversed.0 * reversed.1 - area).abs() < 2.0);
        assert!(
            reversed.0 < reversed.1 && reversed.1 > reversed.0,
            "measured reversed aspect {reversed:?} square {square:?}"
        );
    }

    #[test]
    fn portal_height_share_sets_measured_door_headroom() {
        let seed = topology_seed();
        let options = UnfoldOptions {
            observed_projection: false,
            ..UnfoldOptions::default()
        };
        let origin = [-1.0, -1.0, -1.0];
        let high = [8.0, 4.0, 8.0];
        let frame = derive_seed_frame(&seed, options, origin, high);
        let plan = region_complex_plan_for_frame(&seed, &frame).expect("plan");
        let edge = plan
            .edges
            .iter()
            .find(|edge| edge.portal_kind != 1)
            .expect("door/wide edge");
        let mut legacy = edge.clone();
        legacy.portal.measured = false;
        let base = portal_build(&plan, &legacy, &frame).expect("legacy portal");
        let mut measured = edge.clone();
        measured.portal.measured = true;
        measured.portal.width_share = 0.35;
        measured.portal.height_share = 0.95;
        let tall = portal_build(&plan, &measured, &frame).expect("measured portal");
        assert!(
            tall.door_top > base.door_top + 0.05,
            "measured height_share must raise headroom: base {} tall {}",
            base.door_top,
            tall.door_top
        );
        assert!(tall.door_top <= tall.min_cy - 0.019);
    }

    #[test]
    fn region_complex_route_covers_branches_levels_and_walk_without_teleport() {
        let seed = topology_seed();
        let options = UnfoldOptions {
            observed_projection: false,
            ..UnfoldOptions::default()
        };
        let origin = [-1.0, -1.0, -1.0];
        let high = [8.0, 4.0, 8.0];
        let frame = derive_seed_frame(&seed, options, origin, high);
        let plan = region_complex_plan_for_frame(&seed, &frame).unwrap();
        let route = route_report(&seed, options, origin, high, None);
        assert_eq!(route.stops.len(), plan.nodes.len());
        assert_eq!(route.edges.len(), plan.edges.len());
        assert_eq!(route.biome_sequence.len(), plan.nodes.len());
        assert_eq!(route.distinct_regions, 5);
        assert!(route.branches >= 1 && route.loops >= 1 && route.levels >= 2);
        assert!(route.path.len() >= plan.nodes.len());
        for (index, step) in route.path.iter().enumerate() {
            if index == 0 {
                assert!(step.via_edge.is_none());
                continue;
            }
            let previous = &route.path[index - 1];
            let edge_id = step.via_edge.expect("connected tree walk has no teleport");
            let edge = &plan.edges[edge_id];
            assert!(edge.tree && edge.physical);
            assert!(
                (edge.a == previous.node && edge.b == step.node)
                    || (edge.b == previous.node && edge.a == step.node),
                "path step {index} must cross a plan edge"
            );
            assert!(
                (step.level_delta - (step.floor_y - previous.floor_y)).abs() < 1.0e-3
            );
        }
        let mut seen = std::collections::BTreeSet::new();
        let first_visits: Vec<usize> = route
            .path
            .iter()
            .filter_map(|step| seen.insert(step.node).then_some(step.node))
            .collect();
        assert_eq!(
            first_visits,
            (0..plan.nodes.len()).collect::<Vec<_>>(),
            "route visits every plan node in contact-tree order"
        );
        for stop in &route.stops {
            let node = &plan.nodes[stop.node];
            assert_eq!(stop.region, node.region);
            assert_eq!(stop.k, node.k);
            assert!((stop.floor_y - node.floor_y).abs() < 1.0e-4);
            assert_eq!(stop.signature.starts_with(|c: char| c.is_ascii_hexdigit()), true);
        }
        let closure = closure_report(&seed, options, origin, high);
        for (stop, chamber) in route.stops.iter().zip(&closure.chambers) {
            assert_eq!(stop.signature, chamber.signature);
            assert_eq!(stop.k, chamber.k);
            assert_eq!(stop.region, chamber.region);
        }
        // Every tree edge is an observed biome contact edge.
        for edge in plan.edges.iter().filter(|edge| edge.tree) {
            let pair = if edge.a_region < edge.b_region {
                (edge.a_region as u16, edge.b_region as u16)
            } else {
                (edge.b_region as u16, edge.a_region as u16)
            };
            assert!(
                seed.biome.as_ref().unwrap().contacts.iter().any(|contact| {
                    let cpair = if contact.a < contact.b {
                        (contact.a, contact.b)
                    } else {
                        (contact.b, contact.a)
                    };
                    cpair == pair
                }),
                "tree edge must be an observed contact: {pair:?}"
            );
        }
        let path = route_path_steps(&plan, &frame);
        assert!(path.len() >= 2, "route path must include at least root and child");
        // Verify route and preorder both traverse stronger C_ij contacts first
        // (checking first visit to each child, ignoring backtrack returns).
        for parent_id in 0..plan.nodes.len() {
            let mut seen = std::collections::HashSet::new();
            let child_weights: Vec<f32> = path
                .iter()
                .filter(|step| {
                    plan.nodes
                        .get(step.node)
                        .and_then(|node| node.parent)
                        == Some(parent_id)
                        && seen.insert(step.node)
                })
                .filter_map(|step| step.via_edge)
                .filter_map(|edge_id| plan.edges.get(edge_id))
                .map(|edge| edge.weight)
                .collect();
            for pair in child_weights.windows(2) {
                assert!(
                    pair[0] + 1.0e-6 >= pair[1],
                    "node {parent_id} children must follow descending contact weight: {child_weights:?}"
                );
            }
        }
        let walk = route_walk_path(&seed, options, origin, high);
        assert!(walk.len() >= 5);
        assert!(walk.iter().any(|waypoint| waypoint.via_edge.is_some()));
        assert!(walk.iter().any(|waypoint| waypoint.floor_y > frame.floor_y + 0.1));
        for pair in walk.windows(2) {
            let dx = pair[1].position[0] - pair[0].position[0];
            let dz = pair[1].position[2] - pair[0].position[2];
            let horizontal = dx.hypot(dz);
            let dy = (pair[1].floor_y - pair[0].floor_y).abs();
            if dy > 1.0e-3 {
                assert!(
                    dy <= 0.75 * horizontal + 0.05,
                    "walk falls/teleports vertically: dy {dy} over {horizontal} m"
                );
            }
        }
        // Same-level portals preserve observer headroom and partition order.
        for spec in chamber_specs(&seed, options, origin, high) {
            if let Some(portal) = spec.portal {
                assert!(portal.partition_top >= portal.door_top);
                if !portal.is_open {
                    let same_level = (spec.floor_y - frame.floor_y).abs() < 0.05;
                    if same_level {
                        assert!(
                            portal.door_top - spec.floor_y >= 2.35 - 1.0e-3,
                            "portal lacks headroom: {}",
                            portal.door_top - spec.floor_y
                        );
                    }
                }
            }
        }
        assert_eq!(route, route_report(&seed, options, origin, high, None));
        assert_eq!(walk, route_walk_path(&seed, options, origin, high));
    }

    #[test]
    fn region_complex_emitter_keeps_thick_boundaries_levels_sky_and_inferred_provenance() {
        let seed = topology_seed();
        let options = UnfoldOptions {
            observed_projection: false,
            ..UnfoldOptions::default()
        };
        let origin = [-1.0, -1.0, -1.0];
        let high = [8.0, 4.0, 8.0];
        let frame = derive_seed_frame(&seed, options, origin, high);
        let plan = region_complex_plan_for_frame(&seed, &frame).unwrap();
        let (quads, emitted, report) =
            inferred_surface_closure_with_features(&seed, options, &frame, true);
        assert!(!quads.is_empty());
        assert_eq!(report.chambers.len(), plan.nodes.len());
        assert_eq!(report.edges.len(), plan.edges.len());
        assert!(emitted >= plan.nodes.len());
        // One provenance law: measured feature records keep their recorded
        // provenance (observed stays observed); inferred continuation closure
        // remains InferredClosure.
        assert!(quads.iter().all(|quad| {
            quad.provenance.validate().is_ok()
                && (quad.provenance == ProvenanceRecord::inferred_closure(0)
                    || (quad.provenance.origin == Origin::Observed
                        && seed.features.iter().any(|feature| {
                            feature.provenance == quad.provenance
                                && feature.material == quad.material
                        })))
        }));
        assert!(quads
            .iter()
            .any(|quad| quad.provenance.origin == Origin::Observed));
        assert!(quads.iter().any(|quad| {
            quad.provenance.origin == Origin::Inferred
                && quad.provenance.producer == ProducerRelation::InferredClosure
        }));
        let open_sky = plan.nodes.iter().find(|node| node.region == 4).unwrap();
        let low_node = plan.nodes.iter().find(|node| node.region == 2).unwrap();
        assert!(!open_sky.has_ceiling);
        let open_nodes: Vec<_> = plan
            .nodes
            .iter()
            .filter(|n| !n.has_ceiling && n.sky)
            .collect();
        let sky_lights = open_sky_aperture_lights(&seed, options, origin, high);
        assert!(sky_lights.len() == open_nodes.len(), "only open-sky nodes emit sky aperture lights");
        // Wall/floor observed beacons within FEATURE_EMISSION_MAX (0.18) must
        // be promotable as luminaires (previously unreachable > 0.25).
        let wall_beacon = SeedFeature {
            room: 0,
            support: 1,
            anchor: [0.0, 0.5],
            half_extent: [0.1, 0.1],
            material: 0,
            weight: 0.5,
            emission: 0.17,
            provenance: ProvenanceRecord::new(
                Origin::Observed,
                ProducerRelation::ObservedEvidence,
                0,
            ),
        };
        assert!(feature_is_luminaire(&wall_beacon));
        for (light, node) in sky_lights.iter().zip(&open_nodes) {
            assert!(light.power > 0.0 && light.radius > 0.0);
            assert!(
                (light.position[1] - (node.ceil_y - 0.14)).abs() < 1.0e-3,
                "aperture light must sit just below the open ceiling height"
            );
        }
        // Open-sky region has no ceiling quad over its footprint.
        assert!(
            !quads.iter().any(|quad| {
                if quad.role != 3 {
                    return false;
                }
                let cx = quad.corners.iter().map(|c| c[0]).sum::<f32>() / 4.0;
                let cz = quad.corners.iter().map(|c| c[2]).sum::<f32>() / 4.0;
                let center = closure_wp(&frame, open_sky.u_center, open_sky.v_mid, 0.0);
                let inside_u = (cx - center[0]).abs() <= open_sky.width * 0.5 + 0.05;
                let inside_v = (cz - center[2]).abs() <= open_sky.length * 0.5 + 0.05;
                inside_u && inside_v
            }),
            "open-sky region must not emit a ceiling"
        );
        // Level change emits stair/ramp floor geometry between the two floors.
        let has_step = quads.iter().any(|quad| {
            quad.role == 1
                && quad.corners.iter().all(|corner| {
                    corner[1] > low_node.floor_y + 0.08
                        && corner[1] < open_sky.floor_y - 0.08
                })
                && quad
                    .corners
                    .iter()
                    .all(|corner| corner[1].is_finite())
        });
        assert!(has_step, "level delta must emit stair/ramp treads");
        // Every region owns at least its floor and walls.
        for node in &plan.nodes {
            let center = closure_wp(&frame, node.u_center, node.v_mid, 0.0);
            let has_floor = quads.iter().any(|quad| {
                quad.role == 1
                    && (quad.corners[0][1] - node.floor_y).abs() < 1.0e-3
                    && {
                        let cx = quad.corners.iter().map(|c| c[0]).sum::<f32>() / 4.0;
                        let cz = quad.corners.iter().map(|c| c[2]).sum::<f32>() / 4.0;
                        (cx - center[0]).abs() <= node.width * 0.5 + 0.05
                            && (cz - center[2]).abs() <= node.length * 0.5 + 0.05
                    }
            });
            assert!(has_floor, "region {} lacks its floor", node.region);
            assert!(
                quads.iter().any(|quad| {
                    quad.role == 10 && quad.material == node.wall
                }),
                "region {} lacks wall boundaries",
                node.region
            );
        }
        // Hue permutation preserves structure; only material colors change.
        let mut hue = seed.clone();
        let albedos: Vec<_> = hue.materials.iter().map(|material| material.albedo).rev().collect();
        for (material, albedo) in hue.materials.iter_mut().zip(albedos) {
            material.albedo = albedo;
        }
        let hue_closure =
            inferred_surface_closure(&hue, options, &frame);
        let structural = |quads: &[ArchQuad]| -> Vec<(u32, u16, u32, f32, [f32; 3], [[f32; 3]; 4])> {
            quads
                .iter()
                .map(|quad| {
                    (
                        quad.role,
                        quad.material,
                        quad.form,
                        quad.emission,
                        quad.normal,
                        quad.corners,
                    )
                })
                .collect()
        };
        let base_closure = inferred_surface_closure(&seed, options, &frame);
        assert_eq!(structural(&base_closure), structural(&hue_closure));
        assert_eq!(
            base_closure,
            inferred_surface_closure(&seed, options, &frame),
            "closure geometry is deterministic"
        );
    }

    #[test]
    fn architecture_carrier_forms_derive_from_one_surface_form_table() {
        let cases = [
            (
                crate::observed_level::MATERIAL_FORM_DOOR,
                ARCH_FORM_DOOR,
                "door",
            ),
            (1, ARCH_FORM_WALL_TIMBER, "timber"),
            (
                crate::observed_level::MATERIAL_FORM_PANEL,
                ARCH_FORM_WALL_PANEL,
                "wall-panel",
            ),
            (0, ARCH_FORM_WALL_MASONRY, "masonry"),
        ];
        for (material_form, expected_descriptor, _name) in cases {
            let bounds = SeedBounds::new([-2.0; 3], [2.0; 3]).unwrap();
            let mut seed = ImplicateSeed::new(0.25, bounds, 1, [7u8; 32]).unwrap();
            let material = seed
                .push_material(SeedMaterial {
                    albedo: [0.42, 0.42, 0.42],
                    roughness: 0.41 + material_form as f32 * 0.01,
                    form: material_form,
                    weight: 1.0,
                })
                .unwrap();
            for (x, y) in [(0.0, 0.0), (0.5, 0.0), (0.0, 0.5), (0.5, 0.5)] {
                seed.push_atom(SeedAtom {
                    position: [x, y, 1.0],
                    plane: SeedPlane::new([0.0, 0.0, 1.0], -1.0, 1.0, 0.0).unwrap(),
                    distinction: [0.8, 0.4, 0.2, 0.8],
                    heat: SeedHeat::new(0.7, 0.5, 0.2, 0.4).unwrap(),
                    scale: 0,
                    material,
                    provenance: Origin::Observed,
                    observations: 3,
                    residual: 0.01,
                })
                .unwrap();
            }
            let quads = observed_contact_projection_plan(&seed).unwrap();
            assert_eq!(quads.len(), 1);
            let quad = &quads[0];
            assert_eq!(quad.role, 10);
            assert_eq!(quad.form, expected_descriptor);
            let form = quad.surface_form();
            form.validate().unwrap();
            assert_eq!(form.form, quad.form);
            assert_eq!(form.albedo, quad.color);
            assert_eq!(form.roughness, quad.roughness);
            assert_eq!(form.form_scale, quad.form_scale);
            assert!(form.form_scale > 0.0);
            assert_eq!(form.provenance, quad.provenance);
            assert_eq!(form.observed_page_slot(), None);
            let with_material = quads[0].surface_form_with_material(&seed.materials[0]);
            assert_eq!(with_material, quad.surface_form());
            let prior = crate::surface_form::surface_form_prior(expected_descriptor).unwrap();
            assert!((form.form_scale - prior.form_scale).abs() < 1.0e-6);
            assert!(form.spatial.band_energy.iter().sum::<f32>() > 0.99);
        }
        // Hue must never choose the descriptor: same material form, swapped
        // albedo, identical descriptor/roughness/scale.
        let compile_quad = |albedo: [f32; 3]| {
            let bounds = SeedBounds::new([-2.0; 3], [2.0; 3]).unwrap();
            let mut seed = ImplicateSeed::new(0.25, bounds, 1, [7u8; 32]).unwrap();
            let material = seed
                .push_material(SeedMaterial {
                    albedo,
                    roughness: 0.5,
                    form: crate::observed_level::MATERIAL_FORM_PANEL,
                    weight: 1.0,
                })
                .unwrap();
            for (x, y) in [(0.0, 0.0), (0.5, 0.0), (0.0, 0.5), (0.5, 0.5)] {
                seed.push_atom(SeedAtom {
                    position: [x, y, 1.0],
                    plane: SeedPlane::new([0.0, 0.0, 1.0], -1.0, 1.0, 0.0).unwrap(),
                    distinction: [0.8, 0.4, 0.2, 0.8],
                    heat: SeedHeat::new(0.7, 0.5, 0.2, 0.4).unwrap(),
                    scale: 0,
                    material,
                    provenance: Origin::Observed,
                    observations: 3,
                    residual: 0.01,
                })
                .unwrap();
            }
            observed_contact_projection_plan(&seed).unwrap()[0]
        };
        let red = compile_quad([0.8, 0.1, 0.1]);
        let blue = compile_quad([0.1, 0.1, 0.8]);
        assert_eq!(red.form, ARCH_FORM_WALL_PANEL);
        assert_eq!(red.form, blue.form);
        assert_eq!(red.roughness, blue.roughness);
        assert_eq!(red.form_scale, blue.form_scale);
    }

    #[test]
    fn console_banks_choose_one_per_side_and_clamp_to_room_width() {
        use crate::implicate::SeedFeature;
        use crate::provenance::ProvenanceRecord;
        let feature = |anchor: [f32; 2], weight: f32| SeedFeature {
            room: 0,
            support: 0,
            material: 0,
            anchor,
            half_extent: [0.08, 0.08],
            emission: 0.0,
            weight,
            provenance: ProvenanceRecord::inferred_closure(1),
        };
        let features = [
            feature([-0.20, 0.50], 0.40),
            feature([-0.30, 0.60], 0.90),
            feature([0.30, 0.50], 0.50),
        ];
        let refs: Vec<&SeedFeature> = features.iter().collect();
        let chosen = console_bank_features_by_side(&refs, 1.0);
        assert_eq!(chosen.len(), 2, "one bank per wall side");
        assert_eq!(chosen[0].0, -1.0);
        assert!((chosen[0].1.weight - 0.90).abs() < 1.0e-6);
        assert_eq!(chosen[1].0, 1.0);
        assert!((chosen[1].1.weight - 0.50).abs() < 1.0e-6);

        assert_eq!(
            console_bank_depth_limit(4.0),
            1.06,
            "a wide room carries the full console depth"
        );
        assert!(
            (console_bank_depth_limit(1.3) - 1.0).abs() < 1.0e-6,
            "a narrow room clamps cabinet depth to its width"
        );
        assert_eq!(
            console_bank_depth_limit(0.4),
            0.30,
            "the depth keeps a solid minimum cabinet floor"
        );

        // A doorway on the same wall shifts the bank into the clear span and
        // never leaves it overlapping the portal.
        let spans = [(1.0f32, 4.0f32, 6.0f32)];
        let (center, len) = console_bank_site_with_portals(0.0, 10.0, 5.0, 2.4, 1.0, &spans)
            .expect("clear span fits the bank");
        assert!(
            center + 0.5 * len <= 4.0 - 0.24 || center - 0.5 * len >= 6.0 + 0.24,
            "bank {center} +- {len} overlaps portal"
        );
        assert!((len - 2.4).abs() < 1.0e-5);
        // A portal spanning the only wall leaves no room for a bank.
        let blocked = [(1.0f32, 1.0f32, 9.0f32)];
        assert!(console_bank_site_with_portals(0.0, 10.0, 5.0, 2.4, 1.0, &blocked).is_none());
        // An opposite-side portal does not constrain this bank.
        let other = [(-1.0f32, 1.0f32, 9.0f32)];
        assert!(console_bank_site_with_portals(0.0, 10.0, 5.0, 2.4, 1.0, &other).is_some());
    }

    #[test]
    fn feature_and_inferred_quad_forms_validate_with_no_inferred_pages() {
        let seed = feature_closure_seed();
        let quads = observed_feature_projection_plan(&seed).unwrap();
        assert!(!quads.is_empty());
        for quad in &quads {
            let form = quad.surface_form();
            form.validate().unwrap();
            assert_eq!(form.form, quad.form);
            assert_eq!(form.emission, quad.emission);
            assert_eq!(form.provenance, quad.provenance);
            assert_eq!(form.observed_page_slot(), None);
            let with_material = quad.surface_form_with_material(
                &seed.materials[quad.material as usize],
            );
            assert_eq!(with_material.form, quad.form);
            assert!(with_material.spatial.band_energy.iter().sum::<f32>() > 0.99);
        }
        let options = UnfoldOptions {
            observed_projection: false,
            ..UnfoldOptions::default()
        };
        let origin = [-1.0, -1.0, -1.0];
        let high = [8.0, 4.0, 8.0];
        let frame = derive_seed_frame(&seed, options, origin, high);
        let closure = inferred_surface_closure(&seed, options, &frame);
        assert!(!closure.is_empty());
        for quad in &closure {
            let form = quad.surface_form();
            form.validate().unwrap();
            assert_eq!(form.form, quad.form);
            assert_eq!(form.provenance.origin, Origin::Inferred);
            assert_eq!(form.appearance.face, crate::observed_world::AppearanceFace::Reflectance);
            assert_eq!(form.appearance.coverage, 0.0);
            assert_eq!(form.observed_page_slot(), None);
            assert!(form.form_scale > 0.0);
        }
    }

    #[test]
    fn room_span_clamp_handles_narrow_or_reversed_span() {
        assert_eq!(room_span_clamp(5.0, 0.0, 10.0, 2.0), 5.0);
        assert_eq!(room_span_clamp(-1.0, 0.0, 10.0, 2.0), 2.0);
        assert_eq!(room_span_clamp(20.0, 0.0, 10.0, 2.0), 8.0);
        assert_eq!(room_span_clamp(0.9, 0.0, 1.0, 0.75), 0.5);
        assert_eq!(room_span_clamp(-3.0, 0.0, 0.4, 0.55), 0.2);
        let f0 = -1.412554_f32;
        let f1 = f0 + 1.5;
        assert!(room_span_clamp(f0 + 0.5, f0, f1, 0.75).is_finite());
        let reversed_f0 = -1.412554_f32;
        let reversed_f1 = -1.4125541_f32;
        assert_eq!(
            room_span_clamp(-1.4, reversed_f0, reversed_f1, 0.0),
            0.5 * (reversed_f0 + reversed_f1)
        );
    }

    #[test]
    fn console_bank_site_survives_ulp_reversed_clamp_bounds() {
        let site = console_bank_site_with_portals(
            -2.299_955_1,
            -0.799_953_1,
            0.0,
            2.4,
            1.0,
            &[],
        )
        .expect("wide observed span still fits a bank");
        assert!(site.0.is_finite());
    }

    #[test]
    fn zero_owned_observed_nodes_fall_back_entirely_to_inferred_closure() {
        let path = std::path::Path::new("/mnt/storage/opencode/world_build/q2_x5_scan/seed.seed");
        let Ok(bytes) = std::fs::read(path) else {
            return;
        };
        let seed = ImplicateSeed::decode(&bytes).unwrap();
        let origin = [
            seed.bounds.min[0].min(0.0) - 2.0,
            seed.bounds.min[1] - 1.0,
            seed.bounds.min[2] - 2.0,
        ];
        let options = UnfoldOptions {
            cell: 0.125,
            dims: [160, 96, 160],
            max_breadth: 6,
            motor_min_scale: 0,
            max_regions: 320_000,
            origin: Some(origin),
            progression_axis: Some([0.9819256, 0.0, 0.18926744]),
            progression_origin: Some([0.0, 0.0]),
            ..UnfoldOptions::default()
        };
        let high = [
            origin[0] + options.dims[0] as f32 * options.cell,
            origin[1] + options.dims[1] as f32 * options.cell,
            origin[2] + options.dims[2] as f32 * options.cell,
        ];
        let plan = architecture_plan(&seed, options, origin, high, 12);
        assert_eq!(
            plan.diagnostics.projection_path.as_deref(),
            Some("observed_contact")
        );
        assert_eq!(plan.diagnostics.observed_nodes, 0);
        assert!(plan.diagnostics.inferred_extension_quads > 0);
        let observed = plan
            .quads
            .iter()
            .filter(|quad| quad.provenance.origin == Origin::Observed)
            .count();
        let inferred = plan
            .quads
            .iter()
            .filter(|quad| quad.provenance.origin == Origin::Inferred)
            .count();
        assert_eq!(
            observed, 0,
            "zero-owned plan must not emit observed carriers beside inferred closure"
        );
        assert_eq!(inferred, plan.diagnostics.inferred_extension_quads);
    }



    #[test]
    fn observed_support_fit_respects_measured_atom_normals() {
        let bounds = SeedBounds::new([-2.0; 3], [2.0; 3]).unwrap();
        let mut seed = ImplicateSeed::new(0.25, bounds, 1, [7u8; 32]).unwrap();
        let material = seed
            .push_material(SeedMaterial {
                albedo: [0.6, 0.55, 0.5],
                roughness: 0.7,
                form: 1,
                weight: 1.0,
            })
            .unwrap();
        for ix in 0..3 {
            for iy in 0..3 {
                seed.push_atom(SeedAtom {
                    position: [ix as f32 * 0.25, iy as f32 * 0.25, 1.0],
                    plane: SeedPlane::new(
                        [1.0, 0.0, 0.0],
                        -(ix as f32 * 0.25),
                        1.0,
                        0.0,
                    )
                    .unwrap(),
                    distinction: [0.8, 0.4, 0.2, 0.8],
                    heat: SeedHeat::new(0.7, 0.5, 0.2, 0.4).unwrap(),
                    scale: 0,
                    material,
                    provenance: Origin::Observed,
                    observations: 3,
                    residual: 0.01,
                })
                .unwrap();
            }
        }
        // Every atom carries a measured normal orthogonal to the plane the
        // positions lie on; the support fit must reject that plane instead of
        // fitting coplanarity while ignoring measured orientation.
        let quads = observed_planar_surface_projection_plan(&seed).unwrap();
        let planar = observed_planar_surface_projection_plan_with_threshold(&seed, 0.0, false);
        assert!(planar.is_err() || planar.as_ref().is_ok_and(|plan| plan.supports == 0));
        assert!(!quads.quads.is_empty());
    }

    #[test]
    fn inferred_wall_lamps_clear_pilasters() {
        let path = std::path::Path::new("/mnt/storage/opencode/world_build/q2_x5_scan/seed.seed");
        let Ok(bytes) = std::fs::read(path) else {
            return;
        };
        let seed = ImplicateSeed::decode(&bytes).expect("scan seed");
        let options = UnfoldOptions::default();
        let origin = [-2.0, -2.0, -2.0];
        let high = [10.0, 6.0, 10.0];
        let frame = derive_seed_frame(&seed, options, origin, high);
        let plan = architecture_plan(&seed, options, origin, high, 1);
        let bounds = |quad: &ArchQuad| {
            let mut lo = [f32::INFINITY; 3];
            let mut hi = [f32::NEG_INFINITY; 3];
            for corner in &quad.corners {
                for axis in 0..3 {
                    lo[axis] = lo[axis].min(corner[axis]);
                    hi[axis] = hi[axis].max(corner[axis]);
                }
            }
            (lo, hi)
        };
        let lamps: Vec<ArchQuad> = plan
            .quads
            .iter()
            .filter(|quad| quad.role == 8 && quad.normal[1].abs() < 0.5)
            .copied()
            .collect();
        let pilasters: Vec<ArchQuad> = plan
            .quads
            .iter()
            .filter(|quad| {
                if quad.role != 10 {
                    return false;
                }
                let (lo, hi) = bounds(quad);
                (hi[2] - lo[2]) > 3.0
                    && (hi[0] - lo[0]) < 0.8
                    && (hi[1] - lo[1]) < 0.8
            })
            .copied()
            .collect();
        assert!(!lamps.is_empty(), "scan closure should emit wall lamps");
        assert!(
            pilasters.is_empty(),
            "template pilasters are deleted from all seeds"
        );
        let _ = (frame, seed);
    }

    #[test]
    fn measured_ceiling_radiance_drives_inferred_ceiling_light_field() {
        let mk = |mean: f32, std: f32| MeasuredRadiance {
            mean_rgb: [mean, mean, mean],
            luma_mean: mean,
            luma_std: std,
            samples: 64,
        };
        let wall = mk(0.31, 0.10);
        let bright_ceiling = mk(0.46, 0.18);
        let emission = measured_ceiling_emission(bright_ceiling, wall)
            .expect("bright varied ceiling must emit inferred light field");
        assert!((0.06..=0.50).contains(&emission), "emission {emission}");
        assert!(
            measured_ceiling_emission(mk(0.33, 0.05), wall).is_none(),
            "ceiling near wall brightness must keep the plain ceiling"
        );
        assert!(
            measured_ceiling_emission(mk(0.46, 0.01), wall).is_none(),
            "uniform bright ceiling without measured variation is not a light grid"
        );
    }

    #[test]
    fn measured_support_radiance_tints_inferred_closure_chroma_without_changing_luma() {
        let mk = |mean_rgb: [f32; 3], luma_mean: f32| MeasuredRadiance {
            mean_rgb,
            luma_mean,
            luma_std: 0.1,
            samples: 128,
        };
        let radiance = [
            Some(mk([0.12, 0.13, 0.12], 0.12)),
            Some(mk([0.18, 0.30, 0.16], 0.22)),
            Some(mk([0.10, 0.11, 0.12], 0.11)),
        ];
        let quad = |color: [f32; 3], normal: [f32; 3], role: u32, emission: f32| ArchQuad {
            corners: [[0.0; 3]; 4],
            normal,
            color,
            emission,
            role,
            material: 0,
            roughness: 0.7,
            metallic: 0.0,
            form_scale: 0.0,
            form: 0,
            spatial: None,
            provenance: ProvenanceRecord::inferred_closure(0),
        };
        let mut quads = vec![
            quad([0.40, 0.40, 0.40], [0.0, 0.0, 1.0], 2, 0.0),
            quad([0.40, 0.40, 0.40], [0.0, -1.0, 0.0], 8, 2.0),
        ];
        let before_luma = luminance_of(quads[0].color);
        let before_lamp = quads[1].color;
        tint_inferred_support_radiance(&mut quads, &radiance);
        assert!((luminance_of(quads[0].color) - before_luma).abs() < 1.0e-5);
        assert!(
            quads[0].color[1] > quads[0].color[0] * 1.08,
            "measured green wall radiance must tint inferred wall chroma: {:?}",
            quads[0].color
        );
        assert_eq!(quads[1].color, before_lamp, "emissive lamp colour is preserved");
        // Absent measurement leaves the quad untouched.
        let untouched = vec![quad([0.4, 0.3, 0.2], [0.0, 1.0, 0.0], 1, 0.0)];
        let mut copy = untouched.clone();
        tint_inferred_support_radiance(&mut copy, &[None, None, None]);
        assert_eq!(copy, untouched);
    }

    #[test]
    fn observed_node_shell_clips_six_watertight_inward_quads() {
        let bounds = SeedBounds {
            min: [-2.0, 0.0, 0.0],
            max: [2.0, 3.0, 4.0],
        };
        let mut seed = ImplicateSeed::new(0.25, bounds, 1, [0u8; 32]).expect("seed");
        seed.materials.push(crate::implicate::SeedMaterial {
            albedo: [0.4, 0.45, 0.35],
            roughness: 0.7,
            form: 0,
            weight: 1.0,
        });
        seed.rooms.push(crate::implicate::SeedRoom {
            wall: 0,
            accent: 0,
            floor: 0,
            ceiling: 0,
            weight: 1.0,
            width_scale: 1.0,
            depth_scale: 1.0,
            height_scale: 1.0,
            opening_share: 0.2,
            neighbors: [u16::MAX; 4],
        });
        for pos in [[-2.0f32, 0.0, 0.0], [2.0, 3.0, 4.0]] {
            seed.atoms.push(crate::implicate::SeedAtom {
                position: pos,
                plane: crate::implicate::SeedPlane {
                    normal: [0.0, 1.0, 0.0],
                    offset: -pos[1],
                    aperture: 0.0,
                    transmission: 0.0,
                },
                scale: 0,
                material: 0,
                distinction: [1.0, 0.0, 0.0, 0.0],
                heat: crate::implicate::SeedHeat::default(),
                observations: 2,
                residual: 0.01,
                provenance: Origin::Observed,
            });
        }
        let options = UnfoldOptions::default();
        let frame = derive_seed_frame(&seed, options, bounds.min, bounds.max);
        let plan = region_complex_plan_for_frame(&seed, &frame).expect("plan");
        let node = &plan.nodes[0];
        let n_u = closure_n_u(&frame);
        let n_v = closure_n_v(&frame);
        let neg_u = closure_scale(n_u, -1.0);
        let neg_v = closure_scale(n_v, -1.0);
        let mk = |n: [f32; 3], c: [f32; 3]| crate::plane_fit::PlaneFit {
            normal: n,
            offset: -(n[0] * c[0] + n[1] * c[1] + n[2] * c[2]),
            centroid: c,
            inliers: (0..24).collect(),
            rms_m: 0.01,
            span_m: 3.0,
            normal_sigma_rad: 0.01,
            offset_sigma_m: 0.01,
            confidence: 0.9,
            provenance: Origin::Observed,
        };
        let (u0, u1, v0, v1, y0, y1) = (
            node.u0, node.u1, node.v0, node.v1, node.floor_y, node.ceil_y,
        );
        let ym = 0.5 * (y0 + y1);
        let mut planes = vec![
            mk(n_u, closure_wp(&frame, u0, node.v_mid, ym)),
            mk(neg_u, closure_wp(&frame, u1, node.v_mid, ym)),
            mk(n_v, closure_wp(&frame, node.u_center, v0, ym)),
            mk(neg_v, closure_wp(&frame, node.u_center, v1, ym)),
            mk([0.0, 1.0, 0.0], closure_wp(&frame, node.u_center, node.v_mid, y0)),
        ];
        if node.has_ceiling {
            planes.push(mk(
                [0.0, -1.0, 0.0],
                closure_wp(&frame, node.u_center, node.v_mid, y1),
            ));
        }
        let expected_faces = planes.len();
        let sample_materials = vec![0u16; 24];
        let quads = observed_node_shell_quads(&seed, &frame, node, &planes, &sample_materials);
        assert_eq!(quads.len(), expected_faces, "room must emit one watertight quad per face");
        let center = closure_wp(&frame, node.u_center, node.v_mid, ym);
        for q in &quads {
            assert_eq!(q.provenance.origin, Origin::Observed);
            assert_eq!(q.provenance.producer, ProducerRelation::SeedContact);
            let qc = [
                q.corners.iter().map(|c| c[0]).sum::<f32>() * 0.25,
                q.corners.iter().map(|c| c[1]).sum::<f32>() * 0.25,
                q.corners.iter().map(|c| c[2]).sum::<f32>() * 0.25,
            ];
            let inward = (center[0] - qc[0]) * q.normal[0]
                + (center[1] - qc[1]) * q.normal[1]
                + (center[2] - qc[2]) * q.normal[2];
            assert!(inward > 0.5, "quad normal must point inward: {inward}");
            let e1 = [
                q.corners[1][0] - q.corners[0][0],
                q.corners[1][1] - q.corners[0][1],
                q.corners[1][2] - q.corners[0][2],
            ];
            let e2 = [
                q.corners[3][0] - q.corners[0][0],
                q.corners[3][1] - q.corners[0][1],
                q.corners[3][2] - q.corners[0][2],
            ];
            let cr = [
                e1[1] * e2[2] - e1[2] * e2[1],
                e1[2] * e2[0] - e1[0] * e2[2],
                e1[0] * e2[1] - e1[1] * e2[0],
            ];
            let area = (cr[0] * cr[0] + cr[1] * cr[1] + cr[2] * cr[2]).sqrt();
            assert!(area >= 1.0, "expected full-face watertight quad, got {area}");
        }
    }

    #[test]
    fn measured_open_sky_share_weights_observed_region_details_only() {
        use crate::implicate::{BiomeRegion, BiomeRegionDetail, SeedBiome};
        use crate::provenance::{Origin, ProducerRelation, ProvenanceRecord};

        let mut seed = test_seed();
        assert_eq!(measured_open_sky_share(&seed), None);
        let detail = |sky_openness: f32| BiomeRegionDetail {
            openness: 0.2,
            ceiling_openness: 0.1,
            sky_openness,
            portal_width: 0.0,
            portal_height: 0.0,
            portal_offset: 0.0,
            aspect: 1.0,
            confidence: 0.8,
            support_count: 4,
            contact_weights: [0.0; 4],
            forms: [0; 4],
            support_materials: [0; 3],
            floor_level: None,
            ceiling_level: None,
            measured_light: [0.0, 0.0],
            features_by_support: [0; 3],
            max_feature_emission: 0.0,
            plane_family: [0.0, 0.0, 1.0],
            provenance: ProvenanceRecord::new(
                Origin::Observed,
                ProducerRelation::ObservedEvidence,
                0,
            ),
            support_radiance: [None; 3],
            support_spatial: [None; 3],
            support_frames: [None; 3],
        };
        let region = |id: u16, weight: f32, sky_openness: Option<f32>| BiomeRegion {
            id,
            materials: [0; 4],
            plane_family: [0.0, 0.0, 1.0],
            extent: [1.0, 1.0, 1.0],
            contact: [u16::MAX; 4],
            form: 0,
            aperture: 0.1,
            light: [0.0, 0.0],
            weight,
            provenance: Origin::Observed,
            detail: sky_openness.map(detail),
        };
        seed.biome = Some(SeedBiome {
            source_digest: [0; 32],
            observer_digest: [0; 32],
            regions: vec![
                region(0, 0.75, Some(0.8)),
                region(1, 0.25, Some(0.0)),
                region(2, 0.0, None),
            ],
            contacts: Vec::new(),
            motors: Vec::new(),
            objects: Vec::new(),
            world_merge: None,
            frame: None,
        });
        let share = measured_open_sky_share(&seed).expect("measured share");
        assert!((share - 0.6).abs() < 1.0e-6, "weighted share {share}");
        seed.biome.as_mut().unwrap().regions[0]
            .detail
            .as_mut()
            .unwrap()
            .sky_openness = 0.0;
        assert_eq!(measured_open_sky_share(&seed), Some(0.0));
    }

}
