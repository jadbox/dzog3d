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
