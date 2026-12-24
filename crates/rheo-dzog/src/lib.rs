//! Dzog continuum field: reference equations, schemas, and provenance rules.
//!
//! This crate is the field/runtime layer above `rheo-algebra`. It owns no Bevy
//! or wgpu code yet; the GPU pipeline and `DzogRenderer` arrive in P1. The CPU
//! reference kernel is a fixture, not a runtime pipeline.

pub mod agreement;
pub mod appearance;
pub mod audio;
pub mod bohm;
pub mod breadth;
pub mod breakout;
pub mod brick;
pub mod brick3;
#[cfg(feature = "gpu")]
pub mod brick3_gpu;
#[cfg(feature = "gpu")]
pub mod brick3_halo;
#[cfg(feature = "gpu")]
pub mod brick_gpu;
pub mod bulk;
pub mod burn;
pub mod calibrate;
pub mod capture;
pub mod contact_field;
pub mod continuum;
pub mod corpus;
pub mod coupling;
pub mod damage;
pub mod destruction;
pub mod equations;
pub mod event;
pub mod field;
pub mod field_program;
pub mod fit;
pub mod flow;
mod fnv;
pub mod form;
pub mod frame;
pub mod gi;
pub mod gpe;
#[cfg(feature = "gpu")]
pub mod gpe_gpu;
pub mod heat;
pub mod holon;
pub mod holomovement_bridge;
pub mod implicate;
pub mod material;
pub mod multi_view;
pub mod observed_level;
pub mod observed_world;
pub mod residual_refine;
pub mod residual_accept;
pub mod surface_form;
pub mod observer;
pub mod plane_fit;
pub mod process;
pub mod wholeness;
pub mod world_report;
pub mod optics;
pub mod matter_field;
pub mod pilot;
pub mod portal;
pub mod projectile;
pub mod projection;
pub mod provenance;
pub mod pulse;
pub mod radiance;
pub mod ref_kernel;
pub mod reference_flux;
pub mod residual;
pub mod rom;
pub mod rrt_fit;
pub mod shell;
#[cfg(feature = "gpu")]
mod slot_compact;
pub mod single_world;
pub mod snapshot;
pub mod structure_field;
pub mod support_planes;
pub mod teacher;
pub mod topology;
pub mod transition;
pub mod transport_moment;
pub mod tuning;
pub mod unfold;
pub mod unfoldment;
pub mod volumetric;

pub use audio::{
    AudioStream, FieldProbe, MaterialVoice, ProbeInput, SAMPLE_RATE, Spectrum, spectrum,
};
pub use breadth::{BlastOutcome, BreadthReport, TorchDoorOutcome, synthetic_breadth_smoke};
pub use brick::{BrickField, BrickKey, BrickState, BrickTable};
#[cfg(feature = "gpu")]
pub use brick_gpu::{
    BrickCompactGpu, BrickDecayGpu, BrickEvictGpu, BrickFieldGpu, BrickFieldHaloGpu, BrickGpu,
};
pub use brick3::{Brick3Field, Brick3Key, Brick3MovingSet, Brick3State, Brick3Table};
#[cfg(feature = "gpu")]
pub use brick3_gpu::{Brick3CompactGpu, Brick3FieldGpu};
#[cfg(feature = "gpu")]
pub use brick3_halo::Brick3FieldHaloGpu;
pub use bulk::{BulkBody, BulkGrid, BulkParticle, failed_clusters, step as bulk_step};
pub use calibrate::{Calibration, CalibrationSample, MaterialPrior, calibrate_uniaxial};
pub use continuum::{
    ComplexField, ContinuumSection, MaterialRecord, Potential, PotentialKind, Representation,
    SCHEMA as CONTINUUM_SCHEMA,
};
pub use corpus::{
    BundleDecision, BundleVerdict, CORPUS_SCHEMA, CorpusPolicy, CorpusReport, VerdictReason,
    aggregate_corpus,
};
pub use coupling::{ContinuumCoupling, CouplingRole};
pub use damage::{UniaxialState, uniaxial};
pub use destruction::{
    AcousticsGiEvent, DestructionOutcome, DestructionState, DestructionTier,
    relative_eigenvalue_change,
};
pub use equations::{Material, doppler_shift};
pub use event::{EventGroupoid, Process, SCHEMA as EVENT_SCHEMA, Transition, TransitionRelation};
pub use field::{Field, FieldConfig};
pub use fit::{
    FitCache, FitCost, FitResult, GpeFit, GpePhaseSample, GpePrior, SyntheticEvent, fit_damping,
    fit_gpe_nonlinearity, fit_impedance_ratio, fit_synthetic, fit_wave_speed, fit_yield,
    measure_fit_cost, synthetic_event, synthetic_phase_samples,
};
pub use holomovement_bridge::{
    CoreSeedSummary, OBSERVED_CHANNELS, core_seed_from_observed_world, core_seed_summary,
    core_seed_with_motif_charts, core_seed_with_observed_chart, pre_space_from_observed_world,
};
pub use gi::{
    ColoredLight, GiAabb, Patch, PointLight, Probe, ProbeSolution, ProbeVolume, RadianceSample,
    RadiositySolution, RadiositySystem, direct_radiance, flicker, probe_coupling, solve_probes,
};
pub use gpe::{GpeConfig, GpeField, GpeIntegrator};
#[cfg(feature = "gpu")]
pub use gpe_gpu::GpeGpu;
pub use implicate::{
    ImplicateSeed, MAX_SEED_APPEARANCE, MAX_SEED_ATOMS, MAX_SEED_FEATURES, MAX_SEED_LEVELS,
    MAX_SEED_MATERIALS, MAX_SEED_MOTORS, MAX_SEED_ROOMS, SEED_HEADER_BYTES, SEED_MAGIC,
    SEED_VERSION, SeedAppearanceBand, SeedAtom, SeedBounds, SeedFeature, SeedHeat, SeedMaterial,
    SeedMotor, SeedPlane, SeedRoom, SeedStats,
};
pub use multi_view::{BodySample, BodyView, MultiView, MultiViewSnapshot, SharedRules};
pub use optics::OpticalField;
pub use pilot::{GuidedBody, PilotField, TwoSlitPilot};
pub use portal::{
    PortalResponse, PortalState, ReverbMode, RoomResponse, SectorReverb, TwoRoomTransport,
    measure_rt60,
};
pub use projectile::{CoherentMode, ContactOutcome, ContactTarget, ProjectileSection};
pub use projection::{
    FieldProjections, FieldSupport, Projection, ProjectionKind, ProjectionReport, SimClock,
};
pub use process::{
    CompositionRelation, MAX_PROCESSES, PROCESS_SCHEMA, ProcessBranch, ProcessClock, ProcessRecord,
    ProcessSet, ProcessState, SupportTransform,
};
pub use provenance::{Authority, Origin, Role, authority_for};
pub use residual_accept::{
    ResidualAcceptance, ResidualChannel, ResidualChannelSummary, ResidualDecision,
    contacts_connected,
};
pub use residual_refine::{
    MaterialTarget, RESIDUAL_SCHEMA, ResidualConfig, ResidualReport,
    refine_observed_world_with_objects_and_holdout, refine_surface_forms,
};
pub use surface_form::{SURFACE_FORM_SCHEMA, SurfaceForm};
pub use pulse::{FieldPulse, PulseSample};
pub use radiance::{CliffordRadiance, RadianceError};
pub use rheo_algebra::pga::{Line3, Plane3};
/// The one frame type every projection, section, and renderer share.
pub use rheo_algebra::{FieldFrame, Pga3};
pub use rom::{
    AssemblyCertificate, BalancedCertificate, BalancedMode, BalancedPack, BalancedRom,
    BalancedTraining, BundleBudget, BundleLoad, CoefficientDomain, FrequencyOutcome, PodRom,
    RationalCertificate, RationalKrylovMode, RationalKrylovPack, RationalKrylovRom,
    RationalKrylovTraining, ResponseAssembly, ResponseMode, RomCertificate, RomFallback, RomMode,
    RomOutcome, RomPack, RomStatus, RomTraining,
};
pub use rrt_fit::{EventFitSample, FitParameter, RrtFitInput, RrtFitReport, fit_rrt};
pub use shell::{LinkKind, Shell, ShellLink};
pub use snapshot::{Branch, BranchAction, ContinuumSnapshot};
pub use teacher::{
    TEACHER_SCHEMA, TeacherAction, TeacherDataset, TeacherResponse, TeacherState, TeacherTuple,
    generate_teacher_dataset,
};
pub use topology::{Portal, Room, RoomPortalComplex, TopologySignature};
pub use unfoldment::{FormSpec, UnfoldOptions, UnfoldStats, UnfoldedBrick, unfold_brick};
pub use volumetric::{ParticipatingMedium, ScatterVolume};
