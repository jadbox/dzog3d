struct Camera {
    position_time: vec4<f32>,
    forward_tan: vec4<f32>,
    right_aspect: vec4<f32>,
    up_pad: vec4<f32>,
    room_min: vec4<f32>,      // xyz, panel count
    room_max: vec4<f32>,      // xyz, capsule count
    resolution: vec4<f32>,    // width, height, light count, max chart extinction
    misc: vec4<f32>,          // gi scale, optical scale, has optics, sphere count
    optics_min: vec4<f32>,    // xyz
    optics_max: vec4<f32>,    // xyz
    optics_dims: vec4<f32>,   // xyz
    options: vec4<f32>,       // caustics, structural shadows, metal reflections, volumetric
    scatter_min: vec4<f32>,   // xyz
    scatter_max: vec4<f32>,   // xyz
    scatter_params: vec4<f32>,// density, encoding scale, has scatter
    scatter_dims: vec4<f32>,  // xyz
    scatter_albedo: vec4<f32>,// rgb
    local_min: vec4<f32>,     // xyz
    local_max: vec4<f32>,     // xyz
    local_dims: vec4<f32>,    // xyz, enabled
    gi_dims: vec4<f32>,       // xyz, field chart count
    side_min: vec4<f32>,      // xyz side-room min
    side_max: vec4<f32>,      // xyz side-room max
    portal_min: vec4<f32>,    // xyz doorway min
    portal_max: vec4<f32>,    // xyz doorway max
    field_params: vec4<f32>,  // field gain, reserved
    gi_flags: vec4<f32>,      // sparse, active brick count, reserved
    sky_sun: vec4<f32>,       // xyz toward sun, w enabled
    sky_sun_color: vec4<f32>, // rgb, intensity
    sky_horizon: vec4<f32>,   // rgb, aerial-perspective density
    sky_zenith: vec4<f32>,    // rgb
    sky_ground: vec4<f32>,    // rgb
    terrain_min: vec4<f32>,   // xyz
    terrain_max: vec4<f32>,   // xyz
    terrain_params: vec4<f32>,// nx, nz, enabled, roughness
    terrain_albedo: vec4<f32>,// rgb, reserved
    terrain_near_min: vec4<f32>,
    terrain_near_max: vec4<f32>,
    terrain_near_params: vec4<f32>, // nx, nz, enabled, blend metres
    terrain_near_albedo: vec4<f32>,
    gi_coarse: vec4<f32>,     // xyz coarse dims, w enabled
    coarse_params: vec4<f32>, // albedo, threshold, bounces, reserved
    level_params: vec4<f32>,  // enabled, triangle count, node count, lightmaps
    field_page: vec4<f32>,    // z extension, w enabled
    medium_min: vec4<f32>,    // xyz, step cell
    medium_max: vec4<f32>,    // xyz, present
    light_split: vec4<f32>,   // x, per-pixel key light limit; y, total
    moment_params: vec4<f32>, // x, grade-1 moment enabled
    sky_params: vec4<f32>,    // x, sky emitter enabled; y, reserved
    ambient: vec4<f32>,       // rgb additive ambient base, w reserved
    field_tex: vec4<f32>,     // x enabled, y tiling scale
    motor0: vec4<f32>,        // PGA motor blades 0-3 (scalar, e0, e1, e2)
    motor1: vec4<f32>,        // blades 4-7 (e3, e01, e02, e03)
    motor2: vec4<f32>,        // blades 8-11 (e12, e13, e23, e012)
    motor3: vec4<f32>,        // blades 12-15 (e013, e023, e123, e0123)
    motor_params: vec4<f32>,  // x: 1 = primary rays from the motor, 0 = baked basis
    pulse: vec4<f32>,         // xyz origin, w front radius
    pulse_params: vec4<f32>,  // width, intensity, enabled, reserved
    pulse_color: vec4<f32>,   // rgb
    arch_bvh: vec4<u32>,      // architecture BVH root node, triangle base, pad, active
};

/// One field excitation: the emissive front every projection reads. The radius
/// is computed on the one clock by the player; the shader only measures the
/// distance to that front. `pulse.rs` is the canonical sample law.
/// One volumetric dust/mist projection of the same front. The ray samples the
/// pulse band in air, modulated by a procedural mote field; no particle object
/// exists and no timer is per-mote.
fn pulse_air(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec3<f32> {
    let gain = camera.pulse_params.w;
    if (camera.pulse_params.z < 0.5 || gain <= 0.0 || tmax <= 0.0) {
        return vec3<f32>(0.0);
    }
    let steps = 12u;
    let far = min(tmax, 14.0);
    let ds = far / f32(steps);
    var sum = 0.0;
    for (var i = 0u; i < steps; i = i + 1u) {
        let p = ro + rd * ((f32(i) + 0.5) * ds);
        let band = pulse_response(p).x;
        let mote = 0.5 + 0.5 * value_noise3(p * 2.5 + camera.pulse.w * 0.3);
        sum += band * mote * ds;
    }
    return camera.pulse_color.rgb * (sum * camera.pulse_params.y * gain);
}

/// A transmissive sphere focuses the pulse onto a caustic ring on the floor.
/// The ring radius is the sphere's own boundary radius; its intensity is the
/// pulse band at the lens. It is a projection of the one front, not a second
/// light rig.
fn pulse_caustic(p: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    if (camera.pulse_params.z < 0.5 || abs(n.y) < 0.5) {
        return vec3<f32>(0.0);
    }
    let count = min(u32(camera.misc.w), 8u);
    var sum = 0.0;
    for (var i = 0u; i < count; i = i + 1u) {
        let sphere = spheres[i];
        if (sphere.medium.x <= 0.1) {
            continue;
        }
        let distance = length(p.xz - sphere.center_radius.xz);
        let radius = max(sphere.center_radius.w, 0.05);
        let ring = exp(-pow((distance - radius * 0.55) / max(radius * 0.22, 0.01), 2.0));
        sum += ring * pulse_response(sphere.center_radius.xyz).x;
    }
    return camera.pulse_color.rgb * (sum * camera.pulse_params.y * 0.9);
}

fn pulse_response(p: vec3<f32>) -> vec4<f32> {
    if (camera.pulse_params.z < 0.5) {
        return vec4<f32>(0.0);
    }
    let distance = length(p - camera.pulse.xyz);
    let phase = (distance - camera.pulse.w) / max(camera.pulse_params.x, 1.0e-3);
    let band = exp(-phase * phase);
    // The strain is the front's derivative: a crest ahead of the arrival and
    // a trough behind it. It is one sample, shared by every material; the
    // material's own form scales the response.
    let strain = sin(phase * 6.2831853) * exp(-phase * phase * 0.5);
    return vec4<f32>(band, strain, phase, camera.pulse_color.a);
}

/// Rotor sandwich on a Euclidean vector from the uploaded blades:
/// `R v R~ = (2c²−1)v − 2c(b×v) + 2(b·v)b`, `b = (E23, −E13, E12)`.
/// Pinned to `Pga3::sandwich` by `rotor_blade_rodrigues_matches_sandwich`
/// in rheo-algebra; maps local +X/+Y/+Z to right/up/forward.
fn motor_rotate(v: vec3<f32>) -> vec3<f32> {
    let c = camera.motor0.x;
    let b = vec3<f32>(camera.motor2.z, -camera.motor2.y, camera.motor2.x);
    let k = 2.0 * c * c - 1.0;
    return k * v - 2.0 * c * cross(b, v) + 2.0 * dot(b, v) * b;
}

fn motor_enabled() -> bool {
    return camera.motor_params.x > 0.5;
}

/// Inverse rotor sandwich `R~ v R` (blades negated in the cross term).
/// Pinned to `Pga3::reverse().sandwich` by the rheo-algebra blade test.
fn motor_rotate_inverse(v: vec3<f32>) -> vec3<f32> {
    let c = camera.motor0.x;
    let b = vec3<f32>(camera.motor2.z, -camera.motor2.y, camera.motor2.x);
    let k = 2.0 * c * c - 1.0;
    return k * v + 2.0 * c * cross(b, v) + 2.0 * dot(b, v) * b;
}

/// Primary ray direction for an NDC point: motor-derived when enabled,
/// baked basis otherwise (A/B fallback, identical math).
fn cam_ray_dir(ndc: vec2<f32>) -> vec3<f32> {
    if (!motor_enabled()) {
        return normalize(
            camera.forward_tan.xyz
                + camera.right_aspect.xyz * (ndc.x * camera.right_aspect.w * camera.forward_tan.w)
                + camera.up_pad.xyz * (ndc.y * camera.forward_tan.w),
        );
    }
    return normalize(motor_rotate(vec3<f32>(
        ndc.x * camera.right_aspect.w * camera.forward_tan.w,
        ndc.y * camera.forward_tan.w,
        1.0,
    )));
}

/// World-relative vector -> camera axes (right, up, forward).
fn world_to_cam(rel: vec3<f32>) -> vec3<f32> {
    if (!motor_enabled()) {
        return vec3<f32>(
            dot(rel, camera.right_aspect.xyz),
            dot(rel, camera.up_pad.xyz),
            dot(rel, camera.forward_tan.xyz),
        );
    }
    return motor_rotate_inverse(rel);
}

/// Camera-axis vector -> world direction.
fn cam_to_world(v: vec3<f32>) -> vec3<f32> {
    if (!motor_enabled()) {
        return camera.right_aspect.xyz * v.x + camera.up_pad.xyz * v.y + camera.forward_tan.xyz * v.z;
    }
    return motor_rotate(v);
}

struct ObservedTri {
    p0: vec4<f32>,       // xyz, water
    p1: vec4<f32>,       // xyz, sky
    p2: vec4<f32>,       // xyz, lightmap page (-1 = none)
    normal: vec4<f32>,   // xyz
    albedo: vec4<f32>,   // rgb
    uv0: vec4<f32>,      // lightmap uv, texture uv
    uv1: vec4<f32>,
    uv2: vec4<f32>,
    corner0: vec4<f32>,  // xyz normal; w = 1 when smoothed
    corner1: vec4<f32>,
    corner2: vec4<f32>,
};

struct ObservedNode {
    min: vec4<f32>,
    max: vec4<f32>,
    first: u32,
    right: u32,
    count: u32,
    pad: u32,
};

struct PageBvh {
    count: u32,
    base: u32,
    pad1: u32,
    pad2: u32,
    roots: array<u32, 64>,
    tri_base: array<u32, 64>,
};

struct Caustic {
    min: vec4<f32>,         // xyz, enabled
    max: vec4<f32>,         // xyz
    plane: vec4<f32>,       // plane y, ior, emitter radius, wave amplitude
    sun: vec4<f32>,         // rgb, intensity
    absorption: vec4<f32>,  // rgb, receiver_y
    form: vec4<f32>,        // form_focus, wave frequency, phase, reserved
};

struct Portal {
    min: vec4<f32>, // xyz, openness
    max: vec4<f32>, // xyz
};

struct Light {
    position: vec4<f32>,        // xyz, emitting radius
    color: vec4<f32>,           // rgb, intensity
    direction_outer: vec4<f32>, // xyz, outer cone cosine
    spot_inner: vec4<f32>,      // inner cone cosine, shadow, caustic, room id
};

struct Panel {
    min_kind: vec4<f32>,   // xyz min, kind: 0 wood, 1 cloth, 2 plain
    max_params: vec4<f32>, // xyz max, bullseye scale
    base: vec4<f32>,       // rgb
    accent: vec4<f32>,     // rgb
};

struct Capsule {
    a: vec4<f32>,     // xyz, radius_a
    b: vec4<f32>,     // xyz, radius_b
    color: vec4<f32>, // rgb albedo, emission
    form: vec4<f32>,  // blend (>0 smin, <0 carve, 0 rigid), relief_amp, metallic, roughness
};

struct Sphere {
    center_radius: vec4<f32>,   // xyz, radius
    albedo_emission: vec4<f32>, // rgb albedo, emission
    medium: vec4<f32>,          // transmission, ior, density, metallic
    absorption: vec4<f32>,      // rgb extinction, roughness
    surface: vec4<f32>,         // amplitude, frequency, phase, enabled
    surface_axis: vec4<f32>,    // wave axis xyz
};

struct FieldChart {
    min: vec4<f32>,      // xyz local min
    max: vec4<f32>,      // xyz local max
    sources: vec4<u32>,  // active light mask bits 0..127
    sources_hi: vec4<u32>, // active light mask bits 128..255
    priority: f32,
    gi_r: f32,
    gi_g: f32,
    medium_extinction: f32, // view-path extinction (1/m), separate from source density
    medium: vec4<f32>,   // density, radius, albedo r, albedo g
    medium2: vec4<f32>,  // albedo b, gi albedo b, encoding scale, sun
    form: vec4<f32>,     // medium_form, reserved
};

fn chart_has_source(chart: FieldChart, i: u32) -> bool {
    let word = i / 32u;
    let bit = 1u << (i % 32u);
    if (word < 4u) {
        let value = select(
            select(chart.sources.x, chart.sources.y, word == 1u),
            select(chart.sources.z, chart.sources.w, word == 3u),
            word >= 2u,
        );
        return (value & bit) != 0u;
    }
    let high = word - 4u;
    let value = select(
        select(chart.sources_hi.x, chart.sources_hi.y, high == 1u),
        select(chart.sources_hi.z, chart.sources_hi.w, high == 3u),
        high >= 2u,
    );
    return (value & bit) != 0u;
}

struct Hit {
    valid: bool,
    t: f32,
    p: vec3<f32>,
    n: vec3<f32>,
    kind: u32,
    panel: u32,
    sphere: u32,
    uv: vec2<f32>,
    color: vec3<f32>,
    page: u32,
    lm_uv: vec2<f32>,
    water: f32,
    /// Bounded, dimensionless tilt of the normalized strain form's gradient.
    /// Zero when the surface carries no form.
    crease: vec3<f32>,
    tex: u32,
    tex_uv: vec2<f32>,
    synth: u32,
    /// Explicit exact-architecture role decoded from the carrier record
    /// (0 = not exact architecture). Replaces synthetic handle-range tests.
    arch_role: u32,
    emission: f32,
    base: u32,
    glass: u32,
    /// Optical thickness of a thin transmissive section; 0 for a volume.
    thin: f32,
    /// Self-field cavity ambient occlusion (1 = open, <1 = crevice).
    ao: f32,
    /// Per-hit roughness override for implicit field surfaces (<0 uses default).
    roughness: f32,
    /// Per-hit metallic weight for implicit field surfaces.
    metallic: f32,
};

@group(0) @binding(0) var<uniform> camera: Camera;
@group(0) @binding(1) var<storage, read> lights: array<Light>;
@group(0) @binding(3) var<uniform> capsules: array<Capsule, 1024>;
@group(0) @binding(4) var gi_tex: texture_3d<f32>;
@group(0) @binding(6) var observed_textures: texture_2d<f32>;
@group(0) @binding(7) var samp: sampler;
@group(0) @binding(8) var optics_tex: texture_3d<f32>;
// The buffer is MAX_SPHERES = 512 records; the shader window must match it.
// A 32-record window silently dropped the tree and hedge clumps beyond the
// first page even though the host validated them.
@group(0) @binding(9) var<uniform> spheres: array<Sphere, 512>;
@group(0) @binding(10) var scatter_tex: texture_3d<f32>;
@group(0) @binding(11) var scatter_storage: texture_storage_3d<rgba8unorm, write>;
@group(0) @binding(12) var local_storage: texture_storage_3d<rgba8unorm, write>;
@group(0) @binding(13) var local_scatter_tex: texture_3d<f32>;
@group(0) @binding(14) var terrain_tex: texture_2d_array<f32>;
@group(0) @binding(15) var gi_storage: texture_storage_3d<rgba16float, write>;
@group(0) @binding(16) var<uniform> field_charts: array<FieldChart, MAX_FIELD_CHARTS>;
@group(0) @binding(17) var field_storage: texture_storage_3d<rgba8unorm, write>;
@group(0) @binding(18) var field_tex: texture_3d<f32>;
@group(0) @binding(19) var field_index: texture_3d<u32>;
@group(0) @binding(20) var field_gi_tex: texture_3d<f32>;
@group(0) @binding(21) var field_gi_direct_storage: texture_storage_3d<rgba16float, write>;
@group(0) @binding(22) var field_gi_storage: texture_storage_3d<rgba16float, write>;
@group(0) @binding(23) var field_gi_direct_tex: texture_3d<f32>;
@group(0) @binding(24) var field_gi_previous: texture_3d<f32>;
@group(0) @binding(25) var<uniform> portals: array<Portal, 8>;
@group(0) @binding(26) var scatter_support: texture_3d<u32>;
@group(0) @binding(27) var optics_support: texture_3d<u32>;
@group(0) @binding(28) var brick_index: texture_3d<u32>;
@group(0) @binding(29) var<uniform> active_bricks: array<vec4<u32>, 512>;

struct PageRecord {
    key: vec4<i32>,
    state: vec4<u32>,
};

struct PageTable {
    page_size: f32,
    count: u32,
    pad0: u32,
    pad1: u32,
    frame: vec4<f32>, // origin xyz, scale
    pages: array<PageRecord, 64>,
};

struct SectionTemplate {
    kind: u32,
    flags: u32,
    material: u32,
    provenance: u32,
    min: vec4<f32>,
    max: vec4<f32>,
    motion: vec4<f32>,
};

struct SectionInstance {
    template_index: u32,
    base: u32,
    count: u32,
    frame: u32,
    activity: vec4<f32>,
    activity2: vec4<f32>,
};

struct SectionTable {
    count: u32,          // instance count
    template_count: u32,
    shadow_light_count: u32,
    pad0: u32,
    dims: vec3<u32>,
    pad1: u32,
    shadow_lights: vec4<u32>,
    templates: array<SectionTemplate, 64>,
    instances: array<SectionInstance, 128>,
};

@group(1) @binding(0) var<storage, read> section_table: SectionTable;
@group(1) @binding(1) var<uniform> shadow_visibility: array<vec4<u32>, 4096>;

struct SynthMaterial {
    base: vec4<f32>,      // rgb, kind
    accent: vec4<f32>,    // rgb, bullseye scale
    medium: vec4<f32>,    // transmission, ior, density, metallic
    absorption: vec4<f32>,// rgb extinction, roughness
    back: vec4<f32>,      // rgb reverse albedo, two_sided
    form: vec4<f32>,      // micro-form kind, depth, scale, anisotropy
    extra: vec4<f32>,     // dispersion, reserved
};
@group(0) @binding(45) var<storage, read> synth_materials: array<SynthMaterial, 256>;
@group(0) @binding(46) var gi_aperture_tex: texture_3d<f32>;

// One material map: slot in the high 16 bits (residency), atlas tile in the
// low 16 (appearance). A material that is not resident falls back to its
// mean colour.
fn material_slot(index: u32) -> u32 {
    if (index >= 4096u) {
        return 0xFFFFu;
    }
    return material_tiles[index] >> 16u;
}

fn material_tile(index: u32) -> u32 {
    if (index >= 4096u) {
        return 0xFFFFu;
    }
    return material_tiles[index] & 0xFFFFu;
}

@group(0) @binding(30) var<uniform> page_table: PageTable;
@group(0) @binding(32) var gi_coarse_tex: texture_3d<f32>;
@group(0) @binding(33) var gi_coarse_storage: texture_storage_3d<rgba8unorm, write>;
@group(0) @binding(34) var<storage, read> material_tiles: array<u32>;
@group(0) @binding(36) var<storage, read> observed_tris: array<ObservedTri>;
@group(0) @binding(37) var<storage, read> observed_nodes: array<ObservedNode>;

// The v2 Field–Region Complex. Cell 0 is empty; otherwise the header is
// `index - 1`. The plane side table is addressed by the header's aux.y.
struct HolonParams {
    origin_cell: vec4<f32>,   // xyz origin, w cell size
    dims_counts: vec4<u32>,   // xyz dims, w direct DDA region count
    gi: vec4<u32>,            // x GI visibility active, y wedge, z role, w hidden
    arch: vec4<u32>,          // x active, y/z progression-axis bits
    arch2: vec4<f32>,         // floor_y, ceil_y, half_w, has_ceiling
    arch3: vec4<f32>,         // u_center, v_stage, pitch, lamp_y_offset
    arch4: vec4<f32>,         // x bounce gain, y sky backdrop gain, z reserved, w surface-family flag
    arch5: vec4<f32>,         // x haze start, y extinction, z max scatter, w gain
    arch6: vec4<f32>,         // x lamp white mix, y lamp radiance, z trim level, w trim neutral mix
};

struct HolonHeader {
    dominant: vec4<f32>,
    distinction: vec4<f32>,
    counts: vec4<u32>,        // plane_count, material, provenance, memory
    aux: vec4<u32>,           // leaf, plane_offset, residency, pad
};

struct HolonPlaneGpu {
    plane: vec4<f32>,         // xyz normal, w offset
    ap: vec4<f32>,            // aperture, transmission, pad, pad
};

@group(0) @binding(55) var gi_moment_tex: texture_3d<f32>;
@group(0) @binding(56) var field_gi_moment_storage: texture_storage_3d<rgba8unorm, write>;
@group(0) @binding(57) var field_gi_moment_tex: texture_3d<f32>;
@group(0) @binding(58) var gi_albedo_tex: texture_3d<f32>;

@group(0) @binding(59) var gi_coarse_moment_tex: texture_3d<f32>;
@group(0) @binding(50) var<storage, read> holon_cells: array<vec4<u32>>;
@group(0) @binding(51) var<storage, read> holon_headers: array<HolonHeader>;
@group(0) @binding(52) var<storage, read> holon_planes: array<HolonPlaneGpu>;
@group(0) @binding(53) var<storage, read> holon_index: array<u32>;
@group(0) @binding(54) var<uniform> holon_params: HolonParams;
@group(0) @binding(63) var<storage, read> holon_bands: array<vec4<f32>>;
@group(0) @binding(38) var observed_lightmaps: texture_2d_array<f32>;
@group(0) @binding(39) var caustic_chart: texture_2d_array<f32>;

/// Witness-warp appearance for the fused mesh carrier: the surface point
/// from the BVH hit is projected into the nearest recorded views; the
/// first whose measured depth agrees supplies the colour. Baked per-tri
/// albedo is the fallback (labelled inference stays a fallback, never a
/// per-frame lottery). Slots: 40 vec4 (5 per view, 8 views) + control +
/// control2 (intervention, surface slack, pad, disabled).
struct WitParams {
    slots: array<vec4<f32>, 40>,
    control: vec4<f32>,
    // x = intervention: the observed base is radiance, and lights introduced
    // after observation are the field's contribution on top of it.
    control2: vec4<f32>,
}
@group(0) @binding(60) var wit_color: texture_2d_array<f32>;
@group(0) @binding(61) var wit_depth: texture_2d_array<f32>;
@group(0) @binding(62) var<uniform> wit: WitParams;

/// Provenance tint: keep the surface's luminance, replace its chroma with
/// the class. Same law and colours as the CPU warp's `prov_map` (play.rs):
/// green = a measured depth vouched for this point, yellow = seen but not
/// vouched, red = no view could speak for it. The class is a statement
/// about evidence, so it is a colour, not a brightness.
fn prov_tint(c: vec3<f32>, tint: vec3<f32>) -> vec3<f32> {
    let lum = dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
    return vec3<f32>(lum) * tint;
}

fn witness_color(p: vec3<f32>, fallback: vec3<f32>) -> vec3<f32> {
    let count = min(u32(wit.control.x), 3u);
    let gauge = wit.control.y;
    let prov = wit.control.w > 0.5;
    var in_frame = false;
    // The nearest view that can project this point is the fallback. Baked
    // per-vertex colour is a 4 cm lattice: at a novel pose it reads blocky
    // (measured midpoint MAE 47 vs 65 for the older surface, and 79 at
    // +21 cm). A per-pixel nearest-view sample is the CPU law and strictly
    // sharper; the depth test still decides which view is *trusted*.
    var nearest_col = vec3<f32>(0.0);
    var have_nearest = false;
    for (var s = 0u; s < 3u; s++) {
        if (s >= count) { break; }
        let b = s * 5u;
        let pos = wit.slots[b].xyz;
        let layer = i32(wit.slots[b].w);
        let focal = wit.slots[b + 1u].w;
        let cx = wit.slots[b + 2u].w;
        let cy = wit.slots[b + 3u].w;
        let off = p - pos;
        let zc = dot(off, wit.slots[b + 3u].xyz);
        if (zc <= 0.05) { continue; }
        let u = cx + focal * dot(off, wit.slots[b + 1u].xyz) / zc;
        let v = cy - focal * dot(off, wit.slots[b + 2u].xyz) / zc;
        let src = wit.slots[b + 4u].xy;
        let dep_size = wit.slots[b + 4u].zw;
        if (u < 0.0 || v < 0.0 || u >= src.x || v >= src.y) { continue; }
        in_frame = true;
        let uv01 = vec2<f32>(u / src.x, v / src.y);
        let cc = vec2<i32>(uv01 * vec2<f32>(960.0, 540.0));
        let texel = textureLoad(wit_color, cc, layer, 0);
        // Alpha 0 is the observer's own face (viewmodel, HUD, crosshair):
        // it is not an observed world colour. Skip the view and let another
        // measured view speak, or the labelled inference fallback.
        if (texel.a < 0.5) { continue; }
        let col = texel.rgb;
        if (!have_nearest) {
            nearest_col = col;
            have_nearest = true;
        }
        let dc = vec2<i32>(uv01 * dep_size);
        let d = textureLoad(wit_depth, dc, layer, 0).x;
        if (d <= 0.0 || d > 1.0e5) { continue; }
        let dw = d * gauge;
        if (abs(dw - zc) < 0.3 * gauge + 0.3 * zc) {
            if (prov) {
                return prov_tint(col, vec3<f32>(0.25, 1.0, 0.45));
            }
            return col;
        }
    }
    if (prov) {
        if (have_nearest) {
            return prov_tint(nearest_col, vec3<f32>(1.0, 0.85, 0.15));
        }
        return prov_tint(fallback, vec3<f32>(1.0, 0.32, 0.28));
    }
    if (have_nearest) {
        return nearest_col;
    }
    return fallback;
}

@group(0) @binding(40) var<uniform> caustics: array<Caustic, 8>;
@group(0) @binding(41) var<storage, read> page_bvh: PageBvh;

// The probe volume is a broad ambient term; direct light carries the shadows.
// This is the display mapping from probe irradiance to ambient radiance, not a
// bounce count. The cascade's termination is energy-derived.
const GI_DISPLAY_GAIN: f32 = 0.16;
/// Presentation gain on the normalized crease: the fold's form is the
/// measurement, the tilt is how strongly the image shows it.
const CREASE_GAIN: f32 = 0.5;
/// Presentation gain and tint for the terrain's dust form.
const DUST_GAIN: f32 = 0.35;
/// The surface-relief projection: the height relation's gradient tilts the
/// normal; its low cells darken the crevice.
const RELIEF_GAIN: f32 = 0.5;
const CAVITY_GAIN: f32 = 0.12;
// The form's height is a colour boundary too: grain and pores read as tone,
// not only as a tilt. One law, every material.
const RELIEF_TINT_GAIN: f32 = 0.28;

/// Ambient occlusion is a *visibility*, not a tint. Applied to albedo at full
/// strength it double-counts the field's own occlusion and reads as dirt in
/// every crevice. Blend it toward open, so a cavity darkens without staining.
const AO_BLEND: f32 = 0.75;
fn soften_ao(ao: f32) -> f32 {
    return mix(1.0, clamp(ao, 0.0, 1.0), AO_BLEND);
}
const DUST_TINT: vec3<f32> = vec3<f32>(0.62, 0.56, 0.44);
/// Display exposure before the filmic curve. The field values are linear; the
/// curve is presentation, not transport. The camera uniform carries the
/// scene's exposure so authored exteriors and dim rooms share one curve.

const DIRECT_GAIN: f32 = 1.0;
const DIELECTRIC_F0: f32 = 0.04;
// Near the focal plane the ideal ball-lens gain diverges; the finite light
// disk supplies the soft edge, and the clamp keeps the sample stable.
const CAUSTIC_EDGE: f32 = 0.35;
const TRANSMISSIVE_OPAQUE: f32 = 0.999;
const MIN_LIGHT_RADIUS: f32 = 0.05;
const SHADOW_EPSILON: f32 = 0.05;
const SURFACE_EPSILON: f32 = 0.02;
const GLASS_EPSILON: f32 = 0.01;
/// The smaller Fresnel lobe below this energy is a display-invisible trace.
/// It is an energy threshold, not a material or object switch.
const GLASS_LOBE_CUTOFF: f32 = 0.08;
/// At grazing incidence the transmitted terrain is a tint under a dominant
/// reflection; below this lobe it is skipped. A named LOD, falsified by the
/// pool's A/B and capture.
const GLASS_GRAZING_CUTOFF: f32 = 1.0;
const MIN_MARCH_STEP: f32 = 0.01;
const MAX_GLASS_BOUNCES: u32 = 3;
const SPHERE_MARCH_STEPS: u32 = 24;
const SPHERE_EXIT_STEPS: u32 = 64;
const SPHERE_EXIT_STEP: f32 = 0.04;
const BISECTION_STEPS: u32 = 6;
const OPTICAL_STEPS: u32 = 24;
// Mirror of room.rs: sixteen 16^3 charts in a 4x4 atlas of 64x64x16.
const MAX_FIELD_CHARTS: u32 = 16u;
const FIELD_CHART: u32 = 16u;
const FIELD_SLOTS_X: u32 = 4u;
const FIELD_ATLAS: vec3<f32> = vec3<f32>(64.0, 64.0, 16.0);
const FIELD_INDEX: vec3<f32> = vec3<f32>(32.0, 16.0, 32.0);
// Mirrors room::CHART_EDGE_MARGIN; the CPU seam fixture asserts this string.
const FIELD_EDGE: f32 = 0.12;
const SCATTER_STEPS: u32 = 24;
const SCATTER_SECONDARY_STEPS: u32 = 10;
const SCATTER_PHASE: f32 = 1.0 / (4.0 * 3.14159265);
/// The sun is a distant disc; a local medium sees the sky's in-scattered
/// radiance, not the direct beam. One calibration for every outdoor page.
const SUN_SCATTER_GAIN: f32 = 6.0;
// Mirrors field_scene::SECTION_PRIMITIVE_*; the primitive is the local field
// law an implicit section samples, not an object type.
const SECTION_PRIMITIVE_MASK: u32 = 0xF00u;
const SECTION_PRIMITIVE_SPHERE: u32 = 0x100u;
// The synthetic material array is 256 entries; the procedural encoding is the
// array's length, not an arbitrary smaller cap. A dynamic section appends its
// material after the observed level's slots.
const SYNTH_MATERIALS: u32 = 256u;

fn hash21(p: vec2<f32>) -> f32 {
    var v = fract(p * vec2<f32>(123.34, 456.21));
    v += dot(v, v + 45.32);
    return fract(v.x * v.y);
}

/// Smooth value noise: the worn edges and clay mottle must interpolate, not
/// step in hash cells. Perlin-style smoothstep weights, two hashes per axis.
fn value_noise2(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = hash21(i);
    let b = hash21(i + vec2<f32>(1.0, 0.0));
    let c = hash21(i + vec2<f32>(0.0, 1.0));
    let d = hash21(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

fn hash31(p: vec3<f32>) -> f32 {
    var q = fract(p * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

/// 3-D value noise: the measured grain is isotropic, so it must not align to a
/// wall's axes. Trilinear smoothstep weights, eight hashes.
fn value_noise3(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let c000 = hash31(i + vec3<f32>(0.0, 0.0, 0.0));
    let c100 = hash31(i + vec3<f32>(1.0, 0.0, 0.0));
    let c010 = hash31(i + vec3<f32>(0.0, 1.0, 0.0));
    let c110 = hash31(i + vec3<f32>(1.0, 1.0, 0.0));
    let c001 = hash31(i + vec3<f32>(0.0, 0.0, 1.0));
    let c101 = hash31(i + vec3<f32>(1.0, 0.0, 1.0));
    let c011 = hash31(i + vec3<f32>(0.0, 1.0, 1.0));
    let c111 = hash31(i + vec3<f32>(1.0, 1.0, 1.0));
    let x0 = mix(mix(c000, c100, u.x), mix(c010, c110, u.x), u.y);
    let x1 = mix(mix(c001, c101, u.x), mix(c011, c111, u.x), u.y);
    return mix(x0, x1, u.z);
}

fn room_aperture(p: vec3<f32>) -> bool {
    let count = u32(camera.field_params.w);
    if (count <= 1u) {
        return false;
    }
    let n = min(count - 1u, 8u);
    for (var i = 0u; i < n; i = i + 1u) {
        let portal = portals[i];
        let axis = u32(portal.max.w);
        if (portal.min.w <= 0.0 || abs(p[axis] - portal.min[axis]) > 0.06) {
            continue;
        }
        let ta = select(0u, 2u, axis == 0u);
        let tb = select(1u, 2u, axis == 1u);
        let open_min = portal.min[ta]
            + (1.0 - clamp(portal.min.w, 0.0, 1.0))
                * (portal.max[ta] - portal.min[ta]);
        if (p[ta] >= open_min && p[ta] <= portal.max[ta]
            && p[tb] >= portal.min[tb] && p[tb] <= portal.max[tb]) {
            return true;
        }
    }
    return false;
}

fn observed_aabb(min_p: vec3<f32>, max_p: vec3<f32>, ro: vec3<f32>, inv: vec3<f32>, tmax: f32) -> bool {
    let t0 = (min_p - ro) * inv;
    let t1 = (max_p - ro) * inv;
    let lo = min(t0, t1);
    let hi = max(t0, t1);
    let near = max(max(lo.x, lo.y), max(lo.z, 0.0));
    let far = min(min(hi.x, hi.y), min(hi.z, tmax));
    return far >= near;
}


/// The nearest observed hit within `(*hit).t`. The Hit is updated in place: a
/// triangle test runs tens of times per ray, and copying the whole record in
/// and out for every test is pure overhead.
fn observed_intersect(hit: ptr<function, Hit>, tri: ObservedTri, ro: vec3<f32>, rd: vec3<f32>) {
    if (holon_params.gi.w != 0u && tri.normal.w > -4100.0) {
        return;
    }
    // A sky surface is a boundary to the sky, not a black wall.
    if (tri.p1.w > 0.5) {
        return;
    }
    let e1 = tri.p1.xyz - tri.p0.xyz;
    let e2 = tri.p2.xyz - tri.p0.xyz;
    let pvec = cross(rd, e2);
    let det = dot(e1, pvec);
    if (abs(det) < 1.0e-7) {
        return;
    }
    let inv_det = 1.0 / det;
    let tvec = ro - tri.p0.xyz;
    let u = dot(tvec, pvec) * inv_det;
    if (u < -1.0e-7 || u > 1.0000001) {
        return;
    }
    let qvec = cross(tvec, e1);
    let v = dot(rd, qvec) * inv_det;
    if (v < -1.0e-7 || u + v > 1.0000001) {
        return;
    }
    let t = dot(e2, qvec) * inv_det;
    if (t <= 1.0e-4 || t >= (*hit).t) {
        return;
    }
    let w = 1.0 - u - v;
    var normal = tri.normal.xyz;
    if (tri.corner0.w != 0.0) {
        let blended = w * tri.corner0.xyz
            + u * tri.corner1.xyz
            + v * tri.corner2.xyz;
        if (dot(blended, blended) > 1.0e-12) {
            normal = normalize(blended);
        }
    }
    let is_arch_tri = tri.normal.w <= -4100.0;
    if (is_arch_tri) {
        // Exact continuous architecture primitives are two-sided; face the
        // shading normal toward the ray (keeps floor/ceiling up/down roles).
        if (dot(rd, normal) > 0.0) {
            normal = -normal;
        }
    } else if (dot(rd, normal) > 0.02) {
        // A video-derived leaf is one-sided evidence: the footage observed its
        // front face only.
        return;
    }
    (*hit).valid = true;
    (*hit).t = t;
    (*hit).p = ro + rd * t;
    (*hit).n = normal;
    (*hit).kind = 9u;
    (*hit).color = tri.albedo.rgb;
    (*hit).water = tri.p0.w;
    (*hit).page = 0xFFFFFFFFu;
    if (tri.p2.w >= 0.0) {
        (*hit).page = u32(tri.p2.w);
    }
    if (is_arch_tri) {
        (*hit).page = 0xFFFFFFFEu;
    }
    // `tex` carries the observed material index; `material_tiles` resolves it
    // to a resident atlas tile, so eviction rewrites only that map.
    (*hit).tex = 0xFFFFFFFFu;
    (*hit).synth = 0xFFFFFFFFu;
    if (tri.normal.w >= 0.0) {
        (*hit).tex = u32(tri.normal.w);
    } else if (tri.normal.w <= -2.0) {
        (*hit).synth = u32(-tri.normal.w - 2.0);
    }
    (*hit).arch_role = select(0u, u32(-tri.normal.w - 4100.0), is_arch_tri);
    (*hit).emission = tri.albedo.w;
    if (is_arch_tri) {
        (*hit).glass = 0u;
        (*hit).thin = 0.0;
    } else {
        (*hit).glass = select(0u, 1u, tri.p2.w <= -1.5);
        (*hit).thin = select(0.0, -tri.p2.w - 2.0, tri.p2.w <= -1.5);
    }
    (*hit).lm_uv = vec2<f32>(
        w * tri.uv0.x + u * tri.uv1.x + v * tri.uv2.x,
        w * tri.uv0.y + u * tri.uv1.y + v * tri.uv2.y,
    );
    (*hit).tex_uv = vec2<f32>(
        w * tri.uv0.z + u * tri.uv1.z + v * tri.uv2.z,
        w * tri.uv0.w + u * tri.uv1.w + v * tri.uv2.w,
    );
    // The dynamic section carries the one form's crease direction in its
    // first uv pair. Static geometry keeps that pair as its lightmap uv; the
    // exact architecture carrier stores measured form scale there instead.
    if (tri.p2.w < 0.0 && !is_arch_tri) {
        (*hit).crease = vec3<f32>(
            w * tri.uv0.x + u * tri.uv1.x + v * tri.uv2.x,
            w * tri.uv0.y + u * tri.uv1.y + v * tri.uv2.y,
            0.0,
        );
    }
}

struct ShadowHit {
    valid: bool,
    t: f32,
    p: vec3<f32>,
    glass: u32,
    emission: f32,
};

/// The shadow ray's intersection: the same triangle test and the same t/p as
/// `observed_intersect`, but only the four fields occlusion reads. The whole
/// 176-byte `ObservedTri` is never copied through the call.
fn observed_intersect_shadow(
    hit: ptr<function, ShadowHit>,
    index: u32,
    ro: vec3<f32>,
    rd: vec3<f32>,
) {
    let p0 = observed_tris[index].p0;
    let p1 = observed_tris[index].p1;
    let p2 = observed_tris[index].p2;
    // A hidden observed leaf is withheld from direct view and from shadow /
    // occlusion transport too: it is fit evidence, not a static occluder.
    if (holon_params.gi.w != 0u && observed_tris[index].normal.w > -4100.0) {
        return;
    }
    if (p1.w > 0.5) {
        return;
    }
    let e1 = p1.xyz - p0.xyz;
    let e2 = p2.xyz - p0.xyz;
    let pvec = cross(rd, e2);
    let det = dot(e1, pvec);
    if (abs(det) < 1.0e-7) {
        return;
    }
    let inv_det = 1.0 / det;
    let tvec = ro - p0.xyz;
    let u = dot(tvec, pvec) * inv_det;
    if (u < -1.0e-7 || u > 1.0000001) {
        return;
    }
    let qvec = cross(tvec, e1);
    let v = dot(rd, qvec) * inv_det;
    if (v < -1.0e-7 || u + v > 1.0000001) {
        return;
    }
    let t = dot(e2, qvec) * inv_det;
    if (t <= 1.0e-4 || t >= (*hit).t) {
        return;
    }
    (*hit).valid = true;
    (*hit).t = t;
    (*hit).p = ro + rd * t;
    let is_arch_shadow = observed_tris[index].normal.w <= -4100.0;
    (*hit).glass = select(0u, 1u, p2.w <= -1.5 && !is_arch_shadow);
    (*hit).emission = observed_tris[index].albedo.w;
}

/// The observed BVH's closest hit for a shadow ray. The traversal is the one
/// `trace_observed` walks; only the per-triangle work is lean.
fn trace_observed_shadow(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> ShadowHit {
    var hit: ShadowHit;
    hit.valid = false;
    hit.t = tmax;
    hit.p = ro;
    hit.glass = 0u;
    hit.emission = 0.0;
    let triangle_count = u32(camera.level_params.y);
    let node_count = u32(camera.level_params.z);
    if (triangle_count == 0u || node_count == 0u) {
        return hit;
    }
    let inv = 1.0 / (rd + vec3<f32>(1.0e-9));
    var stack: array<u32, 32>;
    var top = 0u;
    // Leaf pages are skipped when the observed leaf is hidden (`gi.w`);
    // exact architecture keeps its own BVH root and still shadows.
    if (holon_params.gi.w == 0u) {
        let paged = page_bvh.count > 0u;
        let slot_count = select(1u, page_bvh.count, paged);
        for (var slot = 0u; slot < slot_count; slot = slot + 1u) {
            let tri_base = select(0u, page_bvh.tri_base[slot], paged);
            stack[0] = select(0u, page_bvh.roots[slot], paged);
            top = 1u;
            while (top > 0u) {
                top = top - 1u;
                let node = observed_nodes[stack[top]];
                if (!observed_aabb(node.min.xyz, node.max.xyz, ro, inv, hit.t)) {
                    continue;
                }
                if (node.count > 0u) {
                    let start = node.first;
                    for (var i = 0u; i < node.count; i = i + 1u) {
                        let index = tri_base + start + i;
                        if (index >= triangle_count) {
                            break;
                        }
                        observed_intersect_shadow(&hit, index, ro, rd);
                    }
                } else {
                    if (top + 2u > 31u) {
                        break;
                    }
                    stack[top] = node.right;
                    stack[top + 1u] = node.first;
                    top = top + 2u;
                }
            }
        }
    }
    if (camera.arch_bvh.w != 0u) {
        let tri_base = camera.arch_bvh.y;
        stack[0] = camera.arch_bvh.x;
        top = 1u;
        while (top > 0u) {
            top = top - 1u;
            let node = observed_nodes[stack[top]];
            if (!observed_aabb(node.min.xyz, node.max.xyz, ro, inv, hit.t)) {
                continue;
            }
            if (node.count > 0u) {
                let start = node.first;
                for (var i = 0u; i < node.count; i = i + 1u) {
                    let index = tri_base + start + i;
                    if (index >= triangle_count) {
                        break;
                    }
                    observed_intersect_shadow(&hit, index, ro, rd);
                }
            } else {
                if (top + 2u > 31u) {
                    break;
                }
                stack[top] = node.right;
                stack[top + 1u] = node.first;
                top = top + 2u;
            }
        }
    }
    return hit;
}

/// Exact-architecture-only shadow query for short-range contact visibility.
/// It never traverses observed leaf pages, so contact AO measures the visible
/// architecture support and cannot pick up hidden fit evidence.
fn trace_architecture_shadow(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> ShadowHit {
    var hit: ShadowHit;
    hit.valid = false;
    hit.t = tmax;
    hit.p = ro;
    hit.glass = 0u;
    hit.emission = 0.0;
    let triangle_count = u32(camera.level_params.y);
    let node_count = u32(camera.level_params.z);
    if (camera.arch_bvh.w == 0u || triangle_count == 0u || node_count == 0u) {
        return hit;
    }
    let inv = 1.0 / (rd + vec3<f32>(1.0e-9));
    var stack: array<u32, 32>;
    stack[0] = camera.arch_bvh.x;
    var top = 1u;
    let tri_base = camera.arch_bvh.y;
    while (top > 0u) {
        top = top - 1u;
        let node = observed_nodes[stack[top]];
        if (!observed_aabb(node.min.xyz, node.max.xyz, ro, inv, hit.t)) {
            continue;
        }
        if (node.count > 0u) {
            let start = node.first;
            for (var i = 0u; i < node.count; i = i + 1u) {
                let index = tri_base + start + i;
                if (index >= triangle_count) {
                    break;
                }
                observed_intersect_shadow(&hit, index, ro, rd);
            }
        } else {
            if (top + 2u > 31u) {
                break;
            }
            stack[top] = node.right;
            stack[top + 1u] = node.first;
            top = top + 2u;
        }
    }
    return hit;
}

fn empty_hit(tmax: f32) -> Hit {
    var hit: Hit;
    hit.valid = false;
    hit.t = tmax;
    hit.p = vec3<f32>(0.0);
    hit.n = vec3<f32>(0.0, 0.0, 1.0);
    hit.kind = 9u;
    hit.panel = 0u;
    hit.sphere = 0xFFFFFFFFu;
    hit.uv = vec2<f32>(0.0);
    hit.color = vec3<f32>(0.0);
    hit.page = 0xFFFFFFFFu;
    hit.lm_uv = vec2<f32>(0.0);
    hit.water = 0.0;
    hit.crease = vec3<f32>(0.0);
    hit.thin = 0.0;
    hit.tex = 0xFFFFFFFFu;
    hit.tex_uv = vec2<f32>(0.0);
    hit.synth = 0xFFFFFFFFu;
    hit.arch_role = 0u;
    hit.emission = 0.0;
    hit.base = 0u;
    hit.glass = 0u;
    hit.ao = 1.0;
    hit.roughness = -1.0;
    hit.metallic = 0.0;
    return hit;
}

/// Exact distance to a tapered rounded cone from `a` (radius `r1`) to `b`
/// (radius `r2`). Handles spheres (`a == b`), uniform capsules (`r1 == r2`),
/// tapered limbs, flared helmets, and sharp horns through one law.
fn sd_round_cone(p: vec3<f32>, a: vec3<f32>, b: vec3<f32>, r1: f32, r2: f32) -> f32 {
    let ba = b - a;
    let l2 = dot(ba, ba);
    if (l2 < 1.0e-8) {
        return length(p - a) - max(r1, r2);
    }
    let rr = r1 - r2;
    let a2 = l2 - rr * rr;
    let il2 = 1.0 / l2;
    let pa = p - a;
    let y = dot(pa, ba);
    let z = y - l2;
    let x_vec = pa * l2 - ba * y;
    let x2 = dot(x_vec, x_vec);
    let y2 = y * y * l2;
    let z2 = z * z * l2;
    let k = sign(rr) * rr * rr * x2;
    if (sign(z) * a2 * z2 > k) {
        return sqrt(x2 + z2) * il2 - r2;
    }
    if (sign(y) * a2 * y2 < k) {
        return sqrt(x2 + y2) * il2 - r1;
    }
    return (sqrt(max(x2 * a2 * il2, 0.0)) + y * rr) * il2 - r1;
}

/// Three self-similar octaves of 3-D gyroid interference: enfolded holographic
/// surface detail across body, part, and micro scales with zero UV seams.
fn holon_gyroid(p: vec3<f32>) -> f32 {
    return dot(sin(p), cos(p.yzx));
}

fn holon_relief(p: vec3<f32>) -> f32 {
    return 0.55 * holon_gyroid(p * 14.0)
        + 0.30 * holon_gyroid(p * 29.0)
        + 0.15 * holon_gyroid(p * 61.0);
}

/// Exact front-surface ray-capsule intersection (replaces the old centerline
/// plane hit so rigid capsules carry true 3-D curvature and front normals).
fn implicit_capsule_hit(
    ro: vec3<f32>,
    rd: vec3<f32>,
    tmax: f32,
    capsule: Capsule,
) -> Hit {
    var hit = empty_hit(tmax);
    let pa = capsule.a.xyz;
    let pb = capsule.b.xyz;
    let r1 = capsule.a.w;
    let r2 = select(r1, capsule.b.w, capsule.b.w > 0.0);
    let ba = pb - pa;
    let baba = dot(ba, ba);
    if (abs(r1 - r2) < 1.0e-4) {
        let oa = ro - pa;
        let bard = dot(ba, rd);
        let baoa = dot(ba, oa);
        let rdoa = dot(rd, oa);
        let oaoa = dot(oa, oa);
        let a_q = baba - bard * bard;
        let b_q = baba * rdoa - baoa * bard;
        let c_q = baba * oaoa - baoa * baoa - r1 * r1 * baba;
        let h_q = b_q * b_q - a_q * c_q;
        if (h_q >= 0.0) {
            let t = (-b_q - sqrt(h_q)) / max(a_q, 1.0e-9);
            let y = baoa + t * bard;
            if (y > 0.0 && y < baba && t > 0.02 && t < hit.t) {
                hit.valid = true;
                hit.t = t;
                hit.p = ro + rd * t;
                let s = clamp(y / max(baba, 1.0e-9), 0.0, 1.0);
                let radial = hit.p - (pa + ba * s);
                hit.n = select(-rd, normalize(radial), length(radial) > 1.0e-6);
            }
            // Endpoint sphere caps: true front surface t_cap = -b - sqrt(disc).
            let oc = select(ro - pb, oa, y <= 0.0);
            let center = select(pb, pa, y <= 0.0);
            let bc = dot(rd, oc);
            let cc = dot(oc, oc) - r1 * r1;
            let hc = bc * bc - cc;
            if (hc >= 0.0) {
                let tc = -bc - sqrt(hc);
                if (tc > 0.02 && tc < hit.t) {
                    hit.valid = true;
                    hit.t = tc;
                    hit.p = ro + rd * tc;
                    let radial = hit.p - center;
                    hit.n = select(-rd, normalize(radial), length(radial) > 1.0e-6);
                }
            }
        }
    } else {
        // Tapered rigid cone: bounding sphere + 12-step sphere trace.
        let center = 0.5 * (pa + pb);
        let bound = 0.5 * sqrt(baba) + max(r1, r2) + 0.01;
        let oc = ro - center;
        let b_s = dot(oc, rd);
        let c_s = dot(oc, oc) - bound * bound;
        let disc = b_s * b_s - c_s;
        if (disc >= 0.0) {
            let root = sqrt(disc);
            var t = max(-b_s - root, 0.02);
            let limit = min(-b_s + root, hit.t);
            for (var step = 0u; step < 14u; step = step + 1u) {
                if (t >= limit) {
                    break;
                }
                let p = ro + rd * t;
                let d = sd_round_cone(p, pa, pb, r1, r2);
                if (d < 0.0015) {
                    hit.valid = true;
                    hit.t = t;
                    hit.p = p;
                    let e = 0.003;
                    let gx = sd_round_cone(p + vec3<f32>(e, 0.0, 0.0), pa, pb, r1, r2)
                        - sd_round_cone(p - vec3<f32>(e, 0.0, 0.0), pa, pb, r1, r2);
                    let gy = sd_round_cone(p + vec3<f32>(0.0, e, 0.0), pa, pb, r1, r2)
                        - sd_round_cone(p - vec3<f32>(0.0, e, 0.0), pa, pb, r1, r2);
                    let gz = sd_round_cone(p + vec3<f32>(0.0, 0.0, e), pa, pb, r1, r2)
                        - sd_round_cone(p - vec3<f32>(0.0, 0.0, e), pa, pb, r1, r2);
                    hit.n = normalize(vec3<f32>(gx, gy, gz));
                    break;
                }
                t += d;
            }
        }
    }
    if (hit.valid) {
        hit.kind = 6u;
        hit.color = capsule.color.rgb;
        hit.emission = capsule.color.w;
        hit.metallic = clamp(capsule.form.z, 0.0, 1.0);
        if (capsule.form.w > 0.0) {
            hit.roughness = clamp(capsule.form.w, 0.05, 1.0);
        }
    }
    return hit;
}

/// Evaluate the signed distance of one Holographic Field Body (`form.x != 0`):
/// tapered cones superposed by polynomial `smin`, negative cavity carves by
/// `smax`, and multi-octave 3-D gyroid holographic relief (`form.y`).
fn holon_field_dist(p: vec3<f32>, base: u32, count: u32) -> f32 {
    var d = 1.0e5;
    var relief = 0.0;
    for (var i = 0u; i < count; i = i + 1u) {
        let c = capsules[base + i];
        let k = c.form.x;
        if (k == 0.0) {
            continue;
        }
        let r1 = c.a.w;
        let r2 = select(r1, c.b.w, c.b.w > 0.0);
        let dc = sd_round_cone(p, c.a.xyz, c.b.xyz, r1, r2);
        // A fillet is a relation of the parts it joins, not an absolute metre: a
        // blend wider than half the smaller radius swallows the part whole. The
        // masses still merge smoothly; a helmet, an eye or a hand keeps its own
        // boundary, because its radius sets the most it can be rounded by.
        let kf = k;
        if (kf > 0.0) {
            let h = clamp(0.5 + 0.5 * (d - dc) / kf, 0.0, 1.0);
            d = mix(d, dc, h) - kf * h * (1.0 - h);
            relief = mix(relief, c.form.y, h);
        } else if (kf < 0.0) {
            // Negative `blend` carves a smooth hollow (eye sockets, visors, jaws).
            let kc = -kf;
            let h = clamp(0.5 - 0.5 * (d + dc) / kc, 0.0, 1.0);
            d = mix(d, -dc, h) + kc * h * (1.0 - h);
        } else {
            // Zero is a distinction, not a carve: two identities meet at a hard
            // boundary. The carve branch would divide by zero here.
            d = min(d, dc);
        }
    }
    if (relief > 1.0e-5) {
        d += relief * holon_relief(p);
    }
    return d;
}

struct HolonMaterial {
    albedo: vec3<f32>,
    emission: f32,
    metallic: f32,
    roughness: f32,
};

/// Material superposition at the hit point, sharing the exact same `smin`
/// weights as `holon_field_dist` so transitions across skin/cloth/armor match
/// the field envelope.
fn holon_field_material(p: vec3<f32>, base: u32, count: u32) -> HolonMaterial {
    var d = 1.0e5;
    var mat = HolonMaterial(vec3<f32>(0.4), 0.0, 0.0, 0.55);
    for (var i = 0u; i < count; i = i + 1u) {
        let c = capsules[base + i];
        let k = c.form.x;
        if (k == 0.0) {
            continue;
        }
        let r1 = c.a.w;
        let r2 = select(r1, c.b.w, c.b.w > 0.0);
        let dc = sd_round_cone(p, c.a.xyz, c.b.xyz, r1, r2);
        let rough = select(0.55, clamp(c.form.w, 0.05, 1.0), c.form.w > 0.0);
        // The same fillet law as the distance field, and the same weight: material
        // and boundary are two faces of one superposition.
        let kf = k;
        if (kf > 0.0) {
            let h = clamp(0.5 + 0.5 * (d - dc) / kf, 0.0, 1.0);
            d = mix(d, dc, h) - kf * h * (1.0 - h);
            mat.albedo = mix(mat.albedo, c.color.rgb, h);
            mat.emission = mix(mat.emission, c.color.w, h);
            mat.metallic = mix(mat.metallic, clamp(c.form.z, 0.0, 1.0), h);
            mat.roughness = mix(mat.roughness, rough, h);
        } else if (kf < 0.0) {
            let kc = -kf;
            let h = clamp(0.5 - 0.5 * (d + dc) / kc, 0.0, 1.0);
            d = mix(d, -dc, h) + kc * h * (1.0 - h);
            // Carved interior takes the carve's dark tint cleanly.
            mat.albedo = mix(mat.albedo, c.color.rgb, h * 0.92);
            mat.roughness = mix(mat.roughness, 0.90, h);
        } else if (dc < d) {
            // A distinction: the nearer identity owns the surface, and its
            // material owns the colour at exactly that boundary.
            d = dc;
            mat.albedo = c.color.rgb;
            mat.emission = c.color.w;
            mat.metallic = clamp(c.form.z, 0.0, 1.0);
            mat.roughness = rough;
        }
    }
    // A fabric page in world space: the same law the level's observed pages use,
    // without UVs. Cloth is chosen by the optics the part carries (a dielectric
    // with high roughness), and the pattern is band-limited by the pixel
    // footprint, so a 9 mm thread is drawn where the eye can resolve it and fades
    // to its mean where it cannot. Scale without a mip chain, aliasing without a
    // blur: one field, many resolutions.
    // The same rule the room uses, with the class the part's optics select.
    let family = select(select(1u, 2u, mat.metallic > 0.60), 0u, mat.metallic < 0.12 && mat.roughness < 0.55);
    mat.albedo = material_micro(p, family, mat.albedo);
    if (family == 1u) {
        mat.roughness = clamp(mat.roughness + 0.10, 0.05, 1.0);
    }
    // Enfolded micro-tonal variation coupled to the same 3-D gyroid relief
    // field: ridges catch slightly more light, troughs hold grime/shadow.
    let micro = clamp(holon_relief(p) * 0.14, -0.18, 0.18);
    mat.albedo = clamp(mat.albedo * (1.0 + micro), vec3<f32>(0.0), vec3<f32>(1.0));
    return mat;
}

/// Ray-march a tight-AABB-culled Holographic Field Body: 36-step sphere trace,
/// 4-tap tetrahedron gradient normal, and 3-tap self-field cavity AO.
fn trace_holon_field(
    ro: vec3<f32>,
    rd: vec3<f32>,
    tmax: f32,
    base: u32,
    count: u32,
) -> Hit {
    var hit = empty_hit(tmax);
    var bmin = vec3<f32>(1.0e9);
    var bmax = vec3<f32>(-1.0e9);
    var has_field = false;
    for (var i = 0u; i < count; i = i + 1u) {
        let c = capsules[base + i];
        if (c.form.x <= 0.0) {
            continue;
        }
        has_field = true;
        let pad = max(c.a.w, c.b.w) + c.form.x * 0.5 + c.form.y * 2.0 + 0.02;
        bmin = min(bmin, min(c.a.xyz, c.b.xyz) - vec3<f32>(pad));
        bmax = max(bmax, max(c.a.xyz, c.b.xyz) + vec3<f32>(pad));
    }
    if (!has_field) {
        return hit;
    }
    // Single tight AABB slab test: rays outside the body pay ~6 ALU ops.
    let inv_rd = vec3<f32>(
        select(1.0e9, 1.0 / rd.x, abs(rd.x) > 1.0e-7),
        select(1.0e9, 1.0 / rd.y, abs(rd.y) > 1.0e-7),
        select(1.0e9, 1.0 / rd.z, abs(rd.z) > 1.0e-7),
    );
    let t0s = (bmin - ro) * inv_rd;
    let t1s = (bmax - ro) * inv_rd;
    let tsmaller = min(t0s, t1s);
    let tbigger = max(t0s, t1s);
    let t_enter = max(max(tsmaller.x, max(tsmaller.y, tsmaller.z)), 0.02);
    let t_exit = min(min(tbigger.x, min(tbigger.y, tbigger.z)), tmax);
    if (t_exit <= t_enter) {
        return hit;
    }
    var t = t_enter;
    for (var step = 0u; step < 36u; step = step + 1u) {
        if (t >= t_exit) {
            break;
        }
        let p = ro + rd * t;
        let d = holon_field_dist(p, base, count);
        if (d < 0.0018) {
            hit.valid = true;
            hit.t = t;
            hit.p = p;
            // 4-tap tetrahedron gradient for exact continuous normal.
            let e = 0.003;
            let k0 = vec3<f32>(1.0, -1.0, -1.0);
            let k1 = vec3<f32>(-1.0, -1.0, 1.0);
            let k2 = vec3<f32>(-1.0, 1.0, -1.0);
            let k3 = vec3<f32>(1.0, 1.0, 1.0);
            let n = normalize(
                k0 * holon_field_dist(p + k0 * e, base, count)
                    + k1 * holon_field_dist(p + k1 * e, base, count)
                    + k2 * holon_field_dist(p + k2 * e, base, count)
                    + k3 * holon_field_dist(p + k3 * e, base, count),
            );
            let mat = holon_field_material(p, base, count);
            // A material is its response. Colour alone cannot make cloth: the
            // albedo is dark and the light is flat, so the weave lives in the
            // normal -- a tangential perturbation at the weave's own scale,
            // chosen by the optics the part carries.
            var nn = n;
            if (mat.metallic < 0.12 && mat.roughness > 0.55) {
                // Cloth at two metres is folds, not threads: a 4 cm weave is at
                // the pixel's own scale and averages away. The drape is 10-20 cm
                // and the weave rides on it at a tenth of the amplitude.
                let drape = vec3<f32>(
                    sin(p.y * 26.0 + p.z * 9.0),
                    sin(p.x * 21.0 + p.z * 7.0),
                    sin((p.x + p.y) * 17.0),
                );
                let weave = vec3<f32>(
                    sin(p.y * 120.0),
                    sin(p.x * 120.0),
                    sin((p.x + p.y) * 90.0),
                );
                let wave = drape + 0.22 * weave;
                nn = normalize(nn + 0.45 * (wave - dot(wave, nn) * nn));
            } else if (mat.metallic > 0.60) {
                let brush = vec3<f32>(0.0, value_noise2(vec2<f32>(p.x * 40.0, p.z * 700.0)) - 0.5, 0.0);
                nn = normalize(nn + 0.12 * (brush - dot(brush, nn) * nn));
            }
            hit.n = nn;
            hit.kind = 6u;
            hit.color = mat.albedo;
            hit.emission = mat.emission;
            hit.metallic = mat.metallic;
            hit.roughness = mat.roughness;
            // 3-tap self-field cavity ambient occlusion: darkens carved eye
            // sockets, helmet undercuts, jawlines, and armor creases.
            let ao1 = clamp(holon_field_dist(p + n * 0.032, base, count) / 0.032, 0.0, 1.0);
            let ao2 = clamp(holon_field_dist(p + n * 0.085, base, count) / 0.085, 0.0, 1.0);
            let ao3 = clamp(holon_field_dist(p + n * 0.180, base, count) / 0.180, 0.0, 1.0);
            hit.ao = clamp(0.24 + 0.76 * (0.45 * ao1 + 0.35 * ao2 + 0.20 * ao3), 0.45, 1.0);
            return hit;
        }
        t += max(d * 0.85, 0.002);
    }
    return hit;
}

fn trace_implicit_rigid(
    ro: vec3<f32>,
    rd: vec3<f32>,
    tmax: f32,
    base: u32,
    count: u32,
) -> Hit {
    var hit = empty_hit(tmax);
    for (var i = 0u; i < count; i = i + 1u) {
        let c = capsules[base + i];
        let candidate = implicit_capsule_hit(ro, rd, hit.t, c);
        if (candidate.valid) {
            hit = candidate;
        }
    }
    return hit;
}

fn trace_implicit(
    ro: vec3<f32>,
    rd: vec3<f32>,
    tmax: f32,
    base: u32,
    count: u32,
) -> Hit {
    var hit = empty_hit(tmax);
    var has_field = false;
    for (var i = 0u; i < count; i = i + 1u) {
        let c = capsules[base + i];
        if (c.form.x != 0.0) {
            has_field = true;
            continue;
        }
        let candidate = implicit_capsule_hit(ro, rd, hit.t, c);
        if (candidate.valid) {
            hit = candidate;
        }
    }
    if (has_field) {
        let field_hit = trace_holon_field(ro, rd, hit.t, base, count);
        if (field_hit.valid && field_hit.t < hit.t) {
            hit = field_hit;
        }
    }
    return hit;
}

// A sphere is the second implicit primitive: the same section range, the same
// boundary query, a radial field instead of a capsule field. Transmissive
// spheres are the material/glass projection of the same record; they shade
// through that path, not this opaque boundary.
fn trace_sphere(
    ro: vec3<f32>,
    rd: vec3<f32>,
    tmax: f32,
    base: u32,
    count: u32,
) -> Hit {
    var hit = empty_hit(tmax);
    for (var i = 0u; i < count; i = i + 1u) {
        let sphere = spheres[base + i];
        let t = sphere_entry(ro, rd, hit.t, sphere);
        if (t <= 0.0 || t >= hit.t) {
            continue;
        }
        hit.valid = true;
        hit.t = t;
        hit.p = ro + rd * t;
        hit.n = sphere_normal(hit.p, sphere);
        hit.sphere = base + i;
        // A transmissive sphere is the same section, shaded through the glass
        // path. The opaque path would otherwise hide it from the primary ray.
        hit.kind = select(6u, 7u, sphere.medium.x > 0.0);
        hit.color = sphere.albedo_emission.rgb;
        hit.emission = sphere.albedo_emission.w;
    }
    return hit;
}

fn trace_observed(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> Hit {
    var hit: Hit;
    hit.valid = false;
    hit.t = tmax;
    hit.p = ro;
    hit.n = vec3<f32>(0.0, 0.0, 1.0);
    hit.kind = 9u;
    hit.panel = 0u;
    hit.sphere = 0u;
    hit.uv = vec2<f32>(0.0);
    hit.color = vec3<f32>(0.0);
    hit.page = 0xFFFFFFFFu;
    hit.lm_uv = vec2<f32>(0.0);
    hit.water = 0.0;
    hit.thin = 0.0;
    hit.tex = 0xFFFFFFFFu;
    hit.tex_uv = vec2<f32>(0.0);
    hit.synth = 0xFFFFFFFFu;
    hit.arch_role = 0u;
    hit.emission = 0.0;
    hit.base = 0u;
    hit.glass = 0u;
    let triangle_count = u32(camera.level_params.y);
    let node_count = u32(camera.level_params.z);
    if (triangle_count == 0u || node_count == 0u) {
        return hit;
    }
    let inv = 1.0 / (rd + vec3<f32>(1.0e-9));
    // The frontier of a median-split tree. MAX_OBSERVED_TRIS / BVH_LEAF_SIZE is
    // 175k leaves, so the deepest tree is 19 levels and 32 entries always hold
    // it. 64 entries spilled to local memory and cost ~3 ms per frame.
    var stack: array<u32, 32>;
    var top = 0u;
    if (holon_params.gi.w == 0u) {
        let paged = page_bvh.count > 0u;
        let slot_count = select(1u, page_bvh.count, paged);
        for (var slot = 0u; slot < slot_count; slot = slot + 1u) {
            let tri_base = select(0u, page_bvh.tri_base[slot], paged);
            stack[0] = select(0u, page_bvh.roots[slot], paged);
            top = 1u;
            while (top > 0u) {
                top = top - 1u;
                let node = observed_nodes[stack[top]];
                if (!observed_aabb(node.min.xyz, node.max.xyz, ro, inv, hit.t)) {
                    continue;
                }
                if (node.count > 0u) {
                    let start = node.first;
                    for (var i = 0u; i < node.count; i = i + 1u) {
                        let index = tri_base + start + i;
                        if (index >= triangle_count) {
                            break;
                        }
                        let before = hit.t;
                        observed_intersect(&hit, observed_tris[index], ro, rd);
                        if (hit.t < before) {
                            hit.base = select(0u, 1u, paged && slot == 0u && page_bvh.base > 0u);
                        }
                    }
                } else {
                    if (top + 2u > 31u) {
                        break;
                    }
                    stack[top] = node.right;
                    stack[top + 1u] = node.first;
                    top = top + 2u;
                }
            }
        }
    }
    if (camera.arch_bvh.w != 0u) {
        let tri_base = camera.arch_bvh.y;
        stack[0] = camera.arch_bvh.x;
        top = 1u;
        while (top > 0u) {
            top = top - 1u;
            let node = observed_nodes[stack[top]];
            if (!observed_aabb(node.min.xyz, node.max.xyz, ro, inv, hit.t)) {
                continue;
            }
            if (node.count > 0u) {
                let start = node.first;
                for (var i = 0u; i < node.count; i = i + 1u) {
                    let index = tri_base + start + i;
                    if (index >= triangle_count) {
                        break;
                    }
                    observed_intersect(&hit, observed_tris[index], ro, rd);
                }
            } else {
                if (top + 2u > 31u) {
                    break;
                }
                stack[top] = node.right;
                stack[top + 1u] = node.first;
                top = top + 2u;
            }
        }
    }
    // Inferred mesh triangles (page 0xFFFFFFFD) carry baked colour, not an
    // observed witness. The witness warp must not paint over them.
    if (hit.valid
        && wit.control.z > 0.5
        && hit.page != 0xFFFFFFFDu
        && hit.arch_role == 0u)
    {
        // Exact architecture is inferred Holon geometry: its appearance is the
        // seed material record, never a per-pixel reprojection of observed
        // footage (provenance separation: observed pages stay on observed).
        // A fused-surface hit carries observed radiance, not reflectance:
        // the photo already holds the light it saw. The page sentinel tells
        // `surface_split_mode` to pass the base through unlit, exactly as a
        // resident observed page does. Without this the field re-lights the
        // footage and the world renders dark (measured: render mean 92 vs
        // source 137 at an observed pose).
        hit.color = witness_color(hit.p, hit.color);
        hit.page = 0xFFFFFFFEu;
    }
    return hit;
}

/// A ray that crosses an open portal reaches the page beyond the room shell.
/// The hit-point aperture test cannot see this when the shell is the terrace
/// wall; this is the ray relation the same portal record already carries.
fn ray_aperture(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> bool {
    let count = u32(camera.field_params.w);
    if (count <= 1u) {
        return false;
    }
    let n = min(count - 1u, 8u);
    for (var i = 0u; i < n; i = i + 1u) {
        let portal = portals[i];
        let axis = u32(portal.max.w);
        if (portal.min.w <= 0.0) {
            continue;
        }
        let denom = rd[axis];
        if (abs(denom) < 1.0e-6) {
            continue;
        }
        let t = (portal.min[axis] - ro[axis]) / denom;
        if (t <= 1.0e-4 || t >= tmax) {
            continue;
        }
        let p = ro + rd * t;
        let ta = select(0u, 2u, axis == 0u);
        let tb = select(1u, 2u, axis == 1u);
        let open_min = portal.min[ta]
            + (1.0 - clamp(portal.min.w, 0.0, 1.0))
                * (portal.max[ta] - portal.min[ta]);
        if (p[ta] >= open_min && p[ta] <= portal.max[ta]
            && p[tb] >= portal.min[tb] && p[tb] <= portal.max[tb]) {
            return true;
        }
    }
    return false;
}

fn intersected_room(ro: vec3<f32>, rd: vec3<f32>) -> Hit {
    let inv = 1.0 / rd;
    let t0 = (camera.room_min.xyz - ro) * inv;
    let t1 = (camera.room_max.xyz - ro) * inv;
    let tmin = min(t0, t1);
    let tmax = max(t0, t1);
    let near = max(max(tmin.x, tmin.y), tmin.z);
    let far = min(min(tmax.x, tmax.y), tmax.z);
    var hit: Hit;
    hit.valid = far >= max(near, 0.0);
    hit.t = far;
    hit.p = ro + rd * far;
    hit.color = vec3<f32>(0.0);
    hit.panel = 0u;
    hit.sphere = 0u;
    var n = vec3<f32>(0.0, 0.0, 1.0);
    if (abs(hit.p.x - camera.room_max.x) < 0.02) { n = vec3<f32>(-1.0, 0.0, 0.0); }
    else if (abs(hit.p.x - camera.room_min.x) < 0.02) { n = vec3<f32>(1.0, 0.0, 0.0); }
    else if (abs(hit.p.y - camera.room_max.y) < 0.02) { n = vec3<f32>(0.0, -1.0, 0.0); }
    else if (abs(hit.p.y - camera.room_min.y) < 0.02) { n = vec3<f32>(0.0, 1.0, 0.0); }
    else if (abs(hit.p.z - camera.room_max.z) < 0.02) { n = vec3<f32>(0.0, 0.0, -1.0); }
    else { n = vec3<f32>(0.0, 0.0, 1.0); }
    hit.n = n;
    hit.kind = 0u;
    hit.uv = vec2<f32>(0.0);
    hit.page = 0xFFFFFFFFu;
    hit.lm_uv = vec2<f32>(0.0);
    hit.water = 0.0;
    hit.thin = 0.0;
    if (hit.valid && room_aperture(hit.p)) {
        hit.valid = false;
    }
    return hit;
}

fn intersect_room(ro: vec3<f32>, rd: vec3<f32>) -> Hit {
    // The synthetic shell is the fallback when no observed complex is
    // resident. With a complex, the one observed trace in `trace` owns it.
    return intersected_room(ro, rd);
}

fn plane_t(ro: vec3<f32>, rd: vec3<f32>, plane: f32) -> f32 {
    return (plane - ro.z) / rd.z;
}

fn in_rect(p: vec3<f32>, min: vec3<f32>, max: vec3<f32>) -> bool {
    return p.x >= min.x && p.x <= max.x && p.y >= min.y && p.y <= max.y;
}

fn terrain_height_layer(
    p: vec2<f32>,
    min_p: vec2<f32>,
    max_p: vec2<f32>,
    dims: vec2<f32>,
    layer: i32,
) -> f32 {
    let dims_i = vec2<i32>(dims);
    if (any(dims_i < vec2<i32>(2))) {
        return -1.0e6;
    }
    let uv = (p - min_p) / max(max_p - min_p, vec2<f32>(1.0e-6));
    if (any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0))) {
        return -1.0e6;
    }
    let pos = uv * vec2<f32>(dims_i - vec2<i32>(1));
    let cell = vec2<i32>(floor(pos));
    let f = fract(pos);
    let i0 = clamp(cell, vec2<i32>(0), dims_i - vec2<i32>(2));
    let i1 = i0 + vec2<i32>(1);
    let h00 = textureLoad(terrain_tex, i0, layer, 0).r;
    let h10 = textureLoad(terrain_tex, vec2<i32>(i1.x, i0.y), layer, 0).r;
    let h01 = textureLoad(terrain_tex, vec2<i32>(i0.x, i1.y), layer, 0).r;
    let h11 = textureLoad(terrain_tex, i1, layer, 0).r;
    return mix(mix(h00, h10, f.x), mix(h01, h11, f.x), f.y);
}

fn terrain_near_weight(p: vec2<f32>) -> f32 {
    if (camera.terrain_near_params.z < 0.5) {
        return 0.0;
    }
    let edge = min(
        min(p.x - camera.terrain_near_min.x, camera.terrain_near_max.x - p.x),
        min(p.y - camera.terrain_near_min.z, camera.terrain_near_max.z - p.y),
    );
    return smoothstep(0.0, max(camera.terrain_near_params.w, 0.01), edge);
}

fn terrain_height(p: vec2<f32>) -> f32 {
    if (camera.terrain_params.z < 0.5) {
        return -1.0e6;
    }
    let far = terrain_height_layer(
        p,
        camera.terrain_min.xz,
        camera.terrain_max.xz,
        camera.terrain_params.xy,
        0,
    );
    if (camera.terrain_near_params.z < 0.5 || terrain_near_weight(p) <= 0.0) {
        return far;
    }
    let near = terrain_height_layer(
        p,
        camera.terrain_near_min.xz,
        camera.terrain_near_max.xz,
        camera.terrain_near_params.xy,
        1,
    );
    return mix(far, near, terrain_near_weight(p));
}

fn terrain_normal(p: vec3<f32>) -> vec3<f32> {
    let extent = camera.terrain_max.xz - camera.terrain_min.xz;
    let dims = max(camera.terrain_params.xy, vec2<f32>(2.0));
    let e = max(max(extent.x / dims.x, extent.y / dims.y), 0.25);
    let h0 = terrain_height(p.xz);
    let hx = terrain_height(p.xz + vec2<f32>(e, 0.0));
    let hz = terrain_height(p.xz + vec2<f32>(0.0, e));
    return normalize(vec3<f32>(-(hx - h0) / e, 1.0, -(hz - h0) / e));
}

/// The support/terrain height form, projected as dust in the concave cells.
/// The relation is height above the terrain datum, so scaling the relief leaves
/// the curvature unchanged; a flat support has no dust.
fn terrain_concavity(p: vec2<f32>) -> f32 {
    if (camera.terrain_params.z < 0.5) {
        return 0.0;
    }
    let extent = camera.terrain_max.xz - camera.terrain_min.xz;
    let dims = max(camera.terrain_params.xy, vec2<f32>(2.0));
    let e = max(max(extent.x / dims.x, extent.y / dims.y), 0.25);
    let h = terrain_height(p);
    let value = h - camera.terrain_min.y;
    let lap = (terrain_height(p + vec2<f32>(e, 0.0))
            + terrain_height(p - vec2<f32>(e, 0.0))
            - 2.0 * h) / (e * e)
        + (terrain_height(p + vec2<f32>(0.0, e))
            + terrain_height(p - vec2<f32>(0.0, e))
            - 2.0 * h) / (e * e);
    let curvature = -lap / max(abs(value), 1.0e-4);
    let concavity = max(-curvature, 0.0);
    return concavity / (1.0 + concavity);
}

fn trace_terrain(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> Hit {
    var hit: Hit;
    hit.valid = false;
    hit.t = tmax;
    hit.p = ro;
    hit.n = vec3<f32>(0.0, 1.0, 0.0);
    hit.color = vec3<f32>(0.0);
    hit.panel = 0u;
    hit.sphere = 0u;
    hit.page = 0xFFFFFFFFu;
    hit.lm_uv = vec2<f32>(0.0);
    hit.water = 0.0;
    hit.thin = 0.0;
    if (camera.terrain_params.z < 0.5) {
        return hit;
    }
    let min_p = camera.terrain_min.xz;
    let max_p = camera.terrain_max.xz;
    let inv = 1.0 / rd.xz;
    let t0 = (min_p - ro.xz) * inv;
    let t1 = (max_p - ro.xz) * inv;
    let t_near = max(max(min(t0.x, t1.x), min(t0.y, t1.y)), 0.0);
    let t_far = min(min(max(t0.x, t1.x), max(t0.y, t1.y)), tmax);
    if (t_far <= t_near) {
        return hit;
    }
    let first = ro + rd * t_near;
    if (first.y <= terrain_height(first.xz)) {
        hit.valid = true;
        hit.t = t_near;
        hit.p = first;
        hit.n = terrain_normal(first);
        hit.kind = 8u;
        return hit;
    }
    let steps = 128u;
    let dt = (t_far - t_near) / f32(steps);
    var previous = t_near;
    for (var i = 1u; i <= steps; i = i + 1u) {
        let t = t_near + dt * f32(i);
        let p = ro + rd * t;
        if (p.y <= terrain_height(p.xz)) {
            var a = previous;
            var b = t;
            for (var j = 0u; j < 6u; j = j + 1u) {
                let mid = 0.5 * (a + b);
                let q = ro + rd * mid;
                if (q.y <= terrain_height(q.xz)) {
                    b = mid;
                } else {
                    a = mid;
                }
            }
            let ht = 0.5 * (a + b);
            let hp = ro + rd * ht;
            hit.valid = true;
            hit.t = ht;
            hit.p = hp;
            hit.n = terrain_normal(hp);
            hit.kind = 8u;
            return hit;
        }
        previous = t;
    }
    return hit;
}

/// A pattern needs two pixels per cycle. Below that its cells are not a shape
/// but a stipple, and a stipple that moves is shimmer. One law, every
/// frequency: fade a term by the pixel's own footprint in its cycles.
fn detail_fade(cycles_per_pixel: f32) -> f32 {
    return 1.0 - smoothstep(0.20, 0.40, cycles_per_pixel);
}

/// The pixel's footprint on the surface, in metres. The observer's aperture is
/// one law: the camera's own angular pixel size projected onto the surface. A
/// 2x2 quad difference instead measures the *sampling grid*, so its value is
/// itself noise, and detail faded by it wanders -- the joint width, the fade
/// strength, and therefore the colour change from frame to frame even when the
/// surface point does not. This one is smooth in space and follows the surface.
fn pixel_footprint(p: vec3<f32>, n: vec3<f32>) -> f32 {
    let rel = p - camera.position_time.xyz;
    let dist = length(rel);
    let cosine = max(abs(dot(n, rel / max(dist, 1.0e-4))), 0.05);
    let focal = camera.resolution.y * 0.5 / max(camera.forward_tan.w, 1.0e-4);
    return dist / (max(focal, 1.0) * cosine);
}

/// Authored brick pitch, metres.
const BRICK_PITCH: f32 = 0.44;

/// Brick width: the observed micro-form's own pitch when the fit declared a
/// scale (cycles per metre), otherwise the authored pitch. One fallback, so a
/// pattern-3 panel that never saw a fit keeps its authored size.
fn brick_width(form: vec4<f32>) -> f32 {
    let observed = 1.0 / max(form.z, 1.0e-4);
    return clamp(select(BRICK_PITCH, observed, form.z > 0.0), 0.08, 2.0);
}

/// Local brick coordinates. The joint line wanders by a few millimetres; the
/// same wobble feeds colour, height, and chips, so the mortar edge is one
/// relation rather than three masks that disagree.
fn brick_local(p: vec3<f32>, n: vec3<f32>, bw: f32) -> vec2<f32> {
    var uv = vec2<f32>(p.x, p.y);
    if (abs(n.x) > 0.5) {
        uv = vec2<f32>(p.z, p.y);
    }
    let row = floor(uv.y / (bw * 0.5));
    let offset = fract(row * 0.5);
    let bu = uv.x / bw + offset;
    let bv = uv.y / (bw * 0.5);
    let seed = hash21(vec2<f32>(floor(bv), 1.7));
    let wob = 0.018 * (seed - 0.5) + 0.008 * sin(bu * 5.3 + seed * 6.2831853);
    return vec2<f32>(bu + wob * 0.5, bv + wob);
}

/// One brick cell key from the world-space course. The same key seeds tint,
/// brightness, and roughness, so one brick keeps one identity across them.
fn brick_cell(p: vec3<f32>, n: vec3<f32>, bw: f32) -> vec2<f32> {
    var uv = vec2<f32>(p.x, p.y);
    if (abs(n.x) > 0.5) {
        uv = vec2<f32>(p.z, p.y);
    }
    let row = floor(uv.y / (bw * 0.5));
    let offset = fract(row * 0.5);
    return vec2<f32>(floor(uv.x / bw + offset), row);
}

fn brick_color(base: vec3<f32>, accent: vec3<f32>, p: vec3<f32>, n: vec3<f32>, bw: f32) -> vec3<f32> {
    var uv = vec2<f32>(p.x, p.y);
    if (abs(n.x) > 0.5) {
        uv = vec2<f32>(p.z, p.y);
    }
    let c = brick_local(p, n, bw);
    let bu = c.x;
    let bv = c.y;
    // The footprint in brick space: the joint's transition must be at least a
    // pixel wide or it aliases under motion (the measured wall shimmer). The
    // same smooth joint as the relief, widened by the footprint -- one aperture,
    // the camera's, not the sampling grid's.
    let footprint = max(pixel_footprint(p, n) / bw, 2.0 * pixel_footprint(p, n) / bw);
    let joint = clamp(
        smoothstep(0.90 - footprint, 0.96 + footprint, fract(bu))
            + smoothstep(0.84 - footprint, 0.90 + footprint, fract(bv)),
        0.0,
        1.0,
    );
    let deep = joint * joint;
    let id = brick_cell(p, n, bw);
    // Per-brick identity fades with the footprint: a constant shade per
    // cell jumps at the cell boundary and glimmers under motion, so the
    // variation itself must resolve, not just the mortar line.
    // A fired brick is one of a handful of tones, not a continuum. The tone is the
    // brick's *identity* -- it must not move with the observer. What fades with
    // distance is how much of that tone resolves, and it fades toward the brick's
    // mean, so a wall's brightness is invariant as you walk up to it. Quantising a
    // faded value instead made the mean rise from 0.50 to 0.75 with proximity: the
    // wall brightened as the camera approached.
    let tones = 2.0;
    let resolved = detail_fade(footprint * 2.0);
    let level = floor(hash21(id) * tones) / max(tones - 1.0, 1.0);
    let shade = 0.68 + 0.20 * (level - 0.5) * 2.0 * resolved;
    // A few bricks are overfired and read much darker. The same cell key seeds
    // the hue scatter, so a brick keeps one identity across brightness, hue,
    // and roughness.
    let overfired = select(1.0, 0.62, hash21(id + vec2<f32>(5.3, 2.7)) > 0.86);
    let warm = hash21(id + vec2<f32>(13.7, 7.1));
    let tint = mix(
        vec3<f32>(0.84, 1.00, 1.12),
        vec3<f32>(1.16, 0.97, 0.84),
        warm,
    );
    var brick = base * shade * overfired * tint;
    // Fired clay is not a flat tint: a fine mottle and a sparse dark speckle
    // ride the face, faded when the pixel footprint cannot resolve them.
    let foot = pixel_footprint(p, n);
    let mottle = (value_noise2(uv * 30.0) - 0.5)
        * 0.14
        * detail_fade(foot * 30.0);
    // Pits are sparse and brick-dependent: some faces are pocked, most are
    // nearly clean. The seed is the same cell identity.
    let pit_gain = 0.35 + 0.85 * hash21(id + vec2<f32>(21.3, 11.9));
    let speck = smoothstep(0.96, 0.995, hash21(floor(uv * 170.0)))
        * 0.10
        * pit_gain
        * detail_fade(foot * 170.0);
    brick = brick * (1.0 + mottle) * (1.0 - speck);
    // Dust settles on the lower courses; it is strongest at the wall base and
    // fades out above 2.2 m. The joint keeps its own deeper, darker floor.
    let lower = 1.0 - smoothstep(0.2, 2.2, p.y);
    brick = brick * (1.0 - 0.16 * lower);
    var mortar_tone = mix(brick * 0.66, accent, deep);
    // Sand grain in the mortar: a fine, low-amplitude mottle in the recess.
    let grain = (value_noise2(uv * 80.0) - 0.5)
        * 0.10
        * detail_fade(foot * 80.0);
    mortar_tone = mortar_tone * (1.0 + grain);
    var color = mix(brick, mortar_tone, joint);
    let chip = brick_chip(p, n, bw);
    color = mix(color, color * 0.48, clamp(chip * 1.2, 0.0, 1.0));
    // One brick per pixel or less carries no resolvable pattern. Sample the
    // area mean instead of aliasing the hash; the pattern fades with distance
    // and grazing angle, the material does not change.
    let mean = mix(base * 0.69, accent, 0.12);
    return mix(mean, color, detail_fade(footprint));
}

/// Local stone-tile coordinates. The grout line wanders by a few millimetres;
/// colour and height share the same wobble.
fn tile_local(p: vec3<f32>) -> vec2<f32> {
    let cell = floor(p.xz);
    let local = fract(p.xz);
    let seed = hash21(cell);
    let wob = 0.010 * (seed - 0.5) + 0.005 * sin(p.z * 4.1 + seed * 6.2831853);
    let fine = 0.010 * (value_noise2(p.xz * 40.0) - 0.5);
    return vec2<f32>(local.x + wob + fine, local.y + wob * 0.7 + fine * 0.6);
}

fn checker_color(p: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    let footprint = pixel_footprint(p, n);
    // The ceiling is dark plaster with a 2 m beam grid: a different material
    // from the floor, not the floor's checker flipped.
    if (n.y < -0.5) {
        let fine = 0.004 * (value_noise2(p.xz * 18.0) - 0.5);
        let beam_x = min(fract(p.x / 2.0 + fine), 1.0 - fract(p.x / 2.0 + fine));
        let beam_z = min(fract(p.z / 2.0 + fine), 1.0 - fract(p.z / 2.0 + fine));
        let beam = smoothstep(0.0, 0.025 + footprint, min(beam_x, beam_z));
        let cell = floor(p.xz / 2.0);
        let shade = 0.88 + 0.24 * hash21(cell + vec2<f32>(7.1, 2.3));
        let warm = hash21(cell + vec2<f32>(23.7, 13.1));
        let tint = mix(
            vec3<f32>(0.95, 1.00, 1.03),
            vec3<f32>(1.05, 0.99, 0.94),
            warm,
        );
        var plaster = vec3<f32>(0.115, 0.105, 0.095) * shade * tint;
        // Plaster is mottled and holds a few broad damp stains; the beam edge
        // is not a ruler.
        let mottle = (value_noise2(p.xz * 9.0) - 0.5)
            * 0.22
            * (1.0 - smoothstep(0.35, 1.0, footprint * 9.0));
        let stain = smoothstep(0.62, 0.92, value_noise2(p.xz * 2.5 + vec2<f32>(3.0, 7.0)))
            * 0.18
            * (1.0 - smoothstep(0.35, 1.0, footprint * 2.5));
        plaster = plaster * (1.0 + mottle) * (1.0 - stain);
        let color = mix(plaster * 1.35, plaster, beam);
        return mix(color, plaster, smoothstep(0.6, 1.4, footprint));
    }
    // The floor is stone tile: low-contrast per-tile variation and grout.
    if (n.y > 0.5) {
        let cell = floor(p.xz);
        let local = tile_local(p);
        let shade = 0.82 + 0.30 * hash21(cell + vec2<f32>(3.1, 1.7))
            * detail_fade(footprint * 2.0);
        let warm = hash21(cell + vec2<f32>(17.3, 9.1));
        let tint = mix(
            vec3<f32>(0.94, 1.00, 1.04),
            vec3<f32>(1.06, 0.98, 0.92),
            warm,
        );
        var stone = vec3<f32>(0.22, 0.20, 0.175) * shade * tint;
        // Stone is mottled, not a flat plate: a broad mottle and a sparse pit.
        let mottle = (value_noise2(p.xz * 26.0) - 0.5)
            * 0.16
            * (1.0 - smoothstep(0.35, 1.0, footprint * 26.0));
        let speck = smoothstep(0.955, 0.995, hash21(floor(p.xz * 160.0)))
            * 0.12
            * (1.0 - smoothstep(0.35, 1.0, footprint * 160.0));
        stone = stone * (1.0 + mottle) * (1.0 - speck);
        let grout = min(min(local.x, 1.0 - local.x), min(local.y, 1.0 - local.y));
        // The grout is a ~0.01 m hard edge; below a pixel it aliases under
        // motion (the measured source of the pan's beat). Fade it at its own
        // rate, the same law the speck and grain use, so the floor is smooth
        // stone at distance and keeps its joints up close.
        let joint = 1.0 - smoothstep(0.010 - footprint, 0.032 + footprint, grout);
        let deep = joint * joint;
        var grout_tone = mix(stone * 0.55, stone * 0.30, deep);
        let grain = (value_noise2(p.xz * 80.0) - 0.5)
            * 0.10
            * (1.0 - smoothstep(0.35, 1.0, footprint * 80.0));
        grout_tone = grout_tone * (1.0 + grain);
        let color = mix(stone, grout_tone, joint);
        return mix(
            color,
            vec3<f32>(0.205, 0.188, 0.165),
            smoothstep(0.5, 1.2, footprint),
        );
    }
    return vec3<f32>(0.2);
}

fn terrain_color(p: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    let near_weight = terrain_near_weight(p.xz);
    let tint = mix(camera.terrain_albedo.rgb, camera.terrain_near_albedo.rgb, near_weight);
    let grain = 0.5
        + 0.25 * sin(p.x * 0.8 + sin(p.z * 0.6))
        + 0.25 * sin(p.z * 1.2 + p.x * 0.3);
    // Two finer octaves and a hash break the field into grass patches instead
    // of a flat tint at distance.
    // Organic patch noise, not a repeated sine grid: a forest floor should
    // not read as a tiled plaza at grazing angles.
    let fine = 0.5
        + 0.6 * (value_noise2(p.xz * 1.7 + vec2<f32>(3.1, 7.7)) - 0.5)
        + 0.4 * (value_noise2(p.xz * 4.9 + vec2<f32>(11.3, 2.9)) - 0.5);
    let clump = 0.88 + 0.12 * sin(p.x * 0.37 + p.z * 0.21);
    let grass = tint * (0.55 + 0.30 * grain + 0.20 * fine) * clump;
    let rock = mix(tint, vec3<f32>(0.32, 0.30, 0.27), 0.7);
    let slope = 1.0 - clamp(n.y, 0.0, 1.0);
    let high = clamp(
        (p.y - camera.terrain_min.y)
            / max(camera.terrain_max.y - camera.terrain_min.y, 1.0),
        0.0,
        1.0,
    );
    return mix(grass, rock, smoothstep(0.25, 0.7, slope)) * (0.8 + 0.2 * high);
}

fn bullseye(uv: vec2<f32>, scale: f32, accent: vec3<f32>) -> vec3<f32> {
    if (scale <= 0.0) {
        return vec3<f32>(0.0);
    }
    let d = length((uv - vec2<f32>(0.5)) * scale);
    let ring = floor(d / 0.18);
    if (d < 0.05) {
        return accent * 1.25;
    }
    return select(vec3<f32>(0.90, 0.84, 0.72), accent, (ring % 2.0) == 0.0);
}

fn chart_edge(uv: vec3<f32>) -> f32 {
    return min(
        min(uv.x, 1.0 - uv.x),
        min(min(uv.y, 1.0 - uv.y), min(uv.z, 1.0 - uv.z)),
    );
}

// Active charts compose by a smooth partition of unity. Priority selects the
// active set on the CPU, not the sample; overlapping charts therefore compose
// associatively and without a hard seam. A coarse chart index accelerates the
// common single-chart query; overlap cells fall back to the full loop.
fn field_max() -> vec3<f32> {
    return camera.room_max.xyz + vec3<f32>(0.0, 0.0, camera.field_page.x);
}

fn field_index_at(p: vec3<f32>) -> vec2<u32> {
    let uv = (p - camera.room_min.xyz) / (field_max() - camera.room_min.xyz);
    if (any(uv < vec3<f32>(0.0)) || any(uv > vec3<f32>(1.0))) {
        return vec2<u32>(0u, 0u);
    }
    let cell = vec3<u32>(
        clamp(uv * FIELD_INDEX, vec3<f32>(0.0), FIELD_INDEX - vec3<f32>(1.0)),
    );
    return textureLoad(field_index, cell, 0).rg;
}

// `g` marks an evicted chart region: no active local section covers it, so it
// falls back to the global field. It is evidence of degradation, not a hole.
fn field_stale(p: vec3<f32>) -> u32 {
    return field_index_at(p).y;
}

fn page_state_at(p: vec3<f32>) -> u32 {
    if (page_table.count == 0u) {
        return 0u;
    }
    let local = (p - page_table.frame.xyz) / max(page_table.frame.w, 1.0e-6);
    let key = vec3<i32>(floor(local / page_table.page_size));
    for (var i = 0u; i < page_table.count; i = i + 1u) {
        let record = page_table.pages[i];
        if (all(key == record.key.xyz)) {
            return record.state.x;
        }
    }
    return 2u;
}

fn field_chart(p: vec3<f32>, i: u32) -> vec4<f32> {
    if (i >= u32(camera.gi_dims.w)) {
        return vec4<f32>(0.0, 0.0, 0.0, -1.0);
    }
    let chart = field_charts[i];
    let extent = chart.max.xyz - chart.min.xyz;
    let section = abs(extent) <= vec3<f32>(1.0e-6);
    let lo = chart.min.xyz - select(vec3<f32>(0.0), vec3<f32>(1.0e-4), section);
    let hi = chart.max.xyz + select(vec3<f32>(0.0), vec3<f32>(1.0e-4), section);
    if (any(p < lo) || any(p > hi)) {
        return vec4<f32>(0.0, 0.0, 0.0, -1.0);
    }
    // A zero-extent axis is a section: its coordinate is the chart's one cell.
    let uv = select(
        (p - chart.min.xyz) / max(extent, vec3<f32>(1.0e-6)),
        vec3<f32>(0.5),
        section,
    );
    let weight = smoothstep(0.0, FIELD_EDGE, chart_edge(uv));
    if (weight <= 0.0) {
        return vec4<f32>(0.0, 0.0, 0.0, -1.0);
    }
    let slot = vec2<u32>(i % FIELD_SLOTS_X, i / FIELD_SLOTS_X);
    let atlas_min = vec2<f32>(slot) * f32(FIELD_CHART);
    let atlas_uv = (atlas_min + uv.xy * f32(FIELD_CHART)) / FIELD_ATLAS.xy;
    let value = textureSampleLevel(
        field_tex,
        samp,
        vec3<f32>(atlas_uv, uv.z),
        0.0,
    ).rgb * chart.medium2.z;
    return vec4<f32>(value, weight);
}

fn field_scatter(p: vec3<f32>) -> vec4<f32> {
    // A single active chart is the local section; skip the coarse index
    // texture lookup on every medium march step.
    if (camera.gi_dims.w == 1.0) {
        return field_chart(p, 0u);
    }
    let index = field_index_at(p).x;
    if (index == 0u) {
        return vec4<f32>(0.0, 0.0, 0.0, -1.0);
    }
    if (index <= 16u) {
        return field_chart(p, index - 1u);
    }
    let count = u32(camera.gi_dims.w);
    var sum = vec3<f32>(0.0);
    var weight_sum = 0.0;
    var coverage = 0.0;
    for (var i = 0u; i < count; i = i + 1u) {
        let sample = field_chart(p, i);
        if (sample.w <= 0.0) {
            continue;
        }
        sum += sample.rgb * sample.w;
        weight_sum += sample.w;
        coverage = max(coverage, sample.w);
    }
    if (weight_sum <= 0.0) {
        return vec4<f32>(0.0, 0.0, 0.0, -1.0);
    }
    return vec4<f32>(sum / weight_sum, coverage);
}

// The chart GI channel is a local solve of the same cascade. Its boundary is
// the global probe field; its interior uses the chart's sources and albedo.
// The fragment blends it over the chart edge, so the correction is zero at the
// boundary and there is no double count.
fn field_gi_chart(p: vec3<f32>, i: u32) -> vec4<f32> {
    if (i >= u32(camera.gi_dims.w)) {
        return vec4<f32>(0.0, 0.0, 0.0, -1.0);
    }
    let chart = field_charts[i];
    let extent = chart.max.xyz - chart.min.xyz;
    let section = abs(extent) <= vec3<f32>(1.0e-6);
    let lo = chart.min.xyz - select(vec3<f32>(0.0), vec3<f32>(1.0e-4), section);
    let hi = chart.max.xyz + select(vec3<f32>(0.0), vec3<f32>(1.0e-4), section);
    if (any(p < lo) || any(p > hi)) {
        return vec4<f32>(0.0, 0.0, 0.0, -1.0);
    }
    let uv = select(
        (p - chart.min.xyz) / max(extent, vec3<f32>(1.0e-6)),
        vec3<f32>(0.5),
        section,
    );
    let weight = smoothstep(0.0, FIELD_EDGE, chart_edge(uv));
    if (weight <= 0.0) {
        return vec4<f32>(0.0, 0.0, 0.0, -1.0);
    }
    let slot = vec2<u32>(i % FIELD_SLOTS_X, i / FIELD_SLOTS_X);
    let atlas_min = vec2<f32>(slot) * f32(FIELD_CHART);
    let atlas_uv = (atlas_min + uv.xy * f32(FIELD_CHART)) / FIELD_ATLAS.xy;
    let value = textureSampleLevel(
        field_gi_tex,
        samp,
        vec3<f32>(atlas_uv, uv.z),
        0.0,
    ).rgb * camera.misc.x;
    return vec4<f32>(value, weight);
}

fn field_gi_scatter(p: vec3<f32>) -> vec4<f32> {
    if (camera.gi_dims.w == 1.0) {
        return field_gi_chart(p, 0u);
    }
    let index = field_index_at(p).x;
    if (index == 0u) {
        return vec4<f32>(0.0, 0.0, 0.0, -1.0);
    }
    if (index <= 16u) {
        return field_gi_chart(p, index - 1u);
    }
    let count = u32(camera.gi_dims.w);
    var sum = vec3<f32>(0.0);
    var weight_sum = 0.0;
    var coverage = 0.0;
    for (var i = 0u; i < count; i = i + 1u) {
        let sample = field_gi_chart(p, i);
        if (sample.w <= 0.0) {
            continue;
        }
        sum += sample.rgb * sample.w;
        weight_sum += sample.w;
        coverage = max(coverage, sample.w);
    }
    if (weight_sum <= 0.0) {
        return vec4<f32>(0.0, 0.0, 0.0, -1.0);
    }
    return vec4<f32>(sum / weight_sum, coverage);
}

fn field_gi_moment_chart(p: vec3<f32>, i: u32) -> vec4<f32> {
    if (i >= u32(camera.gi_dims.w)) {
        return vec4<f32>(0.5, 0.5, 0.5, 0.0);
    }
    let chart = field_charts[i];
    let extent = chart.max.xyz - chart.min.xyz;
    let section = abs(extent) <= vec3<f32>(1.0e-6);
    let lo = chart.min.xyz - select(vec3<f32>(0.0), vec3<f32>(1.0e-4), section);
    let hi = chart.max.xyz + select(vec3<f32>(0.0), vec3<f32>(1.0e-4), section);
    if (any(p < lo) || any(p > hi)) {
        return vec4<f32>(0.5, 0.5, 0.5, 0.0);
    }
    let uv = select(
        (p - chart.min.xyz) / max(extent, vec3<f32>(1.0e-6)),
        vec3<f32>(0.5),
        section,
    );
    let slot = vec2<u32>(i % FIELD_SLOTS_X, i / FIELD_SLOTS_X);
    let local = vec3<u32>(clamp(
        uv * f32(FIELD_CHART),
        vec3<f32>(0.0),
        vec3<f32>(f32(FIELD_CHART) - 1.0),
    ));
    let atlas = vec3<u32>(
        slot.x * FIELD_CHART + local.x,
        slot.y * FIELD_CHART + local.y,
        local.z,
    );
    return textureLoad(field_gi_moment_tex, atlas, 0);
}

fn field_gi_moment_scatter(p: vec3<f32>) -> vec4<f32> {
    if (camera.gi_dims.w < 0.5) {
        return vec4<f32>(0.5, 0.5, 0.5, 0.0);
    }
    let count = u32(camera.gi_dims.w);
    var sum = vec3<f32>(0.0);
    var mag = 0.0;
    var weight_sum = 0.0;
    for (var i = 0u; i < count; i = i + 1u) {
        let weight = field_gi_chart(p, i).w;
        if (weight <= 0.0) {
            continue;
        }
        let m = field_gi_moment_chart(p, i);
        sum += m.rgb * weight;
        mag += m.a * weight;
        weight_sum += weight;
    }
    if (weight_sum <= 0.0) {
        return vec4<f32>(0.5, 0.5, 0.5, 0.0);
    }
    return vec4<f32>(sum / weight_sum, mag / weight_sum);
}

fn atlas_coord(slot: u32, local: vec3<u32>) -> vec3<u32> {
    let s = slot - 1u;
    let sx = s % 8u;
    let sy = (s / 8u) % 8u;
    let sz = s / 64u;
    return vec3<u32>(sx, sy, sz) * vec3<u32>(4u) + local;
}

/// The observed boundary albedo at a world point, in the active atlas form.
/// The chart's uniform color is the fallback where no brick is resident.
fn gi_albedo_at(p: vec3<f32>, fallback: vec3<f32>) -> vec3<f32> {
    let dims = max(camera.gi_dims.xyz, vec3<f32>(1.0));
    let uv = (p - camera.room_min.xyz)
        / max(camera.room_max.xyz - camera.room_min.xyz, vec3<f32>(1.0e-5));
    let c = clamp(
        vec3<i32>(uv * dims),
        vec3<i32>(0),
        vec3<i32>(dims) - vec3<i32>(1),
    );
    let ci = vec3<u32>(c);
    if (camera.gi_flags.x < 0.5) {
        // Filtered: a one-cell observed boundary must reach a coarser chart
        // cell; nearest sampling misses it entirely.
        return textureSampleLevel(gi_albedo_tex, samp, clamp(uv, vec3<f32>(0.0), vec3<f32>(1.0)), 0.0).rgb;
    }
    let brick = ci / vec3<u32>(4u);
    let slot = textureLoad(brick_index, brick, 0).r;
    if (slot == 0u) {
        return fallback;
    }
    return textureLoad(gi_albedo_tex, atlas_coord(slot, ci % vec3<u32>(4u)), 0).rgb;
}

fn gi_probe(cell: vec3<i32>) -> vec3<f32> {
    let dims = vec3<i32>(camera.gi_dims.xyz);
    let c = clamp(cell, vec3<i32>(0), dims - vec3<i32>(1));
    let ci = vec3<u32>(c);
    let brick = ci / vec3<u32>(4u);
    let slot = textureLoad(brick_index, brick, 0).r;
    if (slot == 0u) {
        if (camera.gi_coarse.w > 0.5) {
            let p = camera.room_min.xyz
                + (vec3<f32>(cell) + 0.5) / camera.gi_dims.xyz
                    * (camera.room_max.xyz - camera.room_min.xyz);
            let uv = (p - camera.room_min.xyz)
                / (camera.room_max.xyz - camera.room_min.xyz);
            return textureSampleLevel(gi_coarse_tex, samp, uv, 0.0).rgb
                * camera.misc.x;
        }
        return vec3<f32>(0.0);
    }
    let local = ci % vec3<u32>(4u);
    return textureLoad(gi_tex, atlas_coord(slot, local), 0).rgb * camera.misc.x;
}

/// The outdoor page's diffuse GI boundary: the sky irradiance, not the room's
/// clamped edge. The constants are the sky average, not a per-object gain.
fn page_sky_irradiance() -> vec3<f32> {
    let sky = 0.6 * camera.sky_zenith.rgb + 0.4 * camera.sky_horizon.rgb;
    let sun = camera.sky_sun_color.rgb * camera.sky_sun_color.w * 0.25;
    return sky + sun;
}

fn gi_global_at(p: vec3<f32>) -> vec3<f32> {
    if (camera.field_page.w > 0.5 && p.z > camera.room_max.z) {
        return page_sky_irradiance() * camera.misc.x;
    }
    if (camera.gi_flags.x < 0.5) {
        let uv = (p - camera.room_min.xyz) / (camera.room_max.xyz - camera.room_min.xyz);
        return textureSampleLevel(gi_tex, samp, uv, 0.0).rgb * camera.misc.x;
    }
    let dims = camera.gi_dims.xyz;
    let pos = (p - camera.room_min.xyz) / (camera.room_max.xyz - camera.room_min.xyz)
        * dims - vec3<f32>(0.5);
    let base = vec3<i32>(floor(pos));
    let f = fract(pos);
    let x00 = mix(gi_probe(base), gi_probe(base + vec3<i32>(1, 0, 0)), f.x);
    let x10 = mix(
        gi_probe(base + vec3<i32>(0, 1, 0)),
        gi_probe(base + vec3<i32>(1, 1, 0)),
        f.x,
    );
    let x01 = mix(
        gi_probe(base + vec3<i32>(0, 0, 1)),
        gi_probe(base + vec3<i32>(1, 0, 1)),
        f.x,
    );
    let x11 = mix(
        gi_probe(base + vec3<i32>(0, 1, 1)),
        gi_probe(base + vec3<i32>(1, 1, 1)),
        f.x,
    );
    return mix(mix(x00, x10, f.y), mix(x01, x11, f.y), f.z);
}

/// The field on the free side of a boundary. A surface cell is solid, so the
/// field there is zero by construction; the incident flux is the first free
/// cell along the surface normal. This is the boundary condition, not a bias.
/// The moment at a cell: dense by cell, sparse by brick atlas slot.
fn gi_moment_cell(cell: vec3<i32>) -> vec4<f32> {
    let dims = vec3<i32>(camera.gi_dims.xyz);
    let c = clamp(cell, vec3<i32>(0), dims - vec3<i32>(1));
    if (camera.gi_flags.x < 0.5) {
        return textureLoad(gi_moment_tex, vec3<u32>(c), 0);
    }
    let ci = vec3<u32>(c);
    let brick = ci / vec3<u32>(4u);
    let slot = textureLoad(brick_index, brick, 0).r;
    if (slot == 0u) {
        if (camera.gi_coarse.w > 0.5) {
            let p = camera.room_min.xyz
                + (vec3<f32>(c) + 0.5) / camera.gi_dims.xyz
                    * (camera.room_max.xyz - camera.room_min.xyz);
            let uv = (p - camera.room_min.xyz)
                / (camera.room_max.xyz - camera.room_min.xyz);
            return textureSampleLevel(gi_coarse_moment_tex, samp, uv, 0.0);
        }
        return vec4<f32>(0.5, 0.5, 0.5, 0.0);
    }
    let local = ci % vec3<u32>(4u);
    return textureLoad(gi_moment_tex, atlas_coord(slot, local), 0);
}

fn gi_at_surface(p: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    let cell = (camera.room_max.xyz - camera.room_min.xyz)
        / max(camera.gi_dims.xyz, vec3<f32>(1.0));
    // The boundary flux and its moment are read at the same free-side point;
    // the solid surface cell carries neither.
    let q = p + n * cell * 1.5;
    var field = gi_at(q);
    // AO is blended in, not stepped: a crease owns the boundary cell, but it also
    // sees the open field a little further out. Blending the two distances lifts
    // the crease while leaving an open surface (near == far) unchanged.
    field = mix(field, gi_at(p + n * cell * 3.5), AO_BLEND);
    // Grade-1 term: the moment points toward the brighter hemisphere. A
    // surface facing it receives more of that tint; a perpendicular surface is
    // unchanged. Off by default; dense cascade only.
    if (camera.moment_params.x > 0.5) {
        let dims = max(camera.gi_dims.xyz, vec3<f32>(1.0));
        let uv = clamp(
            (q - camera.room_min.xyz)
                / max(camera.room_max.xyz - camera.room_min.xyz, vec3<f32>(1.0e-5)),
            vec3<f32>(0.0),
            vec3<f32>(1.0),
        );
        let c = clamp(vec3<i32>(uv * dims), vec3<i32>(0), vec3<i32>(dims) - vec3<i32>(1));
        let global_m = gi_moment_cell(c);
        let coverage = field_gi_scatter(q).w;
        let local_m = field_gi_moment_scatter(q);
        let m = mix(global_m, local_m, clamp(coverage, 0.0, 1.0));
        let dir = m.rgb * 2.0 - 1.0;
        let facing = clamp(dot(n, dir), -1.0, 1.0);
        // Only the chromatic part is directional; the white base flux is
        // already isotropic in the scalar field.
        let lum = dot(field, vec3<f32>(0.2126, 0.7152, 0.0722));
        let chroma = field - vec3<f32>(lum);
        field += chroma * (facing * m.a);
    }
    return field;
}

fn gi_at(p: vec3<f32>) -> vec3<f32> {
    var global = gi_global_at(p);
    if (camera.gi_dims.w > 0.5 && camera.field_params.y > 0.5) {
        let local = field_gi_scatter(p);
        if (local.w >= 0.0) {
            global = mix(global, local.rgb, local.w);
        }
    }
    return global;
}

// A light segment carries between sectors only through the declared
// apertures. The portals are relations; there is no room-id branch.
fn portal_visible(a: vec3<f32>, b: vec3<f32>) -> f32 {
    let count = u32(camera.field_params.w);
    if (count == 0u) {
        return 1.0;
    }
    let n = min(count - 1u, 8u);
    if (n == 0u) {
        return 0.0;
    }
    for (var i = 0u; i < n; i = i + 1u) {
        let portal = portals[i];
        let axis = u32(portal.max.w);
        let plane = portal.min[axis];
        let da = a[axis] - plane;
        let db = b[axis] - plane;
        // A point in the aperture plane belongs to the aperture's support, not
        // to one side of it. Without this, a surface that lies on the portal
        // plane flips sides at f32 ULP and every light flickers per pixel.
        let scale = max(
            camera.room_max[axis] - camera.room_min[axis],
            1.0e-6,
        );
        let edge = scale * 1.0e-5;
        if (abs(da) <= edge || abs(db) <= edge) {
            continue;
        }
        if ((da > 0.0) == (db > 0.0)) {
            continue;
        }
        let t = da / (da - db);
        if (t <= 0.0 || t >= 1.0) {
            return 0.0;
        }
        let p = a + (b - a) * t;
        let ta = select(0u, 2u, axis == 0u);
        let tb = select(1u, 2u, axis == 1u);
        var admitted = false;
        for (var j = 0u; j < n; j = j + 1u) {
            let other = portals[j];
            if (u32(other.max.w) != axis || abs(other.min[axis] - plane) > 1.0e-4) {
                continue;
            }
            let open_min = other.min[ta]
                + (1.0 - clamp(other.min.w, 0.0, 1.0))
                    * (other.max[ta] - other.min[ta]);
            if (other.min.w > 0.0
                && p[ta] >= open_min && p[ta] <= other.max[ta]
                && p[tb] >= other.min[tb] && p[tb] <= other.max[tb]) {
                admitted = true;
                break;
            }
        }
        if (!admitted) {
            return 0.0;
        }
    }
    return 1.0;
}

fn optical_transmittance(a: vec3<f32>, b: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    if (camera.misc.z < 0.5) {
        return vec3<f32>(1.0);
    }
    let origin = a + n * SHADOW_EPSILON;
    let delta = b - origin;
    let safe = select(vec3<f32>(1.0e-9), delta, abs(delta) > vec3<f32>(1.0e-9));
    let inv = 1.0 / safe;
    let t0 = (camera.optics_min.xyz - origin) * inv;
    let t1 = (camera.optics_max.xyz - origin) * inv;
    let tmin = min(t0, t1);
    let tmax = max(t0, t1);
    let near = max(max(tmin.x, tmin.y), tmin.z);
    let far = min(min(tmax.x, tmax.y), tmax.z);
    let start = max(near, 0.0);
    let end = min(far, 1.0);
    if (end <= start) {
        return vec3<f32>(1.0);
    }
    let steps = OPTICAL_STEPS;
    let span = end - start;
    let ds = span * length(delta) / f32(steps);
    var optical = vec3<f32>(0.0);
    for (var i = 0u; i < steps; i = i + 1u) {
        let t = start + span * (f32(i) + 0.5) / f32(steps);
        let p = origin + delta * t;
        let uv = (p - camera.optics_min.xyz) / (camera.optics_max.xyz - camera.optics_min.xyz);
        let cell = vec3<u32>(
            clamp(uv * camera.optics_dims.xyz, vec3<f32>(0.0), camera.optics_dims.xyz - vec3<f32>(1.0)),
        );
        if (textureLoad(optics_support, cell, 0).r == 0u) {
            continue;
        }
        optical += textureSampleLevel(optics_tex, samp, uv, 0.0).rgb * (camera.misc.y * ds);
    }
    return exp(-optical);
}

fn segment_distance(ro: vec3<f32>, rd: vec3<f32>, a: vec3<f32>, b: vec3<f32>) -> vec2<f32> {
    let ba = b - a;
    let pa = ro - a;
    let rba = dot(rd, ba);
    let paba = dot(pa, ba);
    let rdra = dot(rd, rd);
    let denom = rdra * dot(ba, ba) - rba * rba;
    var s = 0.0;
    if (abs(denom) > 1.0e-6) {
        s = clamp((rdra * paba - rba * dot(pa, rd)) / denom, 0.0, 1.0);
    }
    let q = a + ba * s;
    let t = max(dot(q - ro, rd), 0.0);
    return vec2<f32>(length(ro + rd * t - q), t);
}

/// Transmissive spheres are in the one sphere buffer, but their glass path is
/// not an opaque section. Trace them directly so the primary ray reaches the
/// same boundary the optics/caustic already read.
fn trace_glass(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> Hit {
    var hit = empty_hit(tmax);
    let count = u32(camera.misc.w);
    for (var i = 0u; i < count; i = i + 1u) {
        let sphere = spheres[i];
        if (sphere.medium.x <= 0.0) {
            continue;
        }
        // The glass body is a solid high-index boundary; use the bounding
        // sphere so the surface-detail march cannot hide the whole ball.
        let oc = ro - sphere.center_radius.xyz;
        let b = dot(oc, rd);
        let c = dot(oc, oc) - sphere.center_radius.w * sphere.center_radius.w;
        let disc = b * b - c;
        if (disc < 0.0) {
            continue;
        }
        let t = -b - sqrt(disc);
        if (t <= 0.05 || t >= hit.t) {
            continue;
        }
        hit.valid = true;
        hit.t = t;
        hit.p = ro + rd * t;
        hit.n = normalize(hit.p - sphere.center_radius.xyz);
        hit.sphere = i;
        hit.kind = 7u;
        hit.color = sphere.albedo_emission.rgb;
        hit.emission = sphere.albedo_emission.w;
    }
    return hit;
}

fn trace_mode(ro: vec3<f32>, rd: vec3<f32>, primary: bool) -> Hit {
    // One observed-BVH site for every renderer mode. Mesh instances share the
    // same page traversal; a per-instance kind 0 is not a second ray query.
    var hit = trace_observed(ro, rd, 1.0e6);
    if (camera.level_params.x <= 0.5) {
        let shell = intersect_room(ro, rd);
        if (shell.valid && shell.t < hit.t) {
            hit = shell;
        }
    }
    let glass = trace_glass(ro, rd, hit.t);
    if (glass.valid && glass.t < hit.t) {
        hit = glass;
    }
    let instance_count = min(section_table.count, 32u);
    for (var i = 0u; i < instance_count; i = i + 1u) {
        let instance = section_table.instances[i];
        if (instance.template_index >= section_table.template_count) {
            continue;
        }
        let section = section_table.templates[instance.template_index];
        var candidate = empty_hit(hit.t);
        if (section.kind == 1u) {
            if ((section.flags & SECTION_PRIMITIVE_MASK) == SECTION_PRIMITIVE_SPHERE) {
                candidate = trace_sphere(ro, rd, hit.t, instance.base, instance.count);
            } else if (primary) {
                candidate = trace_implicit(ro, rd, hit.t, instance.base, instance.count);
            } else {
                candidate = trace_implicit_rigid(ro, rd, hit.t, instance.base, instance.count);
            }
        } else if (section.kind == 3u) {
            candidate = trace_terrain(ro, rd, hit.t);
        }
        if (candidate.valid && candidate.t < hit.t) {
            hit = candidate;
        }
    }
    return hit;
}

fn trace_primary(ro: vec3<f32>, rd: vec3<f32>) -> Hit {
    return trace_mode(ro, rd, true);
}

fn trace(ro: vec3<f32>, rd: vec3<f32>) -> Hit {
    return trace_mode(ro, rd, false);
}

/// Bilinear measured depth at a view uv (metres; 0 = no measurement). A hole
/// is not a surface: invalid taps drop their weight instead of pulling the
/// range toward zero.
fn depth_surface_sample(
    slot: u32,
    uv: vec2<f32>,
    src: vec2<f32>,
    depth_size: vec2<f32>,
) -> f32 {
    let px = uv / src * depth_size - vec2<f32>(0.5);
    let cell = floor(px);
    let f = px - cell;
    let base = vec2<i32>(cell);
    let limit = vec2<i32>(depth_size) - vec2<i32>(1);
    var sum = 0.0;
    var weight = 0.0;
    for (var j = 0; j < 2; j++) {
        for (var i = 0; i < 2; i++) {
            let c = clamp(base + vec2<i32>(i, j), vec2<i32>(0), limit);
            let v = textureLoad(wit_depth, c, i32(slot), 0).x;
            if (v > 0.05 && v < 1.0e5) {
                let w = select(1.0 - f.x, f.x, i == 1) * select(1.0 - f.y, f.y, j == 1);
                sum += v * w;
                weight += w;
            }
        }
    }
    return select(0.0, sum / weight, weight > 0.0);
}

/// The observed depth-field crossing along a ray: the first parameter where
/// the ray passes from in front of a recorded view's measured range to behind
/// it. That transition is a visibility claim the range image makes; the
/// crossing is the surface. Returns 0 when no view's depth stops the ray.
fn observed_depth_crossing(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> f32 {
    // Geometry uses the nearest four slots with a compact-support weight whose
    // radius is the *fifth* slot's distance (unstructured-lumigraph law). The
    // fourth view therefore enters and leaves at exactly zero weight, so no
    // slot swap can step the surface; on a 1D path the four nearest sit
    // strictly inside that radius at every midpoint.
    let count = min(u32(wit.control.x), 4u);
    let gauge = wit.control.y;
    var ts = array<f32, 4>(1.0e9, 1.0e9, 1.0e9, 1.0e9);
    for (var s = 0u; s < 4u; s++) {
        if (s >= count) {
            break;
        }
        let b = s * 5u;
        let pos = wit.slots[b].xyz;
        let layer = u32(wit.slots[b].w);
        let right = wit.slots[b + 1u].xyz;
        let focal = wit.slots[b + 1u].w;
        let up = wit.slots[b + 2u].xyz;
        let cx = wit.slots[b + 2u].w;
        let fwd = wit.slots[b + 3u].xyz;
        let cy = wit.slots[b + 3u].w;
        let src = wit.slots[b + 4u].xy;
        let depth_size = wit.slots[b + 4u].zw;
        let align = max(abs(dot(rd, fwd)), 0.18);
        // Start inside the room, not at the eye: a camera at an observed pose
        // must not read its own near plane as a surface.
        var t = 0.25;
        var prev_t = t;
        var prev_sep = 1.0;
        var have_prev = false;
        for (var i = 0u; i < 40u; i++) {
            let p = ro + rd * t;
            let off = p - pos;
            let zc = dot(off, fwd);
            var next = t + 0.16 * t + 0.12;
            var sep = 1.0;
            var valid = false;
            if (zc > 0.05) {
                let u = cx + focal * dot(off, right) / zc;
                let v = cy - focal * dot(off, up) / zc;
                if (u >= 1.0 && v >= 1.0 && u < src.x - 2.0 && v < src.y - 2.0) {
                    let d = depth_surface_sample(layer, vec2<f32>(u, v), src, depth_size);
                    if (d > 0.0) {
                        sep = zc - d * gauge;
                        valid = true;
                    }
                }
            }
            if (!valid) {
                have_prev = false;
            } else {
                if (have_prev && prev_sep < 0.0 && sep >= 0.0) {
                    var lo = prev_t;
                    var hi = t;
                    for (var k = 0u; k < 10u; k++) {
                        let mid = 0.5 * (lo + hi);
                        let mp = ro + rd * mid;
                        let mo = mp - pos;
                        let mz = dot(mo, fwd);
                        var ms = 1.0;
                        if (mz > 0.05) {
                            let mu = cx + focal * dot(mo, right) / mz;
                            let mv = cy - focal * dot(mo, up) / mz;
                            if (mu >= 1.0 && mv >= 1.0
                                && mu < src.x - 2.0 && mv < src.y - 2.0) {
                                let md = depth_surface_sample(
                                    layer,
                                    vec2<f32>(mu, mv),
                                    src,
                                    depth_size,
                                );
                                if (md > 0.0) {
                                    ms = mz - md * gauge;
                                }
                            }
                        }
                        if (ms < 0.0) {
                            lo = mid;
                        } else {
                            hi = mid;
                        }
                    }
                    ts[s] = 0.5 * (lo + hi);
                    break;
                }
                // In front of the measurement: the axis distance to it is the
                // step that lands on the surface, so a plane converges in one.
                if (sep < 0.0) {
                    next = t + clamp(-sep / align, 0.04, 1.0 + 0.15 * t);
                }
                prev_sep = sep;
                have_prev = true;
            }
            if (next >= tmax) {
                break;
            }
            prev_t = t;
            t = next;
        }
    }
    // The crossing is the views' weighted mean. The weight is the
    // unstructured-lumigraph compact support against the fifth slot's radius:
    // a view at the support edge contributes exactly zero, so the mean is
    // continuous across every slot swap (measured: the 8.6 midpoint spike of
    // the hard nearest pick).
    let tau = select(
        0.5,
        length(wit.slots[5u * 5u].xyz - ro),
        wit.control.x > 4.5,
    );
    var sum = 0.0;
    var weight = 0.0;
    for (var s = 0u; s < count; s++) {
        if (ts[s] >= 1.0e8) {
            continue;
        }
        let d = length(wit.slots[s * 5u].xyz - ro);
        let w = max(0.0, 1.0 - d / max(tau, 1.0e-3));
        sum += ts[s] * w * w;
        weight += w * w;
    }
    return select(0.0, sum / weight, weight > 0.0);
}

/// The product's primary hit. A recorded view's measured depth crossing is
/// observed geometry: it is authoritative over any inferred mesh/field hit,
/// because a hypothesis never occludes a measurement. The crossing carries
/// its own texel as radiance and the observed-radiance sentinel as page, so
/// shading passes it through unchanged. Outside observed support the crossing
/// is absent and the inferred hit stands.
fn observed_depth_hit(ro: vec3<f32>, rd: vec3<f32>, mesh: Hit) -> Hit {
    var hit = empty_hit(1.0e4);
    let limit = 1.0e4;
    let t = observed_depth_crossing(ro, rd, limit);
    if (!(t > 0.0) || t >= limit) {
        return hit;
    }
    let p = ro + rd * t;
    // Radiance from the views that measured this crossing point. A hard
    // nearest-view pick pops when the camera crosses a view's Voronoi
    // boundary (measured: twitch 15.6 at the 0002/0003 midpoint); the weights
    // are continuous in the camera's distance to each view, so the radiance
    // is too. Agreement fades a view out smoothly at its tolerance edge.
    var colour = vec3<f32>(0.0);
    var total = 0.0;
    // Radiance uses the same compact support, wider: seven views inside the
    // eighth slot's radius. A view entering/leaving the pool is at the radius,
    // where its weight is exactly zero; no truncation step reaches a pixel.
    let count = min(u32(wit.control.x), 7u);
    // Compact witness support: the eighth-slot radius keeps the pool
    // continuous near the capture, but clamp it so observed radiance fades
    // out once the camera leaves the observed envelope instead of painting
    // floating depth-map shards from arbitrary distances.
    let tau_rad = select(
        0.25,
        max(length(wit.slots[7u * 5u].xyz - ro), 0.05),
        wit.control.x > 7.5,
    );
    if (count == 0u || length(wit.slots[0].xyz - ro) >= tau_rad) {
        return hit;
    }
    for (var s = 0u; s < 7u; s++) {
        if (s >= count) {
            break;
        }
        let b = s * 5u;
        let pos = wit.slots[b].xyz;
        let right = wit.slots[b + 1u].xyz;
        let focal = wit.slots[b + 1u].w;
        let up = wit.slots[b + 2u].xyz;
        let cx = wit.slots[b + 2u].w;
        let fwd = wit.slots[b + 3u].xyz;
        let cy = wit.slots[b + 3u].w;
        let src = wit.slots[b + 4u].xy;
        let depth_size = wit.slots[b + 4u].zw;
        let off = p - pos;
        let zc = dot(off, fwd);
        if (zc <= 0.05) {
            continue;
        }
        let u = cx + focal * dot(off, right) / zc;
        let v = cy - focal * dot(off, up) / zc;
        if (u < 0.0 || v < 0.0 || u >= src.x || v >= src.y) {
            continue;
        }
        let d = depth_surface_sample(
            u32(wit.slots[b].w),
            vec2<f32>(u, v),
            src,
            depth_size,
        );
        if (d <= 0.0) {
            continue;
        }
        // A view that agrees with the crossing at this point saw the same
        // surface; it is a second measurement of the same radiance. The
        // agreement is a soft confidence, not a cutoff: a hard edge in the
        // weights is a pop when a view crosses it.
        let agree = abs(zc - d * wit.control.y) / (0.05 + 0.02 * zc);
        let eye = pos - ro;
        let slot = max(0.0, 1.0 - length(eye) / max(tau_rad, 1.0e-3));
        let weight = slot * slot * exp(-agree * agree);
        let sample = textureSampleLevel(
            wit_color,
            samp,
            vec2<f32>(u, v) / src,
            i32(wit.slots[b].w),
            0.0,
        );
        // Alpha 0 is the observer's own face (viewmodel, HUD, border): it is
        // not observed world radiance and must never be reprojected.
        if (sample.a < 0.5) {
            continue;
        }
        colour += sample.rgb * weight;
        total += weight;
    }
    if (total <= 0.0) {
        return hit;
    }
    colour = colour / total;
    hit.valid = true;
    hit.t = t;
    hit.p = p;
    // The radiance already carries the light it saw; the face is the
    // measurement's, not a shading normal.
    hit.n = -rd;
    hit.kind = 9u;
    hit.color = colour;
    hit.page = 0xFFFFFFFEu;
    return hit;
}

/// The forward product's trace: the mesh/field surface, replaced by the
/// observed depth-field crossing where the footage can speak for the pixel.
fn trace_product(ro: vec3<f32>, rd: vec3<f32>) -> Hit {
    var hit = trace(ro, rd);
    if (wit.control.z > 0.5 && wit.control2.w < 0.5 && wit.control.x > 0.5 && holon_params.gi.w == 0u) {
        let measured = observed_depth_hit(ro, rd, hit);
        if (measured.valid) {
            hit = measured;
        }
    }
    return hit;
}

fn sphere_radius(p: vec3<f32>, sphere: Sphere) -> f32 {
    if (sphere.surface.w < 0.5) {
        return sphere.center_radius.w;
    }
    let q1 = sphere.surface.y * dot(p, sphere.surface_axis.xyz) + sphere.surface.z;
    // A second, off-axis octave: a blown sphere is not one perfect sine.
    let second_axis = normalize(vec3<f32>(
        sphere.surface_axis.z + 0.31,
        sphere.surface_axis.x - 0.17,
        sphere.surface_axis.y + 0.43,
    ));
    let q2 = sphere.surface.y * 0.63 * dot(p, second_axis) + sphere.surface.z * 1.7;
    let wave = 1.0 + sphere.surface.x * (0.7 * sin(q1) + 0.3 * sin(q2));
    return sphere.center_radius.w * max(wave, 0.05);
}

fn sphere_field(p: vec3<f32>, sphere: Sphere) -> f32 {
    return length(p - sphere.center_radius.xyz) - sphere_radius(p, sphere);
}

fn sphere_normal(p: vec3<f32>, sphere: Sphere) -> vec3<f32> {
    let e = 0.006;
    let dx = sphere_field(p + vec3<f32>(e, 0.0, 0.0), sphere)
        - sphere_field(p - vec3<f32>(e, 0.0, 0.0), sphere);
    let dy = sphere_field(p + vec3<f32>(0.0, e, 0.0), sphere)
        - sphere_field(p - vec3<f32>(0.0, e, 0.0), sphere);
    let dz = sphere_field(p + vec3<f32>(0.0, 0.0, e), sphere)
        - sphere_field(p - vec3<f32>(0.0, 0.0, e), sphere);
    return normalize(vec3<f32>(dx, dy, dz));
}

fn sphere_entry(ro: vec3<f32>, rd: vec3<f32>, tmax: f32, sphere: Sphere) -> f32 {
    let bound = sphere.center_radius.w * (1.0 + abs(sphere.surface.x));
    let oc = ro - sphere.center_radius.xyz;
    let b = dot(oc, rd);
    let c = dot(oc, oc) - bound * bound;
    let disc = b * b - c;
    if (disc < 0.0) {
        return -1.0;
    }
    let root = sqrt(disc);
    var t = max(-b - root, 0.05);
    let limit = min(-b + root, tmax);
    if (limit <= t) {
        return -1.0;
    }
    if (sphere_field(ro + rd * t, sphere) <= 0.0) {
        return t;
    }
    let step = max((limit - t) / f32(SPHERE_MARCH_STEPS), MIN_MARCH_STEP);
    for (var i = 0u; i < SPHERE_MARCH_STEPS; i = i + 1u) {
        let next_t = min(t + step, limit);
        if (sphere_field(ro + rd * next_t, sphere) <= 0.0) {
            var lo = t;
            var hi = next_t;
            for (var j = 0u; j < BISECTION_STEPS; j = j + 1u) {
                let mid = (lo + hi) * 0.5;
                if (sphere_field(ro + rd * mid, sphere) <= 0.0) {
                    hi = mid;
                } else {
                    lo = mid;
                }
            }
            return (lo + hi) * 0.5;
        }
        t = next_t;
        if (t >= limit) {
            break;
        }
    }
    return -1.0;
}

fn sphere_exit(ro: vec3<f32>, rd: vec3<f32>, sphere: Sphere) -> f32 {
    let bound = sphere.center_radius.w * (1.0 + abs(sphere.surface.x));
    var t = GLASS_EPSILON;
    let limit = 2.0 * bound + 0.2;
    let step = SPHERE_EXIT_STEP;
    for (var i = 0u; i < SPHERE_EXIT_STEPS; i = i + 1u) {
        let next_t = t + step;
        if (sphere_field(ro + rd * next_t, sphere) >= 0.0) {
            var lo = t;
            var hi = next_t;
            for (var j = 0u; j < BISECTION_STEPS; j = j + 1u) {
                let mid = (lo + hi) * 0.5;
                if (sphere_field(ro + rd * mid, sphere) >= 0.0) {
                    hi = mid;
                } else {
                    lo = mid;
                }
            }
            return (lo + hi) * 0.5;
        }
        t = next_t;
        if (t > limit) {
            break;
        }
    }
    return -1.0;
}

/// The one radiance element at a refractive boundary (grade-0/1/2 summary).
/// The CPU schema is `rheo_dzog::CliffordRadiance`; this is its f32 GPU form.
struct CliffordRadiance {
    scalar_coherence: vec4<f32>, // L0 rgb, coherence
    flux_dir_conc: vec4<f32>,    // J, concentration
    bivector_lobe: vec4<f32>,    // B, secondary ratio
    horizon_disp: vec4<f32>,     // mean free path, jacobian^-1, disp, age
};

/// Reflection sandwich: `v' = -n v n` for a unit normal.
fn clifford_reflect(v: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    return v - 2.0 * n * dot(n, v);
}

/// The Snell versor `cos(delta/2) + sin(delta/2) B`, as a rotor quaternion.
fn snell_versor(rd: vec3<f32>, n: vec3<f32>, eta: f32) -> vec4<f32> {
    let cos_i = clamp(-dot(rd, n), -1.0, 1.0);
    let sin2_t = eta * eta * (1.0 - cos_i * cos_i);
    let cos_t = sqrt(max(1.0 - sin2_t, 0.0));
    let delta = acos(clamp(cos_t, -1.0, 1.0)) - acos(cos_i);
    let axis = cross(rd, n);
    let len = length(axis);
    if (len < 1.0e-9) {
        return vec4<f32>(1.0, 0.0, 0.0, 0.0);
    }
    let a = axis / len;
    let half = 0.5 * delta;
    return vec4<f32>(cos(half), a * sin(half));
}

/// Rotate by the versor: the quaternion sandwich `q v q^-1`.
fn versor_rotate(v: vec3<f32>, q: vec4<f32>) -> vec3<f32> {
    let u = q.yzw;
    let uv = cross(u, v);
    let uuv = cross(u, uv);
    return v + 2.0 * (q.x * uv + uuv);
}

/// `|det DPhi|^-1` for a spherical refractor at the receiver distance; the
/// paraxial focus is `f = n R / (2 (n - 1))`.
fn curvature_jacobian(radius: f32, distance: f32, ior: f32) -> f32 {
    let r = max(radius, 1.0e-4);
    let n = max(ior, 1.0);
    let f = n * r / (2.0 * (n - 1.0));
    let m = max(abs(1.0 - distance / f), 1.0e-4);
    return 1.0 / (m * m);
}

fn refract_dir(rd: vec3<f32>, n: vec3<f32>, eta: f32) -> vec3<f32> {
    let cosi = clamp(dot(-rd, n), -1.0, 1.0);
    let k = 1.0 - eta * eta * (1.0 - cosi * cosi);
    if (k < 0.0) {
        return vec3<f32>(0.0);
    }
    return normalize(versor_rotate(rd, snell_versor(rd, n, eta)));
}

/// Exact unpolarized dielectric Fresnel reflectance, shared with
/// MaterialSection::fresnel_reflectance on the CPU.
fn fresnel_dielectric(cos_i: f32, n1: f32, n2: f32) -> f32 {
    let eta = n1 / max(n2, 1.0e-4);
    let sin2_t = eta * eta * (1.0 - cos_i * cos_i);
    if (sin2_t >= 1.0) {
        return 1.0;
    }
    let cos_t = sqrt(1.0 - sin2_t);
    let rs = (n1 * cos_i - n2 * cos_t) / (n1 * cos_i + n2 * cos_t);
    let rp = (n1 * cos_t - n2 * cos_i) / (n1 * cos_t + n2 * cos_i);
    return 0.5 * (rs * rs + rp * rp);
}

fn opaque_occlusion(
    p: vec3<f32>,
    light: vec3<f32>,
    n: vec3<f32>,
    light_index: u32,
    use_field: bool,
) -> f32 {
    let origin = p + n * SHADOW_EPSILON;
    let delta = light - origin;
    let distance = length(delta);
    if (distance <= SURFACE_EPSILON) {
        return 1.0;
    }
    // A light is a source relation with a finite emitting radius. Its own
    // emission boundary is where the ray ends, not an occluder at its centre.
    let radius = select(
        0.0,
        lights[light_index].position.w,
        light_index != 0xFFFFFFFFu,
    );
    let reach = max(distance - max(radius, SURFACE_EPSILON), 0.0);
    return opaque_occlusion_dir(origin, delta / distance, reach, true, light_index, use_field);
}

// The shadow field is the section table's coarse visibility stratum. It
// answers for the one light the active set selected; every other light keeps
// the observed ray. 1 = visible.
fn field_visibility(p: vec3<f32>, light_index: u32) -> u32 {
    var slot = 0xFFFFFFFFu;
    for (var i = 0u; i < section_table.shadow_light_count; i = i + 1u) {
        if (section_table.shadow_lights[i] == light_index) {
            slot = i;
        }
    }
    if (section_table.count == 0u || slot == 0xFFFFFFFFu) {
        return 1u;
    }
    let dims = section_table.dims;
    let uv = (p - camera.room_min.xyz)
        / (camera.room_max.xyz - camera.room_min.xyz);
    let cell = clamp(
        uv * vec3<f32>(dims),
        vec3<f32>(0.0),
        vec3<f32>(dims) - vec3<f32>(1.0),
    );
    let index = slot * dims.x * dims.y * dims.z
        + u32(cell.x) + dims.x * (u32(cell.y) + dims.y * u32(cell.z));
    return shadow_visibility[index / 4u][index % 4u];
}

/// One occupancy bit of the point support, at the lattice the host baked.
///
/// The lattice is the room box divided into `camera.sky_params.w` cells; the
/// bits live in the sky slot of the visibility buffer, four bytes per vec4.
/// Both the host packer and this reader derive the dims from the same rule
/// (`ceil(extent / cell)`), so there is no second description of the field.
fn sky_bit(p: vec3<u32>, dims: vec3<u32>) -> bool {
    let index = p.x + dims.x * (p.y + dims.y * p.z);
    if (index >= 131072u) {
        return false;
    }
    let flat = 3u * 4096u + index / 32u;
    let word = shadow_visibility[flat / 4u][flat % 4u];
    return (word & (1u << (index % 32u))) != 0u;
}

/// Does a ray from `p` along `d` meet occupied support before `reach`?
///
/// One Amanatides-Woo traversal of the point-support occupancy. The slats the
/// triangle mesh cannot carry are one or two cells wide, so this is the
/// operator's honest support: the reconstruction's points, not its projection.
fn sky_blocked(p: vec3<f32>, d: vec3<f32>, reach: f32) -> bool {
    let cell = camera.sky_params.w;
    if (cell <= 0.0) {
        return false;
    }
    let extent = camera.room_max.xyz - camera.room_min.xyz;
    let dims = vec3<i32>(max(ceil(extent / cell), vec3<f32>(1.0)));
    // Start one cell out: the surface's own closed cell is not an occluder.
    let local = (p + d * (cell * 1.5) - camera.room_min.xyz) / cell;
    let start = floor(local);
    var voxel = array<i32, 3>(i32(start.x), i32(start.y), i32(start.z));
    var step = array<i32, 3>(0, 0, 0);
    var t_max = array<f32, 3>(1.0e30, 1.0e30, 1.0e30);
    var t_delta = array<f32, 3>(1.0e30, 1.0e30, 1.0e30);
    let dd = array<f32, 3>(d.x, d.y, d.z);
    let ll = array<f32, 3>(local.x, local.y, local.z);
    for (var a = 0u; a < 3u; a = a + 1u) {
        if (abs(dd[a]) > 1.0e-7) {
            step[a] = select(-1, 1, dd[a] > 0.0);
            let forward = select(ll[a] - f32(voxel[a]), f32(voxel[a]) + 1.0 - ll[a],
                                  dd[a] > 0.0);
            t_max[a] = forward / abs(dd[a]);
            t_delta[a] = 1.0 / abs(dd[a]);
        }
    }
    let limit = reach / cell;
    for (var i = 0u; i < 256u; i = i + 1u) {
        let axis = select(select(2u, 1u, t_max[1] < t_max[2]), 0u,
                          t_max[0] < min(t_max[1], t_max[2]));
        if (t_max[axis] > limit) {
            return false;
        }
        voxel[axis] = voxel[axis] + step[axis];
        t_max[axis] = t_max[axis] + t_delta[axis];
        if (voxel[0] < 0 || voxel[1] < 0 || voxel[2] < 0
            || voxel[0] >= dims.x || voxel[1] >= dims.y || voxel[2] >= dims.z) {
            return false;
        }
        if (sky_bit(vec3<u32>(u32(voxel[0]), u32(voxel[1]), u32(voxel[2])),
                    vec3<u32>(dims))) {
            return true;
        }
    }
    return false;
}

/// The support cell's open fraction at a world point. The aperture texture is
/// the one Occupancy::Aperture record the GI probes already read; the direct
/// shadow ray reads the same record, so a partial cell is not binary twice.
fn aperture_fraction_at(p: vec3<f32>) -> f32 {
    let dims = vec3<u32>(camera.gi_dims.xyz);
    let uv = (p - camera.room_min.xyz)
        / (camera.room_max.xyz - camera.room_min.xyz);
    if (any(uv < vec3<f32>(0.0)) || any(uv > vec3<f32>(1.0))) {
        return 0.0;
    }
    let cell = min(vec3<u32>(uv * vec3<f32>(dims)), dims - vec3<u32>(1u));
    return textureLoad(gi_aperture_tex, cell, 0).r;
}

// V2.2 contact AO. One plane is a wall; two or more planes form a wedge.
const CONTACT_AO: u32 = 1u;
const CONTACT_AO_STRENGTH: f32 = 0.5;
const CONTACT_BEVEL: u32 = 1u;

/// The one Field–Region Complex's boundary transmission along a shadow ray.
/// It is a read-only stratum: a 3D DDA over the dense cell index, multiplying
/// the transmission of every plane the ray crosses. Count 0 is the v1 product
fn holon_hash3(p: vec3<f32>) -> f32 {
    let q = fract(p * vec3<f32>(0.1031, 0.1030, 0.0973));
    let r = q + dot(q, q.yzx + vec3<f32>(33.33));
    return fract((r.x + r.y) * r.z);
}

fn holon_noise3(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (vec3<f32>(3.0) - 2.0 * f);
    let n000 = holon_hash3(i + vec3<f32>(0.0, 0.0, 0.0));
    let n100 = holon_hash3(i + vec3<f32>(1.0, 0.0, 0.0));
    let n010 = holon_hash3(i + vec3<f32>(0.0, 1.0, 0.0));
    let n110 = holon_hash3(i + vec3<f32>(1.0, 1.0, 0.0));
    let n001 = holon_hash3(i + vec3<f32>(0.0, 0.0, 1.0));
    let n101 = holon_hash3(i + vec3<f32>(1.0, 0.0, 1.0));
    let n011 = holon_hash3(i + vec3<f32>(0.0, 1.0, 1.0));
    let n111 = holon_hash3(i + vec3<f32>(1.0, 1.0, 1.0));
    let nx00 = mix(n000, n100, u.x);
    let nx10 = mix(n010, n110, u.x);
    let nx01 = mix(n001, n101, u.x);
    let nx11 = mix(n011, n111, u.x);
    return mix(mix(nx00, nx10, u.y), mix(nx01, nx11, u.y), u.z);
}

fn holon_fbm3(p: vec3<f32>) -> f32 {
    var v = 0.0;
    var a = 0.5;
    var q = p;
    for (var i = 0u; i < 4u; i = i + 1u) {
        v += a * holon_noise3(q);
        q = q * 2.07 + vec3<f32>(13.1, 7.7, 5.3);
        a *= 0.5;
    }
    return v;
}

/// Trilinearly blend `header.distinction` across the 8 surrounding occupied
/// HolonRegion cells so 0.25 m cell boundaries dissolve into a continuous field.
fn holon_trilinear_appearance(
    p: vec3<f32>,
    dims: vec3<u32>,
    base: vec3<f32>,
    cell: f32,
    fallback: vec4<f32>,
) -> vec4<f32> {
    let q = (p - base) / cell - vec3<f32>(0.5);
    let i0 = vec3<i32>(floor(q));
    let f = clamp(fract(q), vec3<f32>(0.0), vec3<f32>(1.0));
    var sum = vec4<f32>(0.0);
    var wsum = 0.0;
    for (var dz = 0; dz <= 1; dz = dz + 1) {
        let wz = select(1.0 - f.z, f.z, dz == 1);
        let cz = i0.z + dz;
        if (cz < 0 || cz >= i32(dims.z)) { continue; }
        for (var dy = 0; dy <= 1; dy = dy + 1) {
            let wy = select(1.0 - f.y, f.y, dy == 1);
            let cy = i0.y + dy;
            if (cy < 0 || cy >= i32(dims.y)) { continue; }
            for (var dx = 0; dx <= 1; dx = dx + 1) {
                let wx = select(1.0 - f.x, f.x, dx == 1);
                let cx = i0.x + dx;
                if (cx < 0 || cx >= i32(dims.x)) { continue; }
                let lin = u32(cz) * dims.x * dims.y + u32(cy) * dims.x + u32(cx);
                let cid = holon_index[lin];
                if (cid != 0u) {
                    let w = wx * wy * wz;
                    sum += holon_headers[cid - 1u].distinction * w;
                    wsum += w;
                }
            }
        }
    }
    if (wsum > 1.0e-4) {
        return sum / wsum;
    }
    return fallback;
}

struct HolonPlaneHit {
    valid: bool,
    t: f32,
    p: vec3<f32>,
    n: vec3<f32>,
    distinction: vec4<f32>,
    material: u32,
    role: u32,
};

/// Test every stored plane of one HolonComplex cell against a ray. Returns
/// the nearest valid intersection; `max_t` clips against an already closer hit.
fn holon_region_hit(
    v: vec3<i32>,
    ro: vec3<f32>,
    rd: vec3<f32>,
    t_enter: f32,
    t_exit: f32,
    margin: f32,
    max_t: f32,
) -> HolonPlaneHit {
    var out = HolonPlaneHit(
        false,
        max_t,
        vec3<f32>(0.0),
        vec3<f32>(0.0, 1.0, 0.0),
        vec4<f32>(0.8, 0.8, 0.0, 1.0),
        0u,
        0u,
    );
    let dims = holon_params.dims_counts.xyz;
    let dims_i = vec3<i32>(i32(dims.x), i32(dims.y), i32(dims.z));
    if (any(v < vec3<i32>(0)) || any(v >= dims_i)) {
        return out;
    }
    let base = holon_params.origin_cell.xyz;
    let cell = max(holon_params.origin_cell.w, 1.0e-4);
    let linear = u32(v.z) * dims.x * dims.y + u32(v.y) * dims.x + u32(v.x);
    let id = holon_index[linear];
    if (id == 0u) {
        return out;
    }
    let header = holon_headers[id - 1u];
    if (holon_params.gi.z != 0u && header.counts.z == 0u) {
        return out;
    }
    let offset = header.aux.y;
    let plane_count = min(header.counts.x, 4u);
    let cell_lo = base + vec3<f32>(v) * cell;
    let cell_hi = cell_lo + vec3<f32>(cell);
    let local_ro = ro - base;
    for (var pi = 0u; pi < plane_count; pi = pi + 1u) {
        let plane = holon_planes[offset + pi];
        var n = plane.plane.xyz;
        let nlen = length(n);
        if (nlen <= 1.0e-5) {
            continue;
        }
        n = n / nlen;
        let denom = dot(n, rd);
        if (abs(denom) <= 1.0e-4) {
            continue;
        }
        let t_plane = -(dot(n, local_ro) + plane.plane.w / nlen) / denom;
        if (t_plane < t_enter || t_plane > t_exit + margin || t_plane >= out.t) {
            continue;
        }
        let p_plane = ro + rd * t_plane;
        if (any(p_plane < cell_lo - vec3<f32>(margin))
            || any(p_plane > cell_hi + vec3<f32>(margin)))
        {
            continue;
        }
        out.valid = true;
        out.t = t_plane;
        out.p = p_plane;
        out.n = n;
        out.distinction = header.distinction;
        out.material = header.counts.y;
        out.role = header.counts.w;
    }
    return out;
}

/// Preserve the seed material's chromaticity while setting the display
/// luminance for one architectural role.
fn role_luma_base(seed_rgb: vec3<f32>, level: f32) -> vec3<f32> {
    let seed_luma = max(dot(seed_rgb, vec3<f32>(0.2126, 0.7152, 0.0722)), 0.04);
    // Architectural reflectance carries the observed material's chromaticity:
    // clamp extreme chromatic ratios before scaling to the requested luminance
    // so observed walls keep their source colour without turning neon.
    let ratio = clamp(seed_rgb / max(seed_luma, 0.04), vec3<f32>(0.50), vec3<f32>(2.00));
    let tint = mix(vec3<f32>(1.0), ratio, 0.55);
    return clamp(tint * level * ROLE_REFLECTANCE_GAIN, vec3<f32>(0.012), vec3<f32>(0.90));
}

/// Exact-architecture contact ambient occlusion: short cosine-weighted rays
/// against the arch BVH. Continuous in world space and driven by the actual
/// floor/wall/column geometry, so there is no support-cell grid or periodic
/// metric banding. Rays that hit near the surface occlude strongly; the
/// contribution falls smoothly to zero at the contact radius.
const ARCH_CONTACT_AO_ENABLED: u32 = 1u;
const ARCH_CONTACT_AO_STRENGTH: f32 = 0.86;
const ARCH_CONTACT_AO_RADIUS: f32 = 0.58;
const ARCH_CONTACT_AO_BIAS: f32 = 0.018;
const ARCH_CONTACT_AO_RAYS: u32 = 8u;

fn architecture_contact_ao(p: vec3<f32>, n: vec3<f32>) -> f32 {
    if (ARCH_CONTACT_AO_ENABLED == 0u || camera.arch_bvh.w == 0u) {
        return 1.0;
    }
    let origin = p + n * ARCH_CONTACT_AO_BIAS;
    let reference = select(
        vec3<f32>(1.0, 0.0, 0.0),
        vec3<f32>(0.0, 0.0, 1.0),
        abs(n.x) > 0.9,
    );
    let tangent = normalize(cross(reference, n));
    let bitangent = cross(n, tangent);
    var occlusion = 0.0;
    for (var i = 0u; i < ARCH_CONTACT_AO_RAYS; i = i + 1u) {
        let fi = f32(i) + 0.5;
        let cosine = sqrt(fi / f32(ARCH_CONTACT_AO_RAYS));
        let radial = sqrt(max(1.0 - cosine * cosine, 0.0));
        let azimuth = f32(i) * 2.39996323;
        let dir = normalize(
            tangent * (cos(azimuth) * radial)
            + bitangent * (sin(azimuth) * radial)
            + n * cosine
        );
        let hit = trace_architecture_shadow(origin, dir, ARCH_CONTACT_AO_RADIUS);
        if (hit.valid && hit.glass == 0u && hit.emission <= 0.0) {
            let weight = clamp(1.0 - hit.t / ARCH_CONTACT_AO_RADIUS, 0.0, 1.0);
            occlusion += weight;
        }
    }
    occlusion /= f32(ARCH_CONTACT_AO_RAYS);
    return clamp(1.0 - ARCH_CONTACT_AO_STRENGTH * occlusion, 0.0, 1.0);
}

fn q2_contact_ao(p: vec3<f32>, n: vec3<f32>, role: u32) -> f32 {
    // Emissive fixture/screen faces are sources, not occluded receivers.
    if (role == 8u || role == 13u) {
        return 1.0;
    }
    return architecture_contact_ao(p, n);
}

/// Band-limit a procedural sine by its screen-space phase derivative: the
/// mean 0.5 stays while sub-pixel frequencies fade instead of aliasing.
fn resolved_wave(phase: f32) -> f32 {
    let fade = 1.0 - smoothstep(0.8, 2.4, fwidth(phase));
    return 0.5 + 0.5 * sin(phase) * fade;
}

/// Q2-style material law shared by the Holon DDA and the exact continuous
/// architecture triangles. `seed_rgb` is the Holon/seed material essence;
/// `role` selects the architectural surface family. Returns final radiance.
// Explicit architecture material-form descriptors (mirror of
// rheo_dzog::unfoldment::ARCH_FORM_*). Role 10/11/12 shading branches are
// replaced by these material descriptors.
const ARCH_FORM_WALL_MASONRY: u32 = 34u;
const ARCH_FORM_WALL_TIMBER: u32 = 35u;
const ARCH_FORM_CROWN_TRIM: u32 = 36u;
const ARCH_FORM_DARK_REVEAL: u32 = 37u;
const ARCH_FORM_DECAL: u32 = 38u;
const ARCH_FORM_WALL_PANEL: u32 = 39u;
const ARCH_FORM_SCREEN: u32 = 40u;
const ARCH_FORM_RIB: u32 = 41u;
const ARCH_FORM_ACCENT: u32 = 42u;
const ARCH_FORM_VENT: u32 = 43u;
const ARCH_FORM_MACHINE: u32 = 44u;
const TRIM_REFLECTANCE_GAIN: f32 = 1.16;
// Named material/reflectance priors (mirrored in transport_moment registry).
const ROLE_LUMA_FLOOR: f32 = 1.12;
const ROLE_LUMA_CEILING: f32 = 0.125;
const ROLE_LUMA_FACADE: f32 = 0.50;
const ROLE_LUMA_STONE: f32 = 0.30;
const ROLE_LUMA_BEAM: f32 = 0.22;
const ROLE_LUMA_PORTAL_FRAME: f32 = 0.085;
const ROLE_LUMA_REVEAL: f32 = 0.07;
const ROLE_LUMA_CORRIDOR_WALL: f32 = 0.105;
const ROLE_LUMA_WALL: f32 = 0.36;
const ROLE_LUMA_WALL_PANEL: f32 = 0.56;
const ROLE_LUMA_DECAL: f32 = 0.42;
const ROLE_REFLECTANCE_GAIN: f32 = 0.62;
const BRICK_BASE_WIDTH: f32 = 0.52;
const BRICK_ROW_ASPECT: f32 = 0.4615;
const BRICK_JOINT_U: f32 = 0.030;
const BRICK_JOINT_V: f32 = 0.035;
const WOOD_PLANK_WIDTH: f32 = 0.26;
const WOOD_BOARD_ASPECT: f32 = 2.2;
const WOOD_SEAM: f32 = 0.014;
const WOOD_END_SEAM: f32 = 0.010;

/// Legacy DDA role fallback to the explicit material descriptor when only a
/// role index is available (continuous architecture triangles carry form).
fn arch_role_form_descriptor(role: u32) -> f32 {
    if (role == 10u) { return f32(ARCH_FORM_WALL_MASONRY); }
    if (role == 11u) { return f32(ARCH_FORM_CROWN_TRIM); }
    if (role == 12u) { return f32(ARCH_FORM_DARK_REVEAL); }
    return 0.0;
}

fn drip_masonry(wall_coord: f32, y: f32) -> f32 {
    return value_noise2(vec2<f32>(wall_coord * 8.0, y * 0.32));
}

struct ArchReflectance {
    radiance: vec3<f32>,
    normal: vec3<f32>,
};

/// Panel wall relief height: raised coated face, recessed seam, eased bevel.
fn arch_panel_height(wall_coord: f32, y: f32, floor_y: f32, pw: f32) -> f32 {
    let ph = pw * 0.58;
    let u = wall_coord / pw;
    let v = (y - floor_y) / ph;
    let fu = fract(u);
    let fv = fract(v);
    let cel = vec2<f32>(floor(u), floor(v));
    let ex = min(fu, 1.0 - fu);
    let ey = min(fv, 1.0 - fv);
    let seam = max(
        1.0 - smoothstep(0.004, 0.030, ex),
        1.0 - smoothstep(0.005, 0.030, ey),
    );
    let bevel = smoothstep(0.0, 0.12, min(ex, ey));
    var h = 0.55 + 0.45 * bevel - 0.32 * seam;
    let vent_sel = step(0.46, hash21(cel + vec2<f32>(13.0, 7.0)));
    let in_vent = step(0.15, fu) * step(fu, 0.85) * step(0.22, fv) * step(fv, 0.78);
    let slat_v = fract(v * 5.0);
    let slat = smoothstep(0.34, 0.42, min(slat_v, 1.0 - slat_v));
    h -= vent_sel * in_vent * (0.16 + 0.08 * slat);
    let plate_sel = step(0.62, hash21(cel + vec2<f32>(19.0, 5.0)));
    let plate = plate_sel * step(0.10, fu) * step(fu, 0.90) * step(0.10, fv) * step(fv, 0.24);
    h += 0.11 * plate;
    return h;
}

/// Running-bond masonry relief height: raised brick face, recessed mortar and
/// softened arrises.
fn arch_brick_height(wall_coord: f32, y: f32, bw: f32, bh: f32) -> f32 {
    let base_u = wall_coord / bw;
    let base_v = y / bh;
    let row = floor(base_v);
    let odd = row - 2.0 * floor(row * 0.5);
    let bu = base_u + 0.5 * odd;
    let fx = fract(bu);
    let fy = fract(base_v);
    let ex = min(fx, 1.0 - fx);
    let ey = min(fy, 1.0 - fy);
    let joint = max(
        1.0 - smoothstep(0.012, 0.060, ex),
        1.0 - smoothstep(0.014, 0.060, ey),
    );
    let bevel = smoothstep(0.03, 0.14, min(ex, ey));
    return 0.55 + 0.30 * bevel - 0.28 * joint;
}

fn q2_role_reflectance(
    role: u32,
    seed_rgb: vec3<f32>,
    p_hit: vec3<f32>,
    n: vec3<f32>,
    ao: f32,
    form_scale: f32,
    form_kind: f32,
) -> ArchReflectance {
    // Distance band-limit: fine material bands fade to their mean before the
    // pixel footprint aliases, preventing texture crawling at depth.
    let detail_fade = 1.0 - smoothstep(10.0, 36.0, length(p_hit - camera.position_time.xyz));
    let descriptor = u32(form_kind + 0.5);
    let is_floor = n.y > 0.65;
    let is_ceiling = n.y < -0.65;
    // Horizontal tangent of a vertical boundary: constant world
    // scale along the wall, so diagonal walls do not shear UVs.
    let wall_tangent_raw = vec3<f32>(n.z, 0.0, -n.x);
    let wall_tangent =
        wall_tangent_raw / max(length(wall_tangent_raw), 1.0e-4);
    let wall_coord = dot(p_hit, wall_tangent);
    let mat_lum = dot(seed_rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
    let pixel_span = length(fwidth(p_hit));
    let grain_keep = 1.0 - smoothstep(0.8, 2.4, pixel_span * 41.0);
    let mottle_keep = 1.0 - smoothstep(0.8, 2.4, pixel_span * 9.0);
    let grain = mix(0.5, holon_fbm3(p_hit * 41.0), grain_keep);
    let mottle = mix(0.5, holon_fbm3(p_hit * 9.0), mottle_keep);
    let mid_keep = 1.0 - smoothstep(0.8, 2.4, pixel_span * 17.0);
    let mid = mix(0.5, holon_fbm3(p_hit * 17.0), mid_keep);
    let patina = holon_fbm3(vec3<f32>(p_hit.x * 1.7, p_hit.y * 1.1, p_hit.z * 1.7 + 4.0));
    let s_eps = 0.015;
    let s_gh = holon_fbm3(p_hit * 41.0);
    let s_gx = holon_fbm3((p_hit + vec3<f32>(s_eps, 0.0, 0.0)) * 41.0) - s_gh;
    let s_gy = holon_fbm3((p_hit + vec3<f32>(0.0, s_eps, 0.0)) * 41.0) - s_gh;
    let s_gz = holon_fbm3((p_hit + vec3<f32>(0.0, 0.0, s_eps)) * 41.0) - s_gh;
    let grain_bump = vec3<f32>(s_gx, s_gy, s_gz) * grain_keep;
    var n_bump = n;
    var radiance = vec3<f32>(0.0);
    // Reflectance from the seed Holon material record: each architectural
    // role normalizes the seed chromaticity to a physically meaningful
    // albedo; the one transport (lamps, sun, sky, GI, emission) applies
    // light later.
    if ((is_floor || role == 1u || role == 9u) && role != 8u && descriptor != ARCH_FORM_DECAL) {
        if (holon_params.arch4.w > 0.5) {
            // Masonry/timber closure floor: smooth cast stone slab in the
            // seed floor material (no panel grid joints, no hard tile patches).
            let base = role_luma_base(seed_rgb, ROLE_LUMA_FLOOR);
            let slab = holon_fbm3(vec3<f32>(p_hit.x * 2.7, 1.0, p_hit.z * 2.7));
            let fine = value_noise2(p_hit.xz * 13.0);
            radiance = base * (0.92 + 0.12 * (slab - 0.5) + 0.05 * (fine - 0.5))
                * (0.96 + 0.06 * (mottle - 0.5));
            n_bump = normalize(n + grain_bump * 0.12);
        } else {
        // Q2 sandstone tile floor: large square tiles, recessed dark
        // grout, warm mottled face and a slight bevel.
        var uv = p_hit.xz * 0.78;
        if (holon_params.arch.x != 0u) {
            let ax = bitcast<f32>(holon_params.arch.y);
            let az = bitcast<f32>(holon_params.arch.z);
            if (ax * ax + az * az > 0.5) {
                uv = vec2<f32>(
                    dot(p_hit.xz, vec2<f32>(ax, az)),
                    dot(p_hit.xz, vec2<f32>(-az, ax)),
                ) * 0.78;
            }
        }
        let tu = fract(uv.x);
        let tv = fract(uv.y);
        let edge = min(min(tu, 1.0 - tu), min(tv, 1.0 - tv));
        // Screen-space derivatives give the exact anisotropic footprint of
        // a floor tile at grazing angles (distance-only estimates under-filter
        // near the horizon and leave jagged grout edges).
        let fw = fwidth(uv);
        let aa_px = clamp(max(fw.x, fw.y) * 0.85, 0.0025, 0.30);
        let half_line = 0.014;
        let grout = smoothstep(half_line - aa_px, half_line + aa_px, edge);
        let tid = floor(uv);
        let tvar = 0.91 + 0.14 * hash21(tid);
        // Floor exposure comes from the continuously blended
        // Holon distinction (covered corridor darker, open
        // courtyard brighter), so the bay transition is smooth.
        let raw_floor = seed_rgb * ROLE_LUMA_FLOOR * ROLE_REFLECTANCE_GAIN;
        let floor_l = dot(raw_floor, vec3<f32>(0.2126, 0.7152, 0.0722));
        let base = clamp(
            mix(raw_floor, vec3<f32>(floor_l), 0.56)
                * vec3<f32>(0.94, 1.02, 1.16),
            vec3<f32>(0.16, 0.12, 0.07),
            vec3<f32>(0.85),
        );
        // Per-tile tone variation fades into the antialiased grout line so
        // the tile-id discontinuity has no visible diagonal edge.
        let tile_mix = mix(1.0, tvar, grout);
        let tfade = mix(1.0, tile_mix, detail_fade);
        let gmod = mix(1.0, mix(0.84, 1.0, grout), detail_fade);
        var c = base * (1.0 + 0.12 * (mottle - 0.5) + 0.09 * (grain - 0.5)) * tfade;
        c *= gmod;
        c = mix(c, c * vec3<f32>(1.02, 0.99, 0.94), 0.22);
        let bx = smoothstep(0.040, 0.008, tu) - smoothstep(0.040, 0.008, 1.0 - tu);
        let bz = smoothstep(0.040, 0.008, tv) - smoothstep(0.040, 0.008, 1.0 - tv);
        n_bump = normalize(n + vec3<f32>(bx, 0.0, bz) * 0.14 + grain_bump * 0.22);
        radiance = c;
        }
    } else if ((is_ceiling || role == 3u) && role != 8u && descriptor != ARCH_FORM_DECAL) {
        let base = role_luma_base(seed_rgb, ROLE_LUMA_CEILING);
        if (holon_params.arch4.w > 0.5) {
            // Plain dark stone/timber ceiling: no industrial coffer grid.
            let cfine = value_noise2(p_hit.xz * 3.0);
            radiance = base * (0.94 + 0.10 * (mottle - 0.5) + 0.04 * (cfine - 0.5));
        } else {
        // Dark coffered ceiling: ribbed panel grid with rust hints.
        let gx1 = fract(p_hit.x * 1.55);
        let gz1 = fract(p_hit.z * 1.55);
        let ex = min(gx1, 1.0 - gx1);
        let ez = min(gz1, 1.0 - gz1);
        let cof_aa = max(fwidth(p_hit.x * 1.55), fwidth(p_hit.z * 1.55));
        let coffer = smoothstep(0.075 - cof_aa, 0.075 + cof_aa, min(ex, ez));
        // Continuous world phase: the old fract-cell phase jumped by 26 rad at
        // every panel boundary, which aliased as bright ceiling-line noise.
        let rib = resolved_wave(p_hit.z * 40.0);
        var c = base * (0.76 + 0.14 * coffer + 0.09 * (rib - 0.5) * 2.0)
            * (0.90 + 0.16 * (mottle - 0.5));
        c = mix(c, c * vec3<f32>(1.22, 0.88, 0.62), 0.30);
        radiance = c;
        n_bump = normalize(n + grain_bump * 0.10 + vec3<f32>(0.0, 0.0, 0.04) * (rib - 0.5));
        }
    } else if (role == 4u) {
        // Courtyard facade louver blades: warm orange-brown slat reflectance;
        // real tilted slat geometry supplies depth, dark gaps and shading.
        let slat_id = floor(p_hit.y * 6.25);
        let row_var = 0.74 + 0.42 * hash21(vec2<f32>(slat_id, floor(wall_coord * 2.0)));
        let panel_id = floor((wall_coord + 0.15) / 0.9);
        let panel_var = 0.80 + 0.34 * hash21(vec2<f32>(panel_id, floor(p_hit.y * 0.16)));
        let patina = holon_fbm3(p_hit * 1.7);
        let flute = resolved_wave(wall_coord * 38.0);
        let base = role_luma_base(seed_rgb, ROLE_LUMA_FACADE);
        let slat_band = fract(p_hit.y * 6.25);
        let slat_aa = max(fwidth(p_hit.y * 6.25), 1.0e-4);
        let slat_edge = smoothstep(0.0, 0.16 + slat_aa, min(slat_band, 1.0 - slat_band));
        var c = base * row_var * panel_var
            * (0.80 + 0.26 * slat_edge)
            * (0.90 + 0.20 * (mottle - 0.5))
            * (0.84 + 0.28 * patina)
            * (0.93 + 0.14 * flute * detail_fade)
            * (0.93 + 0.12 * grain * detail_fade);
        c = mix(c, c * vec3<f32>(1.10, 0.93, 0.74), 0.25 + 0.25 * patina);
        n_bump = normalize(n + grain_bump * 0.20);
        radiance = c;
    } else if (role == 5u) {
        // Dressed warm-grey stone piers and base courses.
        let course = fract(p_hit.y * 2.1);
        let block_x = fract(wall_coord * 0.95 + floor(p_hit.y * 2.1) * 0.5);
        let seam_aa_v = max(fwidth(p_hit.y * 2.1), 1.0e-4);
        let seam_aa_h = max(fwidth(wall_coord * 0.95), 1.0e-4);
        let seam_v = smoothstep(0.040 - seam_aa_v, 0.040 + seam_aa_v, min(course, 1.0 - course));
        let seam_h = smoothstep(0.040 - seam_aa_h, 0.040 + seam_aa_h, min(block_x, 1.0 - block_x));
        let seam = seam_v * seam_h;
        let base = role_luma_base(seed_rgb, ROLE_LUMA_STONE);
        let bid = vec2<f32>(floor(wall_coord * 0.95 + floor(p_hit.y * 2.1) * 0.5), floor(p_hit.y * 2.1));
        let bvar = 0.86 + 0.26 * hash21(bid + vec2<f32>(7.0, 3.0));
        let streak = value_noise2(vec2<f32>(wall_coord * 3.2, p_hit.y * 0.9));
        var c = base * bvar
            * (1.0 + 0.28 * (mottle - 0.5) + 0.18 * (grain - 0.5))
            * (0.36 + 0.62 * streak)
            * (0.78 + 0.24 * mix(0.5, seam, detail_fade));
        c = mix(c, c * vec3<f32>(1.06, 0.98, 0.88), 0.35);
        c *= 0.92 + 0.16 * hash21(bid * 1.7 + vec2<f32>(11.0, 5.0));
        radiance = c;
    } else if (descriptor == ARCH_FORM_DECAL) {
        // Observed feature wall/floor decal panel: clean matte seed-material
        // plaque, not the beam streak law (which read as a corrupt tile).
        let base = role_luma_base(seed_rgb, ROLE_LUMA_DECAL);
        radiance = base
            * (0.96 + 0.08 * (mottle - 0.5))
            * (0.98 + 0.04 * (grain - 0.5));
    } else if (role == 6u) {
        // Warm structural beam / ledge.
        let base = role_luma_base(seed_rgb, ROLE_LUMA_BEAM);
        let streak = resolved_wave(p_hit.y * 68.0 + wall_coord * 6.0);
        radiance = base * (0.92 + 0.12 * streak + 0.12 * (mottle - 0.5));
    } else if (role == 7u) {
        // Ribbed dark bronze portal frame around the trapezoid.
        let base = role_luma_base(seed_rgb, ROLE_LUMA_PORTAL_FRAME);
        let rib = resolved_wave(p_hit.y * 74.0 + wall_coord * 9.0);
        let c = base * (1.25 + 0.38 * rib) * (0.88 + 0.18 * (grain - 0.5));
        radiance = mix(c, c * vec3<f32>(1.22, 0.90, 0.64), 0.30);
    } else if (role == 8u) {
        // Seed-material luminaire: bright warm-white emissive core with a
        // restrained seed tint. No high-frequency banding across the fixture.
        let lmax = max(seed_rgb.r, max(seed_rgb.g, seed_rgb.b));
        let tint = seed_rgb / max(lmax, 0.08);
        let lamp = mix(vec3<f32>(1.0), tint, holon_params.arch6.x);
        radiance = lamp * holon_params.arch6.y * 0.70;
    } else if (descriptor == ARCH_FORM_DARK_REVEAL) {
        // Dark reveal under crown molding: crisp shadow line increases trim
        // contrast against light masonry walls.
        radiance = role_luma_base(seed_rgb, ROLE_LUMA_REVEAL);
    } else if (descriptor == ARCH_FORM_CROWN_TRIM) {
        // Crown molding / trim band: bright warm-neutral painted profile that
        // separates clearly from both masonry walls and the dark ceiling.
        let base = role_luma_base(seed_rgb, holon_params.arch6.z);
        let trim_tint = mix(base, vec3<f32>(0.96, 0.92, 0.84), holon_params.arch6.w);
        let groove_keep = 1.0 - smoothstep(0.8, 2.4, fwidth(p_hit.y * 14.0));
        let groove = mix(0.5, smoothstep(0.02, 0.06, abs(fract(p_hit.y * 14.0) - 0.5)), groove_keep);
        let bevel = 0.70 + 0.30 * groove;
        var c = clamp(trim_tint * bevel * (0.94 + 0.10 * (mottle - 0.5)) * TRIM_REFLECTANCE_GAIN, vec3<f32>(0.0), vec3<f32>(1.25));
        radiance = c;
    } else if (descriptor == ARCH_FORM_SCREEN) {
        // Seed-material display/indicator panel: bright emissive face with a
        // restrained scanline and split-field glow, no authored hue.
        let peak = max(max(seed_rgb.r, max(seed_rgb.g, seed_rgb.b)), 0.12);
        let chroma = seed_rgb / peak;
        let rgb = mix(vec3<f32>(peak), chroma, 0.82);
        let scan = resolved_wave(p_hit.y * 120.0);
        let field = value_noise2(vec2<f32>(wall_coord * 6.0, p_hit.y * 8.0));
        let glow = 0.78 + 0.14 * scan + 0.12 * (field - 0.5);
        let bars = step(0.72, fract(p_hit.y * 9.0 + wall_coord * 0.3));
        // Reflectance ceiling: exact architecture screens are still lit by
        // the active direct set, so keep headroom below the display clip.
        radiance = clamp(rgb * glow * (0.40 + 0.08 * bars) + vec3<f32>(0.005), vec3<f32>(0.0), vec3<f32>(0.55));
    } else if (descriptor == ARCH_FORM_RIB) {
        // Ribbed structural member: vertical flutes, horizontal collars and
        // a dark painted metal/stone response driven by the seed material.
        let base = clamp(seed_rgb * 1.15, vec3<f32>(0.025), vec3<f32>(0.55));
        let rib = resolved_wave(wall_coord * 34.0 + 0.4 * mottle);
        let collar_y = p_hit.y / 1.45;
        let collar_f = fract(collar_y);
        let collar_aa = max(fwidth(collar_y), 1.0e-4);
        let collar = 1.0 - smoothstep(0.045, 0.10 + collar_aa, min(collar_f, 1.0 - collar_f));
        let face = holon_fbm3(vec3<f32>(wall_coord * 7.0, p_hit.y * 3.5, 2.0));
        var c = base * (0.68 + 0.44 * rib) * (0.86 + 0.24 * (face - 0.5));
        c = mix(c, c * 0.55, collar * 0.72);
        c *= 0.90 + 0.18 * mix(0.5, grain, detail_fade);
        radiance = c;
    } else if (descriptor == ARCH_FORM_ACCENT) {
        // Painted accent / hanging banner panel. Cloth weave and edge fade
        // come from world coordinates; colour is the seed material p-set.
        let sl = dot(seed_rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
        let painted = clamp((vec3<f32>(sl) + (seed_rgb - vec3<f32>(sl)) * 1.25) * 0.86, vec3<f32>(0.03), vec3<f32>(0.48));
        let cloth = clamp(mix(vec3<f32>(sl), seed_rgb, 0.65) * 0.62, vec3<f32>(0.03), vec3<f32>(0.42));
        let base = select(painted, cloth, holon_params.arch4.w > 0.5);
        let fold = resolved_wave(wall_coord * 22.0) * 0.5 + 0.5;
        let weave = value_noise2(vec2<f32>(wall_coord * 46.0, p_hit.y * 36.0));
        var c = base * (0.78 + 0.20 * fold) * (0.90 + 0.14 * (weave - 0.5));
        c *= 0.92 + 0.12 * (mottle - 0.5);
        radiance = c;
    } else if (descriptor == ARCH_FORM_VENT) {
        // Recessed louver/vent grille: dark frame and hood with horizontal
        // slats carrying the seed accent material. Detail is band-limited.
        let base = role_luma_base(seed_rgb, ROLE_LUMA_WALL_PANEL);
        let u = wall_coord / 0.16;
        let v = p_hit.y / 0.12;
        let slat = smoothstep(0.18, 0.28, abs(fract(v) - 0.5));
        let fw = max(fwidth(v), 1.0e-4);
        let slat_fade = 1.0 - smoothstep(0.25, 0.85, fw);
        let ribs = mix(0.5, slat, slat_fade);
        let fx = min(fract(u), 1.0 - fract(u));
        let fy = min(fract(p_hit.y / 0.42), 1.0 - fract(p_hit.y / 0.42));
        let frame = 1.0 - smoothstep(0.045, 0.085, min(fx, fy));
        let tint = mix(vec3<f32>(1.0), seed_rgb / max(max(seed_rgb.r, max(seed_rgb.g, seed_rgb.b)), 0.08), 0.78);
        var c = base * tint * (0.26 + 0.92 * ribs);
        c = mix(c, base * 0.18, frame * 0.88);
        c *= 0.94 + 0.12 * (mottle - 0.5);
        radiance = c;
    } else if (descriptor == ARCH_FORM_MACHINE) {
        // Coated machinery cabinet: large painted panels, recessed seams,
        // bolt rows, a recessed slot and worn panel edges. Colour stays on
        // the seed material; detail is band-limited by pixel footprint.
        let base = role_luma_base(seed_rgb, ROLE_LUMA_BEAM);
        let u = wall_coord / 0.62;
        let v = p_hit.y / 0.46;
        let fu = fract(u);
        let fv = fract(v);
        let fwu = max(fwidth(u), 1.0e-4);
        let fwv = max(fwidth(v), 1.0e-4);
        let detail = 1.0 - smoothstep(0.10, 0.32, max(fwu, fwv));
        let ex = min(fu, 1.0 - fu);
        let ey = min(fv, 1.0 - fv);
        let seam = max(
            1.0 - smoothstep(0.012, 0.028 + fwu, ex),
            1.0 - smoothstep(0.014, 0.030 + fwv, ey),
        ) * detail;
        let pid = vec2<f32>(floor(u), floor(v));
        let tone = 0.86 + 0.28 * hash21(pid + vec2<f32>(5.0, 9.0));
        let brushed = value_noise2(vec2<f32>(wall_coord * 26.0, p_hit.y * 2.4));
        var c = base * tone
            * (0.94 + 0.12 * (mottle - 0.5))
            * (1.0 + 0.07 * (brushed - 0.5) * detail);
        // Recessed service slot in alternating panels.
        let slot_sel = step(0.55, hash21(pid + vec2<f32>(17.0, 3.0)));
        let slot = slot_sel
            * step(0.16, fu) * step(fu, 0.84)
            * step(0.36, fv) * step(fv, 0.64) * detail;
        c = mix(c, c * 0.30, slot * 0.85);
        let slat = smoothstep(0.20, 0.34, abs(fract(fv * 5.0) - 0.5));
        c = mix(c, c * (0.45 + 0.55 * slat), slot * 0.45);
        // Corner bolt heads and edge wear.
        let bx = min(fu, 1.0 - fu) * 0.62;
        let by = min(fv, 1.0 - fv) * 0.46;
        let bolt = (1.0 - smoothstep(0.010, 0.020, length(vec2<f32>(bx - 0.055, by - 0.055))))
            * detail;
        c = mix(c, c * 1.45 + vec3<f32>(0.010), bolt * 0.55);
        let edge = smoothstep(0.02, 0.08, min(ex, ey)) * detail;
        c *= mix(0.72, 1.0, edge);
        c = mix(c, c * 0.22, seam * 0.85);
        radiance = c;
    } else if (descriptor == ARCH_FORM_WALL_PANEL) {
        // Observed industrial wall panelling: flat coated modules with dark
        // seams, painted rails, corner rivets and recessed louver vents. The
        // module pitch is world metres; colour comes only from the seed
        // material, and surface detail is band-limited by the pixel footprint.
        let base = role_luma_base(seed_rgb, ROLE_LUMA_WALL_PANEL);
        let floor_y = holon_params.arch2.x;
        let ceil_y = holon_params.arch2.y;
        let wall_height = max(ceil_y - floor_y, 1.0e-3);
        let pw = clamp(select(1.9, form_scale, form_scale > 0.0), 1.2, 3.2);
        let ph = pw * 0.58;
        let u = wall_coord / pw;
        let v = (p_hit.y - floor_y) / ph;
        let fu = fract(u);
        let fv = fract(v);
        let fw_u = max(fwidth(u), 1.0e-4);
        let fw_v = max(fwidth(v), 1.0e-4);
        let ex = min(fu, 1.0 - fu);
        let ey = min(fv, 1.0 - fv);
        let pdetail = 1.0 - smoothstep(0.08, 0.30, max(fw_u, fw_v));
        let seam = max(
            1.0 - smoothstep(0.004, 0.010 + fw_u, ex),
            1.0 - smoothstep(0.005, 0.012 + fw_v, ey),
        ) * pdetail;
        let bevel = smoothstep(0.0, 0.045, min(ex, ey));
        let pid = vec2<f32>(floor(u), floor(v));
        let tone = 0.88 + 0.22 * hash21(pid);
        let brushed = value_noise2(vec2<f32>(wall_coord * 38.0, p_hit.y * 2.2));
        let brushed_fine = value_noise2(vec2<f32>(wall_coord * 96.0, p_hit.y * 2.6));
        let streaks = value_noise2(vec2<f32>(wall_coord * 5.0, p_hit.y * 0.9));
        let scuff = smoothstep(0.62, 0.90, value_noise2(vec2<f32>(wall_coord * 2.4, p_hit.y * 0.85)));
        let chip_noise = holon_fbm3(vec3<f32>(wall_coord * 23.0, p_hit.y * 19.0, 7.0));
        let block = vec2<f32>(
            floor(wall_coord / (pw * 3.0)),
            floor((p_hit.y - floor_y) / (ph * 2.5)),
        );
        let block_tone = 0.86 + 0.26 * hash21(block + vec2<f32>(2.0, 8.0));
        let wash = smoothstep(0.42, 0.88, holon_fbm3(vec3<f32>(wall_coord * 0.7, p_hit.y * 0.5, 5.0)));
        let drip = value_noise2(vec2<f32>(wall_coord * 9.0, p_hit.y * 0.35));
        var c = base * tone * block_tone
            * mix(1.0, 0.92 + 0.08 * bevel, pdetail)
            * (0.91 + 0.18 * (mottle - 0.5))
            * (0.92 + 0.16 * (mid - 0.5))
            * (0.88 + 0.24 * patina)
            * (1.0 + (0.07 * (grain - 0.5) + 0.035 * (brushed - 0.5) + 0.02 * (brushed_fine - 0.5) * pdetail) * pdetail);
        c *= 1.0 - 0.20 * wash * (0.45 + 0.55 * drip);
        c = mix(c, c * vec3<f32>(1.06, 1.0, 0.92), 0.30 * (patina - 0.5) + 0.14 * (block_tone - 1.0));
        // Recessed inner panel field and rounded frame shadow.
        let frame_shadow = 1.0 - smoothstep(0.015, 0.085, min(ex, ey));
        c *= 1.0 - 0.16 * frame_shadow * pdetail;
        let inner_panel = smoothstep(0.10, 0.16, min(ex, ey));
        c *= mix(1.0, 0.94 + 0.10 * patina, (1.0 - inner_panel) * pdetail);
        let rel_y = clamp((p_hit.y - floor_y) / wall_height, 0.0, 1.0);
        let kick = 1.0 - smoothstep(0.0, 0.12, rel_y);
        let rail_low = 1.0 - smoothstep(0.0, 0.035, abs(rel_y - 0.18));
        let rail_high = 1.0 - smoothstep(0.0, 0.030, abs(rel_y - 0.86));
        let band = clamp(kick * 0.55 + rail_low * 0.75 + rail_high * 0.65, 0.0, 1.0);
        let accent = base * vec3<f32>(0.68, 0.74, 0.88);
        c = mix(c, accent, band * 0.78);
        // Chipped paint along panel edges and worn high spots.
        let chip = smoothstep(0.66, 0.92, chip_noise)
            * (1.0 - smoothstep(0.0, 0.055, min(ex, ey))) * pdetail;
        c = mix(c, mix(c * 0.52, base * 1.05, 0.35), chip * 0.72);
        c = mix(c, c * 1.10 + vec3<f32>(0.012), smoothstep(0.72, 0.96, bevel) * 0.22 * pdetail);
        // Horizontal service slot / vent bay on selected panels, plus a
        // recessed secondary seam and a small bolted access plate.
        let vent_sel = step(0.46, hash21(pid + vec2<f32>(13.0, 7.0)));
        let in_vent = step(0.15, fu) * step(fu, 0.85) * step(0.22, fv) * step(fv, 0.78);
        let slat_phase = fract(v * 5.0);
        let slat_aa = max(fwidth(v * 5.0), 1.0e-4);
        let slat = smoothstep(0.34 - slat_aa, 0.42 + slat_aa, min(slat_phase, 1.0 - slat_phase));
        let vent = vent_sel * in_vent * pdetail;
        let vent_edge = max(
            max(1.0 - smoothstep(0.0, 0.025, abs(fu - 0.15)), 1.0 - smoothstep(0.0, 0.025, abs(fu - 0.85))),
            max(1.0 - smoothstep(0.0, 0.025, abs(fv - 0.22)), 1.0 - smoothstep(0.0, 0.025, abs(fv - 0.78))),
        ) * vent_sel * pdetail;
        let vent_col = base * mix(0.14, 0.86, slat * 0.85 + 0.15);
        c = mix(c, vent_col, vent * 0.94);
        c = mix(c, c * 0.42, vent_edge * 0.7);
        c = mix(c, c * 1.15 + vec3<f32>(0.012), vent_edge * smoothstep(0.5, 0.9, slat) * 0.25);
        let sub_sel = step(0.55, hash21(pid + vec2<f32>(3.0, 11.0)));
        let sub_seam = (1.0 - smoothstep(0.003, 0.008 + fw_u, abs(fu - 0.5))) * sub_sel * pdetail;
        let sub_horiz = (1.0 - smoothstep(0.004, 0.010 + fw_v, abs(fv - 0.5))) * (1.0 - sub_sel) * pdetail;
        c = mix(c, c * 0.56, max(sub_seam, sub_horiz) * 0.72);
        let plate_sel = step(0.62, hash21(pid + vec2<f32>(19.0, 5.0)));
        let plate_window = step(0.10, fu) * step(fu, 0.90) * step(0.10, fv) * step(fv, 0.24);
        let plate = plate_sel * plate_window * pdetail;
        let plate_edge = plate_sel * plate_window * pdetail * max(
            max(
                1.0 - smoothstep(0.006, 0.020, abs(fu - 0.10)),
                1.0 - smoothstep(0.006, 0.020, abs(fu - 0.90)),
            ),
            max(
                1.0 - smoothstep(0.006, 0.020, abs(fv - 0.10)),
                1.0 - smoothstep(0.006, 0.020, abs(fv - 0.24)),
            ),
        );
        c = mix(c, c * 0.82 + base * 0.06, plate * 0.55);
        c = mix(c, c * 0.35, plate_edge * 0.45);
        let rv = length(vec2<f32>((ex - 0.055) * pw, (ey - 0.055) * ph));
        let rivet = (1.0 - smoothstep(0.010, 0.019, rv)) * pdetail;
        c = mix(c, c * 1.35 + vec3<f32>(0.015), rivet * 0.55);
        c = mix(c, c * 0.28, seam * 0.82);
        // Grime gathers at seams, rails and the kick plate.
        let seam_grime = max(band * 0.55, frame_shadow * 0.4);
        c *= 1.0 - 0.22 * exp(-max(p_hit.y - floor_y, 0.0) / 0.35) * (0.5 + 0.5 * streaks);
        c = mix(c, c * vec3<f32>(0.76, 0.69, 0.58), seam_grime * (0.22 + 0.22 * patina) * (0.6 + 0.4 * streaks));
        c = mix(c, c * 0.74, scuff * kick * 0.45);
        // Real relief normal from panel bevel and seams, band-limited by the
        // panel detail footprint so it never shimmers with distance.
        let e_h = 0.012;
        let h0 = arch_panel_height(wall_coord, p_hit.y, floor_y, pw);
        let hx = arch_panel_height(wall_coord + e_h, p_hit.y, floor_y, pw) - h0;
        let hy = arch_panel_height(wall_coord, p_hit.y + e_h, floor_y, pw) - h0;
        let grad = clamp(
            wall_tangent * (hx / e_h) + vec3<f32>(0.0, hy / e_h, 0.0),
            vec3<f32>(-4.0),
            vec3<f32>(4.0),
        );
        n_bump = normalize(n - grad * (0.055 * pdetail) + grain_bump * 0.12);
        radiance = c;
    } else if (descriptor == ARCH_FORM_WALL_MASONRY || descriptor == ARCH_FORM_WALL_TIMBER) {
        // Observed room wall material. The wall micro-form comes from the
        // observed material descriptor: vertical timber planks
        // (`ARCH_FORM_WALL_TIMBER`) or the running-bond masonry block law. No
        // colour role branch.
        let base = role_luma_base(seed_rgb, ROLE_LUMA_WALL);
        let wall_fade = 1.0 - smoothstep(4.0, 16.0, length(p_hit - camera.position_time.xyz));
        if (descriptor == ARCH_FORM_WALL_TIMBER) {
            // World-to-surface UVs in physical metres, normalised by board
            // dimensions: aspect-correct on oblique and axis-aligned walls.
            let pw = clamp(select(WOOD_PLANK_WIDTH, 1.0 / max(form_scale, 1.0e-4), form_scale > 0.0), 0.08, 1.4);
            let bh = pw * WOOD_BOARD_ASPECT;
            let u = wall_coord / pw;
            let v = p_hit.y / bh;
            let pid = floor(u);
            let vid = floor(v + 0.5 * hash21(vec2<f32>(pid, 11.0)));
            let fu = fract(u);
            let fv = fract(v + 0.5 * hash21(vec2<f32>(pid, 11.0)));
            let fw_u = max(fwidth(u), 1.0e-5);
            let fw_v = max(fwidth(v), 1.0e-5);
            let wood_fade = wall_fade * (1.0 - smoothstep(0.06, 0.22, max(fw_u, fw_v)));
            let seam = smoothstep(WOOD_SEAM - fw_u, WOOD_SEAM + fw_u, min(fu, 1.0 - fu));
            let end_seam = smoothstep(WOOD_END_SEAM - fw_v, WOOD_END_SEAM + fw_v, min(fv, 1.0 - fv));
            let grain = value_noise2(vec2<f32>(u * 7.0, v * 5.0));
            let fine = value_noise2(vec2<f32>(u * 19.0 + pid, v * 17.0));
            let knot = smoothstep(0.72, 0.96, value_noise2(vec2<f32>(u * 3.0 + pid, v * 2.0)));
            let bevel = 0.86 + 0.14 * smoothstep(0.0, 0.22, min(fu, 1.0 - fu));
            let tone = 0.72 + 0.26 * hash21(vec2<f32>(pid, vid + 3.0));
            var c = base * tone * bevel * (0.88 + (0.10 * (grain - 0.5) + 0.04 * (fine - 0.5)) * wood_fade)
                * mix(0.95, mix(0.68, 1.0, seam), wood_fade)
                * mix(0.93, mix(0.80, 1.0, end_seam), wood_fade)
                * (0.94 + 0.12 * (mottle - 0.5))
                * (1.0 - 0.14 * knot * wood_fade);
            n_bump = normalize(n - wall_tangent * (grain - 0.5) * 0.10 * wood_fade + grain_bump * 0.12);
            radiance = c;
        } else {
            let bw = clamp(select(BRICK_BASE_WIDTH, 1.0 / max(form_scale, 1.0e-4), form_scale > 0.0), 0.08, 2.0);
            let bh = bw * BRICK_ROW_ASPECT;
            let base_u = wall_coord / bw;
            let base_v = p_hit.y / bh;
            // Derivatives of the continuous coordinates before the half-brick
            // row offset: fwidth(bu) jumps by 0.5 at every row boundary and
            // resolved=0 on alternating pixel quads (zipper aliasing).
            let fw_u = max(fwidth(base_u), 1.0e-4);
            let fw_v = max(fwidth(base_v), 1.0e-4);
            let row_f = floor(base_v);
            let odd = row_f - 2.0 * floor(row_f * 0.5);
            let bu = base_u + 0.5 * odd;
            let bid = vec2<f32>(floor(bu), row_f);
            let fx = fract(bu);
            let fy = fract(base_v);
            let ex = min(fx, 1.0 - fx);
            let ey = min(fy, 1.0 - fy);
            // The joint band is only a few centimetres wide; antialias across
            // the true pixel footprint instead of a wide fixed smoothstep,
            // which blurred every brick face at close range.
            let resolved = wall_fade
                * (1.0 - smoothstep(0.08, 0.28, max(fw_u, fw_v)));
            let joint = max(
                1.0 - smoothstep(BRICK_JOINT_U - fw_u, BRICK_JOINT_U + fw_u, ex),
                1.0 - smoothstep(BRICK_JOINT_V - fw_v, BRICK_JOINT_V + fw_v, ey),
            );
            let bevel = smoothstep(
                0.030,
                0.11 + max(fw_u, fw_v),
                min(ex, ey),
            );
            let bvar = 0.90 + 0.20 * hash21(bid);
            // Fade the per-brick variation into the joint band so the hard
            // brick-id discontinuity lands inside antialiased mortar rather
            // than on the visible face edge.
            let face_mix = resolved * (1.0 - joint);
            let mortar_tex = 0.78 + 0.44 * hash21(vec2<f32>(floor(bu), -floor(base_v)) + vec2<f32>(3.0, 19.0));
            let face_grain = mix(0.5, holon_fbm3(vec3<f32>(bu * 19.0, base_v * 19.0, 2.0)), 1.0 - smoothstep(0.8, 2.4, pixel_span * 19.0));
            let brick_pit = smoothstep(0.78, 0.96, value_noise2(vec2<f32>(bu * 37.0, base_v * 37.0))) * resolved;
            let brick_warm = hash21(bid + vec2<f32>(4.0, 21.0));
            let grime_noise = value_noise2(vec2<f32>(wall_coord * 2.1, p_hit.y * 0.55));
            let floor_y = holon_params.arch2.x;
            let grime_h = 1.0 - smoothstep(0.0, 1.4, max(p_hit.y - floor_y, 0.0));
            let block = vec2<f32>(floor(wall_coord / 1.9), floor((p_hit.y - floor_y) / 1.3));
            let block_tone = 0.84 + 0.30 * hash21(block + vec2<f32>(7.0, 3.0));
            let wash = smoothstep(0.40, 0.88, holon_fbm3(vec3<f32>(wall_coord * 0.8, p_hit.y * 0.55, 11.0)));
            var c = base * block_tone
                * mix(1.0, bvar, face_mix)
                * mix(1.0, 0.88 + 0.24 * hash21(bid * 2.3 + vec2<f32>(5.0, 7.0)), face_mix)
                * mix(1.0, 1.0 - 0.36 * joint, resolved)
                * mix(1.0, mortar_tex, joint * resolved)
                * mix(1.0, 0.97 + 0.07 * bevel, resolved)
                * (0.95 + 0.10 * (mottle - 0.5) + 0.06 * (face_grain - 0.5) + 0.04 * (grain - 0.5))
                * (1.0 - 0.16 * brick_pit)
                * (0.93 + 0.08 * (mid - 0.5));
            c *= mix(vec3<f32>(1.0), vec3<f32>(1.06, 1.0, 0.92), (brick_warm - 0.5) * 0.55 * face_mix);
            c = mix(c, c * 1.14 + vec3<f32>(0.012), smoothstep(0.72, 0.96, bevel) * 0.24 * resolved);
            c = mix(c, c * vec3<f32>(0.72, 0.67, 0.60), grime_h * (0.20 + 0.26 * grime_noise) + 0.18 * wash * drip_masonry(wall_coord, p_hit.y));
            let e_h = 0.012;
            let h0 = arch_brick_height(wall_coord, p_hit.y, bw, bh);
            let hx = arch_brick_height(wall_coord + e_h, p_hit.y, bw, bh) - h0;
            let hy = arch_brick_height(wall_coord, p_hit.y + e_h, bw, bh) - h0;
            let grad = clamp(
                wall_tangent * (hx / e_h) + vec3<f32>(0.0, hy / e_h, 0.0),
                vec3<f32>(-4.0),
                vec3<f32>(4.0),
            );
            n_bump = normalize(n - grad * (0.075 * resolved) + grain_bump * 0.15);
            radiance = c;
        }
    } else {
        // Corridor wall: dark ribbed industrial stone/metal panels
        // with horizontal panel courses, fine vertical flutes and
        // rusted hazard band near the floor.
        let rel = p_hit.y - camera.room_min.y;
        let row = fract(rel * 0.92);
        let row_seam = smoothstep(0.020, 0.060, min(row, 1.0 - row));
        let pcol = fract(wall_coord * 0.86);
        let col_seam = smoothstep(0.015, 0.045, min(pcol, 1.0 - pcol));
        let rib = resolved_wave(wall_coord * 46.0 + 0.4 * mottle);
        let base = role_luma_base(seed_rgb, ROLE_LUMA_CORRIDOR_WALL);
        let rib_term = mix(0.98, 0.88 + 0.20 * rib, detail_fade);
        let row_term = mix(0.98, 0.78 + 0.26 * row_seam, detail_fade);
        let col_term = mix(0.96, 0.86 + 0.16 * col_seam, detail_fade);
        var c = base * rib_term * row_term * col_term
            * (0.90 + 0.20 * (mottle - 0.5) + 0.10 * (grain - 0.5));
        let pvar = 0.84 + 0.30 * hash21(vec2<f32>(floor(wall_coord * 0.86), floor(rel * 0.92)));
        let patina = holon_fbm3(p_hit * 2.6);
        c *= pvar * (0.88 + 0.24 * patina);
        c = mix(c, c * vec3<f32>(1.24, 0.92, 0.68), 0.20 + 0.12 * (patina - 0.5));
        let band = 1.0 - smoothstep(0.0, 0.09, abs(rel - 0.26));
        let stripe = select(0.0, 1.0, fract((wall_coord + rel) * 2.4) >= 0.5);
        c = mix(
            c,
            mix(vec3<f32>(0.15, 0.085, 0.035), vec3<f32>(0.035, 0.028, 0.024), stripe),
            0.40 * band,
        );
        n_bump = normalize(
            n + wall_tangent * (rib - 0.5) * 0.30 + grain_bump * 0.16,
        );
        radiance = c;
    }
    // Reflectance only: the seed material's micro-form and contact
    // occlusion; all light (lamps, sun, sky, GI) is applied once by shade().
    radiance = clamp(radiance * ao, vec3<f32>(0.0), vec3<f32>(1.0));
    return ArchReflectance(radiance, normalize(n_bump));
}

/// Direct primary-ray intersection against the uploaded `HolonComplex`
/// (`holon_index` / `holon_headers` / `holon_planes`). Rays that miss the
/// observed TSDF mesh enter the unfolded complex directly — no panel merge,
/// no extra buffers.
fn trace_holon_complex(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> Hit {
    var hit = empty_hit(tmax);
    if (holon_params.dims_counts.x == 0u || holon_params.arch.x != 0u) {
        return hit;
    }
    let dims = holon_params.dims_counts.xyz;
    let base = holon_params.origin_cell.xyz;
    let cell = max(holon_params.origin_cell.w, 1.0e-4);
    let box_max = base + vec3<f32>(dims) * cell;
    let inv_rd = vec3<f32>(
        select(1.0e30, 1.0 / rd.x, abs(rd.x) > 1.0e-6),
        select(1.0e30, 1.0 / rd.y, abs(rd.y) > 1.0e-6),
        select(1.0e30, 1.0 / rd.z, abs(rd.z) > 1.0e-6),
    );
    let t0 = (base - ro) * inv_rd;
    let t1 = (box_max - ro) * inv_rd;
    let tmin_v = min(t0, t1);
    let tmax_v = max(t0, t1);
    let t_enter = max(max(tmin_v.x, tmin_v.y), max(tmin_v.z, 0.05));
    let t_exit = min(min(tmax_v.x, tmax_v.y), min(tmax_v.z, tmax));
    if (t_exit <= t_enter) {
        return hit;
    }
    var t = t_enter;
    var last = vec3<i32>(-1);
    let step = cell * 0.35;
    for (var i = 0u; i < 512u; i = i + 1u) {
        if (t >= t_exit) {
            break;
        }
        let p = ro + rd * t;
        let q = (p - base) / cell;
        if (any(q < vec3<f32>(0.0)) || any(q >= vec3<f32>(dims))) {
            t += step;
            continue;
        }
        let v = vec3<i32>(floor(q));
        if (any(v != last)) {
            last = v;
            let linear = u32(v.z) * dims.x * dims.y + u32(v.y) * dims.x + u32(v.x);
            let id = holon_index[linear];
            last = v;
            var chosen = holon_region_hit(v, ro, rd, t_enter, t_exit, cell * 1.5, 1.0e30);
            if (!chosen.valid) {
                // One-cell plane extension closes the lattice corner seams
                // without filling wide doorway apertures.
                let offsets = array<vec3<i32>, 6>(
                    vec3<i32>(1, 0, 0), vec3<i32>(-1, 0, 0),
                    vec3<i32>(0, 1, 0), vec3<i32>(0, -1, 0),
                    vec3<i32>(0, 0, 1), vec3<i32>(0, 0, -1),
                );
                for (var k = 0u; k < 6u; k = k + 1u) {
                    let candidate = holon_region_hit(
                        v + offsets[k], ro, rd, t_enter, t_exit, cell * 2.5, chosen.t,
                    );
                    if (candidate.valid && candidate.t < chosen.t) {
                        chosen = candidate;
                    }
                }
            }
            if (chosen.valid) {
                let t_hit = chosen.t;
                let p_hit = chosen.p;
                var n = chosen.n;
                if (dot(n, rd) > 0.0) {
                    n = -n;
                }
                // Contact AO from the plane-wedge relation |P_i ∧ P_j|:
                // open planes stay at 1.0, corner wedges darken toward 0.55.
                let ao = mix(1.0, 0.55, holon_wedge_ao(p_hit));
                // Trilinearly blend appearance across neighbouring occupied
                // cells to eliminate 0.25 m voxel colour steps.
                let app = holon_trilinear_appearance(p_hit, dims, base, cell, chosen.distinction);
                // Mild chroma regularisation so harmonic outliers stay in
                // natural stone/industrial gamut.
                let luma = dot(app.rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
                var seed_rgb = mix(vec3<f32>(luma), app.rgb, 0.78);
                // Per-pixel seed appearance bands: recover the sub-cell
                // harmonic deviation around the cell-centre value already
                // stored in the Holon distinction.
                let band_count = min(u32(holon_bands[0].x), 340u);
                if (band_count > 0u) {
                    let cell_center = base
                        + (vec3<f32>(floor((p_hit - base) / cell)) + vec3<f32>(0.5)) * cell;
                    var delta_p = vec3<f32>(0.0);
                    var delta_c = vec3<f32>(0.0);
                    for (var bi = 0u; bi < band_count; bi = bi + 1u) {
                        let b0 = holon_bands[1u + bi * 3u];
                        if (u32(b0.w + 0.5) != chosen.material) {
                            continue;
                        }
                        let b1 = holon_bands[2u + bi * 3u];
                        let b2 = holon_bands[3u + bi * 3u];
                        let tp = 6.2831853 * dot(b0.xyz, p_hit);
                        let tc = 6.2831853 * dot(b0.xyz, cell_center);
                        delta_p += b2.xyz * cos(tp + b1.xyz);
                        delta_c += b2.xyz * cos(tc + b1.xyz);
                    }
                    seed_rgb = clamp(seed_rgb + 0.70 * (delta_p - delta_c), vec3<f32>(0.02), vec3<f32>(1.0));
                }
                let seed_rough = clamp(app.w, 0.30, 0.96);

                // 4-octave world-space 3D stone/concrete fBm + bump gradient.
                let macro_n = holon_fbm3(p_hit * 2.2);
                let micro_n = holon_fbm3(p_hit * 14.0);
                let eps = 0.018;
                let gx = holon_fbm3((p_hit + vec3<f32>(eps, 0.0, 0.0)) * 11.0) - micro_n;
                let gy = holon_fbm3((p_hit + vec3<f32>(0.0, eps, 0.0)) * 11.0) - micro_n;
                let gz = holon_fbm3((p_hit + vec3<f32>(0.0, 0.0, eps)) * 11.0) - micro_n;
                let bump = vec3<f32>(gx, gy, gz);

                let role = chosen.role;
                let arch = q2_role_reflectance(
                    role, seed_rgb, p_hit, n, ao, 0.0, arch_role_form_descriptor(role),
                );
                hit.valid = true;
                hit.t = t_hit;
                hit.p = p_hit;
                hit.n = arch.normal;
                hit.color = arch.radiance;
                hit.roughness = seed_rough;
                hit.kind = 9u;
                hit.page = 0xFFFFFFFEu;
                hit.synth = 4096u;
                if (role == 8u) {
                    hit.emission = 0.75;
                }
                return hit;
            }
        }
        t += step;
    }
    return hit;
}

/// path and returns immediately.
fn holon_transmission(origin: vec3<f32>, dir: vec3<f32>, sealed: bool) -> f32 {
    // The sealed GI projection uses the resident-boundary flag, not the direct
    // DDA count; the two projections share the same tables.
    let count = select(holon_params.dims_counts.w, holon_params.gi.x, sealed);
    if (count == 0u) {
        return 1.0;
    }
    let dims = holon_params.dims_counts.xyz;
    let base = holon_params.origin_cell.xyz;
    let cell = max(holon_params.origin_cell.w, 1.0e-4);
    let rd = normalize(dir);
    let p0 = (origin - base) / cell;
    if (any(p0 < vec3<f32>(0.0)) || any(p0 >= vec3<f32>(dims))) {
        return select(1.0, 0.0, sealed);
    }
    var t = 0.0;
    var last = vec3<i32>(-1);
    var transmission = 1.0;
    // Dense half-cell stepping over the whole room diagonal: the original
    // 96-step cap stopped at 6 m, so ceiling lamps 8 m above the floor were
    // never occluded by walls, columns or arches and the lighting read flat.
    for (var i = 0u; i < 512u; i = i + 1u) {
        let q = (origin + rd * t - base) / cell;
        if (any(q < vec3<f32>(0.0)) || any(q >= vec3<f32>(dims))) {
            return select(transmission, 0.0, sealed);
        }
        let v = vec3<i32>(floor(q));
        if (any(v != last)) {
            last = v;
            let linear = u32(v.z) * dims.x * dims.y + u32(v.y) * dims.x + u32(v.x);
            let id = holon_index[linear];
            if (id != 0u) {
                let header = holon_headers[id - 1u];
                let offset = header.aux.y;
                let plane_count = header.counts.x;
                for (var k = 0u; k < plane_count; k = k + 1u) {
                    let plane = holon_planes[offset + k];
                    let facing = dot(plane.plane.xyz, rd);
                    if (abs(facing) > 1.0e-6) {
                        transmission *= plane.ap.y;
                    }
                }
                if (transmission <= 0.0) {
                    return 0.0;
                }
            }
        }
        t += cell * 0.5;
    }
    return transmission;
}

/// V2.2 contact AO from the region's plane wedge. A one-plane wall has no
/// wedge; two or more planes darken the contact field by the wedge angle.
fn holon_wedge_ao(p: vec3<f32>) -> f32 {
    let dims = holon_params.dims_counts.xyz;
    if (dims.x == 0u || holon_params.gi.y == 0u) {
        return 0.0;
    }
    let base = holon_params.origin_cell.xyz;
    let cell = max(holon_params.origin_cell.w, 1.0e-4);
    let q = floor((p - base) / cell);
    if (any(q < vec3<f32>(0.0)) || any(q >= vec3<f32>(dims))) {
        return 0.0;
    }
    let center = vec3<i32>(q);
    var ao = 0.0;
    // A corner's wedge is strongest at the shared cell and falls off into the
    // neighboring contact ring. The planes are the exact region set; this is
    // a distance projection, not a screen-space halo.
    for (var dz = -1; dz <= 1; dz = dz + 1) {
        for (var dy = -1; dy <= 1; dy = dy + 1) {
            for (var dx = -1; dx <= 1; dx = dx + 1) {
                let v = center + vec3<i32>(dx, dy, dz);
                if (any(v < vec3<i32>(0)) || any(v >= vec3<i32>(dims))) {
                    continue;
                }
                let linear = u32(v.z) * dims.x * dims.y + u32(v.y) * dims.x + u32(v.x);
                let id = holon_index[linear];
                if (id == 0u) {
                    continue;
                }
                let header = holon_headers[id - 1u];
                if (header.counts.x < 2u) {
                    continue;
                }
                let a = holon_planes[header.aux.y];
                let b = holon_planes[header.aux.y + 1u];
                let wedge = clamp(1.0 - abs(dot(a.plane.xyz, b.plane.xyz)), 0.0, 1.0);
                let cell_center = base + (vec3<f32>(v) + vec3<f32>(0.5)) * cell;
                let distance = length(p - cell_center);
                let falloff = clamp(1.0 - distance / (cell * 1.5), 0.0, 1.0);
                ao = max(ao, wedge * falloff);
            }
        }
    }
    return ao;
}

/// V2.2 plane-wedge bevel: near a 2+ plane region the surface normal turns
/// toward the adjacent plane, so the corner reads as a rounded geometric edge
/// and not only as a dark AO patch.
fn holon_bevel_normal(p: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    if (holon_params.gi.y == 0u || holon_params.dims_counts.x == 0u) {
        return n;
    }
    let dims = holon_params.dims_counts.xyz;
    let base = holon_params.origin_cell.xyz;
    let cell = max(holon_params.origin_cell.w, 1.0e-4);
    let q = floor((p - base) / cell);
    if (any(q < vec3<f32>(0.0)) || any(q >= vec3<f32>(dims))) {
        return n;
    }
    let center = vec3<i32>(q);
    var best = n;
    var best_w = 0.0;
    for (var dz = -1; dz <= 1; dz = dz + 1) {
        for (var dy = -1; dy <= 1; dy = dy + 1) {
            for (var dx = -1; dx <= 1; dx = dx + 1) {
                let v = center + vec3<i32>(dx, dy, dz);
                if (any(v < vec3<i32>(0)) || any(v >= vec3<i32>(dims))) {
                    continue;
                }
                let linear =
                    u32(v.z) * dims.x * dims.y + u32(v.y) * dims.x + u32(v.x);
                let id = holon_index[linear];
                if (id == 0u) {
                    continue;
                }
                let header = holon_headers[id - 1u];
                let count = header.counts.x;
                if (count < 2u) {
                    continue;
                }
                let cell_center = base + (vec3<f32>(v) + vec3<f32>(0.5)) * cell;
                let falloff =
                    clamp(1.0 - length(p - cell_center) / (cell * 1.5), 0.0, 1.0);
                for (var k = 0u; k < count; k = k + 1u) {
                    let pn = holon_planes[header.aux.y + k].plane.xyz;
                    let alignment = abs(dot(pn, n));
                    if (alignment > 0.9) {
                        continue;
                    }
                    let w = falloff * (1.0 - alignment);
                    if (w > best_w) {
                        best_w = w;
                        best = pn;
                    }
                }
            }
        }
    }
    if (best_w <= 0.0) {
        return n;
    }
    return normalize(mix(n, best, clamp(best_w * 0.5, 0.0, 0.5)));
}

/// V2.2 directional GI visibility: five upward hemisphere rays through the
/// one complex. The compact support is sealed at its exit (the room shell), so
/// a cavity below a full-span wall returns zero instead of a coarse leak.
fn holon_gi_visibility(p: vec3<f32>, n: vec3<f32>) -> f32 {
    if (holon_params.gi.x == 0u || holon_params.dims_counts.x == 0u) {
        return 1.0;
    }
    let dirs = array<vec3<f32>, 5>(
        vec3<f32>(0.0, 1.0, 0.0),
        normalize(vec3<f32>(0.707, 0.707, 0.0)),
        normalize(vec3<f32>(-0.707, 0.707, 0.0)),
        normalize(vec3<f32>(0.0, 0.707, 0.707)),
        normalize(vec3<f32>(0.0, 0.707, -0.707)),
    );
    let origin = p + n * SHADOW_EPSILON;
    var visibility = 0.0;
    for (var k = 0u; k < 5u; k = k + 1u) {
        visibility += holon_transmission(origin, dirs[k], true);
    }
    return visibility * 0.2;
}

fn architecture_occlusion(
    p: vec3<f32>,
    light: vec3<f32>,
    n: vec3<f32>,
    light_index: u32,
) -> f32 {
    let origin = p + n * SHADOW_EPSILON;
    let delta = light - origin;
    let distance = length(delta);
    if (distance <= SURFACE_EPSILON) {
        return 1.0;
    }
    let radius = select(
        0.0,
        lights[light_index].position.w,
        light_index != 0xFFFFFFFFu,
    );
    let reach = max(distance - max(radius, SURFACE_EPSILON), 0.0);
    if (reach <= 0.0) {
        return 1.0;
    }
    let dir = delta / distance;
    let blocked = trace_observed_shadow(origin + dir * SHADOW_EPSILON, dir, reach);
    return select(1.0, 0.0, blocked.valid && blocked.glass == 0u && blocked.emission <= 0.0);
}

fn opaque_occlusion_dir(
    origin: vec3<f32>,
    dir: vec3<f32>,
    distance: f32,
    include_panels: bool,
    light_index: u32,
    use_field: bool,
) -> f32 {
    if (use_field && field_visibility(origin, light_index) == 0u) {
        return 0.0;
    }
    // The one region complex's boundary transmission, read along the same ray.
    // With no complex uploaded the product path does not enter the DDA.
    var holon = 1.0;
    if (holon_params.dims_counts.w > 0u) {
        holon = holon_transmission(origin + dir * SHADOW_EPSILON, dir, false);
        if (holon <= 0.0) {
            return 0.0;
        }
    }
    // Structural shadows are their own stratum; the field above still answers
    // when the structural ray is off. The ray starts just off the surface and
    // must not run past the light.
    if (camera.level_params.x > 0.5 && camera.options.y > 0.5) {
        let reach = distance;
        if (reach > 0.0) {
            let blocked = trace_observed_shadow(origin + dir * SHADOW_EPSILON, dir, reach);
            // An emissive boundary is a source, not an occluder. The same rule
            // that keeps a bulb from shadowing its own light keeps an observed
            // glowing surface from casting an opaque shadow.
            if (blocked.valid && blocked.glass == 0u && blocked.emission <= 0.0) {
                // A partial support cell transmits its open fraction. A free
                // cell (1) with an observed blocker is still observed geometry;
                // 1 is not an open hole. A blocked cell (0) stays blocked.
                let fraction = aperture_fraction_at(blocked.p);
                return select(0.0, fraction, fraction > 0.0 && fraction < 1.0) * holon;
            }
        }
    }
    // One support for every emitter: a lamp ray meets the same point support a
    // sky ray does, so the carrier ladder is a property of the world, not of
    // the emitter that happens to be asking.
    if (include_panels && camera.sky_params.z > 0.5 && sky_blocked(origin, dir, distance)) {
        return 0.0;
    }
    return holon;
}

/// The fraction of the upper hemisphere the support leaves open, at `p`.
///
/// This is not an effect: a lamp is a delta measure on directions, the sky is a
/// constant one, and both are the same operator summed against the same
/// ray/segment test. A cosine-weighted quadrature of order N is the measure's
/// discretisation, not a quality knob; the directions are a fixed lattice in the
/// surface frame, so the seed stays a function of its inputs.
const HEMISPHERE_STEPS: u32 = 8u;

fn hemisphere_visibility(p: vec3<f32>, n: vec3<f32>, occupied: bool) -> f32 {
    let reference = select(
        vec3<f32>(0.0, 1.0, 0.0),
        vec3<f32>(1.0, 0.0, 0.0),
        abs(n.y) >= 0.999,
    );
    let t = normalize(cross(reference, n));
    let b = cross(n, t);
    let reach = max(length(camera.room_max.xyz - camera.room_min.xyz), 0.25);
    let origin = p + n * SHADOW_EPSILON;
    var open = 0.0;
    for (var i = 0u; i < HEMISPHERE_STEPS; i = i + 1u) {
        // Cosine-weighted: u uniform gives sqrt(u) as the tangent radius.
        let u = (f32(i) + 0.5) / f32(HEMISPHERE_STEPS);
        let phi = 6.28318530718 * fract(f32(i) * 0.61803398875);
        let r = sqrt(u);
        let d = normalize(t * (r * cos(phi)) + b * (r * sin(phi)) + n * sqrt(max(0.0, 1.0 - u)));
        if (occupied) {
            open += select(1.0, 0.0, sky_blocked(origin, d, reach));
        } else {
            open += opaque_occlusion_dir(origin, d, reach, true, 0xFFFFFFFFu, false);
        }
    }
    return open / f32(HEMISPHERE_STEPS);
}

/// The sky measure's occlusion. The law is one operator; the *carrier* is a
/// cache. When the host has published a field baked from the point support,
/// that field is the operator's sampled value; otherwise the ray operator over
/// the triangle support answers.
fn sky_occlusion(p: vec3<f32>, n: vec3<f32>) -> f32 {
    // One operator; the carrier is chosen by what the seed measured. Exact
    // architecture answers from its own continuous metric boundary; elsewhere
    // the occupancy (points) carries the slats and triangle rays answer.
    if (holon_params.arch.x != 0u) {
        // One visibility operator: the sky measure is the same hemisphere
        // integral over the unified Holon support/architecture boundary.
        return hemisphere_visibility(p, n, false);
    }
    return hemisphere_visibility(p, n, camera.sky_params.z > 0.5);
}

// Dynamic capsules are a boundary section, not a second shadow world. The
// same ray/segment relation the shadow field validates is queried per pixel
// for the one light the active set selected. The loop is bounded by the
// section instance count and a fixed cap; other lights keep the observed ray.
/// Conservative segment-vs-AABB reject: true when the segment
/// `origin + t·dir`, t ∈ [0, tmax], cannot touch the box. Template bounds
/// contain every capsule surface (endpoint ± radius per axis), so a miss
/// here proves no capsule in the instance can be hit — exact, not sampled.
fn ray_misses_aabb(origin: vec3<f32>, dir: vec3<f32>, lo: vec3<f32>, hi: vec3<f32>, tmax: f32) -> bool {
    var tmin = 0.0;
    var tmax2 = tmax;
    if (abs(dir.x) < 1.0e-8) {
        if (origin.x < lo.x || origin.x > hi.x) { return true; }
    } else {
        let inv = 1.0 / dir.x;
        var t0 = (lo.x - origin.x) * inv;
        var t1 = (hi.x - origin.x) * inv;
        if (inv < 0.0) { let tmp = t0; t0 = t1; t1 = tmp; }
        tmin = max(tmin, t0);
        tmax2 = min(tmax2, t1);
        if (tmax2 < tmin) { return true; }
    }
    if (abs(dir.y) < 1.0e-8) {
        if (origin.y < lo.y || origin.y > hi.y) { return true; }
    } else {
        let inv = 1.0 / dir.y;
        var t0 = (lo.y - origin.y) * inv;
        var t1 = (hi.y - origin.y) * inv;
        if (inv < 0.0) { let tmp = t0; t0 = t1; t1 = tmp; }
        tmin = max(tmin, t0);
        tmax2 = min(tmax2, t1);
        if (tmax2 < tmin) { return true; }
    }
    if (abs(dir.z) < 1.0e-8) {
        if (origin.z < lo.z || origin.z > hi.z) { return true; }
    } else {
        let inv = 1.0 / dir.z;
        var t0 = (lo.z - origin.z) * inv;
        var t1 = (hi.z - origin.z) * inv;
        if (inv < 0.0) { let tmp = t0; t0 = t1; t1 = tmp; }
        tmin = max(tmin, t0);
        tmax2 = min(tmax2, t1);
        if (tmax2 < tmin) { return true; }
    }
    return false;
}

fn capsule_shadow(
    p: vec3<f32>,
    n: vec3<f32>,
    light: vec3<f32>,
    light_index: u32,
) -> f32 {
    var is_shadow_light = false;
    for (var i = 0u; i < section_table.shadow_light_count; i = i + 1u) {
        is_shadow_light = is_shadow_light || section_table.shadow_lights[i] == light_index;
    }
    if (section_table.count == 0u || !is_shadow_light || light_index == 0xFFFFFFFFu) {
        return 1.0;
    }
    let origin = p + n * SHADOW_EPSILON;
    let offset = light - origin;
    let distance = length(offset);
    if (distance <= SURFACE_EPSILON) {
        return 1.0;
    }
    let dir = offset / distance;
    let start = origin + dir * SHADOW_EPSILON;
    let instance_count = min(section_table.count, 8u);
    for (var i = 0u; i < instance_count; i = i + 1u) {
        let instance = section_table.instances[i];
        if (instance.template_index >= section_table.template_count) {
            continue;
        }
        let section = section_table.templates[instance.template_index];
        if (section.kind != 1u
            || (section.flags & SECTION_PRIMITIVE_MASK) != 0u) {
            continue;
        }
        if (ray_misses_aabb(start, dir, section.min.xyz, section.max.xyz, distance)) {
            continue;
        }
        let end = min(instance.base + instance.count, instance.base + 64u);
        for (var c = instance.base; c < end; c = c + 1u) {
            let capsule = capsules[c];
            // Emissive sources and negative cavity carves do not cast shadows.
            if (capsule.color.w > 0.0 || capsule.form.x < 0.0) {
                continue;
            }
            let r_max = max(capsule.a.w, capsule.b.w);
            let hit = segment_distance(start, dir, capsule.a.xyz, capsule.b.xyz);
            if (hit.x < r_max && hit.y < distance) {
                return 0.0;
            }
        }
    }
    return 1.0;
}

/// Broad colour bleeding through a transmissive sphere: the chord the light
/// takes through the glass, tinted by the sphere's own absorption. The focused
/// caustic is the other projection of the same boundary.
fn glass_transmission(p: vec3<f32>, light: vec3<f32>) -> vec3<f32> {
    let delta = light - p;
    let distance = length(delta);
    if (distance <= 1.0e-5) {
        return vec3<f32>(1.0);
    }
    let dir = delta / distance;
    var tint = vec3<f32>(1.0);
    let count = u32(camera.misc.w);
    for (var i = 0u; i < count; i = i + 1u) {
        let sphere = spheres[i];
        if (sphere.medium.x <= 0.0) {
            continue;
        }
        // The absorption chord uses the bounding sphere: the wave amplitude is
        // a fraction of the radius, and the broad transmission is not a
        // per-texel caustic. The focused path keeps the exact surface.
        let bound = sphere.center_radius.w;
        let oc = p - sphere.center_radius.xyz;
        let b = dot(oc, dir);
        let c = dot(oc, oc) - bound * bound;
        let disc = b * b - c;
        if (disc <= 0.0) {
            continue;
        }
        let root = sqrt(disc);
        let t0 = -b - root;
        let t1 = -b + root;
        if (t1 <= 0.0 || t0 >= distance) {
            continue;
        }
        let path = max(min(t1, distance) - max(t0, 0.0), 0.0);
        tint *= exp(-sphere.absorption.rgb * sphere.medium.z * path);
    }
    return tint;
}

fn spot_factor(light: Light, p: vec3<f32>) -> f32 {
    if (light.direction_outer.w <= -0.999) {
        return 1.0;
    }
    let axis = light.direction_outer.xyz;
    if (length(axis) <= 1.0e-6) {
        return 0.0;
    }
    let to_surface = normalize(p - light.position.xyz);
    let outer = light.direction_outer.w;
    let inner = max(light.spot_inner.x, outer + 1.0e-4);
    return smoothstep(outer, inner, dot(to_surface, normalize(axis)));
}

@compute @workgroup_size(4, 4, 4)
fn gi_coarse_update(@builtin(global_invocation_id) id: vec3<u32>) {
    let dims = vec3<u32>(camera.gi_coarse.xyz);
    if (camera.gi_coarse.w < 0.5 || any(id >= dims)) {
        return;
    }
    let p = camera.room_min.xyz
        + (vec3<f32>(id) + 0.5) / camera.gi_coarse.xyz
            * (camera.room_max.xyz - camera.room_min.xyz);
    var value = vec3<f32>(0.0);
    let count = u32(camera.resolution.z);
    for (var i = 0u; i < count; i = i + 1u) {
        let light = lights[i];
        let offset = light.position.xyz - p;
        let d2 = max(dot(offset, offset), 0.25);
        let spot = spot_factor(light, p);
        value += light.color.rgb * light.color.w / (0.6 + d2) * spot;
    }
    // Resident reduction: where the sparse atlas holds this cell, the coarse
    // field is the solved chromatic radiance, not a neutral analytic direct.
    // The update reads the previous frame's sample; a coarse fallback tolerates
    // one frame of lag.
    if (camera.gi_flags.x > 0.5) {
        let dims = camera.gi_dims.xyz;
        let base = vec3<u32>(
            clamp(
                vec3<f32>(id) / camera.gi_coarse.xyz * dims,
                vec3<f32>(0.0),
                dims - vec3<f32>(1.0),
            ),
        );
        var total = vec3<f32>(0.0);
        var count = 0.0;
        for (var z = 0u; z < 4u; z = z + 1u) {
            for (var y = 0u; y < 4u; y = y + 1u) {
                for (var x = 0u; x < 4u; x = x + 1u) {
                    let cell = min(
                        base + vec3<u32>(x, y, z),
                        vec3<u32>(dims) - vec3<u32>(1u),
                    );
                    let brick = cell / vec3<u32>(4u);
                    let slot = textureLoad(brick_index, brick, 0).r;
                    if (slot == 0u) {
                        continue;
                    }
                    let local = cell % vec3<u32>(4u);
                    total += textureLoad(gi_tex, atlas_coord(slot, local), 0).rgb;
                    count += 1.0;
                }
            }
        }
        if (count > 0.0) {
            value = total / count * camera.misc.x;
        }
    }
    textureStore(
        gi_coarse_storage,
        id,
        vec4<f32>(
            clamp(value / max(camera.misc.x, 1.0e-6), vec3<f32>(0.0), vec3<f32>(1.0)),
            1.0,
        ),
    );
}

@group(0) @binding(34) var gi_coarse_input: texture_3d<f32>;
@group(0) @binding(35) var gi_coarse_output: texture_storage_3d<rgba8unorm, write>;
@group(0) @binding(47) var gi_coarse_moment_storage: texture_storage_3d<rgba8unorm, write>;

@compute @workgroup_size(4, 4, 4)
fn gi_coarse_cascade(@builtin(global_invocation_id) id: vec3<u32>) {
    let dims = vec3<i32>(camera.gi_coarse.xyz);
    if (camera.gi_coarse.w < 0.5 || any(vec3<i32>(id) >= dims)) {
        return;
    }
    let center = textureLoad(gi_coarse_input, vec3<i32>(id), 0).rgb;
    var sum = vec3<f32>(0.0);
    var weight = 0.0;
    for (var dz = -1; dz <= 1; dz = dz + 1) {
        for (var dy = -1; dy <= 1; dy = dy + 1) {
            for (var dx = -1; dx <= 1; dx = dx + 1) {
                let n = vec3<i32>(id) + vec3<i32>(dx, dy, dz);
                if (any(n < vec3<i32>(0)) || any(n >= dims)) {
                    continue;
                }
                sum += textureLoad(gi_coarse_input, n, 0).rgb;
                weight += 1.0;
            }
        }
    }
    let gather = center * 0.55 + sum / max(weight, 1.0) * 0.45;
    let next = center + camera.coarse_params.x * gather;
    textureStore(
        gi_coarse_output,
        id,
        vec4<f32>(clamp(next, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0),
    );
}

/// The coarse field's grade-1 moment. The coarse radiance is the fallback for
/// non-resident sparse bricks; without this channel `gi_moment_cell` returns
/// neutral there and the directional term dies at the brick boundary.
@compute @workgroup_size(4, 4, 4)
fn gi_coarse_moment(@builtin(global_invocation_id) id: vec3<u32>) {
    let dims = vec3<i32>(camera.gi_coarse.xyz);
    if (camera.gi_coarse.w < 0.5 || any(vec3<i32>(id) >= dims)) {
        return;
    }
    let center = textureLoad(gi_coarse_input, vec3<i32>(id), 0).rgb;
    var sum = vec3<f32>(0.0);
    var moment = vec3<f32>(0.0);
    var chroma_sq = 0.0;
    var weight = 0.0;
    for (var dz = -1; dz <= 1; dz = dz + 1) {
        for (var dy = -1; dy <= 1; dy = dy + 1) {
            for (var dx = -1; dx <= 1; dx = dx + 1) {
                let n = vec3<i32>(id) + vec3<i32>(dx, dy, dz);
                if (any(n < vec3<i32>(0)) || any(n >= dims)) {
                    continue;
                }
                let radiance = textureLoad(gi_coarse_input, n, 0).rgb;
                sum += radiance;
                let chroma = radiance
                    - vec3<f32>(dot(radiance, vec3<f32>(0.2126, 0.7152, 0.0722)));
                chroma_sq += dot(chroma, chroma);
                let offset = vec3<f32>(f32(dx), f32(dy), f32(dz));
                let length_sq = dot(offset, offset);
                if (length_sq > 0.0) {
                    moment += (offset * inverseSqrt(length_sq)) * length(chroma);
                }
                weight += 1.0;
            }
        }
    }
    let gather = center * 0.55 + sum / max(weight, 1.0) * 0.45;
    let m = moment / max(weight, 1.0);
    let m_len = length(m);
    let dir = select(vec3<f32>(0.0), m / max(m_len, 1.0e-5), m_len > 1.0e-5);
    let mean = sum / max(weight, 1.0);
    let chroma_mean =
        mean - vec3<f32>(dot(mean, vec3<f32>(0.2126, 0.7152, 0.0722)));
    let variance =
        chroma_sq / max(weight, 1.0) - dot(chroma_mean, chroma_mean);
    let spread = sqrt(max(variance, 0.0));
    let mag = clamp(m_len / max(spread, 1.0e-5), 0.0, 1.0);
    textureStore(
        gi_coarse_moment_storage,
        id,
        vec4<f32>(clamp(dir * 0.5 + 0.5, vec3<f32>(0.0), vec3<f32>(1.0)), mag),
    );
}

struct Shade {
    // Direct light with the clear-air structural shadow: the observed/base
    // layer. The ambient constant is part of the base, not the field.
    base: vec3<f32>,
    // GI, colored-medium transport, caustics, and scatter halo. The dynamic
    // field contribution; zero leaves the base layer alone.
    field: vec3<f32>,
};

/// The display pass owns the one filmic curve. Transport writes exposed linear
/// radiance so the glare kernel can sample it before the curve.

fn receiver_caustic(p: vec3<f32>) -> vec3<f32> {
    var value = vec3<f32>(0.0);
    if (camera.options.x < 0.5) {
        return value;
    }
    // Layer 0's `sun.w` is the section count; no caustic is one branch, not
    // eight disabled-chart tests on every shaded pixel.
    let count = min(u32(caustics[0].sun.w), 8u);
    // Each caustic is a receiver chart. The point selects the first chart whose
    // bounds contain it: disjoint sections are the common case. Keep the
    // texture sample outside the loop; a sample inside divergent control flow
    // is the difference between 7 and 35 ms on the breakout scene.
    var layer = 0xFFFFFFFFu;
    for (var i = 0u; i < count; i = i + 1u) {
        let chart = caustics[i];
        // The chart is a receiver plane, not a volume: a surface far above or
        // below the receiver is not this caustic (the table's leg is not).
        if (chart.min.w < 0.5 || p.y >= chart.plane.x) {
            continue;
        }
        if (abs(p.y - chart.absorption.w) > 0.08) {
            continue;
        }
        if (any(p.xz < chart.min.xz) || any(p.xz > chart.max.xz)) {
            continue;
        }
        layer = i;
        break;
    }
    if (layer >= count) {
        return value;
    }
    let chart = caustics[layer];
    let extent = max(chart.max.xz - chart.min.xz, vec2<f32>(1.0e-6));
    let uv = clamp((p.xz - chart.min.xz) / extent, vec2<f32>(0.0), vec2<f32>(1.0));
    let depth = max(chart.plane.x - p.y, 0.0);
    value += textureSampleLevel(caustic_chart, samp, uv, i32(layer), 0.0).rgb
        * exp(-chart.absorption.rgb * depth);
    return value;
}

/// One dielectric specular lobe for every non-metal boundary. The material's
/// roughness is the relation; this is its projection, not a second material.
fn specular_ggx(n: vec3<f32>, v: vec3<f32>, l: vec3<f32>, roughness: f32, f0: f32) -> f32 {
    let a = max(roughness * roughness, 1.0e-3);
    let a2 = a * a;
    let h = normalize(v + l);
    let ndl = max(dot(n, l), 0.0);
    let ndv = max(dot(n, v), 1.0e-4);
    let ndh = max(dot(n, h), 0.0);
    let vdh = max(dot(v, h), 0.0);
    let denom = ndh * ndh * (a2 - 1.0) + 1.0;
    let d = a2 / (3.14159265 * max(denom * denom, 1.0e-6));
    let k = a * 0.5;
    let g = (ndl / (ndl * (1.0 - k) + k)) * (ndv / (ndv * (1.0 - k) + k));
    let f = f0 + (1.0 - f0) * pow(1.0 - vdh, 5.0);
    return d * g * f / max(4.0 * ndl * ndv, 1.0e-4) * ndl;
}

/// The one appearance function: what a surface *is*, before any light.
///
/// Three records can describe a surface's appearance — an observed page (the
/// footage's own pixels), a synthetic material (the fitted form), or the bare
/// material colour. They are one function so the rule holds once:
///
///   albedo is reflectance; light applies once, later.
///
/// That rule was violated twice in one day: the page branch multiplied by the
/// observed lightmap (sampled panels rendered at 0.49-0.60 of their unsampled
/// brightness, costing V1 about 10 MAE), and a page composite carried no form at
/// all. A page is an appearance like a synthetic colour, never a light.
/// One appearance record, with its face named. RGB is the colour; A is 1 when
/// the record already carries the light it saw (a lightmap, a solid observed
/// sample) and 0 when it is a fitted reflectance. Measured: a page is a broad
/// multi-view average that still must be lit by the direct measures, so a page
/// is a broad *reflectance* whose sky is already in it; the face suppresses
/// only the measure the page already carries, never all light. Geometry and
/// light are dual faces of one surface; the face names which has been applied.
fn appearance_albedo(
    tex: u32,
    synth: u32,
    tex_uv: vec2<f32>,
    p: vec3<f32>,
    normal: vec3<f32>,
    color: vec3<f32>,
    light: vec3<f32>,
    atlas_enabled: bool,
) -> vec4<f32> {
    if (!atlas_enabled) {
        // Diagnostic: mean colour, no raster sample.
        return vec4<f32>(color * light, 1.0);
    }
    let slot = material_slot(synth);
    if (material_tile(tex) < 256u) {
        let atlas_tile = material_tile(tex);
        let tile = vec2<f32>(f32(atlas_tile % 16u), f32(atlas_tile / 16u));
        let inset = (fract(tex_uv) * 126.0 + 1.0) / 128.0;
        let atlas_uv = (tile + inset) / 16.0;
        // Analytic LOD: the atlas now carries a mip chain, so minification is
        // filtered instead of aliasing the full-resolution page. A tangent
        // footprint of one texel is level 0; 128 texels is level 7.
        let texel_foot = max(fwidth(tex_uv.x), fwidth(tex_uv.y)) * 128.0;
        let lod = clamp(log2(max(texel_foot, 1.0)), 0.0, 6.0);
        let sampled = textureSampleLevel(observed_textures, samp, atlas_uv, lod);
        var page = sampled.rgb;
        // The page is a multi-view average and therefore smooth; the fitted form
        // still knows where the sharp edges are, so its *deviation* from the
        // fitted albedo is added — appearance plus form, with no weight to tune.
        if (synth < 4096u && slot < 256u) {
            let pattern = synth_material_color(synth_materials[slot], tex_uv, p, normal);
            page = max(page + (pattern - color), vec3<f32>(0.0));
        }
        // The page's alpha is its face: 1 = the page carries the light it saw
        // (the radiance), 0 = a reflectance detail whose light applies later.
        return vec4<f32>(page, sampled.a);
    }
    if (synth < 4096u && slot < 256u) {
        return vec4<f32>(synth_material_color(synth_materials[slot], tex_uv, p, normal), 0.0);
    }
    // No reflectance was measured for this surface: the baked lightmap is its
    // only appearance, and it is applied here rather than later.
    return vec4<f32>(color * light, 1.0);
}

/// The field's contribution, before any emitter: the GI boundary and the
/// receiver caustic. A field is the one measure that needs no direction, so it
/// is not an entry in the delta loop.
fn ambient_field(p: vec3<f32>, n: vec3<f32>, albedo: vec3<f32>) -> vec3<f32> {
    var flux = gi_at_surface(p, n) * GI_DISPLAY_GAIN;
    if (holon_params.arch4.w > 0.5) {
        // Masonry/timber closure: the local sparse chart leaves cell-sized
        // steps on unpatterned slabs; the trilinear global support field
        // carries the same bounce without the grid patch.
        let span = (camera.room_max.xyz - camera.room_min.xyz)
            / max(camera.gi_dims.xyz, vec3<f32>(1.0));
        let gy = gi_global_at(p + n * span * 1.5);
        flux = gy * GI_DISPLAY_GAIN;
    }
    flux += albedo * receiver_caustic(p);
    return flux;
}

/// The sky is the constant measure: one emitter over the hemisphere, not a
/// direction. A face that already carries the sky it saw does not receive it
/// twice, so the face is the emitter's membership, not a shading branch.
fn sky_flux(p: vec3<f32>, n: vec3<f32>, observed_light: bool) -> vec3<f32> {
    // A closed interior roof blocks the direct sky hemisphere: the support
    // voxel grid is not a sky aperture, and leaking it painted rectangular
    // cell patches on smooth floors (measured by sky_debug). Open worlds keep
    // the sky measure.
    if (holon_params.arch2.w > 0.5) {
        return vec3<f32>(0.0);
    }
    if (camera.sky_params.x > 0.5 && camera.sky_sun.w > 0.5 && !observed_light) {
        let sky = 0.6 * camera.sky_zenith.rgb + 0.4 * camera.sky_horizon.rgb;
        return sky * sky_occlusion(p, n);
    }
    return vec3<f32>(0.0);
}

fn shade(
    albedo_in: vec3<f32>,
    p: vec3<f32>,
    n: vec3<f32>,
    rd: vec3<f32>,
    roughness: f32,
    specular_weight: f32,
    sheen_weight: f32,
    sheen_tangent: vec3<f32>,
    observed_light: bool,
    // The carrier is video-derived radiance (a fused surface), not a page
    // with a lightmap: no field light is added on top of the footage.
    video_radiance: bool,
    // A secondary ray pays no shadow rays: the same law, one mode. A separate
    // cheap law drifted from this one (it dropped albedo on transmitted light).
    cast_shadows: bool,
    // The surface's own 0..1 coordinate: the material is mapped once per face,
    // not painted by a world-space grid that slides under the camera.
    panel_uv: vec2<f32>,
    // Stable per-material luminance used only for field-texture tile choice.
    // Architecture passes the seed material colour so procedural mortar and
    // bevel variation cannot flip the material page mid-surface.
    field_material_lum: f32,
    // Exact architecture uses its procedural seed material forms; wall role 10
    // additionally modulates with band-limited monochrome de-lit source grain
    // (never observed chroma or radiance). The swatched carriers use full tile.
    use_field_texture: bool,
) -> Shade {
    var albedo = albedo_in;
    // An appearance face that already carries the light it saw (a page, a
    // lightmap sample) *is* the radiance. The one generative pair is not applied
    // twice: the face's alpha named which side of the pair the record holds.
    // Dynamic excitation is a later delta (L_out = L_base + L_field_dynamic),
    // not a second application of the seed's static light.
    if (observed_light) {
        // The base is the observed radiance, untouched. Receiver caustics
        // are field-dynamic light on that base (the same addition the
        // terrain path makes), so they join as the field term, never by
        // rewriting the observed colour.
        // A video-derived surface has no dynamic light in its evidence: the
        // footage already holds every photon it saw, so the field term is
        // zero. Adding a caustic here brightened the world ~8% over the
        // source (render mean 149 vs 137 at an observed pose).
        if (video_radiance) {
            if (wit.control2.x < 0.5) {
                return Shade(albedo, vec3<f32>(0.0));
            }
            // Intervention: lights introduced after the observation are the
            // field's contribution on the observed base. The lights that were
            // present when the footage was taken live inside the radiance and
            // are not in the transport list, so they cannot double-count.
        } else {
            return Shade(albedo, albedo * receiver_caustic(p));
        }
    }
    var base = camera.ambient.rgb;
    // The per-plane orthographic material bake: floor (0), wall (1), ceiling
    // (2) tiles, sampled by the surface's own orientation. Not a view paste.
    if (camera.field_tex.x > 0.5 && use_field_texture) {
        var tile = 0.0;
        if (n.y < -0.5) {
            tile = 2.0;
        } else if (abs(n.y) > 0.5) {
            tile = 0.0;
        } else {
            let lum = field_material_lum;
            if (lum > camera.field_tex.w) {
                tile = 4.0;
            } else if (lum > camera.field_tex.z) {
                tile = 3.0;
            } else {
                tile = 1.0;
            }
        }
        let tiled = fract(panel_uv * camera.field_tex.y);
        let tile_origin = vec2<f32>(tile, 0.0);
        let atlas_uv = (tile_origin + (tiled * 126.0 + 1.0) / 128.0) / 16.0;
        // Analytic LOD: never sample a texel the pixel cannot resolve, so a
        // moving camera does not shimmer the tiled texture.
        let dist = length(p - camera.position_time.xyz);
        let focal = camera.resolution.y * 0.5 / max(camera.forward_tan.w, 1.0e-4);
        let texels = dist / max(focal, 1.0) * 128.0 * camera.field_tex.y;
        let lod = clamp(log2(max(texels, 1.0)), 0.0, 7.0);
        // The field swatches are de-lit material grain, not a second albedo
        // colour: only band-limited luminance detail modulates the seed
        // reflectance, once per pixel, after the mip chain has removed any
        // recognizable perspective crop.
        let page = textureSampleLevel(observed_textures, samp, atlas_uv, lod).rgb;
        let page_l = dot(page, vec3<f32>(0.2126, 0.7152, 0.0722));
        let detail = clamp(page_l / 0.42, 0.86, 1.14);
        albedo = clamp(albedo * mix(1.0, detail, 0.50), vec3<f32>(0.02), vec3<f32>(1.4));
    }
    // The measured grain: the observed radiance's high-frequency residual,
    // carried onto the reflectance surface as a neutral tonal texture.
    if (camera.ambient.w > 0.0) {
        let grain = value_noise3(p * 22.0) - 0.5;
        albedo = clamp(albedo * (1.0 + camera.ambient.w * grain), vec3<f32>(0.02), vec3<f32>(1.5));
    }
    // An intervention adds the introduced lights, not a second ambient: the
    // observed radiance already holds the ambient it was captured with.
    var field = select(ambient_field(p, n, albedo), vec3<f32>(0.0),
                       video_radiance && wit.control2.x > 0.5);
    var specular = vec3<f32>(0.0);
    var specular_field = vec3<f32>(0.0);
    // Light that reaches the surface through the field (a transmitted lobe) is
    // the light's contribution, not the ambient's: it accumulates here and
    // joins the flux once, after the loop.
    var transmitted = vec3<f32>(0.0);
    let v = -rd;
    let count = u32(camera.light_split.x);
    // Two shadow rays per pixel, chosen by attenuated ndotl. Remaining
    // lights are unshadowed and rely on the field; this is a light-importance
    // relation, not a fixed light index.
    var shadow0 = 0xFFFFFFFFu;
    var shadow1 = 0xFFFFFFFFu;
    var best0 = 0.0;
    var best1 = 0.0;
    if (camera.options.y > 0.5) {
        for (var i = 0u; i < count; i = i + 1u) {
            let li = lights[i];
            if (li.spot_inner.y < 0.5) {
                continue;
            }
            let off = li.position.xyz - p;
            let d2 = max(dot(off, off), 0.25);
            let ndotl = max(dot(n, normalize(off)), 0.0);
            // Exact pruning (v3 P7): spot_factor lies in [0, 1], so a light
            // whose unspotted weight cannot beat the current runner-up can
            // never enter the top two — skip its spot evaluation entirely.
            // Measured: this loop's spot_factor calls cost ~2.5 ms at 1080p.
            let weight0 = li.color.w * ndotl / (0.6 + d2);
            if (weight0 <= best1) {
                continue;
            }
            let weight = weight0 * spot_factor(li, p);
            if (weight > best0) {
                best1 = best0;
                shadow1 = shadow0;
                best0 = weight;
                shadow0 = i;
            } else if (weight > best1) {
                best1 = weight;
                shadow1 = i;
            }
        }
    }
    // The two strongest caustic lights are a property of the active set, not of
    // this surface: the CPU resolves them once per frame.

    for (var i = 0u; i <= count; i = i + 1u) {
        // The last member of the active set is the sun: a delta measure at
        // infinity. It carries no falloff and its shadow is one exact ray, so
        // it is an entry in the same transport as a lamp, not a second block.
        if (i == count) {
            if (camera.sky_sun.w > 0.5) {
                let sun_dir = normalize(camera.sky_sun.xyz);
                let ndotl = max(dot(n, sun_dir), 0.0);
                if (ndotl > 0.0) {
                    if (cast_shadows) {
                        let shadow = trace(p + n * SHADOW_EPSILON, sun_dir);
                        if (!shadow.valid) {
                            field += albedo * camera.sky_sun_color.rgb
                                * camera.sky_sun_color.w * ndotl;
                            // The same lobe a lamp gets: a delta carries both
                            // faces of its measure, diffuse and specular.
                            if (specular_weight > 0.0) {
                                let spec = specular_ggx(n, v, sun_dir, roughness, 0.04)
                                    * specular_weight;
                                specular += camera.sky_sun_color.rgb * spec
                                    * camera.sky_sun_color.w;
                            }
                        }
                    } else {
                        field += albedo * camera.sky_sun_color.rgb
                            * camera.sky_sun_color.w * ndotl;
                    }
                }
            }
            continue;
        }
        let light_i = lights[i];
        if (portal_visible(p, light_i.position.xyz) <= 0.5) {
            continue;
        }
        let offset = light_i.position.xyz - p;
        let d2 = max(dot(offset, offset), 0.25);
        let l = offset * inverseSqrt(d2);
        let ndotl = max(dot(n, l), 0.0);
        let spot = spot_factor(light_i, p);
        // Both the direct and the fill term carry the spot relation, so a zero
        // cone is exactly zero light: skip the shadow ray, the transmission
        // chord and the caustic lens for it.
        if (spot <= 0.0) {
            continue;
        }
        var light_color = light_i.color.rgb;
        if (i != shadow0) {
            light_color *= glass_transmission(p, light_i.position.xyz);
        }
        let direct = light_i.color.w * ndotl / (0.6 + d2) * DIRECT_GAIN * spot;
        let fill = light_i.color.w * 0.01 / (0.2 + d2) * spot;
        var occlusion = 1.0;
        // The field is computed for one section-table light, while shadow0 is
        // the strongest light at this surface. Apply the field to both so the
        // two choices cannot silently miss each other.
        let architectural_light = light_i.spot_inner.w >= 4095.0;
        let architectural_ceiling_spot = architectural_light
            && light_i.direction_outer.w > -0.999
            && light_i.direction_outer.y < -0.5;
        var shadowed = i == shadow0 || i == shadow1;
        for (var slot = 0u; slot < section_table.shadow_light_count; slot = slot + 1u) {
            shadowed = shadowed || i == section_table.shadow_lights[slot];
        }
        if (cast_shadows
            && camera.options.y > 0.5
            && light_i.spot_inner.y > 0.5
            && (shadowed || architectural_ceiling_spot))
        {
            // Exact architecture ceiling spots all traverse the arch BVH:
            // the capsule-only coarse field cannot see walls/arches/columns,
            // so leaving any spot on it leaks fill through every partition.
            if (architectural_ceiling_spot) {
                occlusion = architecture_occlusion(p, light_i.position.xyz, n, i);
            } else if (i == shadow0) {
                // V2.4 boundary refinement: the field carries the interior; the
                // exact ray is cast only where the field is in transition.
                // Refine off pays no field sample at all.
                var refined = false;
                if (camera.light_split.z > 0.5) {
                    let coarse = f32(field_visibility(p, i));
                    let band = clamp(camera.light_split.w, 0.0, 0.5);
                    // V2.4 silhouette mask: a screen-space footprint far larger
                    // than the surface differential marks a crease or a depth
                    // step, where the coarse field is least reliable. The exact
                    // ray is cast there even when the cell is confidently 0/1.
                    let footprint = length(dpdx(p)) + length(dpdy(p));
                    let normal_edge = length(dpdx(n)) + length(dpdy(n)) > 0.02;
                    let silhouette = footprint > 0.0005 || normal_edge;
                    if (!silhouette && (coarse < band || coarse > 1.0 - band)) {
                        occlusion = coarse;
                        refined = true;
                    }
                }
                if (!refined) {
                    occlusion = opaque_occlusion(p, light_i.position.xyz, n, i, true);
                }
            } else {
                occlusion = f32(field_visibility(p, i));
            }
            occlusion = min(
                occlusion,
                capsule_shadow(p, n, light_i.position.xyz, i),
            );
        }
        // Optical transport is evaluated for the strongest light only; other
        // lights use the geometric occlusion. One light importance relation,
        // not a fixed light index. Caustics are the receiver chart's radiance,
        // not a second per-light trace.
        var transport = vec3<f32>(occlusion);
        if (cast_shadows && i == shadow0) {
            transport = optical_transmittance(p, light_i.position.xyz, n) * occlusion;
        }
        base += light_color * (direct * occlusion + fill * occlusion);
        if (specular_weight > 0.0) {
            let radiance = light_i.color.w / (0.6 + d2) * DIRECT_GAIN * spot;
            let spec = specular_ggx(n, v, l, roughness, 0.04) * specular_weight;
            specular += light_i.color.rgb * spec * radiance * occlusion;
            specular_field += light_i.color.rgb * spec * radiance * (transport - occlusion);
        }
        // Strand sheen: one anisotropic lobe on the form's own tangent. It is
        // the weave's relation, not a cloth branch; a zero anisotropy is a
        // no-op on every other boundary.
        if (sheen_weight > 0.0) {
            let h = normalize(v + l);
            let tdh = dot(sheen_tangent, h);
            let strand = pow(max(1.0 - tdh * tdh, 0.0), 8.0) * sheen_weight;
            let sheen_color = mix(vec3<f32>(1.0), albedo, 0.5);
            let radiance = light_i.color.w / (0.6 + d2) * DIRECT_GAIN * spot;
            base += light_color * sheen_color * strand * 0.25 * radiance * occlusion;
        }
        transmitted += light_color * (
            direct * (transport - occlusion) + fill * (transport - occlusion)
        );
    }
    field += transmitted;
    field += sky_flux(p, n, observed_light);
    // A material-level self-ambient: undersides keep their colour without a
    // light-dependent fill that would flatten the GI bounce A/B.
    // A dielectric's specular lobe is the boundary's, not the albedo's.
    if (video_radiance && wit.control2.x > 0.5) {
        // Intervention composite: the observed radiance remains the base
        // (this surface has no separate reflectance to re-light), and the
        // introduced lights multiply it as the only reflectance proxy a
        // video surface has. `field` here holds only the lights: the ambient
        // was zeroed above, so nothing from the capture is applied twice.
        // `base` is the light loop's irradiance and starts at the scene's
        // self-ambient, which the radiance already contains: subtract it so
        // only introduced light remains.
        let introduced = max(base - camera.ambient.rgb, vec3<f32>(0.0));
        return Shade(albedo + albedo * introduced, specular_field);
    }
    return Shade(
        albedo * base + specular,
        albedo * field + specular_field + albedo * 0.02,
    );
}

fn observed_lightmap(hit: Hit) -> vec3<f32> {
    if (hit.page == 0xFFFFFFFFu || i32(hit.page) >= i32(camera.level_params.w)) {
        return vec3<f32>(0.30);
    }
    let uv = clamp(hit.lm_uv, vec2<f32>(0.0), vec2<f32>(1.0));
    return textureSampleLevel(observed_lightmaps, samp, uv, i32(hit.page), 0.0).rgb * 5.0;
}

// A pattern mixes into the base only when the record declares one. An absent
// pattern must not darken the surface: scale 0 is a plain material, not black.
fn pattern(
    base: vec3<f32>,
    uv: vec2<f32>,
    scale: f32,
    accent: vec3<f32>,
    amount: f32,
) -> vec3<f32> {
    return mix(base, bullseye(uv, scale, accent), select(0.0, amount, scale > 0.0));
}

/// Quarried ashlar: one block per cell, a beveled arris and a recessed joint.
/// The pitch is the authored form scale, so crypt blocks and keep blocks are
/// the same law at different sizes. Walls, floors and ceilings share the UV
/// choice; no surface type is named.
fn stone_block_uv(p: vec3<f32>, n: vec3<f32>, pitch: f32) -> vec2<f32> {
    let a = abs(n);
    var uv = vec2<f32>(p.x, p.y);
    if (a.y > 0.5) {
        uv = vec2<f32>(p.x, p.z);
    } else if (a.x > 0.5) {
        uv = vec2<f32>(p.z, p.y);
    }
    let row = floor(uv.y / pitch);
    let offset = fract(row * 0.5);
    return vec2<f32>(uv.x / (pitch * 2.0) + offset, uv.y / pitch);
}

fn stone_block_edge(c: vec2<f32>) -> f32 {
    return min(
        min(fract(c.x), 1.0 - fract(c.x)),
        min(fract(c.y), 1.0 - fract(c.y)),
    );
}

fn stone_block_color(material: SynthMaterial, p: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    let pitch = max(material.form.z, 0.05);
    let c = stone_block_uv(p, n, pitch);
    let id = vec2<f32>(floor(c.x), floor(c.y));
    let edge = stone_block_edge(c);
    let face = smoothstep(0.010, 0.060, edge);
    let shade = 0.66 + 0.34 * hash21(id);
    let warm = hash21(id + vec2<f32>(7.3, 3.1));
    let tint = mix(vec3<f32>(0.90, 0.95, 1.04), vec3<f32>(1.04, 0.99, 0.92), warm);
    let mottle = (value_noise2(p.xz * 9.0 + vec2<f32>(p.y * 3.0)) - 0.5) * 0.10;
    var color = material.base.rgb * shade * tint * (1.0 + mottle);
    // The joint holds dust and shadow; the face catches the light.
    color = color * mix(0.62, 1.0, face);
    // Sparse cells lose a corner, seeded by the same block identity.
    let chip = smoothstep(0.88, 1.0, hash21(id + vec2<f32>(19.7, 5.9)));
    color = color * (1.0 - 0.25 * chip * (1.0 - smoothstep(0.0, 0.2, edge)));
    return color;
}

fn stone_block_height(form: vec4<f32>, p: vec3<f32>, n: vec3<f32>) -> f32 {
    let pitch = max(form.z, 0.05);
    let c = stone_block_uv(p, n, pitch);
    return smoothstep(0.0, 0.06, stone_block_edge(c));
}

/// Techbase panel: flat wall modules with a vertical seam, an upper and a
/// lower accent band, a kick plate and one rivet per module. The scale is the
/// module width; base and accent come from the one material record. No game
/// is named, and a crypt can use the same law with different tones.
fn tech_horizontal(p: vec3<f32>, n: vec3<f32>) -> f32 {
    if (abs(n.x) > 0.5) {
        return p.z;
    }
    return p.x;
}

fn tech_band(y: f32) -> f32 {
    let lower = smoothstep(0.66, 0.72, y) * (1.0 - smoothstep(0.94, 1.00, y));
    let upper = smoothstep(2.00, 2.06, y) * (1.0 - smoothstep(2.26, 2.32, y));
    return clamp(lower + upper, 0.0, 1.0);
}

fn tech_seam(p: vec3<f32>, n: vec3<f32>, width: f32) -> f32 {
    let u = tech_horizontal(p, n) / width;
    return 1.0 - smoothstep(0.0, 0.020, min(fract(u), 1.0 - fract(u)));
}

fn tech_panel_color(material: SynthMaterial, p: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    let width = max(material.form.z, 0.20);
    let u = tech_horizontal(p, n) / width;
    let seam = tech_seam(p, n, width);
    let band = tech_band(p.y);
    let shade = 0.88 + 0.12 * hash21(vec2<f32>(floor(u), 7.0));
    var color = material.base.rgb * shade;
    color = mix(color, material.accent.rgb, band * 0.85);
    color = mix(color, color * 0.42, seam);
    // Kick plate and grime at the floor.
    let kick = 1.0 - smoothstep(0.14, 0.24, p.y);
    color = mix(color, color * 0.55, kick * 0.75);
    // One rivet per module, on the seam at 0.42 m.
    let seam_dist = min(fract(u), 1.0 - fract(u));
    let rivet = (1.0 - smoothstep(0.025, 0.055, seam_dist))
        * (1.0 - smoothstep(0.025, 0.055, abs(p.y - 0.42)));
    color = mix(color, vec3<f32>(0.56, 0.54, 0.47), rivet * 0.55);
    return color;
}

fn tech_panel_height(form: vec4<f32>, p: vec3<f32>, n: vec3<f32>) -> f32 {
    let width = max(form.z, 0.20);
    return 0.60 - 0.38 * tech_seam(p, n, width) + 0.10 * tech_band(p.y);
}

/// Painted sheet metal: rib crowns catch the light, grooves hold grime, seams
/// and the base rust. `accent` is the weathered secondary tone.
fn corrugated_surface(material: SynthMaterial, p: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    let pitch = max(material.form.z, 0.02);
    let axis = corrugation_axis(n);
    let u = dot(p.xz, axis);
    let q = u / pitch;
    // One footprint law for every corrugation octave. The broad ridge is the
    // measured form; the streak, fine-rib and paint grain (q·4, q·13, q·31) and
    // the 9-10 mm panel seams are sub-pixel at range and alias under motion —
    // each resolves to its mean (the region integral), the same law as concrete.
    let foot = fwidth(q);
    let ridge = smoothstep(-0.6, 0.6, sin(q * 6.2831853));
    let streak = (value_noise2(vec2<f32>(q * 4.0, p.y * 0.7)) - 0.5)
        * detail_fade(foot * 4.0);
    let grime = (1.0 - smoothstep(0.05, 0.75, p.y))
        * (0.35 + 0.65 * value_noise2(vec2<f32>(q * 1.7, p.y * 1.3)));
    // Vertical and horizontal panel joints: one bolted techbase sheet. A joint is
    // a line — widen by the footprint and fade its darkening when sub-pixel.
    let seam_foot = fwidth(u / 2.4);
    let seam_d = min(fract(u / 2.4), 1.0 - fract(u / 2.4));
    let seam = 1.0 - smoothstep(0.0, 0.009 + seam_foot, seam_d);
    let panel_foot = fwidth(p.y / 1.25);
    let panel_d = min(fract(p.y / 1.25), 1.0 - fract(p.y / 1.25));
    let hseam = 1.0 - smoothstep(0.0, 0.010 + panel_foot, panel_d);
    let joint = max(seam, hseam)
        * (1.0 - smoothstep(0.5, 1.2, max(seam_foot / 0.009, panel_foot / 0.010)));
    let bevel = (1.0 - smoothstep(0.0, 0.026, abs(panel_d - 0.022)))
        * detail_fade(panel_foot * 40.0);
    let wear = clamp(material.form.w, 0.0, 1.0);
    let scuff = smoothstep(0.74, 0.92, value_noise2(vec2<f32>(q * 2.2, p.y * 0.8)))
        * detail_fade(foot * 2.2);
    var color = material.base.rgb * (0.84 + 0.18 * ridge + 0.06 * streak);
    color = mix(
        color,
        material.accent.rgb,
        (0.06 + 0.28 * grime + 0.20 * joint) * wear,
    );
    color = color * (1.0 - 0.18 * joint);
    color = mix(color, color * 1.30 + vec3<f32>(0.02), bevel * 0.35);
    color = mix(color, color * 1.22 + vec3<f32>(0.02), scuff * wear * 0.20);
    // Paint/aggregate micro-texture rides on the measured broad pitch. The form's
    // scale sets the corrugation; these octaves set the surface grain, each faded
    // at its own rate so no sub-pixel octave survives to alias.
    let fine_rib = mix(0.5, smoothstep(-0.6, 0.6, sin(q * 4.0 * 6.2831853)),
                       detail_fade(foot * 4.0));
    let fine = (value_noise2(vec2<f32>(q * 13.0, p.y * 3.1)) - 0.5)
        * detail_fade(foot * 13.0);
    let micro = (value_noise2(vec2<f32>(q * 31.0, p.y * 9.0)) - 0.5)
        * detail_fade(foot * 31.0);
    color = color * (1.0 + 0.08 * fine_rib + 0.08 * fine + 0.04 * micro);
    return color;
}

/// Troweled concrete: broad mottle, aggregate speckle, stains, sparse pits,
/// and a wandering hairline crack. `accent` is the stain tone.
fn concrete_surface(material: SynthMaterial, p: vec3<f32>) -> vec3<f32> {
    // One footprint law for every concrete feature. The fine/micro grain (33 &
    // 80 per metre), the hard pit cells (42 per metre) and the 12 mm crack are
    // all sub-pixel at the wall distance and alias under motion; each resolves
    // to its mean (the region integral) instead of glimmering.
    let foot = max(fwidth(p.x), fwidth(p.z));
    let mottle = (value_noise2(p.xz * 2.6) - 0.5) * detail_fade(foot * 2.6);
    let fine = (value_noise2(p.xz * 33.0) - 0.5) * detail_fade(foot * 33.0);
    let micro = (value_noise2(p.xz * 80.0) - 0.5) * detail_fade(foot * 80.0);
    let stain = smoothstep(0.55, 0.82, value_noise2(p.xz * 0.85 + vec2<f32>(3.1, 7.7)));
    let pit = mix(0.06, step(0.94, hash21(floor(p.xz * 42.0))), detail_fade(foot * 42.0));
    let warp = 0.10 * (value_noise2(p.xz * 1.1) - 0.5);
    let line = abs(fract(p.z * 0.37 + warp) - 0.5);
    let crack = (1.0 - smoothstep(0.0, 0.012, line))
        * (1.0 - smoothstep(0.010, 0.030, foot));
    var color = material.base.rgb * (1.0 + 0.14 * mottle + 0.12 * fine + 0.06 * micro);
    color = mix(color, material.accent.rgb, stain * 0.32);
    color = color * (1.0 - 0.22 * pit);
    color = color * (1.0 - 0.28 * crack);
    return color;
}

fn synth_material_color(
    material: SynthMaterial,
    uv: vec2<f32>,
    p: vec3<f32>,
    n: vec3<f32>,
) -> vec3<f32> {
    let kind = u32(material.base.w);
    let form_kind = u32(material.form.x + 0.5);
    var base = material.base.rgb;
    if (form_kind == 5u) {
        base = corrugated_surface(material, p, n);
    }
    if (form_kind == 6u) {
        base = concrete_surface(material, p);
    }
    if (form_kind == 7u) {
        base = stone_block_color(material, p, n);
    }
    if (form_kind == 9u) {
        base = tech_panel_color(material, p, n);
    }
    let accent = material.accent.rgb;
    let scale = material.accent.w;
    if (kind == 5u) {
        // Flowing water: samples stream down the fall in world space while
        // uv stays rest-anchored, so appearance carries the flow — streaks
        // advect toward -v with frame time. Vertical boundaries flow; the
        // horizontal pool (|n.y| ~ 1) is standing water: same law, the
        // flow factor is the surface's own tilt, no per-object branch.
        let flow = clamp(1.0 - abs(n.y), 0.0, 1.0);
        // Standing water creeps almost imperceptibly; the fall streams.
        let advected = uv.y + camera.position_time.w * mix(0.02, 0.55, flow);
        let wander = 0.04 * sin(uv.x * 28.0 + advected * 6.0);
        let foot = max(fwidth(uv.x), fwidth(uv.y)) * 38.0;
        let gain = 1.0 - smoothstep(0.4, 1.0, foot);
        let streak = 0.5 + 0.5 * sin((advected + wander) * 38.0 + 2.0 * sin(uv.x * 20.0));
        let contrast = mix(0.15, 0.55, flow) * gain + (1.0 - gain) * 0.15 * (1.0 - flow);
        var color = mix(base, accent, streak * 0.30 * contrast);
        color *= 1.0 - 0.18 * contrast + 0.22 * streak * contrast;
        return color;
    }
    if (kind == 3u) {
        return brick_color(base, accent, p, n, brick_width(material.form));
    }
    if (kind == 4u) {
        return checker_color(p, n);
    }
    if (kind == 6u) {
        return base;
    }
    if (kind == 0u) {
        let plank = floor(uv.y * 8.0);
        let grain = hash21(vec2<f32>(plank, floor(uv.x * 40.0)));
        var color = mix(base, base * 0.55, grain * 0.45);
        if (fract(uv.y * 8.0) < 0.08) {
            color *= 0.45;
        }
        let edge = min(min(uv.x, 1.0 - uv.x), min(uv.y, 1.0 - uv.y));
        if (edge < 0.035) {
            return color * 0.35;
        }
        return pattern(color, uv, scale, accent, 0.82);
    }
    if (kind == 2u) {
        return pattern(base, uv, scale, accent, 0.82);
    }
    if (kind == 8u && u32(material.form.x + 0.5) == 1u) {
        // One board: the same wander as the relief, no plank divisions.
        let form_scale = max(material.form.z, 0.001);
        let across = uv.y * form_scale;
        let along = uv.x * form_scale * 0.18;
        let wander = 0.10 * sin(along * 2.7 + 1.3) + 0.04 * sin(along * 7.1);
        let grain = 0.5 + 0.5 * sin((across + wander) * 6.2831853);
        let color = mix(base, base * 0.72, grain * 0.28);
        return pattern(color, uv, scale, accent, 0.82);
    }
    let weave_footprint = max(fwidth(uv.x), fwidth(uv.y)) * 420.0;
    let weave_gain = 1.0 - smoothstep(0.35, 0.9, weave_footprint);
    let weave = 0.035 * weave_gain * sin(uv.x * 420.0) * sin(uv.y * 420.0);
    var color = base + weave;
    color *= 1.0 + 0.05 * sin(uv.x * 38.0);
    return pattern(color, uv, scale, accent, 0.68);
}

struct GlassResult {
    valid: bool,
    color: vec3<f32>,
};

fn sky_color(rd: vec3<f32>) -> vec3<f32> {
    let up = clamp(rd.y, -1.0, 1.0);
    let sky = mix(
        camera.sky_horizon.rgb,
        camera.sky_zenith.rgb,
        pow(clamp(up, 0.0, 1.0), 0.55),
    );
    let below = mix(
        camera.sky_horizon.rgb,
        camera.sky_ground.rgb,
        smoothstep(0.0, -0.35, up),
    );
    var color = select(sky, below, up < 0.0);
    let sun_dir = normalize(camera.sky_sun.xyz);
    let cosv = max(dot(rd, sun_dir), 0.0);
    let disk = smoothstep(0.9993, 0.9997, cosv);
    let halo = pow(cosv, 48.0) * 0.18;
    color += camera.sky_sun_color.rgb * camera.sky_sun_color.w * (disk + halo);
    // The observed radiance anchor (1.0 keeps the model): the sky's own mean,
    // measured against this model at build time. It corrects the regional
    // exposure split that no global exposure can (measured on film: sky 0.81-0.96
    // of source while panels are 1.09-1.14).
    let anchor = select(1.0, camera.sky_ground.w, camera.sky_ground.w > 0.0);
    if (holon_params.arch.x != 0u) {
        return color * anchor * holon_params.arch4.y;
    }
    return color * anchor;
}

/// The radiance behind a boundary that refracts or reflects: the sky is a
/// miss, not a black constant. One convention for every dielectric path.
fn background_radiance(rd: vec3<f32>) -> vec3<f32> {
    if (camera.sky_sun.w > 0.5 && camera.field_params.x > 0.0) {
        return sky_color(rd);
    }
    return vec3<f32>(0.02, 0.04, 0.05);
}

/// A dielectric boundary with roughness: perturb the normal in its tangent
/// plane. Roughness is the one material record's value (packed at
/// absorption.w); a smooth boundary (roughness 0) keeps the old path.
/// A smooth value noise: ripples are a surface relation, not per-pixel static.
fn smooth_noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = hash21(i);
    let b = hash21(i + vec2<f32>(1.0, 0.0));
    let c = hash21(i + vec2<f32>(0.0, 1.0));
    let d = hash21(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

fn rough_normal(p: vec3<f32>, roughness: f32, n: vec3<f32>, salt: f32) -> vec3<f32> {
    if (roughness <= 0.0) {
        return n;
    }
    let q = p * 2.5 + vec3<f32>(salt, salt * 1.7, salt * 2.3);
    let e = vec2<f32>(
        smooth_noise(q.xz + q.y) * 2.0 - 1.0,
        smooth_noise(q.zy + q.x) * 2.0 - 1.0,
    );
    let helper = select(
        vec3<f32>(1.0, 0.0, 0.0),
        vec3<f32>(0.0, 0.0, 1.0),
        abs(n.x) > 0.9,
    );
    let t = normalize(cross(n, helper));
    let b = cross(n, t);
    return normalize(n + (t * e.x + b * e.y) * roughness);
}

/// Normalized boundary form of the water chart, projected onto the water
/// normal. The weight is a curvature damp, not a gain; with form focus off the
/// mesh normal is returned unchanged.
fn water_form_normal(p: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    let count = min(u32(caustics[0].sun.w), 8u);
    for (var layer = 0u; layer < count; layer = layer + 1u) {
        let chart = caustics[layer];
        if (chart.form.x < 0.5 || chart.form.w < 0.5 || p.y > chart.plane.x + 0.05) {
            continue;
        }
        if (any(p.xz < chart.min.xz) || any(p.xz > chart.max.xz)) {
            continue;
        }
        let lx = p.x - chart.min.x;
        let lz = p.z - chart.min.z;
        let freq = chart.form.y;
        let phase = chart.form.z;
        let amplitude = chart.plane.w;
        let arg = freq * (lx + 0.7 * lz) + phase;
        let wave = sin(arg);
        let slope = amplitude * freq * cos(arg);
        let laplacian = -1.49 * amplitude * freq * freq * wave;
        let height = chart.plane.x + amplitude * wave;
        let curvature = -laplacian / max(abs(height), 1.0e-4);
        let form = 1.0 / (1.0 + abs(curvature));
        let form_normal = normalize(vec3<f32>(-slope, 1.0, -0.7 * slope));
        return normalize(mix(n, form_normal, form));
    }
    return n;
}

/// Observed dielectric propagation: entry refraction, thin-section exit,
/// absorption along the path, and an environment trace. The material fields are
/// the shared SyntheticMaterial/MaterialSection record.
/// The transmitted radiance past a thin section's exit point.
fn thin_transmitted(exit_p: vec3<f32>, exit_dir: vec3<f32>, cheap: bool) -> vec3<f32> {
    if (cheap) {
        // The green marble keeps one room-ambient sample at the exit instead
        // of a second BVH transmission trace. The body/rim tint carries the
        // glass; the room stays visible as ambient, not a second full shade.
        return gi_at(exit_p) * GI_DISPLAY_GAIN
            + background_radiance(exit_dir) * 0.15;
    }
    let out_hit = trace(exit_p + exit_dir * SURFACE_EPSILON, exit_dir);
    var value = background_radiance(exit_dir);
    if (out_hit.valid) {
        value = surface_linear(out_hit, exit_dir);
    }
    return value;
}

/// The reflected radiance at a dielectric boundary.
fn dielectric_reflected(
    origin: vec3<f32>,
    normal: vec3<f32>,
    dir: vec3<f32>,
    cheap: bool,
) -> vec3<f32> {
    let reflected_dir = clifford_reflect(dir, normal);
    if (cheap) {
        // The green marble keeps one transmission trace; the reflection lobe
        // is the background/rim, not a second BVH trace.
        return background_radiance(reflected_dir);
    }
    let reflected_hit = trace(origin + normal * SURFACE_EPSILON, reflected_dir);
    var value = background_radiance(reflected_dir);
    if (reflected_hit.valid) {
        value = surface_linear(reflected_hit, reflected_dir);
    }
    return value;
}

/// The visible green marble body for an observed glass sphere. Clear water
/// and window glass keep their own transmitted colour.
fn glass_body(color: vec3<f32>, material: SynthMaterial, dir: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    if (material.base.g < material.base.r * 1.5
        || material.base.g < material.base.b * 1.4) {
        return color;
    }
    let body = material.base.rgb * 0.50;
    // The body tint is a filter, not a plastic surface: keep most of the
    // transmitted image so the caustic and the room read through the glass.
    var c = mix(color, body, 0.28);
    let rim = pow(1.0 - clamp(dot(n, -dir), 0.0, 1.0), 2.5);
    // The rim is the body's own darker green, not a blue glass constant.
    c = mix(c, material.base.rgb * 0.30, rim * 0.40);
    return c;
}

fn observed_glass(hit: Hit, dir: vec3<f32>) -> GlassResult {
    var result = GlassResult(false, vec3<f32>(0.0));
    let slot = material_slot(hit.synth);
    if (slot >= 256u) {
        return result;
    }
    let material = synth_materials[slot];
    if (material.medium.x <= 0.0) {
        return result;
    }
    let ior = max(material.medium.y, 1.0);
    let dispersion = max(material.extra.x, 0.0);
    let density = max(material.medium.z, 0.0);
    let absorption = material.absorption.rgb;
    let roughness = material.absorption.w;
    let cheap_glass = material.base.g > material.base.r * 1.5
        && material.base.g > material.base.b * 1.4;
    var normal = rough_normal(hit.p, roughness, hit.n, 0.0);
    if (hit.water > 0.5) {
        normal = water_form_normal(hit.p, normal);
    }
    let inside = refract_dir(dir, normal, 1.0 / ior);
    if (dot(inside, inside) < 0.5) {
        let reflected_dir = clifford_reflect(dir, normal);
        let reflected_hit = trace(hit.p + normal * SURFACE_EPSILON, reflected_dir);
        var reflected = vec3<f32>(0.03, 0.04, 0.05);
        if (reflected_hit.valid) {
            reflected = surface_linear(reflected_hit, reflected_dir);
        }
        return GlassResult(true, reflected);
    }
    // Thin and volume paths share one secondary-ray queue. The exit geometry
    // differs, but both need the same transmitted/reflected pair; one trace
    // site with a data-dependent count keeps the queue from unrolling.
    let thick = hit.thin <= 1.0e-5;
    var exit_p = hit.p;
    var exit_dir = inside;
    var exit_normal_out = normal;
    var path = 0.0;
    var valid = false;
    var absorb = vec3<f32>(1.0);
    var fresnel = 0.0;
    if (!thick) {
        let cos_inside = clamp(dot(inside, -normal), 1.0e-4, 1.0);
        path = hit.thin / cos_inside;
        exit_p = hit.p + inside * path;
        let exit_normal = rough_normal(exit_p, roughness, normal, 3.7);
        exit_normal_out = exit_normal;
        exit_dir = refract_dir(inside, exit_normal, ior);
        valid = dot(exit_dir, exit_dir) > 0.5;
    } else {
        var inside_p = hit.p + inside * GLASS_EPSILON;
        var inside_dir = inside;
        for (var bounce = 0u; bounce < MAX_GLASS_BOUNCES; bounce = bounce + 1u) {
            let exit_hit = trace_observed(inside_p, inside_dir, 1.0e4);
            if (!exit_hit.valid) {
                break;
            }
            path += GLASS_EPSILON + exit_hit.t;
            let exit_normal = rough_normal(exit_hit.p, roughness, exit_hit.n, 3.7);
            let outside = refract_dir(inside_dir, exit_normal, ior);
            if (dot(outside, outside) > 0.5) {
                exit_p = exit_hit.p;
                exit_dir = outside;
                exit_normal_out = exit_normal;
                valid = true;
                break;
            }
            inside_dir = clifford_reflect(inside_dir, exit_normal);
            inside_p = exit_hit.p + inside_dir * GLASS_EPSILON;
        }
    }
    if (!valid) {
        return result;
    }
    absorb = exp(-absorption * density * path);
    let cosv = clamp(dot(-dir, normal), 0.0, 1.0);
    fresnel = fresnel_dielectric(cosv, 1.0, ior);
    let transmitted_lobe = 1.0 - fresnel;

    let reflected_dir = clifford_reflect(dir, normal);
    let out_origin = exit_p + exit_dir * SURFACE_EPSILON;
    let reflect_origin = hit.p + normal * SURFACE_EPSILON;
    // Thin cheap glass takes the ambient exit; volume cheap glass still
    // traces the exit. Everything else needs both rays.
    var ray_count = select(1u, 2u, !cheap_glass);
    if (!thick && cheap_glass) {
        ray_count = 0u;
    }
    var out_hit = empty_hit(1.0e4);
    var reflected_hit = empty_hit(1.0e4);
    for (var k = 0u; k < ray_count; k = k + 1u) {
        let ray_origin = select(reflect_origin, out_origin, k == 0u);
        let ray_dir = select(reflected_dir, exit_dir, k == 0u);
        let sampled = trace(ray_origin, ray_dir);
        if (k == 0u) {
            out_hit = sampled;
        } else {
            reflected_hit = sampled;
        }
    }

    var transmitted = background_radiance(exit_dir);
    if (!thick && cheap_glass) {
        transmitted = gi_at(exit_p) * GI_DISPLAY_GAIN
            + background_radiance(exit_dir) * 0.15;
    } else if (out_hit.valid) {
        if (thick && cheap_glass) {
            transmitted = surface_linear_cheap(out_hit, exit_dir);
        } else {
            transmitted = surface_linear(out_hit, exit_dir);
        }
    }
    transmitted = disperse_transmit(
        inside,
        exit_p,
        exit_normal_out,
        ior,
        dispersion,
        transmitted,
    );
    var reflected = background_radiance(reflected_dir);
    if (!cheap_glass && reflected_hit.valid) {
        reflected = surface_linear(reflected_hit, reflected_dir);
    }

    // The trace fills the one element: L0 is the transmitted radiance, the
    // flux is the Snell exit, the lobe is the reflection sandwich. The horizon
    // carries the sphere's curvature Jacobian at the traced receiver: a
    // parallel-illumination inference, labelled rather than observed.
    var transmitted_weight = 1.0 - fresnel;
    var reflected_weight = fresnel;
    if (!thick) {
        if (fresnel <= GLASS_LOBE_CUTOFF) {
            transmitted_weight = 1.0;
            reflected_weight = 0.0;
        } else if (transmitted_lobe <= GLASS_GRAZING_CUTOFF) {
            transmitted_weight = 0.0;
            reflected_weight = 1.0;
        } else {
            transmitted_weight = transmitted_lobe;
        }
    }
    var jacobian = 1.0;
    if (hit.sphere < 32u) {
        let geometry = spheres[hit.sphere].center_radius;
        let receiver = select(exit_p, out_hit.p, out_hit.valid);
        jacobian = curvature_jacobian(
            geometry.w,
            length(receiver - geometry.xyz),
            ior,
        );
    }
    let element = CliffordRadiance(
        vec4<f32>(transmitted * absorb, max(absorb.r, max(absorb.g, absorb.b))),
        vec4<f32>(exit_dir, transmitted_weight),
        vec4<f32>(reflected_dir, reflected_weight),
        vec4<f32>(path, jacobian, length(exit_p - hit.p), 0.0),
    );
    // L0 carries the transmitted fluence; the bivector carries the reflected
    // direction and its weight. The reflected radiance is the trace's local
    // sample, not a second L0: the schema has one fluence.
    let color = element.scalar_coherence.rgb * element.flux_dir_conc.w
        + reflected * element.bivector_lobe.w;
    return GlassResult(true, glass_body(color, material, dir, normal));
}

/// The room surface's own relief relation: stone grout, brick mortar, ceiling
/// beam. It is a height in [0, 1] derived from the same coordinates as the
/// albedo pattern, so there is no second texture and no tessellation pass.
/// A seeded edge chip on a brick: a shallow pit that eats into the mortar line
/// for a subset of the *lines* -- not of the cells on one side of them. A mortar
/// line is shared by the two bricks it separates, so a per-cell key makes them
/// disagree about the same border: the height steps by the pit depth there,
/// and the finite-difference normal turns that cliff into a one-pixel bright
/// line that has no appearance of its own. Key the boundary by the boundary.
fn brick_chip(p: vec3<f32>, n: vec3<f32>, bw: f32) -> f32 {
    let c = brick_local(p, n, bw);
    let bu = c.x;
    let bv = c.y;
    // One key per vertical mortar line, one per horizontal one; each is
    // shared by both sides, so the two faces meet exactly.
    let vertical = hash21(vec2<f32>(floor(bu), 7.7)) > 0.70;
    let horizontal = hash21(vec2<f32>(floor(bv), 3.1)) > 0.70;
    // A pit is half a pixel wide at minimum, or it is an area mean.
    let reach = 0.10 + 2.0 * pixel_footprint(p, n) / max(bw, 1.0e-3);
    let dv = min(fract(bu), 1.0 - fract(bu));
    let dh = min(fract(bv), 1.0 - fract(bv));
    let vpit = select(0.0, 1.0 - smoothstep(0.0, reach, dv), vertical);
    let hpit = select(0.0, 1.0 - smoothstep(0.0, reach, dh), horizontal);
    return max(vpit, hpit) * 0.45;
}

fn room_relief(p: vec3<f32>, n: vec3<f32>, bw: f32) -> f32 {
    if (n.y > 0.5) {
        let local = tile_local(p);
        let grout = min(min(local.x, 1.0 - local.x), min(local.y, 1.0 - local.y));
        return smoothstep(0.010, 0.032, grout);
    }
    if (n.y < -0.5) {
        let fine = 0.004 * (value_noise2(p.xz * 18.0) - 0.5);
        let bx = min(fract(p.x / 2.0 + fine), 1.0 - fract(p.x / 2.0 + fine));
        let bz = min(fract(p.z / 2.0 + fine), 1.0 - fract(p.z / 2.0 + fine));
        return smoothstep(0.0, 0.025, min(bx, bz));
    }
    let c = brick_local(p, n, bw);
    let bu = c.x;
    let bv = c.y;
    // The same aperture-widened joint as the albedo: colour and height are one
    // material seen two ways, so they must not disagree about the joint width.
    let fp = pixel_footprint(p, n) / max(bw, 1.0e-3);
    let mortar = clamp(
        smoothstep(0.90 - fp, 0.96 + fp, fract(bu))
            + smoothstep(0.84 - fp, 0.90 + fp, fract(bv)),
        0.0,
        1.0,
    );
    // A low-frequency bow across the face: the brick is not a plane. The
    // gradient of this height reaches the normal, no normal map.
    let cell = vec2<f32>(floor(bu), floor(bv));
    let phase = hash21(cell + vec2<f32>(9.1, 4.3)) * 6.2831853;
    let local = vec2<f32>(fract(bu), fract(bv));
    let bow = 0.015
        * sin(local.x * 6.2831853 + phase)
        * sin(local.y * 6.2831853 + phase * 1.7);
    let face = (1.0 - mortar) * (1.0 + bow);
    return clamp(face - brick_chip(p, n, bw), 0.0, 1.0);
}

/// Sheet-metal corrugation: ribs run with the surface's vertical tangent, and
/// repeat along the horizontal tangent. Horizontal surfaces repeat along the
/// corridor instead, which is also the ceiling-rib direction.
fn corrugation_axis(n: vec3<f32>) -> vec2<f32> {
    let planar = vec2<f32>(n.z, -n.x);
    let horizontal = planar / max(length(planar), 1.0e-4);
    return select(horizontal, vec2<f32>(0.0, 1.0), abs(n.y) > 0.5);
}

fn corrugation_height(form: vec4<f32>, p: vec3<f32>, n: vec3<f32>) -> f32 {
    let pitch = max(form.z, 0.02);
    let q = dot(p.xz, corrugation_axis(n)) / pitch;
    let ridge = smoothstep(-0.6, 0.6, sin(q * 6.2831853));
    // Container sheet carries a fine secondary corrugation inside each
    // measured broad rib; it is form, not a texture.
    let fine = smoothstep(-0.6, 0.6, sin(q * 4.0 * 6.2831853));
    return clamp(0.55 + 0.40 * ridge + 0.10 * fine, 0.0, 1.0);
}

/// Troweled concrete: broad mottle and fine aggregate, no tile identity.
fn concrete_height(p: vec3<f32>) -> f32 {
    let grain = value_noise2(p.xz * 28.0);
    let mottle = value_noise2(p.xz * 5.0);
    return clamp(
        0.48 + 0.24 * (grain - 0.5) + 0.16 * (mottle - 0.5),
        0.0,
        1.0,
    );
}

/// Analytic micro-form height. The material's form record selects the profile;
/// there is no material-identity branch here.
fn material_form_height(form: vec4<f32>, uv: vec2<f32>, p: vec3<f32>, n: vec3<f32>) -> f32 {
    let kind = u32(form.x + 0.5);
    let scale = max(form.z, 0.001);
    if (kind == 5u) {
        return corrugation_height(form, p, n);
    }
    if (kind == 6u) {
        return concrete_height(p);
    }
    if (kind == 7u) {
        return stone_block_height(form, p, n);
    }
    if (kind == 9u) {
        return tech_panel_height(form, p, n);
    }
    if (kind == 1u) {
        // Wood grain: a slow wander across the board, then fine lines.
        let across = uv.y * scale;
        let along = uv.x * scale * 0.18;
        let wander = 0.10 * sin(along * 2.7 + 1.3) + 0.04 * sin(along * 7.1);
        let grain = sin((across + wander) * 6.2831853);
        let rings = 0.5 + 0.5 * grain;
        return rings * rings;
    }
    if (kind == 2u) {
        // Cloth weave: two crossing thread trains. The pulse's signed strain
        // rides on the same thread trains, so the cloth answers the front as
        // relief, not as a per-material timer.
        let weave = sin(uv.x * scale * 6.2831853) * sin(uv.y * scale * 6.2831853);
        let pulse = pulse_response(p);
        return 0.5 + 0.5 * weave + 0.10 * pulse.y * pulse.w;
    }
    if (kind == 10u) {
        // Standing water: the front's phase is the ripple's source. The radial
        // term is the pool's own form; the envelope is the arrival.
        let pulse = pulse_response(p);
        let radial = sin(pulse.z * 6.2831853 + dot(p.xz, vec2<f32>(8.0, 5.0)));
        let envelope = exp(-pulse.z * pulse.z * 0.35);
        return 0.5 + 0.5 * radial * envelope;
    }
    if (kind == 3u || kind == 4u) {
        // Brick chamfer/mortar and tile grout are the same world-space form.
        return room_relief(p, n, brick_width(form));
    }
    return 0.0;
}

/// World gradient of a UV-mapped form. The screen derivatives give the
/// tangent basis, so the relief normal is correct on any oriented surface.
fn material_form_gradient(
    form: vec4<f32>,
    uv: vec2<f32>,
    p: vec3<f32>,
    n: vec3<f32>,
) -> vec3<f32> {
    let e = 0.002;
    let h0 = material_form_height(form, uv, p, n);
    let hu = material_form_height(form, uv + vec2<f32>(e, 0.0), p, n);
    let hv = material_form_height(form, uv + vec2<f32>(0.0, e), p, n);
    let du = (hu - h0) / e;
    let dv = (hv - h0) / e;
    let dpx = dpdx(p);
    let dpy = dpdy(p);
    let duvx = dpdx(uv);
    let duvy = dpdy(uv);
    let det = duvx.x * duvy.y - duvx.y * duvy.x;
    var gradient = vec3<f32>(0.0);
    if (abs(det) > 1.0e-8) {
        let tangent = (dpx * duvy.y - dpy * duvx.y) / det;
        let bitangent = (dpy * duvx.x - dpx * duvy.x) / det;
        gradient = du * tangent + dv * bitangent;
    }
    return gradient - n * dot(gradient, n);
}

/// World-space gradient for forms whose frequency is measured in metres. The
/// UV gradient is wrong for these: their scale is not the panel's texture span.
fn material_world_gradient(form: vec4<f32>, p: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    let e = 0.012;
    let hx = material_form_height(form, vec2<f32>(0.0), p + vec3<f32>(e, 0.0, 0.0), n)
        - material_form_height(form, vec2<f32>(0.0), p - vec3<f32>(e, 0.0, 0.0), n);
    let hy = material_form_height(form, vec2<f32>(0.0), p + vec3<f32>(0.0, e, 0.0), n)
        - material_form_height(form, vec2<f32>(0.0), p - vec3<f32>(0.0, e, 0.0), n);
    let hz = material_form_height(form, vec2<f32>(0.0), p + vec3<f32>(0.0, 0.0, e), n)
        - material_form_height(form, vec2<f32>(0.0), p - vec3<f32>(0.0, 0.0, e), n);
    let gradient = vec3<f32>(hx, hy, hz) / (2.0 * e);
    return gradient - n * dot(gradient, n);
}

fn boundary_roughness(hit: Hit) -> f32 {
    if (hit.kind == 7u) {
        return clamp(spheres[hit.sphere].absorption.w, 0.02, 1.0);
    }
    if (hit.kind == 9u && hit.arch_role > 0u) {
        // Exact architecture carries the seed Holon material's roughness in
        // tex_uv.x (its UVs are otherwise unused). Clamp to a physical lobe.
        return clamp(hit.tex_uv.x, 0.06, 1.0);
    }
    let slot = material_slot(hit.synth);
    if (hit.kind == 9u && hit.synth < 4096u && slot < 256u) {
        let material = synth_materials[slot];
        var rough = material.absorption.w;
        if (u32(material.base.w) == 3u) {
            // The same brick key seeds the lobe: one brick is a little
            // glossier or duller, so the wall's specular breaks up.
            rough *= 0.65 + 0.55 * hash21(brick_cell(hit.p, hit.n, brick_width(material.form)) + vec2<f32>(31.0, 17.0));
            // The joint and the chipped border are abraded and dusty: a matte
            // edge kills the ceramic sheen where the normal turns.
            let c = brick_local(hit.p, hit.n, brick_width(material.form));
            let d = min(
                min(fract(c.x), 1.0 - fract(c.x)),
                min(fract(c.y), 1.0 - fract(c.y)),
            );
            rough = mix(rough, 1.0, (1.0 - smoothstep(0.0, 0.10, d)) * 0.60);
        }
        if (u32(material.base.w) == 4u) {
            rough *= 0.70 + 0.40 * hash21(floor(hit.p.xz) + vec2<f32>(41.0, 23.0));
            let c = tile_local(hit.p);
            let d = min(
                min(fract(c.x), 1.0 - fract(c.x)),
                min(fract(c.y), 1.0 - fract(c.y)),
            );
            rough = mix(rough, 1.0, (1.0 - smoothstep(0.0, 0.10, d)) * 0.55);
        }
        return clamp(rough, 0.02, 1.0);
    }
    if (hit.kind == 0u) {
        // The room's horizontal checker section is a satin tile floor; the
        // vertical brick is a rough wall. The boundary normal is the relation,
        // not a second material record. A floor is not a mirror.
        return select(0.8, 0.6, abs(hit.n.y) > 0.5);
    }
    if (hit.kind == 8u) {
        return 0.9;
    }
    if (hit.kind == 6u && hit.sphere < u32(camera.misc.w)) {
        return clamp(spheres[hit.sphere].absorption.w, 0.02, 1.0);
    }
    if (hit.kind == 6u && hit.roughness >= 0.0) {
        return clamp(hit.roughness, 0.05, 1.0);
    }
    return 0.55;
}

fn boundary_specular_weight(hit: Hit) -> f32 {
    if (hit.kind == 7u) {
        return 1.0 - clamp(spheres[hit.sphere].medium.w, 0.0, 1.0);
    }
    if (hit.kind == 9u && hit.arch_role > 0u) {
        // tex_uv.y is the seed material's metallic weight; metals keep a
        // stronger specular lobe, matte stone stays mostly diffuse.
        return clamp(1.0 - 0.65 * hit.tex_uv.y, 0.15, 1.0);
    }
    let slot = material_slot(hit.synth);
    if (hit.kind == 9u && hit.synth < 4096u && slot < 256u) {
        return 1.0 - clamp(synth_materials[slot].medium.w, 0.0, 1.0);
    }
    return 1.0;
}

/// The green marble's transmitted/reflected base: direct light only, no
/// secondary shadow, GI, or caustic. The glass body/rim tint carries the look;
/// the room behind stays visible without a second full shade.
fn surface_split_mode(hit: Hit, rd: vec3<f32>, cheap: bool) -> Shade {
    var albedo = vec3<f32>(0.2);
    var light = vec3<f32>(1.0);
    // The face of the appearance: a page or lightmap already carries the light
    // it saw, a fitted form is a reflectance that the one flux must light.
    var observed_light = false;
    var normal = hit.n;
    if (hit.water > 0.5) {
        normal = water_form_normal(hit.p, normal);
    } else if (dot(hit.crease, hit.crease) > 1.0e-12) {
        normal = normalize(normal - hit.crease * CREASE_GAIN);
    }
    if (hit.kind == 0u) {
        if (abs(normal.y) > 0.5) {
            albedo = checker_color(hit.p, normal);
        } else {
            albedo = brick_color(hit.color, hit.color * 0.5, hit.p, normal, BRICK_PITCH);
        }
    } else if (hit.kind == 8u) {
        var albedo = terrain_color(hit.p, normal);
        if (camera.terrain_albedo.w > 0.5) {
            let dust = terrain_concavity(hit.p.xz);
            albedo = mix(albedo, DUST_TINT, DUST_GAIN * dust);
        }
        let sun_dir = normalize(camera.sky_sun.xyz);
        let ndotl = max(dot(normal, sun_dir), 0.0);
        let sun = camera.sky_sun_color.rgb * camera.sky_sun_color.w * ndotl;
        let sky = camera.sky_horizon.rgb * 0.35 + camera.sky_zenith.rgb * 0.20;
        // The terrain is the outdoor receiver section: the same caustic chart
        // that lands on a pool floor lands here, not a sun-only exception.
        let caustic = albedo * receiver_caustic(hit.p);
        return Shade(albedo * (sun + sky) + caustic, vec3<f32>(0.0));
    } else if (hit.kind == 7u) {
        // The diffuse body of a translucent marble; the glass path blends
        // this with the refracted lobe by transmission.
        let vein = 0.80
            + 0.20
                * sin(dot(hit.p, vec3<f32>(8.3, 2.1, 6.7)) + 1.7)
                * sin(dot(hit.p, vec3<f32>(3.1, 9.4, 4.9)) + 0.4);
        albedo = hit.color * vein;
    } else if (hit.kind == 6u) {
        // The visible green marble: deep body, brighter green swirls, and the
        // reference's blue-violet grazing rim. Other kind-6 sections keep their
        // own colour.
        let marble = hit.color.g > 0.25
            && hit.color.g > hit.color.r * 1.5
            && hit.color.g > hit.color.b * 1.5;
        if (marble) {
            let swirl = 0.5
                + 0.5
                    * sin(dot(hit.p, vec3<f32>(9.1, 3.7, 6.3)) + 1.3)
                    * sin(dot(hit.p, vec3<f32>(2.7, 10.4, 4.9)) + 0.7);
            let deep = hit.color;
            let bright = vec3<f32>(0.18, 0.82, 0.28);
            albedo = mix(deep, bright, smoothstep(0.35, 0.72, swirl));
            let rim = pow(1.0 - clamp(dot(normal, -rd), 0.0, 1.0), 2.5);
            albedo = mix(albedo, vec3<f32>(0.18, 0.20, 0.55), rim * 0.65);
        } else {
            // Apply self-field cavity AO and Fresnel metallic edge highlight
            // for holographic field bodies; rigid capsules have ao == 1.0.
            let fresnel = pow(1.0 - clamp(dot(normal, -rd), 0.0, 1.0), 3.0);
            let metal_rim = hit.metallic * (0.25 + 0.75 * fresnel) * 0.45;
            albedo = (hit.color * soften_ao(hit.ao)) + hit.color * metal_rim;
            // A material is its response, not its colour. The optics already on
            // the field record select the micro-form: low metal and high
            // roughness is cloth and gets a weave; mid metal is leather and gets
            // grain; high metal gets a brushed streak. One rule on the material,
            // no branch on what the object is.
            let cloth = hit.metallic < 0.12 && hit.roughness > 0.55;
            let steel = hit.metallic > 0.60;
            if (cloth) {
                // Warp and weft at two scales, plus a slub: the pattern has to be
                // coarser than a pixel at two metres or the surface reads as clay.
                let warp = sin(hit.p.y * 165.0 + hit.p.z * 40.0);
                let weft = sin(hit.p.x * 165.0 + hit.p.z * 40.0);
                let slub = value_noise2(vec2<f32>(hit.p.x * 60.0, hit.p.y * 90.0));
                albedo *= 1.0 + 0.10 * warp * weft + 0.08 * (slub - 0.5);
            } else if (steel) {
                let brush = value_noise2(vec2<f32>(hit.p.x * 30.0, hit.p.z * 900.0));
                albedo *= 1.0 + 0.07 * (brush - 0.5);
            } else {
                let grain = value_noise2(hit.p.xz * 190.0 + hit.p.y * 60.0);
                albedo *= 1.0 + 0.10 * (grain - 0.5);
            }


        }
    } else if (hit.kind == 9u) {
        // A fused-surface hit's colour is already radiance: its light is
        // 1.0, not a lightmap lookup (the sentinel page has no lightmap).
        light = select(observed_lightmap(hit), vec3<f32>(1.0), hit.page == 0xFFFFFFFEu);
        let synth_slot = material_slot(hit.synth);
        // Appearance is a field sample or a fitted form, never both: a
        // resident observed sample outranks the form, because the footage
        // gave those pixels and a form may not replace them.
        // One appearance function: the three records (observed page, synthetic
        // form, bare colour) are selected in one place, under the rule that
        // albedo is reflectance and light applies once, later.
        let appearance = appearance_albedo(
            hit.tex,
            hit.synth,
            hit.tex_uv,
            hit.p,
            normal,
            hit.color,
            light,
            camera.sky_zenith.w >= 0.5,
        );
        albedo = appearance.rgb;
        // A horizontal face is a class, and each class carries its own level: the
        // source's floor sits at 2.6x its walls and its ceiling at 1.3x. The
        // appearance carries the page; the class scales it. (Probe factors.)
        let up = normal.y;
        let is_arch = hit.arch_role > 0u;
        if (is_arch) {
            let arch_role = hit.arch_role;
            let ao = q2_contact_ao(hit.p, normal, arch_role);
            let arch = q2_role_reflectance(arch_role, hit.color, hit.p, normal, ao, hit.lm_uv.x, hit.lm_uv.y);
            albedo = arch.radiance;
            normal = arch.normal;
        }
        // Video-derived radiance already carries its own floor/ceiling
        // exposure; the class factor is for unlit synthetic room albedo.
        if (hit.page != 0xFFFFFFFEu && hit.synth != 4098u) {
            if (up > 0.5) {
                albedo = clamp(albedo * 3.25, vec3<f32>(0.0), vec3<f32>(1.0));
            } else if (up < -0.5) {
                albedo = clamp(albedo * 1.60, vec3<f32>(0.0), vec3<f32>(1.0));
            }
        }
        // Inferred leaf copies carry source-material swatch pages at pixel
        // resolution, so the copied Q2 geometry keeps sharp stone/tile grain.
        if (hit.synth == 4098u && camera.field_tex.x > 0.5) {
            let mat_lum = dot(hit.color, vec3<f32>(0.2126, 0.7152, 0.0722));
            var tile_idx = 1.0;
            if (up > 0.5) {
                tile_idx = 0.0;
            } else if (up < -0.5) {
                tile_idx = 2.0;
            } else if (mat_lum > camera.field_tex.w) {
                tile_idx = 4.0;
            } else if (mat_lum > camera.field_tex.z) {
                tile_idx = 3.0;
            }
            let wc = select(hit.p.x, hit.p.z, abs(normal.x) > abs(normal.z));
            let uv = select(vec2<f32>(wc, hit.p.y), hit.p.xz, abs(normal.y) > 0.5);
            let tiled = fract(uv * 1.8);
            let atlas_uv = (vec2<f32>(tile_idx, 0.0)
                + (tiled * 126.0 + 1.0) / 128.0) / 16.0;
            let dist = length(hit.p - camera.position_time.xyz);
            let focal = camera.resolution.y * 0.5 / max(camera.forward_tan.w, 1.0e-4);
            let lod = clamp(log2(max(dist / max(focal, 1.0) * 128.0 * 1.8, 1.0)), 0.0, 6.0);
            let page = textureSampleLevel(observed_textures, samp, atlas_uv, lod).rgb;
            albedo = page;
        }
        // The room obeys the same material rule as the bodies and the weapon,
        // with the class its own material record selects: a metal fitting is
        // brushed, stone is grained, and the page keeps its bands.
        if (!is_arch) {
            let level_slot = material_slot(hit.synth);
            let level_mat = synth_materials[level_slot];
            let level_metal = clamp(level_mat.medium.w, 0.0, 1.0);
            albedo = material_micro(hit.p, select(0u, 2u, level_metal > 0.6), albedo);
        }
        // Exact architecture is pure reflectance: the emission record and
        // lamp/sun/sky/GI transport apply the light once, later.
        observed_light = select(
            appearance.a > 0.5 || hit.page == 0xFFFFFFFEu,
            false,
            is_arch,
        );
        if (hit.water > 0.5) {
            albedo = mix(albedo, vec3<f32>(0.03, 0.10, 0.14), 0.55);
        }
    } else {
        albedo = vec3<f32>(0.08, 0.07, 0.06);
    }

    // A material may publish its reverse side. The back albedo is the same
    // record seen from behind, so a tumbling shard reads as itself and the
    // renderer never infers a back face from a shading kind.
    if (hit.kind == 9u && dot(normal, rd) > 0.0) {
        let slot = material_slot(hit.synth);
        if (slot < 256u && synth_materials[slot].back.w > 0.5) {
            normal = -normal;
            albedo = synth_materials[slot].back.rgb * light;
            observed_light = true;
        }
    }
    var relief_surface = hit.kind == 0u;
    var relief_form = vec4<f32>(0.0);
    if (hit.kind == 9u) {
        let relief_slot = material_slot(hit.synth);
        if (hit.synth < 4096u && relief_slot < 256u) {
            let relief_kind = u32(synth_materials[relief_slot].base.w);
            relief_form = synth_materials[relief_slot].form;
            relief_surface = relief_form.x > 0.5
                || relief_kind == 3u
                || relief_kind == 4u;
        }
    }
    let relief_gain = camera.terrain_near_albedo.w;
    let relief_fade = 1.0 - smoothstep(2.5, 10.0, hit.t);
    if (relief_gain * relief_fade > 0.0 && relief_surface) {
        let base_n = normal;
        let form_kind = u32(relief_form.x + 0.5);
        let uv_form = form_kind == 1u || form_kind == 2u;
        // Capsules and field bodies carry no texture UV. Their form still
        // needs a coordinate: one turn around the axis by height is the same
        // grain the flat panels get from their page, not a second material.
        let relief_uv = select(
            vec2<f32>(atan2(hit.p.z, hit.p.x) * 0.15915494, hit.p.y * 0.55),
            hit.tex_uv,
            dot(hit.tex_uv, hit.tex_uv) > 1.0e-10,
        );
        let world_form = form_kind == 5u || form_kind == 6u || form_kind == 7u || form_kind == 9u;
        var h0 = 0.0;
        var gradient = vec3<f32>(0.0);
        var cavity_detail = 1.0;
        if (uv_form) {
            h0 = material_form_height(relief_form, relief_uv, hit.p, base_n);
            gradient = material_form_gradient(relief_form, relief_uv, hit.p, base_n);
            let foot_m = max(fwidth(hit.p.x), max(fwidth(hit.p.y), fwidth(hit.p.z)));
            let detail = detail_fade(foot_m * 20.0);
            gradient = gradient * detail;
            cavity_detail = detail;
        } else if (world_form) {
            h0 = material_form_height(relief_form, hit.tex_uv, hit.p, base_n);
            gradient = material_world_gradient(relief_form, hit.p, base_n);
            // The form's fine mottle is sub-pixel at distance; fade the tilt
            // (and cavity) so a moving camera does not shimmer the normal.
            let foot_m = max(fwidth(hit.p.x), max(fwidth(hit.p.y), fwidth(hit.p.z)));
            let detail = detail_fade(foot_m * 20.0);
            gradient = gradient * detail;
            cavity_detail = detail;
        } else {
            let e = 0.01;
            let bw = brick_width(relief_form);
            h0 = room_relief(hit.p, base_n, bw);
            let hx = room_relief(hit.p + vec3<f32>(e, 0.0, 0.0), base_n, bw)
                - room_relief(hit.p - vec3<f32>(e, 0.0, 0.0), base_n, bw);
            let hy = room_relief(hit.p + vec3<f32>(0.0, e, 0.0), base_n, bw)
                - room_relief(hit.p - vec3<f32>(0.0, e, 0.0), base_n, bw);
            let hz = room_relief(hit.p + vec3<f32>(0.0, 0.0, e), base_n, bw)
                - room_relief(hit.p - vec3<f32>(0.0, 0.0, e), base_n, bw);
            gradient = vec3<f32>(hx, hy, hz) / (2.0 * e);
            gradient = gradient - base_n * dot(gradient, base_n);
            // Mortar and chip are half a brick wide at most; when that falls
            // below the pixel, the relief is an area mean, not a ledge.
            let foot_m = max(fwidth(hit.p.x), max(fwidth(hit.p.y), fwidth(hit.p.z)));
            let detail = detail_fade(foot_m / max(bw * 0.5, 1.0e-3));
            gradient = gradient * detail;
            cavity_detail = detail;
        }
        let depth = select(1.0, relief_form.y, uv_form || world_form) * relief_fade;
        let tilt = gradient * inverseSqrt(dot(gradient, gradient) + 1.0);
        normal = normalize(base_n - tilt * RELIEF_GAIN * relief_gain * depth);
        let cavity = (1.0 - smoothstep(0.0, 0.55, h0)) * cavity_detail;
        albedo = albedo * soften_ao(1.0 - CAVITY_GAIN * relief_gain * cavity * depth);
        albedo *= 1.0 + RELIEF_TINT_GAIN * (h0 - 0.5) * depth * cavity_detail;
    }
    // The form's anisotropy is the strand tangent's weight. The tangent is
    // the UV-u direction projected on the boundary, shared with the relief.
    var sheen_weight = 0.0;
    var sheen_tangent = vec3<f32>(1.0, 0.0, 0.0);
    if (relief_surface && relief_form.w > 0.0) {
        sheen_weight = clamp(relief_form.w, 0.0, 1.0);
        let dpx = dpdx(hit.p);
        let dpy = dpdy(hit.p);
        let duvx = dpdx(hit.tex_uv);
        let duvy = dpdy(hit.tex_uv);
        let det = duvx.x * duvy.y - duvx.y * duvy.x;
        if (abs(det) > 1.0e-8) {
            let tangent = (dpx * duvy.y - dpy * duvx.y) / det;
            sheen_tangent = normalize(tangent - normal * dot(tangent, normal));
        }
    }
    // Baseboard: the wall/floor support boundary is a section trim, a relation
    // of the room plane, not a prop registry. The band height is architectural;
    // the tint is the wall's own albedo darkened, so no authored colour table.
    if (camera.optics_dims.w > 0.5 && hit.valid) {
        let base = hit.p.y - camera.room_min.y;
        let vertical = 1.0 - smoothstep(0.35, 0.65, abs(normal.y));
        let band = 1.0 - smoothstep(0.115, 0.125, base);
        let edge = smoothstep(0.095, 0.11, base) * band;
        albedo = mix(albedo, albedo * 0.42, vertical * band);
        albedo = albedo + vec3<f32>(0.045) * edge * vertical;
    }
    var split = Shade(vec3<f32>(0.0), vec3<f32>(0.0));
    if (camera.sky_params.y > 0.5) {
        // Diagnostic lens: the operator itself, as radiance. Monotone under the
        // display transform, so the panel ordering is the measurement.
        split = Shade(vec3<f32>(sky_occlusion(hit.p, normal)), vec3<f32>(0.0));
    } else {
        let field_material_lum = select(
            dot(albedo, vec3<f32>(0.2126, 0.7152, 0.0722)),
            dot(hit.color, vec3<f32>(0.2126, 0.7152, 0.0722)),
            hit.arch_role > 0u,
        );
        // Architecture triangles carry constant (roughness, metallic) in
        // tex_uv; derive a real world-space surface UV for field-texture
        // sampling instead of repeatedly sampling one texel.
        let wall_raw = vec2<f32>(normal.z, -normal.x);
        let wall_t = wall_raw / max(length(wall_raw), 1.0e-4);
        let world_uv = select(
            vec2<f32>(dot(hit.p.xz, wall_t), hit.p.y),
            hit.p.xz,
            abs(normal.y) > 0.5,
        );
        let field_uv = select(hit.tex_uv, world_uv * 0.70, hit.arch_role > 0u);
        if (hit.arch_role == 8u) {
            // Luminaire face is an emitter, not a lit reflector: adding the
            // room's direct light on top of its core clipped it solid white.
            split = Shade(albedo * 0.78, vec3<f32>(0.0));
        } else {
            split = shade(
                albedo,
                hit.p,
                normal,
                rd,
                boundary_roughness(hit),
                boundary_specular_weight(hit),
                sheen_weight,
                sheen_tangent,
                observed_light,
                (hit.arch_role == 0u)
                    && (hit.page == 0xFFFFFFFEu || hit.synth == 4098u),
                !cheap,
                field_uv,
                field_material_lum,
                hit.arch_role == 10u,
            );
        }
    }
    if (hit.kind == 9u && hit.arch_role > 0u) {
        // Aerial in-scatter is radiance along the view path, not reflectance:
        // the seed sky emitter supplies the veil colour.
        let haze_t = clamp(
            1.0 - exp(-max(hit.t - holon_params.arch5.x, 0.0) * holon_params.arch5.y),
            0.0,
            holon_params.arch5.z,
        );
        let haze_radiance = 0.55 * camera.sky_horizon.rgb + 0.45 * camera.sky_zenith.rgb;
        // Enclosed rooms have no open sky path: keep only a small local
        // in-scatter rather than washing dark corridors cyan.
        let interior_veil = select(1.0, 0.12, holon_params.arch2.w > 0.5);
        split.base += haze_radiance * (haze_t * holon_params.arch5.w * interior_veil);
    }
    // Emission is a property of the boundary record, not of one shading kind:
    // an observed triangle and an implicit sphere section both carry it.
    if (hit.emission > 0.0) {
        // Architecture fixtures already shade a lit reflector core; keep
        // their surface emission restrained so the visible fixture stays a
        // warm-white lamp instead of clipping to pure white.
        let surface_emission = select(
            hit.emission,
            hit.emission * 0.10,
            hit.arch_role == 8u,
        );
        split = Shade(split.base + hit.color * surface_emission, split.field);
    }
    return split;
}

/// One band-limit and one material rule for every surface in the frame.
///
/// `class` comes from the material record the surface carries -- 0 stone/brick,
/// 1 cloth, 2 metal -- so the room, the enemy and the weapon are shaded by the
/// same law. The pattern appears only where a pixel can resolve it: at distance
/// it fades to its mean, which is a mip chain obtained without one and without
/// derivatives, so the shadow and GI stages evaluate the same field.
fn material_micro(p: vec3<f32>, family: u32, base: vec3<f32>) -> vec3<f32> {
    let fp = length(p - camera.position_time.xyz)
        * 2.0 * camera.forward_tan.w / max(camera.resolution.y, 1.0);
    let resolved = 1.0 - smoothstep(0.0035, 0.011, fp);
    var shade = 1.0;
    if (family == 1u) {
        let warp = sin(p.y * 720.0) * sin(p.x * 720.0);
        let weft = sin((p.x + p.z) * 520.0);
        let drape = sin(p.y * 27.0 + p.z * 8.0) * sin(p.x * 23.0 + p.z * 6.0);
        shade = 1.0 + 0.15 * resolved * (warp + weft) + 0.18 * drape;
    } else if (family == 2u) {
        // Rough dielectrics: bark, leaves, weathered timber. Vertical ridges
        // carry wood grain; a second octave carries the clump of foliage. Both
        // are 3-D, so a cylinder and a sphere read the same law.
        let ridge = value_noise3(p * vec3<f32>(65.0, 18.0, 65.0));
        let clump = value_noise3(p * 95.0);
        shade = 1.0 + 0.12 * (ridge - 0.5) + 0.10 * (clump - 0.5);
    } else {
        let grain = value_noise2(p.xz * 320.0 + p.y * 120.0);
        shade = 1.0 + 0.10 * resolved * (grain - 0.5);
    }
    return clamp(base * shade, vec3<f32>(0.0), vec3<f32>(1.0));
}
fn surface_split(hit: Hit, rd: vec3<f32>) -> Shade {
    return surface_split_mode(hit, rd, false);
}

fn surface_linear(hit: Hit, rd: vec3<f32>) -> vec3<f32> {
    let split = surface_split(hit, rd);
    return split.base + split.field;
}

fn surface_linear_cheap(hit: Hit, rd: vec3<f32>) -> vec3<f32> {
    let split = surface_split_mode(hit, rd, true);
    return split.base + split.field;
}

struct Atmosphere {
    color: vec3<f32>,
    transmittance: f32,
};

fn scatter_at(p: vec3<f32>) -> vec3<f32> {
    // One medium field: a chart or the local section is a medium on its own.
    // The global scatter texture is the base section, used when it exists.
    if (camera.scatter_params.w < 0.5) {
        return vec3<f32>(0.0);
    }
    var field = vec3<f32>(0.0);
    if (camera.scatter_params.z > 0.5) {
        let global_uv = (p - camera.scatter_min.xyz)
            / (camera.scatter_max.xyz - camera.scatter_min.xyz);
        let inside_global = all(global_uv >= vec3<f32>(0.0))
            && all(global_uv <= vec3<f32>(1.0));
        field = select(
            vec3<f32>(0.0),
            textureSampleLevel(scatter_tex, samp, global_uv, 0.0).rgb
                * camera.scatter_params.y,
            inside_global,
        );
    }
    if (camera.scatter_params.z > 0.5 && camera.local_dims.w > 0.5) {
        let local_uv = (p - camera.local_min.xyz) / (camera.local_max.xyz - camera.local_min.xyz);
        if (all(local_uv >= vec3<f32>(0.0)) && all(local_uv <= vec3<f32>(1.0))) {
            let local = textureSampleLevel(local_scatter_tex, samp, local_uv, 0.0).rgb
                * camera.scatter_params.y;
            field = mix(field, local, smoothstep(0.0, FIELD_EDGE, chart_edge(local_uv)));
        }
    }
    if (camera.gi_dims.w > 1.0) {
        let local = field_scatter(p);
        if (local.w >= 0.0) {
            field = mix(field, local.rgb, local.w);
        }
    }
    return field;
}

/// View-path extinction from the one medium section: the global base plus the
/// local chart's extinction channel. Source density and extinction are
/// separate fields on the same chart.
fn medium_extinction_at(p: vec3<f32>) -> f32 {
    var extinction = camera.scatter_params.x;
    if (camera.resolution.w <= 0.0 || camera.gi_dims.w < 0.5) {
        return extinction;
    }
    // A single active chart is the whole local section: no lookup needed.
    if (camera.gi_dims.w == 1.0) {
        return extinction + field_charts[0].medium_extinction;
    }
    let index = field_index_at(p).x;
    if (index == 0u) {
        return extinction;
    }
    let count = u32(camera.gi_dims.w);
    if (index <= 16u) {
        return extinction + field_charts[index - 1u].medium_extinction;
    }
    var local = 0.0;
    for (var i = 0u; i < count; i = i + 1u) {
        local = max(local, field_charts[i].medium_extinction);
    }
    return extinction + local;
}

fn atmosphere(ro: vec3<f32>, rd: vec3<f32>, tmax: f32, steps: u32) -> Atmosphere {
    if (camera.options.w < 0.5 || camera.scatter_params.w < 0.5 || tmax <= 0.0 || steps == 0u) {
        return Atmosphere(vec3<f32>(0.0), 1.0);
    }
    // The march is the medium's support, not the whole ray. A chart-only page
    // pays for its chart volume; the room pays for the base section.
    let inv = 1.0 / (rd + vec3<f32>(1.0e-9));
    let a = (camera.medium_min.xyz - ro) * inv;
    let b = (camera.medium_max.xyz - ro) * inv;
    let lo = min(a, b);
    let hi = max(a, b);
    let near = max(max(lo.x, max(lo.y, lo.z)), 0.0);
    let far = min(min(hi.x, min(hi.y, hi.z)), tmax);
    if (far <= near) {
        return Atmosphere(vec3<f32>(0.0), 1.0);
    }
    let distance = far - near;
    let cell = max(camera.medium_min.w, 1.0e-3);
    let count = clamp(u32(ceil(distance / cell)), 1u, steps);
    let ds = distance / f32(count);
    // One extinction section per ray: the medium varies slowly compared with
    // the march step; the source still samples every step. This keeps the
    // separate extinction channel off the per-step chart lookup.
    let extinction = medium_extinction_at(ro + rd * ((near + far) * 0.5));
    // A single active medium chart is one local section: its source and
    // extinction are constant enough over the section to integrate analytically.
    // Multi-section scenes keep the per-step march.
    if (camera.gi_dims.w == 1.0 && camera.resolution.w > 0.0) {
        let mid = ro + rd * ((near + far) * 0.5);
        var source = scatter_at(mid);
        let chart = field_charts[0];
        if (chart.form.x > 0.5) {
            let center = (chart.min.xyz + chart.max.xyz) * 0.5;
            let cell = (chart.max.xyz - chart.min.xyz) / f32(FIELD_CHART);
            source = source * source_form_focus(mid, cell);
        }
        let integral = select(
            distance,
            (1.0 - exp(-extinction * distance)) / max(extinction, 1.0e-6),
            extinction > 1.0e-6,
        );
        return Atmosphere(source * integral, exp(-extinction * distance));
    }
    var color = vec3<f32>(0.0);
    for (var i = 0u; i < count; i = i + 1u) {
        let t = (f32(i) + 0.5) * ds;
        let p = ro + rd * (near + t);
        color += scatter_at(p) * exp(-extinction * t) * ds;
    }
    return Atmosphere(color, exp(-extinction * distance));
}

/// The relief-perturbed normal for a boundary. The traced reflection must use
/// the same normal as the shading, otherwise the fine sheet folds never enter
/// the sheen.
fn boundary_relief_normal(hit: Hit) -> vec3<f32> {
    let base = hit.n;
    let gain = camera.terrain_near_albedo.w;
    if (gain <= 0.0
        || camera.moment_params.z < 0.5
        || hit.kind != 9u
        || hit.synth >= 4096u)
    {
        return base;
    }
    let slot = material_slot(hit.synth);
    if (slot >= 256u) {
        return base;
    }
    let material = synth_materials[slot];
    let kind = u32(material.base.w);
    let form = material.form;
    let relief = form.x > 0.5 || kind == 3u || kind == 4u;
    if (!relief) {
        return base;
    }
    let form_kind = u32(form.x + 0.5);
    let world_form = form_kind == 5u || form_kind == 6u || form_kind == 7u || form_kind == 9u;
    if (!world_form) {
        return base;
    }
    let gradient = material_world_gradient(form, hit.p, base);
    let tilt = gradient * inverseSqrt(dot(gradient, gradient) + 1.0);
    return normalize(base - tilt * RELIEF_GAIN * gain * form.y);
}

/// One metal boundary law for every representation: a sphere section and an
/// observed synthetic triangle read the same material record and the same
/// reflection/fresnel relation.
fn metal_response(
    hit: Hit,
    rd: vec3<f32>,
    f0_rgb: vec3<f32>,
    metallic: f32,
    roughness: f32,
) -> vec3<f32> {
    let normal = boundary_relief_normal(hit);
    let reflected_dir = clifford_reflect(rd, normal);
    let reflect_origin = hit.p + normal * SURFACE_EPSILON;
    let reflected_hit = trace(reflect_origin, reflected_dir);
    var reflection = vec3<f32>(0.015);
    if (reflected_hit.valid) {
        let fog = atmosphere(
            reflect_origin,
            reflected_dir,
            reflected_hit.t,
            SCATTER_SECONDARY_STEPS,
        );
        reflection = surface_linear(reflected_hit, reflected_dir) * fog.transmittance + fog.color;
    }
    let cosv = clamp(dot(-rd, normal), 0.0, 1.0);
    let f0 = mix(vec3<f32>(DIELECTRIC_F0), f0_rgb, metallic);
    let fresnel = f0 + (1.0 - f0) * pow(1.0 - cosv, 5.0);
    let sharp = reflection * fresnel;
    let dull = f0_rgb * (gi_at(hit.p) * GI_DISPLAY_GAIN + vec3<f32>(0.01));
    return mix(sharp, dull, roughness);
}

fn metal_surface(hit: Hit, rd: vec3<f32>) -> vec3<f32> {
    let sphere = spheres[hit.sphere];
    return metal_response(
        hit,
        rd,
        sphere.albedo_emission.rgb,
        clamp(sphere.medium.w, 0.0, 1.0),
        clamp(sphere.absorption.w, 0.0, 1.0),
    );
}

/// Sphere metal is the same reflection law with the sphere's radial normal.
/// `metal_response` reads the synthetic-material slot for relief; a sphere has
/// no such slot, and using it flattened the mirror to the room's ambient.
fn sphere_metal_surface(hit: Hit, rd: vec3<f32>) -> vec3<f32> {
    let sphere = spheres[hit.sphere];
    let normal = select(-hit.n, hit.n, dot(hit.n, rd) < 0.0);
    let reflected_dir = clifford_reflect(rd, normal);
    let reflect_origin = hit.p + normal * SURFACE_EPSILON;
    let reflected_hit = trace(reflect_origin, reflected_dir);
    var reflection = vec3<f32>(0.015);
    if (reflected_hit.valid) {
        let fog = atmosphere(
            reflect_origin,
            reflected_dir,
            reflected_hit.t,
            SCATTER_SECONDARY_STEPS,
        );
        reflection = surface_linear(reflected_hit, reflected_dir) * fog.transmittance + fog.color;
    }
    let cosv = clamp(dot(-rd, normal), 0.0, 1.0);
    let f0 = sphere.albedo_emission.rgb;
    let fresnel = f0 + (vec3<f32>(1.0) - f0) * pow(1.0 - cosv, 5.0);
    let sharp = reflection * fresnel;
    let dull = f0 * (gi_at(hit.p) * GI_DISPLAY_GAIN + vec3<f32>(0.01));
    return mix(sharp, dull, clamp(sphere.absorption.w, 0.0, 1.0));
}

@vertex
fn vs(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let uv = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    return vec4<f32>(uv * 2.0 - 1.0, 0.75, 1.0);
}

/// The field bit is the field's presence in linear light: if the full value
/// differs from the observed/base value at all, the pixel is Inferred. The CPU
/// visible-change check (more than one 8-bit step) is a subset; a zero field
/// leaves the bit clear. This removes the sRGB quantizer from the join, so GPU
/// packing and shader rounding cannot disagree about a visible change.
fn provenance_bits(
    full: vec3<f32>,
    base: vec3<f32>,
    stale: u32,
    coverage: u32,
    correction: u32,
    page_state: u32,
    lens: bool,
) -> vec4<u32> {
    // The diagnostic lens owns blue/alpha; the product channel carries the
    // page label there instead. One provenance target, no second channel.
    let page = select(page_state, coverage, lens);
    let correction_value = select(0u, correction, lens);
    return vec4<u32>(
        select(0u, 1u, any(full != base)),
        stale,
        page,
        correction_value,
    );
}

struct FsOut {
    @location(0) color: vec4<f32>,
    @location(1) provenance: vec4<u32>,
}

/// Spectral glass: the same exit law sampled at three IORs. The mean path
/// supplies the exit point and normal; only the transmitted lobe and the exit
/// direction disperse. One trace site for both resolve copies.
fn disperse_transmit(
    inside: vec3<f32>,
    exit_p: vec3<f32>,
    exit_normal: vec3<f32>,
    ior: f32,
    dispersion: f32,
    mean: vec3<f32>,
) -> vec3<f32> {
    if (dispersion <= 0.0) {
        return mean;
    }
    let ior_rgb = vec3<f32>(max(ior - dispersion, 1.0), ior, ior + dispersion);
    var rgb = mean;
    for (var channel = 0u; channel < 3u; channel = channel + 1u) {
        let channel_dir = refract_dir(inside, exit_normal, ior_rgb[channel]);
        if (dot(channel_dir, channel_dir) < 0.5) {
            continue;
        }
        let channel_origin = exit_p + exit_normal * SURFACE_EPSILON;
        let channel_hit = trace(channel_origin, channel_dir);
        var channel_value = background_radiance(channel_dir);
        if (channel_hit.valid) {
            let fog = atmosphere(
                channel_origin,
                channel_dir,
                channel_hit.t,
                SCATTER_SECONDARY_STEPS,
            );
            channel_value = surface_linear(channel_hit, channel_dir)
                * fog.transmittance + fog.color;
        }
        rgb[channel] = channel_value[channel];
    }
    return rgb;
}

struct GlassShade {
    valid: bool,
    color: vec3<f32>,
}

/// The transmissive-sphere refraction both shade paths share: refract in,
/// march the body, refract out, absorb by chord. The merged path blends it
/// in shade_hit; the deferred secondary pass blends it the same way — one
/// glass law, two compositions.
fn glass_shade_for_hit(hit: Hit, dir: vec3<f32>) -> GlassShade {
    var glass_valid = false;
    var glass_color = vec3<f32>(0.0);
    if (hit.valid && hit.kind == 7u && camera.coarse_params.w > 0.5) {
        let sphere = spheres[hit.sphere];
        // A sphere with metallic > 0.5 is a mirror, not glass. Without this
        // gate the glass path owns every transmissive sphere and the kind-7
        // metal branch in shade_hit is unreachable.
        if (sphere.medium.x > 0.0 && clamp(sphere.medium.w, 0.0, 1.0) < 0.5) {
            let p_entry = hit.p;
            var normal = hit.n;
            if (dot(dir, normal) > 0.0) {
                normal = -normal;
            }
            // The pulse's strain bends the water boundary as it passes. This
            // is the same sample every material reads, not a water timer.
            let pulse = pulse_response(p_entry);
            normal = normalize(normal + vec3<f32>(pulse.y, 0.0, pulse.y * 0.65)
                * (0.07 * pulse.w * camera.pulse_params.y));
            normal = rough_normal(p_entry, sphere.absorption.w, normal, 1.0);
            let ior = max(sphere.medium.y, 1.0);
            let dispersion = max(sphere.surface_axis.w, 0.0);
            let inside = refract_dir(dir, normal, 1.0 / ior);
            if (dot(inside, inside) > 0.5) {
                var inside_p = p_entry + inside * GLASS_EPSILON;
                var inside_dir = inside;
                var path = 0.0;
                var reached_air = false;
                var exit_p = inside_p;
                var exit_dir = inside_dir;
                var exit_normal_out = normal;
                for (var bounce = 0u; bounce < MAX_GLASS_BOUNCES; bounce = bounce + 1u) {
                    let t_exit = sphere_exit(inside_p, inside_dir, sphere);
                    if (t_exit <= 0.0) {
                        break;
                    }
                    let p_exit = inside_p + inside_dir * t_exit;
                    path += GLASS_EPSILON + t_exit;
                    var exit_normal = sphere_normal(p_exit, sphere);
                    if (dot(inside_dir, exit_normal) > 0.0) {
                        exit_normal = -exit_normal;
                    }
                    let outside = refract_dir(inside_dir, exit_normal, ior);
                    if (dot(outside, outside) > 0.5) {
                        exit_p = p_exit;
                        exit_dir = outside;
                        exit_normal_out = exit_normal;
                        reached_air = true;
                        break;
                    }
                    inside_dir = clifford_reflect(inside_dir, exit_normal);
                    inside_p = p_exit + inside_dir * GLASS_EPSILON;
                }
                if (reached_air) {
                    // Hand-blown density: two low-frequency bands through the
                    // body modulate the same absorption, so the green is not
                    // a flat tint. Kept subtle (0.92 ± 0.08): at 0.82 ± 0.18
                    // the band read as a plastic seam across the equator.
                    let body = 0.92
                        + 0.08
                            * sin(dot(p_entry, vec3<f32>(7.3, 3.1, 5.7)) + 1.1)
                            * sin(dot(p_entry, vec3<f32>(2.4, 9.2, 4.5)) + 2.3);
                    let absorb = exp(
                        -sphere.absorption.rgb * sphere.medium.z * path * body
                    );
                    let out_origin = exit_p + exit_dir * SURFACE_EPSILON;
                    let out_hit = trace(out_origin, exit_dir);
                    var transmitted = background_radiance(exit_dir);
                    if (out_hit.valid) {
                        let fog = atmosphere(out_origin, exit_dir, out_hit.t, SCATTER_SECONDARY_STEPS);
                        transmitted = surface_linear(out_hit, exit_dir) * fog.transmittance + fog.color;
                    }
                    transmitted = disperse_transmit(
                        inside,
                        exit_p,
                        exit_normal_out,
                        ior,
                        dispersion,
                        transmitted,
                    );
                    let reflected_dir = clifford_reflect(dir, normal);
                    let reflect_origin = p_entry + normal * SURFACE_EPSILON;
                    let reflected_hit = trace(reflect_origin, reflected_dir);
                    var reflected = background_radiance(reflected_dir);
                    if (reflected_hit.valid) {
                        let fog = atmosphere(reflect_origin, reflected_dir, reflected_hit.t, SCATTER_SECONDARY_STEPS);
                        reflected = surface_linear(reflected_hit, reflected_dir) * fog.transmittance + fog.color;
                    }
                    let cosv = clamp(dot(-dir, normal), 0.0, 1.0);
                    let fresnel = fresnel_dielectric(cosv, 1.0, ior);
                    glass_color = transmitted * absorb * (1.0 - fresnel) + reflected * fresnel;
                    // The glass body colour: a neutral glass has a white
                    // albedo; green glass normalizes its albedo as the tint.
                    let tint = sphere.albedo_emission.rgb
                        / max(
                            max(sphere.albedo_emission.r, sphere.albedo_emission.g),
                            max(sphere.albedo_emission.b, 1.0e-3),
                        );
                    glass_color *= tint;
                    let glass_rim = pow(1.0 - clamp(dot(hit.n, -dir), 0.0, 1.0), 2.5);
                    glass_color = mix(
                        glass_color,
                        vec3<f32>(0.12, 0.14, 0.40),
                        glass_rim * 0.35,
                    );
                    glass_valid = true;
                }
            }
        }
    }

    return GlassShade(glass_valid, glass_color);
}

fn shade_hit(ro: vec3<f32>, dir: vec3<f32>, hit_in: Hit) -> FsOut {
    var hit = hit_in;
    // Exact architecture carries true flat normals: beveling them across
    // the coarse Holon lattice would warp the wall tangent and curl its
    // brick courses.
    if (CONTACT_BEVEL == 1u && hit.valid && hit.kind != 7u && hit.kind != 3u
        && hit.arch_role == 0u) {
        hit.n = holon_bevel_normal(hit.p, hit.n);
    }

    let glass = glass_shade_for_hit(hit, dir);
    var glass_valid = glass.valid;
    var glass_color = glass.color;

    var observed_glass_valid = false;
    var observed_glass_color = vec3<f32>(0.0);
    if (hit.valid && camera.coarse_params.w > 0.5) {
        let glass = observed_glass(hit, dir);
        if (glass.valid) {
            observed_glass_valid = true;
            observed_glass_color = glass.color;
        }
    }

    if (!hit.valid && !glass_valid && holon_params.dims_counts.x > 0u) {
        let holon_hit = trace_holon_complex(ro, dir, 64.0);
        if (holon_hit.valid) {
            hit = holon_hit;
        }
    }

    if (!hit.valid && !glass_valid) {
        return sky_miss_out(ro, dir);
    }

    var base_color = vec3<f32>(0.0);
    var field_color = vec3<f32>(0.0);
    if (observed_glass_valid) {
        base_color = observed_glass_color;
    } else if (hit.valid) {
        let split = surface_split(hit, dir);
        if (glass_valid) {
            let sphere = spheres[hit.sphere];
            let surface = split.base + split.field;
            base_color = split.base;
            field_color = split.field + (glass_color - surface) * sphere.medium.x;
        } else if (hit.kind == 7u) {
            let sphere = spheres[hit.sphere];
            let metallic = clamp(sphere.medium.w, 0.0, 1.0);
            if (metallic > 0.0 && camera.options.z > 0.5) {
                base_color = split.base * (1.0 - metallic);
                field_color = split.field * (1.0 - metallic)
                    + sphere_metal_surface(hit, dir) * metallic;
            } else {
                base_color = split.base;
                field_color = split.field;
            }
        } else if (hit.kind == 9u
            && hit.synth < 4096u
            && material_slot(hit.synth) < 256u) {
            let material = synth_materials[material_slot(hit.synth)];
            let metallic = clamp(material.medium.w, 0.0, 1.0);
            if (metallic > 0.0 && camera.options.z > 0.5) {
                base_color = split.base * (1.0 - metallic);
                field_color = split.field * (1.0 - metallic)
                    + metal_response(
                        hit,
                        dir,
                        material.base.rgb,
                        metallic,
                        clamp(material.absorption.w, 0.0, 1.0),
                    ) * metallic;
            } else {
                base_color = split.base;
                field_color = split.field;
            }
        } else {
            base_color = split.base;
            field_color = split.field;
        }
    }
    return resolve_shade_out(ro, dir, hit, base_color, field_color);
}
fn resolve_shade_out(
    ro: vec3<f32>,
    dir: vec3<f32>,
    hit: Hit,
    base_color_in: vec3<f32>,
    field_color_in: vec3<f32>,
) -> FsOut {
    // Diagnostic evidence view: exact-architecture shadow mask from the
    // strongest active ceiling key through the arch BVH. Blue background,
    // black occluded surface, warm white lit surface.
    if (camera.arch_bvh.z != 0u) {
        if (!hit.valid) {
            return FsOut(vec4<f32>(0.0, 0.0, 0.12, 1.0), vec4<u32>(0u));
        }
        if (hit.arch_role == 0u) {
            return FsOut(vec4<f32>(0.0, 0.12, 0.35, 1.0), vec4<u32>(0u));
        }
        let count = u32(camera.light_split.x);
        var best = 0xFFFFFFFFu;
        var best_weight = 0.0;
        for (var i = 0u; i < count; i = i + 1u) {
            let li = lights[i];
            if (li.spot_inner.w < 4095.0 || li.direction_outer.y > -0.5) {
                continue;
            }
            let off = li.position.xyz - hit.p;
            let d2 = max(dot(off, off), 0.25);
            let ndotl = max(dot(hit.n, normalize(off)), 0.0);
            let spot = spot_factor(li, hit.p);
            let weight = li.color.w * ndotl / (0.6 + d2) * spot;
            if (weight > best_weight) {
                best_weight = weight;
                best = i;
            }
        }
        if (best == 0xFFFFFFFFu) {
            return FsOut(vec4<f32>(0.5, 0.5, 0.5, 1.0), vec4<u32>(0u));
        }
        let occ = architecture_occlusion(hit.p, lights[best].position.xyz, hit.n, best);
        let lit = select(0.03, 1.0, occ > 0.5);
        return FsOut(vec4<f32>(lit, lit * 0.86, lit * 0.62, 1.0), vec4<u32>(0u));
    }
    var base_color = base_color_in;
    var field_color = field_color_in;

    // The channel field at this hit point, not a per-triangle bake.
    if (hit.valid) {
        let terms = residual_appearance(hit.p);
        base_color = base_color * terms.tint + terms.emission;
    }
    // Contact AO is a field term on field surfaces. Exact architecture uses
    // the continuous arch-BVH contact visibility in q2_contact_ao instead;
    // the coarse support-cell wedge must not project onto exact surfaces.
    if (CONTACT_AO == 1u && hit.valid && hit.arch_role == 0u) {
        field_color *= 1.0 - CONTACT_AO_STRENGTH * holon_wedge_ao(hit.p);
    }
    // V2.2 directional GI visibility from the same complex.
    if (hit.valid) {
        field_color *= holon_gi_visibility(hit.p, hit.n);
    }
    let max_t = select(0.0, hit.t, hit.valid);
    // The field term's gain is the atmospheric gain: no fog, no field light.
    // An intervention's introduced lights are the field term on an observed
    // base and must not be scaled by a fog that happens to be off.
    let intervene = hit.valid && hit.page == 0xFFFFFFFEu && wit.control2.x > 0.5;
    let gain = select(clamp(camera.field_params.x, 0.0, 1.0), 1.0, intervene);
    var fog = Atmosphere(vec3<f32>(0.0), 1.0);
    // An intervened video surface carries its own haze inside the observed
    // radiance; adding the scene's atmosphere veils it (measured: a uniform
    // white wash at every intensity, which was fog, not the introduced light).
    if (gain > 0.0 && !intervene) {
        fog = atmosphere(ro, dir, max_t, SCATTER_STEPS);
    }
    // (base + field)*T + fog = base + [field*T + base*(T-1) + fog].
    // The bracket is the field term; the gain scales it as one quantity.
    let field_total = field_color * fog.transmittance
        + base_color * (fog.transmittance - 1.0)
        + fog.color;
    var full = base_color + field_total * gain;
    if (hit.valid && hit.kind == 8u && camera.sky_sun.w > 0.5 && gain > 0.0) {
        let haze = clamp(1.0 - exp(-hit.t * camera.sky_horizon.w), 0.0, 0.85);
        full = mix(full, camera.sky_horizon.rgb, haze);
    }
    // The pulse is a field term: it changes the inferred radiance, never the
    // observed base. The same band reads on wood, cloth, glass, water and dust
    // because it is one relation, not a per-material timer.
    if (hit.valid) {
        let pulse = pulse_response(hit.p);
        full += camera.pulse_color.rgb * (pulse.x * camera.pulse_params.y);
        full *= 1.0 + 0.16 * pulse.y * pulse.w;
        full += pulse_air(ro, dir, hit.t);
        full += pulse_caustic(hit.p, hit.n);
    }
    let color = full * camera.up_pad.w;
    var page_state = select(3u, page_state_at(hit.p), hit.valid);
    if (hit.valid && hit.base > 0u) {
        page_state = 4u;
    }
    var stale = 0u;
    if (hit.valid && gain > 0.0) {
        stale = field_stale(hit.p);
        if (page_state == 1u || page_state == 2u) {
            stale = 1u;
        }
    }
    var gi_coverage = 0u;
    var gi_correction = 0u;
    if (camera.field_params.z > 0.5 && hit.valid && camera.gi_dims.w > 0.5) {
        let global_gi = gi_global_at(hit.p);
        let local_gi = field_gi_scatter(hit.p);
        if (local_gi.w > 0.0) {
            gi_coverage = u32(clamp(local_gi.w, 0.0, 1.0) * 255.0 + 0.5);
            let correction = length(local_gi.rgb - global_gi) * local_gi.w;
            // A normalized lens: monotonic, zero at zero, and never saturated.
            gi_correction = u32(
                clamp(correction / (1.0 + correction), 0.0, 1.0) * 255.0 + 0.5,
            );
        }
    }
    let prov = provenance_bits(
        full,
        base_color,
        stale,
        gi_coverage,
        gi_correction,
        page_state,
        camera.field_params.z > 0.5,
    );
    // Carrier id in provenance.w when no density grid is active:
    // 0 background, 1 observed mesh/page, 2 scene/field, 4 inferred mesh.
    // The player masks observed appearance on carrier != 1; page state alone
    // cannot tell a scene panel from an observed page (2026-12-12).
    var carrier = 2u;
    if (hit.page == 0xFFFFFFFDu) {
        carrier = 4u;
    } else if (hit.page != 0xFFFFFFFFu) {
        carrier = 1u;
    }
    if (!hit.valid) {
        carrier = 0u;
    }
    // Density composite depth channel: when a density grid is active
    // (motor_params.y), provenance.w carries hit.t*1000 (clamped) so
    // the composite pass can depth-order density vs traced hits.
    // Provenance for density bundles is thereby approximate (w only).
    let prov2 = select(
        vec4<u32>(prov.x, prov.y, prov.z, carrier),
        vec4<u32>(
            prov.x, prov.y, prov.z,
            u32(clamp(max_t * 1000.0, 0.0, 4294967295.0)),
        ),
        camera.motor_params.y > 0.5,
    );
    return FsOut(vec4<f32>(color, 1.0), prov2);
}

fn sky_miss_out(ro: vec3<f32>, dir: vec3<f32>) -> FsOut {
    // Density depth channel: sky = infinite hit distance (see shade_hit).
    let dw = select(0u, 4294967295u, camera.motor_params.y > 0.5);
    let air = pulse_air(ro, dir, 14.0);
    if (camera.sky_sun.w > 0.5 && camera.field_params.x > 0.0) {
        let sky = sky_color(dir);
        return FsOut(
            vec4<f32>((sky * camera.up_pad.w) + air, 1.0),
            vec4<u32>(
                1u,
                0u,
                select(3u, 0u, camera.field_params.z > 0.5),
                dw,
            ),
        );
    }
    return FsOut(
        vec4<f32>(0.01, 0.01, 0.015, 1.0) + vec4<f32>(air, 0.0),
        vec4<u32>(
            0u,
            0u,
            select(3u, 0u, camera.field_params.z > 0.5),
            dw,
        ),
    );
}

/// The secondary pass, one level down the same law. It carries the reflection
/// term the primary path omits -- metal_response traces the reflected ray, and
/// the caustic follows that ray -- and leaves out the glass body, which the
/// NVIDIA compiler cannot finish at this module size. The two paths differ in
/// exactly those two things, not in their shading.
@fragment
fn fs_deferred_secondary(@builtin(position) frag: vec4<f32>) -> FsOut {
    let ray = primary_ray(frag);
    if (!ray.hit.valid) {
        return sky_miss_out(ray.origin, ray.direction);
    }
    let hit = ray.hit;
    let split = surface_split(hit, ray.direction);
    var base_color = split.base;
    var field_color = split.field;

    if (hit.kind == 9u && hit.synth < 4096u && material_slot(hit.synth) < 256u) {
        let material = synth_materials[material_slot(hit.synth)];
        let metallic = clamp(material.medium.w, 0.0, 1.0);
        if (metallic > 0.0 && camera.options.z > 0.5) {
            base_color = split.base * (1.0 - metallic);
            field_color = split.field * (1.0 - metallic)
                + metal_response(
                    hit,
                    ray.direction,
                    material.base.rgb,
                    metallic,
                    clamp(material.absorption.w, 0.0, 1.0),
                ) * metallic;
        }
    }
    if (hit.kind == 7u) {
        // Same glass law as the merged path: the secondary pass exists so
        // transmissive boundaries pay the refraction cost only where the
        // mask asked for it.
        let glass = glass_shade_for_hit(hit, ray.direction);
        if (glass.valid) {
            let sphere = spheres[hit.sphere];
            let surface = split.base + split.field;
            field_color = split.field + (glass.color - surface) * sphere.medium.x;
        }
    }
    // Observed glass (tessellated transmissive sections, pattern 5): the
    // same replacement the merged path makes — the glass colour is the
    // base, the field term stays dark. Without this the deferred secondary
    // shades glass triangles as opaque vein.
    if (hit.valid && camera.coarse_params.w > 0.5) {
        let observed = observed_glass(hit, ray.direction);
        if (observed.valid) {
            base_color = observed.color;
            field_color = vec3<f32>(0.0);
        }
    }
    return resolve_shade_out(ray.origin, ray.direction, hit, base_color, field_color);
}

fn shade_primary_hit(ro: vec3<f32>, dir: vec3<f32>, hit_in: Hit) -> FsOut {
    var hit = hit_in;
    if (!hit.valid && holon_params.dims_counts.x > 0u) {
        let holon_hit = trace_holon_complex(ro, dir, 64.0);
        if (holon_hit.valid) {
            hit = holon_hit;
        }
    }
    // Exact architecture carries true flat normals: beveling them across
    // the coarse Holon lattice would warp the wall tangent and curl its
    // brick courses.
    if (CONTACT_BEVEL == 1u && hit.valid && hit.kind != 7u && hit.kind != 3u
        && hit.arch_role == 0u) {
        hit.n = holon_bevel_normal(hit.p, hit.n);
    }
    if (!hit.valid) {
        return sky_miss_out(ro, dir);
    }
    let split = surface_split(hit, dir);
    return resolve_shade_out(ro, dir, hit, split.base, split.field);
}


/// The scatter source's strongest light: one exact observed ray per sample,
/// the rest use the field's coarse visibility. The same one-ray/field relation
/// the direct pass uses, not a second shadow classifier.
fn scatter_shadow0(p: vec3<f32>) -> u32 {
    var shadow0 = 0xFFFFFFFFu;
    var best = 0.0;
    let light_count = min(u32(camera.resolution.z), u32(camera.light_split.x));
    for (var i = 0u; i < light_count; i = i + 1u) {
        if (portal_visible(p, lights[i].position.xyz) <= 0.5) {
            continue;
        }
        let offset = lights[i].position.xyz - p;
        let d2 = max(dot(offset, offset), 0.25);
        let importance = lights[i].color.w * spot_factor(lights[i], p) / (0.6 + d2);
        if (importance > best) {
            best = importance;
            shadow0 = i;
        }
    }
    return shadow0;
}

fn field_shadow0(p: vec3<f32>, chart: FieldChart) -> u32 {
    var shadow0 = 0xFFFFFFFFu;
    var best = 0.0;
    let light_count = min(u32(camera.resolution.z), u32(camera.light_split.x));
    for (var i = 0u; i < light_count; i = i + 1u) {
        if (!chart_has_source(chart, i)) {
            continue;
        }
        if (portal_visible(p, lights[i].position.xyz) <= 0.5) {
            continue;
        }
        let offset = lights[i].position.xyz - p;
        let d2 = max(dot(offset, offset), 0.25);
        let importance = lights[i].color.w * spot_factor(lights[i], p) / (0.6 + d2);
        if (importance > best) {
            best = importance;
            shadow0 = i;
        }
    }
    return shadow0;
}

fn scatter_source_one(
    p: vec3<f32>,
    light: Light,
    light_index: u32,
    shadow0: u32,
    density: f32,
    albedo: vec3<f32>,
) -> vec3<f32> {
    let offset = light.position.xyz - p;
    let d2 = max(dot(offset, offset), 0.25);
    let distance = sqrt(d2);
    let to_light = offset * inverseSqrt(d2);
    let attenuation = 1.0 / (0.6 + d2);
    let transport = optical_transmittance(p, light.position.xyz, to_light);
    var occlusion = 1.0;
    if (camera.options.y > 0.5 && light.spot_inner.y > 0.5) {
        // The scatter is a diffuse medium: the field's coarse shadow is the
        // relation. No exact observed ray per scatter cell.
        occlusion = f32(field_visibility(p, light_index));
    }
    let spot = spot_factor(light, p);
    let fog_atten = exp(-density * distance);
    let weight = light.color.w * attenuation * SCATTER_PHASE * density * fog_atten * spot;
    return light.color.rgb * albedo * transport * occlusion * weight;
}

// A chart's local medium tapers linearly from its centre to zero at its
// radius. The scene may use it for a flame plume, dust, or haze; it is a field
// relation, not a fluid solve. The optical depth is low enough that the source
// term dominates and view-path extinction is left ambient.
fn medium_density(p: vec3<f32>, center: vec3<f32>, medium: vec4<f32>) -> f32 {
    let r = length(p - center);
    return medium.x * saturate(1.0 - r / max(medium.y, 1.0e-4));
}

/// One form focus for a scalar relation sampled on three axes. It mirrors
/// `rheo_dzog::form::sample` + `focus()`: the curvature is normalized and the
/// weight is bounded, so scaling the relation leaves it unchanged.
fn form_focus(center: f32, left: vec3<f32>, right: vec3<f32>, spacing: vec3<f32>) -> f32 {
    var laplacian = 0.0;
    var axes = 0.0;
    for (var axis = 0u; axis < 3u; axis = axis + 1u) {
        let d = spacing[axis];
        if (d <= 1.0e-6) {
            continue;
        }
        laplacian = laplacian + (left[axis] + right[axis] - 2.0 * center) / (d * d);
        axes = axes + 1.0;
    }
    if (axes == 0.0) {
        return 1.0;
    }
    let curvature = -laplacian / max(abs(center), 1.0e-6);
    return 1.0 / clamp(1.0 + abs(curvature), 0.25, 2.0);
}

/// The medium density form on the chart's own cell. It is a shape weight, not a
/// gain: scaling the density leaves it unchanged.
fn medium_form_focus(p: vec3<f32>, center: vec3<f32>, medium: vec4<f32>, cell: vec3<f32>) -> f32 {
    var lo = vec3<f32>(0.0);
    var hi = vec3<f32>(0.0);
    for (var axis = 0u; axis < 3u; axis = axis + 1u) {
        var l = p;
        var h = p;
        l[axis] = l[axis] - cell[axis];
        h[axis] = h[axis] + cell[axis];
        lo[axis] = medium_density(l, center, medium);
        hi[axis] = medium_density(h, center, medium);
    }
    return form_focus(medium_density(p, center, medium), lo, hi, cell);
}

fn scatter_luminance(source: vec3<f32>) -> f32 {
    return dot(source, vec3<f32>(0.2126, 0.7152, 0.0722));
}

/// The form of the mixed scatter source, sampled on the chart's cell. This is
/// the plume's own shape; the density cone only supplies the source.
fn source_form_focus(p: vec3<f32>, cell: vec3<f32>) -> f32 {
    var lo = vec3<f32>(0.0);
    var hi = vec3<f32>(0.0);
    for (var axis = 0u; axis < 3u; axis = axis + 1u) {
        var l = p;
        var h = p;
        l[axis] = l[axis] - cell[axis];
        h[axis] = h[axis] + cell[axis];
        lo[axis] = scatter_luminance(scatter_at(l));
        hi[axis] = scatter_luminance(scatter_at(h));
    }
    let value = scatter_luminance(scatter_at(p));
    return form_focus(value, lo, hi, cell);
}

fn scatter_source(p: vec3<f32>) -> vec3<f32> {
    let density = camera.scatter_params.x;
    var source = vec3<f32>(0.0);
    let shadow0 = scatter_shadow0(p);
    let light_count = min(u32(camera.resolution.z), u32(camera.light_split.x));
    for (var i = 0u; i < light_count; i = i + 1u) {
        if (portal_visible(p, lights[i].position.xyz) <= 0.5) {
            continue;
        }
        source += scatter_source_one(p, lights[i], i, shadow0, density, camera.scatter_albedo.rgb);
    }
    return source;
}

fn encode_scatter(source: vec3<f32>, scale: f32) -> vec4<f32> {
    return vec4<f32>(clamp(source / max(scale, 1.0e-6), vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}

@compute @workgroup_size(4, 4, 4)
fn scatter_update(@builtin(global_invocation_id) id: vec3<u32>) {
    let dims = vec3<u32>(camera.scatter_dims.xyz);
    if (any(id >= dims)) {
        return;
    }
    let dims_f = camera.scatter_dims.xyz;
    let p = camera.scatter_min.xyz
        + (vec3<f32>(id) + 0.5) / dims_f
            * (camera.scatter_max.xyz - camera.scatter_min.xyz);
    if (textureLoad(scatter_support, id, 0).r == 0u) {
        textureStore(scatter_storage, id, vec4<f32>(0.0));
        return;
    }
    var source = scatter_source(p);
    if (camera.gi_dims.w == 1.0) {
        // One local section is exactly the base medium's source plus one section;
        // bake it at the coarse field resolution instead of sampling the chart
        // per view step. Multiple sections keep the per-pixel composition.
        let local = field_scatter(p);
        if (local.w >= 0.0) {
            source = mix(source, local.rgb, local.w);
        }
    }
    textureStore(
        scatter_storage,
        id,
        encode_scatter(source, camera.scatter_params.y),
    );
}

@compute @workgroup_size(4, 4, 4)
fn scatter_update_local(@builtin(global_invocation_id) id: vec3<u32>) {
    let dims = vec3<u32>(camera.local_dims.xyz);
    if (any(id >= dims)) {
        return;
    }
    let dims_f = camera.local_dims.xyz;
    let p = camera.local_min.xyz
        + (vec3<f32>(id) + 0.5) / dims_f
            * (camera.local_max.xyz - camera.local_min.xyz);
    textureStore(
        local_storage,
        id,
        encode_scatter(scatter_source(p), camera.scatter_params.y),
    );
}


@compute @workgroup_size(4, 4, 4)
fn field_update(@builtin(global_invocation_id) id: vec3<u32>) {
    let slot = (id.y / FIELD_CHART) * FIELD_SLOTS_X + (id.x / FIELD_CHART);
    if (slot >= u32(camera.gi_dims.w) || id.z >= FIELD_CHART) {
        return;
    }
    // An unchanged chart medium/lights keeps its source atlas entry.
    if ((u32(camera.gi_flags.w) & (1u << slot)) == 0u) {
        return;
    }
    let chart = field_charts[slot];
    let local = vec3<f32>(
        f32(id.x % FIELD_CHART),
        f32(id.y % FIELD_CHART),
        f32(id.z),
    ) + vec3<f32>(0.5);
    let p = chart.min.xyz + local / f32(FIELD_CHART) * (chart.max.xyz - chart.min.xyz);
    let center = (chart.min.xyz + chart.max.xyz) * 0.5;
    let density = camera.scatter_params.x + medium_density(p, center, chart.medium);
    let albedo = vec3<f32>(chart.medium.z, chart.medium.w, chart.medium2.x);
    var source = vec3<f32>(0.0);
    let shadow0 = field_shadow0(p, chart);
    let light_count = min(u32(camera.resolution.z), u32(camera.light_split.x));
    for (var i = 0u; i < light_count; i = i + 1u) {
        if (!chart_has_source(chart, i)) {
            continue;
        }
        if (portal_visible(p, lights[i].position.xyz) <= 0.5) {
            continue;
        }
        source += scatter_source_one(p, lights[i], i, shadow0, density, albedo);
    }
    // The sky/sun is a source relation for media outside the room's light set.
    // One bit, one term; the chart's edge taper keeps it local.
    if (chart.medium2.w > 0.5 && camera.sky_sun.w > 0.5) {
        source += camera.sky_sun_color.rgb * camera.sky_sun_color.w
            * SUN_SCATTER_GAIN * albedo * density * SCATTER_PHASE;
    }
    // The mist/plume source is the medium's form projection. The bake runs
    // only when the chart changes; the march reads the same field.
    // Multi-section scenes bake the form into the source; the single-chart
    // view path applies it at the march sample (below), so it is not doubled.
    if (camera.gi_dims.w > 1.0 && chart.form.x > 0.5) {
        let cell = (chart.max.xyz - chart.min.xyz) / f32(FIELD_CHART);
        source = source * medium_form_focus(p, center, chart.medium, cell);
    }
    textureStore(field_storage, id, encode_scatter(source, chart.medium2.z));
}

// Direct GI from a source mask. The global pass uses every light; a local
// chart uses only its source relation. This is the same transport law, not a
// second light model.
fn gi_direct_at(p: vec3<f32>, chart_index: i32, sky: bool) -> vec3<f32> {
    var value = vec3<f32>(0.0);
    let light_count = u32(camera.resolution.z);
    for (var i = 0u; i < light_count; i = i + 1u) {
        if (chart_index >= 0 && !chart_has_source(field_charts[u32(chart_index)], i)) {
            continue;
        }
        let light = lights[i];
        if (portal_visible(p, light.position.xyz) <= 0.5) {
            continue;
        }
        let offset = light.position.xyz - p;
        let d2 = max(dot(offset, offset), 0.25);
        let distance = sqrt(d2);
        let to_light = offset * inverseSqrt(d2);
        let attenuation = 1.0 / (0.6 + d2);
        let transport = optical_transmittance(p, light.position.xyz, to_light);
        var occlusion = 1.0;
        if (light.spot_inner.y > 0.5) {
            occlusion = opaque_occlusion_dir(p, to_light, distance, false, i, true);
        }
        let spot = spot_factor(light, p);
        value += light.color.rgb * light.color.w * attenuation * transport * occlusion * spot;
    }
    let chart_sun = chart_index >= 0
        && field_charts[u32(chart_index)].medium2.w > 0.5;
    if ((chart_sun || sky) && camera.sky_sun.w > 0.5) {
        let sun_dir = normalize(camera.sky_sun.xyz);
        let shadow = trace(p + sun_dir * SURFACE_EPSILON, sun_dir);
        if (!shadow.valid) {
            value += camera.sky_sun_color.rgb * camera.sky_sun_color.w * 0.35;
        }
    }
    return value;
}

@compute @workgroup_size(4, 4, 4)
fn gi_update(@builtin(global_invocation_id) id: vec3<u32>) {
    let dims = vec3<u32>(camera.gi_dims.xyz);
    if (any(id >= dims)) {
        return;
    }
    let dims_f = camera.gi_dims.xyz;
    let p = camera.room_min.xyz
        + (vec3<f32>(id) + 0.5) / dims_f * (camera.room_max.xyz - camera.room_min.xyz);
    let value = gi_direct_at(p, -1, true);
    textureStore(
        gi_storage,
        id,
        vec4<f32>(max(value / max(camera.misc.x, 1.0e-6), vec3<f32>(0.0)), 1.0),
    );
}

@compute @workgroup_size(4, 4, 4)
fn gi_update_sparse(
    @builtin(workgroup_id) wg: vec3<u32>,
    @builtin(local_invocation_id) local: vec3<u32>,
) {
    if (wg.x >= u32(camera.gi_flags.y)) {
        return;
    }
    let entry = active_bricks[wg.x];
    if (entry.w == 0u) {
        return;
    }
    let brick = entry.xyz;
    let cell = brick * vec3<u32>(4u) + local;
    let dims = vec3<u32>(camera.gi_dims.xyz);
    if (any(cell >= dims)) {
        return;
    }
    let p = camera.room_min.xyz
        + (vec3<f32>(cell) + 0.5) / camera.gi_dims.xyz
            * (camera.room_max.xyz - camera.room_min.xyz);
    let value = gi_direct_at(p, -1, true);
    let atlas = atlas_coord(entry.w, local);
    let encoded = vec4<f32>(
        max(value / max(camera.misc.x, 1.0e-6), vec3<f32>(0.0)),
        f32(field_visibility(p, 0u)),
    );
    textureStore(gi_storage, atlas, encoded);
}

fn chart_point(chart: FieldChart, local: vec3<f32>) -> vec3<f32> {
    let extent = chart.max.xyz - chart.min.xyz;
    let section = abs(extent) <= vec3<f32>(1.0e-6);
    let uv = select(local / f32(FIELD_CHART), vec3<f32>(0.5), section);
    return chart.min.xyz + uv * extent;
}

fn field_gi_cell(id: vec3<u32>) -> vec3<u32> {
    return vec3<u32>(id.x % FIELD_CHART, id.y % FIELD_CHART, id.z);
}

fn field_gi_slot(id: vec3<u32>) -> u32 {
    return (id.y / FIELD_CHART) * FIELD_SLOTS_X + (id.x / FIELD_CHART);
}

@compute @workgroup_size(4, 4, 4)
fn field_gi_direct(@builtin(global_invocation_id) id: vec3<u32>) {
    let slot = field_gi_slot(id);
    if (slot >= u32(camera.gi_dims.w) || id.z >= FIELD_CHART) {
        return;
    }
    if ((u32(camera.gi_flags.z) & (1u << slot)) == 0u) {
        return;
    }
    let chart = field_charts[slot];
    let local = field_gi_cell(id);
    let p = chart_point(
        chart,
        vec3<f32>(local) + vec3<f32>(0.5),
    );
    let value = gi_direct_at(p, i32(slot), false);
    let encoded = vec4<f32>(
        max(value / max(camera.misc.x, 1.0e-6), vec3<f32>(0.0)),
        1.0,
    );
    textureStore(field_gi_direct_storage, id, encoded);
    textureStore(field_gi_storage, id, encoded);
}

@compute @workgroup_size(4, 4, 4)
fn field_gi_cascade(@builtin(global_invocation_id) id: vec3<u32>) {
    let slot = field_gi_slot(id);
    if (slot >= u32(camera.gi_dims.w) || id.z >= FIELD_CHART) {
        return;
    }
    if ((u32(camera.gi_flags.z) & (1u << slot)) == 0u) {
        return;
    }
    let chart = field_charts[slot];
    let local = field_gi_cell(id);
    let uv = (vec3<f32>(local) + vec3<f32>(0.5)) / f32(FIELD_CHART);
    let p = chart_point(chart, vec3<f32>(local) + vec3<f32>(0.5));
    if (chart_edge(uv) <= FIELD_EDGE) {
        let g = gi_global_at(p) / max(camera.misc.x, 1.0e-6);
        textureStore(field_gi_storage, id, vec4<f32>(max(g, vec3<f32>(0.0)), 1.0));
        textureStore(field_gi_moment_storage, id, vec4<f32>(0.5, 0.5, 0.5, 0.0));
        return;
    }
    let direct = textureLoad(field_gi_direct_tex, id, 0).rgb;
    let center = textureLoad(field_gi_previous, id, 0).rgb;
    var sum = vec3<f32>(0.0);
    var moment = vec3<f32>(0.0);
    var chroma_sq = 0.0;
    var weight = 0.0;
    for (var dz = -1; dz <= 1; dz = dz + 1) {
        for (var dy = -1; dy <= 1; dy = dy + 1) {
            for (var dx = -1; dx <= 1; dx = dx + 1) {
                let n = vec3<i32>(local) + vec3<i32>(dx, dy, dz);
                if (any(n < vec3<i32>(0)) || any(n >= vec3<i32>(i32(FIELD_CHART)))) {
                    continue;
                }
                let nid = vec3<u32>(
                    (id.x / FIELD_CHART) * FIELD_CHART + u32(n.x),
                    (id.y / FIELD_CHART) * FIELD_CHART + u32(n.y),
                    u32(n.z),
                );
                let radiance = textureLoad(field_gi_previous, nid, 0).rgb;
                sum += radiance;
                let chroma = radiance
                    - vec3<f32>(dot(radiance, vec3<f32>(0.2126, 0.7152, 0.0722)));
                chroma_sq += dot(chroma, chroma);
                let offset = vec3<f32>(f32(dx), f32(dy), f32(dz));
                let length_sq = dot(offset, offset);
                if (length_sq > 0.0) {
                    moment += (offset * inverseSqrt(length_sq)) * length(chroma);
                }
                weight += 1.0;
            }
        }
    }
    let gather = center * 0.55 + (sum / max(weight, 1.0)) * 0.45;
    let gi_albedo = gi_albedo_at(
        p,
        vec3<f32>(chart.gi_r, chart.gi_g, chart.medium2.y),
    );
    let next = direct + gi_albedo * gather;
    textureStore(
        field_gi_storage,
        id,
        vec4<f32>(max(next, vec3<f32>(0.0)), 1.0),
    );
    let m = moment / max(weight, 1.0);
    let m_len = length(m);
    let dir = select(vec3<f32>(0.0), m / max(m_len, 1.0e-5), m_len > 1.0e-5);
    let mean = sum / max(weight, 1.0);
    let chroma_mean =
        mean - vec3<f32>(dot(mean, vec3<f32>(0.2126, 0.7152, 0.0722)));
    let variance =
        chroma_sq / max(weight, 1.0) - dot(chroma_mean, chroma_mean);
    let spread = sqrt(max(variance, 0.0));
    let mag = clamp(m_len / max(spread, 1.0e-5), 0.0, 1.0);
    textureStore(
        field_gi_moment_storage,
        id,
        vec4<f32>(clamp(dir * 0.5 + 0.5, vec3<f32>(0.0), vec3<f32>(1.0)), mag),
    );
}

@fragment
fn fs(@builtin(position) frag: vec4<f32>) -> FsOut {
    let res = camera.resolution.xy;
    let ndc = vec2<f32>(
        (frag.x + camera.position_time.w) / res.x * 2.0 - 1.0,
        1.0 - (frag.y + camera.optics_min.w) / res.y * 2.0,
    );
    let dir = cam_ray_dir(ndc);
    let ro = camera.position_time.xyz;
    var hit = trace_product(ro, dir);
    return shade_hit(ro, dir, hit);
}

@fragment
fn fs_base(@builtin(position) frag: vec4<f32>) -> FsOut {
    let res = camera.resolution.xy;
    let ndc = vec2<f32>(
        (frag.x + camera.position_time.w) / res.x * 2.0 - 1.0,
        1.0 - (frag.y + camera.optics_min.w) / res.y * 2.0,
    );
    let dir = cam_ray_dir(ndc);
    let ro = camera.position_time.xyz;
    var hit = trace_product(ro, dir);

    var glass_valid = false;
    var glass_color = vec3<f32>(0.0);
    if (hit.valid && hit.kind == 7u && camera.coarse_params.w > 0.5) {
        let sphere = spheres[hit.sphere];
        if (sphere.medium.x > 0.0) {
            let p_entry = hit.p;
            var normal = hit.n;
            if (dot(dir, normal) > 0.0) {
                normal = -normal;
            }
            normal = rough_normal(p_entry, sphere.absorption.w, normal, 1.0);
            let ior = max(sphere.medium.y, 1.0);
            let dispersion = max(sphere.surface_axis.w, 0.0);
            let inside = refract_dir(dir, normal, 1.0 / ior);
            if (dot(inside, inside) > 0.5) {
                var inside_p = p_entry + inside * GLASS_EPSILON;
                var inside_dir = inside;
                var path = 0.0;
                var reached_air = false;
                var exit_p = inside_p;
                var exit_dir = inside_dir;
                var exit_normal_out = normal;
                for (var bounce = 0u; bounce < MAX_GLASS_BOUNCES; bounce = bounce + 1u) {
                    let t_exit = sphere_exit(inside_p, inside_dir, sphere);
                    if (t_exit <= 0.0) {
                        break;
                    }
                    let p_exit = inside_p + inside_dir * t_exit;
                    path += GLASS_EPSILON + t_exit;
                    var exit_normal = sphere_normal(p_exit, sphere);
                    if (dot(inside_dir, exit_normal) > 0.0) {
                        exit_normal = -exit_normal;
                    }
                    let outside = refract_dir(inside_dir, exit_normal, ior);
                    if (dot(outside, outside) > 0.5) {
                        exit_p = p_exit;
                        exit_dir = outside;
                        exit_normal_out = exit_normal;
                        reached_air = true;
                        break;
                    }
                    inside_dir = clifford_reflect(inside_dir, exit_normal);
                    inside_p = p_exit + inside_dir * GLASS_EPSILON;
                }
                if (reached_air) {
                    // Hand-blown density: two low-frequency bands through the
                    // body modulate the same absorption, so the green is not
                    // a flat tint. Kept subtle (0.92 ± 0.08): at 0.82 ± 0.18
                    // the band read as a plastic seam across the equator.
                    let body = 0.92
                        + 0.08
                            * sin(dot(p_entry, vec3<f32>(7.3, 3.1, 5.7)) + 1.1)
                            * sin(dot(p_entry, vec3<f32>(2.4, 9.2, 4.5)) + 2.3);
                    let absorb = exp(
                        -sphere.absorption.rgb * sphere.medium.z * path * body
                    );
                    let out_origin = exit_p + exit_dir * SURFACE_EPSILON;
                    let out_hit = trace(out_origin, exit_dir);
                    var transmitted = background_radiance(exit_dir);
                    if (out_hit.valid) {
                        let fog = atmosphere(out_origin, exit_dir, out_hit.t, SCATTER_SECONDARY_STEPS);
                        transmitted = surface_linear(out_hit, exit_dir) * fog.transmittance + fog.color;
                    }
                    transmitted = disperse_transmit(
                        inside,
                        exit_p,
                        exit_normal_out,
                        ior,
                        dispersion,
                        transmitted,
                    );
                    let reflected_dir = clifford_reflect(dir, normal);
                    let reflect_origin = p_entry + normal * SURFACE_EPSILON;
                    let reflected_hit = trace(reflect_origin, reflected_dir);
                    var reflected = background_radiance(reflected_dir);
                    if (reflected_hit.valid) {
                        let fog = atmosphere(reflect_origin, reflected_dir, reflected_hit.t, SCATTER_SECONDARY_STEPS);
                        reflected = surface_linear(reflected_hit, reflected_dir) * fog.transmittance + fog.color;
                    }
                    let cosv = clamp(dot(-dir, normal), 0.0, 1.0);
                    let fresnel = fresnel_dielectric(cosv, 1.0, ior);
                    glass_color = transmitted * absorb * (1.0 - fresnel) + reflected * fresnel;
                    // The glass body colour: a neutral glass has a white
                    // albedo; green glass normalizes its albedo as the tint.
                    let tint = sphere.albedo_emission.rgb
                        / max(
                            max(sphere.albedo_emission.r, sphere.albedo_emission.g),
                            max(sphere.albedo_emission.b, 1.0e-3),
                        );
                    glass_color *= tint;
                    let glass_rim = pow(1.0 - clamp(dot(hit.n, -dir), 0.0, 1.0), 2.5);
                    glass_color = mix(
                        glass_color,
                        vec3<f32>(0.12, 0.14, 0.40),
                        glass_rim * 0.35,
                    );
                    glass_valid = true;
                }
            }
        }
    }

    var observed_glass_valid = false;
    var observed_glass_color = vec3<f32>(0.0);
    if (hit.valid && camera.coarse_params.w > 0.5) {
        let glass = observed_glass(hit, dir);
        if (glass.valid) {
            observed_glass_valid = true;
            observed_glass_color = glass.color;
        }
    }

    if (!hit.valid && !glass_valid) {
        let air = pulse_air(ro, dir, 14.0);
        if (camera.sky_sun.w > 0.5 && camera.field_params.x > 0.0) {
            let sky = sky_color(dir);
            return FsOut(
                vec4<f32>((sky * camera.up_pad.w) + air, 1.0),
                vec4<u32>(
                    1u,
                    0u,
                    select(3u, 0u, camera.field_params.z > 0.5),
                    0u,
                ),
            );
        }
        return FsOut(
            vec4<f32>(0.01, 0.01, 0.015, 1.0) + vec4<f32>(air, 1.0),
            vec4<u32>(
                0u,
                0u,
                select(3u, 0u, camera.field_params.z > 0.5),
                0u,
            ),
        );
    }

    var base_color = vec3<f32>(0.0);
    var field_color = vec3<f32>(0.0);
    if (observed_glass_valid) {
        base_color = observed_glass_color;
    } else if (glass_valid) {
        let sphere = spheres[hit.sphere];
        let split = surface_split(hit, dir);
        let surface = split.base + split.field;
        base_color = split.base;
        field_color = split.field + (glass_color - surface) * sphere.medium.x;
    } else if (hit.valid) {
        let split = surface_split(hit, dir);
        if (hit.kind == 7u) {
            let sphere = spheres[hit.sphere];
            let metallic = clamp(sphere.medium.w, 0.0, 1.0);
            if (metallic > 0.0 && camera.options.z > 0.5) {
                base_color = split.base * (1.0 - metallic);
                field_color = split.field * (1.0 - metallic)
                    + sphere_metal_surface(hit, dir) * metallic;
            } else {
                base_color = split.base;
                field_color = split.field;
            }
        } else if (hit.kind == 9u
            && hit.synth < 4096u
            && material_slot(hit.synth) < 256u) {
            let material = synth_materials[material_slot(hit.synth)];
            let metallic = clamp(material.medium.w, 0.0, 1.0);
            if (metallic > 0.0 && camera.options.z > 0.5) {
                base_color = split.base * (1.0 - metallic);
                field_color = split.field * (1.0 - metallic)
                    + metal_response(
                        hit,
                        dir,
                        material.base.rgb,
                        metallic,
                        clamp(material.absorption.w, 0.0, 1.0),
                    ) * metallic;
            } else {
                base_color = split.base;
                field_color = split.field;
            }
        } else {
            base_color = split.base;
            field_color = split.field;
        }
    }
    let color = base_color * camera.up_pad.w;
    return FsOut(vec4<f32>(color, 1.0), vec4<u32>(0u));
}

@fragment
fn fs_trace(@builtin(position) frag: vec4<f32>) -> FsOut {
    let res = camera.resolution.xy;
    let ndc = vec2<f32>(
        (frag.x + camera.position_time.w) / res.x * 2.0 - 1.0,
        1.0 - (frag.y + camera.optics_min.w) / res.y * 2.0,
    );
    let dir = cam_ray_dir(ndc);
    let hit = trace(camera.position_time.xyz, dir);
    let color = select(vec3<f32>(0.0), hit.p, hit.valid);
    return FsOut(vec4<f32>(color, 1.0), vec4<u32>(0u));
}

@vertex
fn vs_observed(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let tri = observed_tris[index / 3u];
    let corner = index % 3u;
    var p = tri.p0.xyz;
    if (corner == 1u) {
        p = tri.p1.xyz;
    } else if (corner == 2u) {
        p = tri.p2.xyz;
    }
    let rel = p - camera.position_time.xyz;
    let view = world_to_cam(rel);
    let near = 0.05;
    let far = 100.0;
    return vec4<f32>(
        view.x / (camera.forward_tan.w * camera.right_aspect.w),
        view.y / camera.forward_tan.w,
        (far + near) / (far - near) * view.z - 2.0 * far * near / (far - near),
        view.z,
    );
}

@fragment
fn fs_probe() -> @location(0) vec4<f32> {
    return vec4<f32>(1.0);
}

struct ObservedVaryings {
    @builtin(position) clip: vec4<f32>,
    @location(0) @interpolate(flat) tri_index: u32,
}

@vertex
fn vs_observed_gbuffer(@builtin(vertex_index) index: u32) -> ObservedVaryings {
    let tri = observed_tris[index / 3u];
    let corner = index % 3u;
    // A sky surface is a boundary to the sky, not a visible section. The
    // primary trace skips it and the background owns those pixels, so the
    // raster must skip it too.
    if (tri.p1.w > 0.5) {
        return ObservedVaryings(vec4<f32>(2.0, 2.0, 2.0, 1.0), index / 3u);
    }
    var p = tri.p0.xyz;
    if (corner == 1u) {
        p = tri.p1.xyz;
    } else if (corner == 2u) {
        p = tri.p2.xyz;
    }
    let rel = p - camera.position_time.xyz;
    let view = world_to_cam(rel);
    let near = 0.05;
    let far = 100.0;
    // The raster and the primary ray share one subpixel jitter, so a still-frame
    // sample never binds a triangle its ray did not cross.
    let res = camera.resolution.xy;
    let jitter = vec2<f32>(
        -2.0 * camera.position_time.w / res.x,
        2.0 * camera.optics_min.w / res.y,
    );
    return ObservedVaryings(
        vec4<f32>(
            view.x / (camera.forward_tan.w * camera.right_aspect.w) + jitter.x,
            view.y / camera.forward_tan.w + jitter.y,
            (far + near) / (far - near) * view.z - 2.0 * far * near / (far - near),
            view.z,
        ),
        index / 3u,
    );
}
/// Per-pixel residual legibility: two channels on the one support, sampled at
/// the shaded point, with the appearance law as uniforms so no channel adds a
/// shading branch.
struct ResidualParams {
    min: vec4<f32>,
    max: vec4<f32>,
    dims: vec4<f32>,          // xyz dims, w enabled
    heat_emission: vec4<f32>, // rgb, floor
    heat_tint: vec4<f32>,     // rgb, gain (the A/B knob)
    wet_emission: vec4<f32>,  // rgb, floor
    wet_tint: vec4<f32>,      // rgb, gain
};

@group(0) @binding(47) var residual_tex: texture_3d<f32>;
@group(0) @binding(48) var<uniform> residual: ResidualParams;
/// Frame-level light facts: the two strongest caustic sources, resolved once by
/// the CPU instead of once per pixel.
@group(0) @binding(49) var<uniform> light_params: vec4<f32>;

struct ResidualTerms {
    tint: vec3<f32>,
    emission: vec3<f32>,
};

fn residual_appearance(p: vec3<f32>) -> ResidualTerms {
    if (residual.dims.w < 0.5) {
        return ResidualTerms(vec3<f32>(1.0), vec3<f32>(0.0));
    }
    let extent = max(residual.max.xyz - residual.min.xyz, vec3<f32>(1.0e-6));
    let uv = (p - residual.min.xyz) / extent;
    if (any(uv < vec3<f32>(0.0)) || any(uv > vec3<f32>(1.0))) {
        return ResidualTerms(vec3<f32>(1.0), vec3<f32>(0.0));
    }
    let sample = textureSampleLevel(residual_tex, samp, uv, 0.0).rg;
    let heat_w = clamp(
        (sample.r - residual.heat_emission.w) / max(1.0 - residual.heat_emission.w, 1.0e-6),
        0.0,
        1.0,
    ) * clamp(residual.heat_tint.w, 0.0, 1.0);
    let wet_w = clamp(
        (sample.g - residual.wet_emission.w) / max(1.0 - residual.wet_emission.w, 1.0e-6),
        0.0,
        1.0,
    ) * clamp(residual.wet_tint.w, 0.0, 1.0);
    let tint = mix(vec3<f32>(1.0), residual.heat_tint.rgb, heat_w)
        * mix(vec3<f32>(1.0), residual.wet_tint.rgb, wet_w);
    let emission = residual.heat_emission.rgb * heat_w + residual.wet_emission.rgb * wet_w;
    return ResidualTerms(tint, emission);
}

// One visibility id per pixel: the triangle the depth prepass resolved, or zero
// for "no observed surface here". The deferred pass re-intersects that one
// triangle, so its hit is bit-exact against the trace and costs 4 bytes per
// pixel instead of the 64 a packed cell needed.
@group(2) @binding(0) var visibility_tex: texture_2d<u32>;

fn read_visibility(coord: vec2<u32>) -> u32 {
    return textureLoad(visibility_tex, vec2<i32>(coord), 0).r;
}

/// An exact tie belongs to the section drawn first, which is the observed shell.
/// The product trace also keeps the observed hit on a strict tie, so the
/// prepass and the trace agree on which surface owns the pixel.
const SECTION_TIE_BIAS: f32 = 0.0;

/// The window depth the shell vertex stage writes. That stage emits
/// clip.z / clip.w directly, and wgpu maps clip z to [0, 1] without the OpenGL
/// half-scale, so this must use the same two-term quotient: adding 0.5*(1 + d)
/// inflates every implicit-section depth by ~0.02 and loses it to shells metres
/// behind it.
fn window_depth(p: vec3<f32>) -> f32 {
    let rel = p - camera.position_time.xyz;
    let z = world_to_cam(rel).z;
    let near = 0.05;
    let far = 100.0;
    let depth = ((far + near) / (far - near) * z - 2.0 * far * near / (far - near)) / z;
    return clamp(depth - SECTION_TIE_BIAS, 0.0, 1.0);
}

fn capture_normal(n: vec3<f32>) -> vec3<f32> {
    return n / sqrt(max(dot(n, n), 1.0e-24));
}

@fragment
fn fs_gbuffer(in: ObservedVaryings) -> @location(0) u32 {
    // One id: the triangle the depth prepass resolved. Sky and implicit
    // sections never reach here.
    return in.tri_index + 1u;
}

struct CapsuleVaryings {
    @builtin(position) clip: vec4<f32>,
    @location(0) @interpolate(flat) capsule_index: u32,
}

@vertex
fn vs_capsule_gbuffer(@builtin(vertex_index) index: u32) -> CapsuleVaryings {
    let capsule_index = index / 6u;
    let corner = index % 6u;
    let capsule = capsules[capsule_index];
    if (capsule.form.x < 0.0) {
        return CapsuleVaryings(vec4<f32>(2.0, 2.0, 2.0, 1.0), capsule_index);
    }
    let half = length(capsule.b.xyz - capsule.a.xyz) * 0.5;
    let center = (capsule.a.xyz + capsule.b.xyz) * 0.5;
    let r_max = max(capsule.a.w, capsule.b.w);
    let radius = half + r_max + max(capsule.form.x, 0.0) * 0.6 + capsule.form.y * 2.0;
    var offsets = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(1.0, -1.0),
        vec2<f32>(-1.0, 1.0),
        vec2<f32>(-1.0, 1.0),
        vec2<f32>(1.0, -1.0),
        vec2<f32>(1.0, 1.0),
    );
    let off = offsets[corner];
    let p = center + cam_to_world(vec3<f32>(off.x * radius, off.y * radius, 0.0));
    let rel = p - camera.position_time.xyz;
    let view = world_to_cam(rel);
    // The billboard sits on the near plane so early depth never rejects it; the
    // fragment's analytic boundary depth is the one that participates.
    return CapsuleVaryings(
        vec4<f32>(
            view.x / (camera.forward_tan.w * camera.right_aspect.w),
            view.y / camera.forward_tan.w,
            0.0,
            view.z,
        ),
        capsule_index,
    );
}

struct ImplicitVisOut {
    @location(0) id: u32,
    @builtin(frag_depth) depth: f32,
}

@fragment
fn fs_capsule_depth(in: CapsuleVaryings) -> ImplicitVisOut {
    let res = camera.resolution.xy;
    let ndc = vec2<f32>(in.clip.x / res.x * 2.0 - 1.0, 1.0 - in.clip.y / res.y * 2.0);
    let dir = cam_ray_dir(ndc);
    var cap = capsules[in.capsule_index];
    if (cap.form.x < 0.0) {
        discard;
    }
    // Expand the visibility-depth bound by the smooth-min fillet radius so
    // blended joints always clear the G-buffer and enter `trace_holon_field`.
    let fillet = max(cap.form.x, 0.0) * 0.55 + cap.form.y * 2.0;
    cap.a.w += fillet;
    if (cap.b.w > 0.0) {
        cap.b.w += fillet;
    }
    let hit = implicit_capsule_hit(
        camera.position_time.xyz,
        dir,
        1.0e4,
        cap,
    );
    if (!hit.valid) {
        discard;
    }
    return ImplicitVisOut(0u, window_depth(hit.p));
}

@fragment
fn fs_sphere_depth(in: SphereVaryings) -> ImplicitVisOut {
    let res = camera.resolution.xy;
    let ndc = vec2<f32>(in.clip.x / res.x * 2.0 - 1.0, 1.0 - in.clip.y / res.y * 2.0);
    let dir = cam_ray_dir(ndc);
    let ro = camera.position_time.xyz;
    let t = sphere_entry(ro, dir, 1.0e4, spheres[in.sphere_index]);
    if (t <= 0.0) {
        discard;
    }
    return ImplicitVisOut(0u, window_depth(ro + dir * t));
}

@fragment
fn fs_gbuffer_debug(@builtin(position) frag: vec4<f32>) -> FsOut {
    let id = read_visibility(vec2<u32>(frag.xy));
    if (id == 0u) {
        return FsOut(vec4<f32>(0.0, 0.0, 0.12, 1.0), vec4<u32>(0u));
    }
    // One height per id, so a covered pixel reads as a stable grey.
    let tri = observed_tris[id - 1u];
    return FsOut(
        vec4<f32>(clamp(tri.albedo.xyz, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0),
        vec4<u32>(0u),
    );
}

/// The primary hit shared by the mask and the deferred shade. One site for
/// the visibility re-intersection and the fallback trace.
struct PrimaryRay {
    origin: vec3<f32>,
    direction: vec3<f32>,
    hit: Hit,
};

fn primary_ray(frag: vec4<f32>) -> PrimaryRay {
    let res = camera.resolution.xy;
    let ndc = vec2<f32>(
        (frag.x + camera.position_time.w) / res.x * 2.0 - 1.0,
        1.0 - (frag.y + camera.optics_min.w) / res.y * 2.0,
    );
    let dir = cam_ray_dir(ndc);
    let ro = camera.position_time.xyz;
    let id = read_visibility(vec2<u32>(frag.xy));
    var hit = empty_hit(1.0e4);
    if (id != 0u) {
        observed_intersect(&hit, observed_tris[id - 1u], ro, dir);
        if (hit.valid
            && wit.control.z > 0.5
            && hit.arch_role == 0u)
        {
            hit.color = witness_color(hit.p, hit.color);
            hit.page = 0xFFFFFFFEu;
        }
    }
    if (!hit.valid) {
        hit = trace_primary(ro, dir);
    }
    // The measured depth field is the primary surface where it can speak:
    // one law for the merged and the deferred product paths.
    if (wit.control.z > 0.5 && wit.control2.w < 0.5 && wit.control.x > 0.5 && holon_params.gi.w == 0u) {
        let measured = observed_depth_hit(ro, dir, hit);
        if (measured.valid) {
            hit = measured;
        }
    }
    return PrimaryRay(ro, dir, hit);
}

/// The mask's cheaper ray: observed surfaces and glass/metal spheres only.
/// Implicit sections are opaque and remain the primary's; tracing them in the
/// mask duplicates the deferred hit for every dynamic fragment.
fn mask_ray(frag: vec4<f32>) -> Hit {
    let res = camera.resolution.xy;
    let ndc = vec2<f32>(
        (frag.x + camera.position_time.w) / res.x * 2.0 - 1.0,
        1.0 - (frag.y + camera.optics_min.w) / res.y * 2.0,
    );
    let dir = cam_ray_dir(ndc);
    let ro = camera.position_time.xyz;
    let id = read_visibility(vec2<u32>(frag.xy));
    var hit = empty_hit(1.0e4);
    if (id != 0u) {
        observed_intersect(&hit, observed_tris[id - 1u], ro, dir);
        return hit;
    }
    let glass = trace_glass(ro, dir, hit.t);
    if (glass.valid && glass.t < hit.t) {
        hit = glass;
    }
    let instance_count = min(section_table.count, 32u);
    for (var i = 0u; i < instance_count; i = i + 1u) {
        let instance = section_table.instances[i];
        if (instance.template_index >= section_table.template_count) {
            continue;
        }
        let section = section_table.templates[instance.template_index];
        if (section.kind == 1u
            && (section.flags & SECTION_PRIMITIVE_MASK) == SECTION_PRIMITIVE_SPHERE) {
            let candidate = trace_sphere(ro, dir, hit.t, instance.base, instance.count);
            if (candidate.valid && candidate.t < hit.t) {
                hit = candidate;
            }
        }
    }
    return hit;
}

/// A pixel whose boundary needs the secondary bounce (glass or metal). The
/// mask prepass writes the depth gate; the primary and secondary test it.
fn needs_secondary(hit: Hit) -> bool {
    if (!hit.valid) {
        return false;
    }
    if (hit.kind == 7u) {
        let sphere = spheres[hit.sphere];
        if (camera.coarse_params.w > 0.5 && sphere.medium.x > 0.0) {
            return true;
        }
        if (camera.options.z > 0.5 && clamp(sphere.medium.w, 0.0, 1.0) > 0.0) {
            return true;
        }
    }
    if (hit.kind == 9u && hit.synth < 4096u) {
        let slot = material_slot(hit.synth);
        if (slot < 256u) {
            let material = synth_materials[slot];
            if (camera.coarse_params.w > 0.5 && material.medium.x > 0.0) {
                return true;
            }
            if (camera.options.z > 0.5 && clamp(material.medium.w, 0.0, 1.0) > 0.0) {
                return true;
            }
        }
    }
    return false;
}

struct MaskOut {
    @builtin(frag_depth) depth: f32,
};

@fragment
fn fs_deferred_primary(@builtin(position) frag: vec4<f32>) -> FsOut {
    let ray = primary_ray(frag);
    return shade_primary_hit(ray.origin, ray.direction, ray.hit);
}

@fragment
fn fs_deferred(@builtin(position) frag: vec4<f32>) -> FsOut {
    let ray = primary_ray(frag);
    return shade_hit(ray.origin, ray.direction, ray.hit);
}















@fragment
fn fs_secondary_mask(@builtin(position) frag: vec4<f32>) -> MaskOut {
    let hit = mask_ray(frag);
    var out: MaskOut;
    out.depth = select(1.0, 0.5, needs_secondary(hit));
    return out;
}

struct SphereVaryings {
    @builtin(position) clip: vec4<f32>,
    @location(0) @interpolate(flat) sphere_index: u32,
}

@vertex
fn vs_sphere_gbuffer(@builtin(vertex_index) index: u32) -> SphereVaryings {
    let sphere_index = index / 6u;
    let corner = index % 6u;
    let sphere = spheres[sphere_index];
    let radius = sphere.center_radius.w * (1.0 + abs(sphere.surface.x));
    var offsets = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(1.0, -1.0),
        vec2<f32>(-1.0, 1.0),
        vec2<f32>(-1.0, 1.0),
        vec2<f32>(1.0, -1.0),
        vec2<f32>(1.0, 1.0),
    );
    let off = offsets[corner];
    let p = sphere.center_radius.xyz + cam_to_world(vec3<f32>(off.x * radius, off.y * radius, 0.0));
    let rel = p - camera.position_time.xyz;
    let view = world_to_cam(rel);
    let near = 0.05;
    let far = 100.0;
    return SphereVaryings(
        vec4<f32>(
            view.x / (camera.forward_tan.w * camera.right_aspect.w),
            view.y / camera.forward_tan.w,
            0.0,
            view.z,
        ),
        sphere_index,
    );
}
// loop timing
