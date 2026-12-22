//! Closed-form GPU fracture-wave debris (`fracture_wave.wgsl`).
//!
//! Zero CPU integration loops: every shard's `(pos, quat)` is evaluated in
//! closed form from its static `ShardTemplate` and bound `WaveSeed`, the
//! current clock time, and its seed. One compute dispatch expands the shard
//! boxes into `ObservedTri` records at the dynamic triangle arena; a second
//! refits the balanced `ObservedNode` block bounds for the same range.

struct WaveSeed {
    origin_energy: vec4<f32>,   // xyz origin, w = projectile speed / energy scale
    dir_t0: vec4<f32>,          // xyz unit direction, w = t0 clock time
    material_seed: vec4<f32>,   // x material id, y seed bits, z plane (0=Z,1=X), w plane coord
    params: vec4<f32>,          // x wave speed, y gravity, z floor y, w spread override
};

struct ShardTemplate {
    rest: vec4<f32>,            // xyz rest center, w = shared contact support floor y
    half: vec4<f32>,            // xyz half extents
    params: vec4<f32>,          // x material encoded, y seed bits, z wave index
    albedo: vec4<f32>,          // rgb base albedo
};

struct ObservedTri {
    p0: vec4<f32>,
    p1: vec4<f32>,
    p2: vec4<f32>,
    normal: vec4<f32>,
    albedo: vec4<f32>,
    uv0: vec4<f32>,
    uv1: vec4<f32>,
    uv2: vec4<f32>,
    corner0: vec4<f32>,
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

struct ShardPose {
    pos: vec3<f32>,
    quat: vec4<f32>,
    emission: f32,
    moving: f32,
};

struct Aabb {
    lo: vec3<f32>,
    hi: vec3<f32>,
};

struct FractureLaw {
    radial: vec4<f32>,    // rad_u, rad_v, forward_scale, radial_scale
    motion: vec4<f32>,    // gravity_scale, drag_coeff, spin_scale, wave_speed_scale
    fracture: vec4<f32>,  // threshold_base, threshold_jitter, corner_jitter, flash
    shape: vec4<f32>,     // corner_u, corner_v, corner_w, mode (0 brick, 1 metal dent, 2 glass wedge, 3 plaster)
};

@group(0) @binding(0) var<storage, read> waves: array<WaveSeed>;
@group(0) @binding(1) var<storage, read> shards: array<ShardTemplate>;
@group(0) @binding(2) var<storage, read_write> records: array<ObservedTri>;
@group(0) @binding(3) var<storage, read_write> nodes: array<ObservedNode>;
@group(0) @binding(4) var<storage, read> node_ranges: array<vec4<u32>>;
@group(0) @binding(5) var<uniform> globals: vec4<f32>;   // clock_t, pad, pad, pad
@group(0) @binding(6) var<uniform> globals2: vec4<u32>;  // shard_count, node_count, dest_tri_base, node_base
@group(0) @binding(7) var<uniform> globals3: vec4<u32>;  // target_level, pad, pad, pad
struct ShardPoseGpu {
    pos_emission: vec4<f32>,
    quat: vec4<f32>,
};

@group(0) @binding(8) var<storage, read> laws: array<FractureLaw>;
@group(0) @binding(9) var<storage, read> poses: array<ShardPoseGpu>;

fn default_law() -> FractureLaw {
    return FractureLaw(
        vec4<f32>(0.86, 1.0, 1.0, 1.0),
        vec4<f32>(1.0, 0.20, 1.0, 1.0),
        vec4<f32>(0.94, 0.34, 0.0, 0.0),
        vec4<f32>(1.0, 1.0, 1.0, 0.0),
    );
}

fn law_for_shard(sh: ShardTemplate) -> FractureLaw {
    if (arrayLength(&laws) == 0u) {
        return default_law();
    }
    let idx = min(u32(sh.params.w), arrayLength(&laws) - 1u);
    return laws[idx];
}

fn hash_u32(x_in: u32) -> u32 {
    var x = x_in;
    x = x ^ (x >> 16u);
    x = x * 0x7feb352du;
    x = x ^ (x >> 15u);
    x = x * 0x846ca68bu;
    x = x ^ (x >> 16u);
    return x;
}

fn hash01(x: u32) -> f32 {
    return f32(hash_u32(x) & 0x00ffffffu) / 16777216.0;
}

fn quat_mul(a: vec4<f32>, b: vec4<f32>) -> vec4<f32> {
    return vec4<f32>(
        a.w * b.x + a.x * b.w + a.y * b.z - a.z * b.y,
        a.w * b.y - a.x * b.z + a.y * b.w + a.z * b.x,
        a.w * b.z + a.x * b.y - a.y * b.x + a.z * b.w,
        a.w * b.w - a.x * b.x - a.y * b.y - a.z * b.z,
    );
}

fn quat_rotate(q: vec4<f32>, v: vec3<f32>) -> vec3<f32> {
    let t = 2.0 * cross(q.xyz, v);
    return v + q.w * t + cross(q.xyz, t);
}

fn quat_axis_angle(axis: vec3<f32>, angle: f32) -> vec4<f32> {
    let len = length(axis);
    if (len < 1.0e-6 || abs(angle) < 1.0e-6) {
        return vec4<f32>(0.0, 0.0, 0.0, 1.0);
    }
    let a = axis / len;
    let s = sin(angle * 0.5);
    return vec4<f32>(a * s, cos(angle * 0.5));
}

/// Unpack wall plane bit and signed local rubble slope `(is_x, sx, sz)` from
/// `ShardTemplate.half.w`. Backwards-compatible with legacy `0.0` (Z) / `1.0` (X).
fn unpack_plane_slope(packed: f32) -> vec3<f32> {
    let bits = bitcast<u32>(packed);
    if (bits == 0u) {
        return vec3<f32>(0.0, 0.0, 0.0);
    }
    if (bits == 0x3f800000u) {
        return vec3<f32>(1.0, 0.0, 0.0);
    }
    if ((bits & 0x40000000u) == 0u) {
        return vec3<f32>(select(0.0, 1.0, packed > 0.5), 0.0, 0.0);
    }
    let is_x = f32(bits & 1u);
    var rx = i32((bits >> 1u) & 0x0fffu);
    if (rx >= 2048) { rx = rx - 4096; }
    var rz = i32((bits >> 13u) & 0x0fffu);
    if (rz >= 2048) { rz = rz - 4096; }
    return vec3<f32>(is_x, f32(rx) / 2047.0, f32(rz) / 2047.0);
}

/// Minimal rotation from `+Y` onto unit surface normal `n_s` (assumed `n_s.y > 0`).
fn quat_from_up(n_s: vec3<f32>) -> vec4<f32> {
    return normalize(vec4<f32>(n_s.z, 0.0, -n_s.x, 1.0 + n_s.y));
}

/// Natural resting orientation aligned to the local rubble support slope with
/// continuous yaw and tumble-derived cant (never flat 90°-grid pancakes).
fn rest_pose_quat(
    half: vec3<f32>,
    seed_bits: u32,
    slope_x: f32,
    slope_z: f32,
    tumble_axis: vec3<f32>,
    is_collapse: bool,
) -> vec4<f32> {
    let thin_x = half.x < half.z && half.x < half.y * 0.5;
    let thin_z = !thin_x && half.z < half.y * 0.5;
    let thin_sheet = thin_x || thin_z;
    let yaw = hash01(seed_bits ^ 0x555u) * 6.2831853;
    let q_yaw = quat_axis_angle(vec3<f32>(0.0, 1.0, 0.0), yaw);
    let flat_axis = select(vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(0.0, 0.0, 1.0), thin_x);
    let q_base = select(
        q_yaw,
        quat_mul(q_yaw, quat_axis_angle(flat_axis, 1.5707963)),
        thin_sheet,
    );
    let n_s = normalize(vec3<f32>(-slope_x, 1.0, -slope_z));
    let q_slope = quat_from_up(n_s);
    let slope_mag = length(vec2<f32>(slope_x, slope_z));
    let roughness = clamp(slope_mag * 2.0, 0.0, 1.0);
    let cant_rand = 0.45 + 0.55 * hash01(seed_bits ^ 0x717u);
    var cant = 0.0;
    if (is_collapse) {
        cant = mix(0.16, 0.56, max(roughness, 0.35)) * cant_rand;
    } else if (thin_sheet) {
        cant = roughness * 0.34 * hash01(seed_bits ^ 0x717u);
    } else if (slope_mag > 0.02) {
        cant = mix(0.06, 0.42, roughness) * cant_rand;
    }
    var h_axis = vec3<f32>(tumble_axis.x, 0.0, tumble_axis.z);
    if (dot(h_axis, h_axis) < 1.0e-5) {
        h_axis = vec3<f32>(cos(yaw + 1.1), 0.0, sin(yaw + 1.1));
    }
    let q_cant = quat_axis_angle(h_axis, cant);
    return normalize(quat_mul(quat_mul(q_slope, q_cant), q_base));
}

/// Shortest-arc quaternion blend toward `target`.
fn quat_blend_shortest(a: vec4<f32>, b_in: vec4<f32>, t: f32) -> vec4<f32> {
    let b = select(b_in, -b_in, dot(a, b_in) < 0.0);
    return normalize(mix(a, b, t));
}

/// Half-height offset along `+Y` so an oriented box rests cleanly on a plane
/// of unit normal `n_s` passing through `(pos.x, contact_y, pos.z)`.
fn oriented_support_hy(quat: vec4<f32>, half: vec3<f32>, n_s: vec3<f32>) -> f32 {
    let x = quat.x;
    let y = quat.y;
    let z = quat.z;
    let w = quat.w;
    let c0 = vec3<f32>(1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y + w * z), 2.0 * (x * z - w * y));
    let c1 = vec3<f32>(2.0 * (x * y - w * z), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z + w * x));
    let c2 = vec3<f32>(2.0 * (x * z + w * y), 2.0 * (y * z - w * x), 1.0 - 2.0 * (x * x + y * y));
    let d_plane = abs(dot(c0, n_s)) * half.x + abs(dot(c1, n_s)) * half.y + abs(dot(c2, n_s)) * half.z;
    return d_plane / max(n_s.y, 0.5);
}

/// Closed-form shard pose from `(WaveSeed, clock_t, k)`.
fn shard_pose(k: u32) -> ShardPose {
    // Authoritative 3D MatterField3D pose path: zero duplicate physics math,
    // zero settle snap (`pos_emission.w < 0.0` marks a bound rest shard).
    if (globals.y > 0.5 && k < arrayLength(&poses)) {
        let fp = poses[k];
        let moving = select(0.0, 1.0, fp.pos_emission.w >= 0.0);
        let emission = max(fp.pos_emission.w, 0.0);
        return ShardPose(fp.pos_emission.xyz, fp.quat, emission, moving);
    }
    let sh = shards[k];
    let rest = sh.rest.xyz;
    let bound_pose = ShardPose(rest, vec4<f32>(0.0, 0.0, 0.0, 1.0), 0.0, 0.0);
    if (arrayLength(&waves) == 0u) {
        return bound_pose;
    }
    let wave_index = min(u32(sh.params.z), arrayLength(&waves) - 1u);
    let wave = waves[wave_index];
    let law = law_for_shard(sh);
    let wave_speed = max(wave.params.x * law.motion.w, 0.1);
    let gravity = max(wave.params.y * law.motion.x, 0.01);
    // Base flight floor from the wave seed drives the ballistic timing and
    // horizontal drift; the per-shard shared contact support height (`rest.w`)
    // raises only the resting surface so debris stacks without pulling its
    // landing point inward toward the pile.
    let floor_y = wave.params.z;
    let contact_y = sh.rest.w;
    let spread = wave.params.w;
    let clock_t = globals.x;
    let ps = unpack_plane_slope(sh.half.w);
    let is_x = ps.x > 0.5;
    let slope_x = ps.y;
    let slope_z = ps.z;
    let n_slope = normalize(vec3<f32>(-slope_x, 1.0, -slope_z));
    let seed_bits = bitcast<u32>(sh.params.y);

    // Collapse mode: unsupported spans carry their release clock in
    // albedo.w (> 0.5); before release they rest in place, after release
    // they fall, tumble, land and settle on the floor.
    if (sh.albedo.w > 0.5) {
        let release_clock = sh.albedo.w - 1.0;
        let cage = clock_t - release_clock;
        if (cage <= 0.0) {
            return ShardPose(rest, vec4<f32>(0.0, 0.0, 0.0, 1.0), 0.0, 0.0);
        }
        let j = hash01(seed_bits ^ 0xca5cade1u);
        let lateral = select(vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(0.0, 0.0, 1.0), is_x);
        let normal = select(vec3<f32>(0.0, 0.0, 1.0), vec3<f32>(1.0, 0.0, 0.0), is_x);
        let side = (hash01(seed_bits ^ 0x91u) - 0.5) * 0.85;
        // Implicate whole-building collapse (`wave.params.w < -0.5`): bias
        // horizontal topple along the active-information guidance `-∇R`
        // (`wave.dir_t0.xz`) scaled by height above the foundation.
        let guide_on = select(0.0, 1.0, wave.params.w < -0.5);
        let h_rel = clamp((rest.y - floor_y) / 2.8, 0.15, 1.25);
        let guide = vec3<f32>(wave.dir_t0.x, 0.0, wave.dir_t0.z) * (guide_on * (0.65 + 1.55 * h_rel));
        let vel = lateral * side
            + normal * ((hash01(seed_bits ^ 0x3bu) - 0.5) * 0.22)
            + guide
            + vec3<f32>(0.0, -0.30 - 0.55 * j, 0.0);
        let thin_x = sh.half.x < sh.half.z && sh.half.x < sh.half.y * 0.5;
        let thin_z = !thin_x && sh.half.z < sh.half.y * 0.5;
        let thin_sheet = thin_x || thin_z;
        let flat_hy = select(sh.half.y, min(sh.half.x, sh.half.z), thin_sheet);
        let floor = floor_y + flat_hy;
        var t_land = 0.0;
        if (rest.y > floor) {
            let disc = max(vel.y * vel.y + 2.0 * gravity * (rest.y - floor), 0.0);
            t_land = max((vel.y + sqrt(disc)) / gravity, 0.0);
        }
        let tf = min(cage, t_land);
        let drag_c = law.motion.y;
        let drag = select(tf, (1.0 - exp(-drag_c * tf)) / max(drag_c, 1.0e-4), drag_c > 1.0e-4);
        var pos = vec3<f32>(
            rest.x + vel.x * drag,
            rest.y + vel.y * tf - 0.5 * gravity * tf * tf,
            rest.z + vel.z * drag,
        );
        pos.y = max(pos.y, contact_y + flat_hy);
        let spin_scale = law.motion.z;
        var axis = vec3<f32>(
            hash01(seed_bits ^ 0x11u) - 0.5,
            (hash01(seed_bits ^ 0x47u) - 0.5) * 0.6,
            hash01(seed_bits ^ 0x83u) - 0.5,
        );
        if (dot(axis, axis) < 1.0e-6) {
            axis = vec3<f32>(0.0, 0.0, 1.0);
        }
        let spin = (2.2 + 4.6 * j) * spin_scale;
        var quat = quat_axis_angle(axis, spin * tf);
        if (cage > t_land) {
            let ts = cage - t_land;
            let blend = smoothstep(0.0, 0.35, ts);
            let q_rest = rest_pose_quat(sh.half.xyz, seed_bits, slope_x, slope_z, axis, true);
            quat = quat_blend_shortest(quat, q_rest, blend);
            let rest_hy = oriented_support_hy(q_rest, sh.half.xyz, n_slope);
            pos.y = max(pos.y, contact_y + mix(flat_hy, rest_hy, blend));
        }
        let flash = law.fracture.w * exp(-cage * 2.5);
        let emission = max(0.14 * clamp(1.0 - cage * 2.8, 0.0, 1.0), flash);
        return ShardPose(pos, quat, emission, 1.0);
    }

    // Kicked-rubble mode: albedo.w < -0.5 carries -kick_clock - 1.5; settled
    // rubble unfolds from its rest pose with an upward scatter impulse.
    if (sh.albedo.w < -0.5) {
        let release_clock = -sh.albedo.w - 1.5;
        let cage = clock_t - release_clock;
        if (cage <= 0.0) {
            return ShardPose(rest, vec4<f32>(0.0, 0.0, 0.0, 1.0), 0.0, 0.0);
        }
        let j = hash01(seed_bits ^ 0x4b1c4b1cu);
        let lateral = select(vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(0.0, 0.0, 1.0), is_x);
        let normal = select(vec3<f32>(0.0, 0.0, 1.0), vec3<f32>(1.0, 0.0, 0.0), is_x);
        let side = (hash01(seed_bits ^ 0x9bu) - 0.5) * 1.8;
        let vel = lateral * side
            + normal * ((hash01(seed_bits ^ 0x37u) - 0.5) * 1.2)
            + vec3<f32>(0.0, 1.45 + 1.35 * j, 0.0);
        let floor = contact_y + sh.half.y;
        let start_h = max(rest.y - floor, 0.0);
        let disc = max(vel.y * vel.y + 2.0 * gravity * start_h, 0.0);
        let t_land = max((vel.y + sqrt(disc)) / gravity, 0.0);
        let tf = min(cage, t_land);
        let drag_c = law.motion.y;
        let drag = select(tf, (1.0 - exp(-drag_c * tf)) / max(drag_c, 1.0e-4), drag_c > 1.0e-4);
        var pos = vec3<f32>(
            rest.x + vel.x * drag,
            rest.y + vel.y * tf - 0.5 * gravity * tf * tf,
            rest.z + vel.z * drag,
        );
        pos.y = max(pos.y, floor);
        var axis = vec3<f32>(
            hash01(seed_bits ^ 0x23u) - 0.5,
            (hash01(seed_bits ^ 0x61u) - 0.5) * 0.5,
            hash01(seed_bits ^ 0xa7u) - 0.5,
        );
        if (dot(axis, axis) < 1.0e-6) {
            axis = vec3<f32>(1.0, 0.0, 0.0);
        }
        let spin = (4.0 + 5.0 * j) * law.motion.z;
        var quat = quat_axis_angle(axis, spin * tf);
        if (cage > t_land) {
            let ts = cage - t_land;
            let blend = smoothstep(0.0, 0.35, ts);
            let q_rest = rest_pose_quat(sh.half.xyz, seed_bits, slope_x, slope_z, axis, false);
            quat = quat_blend_shortest(quat, q_rest, blend);
            let rest_hy = oriented_support_hy(q_rest, sh.half.xyz, n_slope);
            pos.y = max(pos.y, contact_y + mix(sh.half.y, rest_hy, blend));
        }
        let flash = law.fracture.w * exp(-cage * 2.5);
        let emission = max(0.42 * clamp(1.0 - cage * 2.8, 0.0, 1.0), flash);
        return ShardPose(pos, quat, emission, 1.0);
    }

    let u_rest = select(rest.x, rest.z, is_x);
    let u_origin = select(wave.origin_energy.x, wave.origin_energy.z, is_x);
    let rx = u_rest - u_origin;
    let ry = rest.y - wave.origin_energy.y;
    let aniso_r = sqrt((rx * law.radial.x) * (rx * law.radial.x) + (ry * law.radial.y) * (ry * law.radial.y));

    let wave_seed = bitcast<u32>(wave.material_seed.y);
    let j = hash01(seed_bits ^ wave_seed);
    let threshold_r = select(law.fracture.x + law.fracture.y * j, spread, spread > 0.5);

    let total_age = max(clock_t - wave.dir_t0.w, 0.0);
    let front = total_age * wave_speed;
    let band = abs(aniso_r - front);
    var glow = 0.0;
    if (band < 0.36 && total_age < 0.42) {
        let bw = 1.0 - band / 0.36;
        glow = bw * bw * (1.0 - total_age / 0.42) * 0.55;
    }

    let delay = aniso_r / wave_speed;
    let age = clock_t - wave.dir_t0.w - delay;
    let mode = law.shape.w;
    if (aniso_r > threshold_r || age <= 0.0) {
        // Glass outer ring retains a crisp static radial hairline glow right
        // as the fracture front passes, then rests intact inside the frame.
        return ShardPose(rest, vec4<f32>(0.0, 0.0, 0.0, 1.0), glow, 0.0);
    }

    let rlen = max(sqrt(rx * rx + ry * ry), 0.08);
    let ux = rx / rlen;
    let uy = ry / rlen;
    let core_w = pow(clamp(1.0 - aniso_r / threshold_r, 0.0, 1.0), 0.85);
    let u_dir = select(vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(0.0, 0.0, 1.0), is_x);
    let n_dir = select(vec3<f32>(0.0, 0.0, 1.0), vec3<f32>(1.0, 0.0, 0.0), is_x);
    let n_speed = dot(wave.dir_t0.xyz, n_dir);
    let n_sign = select(1.0, -1.0, n_speed < 0.0);

    // Mode 1: Ductile sheet metal plastic dent + curled petal rim.
    // The outer plastic zone stays attached and caves inward along the shot
    // direction while tilting toward the impact core — only the inner core
    // punches through into tumbling curled steel petals.
    if (mode > 0.5 && mode < 1.5 && aniso_r > threshold_r * 0.42) {
        let dent_ramp = smoothstep(0.0, 0.24, age);
        // Smooth concave dent: depth follows the radial core profile while
        // each shard tilts only slightly, keeping the sheet visually
        // continuous instead of scattering into gapped tiles.
        let dent_depth = 0.22 * core_w * dent_ramp;
        let pos = rest + n_dir * (n_sign * dent_depth);
        let hinge_axis = normalize(vec3<f32>(0.0, 1.0, 0.0) * (-ux) + u_dir * uy + vec3<f32>(1.0e-5, 0.0, 0.0));
        let curl = 0.0;
        let quat = quat_axis_angle(hinge_axis, curl);
        let flash = 0.10 * exp(-age * 4.0) * core_w;
        return ShardPose(pos, quat, max(glow * 0.35, flash), 1.0);
    }

    // Mode 2: Framed radial glass shatter — outer rim stays cracked & slightly
    // canted inside the window frame with gleaming edges while inner wedges
    // blast outward spinning.
    if (mode > 1.5 && mode < 2.5 && aniso_r > threshold_r * 0.72) {
        let settle = smoothstep(0.0, 0.18, age);
        let shift = (hash01(seed_bits ^ 0x71u) - 0.5) * 0.06 * settle;
        let pos = rest + n_dir * (n_sign * shift);
        let crack_axis = normalize(u_dir * (-uy) + vec3<f32>(0.0, 1.0, 0.0) * ux + vec3<f32>(1.0e-5, 0.0, 0.0));
        let tilt = (0.04 + 0.12 * hash01(seed_bits ^ 0x33u)) * settle * n_sign;
        let quat = quat_axis_angle(crack_axis, tilt);
        let flash = law.fracture.w * exp(-age * 3.0) * 0.65;
        return ShardPose(pos, quat, max(glow * 0.7, flash), 1.0);
    }

    let back_spill = aniso_r > 0.46 && j > 0.56;
    let z_sign = select(1.0, -1.0, back_spill);
    let shot_scale = clamp(wave.origin_energy.w / 17.0, 0.6, 1.8);
    let thru = select(
        (2.2 + 5.8 * core_w + 1.4 * j) * shot_scale,
        (1.1 + 1.5 * j) * shot_scale,
        back_spill,
    ) * law.radial.z;
    let radial = (1.0 + 2.4 * core_w) * (0.65 + 0.7 * j) * shot_scale * law.radial.w;

    let forward = wave.dir_t0.xyz * thru * z_sign;
    let vel = forward
        + u_dir * (ux * radial)
        + vec3<f32>(0.0, uy * radial * 0.72 + 0.65 + 1.2 * core_w, 0.0);

    let spin_scale = law.motion.z;
    let tscale = (2.6 + 5.2 * core_w) * shot_scale * spin_scale;
    let omega = vec3<f32>(
        ry * n_sign * z_sign * tscale + (hash01(seed_bits ^ 0x31u) - 0.5) * 3.8 * spin_scale,
        -rx * n_sign * z_sign * tscale + (hash01(seed_bits ^ 0x73u) - 0.5) * 3.8 * spin_scale,
        (rx * uy - ry * ux) * 1.4 * spin_scale + (hash01(seed_bits ^ 0xa9u) - 0.5) * 3.0 * spin_scale,
    );

    let thin_x_w = sh.half.x < sh.half.z && sh.half.x < sh.half.y * 0.5;
    let thin_z_w = !thin_x_w && sh.half.z < sh.half.y * 0.5;
    let thin_sheet_w = thin_x_w || thin_z_w;
    let flat_hy_w = select(sh.half.y, min(sh.half.x, sh.half.z), thin_sheet_w);
    let floor = floor_y + flat_hy_w;
    var t_land = 0.0;
    if (rest.y > floor) {
        let disc = max(vel.y * vel.y + 2.0 * gravity * (rest.y - floor), 0.0);
        t_land = max((vel.y + sqrt(disc)) / gravity, 0.0);
    }
    let tf = min(age, t_land);
    // Closed-form exponential drag for horizontal velocity; law.motion.y is the
    // material drag coefficient (0 uses the linear limit).
    let drag_c = law.motion.y;
    let drag = select(tf, (1.0 - exp(-drag_c * tf)) / drag_c, drag_c > 1.0e-4);
    var pos = vec3<f32>(rest.x + vel.x * drag, rest.y + vel.y * tf - 0.5 * gravity * tf * tf, rest.z + vel.z * drag);
    pos.y = max(pos.y, contact_y + flat_hy_w);

    let wlen = length(omega);
    var quat = quat_axis_angle(omega, wlen * tf);
    if (age > t_land) {
        let ts = age - t_land;
        let blend = smoothstep(0.0, 0.35, ts);
        let q_rest = rest_pose_quat(sh.half.xyz, seed_bits, slope_x, slope_z, omega, false);
        quat = quat_blend_shortest(quat, q_rest, blend);
        let rest_hy = oriented_support_hy(q_rest, sh.half.xyz, n_slope);
        pos.y = max(pos.y, contact_y + mix(flat_hy_w, rest_hy, blend));
    }
    let flash = law.fracture.w * exp(-age * 2.5);
    let emission = max(glow, max(0.14 * clamp(1.0 - age * 2.8, 0.0, 1.0), flash));
    return ShardPose(pos, quat, emission, 1.0);
}

fn shard_aabb(k: u32) -> Aabb {
    let p = shard_pose(k);
    let sh = shards[k];
    let law = law_for_shard(sh);
    let is_x = unpack_plane_slope(sh.half.w).x > 0.5;
    // Released shards bend to the cleavage law's shape; bound shards stay at
    // their rest box.
    var h = sh.half.xyz;
    if (p.moving > 0.5) {
        let su = abs(law.shape.x);
        let sv = abs(law.shape.y);
        let sw = abs(law.shape.z);
        h = vec3<f32>(
            sh.half.x * select(su, sw, is_x),
            sh.half.y * sv,
            sh.half.z * select(sw, su, is_x),
        );
    }
    let q = p.quat;
    let x = q.x;
    let y = q.y;
    let z = q.z;
    let w = q.w;
    let c0 = vec3<f32>(1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y + w * z), 2.0 * (x * z - w * y));
    let c1 = vec3<f32>(2.0 * (x * y - w * z), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z + w * x));
    let c2 = vec3<f32>(2.0 * (x * z + w * y), 2.0 * (y * z - w * x), 1.0 - 2.0 * (x * x + y * y));
    let ext = abs(c0) * h.x + abs(c1) * h.y + abs(c2) * h.z;
    return Aabb(p.pos - ext, p.pos + ext);
}

/// Box corner order matching CPU `dynamic_piece()`:
/// 0(-,-,-), 1(+,-,-), 2(+,+,-), 3(-,+,-), 4(-,-,+), 5(+,-,+), 6(+,+,+), 7(-,+,+).
fn box_corner(i: u32, h: vec3<f32>) -> vec3<f32> {
    if (i == 0u) { return vec3<f32>(-h.x, -h.y, -h.z); }
    if (i == 1u) { return vec3<f32>(h.x, -h.y, -h.z); }
    if (i == 2u) { return vec3<f32>(h.x, h.y, -h.z); }
    if (i == 3u) { return vec3<f32>(-h.x, h.y, -h.z); }
    if (i == 4u) { return vec3<f32>(-h.x, -h.y, h.z); }
    if (i == 5u) { return vec3<f32>(h.x, -h.y, h.z); }
    if (i == 6u) { return vec3<f32>(h.x, h.y, h.z); }
    return vec3<f32>(-h.x, h.y, h.z);
}

/// Shaped, optionally jagged corner for a released shard under its cleavage
/// law: anisotropy/splinter scaling along the wall axes plus deterministic
/// corner jitter (concrete chunks, drywall flakes, glass shards).
fn box_corner_law(
    i: u32,
    h: vec3<f32>,
    law: FractureLaw,
    is_x: bool,
    seed_bits: u32,
    radial_uv: vec2<f32>,
) -> vec3<f32> {
    let c = box_corner(i, h);
    var u = select(c.x, c.z, is_x) * law.shape.x;
    var v = c.y * law.shape.y;
    var w = select(c.z, c.x, is_x) * law.shape.z;
    let mode = law.shape.w;
    let j = law.fracture.z;
    let ju = 1.0 - j * hash01(seed_bits ^ (i * 0x9e3779b9u) ^ 0x11u);
    let jv = 1.0 - j * hash01(seed_bits ^ (i * 0x85ebca6bu) ^ 0x37u);
    let jw = 1.0 - j * hash01(seed_bits ^ (i * 0xc2b2ae35u) ^ 0x59u);
    var uj = u * ju;
    var vj = v * jv;
    let wj = w * jw;
    // Mode 2: radial angular glass wedge — taper the corner pointing back
    // toward the impact locus so shards become sharp glass daggers, not cards.
    if (mode > 1.5 && mode < 2.5) {
        let rlen = max(length(radial_uv), 1.0e-4);
        let rdir = radial_uv / rlen;
        let tdir = vec2<f32>(-rdir.y, rdir.x);
        let pu = dot(vec2<f32>(uj, vj), rdir);
        let pv = dot(vec2<f32>(uj, vj), tdir);
        let inner = select(0.0, 1.0, pu < 0.0);
        let taper = mix(1.0, 0.22 + 0.18 * hash01(seed_bits ^ 0x91e1u), inner);
        let skew = (hash01(seed_bits ^ 0x4711u) - 0.5) * 0.45 * abs(pu);
        let puv = rdir * pu + tdir * (pv * taper + skew);
        uj = puv.x;
        vj = puv.y;
    }
    return select(vec3<f32>(uj, vj, wj), vec3<f32>(wj, vj, uj), is_x);
}

fn face_corners(face: u32) -> vec4<u32> {
    if (face == 0u) { return vec4<u32>(0u, 3u, 2u, 1u); }
    if (face == 1u) { return vec4<u32>(4u, 5u, 6u, 7u); }
    if (face == 2u) { return vec4<u32>(0u, 4u, 7u, 3u); }
    if (face == 3u) { return vec4<u32>(1u, 2u, 6u, 5u); }
    if (face == 4u) { return vec4<u32>(3u, 7u, 6u, 2u); }
    return vec4<u32>(0u, 1u, 5u, 4u);
}

/// Returns (axis, sign, shade) for the face.
fn face_form(face: u32) -> vec3<f32> {
    if (face == 0u) { return vec3<f32>(2.0, -1.0, 1.00); }
    if (face == 1u) { return vec3<f32>(2.0, 1.0, 0.96); }
    if (face == 2u) { return vec3<f32>(0.0, -1.0, 0.84); }
    if (face == 3u) { return vec3<f32>(0.0, 1.0, 0.84); }
    if (face == 4u) { return vec3<f32>(1.0, 1.0, 0.92); }
    return vec3<f32>(1.0, -1.0, 0.72);
}

@compute @workgroup_size(64)
fn expand_fracture_shards(@builtin(global_invocation_id) gid: vec3<u32>) {
    let shard_count = globals2.x;
    let tri_count = shard_count * 12u;
    if (gid.x >= tri_count) {
        return;
    }
    let k = gid.x / 12u;
    let tri_idx = gid.x % 12u;
    let pos = shard_pose(k);
    let sh = shards[k];
    let face = tri_idx / 2u;
    let sub = tri_idx % 2u;
    let ix = face_corners(face);
    var a = ix.x;
    var b = ix.y;
    var c = ix.z;
    if (sub != 0u) {
        b = ix.z;
        c = ix.w;
    }
    let h = sh.half.xyz;
    let law = law_for_shard(sh);
    let is_x = unpack_plane_slope(sh.half.w).x > 0.5;
    let seed_bits = bitcast<u32>(sh.params.y);
    let released = pos.moving > 0.5;
    // The two wall-facing box faces keep the exterior material; the four
    // lateral faces are fresh fracture cuts (rest-anchored bit corner0.w = 3).
    let fresh_cut = select(face >= 2u, face < 2u || face >= 4u, is_x);
    let anchor_w = select(2.0, 3.0, fresh_cut);
    var la = box_corner(a, h);
    var lb = box_corner(b, h);
    var lc = box_corner(c, h);
    if (released) {
        var radial_uv = vec2<f32>(1.0, 0.0);
        if (arrayLength(&waves) > 0u) {
            let wi = min(u32(sh.params.z), arrayLength(&waves) - 1u);
            let wv = waves[wi];
            let du = select(sh.rest.x - wv.origin_energy.x, sh.rest.z - wv.origin_energy.z, is_x);
            radial_uv = vec2<f32>(du, sh.rest.y - wv.origin_energy.y);
        }
        la = box_corner_law(a, h, law, is_x, seed_bits, radial_uv);
        lb = box_corner_law(b, h, law, is_x, seed_bits, radial_uv);
        lc = box_corner_law(c, h, law, is_x, seed_bits, radial_uv);
    }
    let wa = pos.pos + quat_rotate(pos.quat, la);
    let wb = pos.pos + quat_rotate(pos.quat, lb);
    let wc = pos.pos + quat_rotate(pos.quat, lc);
    let ff = face_form(face);
    var local_n = vec3<f32>(0.0);
    if (ff.x < 0.5) {
        local_n = vec3<f32>(ff.y, 0.0, 0.0);
    } else if (ff.x < 1.5) {
        local_n = vec3<f32>(0.0, ff.y, 0.0);
    } else {
        local_n = vec3<f32>(0.0, 0.0, ff.y);
    }
    let wn = quat_rotate(pos.quat, local_n);
    let ra = sh.rest.xyz + la;
    let rb = sh.rest.xyz + lb;
    let rc = sh.rest.xyz + lc;
    let col = sh.albedo.rgb * ff.z;
    let dest = globals2.z + gid.x;
    records[dest] = ObservedTri(
        vec4<f32>(wa, 0.0),
        vec4<f32>(wb, 0.0),
        vec4<f32>(wc, -1.0),
        vec4<f32>(wn, sh.params.x),
        vec4<f32>(col, pos.emission),
        vec4<f32>(0.0, 0.0, 0.0, 0.0),
        vec4<f32>(0.0, 0.0, 0.0, 0.0),
        vec4<f32>(0.0, 0.0, 0.0, 0.0),
        vec4<f32>(ra, anchor_w),
        vec4<f32>(rb, 0.0),
        vec4<f32>(rc, 0.0),
    );
}

@compute @workgroup_size(64)
fn refit_fracture_leaves(@builtin(global_invocation_id) gid: vec3<u32>) {
    let idx = gid.x;
    if (idx >= globals2.y) {
        return;
    }
    let range = node_ranges[idx];
    if (range.z != 0u) {
        return;
    }
    var lo = vec3<f32>(1.0e30);
    var hi = vec3<f32>(-1.0e30);
    let end = min(range.y, globals2.x);
    for (var s = range.x; s < end; s = s + 1u) {
        let box = shard_aabb(s);
        lo = min(lo, box.lo);
        hi = max(hi, box.hi);
    }
    let node_index = globals2.w + idx;
    var node = nodes[node_index];
    node.min = vec4<f32>(lo, 0.0);
    node.max = vec4<f32>(hi, 0.0);
    nodes[node_index] = node;
}

@compute @workgroup_size(64)
fn refit_fracture_level(@builtin(global_invocation_id) gid: vec3<u32>) {
    let idx = gid.x;
    if (idx >= globals2.y) {
        return;
    }
    let range = node_ranges[idx];
    if (range.z != globals3.x) {
        return;
    }
    let node_index = globals2.w + idx;
    var node = nodes[node_index];
    let left = nodes[node.first];
    let right = nodes[node.right];
    node.min = min(left.min, right.min);
    node.max = max(left.max, right.max);
    nodes[node_index] = node;
}
