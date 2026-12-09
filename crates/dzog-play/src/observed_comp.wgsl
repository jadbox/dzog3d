//! Observed-radiance pass: the density march's surface crossing is the
//! geometry; the nearest recorded views' depth fields are solved for the
//! output ray and their radiance is taken where they agree. This is the GPU
//! form of `project_field_observed` — no point is stored or splatted.
//!
//! Multi-view law: the nearest converged surface wins outright (visibility);
//! witnesses that land within 5 cm of it are averaged (they are the same
//! surface seen twice), which is what fills lateral-pose disocclusions.

struct Views {
    pos: array<vec4<f32>, 3>,   // xyz position, w = focal (px)
    right: array<vec4<f32>, 3>, // xyz right, w = cx
    up: array<vec4<f32>, 3>,    // xyz up, w = cy
    fwd: array<vec4<f32>, 3>,   // xyz forward, w = roll
    size: array<vec4<f32>, 3>,  // x = view w, y = view h, z = depth w, w = depth h
};

struct Params {
    cam_pos: vec4<f32>,   // xyz position, w = depth gauge (world per depth unit)
    cam_right: vec4<f32>, // xyz right, w = tan_half_fov * aspect
    cam_up: vec4<f32>,    // xyz image-up, w = tan_half_fov
    cam_fwd: vec4<f32>,   // xyz forward, w unused
    dims: vec4<f32>,      // x = scene w, y = scene h
    count: vec4<f32>,     // x = number of witnesses, y = debug marker
    views: Views,
};

@group(0) @binding(0) var scene_tex: texture_2d<f32>;
@group(0) @binding(1) var density_tex: texture_2d<f32>;
@group(0) @binding(2) var colour0: texture_2d<f32>;
@group(0) @binding(3) var colour1: texture_2d<f32>;
@group(0) @binding(4) var colour2: texture_2d<f32>;
@group(0) @binding(5) var depth0: texture_2d<f32>;
@group(0) @binding(6) var depth1: texture_2d<f32>;
@group(0) @binding(7) var depth2: texture_2d<f32>;
@group(0) @binding(8) var<uniform> params: Params;
@group(0) @binding(9) var samp: sampler;

fn colour_at(slot: u32, uv: vec2<f32>) -> vec3<f32> {
    if (slot == 0u) { return textureSampleLevel(colour0, samp, uv, 0.0).rgb; }
    if (slot == 1u) { return textureSampleLevel(colour1, samp, uv, 0.0).rgb; }
    return textureSampleLevel(colour2, samp, uv, 0.0).rgb;
}

fn depth_at(slot: u32, coord: vec2<i32>) -> f32 {
    if (slot == 0u) { return textureLoad(depth0, coord, 0).r; }
    if (slot == 1u) { return textureLoad(depth1, coord, 0).r; }
    return textureLoad(depth2, coord, 0).r;
}

/// A depth map is a field section: its measurement holes are filled from its
/// own neighbourhood (the mean of the nearest valid samples). The CPU path
/// uses a median; the GPU takes the mean, which is smooth and cheap.
fn depth_filled(slot: u32, coord: vec2<i32>, limit: vec2<i32>) -> f32 {
    let raw = depth_at(slot, coord);
    if (raw > 0.05) {
        return raw;
    }
    var sum = 0.0;
    var n = 0.0;
    for (var dy = -2; dy <= 2; dy++) {
        for (var dx = -2; dx <= 2; dx++) {
            let c = coord + vec2<i32>(dx, dy);
            if (c.x < 0 || c.y < 0 || c.x >= limit.x || c.y >= limit.y) {
                continue;
            }
            let v = depth_at(slot, c);
            if (v > 0.05) {
                sum += v;
                n += 1.0;
            }
        }
    }
    if (n <= 0.0) {
        return 0.0;
    }
    return sum / n;
}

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
    var hit = textureLoad(density_tex, coord, 0).a;
    let ndc = vec2<f32>(
        (2.0 * (frag.x + 0.5) / params.dims.x - 1.0) * params.cam_right.w,
        (1.0 - 2.0 * (frag.y + 0.5) / params.dims.y) * params.cam_up.w,
    );
    let dir = normalize(
        params.cam_fwd.xyz + params.cam_right.xyz * ndc.x + params.cam_up.xyz * ndc.y,
    );
    // Density miss: search the nearest witness's depth field along this ray
    // (the GPU form of the CPU miss search). A miss is a threshold shadow,
    // not empty space: the surface exists in the witness field.
    if (hit >= 65504.0) {
        if (params.count.x < 1.0) {
            return scene;
        }
        let k = 0u;
        var prev_t = 0.4;
        var prev_f = 0.0;
        var have_prev = false;
        var tt = 0.4;
        var found_t = -1.0;
        for (var step = 0; step < 56; step++) {
            let point = params.cam_pos.xyz + dir * tt;
            let off = point - params.views.pos[k].xyz;
            let zc = dot(off, params.views.fwd[k].xyz);
            var f = 0.0;
            var valid = zc > 0.05;
            if (valid) {
                let su = params.views.right[k].w
                    + params.views.pos[k].w * dot(off, params.views.right[k].xyz) / zc;
                let sv = params.views.up[k].w
                    - params.views.pos[k].w * dot(off, params.views.up[k].xyz) / zc;
                if (su < 1.0 || sv < 1.0
                    || su >= params.views.size[k].x - 2.0
                    || sv >= params.views.size[k].y - 2.0) {
                    valid = false;
                } else {
                    let dx = clamp(su / params.views.size[k].x * params.views.size[k].z - 0.5,
                        0.0, params.views.size[k].z - 1.001);
                    let dy = clamp(sv / params.views.size[k].y * params.views.size[k].w - 0.5,
                        0.0, params.views.size[k].w - 1.001);
                    let raw = depth_filled(k, vec2<i32>(i32(dx + 0.5), i32(dy + 0.5)),
                        vec2<i32>(i32(params.views.size[k].z), i32(params.views.size[k].w)));
                    if (!(raw > 0.05)) {
                        valid = false;
                    } else {
                        let world = raw * params.cam_pos.w;
                        let px = (su - params.views.right[k].w) / params.views.pos[k].w;
                        let py = -(sv - params.views.up[k].w) / params.views.pos[k].w;
                        let q = params.views.pos[k].xyz
                            + world * (params.views.right[k].xyz * px
                                + params.views.up[k].xyz * py
                                + params.views.fwd[k].xyz);
                        f = dot(q - params.cam_pos.xyz, dir) - tt;
                    }
                }
            }
            if (valid) {
                if (have_prev && prev_f > 0.0 && f <= 0.0) {
                    var lo = prev_t;
                    var hi = tt;
                    for (var b = 0; b < 8; b++) {
                        let mid = 0.5 * (lo + hi);
                        let mp = params.cam_pos.xyz + dir * mid;
                        let moff = mp - params.views.pos[k].xyz;
                        let mzc = dot(moff, params.views.fwd[k].xyz);
                        var mf = 0.0;
                        var mok = mzc > 0.05;
                        if (mok) {
                            let msu = params.views.right[k].w
                                + params.views.pos[k].w * dot(moff, params.views.right[k].xyz) / mzc;
                            let msv = params.views.up[k].w
                                - params.views.pos[k].w * dot(moff, params.views.up[k].xyz) / mzc;
                            if (msu < 1.0 || msv < 1.0
                                || msu >= params.views.size[k].x - 2.0
                                || msv >= params.views.size[k].y - 2.0) {
                                mok = false;
                            } else {
                                let mdx = clamp(msu / params.views.size[k].x * params.views.size[k].z - 0.5,
                                    0.0, params.views.size[k].z - 1.001);
                                let mdy = clamp(msv / params.views.size[k].y * params.views.size[k].w - 0.5,
                                    0.0, params.views.size[k].w - 1.001);
                                let mraw = depth_filled(k, vec2<i32>(i32(mdx + 0.5), i32(mdy + 0.5)),
                                    vec2<i32>(i32(params.views.size[k].z), i32(params.views.size[k].w)));
                                if (!(mraw > 0.05)) {
                                    mok = false;
                                } else {
                                    let mworld = mraw * params.cam_pos.w;
                                    let mpx = (msu - params.views.right[k].w) / params.views.pos[k].w;
                                    let mpy = -(msv - params.views.up[k].w) / params.views.pos[k].w;
                                    let mq = params.views.pos[k].xyz
                                        + mworld * (params.views.right[k].xyz * mpx
                                            + params.views.up[k].xyz * mpy
                                            + params.views.fwd[k].xyz);
                                    mf = dot(mq - params.cam_pos.xyz, dir) - mid;
                                }
                            }
                        }
                        if (!mok) {
                            break;
                        }
                        if (mf > 0.0) { lo = mid; } else { hi = mid; }
                    }
                    found_t = 0.5 * (lo + hi);
                    break;
                }
                prev_t = tt;
                prev_f = f;
                have_prev = true;
            } else {
                have_prev = false;
            }
            tt *= 1.14;
            if (tt > 400.0) {
                break;
            }
        }
        if (found_t < 0.0) {
            return scene;
        }
        hit = found_t;
    }
    let start = params.cam_pos.xyz + dir * hit;

    var best_t = 1.0e9;
    var best_colour = vec3<f32>(0.0);
    var found = false;
    var nearest_landed = false;
    var fail_code = 0u;
    for (var k = 0u; k < 3u; k++) {
        if (f32(k) >= params.count.x) {
            break;
        }
        var point = start;
        var su = 0.0;
        var sv = 0.0;
        var landed = false;
        for (var i = 0; i < 4; i++) {
            let off = point - params.views.pos[k].xyz;
            let zc = dot(off, params.views.fwd[k].xyz);
            if (zc <= 0.05) {
                fail_code = 1u;
                break;
            }
            su = params.views.right[k].w
                + params.views.pos[k].w * dot(off, params.views.right[k].xyz) / zc;
            sv = params.views.up[k].w
                - params.views.pos[k].w * dot(off, params.views.up[k].xyz) / zc;
            if (params.count.y > 3.5 && k == 0u) {
                // Debug 4: the projected coordinate as colour, even when out
                // of bounds (this is the coordinate layer, before visibility).
                return vec4<f32>(clamp(su / params.views.size[k].x, 0.0, 1.0),
                                 clamp(sv / params.views.size[k].y, 0.0, 1.0), 0.0, 1.0);
            }
            if (su < 1.0 || sv < 1.0
                || su >= params.views.size[k].x - 2.0
                || sv >= params.views.size[k].y - 2.0) {
                fail_code = 2u;
                break;
            }
            let dx = clamp(su / params.views.size[k].x * params.views.size[k].z - 0.5,
                0.0, params.views.size[k].z - 1.001);
            let dy = clamp(sv / params.views.size[k].y * params.views.size[k].w - 0.5,
                0.0, params.views.size[k].w - 1.001);
            let raw = depth_filled(
                k,
                vec2<i32>(i32(dx + 0.5), i32(dy + 0.5)),
                vec2<i32>(i32(params.views.size[k].z), i32(params.views.size[k].w)),
            );
            if (params.count.y > 3.5 && k == 0u) {
                // Debug 4: the projected coordinate, as colour (uv * size).
                return vec4<f32>(su / params.views.size[k].x, sv / params.views.size[k].y, 0.0, 1.0);
            }
            if (params.count.y > 2.5 && k == 0u) {
                // Debug 3: the sampled witness depth, as grey (metres / 10).
                let g = clamp(raw / 10.0, 0.0, 1.0);
                return vec4<f32>(g, g, g, 1.0);
            }
            if (!(raw > 0.05)) {
                fail_code = 3u;
                break;
            }
            let world = raw * params.cam_pos.w;
            let px = (su - params.views.right[k].w) / params.views.pos[k].w;
            let py = -(sv - params.views.up[k].w) / params.views.pos[k].w;
            let q = params.views.pos[k].xyz
                + world * (params.views.right[k].xyz * px
                    + params.views.up[k].xyz * py
                    + params.views.fwd[k].xyz);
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
            continue;
        }
        if (k == 0u) {
            nearest_landed = true;
        }
        let rx = su - params.views.right[k].w;
        let ry = sv - params.views.up[k].w;
        let rs = sin(params.views.fwd[k].w);
        let rc = cos(params.views.fwd[k].w);
        let u = params.views.right[k].w + rc * rx - rs * ry;
        let v = params.views.up[k].w + rs * rx + rc * ry;
        let colour = colour_at(k, vec2<f32>(u / params.views.size[k].x, v / params.views.size[k].y));
        let t = dot(point - params.cam_pos.xyz, dir);
        if (!found || t < best_t - 0.02) {
            // A nearer surface is a visibility claim; the witnesses that were
            // farther were looking through an occluder.
            best_t = t;
            best_colour = colour;
            found = true;
        } else if (abs(t - best_t) <= 0.02) {
            // Same surface seen twice, and the same light on it: average only
            // then. A depth-agreeing view can still be a pixel off on a
            // textured surface; averaging that is the ghost we removed.
            let diff = abs(colour - best_colour);
            if (max(diff.r, max(diff.g, diff.b)) < 0.12) {
                best_colour = mix(best_colour, colour, 0.5);
            }
        }
    }
    if (params.count.y > 1.5) {
        // Report the failure only when *no* witness landed; a failed nearest
        // view is not a failure if an extra witness supplied the surface.
        if (!found) {
            if (fail_code == 1u) { return vec4<f32>(0.0, 0.0, 1.0, 1.0); }
            if (fail_code == 2u) { return vec4<f32>(0.0, 1.0, 1.0, 1.0); }
            if (fail_code == 3u) { return vec4<f32>(1.0, 1.0, 0.0, 1.0); }
            return vec4<f32>(1.0, 0.5, 0.0, 1.0);
        }
        if (!nearest_landed) {
            return vec4<f32>(0.0, 1.0, 0.0, 1.0);
        }
        return scene;
    }
    if (params.count.y > 0.5) {
        // Debug: green = the nearest witness could not see the surface and an
        // extra witness supplied it (a filled disocclusion); red = no witness;
        // the scene otherwise.
        if (!found) {
            return vec4<f32>(1.0, 0.0, 1.0, 1.0);
        }
        if (!nearest_landed) {
            return vec4<f32>(0.0, 1.0, 0.0, 1.0);
        }
        return scene;
    }
    if (!found) {
        return scene;
    }
    return vec4<f32>(best_colour, 1.0);
}
