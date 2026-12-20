//! Local pre-space field closure: order-conditioned continuation of a contact
//! line with explicit horizon refusal (§15.6, §15.10, §15.11).
//!
//! The closure is deliberately *not* a room/chamber template. Given observed
//! p-set samples along a locally connected line of regions, it fits recursive
//! finite differences (similar differences / different similarities), predicts
//! the next p-set/measure/contact values at a chart offset, and creates
//! `Inferred` regions only when the order is uniform and the leave-one-out
//! residual is bounded. A non-local contact graph, a non-uniform order or an
//! over-uncertain extrapolation is refused rather than filled with a kit.
//!
//! The predictor is linear in the p-set samples, so a field/region dual
//! transform acts equivariantly on the generated p-set; the same closure law
//! applies to geometry (region measure), contact weights and appearance
//! channels without a second authority.

use serde::{Deserialize, Serialize};

use crate::complex::Complex;
use crate::prespace::{
    BoundaryLink, ContactMatrix, PSet, PreSpaceComplex, Provenance, RegionChart, RegionId,
};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ClosureConfig {
    /// Maximum finite-difference order considered.
    pub max_order: usize,
    /// Minimum scale-invariant similarity of the selected difference level.
    pub min_similarity: f64,
    /// Maximum relative leave-one-out residual allowed for an inferred step.
    pub max_uncertainty: f64,
    /// Local contact degree bound; above it the complex is at a horizon.
    pub max_neighbors: usize,
}

impl Default for ClosureConfig {
    fn default() -> Self {
        Self {
            max_order: 3,
            min_similarity: 0.95,
            max_uncertainty: 0.10,
            max_neighbors: 2,
        }
    }
}

impl ClosureConfig {
    pub fn validate(&self) -> Result<(), ClosureRefusal> {
        if self.max_order == 0 || self.max_order > 8 {
            return Err(ClosureRefusal::InvalidConfig(
                "closure max_order must be in 1..=8".into(),
            ));
        }
        if !self.min_similarity.is_finite() || !(0.0..=1.0).contains(&self.min_similarity) {
            return Err(ClosureRefusal::InvalidConfig(
                "closure min_similarity must be in [0, 1]".into(),
            ));
        }
        if !self.max_uncertainty.is_finite() || self.max_uncertainty < 0.0 {
            return Err(ClosureRefusal::InvalidConfig(
                "closure max_uncertainty must be finite and non-negative".into(),
            ));
        }
        if self.max_neighbors == 0 {
            return Err(ClosureRefusal::InvalidConfig(
                "closure max_neighbors must be positive".into(),
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ClosureRefusal {
    InvalidConfig(String),
    EmptySeries,
    EmptyLine,
    UnknownRegion(RegionId),
    DuplicateRegion(RegionId),
    NotContactLine { index: usize },
    NonLocalContact { max_degree: usize, limit: usize },
    OrderNotUniform { channel: usize, best_similarity: f64, required: f64 },
    UncertaintyExceeded { channel: usize, uncertainty: f64, limit: f64 },
    NonPositiveMeasure { region: RegionId },
    NonFiniteValue,
}

impl std::fmt::Display for ClosureRefusal {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{self:?}")
    }
}

impl std::error::Error for ClosureRefusal {}

/// One scale-invariant recursive-order continuation of a complex-valued
/// sequence. `order` is the lowest finite-difference order whose next
/// difference level is uniform; `uncertainty` is the relative leave-one-out
/// residual at the last observed sample.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SeriesClosure {
    pub order: usize,
    pub similarity: f64,
    pub uncertainty: f64,
    last: Complex,
    backward_differences: Vec<Complex>,
}

impl SeriesClosure {
    fn level_similarity(differences: &[Complex]) -> f64 {
        if differences.len() < 2 {
            return 1.0;
        }
        let n = differences.len() as f64;
        let mean = differences
            .iter()
            .fold(Complex::ZERO, |acc, value| acc + *value)
            / n;
        let mut variance = 0.0f64;
        let mut scale = 0.0f64;
        for value in differences {
            let delta = *value - mean;
            variance += delta.norm_sq();
            scale = scale.max(value.norm()).max(mean.norm());
        }
        let spread = (variance / n).sqrt();
        if scale <= 1.0e-15 {
            return 1.0;
        }
        (1.0 / (1.0 + spread / scale)).clamp(0.0, 1.0)
    }

    fn difference_levels(samples: &[Complex], order: usize) -> Vec<Vec<Complex>> {
        let mut levels = Vec::with_capacity(order + 1);
        levels.push(samples.to_vec());
        for _ in 1..=order {
            let previous = levels.last().expect("levels is non-empty");
            if previous.len() < 2 {
                levels.push(Vec::new());
            } else {
                levels.push(
                    previous
                        .windows(2)
                        .map(|pair| pair[1] - pair[0])
                        .collect(),
                );
            }
        }
        levels
    }

    fn forecast_with_order(samples: &[Complex], order: usize, h: f64) -> Result<Complex, ClosureRefusal> {
        if samples.is_empty() {
            return Err(ClosureRefusal::EmptySeries);
        }
        if !h.is_finite() || h < 0.0 {
            return Err(ClosureRefusal::NonFiniteValue);
        }
        let levels = Self::difference_levels(samples, order);
        if order >= levels.len() || levels[order].is_empty() {
            return Err(ClosureRefusal::EmptySeries);
        }
        // Newton backward-difference form:
        //   s(n-1+h) = sum_{k=0..d} C(h+k-1, k) Δ^k s(n-1)
        // with the last entry of each forward-difference level equal to the
        // backward difference at the last sample.
        let mut sum = samples[samples.len() - 1];
        let mut binomial = 1.0f64;
        for k in 1..=order {
            binomial *= (h + k as f64 - 1.0) / k as f64;
            let last = *levels[k]
                .last()
                .ok_or(ClosureRefusal::EmptySeries)?;
            sum += last * binomial;
        }
        if !sum.is_finite() {
            return Err(ClosureRefusal::NonFiniteValue);
        }
        Ok(sum)
    }

    pub fn fit(samples: &[Complex], config: &ClosureConfig) -> Result<Self, ClosureRefusal> {
        config.validate()?;
        if samples.is_empty() {
            return Err(ClosureRefusal::EmptySeries);
        }
        if samples.iter().any(|value| !value.is_finite()) {
            return Err(ClosureRefusal::NonFiniteValue);
        }
        if samples.len() == 1 {
            return Ok(Self {
                order: 0,
                similarity: 1.0,
                uncertainty: 0.0,
                last: samples[0],
                backward_differences: vec![samples[0]],
            });
        }
        if samples.len() < 3 {
            return Err(ClosureRefusal::OrderNotUniform {
                channel: 0,
                best_similarity: 0.0,
                required: config.min_similarity,
            });
        }
        // At least two intervals are required to test uniformity of a
        // difference level; a single difference is not an order statement.
        let max_order = config.max_order.min(samples.len().saturating_sub(2));
        let levels = Self::difference_levels(samples, max_order);
        let mut selected = None;
        let mut best_similarity = 0.0f64;
        for order in 1..=max_order {
            let similarity = Self::level_similarity(&levels[order]);
            best_similarity = best_similarity.max(similarity);
            if similarity >= config.min_similarity {
                selected = Some((order, similarity));
                break;
            }
        }
        let Some((order, similarity)) = selected else {
            return Err(ClosureRefusal::OrderNotUniform {
                channel: 0,
                best_similarity,
                required: config.min_similarity,
            });
        };
        let prefix = &samples[..samples.len() - 1];
        let prediction = Self::forecast_with_order(prefix, order, 1.0)?;
        let actual = samples[samples.len() - 1];
        let scale = actual.norm().max(prefix[prefix.len() - 1].norm()).max(1.0e-9);
        let uncertainty = (prediction - actual).norm() / scale;
        if !uncertainty.is_finite() {
            return Err(ClosureRefusal::NonFiniteValue);
        }
        if uncertainty > config.max_uncertainty {
            return Err(ClosureRefusal::UncertaintyExceeded {
                channel: 0,
                uncertainty,
                limit: config.max_uncertainty,
            });
        }
        let backward_differences: Vec<Complex> = (0..=order)
            .map(|level| levels[level].last().copied().unwrap_or(Complex::ZERO))
            .collect();
        Ok(Self {
            order,
            similarity,
            uncertainty,
            last: samples[samples.len() - 1],
            backward_differences,
        })
    }

    /// Evaluate the continued polynomial at a future chart offset `h >= 0`.
    /// Integer steps are the discrete region continuation; non-integer offsets
    /// provide a continuous style-field value for procedural texture/chart
    /// sampling.
    pub fn forecast_at(&self, h: f64) -> Result<Complex, ClosureRefusal> {
        if !h.is_finite() || h < 0.0 {
            return Err(ClosureRefusal::NonFiniteValue);
        }
        let mut sum = self.last;
        let mut binomial = 1.0f64;
        for k in 1..=self.order {
            binomial *= (h + k as f64 - 1.0) / k as f64;
            sum += self.backward_differences[k] * binomial;
        }
        if !sum.is_finite() {
            return Err(ClosureRefusal::NonFiniteValue);
        }
        Ok(sum)
    }

    pub fn forecast_steps(&self, steps: usize) -> Result<Complex, ClosureRefusal> {
        self.forecast_at(steps as f64)
    }
}

/// One generated region in a closure extension.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GeneratedRegion {
    pub region: RegionId,
    pub parent: RegionId,
    pub p_set: Vec<Complex>,
    pub channel_orders: Vec<usize>,
    pub uncertainty: f64,
    pub measure: f64,
    pub provenance: Provenance,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ClosureExtension {
    pub complex: PreSpaceComplex,
    pub generated: Vec<GeneratedRegion>,
}

/// Extend a locally connected observed contact line by `steps` inferred
/// regions using order-conditioned p-set, measure and contact continuation.
/// The original observed regions keep `Observed` provenance; every new region
/// is `Inferred`, and non-local contact / non-uniform order / over-uncertain
/// extrapolation refuses instead of substituting a closure kit.
pub fn extend_contact_line(
    complex: &PreSpaceComplex,
    line: &[RegionId],
    steps: usize,
    config: &ClosureConfig,
) -> Result<ClosureExtension, ClosureRefusal> {
    config.validate()?;
    complex.validate().map_err(|_| ClosureRefusal::InvalidConfig("invalid complex".into()))?;
    if line.is_empty() {
        return Err(ClosureRefusal::EmptyLine);
    }
    if line.iter().any(|region| !complex.regions.contains_key(region)) {
        let region = line
            .iter()
            .find(|region| !complex.regions.contains_key(region))
            .copied()
            .unwrap_or(RegionId(0));
        return Err(ClosureRefusal::UnknownRegion(region));
    }
    for (index, region) in line.iter().enumerate() {
        if line[..index].contains(region) {
            return Err(ClosureRefusal::DuplicateRegion(*region));
        }
    }
    let max_degree = complex.contact.max_degree();
    if max_degree > config.max_neighbors {
        return Err(ClosureRefusal::NonLocalContact {
            max_degree,
            limit: config.max_neighbors,
        });
    }
    for (index, pair) in line.windows(2).enumerate() {
        if complex.contact.get(pair[0], pair[1]).norm() <= 1.0e-15
            && complex.contact.get(pair[1], pair[0]).norm() <= 1.0e-15
        {
            return Err(ClosureRefusal::NotContactLine { index });
        }
    }
    let channels = complex.p_sets.channels;
    let mut channel_closures = Vec::with_capacity(channels);
    let mut order_errors = Vec::new();
    for channel in 0..channels {
        let mut samples = Vec::with_capacity(line.len());
        for region in line {
            samples.push(
                complex
                    .p_sets
                    .values(*region)
                    .ok_or(ClosureRefusal::UnknownRegion(*region))?[channel],
            );
        }
        match SeriesClosure::fit(&samples, config) {
            Ok(closure) => channel_closures.push(closure),
            Err(ClosureRefusal::OrderNotUniform {
                best_similarity,
                required,
                ..
            }) => {
                order_errors.push(ClosureRefusal::OrderNotUniform {
                    channel,
                    best_similarity,
                    required,
                });
            }
            Err(ClosureRefusal::UncertaintyExceeded {
                uncertainty,
                limit,
                ..
            }) => {
                order_errors.push(ClosureRefusal::UncertaintyExceeded {
                    channel,
                    uncertainty,
                    limit,
                });
            }
            Err(other) => return Err(other),
        }
    }
    if let Some(error) = order_errors.into_iter().next() {
        return Err(error);
    }
    let measures: Vec<Complex> = line
        .iter()
        .map(|region| Complex::new(complex.regions[region].measure, 0.0))
        .collect();
    let measure_closure = SeriesClosure::fit(&measures, config).map_err(|error| match error {
        ClosureRefusal::OrderNotUniform { best_similarity, required, .. } => {
            ClosureRefusal::OrderNotUniform {
                channel: 0,
                best_similarity,
                required,
            }
        }
        other => other,
    })?;
    let weight_closure = {
        let mut weights = Vec::new();
        for pair in line.windows(2) {
            let a = complex.contact.get(pair[0], pair[1]);
            let b = complex.contact.get(pair[1], pair[0]);
            weights.push((a + b) * 0.5);
        }
        if weights.is_empty() {
            None
        } else {
            Some(SeriesClosure::fit(&weights, config).map_err(|error| match error {
                ClosureRefusal::OrderNotUniform { best_similarity, required, .. } => {
                    ClosureRefusal::OrderNotUniform {
                        channel: usize::MAX,
                        best_similarity,
                        required,
                    }
                }
                ClosureRefusal::UncertaintyExceeded { uncertainty, limit, .. } => {
                    ClosureRefusal::UncertaintyExceeded {
                        channel: usize::MAX,
                        uncertainty,
                        limit,
                    }
                }
                other => other,
            })?)
        }
    };
    let mut out = complex.clone();
    let mut generated = Vec::with_capacity(steps);
    let mut tail = line[line.len() - 1];
    let last_chart = complex.regions[&tail].clone();
    let next_id = complex
        .regions
        .keys()
        .map(|region| region.0)
        .max()
        .unwrap_or(0)
        .checked_add(1)
        .ok_or(ClosureRefusal::NonFiniteValue)?;
    for step in 1..=steps {
        let h = step as f64;
        let region_id = RegionId(next_id + (step as u64 - 1));
        let mut values = Vec::with_capacity(channels);
        let mut orders = Vec::with_capacity(channels);
        let mut uncertainty = 0.0f64;
        for closure in &channel_closures {
            let value = closure.forecast_at(h)?;
            values.push(value);
            orders.push(closure.order);
            uncertainty = uncertainty.max(closure.uncertainty);
        }
        let measure_value = measure_closure.forecast_at(h)?;
        if !measure_value.re.is_finite() || measure_value.re <= 0.0 {
            return Err(ClosureRefusal::NonPositiveMeasure { region: region_id });
        }
        let measure = measure_value.re;
        let weight = match weight_closure.as_ref() {
            Some(closure) => closure.forecast_at(h)?,
            None => {
                let a = complex.contact.get(tail, tail);
                if a.norm() > 1.0e-15 { a } else { Complex::ONE }
            }
        };
        let weight = if weight.norm() <= 1.0e-15 { Complex::ONE } else { weight };
        let boundary = vec![BoundaryLink {
            neighbor: tail,
            orientation: -1,
            measure: weight.norm().max(1.0e-6),
        }];
        let chart = RegionChart {
            id: region_id,
            scale: last_chart.scale,
            rank: last_chart.rank,
            measure,
            boundary,
            provenance: Provenance::Inferred,
            uncertainty: uncertainty.clamp(0.0, 1.0),
        };
        out.regions.insert(region_id, chart);
        out.p_sets.set(region_id, values.clone()).map_err(|_| ClosureRefusal::NonFiniteValue)?;
        out.contact
            .set(tail, region_id, weight)
            .map_err(|_| ClosureRefusal::NonFiniteValue)?;
        out.contact
            .set(region_id, tail, weight)
            .map_err(|_| ClosureRefusal::NonFiniteValue)?;
        // The parent keeps its observed boundary links and gains a reciprocal
        // link to the inferred successor for a valid PreSpaceComplex.
        if let Some(parent) = out.regions.get_mut(&tail) {
            parent.boundary.push(BoundaryLink {
                neighbor: region_id,
                orientation: 1,
                measure: weight.norm().max(1.0e-6),
            });
        }
        generated.push(GeneratedRegion {
            region: region_id,
            parent: tail,
            p_set: values,
            channel_orders: orders,
            uncertainty,
            measure,
            provenance: Provenance::Inferred,
        });
        tail = region_id;
    }
    out.validate()
        .map_err(|_| ClosureRefusal::InvalidConfig("closure result invalid".into()))?;
    Ok(ClosureExtension {
        complex: out,
        generated,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::order::OrderHierarchy;

    fn line_complex(samples: &[[Complex; 2]]) -> PreSpaceComplex {
        let regions: Vec<RegionChart> = (0..samples.len())
            .map(|index| {
                let mut boundary = Vec::new();
                if index > 0 {
                    boundary.push(BoundaryLink {
                        neighbor: RegionId(index as u64 - 1),
                        orientation: -1,
                        measure: 1.0,
                    });
                }
                if index + 1 < samples.len() {
                    boundary.push(BoundaryLink {
                        neighbor: RegionId(index as u64 + 1),
                        orientation: 1,
                        measure: 1.0,
                    });
                }
                RegionChart {
                    id: RegionId(index as u64),
                    scale: 1,
                    rank: 1,
                    measure: 1.0 + index as f64,
                    boundary,
                    provenance: Provenance::Observed,
                    uncertainty: 0.0,
                }
            })
            .collect();
        let mut p_sets = PSet::new(2).unwrap();
        for (index, values) in samples.iter().enumerate() {
            p_sets.set(RegionId(index as u64), values.to_vec()).unwrap();
        }
        let mut contact = ContactMatrix::new();
        for index in 0..samples.len() - 1 {
            contact
                .set(RegionId(index as u64), RegionId(index as u64 + 1), Complex::ONE)
                .unwrap();
            contact
                .set(RegionId(index as u64 + 1), RegionId(index as u64), Complex::ONE)
                .unwrap();
        }
        let orders = vec![OrderHierarchy::from_samples(&[0.0, 1.0, 2.0], 2).unwrap()];
        PreSpaceComplex::new(regions, p_sets, contact, orders).unwrap()
    }

    #[test]
    fn series_closure_extends_linear_and_quadratic_forms_exactly() {
        let config = ClosureConfig::default();
        let linear: Vec<Complex> = (0..4)
            .map(|index| Complex::new(2.0 + 3.0 * index as f64, -1.0 + 0.5 * index as f64))
            .collect();
        let closure = SeriesClosure::fit(&linear, &config).unwrap();
        assert_eq!(closure.order, 1);
        assert!(closure.uncertainty < 1.0e-12);
        let predicted = closure.forecast_steps(3).unwrap();
        let expected = Complex::new(2.0 + 3.0 * 6.0, -1.0 + 0.5 * 6.0);
        assert!((predicted - expected).norm() < 1.0e-12);
        let fractional = closure.forecast_at(0.5).unwrap();
        assert!((fractional - Complex::new(2.0 + 3.0 * 3.5, -1.0 + 0.5 * 3.5)).norm() < 1.0e-12);

        let quadratic: Vec<Complex> = (0..5)
            .map(|index| Complex::new((index * index) as f64, (2 * index * index - index + 1) as f64))
            .collect();
        let closure = SeriesClosure::fit(&quadratic, &config).unwrap();
        assert_eq!(closure.order, 2);
        let predicted = closure.forecast_steps(2).unwrap();
        let expected = Complex::new(36.0, 2.0 * 36.0 - 6.0 + 1.0);
        assert!((predicted - expected).norm() < 1.0e-11);
    }

    #[test]
    fn series_closure_is_equivariant_under_channel_gauge_scaling() {
        let config = ClosureConfig::default();
        let samples: Vec<Complex> = (0..4)
            .map(|index| Complex::new(index as f64, 2.0 * index as f64 + 1.0))
            .collect();
        let base = SeriesClosure::fit(&samples, &config).unwrap();
        let factor = Complex::from_polar(4.7, 1.9);
        let scaled_samples: Vec<Complex> = samples.iter().map(|value| *value * factor).collect();
        let scaled = SeriesClosure::fit(&scaled_samples, &config).unwrap();
        assert_eq!(base.order, scaled.order);
        assert!((base.similarity - scaled.similarity).abs() < 1.0e-12);
        let base_forecast = base.forecast_steps(2).unwrap();
        let scaled_forecast = scaled.forecast_steps(2).unwrap();
        assert!((scaled_forecast - base_forecast * factor).norm() < 1.0e-11);
    }

    #[test]
    fn contact_line_extension_preserves_order_and_provenance() {
        let samples: Vec<[Complex; 2]> = (0..4)
            .map(|index| {
                [
                    Complex::new(1.0 + index as f64, 0.25 * index as f64),
                    Complex::new(0.5 + 2.0 * index as f64, -index as f64),
                ]
            })
            .collect();
        let complex = line_complex(&samples);
        let line: Vec<RegionId> = (0..4).map(|index| RegionId(index)).collect();
        let config = ClosureConfig::default();
        let extension = extend_contact_line(&complex, &line, 3, &config).unwrap();
        assert_eq!(extension.generated.len(), 3);
        assert_eq!(extension.complex.regions.len(), 7);
        for (offset, generated) in extension.generated.iter().enumerate() {
            let step = offset as f64 + 1.0;
            assert_eq!(generated.region, RegionId(4 + offset as u64));
            assert_eq!(generated.provenance, Provenance::Inferred);
            assert!((generated.p_set[0] - Complex::new(1.0 + (3.0 + step), 0.25 * (3.0 + step))).norm() < 1.0e-9);
            assert!((generated.p_set[1] - Complex::new(0.5 + 2.0 * (3.0 + step), -(3.0 + step))).norm() < 1.0e-9);
            assert!((generated.measure - (1.0 + 3.0 + step)).abs() < 1.0e-9);
            assert_eq!(generated.region, RegionId(4 + offset as u64));
            assert_eq!(extension.complex.regions[&generated.region].provenance, Provenance::Inferred);
        }
        for index in 0..4 {
            assert_eq!(
                extension.complex.regions[&RegionId(index)].provenance,
                Provenance::Observed
            );
        }
        // Dual field transform equivariance on the observed p-sets.
        let alpha = crate::complex::ComplexMatrix::from_rows(&[
            vec![Complex::new(2.0, 0.5), Complex::new(0.1, -0.2)],
            vec![Complex::new(-0.3, 0.4), Complex::new(1.5, 0.0)],
        ])
        .unwrap();
        let mut region = vec![vec![Complex::ZERO; 4]; 4];
        for index in 0..4 {
            region[index][index] = Complex::ONE;
        }
        let region = crate::complex::ComplexMatrix::from_rows(&region).unwrap();
        let transform = crate::prespace::DualTransform::new(alpha, region).unwrap();
        let transformed = transform.apply_to_pset(&complex.p_sets, &complex.region_ids()).unwrap();
        let mut transformed_complex = complex.clone();
        transformed_complex.p_sets = transformed;
        let transformed_extension =
            extend_contact_line(&transformed_complex, &line, 3, &config).unwrap();
        for (base, transformed) in extension.generated.iter().zip(&transformed_extension.generated) {
            let column = crate::complex::ComplexMatrix::from_rows(&[
                vec![base.p_set[0]],
                vec![base.p_set[1]],
            ])
            .unwrap();
            let expected = transform.alpha.matmul(&column).unwrap();
            for channel in 0..2 {
                assert!((transformed.p_set[channel] - expected.get(channel, 0)).norm() < 1.0e-9);
            }
        }
    }

    #[test]
    fn nonlocal_contact_and_nonuniform_order_refuse_instead_of_inventing() {
        let samples: Vec<[Complex; 2]> = (0..4)
            .map(|index| [Complex::new(index as f64, 0.0), Complex::new(1.0, 0.0)])
            .collect();
        let complex = line_complex(&samples);
        // Add a cross-link to the line: region 2 reaches degree 3, exceeding
        // the local horizon degree 2.
        let mut horizon = complex.clone();
        horizon.contact.set(RegionId(0), RegionId(2), Complex::ONE).unwrap();
        horizon.contact.set(RegionId(2), RegionId(0), Complex::ONE).unwrap();
        let line = vec![RegionId(0), RegionId(1), RegionId(2), RegionId(3)];
        let config = ClosureConfig {
            max_neighbors: 2,
            ..ClosureConfig::default()
        };
        assert!(matches!(
            extend_contact_line(&horizon, &line, 1, &config),
            Err(ClosureRefusal::NonLocalContact { .. })
        ));
        // A jagged order is refused rather than fitted by a chamber template.
        let jagged = line_complex(&[
            [Complex::new(0.0, 0.0), Complex::new(1.0, 0.0)],
            [Complex::new(1.0, 0.0), Complex::new(1.0, 0.0)],
            [Complex::new(5.0, 0.0), Complex::new(1.0, 0.0)],
            [Complex::new(6.0, 0.0), Complex::new(1.0, 0.0)],
        ]);
        assert!(matches!(
            extend_contact_line(
                &jagged,
                &[RegionId(0), RegionId(1), RegionId(2), RegionId(3)],
                1,
                &config
            ),
            Err(ClosureRefusal::OrderNotUniform { .. })
        ));
        // Shuffling the uniform samples breaks the order and cannot pass.
        let mut shuffled = samples.clone();
        shuffled.swap(0, 2);
        let shuffled = line_complex(&shuffled);
        assert!(extend_contact_line(&shuffled, &line, 1, &config).is_err());
    }

    #[test]
    fn persistence_control_differs_from_order_closure() {
        let config = ClosureConfig::default();
        let linear = vec![
            Complex::new(0.0, 0.0),
            Complex::new(2.0, 0.0),
            Complex::new(4.0, 0.0),
        ];
        let closure = SeriesClosure::fit(&linear, &config).unwrap();
        let predicted = closure.forecast_steps(1).unwrap();
        let persistence = *linear.last().unwrap();
        assert!((predicted - Complex::new(6.0, 0.0)).norm() < 1.0e-12);
        assert!((persistence - predicted).norm() > 1.9);
    }
}
