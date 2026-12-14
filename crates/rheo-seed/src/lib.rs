//! The enfolder: observed evidence → Implicate Seed.
//!
//! The seed is the enfolded record the unfoldment law reads. This crate owns
//! evidence parsing and the p-set analysis; it does not render and does not
//! depend on the player.

pub mod enfold;
pub mod evidence;
pub mod page;

pub use enfold::{
    EnfoldOptions, HoldoutAudit, audit_holdout, audit_sections, enfold_bundle, enfold_sections,
};
pub use page::bake_world_pages;
