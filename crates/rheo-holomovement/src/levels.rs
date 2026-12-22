//! HM9 nested subtle levels: arbitrary-depth two-way active-information
//! coupling over one shared clock/state. No level is terminal by construction;
//! every adjacent pair exchanges Hermitian coupling in both directions.

use crate::clock::HolomovementClock;
use crate::complex::{Complex, ComplexMatrix};
use crate::propagator::ContinuousGenerator;

#[derive(Clone, Debug, PartialEq)]
pub struct SubtleLevel {
    pub index: usize,
    pub value: Complex,
    /// Coupling from this level to its lower (i-1) neighbor.
    pub coupling_down: f64,
    /// Coupling from this level to its upper (i+1) neighbor.
    pub coupling_up: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SubtleHierarchy {
    pub levels: Vec<SubtleLevel>,
    pub clock: HolomovementClock,
    pub coupling: f64,
}

impl SubtleHierarchy {
    /// Build an arbitrary-depth chain (minimum 2 levels) with uniform two-way
    /// adjacent coupling. There is no fixed top/bottom role beyond the open
    /// chain boundary; every level participates in the same rule.
    pub fn chain(
        depth: usize,
        initial: &[Complex],
        coupling: f64,
        dt: f64,
    ) -> Result<Self, String> {
        if depth < 2 || initial.len() != depth {
            return Err("subtle hierarchy requires at least two matching levels".into());
        }
        if !coupling.is_finite() || coupling < 0.0 {
            return Err("subtle-level coupling must be finite and non-negative".into());
        }
        if initial.iter().any(|value| !value.is_finite()) {
            return Err("subtle-level initial value is not finite".into());
        }
        let clock = HolomovementClock::new(dt)?;
        let levels = initial
            .iter()
            .enumerate()
            .map(|(index, value)| SubtleLevel {
                index,
                value: *value,
                coupling_down: if index > 0 { coupling } else { 0.0 },
                coupling_up: if index + 1 < depth { coupling } else { 0.0 },
            })
            .collect();
        Ok(Self {
            levels,
            clock,
            coupling,
        })
    }

    pub fn norm_sq(&self) -> f64 {
        self.levels.iter().map(|level| level.value.norm_sq()).sum()
    }

    /// One shared-clock step: `ψ' = T ψ` for the Hermitian nearest-neighbor
    /// coupling matrix with symmetric upward/downward links.
    pub fn step(&mut self) -> Result<(), String> {
        let n = self.levels.len();
        let mut rows = vec![vec![Complex::ZERO; n]; n];
        for level in &self.levels {
            rows[level.index][level.index] = Complex::new(0.0, 0.0);
            if level.index > 0 && level.coupling_down > 0.0 {
                rows[level.index][level.index - 1] =
                    Complex::new(level.coupling_down, 0.0);
            }
            if level.index + 1 < n && level.coupling_up > 0.0 {
                rows[level.index][level.index + 1] = Complex::new(level.coupling_up, 0.0);
            }
        }
        let matrix = ComplexMatrix::from_rows(&rows)?;
        let generator = ContinuousGenerator::new(matrix)?;
        let propagator = generator.cayley_propagator(self.clock.dt())?;
        let state: Vec<Complex> = self.levels.iter().map(|level| level.value).collect();
        let evolved = propagator.unfold(&state)?;
        for (level, value) in self.levels.iter_mut().zip(evolved) {
            level.value = value;
        }
        self.clock.advance_one()?;
        Ok(())
    }

    /// Number of active two-way links (both directions non-zero) in the chain.
    pub fn active_two_way_links(&self) -> usize {
        self.levels
            .windows(2)
            .filter(|pair| {
                let lower = &pair[0];
                let upper = &pair[1];
                lower.coupling_up > 0.0 && upper.coupling_down > 0.0
            })
            .count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn initial(depth: usize) -> Vec<Complex> {
        (0..depth)
            .map(|index| {
                if index == 0 {
                    Complex::ONE
                } else {
                    Complex::new(0.1 * index as f64, 0.05)
                }
            })
            .collect()
    }

    #[test]
    fn arbitrary_depth_two_way_coupling_changes_dynamics() {
        let mut two_way = SubtleHierarchy::chain(4, &initial(4), 0.7, 0.2).unwrap();
        let mut uncoupled = SubtleHierarchy::chain(4, &initial(4), 0.0, 0.2).unwrap();
        let mut one_way = SubtleHierarchy::chain(4, &initial(4), 0.7, 0.2).unwrap();
        for level in &mut one_way.levels {
            level.coupling_down = 0.0;
        }
        let before = two_way.levels.clone();
        let uncoupled_before = uncoupled.levels.clone();
        assert_eq!(one_way.active_two_way_links(), 0);
        assert!(one_way.step().is_err(), "non-Hermitian one-way mutant must fail");
        for _ in 0..6 {
            two_way.step().unwrap();
            uncoupled.step().unwrap();
        }
        assert_eq!(two_way.active_two_way_links(), 3);
        assert_eq!(uncoupled.active_two_way_links(), 0);
        assert_ne!(two_way.levels, before);
        assert_ne!(two_way.levels, uncoupled.levels);
        assert_eq!(uncoupled.levels, uncoupled_before);
        assert!((two_way.norm_sq() - initial(4).iter().map(|v| v.norm_sq()).sum::<f64>()).abs() < 1.0e-9);
        assert_eq!(two_way.clock.tick(), 6);
    }

    #[test]
    fn no_hardcoded_terminal_level_and_invalid_chains_rejected() {
        let mut two = SubtleHierarchy::chain(2, &initial(2), 0.4, 0.1).unwrap();
        let mut three = SubtleHierarchy::chain(3, &initial(3), 0.4, 0.1).unwrap();
        assert_eq!(two.active_two_way_links(), 1);
        assert_eq!(three.active_two_way_links(), 2);
        two.step().unwrap();
        three.step().unwrap();
        assert!(two.levels.iter().all(|level| level.value.is_finite()));
        assert!(three.levels.iter().all(|level| level.value.is_finite()));
        assert!(SubtleHierarchy::chain(1, &[Complex::ONE], 0.4, 0.1).is_err());
        assert!(SubtleHierarchy::chain(2, &[Complex::ONE], 0.4, 0.1).is_err());
        assert!(SubtleHierarchy::chain(2, &initial(2), -0.1, 0.1).is_err());
    }
}
