//! Complex GPE/Madelung reference field.
//!
//! One complex scalar field carries both the acoustic (density/phase) and the
//! coherent-projectile (soliton) regimes:
//!
//! ```text
//! i dpsi/dt = -1/2 lap(psi) + V psi + g |psi|^2 / (1 + sigma |psi|^2) psi
//! ```
//!
//! The nonlinear term comes from a potential, not a gain: it is conservative in
//! the Hamiltonian. `sigma > 0` saturates the nonlinearity and stabilizes 2D
//! localized solitons. The acoustic `p/v` system is the hydrodynamic (Madelung)
//! reading of the same field. This is the adopted primary local continuum
//! (`docs/dzogplan.md` §3.8); it is still a CPU reference, not a GPU pipeline.

use serde::{Deserialize, Serialize};

/// GPE reference configuration.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct GpeConfig {
    pub dims: [usize; 3],
    pub dx: [f32; 3],
    pub dt: f32,
    /// Cubic nonlinear strength. Positive is focusing.
    pub g: f32,
    /// Saturation: `g |psi|^2 / (1 + sigma |psi|^2)`.
    pub sigma: f32,
    pub periodic: bool,
    /// Fraction of the explicit RK4 stability bound.
    pub safety: f32,
}

impl Default for GpeConfig {
    fn default() -> Self {
        Self {
            dims: [128, 128, 1],
            dx: [0.5, 0.5, 0.5],
            dt: 0.01,
            g: 1.0,
            sigma: 0.0,
            periodic: true,
            safety: 0.5,
        }
    }
}

impl GpeConfig {
    pub fn new(dims: [usize; 3], dx: [f32; 3], dt: f32, g: f32) -> Result<Self, String> {
        let config = Self {
            dims,
            dx,
            dt,
            g,
            ..Self::default()
        };
        config.validate()?;
        Ok(config)
    }

    pub fn validate(&self) -> Result<(), String> {
        for axis in 0..3 {
            if self.dims[axis] == 0 {
                return Err(format!("dims[{axis}] is zero"));
            }
            if !self.dx[axis].is_finite() || self.dx[axis] <= 0.0 {
                return Err(format!("dx[{axis}] must be positive and finite"));
            }
        }
        if !self.dt.is_finite() || self.dt <= 0.0 {
            return Err("dt must be positive and finite".into());
        }
        for (name, value) in [("g", self.g), ("sigma", self.sigma)] {
            if !value.is_finite() || value < 0.0 {
                return Err(format!("{name} must be finite and non-negative"));
            }
        }
        if !self.safety.is_finite() || !(0.0..=1.0).contains(&self.safety) {
            return Err("safety must be finite and in (0, 1]".into());
        }
        if self.dt > self.stable_dt() {
            return Err(format!(
                "dt {} exceeds the RK4 stability bound {}",
                self.dt,
                self.stable_dt()
            ));
        }
        Ok(())
    }

    /// RK4 imaginary-axis limit `2*sqrt(2)` over the largest Laplacian mode.
    ///
    /// The largest eigenvalue is `2 * sum(dx^-2)`; `2*sqrt(2) / 2 = sqrt(2)`,
    /// reduced to `1.4` for margin.
    pub fn stable_dt(&self) -> f32 {
        let mut sum = 0.0;
        for axis in 0..3 {
            if self.dims[axis] > 1 {
                sum += 1.0 / (self.dx[axis] * self.dx[axis]);
            }
        }
        if sum <= 0.0 {
            return f32::INFINITY;
        }
        self.safety * 1.4 / sum
    }

    pub fn cell_volume(&self) -> f32 {
        let mut volume = 1.0;
        for axis in 0..3 {
            if self.dims[axis] > 1 {
                volume *= self.dx[axis];
            }
        }
        volume
    }
}

/// Complex field `psi = re + i im` with an optional real potential.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GpeField {
    pub config: GpeConfig,
    pub re: Vec<f32>,
    pub im: Vec<f32>,
    /// External potential `V(x)`; zero means free space.
    pub potential: Vec<f32>,
}

impl GpeField {
    pub fn new(config: GpeConfig) -> Result<Self, String> {
        config.validate()?;
        let len = config.dims[0] * config.dims[1] * config.dims[2];
        Ok(Self {
            re: vec![0.0; len],
            im: vec![0.0; len],
            potential: vec![0.0; len],
            config,
        })
    }

    pub fn len(&self) -> usize {
        self.re.len()
    }

    pub fn validate(&self) -> Result<(), String> {
        self.config.validate()?;
        if self.re.len() != self.len()
            || self.im.len() != self.len()
            || self.potential.len() != self.len()
        {
            return Err("GPE channel lengths disagree with the config".into());
        }
        if self
            .re
            .iter()
            .chain(&self.im)
            .chain(&self.potential)
            .any(|value| !value.is_finite())
        {
            return Err("GPE state contains a non-finite value".into());
        }
        Ok(())
    }

    pub fn is_empty(&self) -> bool {
        self.re.is_empty()
    }

    pub fn index(&self, x: usize, y: usize, z: usize) -> usize {
        x + self.config.dims[0] * (y + self.config.dims[1] * z)
    }

    pub fn coords(&self, index: usize) -> (usize, usize, usize) {
        let nx = self.config.dims[0];
        let ny = self.config.dims[1];
        (index % nx, (index / nx) % ny, index / (nx * ny))
    }

    /// Neighbor along `axis` without recomputing all three coordinates.
    pub fn neighbor(&self, index: usize, axis: usize, step: isize) -> usize {
        let dims = self.config.dims;
        let stride = match axis {
            0 => 1,
            1 => dims[0],
            _ => dims[0] * dims[1],
        };
        let dim = dims[axis];
        let coord = (index / stride) % dim;
        let next = if self.config.periodic {
            (coord as isize + step).rem_euclid(dim as isize) as usize
        } else {
            (coord as isize + step).clamp(0, dim as isize - 1) as usize
        };
        (index as isize + (next as isize - coord as isize) * stride as isize) as usize
    }

    /// Three-point Laplacian on the active axes, with the same wrap/clamp rule.
    fn laplacian(&self, values: &[f32], index: usize) -> f32 {
        let dims = self.config.dims;
        let mut lap = 0.0;
        let mut stride = 1;
        for axis in 0..3 {
            let dim = dims[axis];
            if dim > 1 {
                let coord = (index / stride) % dim;
                let left = match (coord, self.config.periodic) {
                    (0, true) => dim - 1,
                    (0, false) => 0,
                    (c, _) => c - 1,
                };
                let right = match (coord + 1, self.config.periodic) {
                    (c, true) if c == dim => 0,
                    (c, false) if c == dim => dim - 1,
                    (c, _) => c,
                };
                let li =
                    (index as isize + (left as isize - coord as isize) * stride as isize) as usize;
                let ri =
                    (index as isize + (right as isize - coord as isize) * stride as isize) as usize;
                let dx = self.config.dx[axis];
                lap += (values[li] + values[ri] - 2.0 * values[index]) / (dx * dx);
            }
            stride *= dim;
        }
        lap
    }

    fn nonlinear(&self, density: f32) -> f32 {
        // Focusing: enters the equation as `-g |psi|^2 psi`.
        -self.config.g * density / (1.0 + self.config.sigma * density)
    }

    /// Nonlinear potential energy `W(n) = integral_0^n f(s) ds` per cell.
    fn nonlinear_energy(&self, density: f32) -> f32 {
        if self.config.sigma > 0.0 {
            let sigma = self.config.sigma;
            -self.config.g / (sigma * sigma) * (sigma * density - (1.0 + sigma * density).ln())
        } else {
            -0.5 * self.config.g * density * density
        }
    }

    pub fn set(&mut self, index: usize, re: f32, im: f32) {
        self.re[index] = re;
        self.im[index] = im;
    }

    /// A Gaussian packet `A exp(-r^2 / (2 sigma^2))` at `center`.
    pub fn gaussian(&mut self, center: [f32; 3], sigma: f32, amplitude: f32) {
        for index in 0..self.len() {
            let (x, y, z) = self.coords(index);
            let p = [x as f32, y as f32, z as f32];
            let mut r2 = 0.0;
            for axis in 0..3 {
                if self.config.dims[axis] > 1 {
                    let d = p[axis] * self.config.dx[axis] - center[axis];
                    r2 += d * d;
                }
            }
            self.re[index] = amplitude * (-r2 / (2.0 * sigma * sigma)).exp();
            self.im[index] = 0.0;
        }
    }

    /// Galilean boost `psi -> psi exp(i k . x)`, giving velocity `k`.
    pub fn boost(&mut self, k: [f32; 3]) {
        for index in 0..self.len() {
            let (x, y, z) = self.coords(index);
            let p = [x as f32, y as f32, z as f32];
            let mut phase = 0.0;
            for axis in 0..3 {
                phase += k[axis] * p[axis] * self.config.dx[axis];
            }
            let (sin, cos) = phase.sin_cos();
            let re = self.re[index];
            let im = self.im[index];
            self.re[index] = re * cos - im * sin;
            self.im[index] = re * sin + im * cos;
        }
    }

    /// Deterministic FNV-1a digest of the complex state (re, then im).
    pub fn digest(&self) -> u64 {
        fn hash_f32(hash: &mut u64, value: f32) {
            for byte in value.to_bits().to_le_bytes() {
                *hash ^= u64::from(byte);
                *hash = hash.wrapping_mul(0x100_0000_01b3);
            }
        }
        let mut hash = 0xcbf2_9ce4_8422_2325u64;
        for value in &self.re {
            hash_f32(&mut hash, *value);
        }
        for value in &self.im {
            hash_f32(&mut hash, *value);
        }
        hash
    }

    pub fn norm(&self) -> f32 {
        let mut sum = 0.0;
        for index in 0..self.len() {
            sum += self.re[index] * self.re[index] + self.im[index] * self.im[index];
        }
        sum * self.config.cell_volume()
    }

    pub fn energy(&self) -> f32 {
        let mut sum = 0.0;
        for index in 0..self.len() {
            let a = self.re[index];
            let b = self.im[index];
            let density = a * a + b * b;
            let mut grad2 = 0.0;
            for axis in 0..3 {
                if self.config.dims[axis] > 1 {
                    let left = self.neighbor(index, axis, -1);
                    let right = self.neighbor(index, axis, 1);
                    let dx = 2.0 * self.config.dx[axis];
                    let da = (self.re[right] - self.re[left]) / dx;
                    let db = (self.im[right] - self.im[left]) / dx;
                    grad2 += da * da + db * db;
                }
            }
            sum += 0.5 * grad2 + self.potential[index] * density + self.nonlinear_energy(density);
        }
        sum * self.config.cell_volume()
    }

    /// Mean coordinate along `axis`, weighted by `|psi|^2`.
    pub fn centroid(&self, axis: usize) -> f32 {
        let mut mass = 0.0;
        let mut moment = 0.0;
        for index in 0..self.len() {
            let density = self.re[index] * self.re[index] + self.im[index] * self.im[index];
            let (x, y, z) = self.coords(index);
            let p = [x as f32, y as f32, z as f32][axis] * self.config.dx[axis];
            mass += density;
            moment += density * p;
        }
        moment / mass.max(1.0e-30)
    }

    /// Second-moment width along `axis`, weighted by `|psi|^2`.
    pub fn width(&self, axis: usize) -> f32 {
        let centroid = self.centroid(axis);
        let mut mass = 0.0;
        let mut moment = 0.0;
        for index in 0..self.len() {
            let density = self.re[index] * self.re[index] + self.im[index] * self.im[index];
            let (x, y, z) = self.coords(index);
            let p = [x as f32, y as f32, z as f32][axis] * self.config.dx[axis];
            let d = p - centroid;
            mass += density;
            moment += density * d * d;
        }
        (moment / mass.max(1.0e-30)).sqrt()
    }

    fn rhs(&self, re: &[f32], im: &[f32], out_re: &mut [f32], out_im: &mut [f32]) {
        for index in 0..self.len() {
            let a = re[index];
            let b = im[index];
            let density = a * a + b * b;
            let lap_a = self.laplacian(re, index);
            let lap_b = self.laplacian(im, index);
            let v = self.potential[index] + self.nonlinear(density);
            // dpsi/dt = i (1/2 lap(psi) - V psi - f psi)
            out_re[index] = -0.5 * lap_b + v * b;
            out_im[index] = 0.5 * lap_a - v * a;
        }
    }

    /// One real-time RK4 step. Convenience for one-off use; reuse a
    /// [`GpeIntegrator`] in a loop to avoid per-step scratch allocation.
    pub fn step(&mut self) -> Result<(), String> {
        GpeIntegrator::new(self.len()).step(self)
    }

    /// Imaginary-time relaxation with a chemical-potential multiplier.
    pub fn relax(&mut self, mu: f32, steps: usize) -> Result<(), String> {
        GpeIntegrator::new(self.len()).relax(self, mu, steps)
    }

    /// Fixed-norm imaginary-time relaxation: converge to the ground state at
    /// `target_norm`. Renormalizing each step supplies the Lagrange multiplier,
    /// so the vacuum does not grow.
    pub fn relax_normalized(&mut self, target_norm: f32, steps: usize) -> Result<(), String> {
        GpeIntegrator::new(self.len()).relax_normalized(self, target_norm, steps)
    }

    fn imaginary_rhs(
        &self,
        mu: f32,
        re: &[f32],
        im: &[f32],
        out_re: &mut [f32],
        out_im: &mut [f32],
    ) {
        for index in 0..self.len() {
            let a = re[index];
            let b = im[index];
            let density = a * a + b * b;
            let v = self.potential[index] + self.nonlinear(density) - mu;
            out_re[index] = 0.5 * self.laplacian(re, index) - v * a;
            out_im[index] = 0.5 * self.laplacian(im, index) - v * b;
        }
    }
}

/// Reusable RK4 scratch for long real-time or imaginary-time runs.
#[derive(Clone, Debug, PartialEq)]
pub struct GpeIntegrator {
    k1r: Vec<f32>,
    k1i: Vec<f32>,
    k2r: Vec<f32>,
    k2i: Vec<f32>,
    k3r: Vec<f32>,
    k3i: Vec<f32>,
    k4r: Vec<f32>,
    k4i: Vec<f32>,
    tr: Vec<f32>,
    ti: Vec<f32>,
}

impl GpeIntegrator {
    pub fn new(len: usize) -> Self {
        Self {
            k1r: vec![0.0; len],
            k1i: vec![0.0; len],
            k2r: vec![0.0; len],
            k2i: vec![0.0; len],
            k3r: vec![0.0; len],
            k3i: vec![0.0; len],
            k4r: vec![0.0; len],
            k4i: vec![0.0; len],
            tr: vec![0.0; len],
            ti: vec![0.0; len],
        }
    }

    fn ensure(&mut self, len: usize) {
        if self.k1r.len() != len {
            *self = Self::new(len);
        }
    }

    /// One real-time RK4 step.
    pub fn step(&mut self, field: &mut GpeField) -> Result<(), String> {
        self.advance(field, false, 0.0)
    }

    /// Imaginary-time relaxation with a chemical-potential multiplier.
    pub fn relax(&mut self, field: &mut GpeField, mu: f32, steps: usize) -> Result<(), String> {
        if !mu.is_finite() {
            return Err("mu must be finite".into());
        }
        for _ in 0..steps {
            self.advance(field, true, mu)?;
        }
        Ok(())
    }

    /// Fixed-norm imaginary-time relaxation.
    pub fn relax_normalized(
        &mut self,
        field: &mut GpeField,
        target_norm: f32,
        steps: usize,
    ) -> Result<(), String> {
        if !target_norm.is_finite() || target_norm <= 0.0 {
            return Err("target_norm must be positive and finite".into());
        }
        for _ in 0..steps {
            self.advance(field, true, 0.0)?;
            let norm = field.norm();
            if !norm.is_finite() || norm <= 0.0 {
                return Err("GPE relaxation lost its norm".into());
            }
            let scale = (target_norm / norm).sqrt();
            for value in &mut field.re {
                *value *= scale;
            }
            for value in &mut field.im {
                *value *= scale;
            }
        }
        Ok(())
    }

    fn advance(&mut self, field: &mut GpeField, imaginary: bool, mu: f32) -> Result<(), String> {
        field.config.validate()?;
        self.ensure(field.len());
        let n = field.len();
        let dt = field.config.dt;
        let eval =
            |s: &GpeField, re: &[f32], im: &[f32], out_re: &mut [f32], out_im: &mut [f32]| {
                if imaginary {
                    s.imaginary_rhs(mu, re, im, out_re, out_im);
                } else {
                    s.rhs(re, im, out_re, out_im);
                }
            };
        eval(field, &field.re, &field.im, &mut self.k1r, &mut self.k1i);
        for i in 0..n {
            self.tr[i] = field.re[i] + 0.5 * dt * self.k1r[i];
            self.ti[i] = field.im[i] + 0.5 * dt * self.k1i[i];
        }
        eval(
            field,
            &self.tr.clone(),
            &self.ti.clone(),
            &mut self.k2r,
            &mut self.k2i,
        );
        for i in 0..n {
            self.tr[i] = field.re[i] + 0.5 * dt * self.k2r[i];
            self.ti[i] = field.im[i] + 0.5 * dt * self.k2i[i];
        }
        eval(field, &self.tr, &self.ti, &mut self.k3r, &mut self.k3i);
        for i in 0..n {
            self.tr[i] = field.re[i] + dt * self.k3r[i];
            self.ti[i] = field.im[i] + dt * self.k3i[i];
        }
        eval(field, &self.tr, &self.ti, &mut self.k4r, &mut self.k4i);
        let scale = dt / 6.0;
        for i in 0..n {
            field.re[i] +=
                scale * (self.k1r[i] + 2.0 * self.k2r[i] + 2.0 * self.k3r[i] + self.k4r[i]);
            field.im[i] +=
                scale * (self.k1i[i] + 2.0 * self.k2i[i] + 2.0 * self.k3i[i] + self.k4i[i]);
        }
        if field.re.iter().chain(&field.im).any(|v| !v.is_finite()) {
            return Err("GPE step produced a non-finite value".into());
        }
        Ok(())
    }
}

/// Regularized envelope `R = sqrt(|psi|^2 + eps^2)` at a cell.
pub fn envelope(field: &GpeField, index: usize, eps: f32) -> f32 {
    let re = field.re[index];
    let im = field.im[index];
    (re * re + im * im + eps * eps).sqrt()
}

/// Luminescence update parameters.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LuminescenceConfig {
    pub diffusion: f32,
    pub damping: f32,
    pub source: f32,
}

impl Default for LuminescenceConfig {
    fn default() -> Self {
        Self {
            diffusion: 0.1,
            damping: 0.2,
            source: 1.0,
        }
    }
}

/// One luminescence step `dL/dt = D lap(L) - gamma L + source |psi|^2`.
///
/// The result is clamped to non-negative values. CPU reference for the WGSL
/// `luminescence` pass.
pub fn luminescence_step(
    field: &GpeField,
    lum: &[f32],
    config: LuminescenceConfig,
) -> Result<Vec<f32>, String> {
    let dims = field.config.dims;
    let expected = dims[0] * dims[1];
    if lum.len() != expected {
        return Err(format!(
            "luminescence has {} cells, expected {expected}",
            lum.len()
        ));
    }
    for (name, value) in [
        ("diffusion", config.diffusion),
        ("damping", config.damping),
        ("source", config.source),
    ] {
        if !value.is_finite() || value < 0.0 {
            return Err(format!(
                "luminescence {name} must be finite and non-negative"
            ));
        }
    }
    if lum.iter().any(|value| !value.is_finite()) {
        return Err("luminescence state contains a non-finite value".into());
    }
    let dt = field.config.dt;
    let mut out = vec![0.0f32; expected];
    for y in 0..dims[1] {
        for x in 0..dims[0] {
            let index = field.index(x, y, 0);
            let mut lap = 0.0;
            if dims[0] > 1 {
                let left = field.neighbor(index, 0, -1);
                let right = field.neighbor(index, 0, 1);
                let dx = field.config.dx[0];
                lap += (lum[left] + lum[right] - 2.0 * lum[index]) / (dx * dx);
            }
            if dims[1] > 1 {
                let down = field.neighbor(index, 1, -1);
                let up = field.neighbor(index, 1, 1);
                let dy = field.config.dx[1];
                lap += (lum[down] + lum[up] - 2.0 * lum[index]) / (dy * dy);
            }
            let psi = field.re[index] * field.re[index] + field.im[index] * field.im[index];
            let next = lum[index]
                + dt * (config.diffusion * lap - config.damping * lum[index] + config.source * psi);
            out[index] = next.max(0.0);
        }
    }
    Ok(out)
}

/// Madelung velocity `v = Im(psi^* grad psi) / |psi|^2` at a cell.
pub fn velocity(field: &GpeField, x: usize, y: usize) -> [f32; 2] {
    let dims = field.config.dims;
    let index = field.index(x, y, 0);
    let re = field.re[index];
    let im = field.im[index];
    let density = re * re + im * im;
    if density <= 1.0e-12 {
        return [0.0; 2];
    }
    let mut out = [0.0f32; 2];
    if dims[0] > 1 {
        let left = field.neighbor(index, 0, -1);
        let right = field.neighbor(index, 0, 1);
        let dx = 2.0 * field.config.dx[0];
        let dre = (field.re[right] - field.re[left]) / dx;
        let dim = (field.im[right] - field.im[left]) / dx;
        out[0] = (re * dim - im * dre) / density;
    }
    if dims[1] > 1 {
        let down = field.neighbor(index, 1, -1);
        let up = field.neighbor(index, 1, 1);
        let dy = 2.0 * field.config.dx[1];
        let dre = (field.re[up] - field.re[down]) / dy;
        let dim = (field.im[up] - field.im[down]) / dy;
        out[1] = (re * dim - im * dre) / density;
    }
    out
}

/// Reduced field state: norm, density centroid in world units, and peak density.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GpeReduce {
    pub norm: f32,
    pub centroid: [f32; 2],
    pub peak: f32,
}

/// CPU reference for the reduce pass.
pub fn reduce(field: &GpeField) -> GpeReduce {
    let dims = field.config.dims;
    let volume = field.config.cell_volume();
    let mut mass = 0.0f64;
    let mut mx = 0.0f64;
    let mut my = 0.0f64;
    let mut peak = 0.0f32;
    for y in 0..dims[1] {
        for x in 0..dims[0] {
            let index = field.index(x, y, 0);
            let n = field.re[index] * field.re[index] + field.im[index] * field.im[index];
            mass += n as f64;
            mx += (n * (x as f32 * field.config.dx[0])) as f64;
            my += (n * (y as f32 * field.config.dx[1])) as f64;
            peak = peak.max(n);
        }
    }
    let centroid = if mass > 0.0 {
        [(mx / mass) as f32, (my / mass) as f32]
    } else {
        [0.0; 2]
    };
    GpeReduce {
        norm: (mass * volume as f64) as f32,
        centroid,
        peak,
    }
}

/// Form probe `Q = -lap(R) / R` on a 2D `GpeField`, periodic/clamped by config.
///
/// This is the CPU reference for the WGSL `form_probe` pass.
pub fn form_probe(field: &GpeField, x: usize, y: usize, eps: f32) -> f32 {
    let dims = field.config.dims;
    let index = field.index(x, y, 0);
    let center = envelope(field, index, eps);
    if center <= 1.0e-9 {
        return 0.0;
    }
    let mut lap = 0.0;
    if dims[0] > 1 {
        let left = field.neighbor(index, 0, -1);
        let right = field.neighbor(index, 0, 1);
        let dx = field.config.dx[0];
        lap +=
            (envelope(field, left, eps) + envelope(field, right, eps) - 2.0 * center) / (dx * dx);
    }
    if dims[1] > 1 {
        let down = field.neighbor(index, 1, -1);
        let up = field.neighbor(index, 1, 1);
        let dy = field.config.dx[1];
        lap += (envelope(field, down, eps) + envelope(field, up, eps) - 2.0 * center) / (dy * dy);
    }
    -lap / center
}

#[cfg(test)]
mod tests {
    use super::*;

    fn relaxed_1d() -> GpeField {
        let mut config = GpeConfig::new([128, 4, 1], [0.5, 0.5, 0.5], 0.02, 1.0).unwrap();
        config.sigma = 0.0;
        let mut field = GpeField::new(config).unwrap();
        field.gaussian([16.0, 1.0, 0.0], 1.5, 0.5);
        GpeIntegrator::new(field.len())
            .relax_normalized(&mut field, 2.0, 2000)
            .unwrap();
        field
    }

    fn relaxed_2d() -> GpeField {
        let mut config = GpeConfig::new([96, 96, 1], [0.5, 0.5, 0.5], 0.02, 1.0).unwrap();
        config.sigma = 1.0;
        let mut field = GpeField::new(config).unwrap();
        field.gaussian([24.0, 24.0, 0.0], 2.0, 0.5);
        GpeIntegrator::new(field.len())
            .relax_normalized(&mut field, 20.0, 3000)
            .unwrap();
        field
    }

    #[test]
    fn one_dimensional_soliton_holds_shape_and_velocity() {
        let mut field = relaxed_1d();
        field.boost([0.3, 0.0, 0.0]);
        let width0 = field.width(0);
        let centroid0 = field.centroid(0);
        let norm0 = field.norm();
        let energy0 = field.energy();
        let mut integrator = GpeIntegrator::new(field.len());
        for _ in 0..1000 {
            integrator.step(&mut field).unwrap();
        }
        let velocity = (field.centroid(0) - centroid0) / (1000.0 * field.config.dt);
        let width1 = field.width(0);
        println!(
            "1D soliton: width {width0:.3} -> {width1:.3}, velocity {velocity:.3}, norm {:.1e}, energy {energy0:.6} -> {:.6}",
            field.norm() / norm0 - 1.0,
            field.energy()
        );
        assert!((width1 / width0 - 1.0).abs() < 0.05, "{width0} -> {width1}");
        assert!((velocity - 0.3).abs() < 0.02, "velocity {velocity}");
        assert!((field.norm() / norm0 - 1.0).abs() < 1.0e-5);
        // A 1D cubic soliton has near-cancelling kinetic and nonlinear energy;
        // use an absolute bound rather than a relative one.
        assert!((field.energy() - energy0).abs() < 1.0e-3);
    }

    #[test]
    fn two_dimensional_soliton_holds_shape_and_velocity() {
        let mut field = relaxed_2d();
        field.boost([0.2, 0.0, 0.0]);
        let width_x0 = field.width(0);
        let width_y0 = field.width(1);
        let centroid0 = field.centroid(0);
        let norm0 = field.norm();
        let energy0 = field.energy();
        let mut integrator = GpeIntegrator::new(field.len());
        for _ in 0..1000 {
            integrator.step(&mut field).unwrap();
        }
        let velocity = (field.centroid(0) - centroid0) / (1000.0 * field.config.dt);
        println!(
            "2D soliton: width x {width_x0:.3} -> {:.3}, y {width_y0:.3} -> {:.3}, velocity {velocity:.3}, norm {:.1e}, energy {:.1e}",
            field.width(0),
            field.width(1),
            field.norm() / norm0 - 1.0,
            field.energy() / energy0 - 1.0
        );
        assert!(
            (field.width(0) / width_x0 - 1.0).abs() < 0.05,
            "x width {} -> {}",
            width_x0,
            field.width(0)
        );
        assert!(
            (field.width(1) / width_y0 - 1.0).abs() < 0.05,
            "y width {} -> {}",
            width_y0,
            field.width(1)
        );
        assert!((velocity - 0.2).abs() < 0.02, "velocity {velocity}");
        assert!((field.norm() / norm0 - 1.0).abs() < 1.0e-5);
        assert!((field.energy() / energy0 - 1.0).abs() < 1.0e-3);
    }

    /// V3 P1 falsifier (#13): the double solution must bite. The same relaxed
    /// packet, evolved with the nonlinearity switched off (`g = 0`, the linear
    /// control), must disperse where the soliton holds. If both hold — or both
    /// spread — the soliton is a label, not a mechanism.
    #[test]
    fn linear_control_disperses_where_the_soliton_holds() {
        let mut soliton = relaxed_1d();
        soliton.boost([0.3, 0.0, 0.0]);
        let mut linear = soliton.clone();
        linear.config.g = 0.0;
        let width0 = soliton.width(0);
        let mut soliton_int = GpeIntegrator::new(soliton.len());
        let mut linear_int = GpeIntegrator::new(linear.len());
        for _ in 0..1000 {
            soliton_int.step(&mut soliton).unwrap();
            linear_int.step(&mut linear).unwrap();
        }
        println!(
            "dispersion 1D: soliton width {width0:.3} -> {:.3}, linear -> {:.3}",
            soliton.width(0),
            linear.width(0)
        );
        assert!(
            (soliton.width(0) / width0 - 1.0).abs() < 0.05,
            "soliton {} -> {}",
            width0,
            soliton.width(0)
        );
        assert!(
            linear.width(0) / width0 > 1.5,
            "linear control did not disperse: {width0} -> {}",
            linear.width(0)
        );
    }

    /// V3 P1 in 3D: a saturable soliton on a genuinely three-dimensional grid
    /// (z > 1) holds its shape on all axes while its linear control disperses
    /// on all axes. The 2D tests slice z = 1; this is the brick the product
    /// path needs.
    #[test]
    fn three_dimensional_soliton_holds_where_linear_disperses() {
        // Stronger focusing than the 2D test (g=1, sigma=1): at norm 20 in 3D
        // that packet relaxes box-filling (sigma ~3.5) and the soliton tracks
        // its linear control axis-for-axis (measured) — the nonlinearity never
        // binds. g=4 sat. 0.25 overbinds: sigma 0.23 < dx, a sub-cell spike
        // that holds shape but will not translate under boost (measured
        // velocity ~0). g=2 sat. 0.5 targets sigma ~1 physical unit.
        let mut config = GpeConfig::new([48, 16, 16], [0.5, 0.5, 0.5], 0.02, 2.0).unwrap();
        config.sigma = 0.5;
        let mut soliton = GpeField::new(config).unwrap();
        // Centres and sigma are physical units (coords * dx): the packet sits
        // at the box centre [12, 4, 4] of the [24, 8, 8] physical extent. The
        // domain is smaller than the 64x24x24 calibration but still >7 sigma
        // across and >3.2 units of travel at the measured velocity, so the
        // local 3D soliton invariant is unchanged.
        soliton.gaussian([12.0, 4.0, 4.0], 2.0, 0.5);
        GpeIntegrator::new(soliton.len())
            .relax_normalized(&mut soliton, 20.0, 2500)
            .unwrap();
        soliton.boost([0.2, 0.0, 0.0]);
        let mut linear = soliton.clone();
        linear.config.g = 0.0;
        let widths0 = [soliton.width(0), soliton.width(1), soliton.width(2)];
        let centroid0 = soliton.centroid(0);
        let norm0 = soliton.norm();
        let energy0 = soliton.energy();
        let steps = 800;
        let mut soliton_int = GpeIntegrator::new(soliton.len());
        let mut linear_int = GpeIntegrator::new(linear.len());
        let start = std::time::Instant::now();
        for _ in 0..steps {
            soliton_int.step(&mut soliton).unwrap();
        }
        let step_ms = start.elapsed().as_secs_f64() * 1000.0 / steps as f64;
        for _ in 0..steps {
            linear_int.step(&mut linear).unwrap();
        }
        let velocity = (soliton.centroid(0) - centroid0) / (steps as f32 * soliton.config.dt);
        println!(
            "dispersion 3D: soliton widths {:?} -> {:?}, linear -> {:?}, velocity {:.3}, norm drift {:.1e}, energy drift {:.1e}, cpu step {:.2} ms",
            widths0,
            [soliton.width(0), soliton.width(1), soliton.width(2)],
            [linear.width(0), linear.width(1), linear.width(2)],
            velocity,
            soliton.norm() / norm0 - 1.0,
            soliton.energy() / energy0 - 1.0,
            step_ms
        );
        for axis in 0..3 {
            assert!(
                (soliton.width(axis) / widths0[axis] - 1.0).abs() < 0.10,
                "axis {axis} soliton {} -> {}",
                widths0[axis],
                soliton.width(axis)
            );
            assert!(
                linear.width(axis) / widths0[axis] > 1.5,
                "axis {axis} linear control did not disperse: {} -> {}",
                widths0[axis],
                linear.width(axis)
            );
        }
        assert!((velocity - 0.2).abs() < 0.02, "velocity {velocity}");
        // Measured norm drift 2.5e-5 over 800 steps for this sharper packet
        // (the 1e-5 bound in the 1D/2D tests is calibrated to those widths).
        assert!((soliton.norm() / norm0 - 1.0).abs() < 1.0e-4);
        assert!((soliton.energy() / energy0 - 1.0).abs() < 1.0e-2);
    }

    #[test]
    fn norm_and_energy_are_conserved() {
        let mut config = GpeConfig::new([64, 64, 1], [0.5, 0.5, 0.5], 0.004, 1.0).unwrap();
        config.sigma = 1.0;
        let mut field = GpeField::new(config).unwrap();
        field.gaussian([16.0, 16.0, 0.0], 3.0, 0.3);
        let norm0 = field.norm();
        let energy0 = field.energy();
        let mut integrator = GpeIntegrator::new(field.len());
        for _ in 0..200 {
            integrator.step(&mut field).unwrap();
        }
        assert!((field.norm() / norm0 - 1.0).abs() < 1.0e-5);
        assert!(
            (field.energy() - energy0).abs() < 1.0e-3 * (energy0.abs() + 1.0),
            "energy {energy0} -> {}",
            field.energy()
        );
    }

    #[test]
    fn integrator_matches_the_one_off_step() {
        let mut one_off = relaxed_1d();
        one_off.boost([0.1, 0.0, 0.0]);
        let mut reused = one_off.clone();
        GpeIntegrator::new(one_off.len())
            .step(&mut one_off)
            .unwrap();
        reused.step().unwrap();
        assert_eq!(one_off, reused);
    }

    #[test]
    fn gpe_form_probe_is_amplitude_invariant() {
        let mut field = relaxed_2d();
        let q0 = form_probe(&field, 48, 48, 1.0e-6);
        for value in &mut field.re {
            *value *= 2.0;
        }
        for value in &mut field.im {
            *value *= 2.0;
        }
        let q1 = form_probe(&field, 48, 48, 1.0e-6);
        assert!((q0 - q1).abs() < 1.0e-4, "{q0} vs {q1}");
    }

    /// Phase 9.6: two packets head-on. The soliton pair must re-emerge as
    /// two compact packets (density peaks retained); the linear pair
    /// disperses into a broad interference wash. Quasi-1D rig (the P1
    /// validated harness) — same physics as the 3D brick at a fraction of
    /// the cost; 3D two-packet is the same measurement scaled up.
    #[test]
    fn two_soliton_collision_preserves_packets_vs_linear() {
        fn pair_field(g: f32) -> GpeField {
            let source = relaxed_1d();
            let mut left = source.clone();
            left.boost([0.6, 0.0, 0.0]);
            let mut right = source.clone();
            right.boost([-0.6, 0.0, 0.0]);
            let mut config = GpeConfig::new([192, 4, 1], [0.5, 0.5, 0.5], 0.02, g).unwrap();
            config.sigma = 0.0;
            let mut field = GpeField::new(config).unwrap();
            for z in 0..1usize {
                for y in 0..4usize {
                    for x in 0..192usize {
                        let mut re = 0.0f32;
                        let mut im = 0.0f32;
                        for (copy, shift) in [(&left, 40usize), (&right, 104usize)] {
                            if x >= shift && x - shift < 128 {
                                let idx = copy.index(x - shift, y, z);
                                re += copy.re[idx];
                                im += copy.im[idx];
                            }
                        }
                        let idx = field.index(x, y, z);
                        field.re[idx] = re;
                        field.im[idx] = im;
                    }
                }
            }
            field
        }
        fn row_peaks(field: &GpeField) -> (usize, f32) {
            let density: Vec<f32> = (0..192)
                .map(|x| {
                    let idx = field.index(x, 1, 0);
                    field.re[idx] * field.re[idx] + field.im[idx] * field.im[idx]
                })
                .collect();
            let peak = density.iter().copied().fold(0.0f32, f32::max);
            let mut peaks = 0usize;
            let mut last = -100i32;
            for x in 1..191 {
                if density[x] >= density[x - 1]
                    && density[x] >= density[x + 1]
                    && density[x] > peak * 0.25
                    && (x as i32 - last) >= 8
                {
                    peaks += 1;
                    last = x as i32;
                }
            }
            (peaks, peak)
        }
        let measure = |g: f32| {
            let mut field = pair_field(g);
            let (_, initial_peak) = row_peaks(&field);
            let mut integrator = GpeIntegrator::new(field.len());
            for _ in 0..1800 {
                integrator.step(&mut field).unwrap();
            }
            let (peaks, peak) = row_peaks(&field);
            (peaks, peak / initial_peak)
        };
        let (soliton_peaks, soliton_retention) = measure(1.0);
        let (linear_peaks, linear_retention) = measure(0.0);
        println!(
            "collision: soliton peaks {soliton_peaks} retention {soliton_retention:.3}; linear peaks {linear_peaks} retention {linear_retention:.3}"
        );
        assert_eq!(soliton_peaks, 2, "soliton pair re-emerges as two packets");
        assert!(
            soliton_retention > 0.7,
            "soliton peak retention {soliton_retention:.3}"
        );
        assert!(
            soliton_retention > linear_retention + 0.15,
            "soliton {soliton_retention:.3} vs linear {linear_retention:.3}: no dispersion contrast"
        );
    }

    #[test]
    fn explicit_dt_is_refused_above_the_bound() {
        let mut config = GpeConfig::new([32, 32, 1], [1.0, 1.0, 1.0], 0.01, 1.0).unwrap();
        config.dt = config.stable_dt() * 2.0;
        assert!(config.validate().is_err());
    }

    /// Falsifier #5 scale probe (Phase 9.7): dense RK4 step cost vs grid
    /// size, measured on CPU. The product path steps only active bricks
    /// near actors, so a dense field is the per-cell ceiling; cost must
    /// scale linearly (no hidden superlinear term) up to ~1.5M cells.
    #[test]
    fn field_step_cost_scales_to_1p5m_cells() {
        let mut previous: Option<(usize, f64)> = None;
        for dims in [[32, 24, 24], [64, 48, 48], [128, 96, 96], [115, 115, 115]] {
            let config = GpeConfig::new(dims, [0.5, 0.5, 0.5], 0.02, 1.0).unwrap();
            let mut field = GpeField::new(config).unwrap();
            let center = [
                dims[0] as f32 * 0.5,
                dims[1] as f32 * 0.5,
                dims[2] as f32 * 0.5,
            ];
            field.gaussian(center, 2.0, 0.5);
            let mut integrator = GpeIntegrator::new(field.len());
            let reps = 5;
            // Best of three batches: a shared runner can spike one batch (the
            // measured flake was 550 vs 137.9 ns/cell). The minimum is the
            // stable estimate of the instruction cost, and the scaling
            // assertion still holds for the same bound.
            let mut per_step = f64::INFINITY;
            for _ in 0..3 {
                let started = std::time::Instant::now();
                for _ in 0..reps {
                    integrator.step(&mut field).unwrap();
                }
                let batch = started.elapsed().as_secs_f64() * 1000.0 / reps as f64;
                per_step = per_step.min(batch);
            }
            let cells = field.len();
            println!(
                "field step: {cells} cells {per_step:.2} ms ({:.1} ns/cell)",
                per_step * 1.0e6 / cells as f64
            );
            if let Some((prev_cells, prev_ms)) = previous {
                let ratio = per_step / prev_ms;
                let cells_ratio = cells as f64 / prev_cells as f64;
                // A 2x allowance was too tight across the cache-level
                // transition (18k cells fits L2, 147k does not: measured
                // 117 -> 271 ns/cell on this machine). The assertion exists
                // to catch accidental quadratic work, so the allowance is 4x
                // the cell growth - still far below quadratic.
                assert!(
                    ratio < cells_ratio * 4.0,
                    "superlinear step cost: {prev_cells} cells {prev_ms:.2} ms -> {cells} cells {per_step:.2} ms"
                );
            }
            previous = Some((cells, per_step));
            if cells >= 1_500_000 {
                break;
            }
        }
    }
}
