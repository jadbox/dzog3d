//! Demo adapter over the generic lifecycle record in `rheo-dzog`.
//!
//! `demo3d` doors, props, masonry and cloth share `FoldState` / `UnfoldHandle`
//! from the engine law; this module keeps the old demo import path.

pub use rheo_dzog::unfold::{FoldState, UnfoldHandle, UnfoldTelemetry};
