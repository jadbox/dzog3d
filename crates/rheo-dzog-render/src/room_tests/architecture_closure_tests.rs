    use super::*;

    #[test]
    fn surface_shader_parses_and_has_no_role_or_descriptor_branches() {
        let source = room_shader_source();
        let module = naga::front::wgsl::parse_str(&source).expect("room.wgsl parses");
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .expect("room.wgsl validates");
        for (name, projected) in [
            ("visibility", visibility_shader_source(&source)),
            ("resolve", resolve_shader_source(&source)),
            ("transport", transport_shader_source(&source)),
            ("diagnostic", diagnostic_shader_source(&source)),
        ] {
            naga::front::wgsl::parse_str(&projected)
                .unwrap_or_else(|error| panic!("{name} projection: {error}"));
        }
        for forbidden in [
            "q2_role_reflectance",
            "arch_panel_height",
            "arch_brick_height",
            "ARCH_FORM_",
            "ROLE_LUMA_",
            "role_luma_base",
            "descriptor ==",
            "role ==",
            "let marble =",
            "hit.color.g",
            "material_micro",
            "synth_material_color",
            "holon_field_material",
            "use_field_texture",
            "field_material_lum",
            "* 3.25",
            "* 1.60",
            "else if (role ==",
            "is_floor =",
            "is_ceiling =",
        ] {
            assert!(
                !source.contains(forbidden),
                "semantic shading branch survives: {forbidden}"
            );
        }
        for required in [
            "struct SurfaceForm",
            "fn evaluate_micro_surface(",
            "fn surface_split_mode(",
            "SURFACE_FORM_SLOTS",
        ] {
            assert!(source.contains(required), "missing unified path: {required}");
        }
    }

    #[test]
    fn core_pre_space_provenance_gates_observed_pages() {
        let source = room_shader_source();
        let lookup = source
            .split("fn core_pre_space_at(")
            .nth(1)
            .expect("core_pre_space_at");
        assert!(
            lookup.contains("return vec4<f32>(local_radiance, hi.w, vals.w, vals.z);"),
            "core region lookup must expose observed provenance in z"
        );
        let gate_fn = source
            .split("fn hit_is_observed_support(")
            .nth(1)
            .expect("hit_is_observed_support");
        assert!(gate_fn.contains("holon_params.core_params.y > 0.5"));
        assert!(gate_fn.contains("let core = core_pre_space_at(hit.p);"));
        assert!(gate_fn.contains("core.x >= 0.0 && core.z < 0.5"));
    }

    #[test]
    fn surface_provenance_gates_observed_pages_before_sampling() {
        let source = room_shader_source();
        let function = source
            .split("fn surface_page_sample(")
            .nth(1)
            .expect("surface_page_sample");
        let gate = function.find("if (!observed_support").expect("provenance gate");
        let first_sample = function
            .find("textureSampleLevel(observed_textures")
            .expect("observed page sample");
        let field_sample = function
            .find("textureSampleLevel(field_atlas_tex")
            .expect("field atlas sample");
        assert!(gate < first_sample, "atlas is read before the provenance gate");
        assert!(gate < field_sample, "field atlas is read before the provenance gate");
        assert!(function.contains("let field_tile = form.appearance.y;"));
        assert!(function.contains("field_tile < FIELD_ATLAS_SLOTS"));
        assert!(function.contains("frame_coord / FIELD_PAGE_PERIOD"));
        assert!(!function.contains("fract(frame_coord * camera.field_tex.y)"));
        assert!(!function.contains("observed_textures, samp, atlas_uv, lod);\n        return AppearanceSample(true, sampled.rgb, false, true);"));
        assert!(source.contains("if (hit.page == 0xFFFFFFFDu || hit.synth == 4098u)"));
        assert!(!source.contains("synth == 4098u && camera.field_tex.x > 0.5"));
        assert!(source.contains("surface_origin_writes_evidence(form)"));
        let visibility = visibility_shader_source(&room_shader_source());
        assert!(!visibility.contains("fn shade("));
        assert!(!visibility.contains("ambient_field("));
    }

    #[test]
    fn field_atlas_owns_separate_texture_layout_and_mips() {
        assert_eq!(FIELD_ATLAS_COLUMNS * FIELD_ATLAS_ROWS, FIELD_ATLAS_SLOTS);
        assert_eq!(FIELD_ATLAS_SIZE, FIELD_TILE_SIZE * FIELD_ATLAS_COLUMNS);
        assert_eq!(FIELD_ATLAS_SLOTS, 256);
        // The observed material atlas keeps its legacy reserved row for the
        // old five swatches; production field tiles live in the separate atlas.
        assert_eq!(FIELD_ATLAS_TILES, 5);
        assert_eq!(material_tile_candidates().start, FIELD_ATLAS_TILES);
        assert_eq!(
            material_tile_candidates().end,
            OBSERVED_ATLAS_TILES * OBSERVED_ATLAS_TILES
        );
        assert_eq!(OBSERVED_ATLAS_TILES * OBSERVED_ATLAS_TILES, FIELD_ATLAS_SLOTS);
        let production = vec![128u8; FIELD_ATLAS_SIZE * FIELD_ATLAS_SIZE * 4];
        let chain = field_atlas_mip_chain(&production, FIELD_ATLAS_SIZE as u32, FIELD_ATLAS_SIZE as u32);
        assert_eq!(chain.len(), FIELD_ATLAS_MIPS);
        let again = field_atlas_mip_chain(&production, FIELD_ATLAS_SIZE as u32, FIELD_ATLAS_SIZE as u32);
        assert_eq!(chain, again, "field mip chain is not deterministic");
        for (level, (w, h, bytes)) in chain.iter().enumerate() {
            let expected = (FIELD_ATLAS_SIZE as u32) >> level;
            assert_eq!((*w, *h), (expected, expected));
            assert_eq!(bytes.len(), (w * h * 4) as usize);
            assert_eq!(*w % FIELD_ATLAS_COLUMNS as u32, 0);
            assert_eq!(*h % FIELD_ATLAS_ROWS as u32, 0);
        }
        // Legacy five-tile layout: 640x128 at origin (0,0), each CPU mip
        // keeps width 5 * tile_w and covers only row 0 columns 0..5.
        let legacy = vec![200u8; 640 * 128 * 4];
        let legacy_chain = field_atlas_mip_chain(&legacy, 640, 128);
        assert_eq!(legacy_chain.len(), FIELD_ATLAS_MIPS);
        for (level, (w, h, bytes)) in legacy_chain.iter().enumerate() {
            let tile_w = (128u32 >> level).max(1);
            assert_eq!(*w, FIELD_ATLAS_TILES as u32 * tile_w);
            assert_eq!(*h, tile_w);
            assert_eq!(bytes.len(), (w * h * 4) as usize);
        }
        let shader = room_shader_source();
        assert!(shader.contains("@group(0) @binding(64) var field_atlas_tex"));
        assert!(shader.contains("@group(0) @binding(65) var field_atlas_samp"));
        let function = shader
            .split("fn surface_page_sample(")
            .nth(1)
            .expect("surface_page_sample");
        assert!(function.contains("textureSampleLevel(field_atlas_tex, field_atlas_samp"));
    }

    #[test]
    fn architecture_bvh_orders_and_covers_all_triangles() {
        let tri = |x0: f32, x1: f32, role: f32| ObservedTriangle {
            p0: [x0, 0.0, 0.0, 0.0],
            p1: [x1, 0.0, 0.0, 0.0],
            p2: [x0, 1.0, 0.0, 0.0],
            normal: [0.0, 0.0, 1.0, -(4100.0 + role)],
            ..ObservedTriangle::default()
        };
        let triangles: Vec<ObservedTriangle> = (0..20)
            .map(|index| tri(index as f32 * 2.0, index as f32 * 2.0 + 1.0, 10.0))
            .collect();
        let node_base = 100u32;
        let (ordered, nodes, root) =
            RoomRenderer::build_architecture_bvh(&triangles, node_base);
        assert_eq!(ordered.len(), triangles.len());
        assert_eq!(root, node_base);
        assert!(!nodes.is_empty());
        assert!(nodes[0].min[0] <= 0.0 && nodes[0].max[0] >= 39.0);
        let mut seen = vec![0u8; triangles.len()];
        fn walk(nodes: &[ObservedNode], root: u32, base: u32, seen: &mut [u8]) {
            let index = (root - base) as usize;
            let node = nodes[index];
            if node.count > 0 {
                for offset in 0..node.count {
                    let tri_index = (node.first + offset) as usize;
                    assert!(tri_index < seen.len());
                    seen[tri_index] += 1;
                }
            } else {
                walk(nodes, node.first, base, seen);
                walk(nodes, node.right, base, seen);
            }
        }
        walk(&nodes, root, node_base, &mut seen);
        assert!(seen.iter().all(|count| *count == 1));
        assert!(
            ordered
                .iter()
                .all(|triangle| triangle.normal[3] <= -4100.0)
        );
    }

    fn architecture_bvh_ray_blocked(
        ordered: &[ObservedTriangle],
        nodes: &[ObservedNode],
        root: u32,
        node_base: u32,
        origin: [f32; 3],
        target: [f32; 3],
    ) -> bool {
        let d = [target[0] - origin[0], target[1] - origin[1], target[2] - origin[2]];
        let dist = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        let rd = [d[0] / dist, d[1] / dist, d[2] / dist];
        let inv = [1.0 / (rd[0] + 1.0e-9), 1.0 / (rd[1] + 1.0e-9), 1.0 / (rd[2] + 1.0e-9)];
        fn aabb(n: &ObservedNode, o: [f32; 3], inv: [f32; 3], tmax: f32) -> bool {
            let mut near = 0.0f32;
            let mut far = tmax;
            for axis in 0..3 {
                let t0 = (n.min[axis] - o[axis]) * inv[axis];
                let t1 = (n.max[axis] - o[axis]) * inv[axis];
                near = near.max(t0.min(t1));
                far = far.min(t0.max(t1));
            }
            far >= near
        }
        fn traverse(
            nodes: &[ObservedNode],
            ordered: &[ObservedTriangle],
            root: u32,
            node_base: u32,
            o: [f32; 3],
            rd: [f32; 3],
            inv: [f32; 3],
            tmax: f32,
            out: &mut bool,
        ) {
            let node = nodes[(root - node_base) as usize];
            if !aabb(&node, o, inv, tmax) { return; }
            if node.count > 0 {
                for i in 0..node.count {
                    let tri = &ordered[(node.first + i) as usize];
                    let p0 = [tri.p0[0], tri.p0[1], tri.p0[2]];
                    let p1 = [tri.p1[0], tri.p1[1], tri.p1[2]];
                    let p2 = [tri.p2[0], tri.p2[1], tri.p2[2]];
                    let e1 = [p1[0]-p0[0], p1[1]-p0[1], p1[2]-p0[2]];
                    let e2 = [p2[0]-p0[0], p2[1]-p0[1], p2[2]-p0[2]];
                    let pv = [rd[1]*e2[2]-rd[2]*e2[1], rd[2]*e2[0]-rd[0]*e2[2], rd[0]*e2[1]-rd[1]*e2[0]];
                    let det = e1[0]*pv[0]+e1[1]*pv[1]+e1[2]*pv[2];
                    if det.abs() < 1.0e-7 { continue; }
                    let invd = 1.0 / det;
                    let tv = [o[0]-p0[0], o[1]-p0[1], o[2]-p0[2]];
                    let u = (tv[0]*pv[0]+tv[1]*pv[1]+tv[2]*pv[2])*invd;
                    if !(-1.0e-6..=1.000001).contains(&u) { continue; }
                    let qv = [tv[1]*e1[2]-tv[2]*e1[1], tv[2]*e1[0]-tv[0]*e1[2], tv[0]*e1[1]-tv[1]*e1[0]];
                    let v = (rd[0]*qv[0]+rd[1]*qv[1]+rd[2]*qv[2])*invd;
                    if v < -1.0e-6 || u + v > 1.000001 { continue; }
                    let t = (e2[0]*qv[0]+e2[1]*qv[1]+e2[2]*qv[2])*invd;
                    if t > 1.0e-4 && t < tmax { *out = true; }
                }
            } else {
                traverse(nodes, ordered, node.first, node_base, o, rd, inv, tmax, out);
                traverse(nodes, ordered, node.right, node_base, o, rd, inv, tmax, out);
            }
        }
        let mut blocked = false;
        traverse(nodes, ordered, root, node_base, origin, rd, inv, dist - 0.05, &mut blocked);
        blocked
    }

    #[test]
    fn architecture_bvh_blocks_shadow_through_wall_not_around_it() {
        let wall = |z0: f32, z1: f32, y0: f32, y1: f32| {
            let mut a = ObservedTriangle {
                p0: [1.0, y0, z0, 0.0],
                p1: [1.0, y0, z1, 0.0],
                p2: [1.0, y1, z1, 0.0],
                normal: [1.0, 0.0, 0.0, -4110.0],
                ..ObservedTriangle::default()
            };
            let mut b = a;
            b.p1 = [1.0, y0, z0, 0.0];
            b.p2 = [1.0, y1, z0, 0.0];
            std::mem::swap(&mut a.p1, &mut b.p1);
            // Two triangles of one quad (both windings unnecessary for the test).
            vec![a, ObservedTriangle { p0: [1.0, y0, z0, 0.0], p1: [1.0, y1, z1, 0.0], p2: [1.0, y0, z1, 0.0], normal: [1.0, 0.0, 0.0, -4110.0], ..ObservedTriangle::default() }]
                .into_iter()
                .chain(std::iter::once(b))
                .collect::<Vec<_>>()
        };
        let triangles = wall(-1.0, 1.0, 0.0, 2.0);
        let (ordered, nodes, root) = RoomRenderer::build_architecture_bvh(&triangles, 40);
        assert!(
            architecture_bvh_ray_blocked(
                &ordered, &nodes, root, 40, [0.0, 1.0, 0.0], [2.0, 1.0, 0.0]
            ),
            "ray through wall is blocked"
        );
        assert!(
            !architecture_bvh_ray_blocked(
                &ordered, &nodes, root, 40, [0.0, 1.0, 2.0], [2.0, 1.0, 2.0]
            ),
            "ray around wall passes"
        );
    }

    #[test]
    fn feature_object_carrier_geometry_enters_architecture_shadow_bvh() {
        let observed = encode_architecture_provenance(rheo_dzog::provenance::Origin::Observed);
        let tri = |a: [f32; 3], b: [f32; 3], c: [f32; 3], normal: [f32; 3]| ObservedTriangle {
            p0: [a[0], a[1], a[2], 0.0],
            p1: [b[0], b[1], b[2], 0.0],
            p2: [c[0], c[1], c[2], observed],
            normal: [normal[0], normal[1], normal[2], -4106.0],
            uv0: [0.0, 38.0, 0.42, 0.0],
            uv1: [0.0, 38.0, 0.42, 0.0],
            uv2: [0.0, 38.0, 0.42, 0.0],
            ..ObservedTriangle::default()
        };
        // Object carrier box: front face (z = 0) and one bevel side (x = 0.2).
        let triangles = vec![
            tri([-0.2, 0.8, 0.0], [0.2, 0.8, 0.0], [0.2, 1.2, 0.0], [0.0, 0.0, 1.0]),
            tri([-0.2, 0.8, 0.0], [0.2, 1.2, 0.0], [-0.2, 1.2, 0.0], [0.0, 0.0, 1.0]),
            tri([0.2, 0.8, 0.0], [0.2, 0.8, 0.2], [0.2, 1.2, 0.2], [1.0, 0.0, 0.0]),
            tri([0.2, 0.8, 0.0], [0.2, 1.2, 0.2], [0.2, 1.2, 0.0], [1.0, 0.0, 0.0]),
        ];
        let (ordered, nodes, root) = RoomRenderer::build_architecture_bvh(&triangles, 70);
        assert_eq!(ordered.len(), triangles.len());
        assert!(
            architecture_bvh_ray_blocked(
                &ordered, &nodes, root, 70, [0.0, 1.0, -1.0], [0.0, 1.0, 1.0]
            ),
            "ray through the object carrier front is shadow-blocked"
        );
        assert!(
            architecture_bvh_ray_blocked(
                &ordered, &nodes, root, 70, [1.0, 1.0, 0.1], [-1.0, 1.0, 0.1]
            ),
            "ray through the object carrier bevel side is shadow-blocked"
        );
        assert!(
            !architecture_bvh_ray_blocked(
                &ordered, &nodes, root, 70, [0.6, 1.0, -1.0], [0.6, 1.0, 1.0]
            ),
            "ray beside the object carrier passes"
        );
    }

    #[test]
    fn field_transport_replaces_per_pixel_key_and_architecture_shadow_rays() {
        let source = room_shader_source();
        assert!(source.contains("arch_bvh: vec4<u32>"));
        assert!(!source.contains("fn architecture_occlusion("));
        assert!(!source.contains("let architectural_ceiling_spot"));
        assert!(!source.contains("let count = u32(camera.light_split.x);"));
        assert!(!source.contains("opaque_occlusion(p, light_i.position.xyz, n, i, true)"));
        assert!(source.contains("camera.arch_bvh.x"));
        assert!(source.contains("camera.arch_bvh.y"));
        assert!(!source.contains("camera.arch_bvh.z != 0u"));
        assert!(source.contains("@binding(44) var<storage, read> surface_forms"));
        assert!(source.contains("fn evaluate_micro_surface("));
    }

    #[test]
    fn exact_architecture_contact_ao_uses_bvh_rays_not_support_cells() {
        let source = room_shader_source();
        assert!(source.contains("fn trace_architecture_shadow("));
        assert!(source.contains("fn architecture_contact_ao("));
        assert!(source.contains("ARCH_CONTACT_AO_RAYS"));
        assert!(source.contains("trace_architecture_shadow(origin, dir, ARCH_CONTACT_AO_RADIUS)"));
        assert!(source.contains("abs(n.x) > 0.9"));
        assert!(source.contains("hit.arch_form > 0u && micro.emission <= 0.0"));
        assert!(source.contains("abs(n.y) >= 0.999"));
        assert!(source.contains("hit.arch_form == 0u"));
        assert!(!source.contains("ARCH_WEDGE_AO_STRENGTH"));
    }

    #[test]
    fn architecture_luminaire_and_trim_closure_is_compiled_into_the_form() {
        let source = room_shader_source();
        assert!(source.contains("arch6: vec4<f32>"));
        assert!(!source.contains("holon_params.arch6"));
        assert!(source.contains("holon_params.arch5.y"));
        let base = ArchitectureSurfaceInput {
            material_form: 36,
            form_scale: 0.3,
            roughness: 0.5,
            metallic: 0.0,
            albedo: [0.5, 0.3, 0.2],
            emission: 0.0,
            origin: rheo_dzog::provenance::Origin::Inferred,
            generation: 0,
            closure: [0.12, 0.88, 1.0, 0.38],
            field_atlas: None,
            spatial: None,
            order: None,
        };
        let a = compile_architecture_surface_form(&base).expect("trim form");
        let mut b_in = base;
        b_in.closure[2] = 1.6;
        b_in.closure[3] = 0.0;
        let b = compile_architecture_surface_form(&b_in).expect("trim form");
        assert!(a.albedo[..3] != b.albedo[..3], "trim closure did not change the form");
        let mut lamp = base;
        lamp.material_form = rheo_dzog::unfoldment::ARCH_FORM_LAMP;
        lamp.closure[1] = 1.4;
        let form = compile_architecture_surface_form(&lamp).expect("lamp form");
        assert!(form.optics[1] >= 1.4);
        assert!(source.contains("let sky_exposure = min(camera.up_pad.w, 1.0);"));
    }
