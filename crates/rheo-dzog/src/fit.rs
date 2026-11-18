//! Small identifiability fixtures.
//!
//! These recover effective parameters from synthetic observations. They are
//! deliberately simple: the point is to expose what the data can and cannot
//! identify before a bundle fit is attempted.

use std::collections::BTreeMap;

use crate::provenance::Origin;

/// One observed amplitude sample.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DecaySample {
    pub time: f32,
    pub amplitude: f32,
}

/// Effective parameters learned from a synthetic event.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FitResult {
    pub wave_speed: Option<f32>,
    pub damping: Option<f32>,
    pub yield_pressure: Option<f32>,
    pub impedance_ratio: Option<f32>,
    pub residual: f32,
    pub provenance: Origin,
}

impl FitResult {
    pub fn new() -> Self {
        Self {
            wave_speed: None,
            damping: None,
            yield_pressure: None,
            impedance_ratio: None,
            residual: 0.0,
            provenance: Origin::Inferred,
        }
    }
}

impl Default for FitResult {
    fn default() -> Self {
        Self::new()
    }
}

/// Synthetic event bundle used by the fit harness.
#[derive(Clone, Debug, PartialEq)]
pub struct SyntheticEvent {
    pub decay: Vec<DecaySample>,
    pub distance: f32,
    pub arrival_delay: f32,
    pub overpressure: Vec<f32>,
    pub reflection: Option<f32>,
}

/// Generate a deterministic synthetic event with known truth.
pub fn synthetic_event() -> SyntheticEvent {
    let gamma = 1.5f32;
    let amplitude = 2.0f32;
    let decay = (0..32)
        .map(|i| {
            let time = i as f32 * 0.05;
            DecaySample {
                time,
                amplitude: amplitude * (-gamma * time).exp(),
            }
        })
        .collect();
    SyntheticEvent {
        decay,
        distance: 10.0,
        arrival_delay: 5.0,
        overpressure: vec![0.1, 0.5, 1.2, 2.0],
        reflection: Some(0.6),
    }
}

/// Run the synthetic-first fit harness.
pub fn fit_synthetic(event: &SyntheticEvent) -> Result<FitResult, String> {
    let (damping, _, decay_residual) = fit_damping(&event.decay)?;
    let wave_speed = fit_wave_speed(event.distance, event.arrival_delay)?;
    let yield_pressure = fit_yield(&event.overpressure, 1.0);
    let impedance_ratio = fit_impedance_ratio(event.reflection);
    Ok(FitResult {
        wave_speed: Some(wave_speed),
        damping: Some(damping),
        yield_pressure,
        impedance_ratio,
        residual: decay_residual,
        provenance: Origin::Inferred,
    })
}

/// Per-bundle fit cache keyed by the bundle hash.
#[derive(Clone, Debug, Default)]
pub struct FitCache {
    entries: BTreeMap<String, FitResult>,
}

impl FitCache {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn get(&self, hash: &str) -> Option<FitResult> {
        self.entries.get(hash).copied()
    }

    pub fn fit_or_get(&mut self, hash: &str, event: &SyntheticEvent) -> Result<FitResult, String> {
        if let Some(fit) = self.get(hash) {
            return Ok(fit);
        }
        let fit = fit_synthetic(event)?;
        self.entries.insert(hash.to_string(), fit);
        Ok(fit)
    }
}

/// Measured fit cost for a batch of synthetic bundles.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FitCost {
    pub bundles: usize,
    /// Cold cache: every bundle fitted.
    pub cold_us: f64,
    /// Warm cache: every bundle served from the hash cache.
    pub warm_us: f64,
    pub per_bundle_us: f64,
}

/// Measure cold and warm per-bundle fit cost. Hash strings are built outside the
/// timed region; the numbers cover `fit_synthetic` and cache lookup only.
pub fn measure_fit_cost(count: usize) -> Result<FitCost, String> {
    if count == 0 {
        return Err("need at least one bundle".into());
    }
    let event = synthetic_event();
    let keys: Vec<String> = (0..count).map(|i| format!("bundle-{i}")).collect();
    let mut cache = FitCache::new();

    let start = std::time::Instant::now();
    for key in &keys {
        cache.fit_or_get(key, &event)?;
    }
    let cold = start.elapsed();

    let start = std::time::Instant::now();
    for key in &keys {
        cache.fit_or_get(key, &event)?;
    }
    let warm = start.elapsed();

    let cold_us = cold.as_secs_f64() * 1.0e6;
    Ok(FitCost {
        bundles: count,
        cold_us,
        warm_us: warm.as_secs_f64() * 1.0e6,
        per_bundle_us: cold_us / count as f64,
    })
}

/// Fit an exponential decay `a(t) = a0 exp(-γt)` by log-linear least squares.
pub fn fit_damping(samples: &[DecaySample]) -> Result<(f32, f32, f32), String> {
    if samples.len() < 2 {
        return Err("need at least two decay samples".into());
    }
    let mut times = Vec::with_capacity(samples.len());
    let mut logs = Vec::with_capacity(samples.len());
    for sample in samples {
        if !sample.time.is_finite() || !sample.amplitude.is_finite() || sample.amplitude <= 0.0 {
            return Err("decay samples must be finite with positive amplitude".into());
        }
        times.push(sample.time);
        logs.push(sample.amplitude.ln());
    }
    let n = times.len() as f32;
    let mean_t = times.iter().sum::<f32>() / n;
    let mean_l = logs.iter().sum::<f32>() / n;
    let mut num = 0.0;
    let mut den = 0.0;
    for (t, l) in times.iter().zip(&logs) {
        num += (t - mean_t) * (l - mean_l);
        den += (t - mean_t) * (t - mean_t);
    }
    if den <= 1.0e-12 {
        return Err("decay samples have no time spread".into());
    }
    let slope = num / den;
    let damping = -slope;
    let intercept = mean_l - slope * mean_t;
    let amplitude = intercept.exp();
    let mut residual = 0.0;
    for (t, l) in times.iter().zip(&logs) {
        let predicted = amplitude.ln() - damping * t;
        residual += (l - predicted) * (l - predicted);
    }
    Ok((damping, amplitude, residual / n))
}

/// Effective wave speed from a known distance and arrival delay.
pub fn fit_wave_speed(distance: f32, delay: f32) -> Result<f32, String> {
    if !distance.is_finite() || distance <= 0.0 || !delay.is_finite() || delay <= 0.0 {
        return Err("distance and delay must be positive and finite".into());
    }
    Ok(distance / delay)
}

/// Effective yield pressure from the first sample above a threshold.
pub fn fit_yield(samples: &[f32], threshold: f32) -> Option<f32> {
    samples
        .iter()
        .copied()
        .find(|value| value.is_finite() && value.abs() > threshold)
        .map(f32::abs)
}

/// Impedance ratio from a calibrated reflection amplitude.
pub fn fit_impedance_ratio(reflection: Option<f32>) -> Option<f32> {
    let r = reflection?;
    if !r.is_finite() || !(0.0..1.0).contains(&r) {
        return None;
    }
    Some((1.0 + r) / (1.0 - r))
}

/// GPE phase-rate observation at a uniform density.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GpePhaseSample {
    pub density: f32,
    /// Phase rotation rate `mu`; positive in the adopted convention.
    pub phase_rate: f32,
}

/// Class prior for the saturable GPE nonlinearity.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GpePrior {
    pub g: f32,
    pub sigma: f32,
}

impl Default for GpePrior {
    fn default() -> Self {
        Self { g: 1.0, sigma: 0.0 }
    }
}

/// Recovered `g`/`sigma`; `None` means the data cannot identify that direction.
#[derive(Clone, Debug, PartialEq)]
pub struct GpeFit {
    pub g: Option<f32>,
    pub sigma: Option<f32>,
    pub prior: GpePrior,
    pub residual: f32,
    pub identified: Vec<String>,
    pub provenance: Origin,
}

/// Generate synthetic uniform-density phase-rate samples by stepping the GPE.
pub fn synthetic_phase_samples(
    g: f32,
    sigma: f32,
    densities: &[f32],
) -> Result<Vec<GpePhaseSample>, String> {
    if !g.is_finite() || g <= 0.0 {
        return Err("g must be positive and finite".into());
    }
    if !sigma.is_finite() || sigma < 0.0 {
        return Err("sigma must be finite and non-negative".into());
    }
    let mut samples = Vec::with_capacity(densities.len());
    for &density in densities {
        if !density.is_finite() || density <= 0.0 {
            return Err("density must be positive and finite".into());
        }
        let mut config = crate::gpe::GpeConfig::new([4, 4, 1], [0.5, 0.5, 0.5], 0.005, g)?;
        config.sigma = sigma;
        let mut field = crate::gpe::GpeField::new(config)?;
        let amplitude = density.sqrt();
        field.re.fill(amplitude);
        let steps = 20;
        for _ in 0..steps {
            field.step()?;
        }
        let time = steps as f32 * field.config.dt;
        let phase = field.im[0].atan2(field.re[0]);
        samples.push(GpePhaseSample {
            density,
            phase_rate: phase / time,
        });
    }
    Ok(samples)
}

/// Fit `mu = g n / (1 + sigma n)` from phase-rate samples.
///
/// The linear form `1/mu = 1/(g n) + sigma/g` identifies both parameters from
/// two distinct densities. Fewer than two distinct densities stay at the prior
/// and are reported as `None` + `Inferred`.
pub fn fit_gpe_nonlinearity(samples: &[GpePhaseSample], prior: GpePrior) -> Result<GpeFit, String> {
    if !prior.g.is_finite() || prior.g <= 0.0 || !prior.sigma.is_finite() || prior.sigma < 0.0 {
        return Err("GPE prior must be positive g and non-negative sigma".into());
    }
    for sample in samples {
        if !sample.density.is_finite() || sample.density <= 0.0 {
            return Err("sample density must be positive and finite".into());
        }
        if !sample.phase_rate.is_finite() || sample.phase_rate <= 0.0 {
            return Err("sample phase rate must be positive and finite".into());
        }
    }
    let prior_only = || GpeFit {
        g: None,
        sigma: None,
        prior,
        residual: 0.0,
        identified: Vec::new(),
        provenance: Origin::Inferred,
    };
    let mut densities: Vec<f32> = samples.iter().map(|s| s.density).collect();
    densities.sort_by(f32::total_cmp);
    densities.dedup_by(|a, b| (*a - *b).abs() < 1.0e-9);
    if densities.len() < 2 {
        return Ok(prior_only());
    }

    let count = samples.len() as f32;
    let xs: Vec<f32> = samples.iter().map(|s| 1.0 / s.density).collect();
    let ys: Vec<f32> = samples.iter().map(|s| 1.0 / s.phase_rate).collect();
    let mean_x = xs.iter().sum::<f32>() / count;
    let mean_y = ys.iter().sum::<f32>() / count;
    let mut numerator = 0.0;
    let mut denominator = 0.0;
    for (x, y) in xs.iter().zip(&ys) {
        numerator += (x - mean_x) * (y - mean_y);
        denominator += (x - mean_x) * (x - mean_x);
    }
    if denominator <= 1.0e-12 {
        return Ok(prior_only());
    }
    let slope = numerator / denominator;
    let intercept = mean_y - slope * mean_x;
    if !slope.is_finite() || slope <= 0.0 || !intercept.is_finite() || intercept < 0.0 {
        return Err("GPE fit produced a non-physical g/sigma".into());
    }
    let g = 1.0 / slope;
    let sigma = intercept / slope;
    let residual = samples
        .iter()
        .map(|sample| {
            let predicted = g * sample.density / (1.0 + sigma * sample.density);
            let error = predicted - sample.phase_rate;
            error * error
        })
        .sum::<f32>()
        / count;
    Ok(GpeFit {
        g: Some(g),
        sigma: Some(sigma),
        prior,
        residual,
        identified: vec!["g".into(), "sigma".into()],
        provenance: Origin::Inferred,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decay_recovers_damping_and_amplitude() {
        let truth_gamma = 1.5f32;
        let truth_a0 = 2.0f32;
        let samples: Vec<_> = (0..32)
            .map(|i| {
                let t = i as f32 * 0.05;
                DecaySample {
                    time: t,
                    amplitude: truth_a0 * (-truth_gamma * t).exp(),
                }
            })
            .collect();
        let (gamma, a0, residual) = fit_damping(&samples).unwrap();
        assert!((gamma - truth_gamma).abs() < 1.0e-4);
        assert!((a0 - truth_a0).abs() < 1.0e-4);
        assert!(residual < 1.0e-8);
    }

    #[test]
    fn wave_speed_is_arrival_time() {
        assert!((fit_wave_speed(10.0, 5.0).unwrap() - 2.0).abs() < 1.0e-6);
        assert!(fit_wave_speed(0.0, 1.0).is_err());
    }

    #[test]
    fn yield_is_the_first_exceedance() {
        assert_eq!(fit_yield(&[0.1, 0.5, 1.2, 2.0], 1.0), Some(1.2));
        assert_eq!(fit_yield(&[0.1, 0.2], 1.0), None);
    }

    #[test]
    fn impedance_ratio_needs_a_calibrated_reflection() {
        assert!((fit_impedance_ratio(Some(0.6)).unwrap() - 4.0).abs() < 1.0e-6);
        assert!(fit_impedance_ratio(None).is_none());
        assert!(fit_impedance_ratio(Some(1.0)).is_none());
    }

    #[test]
    fn result_defaults_to_inferred() {
        assert_eq!(FitResult::new().provenance, Origin::Inferred);
    }

    #[test]
    fn synthetic_harness_recovers_known_truth() {
        let event = synthetic_event();
        let fit = fit_synthetic(&event).unwrap();
        assert!((fit.wave_speed.unwrap() - 2.0).abs() < 1.0e-4);
        assert!((fit.damping.unwrap() - 1.5).abs() < 1.0e-4);
        assert_eq!(fit.yield_pressure, Some(1.2));
        assert!((fit.impedance_ratio.unwrap() - 4.0).abs() < 1.0e-4);
        assert!(fit.residual < 1.0e-8);
        assert_eq!(fit.provenance, Origin::Inferred);
    }

    #[test]
    fn fit_cache_reuses_the_bundle_hash() {
        let event = synthetic_event();
        let mut cache = FitCache::new();
        let first = cache.fit_or_get("bundle-a", &event).unwrap();
        let second = cache.fit_or_get("bundle-a", &event).unwrap();
        assert_eq!(first, second);
        assert_eq!(cache.len(), 1);
        cache.fit_or_get("bundle-b", &event).unwrap();
        assert_eq!(cache.len(), 2);
    }

    #[test]
    fn per_bundle_cost_is_measured() {
        let cost = measure_fit_cost(128).unwrap();
        assert_eq!(cost.bundles, 128);
        assert!(cost.cold_us > 0.0);
        assert!(cost.per_bundle_us > 0.0);
        assert!(cost.per_bundle_us.is_finite());
        println!(
            "fit cost: {} bundles, cold {:.1} us, warm {:.1} us, {:.2} us/bundle",
            cost.bundles, cost.cold_us, cost.warm_us, cost.per_bundle_us
        );
    }

    #[test]
    fn gpe_phase_samples_follow_the_model() {
        let samples = synthetic_phase_samples(1.2, 0.4, &[0.25, 0.5, 1.0, 2.0]).unwrap();
        for sample in &samples {
            let expected = 1.2 * sample.density / (1.0 + 0.4 * sample.density);
            assert!(
                (sample.phase_rate - expected).abs() < 1.0e-4,
                "{} vs {expected}",
                sample.phase_rate
            );
        }
    }

    #[test]
    fn gpe_fit_recovers_g_and_sigma() {
        let samples = synthetic_phase_samples(1.2, 0.4, &[0.25, 0.5, 1.0, 2.0]).unwrap();
        let fit = fit_gpe_nonlinearity(&samples, GpePrior::default()).unwrap();
        assert!((fit.g.unwrap() - 1.2).abs() < 1.0e-3);
        assert!((fit.sigma.unwrap() - 0.4).abs() < 1.0e-3);
        assert!(fit.residual < 1.0e-6);
        assert_eq!(fit.identified, vec!["g", "sigma"]);
        assert_eq!(fit.provenance, Origin::Inferred);
    }

    #[test]
    fn one_density_stays_at_the_prior() {
        let samples = synthetic_phase_samples(1.2, 0.4, &[1.0]).unwrap();
        let fit = fit_gpe_nonlinearity(&samples, GpePrior::default()).unwrap();
        assert!(fit.g.is_none());
        assert!(fit.sigma.is_none());
        assert_eq!(fit.prior, GpePrior::default());
        assert!(fit.identified.is_empty());
    }

    #[test]
    fn invalid_gpe_samples_are_refused() {
        let bad_density = [GpePhaseSample {
            density: 0.0,
            phase_rate: 1.0,
        }];
        assert!(fit_gpe_nonlinearity(&bad_density, GpePrior::default()).is_err());
        let bad_rate = [GpePhaseSample {
            density: 1.0,
            phase_rate: f32::NAN,
        }];
        assert!(fit_gpe_nonlinearity(&bad_rate, GpePrior::default()).is_err());
        let bad_prior = GpePrior {
            g: -1.0,
            sigma: 0.0,
        };
        assert!(fit_gpe_nonlinearity(&[], bad_prior).is_err());
    }
}
