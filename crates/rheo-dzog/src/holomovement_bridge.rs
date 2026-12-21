//! Bridge from the versioned observed world record into the HV2 core pre-space
//! complex and `HolomovementSeed` (HM6 generator projection path).
//!
//! This is a lossless measurement transfer, not a second world record: every
//! region extent/weight/light/aperture/material value becomes a core p-set
//! channel; contacts become `C_ij`; chronology frames become observer
//! projection operators; the existing observed-world record remains the
//! source-measurement contract.

use std::collections::BTreeMap;

use rheo_holomovement::{
    BeableExcitation, BoundaryLink, DualTransform, HolomovementClock, HolomovementSeed,
    ObservedChartPatch, ObservedSpanChart, SharedBeableState,
};
pub use rheo_holomovement::{
    ChartClosureExtension, ChartControlKind, ChartFieldClosure, ChartFieldLine,
    ChartHoldoutEvaluation, ClosureConfig, ClosureRefusal, Complex, ContactMatrix,
    CoreAerialHazeClosure, CoreLightingCalibration, CoreMaterialClosure, CoreRenderProjection,
    CoreSurfaceTransport, HolomovementSeed as CoreSeed, InverseEvaluation, MotifChartBand,
    MotifChartExtraction, MotifHoldoutEvaluation, ObservationOperator, OrderHierarchy,
    HierarchicalOverlapHoldoutEvaluation, ObservedSpanChart as CoreObservedSpanChart,
    OverlapMotifHoldoutEvaluation, OverlapStencil, PSet, PreSpaceComplex, Provenance,
    RegionChart, RegionId, SupportPlane, SupportPlaneChart, SupportSplatChart, SupportSplatClip,
    SupportSplatField, TemporalEnfolder,
    attach_motif_appearance_order, deterministic_kmeans, evaluate_hierarchical_overlap_holdout,
    evaluate_motif_chart_holdout, evaluate_observed_chart_holdout, evaluate_overlap_motif_holdout,
    extend_observed_chart, extract_motif_charts, extract_observed_chart_fit,
    extract_support_planes, pre_space_display_observer,
};

use crate::implicate::ImplicateSeed;
use crate::observed_world::ObservedWorld;
use crate::provenance::Origin;
use crate::implicate::SeedBiomeMethods as _;

pub const OBSERVED_CHANNELS: usize = 15;

fn provenance(origin: Origin) -> Provenance {
    match origin {
        Origin::Observed | Origin::Mirrored | Origin::Relit => Provenance::Observed,
        Origin::Inferred | Origin::Hybrid | Origin::NewInstance => Provenance::Inferred,
        Origin::Hypothesized | Origin::Imported => Provenance::Hypothesized,
        Origin::Unsupported | Origin::Unknown => Provenance::Unknown,
    }
}

fn luma(rgb: [f32; 3]) -> f64 {
    0.2126 * rgb[0] as f64 + 0.7152 * rgb[1] as f64 + 0.0722 * rgb[2] as f64
}

/// HSV-style material saturation `(max-min)/max`, the p-set chroma channel
/// that the display projection unfolds onto the inferred carrier.
fn saturation(rgb: [f32; 3]) -> f64 {
    let high = rgb[0].max(rgb[1]).max(rgb[2]) as f64;
    let low = rgb[0].min(rgb[1]).min(rgb[2]) as f64;
    if high <= 1.0e-6 {
        0.0
    } else {
        ((high - low) / high).clamp(0.0, 1.0)
    }
}

fn region_material_saturation(world: &ObservedWorld, region: &crate::observed_world::ObservedRegion) -> f64 {
    let mut total = 0.0f64;
    let mut weight = 0.0f64;
    for index in region.materials {
        if let Some(material) = world.materials.get(index as usize) {
            let w = material.weight.max(0.0) as f64;
            total += w * saturation(material.albedo);
            weight += w;
        }
    }
    if weight <= 1.0e-12 {
        for index in region.materials {
            if let Some(material) = world.materials.get(index as usize) {
                return saturation(material.albedo);
            }
        }
        0.0
    } else {
        (total / weight).clamp(0.0, 1.0)
    }
}

/// Global material luma/chroma measured exactly as the seed material closure
/// does, carried as p-set observation channels 11/12.
fn observed_material_macro(world: &ObservedWorld) -> (f64, f64) {
    let weight_sum: f64 = world
        .materials
        .iter()
        .map(|material| f64::from(material.weight.max(1.0e-6)))
        .sum();
    let mut luma = 0.0f64;
    let mut chroma = 0.0f64;
    if weight_sum > 0.0 {
        for material in &world.materials {
            let weight = f64::from(material.weight.max(1.0e-6));
            let l = 0.2126 * f64::from(material.albedo[0])
                + 0.7152 * f64::from(material.albedo[1])
                + 0.0722 * f64::from(material.albedo[2]);
            let max = material.albedo[0].max(material.albedo[1]).max(material.albedo[2]);
            let min = material.albedo[0].min(material.albedo[1]).min(material.albedo[2]);
            luma += l * weight;
            chroma += f64::from(max - min) * weight;
        }
    } else if !world.materials.is_empty() {
        let n = world.materials.len() as f64;
        for material in &world.materials {
            let l = 0.2126 * f64::from(material.albedo[0])
                + 0.7152 * f64::from(material.albedo[1])
                + 0.0722 * f64::from(material.albedo[2]);
            let max = material.albedo[0].max(material.albedo[1]).max(material.albedo[2]);
            let min = material.albedo[0].min(material.albedo[1]).min(material.albedo[2]);
            luma += l;
            chroma += f64::from(max - min);
        }
        luma /= n;
        chroma /= n;
    }
    let inv = if weight_sum > 0.0 {
        1.0 / weight_sum
    } else if !world.materials.is_empty() {
        1.0 / world.materials.len() as f64
    } else {
        1.0
    };
    ((luma * inv).clamp(0.0, 1.0), (chroma * inv).clamp(0.0, 1.0))
}

fn observed_feature_macro(world: &ObservedWorld) -> (f64, f64) {
    let total: f64 = world
        .features
        .iter()
        .map(|feature| f64::from(feature.weight.max(0.0)))
        .sum();
    let mean = if total > 0.0 {
        world
            .features
            .iter()
            .map(|feature| {
                f64::from(feature.emission.max(0.0)) * f64::from(feature.weight.max(0.0))
            })
            .sum::<f64>()
            / total
    } else {
        0.0
    };
    let peak = world
        .features
        .iter()
        .map(|feature| f64::from(feature.emission.max(0.0)))
        .fold(0.0f64, f64::max);
    (mean.clamp(0.0, 1.0), peak.clamp(0.0, 1.0))
}

fn seed_material_macro(seed: &ImplicateSeed) -> (f32, f32) {
    let weight_sum: f64 = seed
        .materials
        .iter()
        .map(|material| f64::from(material.weight.max(1.0e-6)))
        .sum();
    let mut luma = 0.0f64;
    let mut chroma = 0.0f64;
    if weight_sum > 0.0 {
        for material in &seed.materials {
            let weight = f64::from(material.weight.max(1.0e-6));
            let l = 0.2126 * f64::from(material.albedo[0])
                + 0.7152 * f64::from(material.albedo[1])
                + 0.0722 * f64::from(material.albedo[2]);
            let max = material.albedo[0].max(material.albedo[1]).max(material.albedo[2]);
            let min = material.albedo[0].min(material.albedo[1]).min(material.albedo[2]);
            luma += l * weight;
            chroma += f64::from(max - min) * weight;
        }
    } else if !seed.materials.is_empty() {
        let n = seed.materials.len() as f64;
        for material in &seed.materials {
            let l = 0.2126 * f64::from(material.albedo[0])
                + 0.7152 * f64::from(material.albedo[1])
                + 0.0722 * f64::from(material.albedo[2]);
            let max = material.albedo[0].max(material.albedo[1]).max(material.albedo[2]);
            let min = material.albedo[0].min(material.albedo[1]).min(material.albedo[2]);
            luma += l;
            chroma += f64::from(max - min);
        }
        luma /= n;
        chroma /= n;
    }
    let inv = if weight_sum > 0.0 {
        1.0 / weight_sum
    } else if !seed.materials.is_empty() {
        1.0 / seed.materials.len() as f64
    } else {
        1.0
    };
    ((luma * inv) as f32, (chroma * inv) as f32)
}

fn seed_feature_macro(seed: &ImplicateSeed) -> (f32, f32) {
    let total: f32 = seed.features.iter().map(|feature| feature.weight.max(0.0)).sum();
    let mean = if total > 0.0 {
        seed.features
            .iter()
            .map(|feature| feature.emission.max(0.0) * feature.weight.max(0.0))
            .sum::<f32>()
            / total
    } else {
        0.0
    };
    let peak = seed
        .features
        .iter()
        .map(|feature| feature.emission.max(0.0))
        .fold(0.0f32, f32::max);
    (mean, peak)
}

/// Convert one `ObservedWorld` into a validated pre-space complex. The region
/// IDs are preserved; no Cartesian coordinate is stored in the core record.
pub fn pre_space_from_observed_world(world: &ObservedWorld) -> Result<PreSpaceComplex, String> {
    world.validate()?;
    let region_count = world.regions.len();
    if region_count == 0 {
        return Err("observed world has no regions to enfold".into());
    }

    // Boundary incidences come from the measured contact graph.
    let mut boundary: BTreeMap<u16, Vec<BoundaryLink>> = BTreeMap::new();
    let mut contact = ContactMatrix::new();
    for contact_row in &world.contacts {
        if contact_row.a == contact_row.b || contact_row.a as usize >= region_count || contact_row.b as usize >= region_count {
            return Err("observed contact endpoint is invalid".into());
        }
        let measure = contact_row.weight.max(1.0e-6) as f64;
        let weight = Complex::new(contact_row.weight.max(1.0e-6) as f64, 0.0);
        let a = RegionId(contact_row.a as u64);
        let b = RegionId(contact_row.b as u64);
        boundary.entry(contact_row.a).or_default().push(BoundaryLink {
            neighbor: b,
            orientation: 1,
            measure,
        });
        boundary.entry(contact_row.b).or_default().push(BoundaryLink {
            neighbor: a,
            orientation: 1,
            measure,
        });
        contact.set(a, b, weight)?;
        contact.set(b, a, weight)?;
    }

    let mut regions = Vec::with_capacity(region_count);
    let mut p_sets = PSet::new(OBSERVED_CHANNELS)?;
    let (macro_luma, macro_chroma) = observed_material_macro(world);
    let (macro_emission_mean, macro_emission_peak) = observed_feature_macro(world);
    for region in &world.regions {
        let id = RegionId(region.id as u64);
        let origin = region
            .support
            .as_ref()
            .map(|support| support.provenance.origin)
            .unwrap_or(world.provenance);
        let measure = (region.extent[0] as f64 * region.extent[1] as f64 * region.extent[2] as f64)
            .max(1.0e-9);
        let rank = match region.support.as_ref().map(|support| support.support_space) {
            Some(crate::observed_world::SupportSpace::Planar) | None => 2,
            Some(_) => 3,
        };
        let mut links = boundary.get(&region.id).cloned().unwrap_or_default();
        // Region-local contact slots can carry relations absent from the global
        // contact list on legacy records; include positive weights once.
        for (slot, neighbor) in region.contact.iter().enumerate() {
            if *neighbor == u16::MAX || *neighbor == region.id || *neighbor as usize >= region_count {
                continue;
            }
            let link_weight = region.contact_weights.get(slot).copied().unwrap_or(0.0);
            if link_weight <= 0.0 {
                continue;
            }
            let neighbor_id = RegionId(*neighbor as u64);
            if !links.iter().any(|link| link.neighbor == neighbor_id) {
                links.push(BoundaryLink {
                    neighbor: neighbor_id,
                    orientation: 1,
                    measure: link_weight as f64,
                });
            }
            let weight = Complex::new(link_weight as f64, 0.0);
            if contact.get(id, neighbor_id).norm() == 0.0 {
                contact.set(id, neighbor_id, weight)?;
                contact.set(neighbor_id, id, weight)?;
            }
            if let Some(other) = world.regions.get(*neighbor as usize) {
                if let Some(other_links) = boundary.get_mut(&other.id) {
                    if !other_links.iter().any(|link| link.neighbor == id) {
                        other_links.push(BoundaryLink {
                            neighbor: id,
                            orientation: 1,
                            measure: link_weight as f64,
                        });
                    }
                }
            }
        }
        regions.push(RegionChart {
            id,
            scale: 0,
            rank,
            measure,
            boundary: links,
            provenance: provenance(origin),
            uncertainty: (1.0 - region.confidence).clamp(0.0, 1.0) as f64,
        });
        let wall_material = world
            .materials
            .get(region.materials[0] as usize)
            .map(|material| luma(material.albedo))
            .unwrap_or(0.0);
        let volume = measure;
        p_sets.set(
            id,
            vec![
                Complex::new(region.weight as f64, 0.0),
                Complex::new(region.confidence as f64, 0.0),
                Complex::new(volume, 0.0),
                Complex::new(region.light[0] as f64, 0.0),
                Complex::new(region.light[1] as f64, 0.0),
                Complex::new(region.openness as f64, 0.0),
                Complex::new(region.ceiling_openness as f64, 0.0),
                Complex::new(region.aperture as f64, 0.0),
                Complex::new(region.max_feature_emission as f64, 0.0),
                Complex::new(wall_material, 0.0),
                Complex::new(region_material_saturation(world, region), 0.0),
                Complex::new(macro_luma, 0.0),
                Complex::new(macro_chroma, 0.0),
                Complex::new(macro_emission_mean, 0.0),
                Complex::new(macro_emission_peak, 0.0),
            ],
        )?;
    }
    // Ensure contacts discovered from region-local slots get boundary links on
    // both ends; rebuild region boundary lists from the final contact matrix if
    // needed.
    let mut orders = Vec::with_capacity(region_count);
    for region in &world.regions {
        let samples = [
            region.weight as f64,
            region.confidence as f64,
            region.extent[0] as f64,
            region.extent[1] as f64,
            region.extent[2] as f64,
            region.light[0] as f64,
            region.light[1] as f64,
            region.openness as f64,
            region.ceiling_openness as f64,
            region.aperture as f64,
        ];
        orders.push(OrderHierarchy::from_samples(&samples, 4)?);
    }
    // Add symmetric boundary links for contacts added through region-local
    // slots (regions were already built; update their links before construction).
    for region in &mut regions {
        for neighbor in contact.neighbors(region.id) {
            if neighbor == region.id {
                continue;
            }
            if !region.boundary.iter().any(|link| link.neighbor == neighbor) {
                let measure = contact.get(region.id, neighbor).norm().max(1.0e-6);
                region.boundary.push(BoundaryLink {
                    neighbor,
                    orientation: 1,
                    measure,
                });
            }
        }
    }
    PreSpaceComplex::new(regions, p_sets, contact, orders)
}

/// Convert the compact observed `SeedBiome` p-set/contact record into the core
/// pre-space complex without round-tripping through a scene graph. Used by the
/// inferred closure projection and inverse diagnostics.
pub fn pre_space_from_biome(
    seed: &crate::implicate::ImplicateSeed,
    biome: &crate::implicate::SeedBiome,
) -> Result<PreSpaceComplex, String> {
    if biome.regions.is_empty() {
        return Err("seed biome has no regions to enfold".into());
    }
    biome.validate(seed.materials.len(), seed.levels)?;
    let region_count = biome.regions.len();
    let mut boundary: BTreeMap<u16, Vec<BoundaryLink>> = BTreeMap::new();
    let mut contact = ContactMatrix::new();
    for row in &biome.contacts {
        if row.a as usize >= region_count || row.b as usize >= region_count || row.a == row.b {
            return Err("biome contact endpoint is invalid".into());
        }
        let measure = row.weight.max(1.0e-6) as f64;
        let weight = Complex::new(measure, 0.0);
        let a = RegionId(row.a as u64);
        let b = RegionId(row.b as u64);
        boundary.entry(row.a).or_default().push(BoundaryLink {
            neighbor: b,
            orientation: 1,
            measure,
        });
        boundary.entry(row.b).or_default().push(BoundaryLink {
            neighbor: a,
            orientation: 1,
            measure,
        });
        contact.set(a, b, weight)?;
        contact.set(b, a, weight)?;
    }
    for region in &biome.regions {
        for (slot, neighbor) in region.contact.iter().enumerate() {
            if *neighbor == u16::MAX || *neighbor as usize >= region_count || *neighbor == region.id {
                continue;
            }
            let weight = region
                .detail
                .as_ref()
                .and_then(|detail| detail.contact_weights.get(slot).copied())
                .unwrap_or(0.0)
                .max(1.0e-6) as f64;
            let a = RegionId(region.id as u64);
            let b = RegionId(*neighbor as u64);
            if contact.get(a, b).norm() <= 1.0e-15 {
                contact.set(a, b, Complex::new(weight, 0.0))?;
                contact.set(b, a, Complex::new(weight, 0.0))?;
            }
            if !boundary.get(&region.id).is_some_and(|links| links.iter().any(|link| link.neighbor == b)) {
                boundary.entry(region.id).or_default().push(BoundaryLink {
                    neighbor: b,
                    orientation: 1,
                    measure: weight,
                });
            }
            if !boundary.get(neighbor).is_some_and(|links| links.iter().any(|link| link.neighbor == a)) {
                boundary.entry(*neighbor).or_default().push(BoundaryLink {
                    neighbor: a,
                    orientation: 1,
                    measure: weight,
                });
            }
        }
    }
    let mut regions = Vec::with_capacity(region_count);
    let mut p_sets = PSet::new(OBSERVED_CHANNELS)?;
    let mut orders = Vec::with_capacity(region_count);
    let (macro_luma, macro_chroma) = seed_material_macro(seed);
    let (macro_emission_mean, macro_emission_peak) = seed_feature_macro(seed);
    for region in &biome.regions {
        let id = RegionId(region.id as u64);
        let detail = region.detail.as_ref();
        let extent = region.extent;
        let measure = (extent[0] as f64 * extent[1] as f64 * extent[2] as f64).max(1.0e-9);
        let confidence = detail.map(|d| d.confidence).unwrap_or(1.0).clamp(0.0, 1.0);
        let light = detail.map(|d| d.measured_light).unwrap_or(region.light);
        let openness = detail.map(|d| d.openness).unwrap_or(region.aperture).clamp(0.0, 1.0);
        let ceiling_openness = detail.map(|d| d.ceiling_openness).unwrap_or(0.0).clamp(0.0, 1.0);
        let aperture = region.aperture.clamp(0.0, 1.0);
        let emission = detail.map(|d| d.max_feature_emission).unwrap_or(0.0).max(0.0) as f64;
        let material = region.materials[0] as usize;
        let (material_luma, material_sat) = seed
            .materials
            .get(material)
            .map(|m| (luma(m.albedo), saturation(m.albedo)))
            .unwrap_or((0.0, 0.0));
        let mut links = boundary.get(&region.id).cloned().unwrap_or_default();
        links.sort_by_key(|link| link.neighbor);
        links.dedup_by_key(|link| link.neighbor);
        regions.push(RegionChart {
            id,
            scale: 0,
            rank: 2,
            measure,
            boundary: links,
            provenance: provenance(region.provenance),
            uncertainty: (1.0 - confidence) as f64,
        });
        p_sets.set(
            id,
            vec![
                Complex::new(region.weight.max(0.0) as f64, 0.0),
                Complex::new(confidence as f64, 0.0),
                Complex::new(measure, 0.0),
                Complex::new(light[0] as f64, 0.0),
                Complex::new(light[1] as f64, 0.0),
                Complex::new(openness as f64, 0.0),
                Complex::new(ceiling_openness as f64, 0.0),
                Complex::new(aperture as f64, 0.0),
                Complex::new(emission, 0.0),
                Complex::new(material_luma, 0.0),
                Complex::new(material_sat, 0.0),
                Complex::new(macro_luma as f64, 0.0),
                Complex::new(macro_chroma as f64, 0.0),
                Complex::new(macro_emission_mean as f64, 0.0),
                Complex::new(macro_emission_peak as f64, 0.0),
            ],
        )?;
        orders.push(OrderHierarchy::from_samples(
            &[
                region.weight as f64,
                confidence as f64,
                extent[0] as f64,
                extent[1] as f64,
                extent[2] as f64,
                light[0] as f64,
                light[1] as f64,
                openness as f64,
                ceiling_openness as f64,
                aperture as f64,
            ],
            4,
        )?);
    }
    PreSpaceComplex::new(regions, p_sets, contact, orders)
}

/// Build the canonical HV2 seed from an observed world record. Chronology
/// frames become measurement operators; validated region p-sets are the only
/// field channels.
pub fn core_seed_from_observed_world(world: &ObservedWorld) -> Result<HolomovementSeed, String> {
    world.validate()?;
    let pre_space = pre_space_from_observed_world(world)?;
    let mut observations = Vec::new();
    for (frame, slot) in world.chronology.iter().enumerate() {
        if *slot == u16::MAX {
            continue;
        }
        let region = RegionId(*slot as u64);
        if !pre_space.regions.contains_key(&region) {
            return Err("chronology frame references a missing observed region".into());
        }
        observations.push(ObservationOperator::new(
            frame as u64,
            frame as u64,
            vec![(region, Complex::ONE)],
            1.0,
            Provenance::Observed,
        )?);
    }
    HolomovementSeed::new(pre_space, observations, None, None)
}

/// Attach a fit-only observed local chart (and its order/motif-closed inferred
/// slices) to a canonical seed. The chart is validated before the seed is
/// returned; seeds without a chart keep canonical bytes unchanged.
pub fn core_seed_with_observed_chart(
    seed: &HolomovementSeed,
    patch: ObservedChartPatch,
    sweep_axis: usize,
    steps: usize,
    config: &ClosureConfig,
) -> Result<HolomovementSeed, String> {
    let chart = ObservedSpanChart::fit(patch, sweep_axis, steps, config)
        .map_err(|error| error.to_string())?;
    seed.clone().with_local_chart(chart)
}

/// Attach validated fit-only motif-mode charts to a canonical seed.
pub fn core_seed_with_motif_charts(
    seed: &HolomovementSeed,
    charts: Vec<MotifChartExtraction>,
) -> Result<HolomovementSeed, String> {
    seed.clone().with_motif_charts(charts)
}

/// Attach validated fit-only support-plane charts to a canonical seed.
pub fn core_seed_with_support_plane_charts(
    seed: &HolomovementSeed,
    charts: Vec<SupportPlaneChart>,
) -> Result<HolomovementSeed, String> {
    seed.clone().with_support_plane_charts(charts)
}

/// Extract deterministic fit-only support-plane regions from observer views
/// using pose + depth world samples. Views without pose/depth refuse; only the
/// supplied fit views enter the cloud. Tolerance is `0.5 ×` median
/// nearest-neighbour fit spacing (the E3b primary ratio).
pub fn extract_fit_support_plane_chart(
    views: &[crate::observed_level::ObserverView],
) -> Result<Option<SupportPlaneChart>, String> {
    const GRID_W: usize = 32;
    const GRID_H: usize = 18;
    const MAX_PLANES: usize = 32;
    const MIN_INLIERS: usize = 40;
    const ITERATIONS: usize = 96;
    const SAMPLE_CAP: usize = 4000;
    let mut points: Vec<[f64; 3]> = Vec::new();
    let mut fit_views = 0usize;
    for view in views {
        let (Some(pose), Some(depth)) = (view.pose.as_ref(), view.depth.as_ref()) else {
            continue;
        };
        let width = view.frame.width;
        let height = view.frame.height;
        if width == 0
            || height == 0
            || depth.len() != width * height
            || pose.fx.abs() <= 1.0e-9
            || pose.fy.abs() <= 1.0e-9
        {
            continue;
        }
        fit_views += 1;
        let rotation = pose.world_to_camera;
        let center = pose.center;
        for gy in 0..GRID_H {
            let sy = (((gy as f32 + 0.5) * height as f32 / GRID_H as f32) as usize)
                .min(height - 1);
            for gx in 0..GRID_W {
                let sx = (((gx as f32 + 0.5) * width as f32 / GRID_W as f32) as usize)
                    .min(width - 1);
                let z = f64::from(depth[sy * width + sx]);
                if !z.is_finite() || z <= 0.05 {
                    continue;
                }
                let camera_point = [
                    (sx as f64 - f64::from(pose.cx)) / f64::from(pose.fx) * z,
                    (sy as f64 - f64::from(pose.cy)) / f64::from(pose.fy) * z,
                    z,
                ];
                let mut world = [0.0f64; 3];
                for row in 0..3 {
                    world[row] = f64::from(center[row])
                        + f64::from(rotation[0][row]) * camera_point[0]
                        + f64::from(rotation[1][row]) * camera_point[1]
                        + f64::from(rotation[2][row]) * camera_point[2];
                }
                if world.iter().all(|value| value.is_finite()) {
                    points.push(world);
                }
            }
        }
    }
    if fit_views == 0 || points.len() < MIN_INLIERS {
        return Ok(None);
    }
    let stride = (points.len() / 256).max(1);
    let mut nearest: Vec<f64> = Vec::new();
    for sample in points.iter().step_by(stride).take(256) {
        let mut best = f64::INFINITY;
        for candidate in &points {
            let delta = [
                sample[0] - candidate[0],
                sample[1] - candidate[1],
                sample[2] - candidate[2],
            ];
            let distance_sq = delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2];
            if distance_sq > 1.0e-18 && distance_sq < best {
                best = distance_sq;
            }
        }
        if best.is_finite() {
            nearest.push(best.sqrt());
        }
    }
    if nearest.is_empty() {
        return Ok(None);
    }
    nearest.sort_by(f64::total_cmp);
    let spacing = nearest[nearest.len() / 2];
    let tolerance = spacing * 0.5;
    if !tolerance.is_finite() || tolerance <= 0.0 {
        return Ok(None);
    }
    let (planes, assignments) = extract_support_planes(
        &points,
        tolerance,
        MAX_PLANES,
        MIN_INLIERS,
        ITERATIONS,
        SAMPLE_CAP,
    )
    .map_err(|error| format!("fit support plane extraction: {error:?}"))?;
    if planes.is_empty() {
        return Ok(None);
    }
    let assigned = assignments.iter().filter(|&&id| id >= 0).count();
    let chart = SupportPlaneChart {
        rank: 3,
        fit_views,
        tolerance,
        assigned_fit_fraction: assigned as f64 / points.len() as f64,
        planes,
    };
    chart.validate()?;
    Ok(Some(chart))
}

/// Build the renderer-facing structured support field from a seed's packed
/// fit-only support-splat chart; flat/near-planar support returns `Ok(None)`.
pub fn support_splat_field_from_seed(
    seed: &HolomovementSeed,
    min_normal_spread: f64,
) -> Result<Option<SupportSplatField>, String> {
    let Some(chart) = seed.support_splat_charts.first() else {
        return Ok(None);
    };
    SupportSplatField::from_chart_if_structured(chart, min_normal_spread)
        .map_err(|error| format!("support splat field: {error:?}"))
}

/// Attach validated fit-only support-splat charts to a canonical seed.
pub fn core_seed_with_support_splat_charts(
    seed: &HolomovementSeed,
    charts: Vec<SupportSplatChart>,
) -> Result<HolomovementSeed, String> {
    seed.clone().with_support_splat_charts(charts)
}

/// Median 4th-nearest local support spacing.
fn support_splat_local_radius(points: &[[f64; 3]]) -> Option<f64> {
    if points.len() < 4 {
        return None;
    }
    let stride = (points.len() / 256).max(1);
    let mut local_radius = Vec::new();
    for sample in points.iter().step_by(stride).take(256) {
        // Local support density: 4th nearest neighbour closes single-view
        // sampling gaps instead of the duplicate-inflated 1st neighbour.
        let mut nearest = [f64::INFINITY; 4];
        for candidate in points {
            let d = [
                sample[0] - candidate[0],
                sample[1] - candidate[1],
                sample[2] - candidate[2],
            ];
            let d2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
            if d2 <= 1.0e-18 {
                continue;
            }
            let distance = d2.sqrt();
            if distance < nearest[3] {
                nearest[3] = distance;
                nearest.sort_by(f64::total_cmp);
            }
        }
        if nearest[3].is_finite() {
            local_radius.push(nearest[3]);
        }
    }
    if local_radius.is_empty() {
        return None;
    }
    local_radius.sort_by(f64::total_cmp);
    Some(local_radius[local_radius.len() / 2])
}

fn deduplicate_support_points(
    points: &[[f64; 3]],
    normals: &[[f64; 3]],
    tolerance: f64,
) -> (Vec<[f64; 3]>, Vec<[f64; 3]>) {
    if points.is_empty() || normals.len() != points.len() {
        return (Vec::new(), Vec::new());
    }
    if !tolerance.is_finite() || tolerance <= 0.0 {
        return (points.to_vec(), normals.to_vec());
    }
    let cell = (2.0 * tolerance).max(1.0e-9);
    let tolerance_sq = tolerance * tolerance;
    let mut cells: std::collections::HashMap<(i64, i64, i64), Vec<usize>> =
        std::collections::HashMap::new();
    let mut clusters: Vec<([f64; 3], [f64; 3], usize)> = Vec::new();
    for (index, point) in points.iter().enumerate() {
        let raw_normal = normals[index];
        let normal_len =
            (raw_normal[0] * raw_normal[0] + raw_normal[1] * raw_normal[1] + raw_normal[2] * raw_normal[2])
                .sqrt();
        if normal_len <= 1.0e-9 {
            continue;
        }
        let normal = [
            raw_normal[0] / normal_len,
            raw_normal[1] / normal_len,
            raw_normal[2] / normal_len,
        ];
        let key = (
            (point[0] / cell).floor() as i64,
            (point[1] / cell).floor() as i64,
            (point[2] / cell).floor() as i64,
        );
        let mut found: Option<usize> = None;
        let mut best = tolerance_sq;
        for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    let Some(list) = cells.get(&(key.0 + dx, key.1 + dy, key.2 + dz)) else {
                        continue;
                    };
                    for &cluster in list {
                        let (sum_p, sum_n, count) = clusters[cluster];
                        let denom = count as f64;
                        let center = [sum_p[0] / denom, sum_p[1] / denom, sum_p[2] / denom];
                        let delta = [center[0] - point[0], center[1] - point[1], center[2] - point[2]];
                        let d2 = delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2];
                        if d2 > best {
                            continue;
                        }
                        let nlen = (sum_n[0] * sum_n[0]
                            + sum_n[1] * sum_n[1]
                            + sum_n[2] * sum_n[2])
                            .sqrt();
                        if nlen <= 1.0e-9 {
                            continue;
                        }
                        let unit = [sum_n[0] / nlen, sum_n[1] / nlen, sum_n[2] / nlen];
                        let dot = unit[0] * normal[0] + unit[1] * normal[1] + unit[2] * normal[2];
                        if dot >= 0.5 {
                            best = d2;
                            found = Some(cluster);
                        }
                    }
                }
            }
        }
        if let Some(cluster) = found {
            let entry = &mut clusters[cluster];
            entry.0[0] += point[0];
            entry.0[1] += point[1];
            entry.0[2] += point[2];
            entry.1[0] += normal[0];
            entry.1[1] += normal[1];
            entry.1[2] += normal[2];
            entry.2 += 1;
        } else {
            let cluster = clusters.len();
            clusters.push((*point, normal, 1));
            cells.entry(key).or_default().push(cluster);
        }
    }
    let mut out_points = Vec::with_capacity(clusters.len());
    let mut out_normals = Vec::with_capacity(clusters.len());
    for (sum_p, sum_n, count) in clusters {
        let denom = count as f64;
        out_points.push([sum_p[0] / denom, sum_p[1] / denom, sum_p[2] / denom]);
        let nlen = (sum_n[0] * sum_n[0] + sum_n[1] * sum_n[1] + sum_n[2] * sum_n[2]).sqrt();
        if nlen > 1.0e-9 {
            out_normals.push([sum_n[0] / nlen, sum_n[1] / nlen, sum_n[2] / nlen]);
        } else {
            out_normals.push([0.0, 0.0, 1.0]);
        }
    }
    (out_points, out_normals)
}

fn tangent_axis(raw: [f32; 3], normal: [f32; 3]) -> [f64; 3] {
    let mut axis = [f64::from(raw[0]), f64::from(raw[1]), f64::from(raw[2])];
    let len = (axis[0] * axis[0] + axis[1] * axis[1] + axis[2] * axis[2]).sqrt();
    if !len.is_finite() || len <= 1.0e-9 {
        return [1.0, 0.0, 0.0];
    }
    for value in &mut axis {
        *value /= len;
    }
    let nlen = (f64::from(normal[0]) * f64::from(normal[0])
        + f64::from(normal[1]) * f64::from(normal[1])
        + f64::from(normal[2]) * f64::from(normal[2]))
        .sqrt();
    if nlen > 1.0e-9 {
        let unit = [
            f64::from(normal[0]) / nlen,
            f64::from(normal[1]) / nlen,
            f64::from(normal[2]) / nlen,
        ];
        let along = axis[0] * unit[0] + axis[1] * unit[1] + axis[2] * unit[2];
        axis[0] -= along * unit[0];
        axis[1] -= along * unit[1];
        axis[2] -= along * unit[2];
        let ortho = (axis[0] * axis[0] + axis[1] * axis[1] + axis[2] * axis[2]).sqrt();
        if ortho > 1.0e-9 {
            for value in &mut axis {
                *value /= ortho;
            }
        }
    }
    axis
}

/// Support-splat field sampled from generated biome forms for one brick or
/// player region. Form provenance is counted; runtime-derived points are
/// labelled by the caller according to generated vs observed forms.
#[derive(Clone, Debug)]
pub struct GeneratedSupportSplat {
    pub chart: SupportSplatChart,
    pub clips: Vec<SupportSplatClip>,
    pub sampled_forms: usize,
    pub observed_forms: usize,
    pub inferred_forms: usize,
}

impl GeneratedSupportSplat {
    pub fn field(&self, min_normal_spread: f64) -> Result<Option<SupportSplatField>, String> {
        SupportSplatField::from_chart_with_clips_if_structured(
            &self.chart,
            self.clips.clone(),
            min_normal_spread,
        )
        .map_err(|error| format!("{error:?}"))
    }
}

/// Generated clipped support field for one active stream window, carrying the
/// unfolded form and provenance counts needed by player diagnostics.
#[derive(Clone, Debug)]
pub struct GeneratedWindowSupportSplat {
    pub generated: GeneratedSupportSplat,
    pub forms: usize,
    pub observed_regions: u32,
    pub inferred_regions: u32,
}

/// Unfold the active window with the same law the player uses and sample its
/// source-owned clipped support splats.
pub fn generated_support_splat_from_window(
    seed: &ImplicateSeed,
    options: crate::unfoldment::UnfoldOptions,
    spacing: f32,
) -> Result<Option<GeneratedWindowSupportSplat>, String> {
    let brick = crate::unfoldment::unfold_brick(
        seed,
        crate::unfoldment::BrickKey::new(0, 0, 0),
        options,
    )?;
    let Some(generated) = support_splat_chart_from_forms(&brick.forms, spacing)? else {
        return Ok(None);
    };
    Ok(Some(GeneratedWindowSupportSplat {
        generated,
        forms: brick.forms.len(),
        observed_regions: brick.stats.observed_regions,
        inferred_regions: brick.stats.inferred_regions,
    }))
}

pub fn support_splat_chart_from_forms(
    forms: &[crate::unfoldment::FormSpec],
    spacing: f32,
) -> Result<Option<GeneratedSupportSplat>, String> {
    if !spacing.is_finite() || spacing <= 0.0 {
        return Err("support splat form spacing must be positive and finite".into());
    }
    let spacing_f = f64::from(spacing);
    let mut points: Vec<[f64; 3]> = Vec::new();
    let mut normals: Vec<[f64; 3]> = Vec::new();
    let mut clips: Vec<SupportSplatClip> = Vec::new();
    let mut sampled_forms = 0usize;
    let mut observed_forms = 0usize;
    let mut inferred_forms = 0usize;
    for form in forms {
        let raw = form.normal;
        let len = (raw[0] * raw[0] + raw[1] * raw[1] + raw[2] * raw[2]).sqrt();
        if !len.is_finite() || len <= 1.0e-9 {
            continue;
        }
        let normal = [
            f64::from(raw[0]) / f64::from(len),
            f64::from(raw[1]) / f64::from(len),
            f64::from(raw[2]) / f64::from(len),
        ];
        let u_axis = tangent_axis(form.tangent_u, form.normal);
        let v_axis = tangent_axis(form.tangent_v, form.normal);
        let extent_u = f64::from(form.half_extent[0]);
        let extent_v = f64::from(form.half_extent[1]);
        if !extent_u.is_finite()
            || !extent_v.is_finite()
            || extent_u < 0.0
            || extent_v < 0.0
        {
            continue;
        }
        let steps_u = ((2.0 * extent_u / spacing_f).ceil() as usize).max(1);
        let steps_v = ((2.0 * extent_v / spacing_f).ceil() as usize).max(1);
        if points.len() + ((steps_u + 1) * (steps_v + 1)) > 200_000 {
            return Err("support splat form sampling budget exceeded".into());
        }
        for iu in 0..=steps_u {
            let u = extent_u * (2.0 * iu as f64 / steps_u as f64 - 1.0);
            for iv in 0..=steps_v {
                let v = extent_v * (2.0 * iv as f64 / steps_v as f64 - 1.0);
                let point = [
                    f64::from(form.center[0])
                        + u * f64::from(form.tangent_u[0])
                        + v * f64::from(form.tangent_v[0]),
                    f64::from(form.center[1])
                        + u * f64::from(form.tangent_u[1])
                        + v * f64::from(form.tangent_v[1]),
                    f64::from(form.center[2])
                        + u * f64::from(form.tangent_u[2])
                        + v * f64::from(form.tangent_v[2]),
                ];
                if !point.iter().all(|value| value.is_finite()) {
                    continue;
                }
                points.push(point);
                normals.push(normal);
                clips.push(SupportSplatClip {
                    u_axis,
                    v_axis,
                    u_min: -extent_u - u,
                    u_max: extent_u - u,
                    v_min: -extent_v - v,
                    v_max: extent_v - v,
                });
            }
        }
        sampled_forms += 1;
        match form.provenance {
            Origin::Observed => observed_forms += 1,
            Origin::Inferred => inferred_forms += 1,
            _ => {}
        }
    }
    if points.len() < 16 {
        return Ok(None);
    }
    let Some(splat_radius) = support_splat_local_radius(&points) else {
        return Ok(None);
    };
    let chart = SupportSplatChart {
        rank: 3,
        fit_views: sampled_forms.max(1),
        splat_radius,
        points,
        normals,
    };
    chart.validate()?;
    Ok(Some(GeneratedSupportSplat {
        chart,
        clips,
        sampled_forms,
        observed_forms,
        inferred_forms,
    }))
}

/// Extract deterministic fit-only oriented support-splat charts (32×18
/// samples, grid-normal orientation, duplicate-view merge at 0.25 single-view
/// spacing, splat radius = median unique 4th-nearest spacing).
pub fn extract_fit_support_splat_chart(
    views: &[crate::observed_level::ObserverView],
) -> Result<Option<SupportSplatChart>, String> {
    const GRID_W: usize = 32;
    const GRID_H: usize = 18;
    let mut points = Vec::new();
    let mut normals = Vec::new();
    let mut view_spacings = Vec::new();
    let mut fit_views = 0usize;
    for view in views {
        let (Some(pose), Some(depth)) = (view.pose.as_ref(), view.depth.as_ref()) else {
            continue;
        };
        let width = view.frame.width;
        let height = view.frame.height;
        let mask = view.mask.as_deref();
        if width == 0 || height == 0 || depth.len() != width * height
            || pose.fx.abs() <= 1.0e-9 || pose.fy.abs() <= 1.0e-9 {
            continue;
        }
        let rotation = pose.world_to_camera;
        let center = pose.center;
        let mut grid = vec![[f64::NAN; 3]; GRID_W * GRID_H];
        for gy in 0..GRID_H {
            let sy = (((gy as f32 + 0.5) * height as f32 / GRID_H as f32) as usize)
                .min(height - 1);
            for gx in 0..GRID_W {
                let sx = (((gx as f32 + 0.5) * width as f32 / GRID_W as f32) as usize)
                    .min(width - 1);
                if mask.is_some_and(|mask| mask.get(sy * width + sx).copied().unwrap_or(false)) {
                    continue;
                }
                let z = f64::from(depth[sy * width + sx]);
                if !z.is_finite()
                    || z <= 0.05
                    || z > f64::from(crate::observed_level::SKY_UNBOUNDED_DEPTH_M)
                {
                    continue;
                }
                let pc = [
                    (sx as f64 - f64::from(pose.cx)) / f64::from(pose.fx) * z,
                    (f64::from(pose.cy) - sy as f64) / f64::from(pose.fy) * z,
                    z,
                ];
                let mut world = [0.0f64; 3];
                for row in 0..3 {
                    world[row] = f64::from(center[row])
                        + f64::from(rotation[0][row]) * pc[0]
                        + f64::from(rotation[1][row]) * pc[1]
                        + f64::from(rotation[2][row]) * pc[2];
                }
                grid[gy * GRID_W + gx] = world;
            }
        }
        fit_views += 1;
        let mut view_points = Vec::new();
        let mut view_normals = Vec::new();
        for gy in 0..GRID_H {
            for gx in 0..GRID_W {
                let p = grid[gy * GRID_W + gx];
                if !p.iter().all(|v| v.is_finite()) {
                    continue;
                }
                if gx == 0 || gy == 0 || gx + 1 >= GRID_W || gy + 1 >= GRID_H {
                    continue;
                }
                let x0 = grid[gy * GRID_W + gx - 1];
                let x1 = grid[gy * GRID_W + gx + 1];
                let y0 = grid[(gy - 1) * GRID_W + gx];
                let y1 = grid[(gy + 1) * GRID_W + gx];
                if ![x0, x1, y0, y1].iter().all(|q| q.iter().all(|v| v.is_finite())) {
                    continue;
                }
                let ax = [x1[0] - x0[0], x1[1] - x0[1], x1[2] - x0[2]];
                let ay = [y1[0] - y0[0], y1[1] - y0[1], y1[2] - y0[2]];
                let n = [
                    ax[1] * ay[2] - ax[2] * ay[1],
                    ax[2] * ay[0] - ax[0] * ay[2],
                    ax[0] * ay[1] - ax[1] * ay[0],
                ];
                let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
                if length <= 1.0e-9 {
                    continue;
                }
                view_points.push(p);
                view_normals.push([n[0] / length, n[1] / length, n[2] / length]);
            }
        }
        if let Some(spacing) = support_splat_local_radius(&view_points) {
            view_spacings.push(spacing);
        }
        points.extend(view_points);
        normals.extend(view_normals);
    }
    if fit_views == 0 || points.len() < 16 {
        return Ok(None);
    }
    view_spacings.sort_by(f64::total_cmp);
    let Some(single_view_spacing) = view_spacings.get(view_spacings.len() / 2).copied() else {
        return Ok(None);
    };
    let (points, normals) =
        deduplicate_support_points(&points, &normals, 0.25 * single_view_spacing);
    if points.len() < 16 {
        return Ok(None);
    }
    let Some(splat_radius) = support_splat_local_radius(&points) else {
        return Ok(None);
    };
    let chart = SupportSplatChart {
        rank: 3,
        fit_views,
        splat_radius,
        points,
        normals,
    };
    chart.validate()?;
    Ok(Some(chart))
}

/// Observable summary of the core seed built from one observed world; used by
/// generator CLI diagnostics and HM6 evidence without changing legacy records.
#[derive(Clone, Debug, PartialEq)]
pub struct CoreSeedSummary {
    pub regions: usize,
    pub contacts: usize,
    pub channels: usize,
    pub observations: usize,
    pub digest: String,
    pub dual_transform_invertible: bool,
}

pub fn core_seed_summary(seed: &HolomovementSeed) -> Result<CoreSeedSummary, String> {
    let regions = seed.pre_space.regions.len();
    let contacts = seed.pre_space.contact.entries().len();
    let channels = seed.pre_space.p_sets.channels;
    let ids: Vec<RegionId> = seed.pre_space.region_ids();
    let mut alpha = vec![vec![Complex::ZERO; channels]; channels];
    for (row, values) in alpha.iter_mut().enumerate() {
        values[row] = Complex::ONE;
    }
    let alpha = rheo_holomovement::ComplexMatrix::from_rows(&alpha)?;
    let mut region = vec![vec![Complex::ZERO; regions]; regions];
    for (index, row) in region.iter_mut().enumerate() {
        row[index] = Complex::ONE;
    }
    let region = rheo_holomovement::ComplexMatrix::from_rows(&region)?;
    let transform = DualTransform::new(alpha, region)?;
    let dual_transform_invertible = transform.inverse().is_ok() && ids.len() == regions;
    Ok(CoreSeedSummary {
        regions,
        contacts,
        channels,
        observations: seed.observations.len(),
        digest: seed.digest()?,
        dual_transform_invertible,
    })
}

/// Build the HM7 shared-beable intervention state from the observed world's
/// pre-space complex. The excitation starts on the strongest observed region;
/// contact edits and evolution share the core clock.
pub fn intervention_beable_from_observed_world(
    world: &ObservedWorld,
    dt: f64,
) -> Result<SharedBeableState, String> {
    let pre = pre_space_from_observed_world(world)?;
    let region = pre
        .region_ids()
        .into_iter()
        .max_by(|a, b| {
            let wa = pre.p_sets.values(*a).map_or(0.0, |v| v.first().map_or(0.0, |c| c.re));
            let wb = pre.p_sets.values(*b).map_or(0.0, |v| v.first().map_or(0.0, |c| c.re));
            wa.total_cmp(&wb).then_with(|| b.0.cmp(&a.0))
        })
        .ok_or_else(|| "observed world has no pre-space region".to_string())?;
    let mut amplitudes = BTreeMap::new();
    amplitudes.insert(region, Complex::ONE);
    let excitation = BeableExcitation::new(&pre, amplitudes)?;
    let clock = HolomovementClock::new(dt)?;
    SharedBeableState::new(pre, excitation, clock)
}

/// Apply one introduced-light intervention to the shared core beable state:
/// the injected contact weight scales with intensity, one shared-clock step
/// evolves the excitation, and the returned gain is a bounded function of the
/// excitation probability remaining on the source region. A zero intensity
/// leaves the rendered light at zero; repeat controls stay deterministic.
pub fn intervene_beable_light(
    state: &mut SharedBeableState,
    intensity: f32,
) -> Result<f32, String> {
    let region = state
        .excitation
        .amplitudes
        .iter()
        .max_by(|(ra, a), (rb, b)| {
            a.norm_sq()
                .total_cmp(&b.norm_sq())
                .then_with(|| rb.0.cmp(&ra.0))
        })
        .map(|(region, _)| *region)
        .ok_or_else(|| "beable intervention has no active region".to_string())?;
    let neighbor = state
        .complex
        .contact
        .neighbors(region)
        .into_iter()
        .next();
    if let Some(neighbor) = neighbor {
        let base = state.complex.contact.get(region, neighbor).re.max(0.0);
        let injected = (intensity.abs() / 30.0).clamp(0.0, 4.0) as f64;
        state.intervene_contact(
            region,
            neighbor,
            Complex::new(base + 0.25 + 0.5 * injected, 0.0),
        )?;
    }
    state.step()?;
    let probability = state.excitation.probability(region);
    Ok((0.5 + probability).clamp(0.5, 1.5) as f32)
}

/// Source-video-derived display p-set target for the core projection pass.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CoreDisplayTarget {
    pub luma_mean: f32,
    pub luma_contrast: f32,
    pub saturation: f32,
}

/// Project the core pre-space p-set channels (channel 3 = measured light mean,
/// channel 4 = measured light contrast, weighted by channel 0 = temporal
/// weight) into the display-referred p-set target of the source seed.
pub fn core_display_target_from_observed_world(
    world: &ObservedWorld,
) -> Result<CoreDisplayTarget, String> {
    let pre_space = pre_space_from_observed_world(world)?;
    let observer = rheo_holomovement::pre_space_display_observer(&pre_space)?;
    let projection = rheo_holomovement::project_observer_display(&pre_space, &observer)?;
    Ok(CoreDisplayTarget {
        luma_mean: (projection.luma_mean * 255.0) as f32,
        luma_contrast: (projection.luma_contrast * 255.0) as f32,
        saturation: projection.saturation as f32,
    })
}

/// Propagated variant of the core display target: one shared contact
/// propagator step evolves the observer field before projecting light,
/// contrast and material saturation.
pub fn core_display_target_propagated_from_observed_world(
    world: &ObservedWorld,
    dt: f64,
    steps: u32,
) -> Result<CoreDisplayTarget, String> {
    let pre_space = pre_space_from_observed_world(world)?;
    let observer = rheo_holomovement::pre_space_display_observer(&pre_space)?;
    let projection = rheo_holomovement::project_observer_display_propagated(
        &pre_space, &observer, dt, steps,
    )?;
    Ok(CoreDisplayTarget {
        luma_mean: (projection.luma_mean * 255.0) as f32,
        luma_contrast: (projection.luma_contrast * 255.0) as f32,
        saturation: projection.saturation as f32,
    })
}

/// Core material/luminaire closure from the seed's p-set pre-space complex.
/// Values are projected from p-set channels 11..14 through the same observer
/// law as every other display/material projection.
pub fn core_material_closure_from_seed(
    seed: &ImplicateSeed,
) -> Result<CoreMaterialClosure, String> {
    let biome = seed
        .biome
        .as_ref()
        .filter(|biome| !biome.regions.is_empty())
        .ok_or("seed has no biome regions for core material closure".to_string())?;
    let pre_space = pre_space_from_biome(seed, biome)?;
    let observer = rheo_holomovement::pre_space_display_observer(&pre_space)?;
    let projection = CoreRenderProjection::project(&pre_space, &observer, 0.0, 0)?;
    Ok(projection.material_closure())
}

/// Core HM5 pre-space visibility/radiance/material projection for one
/// observed world, including the direct zero-contact-step classical-limit
/// oracle and their recorded residual.
pub fn core_render_projection_from_observed_world(
    world: &ObservedWorld,
    dt: f64,
    steps: u32,
) -> Result<CoreRenderProjection, String> {
    let pre_space = pre_space_from_observed_world(world)?;
    let observer = rheo_holomovement::pre_space_display_observer(&pre_space)?;
    CoreRenderProjection::project(&pre_space, &observer, dt, steps)
}

/// Core-derived lighting calibration from the observed world's pre-space
/// visibility/radiance/material projection.
pub fn core_lighting_calibration_from_observed_world(
    world: &ObservedWorld,
    dt: f64,
    steps: u32,
) -> Result<rheo_holomovement::CoreLightingCalibration, String> {
    let projection = core_render_projection_from_observed_world(world, dt, steps)?;
    Ok(projection.lighting_calibration())
}

/// Fit the HM6 temporal inverse enfolder on the observed seed's fit split and
/// project its future region p-set distributions into display targets. These
/// targets let inferred continuation frames consume the inverse-enfolded
/// field forecast instead of a static closure mean.
pub fn continuation_display_targets_from_observed_world(
    world: &ObservedWorld,
    steps: usize,
) -> Result<Vec<CoreDisplayTarget>, String> {
    let seed = core_seed_from_observed_world(world)?;
    let model = TemporalEnfolder::fit(&seed)?;
    let distributions = model.continuation_distributions(&seed, steps)?;
    let mut out = Vec::with_capacity(distributions.len());
    for distribution in distributions {
        let mut weight_sum = 0.0f64;
        let mut light = 0.0f64;
        let mut contrast = 0.0f64;
        let mut chroma = 0.0f64;
        for (region, mass) in distribution {
            let values = seed
                .pre_space
                .p_sets
                .values(region)
                .ok_or_else(|| "core p-set missing continuation region".to_string())?;
            if values.len() < OBSERVED_CHANNELS {
                return Err("core p-set has too few channels for continuation target".into());
            }
            let weight = mass * values[0].re.max(0.0);
            weight_sum += weight;
            light += weight * values[3].re;
            contrast += weight * values[4].re;
            chroma += weight * values[10].re.max(0.0);
        }
        if weight_sum <= 1.0e-12 {
            continue;
        }
        out.push(CoreDisplayTarget {
            luma_mean: ((light / weight_sum).clamp(0.0, 1.0) * 255.0) as f32,
            luma_contrast: ((contrast / weight_sum).clamp(0.0, 1.0) * 255.0) as f32,
            saturation: (chroma / weight_sum).clamp(0.0, 1.0) as f32,
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::observed_world::{
        MaterialMergePolicy, OBSERVED_WORLD_LEGACY_SCHEMA, ObservedContact, ObservedMaterial,
        ObservedRegion, ObservedWorld,
    };
    use crate::implicate::MAX_SEED_MATERIALS;
    use crate::provenance::Origin;
    use rheo_holomovement::ChartRegionPosition;

    fn mini_world() -> ObservedWorld {
        let material = ObservedMaterial {
            albedo: [0.25, 0.35, 0.45],
            roughness: 0.7,
            form: 0,
            weight: 0.5,
            support_count: 1,
            merged_from: 0,
            appearance: None,
        };
        let region = |id: u16, weight: f32, neighbor: u16, confidence: f32| ObservedRegion {
            id,
            materials: [0, 0, 0, 0],
            forms: [0; 4],
            wall_form: 0,
            weight,
            support_count: 1,
            confidence,
            extent: [1.0, 1.1, 0.9],
            aspect: 0.9,
            openness: 0.2,
            ceiling_openness: 0.1,
            aperture: 0.15,
            portal_width: 0.1,
            light: [0.4, 0.2],
            features_by_support: [0; 3],
            max_feature_emission: 0.1,
            contact: [neighbor, u16::MAX, u16::MAX, u16::MAX],
            contact_weights: [1.0, 0.0, 0.0, 0.0],
            support: None,
        };
        ObservedWorld {
            schema: OBSERVED_WORLD_LEGACY_SCHEMA.into(),
            frame_count: 2,
            valid_frames: 2,
            unknown_frames: 0,
            unknown_fraction: 0.0,
            dropped_frames: [0; 4],
            chronology: vec![0, 1],
            regions: vec![region(0, 0.6, 1, 0.8), region(1, 0.4, 0, 0.6)],
            materials: vec![material.clone(), material],
            features: Vec::new(),
            contacts: vec![ObservedContact {
                a: 0,
                b: 1,
                transitions: 2,
                weight: 0.75,
                relation: None,
            }],
            merge_policy: MaterialMergePolicy {
                budget: MAX_SEED_MATERIALS,
                requested: 2,
                retained: 2,
                merged: 0,
                strategy: "test".into(),
            },
            provenance: Origin::Observed,
            residual: None,
        }
    }

    #[test]
    fn core_display_target_projects_weighted_light_channels() {
        let world = mini_world();
        let target = core_display_target_from_observed_world(&world).unwrap();
        assert!((target.luma_mean - 0.4 * 255.0).abs() < 0.05);
        assert!((target.luma_contrast - 0.2 * 255.0).abs() < 0.05);
        let expected_sat = ((0.45 - 0.25) / 0.45) as f32;
        assert!((target.saturation - expected_sat).abs() < 0.01);
    }

    #[test]
    fn observed_world_maps_to_validated_pre_space_and_seed() {
        let world = mini_world();
        world.validate().unwrap();
        let complex = pre_space_from_observed_world(&world).unwrap();
        assert_eq!(complex.regions.len(), 2);
        assert_eq!(complex.p_sets.channels, OBSERVED_CHANNELS);
        assert_eq!(complex.contact.entries().len(), 2);
        assert!((complex.p_sets.values(RegionId(0)).unwrap()[0] - Complex::new(0.6, 0.0)).norm() < 1.0e-6);
        assert!((complex.p_sets.values(RegionId(0)).unwrap()[2] - Complex::new(0.99, 0.0)).norm() < 1.0e-6);
        let seed = core_seed_from_observed_world(&world).unwrap();
        assert_eq!(seed.observations.len(), 2);
        assert!((seed.project_channel(1, 0).unwrap() - Complex::new(0.4, 0.0)).norm() < 1.0e-6);
        let text = seed.encode_json().unwrap();
        let decoded = HolomovementSeed::decode_json(&text).unwrap();
        assert_eq!(seed.digest().unwrap(), decoded.digest().unwrap());
        let summary = core_seed_summary(&seed).unwrap();
        assert_eq!(summary.regions, 2);
        assert_eq!(summary.contacts, 2);
        assert!(summary.dual_transform_invertible);
        let targets = continuation_display_targets_from_observed_world(&world, 4).unwrap();
        assert_eq!(targets.len(), 4);
        assert!(targets.iter().all(|target| target.luma_mean.is_finite()
            && target.luma_contrast.is_finite()
            && target.saturation.is_finite()));
        let mut beable = intervention_beable_from_observed_world(&world, 1.0 / 30.0).unwrap();
        let before_contact = beable.complex.contact.entries().len();
        let gain = intervene_beable_light(&mut beable, 30.0).unwrap();
        assert!(beable.complex.contact.entries().len() >= before_contact);
        assert!(gain.is_finite() && gain > 0.0);
        assert_eq!(beable.clock.tick(), 1);
        let mut unlit = intervention_beable_from_observed_world(&world, 1.0 / 30.0).unwrap();
        let _ = intervene_beable_light(&mut unlit, 0.0).unwrap();
        assert!(unlit.excitation.norm_sq() > 0.0);
    }

    #[test]
    fn core_seed_carries_observed_chart_closure() {
        let world = mini_world();
        let seed = core_seed_from_observed_world(&world).unwrap();
        assert!(seed.local_chart.is_none());
        let mut regions = Vec::new();
        let mut positions = Vec::new();
        let mut p_sets = PSet::new(2).unwrap();
        let mut contact = ContactMatrix::new();
        for index in 0..4u64 {
            let id = RegionId(index);
            let mut boundary = Vec::new();
            if index > 0 {
                boundary.push(BoundaryLink {
                    neighbor: RegionId(index - 1),
                    orientation: -1,
                    measure: 1.0,
                });
            }
            if index < 3 {
                boundary.push(BoundaryLink {
                    neighbor: RegionId(index + 1),
                    orientation: 1,
                    measure: 1.0,
                });
            }
            regions.push(RegionChart {
                id,
                scale: 0,
                rank: 1,
                measure: 1.0 + index as f64,
                boundary,
                provenance: Provenance::Observed,
                uncertainty: 0.0,
            });
            positions.push(ChartRegionPosition {
                region: id,
                coordinate: [index as i32, 0, 0],
            });
            p_sets
                .set(
                    id,
                    vec![
                        Complex::new(1.0 + 2.0 * index as f64, 0.0),
                        Complex::new(0.5, index as f64),
                    ],
                )
                .unwrap();
            if index > 0 {
                let previous = RegionId(index - 1);
                contact.set(previous, id, Complex::ONE).unwrap();
                contact.set(id, previous, Complex::ONE).unwrap();
            }
        }
        let patch = ObservedChartPatch::new(
            1,
            PreSpaceComplex::new(regions, p_sets, contact, Vec::new()).unwrap(),
            positions,
        )
        .unwrap();
        let with_chart = core_seed_with_observed_chart(
            &seed,
            patch,
            0,
            2,
            &ClosureConfig::default(),
        )
        .unwrap();
        let chart = with_chart.local_chart.as_ref().unwrap();
        assert_eq!(chart.extension.generated.len(), 2);
        assert!(chart
            .extension
            .generated
            .iter()
            .all(|generated| generated.provenance == Provenance::Inferred));
        let encoded = with_chart.encode_hseed4().unwrap();
        let decoded = HolomovementSeed::decode_hseed4(&encoded).unwrap();
        assert_eq!(decoded.local_chart.as_ref(), Some(chart));

        let motif_chart = extract_motif_charts(
            1,
            [4, 1, 1],
            &[
                vec![0.0, 0.0],
                vec![1.0, 0.0],
                vec![0.0, 0.0],
                vec![1.0, 0.0],
            ],
            0,
            2,
            2,
            &ClosureConfig::default(),
        )
        .unwrap();
        let with_motifs =
            core_seed_with_motif_charts(&seed, vec![motif_chart.clone()]).unwrap();
        assert_eq!(with_motifs.motif_charts, vec![motif_chart]);
        assert!(with_motifs.motif_charts[0].bands[0]
            .extension
            .generated
            .iter()
            .all(|generated| generated.provenance == Provenance::Inferred));
    }

    #[test]
    fn support_splat_chart_from_forms_samples_planes_and_counts_provenance() {
        let forms = vec![
            crate::unfoldment::FormSpec {
                center: [0.0, 0.0, 2.0],
                normal: [0.0, 0.0, 1.0],
                tangent_u: [1.0, 0.0, 0.0],
                tangent_v: [0.0, 1.0, 0.0],
                half_extent: [0.4, 0.4],
                material: 0,
                provenance: Origin::Observed,
                regions: 1,
                appearance: None,
            },
            crate::unfoldment::FormSpec {
                center: [0.0, 0.0, 4.0],
                normal: [0.0, 0.0, 1.0],
                tangent_u: [1.0, 0.0, 0.0],
                tangent_v: [0.0, 1.0, 0.0],
                half_extent: [0.4, 0.4],
                material: 0,
                provenance: Origin::Inferred,
                regions: 1,
                appearance: None,
            },
        ];
        let generated = support_splat_chart_from_forms(&forms, 0.2)
            .unwrap()
            .expect("sampled chart");
        assert_eq!(generated.sampled_forms, 2);
        assert_eq!(generated.observed_forms, 1);
        assert_eq!(generated.inferred_forms, 1);
        assert!(generated.chart.points.len() >= 32);
        assert_eq!(generated.clips.len(), generated.chart.points.len());
        let field = generated.field(0.0).unwrap().unwrap();
        let (depth, _) = field
            .raycast_hit([0.0, 0.0, 0.0], [0.0, 0.0, 1.0])
            .expect("front plane");
        assert!((depth - 2.0).abs() < 1.0e-9);
        assert!(support_splat_chart_from_forms(&forms, 0.0).is_err());
    }

    #[test]
    fn generated_support_splat_window_samples_unfolded_forms() {
        use crate::implicate::{
            ImplicateSeed, SeedAtom, SeedBounds, SeedHeat, SeedMaterial, SeedMotor, SeedPlane,
        };
        use crate::unfoldment::UnfoldOptions;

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
        let mut options = UnfoldOptions::default();
        options.observed_projection = false;
        options.dims = [32, 24, 32];
        options.cell = 0.25;
        options.max_regions = 4096;
        options.max_breadth = 3;
        options.origin = Some([-1.0, -1.0, -1.0]);
        let window = generated_support_splat_from_window(&seed, options, 0.25)
            .unwrap()
            .expect("generated window support");
        assert!(window.forms > 0);
        assert_eq!(window.generated.sampled_forms, window.forms);
        assert!(window.generated.observed_forms > 0);
        assert!(window.generated.inferred_forms > 0);
        assert_eq!(window.generated.clips.len(), window.generated.chart.points.len());
        assert!(window.generated.field(0.15).unwrap().is_some());
        assert!(generated_support_splat_from_window(&seed, options, 0.0).is_err());
    }

    #[test]
    fn support_splat_dedup_merges_duplicate_views_and_preserves_spacing() {
        let mut points = Vec::new();
        let mut normals = Vec::new();
        for copy in 0..4 {
            let jitter = copy as f64 * 0.002;
            for y in -3i32..=3 {
                for x in -3i32..=3 {
                    points.push([x as f64 * 0.2 + jitter, y as f64 * 0.2, 2.0 + jitter]);
                    normals.push([0.0, 0.0, 1.0]);
                }
            }
        }
        let single_view = support_splat_local_radius(&points[..49]).unwrap();
        assert!((single_view - 0.2).abs() < 1.0e-9, "{single_view}");
        let (unique, unique_normals) =
            deduplicate_support_points(&points, &normals, 0.25 * single_view);
        assert_eq!(unique.len(), 49);
        assert_eq!(unique_normals.len(), 49);
        let radius = support_splat_local_radius(&unique).unwrap();
        assert!((radius - 0.2).abs() < 1.0e-9, "{radius}");
        let duplicated: Vec<[f64; 3]> = unique.iter().chain(&unique).copied().collect();
        let opposite: Vec<[f64; 3]> = unique_normals
            .iter()
            .copied()
            .chain(std::iter::repeat([0.0, 0.0, -1.0]).take(unique.len()))
            .collect();
        let (kept, _) = deduplicate_support_points(&duplicated, &opposite, 0.05);
        assert_eq!(kept.len(), 98);
        assert!(extract_fit_support_splat_chart(&[]).unwrap().is_none());
    }
}
