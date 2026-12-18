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
@group(0) @binding(2) var output: texture_storage_3d<rgba16float, write>;
@group(0) @binding(3) var<uniform> params: GiParams;
@group(0) @binding(4) var albedo_tex: texture_3d<f32>;
@group(0) @binding(5) var support_tex: texture_3d<u32>;
@group(0) @binding(8) var aperture_tex: texture_3d<f32>;
@group(0) @binding(9) var moment_storage: texture_storage_3d<rgba8unorm, write>;
@group(0) @binding(32) var coarse_tex: texture_3d<f32>;

/// Transmission of the shared sub-cell aperture record between a coarse cell
/// and one of its 3x3x3 neighbors. Four rays across the coupling patch sample
/// four points between the coarse cell centres through the sub-cell grid; each
/// ray's minimum is its path transmission and the four are averaged. Mirrors
/// `aperture_transmission_between` on the CPU.
fn boundary_transmission(center: vec3<u32>, dims: vec3<u32>, offset: vec3<i32>) -> f32 {
    let n = vec3<i32>(center) + offset;
    if (any(n < vec3<i32>(0)) || any(n >= vec3<i32>(dims))) {
        return 0.0;
    }
    let sub = f32(APERTURE_SUB);
    let sub_dims = vec3<i32>(dims) * i32(APERTURE_SUB);
    if (all(offset == vec3<i32>(0))) {
        let fine = (vec3<f32>(center) + vec3<f32>(0.5)) * sub;
        let coord = clamp(
            vec3<i32>(floor(fine)),
            vec3<i32>(0),
            sub_dims - vec3<i32>(1),
        );
        return textureLoad(aperture_tex, vec3<u32>(coord), 0).r;
    }
    // The two patch axes are the zero-offset axes first, then lowest active axis.
    var p0 = 0u;
    var p1 = 1u;
    if (offset.x == 0 && offset.y == 0) {
        p0 = 0u;
        p1 = 1u;
    } else if (offset.x == 0 && offset.z == 0) {
        p0 = 0u;
        p1 = 2u;
    } else if (offset.y == 0 && offset.z == 0) {
        p0 = 1u;
        p1 = 2u;
    } else if (offset.x == 0) {
        p0 = 0u;
        p1 = 1u;
    } else if (offset.y == 0) {
        p0 = 0u;
        p1 = 1u;
    } else if (offset.z == 0) {
        p0 = 0u;
        p1 = 2u;
    }
    var total = 0.0;
    for (var ray = 0u; ray < 4u; ray = ray + 1u) {
        var lateral = vec3<f32>(0.0);
        let a0 = select(0.25, -0.25, (ray & 1u) == 0u);
        let a1 = select(0.25, -0.25, (ray & 2u) == 0u);
        lateral[p0] = a0;
        lateral[p1] = a1;
        var path = 1.0;
        for (var sample = 0u; sample < 4u; sample = sample + 1u) {
            let t = (f32(sample) + 0.5) * 0.25;
            let fine = (vec3<f32>(center) + vec3<f32>(0.5) + lateral
                + vec3<f32>(offset) * t) * sub;
            let coord = clamp(
                vec3<i32>(floor(fine)),
                vec3<i32>(0),
                sub_dims - vec3<i32>(1),
            );
            path = min(path, textureLoad(aperture_tex, vec3<u32>(coord), 0).r);
        }
        total += path;
    }
    return total * 0.25;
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
    let scale = max(params.scale, 1.0e-6);
    if ((support & (1u << 27)) == 0u) {
        // A blocked boundary cell carries its incident free-side flux so a
        // surface sample near a perpendicular wall/floor reads the field,
        // not an artificial zero cell (G7b boundary condition).
        var flux = vec3<f32>(0.0);
        var flux_weight = 0.0;
        for (var dz = -1; dz <= 1; dz = dz + 1) {
            for (var dy = -1; dy <= 1; dy = dy + 1) {
                for (var dx = -1; dx <= 1; dx = dx + 1) {
                    if (dx == 0 && dy == 0 && dz == 0) {
                        continue;
                    }
                    let n = vec3<i32>(id) + vec3<i32>(dx, dy, dz);
                    if (any(n < vec3<i32>(0)) || any(n >= vec3<i32>(dims))) {
                        continue;
                    }
                    let nc = vec3<u32>(n);
                    let neighbor_support = textureLoad(support_tex, nc, 0).r;
                    if ((neighbor_support & (1u << 27)) == 0u) {
                        continue;
                    }
                    let transmission =
                        boundary_transmission(vec3<u32>(id), dims, vec3<i32>(dx, dy, dz));
                    if (transmission <= 0.0) {
                        continue;
                    }
                    flux += textureLoad(previous, nc, 0).rgb * scale * transmission;
                    flux_weight += 1.0;
                }
            }
        }
        let incident = flux / max(flux_weight, 1.0);
        textureStore(
            output,
            id,
            vec4<f32>(max(incident / scale, vec3<f32>(0.0)), 1.0),
        );
        textureStore(moment_storage, id, vec4<f32>(0.5, 0.5, 0.5, 0.0));
        return;
    }
    let direct_rgb = textureLoad(direct, id, 0).rgb * scale;
    let center = textureLoad(previous, id, 0).rgb * scale;
    var sum = vec3<f32>(0.0);
    var moment = vec3<f32>(0.0);
    var chroma_sq = 0.0;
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
                let transmission = boundary_transmission(vec3<u32>(id), dims, vec3<i32>(dx, dy, dz));
                // A blocked aperture is an absent neighbour, not a black one:
                // counting it in the normalizer would darken the boundary.
                if (transmission <= 0.0) {
                    continue;
                }
                let radiance = textureLoad(previous, neighbor, 0).rgb * scale * transmission;
                sum += radiance;
                // The grade-1 colour moment: the direction of the chromatic
                // flux, not the dominant white key. The chroma spread is the
                // scale-invariant normalizer: a uniform offset cancels.
                let chroma = radiance
                    - vec3<f32>(dot(radiance, vec3<f32>(0.2126, 0.7152, 0.0722)));
                chroma_sq += dot(chroma, chroma);
                let offset = vec3<f32>(f32(dx), f32(dy), f32(dz));
                let length_sq = dot(offset, offset);
                if (length_sq > 0.0) {
                    moment += (offset * inverseSqrt(length_sq)) * length(chroma);
                }
                weight += 1.0;
            }
        }
    }
    let gather = center * 0.55 + (sum / max(weight, 1.0)) * 0.45;
    // Grade-1 moment: direction of the brighter hemisphere and its relative
    // magnitude. Stored as RGB direction [-1,1] and A magnitude [0,1].
    let m = moment / max(weight, 1.0);
    let m_len = length(m);
    let dir = select(vec3<f32>(0.0), m / max(m_len, 1.0e-5), m_len > 1.0e-5);
    let mean = sum / max(weight, 1.0);
    let chroma_mean =
        mean - vec3<f32>(dot(mean, vec3<f32>(0.2126, 0.7152, 0.0722)));
    let variance =
        chroma_sq / max(weight, 1.0) - dot(chroma_mean, chroma_mean);
    let spread = sqrt(max(variance, 0.0));
    let mag = clamp(m_len / max(spread, 1.0e-5), 0.0, 1.0);
    textureStore(
        moment_storage,
        id,
        vec4<f32>(clamp(dir * 0.5 + 0.5, vec3<f32>(0.0), vec3<f32>(1.0)), mag),
    );
    // A(x) is the local diffuse form, not a global constant. The pass count
    // uses the maximum albedo, so the energy bound still holds everywhere.
    // A(x) is a per-channel boundary form: a red wall returns red, not a
    // scalar brightness. The operator stays diagonal in RGB.
    let albedo = clamp(textureLoad(albedo_tex, id, 0).rgb, vec3<f32>(0.0), vec3<f32>(1.0));
    let next = direct_rgb + albedo * gather;
    textureStore(
        output,
        id,
        vec4<f32>(max(next / scale, vec3<f32>(0.0)), 1.0),
    );
}

@group(0) @binding(6) var sparse_index: texture_3d<u32>;
@group(0) @binding(7) var<uniform> sparse_active: array<vec4<u32>, 512>;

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
    let entry = sparse_active[wg.x];
    let brick = entry.xyz;
    let slot = entry.w;
    let cell = brick * vec3<u32>(4u) + local;
    let dims = vec3<u32>(params.dims.xyz);
    if (slot == 0u || any(cell >= dims)) {
        return;
    }
    let scale = max(params.scale, 1.0e-6);
    if ((textureLoad(support_tex, cell, 0).r & (1u << 27)) == 0u) {
        let atlas = sparse_atlas_coord(slot, local);
        var flux = vec3<f32>(0.0);
        var flux_weight = 0.0;
        for (var dz = -1; dz <= 1; dz = dz + 1) {
            for (var dy = -1; dy <= 1; dy = dy + 1) {
                for (var dx = -1; dx <= 1; dx = dx + 1) {
                    if (dx == 0 && dy == 0 && dz == 0) {
                        continue;
                    }
                    let n = vec3<i32>(cell) + vec3<i32>(dx, dy, dz);
                    if (any(n < vec3<i32>(0)) || any(n >= vec3<i32>(dims))) {
                        continue;
                    }
                    let nc = vec3<u32>(n);
                    let neighbor_support = textureLoad(support_tex, nc, 0).r;
                    if ((neighbor_support & (1u << 27)) == 0u) {
                        continue;
                    }
                    let transmission =
                        boundary_transmission(cell, dims, vec3<i32>(dx, dy, dz));
                    if (transmission <= 0.0) {
                        continue;
                    }
                    let nb = nc / vec3<u32>(4u);
                    let nslot = textureLoad(sparse_index, nb, 0).r;
                    if (nslot == 0u) {
                        let p = params.room_min.xyz
                            + (vec3<f32>(nc) + 0.5) / params.dims.xyz
                                * (params.room_max.xyz - params.room_min.xyz);
                        let uv = (p - params.room_min.xyz)
                            / max(params.room_max.xyz - params.room_min.xyz, vec3<f32>(1.0e-5));
                        let coarse_dims = max(
                            vec3<u32>(params.dims.xyz) / vec3<u32>(4u),
                            vec3<u32>(1u),
                        );
                        let cc = clamp(
                            vec3<u32>(uv * vec3<f32>(coarse_dims)),
                            vec3<u32>(0u),
                            coarse_dims - vec3<u32>(1u),
                        );
                        flux += textureLoad(coarse_tex, cc, 0).rgb * scale * transmission;
                    } else {
                        let nlocal = nc % vec3<u32>(4u);
                        flux += textureLoad(previous, sparse_atlas_coord(nslot, nlocal), 0).rgb
                            * scale
                            * transmission;
                    }
                    flux_weight += 1.0;
                }
            }
        }
        let incident = flux / max(flux_weight, 1.0);
        textureStore(
            output,
            atlas,
            vec4<f32>(max(incident / scale, vec3<f32>(0.0)), 1.0),
        );
        textureStore(moment_storage, atlas, vec4<f32>(0.5, 0.5, 0.5, 0.0));
        return;
    }
    let center = textureLoad(previous, sparse_atlas_coord(slot, local), 0).rgb * scale;
    let direct_rgb = textureLoad(direct, sparse_atlas_coord(slot, local), 0).rgb * scale;
    var sum = vec3<f32>(0.0);
    var moment = vec3<f32>(0.0);
    var chroma_sq = 0.0;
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
                let transmission = boundary_transmission(cell, dims, vec3<i32>(dx, dy, dz));
                if (transmission <= 0.0) {
                    continue;
                }
                let nb = nc / vec3<u32>(4u);
                let nslot = textureLoad(sparse_index, nb, 0).r;
                if (nslot == 0u) {
                    // The coarse field is the resident boundary: an absent
                    // neighbour contributes its chromatic flux, not a hole.
                    let p = params.room_min.xyz
                        + (vec3<f32>(nc) + 0.5) / params.dims.xyz
                            * (params.room_max.xyz - params.room_min.xyz);
                    let uv = (p - params.room_min.xyz)
                        / max(params.room_max.xyz - params.room_min.xyz, vec3<f32>(1.0e-5));
                    let coarse_dims = max(
                        vec3<u32>(params.dims.xyz) / vec3<u32>(4u),
                        vec3<u32>(1u),
                    );
                    let cc = clamp(
                        vec3<u32>(uv * vec3<f32>(coarse_dims)),
                        vec3<u32>(0u),
                        coarse_dims - vec3<u32>(1u),
                    );
                    let radiance =
                        textureLoad(coarse_tex, cc, 0).rgb * scale * transmission;
                    sum += radiance;
                    let chroma = radiance
                        - vec3<f32>(dot(radiance, vec3<f32>(0.2126, 0.7152, 0.0722)));
                    chroma_sq += dot(chroma, chroma);
                    let offset = vec3<f32>(f32(dx), f32(dy), f32(dz));
                    let length_sq = dot(offset, offset);
                    if (length_sq > 0.0) {
                        moment += (offset * inverseSqrt(length_sq)) * length(chroma);
                    }
                    weight += 1.0;
                    continue;
                }
                let nlocal = nc % vec3<u32>(4u);
                let radiance =
                    textureLoad(previous, sparse_atlas_coord(nslot, nlocal), 0).rgb
                        * scale
                        * transmission;
                sum += radiance;
                let chroma = radiance
                    - vec3<f32>(dot(radiance, vec3<f32>(0.2126, 0.7152, 0.0722)));
                chroma_sq += dot(chroma, chroma);
                let offset = vec3<f32>(f32(dx), f32(dy), f32(dz));
                let length_sq = dot(offset, offset);
                if (length_sq > 0.0) {
                    moment += (offset * inverseSqrt(length_sq)) * length(chroma);
                }
                weight += 1.0;
            }
        }
    }
    let gather = center * 0.55 + (sum / max(weight, 1.0)) * 0.45;
    let m = moment / max(weight, 1.0);
    let m_len = length(m);
    let dir = select(vec3<f32>(0.0), m / max(m_len, 1.0e-5), m_len > 1.0e-5);
    let mean = sum / max(weight, 1.0);
    let chroma_mean =
        mean - vec3<f32>(dot(mean, vec3<f32>(0.2126, 0.7152, 0.0722)));
    let variance =
        chroma_sq / max(weight, 1.0) - dot(chroma_mean, chroma_mean);
    let spread = sqrt(max(variance, 0.0));
    let mag = clamp(m_len / max(spread, 1.0e-5), 0.0, 1.0);
    textureStore(
        moment_storage,
        sparse_atlas_coord(slot, local),
        vec4<f32>(clamp(dir * 0.5 + 0.5, vec3<f32>(0.0), vec3<f32>(1.0)), mag),
    );
    let albedo = clamp(
        textureLoad(albedo_tex, sparse_atlas_coord(slot, local), 0).rgb,
        vec3<f32>(0.0),
        vec3<f32>(1.0),
    );
    let next = direct_rgb + albedo * gather;
    textureStore(
        output,
        sparse_atlas_coord(slot, local),
        vec4<f32>(max(next / scale, vec3<f32>(0.0)), 1.0),
    );
}
