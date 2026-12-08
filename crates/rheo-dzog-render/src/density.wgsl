//! GPU density trace prototype (Phase 9.1c): march a coherence-density
//! grid front-to-back and emit the coverage mask plus the orientation at
//! the densest cell along the ray. The density source is the shell's
//! anchored coherence splatted onto the grid together with coherence-
//! weighted per-sample normals (CPU reference in the topology tests);
//! this kernel is the GPU twin of that CPU projection — max along the
//! ray is exact, so mask parity is by construction, and the normal at
//! the winning cell is the shading-parity prerequisite (mean cos vs
//! mesh normals asserted in the tests).

struct Params {
    dims: vec4<u32>,      // grid nx, ny, nz, pad
    thresh: f32,
    pad0: f32,
    pad1: f32,
    pad2: f32,
};

@group(0) @binding(0) var<storage, read> grid: array<f32>;
@group(0) @binding(1) var<storage, read_write> mask: array<u32>;
@group(0) @binding(2) var<uniform> params: Params;
@group(0) @binding(3) var<storage, read> grid_n: array<vec4<f32>>; // weighted normal sums, w = weight
@group(0) @binding(4) var<storage, read_write> normals: array<vec4<f32>>;
@group(0) @binding(5) var<storage, read> grid_uv: array<vec4<f32>>; // weighted (u, v, form.x, form.y), w = weight
@group(0) @binding(6) var<storage, read_write> uvform: array<vec4<f32>>;

@compute @workgroup_size(8, 8)
fn density_trace(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= params.dims.x || id.y >= params.dims.y) { return; }
    var best = 0.0;
    var best_idx = 0u;
    for (var z = 0u; z < params.dims.z; z++) {
        let idx = id.x + params.dims.x * (id.y + params.dims.y * z);
        if (grid[idx] > best) {
            best = grid[idx];
            best_idx = idx;
        }
    }
    let out = id.y * params.dims.x + id.x;
    mask[out] = select(0u, 1u, best > params.thresh);
    if (best > params.thresh) {
        let sum = grid_n[best_idx];
        let len = length(sum.xyz);
        normals[out] = vec4<f32>(select(vec3<f32>(0.0), sum.xyz / max(len, 1.0e-12), len > 1.0e-12), best);
        let packed = grid_uv[best_idx];
        let w = max(grid_n[best_idx].w, 1.0e-12);
        uvform[out] = vec4<f32>(packed.xyz / w, best);
    } else {
        normals[out] = vec4<f32>(0.0);
        uvform[out] = vec4<f32>(0.0);
    }
}
