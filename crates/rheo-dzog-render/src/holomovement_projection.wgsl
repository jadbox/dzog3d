// HM5 GPU projection pass: one core p-set display transform over the full
// inferred frame. Pass 1 applies the core luma mean/contrast target and writes
// the rounded carrier texture while reducing the post-luma saturation mean.
// Pass 2 updates the stable first-frame saturation reference and computes the
// saturation factor. Pass 3 applies the luma-preserving saturation transform.
// No per-pixel transform remains on the CPU path.

struct Params {
    width: u32,
    height: u32,
    crop_x0: u32,
    crop_y0: u32,
    crop_x1: u32,
    crop_y1: u32,
    wg_count: u32,
    reset_reference: u32,
    mean: f32,
    new_mean: f32,
    contrast: f32,
    target_saturation: f32,
    saturation_strength: f32,
    pad0: f32,
    pad1: f32,
    pad2: f32,
};

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var src_tex: texture_2d<f32>;
@group(0) @binding(2) var dst_tex: texture_storage_2d<rgba8unorm, write>;
@group(0) @binding(3) var<storage, read_write> partials: array<f32>;
@group(0) @binding(4) var<storage, read_write> state: array<f32>;

var<workgroup> shared_sat: array<f32, 64>;
var<workgroup> shared_sum: array<f32, 256>;

fn round_clamp(v: f32) -> f32 {
    return clamp(floor(v + 0.5), 0.0, 255.0);
}

@compute @workgroup_size(8, 8)
fn luma_and_partial(
    @builtin(global_invocation_id) gid: vec3<u32>,
    @builtin(local_invocation_index) lid: u32,
    @builtin(workgroup_id) wid: vec3<u32>,
) {
    var sat = 0.0;
    if (gid.x < params.width && gid.y < params.height) {
        let p = textureLoad(src_tex, vec2<i32>(i32(gid.x), i32(gid.y)), 0);
        var rgb = vec3<f32>(p.r, p.g, p.b) * 255.0;
        rgb = (rgb - vec3<f32>(params.mean)) * params.contrast + vec3<f32>(params.new_mean);
        let r = round_clamp(rgb.r);
        let g = round_clamp(rgb.g);
        let b = round_clamp(rgb.b);
        textureStore(
            dst_tex,
            vec2<i32>(i32(gid.x), i32(gid.y)),
            vec4<f32>(r / 255.0, g / 255.0, b / 255.0, p.a),
        );
        if (
            gid.x >= params.crop_x0 && gid.x < params.crop_x1
            && gid.y >= params.crop_y0 && gid.y < params.crop_y1
        ) {
            let high = max(r, max(g, b));
            let low = min(r, min(g, b));
            if (high > 1.0) {
                sat = (high - low) / high;
            }
        }
    }
    shared_sat[lid] = sat;
    workgroupBarrier();
    var stride: u32 = 32u;
    loop {
        if (stride == 0u) {
            break;
        }
        if (lid < stride) {
            shared_sat[lid] = shared_sat[lid] + shared_sat[lid + stride];
        }
        workgroupBarrier();
        stride = stride / 2u;
    }
    if (lid == 0u) {
        let dim_x = (params.width + 7u) / 8u;
        let wg = wid.y * dim_x + wid.x;
        partials[wg] = shared_sat[0];
    }
}

@compute @workgroup_size(256)
fn reduce_saturation(@builtin(local_invocation_index) lid: u32) {
    var sum = 0.0;
    var i: u32 = lid;
    loop {
        if (i >= params.wg_count) {
            break;
        }
        sum = sum + partials[i];
        i = i + 256u;
    }
    shared_sum[lid] = sum;
    workgroupBarrier();
    var stride: u32 = 128u;
    loop {
        if (stride == 0u) {
            break;
        }
        if (lid < stride) {
            shared_sum[lid] = shared_sum[lid] + shared_sum[lid + stride];
        }
        workgroupBarrier();
        stride = stride / 2u;
    }
    if (lid == 0u) {
        let crop_w = f32(params.crop_x1 - params.crop_x0);
        let crop_h = f32(params.crop_y1 - params.crop_y0);
        let measured = shared_sum[0] / max(crop_w * crop_h, 1.0);
        var initialized = select(state[2], 0.0, params.reset_reference != 0u);
        var reference = state[1];
        let target_sat = params.target_saturation;
        if (initialized < 0.5) {
            if (measured < 0.5 * target_sat) {
                reference = max(measured, 0.02);
            } else {
                reference = max(max(measured, 1.5 * target_sat), 0.02);
            }
            initialized = 1.0;
        }
        let scale = clamp(target_sat / max(reference, 0.02), 0.6, 1.6);
        state[0] = 1.0 + params.saturation_strength * (scale - 1.0);
        state[1] = reference;
        state[2] = initialized;
    }
}

@compute @workgroup_size(8, 8)
fn apply_saturation(@builtin(global_invocation_id) gid: vec3<u32>) {
    if (gid.x >= params.width || gid.y >= params.height) {
        return;
    }
    let p = textureLoad(src_tex, vec2<i32>(i32(gid.x), i32(gid.y)), 0);
    let rgb = vec3<f32>(p.r, p.g, p.b) * 255.0;
    let factor = state[0];
    let luma = 0.2126 * rgb.r + 0.7152 * rgb.g + 0.0722 * rgb.b;
    let out = clamp(
        vec3<f32>(luma) + (rgb - vec3<f32>(luma)) * factor,
        vec3<f32>(0.0),
        vec3<f32>(255.0),
    );
    textureStore(
        dst_tex,
        vec2<i32>(i32(gid.x), i32(gid.y)),
        vec4<f32>(
            floor(out.r + 0.5) / 255.0,
            floor(out.g + 0.5) / 255.0,
            floor(out.b + 0.5) / 255.0,
            p.a,
        ),
    );
}
