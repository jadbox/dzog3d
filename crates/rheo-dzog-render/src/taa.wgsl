// Still-frame supersampling: accumulate jittered display frames on one history
// support. A camera move resets the run, so a moving image never ghosts.

struct TaaParams {
    // x: current-sample weight; y: run length (diagnostic).
    params: vec4<f32>,
};

@group(0) @binding(0) var current: texture_2d<f32>;
@group(0) @binding(1) var history: texture_2d<f32>;
@group(0) @binding(2) var samp: sampler;
@group(0) @binding(3) var<uniform> taa: TaaParams;

struct TaaOut {
    @location(0) history: vec4<f32>,
};

@vertex
fn vs(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let uv = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    return vec4<f32>(uv * 2.0 - 1.0, 0.0, 1.0);
}

@fragment
fn fs(@builtin(position) frag: vec4<f32>) -> TaaOut {
    let uv = frag.xy / vec2<f32>(textureDimensions(current));
    let now = textureSample(current, samp, uv).rgb;
    let before = textureSample(history, samp, uv).rgb;
    let value = mix(before, now, clamp(taa.params.x, 0.0, 1.0));
    return TaaOut(vec4<f32>(value, 1.0));
}
