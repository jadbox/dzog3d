//! Thin-shell projection: a 3D cloth section, not a scalar heightfield.
//!
//! Position-based dynamics on one grid: in-plane structural links, shear and
//! bending links, gravity, a clamped roof row, and strain-driven shell damage.
//! The record is the same `MaterialSection` as the bulk and the renderer; a
//! tear is damage crossing the fracture energy, never a scripted hole.

use crate::damage::UniaxialState;
use crate::material::MaterialSection;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkKind {
    Structural,
    Shear,
    Bending,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShellLink {
    pub a: usize,
    pub b: usize,
    pub rest: f32,
    pub kind: LinkKind,
    /// The same damage state as the bulk projection: plastic strain,
    /// dissipation, damage, failed.
    pub state: UniaxialState,
    pub failed: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Shell {
    pub material: MaterialSection,
    pub grid: usize,
    pub spacing: f32,
    pub thickness: f32,
    pub positions: Vec<[f32; 3]>,
    pub previous: Vec<[f32; 3]>,
    pub rest: Vec<[f32; 3]>,
    pub clamped: Vec<bool>,
    pub links: Vec<ShellLink>,
    pub damping: f32,
    pub gravity: [f32; 3],
    pub iterations: usize,
}

impl Shell {
    /// A hanging cloth in the XY plane, clamped along the top row.
    pub fn hanging(material: MaterialSection, grid: usize, size: f32) -> Self {
        let spacing = size / (grid.saturating_sub(1)).max(1) as f32;
        let mut positions = Vec::with_capacity(grid * grid);
        let mut clamped = Vec::with_capacity(grid * grid);
        for row in 0..grid {
            for column in 0..grid {
                positions.push([
                    column as f32 * spacing,
                    row as f32 * spacing,
                    0.0,
                ]);
                clamped.push(row + 1 == grid);
            }
        }
        let rest = positions.clone();
        let mut links = Vec::new();
        let push = |a: usize, b: usize, kind: LinkKind, links: &mut Vec<ShellLink>| {
            let delta = [
                rest[a][0] - rest[b][0],
                rest[a][1] - rest[b][1],
                rest[a][2] - rest[b][2],
            ];
            let distance = (delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]).sqrt();
            links.push(ShellLink {
                a,
                b,
                rest: distance,
                kind,
                state: UniaxialState::default(),
                failed: false,
            });
        };
        for row in 0..grid {
            for column in 0..grid {
                let index = row * grid + column;
                if column + 1 < grid {
                    push(index, index + 1, LinkKind::Structural, &mut links);
                }
                if row + 1 < grid {
                    push(index, index + grid, LinkKind::Structural, &mut links);
                    if column + 1 < grid {
                        push(index, index + grid + 1, LinkKind::Shear, &mut links);
                    }
                    if column > 0 {
                        push(index, index + grid - 1, LinkKind::Shear, &mut links);
                    }
                }
                if column + 2 < grid {
                    push(index, index + 2, LinkKind::Bending, &mut links);
                }
                if row + 2 < grid {
                    push(index, index + 2 * grid, LinkKind::Bending, &mut links);
                }
            }
        }
        Self {
            material,
            grid,
            spacing,
            thickness: spacing * 0.2,
            positions,
            previous: rest.clone(),
            rest,
            clamped,
            links,
            damping: 1.2,
            gravity: [0.0, -9.81, 0.0],
            iterations: 8,
        }
    }

    /// Clamp the left and right columns: a banner under in-plane tension.
    pub fn clamp_columns(&mut self) {
        for row in 0..self.grid {
            self.clamped[row * self.grid] = true;
            self.clamped[row * self.grid + self.grid - 1] = true;
        }
    }

    pub fn step(&mut self, dt: f32) {
        if dt <= 0.0 {
            return;
        }
        for index in 0..self.positions.len() {
            if self.clamped[index] {
                self.positions[index] = self.rest[index];
                self.previous[index] = self.rest[index];
                continue;
            }
            let position = self.positions[index];
            let previous = self.previous[index];
            let mut next = [
                position[0] + (position[0] - previous[0]) * (1.0 - self.damping * dt),
                position[1] + (position[1] - previous[1]) * (1.0 - self.damping * dt)
                    + self.gravity[1] * dt * dt,
                position[2] + (position[2] - previous[2]) * (1.0 - self.damping * dt),
            ];
            if !next.iter().all(|value| value.is_finite()) {
                next = position;
            }
            self.previous[index] = position;
            self.positions[index] = next;
        }
        // Damage reads the predicted strain before the constraint projection;
        // a solved link is at rest length and would hide the stretch.
        self.damage(dt);
        self.solve(LinkKind::Structural);
        self.solve(LinkKind::Shear);
        self.solve(LinkKind::Bending);
    }

    fn solve(&mut self, kind: LinkKind) {
        let stiffness = match kind {
            LinkKind::Structural => 1.0,
            LinkKind::Shear => 0.7,
            LinkKind::Bending => 0.08,
        };
        for _ in 0..self.iterations {
            for link in &mut self.links {
                if link.failed || link.kind != kind {
                    continue;
                }
                let a = self.positions[link.a];
                let b = self.positions[link.b];
                let delta = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
                let length =
                    (delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]).sqrt();
                if length <= 1.0e-9 {
                    continue;
                }
                let difference = (length - link.rest) / length * stiffness;
                let correction = [
                    delta[0] * difference,
                    delta[1] * difference,
                    delta[2] * difference,
                ];
                let weight_a: f32 = if self.clamped[link.a] { 0.0 } else { 1.0 };
                let weight_b: f32 = if self.clamped[link.b] { 0.0 } else { 1.0 };
                let total = (weight_a + weight_b).max(1.0);
                for axis in 0..3 {
                    self.positions[link.a][axis] -= correction[axis] * weight_a / total;
                    self.positions[link.b][axis] += correction[axis] * weight_b / total;
                }
            }
        }
    }

    /// Structural strain drives shell damage through the one uniaxial law:
    /// plastic strain, dissipated work, damage, failed. The shell and the bulk
    /// read the same record and the same state; a tear is `failed`, not a
    /// scripted hole.
    fn damage(&mut self, _dt: f32) {
        let material = self.material;
        for link in &mut self.links {
            if link.failed || link.kind == LinkKind::Bending {
                continue;
            }
            let a = self.positions[link.a];
            let b = self.positions[link.b];
            let delta = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
            let length = (delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]).sqrt();
            let strain = (length - link.rest) / link.rest.max(1.0e-9);
            link.state.step(&material, strain);
            if link.state.failed {
                link.failed = true;
            }
        }
    }

    /// The arrow's in-plane drag: a moving capsule pulls cloth samples inside
    /// its radius along its own direction. The contact acts on the sheet's
    /// plane (a graze), so the response is an in-plane pull and fold, not a
    /// radial out-of-plane bulge. The pull is bounded per step; the solver and
    /// the clamped edges supply the reaction that tears the sheet.
    pub fn contact_capsule(
        &mut self,
        a: [f32; 3],
        b: [f32; 3],
        radius: f32,
        velocity: [f32; 3],
        dt: f32,
        friction: f32,
    ) {
        for index in 0..self.positions.len() {
            if self.clamped[index] {
                continue;
            }
            let point = self.positions[index];
            let (closest, _) = closest_on_segment(point, a, b);
            let offset = [
                point[0] - closest[0],
                point[1] - closest[1],
                point[2] - closest[2],
            ];
            let distance =
                (offset[0] * offset[0] + offset[1] * offset[1] + offset[2] * offset[2]).sqrt();
            if distance >= radius {
                continue;
            }
            let pull = friction * dt * (1.0 - distance / radius);
            for axis in 0..3 {
                self.positions[index][axis] += velocity[axis] * pull;
            }
        }
    }

    pub fn failed_links(&self) -> usize {
        self.links.iter().filter(|link| link.failed).count()
    }

    /// Maximum displacement along `axis` inside a band around `center`.
    pub fn displacement_in_band(&self, center: [f32; 3], half: [f32; 3], axis: usize) -> f32 {
        self.positions
            .iter()
            .enumerate()
            .filter(|(index, position)| {
                !self.clamped[*index]
                    && (position[0] - center[0]).abs() <= half[0]
                    && (position[1] - center[1]).abs() <= half[1]
                    && (position[2] - center[2]).abs() <= half[2]
            })
            .map(|(_, position)| position[axis] - center[axis])
            .fold(0.0f32, |value, delta| value.max(delta.abs()))
    }

    /// Maximum displacement outside a band: the radial-wave control.
    pub fn displacement_outside_band(
        &self,
        center: [f32; 3],
        half: [f32; 3],
        axis: usize,
    ) -> f32 {
        self.positions
            .iter()
            .enumerate()
            .filter(|(index, position)| {
                !self.clamped[*index]
                    && ((position[0] - center[0]).abs() > half[0]
                        || (position[1] - center[1]).abs() > half[1]
                        || (position[2] - center[2]).abs() > half[2])
            })
            .map(|(_, position)| position[axis] - center[axis])
            .fold(0.0f32, |value, delta| value.max(delta.abs()))
    }
}

fn closest_on_segment(point: [f32; 3], a: [f32; 3], b: [f32; 3]) -> ([f32; 3], f32) {
    let ab = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let ap = [point[0] - a[0], point[1] - a[1], point[2] - a[2]];
    let denominator = ab[0] * ab[0] + ab[1] * ab[1] + ab[2] * ab[2];
    let t = if denominator > 1.0e-12 {
        ((ap[0] * ab[0] + ap[1] * ab[1] + ap[2] * ab[2]) / denominator).clamp(0.0, 1.0)
    } else {
        0.0
    };
    ([a[0] + ab[0] * t, a[1] + ab[1] * t, a[2] + ab[2] * t], t)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cloth() -> MaterialSection {
        MaterialSection {
            stiffness: 0.5e9,
            density: 200.0,
            damage: crate::material::MaterialDamage {
                shear: 0.2e9,
                yield_strain: 0.02,
                hardening: 1.0e7,
                fracture_energy: 2.0e5,
                ..Default::default()
            },
            ..MaterialSection::default()
        }
    }

    #[test]
    fn a_clamped_cloth_sags_and_stays_finite() {
        let mut shell = Shell::hanging(cloth(), 16, 0.4);
        for _ in 0..400 {
            shell.step(1.0e-3);
        }
        assert!(shell.positions.iter().all(|p| p.iter().all(|v| v.is_finite())));
        let bottom = &shell.positions[0];
        assert!(bottom[1] < 0.0, "cloth did not sag: {bottom:?}");
        assert!(bottom[1] > -0.4, "cloth fell through its clamp: {bottom:?}");
        assert_eq!(shell.failed_links(), 0);
    }

    #[test]
    fn an_arrow_drag_pulls_the_cloth_and_tears_it() {
        let mut shell = Shell::hanging(cloth(), 16, 0.4);
        shell.clamp_columns();
        let mut arrow_x = -0.1f32;
        for _ in 0..800 {
            let a = [arrow_x, 0.18, 0.0];
            let b = [arrow_x + 0.08, 0.18, 0.0];
            shell.contact_capsule(a, b, 0.02, [2.0, 0.0, 0.0], 1.0e-3, 2.0);
            shell.step(1.0e-3);
            arrow_x += 2.0e-3;
        }
        let band_center = [0.2, 0.18, 0.0];
        let pull = shell.displacement_in_band(band_center, [0.14, 0.03, 0.2], 0);
        let out_of_plane = shell.displacement_in_band(band_center, [0.14, 0.03, 0.2], 2);
        assert!(pull > 0.02, "in-plane pull too small: {pull}");
        assert!(
            out_of_plane < pull * 0.4,
            "the response is a radial bulge, not an in-plane pull: pull {pull}, z {out_of_plane}"
        );
        assert!(shell.failed_links() > 0, "the arrow did not tear the cloth");
        let failed_near = shell
            .links
            .iter()
            .filter(|link| link.failed)
            .filter(|link| {
                let a = shell.positions[link.a];
                let b = shell.positions[link.b];
                ((a[1] + b[1]) * 0.5 - 0.18).abs() < 0.06
            })
            .count();
        let failed = shell.failed_links();
        assert!(
            failed_near * 2 >= failed,
            "tear is not at the arrow cross-section: {failed_near}/{failed}"
        );
    }
}
