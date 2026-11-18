//! Reference equations for the continuum field.
//!
//! This is a small CPU reference surface used by the kernel fixtures. It is not
//! the production GPU stencil. The Yee-staggered GPU layout and active-brick
//! stepping arrive in P1.

use crate::field::Field;

/// The one material record, shared with the renderer and optics.
pub use crate::material::MaterialSection as Material;

/// Saturating self-focusing and vacuum gate.
pub fn nonlinear(p: f32, beta: f32, alpha: f32, kappa: f32) -> f32 {
    if !p.is_finite() {
        return 0.0;
    }
    beta * p / (1.0 + alpha * p * p) - kappa * p
}

/// Kerr-lensed bulk modulus.
pub fn k_eff(k: f32, p: f32, chi: f32, alpha: f32) -> f32 {
    let factor = 1.0 - chi * p * p / (1.0 + alpha * p * p);
    k * factor.max(0.35)
}

/// Global CFL bound over the active material and grid spacing.
pub fn cfl_dt(material: &Material, dx: [f32; 3], rank: u8, safety: f32) -> f32 {
    let speed = material.wave_speed().max(1.0e-6);
    let mut sum = 0.0;
    for &d in dx.iter().take(rank as usize) {
        let d = d.max(1.0e-6);
        sum += 1.0 / (d * d);
    }
    safety / (speed * sum.sqrt())
}

/// First-order Doppler factor for a boundary moving at `wall_velocity`.
///
/// Positive velocity approaches the observer; negative recedes.
pub fn doppler_shift(f0: f32, wall_velocity: f32, wave_speed: f32) -> f32 {
    if !f0.is_finite() || f0 <= 0.0 || !wall_velocity.is_finite() {
        return f0;
    }
    let c = wave_speed.max(1.0e-6);
    let denominator = (c - wall_velocity).max(1.0e-6);
    f0 * (c + wall_velocity) / denominator
}

/// Total Hamiltonian energy of the reference field.
pub fn total_energy(field: &Field) -> f32 {
    let mut energy = 0.0;
    for index in 0..field.len() {
        let material = field.material[index];
        let p = field.p[index];
        let v = field.v[index];
        energy += p * p / (2.0 * material.stiffness.max(1.0e-6))
            + 0.5 * material.density * (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]);
    }
    energy
}

/// Regularized envelope `R = sqrt(p² + ε²)`.
pub fn envelope(p: f32, eps: f32) -> f32 {
    (p * p + eps * eps).sqrt()
}

/// Regularized Bohm-Hiley form probe `-∇²R/R` at one cell.
pub fn form_probe(field: &Field, x: usize, y: usize, z: usize, eps: f32) -> f32 {
    let center = envelope(field.p(field.index(x, y, z)), eps);
    if center <= 1.0e-9 {
        return 0.0;
    }
    let dims = field.config.dims;
    let dx = field.config.dx;
    let mut laplacian = 0.0;
    let mut axes = 0;
    if dims[0] > 1 {
        let left = envelope(field.p(field.index(x.saturating_sub(1), y, z)), eps);
        let right = envelope(field.p(field.index((x + 1).min(dims[0] - 1), y, z)), eps);
        laplacian += (left + right - 2.0 * center) / (dx[0] * dx[0]);
        axes += 1;
    }
    if dims[1] > 1 {
        let down = envelope(field.p(field.index(x, y.saturating_sub(1), z)), eps);
        let up = envelope(field.p(field.index(x, (y + 1).min(dims[1] - 1), z)), eps);
        laplacian += (down + up - 2.0 * center) / (dx[1] * dx[1]);
        axes += 1;
    }
    if dims[2] > 1 {
        let back = envelope(field.p(field.index(x, y, z.saturating_sub(1))), eps);
        let front = envelope(field.p(field.index(x, y, (z + 1).min(dims[2] - 1))), eps);
        laplacian += (back + front - 2.0 * center) / (dx[2] * dx[2]);
        axes += 1;
    }
    if axes == 0 { 0.0 } else { -laplacian / center }
}

/// Normalized guidance direction `-∇Q` at one cell, zero at a flat field.
pub fn guidance(field: &Field, x: usize, y: usize, z: usize, eps: f32) -> [f32; 3] {
    let dims = field.config.dims;
    let dx = field.config.dx;
    let mut out = [0.0; 3];
    if dims[0] > 1 {
        let left = form_probe(field, x.saturating_sub(1), y, z, eps);
        let right = form_probe(field, (x + 1).min(dims[0] - 1), y, z, eps);
        out[0] = -(right - left) / (2.0 * dx[0]);
    }
    if dims[1] > 1 {
        let down = form_probe(field, x, y.saturating_sub(1), z, eps);
        let up = form_probe(field, x, (y + 1).min(dims[1] - 1), z, eps);
        out[1] = -(up - down) / (2.0 * dx[1]);
    }
    if dims[2] > 1 {
        let back = form_probe(field, x, y, z.saturating_sub(1), eps);
        let front = form_probe(field, x, y, (z + 1).min(dims[2] - 1), eps);
        out[2] = -(front - back) / (2.0 * dx[2]);
    }
    let len = (out[0] * out[0] + out[1] * out[1] + out[2] * out[2]).sqrt();
    if len > 1.0e-9 {
        out[0] /= len;
        out[1] /= len;
        out[2] /= len;
    } else {
        out = [0.0; 3];
    }
    out
}
