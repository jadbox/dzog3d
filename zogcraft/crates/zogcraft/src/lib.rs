//! ZogCraft: game law, seed unfolding, and deterministic simulation over the
//! Dzog Holomovement field core.
//!
//! Engine crates never depend on this crate. This crate owns scenario schemas,
//! castles, units, guidance, tools and replay evidence; it reads the one field
//! through public engine APIs only.

pub mod audio;
pub mod digest;
pub mod guidance;
pub mod hud;
pub mod law;
pub mod process;
pub mod seed;
pub mod sim;
pub mod view;
pub mod window;
