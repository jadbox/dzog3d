//! Reference field-transport oracle on the one Holon support (Workstream B3).
//!
//! This is the CPU `flux(p, n)` path used to compare analytic fast moments
//! against the field transport. It reads the packed `HolonPack` that the
//! renderer already uploads (same support/geometry authority), turns opaque
//! boundary cells into occluders, and solves direct visibility plus one-bounce
//! diffuse exchange with the existing probe solver. It never creates a second
//! geometry world.

use serde::{Deserialize, Serialize};

use crate::gi::{direct_radiance, solve_probes, GiAabb, PointLight, Probe};
use crate::holon::{
    HolonPack, HOLON_CELL_BYTES, HOLON_HEADER_BYTES, HOLON_PLANE_BYTES,
};
use crate::provenance::Origin;

/// One reference transport sample at a probe.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ReferenceFlux {
    pub direct: f32,
    pub indirect: f32,
    pub total: f32,
    /// Shadowed/unshadowed direct ratio in `[0, 1]`.
    pub visibility: f32,
    pub provenance: Origin,
}

/// A reference cascade over several probes on the same support.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ReferenceCascade {
    pub samples: Vec<ReferenceFlux>,
    pub residual: f32,
    pub iterations: usize,
    pub occluders: usize,
}

fn f32_at(bytes: &[u8], offset: usize) -> Option<f32> {
    bytes
        .get(offset..offset + 4)
        .and_then(|slice| slice.try_into().ok())
        .map(f32::from_le_bytes)
}

fn i32_at(bytes: &[u8], offset: usize) -> Option<i32> {
    bytes
        .get(offset..offset + 4)
        .and_then(|slice| slice.try_into().ok())
        .map(i32::from_le_bytes)
}

fn u32_at(bytes: &[u8], offset: usize) -> Option<u32> {
    bytes
        .get(offset..offset + 4)
        .and_then(|slice| slice.try_into().ok())
        .map(u32::from_le_bytes)
}

/// Extract opaque boundary cell AABBs from the packed Holon support.
///
/// A boundary region is an occluder when at least one of its planes is not
/// fully transmissive. Open/free-space regions carry no plane set and are
/// skipped, so the occluders are the same coarse support the renderer and
/// shadow/GI strata consume.
pub fn holon_occluders(pack: &HolonPack) -> Vec<GiAabb> {
    let regions = pack.region_count as usize;
    if pack.cells.len() < regions * HOLON_CELL_BYTES
        || pack.headers.len() < regions * HOLON_HEADER_BYTES
    {
        return Vec::new();
    }
    let cell_size = pack.support_cell.max(1.0e-6);
    let mut occluders = Vec::new();
    for region in 0..regions {
        let header = region * HOLON_HEADER_BYTES;
        let Some(plane_count) = u32_at(&pack.headers, header + 32) else {
            continue;
        };
        if plane_count == 0 {
            continue;
        }
        let Some(plane_offset) = u32_at(&pack.headers, header + 52) else {
            continue;
        };
        let mut opaque = false;
        for plane in 0..plane_count as usize {
            let offset = (plane_offset as usize + plane) * HOLON_PLANE_BYTES;
            let Some(transmission) = f32_at(&pack.planes, offset + 20) else {
                continue;
            };
            if transmission.is_finite() && transmission < 0.5 {
                opaque = true;
                break;
            }
        }
        if !opaque {
            continue;
        }
        let cell_bytes = region * HOLON_CELL_BYTES;
        let (Some(cx), Some(cy), Some(cz)) = (
            i32_at(&pack.cells, cell_bytes),
            i32_at(&pack.cells, cell_bytes + 4),
            i32_at(&pack.cells, cell_bytes + 8),
        ) else {
            continue;
        };
        if cx < 0 || cy < 0 || cz < 0 {
            continue;
        }
        let min = [
            pack.support_origin[0] + cx as f32 * cell_size,
            pack.support_origin[1] + cy as f32 * cell_size,
            pack.support_origin[2] + cz as f32 * cell_size,
        ];
        let max = [
            min[0] + cell_size,
            min[1] + cell_size,
            min[2] + cell_size,
        ];
        occluders.push(GiAabb { min, max });
    }
    occluders
}

fn visibility(probe: &Probe, lights: &[PointLight], occluders: &[GiAabb]) -> Result<f32, String> {
    let open = direct_radiance(std::slice::from_ref(probe), lights, &[])?;
    let shadowed = direct_radiance(std::slice::from_ref(probe), lights, occluders)?;
    let open = open.first().copied().unwrap_or(0.0);
    let shadowed = shadowed.first().copied().unwrap_or(0.0);
    if open <= 1.0e-9 {
        return Ok(1.0);
    }
    Ok((shadowed / open).clamp(0.0, 1.0))
}

/// One reference `flux(p, n)` sample on the packed Holon support.
pub fn flux(
    pack: &HolonPack,
    probe: Probe,
    lights: &[PointLight],
    iterations: usize,
    tolerance: f32,
) -> Result<ReferenceFlux, String> {
    let cascade = flux_cascade(pack, &[probe], lights, iterations, tolerance)?;
    cascade
        .samples
        .into_iter()
        .next()
        .ok_or_else(|| "reference flux returned no sample".into())
}

/// Solve a reference cascade over probes on the same packed Holon support.
pub fn flux_cascade(
    pack: &HolonPack,
    probes: &[Probe],
    lights: &[PointLight],
    iterations: usize,
    tolerance: f32,
) -> Result<ReferenceCascade, String> {
    if probes.is_empty() {
        return Err("reference flux needs at least one probe".into());
    }
    let occluders = holon_occluders(pack);
    let solution = solve_probes(probes, lights, &occluders, iterations, tolerance)?;
    let mut samples = Vec::with_capacity(probes.len());
    for (probe, sample) in probes.iter().zip(&solution.samples) {
        samples.push(ReferenceFlux {
            direct: sample.direct,
            indirect: sample.indirect,
            total: sample.total,
            visibility: visibility(probe, lights, &occluders)?,
            provenance: sample.origin,
        });
    }
    Ok(ReferenceCascade {
        samples,
        residual: solution.residual,
        iterations: solution.iterations,
        occluders: occluders.len(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::holon::{HolonComplex, HolonPlane, HolonRegion, HolonSupport};

    fn pack() -> HolonPack {
        let support = HolonSupport::new([8, 8, 8], [0.0; 3], 0.5).expect("support");
        let mut complex = HolonComplex::new(support);
        let plane = HolonPlane::new([0.0, 1.0, 0.0], 0.0, 1.0, 0.0).expect("plane");
        let region = HolonRegion::from_planes(&[plane], 1, Origin::Inferred).expect("region");
        // Cell [2,4,2] spans [1.0,1.5]x[2.0,2.5]x[1.0,1.5]: it blocks the
        // vertical probe->light segment at [1.25, *, 1.25].
        complex.insert([2, 4, 2], region).expect("insert");
        complex.pack()
    }

    fn probe() -> Probe {
        Probe {
            position: [1.25, 1.25, 1.25],
            normal: [0.0, 1.0, 0.0],
            area: 1.0,
            albedo: 0.6,
        }
    }

    fn light() -> PointLight {
        PointLight {
            position: [1.25, 3.5, 1.25],
            intensity: 12.0,
            range: 10.0,
        }
    }

    #[test]
    fn occluders_are_extracted_from_packed_holon_cells() {
        let pack = pack();
        let occluders = holon_occluders(&pack);
        assert_eq!(occluders.len(), 1);
        assert_eq!(occluders[0].min, [1.0, 2.0, 1.0]);
        assert_eq!(occluders[0].max, [1.5, 2.5, 1.5]);
        // Empty pack produces no occluders.
        let empty = HolonComplex::new(
            HolonSupport::new([4, 4, 4], [0.0; 3], 0.5).expect("support"),
        )
        .pack();
        assert!(holon_occluders(&empty).is_empty());
    }

    #[test]
    fn flux_visibility_and_bounce_share_the_holon_support() {
        let pack = pack();
        let blocked = flux(&pack, probe(), &[light()], 8, 1.0e-5).expect("flux");
        assert_eq!(blocked.direct, 0.0, "opaque cell must occlude the light");
        assert_eq!(blocked.visibility, 0.0);
        assert_eq!(blocked.provenance, Origin::Unknown);

        // A light below the blocking cell reaches the probe directly.
        let below = PointLight {
            position: [1.25, 0.4, 1.25],
            intensity: 12.0,
            range: 10.0,
        };
        let open_probe = Probe {
            position: [1.25, 1.25, 1.25],
            normal: [0.0, -1.0, 0.0],
            area: 1.0,
            albedo: 0.6,
        };
        let open = flux(&pack, open_probe, &[below], 8, 1.0e-5).expect("flux");
        assert!(open.direct > 0.0);
        assert_eq!(open.visibility, 1.0);
        assert!(open.total >= open.direct);
        assert_eq!(open.provenance, Origin::Observed);

        // Cascade on the same support returns one sample per probe and uses
        // the same occluder set.
        let cascade = flux_cascade(&pack, &[open_probe, probe()], &[below], 8, 1.0e-5)
            .expect("cascade");
        assert_eq!(cascade.samples.len(), 2);
        assert_eq!(cascade.occluders, 1);
        assert!(cascade.residual.is_finite());
    }

    #[test]
    fn zero_lights_yields_no_radiance_but_is_deterministic() {
        let pack = pack();
        let a = flux(&pack, probe(), &[], 4, 1.0e-4).expect("flux");
        let b = flux(&pack, probe(), &[], 4, 1.0e-4).expect("flux");
        assert_eq!(a, b);
        assert_eq!(a.total, 0.0);
        assert_eq!(a.provenance, Origin::Unknown);
    }
}
