//! Image-constrained procedural world generation for the Dzog renderer.
//!
//! A photograph is a projection of a world; this crate searches for the small
//! procedural seed whose Dzog projection matches it. Read
//! `docs/generator.md` for the design.

pub mod botwalk;
pub mod camera;
pub mod corridor;
pub mod ecrs;
pub mod fit;
pub mod home;
pub mod image;
pub mod lift;
pub mod pavilion;
pub mod pursuit;
pub mod render;
pub mod room;
pub mod section;
pub mod seed;

pub use corridor::{build as build_corridor, build_with_patches};
pub use fit::{FitResult, fit};
pub use image::{Score, Target};
pub use render::Oracle;
pub use section::{Patch, SectionSet};
pub use seed::{CorridorSeed, FIT_PARAMS, Param};
