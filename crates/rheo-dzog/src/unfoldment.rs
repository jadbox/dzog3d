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
use crate::implicate::{ImplicateSeed, SeedAtom, SeedMotor, SeedPlane};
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
    let origin = key.origin(options.cell, options.dims);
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
    // motor grammar and are not visible surfaces.
    for atom in seed.atoms.iter().filter(|atom| atom.scale == 0) {
        if !inside(atom.position, origin, high) {
            continue;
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

    // Motor breadth: extend the observed frontier outside the envelope. The
    // frontier starts from observed atoms near the brick, so a brick beyond the
    // film's path can still continue the grammar.
    let motors = structural_motors(seed, options);
    let mut inferred_regions = 0u32;
    if options.max_breadth > 0 && !motors.is_empty() {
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
                    if insert_region(
                        &mut complex,
                        cell,
                        local,
                        atom.material,
                        Origin::Inferred,
                        [0.8, 0.8, 0.0, 1.0],
                        options.max_regions,
                    )? {
                        inferred_regions += 1;
                    }
                    // Only a generated atom near the brick boundary chains
                    // outward. Interior generation would fill the volume and
                    // destroy the walkable apertures.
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

    let forms = build_forms(&complex, options);
    let contacts = complex.contacts();
    let blocked = contacts.iter().filter(|contact| contact.boundary).count();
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
            let mut region = HolonRegion::from_planes(
                &planes,
                existing.material,
                existing.provenance.join(provenance),
            )?;
            region.distinction[3] = region.distinction[3].max(distinction[3]);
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

/// Grow connected coplanar regions into oriented patches. A wall becomes one
/// p-set patch rather than a cloud of cells; the grouping is over the one
/// complex, not a screen-space merge.
fn build_forms(complex: &HolonComplex, options: UnfoldOptions) -> Vec<FormSpec> {
    #[derive(Clone, Copy)]
    struct CellData {
        plane: HolonPlane,
        material: u16,
        provenance: Origin,
    }
    let mut cells: BTreeMap<[i32; 3], CellData> = BTreeMap::new();
    for cell in complex.cells() {
        let region = complex.get(*cell).expect("cell is in the complex");
        let Some(plane) = region.planes().first() else {
            continue;
        };
        if plane.normal() == [0.0; 3] {
            continue;
        }
        cells.insert(
            *cell,
            CellData {
                plane: *plane,
                material: region.material as u16,
                provenance: region.provenance,
            },
        );
    }
    let mut visited: BTreeSet<[i32; 3]> = BTreeSet::new();
    let mut forms = Vec::new();
    for (start, data) in &cells {
        if visited.contains(start) || forms.len() >= options.max_forms {
            continue;
        }
        let mut group = Vec::new();
        let mut queue = std::collections::VecDeque::new();
        queue.push_back(*start);
        visited.insert(*start);
        while let Some(cell) = queue.pop_front() {
            group.push(cell);
            for axis in 0..3 {
                for sign in [-1i32, 1] {
                    let mut neighbor = cell;
                    neighbor[axis] += sign;
                    if visited.contains(&neighbor) {
                        continue;
                    }
                    let Some(other) = cells.get(&neighbor) else {
                        continue;
                    };
                    if other.material != data.material || other.provenance != data.provenance {
                        continue;
                    }
                    let dot = other.plane.plane[0] * data.plane.plane[0]
                        + other.plane.plane[1] * data.plane.plane[1]
                        + other.plane.plane[2] * data.plane.plane[2];
                    if dot < 0.9 || (other.plane.plane[3] - data.plane.plane[3]).abs() > 0.1 {
                        continue;
                    }
                    visited.insert(neighbor);
                    queue.push_back(neighbor);
                }
            }
        }
        if group.len() < 2 && data.plane.aperture < 0.5 {
            continue;
        }
        let normal = normalize3(data.plane.normal());
        if normal == [0.0; 3] {
            continue;
        }
        let up = if normal[1].abs() < 0.9 {
            [0.0, 1.0, 0.0]
        } else {
            [1.0, 0.0, 0.0]
        };
        let tangent_u = normalize3(cross(up, normal));
        let tangent_v = cross(normal, tangent_u);
        let mut center = [0.0f32; 3];
        for cell in &group {
            center[0] += complex.support.origin[0] + (cell[0] as f32 + 0.5) * options.cell;
            center[1] += complex.support.origin[1] + (cell[1] as f32 + 0.5) * options.cell;
            center[2] += complex.support.origin[2] + (cell[2] as f32 + 0.5) * options.cell;
        }
        for axis in 0..3 {
            center[axis] /= group.len() as f32;
        }
        let mut low = [f32::INFINITY; 2];
        let mut high = [f32::NEG_INFINITY; 2];
        for cell in &group {
            let point = [
                complex.support.origin[0] + (cell[0] as f32 + 0.5) * options.cell,
                complex.support.origin[1] + (cell[1] as f32 + 0.5) * options.cell,
                complex.support.origin[2] + (cell[2] as f32 + 0.5) * options.cell,
            ];
            let delta = [
                point[0] - center[0],
                point[1] - center[1],
                point[2] - center[2],
            ];
            let u = delta[0] * tangent_u[0] + delta[1] * tangent_u[1] + delta[2] * tangent_u[2];
            let v = delta[0] * tangent_v[0] + delta[1] * tangent_v[1] + delta[2] * tangent_v[2];
            low[0] = low[0].min(u);
            low[1] = low[1].min(v);
            high[0] = high[0].max(u);
            high[1] = high[1].max(v);
        }
        forms.push(FormSpec {
            center,
            normal,
            tangent_u,
            tangent_v,
            half_extent: [
                (high[0] - low[0]) * 0.5 + options.cell * 0.5,
                (high[1] - low[1]) * 0.5 + options.cell * 0.5,
            ],
            material: data.material,
            provenance: group
                .iter()
                .map(|cell| {
                    cells
                        .get(cell)
                        .map(|data| data.provenance)
                        .unwrap_or(data.provenance)
                })
                .fold(data.provenance, |a, b| a.join(b)),
            regions: group.len() as u32,
        });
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
    fn empty_brick_is_empty_not_error() {
        let seed = test_seed();
        let brick =
            unfold_brick(&seed, BrickKey::new(50, 0, 50), UnfoldOptions::default()).unwrap();
        assert_eq!(brick.stats.regions, 0);
        assert!(brick.forms.is_empty());
    }
}
