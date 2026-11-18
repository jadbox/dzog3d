//! Depth-cube atlas: observed triangles rasterized from a light. Depth is the
//! view-forward component divided by `far` (a plane depth), because that value
//! interpolates correctly across a triangle and matches the major-axis
//! reference the camera compares against.

struct ObservedTri {
    p0: vec4<f32>,
    p1: vec4<f32>,
    p2: vec4<f32>,
    normal: vec4<f32>,
    albedo: vec4<f32>,
    uv0: vec4<f32>,
    uv1: vec4<f32>,
    uv2: vec4<f32>,
    corner_normals: array<vec4<f32>, 3>,
};

struct AtlasFace {
    view: mat4x4<f32>,
    light: vec4<f32>,
    far: vec4<f32>,
};

@group(0) @binding(0) var<storage, read> observed_tris: array<ObservedTri>;
@group(0) @binding(1) var<uniform> face: AtlasFace;

@vertex
fn vs_main(@builtin(vertex_index) vertex_index: u32) -> @builtin(position) vec4<f32> {
    let triangle = observed_tris[vertex_index / 3u];
    let corner = vertex_index % 3u;
    var p = triangle.p0.xyz;
    if (corner == 1u) {
        p = triangle.p1.xyz;
    } else if (corner == 2u) {
        p = triangle.p2.xyz;
    }
    let relative = p - face.light.xyz;
    let view = (face.view * vec4<f32>(relative, 1.0)).xyz;
    return vec4<f32>(view.x, view.y, (view.z / face.far.x) * view.z, view.z);
}
