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
    rest: vec4<f32>,            // xyz rest center, w style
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

@group(0) @binding(0) var<storage, read> waves: array<WaveSeed>;
@group(0) @binding(1) var<storage, read> shards: array<ShardTemplate>;
@group(0) @binding(2) var<storage, read_write> records: array<ObservedTri>;
@group(0) @binding(3) var<storage, read_write> nodes: array<ObservedNode>;
@group(0) @binding(4) var<storage, read> node_ranges: array<vec4<u32>>;
@group(0) @binding(5) var<uniform> globals: vec4<f32>;   // clock_t, pad, pad, pad
@group(0) @binding(6) var<uniform> globals2: vec4<u32>;  // shard_count, node_count, dest_tri_base, node_base
@group(0) @binding(7) var<uniform> globals3: vec4<u32>;  // target_level, pad, pad, pad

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

/// Closed-form shard pose from `(WaveSeed, clock_t, k)`.
fn shard_pose(k: u32) -> ShardPose {
    let sh = shards[k];
    let rest = sh.rest.xyz;
    let bound_pose = ShardPose(rest, vec4<f32>(0.0, 0.0, 0.0, 1.0), 0.0, 0.0);
    if (arrayLength(&waves) == 0u) {
        return bound_pose;
    }
    let wave_index = min(u32(sh.params.z), arrayLength(&waves) - 1u);
    let wave = waves[wave_index];
    let wave_speed = max(wave.params.x, 0.1);
    let gravity = max(wave.params.y, 0.1);
    let floor_y = wave.params.z;
    let spread = wave.params.w;
    let clock_t = globals.x;

    let plane_kind = wave.material_seed.z;
    let is_x = plane_kind > 0.5;
    let u_rest = select(rest.x, rest.z, is_x);
    let u_origin = select(wave.origin_energy.x, wave.origin_energy.z, is_x);
    let rx = u_rest - u_origin;
    let ry = rest.y - wave.origin_energy.y;
    let aniso_r = sqrt((rx * 0.86) * (rx * 0.86) + ry * ry);

    let seed_bits = bitcast<u32>(sh.params.y);
    let wave_seed = bitcast<u32>(wave.material_seed.y);
    let j = hash01(seed_bits ^ wave_seed);
    let threshold_r = select(0.94 + 0.34 * j, spread, spread > 0.5);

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
    if (aniso_r > threshold_r || age <= 0.0) {
        return ShardPose(rest, vec4<f32>(0.0, 0.0, 0.0, 1.0), glow, 0.0);
    }

    let rlen = max(sqrt(rx * rx + ry * ry), 0.08);
    let ux = rx / rlen;
    let uy = ry / rlen;
    let core_w = pow(clamp(1.0 - aniso_r / threshold_r, 0.0, 1.0), 0.85);
    let back_spill = aniso_r > 0.46 && j > 0.56;
    let z_sign = select(1.0, -1.0, back_spill);
    let shot_scale = clamp(wave.origin_energy.w / 17.0, 0.6, 1.8);
    let thru = select(
        (2.2 + 5.8 * core_w + 1.4 * j) * shot_scale,
        (1.1 + 1.5 * j) * shot_scale,
        back_spill,
    );
    let radial = (1.0 + 2.4 * core_w) * (0.65 + 0.7 * j) * shot_scale;

    let u_dir = select(vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(0.0, 0.0, 1.0), is_x);
    let n_dir = select(vec3<f32>(0.0, 0.0, 1.0), vec3<f32>(1.0, 0.0, 0.0), is_x);
    let n_speed = dot(wave.dir_t0.xyz, n_dir);
    let n_sign = select(1.0, -1.0, n_speed < 0.0);
    let forward = wave.dir_t0.xyz * thru * z_sign;
    let vel = forward
        + u_dir * (ux * radial)
        + vec3<f32>(0.0, uy * radial * 0.72 + 0.65 + 1.2 * core_w, 0.0);

    let tscale = (2.6 + 5.2 * core_w) * shot_scale;
    let omega = vec3<f32>(
        ry * n_sign * z_sign * tscale + (hash01(seed_bits ^ 0x31u) - 0.5) * 3.8,
        -rx * n_sign * z_sign * tscale + (hash01(seed_bits ^ 0x73u) - 0.5) * 3.8,
        (rx * uy - ry * ux) * 1.4 + (hash01(seed_bits ^ 0xa9u) - 0.5) * 3.0,
    );

    let floor = floor_y + sh.half.y;
    var t_land = 0.0;
    if (rest.y > floor) {
        let disc = max(vel.y * vel.y + 2.0 * gravity * (rest.y - floor), 0.0);
        t_land = max((vel.y + sqrt(disc)) / gravity, 0.0);
    }
    let tf = min(age, t_land);
    // Closed-form exponential drag for horizontal velocity (0.20 /s).
    let drag = (1.0 - exp(-0.20 * tf)) / 0.20;
    var pos = vec3<f32>(rest.x + vel.x * drag, rest.y + vel.y * tf - 0.5 * gravity * tf * tf, rest.z + vel.z * drag);
    pos.y = max(pos.y, floor);

    let wlen = length(omega);
    var quat = quat_axis_angle(omega, wlen * tf);
    if (age > t_land) {
        let ts = age - t_land;
        let blend = smoothstep(0.0, 0.35, ts);
        let yaw = hash01(seed_bits ^ 0x555u) * 6.2831853;
        let q_flat = quat_axis_angle(vec3<f32>(0.0, 1.0, 0.0), yaw);
        quat = normalize(mix(quat, q_flat, blend));
    }
    let emission = max(glow, 0.42 * clamp(1.0 - age * 2.8, 0.0, 1.0));
    return ShardPose(pos, quat, emission, 1.0);
}

fn shard_aabb(k: u32) -> Aabb {
    let p = shard_pose(k);
    let h = shards[k].half.xyz;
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
    let la = box_corner(a, h);
    let lb = box_corner(b, h);
    let lc = box_corner(c, h);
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
        vec4<f32>(ra, 2.0),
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
