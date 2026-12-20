//! Holomovement v2 core foundation.
//!
//! Pure CPU reference and canonical records for the book's effective ontology:
//! pre-space p-set/contact complex, projective/gauge-invariant state, causal
//! unfold/adjoint re-enfold, channel-dilation provenance, and recursive order.
//! No renderer, video, scene or game type appears here. HM1 owns the first
//! exact laws; HM2–HM4 extend the same crate.

pub mod active;
pub mod atom;
pub mod algebra;
pub mod beable;
pub mod biome;
pub mod cell;
pub mod channel;
pub mod clifford;
pub mod clock;
pub mod closure;
pub mod complex;
pub mod density;
pub mod field_functional;
pub mod hierarchy;
pub mod inverse;
pub mod levels;
pub mod motif;
pub mod observe;
pub mod order;
pub mod overlap;
pub mod pattern;
pub mod prespace;
pub mod projective;
pub mod projection;
pub mod render_projection;
pub mod provenance;
pub mod propagator;
pub mod seed;
pub mod tangent;
pub mod two_qubit;
pub mod transport;
pub mod two_slit;
pub mod whole;

pub use active::ComplexField;
pub use atom::{SeedAtom, SeedHeat, SeedPlane};
pub use algebra::{
    GroupoidElement, ObserverIdempotent, ProjectionOperator, apply_matrix, commutator,
    matrix_power, superposition_apply,
};
pub use beable::{BeableExcitation, SharedBeableState};
pub use channel::{ChannelDilation, ChannelKind, ChannelRecord};
pub use clifford::{PgaDensityElement, pga_primitive_idempotent};
pub use clock::HolomovementClock;
pub use closure::{
    AxisClosure, AxisModeKind, ChartClosureExtension, ChartControlKind, ChartFieldClosure,
    ChartFieldLine, ChartHoldoutEvaluation, ChartLine, ChartRegionPosition, ClosureConfig,
    ClosureExtension, ClosureRefusal, GeneratedChartRegion, GeneratedRegion, ObservedChartPatch,
    ObservedSpanChart, SeriesClosure, evaluate_observed_chart_holdout, extend_contact_line,
    extend_observed_chart, extract_observed_chart_fit,
};
pub use complex::{Complex, ComplexMatrix};
pub use density::{CliffordDensityElement, DIRAC_DIM, DiracSpinor, dirac_alpha, primitive_idempotent};
pub use hierarchy::{
    ContextCoupledHoldoutEvaluation, FineContext, evaluate_context_coupled_holdout,
};
pub use inverse::{InverseEvaluation, TemporalEnfolder};
pub use levels::{SubtleHierarchy, SubtleLevel};
pub use motif::{
    MotifChartBand, MotifChartExtraction, MotifHoldoutEvaluation, attach_motif_appearance_order,
    evaluate_motif_chart_holdout, extract_motif_charts,
};
pub use observe::deterministic_kmeans;
pub use overlap::{
    HierarchicalOverlapHoldoutEvaluation, OverlapMotifHoldoutEvaluation, OverlapStencil,
    evaluate_hierarchical_overlap_holdout, evaluate_overlap_motif_holdout,
};
pub use field_functional::{
    FieldMode, FieldTruncationBound, FockModeState, GaussianFieldFunctional, ModeFieldFunctional,
    SingleQuantumMode,
};
pub use order::OrderHierarchy;
pub use pattern::{LocalPatternHoldoutEvaluation, evaluate_local_pattern_holdout};
pub use prespace::{
    BoundaryLink, ChartGeometry, ContactChart, ContactChartError, ContactEntry, ContactMatrix,
    DualTransform, PSet, PreSpaceComplex, Provenance, RegionChart, RegionId, chart_geometry,
    dual_pairing, local_chart,
};
pub use projective::{canonical_ray, projective_distance};
pub use projection::{ObserverDisplayProjection, PROJECTION_CHANNELS, pre_space_display_observer, project_observer_display, project_observer_display_propagated};
pub use render_projection::{
    CoreAerialHazeClosure, CoreLightingCalibration, CoreMaterialClosure, CoreRenderProjection,
    ProjectedRegionSample,
};
pub use propagator::{ContinuousGenerator, Propagator, inner_product};
pub use seed::{HOLOMOVEMENT_SEED_SCHEMA, HolomovementSeed, ObservationCovariance, ObservationOperator};
pub use tangent::{
    SupportPlane, SupportPlaneChart, SupportPlaneHoldoutEvaluation, SupportPlaneRaycastEvaluation,
    SupportSplatBiomeHit, SupportSplatChart, SupportSplatClip, SupportSplatField,
    SupportSplatLattice,
    SupportSplatLatticeHit, SupportSplatRaycastEvaluation, TangentChart,
    TangentHoldoutEvaluation, TangentRefusal, TangentTransferEvaluation,
    evaluate_support_plane_raycast, evaluate_support_plane_transfer,
    evaluate_support_splat_raycast,
    evaluate_tangent_chart_transfer, evaluate_tangent_holdout, extract_support_planes,
    fit_tangent_chart, raycast_support_biome_hit,
};
pub use two_qubit::{
    apply_four, apply_local_on_a, conditional_on_a, expectation_four, kron, local_unitary_axis,
    reduced_density_b, singlet_state, spin_matrix, two_qubit_observable,
};
pub use whole::{TruncationBound, TwoWayCoupling, WholeChart};
pub use transport::{CoreSurfaceTransport, TransportRegionSample};
pub use two_slit::{
    advect_to_screen, fringe_contrast, guidance, quantum_potential, screen_intensity,
    two_slit_psi, two_slit_psi_flux,
};
