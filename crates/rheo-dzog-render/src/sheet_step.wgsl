// One field sheet section: a supported boundary with in-plane and transverse
// displacement. The state is a real (position, velocity) pair on the same
// frame and clock as the field. It is not the complex matter field; it is the
// sheet projection of the same process.

struct SheetParams {
    dims: vec4<u32>,    // width, height, pinned row, unused
    source: vec4<f32>,  // hit x, hit y, in-plane dir x, in-plane dir y
    source2: vec4<f32>, // normal dir, radius, strength, punch radius
    law: vec4<f32>,      // warp stiffness, weft stiffness, bending, damping
    rest: vec4<f32>,     // sag, fold gain, dt, density
    material: vec4<f32>, // hem mass fraction, shear coupling, yield, unused
    source3: vec4<f32>,  // tear segment a.x,a.y,b.x,b.y in grid units
    support: vec4<f32>,  // roof clamp gain, clamp width, unused, unused
    elastic: vec4<f32>,  // transverse tension x, tension y, bend, gravity
};

@group(0) @binding(0) var<uniform> params: SheetParams;
@group(0) @binding(1) var<storage, read_write> sheet_pos: array<vec3<f32>>;
@group(0) @binding(2) var<storage, read_write> sheet_vel: array<vec3<f32>>;
@group(0) @binding(3) var<storage, read_write> sheet_accel: array<vec3<f32>>;
@group(0) @binding(4) var<storage, read_write> sheet_hole: array<u32>;
@group(0) @binding(5) var sheet_state: texture_storage_2d<rgba16float, write>;
@group(0) @binding(6) var<storage, read_write> sheet_damage: array<f32>;

fn index_of(x: u32, y: u32) -> u32 {
    return y * params.dims.x + x;
}

fn in_range(x: i32, y: i32) -> bool {
    return x >= 0 && y >= 0 && x < i32(params.dims.x) && y < i32(params.dims.y);
}

fn supported(x: i32, y: i32) -> bool {
    if (!in_range(x, y)) {
        return false;
    }
    if (u32(y) == params.dims.z) {
        return false;
    }
    return sheet_hole[index_of(u32(x), u32(y))] == 0u;
}

fn neighbour(x: u32, y: u32, dx: i32, dy: i32, center: vec3<f32>) -> vec3<f32> {
    let nx = i32(x) + dx;
    let ny = i32(y) + dy;
    if (!in_range(nx, ny)) {
        return center;
    }
    if (u32(ny) == params.dims.z || sheet_hole[index_of(u32(nx), u32(ny))] != 0u) {
        return center;
    }
    return sheet_pos[index_of(u32(nx), u32(ny))];
}

fn mass_at(x: u32, y: u32) -> f32 {
    let v = f32(y) / max(f32(params.dims.y - 1u), 1.0);
    return params.rest.w * (1.0 + params.material.x * (1.0 - v));
}

fn rest_shape(x: u32, y: u32) -> vec3<f32> {
    let u = f32(x) / max(f32(params.dims.x - 1u), 1.0);
    let v = f32(y) / max(f32(params.dims.y - 1u), 1.0);
    let sag = params.rest.x;
    return vec3<f32>(
        0.0,
        -0.35 * sag * (1.0 - v),
        0.55 * sag * sin(3.14159265 * u) * (1.0 - v),
    );
}

fn hash_scalar(value: f32) -> f32 {
    return fract(sin(value * 12.9898 + 78.233) * 43758.5453);
}

fn segment_distance_2d(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let dx = bx - ax;
    let dy = by - ay;
    let length_sq = max(dx * dx + dy * dy, 1.0e-8);
    let t = clamp(((px - ax) * dx + (py - ay) * dy) / length_sq, 0.0, 1.0);
    let qx = ax + dx * t;
    let qy = ay + dy * t;
    return sqrt((px - qx) * (px - qx) + (py - qy) * (py - qy));
}

fn punch_mask(x: u32, y: u32) -> bool {
    // The seed is the arrow shaft's projected segment and its real radius.
    let distance = segment_distance_2d(
        f32(x),
        f32(y),
        params.source3.x,
        params.source3.y,
        params.source3.z,
        params.source3.w,
    );
    return distance <= params.source2.w;
}

@compute @workgroup_size(8, 8, 1)
fn sheet_acc(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= params.dims.x || id.y >= params.dims.y) {
        return;
    }
    let index = index_of(id.x, id.y);
    if (params.source2.w > 0.0 && punch_mask(id.x, id.y)) {
        sheet_hole[index] = 1u;
        sheet_pos[index] = vec3<f32>(0.0);
        sheet_vel[index] = vec3<f32>(0.0);
        sheet_accel[index] = vec3<f32>(0.0);
        return;
    }
    if (!supported(i32(id.x), i32(id.y))) {
        sheet_accel[index] = vec3<f32>(0.0);
        return;
    }
    let center = sheet_pos[index];
    let left = neighbour(id.x, id.y, -1, 0, center);
    let right = neighbour(id.x, id.y, 1, 0, center);
    let up = neighbour(id.x, id.y, 0, -1, center);
    let down = neighbour(id.x, id.y, 0, 1, center);
    let laplacian = left + right + up + down - 4.0 * center;
    // A rim yields when the local strain exceeds the material's yield. The
    // arrow seeds the hole; the material grows the tear along the weave.
    let left_x = select(0u, id.x - 1u, id.x > 0u);
    let right_x = min(id.x + 1u, params.dims.x - 1u);
    let up_y = select(0u, id.y - 1u, id.y > 0u);
    let down_y = min(id.y + 1u, params.dims.y - 1u);
    let at_rim = sheet_hole[index_of(left_x, id.y)] != 0u
        || sheet_hole[index_of(right_x, id.y)] != 0u
        || sheet_hole[index_of(id.x, up_y)] != 0u
        || sheet_hole[index_of(id.x, down_y)] != 0u;
    // Material heterogeneity: the local yield varies cell to cell, so the
    // rip does not run as a straight artificial line.
    let local_yield = params.material.z
        * (0.7 + 0.6 * hash_scalar(f32(index) * 0.731 + 0.17));
    let strain = length(laplacian);
    if (at_rim && strain > local_yield) {
        // Cohesive damage: the bond accumulates damage at yield, softens the
        // rim, and only breaks at full damage. No instantaneous deletion.
        let damage = sheet_damage[index]
            + (strain - local_yield) / max(params.material.w, 1.0e-4) * params.rest.z;
        if (damage >= 1.0) {
            sheet_damage[index] = 1.0;
            sheet_hole[index] = 1u;
            sheet_pos[index] = vec3<f32>(0.0);
            sheet_vel[index] = vec3<f32>(0.0);
            sheet_accel[index] = vec3<f32>(0.0);
            return;
        }
        sheet_damage[index] = damage;
    }
    let rest = rest_shape(id.x, id.y);
    // The roof attachment is a material clamp: stiffness rises toward the
    // pinned edge instead of only zeroing row zero.
    let v = f32(id.y) / max(f32(params.dims.y - 1u), 1.0);
    let support_clamp = 1.0 + params.support.x
        * exp(-v / max(params.support.y, 1.0e-4));
    let restore = vec3<f32>(
        params.law.x * 0.22,
        params.law.y * 0.22,
        params.law.z * 0.22,
    );
    let damage = clamp(sheet_damage[index], 0.0, 1.0);
    let softening = 1.0 - 0.9 * damage;
    // In-plane: a stiff membrane with gravity. The sheet swings as a whole.
    var acceleration = vec3<f32>(
        params.law.x * laplacian.x,
        params.law.y * laplacian.y,
        0.0,
    ) * support_clamp - params.law.w * sheet_vel[index]
        - restore * (center - rest) * support_clamp;
    // Shear is the off-diagonal elastic tensor term.
    if (abs(params.material.y) > 1.0e-6) {
        let up_left = neighbour(id.x, id.y, -1, -1, center);
        let up_right = neighbour(id.x, id.y, 1, -1, center);
        let down_left = neighbour(id.x, id.y, -1, 1, center);
        let down_right = neighbour(id.x, id.y, 1, 1, center);
        let cross = (up_right + down_left - up_left - down_right) * 0.25;
        acceleration.x += params.material.y * cross.x;
        acceleration.y += params.material.y * cross.y;
    }
    // Transverse: anisotropic tension and low bending. A hanging cloth is
    // taut along the hang (y) and slack across (x); the disturbance travels
    // and folds along the hang, not as an isotropic pool ripple.
    let w0 = center.z;
    let lap_x = left.z + right.z - 2.0 * w0;
    let lap_y = up.z + down.z - 2.0 * w0;
    let left2 = neighbour(id.x, id.y, -2, 0, center).z;
    let right2 = neighbour(id.x, id.y, 2, 0, center).z;
    let up2 = neighbour(id.x, id.y, 0, -2, center).z;
    let down2 = neighbour(id.x, id.y, 0, 2, center).z;
    let ul = neighbour(id.x, id.y, -1, -1, center).z;
    let ur = neighbour(id.x, id.y, 1, -1, center).z;
    let dl = neighbour(id.x, id.y, -1, 1, center).z;
    let dr = neighbour(id.x, id.y, 1, 1, center).z;
    let biharmonic = 20.0 * w0
        - 8.0 * (left.z + right.z + up.z + down.z)
        + 2.0 * (ul + ur + dl + dr)
        + (left2 + right2 + up2 + down2);
    acceleration.z =
        (params.elastic.x * lap_x + params.elastic.y * lap_y
            - params.elastic.z * biharmonic) * support_clamp
        - params.law.w * sheet_vel[index].z
        - restore.z * (w0 - rest.z) * support_clamp;
    acceleration *= softening;
    var accel = acceleration / max(mass_at(id.x, id.y), 0.05);
    // Body force: gravity along the hang. It is divided after the inertia so
    // it stays an acceleration.
    accel.y -= params.elastic.w;
    sheet_accel[index] = accel;
}

@compute @workgroup_size(8, 8, 1)
fn sheet_integrate(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= params.dims.x || id.y >= params.dims.y) {
        return;
    }
    let index = index_of(id.x, id.y);
    if (!supported(i32(id.x), i32(id.y))) {
        sheet_pos[index] = vec3<f32>(0.0);
        sheet_vel[index] = vec3<f32>(0.0);
        return;
    }
    let dt = params.rest.z;
    var velocity = sheet_vel[index] + sheet_accel[index] * dt;
    if (params.source2.z > 0.0) {
        // The arrow contact is a localized normal stress; the material, not a
        // directional kernel, makes the wave. A small tangential friction is
        // the arrow dragging the surface.
        let dx = params.source.z;
        let dy = params.source.w;
        let ox = f32(id.x) - params.source.x;
        let oy = f32(id.y) - params.source.y;
        let sigma = max(params.source2.y, 1.0e-4);
        let kernel = exp(-(ox * ox + oy * oy) / (2.0 * sigma * sigma));
        let friction = 0.15;
        velocity += vec3<f32>(dx * friction, dy * friction, params.source2.x)
            * (params.source2.z * kernel)
            / max(mass_at(id.x, id.y), 0.05);
    }
    velocity = clamp(velocity, vec3<f32>(-8.0), vec3<f32>(8.0));
    sheet_vel[index] = velocity;
    sheet_pos[index] = clamp(
        sheet_pos[index] + velocity * dt,
        vec3<f32>(-0.5, -0.5, -0.45),
        vec3<f32>(0.5, 0.5, 0.45),
    );
}

@compute @workgroup_size(8, 8, 1)
fn sheet_pack(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= params.dims.x || id.y >= params.dims.y) {
        return;
    }
    let index = index_of(id.x, id.y);
    let position = sheet_pos[index];
    let hole = select(0.0, 1.0, sheet_hole[index] != 0u);
    textureStore(
        sheet_state,
        vec2<i32>(i32(id.x), i32(id.y)),
        vec4<f32>(position.x, position.y, position.z, hole),
    );
}
