//! Perspective density march (field-native carrier): front-to-back
//! compositing of a world-space density/color grid along camera rays.
//! The grid is the evolved surfel field splatted onto one support
//! (dp2_density_section.py); cells carry linearized color + density.
//! Empty space stays empty — no surface is invented between samples.

struct Params {
    cam_pos: vec3<f32>,
    _p0: f32,
    cam_right: vec3<f32>,
    _p1: f32,
    cam_up: vec3<f32>,
    _p2: f32,
    cam_fwd: vec3<f32>,
    _p3: f32,
    grid_lo: vec3<f32>,
    _p4: f32,
    grid_dims: vec3<u32>,
    _p5: u32,
    voxel: f32,
    gain: f32,
    tan_half_fov: f32,
    aspect: f32,
    bg: vec3<f32>,
    _p6: f32,
    img: vec2<u32>,
    _p7: u32,
    _p8: u32,
};

@group(0) @binding(0) var<storage, read> cells: array<vec4<f32>>;
@group(0) @binding(1) var<storage, read_write> out_img: array<vec4<f32>>;
@group(0) @binding(2) var<uniform> params: Params;

fn cell_index(p: vec3<f32>) -> vec3<i32> {
    return vec3<i32>(floor((p - params.grid_lo) / params.voxel));
}

@compute @workgroup_size(8, 8)
fn density_march(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= params.img.x || id.y >= params.img.y) { return; }
    let ndc = vec2<f32>(
        (2.0 * (f32(id.x) + 0.5) / f32(params.img.x) - 1.0) * params.aspect * params.tan_half_fov,
        (1.0 - 2.0 * (f32(id.y) + 0.5) / f32(params.img.y)) * params.tan_half_fov,
    );
    let dir = normalize(params.cam_fwd + params.cam_right * ndc.x + params.cam_up * ndc.y);
    let ro = params.cam_pos;
    let lo = params.grid_lo;
    let hi = lo + vec3<f32>(params.grid_dims) * params.voxel;
    // Slab intersection with the grid AABB.
    var tmin = 0.2;
    var tmax = 400.0;
    for (var a = 0u; a < 3u; a++) {
        let inv = 1.0 / dir[a];
        var t0 = (lo[a] - ro[a]) * inv;
        var t1 = (hi[a] - ro[a]) * inv;
        if (inv < 0.0) { let tmp = t0; t0 = t1; t1 = tmp; }
        tmin = max(tmin, t0);
        tmax = min(tmax, t1);
    }
    var acc = vec3<f32>(0.0);
    var trans = 1.0;
    if (tmax > tmin) {
        let span = tmax - tmin;
        let step = clamp(span / 512.0, params.voxel * 0.5, params.voxel * 1.25);
        let dims_i = vec3<i32>(params.grid_dims);
        var t = tmin;
        loop {
            if (t >= tmax || trans < 0.02) { break; }
            let p = ro + dir * t;
            let c = cell_index(p);
            if (all(c >= vec3<i32>(0)) && all(c < dims_i)) {
                let idx = u32(c.x + dims_i.x * (c.y + dims_i.y * c.z));
                let cell = cells[idx];
                let d = cell.w;
                if (params.gain < 0.0) {
                    // Surface mode: first cell past the coverage
                    // threshold is the hit (sharp, splat-like).
                    // cell.w is mu = occ/voxel, so occ = d * voxel.
                    if (d * params.voxel > -params.gain) {
                        acc = cell.rgb;
                        trans = 0.0;
                        break;
                    }
                } else if (d > 0.02) {
                    let a = 1.0 - exp(-d * params.gain * step);
                    acc += trans * a * cell.rgb;
                    trans *= (1.0 - a);
                }
            }
            t += step;
        }
    }
    let col = acc + trans * params.bg;
    let disp = pow(max(col, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.2));
    out_img[id.y * params.img.x + id.x] = vec4<f32>(disp, 1.0);
}
