// Presented world billboards as camera-facing quads. The crop carries the
// billboard's own appearance; the fragment is unlit: only the alpha silhouette,
// presentation alpha and the scene depth decide. World billboards join
// carrier/form provenance on the host; inferred records never carry observed
// pages.

struct BillboardCamera {
    view_proj: mat4x4<f32>,
};

@group(0) @binding(0) var<uniform> camera: BillboardCamera;
@group(0) @binding(1) var crop: texture_2d<f32>;
@group(0) @binding(2) var crop_sampler: sampler;

struct Varying {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) alpha: f32,
};

@vertex
fn vs_billboard(
    @location(0) position: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) alpha: f32,
) -> Varying {
    var out: Varying;
    out.clip = camera.view_proj * vec4<f32>(position, 1.0);
    out.uv = uv;
    out.alpha = alpha;
    return out;
}

@fragment
fn fs_billboard(in: Varying) -> @location(0) vec4<f32> {
    let texel = textureSample(crop, crop_sampler, in.uv);
    let a = clamp(texel.a * in.alpha, 0.0, 1.0);
    if (a < 0.01) {
        discard;
    }
    return vec4<f32>(texel.rgb, a);
}

@fragment
fn fs_billboard_cutout(in: Varying) -> @location(0) vec4<f32> {
    let texel = textureSample(crop, crop_sampler, in.uv);
    let a = clamp(texel.a * in.alpha, 0.0, 1.0);
    if (a < 0.5) {
        discard;
    }
    return vec4<f32>(texel.rgb, a);
}

@fragment
fn fs_billboard_additive(in: Varying) -> @location(0) vec4<f32> {
    let texel = textureSample(crop, crop_sampler, in.uv);
    let a = clamp(texel.a * in.alpha, 0.0, 1.0);
    if (a < 0.01) {
        discard;
    }
    // The additive pipeline uses One + One color blending.
    return vec4<f32>(texel.rgb * a, a);
}
