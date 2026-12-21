//! One contact/order field compiled from the measured seed biome (§15.10).
//!
//! Regions are extended p-set carriers of measured invariants (extents,
//! aperture, plane family, materials, light, features); contacts carry the
//! measured adjacency/portal weights. This is the shared pre-space record for
//! observed and inferred projections, not two separate world descriptions.

use rheo_holomovement::{
    BoundaryLink, Complex, ContactMatrix, OrderHierarchy, PSet, PreSpaceComplex, Provenance,
    RegionChart, RegionId,
};
use rheo_holomovement::biome::BiomeFrame;

use crate::implicate::{BiomeContact, BiomeRegion, ImplicateSeed};
use crate::observed_world::MeasuredSupportFrame;
use crate::provenance::Origin;

pub const CONTACT_FIELD_CHANNELS: usize = 16;
pub const CONTACT_FIELD_MAX_NEIGHBORS: usize = 8;

#[derive(Clone, Debug)]
pub struct ContactField {
    pub complex: PreSpaceComplex,
    pub regions: Vec<BiomeRegion>,
    pub contacts: Vec<BiomeContact>,
    /// Directed measured contact motors `(from, to, translation, yaw, scale)`.
    pub measured_motors: Vec<(u16, u16, [f32; 3], f32, f32)>,
    /// Measured atom-material -> biome-material p-set correspondence.
    pub material_map: std::collections::BTreeMap<u16, u16>,
    /// Squared albedo + form-penalty distance of each correspondence.
    pub material_distance: std::collections::BTreeMap<u16, f32>,
    /// Observed shell atom support per region (unique material assignment).
    pub observed_support: Vec<ObservedAtomSupport>,
    /// Measured world-space support plane frames per region (floor/wall/ceiling)
    /// in the field's scene gauge.
    pub support_frames: Vec<[Option<MeasuredSupportFrame>; 3]>,
    /// Observed shell atoms aligned to measured support frames; unmatched
    /// atoms remain labelled horizon.
    pub shell_alignment: ShellAlignment,
    /// Measured evidence-to-scene gauge similarity carried by the biome.
    pub frame: Option<BiomeFrame>,
    pub atoms_assigned: usize,
    pub atoms_ambiguous: usize,
    pub atoms_unassigned: usize,
    /// Measured region-level recurrent motors carried by the seed.
    pub seed_motors: usize,
    /// Contacts carrying a measured transition motor (if any).
    pub contact_motors: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ObservedAtomSupport {
    pub region: u16,
    pub atoms: usize,
    pub centroid: [f32; 3],
    pub rms_radius: f32,
    pub normal_agreement: f32,
    pub residual_mean: f32,
}

/// Observed shell alignment against measured support frame planes. A match
/// requires the frame's measured material p-set, plane distance within
/// `SHELL_ALIGNMENT_PLANE_TOLERANCE`, normal angle within
/// `SHELL_ALIGNMENT_NORMAL_TOLERANCE`, and in-plane position within the
/// frame's measured half-extents; everything else is labelled horizon.
pub const SHELL_ALIGNMENT_PLANE_TOLERANCE: f32 = 0.10;
pub const SHELL_ALIGNMENT_NORMAL_TOLERANCE: f32 = 0.30;

#[derive(Clone, Debug, PartialEq)]
pub struct ShellAlignment {
    pub atoms: usize,
    pub matched: usize,
    pub unmatched: usize,
    /// Matched atoms whose frame material equals the appearance-mapped material.
    pub material_matched: usize,
    pub plane_distance_mean: f32,
    pub plane_distance_max: f32,
    pub normal_angle_mean: f32,
    pub normal_angle_max: f32,
    pub region_atoms: Vec<usize>,
}

fn albedo_sq_distance(a: [f32; 3], b: [f32; 3]) -> f32 {
    (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)
}

fn region_material_set(region: &BiomeRegion) -> std::collections::BTreeSet<u16> {
    let mut set: std::collections::BTreeSet<u16> = region.materials.into_iter().collect();
    if let Some(detail) = &region.detail {
        set.extend(detail.support_materials);
    }
    set
}

#[derive(Clone, Debug, PartialEq)]
pub struct MeasuredUnfold {
    pub poses: std::collections::BTreeMap<u16, ([f32; 3], f32)>,
    pub horizon_edges: usize,
    pub reached_regions: usize,
    pub total_regions: usize,
    /// Edges whose both endpoints were already posed (cycle check).
    pub cycle_edges: usize,
    pub cycle_center_error_max: f32,
    pub cycle_yaw_error_max: f32,
}

fn wrap_angle(angle: f32) -> f32 {
    let mut wrapped = angle;
    while wrapped > std::f32::consts::PI {
        wrapped -= std::f32::consts::TAU;
    }
    while wrapped < -std::f32::consts::PI {
        wrapped += std::f32::consts::TAU;
    }
    wrapped
}

fn rotor_yaw(rotor: [f32; 4]) -> f32 {
    let (x, y, z, w) = (rotor[0], rotor[1], rotor[2], rotor[3]);
    (2.0 * (w * y + x * z)).atan2(1.0 - 2.0 * (y * y + z * z))
}

impl ContactField {
    /// Unfold only through measured contact motors; every unmeasured edge is a
    /// labelled implicate horizon, never an invented room transform.
    pub fn unfold_measured_geometry(&self, start: u16) -> MeasuredUnfold {
        let total_regions = self.regions.len();
        let mut poses = std::collections::BTreeMap::new();
        if start as usize >= total_regions {
            return MeasuredUnfold {
                poses,
                horizon_edges: 0,
                reached_regions: 0,
                total_regions,
                cycle_edges: 0,
                cycle_center_error_max: 0.0,
                cycle_yaw_error_max: 0.0,
            };
        }
        let mut motors = std::collections::BTreeMap::new();
        for &(from, to, translation, yaw, scale) in &self.measured_motors {
            motors.insert((from, to), (translation, yaw, scale));
        }
        poses.insert(start, ([0.0; 3], 0.0));
        let mut queue = std::collections::VecDeque::from([start]);
        let mut horizon_edges = 0usize;
        let mut cycle_edges = 0usize;
        let mut cycle_center_error_max = 0.0f32;
        let mut cycle_yaw_error_max = 0.0f32;
        let mut visited_edges = std::collections::BTreeSet::new();
        while let Some(region) = queue.pop_front() {
            let (center, yaw) = poses[&region];
            let mut neighbors: Vec<u16> = self
                .complex
                .contact
                .neighbors(RegionId(region as u64))
                .into_iter()
                .filter_map(|id| u16::try_from(id.0).ok())
                .filter(|neighbor| *neighbor != region && (*neighbor as usize) < total_regions)
                .collect();
            neighbors.sort_unstable();
            neighbors.dedup();
            for neighbor in neighbors {
                if !visited_edges.insert((region, neighbor)) {
                    continue;
                }
                let Some(&(translation, motor_yaw, scale)) = motors.get(&(region, neighbor))
                else {
                    horizon_edges += 1;
                    continue;
                };
                let (s, c) = yaw.sin_cos();
                let tx = translation[0] * scale;
                let ty = translation[1] * scale;
                let tz = translation[2] * scale;
                let delta = [c * tx + s * tz, ty, -s * tx + c * tz];
                let predicted = (
                    [
                        center[0] + delta[0],
                        center[1] + delta[1],
                        center[2] + delta[2],
                    ],
                    yaw + motor_yaw,
                );
                if let Some(&(existing_center, existing_yaw)) = poses.get(&neighbor) {
                    cycle_edges += 1;
                    let dx = predicted.0[0] - existing_center[0];
                    let dy = predicted.0[1] - existing_center[1];
                    let dz = predicted.0[2] - existing_center[2];
                    cycle_center_error_max =
                        cycle_center_error_max.max((dx * dx + dy * dy + dz * dz).sqrt());
                    cycle_yaw_error_max = cycle_yaw_error_max
                        .max(wrap_angle(predicted.1 - existing_yaw).abs());
                } else {
                    poses.insert(neighbor, predicted);
                    queue.push_back(neighbor);
                }
            }
        }
        MeasuredUnfold {
            reached_regions: poses.len(),
            poses,
            horizon_edges,
            total_regions,
            cycle_edges,
            cycle_center_error_max,
            cycle_yaw_error_max,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ContactFieldSummary {
    pub regions: usize,
    pub contacts: usize,
    pub max_degree: usize,
    pub locally_connected: bool,
    pub observed_regions: usize,
    pub inferred_regions: usize,
    pub contact_motors: usize,
    pub seed_motors: usize,
    pub channels: usize,
}

impl ContactField {
    pub fn summary(&self) -> ContactFieldSummary {
        let observed_regions = self
            .complex
            .regions
            .values()
            .filter(|region| region.provenance == Provenance::Observed)
            .count();
        ContactFieldSummary {
            regions: self.regions.len(),
            contacts: self.contacts.len(),
            max_degree: self.complex.contact.max_degree(),
            locally_connected: self
                .complex
                .contact
                .locally_connected(CONTACT_FIELD_MAX_NEIGHBORS),
            observed_regions,
            inferred_regions: self.regions.len().saturating_sub(observed_regions),
            contact_motors: self.contact_motors,
            seed_motors: self.seed_motors,
            channels: CONTACT_FIELD_CHANNELS,
        }
    }
}

fn region_channels(seed: &ImplicateSeed, region: &BiomeRegion) -> [f32; CONTACT_FIELD_CHANNELS] {
    let detail = region.detail.as_ref();
    let mat = |index: u16| {
        seed.materials
            .get(index as usize)
            .map(|material| material.albedo)
            .unwrap_or([0.0; 3])
    };
    let wall = mat(region.materials[0]);
    let floor = mat(region.materials[2]);
    let accent = mat(region.materials[1]);
    let luma = |rgb: [f32; 3]| 0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2];
    let chroma = |rgb: [f32; 3]| {
        let hi = rgb[0].max(rgb[1]).max(rgb[2]);
        let lo = rgb[0].min(rgb[1]).min(rgb[2]);
        if hi > 1.0e-6 { (hi - lo) / hi } else { 0.0 }
    };
    let openness = detail.map_or(region.aperture, |d| d.openness);
    let ceiling_openness = detail.map_or(0.0, |d| d.ceiling_openness);
    let sky_openness = detail.map_or(0.0, |d| d.sky_openness);
    let portal_width = detail.map_or(0.0, |d| d.portal_width);
    let portal_height = detail.map_or(0.0, |d| d.portal_height);
    let portal_offset = detail.map_or(0.0, |d| d.portal_offset);
    let light = detail.map_or(region.light, |d| d.measured_light);
    let feature_emission = detail.map_or(region.light[0], |d| d.max_feature_emission);
    [
        region.extent[0],
        region.extent[1],
        region.extent[2],
        region.aperture,
        openness,
        ceiling_openness,
        sky_openness,
        portal_width,
        portal_height,
        portal_offset,
        light[0],
        light[1],
        luma(wall),
        luma(floor),
        chroma(accent),
        feature_emission,
    ]
}

fn region_provenance(region: &BiomeRegion) -> Provenance {
    match region.provenance {
        Origin::Observed => Provenance::Observed,
        Origin::Unknown | Origin::Unsupported => Provenance::Unknown,
        _ => Provenance::Inferred,
    }
}

/// Compile the measured seed biome into one p-set/contact field.
pub fn compile_contact_field(seed: &ImplicateSeed) -> Result<ContactField, String> {
    let biome = seed
        .biome
        .as_ref()
        .filter(|biome| !biome.regions.is_empty())
        .ok_or("contact field requires a measured biome")?;
    let count = biome.regions.len();
    if count > 4096 {
        return Err("contact field region count exceeds bound".into());
    }
    let frame = biome.frame;
    let mut charts = Vec::with_capacity(count);
    let mut p_sets = PSet::new(CONTACT_FIELD_CHANNELS)?;
    let mut contacts = ContactMatrix::new();
    let mut measured_motors = Vec::new();
    let measured_contact = |a: u16, b: u16| -> Option<BiomeContact> {
        biome
            .contacts
            .iter()
            .copied()
            .find(|c| (c.a == a && c.b == b) || (c.a == b && c.b == a))
    };
    for (index, region) in biome.regions.iter().enumerate() {
        let id = RegionId(index as u64);
        let channels = region_channels(seed, region);
        if channels.iter().any(|value| !value.is_finite()) {
            return Err(format!("contact field region {index} channel is not finite"));
        }
        p_sets.set(
            id,
            channels
                .iter()
                .map(|value| Complex::new(*value as f64, 0.0))
                .collect(),
        )?;
        let detail = region.detail.as_ref();
        for (slot, neighbor) in region.contact.iter().enumerate() {
            if *neighbor == u16::MAX || *neighbor as usize >= count || *neighbor as usize == index {
                continue;
            }
            let measured = measured_contact(index as u16, *neighbor);
            let transmission = measured
                .map(|c| c.transmission.clamp(0.0, 1.0))
                .or_else(|| {
                    detail
                        .and_then(|d| d.contact_weights.get(slot).copied())
                        .filter(|w| w.is_finite() && *w > 0.0)
                        .map(|w| w.clamp(0.0, 1.0))
                })
                .unwrap_or(0.25);
            let aperture = measured
                .map(|c| c.aperture.clamp(0.0, 1.0) as f64)
                .unwrap_or_else(|| region.aperture.clamp(0.0, 1.0) as f64);
            contacts.set(
                id,
                RegionId(*neighbor as u64),
                Complex::new(transmission as f64, aperture),
            )?;
        }
    }
    // Every measured biome contact enters the field symmetrically; the
    // top-4 region slot arrays are a compact legacy summary, not the whole
    // contact graph.
    for contact in &biome.contacts {
        if contact.a as usize >= count
            || contact.b as usize >= count
            || contact.a == contact.b
        {
            continue;
        }
        let weight = Complex::new(
            contact.transmission.clamp(0.0, 1.0) as f64,
            contact.aperture.clamp(0.0, 1.0) as f64,
        );
        contacts.set(RegionId(contact.a as u64), RegionId(contact.b as u64), weight)?;
        contacts.set(RegionId(contact.b as u64), RegionId(contact.a as u64), weight)?;
    }
    for (index, region) in biome.regions.iter().enumerate() {
        let id = RegionId(index as u64);
        let detail = region.detail.as_ref();
        let boundary = contacts
            .neighbors(id)
            .into_iter()
            .map(|neighbor| BoundaryLink {
                neighbor,
                orientation: 1,
                measure: contacts.get(id, neighbor).norm().max(1.0e-4),
            })
            .collect();
        charts.push(RegionChart {
            id,
            scale: 0,
            rank: 3,
            measure: (region.extent[0] * region.extent[1] * region.extent[2]).max(1.0e-6) as f64,
            boundary,
            provenance: region_provenance(region),
            uncertainty: detail.map_or(1.0, |d| (1.0 - d.confidence.clamp(0.0, 1.0)) as f64),
        });
    }
    let orders = vec![OrderHierarchy::from_samples(&[0.0, 1.0, 2.0, 3.0], 2)?];
    let complex = PreSpaceComplex::new(charts, p_sets, contacts, orders)?;
    complex.validate()?;

    // Measured contact motors map contact.a -> contact.b; emit both directed
    // edges with the exact inverse motor so reverse unfold closes on the same
    // frame.
    let mut contact_motors = 0usize;
    let mut seen_measured = std::collections::BTreeSet::new();
    for contact in &biome.contacts {
        if contact.a as usize >= count
            || contact.b as usize >= count
            || contact.a == contact.b
        {
            continue;
        }
        let key = (
            contact.a.min(contact.b),
            contact.a.max(contact.b),
        );
        if !seen_measured.insert(key) {
            continue;
        }
        let Some(motor) = contact.detail.and_then(|detail| detail.motor) else {
            continue;
        };
        contact_motors += 1;
        let yaw = rotor_yaw(motor.rotor);
        let (s, c) = yaw.sin_cos();
        let t = motor.translation;
        let inverse = [-c * t[0] + s * t[2], -t[1], -s * t[0] - c * t[2]];
        let (forward, backward) = match frame {
            Some(frame) => (
                frame.to_scene_translation(t),
                frame.to_scene_translation(inverse),
            ),
            None => (t, inverse),
        };
        measured_motors.push((contact.a, contact.b, forward, yaw, motor.scale));
        measured_motors.push((contact.b, contact.a, backward, -yaw, motor.scale));
    }

    // Unify material identity through measured appearance p-sets instead of
    // palette indices: voxel atoms and biome regions come from distinct
    // material tables in the seed.
    let mut biome_materials = std::collections::BTreeSet::new();
    for region in &biome.regions {
        biome_materials.extend(region_material_set(region));
    }
    for object in &biome.objects {
        biome_materials.insert(object.material);
    }
    if let Some(meta) = &biome.world_merge {
        for track in &meta.process_tracks {
            biome_materials.insert(track.material);
        }
    }
    let atom_materials: std::collections::BTreeSet<u16> =
        seed.atoms.iter().map(|atom| atom.material).collect();
    let mut material_map = std::collections::BTreeMap::new();
    let mut material_distance = std::collections::BTreeMap::new();
    for atom_material in atom_materials {
        let Some(source) = seed.materials.get(atom_material as usize) else {
            continue;
        };
        let mut best: Option<(f32, u16)> = None;
        for &candidate in &biome_materials {
            let Some(target) = seed.materials.get(candidate as usize) else {
                continue;
            };
            let score = albedo_sq_distance(source.albedo, target.albedo)
                + if source.form == target.form { 0.0 } else { 0.0025 };
            if best.is_none_or(|(s, idx)| {
                score < s - 1.0e-9 || ((score - s).abs() <= 1.0e-9 && candidate < idx)
            }) {
                best = Some((score, candidate));
            }
        }
        if let Some((score, candidate)) = best {
            material_map.insert(atom_material, candidate);
            material_distance.insert(atom_material, score);
        }
    }
    let region_sets: Vec<std::collections::BTreeSet<u16>> =
        biome.regions.iter().map(region_material_set).collect();
    let mut accum = vec![(0usize, [0.0f64; 3], 0.0f64, 0.0f64, 0.0f64); count];
    let mut atoms_assigned = 0usize;
    let mut atoms_ambiguous = 0usize;
    let mut atoms_unassigned = 0usize;
    for atom in &seed.atoms {
        if atom.provenance != Origin::Observed || atom.plane.is_free_space() {
            continue;
        }
        let Some(&mapped) = material_map.get(&atom.material) else {
            atoms_unassigned += 1;
            continue;
        };
        let matching: Vec<usize> = region_sets
            .iter()
            .enumerate()
            .filter(|(_, set)| set.contains(&mapped))
            .map(|(index, _)| index)
            .collect();
        if matching.len() == 1 {
            let region = matching[0];
            let acc = &mut accum[region];
            acc.0 += 1;
            for axis in 0..3 {
                acc.1[axis] += f64::from(atom.position[axis]);
            }
            let family = biome.regions[region].plane_family;
            acc.2 += (atom.plane.normal[0] * family[0]
                + atom.plane.normal[1] * family[1]
                + atom.plane.normal[2] * family[2])
                .abs() as f64;
            acc.3 += f64::from(atom.residual);
            for axis in 0..3 {
                acc.4 += f64::from(atom.position[axis]) * f64::from(atom.position[axis]);
            }
            atoms_assigned += 1;
        } else if matching.len() > 1 {
            atoms_ambiguous += 1;
        } else {
            atoms_unassigned += 1;
        }
    }
    let mut observed_support = Vec::new();
    let support_frames: Vec<[Option<MeasuredSupportFrame>; 3]> = biome
        .regions
        .iter()
        .map(|region| {
            region
                .detail
                .map(|detail| detail.support_frames)
                .unwrap_or([None; 3])
                .map(|slot| {
                    slot.map(|frame_slot| match frame {
                        Some(frame) => MeasuredSupportFrame {
                            center: frame.to_scene_point(frame_slot.center),
                            normal: frame.to_scene_direction(frame_slot.normal),
                            extent: frame.to_scene_extent(frame_slot.extent),
                            material: frame_slot.material,
                        },
                        None => frame_slot,
                    })
                })
        })
        .collect();
    for (index, &(n, sum, normal_sum, residual_sum, square_sum)) in accum.iter().enumerate() {
        if n == 0 {
            continue;
        }
        let centroid64 = [sum[0] / n as f64, sum[1] / n as f64, sum[2] / n as f64];
        let centroid = [centroid64[0] as f32, centroid64[1] as f32, centroid64[2] as f32];
        let mean_square = square_sum / n as f64;
        let center_square = centroid64[0].powi(2) + centroid64[1].powi(2) + centroid64[2].powi(2);
        observed_support.push(ObservedAtomSupport {
            region: index as u16,
            atoms: n,
            centroid,
            rms_radius: (mean_square - center_square).max(0.0).sqrt() as f32,
            normal_agreement: (normal_sum / n as f64) as f32,
            residual_mean: (residual_sum / n as f64) as f32,
        });
    }
    let mut shell_alignment = ShellAlignment {
        atoms: 0,
        matched: 0,
        unmatched: 0,
        material_matched: 0,
        plane_distance_mean: 0.0,
        plane_distance_max: 0.0,
        normal_angle_mean: 0.0,
        normal_angle_max: 0.0,
        region_atoms: vec![0; count],
    };
    let mut aligned_plane_sum = 0.0f32;
    let mut aligned_angle_sum = 0.0f32;
    for atom in &seed.atoms {
        if atom.provenance != Origin::Observed || atom.plane.is_free_space() {
            continue;
        }
        shell_alignment.atoms += 1;
        let mapped = material_map.get(&atom.material).copied();
        let mut best: Option<(f32, usize, bool, f32, f32, u16)> = None;
        for (region, frames) in support_frames.iter().enumerate() {
            for frame in frames.iter().flatten() {
                let distance = frame.plane_distance(atom.position).abs();
                let dot = (atom.plane.normal[0] * frame.normal[0]
                    + atom.plane.normal[1] * frame.normal[1]
                    + atom.plane.normal[2] * frame.normal[2])
                    .abs()
                    .clamp(0.0, 1.0);
                let angle = dot.acos();
                let (tu, tv) = MeasuredSupportFrame::tangent_basis(frame.normal);
                let local = [
                    atom.position[0] - frame.center[0],
                    atom.position[1] - frame.center[1],
                    atom.position[2] - frame.center[2],
                ];
                let u = local[0] * tu[0] + local[1] * tu[1] + local[2] * tu[2];
                let v = local[0] * tv[0] + local[1] * tv[1] + local[2] * tv[2];
                let inside = u.abs() <= frame.extent[0] && v.abs() <= frame.extent[1];
                let material_bonus = if mapped == Some(frame.material) { 0.0 } else { 1.0e-4 };
                let score = distance + 0.25 * angle + material_bonus;
                if best.is_none_or(|(best_score, ..)| score < best_score) {
                    best = Some((score, region, inside, distance, angle, frame.material));
                }
            }
        }
        match best {
            Some((_, region, true, distance, angle, material))
                if distance <= SHELL_ALIGNMENT_PLANE_TOLERANCE
                    && angle <= SHELL_ALIGNMENT_NORMAL_TOLERANCE =>
            {
                shell_alignment.matched += 1;
                shell_alignment.region_atoms[region] += 1;
                if mapped == Some(material) {
                    shell_alignment.material_matched += 1;
                }
                aligned_plane_sum += distance;
                aligned_angle_sum += angle;
                shell_alignment.plane_distance_max =
                    shell_alignment.plane_distance_max.max(distance);
                shell_alignment.normal_angle_max =
                    shell_alignment.normal_angle_max.max(angle);
            }
            _ => shell_alignment.unmatched += 1,
        }
    }
    if shell_alignment.matched > 0 {
        shell_alignment.plane_distance_mean =
            aligned_plane_sum / shell_alignment.matched as f32;
        shell_alignment.normal_angle_mean =
            aligned_angle_sum / shell_alignment.matched as f32;
    }
    Ok(ContactField {
        complex,
        regions: biome.regions.clone(),
        contacts: biome.contacts.clone(),
        measured_motors,
        material_map,
        material_distance,
        observed_support,
        support_frames,
        shell_alignment,
        frame,
        atoms_assigned,
        atoms_ambiguous,
        atoms_unassigned,
        seed_motors: seed.motors.len(),
        contact_motors,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::implicate::{
        BiomeContact, BiomeContactDetail, BiomeTransitionMotor, SeedAtom, SeedBiome,
        SeedBiomeMethods, SeedBounds, SeedHeat, SeedMaterial, SeedMotor, SeedPlane, SeedRoom,
    };

    fn synthetic_seed() -> ImplicateSeed {
        let bounds = SeedBounds::new([-2.0; 3], [2.0; 3]).unwrap();
        let mut seed = ImplicateSeed::new(0.25, bounds, 2, [7u8; 32]).unwrap();
        let material = seed
            .push_material(SeedMaterial {
                albedo: [0.4, 0.35, 0.3],
                roughness: 0.6,
                form: 0,
                weight: 1.0,
            })
            .unwrap();
        for _ in 0..2 {
            seed.rooms.push(SeedRoom {
                wall: material,
                accent: material,
                floor: material,
                ceiling: material,
                weight: 1.0,
                width_scale: 1.0,
                depth_scale: 1.0,
                height_scale: 1.0,
                opening_share: 0.2,
                neighbors: [u16::MAX; 4],
            });
        }
        let mut biome = SeedBiome::from_implicate(&seed, [3u8; 32]).unwrap();
        biome.regions[0].extent = [1.5, 1.25, 2.0];
        biome.regions[1].extent = [2.0, 1.5, 2.5];
        biome.regions[0].contact = [1, u16::MAX, u16::MAX, u16::MAX];
        biome.regions[1].contact = [0, u16::MAX, u16::MAX, u16::MAX];
        biome.contacts = vec![BiomeContact {
            a: 0,
            b: 1,
            aperture: 0.25,
            transmission: 0.8,
            weight: 1.0,
            provenance: Origin::Observed,
            detail: Some(BiomeContactDetail {
                transitions: 1,
                measured_weight: 1.0,
                confidence: 1.0,
                portal_width: 0.3,
                portal_height: 0.4,
                portal_offset: 0.0,
                open_sky_share: 0.0,
                dihedral: Some(0.0),
                level_delta: Some(0.0),
                motor: Some(BiomeTransitionMotor {
                    rotor: [0.0, 0.0, 0.0, 1.0],
                    translation: [2.0, 0.0, 0.0],
                    scale: 1.0,
                }),
                provenance: crate::provenance::ProvenanceRecord::new(
                    Origin::Observed,
                    crate::provenance::ProducerRelation::ObservedEvidence,
                    0,
                ),
            }),
        }];
        seed.biome = Some(biome);
        seed.push_motor(SeedMotor::new([1.0, 0.0, 0.0], [0.0, 0.0, 0.0, 1.0], 1.0, 1).unwrap())
            .unwrap();
        seed
    }

    #[test]
    fn synthetic_contact_field_preserves_region_psets_and_contacts() {
        let seed = synthetic_seed();
        let field = compile_contact_field(&seed).expect("contact field");
        let summary = field.summary();
        assert_eq!(summary.regions, 2);
        assert_eq!(summary.channels, CONTACT_FIELD_CHANNELS);
        assert!(summary.locally_connected);
        assert_eq!(summary.seed_motors, 1);
        let region0 = field
            .complex
            .p_sets
            .values(RegionId(0))
            .expect("region 0 p-set");
        assert_eq!(region0[0], Complex::new(1.5, 0.0));
        assert_eq!(region0[1], Complex::new(1.25, 0.0));
        assert_eq!(region0[2], Complex::new(2.0, 0.0));
        assert!(field.complex.contact.get(RegionId(0), RegionId(1)).norm() > 0.0);
        assert_eq!(summary.contact_motors, 1);
        let unfolded = field.unfold_measured_geometry(0);
        assert_eq!(unfolded.reached_regions, 2);
        assert_eq!(unfolded.horizon_edges, 0);
        assert_eq!(unfolded.poses[&1].0, [2.0, 0.0, 0.0]);
        let mut missing = field.clone();
        missing.measured_motors.clear();
        let horizon = missing.unfold_measured_geometry(0);
        assert_eq!(horizon.reached_regions, 1);
        assert!(horizon.horizon_edges > 0);
        assert!(compile_contact_field(&ImplicateSeed::new(
            0.25,
            SeedBounds::new([-1.0; 3], [1.0; 3]).unwrap(),
            1,
            [0u8; 32],
        )
        .unwrap())
        .is_err());
    }

    #[test]
    fn synthetic_measured_contact_survives_missing_region_slot() {
        let seed = synthetic_seed();
        let mut slotless = seed.clone();
        let biome = slotless.biome.as_mut().unwrap();
        biome.regions[0].contact = [u16::MAX; 4];
        biome.regions[1].contact = [u16::MAX; 4];
        let field = compile_contact_field(&slotless).expect("contact field");
        assert!(field.complex.contact.get(RegionId(0), RegionId(1)).norm() > 0.0);
        assert!(field.complex.contact.get(RegionId(1), RegionId(0)).norm() > 0.0);
        let unfolded = field.unfold_measured_geometry(0);
        assert_eq!(unfolded.reached_regions, 2);
        assert_eq!(unfolded.horizon_edges, 0);
    }

    #[test]
    fn synthetic_measured_motor_inverse_roundtrips_with_cycle_closure() {
        let mut seed = synthetic_seed();
        let half = std::f32::consts::FRAC_PI_4;
        if let Some(detail) = seed
            .biome
            .as_mut()
            .and_then(|biome| biome.contacts.first_mut())
            .and_then(|contact| contact.detail.as_mut())
            .and_then(|detail| detail.motor.as_mut())
        {
            detail.rotor = [0.0, half.sin(), 0.0, half.cos()];
            detail.translation = [2.0, 0.0, 0.0];
        }
        let field = compile_contact_field(&seed).expect("contact field");
        let forward = field.unfold_measured_geometry(0);
        assert_eq!(forward.reached_regions, 2);
        assert_eq!(forward.cycle_edges, 1);
        assert!(forward.cycle_center_error_max < 1.0e-4);
        assert!(forward.cycle_yaw_error_max < 1.0e-4);
        assert!((forward.poses[&1].0[0] - 2.0).abs() < 1.0e-4);
        assert!((forward.poses[&1].1 - std::f32::consts::FRAC_PI_2).abs() < 1.0e-4);
        let reverse = field.unfold_measured_geometry(1);
        assert_eq!(reverse.reached_regions, 2);
        assert!(reverse.cycle_center_error_max < 1.0e-4);
        assert!((reverse.poses[&0].0[2] + 2.0).abs() < 1.0e-4);
        assert!((reverse.poses[&0].1 + std::f32::consts::FRAC_PI_2).abs() < 1.0e-4);
    }

    #[test]
    fn synthetic_contact_field_maps_measured_atom_material_and_support() {
        let mut seed = synthetic_seed();
        let atom_material = seed
            .push_material(SeedMaterial {
                albedo: [0.3, 0.6, 0.2],
                roughness: 0.5,
                form: 3,
                weight: 1.0,
            })
            .unwrap();
        let biome_material = seed
            .push_material(SeedMaterial {
                albedo: [0.31, 0.59, 0.21],
                roughness: 0.5,
                form: 3,
                weight: 1.0,
            })
            .unwrap();
        assert_ne!(atom_material, biome_material);
        let biome = seed.biome.as_mut().unwrap();
        biome.regions[1].materials = [biome_material; 4];
        biome.regions[1].detail = None;
        biome.regions[1].plane_family = [1.0, 0.0, 0.0];
        for x in [2.0f32, 2.5] {
            seed.atoms.push(SeedAtom {
                position: [x, 0.5, -1.0],
                plane: SeedPlane::new([1.0, 0.0, 0.0], 0.0, 0.5, 0.5).unwrap(),
                distinction: [1.0, 1.0, 0.0, 1.0],
                heat: SeedHeat::new(0.1, 0.1, 0.1, 0.1).unwrap(),
                scale: 0,
                material: atom_material,
                provenance: Origin::Observed,
                observations: 3,
                residual: 0.01,
            });
        }
        let field = compile_contact_field(&seed).expect("contact field");
        assert_eq!(field.material_map.get(&atom_material), Some(&biome_material));
        assert_eq!(field.atoms_assigned, 2);
        assert_eq!(field.atoms_ambiguous, 0);
        let support = field
            .observed_support
            .iter()
            .find(|support| support.region == 1)
            .expect("region 1 support");
        assert_eq!(support.atoms, 2);
        assert!((support.centroid[0] - 2.25).abs() < 1.0e-6);
        assert!((support.centroid[1] - 0.5).abs() < 1.0e-6);
        assert!((support.normal_agreement - 1.0).abs() < 1.0e-6);
    }

    #[test]
    fn canonical_seed_contact_fields_compile_with_aperture_contacts() {
        for (name, path) in [
            ("q2", "/mnt/storage/opencode/e3t_rebuild/q2_clean3/seed.seed"),
            ("pac", "/mnt/storage/opencode/e3t_rebuild/pacman_30/seed.seed"),
        ] {
            let Ok(bytes) = std::fs::read(path) else {
                continue;
            };
            let seed = ImplicateSeed::decode(&bytes).expect("seed decode");
            let field = compile_contact_field(&seed).expect("contact field");
            let summary = field.summary();
            assert!(summary.regions >= 3, "{name}: regions {}", summary.regions);
            assert!(summary.contacts > 0, "{name}: contacts {}", summary.contacts);
            assert_eq!(
                summary.locally_connected,
                summary.max_degree <= CONTACT_FIELD_MAX_NEIGHBORS,
                "{name}: locally_connected must follow the local degree bound"
            );
            if name == "q2" {
                // Video-theme contacts are near-dense (41 measured pairs over
                // 10 regions); that is an honest over-connected horizon, not
                // a sparse locally-unfoldable spatial chart.
                assert_eq!(summary.max_degree, 9, "q2 measured contact degree");
                assert!(!summary.locally_connected, "q2 must be horizon");
            }
            assert!(
                field.complex.contact.entries().len() >= 2,
                "{name}: contact matrix empty"
            );
            assert_eq!(summary.channels, CONTACT_FIELD_CHANNELS);
            assert!(field.complex.validate().is_ok());
            for region in field.complex.regions.values() {
                let values = field.complex.p_sets.values(region.id).expect("region p-set");
                assert_eq!(values.len(), CONTACT_FIELD_CHANNELS);
                assert!(values.iter().all(|value| value.is_finite()));
            }
            assert_eq!(
                field.complex.regions.len(),
                summary.observed_regions + summary.inferred_regions
            );
        }
    }
}
