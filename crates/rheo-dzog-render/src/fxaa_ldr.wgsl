// Compact FXAA on an already-tonemapped LDR support. The still-frame
// supersampler runs first; this pass only reconstructs edges on the result.

struct Info {
    size: vec4<f32>,
};

@group(0) @binding(0) var src: texture_2d<f32>;
@group(0) @binding(1) var samp: sampler;
@group(0) @binding(2) var<uniform> info: Info;

fn luma(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.299, 0.587, 0.114));
}

@vertex
fn vs(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let uv = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    return vec4<f32>(uv * 2.0 - 1.0, 0.0, 1.0);
}

@fragment
fn fs(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let uv = frag.xy / info.size.xy;
    let texel = 1.0 / info.size.xy;
    // The display gain is the one scalar that moves brightness without moving the
    // contrast ratio: it multiplies the encoded image, not the linear radiance the
    // filmic curve compresses.
    let rgbM = textureSample(src, samp, uv).rgb * max(info.size.w, 0.0);
    if (info.size.z < 0.5) {
        return vec4<f32>(rgbM, 1.0);
    }
    let lumaM = luma(rgbM);
    let lumaNW = luma(textureSample(src, samp, uv + vec2<f32>(-1.0, -1.0) * texel).rgb);
    let lumaNE = luma(textureSample(src, samp, uv + vec2<f32>(1.0, -1.0) * texel).rgb);
    let lumaSW = luma(textureSample(src, samp, uv + vec2<f32>(-1.0, 1.0) * texel).rgb);
    let lumaSE = luma(textureSample(src, samp, uv + vec2<f32>(1.0, 1.0) * texel).rgb);
    let lumaMin = min(lumaM, min(min(lumaNW, lumaNE), min(lumaSW, lumaSE)));
    let lumaMax = max(lumaM, max(max(lumaNW, lumaNE), max(lumaSW, lumaSE)));
    if (lumaMax - lumaMin < max(0.0312, lumaMax * 0.125)) {
        return vec4<f32>(rgbM, 1.0);
    }
    let dir = vec2<f32>(
        -((lumaNW + lumaNE) - (lumaSW + lumaSE)),
        (lumaNW + lumaSW) - (lumaNE + lumaSE),
    );
    let dirReduce = max((lumaNW + lumaNE + lumaSW + lumaSE) * 0.25 * 0.25, 0.001);
    let rcpDirMin = 1.0 / (min(abs(dir.x), abs(dir.y)) + dirReduce);
    let step = clamp(dir * rcpDirMin, vec2<f32>(-8.0), vec2<f32>(8.0)) * texel;
    let rgbA = 0.5 * (
        textureSample(src, samp, uv + step * (1.0 / 3.0 - 0.5)).rgb
            + textureSample(src, samp, uv + step * (2.0 / 3.0 - 0.5)).rgb
    );
    let rgbB = rgbA * 0.5 + 0.25 * (
        textureSample(src, samp, uv - step * 0.5).rgb
            + textureSample(src, samp, uv + step * 0.5).rgb
    );
    let lumaB = luma(rgbB);
    if (lumaB < lumaMin || lumaB > lumaMax) {
        return vec4<f32>(rgbA, 1.0);
    }
    return vec4<f32>(rgbB, 1.0);
}
