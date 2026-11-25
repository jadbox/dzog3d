//! Reusable algebra, geometry, material, and discrete-topology primitives for Rheo.
//!
//! This crate is deliberately independent of Bevy, wgpu, and the Rheo runtime.
//! It owns the fixed-layout algebra types that can cross an explicit GPU buffer
//! boundary, plus the CPU/offline topology and spectral algorithms.
//!
//! Runtime field semantics stay in the Dzog project (`../dzog3d`); bundle/section
//! semantics stay in `rheo-session`. `rheo` re-exports the extracted algebra for
//! compatibility. The shared `MaterialSection` record lives here so both projects
//! read one boundary relation.

#![forbid(unsafe_op_in_unsafe_fn)]

#[cfg(test)]
mod backends;
pub mod cga;
pub mod cl4;
pub mod control;
pub mod frame;
pub mod graph;
pub mod groupoid;
pub mod hodge;
pub mod idempotent;
pub mod material;
pub mod oriented;
pub mod pga;
pub mod sparse;
pub mod spectral;

pub use cga::{AlgebraCost, CgaCompiler};
pub use cl4::{Bivector4, Cl4_0, Rotor4};
pub use control::PerturbationSignal;
pub use frame::{FieldFrame, GpuFieldFrame};
pub use graph::Adjacency;
pub use groupoid::{Arrow, FiniteGroupoid, ObjectId};
pub use hodge::{ChainComplex, betti_numbers};
pub use idempotent::Idempotent;
pub use material::{MaterialSection, fresnel_dielectric, water_section};
pub use oriented::{
    OrientedStats, ReliefClass, SurfaceMaterialFit, fit_surface_material, fit_surface_material_lit,
    oriented_stats, reflectance, srgb_to_linear,
};
pub use pga::{Line2, Line3, Pga3, Plane3, Point2, Ray3};
pub use sparse::CsrMatrix;
pub use spectral::{DenseOperator, LinearOperator};

/// The crate's fixed-point tolerance for geometric predicates and tests.
pub const EPS: f32 = 1.0e-5;
