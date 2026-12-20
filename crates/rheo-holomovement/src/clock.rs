//! One succession clock for the core (HM2). No per-object timers.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct HolomovementClock {
    tick: u64,
    dt: f64,
}

impl HolomovementClock {
    pub fn new(dt: f64) -> Result<Self, String> {
        if !dt.is_finite() || dt <= 0.0 {
            return Err("clock dt must be positive and finite".into());
        }
        Ok(Self { tick: 0, dt })
    }

    pub fn dt(&self) -> f64 {
        self.dt
    }

    pub fn tick(&self) -> u64 {
        self.tick
    }

    pub fn time(&self) -> f64 {
        self.tick as f64 * self.dt
    }

    pub fn advance(&mut self, steps: u64) -> Result<u64, String> {
        let next = self
            .tick
            .checked_add(steps)
            .ok_or_else(|| "clock tick overflow".to_string())?;
        self.tick = next;
        Ok(next)
    }

    pub fn advance_one(&mut self) -> Result<u64, String> {
        self.advance(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_clock_advances_monotonically_and_rejects_bad_dt() {
        assert!(HolomovementClock::new(0.0).is_err());
        assert!(HolomovementClock::new(f64::NAN).is_err());
        let mut clock = HolomovementClock::new(1.0 / 120.0).unwrap();
        assert_eq!(clock.tick(), 0);
        assert_eq!(clock.advance(4).unwrap(), 4);
        assert_eq!(clock.tick(), 4);
        assert!((clock.time() - 4.0 / 120.0).abs() < 1.0e-15);
        assert_eq!(clock.advance_one().unwrap(), 5);
    }
}
