//! The observed-shell visibility pass.
//!
//! One job: raster the shell, write `tri_id + 1` and the depth that owns the
//! pixel. It has no shading, material, or field code, so a material change no
//! longer invalidates this pipeline's cache.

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
    motor_params: vec4<f32>,  // x: 1 = motor-derived view, 0 = baked basis
};

/// Rotor sandwich on a Euclidean vector from the uploaded blades (same
/// formula as room.wgsl `motor_rotate`, pinned to the algebra sandwich).
fn motor_rotate(v: vec3<f32>) -> vec3<f32> {
    let c = camera.motor0.x;
    let b = vec3<f32>(camera.motor2.z, -camera.motor2.y, camera.motor2.x);
    let k = 2.0 * c * c - 1.0;
    return k * v - 2.0 * c * cross(b, v) + 2.0 * dot(b, v) * b;
}

/// Inverse rotor sandwich `R~ v R`.
fn motor_rotate_inverse(v: vec3<f32>) -> vec3<f32> {
    let c = camera.motor0.x;
    let b = vec3<f32>(camera.motor2.z, -camera.motor2.y, camera.motor2.x);
    let k = 2.0 * c * c - 1.0;
    return k * v + 2.0 * c * cross(b, v) + 2.0 * dot(b, v) * b;
}

/// World-relative vector -> camera axes (right, up, forward): motor-derived
/// when enabled, baked basis otherwise (A/B fallback, identical math).
fn world_to_cam(rel: vec3<f32>) -> vec3<f32> {
    if (camera.motor_params.x < 0.5) {
        return vec3<f32>(
            dot(rel, camera.right_aspect.xyz),
            dot(rel, camera.up_pad.xyz),
            dot(rel, camera.forward_tan.xyz),
        );
    }
    return motor_rotate_inverse(rel);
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


@group(0) @binding(0) var<uniform> camera: Camera;
@group(0) @binding(36) var<storage, read> observed_tris: array<ObservedTri>;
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
    // Observed leaf is one-sided evidence: backfaces must not write depth or
    // hide the inferred architecture behind them. Exact architecture
    // triangles (normal.w <= -4100) are two-sided.
    if (tri.normal.w > -4100.0) {
        let ray_dir = normalize(p - camera.position_time.xyz);
        if (dot(ray_dir, tri.normal.xyz) > 0.02) {
            return ObservedVaryings(vec4<f32>(2.0, 2.0, 2.0, 1.0), index / 3u);
        }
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
/// One id per pixel: the triangle the visibility pass resolved.
/// the shaded point, with the appearance law as uniforms so no channel adds a
/// shading branch.
@fragment
fn fs_gbuffer(in: ObservedVaryings) -> @location(0) u32 {
    // One id: the triangle the depth prepass resolved. Sky and implicit
    // sections never reach here.
    return in.tri_index + 1u;
}
