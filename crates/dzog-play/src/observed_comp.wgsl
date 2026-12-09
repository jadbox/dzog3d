//! Observed-radiance pass: the density march's surface crossing is the
//! geometry; the nearest recorded view's depth field is solved for the output
//! ray (fixed point) and its colour is the radiance. This is the GPU form of
//! `project_field_observed` — no point is stored or splatted.

struct Params {
    cam_pos: vec4<f32>,   // xyz position, w = depth gauge (world per depth unit)
    cam_right: vec4<f32>, // xyz right, w = tan_half_fov
    cam_up: vec4<f32>,    // xyz image-up, w = aspect
    cam_fwd: vec4<f32>,   // xyz forward, w unused
    view_pos: vec4<f32>,  // xyz position, w = focal (px)
    view_right: vec4<f32>,// xyz right, w = cx
    view_up: vec4<f32>,   // xyz up, w = cy
    view_fwd: vec4<f32>,  // xyz forward, w = roll
    dims: vec4<f32>,      // x = scene w, y = scene h, z/w unused
    view_size: vec4<f32>, // x = view w, y = view h, z = depth w, w = depth h
};

@group(0) @binding(0) var scene_tex: texture_2d<f32>;
@group(0) @binding(1) var density_tex: texture_2d<f32>;
@group(0) @binding(2) var colour_tex: texture_2d<f32>;
@group(0) @binding(3) var depth_tex: texture_2d<f32>;
@group(0) @binding(4) var<uniform> params: Params;
@group(0) @binding(5) var samp: sampler;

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
    let coord = vec2<i32>(i32(frag.x), i32(frag.y));
    let scene = textureLoad(scene_tex, coord, 0);
    let hit = textureLoad(density_tex, coord, 0).a;
    // 65504 is Rgba16Float's max normal and the march's miss marker.
    if (hit >= 65504.0) {
        return scene;
    }
    let ndc = vec2<f32>(
        (2.0 * (frag.x + 0.5) / params.dims.x - 1.0) * params.cam_right.w,
        (1.0 - 2.0 * (frag.y + 0.5) / params.dims.y) * params.cam_up.w,
    );
    let dir = normalize(
        params.cam_fwd.xyz + params.cam_right.xyz * ndc.x + params.cam_up.xyz * ndc.y,
    );
    var point = params.cam_pos.xyz + dir * hit;
    var su = 0.0;
    var sv = 0.0;
    var landed = false;
    for (var i = 0; i < 4; i++) {
        let off = point - params.view_pos.xyz;
        let zc = dot(off, params.view_fwd.xyz);
        if (zc <= 0.05) {
            break;
        }
        su = params.view_right.w + params.view_pos.w * dot(off, params.view_right.xyz) / zc;
        sv = params.view_up.w - params.view_pos.w * dot(off, params.view_up.xyz) / zc;
        if (su < 1.0 || sv < 1.0 || su >= params.view_size.x - 2.0 || sv >= params.view_size.y - 2.0) {
            break;
        }
        let dx = clamp(su / params.view_size.x * params.view_size.z - 0.5, 0.0, params.view_size.z - 1.001);
        let dy = clamp(sv / params.view_size.y * params.view_size.w - 0.5, 0.0, params.view_size.w - 1.001);
        let raw = textureLoad(depth_tex, vec2<i32>(i32(dx + 0.5), i32(dy + 0.5)), 0).r;
        if (!(raw > 0.05)) {
            break;
        }
        let world = raw * params.cam_pos.w;
        let px = (su - params.view_right.w) / params.view_pos.w;
        let py = -(sv - params.view_up.w) / params.view_pos.w;
        let q = params.view_pos.xyz
            + world * (params.view_right.xyz * px + params.view_up.xyz * py + params.view_fwd.xyz);
        let t_next = dot(q - params.cam_pos.xyz, dir);
        if (t_next <= 0.05) {
            break;
        }
        let miss = length(q - point);
        point = params.cam_pos.xyz + dir * t_next;
        if (miss < 0.01 + 0.01 * world) {
            landed = true;
            break;
        }
    }
    if (!landed) {
        return scene;
    }
    // The source image is rolled; the view basis is unrolled.
    let rx = su - params.view_right.w;
    let ry = sv - params.view_up.w;
    let rs = sin(params.view_fwd.w);
    let rc = cos(params.view_fwd.w);
    let u = params.view_right.w + rc * rx - rs * ry;
    let v = params.view_up.w + rs * rx + rc * ry;
    let colour = textureSampleLevel(
        colour_tex,
        samp,
        vec2<f32>(u / params.view_size.x, v / params.view_size.y),
        0.0,
    );
    return vec4<f32>(colour.rgb, 1.0);
}
