//! Measure the core `AxisClosure` order/motif law on external observed-span
//! series. Input is JSON; every series is fit on `fit`, forecast on
//! `holdout`, and compared with persistence and control outcomes. No video or
//! renderer dependency lives in this probe.

use std::collections::BTreeMap;
use std::io::{Read, Write};

use rheo_holomovement::{AxisClosure, AxisModeKind, ClosureConfig, ClosureRefusal, Complex};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize)]
struct ProbeConfig {
    max_order: Option<usize>,
    min_similarity: Option<f64>,
    max_uncertainty: Option<f64>,
    period_tolerance: Option<f64>,
    persistence_margin: Option<f64>,
}

impl ProbeConfig {
    fn resolve(&self) -> ClosureConfig {
        let defaults = ClosureConfig::default();
        ClosureConfig {
            max_order: self.max_order.unwrap_or(defaults.max_order),
            min_similarity: self.min_similarity.unwrap_or(defaults.min_similarity),
            max_uncertainty: self.max_uncertainty.unwrap_or(defaults.max_uncertainty),
            period_tolerance: self.period_tolerance.unwrap_or(defaults.period_tolerance),
            persistence_margin: self.persistence_margin.unwrap_or(defaults.persistence_margin),
            max_neighbors: defaults.max_neighbors,
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
struct ProbeSeries {
    label: String,
    group: String,
    fit: Vec<f64>,
    #[serde(default)]
    holdout: Vec<f64>,
}

#[derive(Clone, Debug, Deserialize)]
struct ProbeInput {
    #[serde(default)]
    config: Option<ProbeConfig>,
    series: Vec<ProbeSeries>,
}

#[derive(Clone, Debug, Default, Serialize)]
struct GroupSummary {
    group: String,
    series: usize,
    closed: usize,
    periodic: usize,
    order: usize,
    refused: usize,
    improved_series: usize,
    forecast_points: usize,
    candidate_abs_error: Option<f64>,
    persistence_abs_error: Option<f64>,
    refusals: BTreeMap<String, usize>,
}

#[derive(Clone, Debug, Serialize)]
struct ProbeReport {
    schema: &'static str,
    series: usize,
    groups: Vec<GroupSummary>,
    config: ClosureConfig,
}

fn refusal_name(refusal: &ClosureRefusal) -> String {
    match refusal {
        ClosureRefusal::InvalidConfig(_) => "InvalidConfig",
        ClosureRefusal::InvalidChart(_) => "InvalidChart",
        ClosureRefusal::InvalidAxis { .. } => "InvalidAxis",
        ClosureRefusal::EmptySeries => "EmptySeries",
        ClosureRefusal::EmptyLine => "EmptyLine",
        ClosureRefusal::UnknownRegion(_) => "UnknownRegion",
        ClosureRefusal::DuplicateRegion(_) => "DuplicateRegion",
        ClosureRefusal::NotContactLine { .. } => "NotContactLine",
        ClosureRefusal::NonLocalContact { .. } => "NonLocalContact",
        ClosureRefusal::OrderNotUniform { .. } => "OrderNotUniform",
        ClosureRefusal::UncertaintyExceeded { .. } => "UncertaintyExceeded",
        ClosureRefusal::PersistenceControlWins { .. } => "PersistenceControlWins",
        ClosureRefusal::NonPositiveMeasure { .. } => "NonPositiveMeasure",
        ClosureRefusal::DuplicateChartCoordinate { .. } => "DuplicateChartCoordinate",
        ClosureRefusal::MissingChartSample { .. } => "MissingChartSample",
        ClosureRefusal::NotObservedRegion(_) => "NotObservedRegion",
        ClosureRefusal::NonLocalChartContact { .. } => "NonLocalChartContact",
        ClosureRefusal::MissingChartContact { .. } => "MissingChartContact",
        ClosureRefusal::UnknownChartLine { .. } => "UnknownChartLine",
        ClosureRefusal::DegenerateContact { .. } => "DegenerateContact",
        ClosureRefusal::NonFiniteValue => "NonFiniteValue",
    }
    .to_string()
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().collect();
    let mut input_text = String::new();
    if let Some(path) = args.get(1) {
        input_text = std::fs::read_to_string(path).map_err(|error| format!("{path}: {error}"))?;
    } else {
        std::io::stdin()
            .read_to_string(&mut input_text)
            .map_err(|error| format!("stdin: {error}"))?;
    }
    let input: ProbeInput =
        serde_json::from_str(&input_text).map_err(|error| format!("probe input: {error}"))?;
    let config = input
        .config
        .as_ref()
        .map(ProbeConfig::resolve)
        .unwrap_or_default();
    config.validate().map_err(|error| error.to_string())?;

    let mut groups: BTreeMap<String, GroupSummary> = BTreeMap::new();
    let mut error_sums: BTreeMap<String, (f64, f64, usize)> = BTreeMap::new();
    for series in &input.series {
        if series.fit.iter().any(|value| !value.is_finite())
            || series.holdout.iter().any(|value| !value.is_finite())
        {
            return Err(format!("{}: non-finite series value", series.label));
        }
        let entry = groups
            .entry(series.group.clone())
            .or_insert_with(|| GroupSummary {
                group: series.group.clone(),
                ..GroupSummary::default()
            });
        entry.series += 1;
        let fit: Vec<Complex> = series
            .fit
            .iter()
            .map(|value| Complex::new(*value, 0.0))
            .collect();
        let holdout: Vec<Complex> = series
            .holdout
            .iter()
            .map(|value| Complex::new(*value, 0.0))
            .collect();
        match AxisClosure::fit(&fit, &config) {
            Ok(closure) => {
                entry.closed += 1;
                match closure.mode() {
                    AxisModeKind::Periodic => entry.periodic += 1,
                    AxisModeKind::Order => entry.order += 1,
                }
                if !holdout.is_empty() && !fit.is_empty() {
                    let last = *fit.last().unwrap();
                    let mut candidate = 0.0f64;
                    let mut persistence = 0.0f64;
                    let mut failed = false;
                    for (offset, target) in holdout.iter().enumerate() {
                        match closure.forecast_at(offset as f64 + 1.0) {
                            Ok(predicted) => {
                                candidate += (predicted - *target).norm();
                                persistence += (last - *target).norm();
                            }
                            Err(_) => {
                                failed = true;
                                break;
                            }
                        }
                    }
                    if !failed {
                        let points = holdout.len();
                        entry.forecast_points += points;
                        let sums = error_sums
                            .entry(series.group.clone())
                            .or_insert((0.0, 0.0, 0));
                        sums.0 += candidate;
                        sums.1 += persistence;
                        sums.2 += points;
                        if candidate + 1.0e-12 < persistence {
                            entry.improved_series += 1;
                        }
                    }
                }
            }
            Err(refusal) => {
                entry.refused += 1;
                *entry.refusals.entry(refusal_name(&refusal)).or_insert(0) += 1;
            }
        }
    }
    for (group, summary) in groups.iter_mut() {
        if let Some((candidate, persistence, points)) = error_sums.get(group)
            && *points > 0
        {
            summary.candidate_abs_error = Some(candidate / *points as f64);
            summary.persistence_abs_error = Some(persistence / *points as f64);
        }
    }
    let report = ProbeReport {
        schema: "rheo-closure-probe/1",
        series: input.series.len(),
        groups: groups.into_values().collect(),
        config,
    };
    let text = serde_json::to_string_pretty(&report)
        .map_err(|error| format!("probe output: {error}"))?;
    if let Some(path) = args.get(2) {
        std::fs::write(path, format!("{text}\n")).map_err(|error| format!("{path}: {error}"))?;
    } else {
        std::io::stdout()
            .write_all(format!("{text}\n").as_bytes())
            .map_err(|error| format!("stdout: {error}"))?;
    }
    Ok(())
}
