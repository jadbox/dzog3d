//! The enfolder: observed evidence → Implicate Seed.
//!
//! The seed is the enfolded record the unfoldment law reads. This crate owns
//! evidence parsing and the p-set analysis; it does not render and does not
//! depend on the player.

pub mod calibrate;
pub mod capture;
pub mod cli;
pub mod contact_field;
pub mod enfold;
pub mod evidence;
pub mod observer;
pub mod page;
pub mod tracks;

pub use enfold::{
    EnfoldOptions, HoldoutAudit, audit_holdout, audit_sections, enfold_bundle, enfold_sections,
};
pub use calibrate::{
    CalibrationOptions, CalibrationReport, DepthCalibration, apply_depth_calibration,
    calibrate_and_apply, calibrate_bundle, calibrate_depths, calibrate_depths_with_options,
};
pub use contact_field::{
    ContactField, ContactFieldOptions, ContactFieldStats, SurfaceAtom,
};
pub use page::{bake_world_pages, bake_world_pages_mask, diffuse_unobserved_colors};
