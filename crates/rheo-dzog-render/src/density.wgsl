//! GPU density trace prototype (Phase 9.1c): march a coherence-density
//! grid front-to-back and emit the coverage mask. The density source is
//! the shell's anchored coherence splatted onto the grid (CPU reference
//! in the topology tests); this kernel is the GPU twin of that CPU
//! projection — max along the ray is exact, so parity is by construction.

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

@compute @workgroup_size(8, 8)
fn density_trace(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= params.dims.x || id.y >= params.dims.y) { return; }
    var best = 0.0;
    for (var z = 0u; z < params.dims.z; z++) {
        let idx = id.x + params.dims.x * (id.y + params.dims.y * z);
        best = max(best, grid[idx]);
    }
    mask[id.y * params.dims.x + id.x] = select(0u, 1u, best > params.thresh);
}
