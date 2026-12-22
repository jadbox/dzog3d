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

/// One sparse residual channel record. `measured` is false when the observer
/// residual loop has no independent measured target for that channel yet; it
/// is reported rather than silently omitted.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ResidualChannelSummary {
    pub channel: ResidualChannel,
    pub measured: bool,
    pub error_before: f32,
    pub error_after: f32,
    pub updates: usize,
    pub skipped: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

impl ResidualChannelSummary {
    pub fn validate(&self) -> Result<(), String> {
        for (name, value) in [
            ("error_before", self.error_before),
            ("error_after", self.error_after),
        ] {
            if !value.is_finite() || value < 0.0 {
                return Err(format!("residual channel {} {name} is invalid", self.channel as u8));
            }
        }
        Ok(())
    }
}

/// The acceptance decision attached to one residual re-enfolding pass.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ResidualDecision {
    pub acceptance: ResidualAcceptance,
    pub accepted: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refusal: Option<String>,
    pub channels: Vec<ResidualChannelSummary>,
    pub heldout_supports: usize,
}

impl ResidualDecision {
    pub fn validate(&self) -> Result<(), String> {
        self.acceptance.validate()?;
        for channel in &self.channels {
            channel.validate()?;
        }
        if self.accepted && self.refusal.is_some() {
            return Err("accepted residual decision cannot carry a refusal".into());
        }
        if !self.accepted && self.refusal.is_none() {
            return Err("refused residual decision must name its cause".into());
        }
        Ok(())
    }
}

/// Connectivity of the observed contact graph over all regions. A single
/// region is connected by definition; multiple regions must reach each other
/// through observed contacts (no silent split after re-enfolding).
pub fn contacts_connected(regions: usize, contacts: &[(u16, u16)]) -> bool {
    if regions <= 1 {
        return true;
    }
    let mut adjacency: Vec<Vec<usize>> = vec![Vec::new(); regions];
    for &(a, b) in contacts {
        let (a, b) = (a as usize, b as usize);
        if a < regions && b < regions && a != b {
            adjacency[a].push(b);
            adjacency[b].push(a);
        }
    }
    let mut seen = vec![false; regions];
    let mut stack = vec![0usize];
    seen[0] = true;
    let mut reached = 1usize;
    while let Some(node) = stack.pop() {
        for &next in &adjacency[node] {
            if !seen[next] {
                seen[next] = true;
                reached += 1;
                stack.push(next);
            }
        }
    }
    reached == regions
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
    fn contact_connectivity_requires_every_region_to_reach() {
        assert!(contacts_connected(0, &[]));
        assert!(contacts_connected(1, &[]));
        assert!(contacts_connected(2, &[(0, 1)]));
        assert!(!contacts_connected(3, &[(0, 1)]));
        assert!(contacts_connected(3, &[(0, 1), (1, 2)]));
        assert!(!contacts_connected(3, &[(0, 1), (0, 1)]));
    }

    #[test]
    fn decision_requires_named_refusal_and_valid_channels() {
        let acceptance = accepted();
        let base = ResidualDecision {
            acceptance,
            accepted: false,
            refusal: Some("residual refused: held-out error did not fall".into()),
            channels: vec![ResidualChannelSummary {
                channel: ResidualChannel::Material,
                measured: true,
                error_before: 0.4,
                error_after: 0.3,
                updates: 2,
                skipped: 1,
                note: None,
            }],
            heldout_supports: 3,
        };
        base.validate().unwrap();
        let mut invalid = base.clone();
        invalid.refusal = None;
        assert!(invalid.validate().is_err());
        let mut accepted_ok = base;
        accepted_ok.accepted = true;
        accepted_ok.refusal = None;
        accepted_ok.validate().unwrap();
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
