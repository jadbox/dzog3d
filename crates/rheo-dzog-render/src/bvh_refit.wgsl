//! GPU BVH bound refit for dynamic triangle sections (v3 P4 prototype).
//!
//! Topology (indices) is static; only positions move. Per frame the CPU
//! would re-emit every triangle and rebuild bounds; instead the positions
//! buffer is re-uploaded and these two passes recompute leaf and block
//! bounds on the GPU. Min/max reduction is exact in f32 (no rounding
//! order dependence for finite values), so refit bounds are bit-identical
//! to bounds computed on the CPU from the same positions.

struct TriBounds {
    min: vec3<f32>,
    max: vec3<f32>,
};

@group(0) @binding(0) var<storage, read> positions: array<vec4<f32>>;
@group(0) @binding(1) var<storage, read> indices: array<u32>;
@group(0) @binding(2) var<storage, read_write> tri_bounds: array<TriBounds>;
@group(0) @binding(3) var<storage, read_write> block_bounds: array<TriBounds>;
@group(0) @binding(4) var<uniform> params: vec4<u32>; // tri_count, block_size, block_count, pad
@group(0) @binding(5) var<storage, read> rest_positions: array<vec4<f32>>;
@group(0) @binding(6) var<storage, read> vertex_forms: array<vec4<f32>>;
@group(0) @binding(7) var<storage, read_write> records: array<ObservedTri>;
@group(0) @binding(8) var<uniform> tri_params: vec4<f32>; // material_index, cloth_min_x, cloth_min_y, extent_x
@group(0) @binding(9) var<uniform> tri_params2: vec4<f32>; // extent_y, albedo_r, albedo_g, albedo_b
@group(0) @binding(10) var<uniform> rim_params: vec4<f32>; // normal xyz, thickness
@group(0) @binding(11) var<storage, read> rim_links: array<vec4<u32>>; // a, b, pad, pad

struct ObservedTri {
    p0: vec4<f32>,
    p1: vec4<f32>,
    p2: vec4<f32>,
    normal: vec4<f32>,
    albedo: vec4<f32>,
    uv0: vec4<f32>,
    uv1: vec4<f32>,
    uv2: vec4<f32>,
    corner0: vec4<f32>,
    corner1: vec4<f32>,
    corner2: vec4<f32>,
};

/// Expand pulled triangles into the exact `ObservedTri` records the CPU
/// emission builds: positions from the position buffer, uv from rest
/// positions, crease form from the per-vertex form buffer (xy packed with
/// uv, as the CPU records do), face normal from the same cross product.
/// `params.x` = piece tri count, `params.y` = destination record base,
/// `params.z` = source triangle base in the index buffer.
@compute @workgroup_size(64)
fn expand_triangles(@builtin(global_invocation_id) gid: vec3<u32>) {
    if (gid.x >= params.x) { return; }
    let t = params.z + gid.x;
    let i0 = indices[t * 3u];
    let i1 = indices[t * 3u + 1u];
    let i2 = indices[t * 3u + 2u];
    let p0 = positions[i0].xyz;
    let p1 = positions[i1].xyz;
    let p2 = positions[i2].xyz;
    let e1 = p1 - p0;
    let e2 = p2 - p0;
    let n3 = vec3<f32>(
        e1.y * e2.z - e1.z * e2.y,
        e1.z * e2.x - e1.x * e2.z,
        e1.x * e2.y - e1.y * e2.x,
    );
    let len = max(length(n3), 1.0e-9);
    let n = n3 / len;
    let extent = vec2<f32>(max(tri_params.w, 1.0e-6), max(tri_params2.x, 1.0e-6));
    let min_xy = vec2<f32>(tri_params.y, tri_params.z);
    let uv0 = (rest_positions[i0].xy - min_xy) / extent;
    let uv1 = (rest_positions[i1].xy - min_xy) / extent;
    let uv2 = (rest_positions[i2].xy - min_xy) / extent;
    let f0 = vertex_forms[i0];
    let f1 = vertex_forms[i1];
    let f2 = vertex_forms[i2];
    records[params.y + gid.x] = ObservedTri(
        vec4<f32>(p0, 0.0),
        vec4<f32>(p1, 0.0),
        vec4<f32>(p2, -1.0),
        vec4<f32>(n, -2.0 - tri_params.x),
        vec4<f32>(tri_params2.y, tri_params2.z, tri_params2.w, 0.0),
        vec4<f32>(f0.x, f0.y, uv0.x, uv0.y),
        vec4<f32>(f1.x, f1.y, uv1.x, uv1.y),
        vec4<f32>(f2.x, f2.y, uv2.x, uv2.y),
        vec4<f32>(0.0),
        vec4<f32>(0.0),
        vec4<f32>(0.0),
    );
}

fn rim_record(p0: vec3<f32>, p1: vec3<f32>, p2: vec3<f32>, f0: vec3<f32>, f1: vec3<f32>, f2: vec3<f32>) -> ObservedTri {
    let e1 = p1 - p0;
    let e2 = p2 - p0;
    let n3 = vec3<f32>(
        e1.y * e2.z - e1.z * e2.y,
        e1.z * e2.x - e1.x * e2.z,
        e1.x * e2.y - e1.y * e2.x,
    );
    let len = max(length(n3), 1.0e-9);
    let n = n3 / len;
    let extent = vec2<f32>(max(tri_params.w, 1.0e-6), max(tri_params2.x, 1.0e-6));
    let min_xy = vec2<f32>(tri_params.y, tri_params.z);
    let uv0 = (p0.xy - min_xy) / extent;
    let uv1 = (p1.xy - min_xy) / extent;
    let uv2 = (p2.xy - min_xy) / extent;
    return ObservedTri(
        vec4<f32>(p0, 0.0),
        vec4<f32>(p1, 0.0),
        vec4<f32>(p2, -1.0),
        vec4<f32>(n, -2.0 - tri_params.x),
        vec4<f32>(tri_params2.y, tri_params2.z, tri_params2.w, 0.0),
        vec4<f32>(f0.x, f0.y, uv0.x, uv0.y),
        vec4<f32>(f1.x, f1.y, uv1.x, uv1.y),
        vec4<f32>(f2.x, f2.y, uv2.x, uv2.y),
        vec4<f32>(0.0),
        vec4<f32>(0.0),
        vec4<f32>(0.0),
    );
}

/// Expand cut rims: two records per severed structural link, in the supplied
/// list order (the CPU `rim_tris_keyed` order: component key ascending, then
/// link order): `[p0, p1, q1]`, `[p0, q1, q0]` with q = p + normal*thickness.
/// Corner forms are the endpoint samples' forms; offset corners are zero,
/// as the CPU position-keyed form lookup finds no sample at a cut offset.
/// `params.x` = rim link count, `params.y` = destination record base.
@compute @workgroup_size(64)
fn expand_rims(@builtin(global_invocation_id) gid: vec3<u32>) {
    let l = gid.x;
    if (l >= params.x) { return; }
    let a = rim_links[l].x;
    let b = rim_links[l].y;
    let p0 = positions[a].xyz;
    let p1 = positions[b].xyz;
    let offset = rim_params.xyz * rim_params.w;
    let q0 = p0 + offset;
    let q1 = p1 + offset;
    let fa = vertex_forms[a].xyz;
    let fb = vertex_forms[b].xyz;
    let zero = vec3<f32>(0.0);
    records[params.y + l * 2u] = rim_record(p0, p1, q1, fa, fb, zero);
    records[params.y + l * 2u + 1u] = rim_record(p0, q1, q0, fa, zero, zero);
}

@compute @workgroup_size(64)
fn refit_leaves(@builtin(global_invocation_id) gid: vec3<u32>) {
    let t = gid.x;
    if (t >= params.x) { return; }
    let p0 = positions[indices[t * 3u]].xyz;
    let p1 = positions[indices[t * 3u + 1u]].xyz;
    let p2 = positions[indices[t * 3u + 2u]].xyz;
    tri_bounds[t] = TriBounds(min(p0, min(p1, p2)), max(p0, max(p1, p2)));
}

@compute @workgroup_size(64)
fn refit_blocks(@builtin(global_invocation_id) gid: vec3<u32>) {
    let b = gid.x;
    if (b >= params.z) { return; }
    var lo = vec3<f32>(1.0e30);
    var hi = vec3<f32>(-1.0e30);
    let first = b * params.y;
    let last = min(first + params.y, params.x);
    for (var t = first; t < last; t++) {
        lo = min(lo, tri_bounds[t].min.xyz);
        hi = max(hi, tri_bounds[t].max.xyz);
    }
    block_bounds[b] = TriBounds(lo, hi);
}
