// Observed crops as camera-facing quads. The crop already carries the
// footage's radiance, so the fragment is unlit: only the alpha silhouette and
// the scene depth decide. This is the observed appearance face; the support
// that places it remains a labelled inference.

struct BillboardCamera {
    view_proj: mat4x4<f32>,
};

@group(0) @binding(0) var<uniform> camera: BillboardCamera;
@group(0) @binding(1) var crop: texture_2d<f32>;
@group(0) @binding(2) var crop_sampler: sampler;

struct Varying {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_billboard(
    @location(0) position: vec3<f32>,
    @location(1) uv: vec2<f32>,
) -> Varying {
    var out: Varying;
    out.clip = camera.view_proj * vec4<f32>(position, 1.0);
    out.uv = uv;
    return out;
}

@fragment
fn fs_billboard(in: Varying) -> @location(0) vec4<f32> {
    let texel = textureSample(crop, crop_sampler, in.uv);
    if (texel.a < 0.01) {
        discard;
    }
    return vec4<f32>(texel.rgb, texel.a);
}
