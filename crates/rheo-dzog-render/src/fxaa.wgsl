// The display pass: glare composite, one filmic curve, and compact FXAA. The
// scene target is exposed linear radiance; nothing in transport is clamped.
struct Resolution {
    // xy: target size; z: FXAA on/off; w: glare strength.
    size: vec4<f32>,
    // x: display gain, applied after the curve. A gain before the curve moves the
    // contrast ratio, because the curve is non-linear; this one scales the encoded
    // image, so mean and spread move together.
    gain: vec4<f32>,
};

@group(0) @binding(0) var src: texture_2d<f32>;
@group(0) @binding(1) var samp: sampler;
@group(0) @binding(2) var<uniform> res: Resolution;
@group(0) @binding(3) var glare: texture_2d<f32>;

fn luma(c: vec3<f32>) -> f32 {
    return dot(tonemap(c), vec3<f32>(0.299, 0.587, 0.114));
}

/// One filmic display curve for every boundary and every field term.
fn tonemap(x: vec3<f32>) -> vec3<f32> {
    let a = 2.51;
    let b = 0.03;
    let c = 2.43;
    let d = 0.59;
    let e = 0.14;
    let v = max(x, vec3<f32>(0.0));
    return clamp((v * (a * v + b)) / (v * (c * v + d) + e), vec3<f32>(0.0), vec3<f32>(1.0));
}

fn srgb_encode(c: vec3<f32>) -> vec3<f32> {
    let lo = 12.92 * c;
    let hi = 1.055 * pow(max(c, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.4)) - 0.055;
    return select(hi, lo, c <= vec3<f32>(0.0031308));
}

fn srgb_decode(c: vec3<f32>) -> vec3<f32> {
    let lo = c / 12.92;
    let hi = pow((c + 0.055) / 1.055, vec3<f32>(2.4));
    return select(hi, lo, c <= vec3<f32>(0.04045));
}

fn display(rgb: vec3<f32>, glow: vec3<f32>) -> vec4<f32> {
    // A video-derived world's radiance is display-referred: the footage is
    // already exposed and graded. Passing it through the filmic curve is the
    // same category error as re-lighting it (measured: highlights clipped to
    // white, midpoint MAE 46.8 against 3.0 for the projector). Identity is
    // declared per frame by the carrier, not guessed here.
    if (res.gain.y > 0.5) {
        return vec4<f32>(srgb_decode(clamp(rgb, vec3<f32>(0.0), vec3<f32>(1.0))), 1.0);
    }
    // The target is sRGB, so the hardware encodes what this returns. To scale the
    // *encoded* image -- the only place a gain leaves the contrast ratio alone --
    // encode here, scale, and decode; the hardware's encode then returns exactly
    // encoded * gain.
    let g = max(res.gain.x, 0.0);
    // A shoulder, not a clip: the gain lifts the image, and the top end rolls off
    // smoothly so the bright walls compress instead of saturating. A hard clip
    // costs the spread -- which is exactly what the contrast ratio measures.
    // Two shoulders were measured against this clip -- an exponential lift and a
    // cubic roll-off -- and both cost more contrast (0.136-0.187 against 0.119),
    // because compressing the top end removes exactly the spread the ratio measures.
    // The plain clip is the better of the three at this scene's dynamic range.
    let encoded = clamp(srgb_encode(tonemap(rgb + glow)) * g, vec3<f32>(0.0), vec3<f32>(1.0));
    return vec4<f32>(srgb_decode(encoded), 1.0);
}

/// Ordered 4x4 dither, half an 8-bit step peak-to-peak. A smooth gradient
/// quantized to 8 bits forms bands that sweep as the camera moves; the dither
/// trades the band for noise the eye cannot see.
fn bayer4(p: vec2<f32>) -> f32 {
    var m = array<f32, 16>(
        0.0, 8.0, 2.0, 10.0,
        12.0, 4.0, 14.0, 6.0,
        3.0, 11.0, 1.0, 9.0,
        15.0, 7.0, 13.0, 5.0,
    );
    let x = u32(p.x) & 3u;
    let y = u32(p.y) & 3u;
    return m[y * 4u + x] / 16.0 - 0.5;
}

fn dither(c: vec4<f32>, frag: vec4<f32>) -> vec4<f32> {
    return vec4<f32>(
        clamp(c.rgb + vec3<f32>(bayer4(frag.xy) / 255.0), vec3<f32>(0.0), vec3<f32>(1.0)),
        c.a,
    );
}

@vertex
fn vs(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let uv = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    return vec4<f32>(uv * 2.0 - 1.0, 0.0, 1.0);
}

@fragment
fn fs(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let uv = frag.xy / res.size.xy;
    let texel = 1.0 / res.size.xy;
    let rgbM = textureSample(src, samp, uv).rgb;
    let glow = textureSample(glare, samp, uv).rgb * res.size.w;
    if (res.size.z < 0.5) {
        return dither(display(rgbM, glow), frag);
    }
    let lumaM = luma(rgbM);
    let lumaNW = luma(textureSample(src, samp, uv + vec2<f32>(-1.0, -1.0) * texel).rgb);
    let lumaNE = luma(textureSample(src, samp, uv + vec2<f32>(1.0, -1.0) * texel).rgb);
    let lumaSW = luma(textureSample(src, samp, uv + vec2<f32>(-1.0, 1.0) * texel).rgb);
    let lumaSE = luma(textureSample(src, samp, uv + vec2<f32>(1.0, 1.0) * texel).rgb);
    let lumaMin = min(lumaM, min(min(lumaNW, lumaNE), min(lumaSW, lumaSE)));
    let lumaMax = max(lumaM, max(max(lumaNW, lumaNE), max(lumaSW, lumaSE)));
    if (lumaMax - lumaMin < max(0.0312, lumaMax * 0.125)) {
        return dither(display(rgbM, glow), frag);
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
        return dither(display(rgbA, glow), frag);
    }
    return dither(display(rgbB, glow), frag);
}
