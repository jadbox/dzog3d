// HM5 GPU display projection directly over the rendered texture. Reads and
// writes the display-referred 8-bit carrier; the first frame after a reset
// measures the saturation reference, steady frames apply the fixed reference
// in one transform pass. No per-pixel transform remains on the CPU path.

struct Params {
    width: u32,
    height: u32,
    crop_x0: u32,
    crop_y0: u32,
    crop_x1: u32,
    crop_y1: u32,
    wg_count: u32,
    reset_reference: u32,
    target_luma: f32,
    target_contrast: f32,
    strength: f32,
    target_saturation: f32,
    saturation_strength: f32,
    pad0: f32,
    pad1: f32,
    pad2: f32,
};

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var src_tex: texture_2d<f32>;
@group(0) @binding(2) var dst_tex: texture_storage_2d<rgba8unorm, write>;
@group(0) @binding(3) var<storage, read_write> partials: array<vec4<f32>>;
@group(0) @binding(4) var<storage, read_write> frame: array<f32>;
@group(0) @binding(5) var<storage, read_write> state: array<f32>;

var<workgroup> shared_a: array<f32, 64>;
var<workgroup> shared_b: array<f32, 64>;
var<workgroup> reduce_a: array<f32, 256>;
var<workgroup> reduce_b: array<f32, 256>;

fn round_clamp(v: f32) -> f32 {
    return clamp(floor(v + 0.5), 0.0, 255.0);
}

@compute @workgroup_size(8, 8)
fn stats_partial(
    @builtin(global_invocation_id) gid: vec3<u32>,
    @builtin(local_invocation_index) lid: u32,
    @builtin(workgroup_id) wid: vec3<u32>,
) {
    var sum = 0.0;
    var sum_sq = 0.0;
    if (
        gid.x < params.width && gid.y < params.height
        && gid.x >= params.crop_x0 && gid.x < params.crop_x1
        && gid.y >= params.crop_y0 && gid.y < params.crop_y1
    ) {
        let p = textureLoad(src_tex, vec2<i32>(i32(gid.x), i32(gid.y)), 0);
        let rgb = vec3<f32>(p.r, p.g, p.b) * 255.0;
        let luma = 0.2126 * rgb.r + 0.7152 * rgb.g + 0.0722 * rgb.b;
        sum = luma;
        sum_sq = luma * luma;
    }
    shared_a[lid] = sum;
    shared_b[lid] = sum_sq;
    workgroupBarrier();
    var stride: u32 = 32u;
    loop {
        if (stride == 0u) {
            break;
        }
        if (lid < stride) {
            shared_a[lid] = shared_a[lid] + shared_a[lid + stride];
            shared_b[lid] = shared_b[lid] + shared_b[lid + stride];
        }
        workgroupBarrier();
        stride = stride / 2u;
    }
    if (lid == 0u) {
        let dim_x = (params.width + 7u) / 8u;
        let wg = wid.y * dim_x + wid.x;
        partials[wg] = vec4<f32>(shared_a[0], shared_b[0], 0.0, 0.0);
    }
}

@compute @workgroup_size(256)
fn stats_reduce(@builtin(local_invocation_index) lid: u32) {
    var sum = 0.0;
    var sum_sq = 0.0;
    var i: u32 = lid;
    loop {
        if (i >= params.wg_count) {
            break;
        }
        sum = sum + partials[i].x;
        sum_sq = sum_sq + partials[i].y;
        i = i + 256u;
    }
    reduce_a[lid] = sum;
    reduce_b[lid] = sum_sq;
    workgroupBarrier();
    var stride: u32 = 128u;
    loop {
        if (stride == 0u) {
            break;
        }
        if (lid < stride) {
            reduce_a[lid] = reduce_a[lid] + reduce_a[lid + stride];
            reduce_b[lid] = reduce_b[lid] + reduce_b[lid + stride];
        }
        workgroupBarrier();
        stride = stride / 2u;
    }
    if (lid == 0u) {
        let crop_w = f32(params.crop_x1 - params.crop_x0);
        let crop_h = f32(params.crop_y1 - params.crop_y0);
        let count = max(crop_w * crop_h, 1.0);
        let mean = reduce_a[0] / count;
        let variance = max(reduce_b[0] / count - mean * mean, 0.0);
        let stddev = sqrt(variance);
        let strength = clamp(params.strength, 0.0, 1.0);
        let new_mean = mean + strength * (params.target_luma - mean);
        let target_std = params.target_contrast * 0.75;
        let ratio = target_std / max(stddev, 3.0);
        let contrast = clamp(1.0 + strength * (ratio - 1.0), 0.7, 2.0);
        frame[0] = mean;
        frame[1] = new_mean;
        frame[2] = contrast;
    }
}

@compute @workgroup_size(8, 8)
fn transform_luma(
    @builtin(global_invocation_id) gid: vec3<u32>,
    @builtin(local_invocation_index) lid: u32,
    @builtin(workgroup_id) wid: vec3<u32>,
) {
    var sat = 0.0;
    if (gid.x < params.width && gid.y < params.height) {
        let p = textureLoad(src_tex, vec2<i32>(i32(gid.x), i32(gid.y)), 0);
        let rgb = vec3<f32>(p.r, p.g, p.b) * 255.0;
        let mean = frame[0];
        let new_mean = frame[1];
        let contrast = frame[2];
        let r = round_clamp((rgb.r - mean) * contrast + new_mean);
        let g = round_clamp((rgb.g - mean) * contrast + new_mean);
        let b = round_clamp((rgb.b - mean) * contrast + new_mean);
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
    shared_a[lid] = sat;
    workgroupBarrier();
    var stride: u32 = 32u;
    loop {
        if (stride == 0u) {
            break;
        }
        if (lid < stride) {
            shared_a[lid] = shared_a[lid] + shared_a[lid + stride];
        }
        workgroupBarrier();
        stride = stride / 2u;
    }
    if (lid == 0u) {
        let dim_x = (params.width + 7u) / 8u;
        let wg = wid.y * dim_x + wid.x;
        partials[wg] = vec4<f32>(shared_a[0], 0.0, 0.0, 0.0);
    }
}

@compute @workgroup_size(256)
fn reduce_sat(@builtin(local_invocation_index) lid: u32) {
    var sum = 0.0;
    var i: u32 = lid;
    loop {
        if (i >= params.wg_count) {
            break;
        }
        sum = sum + partials[i].x;
        i = i + 256u;
    }
    reduce_a[lid] = sum;
    workgroupBarrier();
    var stride: u32 = 128u;
    loop {
        if (stride == 0u) {
            break;
        }
        if (lid < stride) {
            reduce_a[lid] = reduce_a[lid] + reduce_a[lid + stride];
        }
        workgroupBarrier();
        stride = stride / 2u;
    }
    if (lid == 0u) {
        let crop_w = f32(params.crop_x1 - params.crop_x0);
        let crop_h = f32(params.crop_y1 - params.crop_y0);
        let measured = reduce_a[0] / max(crop_w * crop_h, 1.0);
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

@compute @workgroup_size(8, 8)
fn transform_steady(@builtin(global_invocation_id) gid: vec3<u32>) {
    if (gid.x >= params.width || gid.y >= params.height) {
        return;
    }
    let p = textureLoad(src_tex, vec2<i32>(i32(gid.x), i32(gid.y)), 0);
    let rgb = vec3<f32>(p.r, p.g, p.b) * 255.0;
    let mean = frame[0];
    let new_mean = frame[1];
    let contrast = frame[2];
    let r = round_clamp((rgb.r - mean) * contrast + new_mean);
    let g = round_clamp((rgb.g - mean) * contrast + new_mean);
    let b = round_clamp((rgb.b - mean) * contrast + new_mean);
    let factor = state[0];
    let luma = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    let out = clamp(
        vec3<f32>(luma) + (vec3<f32>(r, g, b) - vec3<f32>(luma)) * factor,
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
