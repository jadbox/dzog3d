//! Typed run configuration with one explicit precedence:
//! `bundle/config < params json < CLI < env compatibility < run`.
//!
//! The legacy `RHEO_*` environment switches are a compatibility transport: they
//! are parsed into the same typed fields, applied above CLI and below explicit
//! run overrides, and exposed with per-field provenance plus a config digest in
//! the run manifest.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use rheo_dzog::unfoldment::ArchFit;
use rheo_dzog_render::room::RoomOptions;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest as _, Sha256};

pub const CONFIG_SCHEMA: &str = "rheo-run-config/1";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ValueSource {
    Bundle,
    Params,
    Cli,
    Env,
    Run,
}

impl ValueSource {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Bundle => "bundle",
            Self::Params => "params",
            Self::Cli => "cli",
            Self::Env => "env",
            Self::Run => "run",
        }
    }
}

pub const PRECEDENCE: [ValueSource; 5] = [
    ValueSource::Bundle,
    ValueSource::Params,
    ValueSource::Cli,
    ValueSource::Env,
    ValueSource::Run,
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConfigError {
    pub field: String,
    pub message: String,
}

impl ConfigError {
    pub fn new(field: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            field: field.into(),
            message: message.into(),
        }
    }
}

impl std::fmt::Display for ConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "config {}: {}", self.field, self.message)
    }
}

impl std::error::Error for ConfigError {}

/// Typed render/presentation overrides. Every field is optional: `None` keeps
/// the scene's authored `RoomOptions` value.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RenderConfig {
    pub bloom: Option<bool>,
    pub taa: Option<bool>,
    pub sky_debug: Option<bool>,
    pub metal_reflections: Option<bool>,
    pub relief_reflections: Option<bool>,
    pub caustics: Option<bool>,
    pub structural_shadows: Option<bool>,
    pub volumetric: Option<bool>,
    pub chart_gi: Option<bool>,
    pub gi_support: Option<bool>,
    pub gi_aperture: Option<bool>,
    pub surface_relief: Option<bool>,
    pub terrain_dust: Option<bool>,
    pub observed_glass: Option<bool>,
    pub textures: Option<bool>,
    pub fxaa: Option<bool>,
    pub baseboard: Option<bool>,
    pub shadow_field: Option<bool>,
    pub bloom_strength: Option<f32>,
    pub bloom_threshold: Option<f32>,
    pub field_gain: Option<f32>,
    pub exposure: Option<f32>,
    pub display_gain: Option<f32>,
    pub surface_relief_gain: Option<f32>,
    pub dither: Option<f32>,
    pub grain: Option<f32>,
    pub ambient: Option<[f32; 3]>,
    pub gi_dims: Option<[usize; 3]>,
    pub optics_dims: Option<[usize; 3]>,
    pub scatter_dims: Option<[usize; 3]>,
    pub local_dims: Option<[usize; 3]>,
    pub gi_period: Option<u32>,
}

impl RenderConfig {
    pub fn validate(&self) -> Result<(), ConfigError> {
        finite_opt("render.bloom_strength", self.bloom_strength)?;
        finite_opt("render.bloom_threshold", self.bloom_threshold)?;
        finite_opt("render.field_gain", self.field_gain)?;
        finite_opt("render.exposure", self.exposure)?;
        finite_opt("render.display_gain", self.display_gain)?;
        finite_opt("render.surface_relief_gain", self.surface_relief_gain)?;
        finite_opt("render.dither", self.dither)?;
        finite_opt("render.grain", self.grain)?;
        if let Some(ambient) = self.ambient {
            finite3("render.ambient", ambient)?;
        }
        for (name, value) in [
            ("render.gi_dims", self.gi_dims),
            ("render.optics_dims", self.optics_dims),
            ("render.scatter_dims", self.scatter_dims),
            ("render.local_dims", self.local_dims),
        ] {
            if let Some(dims) = value {
                if dims.contains(&0) {
                    return Err(ConfigError::new(name, "grid dimensions must be nonzero"));
                }
            }
        }
        if let Some(period) = self.gi_period {
            if period == 0 {
                return Err(ConfigError::new("render.gi_period", "must be greater than zero"));
            }
        }
        Ok(())
    }

    /// Apply only fields explicitly set by a config layer.
    pub fn apply_to_room_options(&self, options: &mut RoomOptions) {
        macro_rules! flag {
            ($field:ident) => {
                if let Some(value) = self.$field {
                    options.$field = value;
                }
            };
        }
        macro_rules! gain {
            ($field:ident) => {
                if let Some(value) = self.$field {
                    options.$field = value;
                }
            };
        }
        flag!(bloom);
        flag!(taa);
        flag!(sky_debug);
        flag!(metal_reflections);
        flag!(relief_reflections);
        flag!(caustics);
        flag!(structural_shadows);
        flag!(volumetric);
        flag!(chart_gi);
        flag!(gi_support);
        flag!(gi_aperture);
        flag!(surface_relief);
        flag!(terrain_dust);
        flag!(observed_glass);
        flag!(textures);
        flag!(fxaa);
        flag!(baseboard);
        gain!(bloom_strength);
        gain!(bloom_threshold);
        gain!(field_gain);
        gain!(exposure);
        gain!(display_gain);
        gain!(surface_relief_gain);
        gain!(dither);
        gain!(grain);
        if let Some(ambient) = self.ambient {
            options.ambient = ambient;
        }
    }
}

/// Field-density carrier switches (`RHEO_NO_DENSITY`, `RHEO_DENSITY_*`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DensityConfig {
    pub disable: Option<bool>,
    pub gain: Option<f32>,
    pub background: Option<[f32; 3]>,
    pub file: Option<PathBuf>,
    pub bypass: Option<bool>,
}

impl DensityConfig {
    pub fn validate(&self) -> Result<(), ConfigError> {
        finite_opt("density.gain", self.gain)?;
        if let Some(background) = self.background {
            finite3("density.background", background)?;
        }
        Ok(())
    }
}

/// Observed/mesh/field-atlas carrier switches (`RHEO_NO_OBSERVED_*`,
/// `RHEO_NO_WITNESS_WARP`, `RHEO_NO_FIELD_TEXTURE`, `RHEO_NO_MESH`,
/// `RHEO_MESH_OVERRIDE`). `None` keeps the carrier default `true`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CarrierConfig {
    pub field_texture: Option<bool>,
    pub witness_warp: Option<bool>,
    pub observed_depth: Option<bool>,
    pub observed_field: Option<bool>,
    pub motif_charts: Option<bool>,
    pub support_splat: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub support_splat_carrier: Option<bool>,
    pub mesh: Option<bool>,
    pub mesh_override: Option<PathBuf>,
}

impl CarrierConfig {
    pub fn validate(&self) -> Result<(), ConfigError> {
        Ok(())
    }
}

/// Walk support and showcase-walk overrides (`RHEO_WALK_*`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct WalkConfig {
    pub enabled: Option<bool>,
    pub speed: Option<f32>,
    pub floor: Option<[f32; 2]>,
    pub cell: Option<f32>,
    pub eye: Option<f32>,
    pub roll: Option<f32>,
    pub goal: Option<[f32; 3]>,
    pub distance: Option<f32>,
    pub stream: Option<usize>,
    pub stream_step: Option<f32>,
    pub tile: Option<usize>,
    pub tile_step: Option<[f32; 3]>,
    pub capture: Option<bool>,
    pub source_pos: Option<bool>,
    pub spine: Option<bool>,
    pub debug: Option<bool>,
    pub poses_path: Option<PathBuf>,
    pub scene_support: Option<bool>,
    pub no_scene_support: Option<bool>,
    pub autowalk_step: Option<f32>,
    pub no_collision: Option<bool>,
}

impl WalkConfig {
    pub fn validate(&self) -> Result<(), ConfigError> {
        positive_opt("walk.speed", self.speed)?;
        if let Some(floor) = self.floor {
            finite2("walk.floor", floor)?;
        }
        positive_opt("walk.cell", self.cell)?;
        positive_opt("walk.eye", self.eye)?;
        finite_opt("walk.roll", self.roll)?;
        if let Some(goal) = self.goal {
            finite3("walk.goal", goal)?;
        }
        positive_opt("walk.distance", self.distance)?;
        if let Some(steps) = self.stream {
            if steps == 0 {
                return Err(ConfigError::new("walk.stream", "must be greater than zero"));
            }
        }
        positive_opt("walk.stream_step", self.stream_step)?;
        if let Some(step) = self.tile_step {
            finite3("walk.tile_step", step)?;
        }
        positive_opt("walk.autowalk_step", self.autowalk_step)?;
        Ok(())
    }
}

/// Stream/closure window switches (`RHEO_STREAM_*`, `RHEO_SCENE_STEP`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct StreamConfig {
    pub step: Option<f32>,
    pub scene_step: Option<f32>,
    pub min_z: Option<f32>,
    pub disable: Option<bool>,
    pub toroidal_period_m: Option<f32>,
}

impl StreamConfig {
    pub fn validate(&self) -> Result<(), ConfigError> {
        positive_opt("stream.step", self.step)?;
        positive_opt("stream.scene_step", self.scene_step)?;
        finite_opt("stream.min_z", self.min_z)?;
        if let Some(period) = self.toroidal_period_m {
            positive_opt("stream.toroidal_period_m", Some(period))?;
            if period <= 1.0 {
                return Err(ConfigError::new(
                    "stream.toroidal_period_m",
                    "must be greater than one metre",
                ));
            }
        }
        Ok(())
    }
}

/// Architecture fit solver overrides (`RHEO_FIT_*`, `RHEO_ARCH_FIT`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct FitConfig {
    pub path: Option<PathBuf>,
    pub geometry: Option<bool>,
    pub lighting: Option<bool>,
    pub stage_fraction: Option<f32>,
    pub half_width: Option<f32>,
    pub floor_y: Option<f32>,
    pub ceil_y: Option<f32>,
    pub door_bottom: Option<f32>,
    pub door_top: Option<f32>,
    pub panel_offset: Option<f32>,
    pub panel_half: Option<f32>,
    pub lamp_y_offset: Option<f32>,
    pub gain: Option<f32>,
    pub wall_gain: Option<f32>,
    pub floor_gain: Option<f32>,
    pub facade_gain: Option<f32>,
    pub stone_gain: Option<f32>,
    pub ambient: Option<[f32; 3]>,
    pub ambient_r: Option<f32>,
    pub ambient_g: Option<f32>,
    pub ambient_b: Option<f32>,
    pub light_gain: Option<f32>,
    pub bounce_gain: Option<f32>,
    pub sky_gain: Option<f32>,
    pub sky_visual_gain: Option<f32>,
    /// Architecture ambient contrast multiplier (default 1.50).
    pub ambient_contrast: Option<f32>,
    /// Architecture direct-light contrast multiplier (default 4.63).
    pub light_contrast: Option<f32>,
}

impl FitConfig {
    pub fn validate(&self) -> Result<(), ConfigError> {
        for (name, value) in [
            ("fit.stage_fraction", self.stage_fraction),
            ("fit.half_width", self.half_width),
            ("fit.floor_y", self.floor_y),
            ("fit.ceil_y", self.ceil_y),
            ("fit.door_bottom", self.door_bottom),
            ("fit.door_top", self.door_top),
            ("fit.panel_offset", self.panel_offset),
            ("fit.panel_half", self.panel_half),
            ("fit.lamp_y_offset", self.lamp_y_offset),
            ("fit.gain", self.gain),
            ("fit.wall_gain", self.wall_gain),
            ("fit.floor_gain", self.floor_gain),
            ("fit.facade_gain", self.facade_gain),
            ("fit.stone_gain", self.stone_gain),
            ("fit.ambient_r", self.ambient_r),
            ("fit.ambient_g", self.ambient_g),
            ("fit.ambient_b", self.ambient_b),
            ("fit.light_gain", self.light_gain),
            ("fit.bounce_gain", self.bounce_gain),
            ("fit.sky_gain", self.sky_gain),
            ("fit.sky_visual_gain", self.sky_visual_gain),
            ("fit.ambient_contrast", self.ambient_contrast),
            ("fit.light_contrast", self.light_contrast),
        ] {
            finite_opt(name, value)?;
        }
        if let Some(ambient) = self.ambient {
            finite3("fit.ambient", ambient)?;
        }
        for (name, value) in [
            ("fit.ambient_contrast", self.ambient_contrast),
            ("fit.light_contrast", self.light_contrast),
        ] {
            if let Some(value) = value {
                if value <= 0.0 || value > 16.0 {
                    return Err(ConfigError::new(name, "must be in (0, 16]"));
                }
            }
        }
        Ok(())
    }

    pub fn apply_to_arch_fit(&self, fit: &mut ArchFit) {
        if let Some(value) = self.stage_fraction {
            fit.stage_fraction = value;
        }
        if let Some(value) = self.half_width {
            fit.half_width = Some(value);
        }
        if let Some(value) = self.floor_y {
            fit.floor_y = Some(value);
        }
        if let Some(value) = self.ceil_y {
            fit.ceil_y = Some(value);
        }
        if let Some(value) = self.door_bottom {
            fit.door_bottom = value;
        }
        if let Some(value) = self.door_top {
            fit.door_top = value;
        }
        if let Some(value) = self.panel_offset {
            fit.panel_offset = value;
        }
        if let Some(value) = self.panel_half {
            fit.panel_half = value;
        }
        if let Some(value) = self.lamp_y_offset {
            fit.lamp_y_offset = value;
        }
        if let Some(value) = self.gain {
            fit.gain = value;
        }
        if let Some(value) = self.wall_gain {
            fit.wall_gain = value;
        }
        if let Some(value) = self.floor_gain {
            fit.floor_gain = value;
        }
        if let Some(value) = self.facade_gain {
            fit.facade_gain = value;
        }
        if let Some(value) = self.stone_gain {
            fit.stone_gain = value;
        }
        if let Some(ambient) = self.ambient {
            fit.ambient = ambient;
        }
        if let Some(value) = self.ambient_r {
            fit.ambient[0] = value;
        }
        if let Some(value) = self.ambient_g {
            fit.ambient[1] = value;
        }
        if let Some(value) = self.ambient_b {
            fit.ambient[2] = value;
        }
        if let Some(value) = self.light_gain {
            fit.light_gain = value;
        }
        if let Some(value) = self.bounce_gain {
            fit.bounce_gain = value;
        }
        if let Some(value) = self.sky_gain {
            fit.sky_gain = value;
        }
        if let Some(value) = self.sky_visual_gain {
            fit.sky_visual_gain = value;
        }
    }
}

/// Explicit fields for legacy grammar/style/feature toggles. These used to be
/// bare environment presences; typed fields keep their values and provenance
/// visible in the manifest.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LegacyConfig {
    pub grammar_baseline: Option<bool>,
    pub base_scene: Option<bool>,
    pub holon_start: Option<bool>,
    pub periodic: Option<bool>,
    pub no_holon: Option<bool>,
    pub no_fit: Option<bool>,
    pub no_lamp: Option<bool>,
    pub no_sun: Option<bool>,
    pub field_synth: Option<bool>,
    pub forward_synth: Option<bool>,
    pub overlay: Option<bool>,
    pub no_overlay: Option<bool>,
    pub no_light_calib: Option<bool>,
    pub custom_poses_observed: Option<bool>,
}

/// Facet complex switches (`RHEO_NO_FACETS`, `RHEO_DEBUG_FACETS`,
/// `RHEO_FACETS_MAX`). `None` keeps the scene's authored facet set.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct FacetConfig {
    pub no_facets: Option<bool>,
    pub debug: Option<bool>,
    pub max: Option<usize>,
}

impl FacetConfig {
    pub fn validate(&self) -> Result<(), ConfigError> {
        Ok(())
    }
}

/// Forward-warp and fused-surfel support switches (`RHEO_WARP_*`,
/// `RHEO_BUILD_SURFELS`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct WarpConfig {
    pub coverage: Option<bool>,
    pub fusion: Option<bool>,
    pub views: Option<usize>,
    pub build_surfels: Option<bool>,
}

impl WarpConfig {
    pub fn validate(&self) -> Result<(), ConfigError> {
        Ok(())
    }
}

/// Field-surface appearance, observed carrier and A/B diagnostic controls
/// (`RHEO_FIELD_*`, `RHEO_WITNESS_SLACK`, `RHEO_*_VIEW`, `RHEO_SYNTH_*`,
/// `RHEO_GPU_*`, `RHEO_OBSERVED_*`, `RHEO_*_REPROJECT`). Presence switches
/// retain their historical semantics: `env_present` stores `true`, and the
/// runtime tests `== Some(true)` / `!= Some(true)` as the switch originally
/// required.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct FieldConfig {
    pub witness_slack: Option<f32>,
    pub provenance_view: Option<bool>,
    pub excitation_view: Option<bool>,
    pub exclude_view: Option<Vec<String>>,
    pub field_views: Option<usize>,
    pub field_gauge: Option<f32>,
    pub field_noinverse: Option<bool>,
    pub inverse_views: Option<usize>,
    pub field_nodepth: Option<bool>,
    pub field_nomiss: Option<bool>,
    pub scan_seed: Option<bool>,
    pub edge_guard: Option<bool>,
    pub corroborate: Option<bool>,
    pub fade: Option<bool>,
    pub no_warp_fallback: Option<bool>,
    pub pixel_debug: Option<bool>,
    pub field_at_observed: Option<bool>,
    pub no_reproject: Option<bool>,
    pub no_roll_rot: Option<bool>,
    pub no_dense_appearance: Option<bool>,
    pub observed_gauge: Option<f32>,
    pub observed_start: Option<bool>,
    pub stabilize_evidence: Option<bool>,
    pub synth_gauge: Option<f32>,
    pub synth_views: Option<usize>,
    pub synth_stride: Option<usize>,
    pub cpu_warp: Option<bool>,
    pub warp_splat: Option<bool>,
    pub gpu_stride: Option<usize>,
    pub gpu_views: Option<usize>,
    pub gpu_debug: Option<f32>,
}

impl FieldConfig {
    pub fn validate(&self) -> Result<(), ConfigError> {
        for (name, value) in [
            ("field.witness_slack", self.witness_slack),
            ("field.field_gauge", self.field_gauge),
            ("field.observed_gauge", self.observed_gauge),
            ("field.synth_gauge", self.synth_gauge),
            ("field.gpu_debug", self.gpu_debug),
        ] {
            finite_opt(name, value)?;
        }
        Ok(())
    }
}

/// Observed-actor placement and first-person camera switches (`RHEO_ACTOR_*`,
/// `RHEO_HEAD_DEBUG`, `RHEO_CAMERA_Y`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ActorConfig {
    pub iou: Option<bool>,
    pub debug: Option<bool>,
    pub solve: Option<bool>,
    pub nocap: Option<bool>,
    pub head_debug: Option<bool>,
    pub camera_y: Option<f32>,
}

impl ActorConfig {
    pub fn validate(&self) -> Result<(), ConfigError> {
        finite_opt("actor.camera_y", self.camera_y)?;
        Ok(())
    }
}

/// Runtime diagnostics and A/B lenses (`RHEO_WARP_DEBUG`, `RHEO_WARP_*`,
/// timers, traces, dumped carriers and the V7 sun relight lens).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DiagnosticConfig {
    pub warp_debug: Option<bool>,
    pub startup_timing: Option<bool>,
    pub timing: Option<bool>,
    pub session_debug: Option<bool>,
    pub page_stats: Option<bool>,
    pub matter_trace: Option<bool>,
    pub shadow_mask: Option<bool>,
    pub prov_mask: Option<bool>,
    pub keep_frames: Option<bool>,
    pub mover_trace: Option<PathBuf>,
    pub dump_surfels: Option<PathBuf>,
    pub warmup: Option<u32>,
    pub sun_dir: Option<[f32; 3]>,
    pub sun_az: Option<f32>,
    pub sun_alt: Option<f32>,
    pub arch_light_gain: Option<bool>,
    pub no_cloth_support: Option<bool>,
}

impl DiagnosticConfig {
    pub fn validate(&self) -> Result<(), ConfigError> {
        if let Some(dir) = self.sun_dir {
            finite3("diagnostic.sun_dir", dir)?;
        }
        finite_opt("diagnostic.sun_az", self.sun_az)?;
        finite_opt("diagnostic.sun_alt", self.sun_alt)?;
        Ok(())
    }
}

/// Window transport/script switches (`RHEOPLAY_CLOSE_MS`, `RHEOPLAY_SCRIPT`,
/// `RHEO_SCENE_WINDOW`, `RHEO_WINDOW_DEBUG`, `RHEO_GLASS_DEBUG`,
/// `RHEO_DEPTH_READBACK`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct WindowConfig {
    pub scene_window: Option<bool>,
    pub close_ms: Option<u64>,
    pub script: Option<String>,
    pub window_debug: Option<bool>,
    pub glass_debug: Option<bool>,
    pub depth_readback: Option<bool>,
}

impl WindowConfig {
    pub fn validate(&self) -> Result<(), ConfigError> {
        Ok(())
    }
}

/// Control protocol and scripted input (`RHEO_CONTROL`, `RHEO_WASD_SCRIPT`,
/// `RHEO_SPAWN_LIGHT`, `RHEOPLAY_SESSION_INTERACT`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ControlConfig {
    pub path: Option<PathBuf>,
    pub wasd_script: Option<String>,
    pub spawn_light: Option<String>,
    pub session_interact: Option<bool>,
}

impl ControlConfig {
    pub fn validate(&self) -> Result<(), ConfigError> {
        Ok(())
    }
}

/// Showcase auto-walk switches (`RHEOPLAY_AUTOWALK*`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AutowalkConfig {
    pub enabled: Option<bool>,
    pub path: Option<bool>,
    pub straight: Option<bool>,
    pub zigzag: Option<bool>,
    pub lane: Option<f32>,
}

impl AutowalkConfig {
    pub fn validate(&self) -> Result<(), ConfigError> {
        finite_opt("autowalk.lane", self.lane)?;
        Ok(())
    }
}

/// Generator process switches (`DZOG_*`, `RHEO_UNFOLD_DIAGNOSTICS`, `HOME`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct GeneratorConfig {
    pub python: Option<String>,
    pub home: Option<String>,
    pub chain: Option<String>,
    pub no_mesh: Option<bool>,
    pub periodic: Option<bool>,
    pub unfold_breadth: Option<u32>,
    pub unfold_cell: Option<f32>,
    pub unfold_dims: Option<[usize; 3]>,
    pub toroidal_period_m: Option<f32>,
    pub observed_only: Option<bool>,
    pub unfold_diagnostics: Option<PathBuf>,
    pub unfold_forms: Option<bool>,
    pub replace_mesh: Option<bool>,
    pub leaf_copy: Option<bool>,
    pub no_observer_mask: Option<bool>,
    pub no_actor_mask: Option<bool>,
}

impl GeneratorConfig {
    pub fn validate(&self) -> Result<(), ConfigError> {
        positive_opt("generator.unfold_cell", self.unfold_cell)?;
        if let Some(period) = self.toroidal_period_m {
            positive_opt("generator.toroidal_period_m", Some(period))?;
            if period <= 1.0 {
                return Err(ConfigError::new(
                    "generator.toroidal_period_m",
                    "must be greater than one metre",
                ));
            }
        }
        Ok(())
    }

    /// Python for stages whose historical fallback was `python3`.
    pub fn python(&self) -> String {
        self.python.clone().unwrap_or_else(|| "python3".into())
    }

    /// Python for the depth/native stages: `$DZOG_GEN_PYTHON`, else
    /// `$HOME/.venvs/depthpro/bin/python`, else `python3`.
    pub fn depth_python(&self) -> String {
        self.python
            .clone()
            .or_else(|| {
                self.home
                    .as_ref()
                    .map(|home| format!("{home}/.venvs/depthpro/bin/python"))
            })
            .unwrap_or_else(|| "python3".into())
    }

    pub fn chain(&self) -> String {
        self.chain.clone().unwrap_or_else(|| "20".into())
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RunConfig {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub schema: Option<String>,
    pub render: RenderConfig,
    pub density: DensityConfig,
    pub carrier: CarrierConfig,
    pub walk: WalkConfig,
    pub stream: StreamConfig,
    pub fit: FitConfig,
    pub legacy: LegacyConfig,
    pub facets: FacetConfig,
    pub warp: WarpConfig,
    pub field: FieldConfig,
    pub actor: ActorConfig,
    pub diagnostic: DiagnosticConfig,
    pub window: WindowConfig,
    pub control: ControlConfig,
    pub autowalk: AutowalkConfig,
    pub generator: GeneratorConfig,
    #[serde(default, skip_serializing_if = "rheo_dzog::tuning::AppearanceConfig::is_default")]
    pub appearance: rheo_dzog::tuning::AppearanceConfig,
}

impl RunConfig {
    pub fn validate(&self) -> Result<(), ConfigError> {
        if let Some(schema) = &self.schema {
            if schema != CONFIG_SCHEMA {
                return Err(ConfigError::new(
                    "schema",
                    format!("expected {CONFIG_SCHEMA}, got {schema}"),
                ));
            }
        }
        self.render.validate()?;
        self.density.validate()?;
        self.carrier.validate()?;
        self.walk.validate()?;
        self.stream.validate()?;
        self.fit.validate()?;
        self.facets.validate()?;
        self.warp.validate()?;
        self.field.validate()?;
        self.actor.validate()?;
        self.diagnostic.validate()?;
        self.window.validate()?;
        self.control.validate()?;
        self.autowalk.validate()?;
        self.generator.validate()?;
        self.appearance
            .validate()
            .map_err(|message| ConfigError::new("appearance", message))?;
        Ok(())
    }
}

/// A fresh typed config suitable for packing into a new procedural bundle.
pub fn default_bundle_config() -> RunConfig {
    RunConfig {
        schema: Some(CONFIG_SCHEMA.to_string()),
        ..RunConfig::default()
    }
}

/// Encode a typed config as a bundle `config` section payload (schema pinned).
pub fn encode_bundle_config(config: &RunConfig) -> Result<Vec<u8>, ConfigError> {
    let mut typed = config.clone();
    if typed.schema.is_none() {
        typed.schema = Some(CONFIG_SCHEMA.to_string());
    }
    typed.validate()?;
    serde_json::to_vec_pretty(&typed)
        .map_err(|error| ConfigError::new("config", error.to_string()))
}

fn finite_opt(field: &str, value: Option<f32>) -> Result<(), ConfigError> {
    if let Some(value) = value {
        if !value.is_finite() {
            return Err(ConfigError::new(field, "must be finite"));
        }
    }
    Ok(())
}

fn positive_opt(field: &str, value: Option<f32>) -> Result<(), ConfigError> {
    if let Some(value) = value {
        if !value.is_finite() || value <= 0.0 {
            return Err(ConfigError::new(field, "must be finite and greater than zero"));
        }
    }
    Ok(())
}

fn finite2(field: &str, value: [f32; 2]) -> Result<(), ConfigError> {
    if value.iter().all(|v| v.is_finite()) {
        Ok(())
    } else {
        Err(ConfigError::new(field, "must be finite"))
    }
}

fn finite3(field: &str, value: [f32; 3]) -> Result<(), ConfigError> {
    if value.iter().all(|v| v.is_finite()) {
        Ok(())
    } else {
        Err(ConfigError::new(field, "must be finite"))
    }
}

/// One resolved configuration plus per-field provenance.
#[derive(Clone, Debug, PartialEq)]
pub struct ResolvedConfig {
    pub config: RunConfig,
    pub provenance: BTreeMap<String, ValueSource>,
}

fn canonical_json(value: &Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            let mut sorted = serde_json::Map::new();
            for key in keys {
                sorted.insert(key.clone(), canonical_json(&map[key]));
            }
            Value::Object(sorted)
        }
        Value::Array(items) => Value::Array(items.iter().map(canonical_json).collect()),
        other => other.clone(),
    }
}

impl ResolvedConfig {
    /// Stable digest of the resolved typed values (schema excluded). The
    /// digest changes when any explicit value changes; provenance is carried
    /// beside it in the manifest.
    pub fn digest(&self) -> String {
        let mut values = serde_json::to_value(&self.config).unwrap_or(Value::Null);
        if let Some(object) = values.as_object_mut() {
            object.remove("schema");
        }
        let bytes = serde_json::to_vec(&canonical_json(&values)).unwrap_or_default();
        let mut hasher = Sha256::new();
        hasher.update(b"rheo-run-config-digest/1");
        hasher.update((bytes.len() as u64).to_le_bytes());
        hasher.update(&bytes);
        hasher
            .finalize()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect()
    }

    pub fn manifest_json(&self) -> Value {
        let mut values = serde_json::to_value(&self.config).unwrap_or(Value::Null);
        if let Some(object) = values.as_object_mut() {
            object.remove("schema");
        }
        serde_json::json!({
            "schema": CONFIG_SCHEMA,
            "digest": self.digest(),
            "values": values,
            "provenance": self.provenance,
            "precedence": PRECEDENCE.iter().map(|source| source.as_str()).collect::<Vec<_>>(),
        })
    }
}

/// Layers in precedence order. `env` is the legacy environment transport and
/// `run` is the explicit run-override layer above it.
#[derive(Clone, Debug, Default)]
pub struct ConfigLayers {
    pub bundle: Option<RunConfig>,
    pub params: Option<RunConfig>,
    pub cli: Option<RunConfig>,
    pub env: Option<RunConfig>,
    pub run: Option<RunConfig>,
}

pub fn resolve_layers(layers: ConfigLayers) -> Result<ResolvedConfig, ConfigError> {
    let ordered = [
        (ValueSource::Bundle, layers.bundle),
        (ValueSource::Params, layers.params),
        (ValueSource::Cli, layers.cli),
        (ValueSource::Env, layers.env),
        (ValueSource::Run, layers.run),
    ];
    let mut merged = Value::Object(serde_json::Map::new());
    let mut provenance = BTreeMap::new();
    for (source, layer) in ordered {
        let Some(layer) = layer else {
            continue;
        };
        let mut patch = serde_json::to_value(&layer)
            .map_err(|error| ConfigError::new("config", error.to_string()))?;
        prune_nulls(&mut patch);
        merge_value(&mut merged, &patch, source, "", &mut provenance);
    }
    provenance.remove("schema");
    let mut config: RunConfig = serde_json::from_value(merged)
        .map_err(|error| ConfigError::new("config", error.to_string()))?;
    config.validate()?;
    config.schema = Some(CONFIG_SCHEMA.to_string());
    Ok(ResolvedConfig {
        config,
        provenance,
    })
}

fn prune_nulls(value: &mut Value) {
    match value {
        Value::Null => {}
        Value::Object(map) => {
            map.retain(|_, v| !v.is_null());
            for v in map.values_mut() {
                prune_nulls(v);
            }
            // An empty section after pruning is unset, not an empty override.
            let empty: Vec<String> = map
                .iter()
                .filter(|(_, v)| matches!(v, Value::Object(o) if o.is_empty()))
                .map(|(k, _)| k.clone())
                .collect();
            for key in empty {
                map.remove(&key);
            }
        }
        Value::Array(_) => {}
        _ => {}
    }
}

fn merge_value(
    base: &mut Value,
    patch: &Value,
    source: ValueSource,
    prefix: &str,
    provenance: &mut BTreeMap<String, ValueSource>,
) {
    let Value::Object(patch_map) = patch else {
        if !prefix.is_empty() {
            *base = patch.clone();
            provenance.insert(prefix.to_string(), source);
        }
        return;
    };
    if patch_map.is_empty() {
        return;
    }
    if !base.is_object() {
        *base = Value::Object(serde_json::Map::new());
    }
    let base_map = base.as_object_mut().expect("object");
    for (key, value) in patch_map {
        let path = if prefix.is_empty() {
            key.clone()
        } else {
            format!("{prefix}.{key}")
        };
        if value.is_object() {
            let entry = base_map
                .entry(key.clone())
                .or_insert_with(|| Value::Object(serde_json::Map::new()));
            merge_value(entry, value, source, &path, provenance);
        } else {
            base_map.insert(key.clone(), value.clone());
            let descendant_prefix = format!("{path}.");
            provenance.retain(|existing, _| {
                existing != &path && !existing.starts_with(&descendant_prefix)
            });
            provenance.insert(path, source);
        }
    }
}

/// Read a bundle config layer: manifest `config`, a `config` section, or the
/// `config` field of the scene record. Missing is `None`.
pub fn load_bundle_config(path: &Path) -> Result<Option<RunConfig>, ConfigError> {
    let bytes = std::fs::read(path).map_err(|error| ConfigError::new("bundle", error.to_string()))?;
    load_bundle_config_bytes(&bytes)
}

pub fn load_bundle_config_bytes(bytes: &[u8]) -> Result<Option<RunConfig>, ConfigError> {
    let manifest = rheo_bundle::read_manifest(bytes)
        .map_err(|error| ConfigError::new("bundle", error))?;
    let mut raw: Option<Vec<u8>> = None;
    if let Some(value) = manifest.get("config") {
        raw = Some(
            serde_json::to_vec(value)
                .map_err(|error| ConfigError::new("bundle/config", error.to_string()))?,
        );
    }
    if raw.is_none() {
        if let Ok(section) = rheo_bundle::read_section(bytes, "config") {
            raw = Some(section);
        }
    }
    if raw.is_none() {
        if let Ok(scene) = rheo_bundle::read_section(bytes, "scene") {
            if let Ok(value) = serde_json::from_slice::<Value>(&scene) {
                if let Some(config) = value.get("config") {
                    raw = Some(
                        serde_json::to_vec(config)
                            .map_err(|error| ConfigError::new("bundle/config", error.to_string()))?,
                    );
                }
            }
        }
    }
    match raw {
        None => Ok(None),
        Some(raw) => {
            let config: RunConfig = serde_json::from_slice(&raw)
                .map_err(|error| ConfigError::new("bundle/config", error.to_string()))?;
            Ok(Some(config))
        }
    }
}

pub fn load_params_config(path: &Path) -> Result<RunConfig, ConfigError> {
    let text = std::fs::read_to_string(path)
        .map_err(|error| ConfigError::new("params", error.to_string()))?;
    serde_json::from_str(&text).map_err(|error| ConfigError::new("params", error.to_string()))
}

/// Resolve the real run layers for a player invocation.
pub fn resolve_run_config(
    bundle: &Path,
    params: Option<&Path>,
    cli: &RunConfig,
) -> Result<ResolvedConfig, ConfigError> {
    resolve_run_config_with_env(bundle, params, cli, env_patch())
}

/// Resolve the run layers with an explicit environment-compatibility patch.
/// Used by tests and non-process transports; the precedence is unchanged:
/// `bundle < params < CLI < env compatibility < run`.
pub fn resolve_run_config_with_env(
    bundle: &Path,
    params: Option<&Path>,
    cli: &RunConfig,
    env: RunConfig,
) -> Result<ResolvedConfig, ConfigError> {
    let bundle_layer = load_bundle_config(bundle)?;
    let params_layer = params.map(load_params_config).transpose()?;
    resolve_layers(ConfigLayers {
        bundle: bundle_layer,
        params: params_layer,
        cli: Some(cli.clone()),
        env: Some(env),
        run: None,
    })
}

/// Resolve a bundle config plus the compatibility env layer without a file
/// path (used by the shared scene/runtime compatibility wrappers).
pub fn resolve_bundle_bytes_config(
    bytes: &[u8],
    params: Option<RunConfig>,
    cli: Option<RunConfig>,
    env: Option<RunConfig>,
    run: Option<RunConfig>,
) -> Result<ResolvedConfig, ConfigError> {
    let bundle_layer = load_bundle_config_bytes(bytes)?;
    resolve_layers(ConfigLayers {
        bundle: bundle_layer,
        params,
        cli,
        env,
        run,
    })
}

/// Pack a typed `config` section into an existing bundle, replacing any prior
/// `config` section and preserving every other section and manifest field.
pub fn bundle_with_config(bundle: &[u8], config: &RunConfig) -> Result<Vec<u8>, String> {
    let mut manifest = rheo_bundle::read_manifest(bundle)?;
    let entries: Vec<(String, String)> = manifest["sections"]
        .as_array()
        .ok_or("manifest has no sections")?
        .iter()
        .map(|entry| {
            Ok((
                entry["name"].as_str().ok_or("section name")?.to_string(),
                entry["role"].as_str().unwrap_or("inferred").to_string(),
            ))
        })
        .collect::<Result<_, String>>()?;
    let payload = encode_bundle_config(config).map_err(|error| error.to_string())?;
    if manifest.get("config").is_some() {
        manifest["config"] =
            serde_json::from_slice(&payload).map_err(|error| error.to_string())?;
    }
    let mut names: Vec<(String, String)> = Vec::with_capacity(entries.len() + 1);
    let mut payloads: Vec<Vec<u8>> = Vec::with_capacity(entries.len() + 1);
    let mut found = false;
    for (name, role) in entries {
        let bytes = if name == "config" {
            found = true;
            payload.clone()
        } else {
            rheo_bundle::read_section(bundle, &name)?
        };
        names.push((name, role));
        payloads.push(bytes);
    }
    if !found {
        names.push(("config".into(), "inferred".into()));
        payloads.push(payload);
    }
    let sections: Vec<rheo_bundle::BundleSection<'_>> = names
        .iter()
        .zip(payloads.iter())
        .map(|((name, role), bytes)| rheo_bundle::BundleSection {
            name,
            role,
            bytes,
        })
        .collect();
    if manifest["schema"].as_str() == Some(rheo_bundle::seed::SCHEMA) {
        rheo_bundle::write_seed_bundle(manifest, &sections)
    } else {
        rheo_bundle::write_bundle(manifest, &sections)
    }
}

static ENV_COMPAT_LOCK: Mutex<()> = Mutex::new(());

/// Serialize the compatibility env transport with tests that temporarily
/// mutate the process environment. Production reads are uncontended.
pub(crate) fn env_compat_lock() -> MutexGuard<'static, ()> {
    ENV_COMPAT_LOCK.lock().unwrap_or_else(|poison| poison.into_inner())
}

fn env_flag(get: &dyn Fn(&str) -> Option<String>, name: &str) -> Option<bool> {
    match get(name)?.as_str() {
        "0" | "off" | "false" => Some(false),
        "1" | "on" | "true" => Some(true),
        _ => None,
    }
}

fn env_present(get: &dyn Fn(&str) -> Option<String>, name: &str) -> Option<bool> {
    get(name).map(|_| true)
}

fn env_f32(get: &dyn Fn(&str) -> Option<String>, name: &str) -> Option<f32> {
    get(name)?
        .trim()
        .parse::<f32>()
        .ok()
        .filter(|value| value.is_finite())
}

fn env_pos_f32(get: &dyn Fn(&str) -> Option<String>, name: &str) -> Option<f32> {
    env_f32(get, name).filter(|value| *value > 0.0)
}

fn env_usize(get: &dyn Fn(&str) -> Option<String>, name: &str) -> Option<usize> {
    get(name)?.trim().parse::<usize>().ok()
}

fn env_path(get: &dyn Fn(&str) -> Option<String>, name: &str) -> Option<PathBuf> {
    get(name)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}

fn env_vec_f32(get: &dyn Fn(&str) -> Option<String>, name: &str) -> Option<Vec<f32>> {
    let raw = get(name)?;
    let values: Vec<f32> = raw
        .split(',')
        .filter_map(|part| part.trim().parse::<f32>().ok())
        .filter(|value| value.is_finite())
        .collect();
    (!values.is_empty()).then_some(values)
}

fn env_u32(get: &dyn Fn(&str) -> Option<String>, name: &str) -> Option<u32> {
    get(name)?.trim().parse::<u32>().ok()
}

fn env_u64(get: &dyn Fn(&str) -> Option<String>, name: &str) -> Option<u64> {
    get(name)?.trim().parse::<u64>().ok()
}

fn env_string(get: &dyn Fn(&str) -> Option<String>, name: &str) -> Option<String> {
    get(name)
}

fn env_path_raw(get: &dyn Fn(&str) -> Option<String>, name: &str) -> Option<PathBuf> {
    get(name).map(PathBuf::from)
}

fn env_csv(get: &dyn Fn(&str) -> Option<String>, name: &str) -> Option<Vec<String>> {
    get(name).map(|raw| raw.split(',').map(|part| part.trim().to_string()).collect())
}

fn env_triple_f32(get: &dyn Fn(&str) -> Option<String>, name: &str) -> Option<[f32; 3]> {
    let raw = get(name)?;
    let mut it = raw.split(',');
    let mut next = || -> Option<f32> {
        let value = it.next()?.trim().parse::<f32>().ok()?;
        value.is_finite().then_some(value)
    };
    Some([next()?, next()?, next()?])
}

fn env_dims3(get: &dyn Fn(&str) -> Option<String>, name: &str) -> Option<[usize; 3]> {
    let value = get(name)?;
    let parts: Vec<usize> = value
        .split(['x', ','])
        .filter_map(|part| part.trim().parse().ok())
        .collect();
    (parts.len() == 3 && parts.iter().all(|n| *n > 0)).then(|| [parts[0], parts[1], parts[2]])
}

fn env_patch_with(get: &dyn Fn(&str) -> Option<String>) -> RunConfig {
    let mut config = RunConfig::default();

    config.render.bloom = env_flag(get, "RHEO_OPT_bloom");
    config.render.taa = env_flag(get, "RHEO_OPT_taa");
    config.render.sky_debug = env_flag(get, "RHEO_OPT_sky_debug");
    config.render.metal_reflections = env_flag(get, "RHEO_OPT_metal_reflections");
    config.render.relief_reflections = env_flag(get, "RHEO_OPT_relief_reflections");
    config.render.caustics = env_flag(get, "RHEO_OPT_caustics");
    config.render.structural_shadows = env_flag(get, "RHEO_OPT_structural_shadows");
    config.render.volumetric = env_flag(get, "RHEO_OPT_volumetric");
    config.render.chart_gi = env_flag(get, "RHEO_OPT_chart_gi");
    config.render.gi_support = env_flag(get, "RHEO_OPT_gi_support");
    config.render.gi_aperture = env_flag(get, "RHEO_OPT_gi_aperture");
    config.render.surface_relief = env_flag(get, "RHEO_OPT_surface_relief");
    config.render.terrain_dust = env_flag(get, "RHEO_OPT_terrain_dust");
    config.render.observed_glass = env_flag(get, "RHEO_OPT_observed_glass");
    config.render.textures = env_flag(get, "RHEO_OPT_textures");
    config.render.fxaa = env_flag(get, "RHEO_OPT_fxaa");
    config.render.baseboard = env_flag(get, "RHEO_OPT_baseboard");
    config.render.shadow_field = env_flag(get, "RHEO_OPT_shadow_field");
    config.render.bloom_strength = env_f32(get, "RHEO_OPT_bloom_strength");
    config.render.bloom_threshold = env_f32(get, "RHEO_OPT_bloom_threshold");
    config.render.field_gain = env_f32(get, "RHEO_OPT_field_gain");
    config.render.exposure = env_f32(get, "RHEO_OPT_exposure");
    config.render.display_gain = env_f32(get, "RHEO_OPT_display_gain");
    config.render.surface_relief_gain = env_f32(get, "RHEO_OPT_surface_relief_gain");
    config.render.dither = env_f32(get, "RHEO_OPT_dither");
    config.render.grain = env_f32(get, "RHEO_OPT_grain");
    config.render.ambient = env_f32(get, "RHEO_OPT_ambient").map(|level| [level; 3]);
    config.render.gi_dims = env_dims3(get, "RHEO_DIMS_gi");
    config.render.optics_dims = env_dims3(get, "RHEO_DIMS_optics");
    config.render.scatter_dims = env_dims3(get, "RHEO_DIMS_scatter");
    config.render.local_dims = env_dims3(get, "RHEO_DIMS_local");
    config.render.gi_period = env_usize(get, "RHEO_GI_PERIOD")
        .filter(|period| *period > 0)
        .map(|period| period as u32);

    config.density.disable = env_present(get, "RHEO_NO_DENSITY");
    config.density.gain = env_f32(get, "RHEO_DENSITY_GAIN");
    config.density.background = env_vec_f32(get, "RHEO_DENSITY_BG").and_then(|parts| {
        (parts.len() == 3).then(|| [parts[0], parts[1], parts[2]])
    });
    config.density.file = env_path(get, "RHEO_DENSITY_FILE");
    config.density.bypass = env_present(get, "RHEO_DENSITY_BYPASS");

    config.carrier.field_texture = env_present(get, "RHEO_NO_FIELD_TEXTURE").map(|_| false);
    config.carrier.witness_warp = env_present(get, "RHEO_NO_WITNESS_WARP").map(|_| false);
    config.carrier.observed_depth = env_present(get, "RHEO_NO_OBSERVED_DEPTH").map(|_| false);
    config.carrier.observed_field = env_present(get, "RHEO_NO_OBSERVED_FIELD").map(|_| false);
    config.carrier.motif_charts = env_flag(get, "RHEO_MOTIF_CHARTS");
    config.carrier.support_splat = env_flag(get, "RHEO_SUPPORT_SPLAT");
    config.carrier.support_splat_carrier = env_flag(get, "RHEO_SUPPORT_SPLAT_CARRIER");
    config.carrier.mesh = env_present(get, "RHEO_NO_MESH").map(|_| false);
    config.carrier.mesh_override = env_path(get, "RHEO_MESH_OVERRIDE");

    config.walk.speed = env_pos_f32(get, "RHEO_WALK_SPEED");
    config.walk.floor = env_vec_f32(get, "RHEO_WALK_FLOOR").and_then(|parts| {
        (parts.len() == 2).then(|| [parts[0], parts[1]])
    });
    config.walk.cell = env_pos_f32(get, "RHEO_WALK_CELL");
    config.walk.eye = env_pos_f32(get, "RHEO_WALK_EYE");
    config.walk.roll = env_f32(get, "RHEO_WALK_ROLL");
    config.walk.goal = env_vec_f32(get, "RHEO_WALK_GOAL").and_then(|parts| match parts.len() {
        2 => Some([parts[0], 0.0, parts[1]]),
        3.. => Some([parts[0], parts[1], parts[2]]),
        _ => None,
    });
    config.walk.distance = env_pos_f32(get, "RHEO_WALK_DISTANCE");
    config.walk.stream = env_usize(get, "RHEO_WALK_STREAM").filter(|steps| *steps > 0);
    config.walk.stream_step = env_pos_f32(get, "RHEO_WALK_STREAM_STEP");
    config.walk.tile = env_usize(get, "RHEO_WALK_TILE");
    config.walk.tile_step = env_vec_f32(get, "RHEO_WALK_STEP").and_then(|parts| {
        (parts.len() == 3).then(|| [parts[0], parts[1], parts[2]])
    });
    config.walk.capture = env_present(get, "RHEO_WALK_CAPTURE");
    config.walk.source_pos = env_present(get, "RHEO_WALK_SOURCE_POS");
    config.walk.spine = env_present(get, "RHEO_WALK_SPINE");
    config.walk.debug = env_present(get, "RHEO_WALK_DEBUG");
    config.walk.poses_path = env_path(get, "RHEO_WALK_POSES");
    config.walk.scene_support = env_present(get, "RHEO_SCENE_SUPPORT");
    config.walk.no_scene_support = env_present(get, "RHEO_NO_SCENE_SUPPORT");
    config.walk.autowalk_step = env_pos_f32(get, "RHEO_AUTOWALK_STEP");
    config.walk.no_collision = env_present(get, "RHEO_NO_COLLISION");

    config.stream.step = env_pos_f32(get, "RHEO_STREAM_STEP");
    config.stream.scene_step = env_pos_f32(get, "RHEO_SCENE_STEP");
    config.stream.min_z = env_f32(get, "RHEO_STREAM_MIN_Z");
    config.stream.disable = env_present(get, "RHEO_NO_STREAM");
    config.stream.toroidal_period_m = env_pos_f32(get, "RHEO_TOROIDAL_PERIOD");

    config.fit.path = env_path(get, "RHEO_ARCH_FIT");
    config.fit.geometry = env_present(get, "RHEO_FIT_GEOMETRY");
    config.fit.lighting = env_present(get, "RHEO_FIT_LIGHTING");
    config.fit.stage_fraction = env_f32(get, "RHEO_FIT_STAGE_FRACTION");
    config.fit.half_width = env_f32(get, "RHEO_FIT_HALF_W");
    config.fit.floor_y = env_f32(get, "RHEO_FIT_FLOOR_Y");
    config.fit.ceil_y = env_f32(get, "RHEO_FIT_CEIL_Y");
    config.fit.door_bottom = env_f32(get, "RHEO_FIT_DOOR_BOTTOM");
    config.fit.door_top = env_f32(get, "RHEO_FIT_DOOR_TOP");
    config.fit.panel_offset = env_f32(get, "RHEO_FIT_PANEL_OFFSET");
    config.fit.panel_half = env_f32(get, "RHEO_FIT_PANEL_HALF");
    config.fit.lamp_y_offset = env_f32(get, "RHEO_FIT_LAMP_Y");
    config.fit.gain = env_f32(get, "RHEO_FIT_GAIN");
    config.fit.wall_gain = env_f32(get, "RHEO_FIT_WALL_GAIN");
    config.fit.floor_gain = env_f32(get, "RHEO_FIT_FLOOR_GAIN");
    config.fit.facade_gain = env_f32(get, "RHEO_FIT_FACADE_GAIN");
    config.fit.stone_gain = env_f32(get, "RHEO_FIT_STONE_GAIN");
    config.fit.ambient_r = env_f32(get, "RHEO_FIT_AMBIENT_R");
    config.fit.ambient_g = env_f32(get, "RHEO_FIT_AMBIENT_G");
    config.fit.ambient_b = env_f32(get, "RHEO_FIT_AMBIENT_B");
    config.fit.light_gain = env_f32(get, "RHEO_FIT_LIGHT_GAIN");
    config.fit.ambient_contrast = env_f32(get, "RHEO_FIT_AMBIENT_CONTRAST");
    config.fit.light_contrast = env_f32(get, "RHEO_FIT_LIGHT_CONTRAST");
    config.fit.bounce_gain = env_f32(get, "RHEO_FIT_BOUNCE_GAIN");
    config.fit.sky_gain = env_f32(get, "RHEO_FIT_SKY_GAIN");
    config.fit.sky_visual_gain = env_f32(get, "RHEO_FIT_SKY_VISUAL_GAIN");

    config.legacy.grammar_baseline = env_present(get, "RHEO_GRAMMAR_BASELINE");
    config.legacy.base_scene = env_present(get, "RHEO_BASE_SCENE");
    config.legacy.holon_start = env_present(get, "RHEO_HOLON_START");
    config.legacy.periodic = env_present(get, "RHEO_PERIODIC");
    config.legacy.no_holon = env_present(get, "RHEO_NO_HOLON");
    config.legacy.no_fit = env_present(get, "RHEO_NO_FIT");
    config.legacy.no_lamp = env_present(get, "RHEO_NO_LAMP");
    config.legacy.no_sun = env_present(get, "RHEO_NO_SUN");
    config.legacy.field_synth = env_present(get, "RHEO_FIELD_SYNTH");
    config.legacy.forward_synth = env_present(get, "RHEO_FORWARD_SYNTH");
    config.legacy.overlay = env_present(get, "RHEO_OVERLAY");
    config.legacy.no_overlay = env_present(get, "RHEO_NO_OVERLAY");
    config.legacy.no_light_calib = env_present(get, "RHEO_NO_LIGHT_CALIB");
    config.legacy.custom_poses_observed = env_present(get, "RHEO_CUSTOM_POSES_OBSERVED");

    config.facets.no_facets = env_present(get, "RHEO_NO_FACETS");
    config.facets.debug = env_present(get, "RHEO_DEBUG_FACETS");
    config.facets.max = env_usize(get, "RHEO_FACETS_MAX");

    config.warp.coverage = env_present(get, "RHEO_WARP_COVERAGE");
    config.warp.fusion = env_present(get, "RHEO_WARP_FUSION");
    config.warp.views = env_usize(get, "RHEO_WARP_VIEWS");
    config.warp.build_surfels = env_present(get, "RHEO_BUILD_SURFELS");

    config.field.witness_slack = env_f32(get, "RHEO_WITNESS_SLACK");
    config.field.provenance_view = env_present(get, "RHEO_PROVENANCE_VIEW");
    config.field.excitation_view = env_present(get, "RHEO_EXCITATION_VIEW");
    config.field.exclude_view = env_csv(get, "RHEO_EXCLUDE_VIEW");
    config.field.field_views = env_usize(get, "RHEO_FIELD_VIEWS");
    config.field.field_gauge = env_f32(get, "RHEO_FIELD_GAUGE");
    config.field.field_noinverse = env_present(get, "RHEO_FIELD_NOINVERSE");
    config.field.inverse_views = env_usize(get, "RHEO_INVERSE_VIEWS");
    config.field.field_nodepth = env_present(get, "RHEO_FIELD_NODEPTH");
    config.field.field_nomiss = env_present(get, "RHEO_FIELD_NOMISS");
    config.field.scan_seed = env_present(get, "RHEO_SCAN_SEED");
    config.field.edge_guard = env_present(get, "RHEO_EDGE_GUARD");
    config.field.corroborate = env_present(get, "RHEO_CORROBORATE");
    config.field.fade = env_present(get, "RHEO_FADE");
    config.field.no_warp_fallback = env_present(get, "RHEO_NO_WARP_FALLBACK");
    config.field.pixel_debug = env_present(get, "RHEO_PIXEL_DEBUG");
    config.field.field_at_observed = env_present(get, "RHEO_FIELD_AT_OBSERVED");
    config.field.no_reproject = env_present(get, "RHEO_NO_REPROJECT");
    config.field.no_roll_rot = env_present(get, "RHEO_NO_ROLL_ROT");
    config.field.no_dense_appearance = env_present(get, "RHEO_NO_DENSE_APPEARANCE");
    config.field.observed_gauge = env_pos_f32(get, "RHEO_OBSERVED_GAUGE");
    config.field.observed_start = env_present(get, "RHEO_OBSERVED_START");
    config.field.stabilize_evidence = env_present(get, "RHEO_STABILIZE_EVIDENCE");
    config.field.synth_gauge = env_f32(get, "RHEO_SYNTH_GAUGE");
    config.field.synth_views = env_usize(get, "RHEO_SYNTH_VIEWS");
    config.field.synth_stride = env_usize(get, "RHEO_SYNTH_STRIDE");
    config.field.cpu_warp = env_present(get, "RHEO_CPU_WARP");
    config.field.warp_splat = env_present(get, "RHEO_WARP_SPLAT");
    config.field.gpu_stride = env_usize(get, "RHEO_GPU_STRIDE");
    config.field.gpu_views = env_usize(get, "RHEO_GPU_VIEWS");
    config.field.gpu_debug = env_f32(get, "RHEO_GPU_DEBUG");

    config.actor.iou = env_present(get, "RHEO_ACTOR_IOU");
    config.actor.debug = env_present(get, "RHEO_ACTOR_DEBUG");
    config.actor.solve = env_present(get, "RHEO_ACTOR_SOLVE");
    config.actor.nocap = env_present(get, "RHEO_ACTOR_NOCAP");
    config.actor.head_debug = env_present(get, "RHEO_HEAD_DEBUG");
    config.actor.camera_y = env_f32(get, "RHEO_CAMERA_Y");

    config.diagnostic.warp_debug = env_present(get, "RHEO_WARP_DEBUG");
    config.diagnostic.startup_timing = env_present(get, "RHEO_STARTUP_TIMING");
    config.diagnostic.timing = env_present(get, "RHEOPLAY_TIMING");
    config.diagnostic.session_debug = env_present(get, "RHEO_SESSION_DEBUG");
    config.diagnostic.page_stats = env_present(get, "RHEO_PAGE_STATS");
    config.diagnostic.matter_trace = env_present(get, "RHEO_MATTER_TRACE");
    config.diagnostic.shadow_mask = env_present(get, "RHEO_SHADOW_MASK");
    config.diagnostic.prov_mask = env_present(get, "RHEO_PROV_MASK");
    config.diagnostic.keep_frames = env_present(get, "RHEO_KEEP_FRAMES");
    config.diagnostic.mover_trace = env_path_raw(get, "RHEO_MOVER_TRACE");
    config.diagnostic.dump_surfels = env_path_raw(get, "RHEO_DUMP_SURFELS");
    config.diagnostic.warmup = env_u32(get, "RHEO_WARMUP");
    config.diagnostic.sun_dir = env_triple_f32(get, "RHEO_SUN_DIR");
    config.diagnostic.sun_az = env_f32(get, "RHEO_SUN_AZ");
    config.diagnostic.sun_alt = env_f32(get, "RHEO_SUN_ALT");
    config.diagnostic.arch_light_gain = env_present(get, "RHEO_ARCH_LIGHT_GAIN");
    config.diagnostic.no_cloth_support = env_present(get, "RHEO_NO_CLOTH_SUPPORT");

    config.window.scene_window = env_present(get, "RHEO_SCENE_WINDOW");
    config.window.close_ms = env_u64(get, "RHEOPLAY_CLOSE_MS");
    config.window.script = env_string(get, "RHEOPLAY_SCRIPT");
    config.window.window_debug = env_present(get, "RHEO_WINDOW_DEBUG");
    config.window.glass_debug = env_present(get, "RHEO_GLASS_DEBUG");
    config.window.depth_readback = env_present(get, "RHEO_DEPTH_READBACK");

    config.control.path = env_path_raw(get, "RHEO_CONTROL");
    config.control.wasd_script = env_string(get, "RHEO_WASD_SCRIPT");
    config.control.spawn_light = env_string(get, "RHEO_SPAWN_LIGHT");
    config.control.session_interact = env_present(get, "RHEOPLAY_SESSION_INTERACT");

    config.autowalk.enabled = env_present(get, "RHEOPLAY_AUTOWALK");
    config.autowalk.path = env_present(get, "RHEOPLAY_AUTOWALK_PATH");
    config.autowalk.straight = env_present(get, "RHEOPLAY_AUTOWALK_STRAIGHT");
    config.autowalk.zigzag = env_present(get, "RHEOPLAY_AUTOWALK_ZIGZAG");
    config.autowalk.lane = env_f32(get, "RHEOPLAY_AUTOWALK_LANE");

    config
}

/// Parse the generator's compatibility switches into one typed layer. Kept
/// out of the player's `env_patch` so machine-local paths like `HOME` never
/// enter the run manifest digest.
fn env_generator_patch_with(get: &dyn Fn(&str) -> Option<String>) -> GeneratorConfig {
    GeneratorConfig {
        python: env_string(get, "DZOG_GEN_PYTHON"),
        home: env_string(get, "HOME"),
        chain: env_string(get, "DZOG_CHAIN"),
        no_mesh: env_present(get, "DZOG_NO_MESH"),
        periodic: env_present(get, "DZOG_PERIODIC"),
        unfold_breadth: env_u32(get, "DZOG_UNFOLD_BREADTH"),
        unfold_cell: env_pos_f32(get, "RHEO_UNFOLD_CELL"),
        unfold_dims: env_dims3(get, "RHEO_UNFOLD_DIMS"),
        toroidal_period_m: env_pos_f32(get, "RHEO_TOROIDAL_PERIOD"),
        observed_only: env_present(get, "DZOG_UNFOLD_OBSERVED_ONLY"),
        unfold_diagnostics: env_path_raw(get, "RHEO_UNFOLD_DIAGNOSTICS"),
        unfold_forms: env_present(get, "DZOG_UNFOLD_FORMS"),
        replace_mesh: env_present(get, "DZOG_REPLACE_MESH"),
        leaf_copy: env_present(get, "DZOG_LEAF_COPY"),
        no_observer_mask: env_present(get, "DZOG_NO_OBSERVER_MASK"),
        no_actor_mask: env_present(get, "DZOG_NO_ACTOR_MASK"),
    }
}

/// Parse the legacy environment switches into one typed override layer.
/// Invalid values are ignored, preserving the historical lenient behavior.
pub fn env_patch() -> RunConfig {
    let _guard = env_compat_lock();
    env_patch_with(&|name| {
        rheo_env::var_os(name).map(|value| value.to_string_lossy().into_owned())
    })
}

/// Serialize a test that temporarily sets compatibility env switches, then
/// restore the process environment before releasing the lock. Test-only.
#[cfg(test)]
pub(crate) fn with_env_switches<T>(
    pairs: &[(&str, &str)],
    f: impl FnOnce() -> T,
) -> T {
    let guard = env_compat_lock();
    let saved: Vec<(String, Option<std::ffi::OsString>)> = pairs
        .iter()
        .map(|(name, value)| {
            let old = rheo_env::var_os(name);
            // SAFETY: serialized by env_compat_lock against compatibility reads.
            unsafe { std::env::set_var(name, value) };
            ((*name).to_string(), old)
        })
        .collect();
    let result = f();
    for (name, old) in saved {
        // SAFETY: serialized by env_compat_lock against compatibility reads.
        unsafe {
            match old {
                Some(value) => std::env::set_var(&name, value),
                None => std::env::remove_var(&name),
            }
        }
    }
    drop(guard);
    result
}

#[cfg(test)]
fn env_patch_from(
    pairs: &[(&str, &str)],
) -> RunConfig {
    let map: BTreeMap<String, String> = pairs
        .iter()
        .map(|(name, value)| ((*name).to_string(), (*value).to_string()))
        .collect();
    env_patch_with(&|name| map.get(name).cloned())
}

#[cfg(test)]
fn generator_patch_from(pairs: &[(&str, &str)]) -> GeneratorConfig {
    let map: BTreeMap<String, String> = pairs
        .iter()
        .map(|(name, value)| ((*name).to_string(), (*value).to_string()))
        .collect();
    env_generator_patch_with(&|name| map.get(name).cloned())
}

pub fn env_render() -> RenderConfig {
    env_patch().render
}

pub fn env_density() -> DensityConfig {
    env_patch().density
}

pub fn env_walk() -> WalkConfig {
    env_patch().walk
}

pub fn env_stream() -> StreamConfig {
    env_patch().stream
}

pub fn env_legacy() -> LegacyConfig {
    env_patch().legacy
}

pub fn env_generator() -> GeneratorConfig {
    let _guard = env_compat_lock();
    env_generator_patch_with(&|name| {
        rheo_env::var_os(name).map(|value| value.to_string_lossy().into_owned())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn precedence_is_bundle_then_params_then_cli_then_run() {
        let mut bundle = RunConfig::default();
        bundle.render.bloom = Some(true);
        bundle.render.exposure = Some(0.5);
        bundle.walk.speed = Some(1.0);
        bundle.walk.cell = Some(0.8);
        let mut params = RunConfig::default();
        params.render.exposure = Some(0.75);
        params.walk.speed = Some(2.0);
        params.density.gain = Some(1.5);
        let mut cli = RunConfig::default();
        cli.walk.speed = Some(3.0);
        cli.stream.step = Some(8.0);
        let mut env = RunConfig::default();
        env.walk.speed = Some(3.5);
        env.stream.step = Some(6.0);
        let mut run = RunConfig::default();
        run.walk.speed = Some(4.0);
        run.render.bloom = Some(false);
        let resolved = resolve_layers(ConfigLayers {
            bundle: Some(bundle),
            params: Some(params),
            cli: Some(cli),
            env: Some(env),
            run: Some(run),
        })
        .expect("resolve");
        assert_eq!(resolved.config.render.bloom, Some(false));
        assert_eq!(resolved.config.render.exposure, Some(0.75));
        assert_eq!(resolved.config.walk.speed, Some(4.0));
        assert_eq!(resolved.config.walk.cell, Some(0.8));
        assert_eq!(resolved.config.density.gain, Some(1.5));
        assert_eq!(resolved.config.stream.step, Some(6.0));
        assert_eq!(resolved.provenance["render.bloom"], ValueSource::Run);
        assert_eq!(resolved.provenance["render.exposure"], ValueSource::Params);
        assert_eq!(resolved.provenance["walk.speed"], ValueSource::Run);
        assert_eq!(resolved.provenance["walk.cell"], ValueSource::Bundle);
        assert_eq!(resolved.provenance["density.gain"], ValueSource::Params);
        assert_eq!(resolved.provenance["stream.step"], ValueSource::Env);
        // Unset values stay absent and default to the scene/runtime default.
        assert_eq!(resolved.config.render.bloom_strength, None);
        assert!(!resolved.provenance.contains_key("render.bloom_strength"));
    }

    #[test]
    fn cli_overrides_params_and_env_is_overridable_by_run() {
        let mut params = RunConfig::default();
        params.walk.enabled = Some(true);
        params.walk.speed = Some(2.0);
        let mut cli = RunConfig::default();
        cli.walk.enabled = Some(false);
        let resolved = resolve_layers(ConfigLayers {
            params: Some(params),
            cli: Some(cli),
            ..ConfigLayers::default()
        })
        .expect("resolve");
        assert_eq!(resolved.config.walk.enabled, Some(false));
        assert_eq!(resolved.config.walk.speed, Some(2.0));
        assert_eq!(resolved.provenance["walk.enabled"], ValueSource::Cli);
        assert_eq!(resolved.provenance["walk.speed"], ValueSource::Params);
    }

    #[test]
    fn validation_rejects_bad_values_with_field_provenance() {
        let mut config = RunConfig::default();
        config.walk.speed = Some(0.0);
        let error = config.validate().expect_err("zero speed rejected");
        assert_eq!(error.field, "walk.speed");
        let mut config = RunConfig::default();
        config.stream.step = Some(-2.0);
        assert_eq!(config.validate().unwrap_err().field, "stream.step");
        let mut config = RunConfig::default();
        config.fit.ambient = Some([0.1, f32::NAN, 0.2]);
        assert_eq!(config.validate().unwrap_err().field, "fit.ambient");
        let mut config = RunConfig::default();
        config.walk.floor = Some([0.0, f32::INFINITY]);
        assert_eq!(config.validate().unwrap_err().field, "walk.floor");
        let config = RunConfig {
            schema: Some("rheo-run-config/999".into()),
            ..RunConfig::default()
        };
        assert_eq!(config.validate().unwrap_err().field, "schema");
    }

    #[test]
    fn serde_roundtrip_is_deterministic_and_unknown_fields_fail() {
        let mut config = RunConfig::default();
        config.render.exposure = Some(0.9);
        config.walk.speed = Some(2.5);
        config.fit.gain = Some(1.1);
        config.legacy.grammar_baseline = Some(true);
        let json = serde_json::to_string(&config).unwrap();
        let again: RunConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(again, config);
        assert!(serde_json::from_str::<RunConfig>(r#"{"render":{"bogus":1}}"#).is_err());
    }

    #[test]
    fn render_and_fit_apply_only_explicit_fields() {
        let mut options = RoomOptions::default();
        let original_bloom = options.bloom;
        let original_exposure = options.exposure;
        let mut render = RenderConfig::default();
        render.exposure = Some(2.0);
        render.apply_to_room_options(&mut options);
        assert_eq!(options.exposure, 2.0);
        assert_eq!(options.bloom, original_bloom);
        assert_ne!(original_exposure, 2.0);

        let mut fit = ArchFit::default();
        let original_gain = fit.gain;
        let mut config = FitConfig::default();
        config.light_gain = Some(0.9);
        config.ambient_r = Some(0.2);
        config.apply_to_arch_fit(&mut fit);
        assert_eq!(fit.gain, original_gain);
        assert_eq!(fit.light_gain, 0.9);
        assert_eq!(fit.ambient[0], 0.2);
    }

    #[test]
    fn manifest_json_exposes_values_and_provenance() {
        let mut params = RunConfig::default();
        params.walk.speed = Some(2.0);
        let resolved = resolve_layers(ConfigLayers {
            params: Some(params),
            ..ConfigLayers::default()
        })
        .unwrap();
        let manifest = resolved.manifest_json();
        assert_eq!(manifest["schema"], CONFIG_SCHEMA);
        assert_eq!(manifest["values"]["walk"]["speed"], 2.0);
        assert_eq!(manifest["provenance"]["walk.speed"], "params");
        assert_eq!(manifest["precedence"][0], "bundle");
        assert_eq!(manifest["precedence"][3], "env");
    }

    #[test]
    fn params_json_file_loads_typed_patch() {
        let path = std::env::temp_dir().join(format!(
            "dzog-play-params-{}.json",
            std::process::id()
        ));
        std::fs::write(&path, r#"{"walk":{"speed":2.25},"render":{"bloom":false}}"#).unwrap();
        let config = load_params_config(&path).expect("params");
        assert_eq!(config.walk.speed, Some(2.25));
        assert_eq!(config.render.bloom, Some(false));
        let _ = std::fs::remove_file(path);
        assert!(load_params_config(Path::new("/nonexistent/params.json")).is_err());
    }

    fn seed_bundle(manifest: Value, config_section: Option<&[u8]>) -> Vec<u8> {
        let mut all = vec![
            rheo_bundle::BundleSection { name: "relations", role: "seed", bytes: b"{}" },
            rheo_bundle::BundleSection { name: "family", role: "seed", bytes: b"{}" },
            rheo_bundle::BundleSection { name: "constraints", role: "seed", bytes: b"{}" },
            rheo_bundle::BundleSection { name: "provenance", role: "seed", bytes: b"{}" },
        ];
        if let Some(bytes) = config_section {
            all.push(rheo_bundle::BundleSection {
                name: "config",
                role: "inferred",
                bytes,
            });
        }
        rheo_bundle::write_seed_bundle(manifest, &all).unwrap()
    }

    #[test]
    fn bundle_config_loads_from_section_and_manifest_with_precedence() {
        let section = br#"{"schema":"rheo-run-config/1","render":{"bloom":false,"exposure":0.4},"walk":{"speed":1.0,"cell":0.7},"density":{"gain":0.8}}"#;
        let bytes = seed_bundle(serde_json::json!({"fidelity": "inspired"}), Some(section));
        let config = load_bundle_config_bytes(&bytes).unwrap().expect("config section");
        assert_eq!(config.render.bloom, Some(false));
        assert_eq!(config.walk.cell, Some(0.7));
        assert_eq!(config.density.gain, Some(0.8));

        // Manifest config wins over a section config.
        let manifest_bytes = seed_bundle(
            serde_json::json!({
                "fidelity": "inspired",
                "config": {"schema": "rheo-run-config/1", "render": {"exposure": 0.2}}
            }),
            Some(section),
        );
        let manifest_config = load_bundle_config_bytes(&manifest_bytes).unwrap().unwrap();
        assert_eq!(manifest_config.render.exposure, Some(0.2));
        assert_eq!(manifest_config.render.bloom, None);

        // Scene-embedded config is the last fallback.
        let scene = br#"{"config":{"schema":"rheo-run-config/1","render":{"exposure":0.33}}}"#;
        let scene_bytes = {
            let sections = [
                rheo_bundle::BundleSection { name: "relations", role: "seed", bytes: b"{}" },
                rheo_bundle::BundleSection { name: "family", role: "seed", bytes: b"{}" },
                rheo_bundle::BundleSection { name: "constraints", role: "seed", bytes: b"{}" },
                rheo_bundle::BundleSection { name: "provenance", role: "seed", bytes: b"{}" },
                rheo_bundle::BundleSection { name: "scene", role: "seed", bytes: scene },
            ];
            rheo_bundle::write_seed_bundle(serde_json::json!({"fidelity": "inspired"}), &sections)
                .unwrap()
        };
        let scene_config = load_bundle_config_bytes(&scene_bytes).unwrap().unwrap();
        assert_eq!(scene_config.render.exposure, Some(0.33));

        // Real resolution keeps bundle < params < CLI < env < run precedence.
        let path = std::env::temp_dir().join(format!(
            "dzog-play-bundle-config-{}.rheob",
            std::process::id()
        ));
        std::fs::write(&path, &bytes).unwrap();
        let params_path = std::env::temp_dir().join(format!(
            "dzog-play-bundle-params-{}.json",
            std::process::id()
        ));
        std::fs::write(
            &params_path,
            r#"{"render":{"exposure":0.5},"walk":{"speed":2.0},"density":{"gain":1.2}}"#,
        )
        .unwrap();
        let mut cli = RunConfig::default();
        cli.render.exposure = Some(0.6);
        cli.walk.speed = Some(3.0);
        cli.stream.step = Some(8.0);
        let mut env = RunConfig::default();
        env.render.exposure = Some(0.7);
        env.walk.speed = Some(3.5);
        env.stream.step = Some(6.0);
        let resolved =
            resolve_run_config_with_env(&path, Some(&params_path), &cli, env.clone()).unwrap();
        assert_eq!(resolved.config.render.bloom, Some(false));
        assert_eq!(resolved.config.walk.cell, Some(0.7));
        assert_eq!(resolved.config.density.gain, Some(1.2));
        assert_eq!(resolved.config.render.exposure, Some(0.7));
        assert_eq!(resolved.config.walk.speed, Some(3.5));
        assert_eq!(resolved.config.stream.step, Some(6.0));
        assert_eq!(resolved.provenance["render.bloom"], ValueSource::Bundle);
        assert_eq!(resolved.provenance["walk.cell"], ValueSource::Bundle);
        assert_eq!(resolved.provenance["density.gain"], ValueSource::Params);
        assert_eq!(resolved.provenance["render.exposure"], ValueSource::Env);
        assert_eq!(resolved.provenance["walk.speed"], ValueSource::Env);
        assert_eq!(resolved.provenance["stream.step"], ValueSource::Env);
        // A run layer overrides even the compatibility env layer.
        let with_run = resolve_layers(ConfigLayers {
            bundle: Some(load_bundle_config_bytes(&bytes).unwrap().unwrap()),
            params: None,
            cli: Some(cli),
            env: Some(env),
            run: Some({
                let mut run = RunConfig::default();
                run.walk.speed = Some(4.0);
                run
            }),
        })
        .unwrap();
        assert_eq!(with_run.config.walk.speed, Some(4.0));
        assert_eq!(with_run.provenance["walk.speed"], ValueSource::Run);
        let _ = std::fs::remove_file(path);
        let _ = std::fs::remove_file(params_path);
    }

    #[test]
    fn config_digest_is_stable_and_manifest_exposes_digest_and_provenance() {
        let mut config = RunConfig::default();
        config.render.exposure = Some(0.8);
        config.walk.speed = Some(2.0);
        let a = resolve_layers(ConfigLayers {
            params: Some(config.clone()),
            ..ConfigLayers::default()
        })
        .unwrap();
        let b = resolve_layers(ConfigLayers {
            params: Some(config.clone()),
            ..ConfigLayers::default()
        })
        .unwrap();
        assert_eq!(a.digest(), b.digest());
        assert_eq!(a.digest().len(), 64);
        let mut changed = config.clone();
        changed.walk.speed = Some(2.5);
        let c = resolve_layers(ConfigLayers {
            params: Some(changed),
            ..ConfigLayers::default()
        })
        .unwrap();
        assert_ne!(a.digest(), c.digest());
        let manifest = a.manifest_json();
        assert_eq!(manifest["digest"], a.digest());
        assert_eq!(manifest["provenance"]["render.exposure"], "params");
        assert_eq!(manifest["values"]["walk"]["speed"], 2.0);
        assert_eq!(manifest["schema"], CONFIG_SCHEMA);
    }

    #[test]
    fn legacy_env_compatibility_parses_typed_fields_leniently() {
        let env = env_patch_from(&[
            ("RHEO_OPT_exposure", "0.65"),
            ("RHEO_OPT_bloom", "off"),
            ("RHEO_NO_DENSITY", ""),
            ("RHEO_DENSITY_GAIN", "1.4"),
            ("RHEO_NO_OBSERVED_FIELD", ""),
            ("RHEO_NO_FIELD_TEXTURE", ""),
            ("RHEO_MOTIF_CHARTS", "1"),
            ("RHEO_SUPPORT_SPLAT", "1"),
            ("RHEO_SUPPORT_SPLAT_CARRIER", "1"),
            ("RHEO_DIMS_gi", "24x18x36"),
            ("RHEO_GI_PERIOD", "2"),
            ("RHEO_WALK_SPEED", "3.25"),
            ("RHEO_WALK_FLOOR", "0.1,-0.2"),
            ("RHEO_WALK_CELL", "0.5"),
            ("RHEO_WALK_EYE", "1.7"),
            ("RHEO_WALK_SPEED_BOGUS", "x"),
            ("RHEO_OPT_grain", "not-a-number"),
            ("RHEO_OVERLAY", "1"),
            ("RHEO_NO_OVERLAY", ""),
            ("RHEO_NO_LIGHT_CALIB", "1"),
        ]);
        assert_eq!(env.render.exposure, Some(0.65));
        assert_eq!(env.render.bloom, Some(false));
        assert_eq!(env.render.gi_dims, Some([24, 18, 36]));
        assert_eq!(env.render.gi_period, Some(2));
        assert_eq!(env.render.grain, None);
        assert_eq!(env.density.disable, Some(true));
        assert_eq!(env.density.gain, Some(1.4));
        assert_eq!(env.carrier.observed_field, Some(false));
        assert_eq!(env.carrier.field_texture, Some(false));
        assert_eq!(env.carrier.motif_charts, Some(true));
        assert_eq!(env.carrier.support_splat, Some(true));
        assert_eq!(env.carrier.support_splat_carrier, Some(true));
        assert_eq!(env.walk.speed, Some(3.25));
        assert_eq!(env.walk.floor, Some([0.1, -0.2]));
        assert_eq!(env.walk.cell, Some(0.5));
        assert_eq!(env.walk.eye, Some(1.7));
        assert_eq!(env.walk.debug, None);
        assert_eq!(env.legacy.overlay, Some(true));
        assert_eq!(env.legacy.no_overlay, Some(true));
        assert_eq!(env.legacy.no_light_calib, Some(true));

        // CLI is below the env compatibility layer, run is above it.
        let mut cli = RunConfig::default();
        cli.walk.speed = Some(1.0);
        cli.render.exposure = Some(0.2);
        let resolved = resolve_layers(ConfigLayers {
            cli: Some(cli),
            env: Some(env),
            ..ConfigLayers::default()
        })
        .unwrap();
        assert_eq!(resolved.config.walk.speed, Some(3.25));
        assert_eq!(resolved.config.render.exposure, Some(0.65));
        assert_eq!(resolved.provenance["walk.speed"], ValueSource::Env);
        assert_eq!(resolved.provenance["render.exposure"], ValueSource::Env);
    }

    #[test]
    fn runtime_diagnostic_actor_window_control_autowalk_and_generator_envs_parse() {
        let env = env_patch_from(&[
            ("RHEO_NO_FACETS", "1"),
            ("RHEO_DEBUG_FACETS", ""),
            ("RHEO_FACETS_MAX", "12"),
            ("RHEO_WARP_COVERAGE", "1"),
            ("RHEO_WARP_FUSION", "1"),
            ("RHEO_WARP_VIEWS", "5"),
            ("RHEO_BUILD_SURFELS", "1"),
            ("RHEO_WITNESS_SLACK", "2.5"),
            ("RHEO_PROVENANCE_VIEW", "1"),
            ("RHEO_EXCITATION_VIEW", "1"),
            ("RHEO_EXCLUDE_VIEW", " v1, v2 "),
            ("RHEO_FIELD_VIEWS", "4"),
            ("RHEO_FIELD_GAUGE", "1.7"),
            ("RHEO_FIELD_NOINVERSE", "1"),
            ("RHEO_INVERSE_VIEWS", "2"),
            ("RHEO_FIELD_NODEPTH", "1"),
            ("RHEO_FIELD_NOMISS", "1"),
            ("RHEO_SCAN_SEED", "1"),
            ("RHEO_EDGE_GUARD", "1"),
            ("RHEO_CORROBORATE", "1"),
            ("RHEO_FADE", "1"),
            ("RHEO_NO_WARP_FALLBACK", "1"),
            ("RHEO_PIXEL_DEBUG", "1"),
            ("RHEO_FIELD_AT_OBSERVED", "1"),
            ("RHEO_NO_REPROJECT", "1"),
            ("RHEO_NO_ROLL_ROT", "1"),
            ("RHEO_NO_DENSE_APPEARANCE", "1"),
            ("RHEO_OBSERVED_GAUGE", "1.25"),
            ("RHEO_OBSERVED_START", "1"),
            ("RHEO_STABILIZE_EVIDENCE", "1"),
            ("RHEO_SYNTH_GAUGE", "0.9"),
            ("RHEO_SYNTH_VIEWS", "6"),
            ("RHEO_SYNTH_STRIDE", "3"),
            ("RHEO_CPU_WARP", "1"),
            ("RHEO_WARP_SPLAT", "1"),
            ("RHEO_GPU_STRIDE", "2"),
            ("RHEO_GPU_VIEWS", "2"),
            ("RHEO_GPU_DEBUG", "3.5"),
            ("RHEO_ACTOR_IOU", "1"),
            ("RHEO_ACTOR_DEBUG", "1"),
            ("RHEO_ACTOR_SOLVE", "1"),
            ("RHEO_ACTOR_NOCAP", "1"),
            ("RHEO_HEAD_DEBUG", "1"),
            ("RHEO_CAMERA_Y", "1.8"),
            ("RHEO_WARP_DEBUG", "1"),
            ("RHEO_STARTUP_TIMING", "1"),
            ("RHEOPLAY_TIMING", "1"),
            ("RHEO_SESSION_DEBUG", "1"),
            ("RHEO_PAGE_STATS", "1"),
            ("RHEO_MATTER_TRACE", "1"),
            ("RHEO_SHADOW_MASK", "1"),
            ("RHEO_PROV_MASK", "1"),
            ("RHEO_KEEP_FRAMES", "1"),
            ("RHEO_MOVER_TRACE", "/tmp/mover.jsonl"),
            ("RHEO_DUMP_SURFELS", "/tmp/surfels.bin"),
            ("RHEO_WARMUP", "7"),
            ("RHEO_SUN_DIR", "0,1,0"),
            ("RHEO_SUN_AZ", "180"),
            ("RHEO_SUN_ALT", "30"),
            ("RHEO_ARCH_LIGHT_GAIN", "1"),
            ("RHEO_NO_CLOTH_SUPPORT", "1"),
            ("RHEO_SCENE_WINDOW", "1"),
            ("RHEOPLAY_CLOSE_MS", "1500"),
            ("RHEOPLAY_SCRIPT", "picker"),
            ("RHEO_WINDOW_DEBUG", "1"),
            ("RHEO_GLASS_DEBUG", "1"),
            ("RHEO_DEPTH_READBACK", "1"),
            ("RHEO_CONTROL", "/tmp/control.json"),
            ("RHEO_WASD_SCRIPT", "w:2,a:1"),
            ("RHEO_SPAWN_LIGHT", "1,2,3,4,5,6,7"),
            ("RHEOPLAY_SESSION_INTERACT", "1"),
            ("RHEOPLAY_AUTOWALK", "1"),
            ("RHEOPLAY_AUTOWALK_PATH", "1"),
            ("RHEOPLAY_AUTOWALK_STRAIGHT", "1"),
            ("RHEOPLAY_AUTOWALK_ZIGZAG", "1"),
            ("RHEOPLAY_AUTOWALK_LANE", "3.5"),
            ("DZOG_GEN_PYTHON", "/opt/python"),
            ("HOME", "/home/tester"),
            ("DZOG_CHAIN", "42"),
            ("DZOG_NO_MESH", "1"),
            ("DZOG_PERIODIC", "1"),
            ("DZOG_UNFOLD_BREADTH", "9"),
            ("DZOG_UNFOLD_OBSERVED_ONLY", "1"),
            ("RHEO_UNFOLD_DIAGNOSTICS", "/tmp/diag.json"),
            ("DZOG_UNFOLD_FORMS", "1"),
            ("DZOG_REPLACE_MESH", "1"),
            ("DZOG_LEAF_COPY", "1"),
            ("DZOG_NO_OBSERVER_MASK", "1"),
            ("DZOG_NO_ACTOR_MASK", "1"),
            ("RHEO_FACETS_MAX_BOGUS", "x"),
            ("RHEO_WITNESS_SLACK_BOGUS", "x"),
        ]);
        assert_eq!(env.facets.no_facets, Some(true));
        assert_eq!(env.facets.debug, Some(true));
        assert_eq!(env.facets.max, Some(12));
        assert_eq!(env.warp.coverage, Some(true));
        assert_eq!(env.warp.fusion, Some(true));
        assert_eq!(env.warp.views, Some(5));
        assert_eq!(env.warp.build_surfels, Some(true));
        assert_eq!(env.field.witness_slack, Some(2.5));
        assert_eq!(env.field.provenance_view, Some(true));
        assert_eq!(env.field.excitation_view, Some(true));
        assert_eq!(
            env.field.exclude_view,
            Some(vec!["v1".to_string(), "v2".to_string()])
        );
        assert_eq!(env.field.field_views, Some(4));
        assert_eq!(env.field.field_gauge, Some(1.7));
        assert_eq!(env.field.field_noinverse, Some(true));
        assert_eq!(env.field.inverse_views, Some(2));
        assert_eq!(env.field.field_nodepth, Some(true));
        assert_eq!(env.field.field_nomiss, Some(true));
        assert_eq!(env.field.scan_seed, Some(true));
        assert_eq!(env.field.edge_guard, Some(true));
        assert_eq!(env.field.corroborate, Some(true));
        assert_eq!(env.field.fade, Some(true));
        assert_eq!(env.field.no_warp_fallback, Some(true));
        assert_eq!(env.field.pixel_debug, Some(true));
        assert_eq!(env.field.field_at_observed, Some(true));
        assert_eq!(env.field.no_reproject, Some(true));
        assert_eq!(env.field.no_roll_rot, Some(true));
        assert_eq!(env.field.no_dense_appearance, Some(true));
        assert_eq!(env.field.observed_gauge, Some(1.25));
        assert_eq!(env.field.observed_start, Some(true));
        assert_eq!(env.field.stabilize_evidence, Some(true));
        assert_eq!(env.field.synth_gauge, Some(0.9));
        assert_eq!(env.field.synth_views, Some(6));
        assert_eq!(env.field.synth_stride, Some(3));
        assert_eq!(env.field.cpu_warp, Some(true));
        assert_eq!(env.field.warp_splat, Some(true));
        assert_eq!(env.field.gpu_stride, Some(2));
        assert_eq!(env.field.gpu_views, Some(2));
        assert_eq!(env.field.gpu_debug, Some(3.5));
        assert_eq!(env.actor.iou, Some(true));
        assert_eq!(env.actor.debug, Some(true));
        assert_eq!(env.actor.solve, Some(true));
        assert_eq!(env.actor.nocap, Some(true));
        assert_eq!(env.actor.head_debug, Some(true));
        assert_eq!(env.actor.camera_y, Some(1.8));
        assert_eq!(env.diagnostic.warp_debug, Some(true));
        assert_eq!(env.diagnostic.startup_timing, Some(true));
        assert_eq!(env.diagnostic.timing, Some(true));
        assert_eq!(env.diagnostic.session_debug, Some(true));
        assert_eq!(env.diagnostic.page_stats, Some(true));
        assert_eq!(env.diagnostic.matter_trace, Some(true));
        assert_eq!(env.diagnostic.shadow_mask, Some(true));
        assert_eq!(env.diagnostic.prov_mask, Some(true));
        assert_eq!(env.diagnostic.keep_frames, Some(true));
        assert_eq!(env.diagnostic.mover_trace, Some(PathBuf::from("/tmp/mover.jsonl")));
        assert_eq!(env.diagnostic.dump_surfels, Some(PathBuf::from("/tmp/surfels.bin")));
        assert_eq!(env.diagnostic.warmup, Some(7));
        assert_eq!(env.diagnostic.sun_dir, Some([0.0, 1.0, 0.0]));
        assert_eq!(env.diagnostic.sun_az, Some(180.0));
        assert_eq!(env.diagnostic.sun_alt, Some(30.0));
        assert_eq!(env.diagnostic.arch_light_gain, Some(true));
        assert_eq!(env.diagnostic.no_cloth_support, Some(true));
        assert_eq!(env.window.scene_window, Some(true));
        assert_eq!(env.window.close_ms, Some(1500));
        assert_eq!(env.window.script.as_deref(), Some("picker"));
        assert_eq!(env.window.window_debug, Some(true));
        assert_eq!(env.window.glass_debug, Some(true));
        assert_eq!(env.window.depth_readback, Some(true));
        assert_eq!(env.control.path, Some(PathBuf::from("/tmp/control.json")));
        assert_eq!(env.control.wasd_script.as_deref(), Some("w:2,a:1"));
        assert_eq!(env.control.spawn_light.as_deref(), Some("1,2,3,4,5,6,7"));
        assert_eq!(env.control.session_interact, Some(true));
        assert_eq!(env.autowalk.enabled, Some(true));
        assert_eq!(env.autowalk.path, Some(true));
        assert_eq!(env.autowalk.straight, Some(true));
        assert_eq!(env.autowalk.zigzag, Some(true));
        assert_eq!(env.autowalk.lane, Some(3.5));
        // Generator switches live in their own typed parser so machine-local
        // paths like HOME never enter the player's run-config digest.
        assert_eq!(env.generator.python, None);
        let generator = generator_patch_from(&[
            ("DZOG_GEN_PYTHON", "/opt/python"),
            ("HOME", "/home/tester"),
            ("DZOG_CHAIN", "42"),
            ("DZOG_NO_MESH", "1"),
            ("DZOG_PERIODIC", "1"),
            ("DZOG_UNFOLD_BREADTH", "9"),
            ("DZOG_UNFOLD_OBSERVED_ONLY", "1"),
            ("RHEO_UNFOLD_DIAGNOSTICS", "/tmp/diag.json"),
            ("DZOG_UNFOLD_FORMS", "1"),
            ("DZOG_REPLACE_MESH", "1"),
            ("DZOG_LEAF_COPY", "1"),
            ("DZOG_NO_OBSERVER_MASK", "1"),
            ("DZOG_NO_ACTOR_MASK", "1"),
        ]);
        assert_eq!(generator.python.as_deref(), Some("/opt/python"));
        assert_eq!(generator.home.as_deref(), Some("/home/tester"));
        assert_eq!(generator.chain.as_deref(), Some("42"));
        assert_eq!(generator.no_mesh, Some(true));
        assert_eq!(generator.periodic, Some(true));
        assert_eq!(generator.unfold_breadth, Some(9));
        assert_eq!(generator.observed_only, Some(true));
        assert_eq!(
            generator.unfold_diagnostics,
            Some(PathBuf::from("/tmp/diag.json"))
        );
        assert_eq!(generator.unfold_forms, Some(true));
        assert_eq!(generator.replace_mesh, Some(true));
        assert_eq!(generator.leaf_copy, Some(true));
        assert_eq!(generator.no_observer_mask, Some(true));
        assert_eq!(generator.no_actor_mask, Some(true));
        assert_eq!(generator.depth_python(), "/opt/python");
        assert_eq!(generator.python(), "/opt/python");
        assert_eq!(generator.chain(), "42");

        // Generator python/chain fallbacks preserve each historical path.
        let home_only = generator_patch_from(&[("HOME", "/home/tester")]);
        assert_eq!(
            home_only.depth_python(),
            "/home/tester/.venvs/depthpro/bin/python"
        );
        assert_eq!(home_only.python(), "python3");
        assert_eq!(home_only.chain(), "20");
        let empty = generator_patch_from(&[]);
        assert_eq!(empty.depth_python(), "python3");
        assert_eq!(empty.python(), "python3");
    }

    #[test]
    fn migrated_switch_sections_resolve_with_precedence_and_manifest_provenance() {
        let mut bundle = RunConfig::default();
        bundle.facets.max = Some(3);
        bundle.render.exposure = Some(0.4);
        let mut params = RunConfig::default();
        params.field.witness_slack = Some(1.5);
        params.walk.speed = Some(2.0);
        let mut cli = RunConfig::default();
        cli.actor.camera_y = Some(1.7);
        cli.diagnostic.warp_debug = Some(false);
        let mut run = RunConfig::default();
        run.window.close_ms = Some(250);
        run.autowalk.lane = Some(4.0);
        let env = env_patch_from(&[
            ("RHEO_WITNESS_SLACK", "9.0"),
            ("RHEO_WARP_DEBUG", "1"),
            ("RHEO_FIELD_GAUGE", "1.69"),
            ("RHEO_NO_FACETS", "1"),
            ("RHEO_AUTOWALK_LANE", "2.0"),
            ("RHEOPLAY_CLOSE_MS", "999"),
            ("RHEO_OVERLAY", "1"),
            ("RHEO_WALK_FLOOR", "0.1,-0.2"),
        ]);
        let resolved = resolve_layers(ConfigLayers {
            bundle: Some(bundle),
            params: Some(params),
            cli: Some(cli),
            env: Some(env),
            run: Some(run),
        })
        .expect("resolve");
        assert_eq!(resolved.config.facets.max, Some(3));
        assert_eq!(resolved.config.field.witness_slack, Some(9.0));
        assert_eq!(resolved.config.field.field_gauge, Some(1.69));
        assert_eq!(resolved.config.facets.no_facets, Some(true));
        assert_eq!(resolved.config.actor.camera_y, Some(1.7));
        assert_eq!(resolved.config.diagnostic.warp_debug, Some(true));
        assert_eq!(resolved.config.autowalk.lane, Some(4.0));
        assert_eq!(resolved.config.window.close_ms, Some(250));
        assert_eq!(resolved.config.render.exposure, Some(0.4));
        assert_eq!(resolved.config.walk.speed, Some(2.0));
        assert_eq!(resolved.config.legacy.overlay, Some(true));
        assert_eq!(resolved.config.walk.floor, Some([0.1, -0.2]));
        assert_eq!(resolved.provenance["facets.max"], ValueSource::Bundle);
        assert_eq!(resolved.provenance["render.exposure"], ValueSource::Bundle);
        assert_eq!(resolved.provenance["field.witness_slack"], ValueSource::Env);
        assert_eq!(resolved.provenance["field.field_gauge"], ValueSource::Env);
        assert_eq!(resolved.provenance["facets.no_facets"], ValueSource::Env);
        assert_eq!(resolved.provenance["actor.camera_y"], ValueSource::Cli);
        assert_eq!(resolved.provenance["diagnostic.warp_debug"], ValueSource::Env);
        assert_eq!(resolved.provenance["autowalk.lane"], ValueSource::Run);
        assert_eq!(resolved.provenance["window.close_ms"], ValueSource::Run);
        assert_eq!(resolved.provenance["walk.speed"], ValueSource::Params);
        assert_eq!(resolved.provenance["legacy.overlay"], ValueSource::Env);
        assert_eq!(resolved.provenance["walk.floor"], ValueSource::Env);
        let manifest = resolved.manifest_json();
        let gauge = manifest["values"]["field"]["field_gauge"]
            .as_f64()
            .expect("field_gauge value");
        assert!((gauge - 1.69).abs() < 1.0e-6, "{gauge}");
        assert_eq!(manifest["values"]["facets"]["no_facets"], true);
        assert_eq!(manifest["values"]["legacy"]["overlay"], true);
        assert_eq!(manifest["provenance"]["field.field_gauge"], "env");
        assert_eq!(manifest["provenance"]["legacy.overlay"], "env");
    }

    #[test]
    fn runtime_sources_have_no_direct_env_reads() {
        for (name, source) in [
            ("play.rs", include_str!("play.rs")),
            ("play_window.rs", include_str!("play_window.rs")),
            ("presentation.rs", include_str!("presentation.rs")),
            ("overlay.rs", include_str!("overlay.rs")),
            ("body.rs", include_str!("body.rs")),
            ("lib.rs", include_str!("lib.rs")),
            ("bin/dzog-play.rs", include_str!("bin/dzog-play.rs")),
            ("bin/dzog_gen.rs", include_str!("bin/dzog_gen.rs")),
        ] {
            for needle in ["std::env::var", "env::var(", "env!(", "std::env::set_var"] {
                assert!(
                    !source.contains(needle),
                    "{name} contains direct environment access `{needle}`"
                );
            }
        }
        let scene_runtime = include_str!("scene_runtime.rs");
        let test_module = scene_runtime
            .find("#[cfg(test)]\npub(crate) mod tests")
            .expect("scene_runtime test module");
        let runtime_source = &scene_runtime[..test_module];
        for needle in ["std::env::var", "env::var(", "env!(", "std::env::set_var"] {
            assert!(
                !runtime_source.contains(needle),
                "scene_runtime.rs runtime code contains direct environment access `{needle}`"
            );
        }
        // The one remaining env mutation is the serialized compatibility test
        // that proves resolved config ignores direct environment switches.
        assert!(scene_runtime[test_module..].contains("std::env::set_var"));
        // Production env access lives in the one `rheo-env` gateway only.
        let config_source = include_str!("config.rs");
        let test_start = config_source
            .find("#[cfg(test)]")
            .expect("config test helpers");
        assert!(!config_source[..test_start].contains("std::env::"));
        assert!(config_source.contains("rheo_env::var_os"));
        let env_source = include_str!("../../rheo-env/src/lib.rs");
        assert!(env_source.contains("std::env::var_os"));
    }

    #[test]
    fn bundle_with_config_packs_a_typed_config_section() {
        let bytes = seed_bundle(serde_json::json!({"fidelity": "inspired"}), None);
        assert!(load_bundle_config_bytes(&bytes).unwrap().is_none());
        let mut config = default_bundle_config();
        config.render.exposure = Some(0.55);
        config.walk.cell = Some(0.75);
        let packed = bundle_with_config(&bytes, &config).unwrap();
        let loaded = load_bundle_config_bytes(&packed).unwrap().unwrap();
        assert_eq!(loaded, config);
        let manifest = rheo_bundle::read_manifest(&packed).unwrap();
        assert!(manifest["sections"]
            .as_array()
            .unwrap()
            .iter()
            .any(|section| section["name"] == "config"));
        // Repacking replaces the existing section rather than duplicating it.
        config.render.exposure = Some(0.75);
        let repacked = bundle_with_config(&packed, &config).unwrap();
        let count = rheo_bundle::read_manifest(&repacked).unwrap()["sections"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|section| section["name"] == "config")
            .count();
        assert_eq!(count, 1);
        let path = std::env::temp_dir().join(format!(
            "dzog-play-packed-config-{}.rheob",
            std::process::id()
        ));
        std::fs::write(&path, &repacked).unwrap();
        assert_eq!(
            load_bundle_config(&path).unwrap().unwrap().render.exposure,
            Some(0.75)
        );
        let _ = std::fs::remove_file(path);
    }
    #[test]
    fn toroidal_and_unfold_env_overrides_parse_strictly() {
        let env = serde_json::to_value(env_patch_from(&[("RHEO_TOROIDAL_PERIOD", "48")]))
            .expect("env serializes");
        assert_eq!(env["stream"]["toroidal_period_m"], 48.0);
        let bad_stream = env_patch_from(&[("RHEO_TOROIDAL_PERIOD", "0.5")]);
        assert!(bad_stream.stream.validate().is_err());
        let generator = serde_json::to_value(generator_patch_from(&[
            ("RHEO_UNFOLD_CELL", "0.25"),
            ("RHEO_UNFOLD_DIMS", "192,96,192"),
            ("RHEO_TOROIDAL_PERIOD", "48"),
        ]))
        .expect("generator serializes");
        assert_eq!(generator["unfold_cell"], 0.25);
        assert_eq!(generator["unfold_dims"], serde_json::json!([192, 96, 192]));
        assert_eq!(generator["toroidal_period_m"], 48.0);
        assert!(generator_patch_from(&[
            ("RHEO_UNFOLD_CELL", "0.25"),
            ("RHEO_UNFOLD_DIMS", "192,96,192"),
            ("RHEO_TOROIDAL_PERIOD", "48"),
        ])
        .validate()
        .is_ok());
        let bad = generator_patch_from(&[
            ("RHEO_UNFOLD_CELL", "-0.25"),
            ("RHEO_UNFOLD_DIMS", "192,0,192"),
            ("RHEO_TOROIDAL_PERIOD", "1.0"),
        ]);
        assert!(bad.validate().is_err());
    }

    #[test]
    fn appearance_runtime_config_validates_and_overrides() {
        let defaults = rheo_dzog::tuning::AppearanceConfig::default();
        defaults.validate().unwrap();
        let params: RunConfig = serde_json::from_str(
            r#"{"appearance":{"order_filter_tolerance":90.0,"order_normalize_gain":[0.5,2.0],"order_contrast_min":0.02,"order_nonbase_min":0.05}}"#,
        )
        .expect("appearance params");
        params.validate().unwrap();
        assert_eq!(params.appearance.order_filter_tolerance, 90.0);
        assert_eq!(params.appearance.order_normalize_gain, [0.5, 2.0]);
        let bad: RunConfig = serde_json::from_str(
            r#"{"appearance":{"order_filter_tolerance":0.0}}"#,
        )
        .expect("bad params parse");
        assert!(bad.validate().is_err());
        let unknown: Result<RunConfig, _> =
            serde_json::from_str(r#"{"appearance":{"unknown":1}}"#);
        assert!(unknown.is_err());
    }

    #[test]
    fn params_appearance_overrides_env_default_layer() {
        let mut params = RunConfig::default();
        params.appearance.measured_order_direct_albedo = false;
        params.appearance.closure_dressing = false;
        params.appearance.feature_wall_depth = 0.012;
        params.appearance.measured_spatial_blend = 0.8;
        params.appearance.roughness_min = 0.78;
        params.appearance.style.cell_scale = [1.8, 1.8];
        params.appearance.style.seam_darkening = 0.92;
        params.appearance.style.texel_mix = 0.45;
        params.appearance.style.organic_scale = 0.75;
        let resolved = resolve_layers(ConfigLayers {
            params: Some(params.clone()),
            env: Some(RunConfig::default()),
            ..ConfigLayers::default()
        })
        .expect("resolve");
        assert_eq!(resolved.config.appearance, params.appearance);
        assert_eq!(
            resolved.provenance.get("appearance.style.seam_darkening"),
            Some(&ValueSource::Params)
        );
        let mut bad = params.clone();
        bad.appearance.style.cell_scale = [0.0, 1.0];
        assert!(bad.validate().is_err());
        let mut bad_organic = params.clone();
        bad_organic.appearance.style.organic_scale = 5.0;
        assert!(bad_organic.validate().is_err());
        let mut bad_band = params;
        bad_band.appearance.wall_band = [0.8, 0.2];
        assert!(bad_band.validate().is_err());
    }

}
