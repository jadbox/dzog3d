//! Snapshot, branch, and digest reference (`docs/dzogplan.md` §4.5).
//!
//! A snapshot captures the continuum section and the complex field state for a
//! diagnostic branch. It is not a per-frame clone: the production branch copies
//! the active set and shares the frozen pool copy-on-write (P1/engine work).
//!
//! The digest is canonical over the frame-relevant state: section identity,
//! local/global configuration, roles, couplings, materials, sources, fit,
//! budget, and the full field arrays. Same state gives the same digest.

use serde::{Deserialize, Serialize};

use crate::continuum::{ContinuumSection, GlobalKind, PotentialKind, Representation};
use crate::coupling::CouplingRole;
use crate::gpe::GpeField;
use crate::provenance::{Authority, Origin, Role};

/// FNV-1a over canonical little-endian bytes. A reference digest, not a
/// cryptographic hash.
struct Hasher(u64);

impl Hasher {
    fn new() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }

    fn byte(&mut self, byte: u8) {
        self.0 ^= u64::from(byte);
        self.0 = self.0.wrapping_mul(0x100_0000_01b3);
    }

    fn bytes(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.byte(byte);
        }
    }

    fn u32(&mut self, value: u32) {
        self.bytes(&value.to_le_bytes());
    }

    fn u64(&mut self, value: u64) {
        self.bytes(&value.to_le_bytes());
    }

    fn usize(&mut self, value: usize) {
        self.u64(value as u64);
    }

    fn f32(&mut self, value: f32) {
        self.u32(value.to_bits());
    }

    fn bool(&mut self, value: bool) {
        self.byte(u8::from(value));
    }

    fn str(&mut self, value: &str) {
        self.usize(value.len());
        self.bytes(value.as_bytes());
    }

    fn opt_str(&mut self, value: Option<&str>) {
        match value {
            Some(value) => {
                self.byte(1);
                self.str(value);
            }
            None => self.byte(0),
        }
    }

    fn finish(&self) -> u64 {
        self.0
    }
}

fn origin_code(origin: Origin) -> u8 {
    match origin {
        Origin::Observed => 0,
        Origin::Mirrored => 1,
        Origin::Inferred => 2,
        Origin::Hypothesized => 3,
        Origin::Relit => 4,
        Origin::Hybrid => 5,
        Origin::Imported => 6,
        Origin::NewInstance => 7,
        Origin::Unsupported => 8,
        Origin::Unknown => 9,
    }
}

fn role_code(role: Role) -> u8 {
    match role {
        Role::Projectile => 0,
        Role::Impact => 1,
        Role::None => 2,
    }
}

fn authority_code(authority: Authority) -> u8 {
    match authority {
        Authority::Kinematic => 0,
        Authority::FieldReduction => 1,
        Authority::ModeIntegration => 2,
        Authority::None => 3,
    }
}

fn global_kind_code(kind: GlobalKind) -> u8 {
    match kind {
        GlobalKind::Portal => 0,
        GlobalKind::Modal => 1,
        GlobalKind::Hybrid => 2,
    }
}

fn potential_kind_code(kind: PotentialKind) -> u8 {
    match kind {
        PotentialKind::Zero => 0,
        PotentialKind::Uniform => 1,
        PotentialKind::MaterialClass => 2,
        PotentialKind::ObservedRim => 3,
    }
}

fn representation_code(representation: Representation) -> u8 {
    match representation {
        Representation::DensityPhase => 0,
        Representation::PsiReIm => 1,
    }
}

fn coupling_role_code(role: CouplingRole) -> u8 {
    match role {
        CouplingRole::Source => 0,
        CouplingRole::Boundary => 1,
        CouplingRole::Probe => 2,
        CouplingRole::Dynamic => 3,
    }
}

fn hash_section(hasher: &mut Hasher, section: &ContinuumSection) {
    hasher.str(&section.schema);
    hasher.byte(section.rank);
    hasher.byte(section.frame.rank);
    for value in section.frame.origin {
        hasher.f32(value);
    }
    hasher.f32(section.frame.scale);
    for value in section.frame.motor.blades {
        hasher.f32(value);
    }
    hasher.u64(section.frame.epoch);

    let field = &section.field;
    hasher.byte(representation_code(field.representation));
    hasher.f32(field.density);
    hasher.f32(field.phase);
    hasher.f32(field.g);
    hasher.f32(field.sigma);
    hasher.byte(potential_kind_code(field.potential.kind));
    hasher.opt_str(field.potential.class.as_deref());
    hasher.f32(field.potential.strength);
    hasher.opt_str(field.potential.hash.as_deref());

    for value in section.local.brick {
        hasher.usize(value);
    }
    hasher.u32(section.local.band);
    hasher.f32(section.local.resolution);
    hasher.f32(section.local.activity);
    hasher.usize(section.local.max_bricks);
    hasher.u32(section.local.substeps);

    let global = &section.global;
    hasher.byte(global_kind_code(global.kind));
    hasher.u32(global.rooms);
    hasher.u32(global.portals);
    hasher.str(&global.sector_reverb);
    hasher.u32(global.low_modes_per_room);
    hasher.str(&global.transport_hash);
    hasher.str(&global.topology_hash);
    hasher.usize(global.betti.len());
    for &value in &global.betti {
        hasher.usize(value);
    }
    hasher.str(&global.rom.kind);
    hasher.usize(global.rom.rank);
    hasher.f32(global.rom.error_bound);
    hasher.str(&global.rom.fallback);
    hasher.u64(global.reconstruction_seed);
    hasher.opt_str(global.modal_hash.as_deref());

    hasher.usize(section.roles.len());
    for record in &section.roles {
        hasher.str(&record.dynamics);
        hasher.byte(role_code(record.role));
    }
    hasher.usize(section.couplings.len());
    for coupling in &section.couplings {
        hasher.u32(coupling.mode_id);
        hasher.byte(coupling_role_code(coupling.role));
        hasher.byte(authority_code(coupling.position_authority));
        hasher.f32(coupling.radius);
        hasher.f32(coupling.strength);
        hasher.byte(origin_code(coupling.provenance));
    }
    hasher.usize(section.materials.len());
    for material in &section.materials {
        hasher.str(&material.class);
        hasher.f32(material.density);
        hasher.f32(material.bulk_modulus);
        hasher.f32(material.damping);
        hasher.f32(material.cohesion);
        hasher.byte(origin_code(material.provenance));
    }
    hasher.usize(section.sources.len());
    for source in &section.sources {
        hasher.str(&source.kind);
        hasher.str(&source.class);
        hasher.f32(source.strength);
        hasher.byte(origin_code(source.provenance));
    }
    let fit = &section.fit;
    hasher.byte(fit.tier);
    for value in fit
        .identified
        .iter()
        .chain(&fit.conditional)
        .chain(&fit.priors)
    {
        hasher.str(value);
    }
    hasher.f32(fit.residual);
    hasher.f32(fit.held_out);
    hasher.usize(fit.uncertainty.len());
    for (key, value) in &fit.uncertainty {
        hasher.str(key);
        hasher.f32(*value);
    }
    hasher.byte(origin_code(fit.provenance));
    hasher.f32(section.budget.sim_ms);
    hasher.f32(section.budget.shade_ms);
    hasher.usize(section.budget.active_cells);
}

fn hash_field(hasher: &mut Hasher, field: &GpeField) {
    for value in field.config.dims {
        hasher.usize(value);
    }
    for value in field.config.dx {
        hasher.f32(value);
    }
    hasher.f32(field.config.dt);
    hasher.f32(field.config.g);
    hasher.f32(field.config.sigma);
    hasher.bool(field.config.periodic);
    hasher.f32(field.config.safety);
    hasher.usize(field.re.len());
    for value in &field.re {
        hasher.f32(*value);
    }
    hasher.usize(field.im.len());
    for value in &field.im {
        hasher.f32(*value);
    }
    hasher.usize(field.potential.len());
    for value in &field.potential {
        hasher.f32(*value);
    }
}

/// Diagnostic snapshot of the continuum and the complex field.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ContinuumSnapshot {
    pub section: ContinuumSection,
    pub field: GpeField,
}

impl ContinuumSnapshot {
    pub fn new(section: ContinuumSection, field: GpeField) -> Self {
        Self { section, field }
    }

    /// Canonical digest of the captured state.
    pub fn digest(&self) -> u64 {
        let mut hasher = Hasher::new();
        hash_section(&mut hasher, &self.section);
        hash_field(&mut hasher, &self.field);
        hasher.finish()
    }
}

/// One recorded branch action.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BranchAction {
    pub label: String,
    pub step: u64,
}

/// A snapshot plus its action log and transport epoch.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Branch {
    pub snapshot: ContinuumSnapshot,
    pub actions: Vec<BranchAction>,
    pub transport_epoch: u64,
}

impl Branch {
    pub fn new(snapshot: ContinuumSnapshot, transport_epoch: u64) -> Self {
        Self {
            snapshot,
            actions: Vec::new(),
            transport_epoch,
        }
    }

    pub fn record(&mut self, label: impl Into<String>, step: u64) {
        self.actions.push(BranchAction {
            label: label.into(),
            step,
        });
    }

    /// Digest of the captured state only.
    pub fn state_digest(&self) -> u64 {
        self.snapshot.digest()
    }

    /// Digest of the state, action log, and transport epoch.
    pub fn digest(&self) -> u64 {
        let mut hasher = Hasher::new();
        hasher.u64(self.state_digest());
        hasher.u64(self.transport_epoch);
        hasher.usize(self.actions.len());
        for action in &self.actions {
            hasher.str(&action.label);
            hasher.u64(action.step);
        }
        hasher.finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::continuum::sample_section;
    use crate::gpe::GpeConfig;

    fn field() -> GpeField {
        let mut config = GpeConfig::new([8, 8, 1], [0.5, 0.5, 0.5], 0.01, 1.0).unwrap();
        config.sigma = 1.0;
        let mut field = GpeField::new(config).unwrap();
        field.gaussian([2.0, 2.0, 0.0], 1.0, 0.5);
        field
    }

    fn snapshot() -> ContinuumSnapshot {
        ContinuumSnapshot::new(sample_section(), field())
    }

    #[test]
    fn same_state_has_the_same_digest() {
        let a = snapshot();
        let b = snapshot();
        assert_eq!(a.digest(), b.digest());
    }

    #[test]
    fn field_or_section_mutation_changes_the_digest() {
        let base = snapshot();
        let mut changed = base.clone();
        changed.field.re[0] += 1.0;
        assert_ne!(base.digest(), changed.digest());

        let mut changed = base.clone();
        changed.section.field.g += 0.1;
        assert_ne!(base.digest(), changed.digest());
    }

    #[test]
    fn branch_records_actions_and_epoch() {
        let snapshot = snapshot();
        let mut branch = Branch::new(snapshot.clone(), 3);
        assert_eq!(branch.state_digest(), snapshot.digest());
        let before = branch.digest();
        branch.record("impact", 12);
        assert_ne!(branch.digest(), before);
        assert_eq!(branch.state_digest(), snapshot.digest());
        let after_action = branch.digest();
        branch.transport_epoch = 4;
        assert_ne!(branch.digest(), after_action);
    }

    #[test]
    fn snapshot_roundtrips_through_json() {
        let snapshot = snapshot();
        let json = serde_json::to_string(&snapshot).unwrap();
        let back: ContinuumSnapshot = serde_json::from_str(&json).unwrap();
        assert_eq!(back, snapshot);
        assert_eq!(back.digest(), snapshot.digest());
    }
}
