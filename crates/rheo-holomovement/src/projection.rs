//! HM5 observer conditional projection over the pre-space p-set complex.
//!
//! One observer idempotent projects the shared 11-channel p-set field into the
//! display-referred radiance/material summary used by the GPU projection pass.
//! The observer does not own geometry or light; it only selects a conditional
//! slice of the same undivided pre-space complex.

use crate::complex::{Complex, ComplexMatrix};
use crate::prespace::{PreSpaceComplex, RegionId, Provenance};
use crate::propagator::ContinuousGenerator;
use crate::seed::ObservationOperator;

pub const PROJECTION_CHANNELS: usize = 11;

/// One region's conditional projection from the shared pre-space state:
/// observer visibility, radiance, material luma/saturation and the
/// observer-weighted contact support reaching neighboring regions.
#[derive(Clone, Debug, PartialEq)]
pub struct RegionProjection {
    pub region: RegionId,
    pub visibility: f64,
    pub radiance: f64,
    pub material_luma: f64,
    pub saturation: f64,
    pub contact_support: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ObserverDisplayProjection {
    /// Total observer visibility mass over the selected regions.
    pub visibility_mass: f64,
    /// Normalized observer visibility per region.
    pub region_visibility: Vec<(RegionId, f64)>,
    /// Per-region visibility/radiance/material/contact projection.
    pub regions: Vec<RegionProjection>,
    /// Display luminance mean in scene-referred [0, 1] channel units.
    pub luma_mean: f64,
    /// Display contrast measure in scene-referred [0, 1] channel units.
    pub luma_contrast: f64,
    /// Material saturation in [0, 1].
    pub saturation: f64,
    /// Material luma in [0, 1].
    pub material_luma: f64,
    /// Region openness weighted mean in [0, 1].
    pub openness: f64,
    /// Region aperture weighted mean in [0, 1].
    pub aperture: f64,
    /// Visibility-weighted cube-root region measure (gauge scale).
    pub region_scale: f64,
    /// Observed global material luma p-set channel (11).
    pub macro_material_luma: f64,
    /// Observed global material chroma p-set channel (12).
    pub macro_material_chroma: f64,
    /// Observed global feature emission mean p-set channel (13).
    pub macro_emission_mean: f64,
    /// Observed global feature emission peak p-set channel (14).
    pub macro_emission_peak: f64,
}

/// Project one observer's conditional visibility/radiance/material slice from
/// the core pre-space complex. Weights are the observation operator dual
/// coefficients; non-finite/zero-mass observations are rejected rather than
/// silently falling back to a default frame.
pub fn project_observer_display(
    complex: &PreSpaceComplex,
    observer: &ObservationOperator,
) -> Result<ObserverDisplayProjection, String> {
    complex.validate()?;
    if observer.region_weights.is_empty() {
        return Err("observer projection has no region weights".into());
    }
    let mut weight_sum = 0.0f64;
    let mut light = 0.0f64;
    let mut contrast = 0.0f64;
    let mut saturation = 0.0f64;
    let mut material_luma = 0.0f64;
    let mut openness = 0.0f64;
    let mut aperture = 0.0f64;
    let mut region_scale = 0.0f64;
    let mut emission_mean = 0.0f64;
    let mut emission_peak = 0.0f64;
    let mut macro_material_luma = 0.0f64;
    let mut macro_material_chroma = 0.0f64;
    let mut macro_emission_mean = 0.0f64;
    let mut macro_emission_peak = 0.0f64;
    let mut has_macro = true;
    let mut raw = Vec::with_capacity(observer.region_weights.len());
    for (region, coefficient) in &observer.region_weights {
        if !coefficient.is_finite() {
            return Err("observer projection weight is not finite".into());
        }
        let weight = coefficient.norm();
        if weight <= 0.0 {
            continue;
        }
        let values = complex
            .p_sets
            .values(*region)
            .ok_or_else(|| "observer projection references unknown region".to_string())?;
        if values.len() < PROJECTION_CHANNELS {
            return Err("core p-set has too few channels for observer projection".into());
        }
        weight_sum += weight;
        light += weight * values[3].re.max(0.0);
        contrast += weight * values[4].re.max(0.0);
        saturation += weight * values[10].re.clamp(0.0, 1.0);
        material_luma += weight * values[9].re.clamp(0.0, 1.0);
        let emission = values[8].re.clamp(0.0, 1.0);
        emission_mean += weight * emission;
        emission_peak = emission_peak.max(emission);
        openness += weight * values[5].re.clamp(0.0, 1.0);
        aperture += weight * values[7].re.clamp(0.0, 1.0);
        region_scale += weight * values[2].re.max(1.0e-12).cbrt();
        if values.len() >= 15 {
            macro_material_luma += weight * values[11].re.clamp(0.0, 1.0);
            macro_material_chroma += weight * values[12].re.clamp(0.0, 1.0);
            macro_emission_mean += weight * values[13].re.clamp(0.0, 1.0);
            macro_emission_peak = macro_emission_peak.max(values[14].re.clamp(0.0, 1.0));
        } else {
            has_macro = false;
        }
        raw.push((*region, weight));
    }
    if weight_sum <= 1.0e-15 {
        return Err("observer projection has zero visibility mass".into());
    }
    let region_visibility: Vec<(RegionId, f64)> = raw
        .iter()
        .map(|(region, weight)| (*region, weight / weight_sum))
        .collect();
    let mut regions = Vec::with_capacity(raw.len());
    for (region, _) in &raw {
        let visibility = region_visibility
            .iter()
            .find(|(candidate, _)| candidate == region)
            .map_or(0.0, |(_, value)| *value);
        let values = complex
            .p_sets
            .values(*region)
            .ok_or_else(|| "observer projection lost region".to_string())?;
        let radiance = visibility * values[3].re.max(0.0);
        let material_luma = values[9].re.clamp(0.0, 1.0);
        let saturation = values[10].re.clamp(0.0, 1.0);
        let contact_support = complex
            .contact
            .neighbors(*region)
            .into_iter()
            .map(|neighbor| {
                let neighbor_visibility = region_visibility
                    .iter()
                    .find(|(candidate, _)| *candidate == neighbor)
                    .map_or(0.0, |(_, value)| *value);
                complex.contact.get(*region, neighbor).norm() * neighbor_visibility
            })
            .sum();
        regions.push(RegionProjection {
            region: *region,
            visibility,
            radiance,
            material_luma,
            saturation,
            contact_support,
        });
    }
    Ok(ObserverDisplayProjection {
        visibility_mass: weight_sum,
        region_visibility,
        regions,
        luma_mean: (light / weight_sum).clamp(0.0, 1.0),
        luma_contrast: (contrast / weight_sum).clamp(0.0, 1.0),
        saturation: (saturation / weight_sum).clamp(0.0, 1.0),
        material_luma: (material_luma / weight_sum).clamp(0.0, 1.0),
        openness: (openness / weight_sum).clamp(0.0, 1.0),
        aperture: (aperture / weight_sum).clamp(0.0, 1.0),
        region_scale: (region_scale / weight_sum).max(0.0),
        macro_material_luma: if has_macro {
            (macro_material_luma / weight_sum).clamp(0.0, 1.0)
        } else {
            (material_luma / weight_sum).clamp(0.0, 1.0)
        },
        macro_material_chroma: if has_macro {
            (macro_material_chroma / weight_sum).clamp(0.0, 1.0)
        } else {
            ((saturation / weight_sum).clamp(0.0, 1.0)) * 0.35
        },
        macro_emission_mean: if has_macro {
            (macro_emission_mean / weight_sum).clamp(0.0, 1.0)
        } else {
            (emission_mean / weight_sum).clamp(0.0, 1.0)
        },
        macro_emission_peak: if has_macro {
            macro_emission_peak.clamp(0.0, 1.0)
        } else {
            emission_peak.clamp(0.0, 1.0)
        },
    })
}

/// Propagate the observer's dual-pairing field through one shared contact
/// Hermitian Cayley step sequence (`T^steps`), then project visibility,
/// radiance and material channels. `steps = 0` equals direct observer
/// projection; an intervention in the contact matrix changes the evolved
/// visibility/radiance on the same core state.
pub fn project_observer_display_propagated(
    complex: &PreSpaceComplex,
    observer: &ObservationOperator,
    dt: f64,
    steps: u32,
) -> Result<ObserverDisplayProjection, String> {
    complex.validate()?;
    if !dt.is_finite() || dt < 0.0 {
        return Err("observer propagation dt must be finite and non-negative".into());
    }
    if steps == 0 {
        return project_observer_display(complex, observer);
    }
    let ids = complex.region_ids();
    let n = ids.len();
    let mut rows = vec![vec![Complex::ZERO; n]; n];
    for (row, from) in ids.iter().enumerate() {
        for (col, to) in ids.iter().enumerate() {
            let forward = complex.contact.get(*from, *to);
            let reverse = complex.contact.get(*to, *from);
            rows[row][col] = (forward + reverse.conj()).scale(0.5);
        }
    }
    let matrix = ComplexMatrix::from_rows(&rows)?;
    let generator = ContinuousGenerator::new(matrix)?;
    let propagator = generator.cayley_propagator(dt)?;
    let mut field = vec![Complex::ZERO; n];
    for (region, coefficient) in &observer.region_weights {
        if let Some(index) = ids.iter().position(|candidate| candidate == region) {
            field[index] += *coefficient;
        }
    }
    for _ in 0..steps {
        field = propagator.unfold(&field)?;
    }
    let mut weights = Vec::new();
    for (region, value) in ids.iter().zip(field) {
        if value.norm() > 1.0e-15 {
            weights.push((*region, value));
        }
    }
    if weights.is_empty() {
        return Err("propagated observer has zero visibility mass".into());
    }
    let evolved = ObservationOperator::new(
        observer.id,
        observer.frame_index,
        weights,
        observer.mask_fraction,
        observer.provenance,
    )?;
    project_observer_display(complex, &evolved)
}

/// Build the canonical all-region observer from the pre-space weight channel.
pub fn pre_space_display_observer(
    complex: &PreSpaceComplex,
) -> Result<ObservationOperator, String> {
    complex.validate()?;
    let mut weights = Vec::with_capacity(complex.regions.len());
    for region in complex.region_ids() {
        let values = complex
            .p_sets
            .values(region)
            .ok_or_else(|| "pre-space missing region p-set".to_string())?;
        if values.len() < PROJECTION_CHANNELS {
            return Err("core p-set has too few channels for display observer".into());
        }
        let weight = values[0].re.max(0.0);
        if weight > 0.0 {
            weights.push((region, Complex::new(weight, 0.0)));
        }
    }
    if weights.is_empty() {
        return Err("pre-space has no positive region weight for display observer".into());
    }
    ObservationOperator::new(0, 0, weights, 1.0, Provenance::Inferred)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::complex::Complex;
    use crate::order::OrderHierarchy;
    use crate::prespace::{ContactMatrix, PSet, PreSpaceComplex, Provenance, RegionChart};
    use crate::seed::ObservationOperator;

    fn complex() -> PreSpaceComplex {
        let regions = vec![
            RegionChart {
                id: RegionId(0),
                scale: 0,
                rank: 2,
                measure: 1.0,
                boundary: Vec::new(),
                provenance: Provenance::Observed,
                uncertainty: 0.0,
            },
            RegionChart {
                id: RegionId(1),
                scale: 0,
                rank: 2,
                measure: 1.0,
                boundary: Vec::new(),
                provenance: Provenance::Inferred,
                uncertainty: 0.2,
            },
        ];
        let mut pset = PSet::new(PROJECTION_CHANNELS).unwrap();
        let a = vec![
            Complex::new(2.0, 0.0),
            Complex::new(0.8, 0.0),
            Complex::new(1.0, 0.0),
            Complex::new(0.2, 0.0),
            Complex::new(0.1, 0.0),
            Complex::new(0.5, 0.0),
            Complex::new(0.5, 0.0),
            Complex::new(0.2, 0.0),
            Complex::new(0.0, 0.0),
            Complex::new(0.4, 0.0),
            Complex::new(0.3, 0.0),
        ];
        let b = vec![
            Complex::new(1.0, 0.0),
            Complex::new(0.6, 0.0),
            Complex::new(1.0, 0.0),
            Complex::new(0.8, 0.0),
            Complex::new(0.4, 0.0),
            Complex::new(0.4, 0.0),
            Complex::new(0.5, 0.0),
            Complex::new(0.2, 0.0),
            Complex::new(0.0, 0.0),
            Complex::new(0.7, 0.0),
            Complex::new(0.6, 0.0),
        ];
        pset.set(RegionId(0), a).unwrap();
        pset.set(RegionId(1), b).unwrap();
        let mut contact = ContactMatrix::new();
        contact.set(RegionId(0), RegionId(1), Complex::ONE).unwrap();
        contact.set(RegionId(1), RegionId(0), Complex::ONE).unwrap();
        PreSpaceComplex::new(
            regions,
            pset,
            contact,
            vec![OrderHierarchy::from_samples(&[0.0, 1.0, 2.0], 2).unwrap()],
        )
        .unwrap()
    }

    #[test]
    fn observer_projection_weights_radiance_material_and_normalizes_visibility() {
        let complex = complex();
        let observer = ObservationOperator::new(
            1,
            0,
            vec![(RegionId(0), Complex::new(2.0, 0.0)), (RegionId(1), Complex::ONE)],
            1.0,
            Provenance::Observed,
        )
        .unwrap();
        let projected = project_observer_display(&complex, &observer).unwrap();
        assert!((projected.visibility_mass - 3.0).abs() < 1.0e-12);
        let expected_luma = (2.0 * 0.2 + 1.0 * 0.8) / 3.0;
        let expected_contrast = (2.0 * 0.1 + 1.0 * 0.4) / 3.0;
        let expected_sat = (2.0 * 0.3 + 1.0 * 0.6) / 3.0;
        assert!((projected.luma_mean - expected_luma).abs() < 1.0e-12);
        assert!((projected.luma_contrast - expected_contrast).abs() < 1.0e-12);
        assert!((projected.saturation - expected_sat).abs() < 1.0e-12);
        let vis_sum: f64 = projected.region_visibility.iter().map(|(_, w)| *w).sum();
        assert!((vis_sum - 1.0).abs() < 1.0e-12);
        assert_eq!(projected.regions.len(), 2);
        let region0 = projected
            .regions
            .iter()
            .find(|row| row.region == RegionId(0))
            .unwrap();
        assert!((region0.visibility - 2.0 / 3.0).abs() < 1.0e-12);
        assert!((region0.radiance - (2.0 / 3.0) * 0.2).abs() < 1.0e-12);
        assert!((region0.material_luma - 0.4).abs() < 1.0e-12);
        assert!((region0.saturation - 0.3).abs() < 1.0e-12);
        assert!(region0.contact_support > 0.0);
        let canonical = pre_space_display_observer(&complex).unwrap();
        let projected_canonical = project_observer_display(&complex, &canonical).unwrap();
        let expected_luma = (2.0 * 0.2 + 1.0 * 0.8) / 3.0;
        assert!((projected_canonical.luma_mean - expected_luma).abs() < 1.0e-12);
    }

    #[test]
    fn contact_edit_changes_core_visibility_radiance_material_support() {
        let complex = complex();
        let observer = pre_space_display_observer(&complex).unwrap();
        let before = project_observer_display(&complex, &observer).unwrap();
        let support_before = before.regions[0].contact_support;
        let mut edited = complex;
        edited
            .contact
            .set(RegionId(0), RegionId(1), Complex::new(3.0, 0.0))
            .unwrap();
        edited
            .contact
            .set(RegionId(1), RegionId(0), Complex::new(3.0, 0.0))
            .unwrap();
        let after = project_observer_display(&edited, &observer).unwrap();
        assert!(after.regions[0].contact_support > support_before);
        assert_eq!(before.luma_mean, after.luma_mean);
    }

    #[test]
    fn observer_projection_rejects_zero_mass_and_unknown_regions() {
        let complex = complex();
        let zero = ObservationOperator::new(
            1,
            0,
            vec![(RegionId(0), Complex::ZERO)],
            1.0,
            Provenance::Observed,
        )
        .unwrap();
        assert!(project_observer_display(&complex, &zero).is_err());
        let mut unknown = zero.clone();
        unknown.region_weights = vec![(RegionId(99), Complex::ONE)];
        assert!(project_observer_display(&complex, &unknown).is_err());
    }
    #[test]
    fn observer_projection_propagates_under_contact_unitary_and_intervention() {
        let complex = complex();
        let observer = pre_space_display_observer(&complex).unwrap();
        let direct = project_observer_display(&complex, &observer).unwrap();
        let zero = project_observer_display_propagated(&complex, &observer, 0.2, 0).unwrap();
        assert_eq!(direct, zero);
        let one = project_observer_display_propagated(&complex, &observer, 0.2, 1).unwrap();
        let two = project_observer_display_propagated(&complex, &observer, 0.2, 2).unwrap();
        assert!(one.regions.iter().all(|row| row.visibility.is_finite()));
        assert_ne!(one.luma_mean, direct.luma_mean);
        assert_ne!(two.luma_mean, one.luma_mean);
        let mut edited = complex;
        edited
            .contact
            .set(RegionId(0), RegionId(1), Complex::new(2.0, 0.5))
            .unwrap();
        edited
            .contact
            .set(RegionId(1), RegionId(0), Complex::new(2.0, -0.5))
            .unwrap();
        let after_edit = project_observer_display_propagated(&edited, &observer, 0.2, 1).unwrap();
        assert_ne!(after_edit.regions, one.regions);
    }

}
