    use super::*;

    #[test]
    fn dense_readback_probes_the_cell_grid() {
        let dims = [4, 3, 2];
        let stride = 16;
        let mut atlas = vec![0u8; stride * dims[1] * dims[2]];
        let put = |atlas: &mut Vec<u8>, x: usize, y: usize, z: usize, value: [u8; 3]| {
            let index = z * stride * dims[1] + y * stride + x * 4;
            atlas[index..index + 3].copy_from_slice(&value);
        };
        put(&mut atlas, 1, 2, 1, [51, 102, 153]);
        let readback = GiReadback {
            dims,
            room_min: [0.0; 3],
            room_max: [4.0, 3.0, 2.0],
            scale: 1.0,
            atlas,
            atlas_dims: dims,
            atlas_stride: stride,
            texel_bytes: 4,
            sparse: false,
            brick_dims: [0; 3],
            brick_index: Vec::new(),
        };
        let value = readback.probe([1, 2, 1]).expect("dense cell");
        assert!((value[0] - 51.0 / 255.0).abs() < 1.0e-6);
        assert!((value[1] - 102.0 / 255.0).abs() < 1.0e-6);
        assert!((value[2] - 153.0 / 255.0).abs() < 1.0e-6);
        // A clamped edge cell is readable, not a hole.
        assert!(readback.probe([99, 99, 99]).is_some());
    }

    #[test]
    fn sparse_readback_reports_evicted_bricks_as_none() {
        let dims = [4, 4, 4];
        let readback = GiReadback {
            dims,
            room_min: [0.0; 3],
            room_max: [1.0; 3],
            scale: 1.0,
            atlas: vec![255u8; 8 * 8 * 4 * 4],
            atlas_dims: [32, 32, 4],
            atlas_stride: 128,
            texel_bytes: 4,
            sparse: true,
            brick_dims: [1, 1, 1],
            brick_index: vec![0],
        };
        assert!(readback.probe([0, 0, 0]).is_none());
    }

    #[test]
    fn gi_albedo_carries_the_observed_boundary_colour() {
        // One red triangle in the centre cell, a grey fallback elsewhere.
        let triangle = ObservedTriangle {
            p0: [-1.0, 0.0, -1.0, 0.0],
            p1: [1.0, 0.0, -1.0, 0.0],
            p2: [0.0, 0.0, 1.0, 0.0],
            normal: [0.0, 1.0, 0.0, 0.0],
            albedo: [0.9, 0.05, 0.05, 0.0],
            uv0: [0.0; 4],
            uv1: [0.0; 4],
            uv2: [0.0; 4],
            corner_normals: [[0.0; 4]; 3],
        };
        let observed = ObservedGeometry {
            triangles: std::sync::Arc::new(vec![triangle]),
            vertex_indices: std::sync::Arc::new(Vec::new()),
            nodes: std::sync::Arc::new(Vec::new()),
            lightmaps: std::sync::Arc::new(Vec::new()),
            caustic: std::sync::Arc::new(Vec::new()),
            page_roots: Vec::new(),
            page_tri_base: Vec::new(),
            page_tri_count: Vec::new(),
            page_resident: Vec::new(),
            base_page: false,
            generation: 0,
            geometry_generation: 1,
            textures: std::sync::Arc::new(Vec::new()),
            texture_hash: 0,
            material_textures: std::sync::Arc::new(Vec::new()),
            synthetic: std::sync::Arc::new(Vec::new()),
        };
        let dims = [2, 1, 2];
        let volume = build_gi_albedo(
            &[],
            &[],
            Some(&observed),
            None,
            None,
            [-2.0, -1.0, -2.0],
            [2.0, 1.0, 2.0],
            dims,
            0.5,
        );
        assert_eq!(volume.len(), dims[0] * dims[1] * dims[2] * 4);
        let mut red_cells = 0;
        let mut grey_cells = 0;
        for index in 0..(dims[0] * dims[1] * dims[2]) {
            let [r, g, b, a] = [
                volume[index * 4],
                volume[index * 4 + 1],
                volume[index * 4 + 2],
                volume[index * 4 + 3],
            ];
            assert_eq!(a, 255);
            if r > g + 40 && r > b + 40 {
                red_cells += 1;
            }
            if r == g && g == b {
                grey_cells += 1;
            }
        }
        assert!(red_cells >= 1, "the red boundary must colour its cells");
        // Uncovered cells take the scene's mean observed form; only a scene
        // with no observed geometry keeps the grey fallback.
        assert_eq!(grey_cells, 0, "the support base is the scene's form");
    }

    #[test]
    fn emissive_boundaries_become_lights_once() {
        let ball = Capsule::new(
            [0.0, 2.0, 1.5],
            [0.0, 2.0, 1.5],
            0.16,
            [0.75, 0.92, 1.0],
            4.0,
        );
        let derived = derived_emissive_lights(&[ball], &[]);
        assert_eq!(derived.len(), 1, "the ball is a source");
        assert!(derived[0].intensity > 0.0);
        assert_eq!(derived[0].color, ball.material.albedo);

        let bead = Capsule {
            radius: 0.03,
            material: MaterialSection {
                emission: 1.5,
                ..ball.material
            },
            ..ball
        };
        assert!(
            derived_emissive_lights(&[bead], &[]).is_empty(),
            "a small bead stays shading-only"
        );

        // One owner: the flash light already covers the emissive sphere.
        let flash = RoomLight {
            position: [0.0, 2.0, 1.6],
            color: [1.0, 0.75, 0.25],
            intensity: 18.0,
            radius: 0.25,
            direction: [0.0; 3],
            outer_cos: -1.0,
            inner_cos: -1.0,
            shadows: false,
            caustics: false,
            room: 0,
        };
        assert!(
            derived_emissive_lights(&[ball], &[flash]).is_empty(),
            "a paired emitter must not double count"
        );
    }

    #[test]
    fn material_pool_evicts_by_residency_and_labels_absence() {
        let mut pool = MaterialPool::new(4);
        let used = |values: &[u32]| values.iter().copied().collect();
        pool.assign(&used(&[0, 1, 2, 3]));
        assert_eq!(pool.resident.len(), 4);
        assert_eq!(pool.absent, 0);
        // A fifth live material has no slot while all four are used.
        pool.assign(&used(&[0, 1, 2, 3, 4]));
        assert_eq!(pool.absent, 1, "the over-budget material is labelled");
        // Leave 0 and 1 behind; two new materials take their slots and no
        // live material is evicted.
        pool.assign(&used(&[2, 3, 4, 5]));
        assert_eq!(pool.resident.len(), 4);
        assert!(pool.slot_of(0).is_none() && pool.slot_of(1).is_none());
        assert!(pool.slot_of(2).is_some() && pool.slot_of(5).is_some());
        assert_eq!(pool.evicted, 2);
    }

    #[test]
    fn static_emissive_sections_derive_lights_once() {
        let material = crate::room::MaterialSection {
            albedo: [0.9, 0.4, 0.2],
            emission: 6.0,
            ..Default::default()
        };
        let bright = Sphere {
            center: [1.0, 2.0, 3.0],
            radius: 0.4,
            material,
            surface: None,
        };
        let lights = derived_scene_lights(&[bright], &[], &[]);
        assert_eq!(lights.len(), 1, "a bright static sphere is a source");
        assert_eq!(lights[0].color, material.albedo);
        assert!(lights[0].intensity > 0.0);

        let dim = Sphere {
            radius: 0.03,
            ..bright
        };
        assert!(derived_scene_lights(&[dim], &[], &[]).is_empty());

        let paired = RoomLight {
            position: [1.0, 2.0, 3.1],
            color: [1.0; 3],
            intensity: 4.0,
            radius: 0.2,
            direction: [0.0; 3],
            outer_cos: -1.0,
            inner_cos: -1.0,
            shadows: false,
            caustics: false,
            room: 0,
        };
        assert!(
            derived_scene_lights(&[bright], &[], &[paired]).is_empty(),
            "an authored light owns the emitter"
        );
    }

    #[test]
    fn emissive_mesh_derives_the_same_light_as_an_equivalent_capsule() {
        let material = SyntheticMaterial {
            base: [0.9, 0.5, 0.2],
            ..Default::default()
        };
        // A 1 x 1 emissive quad: area 1, emission 5.
        let emit = |points: [[f32; 4]; 3]| ObservedTriangle {
            p0: points[0],
            p1: points[1],
            p2: points[2],
            normal: [0.0, 0.0, 1.0, -2.0],
            albedo: [material.base[0], material.base[1], material.base[2], 5.0],
            uv0: [0.0; 4],
            uv1: [0.0; 4],
            uv2: [0.0; 4],
            corner_normals: [[0.0; 4]; 3],
        };
        let triangles = vec![
            emit([
                [-0.5, 0.0, 0.0, 0.0],
                [0.5, 0.0, 0.0, 0.0],
                [0.5, 1.0, 0.0, 0.0],
            ]),
            emit([
                [-0.5, 0.0, 0.0, 0.0],
                [0.5, 1.0, 0.0, 0.0],
                [-0.5, 1.0, 0.0, 0.0],
            ]),
        ];
        let observed = ObservedGeometry {
            triangles: std::sync::Arc::new(triangles),
            vertex_indices: std::sync::Arc::new(Vec::new()),
            nodes: std::sync::Arc::new(Vec::new()),
            lightmaps: std::sync::Arc::new(Vec::new()),
            caustic: std::sync::Arc::new(Vec::new()),
            page_roots: Vec::new(),
            page_tri_base: Vec::new(),
            page_tri_count: Vec::new(),
            page_resident: Vec::new(),
            base_page: false,
            generation: 0,
            geometry_generation: 1,
            textures: std::sync::Arc::new(Vec::new()),
            texture_hash: 0,
            material_textures: std::sync::Arc::new(Vec::new()),
            synthetic: std::sync::Arc::new(vec![material]),
        };
        let lights = derived_observed_lights(&observed, &[material], &[]);
        assert_eq!(lights.len(), 1);
        let radius = (1.0 / std::f32::consts::PI).sqrt();
        let capsule = derived_emissive_lights(
            &[Capsule::new(
                [0.0, 0.5, 0.0],
                [0.0, 0.5, 0.0],
                radius,
                material.base,
                5.0,
            )],
            &[],
        );
        assert_eq!(capsule.len(), 1);
        assert!(
            (lights[0].intensity - capsule[0].intensity).abs() < 1.0e-3,
            "mesh {} vs capsule {}",
            lights[0].intensity,
            capsule[0].intensity
        );
        assert_eq!(lights[0].color, material.base);
        // Below the floor: no light.
        let dim = ObservedGeometry {
            triangles: std::sync::Arc::new(vec![emit([
                [-0.5, 0.0, 0.0, 0.0],
                [0.5, 0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0, 0.0],
            ])]),
            vertex_indices: std::sync::Arc::new(Vec::new()),
            ..observed.clone()
        };
        let mut dim_triangles = (*dim.triangles).clone();
        dim_triangles[0].albedo[3] = 0.05;
        let dim = ObservedGeometry {
            triangles: std::sync::Arc::new(dim_triangles),
            ..dim
        };
        assert!(derived_observed_lights(&dim, &[material], &[]).is_empty());
    }

    #[test]
    fn emissive_mesh_splits_disjoint_regions_of_one_material() {
        let material = SyntheticMaterial {
            base: [0.9, 0.5, 0.2],
            ..Default::default()
        };
        let emit = |points: [[f32; 4]; 3]| ObservedTriangle {
            p0: points[0],
            p1: points[1],
            p2: points[2],
            normal: [0.0, 0.0, 1.0, -2.0],
            albedo: [material.base[0], material.base[1], material.base[2], 5.0],
            uv0: [0.0; 4],
            uv1: [0.0; 4],
            uv2: [0.0; 4],
            corner_normals: [[0.0; 4]; 3],
        };
        // Two 1 x 1 quads that share the material but no vertex.
        let mut triangles = Vec::new();
        for x in [-2.0f32, 2.0] {
            triangles.push(emit([
                [x - 0.5, 0.0, 0.0, 0.0],
                [x + 0.5, 0.0, 0.0, 0.0],
                [x + 0.5, 1.0, 0.0, 0.0],
            ]));
            triangles.push(emit([
                [x - 0.5, 0.0, 0.0, 0.0],
                [x + 0.5, 1.0, 0.0, 0.0],
                [x - 0.5, 1.0, 0.0, 0.0],
            ]));
        }
        let observed = ObservedGeometry {
            triangles: std::sync::Arc::new(triangles),
            vertex_indices: std::sync::Arc::new(Vec::new()),
            nodes: std::sync::Arc::new(Vec::new()),
            lightmaps: std::sync::Arc::new(Vec::new()),
            caustic: std::sync::Arc::new(Vec::new()),
            page_roots: Vec::new(),
            page_tri_base: Vec::new(),
            page_tri_count: Vec::new(),
            page_resident: Vec::new(),
            base_page: false,
            generation: 0,
            geometry_generation: 1,
            textures: std::sync::Arc::new(Vec::new()),
            texture_hash: 0,
            material_textures: std::sync::Arc::new(Vec::new()),
            synthetic: std::sync::Arc::new(vec![material]),
        };
        let lights = derived_observed_lights(&observed, &[material], &[]);
        assert_eq!(
            lights.len(),
            2,
            "one material, two disjoint props: {:?}",
            lights
                .iter()
                .map(|light| light.position)
                .collect::<Vec<_>>()
        );
        let mut centers: Vec<f32> = lights.iter().map(|light| light.position[0]).collect();
        centers.sort_by(f32::total_cmp);
        assert!((centers[0] + 2.0).abs() < 1.0e-3, "{centers:?}");
        assert!((centers[1] - 2.0).abs() < 1.0e-3, "{centers:?}");
        // Each region carries one quad's power, not the pair's.
        let radius = (1.0 / std::f32::consts::PI).sqrt();
        let one = derived_emissive_lights(
            &[Capsule::new(
                [-2.0, 0.5, 0.0],
                [-2.0, 0.5, 0.0],
                radius,
                material.base,
                5.0,
            )],
            &[],
        );
        assert_eq!(one.len(), 1);
        for light in &lights {
            assert!(
                (light.intensity - one[0].intensity).abs() < 1.0e-3,
                "region {} vs one quad {}",
                light.intensity,
                one[0].intensity
            );
        }
    }

    #[test]
    fn emissive_mesh_joins_shared_edges_not_nearby_props() {
        let material = SyntheticMaterial {
            base: [0.9, 0.5, 0.2],
            ..Default::default()
        };
        let emit = |points: [[f32; 4]; 3]| ObservedTriangle {
            p0: points[0],
            p1: points[1],
            p2: points[2],
            normal: [0.0, 0.0, 1.0, -2.0],
            albedo: [material.base[0], material.base[1], material.base[2], 5.0],
            uv0: [0.0; 4],
            uv1: [0.0; 4],
            uv2: [0.0; 4],
            corner_normals: [[0.0; 4]; 3],
        };
        let quad = |x0: f32, x1: f32| {
            [
                emit([
                    [x0, 0.0, 0.0, 0.0],
                    [x1, 0.0, 0.0, 0.0],
                    [x1, 1.0, 0.0, 0.0],
                ]),
                emit([
                    [x0, 0.0, 0.0, 0.0],
                    [x1, 1.0, 0.0, 0.0],
                    [x0, 1.0, 0.0, 0.0],
                ]),
            ]
        };
        let observed = |triangles: Vec<ObservedTriangle>| ObservedGeometry {
            triangles: std::sync::Arc::new(triangles),
            vertex_indices: std::sync::Arc::new(Vec::new()),
            nodes: std::sync::Arc::new(Vec::new()),
            lightmaps: std::sync::Arc::new(Vec::new()),
            caustic: std::sync::Arc::new(Vec::new()),
            page_roots: Vec::new(),
            page_tri_base: Vec::new(),
            page_tri_count: Vec::new(),
            page_resident: Vec::new(),
            base_page: false,
            generation: 0,
            geometry_generation: 1,
            textures: std::sync::Arc::new(Vec::new()),
            texture_hash: 0,
            material_textures: std::sync::Arc::new(Vec::new()),
            synthetic: std::sync::Arc::new(vec![material]),
        };
        // A shared edge is the same published corners: one emitter.
        let mut shared = quad(-0.5, 0.5).to_vec();
        shared.extend(quad(0.5, 1.5));
        let joined = derived_observed_lights(&observed(shared), &[material], &[]);
        assert_eq!(joined.len(), 1, "a shared edge must join: {joined:?}");
        // A 4e-5 seam (below the old 0.1 mm grid) is a gap: two emitters.
        let gap = 4.0e-5f32;
        let mut apart = quad(-0.5, 0.5).to_vec();
        apart.extend(quad(0.5 + gap, 1.5 + gap));
        let split = derived_observed_lights(&observed(apart), &[material], &[]);
        assert_eq!(
            split.len(),
            2,
            "a sub-0.1 mm seam must stay two props: {:?}",
            split.iter().map(|light| light.position).collect::<Vec<_>>()
        );
        let mut centers: Vec<f32> = split.iter().map(|light| light.position[0]).collect();
        centers.sort_by(f32::total_cmp);
        assert!(centers[0] < 0.1 && centers[1] > 0.9, "{centers:?}");
    }

    #[test]
    fn emissive_mesh_joins_by_published_vertex_indices() {
        let material = SyntheticMaterial {
            base: [0.9, 0.5, 0.2],
            ..Default::default()
        };
        let emit = |points: [[f32; 4]; 3]| ObservedTriangle {
            p0: points[0],
            p1: points[1],
            p2: points[2],
            normal: [0.0, 0.0, 1.0, -2.0],
            albedo: [material.base[0], material.base[1], material.base[2], 5.0],
            uv0: [0.0; 4],
            uv1: [0.0; 4],
            uv2: [0.0; 4],
            corner_normals: [[0.0; 4]; 3],
        };
        let observed =
            |triangles: Vec<ObservedTriangle>, indices: Vec<[u32; 3]>| ObservedGeometry {
                triangles: std::sync::Arc::new(triangles),
                vertex_indices: std::sync::Arc::new(indices),
                nodes: std::sync::Arc::new(Vec::new()),
                lightmaps: std::sync::Arc::new(Vec::new()),
                caustic: std::sync::Arc::new(Vec::new()),
                page_roots: Vec::new(),
                page_tri_base: Vec::new(),
                page_tri_count: Vec::new(),
                page_resident: Vec::new(),
                base_page: false,
                generation: 0,
                geometry_generation: 1,
                textures: std::sync::Arc::new(Vec::new()),
                texture_hash: 0,
                material_textures: std::sync::Arc::new(Vec::new()),
                synthetic: std::sync::Arc::new(vec![material]),
            };
        let one_ulp = f32::from_bits(0.5f32.to_bits() + 1);
        let quad = |x0: f32, x1: f32| {
            [
                emit([
                    [x0, 0.0, 0.0, 0.0],
                    [x1, 0.0, 0.0, 0.0],
                    [x1, 1.0, 0.0, 0.0],
                ]),
                emit([
                    [x0, 0.0, 0.0, 0.0],
                    [x1, 1.0, 0.0, 0.0],
                    [x0, 1.0, 0.0, 0.0],
                ]),
            ]
        };
        // Shared ids, 1-ULP-different positions: the table is authoritative.
        let mut near = quad(0.0, 0.5).to_vec();
        near.extend(quad(one_ulp, 1.5));
        let ids = vec![[0, 1, 2], [0, 2, 3], [1, 4, 5], [1, 5, 2]];
        assert_eq!(
            derived_observed_lights(&observed(near, ids), &[material], &[]).len(),
            1,
            "a shared vertex id must join even when the published corner differs by 1 ULP"
        );
        // Identical positions, distinct ids: the table says two props.
        let mut apart = quad(0.0, 0.5).to_vec();
        apart.extend(quad(0.5, 1.5));
        let ids = vec![[0, 1, 2], [0, 2, 3], [6, 4, 5], [6, 5, 7]];
        assert_eq!(
            derived_observed_lights(&observed(apart, ids), &[material], &[]).len(),
            2,
            "distinct vertex ids must stay two props even at identical positions"
        );
    }

    #[cfg(test)]
    mod shadow_selection_tests {
        use super::*;

        #[test]
        fn two_strongest_shadow_lights_take_the_slots() {
            let light = |intensity: f32, shadows: bool| RoomLight {
                position: [0.0; 3],
                color: [1.0; 3],
                intensity,
                radius: 0.1,
                direction: [0.0; 3],
                outer_cos: -1.0,
                inner_cos: -1.0,
                shadows,
                caustics: false,
                room: 0,
            };
            let lights = [light(10.0, false), light(5.0, true), light(7.0, true)];
            assert_eq!(
                select_shadow_lights(&lights, true),
                [Some(2), Some(1), None, None]
            );
            assert_eq!(select_shadow_lights(&lights, false), [None; 4]);
            let one = [light(3.0, true), light(1.0, false)];
            assert_eq!(
                select_shadow_lights(&one, true),
                [Some(0), None, None, None]
            );
        }

        #[test]
        fn shadow_budget_limits_dispatched_strata() {
            let light = |intensity: f32, shadows: bool| RoomLight {
                position: [0.0; 3],
                color: [1.0; 3],
                intensity,
                radius: 0.1,
                direction: [0.0; 3],
                outer_cos: -1.0,
                inner_cos: -1.0,
                shadows,
                caustics: false,
                room: 0,
            };
            let lights = [
                light(10.0, false),
                light(5.0, true),
                light(7.0, true),
                light(9.0, true),
            ];
            assert_eq!(
                select_shadow_lights_budgeted(&lights, true, 2),
                [Some(3), Some(2), None, None]
            );
            assert_eq!(
                select_shadow_lights_budgeted(&lights, true, 1),
                [Some(3), None, None, None]
            );
            assert_eq!(select_shadow_lights_budgeted(&lights, false, 2), [None; 4]);
        }
    }
