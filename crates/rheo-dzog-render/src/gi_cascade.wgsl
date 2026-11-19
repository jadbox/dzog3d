// Unbounded diffuse GI cascade. Each dispatch applies the normalized field
// gather and adds the next Neumann term to the direct field:
//
//     L_{n+1} = L_0 + A(x) * G(L_n)
//
// The pass count is derived from the scene's energy threshold and the maximum
// albedo, so there is no fixed one-bounce limit. The renderer dispatches the
// derived number of passes; a capped residual is labelled, not hidden.

struct GiParams {
    albedo: f32,
    scale: f32,
    threshold: f32,
    bounces: f32,
    room_min: vec4<f32>,
    room_max: vec4<f32>,
    dims: vec4<f32>,
};

@group(0) @binding(0) var direct: texture_3d<f32>;
@group(0) @binding(1) var previous: texture_3d<f32>;
@group(0) @binding(2) var output: texture_storage_3d<rgba8unorm, write>;
@group(0) @binding(3) var<uniform> params: GiParams;
@group(0) @binding(4) var albedo_tex: texture_3d<f32>;
@group(0) @binding(5) var support_tex: texture_3d<u32>;

/// The top nibble is the cell's aperture fraction (0 = ordinary free/wall);
/// a breach transmits that fraction of the neighbour's radiance.
fn aperture_transmission(mask: u32) -> f32 {
    let fraction = (mask >> 28u) & 0xFu;
    if (fraction == 0u) {
        return 1.0;
    }
    return f32(fraction) / 15.0;
}

@compute @workgroup_size(4, 4, 4)
fn gi_cascade(@builtin(global_invocation_id) id: vec3<u32>) {
    let dims = vec3<u32>(params.dims.xyz);
    if (any(id >= dims)) {
        return;
    }
    let dims_f = params.dims.xyz;
    let p = params.room_min.xyz
        + (vec3<f32>(id) + 0.5) / dims_f * (params.room_max.xyz - params.room_min.xyz);
    let support = textureLoad(support_tex, id, 0).r;
    if ((support & (1u << 27)) == 0u) {
        textureStore(output, id, vec4<f32>(0.0));
        return;
    }
    let scale = max(params.scale, 1.0e-6);
    let direct_rgb = textureLoad(direct, id, 0).rgb * scale;
    let center = textureLoad(previous, id, 0).rgb * scale;
    var sum = vec3<f32>(0.0);
    var weight = 0.0;
    for (var dz = -1; dz <= 1; dz = dz + 1) {
        for (var dy = -1; dy <= 1; dy = dy + 1) {
            for (var dx = -1; dx <= 1; dx = dx + 1) {
                let n = vec3<i32>(id) + vec3<i32>(dx, dy, dz);
                if (any(n < vec3<i32>(0)) || any(n >= vec3<i32>(dims))) {
                    continue;
                }
                let neighbor = vec3<u32>(n);
                let bit = (u32(dz + 1) * 9u + u32(dy + 1) * 3u + u32(dx + 1));
                if ((support & (1u << bit)) == 0u) {
                    continue;
                }
                let neighbor_support = textureLoad(support_tex, neighbor, 0).r;
                let transmission = aperture_transmission(neighbor_support);
                sum += textureLoad(previous, neighbor, 0).rgb * scale * transmission;
                weight += 1.0;
            }
        }
    }
    let gather = center * 0.55 + (sum / max(weight, 1.0)) * 0.45;
    // A(x) is the local diffuse form, not a global constant. The pass count
    // uses the maximum albedo, so the energy bound still holds everywhere.
    // A(x) is a per-channel boundary form: a red wall returns red, not a
    // scalar brightness. The operator stays diagonal in RGB.
    let albedo = clamp(textureLoad(albedo_tex, id, 0).rgb, vec3<f32>(0.0), vec3<f32>(1.0));
    let next = direct_rgb + albedo * gather;
    textureStore(
        output,
        id,
        vec4<f32>(clamp(next / scale, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0),
    );
}

@group(0) @binding(6) var sparse_index: texture_3d<u32>;
@group(0) @binding(7) var<uniform> sparse_active: array<vec4<u32>, 256>;

fn sparse_atlas_coord(slot: u32, local: vec3<u32>) -> vec3<u32> {
    let s = slot - 1u;
    let sx = s % 8u;
    let sy = (s / 8u) % 8u;
    let sz = s / 64u;
    return vec3<u32>(sx, sy, sz) * vec3<u32>(4u) + local;
}

@compute @workgroup_size(4, 4, 4)
fn gi_cascade_sparse(
    @builtin(workgroup_id) wg: vec3<u32>,
    @builtin(local_invocation_id) local: vec3<u32>,
) {
    let brick = sparse_active[wg.x].xyz;
    let cell = brick * vec3<u32>(4u) + local;
    let dims = vec3<u32>(params.dims.xyz);
    if (any(cell >= dims)) {
        return;
    }
    if (textureLoad(support_tex, cell, 0).r == 0u) {
        textureStore(output, sparse_atlas_coord(wg.x + 1u, local), vec4<f32>(0.0));
        return;
    }
    let slot = wg.x + 1u;
    let scale = max(params.scale, 1.0e-6);
    let center = textureLoad(previous, sparse_atlas_coord(slot, local), 0).rgb * scale;
    let direct_rgb = textureLoad(direct, sparse_atlas_coord(slot, local), 0).rgb * scale;
    var sum = vec3<f32>(0.0);
    var weight = 0.0;
    for (var dz = -1; dz <= 1; dz = dz + 1) {
        for (var dy = -1; dy <= 1; dy = dy + 1) {
            for (var dx = -1; dx <= 1; dx = dx + 1) {
                let n = vec3<i32>(cell) + vec3<i32>(dx, dy, dz);
                if (any(n < vec3<i32>(0)) || any(n >= vec3<i32>(dims))) {
                    continue;
                }
                let nc = vec3<u32>(n);
                let neighbor_support = textureLoad(support_tex, nc, 0).r;
                if (neighbor_support == 0u) {
                    continue;
                }
                let transmission = aperture_transmission(neighbor_support);
                let nb = nc / vec3<u32>(4u);
                let nslot = textureLoad(sparse_index, nb, 0).r;
                if (nslot == 0u) {
                    continue;
                }
                let nlocal = nc % vec3<u32>(4u);
                sum += textureLoad(previous, sparse_atlas_coord(nslot, nlocal), 0).rgb
                    * scale
                    * transmission;
                weight += 1.0;
            }
        }
    }
    let gather = center * 0.55 + (sum / max(weight, 1.0)) * 0.45;
    let albedo = clamp(
        textureLoad(albedo_tex, sparse_atlas_coord(slot, local), 0).rgb,
        vec3<f32>(0.0),
        vec3<f32>(1.0),
    );
    let next = direct_rgb + albedo * gather;
    textureStore(
        output,
        sparse_atlas_coord(slot, local),
        vec4<f32>(clamp(next / scale, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0),
    );
}
