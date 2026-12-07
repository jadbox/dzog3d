//! GPU sheet-topology derivation (v3 P4): the connectivity record the CPU
//! `Shell::connectivity` computes — structural components, a label per
//! sample ordered by component root, per-component `held`, and per-component
//! lowest sample (the rim/piece key).
//!
//! `topo_union` is one invocation running the CPU union-find in link order
//! (parents are order-dependent state, so the order is the algorithm);
//! every later stage is parallel and order-free. Labels follow the CPU
//! BTreeMap grouping: component index = rank of the component's root among
//! distinct roots ascending. Held follows the one boundary law (rigid:
//! touches the frame; membrane: a clamped sample), reduced with atomics —
//! OR and MIN reductions are exact, so the record is bit-identical to CPU.

struct Params {
    samples: u32,
    links: u32,
    cols: u32,
    rows: u32,
};

struct Params2 {
    boundary: u32, // 0 rigid, 1 membrane (Shell::Boundary order)
    pad0: u32,
    pad1: u32,
    pad2: u32,
};

@group(0) @binding(0) var<storage, read> links: array<vec4<u32>>; // a, b, kind disc, failed01
@group(0) @binding(1) var<storage, read_write> parent: array<u32>;
@group(0) @binding(2) var<storage, read_write> roots: array<u32>;
@group(0) @binding(3) var<storage, read_write> labels: array<u32>;
@group(0) @binding(4) var<storage, read_write> label_of_root: array<u32>;
@group(0) @binding(5) var<storage, read_write> held: array<atomic<u32>>;
@group(0) @binding(6) var<storage, read_write> keys: array<atomic<u32>>;
@group(0) @binding(7) var<storage, read> clamped: array<u32>;
@group(0) @binding(8) var<uniform> params: Params;
@group(0) @binding(9) var<uniform> params2: Params2;

const NONE: u32 = 0xffffffffu;

fn find(x0: u32) -> u32 {
    var root = x0;
    while (parent[root] != root) {
        root = parent[root];
    }
    var cursor = x0;
    while (parent[cursor] != cursor) {
        let next = parent[cursor];
        parent[cursor] = root;
        cursor = next;
    }
    return root;
}

fn root_of(x0: u32) -> u32 {
    var root = x0;
    while (parent[root] != root) {
        root = parent[root];
    }
    return root;
}

/// Sequential union-find in link order: the exact CPU `components` walk.
/// kind 0 = structural; failed links are severed relations.
@compute @workgroup_size(64)
fn topo_union(@builtin(global_invocation_id) gid: vec3<u32>) {
    if (gid.x != 0u || gid.y != 0u || gid.z != 0u) { return; }
    for (var i = 0u; i < params.samples; i++) {
        parent[i] = i;
    }
    for (var l = 0u; l < params.links; l++) {
        let link = links[l];
        if (link.w != 0u || link.z != 0u) { continue; }
        let a = find(link.x);
        let b = find(link.y);
        if (a != b) {
            parent[b] = a;
        }
    }
}

/// Final root per sample (read-only follow; no compression races).
@compute @workgroup_size(64)
fn topo_roots(@builtin(global_invocation_id) gid: vec3<u32>) {
    let i = gid.x;
    if (i >= params.samples) { return; }
    roots[i] = root_of(i);
}

/// First occurrence of each distinct root writes its rank: the count of
/// distinct roots smaller than it. This is the CPU BTreeMap key order.
@compute @workgroup_size(64)
fn topo_root_labels(@builtin(global_invocation_id) gid: vec3<u32>) {
    let i = gid.x;
    if (i >= params.samples) { return; }
    let r = roots[i];
    for (var j = 0u; j < i; j++) {
        if (roots[j] == r) { return; }
    }
    var rank = 0u;
    for (var j = 0u; j < params.samples; j++) {
        let rj = roots[j];
        if (rj >= r) { continue; }
        var first = true;
        for (var k = 0u; k < j; k++) {
            if (roots[k] == rj) {
                first = false;
                break;
            }
        }
        if (first) {
            rank += 1u;
        }
    }
    label_of_root[r] = rank;
}

@compute @workgroup_size(64)
fn topo_labels(@builtin(global_invocation_id) gid: vec3<u32>) {
    let i = gid.x;
    if (i >= params.samples) { return; }
    labels[i] = label_of_root[roots[i]];
}

/// Per-component held (atomic OR of the boundary law) and key (atomic MIN
/// sample index): both reductions are exact in any thread order.
@compute @workgroup_size(64)
fn topo_held_keys(@builtin(global_invocation_id) gid: vec3<u32>) {
    let i = gid.x;
    if (i >= params.samples) { return; }
    let label = labels[i];
    if (label == NONE) { return; }
    atomicMin(&keys[label], i);
    var held_sample = false;
    if (params2.boundary == 1u) {
        held_sample = clamped[i] != 0u;
    } else {
        let row = i / params.cols;
        let col = i % params.cols;
        held_sample = row == 0u || (row + 1u) == params.rows || col == 0u || (col + 1u) == params.cols;
    }
    if (held_sample) {
        atomicOr(&held[label], 1u);
    }
}
