// Display glare: the exposed HDR scene is downsampled, soft-thresholded, and
// blurred in two separable passes. Transport stays linear; this kernel is part
// of the one display response, not a light in the field.

struct BloomParams {
    // xy: source texel; zw: blur direction (one axis is zero).
    params: vec4<f32>,
};

@group(0) @binding(0) var src: texture_2d<f32>;
@group(0) @binding(1) var samp: sampler;
@group(0) @binding(2) var<uniform> bloom: BloomParams;

@vertex
fn vs(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let uv = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    return vec4<f32>(uv * 2.0 - 1.0, 0.0, 1.0);
}

/// A soft-knee threshold in exposed radiance. Values under the threshold stay
/// out of the glare so lit walls do not haze; the knee keeps a smooth onset.
fn bright(c: vec3<f32>, threshold: f32, knee: f32) -> vec3<f32> {
    let l = max(c.r, max(c.g, c.b));
    let soft = clamp(l - threshold + knee, 0.0, 2.0 * knee);
    let weight = max(soft * soft / (4.0 * knee + 1.0e-4), l - threshold);
    return c * (weight / max(l, 1.0e-4));
}

@fragment
fn fs_bright(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    // `frag` is in the *quarter-resolution* target, so it must be scaled by the
    // target's extent, not the source's. Dividing by the source extent mapped
    // the whole frame onto the bottom-left quarter, and glare sampled dark floor
    // and HUD forever — which is why the display response never appeared.
    // `params.w` is the downsample factor, so one number carries the relation.
    let uv = frag.xy * bloom.params.xy * bloom.params.w;
    let texel = bloom.params.xy;
    // Four bilinear taps: the downsample and the threshold are one read.
    let c = 0.25 * (
        textureSample(src, samp, uv + vec2<f32>(-0.5, -0.5) * texel).rgb
            + textureSample(src, samp, uv + vec2<f32>(0.5, -0.5) * texel).rgb
            + textureSample(src, samp, uv + vec2<f32>(-0.5, 0.5) * texel).rgb
            + textureSample(src, samp, uv + vec2<f32>(0.5, 0.5) * texel).rgb
    );
    let knee = max(bloom.params.z * 0.5, 1.0e-4);
    return vec4<f32>(bright(c, bloom.params.z, knee), 1.0);
}

@fragment
fn fs_blur(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let uv = frag.xy / vec2<f32>(textureDimensions(src));
    let step = bloom.params.xy * bloom.params.zw;
    // Nine-tap Gaussian, normalized.
    var value = textureSample(src, samp, uv).rgb * 0.227027;
    value = value + (textureSample(src, samp, uv + step).rgb
        + textureSample(src, samp, uv - step).rgb) * 0.1945946;
    value = value + (textureSample(src, samp, uv + step * 2.0).rgb
        + textureSample(src, samp, uv - step * 2.0).rgb) * 0.1216216;
    value = value + (textureSample(src, samp, uv + step * 3.0).rgb
        + textureSample(src, samp, uv - step * 3.0).rgb) * 0.054054;
    value = value + (textureSample(src, samp, uv + step * 4.0).rgb
        + textureSample(src, samp, uv - step * 4.0).rgb) * 0.016216;
    return vec4<f32>(value, 1.0);
}
