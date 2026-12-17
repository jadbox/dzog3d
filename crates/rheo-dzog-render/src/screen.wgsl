// @rheo-renderer-prelude

// Observer/UI screen layer transport. The layer's RGBA texture is its own
// presentation payload; this pass never binds the world observed atlas, field
// atlas, GI or depth, so observer/UI radiance stays isolated from world
// radiance by construction.

@group(0) @binding(0) var screen_atlas: texture_2d<f32>;
@group(0) @binding(1) var screen_sampler: sampler;

struct ScreenVaryings {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) alpha: f32,
    @location(2) @interpolate(flat) mode: u32,
};

@vertex
fn vs_screen(
    @location(0) position: vec2<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) alpha: f32,
    @location(3) mode: u32,
) -> ScreenVaryings {
    var out: ScreenVaryings;
    out.clip = vec4<f32>(position, 0.0, 1.0);
    out.uv = uv;
    out.alpha = alpha;
    out.mode = mode;
    return out;
}

@fragment
fn fs_screen(in: ScreenVaryings) -> @location(0) vec4<f32> {
    let texel = textureSample(screen_atlas, screen_sampler, in.uv);
    let a = clamp(texel.a * in.alpha, 0.0, 1.0);
    if (in.mode == COMPOSITION_CUTOUT && a < 0.5) {
        discard;
    }
    if (in.mode == COMPOSITION_ADDITIVE) {
        // The additive pipeline uses One + One color blending.
        return vec4<f32>(texel.rgb * a, a);
    }
    return vec4<f32>(texel.rgb, a);
}
