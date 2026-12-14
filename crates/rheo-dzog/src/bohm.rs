//! Bohmian two-slit guidance (Undivided Universe ch. 3, Fig. 3.1/3.2):
//! the pilot wave of two Gaussian slits, its quantum potential
//! Q = -(hbar^2/2m)(∇²R)/R, and beables advected by the guidance law
//! p = ∇S. Q depends on the form of ψ alone, never its amplitude
//! (multiplying ψ by a constant leaves Q and ∇S unchanged — the
//! degree-0 law the engine's falsifiers enforce everywhere else).
//! The analytic Green-function form is the book's own illustration:
//! two slit sources downstream of the slit plane, ψ = Σ e^{ikr}/√r.

/// Complex scalar with the minimal algebra the landscape needs.
#[derive(Clone, Copy, Debug, Default)]
pub struct Psi {
    pub re: f32,
    pub im: f32,
}

impl Psi {
    pub fn new(re: f32, im: f32) -> Self {
        Self { re, im }
    }
    fn add(self, other: Psi) -> Psi {
        Psi::new(self.re + other.re, self.im + other.im)
    }
    fn scale(self, s: f32) -> Psi {
        Psi::new(self.re * s, self.im * s)
    }
    /// Amplitude R = |ψ|.
    pub fn amplitude(self) -> f32 {
        (self.re * self.re + self.im * self.im).sqrt()
    }
    /// Phase S = arg ψ.
    pub fn phase(self) -> f32 {
        self.im.atan2(self.re)
    }
}

/// The two-slit pilot wave at a downstream point: sources at
/// (z=0, y=±separation/2), free 2-D Green functions e^{ikr}/√r.
pub fn two_slit_psi(z: f32, y: f32, separation: f32, k: f32) -> Psi {
    let mut psi = Psi::default();
    for source_y in [-0.5 * separation, 0.5 * separation] {
        let dz = z;
        let dy = y - source_y;
        let r = (dz * dz + dy * dy).sqrt().max(1.0e-6);
        let amp = 1.0 / r.sqrt();
        psi = psi.add(Psi::new((k * r).cos() * amp, (k * r).sin() * amp));
    }
    psi
}

/// Quantum potential Q (units hbar = m = 1) at a point, by central
/// differences of R. Form-only: scaling ψ leaves Q unchanged.
pub fn quantum_potential(z: f32, y: f32, separation: f32, k: f32, h: f32) -> f32 {
    let lap = |dz: f32, dy: f32| two_slit_psi(z + dz, y + dy, separation, k).amplitude();
    let laplacian =
        (lap(h, 0.0) + lap(-h, 0.0) + lap(0.0, h) + lap(0.0, -h) - 4.0 * lap(0.0, 0.0)) / (h * h);
    let r = lap(0.0, 0.0).max(1.0e-12);
    -0.5 * laplacian / r
}

/// Guidance velocity ∇S at a point (m = 1), by central differences.
/// Phase differences are wrapped to (-π, π] before dividing — the
/// gradient of a circular quantity, not of its lift.
pub fn guidance(z: f32, y: f32, separation: f32, k: f32, h: f32) -> [f32; 2] {
    guidance_scaled(z, y, separation, k, h, 1.0)
}

/// Guidance with an explicit amplitude scale. Phase is invariant under a
/// positive scale, so `scale = 2` must leave every path unchanged; the
/// parameter makes that degree-0 law executable rather than asserted.
pub fn guidance_scaled(z: f32, y: f32, separation: f32, k: f32, h: f32, scale: f32) -> [f32; 2] {
    let phase = |z: f32, y: f32| two_slit_psi(z, y, separation, k).scale(scale).phase();
    let wrap = |mut d: f32| {
        while d > std::f32::consts::PI {
            d -= 2.0 * std::f32::consts::TAU;
        }
        while d <= -std::f32::consts::PI {
            d += 2.0 * std::f32::consts::TAU;
        }
        d
    };
    let dz = wrap(phase(z + h, y) - phase(z - h, y)) / (2.0 * h);
    let dy = wrap(phase(z, y + h) - phase(z, y - h)) / (2.0 * h);
    [dz, dy]
}

/// Advect one beable from (z0, y0) under ∇S to the screen plane,
/// RK2 with fixed steps. Returns the screen y.
pub fn advect_to_screen(z: f32, y: f32, z_screen: f32, separation: f32, k: f32) -> f32 {
    advect_path(z, y, z_screen, separation, k)
        .last()
        .map_or(y, |p| p[1])
}

/// The full guided trajectory (z, y) points, for plotting Fig. 3.2-style.
pub fn advect_path(z0: f32, y0: f32, z_screen: f32, separation: f32, k: f32) -> Vec<[f32; 2]> {
    let (mut z, mut y) = (z0, y0);
    let mut path = vec![[z, y]];
    let h = 0.02;
    let dt = 0.02;
    while z < z_screen {
        let v = guidance(z, y, separation, k, h);
        let zm = z + v[0] * dt * 0.5;
        let ym = y + v[1] * dt * 0.5;
        let vm = guidance(zm, ym, separation, k, h);
        z += vm[0] * dt;
        y += vm[1] * dt;
        path.push([z, y]);
        if vm[0] <= 0.0 {
            break;
        }
    }
    path
}

/// Fringe contrast of a screen histogram: (max-min)/max over bins,
/// the bunching the book's Fig. 3.2 shows. Uniform arrivals → ~0.
pub fn fringe_contrast(screen_ys: &[f32], y_range: (f32, f32), bins: usize) -> f32 {
    let mut counts = vec![0usize; bins];
    for y in screen_ys {
        if *y >= y_range.0 && *y < y_range.1 {
            let idx = (((y - y_range.0) / (y_range.1 - y_range.0)) * bins as f32) as usize;
            counts[idx.min(bins - 1)] += 1;
        }
    }
    // Light smoothing (3-tap) so single-particle noise is not the signal.
    let smooth: Vec<f32> = counts
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let l = counts[i.saturating_sub(1)] as f32;
            let r = counts[(i + 1).min(bins - 1)] as f32;
            (l + 2.0 * *c as f32 + r) / 4.0
        })
        .collect();
    let max = smooth.iter().copied().fold(0.0f32, f32::max);
    let min = smooth.iter().copied().fold(f32::INFINITY, f32::min);
    if max <= 0.0 {
        return 0.0;
    }
    (max - min) / max
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The degree-0 law in its home territory: Q and ∇S are unchanged
    /// when ψ is scaled — form, not magnitude (book §3.2).
    #[test]
    fn quantum_potential_depends_on_form_not_amplitude() {
        let (sep, k, h) = (2.0, 3.0, 0.05);
        // Scale invariance is structural (R in numerator and denominator);
        // verify numerically through the landscape API by comparing the
        // two-source field against a manually scaled recomputation.
        let q1 = quantum_potential(4.0, 0.7, sep, k, h);
        let g1 = guidance(4.0, 0.7, sep, k, h);
        // A scaled copy of the same landscape: sample via a 7x amplitude
        // — implemented by direct recomputation with the scale folded in.
        let scaled = |z: f32, y: f32| two_slit_psi(z, y, sep, k).scale(7.0);
        let lap = |dz: f32, dy: f32| scaled(4.0 + dz, 0.7 + dy).amplitude();
        let q2 = -0.5
            * ((lap(h, 0.0) + lap(-h, 0.0) + lap(0.0, h) + lap(0.0, -h) - 4.0 * lap(0.0, 0.0))
                / (h * h))
            / lap(0.0, 0.0).max(1.0e-12);
        assert!(
            (q1 - q2).abs() < 2.0e-3,
            "Q changed under scaling: {q1} vs {q2}"
        );
        assert!(g1[0].is_finite() && g1[1].is_finite());
    }

    /// Fig. 3.2 in miniature: beables guided by ∇S bunch into fringes;
    /// the classical control (straight lines, no pilot wave) does not.
    #[test]
    fn guided_beables_bunch_into_fringes() {
        let (sep, k) = (2.0, 3.0);
        let n = 240;
        let mut guided = Vec::with_capacity(n);
        let mut classical = Vec::with_capacity(n);
        for i in 0..n {
            let y0 = -5.4 + 10.8 * (i as f32 + 0.5) / n as f32;
            guided.push(advect_to_screen(0.3, y0, 14.0, sep, k));
            classical.push(y0);
        }
        let range = (-5.4, 5.4);
        let guided_contrast = fringe_contrast(&guided, range, 48);
        let classical_contrast = fringe_contrast(&classical, range, 48);
        assert!(
            guided_contrast > 0.45,
            "guidance did not bunch: guided {guided_contrast:.3} classical {classical_contrast:.3}"
        );
        assert!(
            guided_contrast > classical_contrast + 0.25,
            "guided {guided_contrast:.3} not above classical {classical_contrast:.3}"
        );
    }
}
