//! Acceptance law for sparse residual re-enfolding (G2 foundation).
//!
//! A residual may be re-enfolded only when held-out error and whole-consistency
//! energy both fall, contact connectivity holds, and no observed pixel/radiance
//! is upgraded. Otherwise the change is refused with a named cause.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResidualChannel {
    Geometry,
    Material,
    Aperture,
    Light,
    Objects,
    LevelTopology,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ResidualAcceptance {
    pub heldout_error_before: f32,
    pub heldout_error_after: f32,
    pub consistency_before: f32,
    pub consistency_after: f32,
    pub contact_connected_before: bool,
    pub contact_connected_after: bool,
    pub observed_pixels_upgraded: usize,
}

impl ResidualAcceptance {
    pub fn validate(&self) -> Result<(), String> {
        for (name, value) in [
            ("heldout_error_before", self.heldout_error_before),
            ("heldout_error_after", self.heldout_error_after),
            ("consistency_before", self.consistency_before),
            ("consistency_after", self.consistency_after),
        ] {
            if !value.is_finite() || value < 0.0 {
                return Err(format!("residual acceptance: {name} is invalid"));
            }
        }
        Ok(())
    }

    /// Accept only a strict improvement on both axes while connectivity holds
    /// and no observed pixel is upgraded. Every refusal names its cause.
    pub fn evaluate(&self) -> Result<(), String> {
        self.validate()?;
        if self.observed_pixels_upgraded > 0 {
            return Err(format!(
                "residual refused: {} observed pixel(s)/radiance upgraded",
                self.observed_pixels_upgraded
            ));
        }
        if !self.contact_connected_before || !self.contact_connected_after {
            return Err("residual refused: contact connectivity broken".to_string());
        }
        if self.heldout_error_after >= self.heldout_error_before {
            return Err(format!(
                "residual refused: held-out error did not fall ({:.6} -> {:.6})",
                self.heldout_error_before, self.heldout_error_after
            ));
        }
        if self.consistency_after >= self.consistency_before {
            return Err(format!(
                "residual refused: whole-consistency energy did not fall ({:.6} -> {:.6})",
                self.consistency_before, self.consistency_after
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn accepted() -> ResidualAcceptance {
        ResidualAcceptance {
            heldout_error_before: 0.40,
            heldout_error_after: 0.32,
            consistency_before: 1.2,
            consistency_after: 0.9,
            contact_connected_before: true,
            contact_connected_after: true,
            observed_pixels_upgraded: 0,
        }
    }

    #[test]
    fn residual_accepts_only_when_both_axes_fall_contact_holds_and_no_upgrade() {
        let base = accepted();
        assert!(base.evaluate().is_ok());

        let mut no_heldout = base;
        no_heldout.heldout_error_after = base.heldout_error_before;
        assert!(no_heldout
            .evaluate()
            .expect_err("no held-out drop")
            .contains("held-out error did not fall"));

        let mut energy_rose = base;
        energy_rose.consistency_after = base.consistency_before + 0.01;
        assert!(energy_rose
            .evaluate()
            .expect_err("energy rose")
            .contains("whole-consistency energy did not fall"));

        let mut disconnected = base;
        disconnected.contact_connected_after = false;
        assert!(disconnected
            .evaluate()
            .expect_err("connectivity broken")
            .contains("contact connectivity broken"));

        let mut upgraded = base;
        upgraded.observed_pixels_upgraded = 1;
        assert!(upgraded
            .evaluate()
            .expect_err("observed upgrade")
            .contains("observed pixel"));

        let mut invalid = base;
        invalid.heldout_error_after = f32::NAN;
        assert!(invalid.evaluate().is_err());
    }
}
