//! HM5 core visibility/radiance/material transport diffusion step.
//!
//! The direct observer slice is the classical-limit oracle. One explicit
//! contact-diffusion step transports visibility over the contact matrix and
//! remaps radiance/material channels from the same pre-space p-sets. The
//! residual between transported and direct slices is recorded, and the same
//! equation is mirrored by the GPU compute pass.

use serde::{Deserialize, Serialize};

use crate::complex::Complex;
use crate::prespace::{PreSpaceComplex, Provenance, RegionId};
use crate::seed::ObservationOperator;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TransportRegionSample {
    pub region: RegionId,
    pub visibility: f64,
    pub radiance: f64,
    pub material_luma: f64,
    pub saturation: f64,
    pub contact_support: f64,
    pub observed: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CoreSurfaceTransport {
    pub schema: String,
    pub diffusivity: f64,
    pub visibility_mass: f64,
    pub luma_mean: f64,
    pub luma_contrast: f64,
    pub saturation: f64,
    pub material_luma: f64,
    pub classical_residual: f64,
    pub regions: Vec<TransportRegionSample>,
}

impl CoreSurfaceTransport {
    pub fn project(
        complex: &PreSpaceComplex,
        observer: &ObservationOperator,
        diffusivity: f64,
    ) -> Result<Self, String> {
        complex.validate()?;
        if !diffusivity.is_finite() || !(0.0..=0.5).contains(&diffusivity) {
            return Err("transport diffusivity must be finite in [0, 0.5]".into());
        }
        if observer.region_weights.is_empty() {
            return Err("transport observer has no region weights".into());
        }
        let ids = complex.region_ids();
        let n = ids.len();
        let mut raw = vec![0.0f64; n];
        let mut weight_sum = 0.0f64;
        for (region, coefficient) in &observer.region_weights {
            if !coefficient.is_finite() {
                return Err("transport observer weight is not finite".into());
            }
            if let Some(index) = ids.iter().position(|candidate| candidate == region) {
                let weight = coefficient.norm();
                raw[index] += weight;
                weight_sum += weight;
            }
        }
        if weight_sum <= 1.0e-15 {
            return Err("transport observer has zero visibility mass".into());
        }
        let direct_visibility: Vec<f64> = raw.iter().map(|weight| weight / weight_sum).collect();
        let mut transported_visibility = vec![0.0f64; n];
        let mut neighbor_weight = vec![0.0f64; n];
        for (i, region) in ids.iter().enumerate() {
            let mut sum_weight = 0.0f64;
            let mut neighbor_sum = 0.0f64;
            for (j, other) in ids.iter().enumerate() {
                if i == j {
                    continue;
                }
                let weight = complex.contact.get(*region, *other).norm();
                if weight <= 1.0e-15 {
                    continue;
                }
                sum_weight += weight;
                neighbor_sum += weight * direct_visibility[j];
            }
            neighbor_weight[i] = sum_weight;
            let neighbor_avg = if sum_weight > 1.0e-15 {
                neighbor_sum / sum_weight
            } else {
                direct_visibility[i]
            };
            transported_visibility[i] =
                (1.0 - diffusivity) * direct_visibility[i] + diffusivity * neighbor_avg;
        }
        let transport_sum: f64 = transported_visibility.iter().sum();
        if transport_sum <= 1.0e-15 {
            return Err("transport visibility lost all mass".into());
        }
        for value in &mut transported_visibility {
            *value /= transport_sum;
        }
        let mut regions = Vec::with_capacity(n);
        let mut luma_mean = 0.0f64;
        let mut luma_contrast = 0.0f64;
        let mut saturation = 0.0f64;
        let mut material_luma = 0.0f64;
        let mut residual = 0.0f64;
        for (i, region) in ids.iter().enumerate() {
            let values = complex
                .p_sets
                .values(*region)
                .ok_or_else(|| "transport missing region p-set".to_string())?;
            if values.len() < 11 {
                return Err("transport p-set has too few channels".into());
            }
            let light = values[3].re.max(0.0);
            let contrast = values[4].re.max(0.0);
            let mat_luma = values[9].re.clamp(0.0, 1.0);
            let sat = values[10].re.clamp(0.0, 1.0);
            let visibility = transported_visibility[i];
            let direct_radiance = direct_visibility[i] * light;
            let radiance = visibility * light;
            let contact_support = ids
                .iter()
                .enumerate()
                .filter(|(j, _)| *j != i)
                .map(|(j, other)| {
                    complex.contact.get(*region, *other).norm() * transported_visibility[j]
                })
                .sum();
            luma_mean += visibility * light;
            luma_contrast += visibility * contrast;
            saturation += visibility * sat;
            material_luma += visibility * mat_luma;
            residual += (visibility - direct_visibility[i]).abs()
                + (radiance - direct_radiance).abs()
                + (mat_luma - values[9].re.clamp(0.0, 1.0)).abs() * 0.0
                + (sat - values[10].re.clamp(0.0, 1.0)).abs() * 0.0;
            let detail = complex
                .regions
                .get(region)
                .ok_or_else(|| "transport missing region chart".to_string())?;
            regions.push(TransportRegionSample {
                region: *region,
                visibility,
                radiance,
                material_luma: mat_luma,
                saturation: sat,
                contact_support,
                observed: matches!(detail.provenance, Provenance::Observed),
            });
        }
        residual /= n.max(1) as f64;
        Ok(Self {
            schema: "rheo-holomovement-surface-transport/1".into(),
            diffusivity,
            visibility_mass: weight_sum,
            luma_mean,
            luma_contrast,
            saturation,
            material_luma,
            classical_residual: residual,
            regions,
        })
    }

    pub fn all_finite(&self) -> bool {
        self.visibility_mass.is_finite()
            && self.luma_mean.is_finite()
            && self.luma_contrast.is_finite()
            && self.saturation.is_finite()
            && self.material_luma.is_finite()
            && self.classical_residual.is_finite()
            && self.regions.iter().all(|row| {
                row.visibility.is_finite()
                    && row.radiance.is_finite()
                    && row.material_luma.is_finite()
                    && row.saturation.is_finite()
                    && row.contact_support.is_finite()
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::order::OrderHierarchy;
    use crate::prespace::{ContactMatrix, PSet, PreSpaceComplex, Provenance, RegionChart, RegionId};
    use crate::projection::pre_space_display_observer;

    fn complex(contact: f64) -> PreSpaceComplex {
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
                uncertainty: 0.1,
            },
        ];
        let mut pset = PSet::new(11).unwrap();
        for (region, weight, light, saturation) in [(0, 2.0, 0.2, 0.3), (1, 1.0, 0.8, 0.6)] {
            let mut values = vec![Complex::new(1.0, 0.0); 11];
            values[0] = Complex::new(weight, 0.0);
            values[3] = Complex::new(light, 0.0);
            values[4] = Complex::new(0.1, 0.0);
            values[9] = Complex::new(0.5, 0.0);
            values[10] = Complex::new(saturation, 0.0);
            pset.set(RegionId(region), values).unwrap();
        }
        let mut contacts = ContactMatrix::new();
        if contact > 0.0 {
            contacts.set(RegionId(0), RegionId(1), Complex::new(contact, 0.0)).unwrap();
            contacts.set(RegionId(1), RegionId(0), Complex::new(contact, 0.0)).unwrap();
        }
        PreSpaceComplex::new(
            regions,
            pset,
            contacts,
            vec![OrderHierarchy::from_samples(&[0.0, 1.0, 2.0], 2).unwrap()],
        )
        .unwrap()
    }

    #[test]
    fn surface_transport_moves_visibility_and_records_classical_residual() {
        let coupled = complex(0.7);
        let observer = pre_space_display_observer(&coupled).unwrap();
        let direct = CoreSurfaceTransport::project(&coupled, &observer, 0.0).unwrap();
        assert_eq!(direct.classical_residual, 0.0);
        assert_eq!(direct.regions.len(), 2);
        assert!(direct.regions[0].observed);
        assert!(!direct.regions[1].observed);
        let moved = CoreSurfaceTransport::project(&coupled, &observer, 0.35).unwrap();
        assert!(moved.classical_residual > 0.0);
        assert!(moved.all_finite());
        assert_ne!(moved.regions[0].visibility, direct.regions[0].visibility);
        assert!(moved.regions.iter().all(|row| row.contact_support >= 0.0));
        let no_contact = complex(0.0);
        let observer = pre_space_display_observer(&no_contact).unwrap();
        let moved = CoreSurfaceTransport::project(&no_contact, &observer, 0.35).unwrap();
        assert_eq!(moved.classical_residual, 0.0);
    }
}
