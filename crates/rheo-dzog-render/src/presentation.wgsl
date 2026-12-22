// @rheo-renderer-prelude

// One presentation projection for world billboards and observer/UI screen
// layers. Both are active-set presentation records: one vertex/fragment
// module, one atlas binding, one composition relation. It never binds world
// observed radiance, field atlas, GI or depth radiance.

struct PresentationCamera {
    view_proj: mat4x4<f32>,
};

@group(0) @binding(0) var<uniform> presentation_camera: PresentationCamera;
@group(0) @binding(1) var presentation_atlas: texture_2d<f32>;
@group(0) @binding(2) var presentation_sampler: sampler;

struct PresentationVaryings {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) alpha: f32,
    @location(2) @interpolate(flat) mode: u32,
};

@vertex
fn vs_presentation(
    @location(0) position: vec4<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) alpha: f32,
    @location(3) mode: u32,
) -> PresentationVaryings {
    var out: PresentationVaryings;
    out.clip = presentation_camera.view_proj * position;
    out.uv = uv;
    out.alpha = alpha;
    out.mode = mode;
    return out;
}

@fragment
fn fs_presentation(in: PresentationVaryings) -> @location(0) vec4<f32> {
    let texel = textureSample(presentation_atlas, presentation_sampler, in.uv);
    let a = clamp(texel.a * in.alpha, 0.0, 1.0);
    if (in.mode == COMPOSITION_CUTOUT && a < 0.5) {
        discard;
    }
    if (a < 0.01) {
        discard;
    }
    if (in.mode == COMPOSITION_ADDITIVE) {
        return vec4<f32>(texel.rgb * a, a);
    }
    return vec4<f32>(texel.rgb, a);
}
