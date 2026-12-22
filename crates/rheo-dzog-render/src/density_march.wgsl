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
    split_z: u32,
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
@group(0) @binding(1) var out_img: texture_storage_2d<rgba16float, write>;
@group(0) @binding(2) var<uniform> params: Params;
@group(0) @binding(3) var<storage, read> cells_hi: array<vec4<f32>>;

/// Trilinear sample at continuous position (cell centers at
/// lo + (i+0.5)*voxel): sub-voxel surface position in surface mode,
/// smooth color/density in volumetric mode.
fn sample_trilinear(p: vec3<f32>) -> vec4<f32> {
    let f = (p - params.grid_lo) / params.voxel - 0.5;
    let i0 = vec3<i32>(floor(f));
    let fr = f - vec3<f32>(i0);
    let dims_i = vec3<i32>(params.grid_dims);
    var acc = vec4<f32>(0.0);
    for (var dz = 0; dz <= 1; dz++) {
        for (var dy = 0; dy <= 1; dy++) {
            for (var dx = 0; dx <= 1; dx++) {
                let c = i0 + vec3<i32>(dx, dy, dz);
                if (all(c >= vec3<i32>(0)) && all(c < dims_i)) {
                    let wgt = mix(1.0 - fr.x, fr.x, f32(dx))
                        * mix(1.0 - fr.y, fr.y, f32(dy)) * mix(1.0 - fr.z, fr.z, f32(dz));
                    // Grid split along z across two buffers (2 GiB
                    // binding limit): hi half rebased to z=0.
                    if (c.z >= i32(params.split_z)) {
                        let hz = c.z - i32(params.split_z);
                        acc += cells_hi[u32(c.x + dims_i.x * (c.y + dims_i.y * hz))] * wgt;
                    } else {
                        acc += cells[u32(c.x + dims_i.x * (c.y + dims_i.y * c.z))] * wgt;
                    }
                }
            }
        }
    }
    return acc;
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
    var hit_t = 65504.0;
    if (tmax > tmin) {
        let span = tmax - tmin;
        let step = max(params.voxel * 0.6, span / 1024.0);
        var t = tmin;
        loop {
            if (t >= tmax || trans < 0.02) { break; }
            let p = ro + dir * t;
            let cell = sample_trilinear(p);
            let d = cell.w;
            {
                if (params.gain < 0.0) {
                    // Surface mode: first cell past the coverage
                    // threshold is the hit (sharp, splat-like).
                    // cell.w is mu = occ/voxel, so occ = d * voxel.
                    if (d * params.voxel > -params.gain) {
                        acc = cell.rgb;
                        trans = 0.0;
                        hit_t = t;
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
    // Output (linear premultiplied rgb, alpha): surface mode alpha =
    // hit distance (65504 = miss); volumetric alpha = transmittance.
    let alpha = select(trans, hit_t, params.gain < 0.0);
    textureStore(out_img, vec2<i32>(id.xy), vec4<f32>(max(acc, vec3<f32>(0.0)), alpha));
}
