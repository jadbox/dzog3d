
struct Capsule {
    a: vec4<f32>,
    b: vec4<f32>,
    color: vec4<f32>,
    form: vec4<f32>,
};

struct ShadowParams {
    grid_min: vec4<f32>,
    grid_max: vec4<f32>,
    light: vec4<f32>,
    counts: vec4<u32>,
    dims: vec4<u32>, // xyz cells, w slot
};

@group(0) @binding(0) var<uniform> params: ShadowParams;
struct SectionTemplate {
    kind: u32,
    flags: u32,
    material: u32,
    provenance: u32,
    min: vec4<f32>,
    max: vec4<f32>,
    motion: vec4<f32>,
};

struct SectionInstance {
    template_index: u32,
    base: u32,
    count: u32,
    frame: u32,
    activity: vec4<f32>,
    activity2: vec4<f32>,
};

struct SectionTable {
    count: u32,
    template_count: u32,
    shadow_light_count: u32,
    pad0: u32,
    dims: vec3<u32>,
    pad1: u32,
    shadow_lights: vec4<u32>,
    templates: array<SectionTemplate, 64>,
    instances: array<SectionInstance, 128>,
};

@group(0) @binding(1) var<uniform> capsules: array<Capsule, 1024>;
@group(0) @binding(2) var<storage, read> section_table: SectionTable;
@group(0) @binding(3) var<storage, read_write> visibility: array<u32>;

fn ray_segment(ro: vec3<f32>, rd: vec3<f32>, a: vec3<f32>, b: vec3<f32>) -> vec2<f32> {
    let ba = b - a;
    let pa = ro - a;
    let rba = dot(rd, ba);
    let paba = dot(pa, ba);
    let rdra = dot(rd, rd);
    let denom = rdra * dot(ba, ba) - rba * rba;
    let s = select(0.0, clamp((rdra * paba - rba * dot(pa, rd)) / denom, 0.0, 1.0), abs(denom) > 1.0e-6);
    let q = a + ba * s;
    let t = max(dot(q - ro, rd), 0.0);
    return vec2<f32>(length(ro + rd * t - q), t);
}

@compute @workgroup_size(4, 4, 4)
fn shadow_field(@builtin(global_invocation_id) id: vec3<u32>) {
    let dims = params.dims.xyz;
    if (any(id >= dims)) {
        return;
    }
    let p = params.grid_min.xyz
        + (vec3<f32>(id) + vec3<f32>(0.5)) / vec3<f32>(dims)
            * (params.grid_max.xyz - params.grid_min.xyz);
    var visible = 1u;
    if (params.light.w > 0.5) {
        let offset = params.light.xyz - p;
        let distance = length(offset);
        if (distance > 1.0e-5) {
            let dir = offset / distance;
            let instance_count = min(section_table.count, 8u);
            for (var i = 0u; i < instance_count; i = i + 1u) {
                let instance = section_table.instances[i];
                if (instance.template_index >= section_table.template_count) {
                    continue;
                }
                let section = section_table.templates[instance.template_index];
                if (section.kind != 1u) {
                    continue;
                }
                let end = instance.base + instance.count;
                for (var c = instance.base; c < end; c = c + 1u) {
                    let capsule = capsules[c];
                    // Emissive sources and negative cavity carves are not occluders.
                    if (capsule.color.w > 0.0 || capsule.form.x < 0.0) {
                        continue;
                    }
                    // Small dynamic bodies are below the field's resolution: a
                    // single voxel would print a square. Their analytic
                    // capsule shadow is the correct representation.
                    let cell = (params.grid_max.x - params.grid_min.x) / f32(dims.x);
                    let r_max = max(capsule.a.w, capsule.b.w);
                    if (r_max < cell * 1.5) {
                        continue;
                    }
                    let hit = ray_segment(p, dir, capsule.a.xyz, capsule.b.xyz);
                    if (hit.x < r_max && hit.y < distance) {
                        visible = 0u;
                        break;
                    }
                }
                if (visible == 0u) {
                    break;
                }
            }
        }
    }
    let index = params.dims.w * dims.x * dims.y * dims.z
        + id.x + dims.x * (id.y + dims.y * id.z);
    visibility[index] = visible;
}
