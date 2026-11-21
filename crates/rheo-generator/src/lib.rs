//! Image-constrained procedural world generation for the Dzog renderer.
//!
//! A photograph is a projection of a world; this crate searches for the small
//! procedural seed whose Dzog projection matches it. Read
//! `docs/generator.md` for the design.

pub mod camera;
pub mod corridor;
pub mod fit;
pub mod image;
pub mod render;
pub mod seed;

pub use corridor::build as build_corridor;
pub use fit::{FitResult, fit};
pub use image::{Score, Target};
pub use render::Oracle;
pub use seed::{CorridorSeed, FIT_PARAMS, Param};
