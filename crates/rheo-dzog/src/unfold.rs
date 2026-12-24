//! Unified `Enfolded ⇄ Unfolded → Re-enfolded` lifecycle record.
//!
//! Every door, prop, destructible region, and dynamic membrane in a level
//! shares this single state transition contract:
//! - While `Enfolded`: static geometry, zero CPU integration, zero dynamic upload.
//! - On interaction / impulse / support wake-up: transitions to `Unfolded`.
//! - Once idle beyond `settle_delay`: returns `true` on transition back to
//!   `Enfolded`, letting the host stamp its new rest state into support and
//!   residual storage so dynamic cost returns to zero.

/// Whether a process is at rest (enfolded) or actively changing (unfolded).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum FoldState {
    Enfolded,
    Unfolded,
}

/// One lifecycle state machine shared by every dynamic form.
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub struct UnfoldHandle {
    pub state: FoldState,
    pub idle_secs: f32,
    pub settle_delay: f32,
    pub wakes: u64,
    pub refolds: u64,
}

impl UnfoldHandle {
    pub const fn new(settle_delay: f32) -> Self {
        Self {
            state: FoldState::Enfolded,
            idle_secs: 0.0,
            settle_delay,
            wakes: 0,
            refolds: 0,
        }
    }

    pub fn is_unfolded(&self) -> bool {
        self.state == FoldState::Unfolded
    }

    /// Transition `Enfolded → Unfolded` (or reset idle timer if already active).
    pub fn wake(&mut self) {
        self.idle_secs = 0.0;
        if self.state == FoldState::Enfolded {
            self.state = FoldState::Unfolded;
            self.wakes = self.wakes.saturating_add(1);
        }
    }

    /// Advance idle timer. Returns `true` on the exact tick that re-enfolds
    /// `Unfolded → Enfolded`.
    pub fn tick(&mut self, active: bool, dt: f32) -> bool {
        if self.state == FoldState::Enfolded {
            return false;
        }
        if active {
            self.idle_secs = 0.0;
            return false;
        }
        self.idle_secs += dt.max(0.0);
        if self.idle_secs >= self.settle_delay {
            self.state = FoldState::Enfolded;
            self.idle_secs = 0.0;
            self.refolds = self.refolds.saturating_add(1);
            return true;
        }
        false
    }
}

/// Aggregated live lifecycle counters shown in HUD / title / frame ledger.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UnfoldTelemetry {
    pub unfolded: usize,
    pub refolds: u64,
    pub wakes: u64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lifecycle_unfolds_on_wake_and_refolds_after_idle_delay() {
        let mut h = UnfoldHandle::new(0.25);
        assert!(!h.is_unfolded());
        assert!(!h.tick(false, 1.0));
        h.wake();
        assert!(h.is_unfolded());
        assert_eq!(h.wakes, 1);
        assert!(!h.tick(true, 0.5));
        assert!(!h.tick(false, 0.15));
        assert!(h.is_unfolded());
        assert!(h.tick(false, 0.15));
        assert!(!h.is_unfolded());
        assert_eq!(h.refolds, 1);
    }
}
