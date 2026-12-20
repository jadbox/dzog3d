//! Minimal Naga call-graph repro for the false `opaque_occlusion_dir`
//! recursion seen when a mesh section is routed through `trace_sections`.

#[test]
fn room_shader_parses() {
    let src = rheo_dzog_render::room::room_shader_source();
    naga::front::wgsl::parse_str(&src).expect("room shader must parse");
}

#[test]
fn opaque_sections_call_graph_parses() {
    let src = r#"
        struct Hit {
            valid: bool,
            t: f32,
            glass: u32,
        };

        fn trace_observed(tmax: f32) -> Hit {
            var hit: Hit;
            hit.valid = false;
            hit.t = tmax;
            hit.glass = 0u;
            return hit;
        }

        fn trace_sections(tmax: f32) -> Hit {
            return trace_observed(tmax);
        }

        fn opaque_occlusion_dir(distance: f32) -> f32 {
            let blocked = trace_sections(distance);
            if (blocked.valid && blocked.glass == 0u) {
                return 0.0;
            }
            return 1.0;
        }

        fn trace(tmax: f32) -> Hit {
            return trace_observed(tmax);
        }

        fn gi_direct_at(distance: f32) -> f32 {
            let occlusion = opaque_occlusion_dir(distance);
            let hit = trace(distance);
            return occlusion + hit.t;
        }

        @compute @workgroup_size(1)
        fn main() {
            let value = gi_direct_at(1.0);
        }
    "#;
    naga::front::wgsl::parse_str(src).expect("minimal call graph must parse");
}

#[test]
fn mesh_section_route_recursion_repro() {
    let mut src = rheo_dzog_render::room::room_shader_source();
    let anchor = "fn trace_observed(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> Hit {";
    let section = r#"
        fn trace_sections(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> Hit {
            var hit = empty_hit(tmax);
            let mesh = trace_observed(ro, rd, tmax);
            if (mesh.valid) {
                hit = mesh;
            }
            let implicit_hit = trace_implicit(ro, rd, tmax, 0u, 0u);
            if (implicit_hit.valid && implicit_hit.t < hit.t) {
                hit = implicit_hit;
            }
            return hit;
        }
    "#;
    src = src.replace(anchor, &format!("{section}{anchor}"));
    src = src.replace(
        "let blocked = trace_observed(origin, dir, distance);",
        "let blocked = trace_sections(origin, dir, distance);",
    );
    src = src.replace(
        "    var hit = intersect_room(ro, rd);",
        "    var hit = intersect_room(ro, rd);\n    let extra = trace_sections(ro, rd, 1.0e6);",
    );
    src = src.replace(
        "        return trace_observed(ro, rd, 1.0e6);",
        "        return empty_hit(1.0e6);",
    );
    let result = naga::front::wgsl::parse_str(&src);
    assert!(
        result.is_ok(),
        "mesh section route must not recurse: {result:?}"
    );
}
