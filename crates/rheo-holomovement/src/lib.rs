//! Holomovement v2 core foundation.
//!
//! Pure CPU reference and canonical records for the book's effective ontology:
//! pre-space p-set/contact complex, projective/gauge-invariant state, causal
//! unfold/adjoint re-enfold, channel-dilation provenance, and recursive order.
//! No renderer, video, scene or game type appears here. HM1 owns the first
//! exact laws; HM2–HM4 extend the same crate.

pub mod active;
pub mod algebra;
pub mod channel;
pub mod clock;
pub mod complex;
pub mod density;
pub mod order;
pub mod prespace;
pub mod projective;
pub mod propagator;
pub mod two_slit;

pub use active::ComplexField;
pub use algebra::{
    GroupoidElement, ObserverIdempotent, ProjectionOperator, apply_matrix, commutator,
    matrix_power, superposition_apply,
};
pub use channel::{ChannelDilation, ChannelKind, ChannelRecord};
pub use clock::HolomovementClock;
pub use complex::{Complex, ComplexMatrix};
pub use density::{CliffordDensityElement, DIRAC_DIM, DiracSpinor, dirac_alpha, primitive_idempotent};
pub use order::OrderHierarchy;
pub use prespace::{
    BoundaryLink, ContactChart, ContactChartError, ContactEntry, ContactMatrix, DualTransform,
    PSet, PreSpaceComplex, Provenance, RegionChart, RegionId, dual_pairing, local_chart,
};
pub use projective::{canonical_ray, projective_distance};
pub use propagator::{Propagator, inner_product};
pub use two_slit::{advect_to_screen, fringe_contrast, guidance, quantum_potential, two_slit_psi};
