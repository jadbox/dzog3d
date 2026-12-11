//! V3 P6: a shared-phase swarm. One carrier field S(x, z) — a Chladni mode
//! plus an optional obstacle barrier — and one descent law for every agent:
//! `p -= α·∇S(p)`. There are no pairwise terms, no per-agent parameters, and
//! no steering code beyond the field: formation is settlement into the
//! carrier's nodal valleys, and flexing around the obstacle is the barrier
//! reshaping those valleys. Falsifier #15: if formation needed pairwise
//! rules, there would be no pool — only parts.

use rheo_dzog::pilot::PilotField;

/// The one shared field every agent reads.
#[derive(Clone, Debug)]
pub struct SwarmField {
    /// Carrier wavenumbers (rad/unit) on x and z.
    pub kx: f32,
    pub kz: f32,
    /// Carrier amplitude. Positive scaling changes no minimum and no basin
    /// (the form law); it only reparametrises descent speed.
    pub amplitude: f32,
    /// Domain extent [0, lx] × [0, lz].
    pub extent: [f32; 2],
    /// Optional obstacle: (centre, radius, barrier height). The barrier is
    /// part of the shared field, not per-agent avoidance.
    pub obstacle: Option<([f32; 2], f32, f32)>,
}

impl SwarmField {
    pub fn new(nx: usize, nz: usize, extent: [f32; 2], obstacle: Option<([f32; 2], f32, f32)>) -> Self {
        Self {
            kx: std::f32::consts::TAU * nx as f32 / extent[0],
            kz: std::f32::consts::TAU * nz as f32 / extent[1],
            amplitude: 1.0,
            extent,
            obstacle,
        }
    }

    /// S(p) = A·cos(kx·x)·cos(kz·z) + barrier(p).
    pub fn potential(&self, p: [f32; 2]) -> f32 {
        let mut s = self.amplitude * (self.kx * p[0]).cos() * (self.kz * p[1]).cos();
        if let Some((c, _r, height)) = self.obstacle {
            s += height * self.barrier(p, c);
        }
        s
    }

    /// Analytic gradient of `potential`.
    pub fn gradient(&self, p: [f32; 2]) -> [f32; 2] {
        let mut g = [
            -self.amplitude * self.kx * (self.kx * p[0]).sin() * (self.kz * p[1]).cos(),
            -self.amplitude * self.kz * (self.kz * p[1]).sin() * (self.kx * p[0]).cos(),
        ];
        if let Some((c, radius, height)) = self.obstacle {
            let sigma = (0.5 * radius).max(1.0e-3);
            let d = [p[0] - c[0], p[1] - c[1]];
            let falloff = (-(d[0] * d[0] + d[1] * d[1]) / (2.0 * sigma * sigma)).exp();
            g[0] += height * falloff * (-d[0] / (sigma * sigma));
            g[1] += height * falloff * (-d[1] / (sigma * sigma));
        }
        g
    }

    fn barrier(&self, p: [f32; 2], c: [f32; 2]) -> f32 {
        let (_, radius, _) = self.obstacle.unwrap();
        let sigma = (0.5 * radius).max(1.0e-3);
        let d2 = (p[0] - c[0]).powi(2) + (p[1] - c[1]).powi(2);
        (-d2 / (2.0 * sigma * sigma)).exp()
    }

    /// A descent step guaranteed stable for this field: α under the inverse
    /// of the largest carrier/barrier curvature scale.
    pub fn stable_alpha(&self) -> f32 {
        let mut curvature = self.kx * self.kx + self.kz * self.kz;
        if let Some((_, radius, height)) = self.obstacle {
            let sigma = (0.5 * radius).max(1.0e-3);
            curvature += height / (sigma * sigma);
        }
        0.4 / curvature.max(1.0e-6)
    }

    /// Unperturbed lattice minima of the carrier inside the domain,
    /// excluding any inside the obstacle disc (the barrier fills those).
    /// Product minima -A sit where exactly one cosine is -1: odd multiples
    /// of π/k (half-integer lattice) paired with even multiples (integer).
    pub fn minima(&self) -> Vec<[f32; 2]> {
        let nx = (self.kx * self.extent[0] / std::f32::consts::TAU).round() as i32;
        let nz = (self.kz * self.extent[1] / std::f32::consts::TAU).round() as i32;
        let odd = |n: i32, extent: f32| -> Vec<f32> {
            (0..n)
                .map(|m| extent * (2 * m + 1) as f32 / (2.0 * n.max(1) as f32))
                .collect()
        };
        let even = |n: i32, extent: f32| -> Vec<f32> {
            (0..=n)
                .map(|m| extent * m as f32 / n.max(1) as f32)
                .collect()
        };
        let mut out = Vec::new();
        for x in odd(nx, self.extent[0]) {
            for z in even(nz, self.extent[1]) {
                out.push([x, z]);
            }
        }
        for x in even(nx, self.extent[0]) {
            for z in odd(nz, self.extent[1]) {
                out.push([x, z]);
            }
        }
        if let Some((c, radius, _)) = self.obstacle {
            out.retain(|p| {
                (p[0] - c[0]).powi(2) + (p[1] - c[1]).powi(2) >= radius * radius
            });
        }
        out
    }
}

impl PilotField for SwarmField {
    fn guidance(&self, position: [f32; 3]) -> [f32; 3] {
        // The carrier lives on the x/z plane; y is the invariant normal.
        let gradient = self.gradient([position[0], position[2]]);
        [-gradient[0], 0.0, -gradient[1]]
    }
}

/// Formation quality after settling, measured against the carrier lattice.
#[derive(Clone, Debug)]
pub struct FormationReport {
    /// Fraction of agents whose final gradient is ~0 (settled at an extremum).
    pub settled_fraction: f32,
    /// RMS distance to the assigned (outside-obstacle) lattice minimum.
    pub assignment_rms: f32,
    /// Largest assignment distance.
    pub assignment_max: f32,
    /// Agents inside the obstacle disc (must be 0 when one is present).
    pub intrusions: usize,
    /// Nearest-minimum index per agent (the assignment itself).
    pub assignment: Vec<usize>,
}

/// Agents under the one descent law. The whole swarm reads `field`; agents
/// never read each other.
pub struct Swarm {
    pub field: SwarmField,
    pub agents: Vec<[f32; 2]>,
    alpha: f32,
}

impl Swarm {
    pub fn new(field: SwarmField, agents: Vec<[f32; 2]>) -> Self {
        let alpha = field.stable_alpha();
        Self {
            field,
            agents,
            alpha,
        }
    }

    /// Deterministic scatter (xorshift64) over the domain, outside any
    /// obstacle disc — spawn exclusion is a property of the field, stated
    /// once, not per-agent logic.
    pub fn scatter(field: SwarmField, count: usize, seed: u64) -> Self {
        let mut state = seed.max(1);
        let mut next = move || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            (state >> 11) as f32 / (1u64 << 53) as f32
        };
        let mut agents = Vec::with_capacity(count);
        while agents.len() < count {
            let p = [
                next() * field.extent[0],
                next() * field.extent[1],
            ];
            if let Some((c, radius, _)) = field.obstacle {
                let d2 = (p[0] - c[0]).powi(2) + (p[1] - c[1]).powi(2);
                if d2 < radius * radius {
                    continue;
                }
            }
            agents.push(p);
        }
        Self::new(field, agents)
    }

    /// One descent step for every agent. This is the entire steering law.
    pub fn step(&mut self) {
        for agent in &mut self.agents {
            // The same PilotField guidance the body and two-slit paths use;
            // the carrier is a phase field, α is its descent step. y is the
            // invariant normal of the 2D carrier plane.
            let v = self.field.guidance([agent[0], 0.0, agent[1]]);
            agent[0] += self.alpha * v[0];
            agent[1] += self.alpha * v[2];
            agent[0] = agent[0].clamp(0.0, self.field.extent[0]);
            agent[1] = agent[1].clamp(0.0, self.field.extent[1]);
        }
    }

    pub fn settle(&mut self, steps: usize) {
        for _ in 0..steps {
            self.step();
        }
    }

    pub fn formation(&self) -> FormationReport {
        let minima = self.field.minima();
        let mut assignment = Vec::with_capacity(self.agents.len());
        let mut dist2_sum = 0.0f32;
        let mut dist_max = 0.0f32;
        let mut settled = 0usize;
        let mut intrusions = 0usize;
        for agent in &self.agents {
            let g = self.field.gradient(*agent);
            if (g[0] * g[0] + g[1] * g[1]).sqrt() < 1.0e-2 {
                settled += 1;
            }
            if let Some((c, radius, _)) = self.field.obstacle {
                let d2 = (agent[0] - c[0]).powi(2) + (agent[1] - c[1]).powi(2);
                if d2 < radius * radius {
                    intrusions += 1;
                }
            }
            let mut best = (usize::MAX, f32::INFINITY);
            for (index, minimum) in minima.iter().enumerate() {
                let d2 = (agent[0] - minimum[0]).powi(2) + (agent[1] - minimum[1]).powi(2);
                if d2 < best.1 {
                    best = (index, d2);
                }
            }
            assignment.push(best.0);
            dist2_sum += best.1;
            dist_max = dist_max.max(best.1.sqrt());
        }
        FormationReport {
            settled_fraction: settled as f32 / self.agents.len().max(1) as f32,
            assignment_rms: (dist2_sum / self.agents.len().max(1) as f32).sqrt(),
            assignment_max: dist_max,
            intrusions,
            assignment,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settled_swarm(with_obstacle: bool) -> (Swarm, FormationReport) {
        let obstacle = with_obstacle.then_some(([6.0, 6.0], 1.5, 3.0));
        let field = SwarmField::new(3, 3, [12.0, 12.0], obstacle);
        let mut swarm = Swarm::scatter(field, 48, 7);
        swarm.settle(4000);
        let report = swarm.formation();
        (swarm, report)
    }

    #[test]
    fn swarm_settles_into_carrier_minima_without_pairwise_rules() {
        let (_swarm, report) = settled_swarm(false);
        println!("formation empty field: {report:?}");
        assert!(
            report.settled_fraction >= 0.9,
            "settled {}",
            report.settled_fraction
        );
        assert!(
            report.assignment_rms < 0.35,
            "rms {} (lattice spacing 2.0)",
            report.assignment_rms
        );
    }

    #[test]
    fn swarm_flexes_around_the_obstacle_and_still_settles() {
        let (_swarm, report) = settled_swarm(true);
        println!("formation obstacle: {report:?}");
        assert_eq!(report.intrusions, 0, "agents inside the obstacle");
        assert!(
            report.settled_fraction >= 0.9,
            "settled {}",
            report.settled_fraction
        );
        assert!(
            report.assignment_rms < 0.35,
            "rms {} to outside minima",
            report.assignment_rms
        );
    }

    #[test]
    fn formation_assignment_is_amplitude_invariant() {
        // Falsifier #14 at the swarm level: scaling the carrier amplitude
        // changes descent speed only — every agent settles in the same basin.
        let field1 = SwarmField::new(3, 3, [12.0, 12.0], None);
        let mut swarm1 = Swarm::scatter(field1, 48, 7);
        swarm1.settle(4000);
        let mut field2 = SwarmField::new(3, 3, [12.0, 12.0], None);
        field2.amplitude = 2.5;
        let mut swarm2 = Swarm::scatter(field2, 48, 7);
        swarm2.settle(4000);
        assert_eq!(
            swarm1.formation().assignment,
            swarm2.formation().assignment,
            "amplitude scaling changed basins"
        );
    }
}
