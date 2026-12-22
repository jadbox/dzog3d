//! Core two-slit pilot reference (HM3): analytic Green-function ψ = Σ e^{ikr}/√r,
//! form-only Q, and guided beable trajectories vs straight-line control.

use crate::complex::Complex;

pub fn two_slit_psi(z: f64, y: f64, separation: f64, k: f64, scale: f64, phase: f64) -> Complex {
    two_slit_psi_flux(z, y, separation, k, scale, phase, 0.0)
}

/// Two-slit pilot with an Aharonov-Bohm relative phase `flux` on the second
/// path (the closed-loop phase is `exp(i flux)`; physical 2π-periodic).
pub fn two_slit_psi_flux(
    z: f64,
    y: f64,
    separation: f64,
    k: f64,
    scale: f64,
    phase: f64,
    flux: f64,
) -> Complex {
    let mut sum = Complex::ZERO;
    for (index, source_y) in [-0.5 * separation, 0.5 * separation].into_iter().enumerate() {
        let dz = z;
        let dy = y - source_y;
        let r = (dz * dz + dy * dy).sqrt().max(1.0e-6);
        let amplitude = 1.0 / r.sqrt();
        let mut term = Complex::from_polar(amplitude, k * r);
        if index == 1 {
            term = term * Complex::from_polar(1.0, flux);
        }
        sum += term;
    }
    sum * Complex::from_polar(scale, phase)
}

/// Screen intensity profile for the two-path pilot at fixed propagation `z`.
pub fn screen_intensity(
    z: f64,
    y_min: f64,
    y_max: f64,
    count: usize,
    separation: f64,
    k: f64,
    flux: f64,
) -> Vec<f64> {
    if count == 0 {
        return Vec::new();
    }
    (0..count)
        .map(|index| {
            let y = y_min + (y_max - y_min) * index as f64 / (count.max(2) - 1) as f64;
            two_slit_psi_flux(z, y, separation, k, 1.0, 0.0, flux).norm_sq()
        })
        .collect()
}

pub fn quantum_potential(z: f64, y: f64, separation: f64, k: f64, step: f64) -> Result<f64, String> {
    if !step.is_finite() || step <= 0.0 {
        return Err("quantum potential step must be positive".into());
    }
    let amp = |dz: f64, dy: f64| two_slit_psi(z + dz, y + dy, separation, k, 1.0, 0.0).norm();
    let center = amp(0.0, 0.0);
    if center <= 1.0e-12 {
        return Ok(0.0);
    }
    let laplacian =
        (amp(step, 0.0) + amp(-step, 0.0) + amp(0.0, step) + amp(0.0, -step) - 4.0 * center)
            / (step * step);
    Ok(-0.5 * laplacian / center)
}

pub fn guidance(
    z: f64,
    y: f64,
    separation: f64,
    k: f64,
    step: f64,
    scale: f64,
    phase: f64,
) -> Result<[f64; 2], String> {
    if !step.is_finite() || step <= 0.0 {
        return Err("guidance step must be positive".into());
    }
    let wrapped = |mut delta: f64| {
        while delta > std::f64::consts::PI {
            delta -= std::f64::consts::TAU;
        }
        while delta <= -std::f64::consts::PI {
            delta += std::f64::consts::TAU;
        }
        delta
    };
    let phase_at = |zv: f64, yv: f64| two_slit_psi(zv, yv, separation, k, scale, phase).im.atan2(
        two_slit_psi(zv, yv, separation, k, scale, phase).re,
    );
    let dz = wrapped(phase_at(z + step, y) - phase_at(z - step, y)) / (2.0 * step);
    let dy = wrapped(phase_at(z, y + step) - phase_at(z, y - step)) / (2.0 * step);
    Ok([dz, dy])
}

pub fn advect_to_screen(
    z0: f64,
    y0: f64,
    z_screen: f64,
    separation: f64,
    k: f64,
    step: f64,
    dt: f64,
    max_steps: usize,
) -> Result<Vec<[f64; 2]>, String> {
    if !dt.is_finite() || dt <= 0.0 {
        return Err("advection dt must be positive".into());
    }
    let (mut z, mut y) = (z0, y0);
    let mut path = vec![[z, y]];
    for _ in 0..max_steps {
        if z >= z_screen {
            break;
        }
        let first = guidance(z, y, separation, k, step, 1.0, 0.0)?;
        let mid = [z + 0.5 * dt * first[0], y + 0.5 * dt * first[1]];
        let second = guidance(mid[0], mid[1], separation, k, step, 1.0, 0.0)?;
        z += dt * second[0];
        y += dt * second[1];
        path.push([z, y]);
        if second[0] <= 0.0 {
            break;
        }
    }
    Ok(path)
}

pub fn fringe_contrast(samples: &[f64], range: (f64, f64), bins: usize) -> f64 {
    if bins == 0 || range.1 <= range.0 {
        return 0.0;
    }
    let mut counts = vec![0usize; bins];
    for &y in samples {
        if y >= range.0 && y < range.1 {
            let slot = (((y - range.0) / (range.1 - range.0)) * bins as f64) as usize;
            counts[slot.min(bins - 1)] += 1;
        }
    }
    let smooth: Vec<f64> = counts
        .iter()
        .enumerate()
        .map(|(index, count)| {
            let left = counts[index.saturating_sub(1)] as f64;
            let right = counts[(index + 1).min(bins - 1)] as f64;
            (left + 2.0 * *count as f64 + right) / 4.0
        })
        .collect();
    let max = smooth.iter().copied().fold(0.0f64, f64::max);
    let min = smooth.iter().copied().fold(f64::INFINITY, f64::min);
    if max <= 0.0 {
        0.0
    } else {
        (max - min) / max
    }
}


/// f32 compatibility adapters for the legacy `rheo-dzog::bohm` diagnostic API.
/// The law lives once in this core module; these only convert units.
pub fn two_slit_psi_f32(
    z: f32,
    y: f32,
    separation: f32,
    k: f32,
) -> (f32, f32) {
    let psi = two_slit_psi(z as f64, y as f64, separation as f64, k as f64, 1.0, 0.0);
    (psi.re as f32, psi.im as f32)
}

pub fn quantum_potential_f32(z: f32, y: f32, separation: f32, k: f32, step: f32) -> f32 {
    quantum_potential(
        z as f64,
        y as f64,
        separation as f64,
        k as f64,
        step.max(1.0e-6) as f64,
    )
    .unwrap_or(0.0) as f32
}

pub fn guidance_f32(z: f32, y: f32, separation: f32, k: f32, step: f32) -> [f32; 2] {
    guidance(
        z as f64,
        y as f64,
        separation as f64,
        k as f64,
        step.max(1.0e-6) as f64,
        1.0,
        0.0,
    )
    .map(|value| [value[0] as f32, value[1] as f32])
    .unwrap_or([0.0, 0.0])
}

pub fn guidance_scaled_f32(
    z: f32,
    y: f32,
    separation: f32,
    k: f32,
    step: f32,
    scale: f32,
) -> [f32; 2] {
    guidance(
        z as f64,
        y as f64,
        separation as f64,
        k as f64,
        step.max(1.0e-6) as f64,
        scale as f64,
        0.0,
    )
    .map(|value| [value[0] as f32, value[1] as f32])
    .unwrap_or([0.0, 0.0])
}

pub fn advect_to_screen_f32(
    z0: f32,
    y0: f32,
    z_screen: f32,
    separation: f32,
    k: f32,
) -> f32 {
    advect_path_f32(z0, y0, z_screen, separation, k)
        .last()
        .map_or(y0, |point| point[1])
}

pub fn advect_path_f32(
    z0: f32,
    y0: f32,
    z_screen: f32,
    separation: f32,
    k: f32,
) -> Vec<[f32; 2]> {
    let mut z = z0 as f64;
    let mut y = y0 as f64;
    let mut path = vec![[z0, y0]];
    let step = 0.02;
    let dt = 0.02;
    while z < z_screen as f64 {
        let velocity = match guidance(z, y, separation as f64, k as f64, step, 1.0, 0.0) {
            Ok(value) => value,
            Err(_) => break,
        };
        let zm = z + velocity[0] * dt * 0.5;
        let ym = y + velocity[1] * dt * 0.5;
        let mid = match guidance(zm, ym, separation as f64, k as f64, step, 1.0, 0.0) {
            Ok(value) => value,
            Err(_) => break,
        };
        z += mid[0] * dt;
        y += mid[1] * dt;
        path.push([z as f32, y as f32]);
        if mid[0] <= 0.0 {
            break;
        }
    }
    path
}

pub fn fringe_contrast_f32(screen_ys: &[f32], y_range: (f32, f32), bins: usize) -> f32 {
    let samples: Vec<f64> = screen_ys.iter().map(|value| *value as f64).collect();
    fringe_contrast(&samples, (y_range.0 as f64, y_range.1 as f64), bins) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quantum_potential_and_guidance_are_form_only() {
        let (separation, k, step) = (2.0, 3.0, 0.05);
        let q1 = quantum_potential(4.0, 0.7, separation, k, step).unwrap();
        let q2 = quantum_potential(4.0, 0.7, separation, k, step).unwrap();
        assert!((q1 - q2).abs() < 1.0e-12);
        // Scale/phase invariance of guidance (form, not amplitude).
        let g1 = guidance(4.0, 0.7, separation, k, step, 1.0, 0.0).unwrap();
        let g2 = guidance(4.0, 0.7, separation, k, step, 7.0, 1.4).unwrap();
        assert!((g1[0] - g2[0]).abs() < 1.0e-9);
        assert!((g1[1] - g2[1]).abs() < 1.0e-9);
        let q_scaled = quantum_potential_scaled(4.0, 0.7, separation, k, step, 7.0, 1.4);
        assert!((q1 - q_scaled).abs() < 2.0e-3);
    }

    fn quantum_potential_scaled(
        z: f64,
        y: f64,
        separation: f64,
        k: f64,
        step: f64,
        scale: f64,
        phase: f64,
    ) -> f64 {
        let amp = |dz: f64, dy: f64| {
            two_slit_psi(z + dz, y + dy, separation, k, scale, phase).norm()
        };
        let center = amp(0.0, 0.0);
        let laplacian =
            (amp(step, 0.0) + amp(-step, 0.0) + amp(0.0, step) + amp(0.0, -step) - 4.0 * center)
                / (step * step);
        -0.5 * laplacian / center
    }

    #[test]
    fn aharonov_bohm_flux_is_periodic_and_shifts_interference_fringes() {
        let (separation, k, z) = (2.0, 3.0, 4.0);
        let profile = |flux| screen_intensity(z, -4.0, 4.0, 401, separation, k, flux);
        let a = profile(0.0);
        let b = profile(std::f64::consts::TAU);
        let half = profile(std::f64::consts::PI);
        for (left, right) in a.iter().zip(&b) {
            assert!((left - right).abs() < 1.0e-9, "2π flux changed the intensity");
        }
        let max_delta = a
            .iter()
            .zip(&half)
            .map(|(left, right)| (left - right).abs())
            .fold(0.0f64, f64::max);
        assert!(max_delta > 0.05, "π flux did not shift fringes: {max_delta}");
    }

    #[test]
    fn guided_beables_bunch_into_fringes_while_linear_control_stays_uniform() {
        let (separation, k, step, dt) = (2.0, 3.0, 0.02, 0.02);
        let count = 140;
        let mut guided = Vec::with_capacity(count);
        let mut classical = Vec::with_capacity(count);
        for index in 0..count {
            let y0 = -5.4 + 10.8 * (index as f64 + 0.5) / count as f64;
            let path = advect_to_screen(0.3, y0, 14.0, separation, k, step, dt, 4000).unwrap();
            guided.push(path.last().unwrap()[1]);
            classical.push(y0);
        }
        let range = (-5.4, 5.4);
        let guided_contrast = fringe_contrast(&guided, range, 48);
        let classical_contrast = fringe_contrast(&classical, range, 48);
        assert!(guided_contrast > 0.45, "guided contrast {guided_contrast}");
        assert!(
            guided_contrast > classical_contrast + 0.25,
            "guided {guided_contrast} vs classical {classical_contrast}"
        );
    }
}
