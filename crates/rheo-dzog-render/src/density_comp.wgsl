//! Density composite pass: blends the field-native density march
//! (texture 1: linear premultiplied rgb, alpha = hit distance in
//! surface mode or transmittance volumetric) over the primary render
//! (texture 0, sRGB-encoded bytes). Kept as its own tiny module so
//! the giant room shader never recompiles for carrier experiments
//! (measured: textureLoad in the merged fs made NVIDIA JIT explode
//! >9 min / 35 GiB RSS, ledger 9.29).
//! params.mode: x enabled, y surface-mode, z debug-raw-tex dump.

@group(0) @binding(0) var scene_tex: texture_2d<f32>;
@group(0) @binding(1) var density_tex: texture_2d<f32>;
@group(0) @binding(3) var prov_tex: texture_2d<u32>;
struct DensityParams {
    mode: vec4<f32>,
    bg: vec4<f32>,
}
@group(0) @binding(2) var<uniform> density_params: DensityParams;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
}

@vertex
fn vs(@builtin(vertex_index) vi: u32) -> VsOut {
    var p = vec2<f32>(-1.0, -1.0);
    if (vi == 1u) { p = vec2<f32>(3.0, -1.0); }
    if (vi == 2u) { p = vec2<f32>(-1.0, 3.0); }
    return VsOut(vec4<f32>(p, 0.0, 1.0));
}

@fragment
fn fs(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    // scene_tex is the renderer's linear HDR target (Rgba16Float):
    // composite in linear; the caller's sRGB target encodes once.
    // Misses fall back to the carrier background (bypass semantics).
    let base = textureLoad(scene_tex, vec2<i32>(i32(frag.x), i32(frag.y)), 0);
    if (density_params.mode.x < 0.5) {
        return base;
    }
    let d = textureLoad(density_tex, vec2<i32>(i32(frag.x), i32(frag.y)), 0);
    if (density_params.mode.z > 0.5) {
        // Debug: raw march texture (misses black).
        return vec4<f32>(d.rgb, 1.0);
    }
    if (density_params.mode.w > 0.5) {
        // Debug: traced hit distance (provenance.w/1000) as grey;
        // density crossing distance in green.
        let provd = textureLoad(prov_tex, vec2<i32>(i32(frag.x), i32(frag.y)), 0);
        let ht = f32(provd.w) / 1000.0;
        let grey = clamp(ht / 50.0, 0.0, 1.0);
        let dg = select(0.0, clamp(d.a / 50.0, 0.0, 1.0), d.a < 65504.0);
        return vec4<f32>(grey, dg, mix(grey, dg, 0.5), 1.0);
    }
    if (density_params.mode.y > 0.5) {
        // Surface: density wins where its crossing exists; traced
        // scaffold in reconstruction bundles is placeholder geometry
        // (dzog-gen primitives) that sits in front of the density
        // surface — depth-ordering measured 70.38 vs 35.58 (ledger
        // 9.39), so carrier precedence stays unconditional until
        // traced content is reconstruction-grade. Misses fall back
        // to the carrier background (champion semantics).
        if (d.a < 65504.0) {
            return vec4<f32>(d.rgb, 1.0);
        }
        return vec4<f32>(density_params.bg.rgb, 1.0);
    }
    // Volumetric: premultiplied linear density over carrier background.
    return vec4<f32>(d.rgb + d.a * density_params.bg.rgb, 1.0);
}
