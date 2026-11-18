//! Isolated diffuse GI probes and radiosity (T4.2).
//!
//! Two layers share one solver:
//!
//! - `RadiositySystem`: patches with supplied form factors, solved by
//!   Gauss-Seidel. The two-patch fixture has a closed-form reference.
//! - `solve_probes`: diffuse probes gather direct light with occlusion, then
//!   exchange one-bounce radiance through a row-normalized cosine/area kernel.
//!
//! Radiance discipline: `Observed` is only ever assigned from direct light.
//! Computed bounce is `Inferred`; a probe with no direct or indirect support is
//! `Unknown` and zero. This is a CPU reference, not an RTX or ray-tracing claim.

use serde::{Deserialize, Serialize};

use crate::optics::OpticalField;
use crate::provenance::Origin;

/// Smooth deterministic light flicker in `0.45..=1.0`.
///
/// Two value-noise bands: a slow drift and a faster shimmer. The result is a
/// scene-independent source relation, not a per-game animation.
pub fn flicker(seed: f32, time: f32) -> f32 {
    fn hash(value: f32) -> f32 {
        let scaled = (value * 12.9898).sin() * 43_758.547;
        scaled - scaled.floor()
    }
    fn noise(value: f32) -> f32 {
        let cell = value.floor();
        let fraction = value - cell;
        let eased = fraction * fraction * (3.0 - 2.0 * fraction);
        hash(cell) * (1.0 - eased) + hash(cell + 1.0) * eased
    }
    let base = time + seed * 17.0;
    let slow = noise(base * 0.55);
    let shimmer = noise(base * 1.7 + 3.1);
    (0.72 + 0.28 * (0.68 * slow + 0.32 * shimmer)).clamp(0.45, 1.0)
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Patch {
    pub id: u32,
    pub area: f32,
    pub albedo: f32,
    pub emission: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RadiositySystem {
    pub patches: Vec<Patch>,
    pub form_factors: Vec<Vec<f32>>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RadiositySolution {
    pub radiosity: Vec<f32>,
    pub residual: f32,
    pub iterations: usize,
}

impl RadiositySystem {
    pub fn validate(&self) -> Result<(), String> {
        let count = self.patches.len();
        if count == 0 {
            return Err("radiosity needs at least one patch".into());
        }
        if self.form_factors.len() != count
            || self.form_factors.iter().any(|row| row.len() != count)
        {
            return Err("form-factor matrix must be square".into());
        }
        for patch in &self.patches {
            if !patch.area.is_finite() || patch.area <= 0.0 {
                return Err(format!("patch {} area is invalid", patch.id));
            }
            if !patch.albedo.is_finite() || !(0.0..=1.0).contains(&patch.albedo) {
                return Err(format!("patch {} albedo must be in 0..=1", patch.id));
            }
            if !patch.emission.is_finite() || patch.emission < 0.0 {
                return Err(format!("patch {} emission is invalid", patch.id));
            }
        }
        for row in &self.form_factors {
            if row.iter().any(|value| !value.is_finite() || *value < 0.0) {
                return Err("form factors must be finite and non-negative".into());
            }
            let sum: f32 = row.iter().sum();
            if sum > 1.0 + 1.0e-4 {
                return Err(format!("form-factor row sums to {sum}, above 1"));
            }
        }
        Ok(())
    }

    /// Gauss-Seidel radiosity solve.
    pub fn solve(&self, iterations: usize, tolerance: f32) -> Result<RadiositySolution, String> {
        self.validate()?;
        if iterations == 0 || iterations > 10_000 {
            return Err("iterations must be in 1..=10,000".into());
        }
        if !tolerance.is_finite() || tolerance <= 0.0 {
            return Err("tolerance must be positive and finite".into());
        }
        let count = self.patches.len();
        let mut radiosity: Vec<f32> = self.patches.iter().map(|patch| patch.emission).collect();
        let mut residual = f32::INFINITY;
        let mut used = 0;
        for iteration in 0..iterations {
            let mut delta = 0.0f32;
            for index in 0..count {
                let incoming: f32 = (0..count)
                    .map(|other| self.form_factors[index][other] * radiosity[other])
                    .sum();
                let next = self.patches[index].emission + self.patches[index].albedo * incoming;
                delta = delta.max((next - radiosity[index]).abs());
                radiosity[index] = next;
            }
            residual = delta;
            used = iteration + 1;
            if delta <= tolerance {
                break;
            }
        }
        Ok(RadiositySolution {
            radiosity,
            residual,
            iterations: used,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Probe {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub area: f32,
    pub albedo: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PointLight {
    pub position: [f32; 3],
    pub intensity: f32,
    /// Hard support radius; probes outside it receive no direct light.
    pub range: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct GiAabb {
    pub min: [f32; 3],
    pub max: [f32; 3],
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RadianceSample {
    pub direct: f32,
    pub indirect: f32,
    pub total: f32,
    pub origin: Origin,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ProbeSolution {
    pub samples: Vec<RadianceSample>,
    pub coupling: Vec<Vec<f32>>,
    pub residual: f32,
    pub iterations: usize,
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn length(vector: [f32; 3]) -> f32 {
    dot(vector, vector).sqrt()
}

fn normalize(vector: [f32; 3], label: &str) -> Result<[f32; 3], String> {
    let magnitude = length(vector);
    if !magnitude.is_finite() || magnitude <= 1.0e-9 {
        return Err(format!("{label} must be finite and non-zero"));
    }
    Ok([
        vector[0] / magnitude,
        vector[1] / magnitude,
        vector[2] / magnitude,
    ])
}

fn validate_scene(
    probes: &[Probe],
    lights: &[PointLight],
    occluders: &[GiAabb],
) -> Result<Vec<[f32; 3]>, String> {
    if probes.is_empty() {
        return Err("probe solve needs at least one probe".into());
    }
    let mut normals = Vec::with_capacity(probes.len());
    for probe in probes {
        if !probe.position.iter().all(|value| value.is_finite()) {
            return Err("probe position must be finite".into());
        }
        normals.push(normalize(probe.normal, "probe normal")?);
        if !probe.area.is_finite() || probe.area <= 0.0 {
            return Err("probe area must be positive and finite".into());
        }
        if !probe.albedo.is_finite() || !(0.0..=1.0).contains(&probe.albedo) {
            return Err("probe albedo must be in 0..=1".into());
        }
    }
    for light in lights {
        if !light.position.iter().all(|value| value.is_finite())
            || !light.intensity.is_finite()
            || light.intensity < 0.0
            || !light.range.is_finite()
            || light.range <= 0.0
        {
            return Err("point light is invalid".into());
        }
    }
    for occluder in occluders {
        if !occluder
            .min
            .iter()
            .chain(occluder.max.iter())
            .all(|value| value.is_finite())
            || (0..3).any(|axis| occluder.min[axis] > occluder.max[axis])
        {
            return Err("occluder bounds are invalid".into());
        }
    }
    Ok(normals)
}

fn segment_blocked(a: [f32; 3], b: [f32; 3], occluders: &[GiAabb]) -> bool {
    let direction = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let distance = length(direction);
    if distance <= 1.0e-9 {
        return false;
    }
    let inverse = [1.0 / direction[0], 1.0 / direction[1], 1.0 / direction[2]];
    for occluder in occluders {
        let mut near = 1.0e-4f32;
        let mut far: f32 = 1.0 - 1.0e-4;
        let mut blocked = true;
        for axis in 0..3 {
            if direction[axis].abs() <= 1.0e-9 {
                if a[axis] < occluder.min[axis] || a[axis] > occluder.max[axis] {
                    blocked = false;
                    break;
                }
                continue;
            }
            let mut t0 = (occluder.min[axis] - a[axis]) * inverse[axis];
            let mut t1 = (occluder.max[axis] - a[axis]) * inverse[axis];
            if t0 > t1 {
                std::mem::swap(&mut t0, &mut t1);
            }
            near = near.max(t0);
            far = far.min(t1);
            if near > far {
                blocked = false;
                break;
            }
        }
        if blocked && far > near {
            return true;
        }
    }
    false
}

/// Direct observed radiance for each probe.
pub fn direct_radiance(
    probes: &[Probe],
    lights: &[PointLight],
    occluders: &[GiAabb],
) -> Result<Vec<f32>, String> {
    let normals = validate_scene(probes, lights, occluders)?;
    let mut direct = Vec::with_capacity(probes.len());
    for (probe, normal) in probes.iter().zip(&normals) {
        let mut value = 0.0f32;
        for light in lights {
            let offset = [
                light.position[0] - probe.position[0],
                light.position[1] - probe.position[1],
                light.position[2] - probe.position[2],
            ];
            let distance = length(offset);
            if distance <= 1.0e-6 || distance > light.range {
                continue;
            }
            let direction = [
                offset[0] / distance,
                offset[1] / distance,
                offset[2] / distance,
            ];
            let cosine = dot(*normal, direction).max(0.0);
            if cosine <= 0.0 {
                continue;
            }
            if segment_blocked(probe.position, light.position, occluders) {
                continue;
            }
            value += light.intensity * cosine / (4.0 * std::f32::consts::PI * distance * distance);
        }
        direct.push(value);
    }
    Ok(direct)
}

/// Row-normalized cosine/area coupling for one diffuse bounce.
pub fn probe_coupling(probes: &[Probe], occluders: &[GiAabb]) -> Result<Vec<Vec<f32>>, String> {
    let normals = validate_scene(probes, &[], occluders)?;
    let count = probes.len();
    let mut coupling = vec![vec![0.0f32; count]; count];
    for i in 0..count {
        let mut row_sum = 0.0f32;
        for j in 0..count {
            if i == j {
                continue;
            }
            let offset = [
                probes[j].position[0] - probes[i].position[0],
                probes[j].position[1] - probes[i].position[1],
                probes[j].position[2] - probes[i].position[2],
            ];
            let distance2 = dot(offset, offset);
            if distance2 <= 1.0e-12 {
                continue;
            }
            let distance = distance2.sqrt();
            let direction = [
                offset[0] / distance,
                offset[1] / distance,
                offset[2] / distance,
            ];
            let cosine_i = dot(normals[i], direction).max(0.0);
            let cosine_j = dot(normals[j], [-direction[0], -direction[1], -direction[2]]).max(0.0);
            if cosine_i <= 0.0 || cosine_j <= 0.0 {
                continue;
            }
            if segment_blocked(probes[i].position, probes[j].position, occluders) {
                continue;
            }
            let value = cosine_i * cosine_j * probes[j].area / (std::f32::consts::PI * distance2);
            coupling[i][j] = value;
            row_sum += value;
        }
        if row_sum > 0.0 {
            for value in &mut coupling[i] {
                *value /= row_sum;
            }
        }
    }
    Ok(coupling)
}

/// Solve direct plus one-bounce diffuse probe radiance.
pub fn solve_probes(
    probes: &[Probe],
    lights: &[PointLight],
    occluders: &[GiAabb],
    iterations: usize,
    tolerance: f32,
) -> Result<ProbeSolution, String> {
    if iterations == 0 || iterations > 10_000 {
        return Err("iterations must be in 1..=10,000".into());
    }
    if !tolerance.is_finite() || tolerance <= 0.0 {
        return Err("tolerance must be positive and finite".into());
    }
    let direct = direct_radiance(probes, lights, occluders)?;
    let coupling = probe_coupling(probes, occluders)?;
    let count = probes.len();
    let mut total = direct.clone();
    let mut residual = f32::INFINITY;
    let mut used = 0;
    for iteration in 0..iterations {
        let mut delta = 0.0f32;
        for index in 0..count {
            let incoming: f32 = (0..count)
                .map(|other| coupling[index][other] * total[other])
                .sum();
            let next = direct[index] + probes[index].albedo * incoming;
            delta = delta.max((next - total[index]).abs());
            total[index] = next;
        }
        residual = delta;
        used = iteration + 1;
        if delta <= tolerance {
            break;
        }
    }
    let samples = direct
        .iter()
        .zip(&total)
        .map(|(direct, total)| {
            let indirect = (total - direct).max(0.0);
            let origin = if *direct > 1.0e-12 {
                Origin::Observed
            } else if indirect > 1.0e-12 {
                Origin::Inferred
            } else {
                Origin::Unknown
            };
            RadianceSample {
                direct: *direct,
                indirect,
                total: *total,
                origin,
            }
        })
        .collect();
    Ok(ProbeSolution {
        samples,
        coupling,
        residual,
        iterations: used,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn patch(id: u32, albedo: f32, emission: f32) -> Patch {
        Patch {
            id,
            area: 1.0,
            albedo,
            emission,
        }
    }

    fn probe(position: [f32; 3], normal: [f32; 3]) -> Probe {
        Probe {
            position,
            normal,
            area: 1.0,
            albedo: 0.8,
        }
    }

    fn light(position: [f32; 3], intensity: f32, range: f32) -> PointLight {
        PointLight {
            position,
            intensity,
            range,
        }
    }

    fn dense_solve(matrix: &[Vec<f64>], rhs: &[f64]) -> Vec<f64> {
        let count = matrix.len();
        let mut a = matrix.to_vec();
        let mut b = rhs.to_vec();
        for column in 0..count {
            let pivot = (column..count)
                .max_by(|&i, &j| a[i][column].abs().total_cmp(&a[j][column].abs()))
                .unwrap();
            a.swap(column, pivot);
            b.swap(column, pivot);
            let diagonal = a[column][column];
            for value in &mut a[column][column..] {
                *value /= diagonal;
            }
            b[column] /= diagonal;
            for row in 0..count {
                if row != column {
                    let factor = a[row][column];
                    if factor != 0.0 {
                        for index in column..count {
                            a[row][index] -= factor * a[column][index];
                        }
                        b[row] -= factor * b[column];
                    }
                }
            }
        }
        b
    }

    #[test]
    fn two_patch_radiosity_matches_the_closed_form() {
        let system = RadiositySystem {
            patches: vec![patch(0, 0.6, 1.0), patch(1, 0.4, 0.5)],
            form_factors: vec![vec![0.0, 1.0], vec![1.0, 0.0]],
        };
        let solution = system.solve(256, 1.0e-12).unwrap();
        let denominator = 1.0 - 0.6 * 0.4;
        let b1 = (1.0 + 0.6 * 0.5) / denominator;
        let b2 = (0.5 + 0.4 * 1.0) / denominator;
        assert!((solution.radiosity[0] - b1).abs() < 1.0e-5);
        assert!((solution.radiosity[1] - b2).abs() < 1.0e-5);
        assert!(solution.residual <= 1.0e-6);
    }

    #[test]
    fn radiosity_rejects_energy_gain() {
        let system = RadiositySystem {
            patches: vec![patch(0, 0.5, 1.0), patch(1, 0.5, 0.0)],
            form_factors: vec![vec![0.0, 1.2], vec![1.0, 0.0]],
        };
        assert!(system.solve(8, 1.0e-6).is_err());
    }

    #[test]
    fn direct_probe_matches_inverse_square() {
        let probes = [probe([0.0, 0.0, 0.0], [0.0, 0.0, 1.0])];
        let lights = [light([0.0, 0.0, 3.0], 12.0, 100.0)];
        let direct = direct_radiance(&probes, &lights, &[]).unwrap();
        let expected = 12.0 / (4.0 * std::f32::consts::PI * 9.0);
        assert!((direct[0] - expected).abs() < 1.0e-6);
        let solution = solve_probes(&probes, &lights, &[], 8, 1.0e-9).unwrap();
        assert_eq!(solution.samples[0].origin, Origin::Observed);
    }

    #[test]
    fn occluded_probe_is_unknown_not_invented() {
        let probes = [probe([0.0, 0.0, 5.0], [0.0, 0.0, -1.0])];
        let lights = [light([0.0, 0.0, 0.0], 10.0, 100.0)];
        let wall = [GiAabb {
            min: [-2.0, -2.0, 2.0],
            max: [2.0, 2.0, 3.0],
        }];
        let solution = solve_probes(&probes, &lights, &wall, 8, 1.0e-9).unwrap();
        assert_eq!(solution.samples[0].direct, 0.0);
        assert_eq!(solution.samples[0].total, 0.0);
        assert_eq!(solution.samples[0].origin, Origin::Unknown);
    }

    #[test]
    fn bounce_is_inferred_and_matches_the_dense_solve() {
        let mut probes = vec![probe([4.0, 0.0, 0.0], [-1.0, 0.0, 0.0])];
        for step in 1..4 {
            let angle = std::f32::consts::TAU * step as f32 / 4.0;
            probes.push(probe(
                [4.0 * angle.cos(), 4.0 * angle.sin(), 0.0],
                [-angle.cos(), -angle.sin(), 0.0],
            ));
        }
        let lights = [light([3.5, 0.0, 0.0], 6.0, 1.0)];
        let solution = solve_probes(&probes, &lights, &[], 512, 1.0e-10).unwrap();
        assert_eq!(solution.samples[0].origin, Origin::Observed);
        assert!(
            solution.samples[1..]
                .iter()
                .all(|sample| sample.direct == 0.0 && sample.origin == Origin::Inferred),
            "bounce-only probes must be Inferred"
        );

        let count = probes.len();
        let mut matrix = vec![vec![0.0f64; count]; count];
        for i in 0..count {
            matrix[i][i] = 1.0;
            for j in 0..count {
                matrix[i][j] -= f64::from(probes[i].albedo) * f64::from(solution.coupling[i][j]);
            }
        }
        let rhs: Vec<f64> = solution
            .samples
            .iter()
            .map(|sample| f64::from(sample.direct))
            .collect();
        let reference = dense_solve(&matrix, &rhs);
        for (sample, expected) in solution.samples.iter().zip(&reference) {
            assert!(
                (f64::from(sample.total) - expected).abs() < 1.0e-5,
                "{} vs {expected}",
                sample.total
            );
        }
        assert!(
            solution
                .samples
                .iter()
                .all(|sample| { sample.origin != Origin::Observed || sample.direct > 0.0 })
        );
    }

    #[test]
    fn probe_cost_stays_under_budget() {
        let mut probes = Vec::with_capacity(256);
        for index in 0..256 {
            let angle = std::f32::consts::TAU * index as f32 / 256.0;
            probes.push(probe(
                [8.0 * angle.cos(), 8.0 * angle.sin(), 0.0],
                [-angle.cos(), -angle.sin(), 0.0],
            ));
        }
        let lights = [light([0.0, 0.0, 4.0], 20.0, 100.0)];
        let mut samples = Vec::with_capacity(20);
        for _ in 0..20 {
            let start = std::time::Instant::now();
            let solution = solve_probes(&probes, &lights, &[], 8, 1.0e-6).unwrap();
            std::hint::black_box(&solution);
            samples.push(start.elapsed().as_secs_f64() * 1000.0);
        }
        samples.sort_by(f64::total_cmp);
        let p95 = samples[((samples.len() - 1) as f64 * 0.95).round() as usize];
        assert!(p95 < 10.0, "256-probe solve p95 {p95:.3} ms");
    }

    #[test]
    fn invalid_gi_inputs_are_refused() {
        assert!(
            RadiositySystem {
                patches: vec![],
                form_factors: vec![],
            }
            .solve(8, 1.0e-6)
            .is_err()
        );
        assert!(
            RadiositySystem {
                patches: vec![patch(0, 1.2, 0.0)],
                form_factors: vec![vec![0.0]],
            }
            .solve(8, 1.0e-6)
            .is_err()
        );
        let mut bad = probe([0.0; 3], [0.0; 3]);
        assert!(direct_radiance(&[bad], &[], &[]).is_err());
        bad = probe([0.0; 3], [0.0, 0.0, 1.0]);
        assert!(solve_probes(&[bad], &[light([0.0; 3], 1.0, 0.0)], &[], 8, 1.0e-6).is_err());
    }
}

/// Colored point light for baked probe volumes.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ColoredLight {
    pub position: [f32; 3],
    pub color: [f32; 3],
    pub intensity: f32,
    /// Spot direction from the light. Ignored when `outer_cos <= -0.999`.
    pub direction: [f32; 3],
    pub outer_cos: f32,
    pub inner_cos: f32,
}

impl ColoredLight {
    pub fn spot_factor(&self, p: [f32; 3]) -> f32 {
        if self.outer_cos <= -0.999 {
            return 1.0;
        }
        let offset = [
            p[0] - self.position[0],
            p[1] - self.position[1],
            p[2] - self.position[2],
        ];
        let distance =
            (offset[0] * offset[0] + offset[1] * offset[1] + offset[2] * offset[2]).sqrt();
        let direction = (self.direction[0] * self.direction[0]
            + self.direction[1] * self.direction[1]
            + self.direction[2] * self.direction[2])
            .sqrt();
        if distance <= 1.0e-6 || direction <= 1.0e-6 {
            return 0.0;
        }
        let cosine = (offset[0] * self.direction[0]
            + offset[1] * self.direction[1]
            + offset[2] * self.direction[2])
            / (distance * direction);
        let inner = self.inner_cos.max(self.outer_cos + 1.0e-4);
        let t = ((cosine - self.outer_cos) / (inner - self.outer_cos)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    }
}

/// Baked RGB irradiance probe volume for room/global illumination.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ProbeVolume {
    pub dims: [usize; 3],
    pub min: [f32; 3],
    pub max: [f32; 3],
    pub rgb: Vec<[f32; 3]>,
}

impl ProbeVolume {
    pub fn bake(
        min: [f32; 3],
        max: [f32; 3],
        dims: [usize; 3],
        lights: &[ColoredLight],
    ) -> Result<Self, String> {
        Self::bake_with_optics(min, max, dims, lights, None)
    }

    /// Bake direct probes through an optional colored optical medium.
    ///
    /// The same Beer-Lambert transport that shades a surface also attenuates
    /// the probe gather, so ambient and direct light agree about the medium.
    pub fn bake_with_optics(
        min: [f32; 3],
        max: [f32; 3],
        dims: [usize; 3],
        lights: &[ColoredLight],
        optics: Option<&OpticalField>,
    ) -> Result<Self, String> {
        Self::bake_with_transport(min, max, dims, lights, |p, light| {
            optics.map_or([1.0f32; 3], |field| field.transmittance(p, light, 8))
        })
    }

    /// Bake direct probes through an arbitrary transport law.
    ///
    /// `transport(from, to)` returns the RGB factor reaching `to` from `from`.
    /// The renderer passes its structural shadow query here so the probe volume
    /// and the direct-light pass use one occlusion law.
    pub fn bake_with_transport<F>(
        min: [f32; 3],
        max: [f32; 3],
        dims: [usize; 3],
        lights: &[ColoredLight],
        transport: F,
    ) -> Result<Self, String>
    where
        F: Fn([f32; 3], [f32; 3]) -> [f32; 3],
    {
        if !min.iter().chain(max.iter()).all(|value| value.is_finite())
            || (0..3).any(|axis| min[axis] >= max[axis])
        {
            return Err("probe volume bounds must be finite and min < max".into());
        }
        if dims.contains(&0) || dims.iter().any(|size| *size > 64) {
            return Err("probe volume dims must be in 1..=64".into());
        }
        for light in lights {
            if !light
                .position
                .iter()
                .chain(light.color.iter())
                .all(|value| value.is_finite())
                || !light.intensity.is_finite()
                || light.intensity < 0.0
                || light.color.iter().any(|value| *value < 0.0)
            {
                return Err("probe light is invalid".into());
            }
        }
        let count = dims[0] * dims[1] * dims[2];
        let mut rgb = vec![[0.0f32; 3]; count];
        for z in 0..dims[2] {
            for y in 0..dims[1] {
                for x in 0..dims[0] {
                    let p = [
                        min[0] + (x as f32 + 0.5) / dims[0] as f32 * (max[0] - min[0]),
                        min[1] + (y as f32 + 0.5) / dims[1] as f32 * (max[1] - min[1]),
                        min[2] + (z as f32 + 0.5) / dims[2] as f32 * (max[2] - min[2]),
                    ];
                    let mut value = [0.0f32; 3];
                    for light in lights {
                        let offset = [
                            light.position[0] - p[0],
                            light.position[1] - p[1],
                            light.position[2] - p[2],
                        ];
                        let distance2 =
                            offset[0] * offset[0] + offset[1] * offset[1] + offset[2] * offset[2];
                        let attenuation = 1.0 / (0.6 + distance2);
                        let transmission = transport(p, light.position);
                        let spot = light.spot_factor(p);
                        for channel in 0..3 {
                            value[channel] += light.color[channel]
                                * light.intensity
                                * attenuation
                                * transmission[channel]
                                * spot;
                        }
                    }
                    rgb[(z * dims[1] + y) * dims[0] + x] = value;
                }
            }
        }
        // One diffuse bounce: a 3x3x3 blur approximates inter-reflection.
        let mut blurred = rgb.clone();
        for z in 0..dims[2] {
            for y in 0..dims[1] {
                for x in 0..dims[0] {
                    let mut sum = [0.0f32; 3];
                    let mut weight = 0.0f32;
                    for dz in -1..=1 {
                        for dy in -1..=1 {
                            for dx in -1..=1 {
                                let nx = x as isize + dx;
                                let ny = y as isize + dy;
                                let nz = z as isize + dz;
                                if nx < 0
                                    || ny < 0
                                    || nz < 0
                                    || nx >= dims[0] as isize
                                    || ny >= dims[1] as isize
                                    || nz >= dims[2] as isize
                                {
                                    continue;
                                }
                                let neighbor = rgb
                                    [(nz as usize * dims[1] + ny as usize) * dims[0] + nx as usize];
                                for channel in 0..3 {
                                    sum[channel] += neighbor[channel];
                                }
                                weight += 1.0;
                            }
                        }
                    }
                    let index = (z * dims[1] + y) * dims[0] + x;
                    for channel in 0..3 {
                        blurred[index][channel] =
                            rgb[index][channel] * 0.55 + (sum[channel] / weight.max(1.0)) * 0.45;
                    }
                }
            }
        }
        Ok(Self {
            dims,
            min,
            max,
            rgb: blurred,
        })
    }

    pub fn energy(&self) -> f64 {
        self.rgb
            .iter()
            .map(|value| f64::from(value[0] + value[1] + value[2]))
            .sum()
    }

    /// RGBA8 encoding; `scale` is the value that maps to full intensity.
    pub fn bytes(&self, scale: f32) -> Result<Vec<u8>, String> {
        if !scale.is_finite() || scale <= 0.0 {
            return Err("probe volume scale must be positive and finite".into());
        }
        let mut bytes = Vec::with_capacity(self.rgb.len() * 4);
        for value in &self.rgb {
            for channel in &value[..3] {
                let normalized = (channel / scale).clamp(0.0, 1.0);
                bytes.push((normalized * 255.0).round() as u8);
            }
            bytes.push(255);
        }
        Ok(bytes)
    }
}

#[cfg(test)]
mod probe_volume_tests {
    use super::*;

    fn lights() -> [ColoredLight; 2] {
        [
            ColoredLight {
                position: [-6.6, 3.0, 19.7],
                color: [1.0, 0.55, 0.2],
                intensity: 16.0,
                direction: [0.0; 3],
                outer_cos: -1.0,
                inner_cos: -1.0,
            },
            ColoredLight {
                position: [6.6, 3.0, 19.7],
                color: [1.0, 0.55, 0.2],
                intensity: 16.0,
                direction: [0.0; 3],
                outer_cos: -1.0,
                inner_cos: -1.0,
            },
        ]
    }

    #[test]
    fn probe_volume_bakes_and_encodes() {
        let volume =
            ProbeVolume::bake([-8.0, 0.0, -2.0], [8.0, 5.0, 20.0], [12, 6, 16], &lights()).unwrap();
        assert_eq!(volume.rgb.len(), 12 * 6 * 16);
        assert!(volume.energy() > 0.0);
        let bytes = volume.bytes(8.0).unwrap();
        assert_eq!(bytes.len(), volume.rgb.len() * 4);
        assert!(bytes.as_chunks::<4>().0.iter().any(|pixel| pixel[0] > 0));
        let again =
            ProbeVolume::bake([-8.0, 0.0, -2.0], [8.0, 5.0, 20.0], [12, 6, 16], &lights()).unwrap();
        assert_eq!(volume, again);
    }

    #[test]
    fn empty_lights_are_dark_and_invalid_inputs_are_refused() {
        let dark = ProbeVolume::bake([0.0; 3], [1.0; 3], [4, 4, 4], &[]).unwrap();
        assert_eq!(dark.energy(), 0.0);
        assert!(ProbeVolume::bake([0.0; 3], [0.0; 3], [4, 4, 4], &[]).is_err());
        assert!(ProbeVolume::bake([0.0; 3], [1.0; 3], [0, 4, 4], &[]).is_err());
        assert!(
            ProbeVolume::bake([0.0; 3], [1.0; 3], [4, 4, 4], &[])
                .unwrap()
                .bytes(0.0)
                .is_err()
        );
    }

    #[test]
    fn flicker_is_bounded_smooth_and_deterministic() {
        let mut previous = flicker(0.25, 0.0);
        assert!((0.45..=1.0).contains(&previous));
        assert_eq!(previous, flicker(0.25, 0.0));
        let mut low = previous;
        let mut high = previous;
        for step in 1..2400 {
            let value = flicker(0.25, step as f32 / 120.0);
            assert!((0.45..=1.0).contains(&value), "flicker {value}");
            assert!(
                (value - previous).abs() < 0.05,
                "flicker jump {}",
                (value - previous).abs()
            );
            low = low.min(value);
            high = high.max(value);
            previous = value;
        }
        assert!(high - low > 0.1, "flicker did not vary: {low}..{high}");
    }

    #[test]
    fn spot_light_has_a_cone_and_omni_is_isotropic() {
        let spot = ColoredLight {
            position: [0.0, 0.0, 0.0],
            color: [1.0; 3],
            intensity: 1.0,
            direction: [0.0, 0.0, -1.0],
            outer_cos: 0.5,
            inner_cos: 0.8,
        };
        assert!(spot.spot_factor([0.0, 0.0, -1.0]) > 0.9);
        assert_eq!(spot.spot_factor([0.0, 0.0, 1.0]), 0.0);
        let omni = ColoredLight {
            direction: [0.0; 3],
            outer_cos: -1.0,
            inner_cos: -1.0,
            ..spot
        };
        assert_eq!(omni.spot_factor([0.0, 0.0, 1.0]), 1.0);
    }

    #[test]
    fn probe_bake_transports_through_a_colored_medium() {
        let lights = [ColoredLight {
            position: [0.0, 1.5, 15.0],
            color: [1.0; 3],
            intensity: 16.0,
            direction: [0.0; 3],
            outer_cos: -1.0,
            inner_cos: -1.0,
        }];
        let min = [-0.5, 1.0, 10.5];
        let max = [0.5, 2.0, 11.5];
        let dims = [2, 2, 2];
        let clear = ProbeVolume::bake(min, max, dims, &lights).unwrap();
        let mut optics =
            OpticalField::new([-1.5, 0.5, 11.5], [1.5, 2.5, 14.5], [24, 12, 24]).unwrap();
        optics
            .stamp_sphere([0.0, 1.5, 13.0], 0.8, [4.0, 0.2, 0.2], 1.0, None)
            .unwrap();
        let colored =
            ProbeVolume::bake_with_optics(min, max, dims, &lights, Some(&optics)).unwrap();
        let sum = |volume: &ProbeVolume, channel: usize| {
            volume.rgb.iter().map(|value| value[channel]).sum::<f32>()
        };
        let red = sum(&colored, 0) / sum(&clear, 0).max(1.0e-6);
        let green = sum(&colored, 1) / sum(&clear, 1).max(1.0e-6);
        assert!(red < 0.1, "red transmission {red}");
        assert!(green > 0.5, "green transmission {green}");
        assert!(red < green * 0.25, "probe gather is not colored");
    }
}
