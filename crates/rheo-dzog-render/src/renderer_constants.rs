//! Single source for renderer/WGSL shared constants and the camera layout.
//!
//! `room.rs` and `room.wgsl` must not mirror the same numeric controls. The
//! constants below are Rust truth; [`renderer_constants_wgsl`] and
//! [`camera_layout_wgsl`] emit the WGSL declarations deterministically, and
//! [`expand_room_shader`] injects the generated prelude into the raw shader
//! template at its placeholder. An external `RHEO_SHADER_DIR` override is
//! expanded the same way when it carries the placeholder; a raw override
//! without placeholder/prelude gets the generated prelude prepended, while a
//! self-contained override (already declaring `Camera`/the shared constants)
//! is used verbatim for development.

use crate::field_scene::{SECTION_PRIMITIVE_MASK, SECTION_PRIMITIVE_SPHERE};
use crate::presentation_transport::{
    COMPOSITION_ADDITIVE, COMPOSITION_BLEND, COMPOSITION_CUTOUT, COMPOSITION_OPAQUE,
    MAX_PRESENTED_BILLBOARDS, MAX_SCREEN_LAYERS, PROCESS_METADATA_NONE, PROCESS_METADATA_SLOTS,
    PROCESS_PRIMITIVE_CAPSULE, PROCESS_PRIMITIVE_PANEL, PROCESS_PRIMITIVE_SPHERE,
};
use crate::room::{
    APERTURE_SUB, ARCH_PROVENANCE_BASE, CHART_EDGE_MARGIN, FIELD_ATLAS_COLUMNS, FIELD_ATLAS_DIMS,
    FIELD_ATLAS_LOD_MAX, FIELD_ATLAS_MIPS, FIELD_ATLAS_ROWS, FIELD_ATLAS_SLOTS,
    FIELD_ATLAS_TILES, FIELD_CHART_DIMS, FIELD_INDEX_DIMS, FIELD_SLOTS_X, FIELD_TILE_SIZE,
    MAX_CAPSULES, MAX_FIELD_CHARTS, MAX_MATERIAL_INDICES, MAX_PAGE_RECORDS, MAX_PANELS,
    MAX_PORTALS, MAX_SPHERES, SYNTH_MATERIALS, SYNTH_SURFACE_FORM_SLOTS,
    SURFACE_APPEARANCE_SAMPLE_BEFORE_FORM, SURFACE_ATLAS_NONE, SURFACE_FACE_RADIANCE,
    SURFACE_FACE_REFLECTANCE, SURFACE_FORM_ARCH_BASE, SURFACE_FORM_SLOTS, WITNESS_COLOR_H,
    WITNESS_COLOR_W,
};
use crate::surface_query::{
    SurfaceCarrier, SURFACE_CARRIER_KIND_COUNT, SURFACE_CARRIER_ORIGIN_EVIDENCE_MAX,
    SURFACE_CARRIER_ORIGIN_HYBRID, SURFACE_CARRIER_ORIGIN_HYPOTHESIZED,
    SURFACE_CARRIER_ORIGIN_IMPORTED, SURFACE_CARRIER_ORIGIN_INFERRED,
    SURFACE_CARRIER_ORIGIN_MIRRORED, SURFACE_CARRIER_ORIGIN_NEW_INSTANCE,
    SURFACE_CARRIER_ORIGIN_NONE, SURFACE_CARRIER_ORIGIN_OBSERVED,
    SURFACE_CARRIER_ORIGIN_RELIT, SURFACE_CARRIER_ORIGIN_UNKNOWN,
    SURFACE_CARRIER_ORIGIN_UNSUPPORTED, SURFACE_CARRIER_PRODUCER_INFERRED_CLOSURE,
    SURFACE_CARRIER_PRODUCER_OBSERVED_EVIDENCE, SURFACE_CARRIER_PRODUCER_OBSERVER_HELD,
    SURFACE_CARRIER_PRODUCER_OBSERVER_VIEWPORT, SURFACE_CARRIER_PRODUCER_SEED_CONTACT,
    SURFACE_CARRIER_PRODUCER_TEMPLATE_GRAMMAR,
};

/// Placeholder replaced by the generated prelude in the raw `room.wgsl`.
pub const PRELUDE_PLACEHOLDER: &str = "// @rheo-renderer-prelude";

/// Renderer tuning constants shared with WGSL (single source: Rust).
pub const GI_DISPLAY_GAIN: f32 = 0.16;
pub const CREASE_GAIN: f32 = 0.5;
pub const DUST_GAIN: f32 = 0.35;
pub const RELIEF_GAIN: f32 = 0.5;
/// World-space period of one de-lit material field swatch (metres). One
/// observed field tile covers one physical patch, sampled on the plane frame.
pub const FIELD_PAGE_PERIOD: f32 = 0.60;
pub const CAVITY_GAIN: f32 = 0.12;
pub const RELIEF_TINT_GAIN: f32 = 0.28;
pub const AO_BLEND: f32 = 0.75;
pub const DUST_TINT: [f32; 3] = [0.62, 0.56, 0.44];
pub const DIRECT_GAIN: f32 = 1.0;
pub const DIELECTRIC_F0: f32 = 0.04;
pub const CAUSTIC_EDGE: f32 = 0.35;
pub const TRANSMISSIVE_OPAQUE: f32 = 0.999;
pub const MIN_LIGHT_RADIUS: f32 = 0.05;
pub const GLASS_EPSILON: f32 = 0.01;
pub const GLASS_LOBE_CUTOFF: f32 = 0.08;
pub const GLASS_GRAZING_CUTOFF: f32 = 1.0;
pub const MIN_MARCH_STEP: f32 = 0.01;
pub const MAX_GLASS_BOUNCES: u32 = 3;
pub const SPHERE_MARCH_STEPS: u32 = 24;
pub const SPHERE_EXIT_STEPS: u32 = 64;
pub const SPHERE_EXIT_STEP: f32 = 0.04;
pub const BISECTION_STEPS: u32 = 6;
pub const OPTICAL_STEPS: u32 = 24;
pub const SCATTER_STEPS: u32 = 24;
pub const SCATTER_SECONDARY_STEPS: u32 = 10;
pub const SCATTER_PHASE: f32 = 1.0 / (4.0 * std::f32::consts::PI);
pub const SUN_SCATTER_GAIN: f32 = 6.0;
pub const CONTACT_AO: u32 = 1;
pub const CONTACT_AO_STRENGTH: f32 = 0.5;
pub const CONTACT_BEVEL: u32 = 1;
pub const ARCH_CONTACT_AO_ENABLED: u32 = 1;
pub const ARCH_CONTACT_AO_STRENGTH: f32 = 0.86;
pub const ARCH_CONTACT_AO_RADIUS: f32 = 0.58;
pub const ARCH_CONTACT_AO_BIAS: f32 = 0.018;
pub const ARCH_CONTACT_AO_RAYS: u32 = 8;
pub const HEMISPHERE_STEPS: u32 = 8;
pub const SECTION_TIE_BIAS: f32 = 0.0;

/// Macro so the enum order, WGSL struct order and byte offsets have one truth.
/// Every field is a 16-byte `vec4`; Rust packing uses `CameraField::offset`.
macro_rules! camera_fields {
    ($(($variant:ident, $name:ident, $ty:literal)),+ $(,)?) => {
        /// One `Camera` uniform field, in byte-offset order.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        #[repr(usize)]
        pub enum CameraField {
            $($variant,)+
        }

        impl CameraField {
            /// Field declaration order, which is also the uniform offset order.
            pub const ALL: &'static [CameraField] = &[$(CameraField::$variant,)+];

            pub const fn index(self) -> usize {
                self as usize
            }

            pub const fn offset(self) -> usize {
                self as usize * 16
            }

            pub const fn wgsl_name(self) -> &'static str {
                match self {
                    $(Self::$variant => stringify!($name),)+
                }
            }

            pub const fn wgsl_type(self) -> &'static str {
                match self {
                    $(Self::$variant => $ty,)+
                }
            }

            pub fn from_index(index: usize) -> Option<Self> {
                Self::ALL.get(index).copied()
            }
        }
    };
}

camera_fields!(
    (PositionTime, position_time, "vec4<f32>"),
    (ForwardTan, forward_tan, "vec4<f32>"),
    (RightAspect, right_aspect, "vec4<f32>"),
    (UpPad, up_pad, "vec4<f32>"),
    (RoomMin, room_min, "vec4<f32>"),
    (RoomMax, room_max, "vec4<f32>"),
    (Resolution, resolution, "vec4<f32>"),
    (Misc, misc, "vec4<f32>"),
    (OpticsMin, optics_min, "vec4<f32>"),
    (OpticsMax, optics_max, "vec4<f32>"),
    (OpticsDims, optics_dims, "vec4<f32>"),
    (Options, options, "vec4<f32>"),
    (ScatterMin, scatter_min, "vec4<f32>"),
    (ScatterMax, scatter_max, "vec4<f32>"),
    (ScatterParams, scatter_params, "vec4<f32>"),
    (ScatterDims, scatter_dims, "vec4<f32>"),
    (ScatterAlbedo, scatter_albedo, "vec4<f32>"),
    (LocalMin, local_min, "vec4<f32>"),
    (LocalMax, local_max, "vec4<f32>"),
    (LocalDims, local_dims, "vec4<f32>"),
    (GiDims, gi_dims, "vec4<f32>"),
    (SideMin, side_min, "vec4<f32>"),
    (SideMax, side_max, "vec4<f32>"),
    (PortalMin, portal_min, "vec4<f32>"),
    (PortalMax, portal_max, "vec4<f32>"),
    (FieldParams, field_params, "vec4<f32>"),
    (GiFlags, gi_flags, "vec4<f32>"),
    (SkySun, sky_sun, "vec4<f32>"),
    (SkySunColor, sky_sun_color, "vec4<f32>"),
    (SkyHorizon, sky_horizon, "vec4<f32>"),
    (SkyZenith, sky_zenith, "vec4<f32>"),
    (SkyGround, sky_ground, "vec4<f32>"),
    (TerrainMin, terrain_min, "vec4<f32>"),
    (TerrainMax, terrain_max, "vec4<f32>"),
    (TerrainParams, terrain_params, "vec4<f32>"),
    (TerrainAlbedo, terrain_albedo, "vec4<f32>"),
    (TerrainNearMin, terrain_near_min, "vec4<f32>"),
    (TerrainNearMax, terrain_near_max, "vec4<f32>"),
    (TerrainNearParams, terrain_near_params, "vec4<f32>"),
    (TerrainNearAlbedo, terrain_near_albedo, "vec4<f32>"),
    (GiCoarse, gi_coarse, "vec4<f32>"),
    (CoarseParams, coarse_params, "vec4<f32>"),
    (LevelParams, level_params, "vec4<f32>"),
    (FieldPage, field_page, "vec4<f32>"),
    (MediumMin, medium_min, "vec4<f32>"),
    (MediumMax, medium_max, "vec4<f32>"),
    (LightSplit, light_split, "vec4<f32>"),
    (MomentParams, moment_params, "vec4<f32>"),
    (SkyParams, sky_params, "vec4<f32>"),
    (Ambient, ambient, "vec4<f32>"),
    (FieldTex, field_tex, "vec4<f32>"),
    (Motor0, motor0, "vec4<f32>"),
    (Motor1, motor1, "vec4<f32>"),
    (Motor2, motor2, "vec4<f32>"),
    (Motor3, motor3, "vec4<f32>"),
    (MotorParams, motor_params, "vec4<f32>"),
    (Pulse, pulse, "vec4<f32>"),
    (PulseParams, pulse_params, "vec4<f32>"),
    (PulseColor, pulse_color, "vec4<f32>"),
    (ArchBvh, arch_bvh, "vec4<u32>"),
);

/// Byte size of the `Camera` uniform written by `room.rs::render`.
pub const CAMERA_BYTES: usize = CameraField::ALL.len() * 16;
/// Number of `vec4` records in the camera uniform.
pub const CAMERA_FIELD_COUNT: usize = CameraField::ALL.len();

fn f32_literal(value: f32) -> String {
    debug_assert!(value.is_finite());
    let text = format!("{value:?}");
    if text.contains('.') || text.contains('e') || text.contains('E') {
        text
    } else {
        format!("{text}.0")
    }
}

fn u32_const(out: &mut String, name: &str, value: usize) {
    out.push_str(&format!("const {name}: u32 = {value}u;\n"));
}

fn u32_const_value(out: &mut String, name: &str, value: u32) {
    out.push_str(&format!("const {name}: u32 = {value}u;\n"));
}

fn hex_const(out: &mut String, name: &str, value: u32) {
    out.push_str(&format!("const {name}: u32 = 0x{value:X}u;\n"));
}

fn f32_const(out: &mut String, name: &str, value: f32) {
    out.push_str(&format!("const {name}: f32 = {};\n", f32_literal(value)));
}

fn vec3_f32_const(out: &mut String, name: &str, value: [f32; 3]) {
    out.push_str(&format!(
        "const {name}: vec3<f32> = vec3<f32>({}, {}, {});\n",
        f32_literal(value[0]),
        f32_literal(value[1]),
        f32_literal(value[2])
    ));
}

fn vec3_from_dims(value: [usize; 3]) -> [f32; 3] {
    [value[0] as f32, value[1] as f32, value[2] as f32]
}

/// Deterministic WGSL declarations for every renderer constant shared with
/// Rust. Emitted from the Rust values; never edit a copy in `room.wgsl`.
pub fn renderer_constants_wgsl() -> String {
    let mut out = String::new();
    out.push_str("// Generated by room.rs/renderer_constants.rs. Do not edit.\n");

    // Surface-form table and appearance layout.
    u32_const(&mut out, "SURFACE_FORM_SLOTS", SURFACE_FORM_SLOTS);
    u32_const(&mut out, "SURFACE_FORM_ARCH_BASE", SURFACE_FORM_ARCH_BASE);
    u32_const(&mut out, "SYNTH_SURFACE_FORM_SLOTS", SYNTH_SURFACE_FORM_SLOTS);
    u32_const_value(&mut out, "SURFACE_FACE_REFLECTANCE", SURFACE_FACE_REFLECTANCE);
    u32_const_value(&mut out, "SURFACE_FACE_RADIANCE", SURFACE_FACE_RADIANCE);
    out.push_str(&format!(
        "const SURFACE_ATLAS_NONE: u32 = 0x{SURFACE_ATLAS_NONE:X}u;\n"
    ));
    u32_const_value(
        &mut out,
        "SURFACE_APPEARANCE_SAMPLE_BEFORE_FORM",
        SURFACE_APPEARANCE_SAMPLE_BEFORE_FORM,
    );

    // GPU carrier registry table (binding 66): one fixed row per carrier kind,
    // indexed by SurfaceCarrier::rank. Generated from the Rust enum/constants.
    u32_const(&mut out, "SURFACE_CARRIER_SLOTS", SURFACE_CARRIER_KIND_COUNT);
    out.push_str("const CARRIER_NONE: u32 = 0xFFFFFFFFu;\n");
    for carrier in SurfaceCarrier::ALL {
        out.push_str(&format!(
            "const CARRIER_KIND_{}: u32 = {}u;\n",
            match carrier {
                SurfaceCarrier::ObservedWitnessDepth => "OBSERVED_WITNESS_DEPTH",
                SurfaceCarrier::ObservedMeshLeaf => "OBSERVED_MESH_LEAF",
                SurfaceCarrier::ExactArchitectureObject => "EXACT_ARCHITECTURE_OBJECT",
                SurfaceCarrier::HolonFieldDda => "HOLON_FIELD_DDA",
                SurfaceCarrier::ImplicitShell => "IMPLICIT_SHELL",
            },
            carrier.rank()
        ));
    }
    u32_const_value(&mut out, "CARRIER_ORIGIN_OBSERVED", SURFACE_CARRIER_ORIGIN_OBSERVED);
    u32_const_value(&mut out, "CARRIER_ORIGIN_MIRRORED", SURFACE_CARRIER_ORIGIN_MIRRORED);
    u32_const_value(&mut out, "CARRIER_ORIGIN_INFERRED", SURFACE_CARRIER_ORIGIN_INFERRED);
    u32_const_value(
        &mut out,
        "CARRIER_ORIGIN_HYPOTHESIZED",
        SURFACE_CARRIER_ORIGIN_HYPOTHESIZED,
    );
    u32_const_value(&mut out, "CARRIER_ORIGIN_RELIT", SURFACE_CARRIER_ORIGIN_RELIT);
    u32_const_value(&mut out, "CARRIER_ORIGIN_HYBRID", SURFACE_CARRIER_ORIGIN_HYBRID);
    u32_const_value(&mut out, "CARRIER_ORIGIN_IMPORTED", SURFACE_CARRIER_ORIGIN_IMPORTED);
    u32_const_value(
        &mut out,
        "CARRIER_ORIGIN_NEW_INSTANCE",
        SURFACE_CARRIER_ORIGIN_NEW_INSTANCE,
    );
    u32_const_value(
        &mut out,
        "CARRIER_ORIGIN_UNSUPPORTED",
        SURFACE_CARRIER_ORIGIN_UNSUPPORTED,
    );
    u32_const_value(&mut out, "CARRIER_ORIGIN_UNKNOWN", SURFACE_CARRIER_ORIGIN_UNKNOWN);
    u32_const_value(
        &mut out,
        "CARRIER_ORIGIN_EVIDENCE_MAX",
        SURFACE_CARRIER_ORIGIN_EVIDENCE_MAX,
    );
    out.push_str(&format!(
        "const CARRIER_ORIGIN_NONE: u32 = 0x{SURFACE_CARRIER_ORIGIN_NONE:X}u;\n"
    ));
    u32_const_value(
        &mut out,
        "CARRIER_PRODUCER_OBSERVED_EVIDENCE",
        SURFACE_CARRIER_PRODUCER_OBSERVED_EVIDENCE,
    );
    u32_const_value(
        &mut out,
        "CARRIER_PRODUCER_SEED_CONTACT",
        SURFACE_CARRIER_PRODUCER_SEED_CONTACT,
    );
    u32_const_value(
        &mut out,
        "CARRIER_PRODUCER_INFERRED_CLOSURE",
        SURFACE_CARRIER_PRODUCER_INFERRED_CLOSURE,
    );
    u32_const_value(
        &mut out,
        "CARRIER_PRODUCER_TEMPLATE_GRAMMAR",
        SURFACE_CARRIER_PRODUCER_TEMPLATE_GRAMMAR,
    );
    u32_const_value(
        &mut out,
        "CARRIER_PRODUCER_OBSERVER_VIEWPORT",
        SURFACE_CARRIER_PRODUCER_OBSERVER_VIEWPORT,
    );
    u32_const_value(
        &mut out,
        "CARRIER_PRODUCER_OBSERVER_HELD",
        SURFACE_CARRIER_PRODUCER_OBSERVER_HELD,
    );
    f32_const(&mut out, "ARCH_PROVENANCE_BASE", ARCH_PROVENANCE_BASE);

    // Field atlas / material atlas geometry and bounded upload sizes.
    u32_const(&mut out, "FIELD_ATLAS_TILES", FIELD_ATLAS_TILES);
    u32_const(&mut out, "FIELD_ATLAS_COLUMNS", FIELD_ATLAS_COLUMNS);
    u32_const(&mut out, "FIELD_ATLAS_ROWS", FIELD_ATLAS_ROWS);
    u32_const(&mut out, "FIELD_ATLAS_SLOTS", FIELD_ATLAS_SLOTS);
    u32_const(&mut out, "FIELD_ATLAS_MIPS", FIELD_ATLAS_MIPS);
    f32_const(&mut out, "FIELD_ATLAS_LOD_MAX", FIELD_ATLAS_LOD_MAX);
    f32_const(&mut out, "FIELD_PAGE_PERIOD", FIELD_PAGE_PERIOD);
    out.push_str(&format!(
        "const FIELD_TILE_SIZE: f32 = {};\n",
        f32_literal(FIELD_TILE_SIZE as f32)
    ));
    // Observed material atlas is 16x16 tiles of 128px; matches the legacy
    // material_tile_candidates owner range.
    out.push_str(&format!(
        "const OBSERVED_ATLAS_TILES: u32 = {}u;\n",
        crate::room::OBSERVED_ATLAS_TILES
    ));
    out.push_str(&format!(
        "const OBSERVED_ATLAS_SLOTS: u32 = {}u;\n",
        crate::room::OBSERVED_ATLAS_TILES * crate::room::OBSERVED_ATLAS_TILES
    ));
    u32_const(&mut out, "MAX_MATERIAL_INDICES", MAX_MATERIAL_INDICES);
    u32_const(&mut out, "MAX_SPHERES", MAX_SPHERES);
    u32_const(&mut out, "MAX_CAPSULES", MAX_CAPSULES);
    u32_const(&mut out, "MAX_PANELS", MAX_PANELS);
    u32_const(&mut out, "MAX_PORTALS", MAX_PORTALS);
    u32_const(&mut out, "APERTURE_SUB", APERTURE_SUB);

    // Shared presentation transport (F3.3): dynamic process metadata table
    // (binding 67), primitive kinds and composition relation codes.
    u32_const(&mut out, "PROCESS_METADATA_SLOTS", PROCESS_METADATA_SLOTS);
    out.push_str(&format!(
        "const PROCESS_METADATA_NONE: u32 = 0x{PROCESS_METADATA_NONE:X}u;\n"
    ));
    u32_const_value(&mut out, "PROCESS_PRIMITIVE_CAPSULE", PROCESS_PRIMITIVE_CAPSULE);
    u32_const_value(&mut out, "PROCESS_PRIMITIVE_SPHERE", PROCESS_PRIMITIVE_SPHERE);
    u32_const_value(&mut out, "PROCESS_PRIMITIVE_PANEL", PROCESS_PRIMITIVE_PANEL);
    u32_const_value(&mut out, "COMPOSITION_OPAQUE", COMPOSITION_OPAQUE);
    u32_const_value(&mut out, "COMPOSITION_CUTOUT", COMPOSITION_CUTOUT);
    u32_const_value(&mut out, "COMPOSITION_BLEND", COMPOSITION_BLEND);
    u32_const_value(&mut out, "COMPOSITION_ADDITIVE", COMPOSITION_ADDITIVE);
    u32_const(&mut out, "MAX_SCREEN_LAYERS", MAX_SCREEN_LAYERS);
    u32_const(&mut out, "MAX_PRESENTED_BILLBOARDS", MAX_PRESENTED_BILLBOARDS);
    u32_const(&mut out, "MAX_PAGE_RECORDS", MAX_PAGE_RECORDS);
    u32_const(&mut out, "SYNTH_MATERIALS", SYNTH_MATERIALS);
    u32_const_value(&mut out, "WITNESS_COLOR_W", WITNESS_COLOR_W);
    u32_const_value(&mut out, "WITNESS_COLOR_H", WITNESS_COLOR_H);

    // Field chart / GI volume geometry.
    u32_const(&mut out, "MAX_FIELD_CHARTS", MAX_FIELD_CHARTS);
    debug_assert!(FIELD_CHART_DIMS[0] == FIELD_CHART_DIMS[1] && FIELD_CHART_DIMS[1] == FIELD_CHART_DIMS[2]);
    u32_const(&mut out, "FIELD_CHART", FIELD_CHART_DIMS[0]);
    u32_const(&mut out, "FIELD_SLOTS_X", FIELD_SLOTS_X);
    vec3_f32_const(&mut out, "FIELD_ATLAS", vec3_from_dims(FIELD_ATLAS_DIMS));
    vec3_f32_const(&mut out, "FIELD_INDEX", vec3_from_dims(FIELD_INDEX_DIMS));
    f32_const(&mut out, "FIELD_EDGE", CHART_EDGE_MARGIN);
    hex_const(&mut out, "SECTION_PRIMITIVE_MASK", SECTION_PRIMITIVE_MASK);
    hex_const(&mut out, "SECTION_PRIMITIVE_SPHERE", SECTION_PRIMITIVE_SPHERE);

    // Observed-support high-pass carrier (F2.3).
    f32_const(&mut out, "OBSERVED_DETAIL_GAIN", crate::room::OBSERVED_DETAIL_GAIN);
    f32_const(
        &mut out,
        "OBSERVED_DETAIL_FOOTPRINT_FULL",
        crate::room::OBSERVED_DETAIL_FOOTPRINT_FULL,
    );
    f32_const(
        &mut out,
        "OBSERVED_DETAIL_FOOTPRINT_ZERO",
        crate::room::OBSERVED_DETAIL_FOOTPRINT_ZERO,
    );

    // GI / render constants.
    f32_const(&mut out, "GI_DISPLAY_GAIN", GI_DISPLAY_GAIN);
    f32_const(&mut out, "CREASE_GAIN", CREASE_GAIN);
    f32_const(&mut out, "DUST_GAIN", DUST_GAIN);
    f32_const(&mut out, "RELIEF_GAIN", RELIEF_GAIN);
    f32_const(&mut out, "CAVITY_GAIN", CAVITY_GAIN);
    f32_const(&mut out, "RELIEF_TINT_GAIN", RELIEF_TINT_GAIN);
    f32_const(&mut out, "AO_BLEND", AO_BLEND);
    vec3_f32_const(&mut out, "DUST_TINT", DUST_TINT);
    f32_const(&mut out, "DIRECT_GAIN", DIRECT_GAIN);
    f32_const(&mut out, "DIELECTRIC_F0", DIELECTRIC_F0);
    f32_const(&mut out, "CAUSTIC_EDGE", CAUSTIC_EDGE);
    f32_const(&mut out, "TRANSMISSIVE_OPAQUE", TRANSMISSIVE_OPAQUE);
    f32_const(&mut out, "MIN_LIGHT_RADIUS", MIN_LIGHT_RADIUS);
    f32_const(&mut out, "SHADOW_EPSILON", crate::room::SHADOW_EPSILON);
    f32_const(&mut out, "SURFACE_EPSILON", crate::room::SURFACE_EPSILON);
    f32_const(&mut out, "GLASS_EPSILON", GLASS_EPSILON);
    f32_const(&mut out, "GLASS_LOBE_CUTOFF", GLASS_LOBE_CUTOFF);
    f32_const(&mut out, "GLASS_GRAZING_CUTOFF", GLASS_GRAZING_CUTOFF);
    f32_const(&mut out, "MIN_MARCH_STEP", MIN_MARCH_STEP);
    u32_const_value(&mut out, "MAX_GLASS_BOUNCES", MAX_GLASS_BOUNCES);
    u32_const_value(&mut out, "SPHERE_MARCH_STEPS", SPHERE_MARCH_STEPS);
    u32_const_value(&mut out, "SPHERE_EXIT_STEPS", SPHERE_EXIT_STEPS);
    f32_const(&mut out, "SPHERE_EXIT_STEP", SPHERE_EXIT_STEP);
    u32_const_value(&mut out, "BISECTION_STEPS", BISECTION_STEPS);
    u32_const_value(&mut out, "OPTICAL_STEPS", OPTICAL_STEPS);
    u32_const_value(&mut out, "SCATTER_STEPS", SCATTER_STEPS);
    u32_const_value(&mut out, "SCATTER_SECONDARY_STEPS", SCATTER_SECONDARY_STEPS);
    f32_const(&mut out, "SCATTER_PHASE", SCATTER_PHASE);
    f32_const(&mut out, "SUN_SCATTER_GAIN", SUN_SCATTER_GAIN);
    u32_const_value(&mut out, "CONTACT_AO", CONTACT_AO);
    f32_const(&mut out, "CONTACT_AO_STRENGTH", CONTACT_AO_STRENGTH);
    u32_const_value(&mut out, "CONTACT_BEVEL", CONTACT_BEVEL);
    u32_const_value(&mut out, "ARCH_CONTACT_AO_ENABLED", ARCH_CONTACT_AO_ENABLED);
    f32_const(&mut out, "ARCH_CONTACT_AO_STRENGTH", ARCH_CONTACT_AO_STRENGTH);
    f32_const(&mut out, "ARCH_CONTACT_AO_RADIUS", ARCH_CONTACT_AO_RADIUS);
    f32_const(&mut out, "ARCH_CONTACT_AO_BIAS", ARCH_CONTACT_AO_BIAS);
    u32_const_value(&mut out, "ARCH_CONTACT_AO_RAYS", ARCH_CONTACT_AO_RAYS);
    u32_const_value(&mut out, "HEMISPHERE_STEPS", HEMISPHERE_STEPS);
    f32_const(&mut out, "SECTION_TIE_BIAS", SECTION_TIE_BIAS);
    out
}

/// Deterministic WGSL `Camera` struct generated from [`CameraField`].
pub fn camera_layout_wgsl() -> String {
    let mut out = String::new();
    out.push_str("// Generated from Rust CameraField table. Do not edit.\n");
    out.push_str("struct Camera {\n");
    for field in CameraField::ALL {
        out.push_str(&format!(
            "    {}: {},\n",
            field.wgsl_name(),
            field.wgsl_type()
        ));
    }
    out.push_str("};\n");
    out
}

/// Generated prelude injected into `room.wgsl`: constants and camera layout.
pub fn renderer_prelude() -> String {
    let mut out = camera_layout_wgsl();
    out.push('\n');
    out.push_str(&renderer_constants_wgsl());
    out
}

/// Expand a raw room WGSL source with the generated prelude.
///
/// * Contains [`PRELUDE_PLACEHOLDER`] -> replace it with the generated prelude.
/// * No placeholder and no self-contained shared declarations -> prepend the
///   generated prelude (external raw WGSL fallback).
/// * Self-contained raw override (already declares `Camera` or the shared
///   constants) -> keep verbatim so an external experimental shader still runs.
pub fn expand_room_shader(raw: &str) -> String {
    let prelude = renderer_prelude();
    if raw.contains(PRELUDE_PLACEHOLDER) {
        return raw.replacen(PRELUDE_PLACEHOLDER, &prelude, 1);
    }
    if raw.contains("struct Camera {") || raw.contains("const SURFACE_FORM_SLOTS:") {
        return raw.to_string();
    }
    format!("{prelude}\n{raw}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_and_camera_layout_are_emitted_from_rust() {
        let prelude = renderer_prelude();
        // Rust values and generated declarations agree by construction; these
        // assertions pin the formatted boundary so a hand edit cannot drift.
        assert!(prelude.contains(&format!(
            "const SURFACE_FORM_SLOTS: u32 = {}u;",
            SURFACE_FORM_SLOTS
        )));
        assert!(prelude.contains(&format!(
            "const SURFACE_FORM_ARCH_BASE: u32 = {}u;",
            SURFACE_FORM_ARCH_BASE
        )));
        assert!(prelude.contains(&format!(
            "const FIELD_ATLAS_COLUMNS: u32 = {}u;",
            FIELD_ATLAS_COLUMNS
        )));
        assert!(prelude.contains(&format!(
            "const FIELD_ATLAS_SLOTS: u32 = {}u;",
            FIELD_ATLAS_SLOTS
        )));
        assert!(prelude.contains(&format!(
            "const FIELD_TILE_SIZE: f32 = {};",
            f32_literal(FIELD_TILE_SIZE as f32)
        )));
        assert!(prelude.contains(&format!(
            "const OBSERVED_DETAIL_GAIN: f32 = {};",
            f32_literal(crate::room::OBSERVED_DETAIL_GAIN)
        )));
        assert!(prelude.contains(&format!(
            "const OBSERVED_DETAIL_FOOTPRINT_FULL: f32 = {};",
            f32_literal(crate::room::OBSERVED_DETAIL_FOOTPRINT_FULL)
        )));
        assert!(prelude.contains(&format!(
            "const OBSERVED_DETAIL_FOOTPRINT_ZERO: f32 = {};",
            f32_literal(crate::room::OBSERVED_DETAIL_FOOTPRINT_ZERO)
        )));
        assert!(prelude.contains(&format!(
            "const FIELD_EDGE: f32 = {};",
            f32_literal(CHART_EDGE_MARGIN)
        )));
        assert!(prelude.contains("const FIELD_ATLAS: vec3<f32> = vec3<f32>(64.0, 64.0, 16.0);"));
        assert!(prelude.contains(&format!(
            "const SECTION_PRIMITIVE_MASK: u32 = 0x{SECTION_PRIMITIVE_MASK:X}u;"
        )));
        assert!(prelude.contains(&format!(
            "const SECTION_PRIMITIVE_SPHERE: u32 = 0x{SECTION_PRIMITIVE_SPHERE:X}u;"
        )));
        assert!(prelude.contains(&format!(
            "const SURFACE_CARRIER_SLOTS: u32 = {SURFACE_CARRIER_KIND_COUNT}u;"
        )));
        for carrier in SurfaceCarrier::ALL {
            let name = match carrier {
                SurfaceCarrier::ObservedWitnessDepth => "OBSERVED_WITNESS_DEPTH",
                SurfaceCarrier::ObservedMeshLeaf => "OBSERVED_MESH_LEAF",
                SurfaceCarrier::ExactArchitectureObject => "EXACT_ARCHITECTURE_OBJECT",
                SurfaceCarrier::HolonFieldDda => "HOLON_FIELD_DDA",
                SurfaceCarrier::ImplicitShell => "IMPLICIT_SHELL",
            };
            assert!(prelude.contains(&format!(
                "const CARRIER_KIND_{name}: u32 = {}u;",
                carrier.rank()
            )));
        }
        assert!(prelude.contains("const CARRIER_NONE: u32 = 0xFFFFFFFFu;"));
        assert!(prelude.contains("const CARRIER_ORIGIN_NONE: u32 = 0xFFFFFFFFu;"));
        assert!(prelude.contains(&format!(
            "const CARRIER_ORIGIN_EVIDENCE_MAX: u32 = {SURFACE_CARRIER_ORIGIN_EVIDENCE_MAX}u;"
        )));
        assert!(prelude.contains(&format!(
            "const PROCESS_METADATA_SLOTS: u32 = {PROCESS_METADATA_SLOTS}u;"
        )));
        assert!(prelude.contains("const PROCESS_METADATA_NONE: u32 = 0xFFFFFFFFu;"));
        assert!(prelude.contains(&format!(
            "const PROCESS_PRIMITIVE_CAPSULE: u32 = {PROCESS_PRIMITIVE_CAPSULE}u;"
        )));
        assert!(prelude.contains(&format!(
            "const PROCESS_PRIMITIVE_SPHERE: u32 = {PROCESS_PRIMITIVE_SPHERE}u;"
        )));
        assert!(prelude.contains(&format!(
            "const PROCESS_PRIMITIVE_PANEL: u32 = {PROCESS_PRIMITIVE_PANEL}u;"
        )));
        assert!(prelude.contains(&format!(
            "const COMPOSITION_OPAQUE: u32 = {COMPOSITION_OPAQUE}u;"
        )));
        assert!(prelude.contains(&format!(
            "const COMPOSITION_CUTOUT: u32 = {COMPOSITION_CUTOUT}u;"
        )));
        assert!(prelude.contains(&format!(
            "const COMPOSITION_BLEND: u32 = {COMPOSITION_BLEND}u;"
        )));
        assert!(prelude.contains(&format!(
            "const COMPOSITION_ADDITIVE: u32 = {COMPOSITION_ADDITIVE}u;"
        )));
        assert!(prelude.contains(&format!(
            "const MAX_SCREEN_LAYERS: u32 = {MAX_SCREEN_LAYERS}u;"
        )));
        assert!(prelude.contains(&format!(
            "const MAX_PRESENTED_BILLBOARDS: u32 = {MAX_PRESENTED_BILLBOARDS}u;"
        )));
        assert!(prelude.contains("const ARCH_PROVENANCE_BASE: f32 = -4.0;"));
        assert!(prelude.contains("const GI_DISPLAY_GAIN: f32 = 0.16;"));
        assert_eq!(CAMERA_BYTES, 960);
        assert_eq!(CAMERA_FIELD_COUNT, 60);
        assert_eq!(CameraField::PositionTime.offset(), 0);
        assert_eq!(CameraField::ArchBvh.offset(), 944);
        assert_eq!(CameraField::ArchBvh.wgsl_type(), "vec4<u32>");
        let camera = camera_layout_wgsl();
        assert!(camera.contains("    arch_bvh: vec4<u32>,\n"));
        for field in CameraField::ALL {
            assert!(
                camera.contains(&format!("    {}: {},\n", field.wgsl_name(), field.wgsl_type())),
                "missing camera field {}",
                field.wgsl_name()
            );
        }
    }

    #[test]
    fn raw_template_contains_placeholder_and_no_mirrored_constants() {
        let raw = crate::room::ROOM_WGSL_TEMPLATE;
        assert!(raw.contains(PRELUDE_PLACEHOLDER));
        for token in [
            "struct Camera {",
            "const SURFACE_FORM_SLOTS:",
            "const SURFACE_FORM_ARCH_BASE:",
            "const FIELD_ATLAS_TILES:",
            "const FIELD_ATLAS_COLUMNS:",
            "const FIELD_ATLAS_SLOTS:",
            "const OBSERVED_DETAIL_GAIN:",
            "const GI_DISPLAY_GAIN:",
            "const FIELD_EDGE:",
            "const SECTION_PRIMITIVE_MASK:",
            "const SURFACE_CARRIER_SLOTS:",
            "const CARRIER_KIND_OBSERVED_WITNESS_DEPTH:",
            "const CARRIER_ORIGIN_OBSERVED:",
            "const PROCESS_METADATA_SLOTS:",
            "const PROCESS_METADATA_NONE:",
            "const PROCESS_PRIMITIVE_CAPSULE:",
            "const COMPOSITION_OPAQUE:",
        ] {
            assert!(!raw.contains(token), "raw room.wgsl mirrors generated token: {token}");
        }
    }

    #[test]
    fn generated_shader_parses_validates_and_camera_matches_rust_layout() {
        let source = expand_room_shader(crate::room::ROOM_WGSL_TEMPLATE);
        let module = naga::front::wgsl::parse_str(&source).expect("generated room.wgsl parses");
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .expect("generated room.wgsl validates");
        let mut camera = None;
        for (_, ty) in module.types.iter() {
            if let naga::TypeInner::Struct { members, span } = &ty.inner {
                if members.len() == CAMERA_FIELD_COUNT
                    && members.first().and_then(|m| m.name.as_deref()) == Some("position_time")
                {
                    camera = Some((members, *span));
                    break;
                }
            }
        }
        let (members, span) = camera.expect("Camera struct parsed");
        assert_eq!(span as usize, CAMERA_BYTES);
        for (member, field) in members.iter().zip(CameraField::ALL.iter().copied()) {
            assert_eq!(member.name.as_deref(), Some(field.wgsl_name()));
            assert_eq!(member.offset as usize, field.offset());
        }
    }

    #[test]
    fn external_raw_shader_override_paths_expand_deterministically() {
        let raw = "// @rheo-renderer-prelude\nfn marker() -> f32 { FIELD_EDGE }\n";
        let expanded = expand_room_shader(raw);
        assert!(expanded.contains("const FIELD_EDGE: f32 = 0.12;"));
        assert!(expanded.contains("fn marker() -> f32 { FIELD_EDGE }"));
        assert_eq!(expanded, expand_room_shader(raw), "expansion not deterministic");
        // Placeholder-less external raw shader gets the generated prelude.
        let plain = "fn marker() -> f32 { FIELD_EDGE }\n";
        let prefixed = expand_room_shader(plain);
        assert!(prefixed.starts_with("// Generated from Rust CameraField table."));
        assert!(prefixed.ends_with(plain));
        // A self-contained override (legacy complete shader) is retained.
        let complete = "struct Camera { position_time: vec4<f32>, }\nconst SURFACE_FORM_SLOTS: u32 = 1024u;\n";
        assert_eq!(expand_room_shader(complete), complete);
    }
}
