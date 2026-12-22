//! Core cell/plane contact algebra: bounded region plane distinctions and
//! adjacent-region contact relations, with p-set projection bindings. This is
//! the pre-space boundary algebra used by the runtime cell complex, not a
//! second geometry authority.

use crate::complex::Complex;
use crate::prespace::{PSet, Provenance as CoreProvenance, RegionChart, RegionId};
use crate::provenance::{Origin, ProducerRelation, ProvenanceRecord};

fn producer_for_origin(origin: Origin) -> ProducerRelation {
    match origin {
        Origin::Observed | Origin::Mirrored => ProducerRelation::ObservedEvidence,
        Origin::Inferred | Origin::Hypothesized | Origin::NewInstance => {
            ProducerRelation::InferredClosure
        }
        _ => ProducerRelation::InferredClosure,
    }
}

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
    pub plane_count: u8,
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


fn core_provenance(origin: Origin) -> CoreProvenance {
    match origin {
        Origin::Observed | Origin::Mirrored | Origin::Relit => CoreProvenance::Observed,
        Origin::Inferred | Origin::Hybrid | Origin::NewInstance => CoreProvenance::Inferred,
        Origin::Hypothesized | Origin::Imported => CoreProvenance::Hypothesized,
        Origin::Unsupported | Origin::Unknown => CoreProvenance::Unknown,
    }
}

impl HolonRegion {
    /// Project this cell distinction into a core RegionChart record.
    pub fn to_region_chart(&self, id: RegionId) -> RegionChart {
        RegionChart {
            id,
            scale: 0,
            rank: if self.planes().is_empty() { 2 } else { 2 },
            measure: self.planes().iter().map(|plane| plane.transmission.max(0.0) as f64).sum::<f64>().max(1.0e-6),
            boundary: Vec::new(),
            provenance: core_provenance(self.provenance),
            uncertainty: 1.0 - self.distinction[0].clamp(0.0, 1.0) as f64,
        }
    }

    /// Project the region's distinction/material/aperture into a core PSet.
    /// Channels: distinction A/B/curvature/aperture, material, plane count,
    /// mean transmission.
    pub fn to_p_set(&self, channels: usize) -> Result<PSet, String> {
        if channels < 7 {
            return Err("cell p-set projection needs at least 7 channels".into());
        }
        let mut ps = PSet::new(channels)?;
        let mean_transmission = if self.planes().is_empty() {
            1.0
        } else {
            self.planes().iter().map(|plane| plane.transmission).sum::<f32>()
                / self.planes().len() as f32
        };
        let id = RegionId(self.leaf as u64);
        ps.set(
            id,
            vec![
                Complex::new(self.distinction[0] as f64, 0.0),
                Complex::new(self.distinction[1] as f64, 0.0),
                Complex::new(self.distinction[2] as f64, 0.0),
                Complex::new(self.distinction[3] as f64, 0.0),
                Complex::new(self.material as f64, 0.0),
                Complex::new(self.planes().len() as f64, 0.0),
                Complex::new(mean_transmission as f64, 0.0),
            ],
        )?;
        Ok(ps)
    }
}

impl HolonContact {
    /// Core contact weight derived from the shared-face transmission.
    pub fn core_weight(&self) -> Complex {
        Complex::new(self.transmission.max(0.0) as f64, 0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cell_region_projects_to_core_chart_and_p_set() {
        let plane = HolonPlane::new([0.0, 1.0, 0.0], 0.0, 0.8, 0.2).unwrap();
        let mut region = HolonRegion::from_planes(&[plane], 3, Origin::Inferred).unwrap();
        region.distinction = [0.7, 0.4, 0.2, 0.8];
        let chart = region.to_region_chart(RegionId(7));
        assert_eq!(chart.provenance, CoreProvenance::Inferred);
        let pset = region.to_p_set(7).unwrap();
        let values = pset.values(RegionId(0)).unwrap();
        assert!((values[0].re - 0.7).abs() < 1.0e-6);
        assert!((values[3].re - 0.8).abs() < 1.0e-6);
        assert_eq!(values[5].re as u32, 1);
        assert!((values[6].re - 0.2).abs() < 1.0e-6);
    }

    #[test]
    fn phase_and_aperture_preserve_cell_transmission() {
        let opaque = HolonPlane::new([1.0, 0.0, 0.0], 1.0, 1.0, 0.0).unwrap();
        let open = HolonPlane::new([0.0, 1.0, 0.0], 1.0, 0.0, 1.0).unwrap();
        let region = HolonRegion::from_planes(&[opaque, open], 0, Origin::Observed).unwrap();
        assert!((region.transmission_along([1.0, 1.0, 0.0]) - 0.0).abs() < 1.0e-6);
        assert!((region.transmission_along([1.0, 0.0, 0.0]) - 0.0).abs() < 1.0e-6);
        assert!(region.is_boundary());
    }
}
