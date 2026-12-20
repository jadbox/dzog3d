//! Local pre-space field closure: order-conditioned continuation of contact
//! lines and 2D/3D local charts with explicit horizon refusal (§15.6, §15.10,
//! §15.11).
//!
//! The closure is deliberately *not* a room/chamber template. Given observed
//! p-set samples along a locally connected line or rectangular chart of
//! regions, it fits recursive finite differences (similar differences /
//! different similarities) or a repeated harmonic motif, predicts the next
//! p-set/measure/contact values and appearance field modes at integer or
//! continuous chart offsets, and creates `Inferred` regions only when the
//! order is uniform and the leave-one-out residual is bounded. A non-local
//! contact graph, missing chart sample, non-uniform order or over-uncertain
//! extrapolation is refused rather than filled with a kit.
//!
//! The predictor is linear in the p-set samples (for a fixed mode selection),
//! so a field dual transform acts equivariantly on the generated p-set; the
//! same closure law applies to geometry (region measure and boundary contact),
//! contact weights and appearance channels without a second authority.

use std::collections::{BTreeMap, BTreeSet};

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
    /// Maximum relative period residual for a repeated motif on an axis.
    pub period_tolerance: f64,
    /// Required relative one-step validation gain over persistence on the fit
    /// span before an order or periodic forecast may be claimed.
    pub persistence_margin: f64,
    /// Local contact degree bound; above it the complex is at a horizon.
    pub max_neighbors: usize,
}

impl Default for ClosureConfig {
    fn default() -> Self {
        Self {
            max_order: 3,
            min_similarity: 0.95,
            max_uncertainty: 0.10,
            period_tolerance: 0.02,
            persistence_margin: 0.05,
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
        if !self.period_tolerance.is_finite() || !(0.0..=1.0).contains(&self.period_tolerance) {
            return Err(ClosureRefusal::InvalidConfig(
                "closure period_tolerance must be in [0, 1]".into(),
            ));
        }
        if !self.persistence_margin.is_finite() || !(0.0..=1.0).contains(&self.persistence_margin)
        {
            return Err(ClosureRefusal::InvalidConfig(
                "closure persistence_margin must be in [0, 1]".into(),
            ));
        }
        if self.max_neighbors == 0 {
            return Err(ClosureRefusal::InvalidConfig(
                "closure max_neighbors must be positive".into(),
            ));
        }
        Ok(())
    }

    /// A closure forecast is admissible only when its rolling one-step fit
    /// error improves on the persistence control by `persistence_margin`.
    pub fn persistence_improves(&self, candidate: f64, persistence: f64) -> bool {
        if !candidate.is_finite() || !persistence.is_finite() {
            return false;
        }
        let scale = candidate.max(persistence);
        if scale <= 1.0e-12 {
            return true;
        }
        candidate <= persistence * (1.0 - self.persistence_margin) + 1.0e-12 * scale
    }

    /// Local contact degree bound for a rank-`d` rectangular chart: `2d`.
    pub fn for_rank(rank: u8) -> Result<Self, ClosureRefusal> {
        if !(1..=3).contains(&rank) {
            return Err(ClosureRefusal::InvalidChart(format!(
                "chart rank {rank} must be in 1..=3"
            )));
        }
        Ok(Self {
            max_neighbors: 2 * rank as usize,
            ..Self::default()
        })
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ClosureRefusal {
    InvalidConfig(String),
    InvalidChart(String),
    InvalidAxis {
        axis: usize,
        rank: u8,
    },
    EmptySeries,
    EmptyLine,
    UnknownRegion(RegionId),
    DuplicateRegion(RegionId),
    NotContactLine {
        index: usize,
    },
    NonLocalContact {
        max_degree: usize,
        limit: usize,
    },
    OrderNotUniform {
        channel: usize,
        best_similarity: f64,
        required: f64,
    },
    UncertaintyExceeded {
        channel: usize,
        uncertainty: f64,
        limit: f64,
    },
    PersistenceControlWins {
        channel: usize,
        candidate: f64,
        persistence: f64,
        margin: f64,
    },
    NonPositiveMeasure {
        region: RegionId,
    },
    DuplicateChartCoordinate {
        coordinate: [i32; 3],
    },
    MissingChartSample {
        coordinate: [i32; 3],
    },
    NotObservedRegion(RegionId),
    NonLocalChartContact {
        from: [i32; 3],
        to: [i32; 3],
    },
    MissingChartContact {
        from: [i32; 3],
        to: [i32; 3],
    },
    UnknownChartLine {
        coordinate: [i32; 3],
    },
    DegenerateContact {
        coordinate: [i32; 3],
    },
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
                levels.push(previous.windows(2).map(|pair| pair[1] - pair[0]).collect());
            }
        }
        levels
    }

    fn forecast_with_order(
        samples: &[Complex],
        order: usize,
        h: f64,
    ) -> Result<Complex, ClosureRefusal> {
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
            let last = *levels[k].last().ok_or(ClosureRefusal::EmptySeries)?;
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
        let mean = samples
            .iter()
            .fold(Complex::ZERO, |acc, value| acc + *value)
            / samples.len() as f64;
        let amplitude = samples
            .iter()
            .map(|value| (*value - mean).norm())
            .fold(0.0f64, f64::max)
            .max(1.0e-15);
        let uncertainty = (prediction - actual).norm() / amplitude;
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
        let validation_start = order + 1;
        let mut candidate_error = 0.0f64;
        let mut persistence_error = 0.0f64;
        let mut validation_count = 0usize;
        for index in validation_start..samples.len() {
            let history = &samples[..index];
            let candidate = Self::forecast_with_order(history, order, 1.0)?;
            candidate_error += (candidate - samples[index]).norm();
            persistence_error += (history[history.len() - 1] - samples[index]).norm();
            validation_count += 1;
        }
        if validation_count == 0 {
            return Err(ClosureRefusal::OrderNotUniform {
                channel: 0,
                best_similarity,
                required: config.min_similarity,
            });
        }
        let candidate_error = candidate_error / validation_count as f64;
        let persistence_error = persistence_error / validation_count as f64;
        if !config.persistence_improves(candidate_error, persistence_error) {
            return Err(ClosureRefusal::PersistenceControlWins {
                channel: 0,
                candidate: candidate_error,
                persistence: persistence_error,
                margin: config.persistence_margin,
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

/// Mode selected by one axis closure.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AxisModeKind {
    Order,
    Periodic,
}

/// Closure of a style/order sequence along one local chart axis: either a
/// detected periodic harmonic motif (super-implicate normal modes on the
/// observed repeat period) or the recursive finite-difference order law.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum AxisClosure {
    Order(SeriesClosure),
    Periodic {
        period: usize,
        /// DFT coefficients of the last observed period in local coordinates.
        coefficients: Vec<Complex>,
        uncertainty: f64,
        similarity: f64,
    },
}

impl AxisClosure {
    fn coefficients(base: &[Complex]) -> Vec<Complex> {
        let period = base.len();
        let tau = std::f64::consts::TAU;
        let mut coefficients = Vec::with_capacity(period);
        for mode in 0..period {
            let mut sum = Complex::ZERO;
            for (index, value) in base.iter().enumerate() {
                let angle = -tau * (mode * index) as f64 / period as f64;
                sum += *value * Complex::from_polar(1.0, angle);
            }
            coefficients.push(sum / period as f64);
        }
        coefficients
    }

    fn forecast_coefficients(
        coefficients: &[Complex],
        period: usize,
        h: f64,
    ) -> Result<Complex, ClosureRefusal> {
        let tau = std::f64::consts::TAU;
        let position = (period as f64 - 1.0) + h;
        let mut sum = Complex::ZERO;
        for (mode, coefficient) in coefficients.iter().enumerate() {
            let angle = tau * (mode as f64) * position / period as f64;
            sum += *coefficient * Complex::from_polar(1.0, angle);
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
        let n = samples.len();
        let mean = samples
            .iter()
            .fold(Complex::ZERO, |acc, value| acc + *value)
            / n as f64;
        let amplitude = samples
            .iter()
            .map(|value| (*value - mean).norm())
            .fold(0.0f64, f64::max);
        let absolute_scale = samples
            .iter()
            .fold(0.0f64, |acc, value| acc.max(value.norm()))
            .max(1.0e-15);
        let varying = amplitude > 1.0e-12 * absolute_scale;
        let period_scale = amplitude.max(1.0e-15);
        let mut periodic_error = None;
        // A repeat needs at least two complete observations of the period
        // (`2 * period <= n`); shorter evidence is not a periodic order.
        if config.period_tolerance > 0.0 && n >= 4 && varying {
            for period in 2..=(n / 2) {
                let mut squared = 0.0f64;
                let mut count = 0usize;
                for index in period..n {
                    let delta = samples[index] - samples[index - period];
                    squared += delta.norm_sq();
                    count += 1;
                }
                let residual = (squared / count.max(1) as f64).sqrt() / period_scale;
                if residual > config.period_tolerance {
                    continue;
                }
                // Leave-one-out forecast bound at the last observed sample:
                // the prefix's final period predicts the held-out last sample.
                let holdout = (samples[n - 1] - samples[n - 1 - period]).norm() / period_scale;
                let uncertainty = residual.max(holdout);
                if uncertainty > config.max_uncertainty {
                    periodic_error = Some(ClosureRefusal::UncertaintyExceeded {
                        channel: 0,
                        uncertainty,
                        limit: config.max_uncertainty,
                    });
                    continue;
                }
                let mut candidate_error = 0.0f64;
                let mut persistence_error = 0.0f64;
                let mut validation_count = 0usize;
                for index in period..n {
                    let base = &samples[index - period..index];
                    let prediction = Self::forecast_coefficients(
                        &Self::coefficients(base),
                        period,
                        1.0,
                    )?;
                    let actual = samples[index];
                    candidate_error += (prediction - actual).norm();
                    persistence_error += (samples[index - 1] - actual).norm();
                    validation_count += 1;
                }
                let candidate_error = candidate_error / validation_count.max(1) as f64;
                let persistence_error = persistence_error / validation_count.max(1) as f64;
                if !config.persistence_improves(candidate_error, persistence_error) {
                    periodic_error = Some(ClosureRefusal::PersistenceControlWins {
                        channel: 0,
                        candidate: candidate_error,
                        persistence: persistence_error,
                        margin: config.persistence_margin,
                    });
                    continue;
                }
                let coefficients = Self::coefficients(&samples[n - period..]);
                return Ok(Self::Periodic {
                    period,
                    coefficients,
                    uncertainty,
                    similarity: (1.0 / (1.0 + uncertainty)).clamp(0.0, 1.0),
                });
            }
        }
        match SeriesClosure::fit(samples, config) {
            Ok(closure) => Ok(Self::Order(closure)),
            Err(error) => {
                if let Some(periodic) = periodic_error {
                    return Err(periodic);
                }
                Err(error)
            }
        }
    }

    pub fn forecast_at(&self, h: f64) -> Result<Complex, ClosureRefusal> {
        if !h.is_finite() || h < 0.0 {
            return Err(ClosureRefusal::NonFiniteValue);
        }
        match self {
            Self::Order(closure) => closure.forecast_at(h),
            Self::Periodic {
                period,
                coefficients,
                ..
            } => Self::forecast_coefficients(coefficients, *period, h),
        }
    }

    pub fn forecast_steps(&self, steps: usize) -> Result<Complex, ClosureRefusal> {
        self.forecast_at(steps as f64)
    }

    /// Selected polynomial order or detected motif period.
    pub fn order(&self) -> usize {
        match self {
            Self::Order(closure) => closure.order,
            Self::Periodic { period, .. } => *period,
        }
    }

    pub fn uncertainty(&self) -> f64 {
        match self {
            Self::Order(closure) => closure.uncertainty,
            Self::Periodic { uncertainty, .. } => *uncertainty,
        }
    }

    pub fn similarity(&self) -> f64 {
        match self {
            Self::Order(closure) => closure.similarity,
            Self::Periodic { similarity, .. } => *similarity,
        }
    }

    pub fn mode(&self) -> AxisModeKind {
        match self {
            Self::Order(_) => AxisModeKind::Order,
            Self::Periodic { .. } => AxisModeKind::Periodic,
        }
    }

    pub fn kind(&self) -> &'static str {
        match self.mode() {
            AxisModeKind::Order => "order",
            AxisModeKind::Periodic => "periodic",
        }
    }
}

/// One observed region's derived integer coordinate in a local chart patch.
/// Coordinates are an explicate projection of the contact order, never
/// primitive Cartesian data.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChartRegionPosition {
    pub region: RegionId,
    pub coordinate: [i32; 3],
}

/// One locally connected observed line along a chart axis (transverse
/// coordinates carry zero on the sweep axis).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChartLine {
    pub transverse: [i32; 3],
    pub regions: Vec<RegionId>,
}

/// A fit-only rectangular observed chart patch: every region is `Observed`,
/// every grid adjacency has a contact, and no non-local contact exists.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ObservedChartPatch {
    pub rank: u8,
    pub complex: PreSpaceComplex,
    pub positions: Vec<ChartRegionPosition>,
}

fn with_sweep(mut coordinate: [i32; 3], sweep_axis: usize, value: i32) -> [i32; 3] {
    coordinate[sweep_axis] = value;
    coordinate
}

fn boundary_orientation(from: [i32; 3], to: [i32; 3]) -> i8 {
    for axis in 0..3 {
        if from[axis] != to[axis] {
            return if to[axis] > from[axis] { 1 } else { -1 };
        }
    }
    1
}

fn grid_coordinates(rank: u8, shape: [usize; 3]) -> Vec<[i32; 3]> {
    fn visit(
        rank: usize,
        shape: [usize; 3],
        axis: usize,
        current: [i32; 3],
        out: &mut Vec<[i32; 3]>,
    ) {
        if axis == rank {
            out.push(current);
            return;
        }
        for value in 0..shape[axis] {
            let mut next = current;
            next[axis] = value as i32;
            visit(rank, shape, axis + 1, next, out);
        }
    }
    let mut out = Vec::new();
    visit(rank as usize, shape, 0, [0; 3], &mut out);
    out
}

impl ObservedChartPatch {
    pub fn new(
        rank: u8,
        complex: PreSpaceComplex,
        mut positions: Vec<ChartRegionPosition>,
    ) -> Result<Self, ClosureRefusal> {
        positions.sort_by_key(|position| position.coordinate);
        let patch = Self {
            rank,
            complex,
            positions,
        };
        patch.validate()?;
        Ok(patch)
    }

    pub fn validate(&self) -> Result<(), ClosureRefusal> {
        if !(1..=3).contains(&self.rank) {
            return Err(ClosureRefusal::InvalidChart(format!(
                "chart rank {} must be in 1..=3",
                self.rank
            )));
        }
        self.complex
            .validate()
            .map_err(|_| ClosureRefusal::InvalidChart("invalid pre-space complex".into()))?;
        if self.positions.len() != self.complex.regions.len() {
            return Err(ClosureRefusal::InvalidChart(
                "chart positions must cover every region exactly once".into(),
            ));
        }
        let rank = self.rank as usize;
        let mut seen_regions = BTreeSet::new();
        let mut seen_coordinates = BTreeSet::new();
        for position in &self.positions {
            if !seen_coordinates.insert(position.coordinate) {
                return Err(ClosureRefusal::DuplicateChartCoordinate {
                    coordinate: position.coordinate,
                });
            }
            if !seen_regions.insert(position.region) {
                return Err(ClosureRefusal::DuplicateRegion(position.region));
            }
            let Some(chart) = self.complex.regions.get(&position.region) else {
                return Err(ClosureRefusal::UnknownRegion(position.region));
            };
            if chart.provenance != Provenance::Observed {
                return Err(ClosureRefusal::NotObservedRegion(position.region));
            }
            for axis in 0..3 {
                if axis < rank {
                    if position.coordinate[axis] < 0 {
                        return Err(ClosureRefusal::InvalidChart(
                            "chart coordinates must be non-negative".into(),
                        ));
                    }
                } else if position.coordinate[axis] != 0 {
                    return Err(ClosureRefusal::InvalidChart(
                        "inactive chart axes must be zero".into(),
                    ));
                }
            }
        }
        if seen_regions.len() != self.complex.regions.len() {
            return Err(ClosureRefusal::InvalidChart(
                "chart positions do not cover all regions".into(),
            ));
        }
        let shape = self.shape();
        let coordinate_map = self.coordinate_map();
        let mut expected = 1usize;
        for axis in 0..rank {
            expected = expected
                .checked_mul(shape[axis])
                .ok_or_else(|| ClosureRefusal::InvalidChart("chart shape overflows".into()))?;
        }
        if expected != self.positions.len() {
            for coordinate in grid_coordinates(self.rank, shape) {
                if !coordinate_map.contains_key(&coordinate) {
                    return Err(ClosureRefusal::MissingChartSample { coordinate });
                }
            }
            return Err(ClosureRefusal::InvalidChart(
                "chart patch is not a contiguous rectangle".into(),
            ));
        }
        for coordinate in grid_coordinates(self.rank, shape) {
            if !coordinate_map.contains_key(&coordinate) {
                return Err(ClosureRefusal::MissingChartSample { coordinate });
            }
        }
        for entry in self.complex.contact.entries() {
            let from = *coordinate_map
                .iter()
                .find(|(_, region)| **region == entry.from)
                .map(|(coordinate, _)| coordinate)
                .ok_or(ClosureRefusal::UnknownRegion(entry.from))?;
            let to = *coordinate_map
                .iter()
                .find(|(_, region)| **region == entry.to)
                .map(|(coordinate, _)| coordinate)
                .ok_or(ClosureRefusal::UnknownRegion(entry.to))?;
            let distance: i32 = (0..rank).map(|axis| (from[axis] - to[axis]).abs()).sum();
            if entry.from == entry.to || distance != 1 {
                return Err(ClosureRefusal::NonLocalChartContact { from, to });
            }
        }
        for coordinate in grid_coordinates(self.rank, shape) {
            let a = coordinate_map[&coordinate];
            for axis in 0..rank {
                if coordinate[axis] + 1 >= shape[axis] as i32 {
                    continue;
                }
                let mut neighbor_coordinate = coordinate;
                neighbor_coordinate[axis] += 1;
                let b = coordinate_map[&neighbor_coordinate];
                if self.complex.contact.get(a, b).norm() <= 1.0e-15
                    && self.complex.contact.get(b, a).norm() <= 1.0e-15
                {
                    return Err(ClosureRefusal::MissingChartContact {
                        from: coordinate,
                        to: neighbor_coordinate,
                    });
                }
            }
        }
        Ok(())
    }

    pub fn shape(&self) -> [usize; 3] {
        let mut shape = [1usize; 3];
        for position in &self.positions {
            for axis in 0..self.rank as usize {
                shape[axis] = shape[axis].max(position.coordinate[axis] as usize + 1);
            }
        }
        shape
    }

    fn coordinate_map(&self) -> BTreeMap<[i32; 3], RegionId> {
        self.positions
            .iter()
            .map(|position| (position.coordinate, position.region))
            .collect()
    }

    pub fn lines(&self, sweep_axis: usize) -> Result<Vec<ChartLine>, ClosureRefusal> {
        if sweep_axis >= self.rank as usize {
            return Err(ClosureRefusal::InvalidAxis {
                axis: sweep_axis,
                rank: self.rank,
            });
        }
        self.validate()?;
        let shape = self.shape();
        let coordinate_map = self.coordinate_map();
        let mut transverse = BTreeSet::new();
        for coordinate in coordinate_map.keys() {
            let mut key = *coordinate;
            key[sweep_axis] = 0;
            transverse.insert(key);
        }
        let mut lines = Vec::with_capacity(transverse.len());
        for transverse in transverse {
            let mut regions = Vec::with_capacity(shape[sweep_axis]);
            for step in 0..shape[sweep_axis] {
                let coordinate = with_sweep(transverse, sweep_axis, step as i32);
                let region = *coordinate_map
                    .get(&coordinate)
                    .ok_or(ClosureRefusal::MissingChartSample { coordinate })?;
                regions.push(region);
            }
            lines.push(ChartLine {
                transverse,
                regions,
            });
        }
        Ok(lines)
    }
}

/// One transverse line's generative appearance/mode field along the sweep
/// axis. Every channel closes by the same `AxisClosure` law (periodic harmonic
/// motif or recursive order), fitted only from observed p-sets.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChartFieldLine {
    pub transverse: [i32; 3],
    pub closures: Vec<AxisClosure>,
}

/// Local 2D/3D appearance field closure. The field is fitted on observed patch
/// p-set channels and predicts continuous or integer chart offsets beyond the
/// fit span without sampling observed pages.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChartFieldClosure {
    pub rank: u8,
    pub sweep_axis: u8,
    pub channels: usize,
    pub lines: Vec<ChartFieldLine>,
}

impl ChartFieldClosure {
    pub fn fit(
        patch: &ObservedChartPatch,
        sweep_axis: usize,
        config: &ClosureConfig,
    ) -> Result<Self, ClosureRefusal> {
        config.validate()?;
        patch.validate()?;
        if sweep_axis >= patch.rank as usize {
            return Err(ClosureRefusal::InvalidAxis {
                axis: sweep_axis,
                rank: patch.rank,
            });
        }
        let channels = patch.complex.p_sets.channels;
        let mut lines = Vec::new();
        for line in patch.lines(sweep_axis)? {
            let mut closures = Vec::with_capacity(channels);
            for channel in 0..channels {
                let mut samples = Vec::with_capacity(line.regions.len());
                for region in &line.regions {
                    let values = patch
                        .complex
                        .p_sets
                        .values(*region)
                        .ok_or(ClosureRefusal::UnknownRegion(*region))?;
                    samples.push(values[channel]);
                }
                closures.push(
                    AxisClosure::fit(&samples, config)
                        .map_err(|error| with_channel(error, channel))?,
                );
            }
            lines.push(ChartFieldLine {
                transverse: line.transverse,
                closures,
            });
        }
        Ok(Self {
            rank: patch.rank,
            sweep_axis: sweep_axis as u8,
            channels,
            lines,
        })
    }

    pub fn line(&self, transverse: [i32; 3]) -> Option<&ChartFieldLine> {
        self.lines.iter().find(|line| line.transverse == transverse)
    }

    pub fn predict(&self, transverse: [i32; 3], h: f64) -> Result<Vec<Complex>, ClosureRefusal> {
        let line = self
            .line(transverse)
            .ok_or(ClosureRefusal::UnknownChartLine {
                coordinate: transverse,
            })?;
        let mut values = Vec::with_capacity(line.closures.len());
        for closure in &line.closures {
            values.push(closure.forecast_at(h)?);
        }
        Ok(values)
    }

    /// Number of channel closures on the periodic harmonic and recursive-order
    /// branches.
    pub fn mode_counts(&self) -> (usize, usize) {
        let mut periodic = 0usize;
        let mut order = 0usize;
        for line in &self.lines {
            for closure in &line.closures {
                match closure.mode() {
                    AxisModeKind::Periodic => periodic += 1,
                    AxisModeKind::Order => order += 1,
                }
            }
        }
        (periodic, order)
    }
}

/// One generated region in a 2D/3D local chart extension.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GeneratedChartRegion {
    pub region: RegionId,
    pub coordinate: [i32; 3],
    pub predecessor: RegionId,
    pub p_set: Vec<Complex>,
    pub channel_modes: Vec<AxisModeKind>,
    pub channel_orders: Vec<usize>,
    pub measure: f64,
    pub uncertainty: f64,
    pub provenance: Provenance,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChartClosureExtension {
    pub complex: PreSpaceComplex,
    pub field: ChartFieldClosure,
    pub generated: Vec<GeneratedChartRegion>,
}

fn with_channel(error: ClosureRefusal, channel: usize) -> ClosureRefusal {
    match error {
        ClosureRefusal::OrderNotUniform {
            best_similarity,
            required,
            ..
        } => ClosureRefusal::OrderNotUniform {
            channel,
            best_similarity,
            required,
        },
        ClosureRefusal::UncertaintyExceeded {
            uncertainty, limit, ..
        } => ClosureRefusal::UncertaintyExceeded {
            channel,
            uncertainty,
            limit,
        },
        ClosureRefusal::PersistenceControlWins {
            candidate,
            persistence,
            margin,
            ..
        } => ClosureRefusal::PersistenceControlWins {
            channel,
            candidate,
            persistence,
            margin,
        },
        other => other,
    }
}

struct TransverseEdgeClosure {
    low: [i32; 3],
    high: [i32; 3],
    closure: AxisClosure,
}

/// Extrude a locally connected observed 2D/3D chart patch by `steps` inferred
/// slices along `sweep_axis`. Every slice is closed by the same order/motif
/// law: p-sets and appearance modes, region measure, sweep and transverse
/// contact weights. Observed regions keep `Observed` provenance; all new
/// regions are `Inferred`. Non-local charts, missing samples, non-uniform
/// order, excess uncertainty, degenerate contacts and non-positive measure
/// refuse rather than substituting a template.
pub fn extend_observed_chart(
    patch: &ObservedChartPatch,
    sweep_axis: usize,
    steps: usize,
    config: &ClosureConfig,
) -> Result<ChartClosureExtension, ClosureRefusal> {
    config.validate()?;
    patch.validate()?;
    let rank = patch.rank as usize;
    if sweep_axis >= rank {
        return Err(ClosureRefusal::InvalidAxis {
            axis: sweep_axis,
            rank: patch.rank,
        });
    }
    let max_degree = patch.complex.contact.max_degree();
    if max_degree > config.max_neighbors {
        return Err(ClosureRefusal::NonLocalContact {
            max_degree,
            limit: config.max_neighbors,
        });
    }
    let field = ChartFieldClosure::fit(patch, sweep_axis, config)?;
    let lines = patch.lines(sweep_axis)?;
    let shape = patch.shape();
    let sweep_dim = shape[sweep_axis];
    let patch_map = patch.coordinate_map();
    let mut measure_closures = Vec::with_capacity(lines.len());
    let mut sweep_edges = Vec::with_capacity(lines.len());
    for line in &lines {
        let measures: Vec<Complex> = line
            .regions
            .iter()
            .map(|region| Complex::new(patch.complex.regions[region].measure, 0.0))
            .collect();
        measure_closures.push(
            AxisClosure::fit(&measures, config).map_err(|error| with_channel(error, usize::MAX))?,
        );
        let mut weights = Vec::new();
        for pair in line.regions.windows(2) {
            let a = patch.complex.contact.get(pair[0], pair[1]);
            let b = patch.complex.contact.get(pair[1], pair[0]);
            weights.push((a + b) * 0.5);
        }
        sweep_edges.push(
            AxisClosure::fit(&weights, config).map_err(|error| with_channel(error, usize::MAX))?,
        );
    }
    let mut transverse_edges = Vec::new();
    for axis in 0..rank {
        if axis == sweep_axis {
            continue;
        }
        for line in &lines {
            let low = line.transverse;
            if low[axis] + 1 >= shape[axis] as i32 {
                continue;
            }
            let mut high = low;
            high[axis] += 1;
            let mut weights = Vec::with_capacity(sweep_dim);
            for step in 0..sweep_dim {
                let coord_low = with_sweep(low, sweep_axis, step as i32);
                let coord_high = with_sweep(high, sweep_axis, step as i32);
                let a = patch_map[&coord_low];
                let b = patch_map[&coord_high];
                let forward = patch.complex.contact.get(a, b);
                let backward = patch.complex.contact.get(b, a);
                weights.push((forward + backward) * 0.5);
            }
            let closure = AxisClosure::fit(&weights, config)
                .map_err(|error| with_channel(error, usize::MAX))?;
            transverse_edges.push(TransverseEdgeClosure { low, high, closure });
        }
    }

    let mut out = patch.complex.clone();
    let mut next_id = patch
        .complex
        .regions
        .keys()
        .map(|region| region.0)
        .max()
        .unwrap_or(0)
        .checked_add(1)
        .ok_or(ClosureRefusal::NonFiniteValue)?;
    let mut tails: Vec<RegionId> = lines
        .iter()
        .map(|line| *line.regions.last().expect("validated line is non-empty"))
        .collect();
    let mut coordinate_regions = patch_map;
    let mut generated = Vec::with_capacity(steps.saturating_mul(lines.len()));
    for step in 1..=steps {
        let h = step as f64;
        let sweep_coordinate = (sweep_dim + step - 1) as i32;
        let mut slice_ids: BTreeMap<[i32; 3], RegionId> = BTreeMap::new();
        for line in &lines {
            let coordinate = with_sweep(line.transverse, sweep_axis, sweep_coordinate);
            let region = RegionId(next_id);
            next_id = next_id
                .checked_add(1)
                .ok_or(ClosureRefusal::NonFiniteValue)?;
            slice_ids.insert(coordinate, region);
        }
        let mut sweep_weights = Vec::with_capacity(lines.len());
        for (line_index, line) in lines.iter().enumerate() {
            let coordinate = with_sweep(line.transverse, sweep_axis, sweep_coordinate);
            let weight = sweep_edges[line_index].forecast_at(h)?;
            if !weight.is_finite() || weight.norm() <= 1.0e-12 {
                return Err(ClosureRefusal::DegenerateContact { coordinate });
            }
            sweep_weights.push(weight);
        }
        let mut transverse_weights: BTreeMap<([i32; 3], [i32; 3]), Complex> = BTreeMap::new();
        for edge in &transverse_edges {
            let low_coord = with_sweep(edge.low, sweep_axis, sweep_coordinate);
            let high_coord = with_sweep(edge.high, sweep_axis, sweep_coordinate);
            let weight = edge.closure.forecast_at(h)?;
            if !weight.is_finite() || weight.norm() <= 1.0e-12 {
                return Err(ClosureRefusal::DegenerateContact {
                    coordinate: high_coord,
                });
            }
            transverse_weights.insert((low_coord, high_coord), weight);
        }
        for (line_index, line) in lines.iter().enumerate() {
            let coordinate = with_sweep(line.transverse, sweep_axis, sweep_coordinate);
            let region_id = slice_ids[&coordinate];
            let predecessor = tails[line_index];
            let field_line =
                field
                    .line(line.transverse)
                    .ok_or(ClosureRefusal::UnknownChartLine {
                        coordinate: line.transverse,
                    })?;
            let mut values = Vec::with_capacity(field_line.closures.len());
            let mut channel_modes = Vec::with_capacity(field_line.closures.len());
            let mut channel_orders = Vec::with_capacity(field_line.closures.len());
            let mut uncertainty = 0.0f64;
            for closure in &field_line.closures {
                values.push(closure.forecast_at(h)?);
                channel_modes.push(closure.mode());
                channel_orders.push(closure.order());
                uncertainty = uncertainty.max(closure.uncertainty());
            }
            let measure_value = measure_closures[line_index].forecast_at(h)?;
            if !measure_value.is_finite() || measure_value.re <= 0.0 {
                return Err(ClosureRefusal::NonPositiveMeasure { region: region_id });
            }
            uncertainty = uncertainty
                .max(measure_closures[line_index].uncertainty())
                .max(sweep_edges[line_index].uncertainty());
            for edge in &transverse_edges {
                if edge.low == line.transverse || edge.high == line.transverse {
                    uncertainty = uncertainty.max(edge.closure.uncertainty());
                }
            }
            let mut boundary = Vec::new();
            for axis in 0..rank {
                for delta in [-1i32, 1i32] {
                    let mut neighbor_coordinate = coordinate;
                    neighbor_coordinate[axis] += delta;
                    if neighbor_coordinate[axis] < 0 {
                        continue;
                    }
                    let neighbor = slice_ids
                        .get(&neighbor_coordinate)
                        .copied()
                        .or_else(|| coordinate_regions.get(&neighbor_coordinate).copied());
                    let Some(neighbor) = neighbor else {
                        continue;
                    };
                    let weight = if axis == sweep_axis {
                        sweep_weights[line_index]
                    } else {
                        let (low, high) = if coordinate[axis] < neighbor_coordinate[axis] {
                            (coordinate, neighbor_coordinate)
                        } else {
                            (neighbor_coordinate, coordinate)
                        };
                        *transverse_weights.get(&(low, high)).ok_or(
                            ClosureRefusal::MissingChartContact {
                                from: low,
                                to: high,
                            },
                        )?
                    };
                    boundary.push(BoundaryLink {
                        neighbor,
                        orientation: boundary_orientation(coordinate, neighbor_coordinate),
                        measure: weight.norm().max(1.0e-6),
                    });
                }
            }
            let last_chart = &out.regions[&predecessor];
            let scale = last_chart.scale;
            let chart_rank = last_chart.rank;
            out.regions.insert(
                region_id,
                RegionChart {
                    id: region_id,
                    scale,
                    rank: chart_rank,
                    measure: measure_value.re,
                    boundary,
                    provenance: Provenance::Inferred,
                    uncertainty: uncertainty.clamp(0.0, 1.0),
                },
            );
            out.p_sets
                .set(region_id, values.clone())
                .map_err(|_| ClosureRefusal::NonFiniteValue)?;
            let weight = sweep_weights[line_index];
            out.contact
                .set(predecessor, region_id, weight)
                .map_err(|_| ClosureRefusal::NonFiniteValue)?;
            out.contact
                .set(region_id, predecessor, weight)
                .map_err(|_| ClosureRefusal::NonFiniteValue)?;
            if let Some(parent) = out.regions.get_mut(&predecessor) {
                if !parent
                    .boundary
                    .iter()
                    .any(|link| link.neighbor == region_id)
                {
                    parent.boundary.push(BoundaryLink {
                        neighbor: region_id,
                        orientation: 1,
                        measure: weight.norm().max(1.0e-6),
                    });
                }
            }
            generated.push(GeneratedChartRegion {
                region: region_id,
                coordinate,
                predecessor,
                p_set: values,
                channel_modes,
                channel_orders,
                measure: measure_value.re,
                uncertainty: uncertainty.clamp(0.0, 1.0),
                provenance: Provenance::Inferred,
            });
        }
        for ((low, high), weight) in &transverse_weights {
            let a = *slice_ids
                .get(low)
                .ok_or(ClosureRefusal::MissingChartSample { coordinate: *low })?;
            let b = *slice_ids
                .get(high)
                .ok_or(ClosureRefusal::MissingChartSample { coordinate: *high })?;
            out.contact
                .set(a, b, *weight)
                .map_err(|_| ClosureRefusal::NonFiniteValue)?;
            out.contact
                .set(b, a, *weight)
                .map_err(|_| ClosureRefusal::NonFiniteValue)?;
        }
        for (line_index, line) in lines.iter().enumerate() {
            let coordinate = with_sweep(line.transverse, sweep_axis, sweep_coordinate);
            let region_id = slice_ids[&coordinate];
            tails[line_index] = region_id;
            coordinate_regions.insert(coordinate, region_id);
        }
    }
    out.validate()
        .map_err(|_| ClosureRefusal::InvalidChart("chart closure result invalid".into()))?;
    Ok(ChartClosureExtension {
        complex: out,
        field,
        generated,
    })
}

/// Which control mutant a holdout chart evaluation compares against.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChartControlKind {
    /// Rank-1 series: reverse the fit sweep order before closure.
    ReversedOrder,
    /// Rank >= 2 chart: reverse the transverse lines before closure.
    TransverseShuffle,
}

/// Fit-only chart closure evaluated on an observed holdout slice. The fit
/// subpatch contains only observed cells before `fit_extent` along
/// `sweep_axis`; holdout cells are read only after prediction, for error and
/// control comparison. No holdout value enters `extend_observed_chart`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChartHoldoutEvaluation {
    pub sweep_axis: u8,
    pub fit_extent: usize,
    pub holdout_extent: usize,
    pub fit: ObservedChartPatch,
    pub extension: ChartClosureExtension,
    pub control_kind: ChartControlKind,
    pub prediction_error: f64,
    pub persistence_error: f64,
    pub control_error: f64,
    pub measure_error: f64,
    pub contact_error: f64,
    pub periodic_modes: usize,
    pub order_modes: usize,
}

impl ChartHoldoutEvaluation {
    pub fn improves_persistence(&self) -> bool {
        self.prediction_error + 1.0e-12 < self.persistence_error
    }

    pub fn improves_control(&self) -> bool {
        self.prediction_error + 1.0e-12 < self.control_error
    }

    pub fn candidate_passes(&self) -> bool {
        self.improves_persistence() && self.improves_control()
    }
}

/// Extract the fit-only observed subpatch before `fit_extent` along
/// `sweep_axis`. The holdout cells are dropped before any closure fit; the
/// returned patch contains only `Observed` regions from the fit span.
pub fn extract_observed_chart_fit(
    source: &ObservedChartPatch,
    sweep_axis: usize,
    fit_extent: usize,
) -> Result<ObservedChartPatch, ClosureRefusal> {
    chart_fit_subpatch(source, sweep_axis, fit_extent)
}

fn chart_fit_subpatch(
    source: &ObservedChartPatch,
    sweep_axis: usize,
    fit_extent: usize,
) -> Result<ObservedChartPatch, ClosureRefusal> {
    source.validate()?;
    let rank = source.rank as usize;
    if sweep_axis >= rank {
        return Err(ClosureRefusal::InvalidAxis {
            axis: sweep_axis,
            rank: source.rank,
        });
    }
    let shape = source.shape();
    if fit_extent == 0 || fit_extent >= shape[sweep_axis] {
        return Err(ClosureRefusal::InvalidChart(format!(
            "fit extent {fit_extent} must be in 1..{}",
            shape[sweep_axis]
        )));
    }
    let coordinate_map = source.coordinate_map();
    let kept_coordinates: BTreeSet<[i32; 3]> = coordinate_map
        .keys()
        .copied()
        .filter(|coordinate| coordinate[sweep_axis] < fit_extent as i32)
        .collect();
    let kept_regions: BTreeSet<RegionId> = kept_coordinates
        .iter()
        .map(|coordinate| coordinate_map[coordinate])
        .collect();
    let channels = source.complex.p_sets.channels;
    let mut p_sets = PSet::new(channels).map_err(|_| ClosureRefusal::NonFiniteValue)?;
    let mut regions = Vec::with_capacity(kept_coordinates.len());
    let mut positions = Vec::with_capacity(kept_coordinates.len());
    for coordinate in &kept_coordinates {
        let region = coordinate_map[coordinate];
        let mut chart = source.complex.regions[&region].clone();
        chart
            .boundary
            .retain(|link| kept_regions.contains(&link.neighbor));
        regions.push(chart);
        positions.push(ChartRegionPosition {
            region,
            coordinate: *coordinate,
        });
        let values = source
            .complex
            .p_sets
            .values(region)
            .ok_or(ClosureRefusal::UnknownRegion(region))?
            .to_vec();
        p_sets
            .set(region, values)
            .map_err(|_| ClosureRefusal::NonFiniteValue)?;
    }
    let entries: Vec<crate::prespace::ContactEntry> = source
        .complex
        .contact
        .entries()
        .iter()
        .filter(|entry| kept_regions.contains(&entry.from) && kept_regions.contains(&entry.to))
        .copied()
        .collect();
    let contact = ContactMatrix::from_entries(entries).map_err(|_| {
        ClosureRefusal::InvalidChart("fit chart contact subset is invalid".into())
    })?;
    let complex = PreSpaceComplex::new(regions, p_sets, contact, source.complex.orders.clone())
        .map_err(|_| ClosureRefusal::InvalidChart("fit chart subcomplex is invalid".into()))?;
    ObservedChartPatch::new(source.rank, complex, positions)
}

fn permuted_chart_p_sets(
    patch: &ObservedChartPatch,
    sweep_axis: usize,
) -> Result<ObservedChartPatch, ClosureRefusal> {
    patch.validate()?;
    let rank = patch.rank as usize;
    if sweep_axis >= rank {
        return Err(ClosureRefusal::InvalidAxis {
            axis: sweep_axis,
            rank: patch.rank,
        });
    }
    let shape = patch.shape();
    let coordinate_map = patch.coordinate_map();
    let channels = patch.complex.p_sets.channels;
    let mut transverse: Vec<[i32; 3]> = coordinate_map
        .keys()
        .map(|coordinate| {
            let mut key = *coordinate;
            key[sweep_axis] = 0;
            key
        })
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    transverse.sort();
    let mut p_sets = PSet::new(channels).map_err(|_| ClosureRefusal::NonFiniteValue)?;
    if rank == 1 || transverse.len() <= 1 {
        let extent = shape[sweep_axis] as i32;
        for (coordinate, region) in &coordinate_map {
            let mut source_coordinate = *coordinate;
            source_coordinate[sweep_axis] = extent - 1 - coordinate[sweep_axis];
            let source_region = *coordinate_map.get(&source_coordinate).ok_or(
                ClosureRefusal::MissingChartSample {
                    coordinate: source_coordinate,
                },
            )?;
            let values = patch
                .complex
                .p_sets
                .values(source_region)
                .ok_or(ClosureRefusal::UnknownRegion(source_region))?
                .to_vec();
            p_sets
                .set(*region, values)
                .map_err(|_| ClosureRefusal::NonFiniteValue)?;
        }
    } else {
        let reverse = transverse
            .iter()
            .enumerate()
            .map(|(index, key)| (*key, transverse[transverse.len() - 1 - index]))
            .collect::<BTreeMap<_, _>>();
        for coordinate in coordinate_map.keys() {
            let mut transverse_key = *coordinate;
            transverse_key[sweep_axis] = 0;
            let source_transverse = reverse[&transverse_key];
            let mut source_coordinate = source_transverse;
            source_coordinate[sweep_axis] = coordinate[sweep_axis];
            let region = coordinate_map[coordinate];
            let source_region = *coordinate_map.get(&source_coordinate).ok_or(
                ClosureRefusal::MissingChartSample {
                    coordinate: source_coordinate,
                },
            )?;
            let values = patch
                .complex
                .p_sets
                .values(source_region)
                .ok_or(ClosureRefusal::UnknownRegion(source_region))?
                .to_vec();
            p_sets
                .set(region, values)
                .map_err(|_| ClosureRefusal::NonFiniteValue)?;
        }
    }
    let mut complex = patch.complex.clone();
    complex.p_sets = p_sets;
    ObservedChartPatch::new(patch.rank, complex, patch.positions.clone())
}

fn chart_pset_error(prediction: &[Complex], observed: &[Complex]) -> f64 {
    if prediction.is_empty() || prediction.len() != observed.len() {
        return f64::INFINITY;
    }
    prediction
        .iter()
        .zip(observed)
        .map(|(a, b)| (*a - *b).norm())
        .sum::<f64>()
        / observed.len() as f64
}

/// Split a locally observed rectangular chart into fit and holdout spans along
/// `sweep_axis`, close the fit span, and score the inferred holdout slices
/// against the held-out observed cells plus persistence and shuffled-order
/// controls. Holdout cells are never passed to `extend_observed_chart`.
pub fn evaluate_observed_chart_holdout(
    observed: &ObservedChartPatch,
    sweep_axis: usize,
    fit_extent: usize,
    config: &ClosureConfig,
) -> Result<ChartHoldoutEvaluation, ClosureRefusal> {
    config.validate()?;
    observed.validate()?;
    let rank = observed.rank as usize;
    if sweep_axis >= rank {
        return Err(ClosureRefusal::InvalidAxis {
            axis: sweep_axis,
            rank: observed.rank,
        });
    }
    let shape = observed.shape();
    let full_extent = shape[sweep_axis];
    if fit_extent == 0 || fit_extent >= full_extent {
        return Err(ClosureRefusal::InvalidChart(format!(
            "fit extent {fit_extent} must be in 1..{full_extent}"
        )));
    }
    let holdout_extent = full_extent - fit_extent;
    let fit = extract_observed_chart_fit(observed, sweep_axis, fit_extent)?;
    let extension = extend_observed_chart(&fit, sweep_axis, holdout_extent, config)?;
    let control_kind = if rank == 1 || fit.lines(sweep_axis)?.len() <= 1 {
        ChartControlKind::ReversedOrder
    } else {
        ChartControlKind::TransverseShuffle
    };
    let control_fit = permuted_chart_p_sets(&fit, sweep_axis)?;
    let control_extension =
        extend_observed_chart(&control_fit, sweep_axis, holdout_extent, config)?;
    let original_map = observed.coordinate_map();
    let fit_map = fit.coordinate_map();
    let generated_by_coordinate: BTreeMap<[i32; 3], &GeneratedChartRegion> = extension
        .generated
        .iter()
        .map(|generated| (generated.coordinate, generated))
        .collect();
    let control_by_coordinate: BTreeMap<[i32; 3], &GeneratedChartRegion> = control_extension
        .generated
        .iter()
        .map(|generated| (generated.coordinate, generated))
        .collect();
    let mut prediction_sum = 0.0f64;
    let mut persistence_sum = 0.0f64;
    let mut control_sum = 0.0f64;
    let mut measure_sum = 0.0f64;
    for generated in &extension.generated {
        let coordinate = generated.coordinate;
        let truth_region = *original_map
            .get(&coordinate)
            .ok_or(ClosureRefusal::MissingChartSample { coordinate })?;
        let truth = observed
            .complex
            .p_sets
            .values(truth_region)
            .ok_or(ClosureRefusal::UnknownRegion(truth_region))?;
        prediction_sum += chart_pset_error(&generated.p_set, truth);
        let mut last_coordinate = coordinate;
        last_coordinate[sweep_axis] = fit_extent as i32 - 1;
        let last_region = *fit_map
            .get(&last_coordinate)
            .ok_or(ClosureRefusal::MissingChartSample {
                coordinate: last_coordinate,
            })?;
        let last = fit
            .complex
            .p_sets
            .values(last_region)
            .ok_or(ClosureRefusal::UnknownRegion(last_region))?;
        persistence_sum += chart_pset_error(last, truth);
        let control = control_by_coordinate
            .get(&coordinate)
            .ok_or(ClosureRefusal::MissingChartSample { coordinate })?;
        control_sum += chart_pset_error(&control.p_set, truth);
        measure_sum +=
            (generated.measure - observed.complex.regions[&truth_region].measure).abs();
    }
    let mut contact_sum = 0.0f64;
    let mut contact_count = 0usize;
    for generated in &extension.generated {
        let coordinate = generated.coordinate;
        let truth_region = original_map[&coordinate];
        for axis in 0..rank {
            for delta in [-1i32, 1i32] {
                let mut neighbor = coordinate;
                neighbor[axis] += delta;
                if neighbor[axis] < 0 || neighbor[axis] >= shape[axis] as i32 {
                    continue;
                }
                let truth_neighbor = original_map[&neighbor];
                let truth_weight = (observed.complex.contact.get(truth_region, truth_neighbor)
                    + observed.complex.contact.get(truth_neighbor, truth_region))
                    * 0.5;
                let neighbor_region = if neighbor[sweep_axis] < fit_extent as i32 {
                    *fit_map
                        .get(&neighbor)
                        .ok_or(ClosureRefusal::MissingChartSample {
                            coordinate: neighbor,
                        })?
                } else {
                    generated_by_coordinate
                        .get(&neighbor)
                        .ok_or(ClosureRefusal::MissingChartSample {
                            coordinate: neighbor,
                        })?
                        .region
                };
                let predicted_weight = (extension
                    .complex
                    .contact
                    .get(generated.region, neighbor_region)
                    + extension
                        .complex
                        .contact
                        .get(neighbor_region, generated.region))
                    * 0.5;
                contact_sum += (predicted_weight - truth_weight).norm();
                contact_count += 1;
            }
        }
    }
    let cells = extension.generated.len().max(1) as f64;
    let (periodic_modes, order_modes) = extension.field.mode_counts();
    Ok(ChartHoldoutEvaluation {
        sweep_axis: sweep_axis as u8,
        fit_extent,
        holdout_extent,
        fit,
        extension,
        control_kind,
        prediction_error: prediction_sum / cells,
        persistence_error: persistence_sum / cells,
        control_error: control_sum / cells,
        measure_error: measure_sum / cells,
        contact_error: if contact_count > 0 {
            contact_sum / contact_count as f64
        } else {
            0.0
        },
        periodic_modes,
        order_modes,
    })
}

/// Fit-only local chart record carried by a `HolomovementSeed`: observed fit
/// cells plus the generative field and inferred slices produced from them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ObservedSpanChart {
    pub patch: ObservedChartPatch,
    pub sweep_axis: u8,
    pub steps: usize,
    pub extension: ChartClosureExtension,
}

impl ObservedSpanChart {
    pub fn fit(
        patch: ObservedChartPatch,
        sweep_axis: usize,
        steps: usize,
        config: &ClosureConfig,
    ) -> Result<Self, ClosureRefusal> {
        let extension = extend_observed_chart(&patch, sweep_axis, steps, config)?;
        let chart = Self {
            patch,
            sweep_axis: sweep_axis as u8,
            steps,
            extension,
        };
        chart
            .validate()
            .map_err(|_| ClosureRefusal::InvalidChart("observed span chart is invalid".into()))?;
        Ok(chart)
    }

    pub fn validate(&self) -> Result<(), String> {
        self.patch.validate().map_err(|error| error.to_string())?;
        if self.sweep_axis as usize >= self.patch.rank as usize {
            return Err("observed span chart sweep axis exceeds patch rank".into());
        }
        self.extension.complex.validate()?;
        let channels = self.patch.complex.p_sets.channels;
        if self.extension.field.rank != self.patch.rank
            || self.extension.field.sweep_axis != self.sweep_axis
            || self.extension.field.channels != channels
        {
            return Err("observed span chart field does not match patch".into());
        }
        for line in &self.extension.field.lines {
            if line.closures.len() != channels {
                return Err("observed span chart field channel count mismatch".into());
            }
        }
        for position in &self.patch.positions {
            let base_chart = self
                .patch
                .complex
                .regions
                .get(&position.region)
                .ok_or("observed span chart patch region missing")?;
            let extended_chart = self
                .extension
                .complex
                .regions
                .get(&position.region)
                .ok_or("observed span chart extension lost a fit region")?;
            if extended_chart.provenance != Provenance::Observed
                || extended_chart.measure != base_chart.measure
                || extended_chart.scale != base_chart.scale
                || extended_chart.rank != base_chart.rank
            {
                return Err("observed span chart changed an observed fit region".into());
            }
            let base_values = self
                .patch
                .complex
                .p_sets
                .values(position.region)
                .ok_or("observed span chart patch p-set missing")?;
            let extended_values = self
                .extension
                .complex
                .p_sets
                .values(position.region)
                .ok_or("observed span chart extension p-set missing")?;
            if base_values != extended_values {
                return Err("observed span chart changed observed fit p-set".into());
            }
        }
        let lines = self
            .patch
            .lines(self.sweep_axis as usize)
            .map_err(|error| error.to_string())?;
        let expected = self.steps.saturating_mul(lines.len());
        if self.extension.generated.len() != expected {
            return Err("observed span chart generated slice count mismatch".into());
        }
        for generated in &self.extension.generated {
            if generated.provenance != Provenance::Inferred {
                return Err("observed span chart generated region is not inferred".into());
            }
            let chart = self
                .extension
                .complex
                .regions
                .get(&generated.region)
                .ok_or("observed span chart generated region missing")?;
            if chart.provenance != Provenance::Inferred {
                return Err("observed span chart generated complex provenance mismatch".into());
            }
            let values = self
                .extension
                .complex
                .p_sets
                .values(generated.region)
                .ok_or("observed span chart generated p-set missing")?;
            if values != generated.p_set.as_slice() {
                return Err("observed span chart generated p-set mismatch".into());
            }
        }
        Ok(())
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
    complex
        .validate()
        .map_err(|_| ClosureRefusal::InvalidConfig("invalid complex".into()))?;
    if line.is_empty() {
        return Err(ClosureRefusal::EmptyLine);
    }
    if line
        .iter()
        .any(|region| !complex.regions.contains_key(region))
    {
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
        match AxisClosure::fit(&samples, config) {
            Ok(closure) => channel_closures.push(closure),
            Err(error @ ClosureRefusal::OrderNotUniform { .. })
            | Err(error @ ClosureRefusal::UncertaintyExceeded { .. }) => {
                order_errors.push(with_channel(error, channel));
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
    let measure_closure =
        AxisClosure::fit(&measures, config).map_err(|error| with_channel(error, 0))?;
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
            Some(
                AxisClosure::fit(&weights, config)
                    .map_err(|error| with_channel(error, usize::MAX))?,
            )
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
            orders.push(closure.order());
            uncertainty = uncertainty.max(closure.uncertainty());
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
        let weight = if weight.norm() <= 1.0e-15 {
            Complex::ONE
        } else {
            weight
        };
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
        out.p_sets
            .set(region_id, values.clone())
            .map_err(|_| ClosureRefusal::NonFiniteValue)?;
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
                .set(
                    RegionId(index as u64),
                    RegionId(index as u64 + 1),
                    Complex::ONE,
                )
                .unwrap();
            contact
                .set(
                    RegionId(index as u64 + 1),
                    RegionId(index as u64),
                    Complex::ONE,
                )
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
            .map(|index| {
                Complex::new(
                    (index * index) as f64,
                    (2 * index * index - index + 1) as f64,
                )
            })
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
            assert!(
                (generated.p_set[0] - Complex::new(1.0 + (3.0 + step), 0.25 * (3.0 + step))).norm()
                    < 1.0e-9
            );
            assert!(
                (generated.p_set[1] - Complex::new(0.5 + 2.0 * (3.0 + step), -(3.0 + step))).norm()
                    < 1.0e-9
            );
            assert!((generated.measure - (1.0 + 3.0 + step)).abs() < 1.0e-9);
            assert_eq!(generated.region, RegionId(4 + offset as u64));
            assert_eq!(
                extension.complex.regions[&generated.region].provenance,
                Provenance::Inferred
            );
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
        let transformed = transform
            .apply_to_pset(&complex.p_sets, &complex.region_ids())
            .unwrap();
        let mut transformed_complex = complex.clone();
        transformed_complex.p_sets = transformed;
        let transformed_extension =
            extend_contact_line(&transformed_complex, &line, 3, &config).unwrap();
        for (base, transformed) in extension
            .generated
            .iter()
            .zip(&transformed_extension.generated)
        {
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
        horizon
            .contact
            .set(RegionId(0), RegionId(2), Complex::ONE)
            .unwrap();
        horizon
            .contact
            .set(RegionId(2), RegionId(0), Complex::ONE)
            .unwrap();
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

    fn try_chart_patch<F, G, W>(
        rank: u8,
        shape: [usize; 3],
        skip: Option<[i32; 3]>,
        samples: F,
        measure: G,
        weight: W,
    ) -> Result<ObservedChartPatch, ClosureRefusal>
    where
        F: Fn([i32; 3]) -> Vec<Complex>,
        G: Fn([i32; 3]) -> f64,
        W: Fn([i32; 3], [i32; 3]) -> Complex,
    {
        let coordinates: Vec<[i32; 3]> = grid_coordinates(rank, shape)
            .into_iter()
            .filter(|coordinate| Some(*coordinate) != skip)
            .collect();
        let mut ids = BTreeMap::new();
        let mut positions = Vec::new();
        for (index, coordinate) in coordinates.iter().enumerate() {
            let id = RegionId(index as u64 + 1);
            ids.insert(*coordinate, id);
            positions.push(ChartRegionPosition {
                region: id,
                coordinate: *coordinate,
            });
        }
        let channels = samples(coordinates[0]).len();
        let mut p_sets = PSet::new(channels).map_err(|_| ClosureRefusal::NonFiniteValue)?;
        for coordinate in &coordinates {
            p_sets
                .set(ids[coordinate], samples(*coordinate))
                .map_err(|_| ClosureRefusal::NonFiniteValue)?;
        }
        let mut contact = ContactMatrix::new();
        let mut regions = Vec::new();
        for coordinate in &coordinates {
            let id = ids[coordinate];
            let mut boundary = Vec::new();
            for axis in 0..rank as usize {
                for delta in [-1i32, 1i32] {
                    let mut neighbor_coordinate = *coordinate;
                    neighbor_coordinate[axis] += delta;
                    let Some(&neighbor) = ids.get(&neighbor_coordinate) else {
                        continue;
                    };
                    let (low, high) = if coordinate[axis] < neighbor_coordinate[axis] {
                        (*coordinate, neighbor_coordinate)
                    } else {
                        (neighbor_coordinate, *coordinate)
                    };
                    let edge = weight(low, high);
                    if edge.norm() <= 1.0e-15 {
                        continue;
                    }
                    contact
                        .set(id, neighbor, edge)
                        .map_err(|_| ClosureRefusal::NonFiniteValue)?;
                    boundary.push(BoundaryLink {
                        neighbor,
                        orientation: boundary_orientation(*coordinate, neighbor_coordinate),
                        measure: edge.norm().max(1.0e-6),
                    });
                }
            }
            regions.push(RegionChart {
                id,
                scale: 0,
                rank,
                measure: measure(*coordinate),
                boundary,
                provenance: Provenance::Observed,
                uncertainty: 0.0,
            });
        }
        let complex = PreSpaceComplex::new(regions, p_sets, contact, Vec::new())
            .map_err(|_| ClosureRefusal::InvalidChart("invalid test complex".into()))?;
        ObservedChartPatch::new(rank, complex, positions)
    }

    #[test]
    fn axis_closure_forecasts_periodic_motif_and_refuses_unmodelled_phase_drift() {
        let config = ClosureConfig::default();
        let samples: Vec<Complex> = (0..8)
            .map(|index| Complex::from_polar(1.0, std::f64::consts::FRAC_PI_2 * index as f64))
            .collect();
        let closure = AxisClosure::fit(&samples, &config).unwrap();
        assert_eq!(closure.mode(), AxisModeKind::Periodic);
        assert_eq!(closure.order(), 4);
        assert!(closure.uncertainty() < 1.0e-12);
        assert!((closure.forecast_steps(1).unwrap() - Complex::ONE).norm() < 1.0e-12);
        assert!((closure.forecast_steps(2).unwrap() - Complex::new(0.0, 1.0)).norm() < 1.0e-12);
        let half = closure.forecast_at(0.5).unwrap();
        let expected_half = Complex::from_polar(1.0, -0.25 * std::f64::consts::PI);
        assert!((half - expected_half).norm() < 1.0e-12);
        // One-and-a-half periods is not enough evidence for a periodic order.
        if let Ok(short) = AxisClosure::fit(&samples[..6], &config) {
            assert_ne!(short.mode(), AxisModeKind::Periodic);
        }
        // A large constant offset must not hide non-periodic variation.
        let offset = Complex::new(1.0e6, -1.0e6);
        let offset_samples: Vec<Complex> = [0.0, 0.2, 0.05, 0.4, 0.1, 0.3, 0.0, 0.25]
            .iter()
            .map(|value| offset + Complex::new(*value, 0.0))
            .collect();
        if let Ok(offset_closure) = AxisClosure::fit(&offset_samples, &config) {
            assert_ne!(offset_closure.mode(), AxisModeKind::Periodic);
        }
        assert!(config.persistence_improves(0.0, 1.0));
        assert!(!config.persistence_improves(1.0, 1.0));
        assert!(config.persistence_improves(0.0, 0.0));
        assert!(!config.persistence_improves(0.97, 1.0));
        let strict = ClosureConfig {
            persistence_margin: 0.5,
            ..ClosureConfig::default()
        };
        assert!(strict.persistence_improves(0.4, 1.0));
        assert!(!strict.persistence_improves(0.6, 1.0));

        let constant = AxisClosure::fit(&vec![Complex::new(2.0, -1.0); 4], &config).unwrap();
        assert_eq!(constant.mode(), AxisModeKind::Order);
        assert!(matches!(
            AxisClosure::fit(
                &[
                    Complex::new(1.0, 0.0),
                    Complex::new(-1.0, 0.0),
                    Complex::new(1.02, 0.0),
                    Complex::new(-0.99, 0.0),
                    Complex::new(1.0, 0.0),
                    Complex::new(-1.01, 0.0),
                ],
                &ClosureConfig {
                    max_uncertainty: 1.0e-3,
                    period_tolerance: 0.02,
                    ..ClosureConfig::default()
                }
            ),
            Err(ClosureRefusal::UncertaintyExceeded { .. })
        ));
        // A drifting phase has no uniform order and no lie in the period tolerance.
        let drift: Vec<Complex> = (0..6)
            .map(|index| {
                Complex::from_polar(1.0 + 0.02 * index as f64, 0.4 * index as f64 * index as f64)
            })
            .collect();
        assert!(AxisClosure::fit(&drift, &config).is_err());
    }

    #[test]
    fn chart_closure_generates_2d_motif_appearance_geometry_and_contacts() {
        let rank = 2;
        let shape = [4, 3, 1];
        let samples = |coordinate: [i32; 3]| -> Vec<Complex> {
            let x = coordinate[0] as f64;
            let y = coordinate[1] as f64;
            let palette = if coordinate[0] % 2 == 0 {
                Complex::new(1.0 + 0.2 * y, 0.1 * y)
            } else {
                Complex::new(-0.3, 0.8 - 0.1 * y)
            };
            let spectrum = Complex::new(0.5 + 0.25 * x * x + 0.5 * x * y, -0.2 * x + y);
            vec![palette, spectrum]
        };
        let measure =
            |coordinate: [i32; 3]| 2.0 + 0.5 * coordinate[0] as f64 + 0.1 * coordinate[1] as f64;
        let patch =
            try_chart_patch(rank, shape, None, samples, measure, |_, _| Complex::ONE).unwrap();
        let config = ClosureConfig::for_rank(rank).unwrap();
        let extension = extend_observed_chart(&patch, 0, 2, &config).unwrap();
        assert_eq!(extension.generated.len(), 6);
        assert_eq!(
            extension.complex.regions.len(),
            patch.complex.regions.len() + 6
        );
        for generated in &extension.generated {
            assert_eq!(generated.provenance, Provenance::Inferred);
            assert_eq!(
                extension.complex.regions[&generated.region].provenance,
                Provenance::Inferred
            );
            assert_eq!(
                generated.channel_modes,
                vec![AxisModeKind::Periodic, AxisModeKind::Order]
            );
            assert_eq!(generated.channel_orders, vec![2, 2]);
            let expected = samples(generated.coordinate);
            assert!((generated.p_set[0] - expected[0]).norm() < 1.0e-9);
            assert!((generated.p_set[1] - expected[1]).norm() < 1.0e-8);
            assert!((generated.measure - measure(generated.coordinate)).abs() < 1.0e-9);
        }
        for observed in patch.complex.regions.keys() {
            assert_eq!(
                extension.complex.regions[observed].provenance,
                Provenance::Observed
            );
        }
        let line = extension.field.line([0, 1, 0]).unwrap();
        assert_eq!(line.closures[0].mode(), AxisModeKind::Periodic);
        assert_eq!(line.closures[1].mode(), AxisModeKind::Order);
        let zero = extension.field.predict([0, 1, 0], 0.0).unwrap();
        assert!((zero[0] - samples([3, 1, 0])[0]).norm() < 1.0e-9);
        assert!((zero[1] - samples([3, 1, 0])[1]).norm() < 1.0e-9);
        let continuous = extension.field.predict([0, 2, 0], 0.5).unwrap();
        assert!(continuous.iter().all(|value| value.is_finite()));
        let x = 3.5;
        let y = 2.0;
        let expected_spectrum = Complex::new(0.5 + 0.25 * x * x + 0.5 * x * y, -0.2 * x + y);
        assert!((continuous[1] - expected_spectrum).norm() < 1.0e-9);
        let even = Complex::new(1.0 + 0.2 * y, 0.1 * y);
        let odd = Complex::new(-0.3, 0.8 - 0.1 * y);
        let expected_palette = (even + odd) * 0.5 + (even - odd) * 0.5 * Complex::new(0.0, -1.0);
        assert!((continuous[0] - expected_palette).norm() < 1.0e-9);
        assert!((continuous[0] - samples([3, 2, 0])[0]).norm() > 0.1);
        // Generated slice contacts exist along sweep and transverse axes.
        let id_at = |coordinate: [i32; 3]| {
            extension
                .generated
                .iter()
                .find(|generated| generated.coordinate == coordinate)
                .map(|generated| generated.region)
                .unwrap()
        };
        let observed_predecessor = patch
            .positions
            .iter()
            .find(|position| position.coordinate == [3, 0, 0])
            .unwrap()
            .region;
        assert!(
            extension
                .complex
                .contact
                .get(observed_predecessor, id_at([4, 0, 0]))
                .norm()
                > 0.9
        );
        assert!(
            extension
                .complex
                .contact
                .get(id_at([4, 0, 0]), id_at([4, 1, 0]))
                .norm()
                > 0.9
        );
        assert!(
            extension
                .complex
                .contact
                .get(id_at([4, 0, 0]), id_at([5, 0, 0]))
                .norm()
                > 0.9
        );
        extension.complex.validate().unwrap();
    }

    #[test]
    fn chart_closure_generates_3d_slices_and_refuses_bad_axis_or_order() {
        let rank = 3;
        let shape = [4, 3, 3];
        let samples = |coordinate: [i32; 3]| -> Vec<Complex> {
            let x = coordinate[0] as f64;
            let y = coordinate[1] as f64;
            let z = coordinate[2] as f64;
            let motif = if coordinate[0] % 2 == 0 {
                Complex::new(1.0 + 0.1 * y + 0.2 * z, 0.3 * y)
            } else {
                Complex::new(-0.4 + 0.2 * z, 0.7 + 0.1 * y)
            };
            vec![
                motif,
                Complex::new(0.25 + 0.5 * x + 0.2 * y - 0.1 * z, x * 0.1 + y),
            ]
        };
        let measure = |coordinate: [i32; 3]| {
            1.0 + 0.2 * coordinate[0] as f64
                + 0.1 * coordinate[1] as f64
                + 0.05 * coordinate[2] as f64
        };
        let patch =
            try_chart_patch(rank, shape, None, samples, measure, |_, _| Complex::ONE).unwrap();
        let config = ClosureConfig::for_rank(rank).unwrap();
        let extension = extend_observed_chart(&patch, 0, 2, &config).unwrap();
        assert_eq!(extension.generated.len(), 2 * shape[1] * shape[2]);
        for generated in &extension.generated {
            let expected = samples(generated.coordinate);
            assert!((generated.p_set[0] - expected[0]).norm() < 1.0e-9);
            assert!((generated.p_set[1] - expected[1]).norm() < 1.0e-8);
            assert!((generated.measure - measure(generated.coordinate)).abs() < 1.0e-9);
        }
        let generated_id = |coordinate: [i32; 3]| {
            extension
                .generated
                .iter()
                .find(|generated| generated.coordinate == coordinate)
                .map(|generated| generated.region)
                .unwrap()
        };
        let x4_y0_z0 = generated_id([4, 0, 0]);
        assert!(
            extension
                .complex
                .contact
                .get(x4_y0_z0, generated_id([4, 1, 0]))
                .norm()
                > 0.9
        );
        assert!(
            extension
                .complex
                .contact
                .get(x4_y0_z0, generated_id([4, 0, 1]))
                .norm()
                > 0.9
        );
        assert!(
            extension
                .complex
                .contact
                .get(x4_y0_z0, generated_id([5, 0, 0]))
                .norm()
                > 0.9
        );
        extension.complex.validate().unwrap();
        assert!(matches!(
            extend_observed_chart(&patch, 3, 1, &config),
            Err(ClosureRefusal::InvalidAxis { axis: 3, rank: 3 })
        ));
        let short_shape = [4, 2, 2];
        let short = try_chart_patch(rank, short_shape, None, samples, measure, |_, _| {
            Complex::ONE
        })
        .unwrap();
        assert!(matches!(
            extend_observed_chart(&short, 1, 1, &config),
            Err(ClosureRefusal::OrderNotUniform { .. })
        ));
    }

    #[test]
    fn chart_field_closure_is_equivariant_under_field_dual_transform() {
        let rank = 2;
        let shape = [4, 2, 1];
        let samples = |coordinate: [i32; 3]| -> Vec<Complex> {
            let x = coordinate[0] as f64;
            let y = coordinate[1] as f64;
            vec![
                Complex::new(1.0 + 2.0 * x + 0.5 * y, -0.3 * x),
                Complex::new(0.5 - x + 3.0 * y, 0.2 * x - y),
            ]
        };
        let measure = |_: [i32; 3]| 1.0;
        let patch =
            try_chart_patch(rank, shape, None, samples, measure, |_, _| Complex::ONE).unwrap();
        let config = ClosureConfig::for_rank(rank).unwrap();
        let base = extend_observed_chart(&patch, 0, 2, &config).unwrap();
        let alpha = crate::complex::ComplexMatrix::from_rows(&[
            vec![Complex::new(0.8, 0.1), Complex::new(0.2, -0.3)],
            vec![Complex::new(-0.1, 0.25), Complex::new(1.3, 0.0)],
        ])
        .unwrap();
        let ordered = patch.complex.region_ids();
        let n = ordered.len();
        let mut identity = vec![vec![Complex::ZERO; n]; n];
        for index in 0..n {
            identity[index][index] = Complex::ONE;
        }
        let transform = crate::prespace::DualTransform::new(
            alpha.clone(),
            crate::complex::ComplexMatrix::from_rows(&identity).unwrap(),
        )
        .unwrap();
        let mut transformed_complex = patch.complex.clone();
        transformed_complex.p_sets = transform
            .apply_to_pset(&patch.complex.p_sets, &ordered)
            .unwrap();
        let transformed_patch =
            ObservedChartPatch::new(rank, transformed_complex, patch.positions.clone()).unwrap();
        let transformed = extend_observed_chart(&transformed_patch, 0, 2, &config).unwrap();
        assert_eq!(base.generated.len(), transformed.generated.len());
        for (left, right) in base.generated.iter().zip(&transformed.generated) {
            let column = crate::complex::ComplexMatrix::from_rows(&[
                vec![left.p_set[0]],
                vec![left.p_set[1]],
            ])
            .unwrap();
            let expected = alpha.matmul(&column).unwrap();
            for channel in 0..2 {
                assert!((right.p_set[channel] - expected.get(channel, 0)).norm() < 1.0e-9);
            }
            assert_eq!(left.channel_modes, right.channel_modes);
            assert_eq!(left.channel_orders, right.channel_orders);
        }
    }

    #[test]
    fn chart_closure_refuses_nonlocal_missing_nonuniform_and_degenerate() {
        let rank = 2;
        let shape = [4, 2, 1];
        let linear = |coordinate: [i32; 3]| {
            vec![
                Complex::new(coordinate[0] as f64, 0.0),
                Complex::new(1.0, 0.0),
            ]
        };
        let measure = |_: [i32; 3]| 1.0;
        let patch =
            try_chart_patch(rank, shape, None, linear, measure, |_, _| Complex::ONE).unwrap();
        let config = ClosureConfig::for_rank(rank).unwrap();

        let id_at = |coordinate: [i32; 3]| {
            patch
                .positions
                .iter()
                .find(|position| position.coordinate == coordinate)
                .unwrap()
                .region
        };
        let mut diagonal = patch.complex.clone();
        diagonal
            .contact
            .set(id_at([0, 0, 0]), id_at([1, 1, 0]), Complex::ONE)
            .unwrap();
        assert!(matches!(
            ObservedChartPatch::new(rank, diagonal, patch.positions.clone()),
            Err(ClosureRefusal::NonLocalChartContact { .. })
        ));

        assert!(matches!(
            try_chart_patch(
                rank,
                shape,
                Some([1, 0, 0]),
                linear,
                measure,
                |_, _| Complex::ONE
            ),
            Err(ClosureRefusal::MissingChartSample { coordinate })
                if coordinate == [1, 0, 0]
        ));

        let mut inferred = patch.complex.clone();
        let observed_id = patch.positions[0].region;
        inferred.regions.get_mut(&observed_id).unwrap().provenance = Provenance::Inferred;
        assert!(matches!(
            ObservedChartPatch::new(rank, inferred, patch.positions.clone()),
            Err(ClosureRefusal::NotObservedRegion(region)) if region == observed_id
        ));

        let jagged = |coordinate: [i32; 3]| {
            vec![
                Complex::new(
                    match coordinate[0] {
                        0 => 0.0,
                        1 => 1.0,
                        2 => 5.0,
                        _ => 6.0,
                    },
                    0.0,
                ),
                Complex::new(1.0, 0.0),
            ]
        };
        let jagged_patch =
            try_chart_patch(rank, shape, None, jagged, measure, |_, _| Complex::ONE).unwrap();
        assert!(matches!(
            extend_observed_chart(&jagged_patch, 0, 1, &config),
            Err(ClosureRefusal::OrderNotUniform { .. })
        ));

        let horizon = ClosureConfig {
            max_neighbors: 1,
            ..ClosureConfig::default()
        };
        assert!(matches!(
            extend_observed_chart(&patch, 0, 1, &horizon),
            Err(ClosureRefusal::NonLocalContact { .. })
        ));

        let noisy = |coordinate: [i32; 3]| {
            vec![
                Complex::new(
                    if coordinate[0] == 3 {
                        3.01
                    } else {
                        coordinate[0] as f64
                    },
                    0.0,
                ),
                Complex::new(1.0, 0.0),
            ]
        };
        let noisy_patch =
            try_chart_patch(rank, shape, None, noisy, measure, |_, _| Complex::ONE).unwrap();
        let tight = ClosureConfig {
            max_uncertainty: 1.0e-3,
            ..ClosureConfig::for_rank(rank).unwrap()
        };
        assert!(matches!(
            extend_observed_chart(&noisy_patch, 0, 1, &tight),
            Err(ClosureRefusal::UncertaintyExceeded { .. })
        ));

        let decay = |low: [i32; 3], high: [i32; 3]| {
            if high[0] > low[0] {
                Complex::new(3.0 - low[0] as f64, 0.0)
            } else {
                Complex::ONE
            }
        };
        let decaying_patch = try_chart_patch(rank, shape, None, linear, measure, decay).unwrap();
        assert!(matches!(
            extend_observed_chart(&decaying_patch, 0, 1, &config),
            Err(ClosureRefusal::DegenerateContact { .. })
        ));

        let shrink = |coordinate: [i32; 3]| 4.0 - coordinate[0] as f64;
        let shrinking_patch =
            try_chart_patch(rank, shape, None, linear, shrink, |_, _| Complex::ONE).unwrap();
        assert!(matches!(
            extend_observed_chart(&shrinking_patch, 0, 1, &config),
            Err(ClosureRefusal::NonPositiveMeasure { .. })
        ));
    }

    #[test]
    fn chart_holdout_evaluation_isolates_fit_and_beats_controls() {
        let rank = 2;
        let shape = [6, 3, 1];
        let samples = |coordinate: [i32; 3]| -> Vec<Complex> {
            let x = coordinate[0] as f64;
            let y = coordinate[1] as f64;
            let palette = if coordinate[0] % 2 == 0 {
                Complex::new(1.0 + 0.2 * y, 0.1 * y)
            } else {
                Complex::new(-0.3, 0.8 - 0.1 * y)
            };
            let spectrum = Complex::new(0.5 + 0.25 * x * x + 0.5 * x * y, -0.2 * x + y);
            vec![palette, spectrum]
        };
        let measure = |coordinate: [i32; 3]| {
            2.0 + 0.5 * coordinate[0] as f64 + 0.1 * coordinate[1] as f64
        };
        let observed =
            try_chart_patch(rank, shape, None, samples, measure, |_, _| Complex::ONE).unwrap();
        let config = ClosureConfig::for_rank(rank).unwrap();
        let evaluation = evaluate_observed_chart_holdout(&observed, 0, 4, &config).unwrap();
        assert_eq!(
            extract_observed_chart_fit(&observed, 0, 4).unwrap(),
            evaluation.fit
        );
        assert_eq!(evaluation.sweep_axis, 0);
        assert_eq!(evaluation.fit_extent, 4);
        assert_eq!(evaluation.holdout_extent, 2);
        assert_eq!(evaluation.fit.complex.regions.len(), 4 * 3);
        assert_eq!(evaluation.extension.generated.len(), 2 * 3);
        assert_eq!(
            evaluation.control_kind,
            ChartControlKind::TransverseShuffle
        );
        assert!(evaluation.prediction_error < 1.0e-9);
        assert!(evaluation.persistence_error > 0.05);
        assert!(evaluation.control_error > 0.05);
        assert!(evaluation.measure_error < 1.0e-9);
        assert!(evaluation.contact_error < 1.0e-9);
        assert!(evaluation.periodic_modes > 0);
        assert!(evaluation.order_modes > 0);
        assert!(evaluation.candidate_passes());

        // Mutating a holdout cell must not alter the fitted span or predictions.
        let mut mutated_complex = observed.complex.clone();
        let holdout_region = observed
            .positions
            .iter()
            .find(|position| position.coordinate == [5, 1, 0])
            .unwrap()
            .region;
        let mut values = mutated_complex
            .p_sets
            .values(holdout_region)
            .unwrap()
            .to_vec();
        values[0] += Complex::new(100.0, 0.0);
        mutated_complex.p_sets.set(holdout_region, values).unwrap();
        let mutated =
            ObservedChartPatch::new(rank, mutated_complex, observed.positions.clone()).unwrap();
        let mutated_evaluation =
            evaluate_observed_chart_holdout(&mutated, 0, 4, &config).unwrap();
        assert_eq!(mutated_evaluation.fit, evaluation.fit);
        assert_eq!(
            mutated_evaluation.extension.generated,
            evaluation.extension.generated
        );
        assert!(mutated_evaluation.prediction_error > evaluation.prediction_error);
    }

    #[test]
    fn rank_one_holdout_uses_reversed_order_control_and_checks_split_bounds() {
        let rank = 1;
        let shape = [6, 1, 1];
        let samples = |coordinate: [i32; 3]| {
            vec![Complex::new(1.0 + 2.0 * coordinate[0] as f64, 0.0)]
        };
        let measure = |coordinate: [i32; 3]| 1.0 + coordinate[0] as f64;
        let observed =
            try_chart_patch(rank, shape, None, samples, measure, |_, _| Complex::ONE).unwrap();
        let config = ClosureConfig::for_rank(rank).unwrap();
        let evaluation = evaluate_observed_chart_holdout(&observed, 0, 4, &config).unwrap();
        assert_eq!(evaluation.control_kind, ChartControlKind::ReversedOrder);
        assert!(evaluation.prediction_error < 1.0e-9);
        assert!(evaluation.persistence_error > 1.0);
        assert!(evaluation.control_error > evaluation.prediction_error);
        assert!(evaluation.candidate_passes());
        assert!(matches!(
            evaluate_observed_chart_holdout(&observed, 0, 0, &config),
            Err(ClosureRefusal::InvalidChart(_))
        ));
        assert!(matches!(
            evaluate_observed_chart_holdout(&observed, 0, 6, &config),
            Err(ClosureRefusal::InvalidChart(_))
        ));
    }
}
