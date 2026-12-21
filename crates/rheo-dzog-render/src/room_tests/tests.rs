    use super::*;

    fn page_chart(min: [f32; 3], max: [f32; 3], sources: u32) -> FieldChart {
        FieldChart {
            min,
            max,
            sources,
            priority: 1.0,
            medium_density: 0.0,
            medium_radius: 1.0,
            medium_albedo: [1.0; 3],
            medium_extinction: 0.0,
            medium_form: true,
            gi_albedo: [0.5; 3],
        }
    }

    #[test]
    fn material_tiles_exclude_field_swatch_columns() {
        let capacity = OBSERVED_ATLAS_TILES * OBSERVED_ATLAS_TILES;
        let candidates: Vec<usize> = material_tile_candidates().collect();
        assert_eq!(candidates.len(), capacity - FIELD_ATLAS_TILES);
        assert_eq!(candidates.first().copied(), Some(FIELD_ATLAS_TILES));
        assert_eq!(candidates.last().copied(), Some(capacity - 1));
        for tile in 0..FIELD_ATLAS_TILES {
            assert!(!candidates.contains(&tile), "field tile {tile} is allocatable");
        }
        for tile in FIELD_ATLAS_TILES..capacity {
            assert!(candidates.contains(&tile), "material tile {tile} is missing");
        }
        // Shader grid indexing: tile % 16 is column, tile / 16 is row. A
        // material tile can only share row 0 with the field when its column
        // lies outside the reserved field columns.
        for tile in material_tile_candidates() {
            let column = tile % OBSERVED_ATLAS_TILES;
            let row = tile / OBSERVED_ATLAS_TILES;
            assert!(row < OBSERVED_ATLAS_TILES && column < OBSERVED_ATLAS_TILES);
            assert!(row > 0 || column >= FIELD_ATLAS_TILES);
        }
        // Field mips keep width `FIELD_ATLAS_TILES * lw`, so at every level
        // they cover only row 0 columns 0..FIELD_ATLAS_TILES (tiles 0..5).
        let mut level_w = OBSERVED_TEXTURE_SIZE * FIELD_ATLAS_TILES;
        let mut tile_w = OBSERVED_TEXTURE_SIZE;
        for _ in 1..8 {
            level_w = (level_w / 2).max(1);
            tile_w = (tile_w / 2).max(1);
            assert_eq!(level_w, FIELD_ATLAS_TILES * tile_w);
        }
    }

    #[test]
    fn terrain_height_form_is_scale_invariant() {
        let at = [0.3, 0.0, 0.4];
        let cell = 0.25;
        // Height above the datum: the relation the dust projection measures.
        let relief = |scale: f32| {
            move |p: [f32; 3]| {
                let dx = p[0] - 0.3;
                let dz = p[2] - 0.4;
                scale * (-(dx * dx + dz * dz) * 2.0).exp()
            }
        };
        let a = rheo_dzog::form::sample_at(at, [cell, 0.0, cell], 1.0e-6, relief(0.5));
        let b = rheo_dzog::form::sample_at(at, [cell, 0.0, cell], 1.0e-6, relief(1.0));
        assert!((a.curvature - b.curvature).abs() < 1.0e-4);
        assert!((a.focus() - b.focus()).abs() < 1.0e-5);
        assert!(a.curvature.abs() > 1.0e-3, "the support is flat");
        let flat = rheo_dzog::form::sample_at(at, [cell, 0.0, cell], 1.0e-6, |_| 0.0);
        assert!(flat.curvature.abs() < 1.0e-6);
    }

    #[test]
    fn scatter_source_form_is_scale_invariant() {
        let at = [0.5, 0.5, 0.5];
        let cell = 0.05;
        let source = |scale: f32| {
            move |p: [f32; 3]| {
                let dx = p[0] - 0.5;
                let dy = p[1] - 0.5;
                let dz = p[2] - 0.5;
                scale * (-(dx * dx + dy * dy + dz * dz) * 8.0).exp()
            }
        };
        let a = rheo_dzog::form::sample_at(at, [cell; 3], 1.0e-6, source(1.0));
        let b = rheo_dzog::form::sample_at(at, [cell; 3], 1.0e-6, source(2.0));
        assert!((a.curvature - b.curvature).abs() < 1.0e-4);
        assert!((a.focus() - b.focus()).abs() < 1.0e-5);
        assert!(a.curvature.abs() > 1.0e-3, "the probe is flat");
    }

    #[test]
    fn medium_form_is_scale_invariant() {
        let center = [0.0, 1.0, 0.0];
        let radius = 2.0f32;
        let cell = radius / 32.0;
        let at = [1.0, 1.0, 0.0];
        let field = |density: f32| {
            move |p: [f32; 3]| {
                let dx = p[0] - center[0];
                let dy = p[1] - center[1];
                let dz = p[2] - center[2];
                let r = (dx * dx + dy * dy + dz * dz).sqrt();
                density * (1.0 - r / radius).max(0.0)
            }
        };
        let a = rheo_dzog::form::sample_at(at, [cell; 3], 1.0e-6, field(0.12));
        let b = rheo_dzog::form::sample_at(at, [cell; 3], 1.0e-6, field(0.24));
        assert!((a.curvature - b.curvature).abs() < 1.0e-4);
        assert!((a.focus() - b.focus()).abs() < 1.0e-5);
        let flat = rheo_dzog::form::sample_at(at, [cell; 3], 1.0e-6, |_| 0.12);
        assert!(flat.curvature.abs() < 1.0e-4);
        assert_eq!(flat.focus(), 1.0);
    }

    #[test]
    fn chart_source_words_support_more_than_32_lights() {
        let chart = page_chart([0.0; 3], [10.0; 3], 0);
        let lights: Vec<RoomLight> = (0..40)
            .map(|index| RoomLight {
                position: [0.5 + index as f32 * 0.1, 0.5, 0.5],
                radius: 0.05,
                intensity: 1.0,
                ..Default::default()
            })
            .collect();
        let words = chart_source_words(&chart, &lights);
        assert_eq!(words[0], u32::MAX, "lights 0..31 are in word 0");
        assert_eq!(words[1], 0xFF, "lights 32..39 are in word 1");
    }

    #[test]
    fn chart_source_words_follow_support_not_the_array_index() {
        let chart = page_chart([0.0; 3], [1.0; 3], 0);
        let inside = RoomLight {
            position: [0.5, 0.5, 0.5],
            radius: 0.05,
            intensity: 1.0,
            ..Default::default()
        };
        let outside = RoomLight {
            position: [5.0, 5.0, 5.0],
            radius: 0.05,
            intensity: 1.0,
            ..Default::default()
        };
        assert_eq!(
            chart_source_words(&chart, &[inside, outside]),
            [1, 0, 0, 0, 0, 0, 0, 0]
        );
        assert_eq!(
            chart_source_words(&chart, &[outside, inside]),
            [2, 0, 0, 0, 0, 0, 0, 0]
        );
    }

    #[test]
    fn chart_source_words_fall_back_to_the_authored_mask_without_overlap() {
        let chart = page_chart([0.0; 3], [1.0; 3], 0b101);
        let far = RoomLight {
            position: [50.0; 3],
            radius: 0.1,
            intensity: 1.0,
            ..Default::default()
        };
        assert_eq!(
            chart_source_words(&chart, &[far]),
            [0b101, 0, 0, 0, 0, 0, 0, 0]
        );
        let sun = page_chart([0.0; 3], [1.0; 3], 0x8000_0000);
        assert_eq!(chart_source_words(&sun, &[]), [0; 8]);
    }

    #[test]
    fn display_shaders_parse() {
        for (name, source) in [
            ("bloom", BLOOM_SHADER),
            ("fxaa", FXAA_SHADER),
        ] {
            naga::front::wgsl::parse_str(source)
                .unwrap_or_else(|error| panic!("{name} shader: {error}"));
        }
        let presentation = presentation_shader_source();
        naga::front::wgsl::parse_str(&presentation).expect("presentation shader");
    }

    #[test]
    fn surface_form_frame_uses_one_geometry_projection() {
        let shader = room_shader_source();
        assert!(shader.contains("fn surface_frame(p: vec3<f32>, n: vec3<f32>) -> SurfaceFrame"));
        assert!(shader.contains("fn surface_form_for_hit(hit: Hit) -> SurfaceForm"));
        assert!(shader.contains("let coord = vec2<f32>(dot(p, t), dot(p, b));"));
        assert!(shader.contains("struct SurfaceForm"));
        assert!(shader.contains("struct SurfaceFrame"));
    }

    #[test]
    fn surface_form_evaluator_is_band_limited_and_data_driven() {
        let shader = room_shader_source();
        for token in [
            "fn evaluate_micro_surface(",
            "fn micro_terms(",
            "fn micro_height_terms(",
            "fn surface_page_sample(",
            "fn surface_origin_writes_evidence(form: SurfaceForm) -> bool",
            "form.bands",
            "form.albedo.a",
            "form.optics.z",
            "form.stats.x",
            "form.relief.y",
            "detail_fade(freq * fp_cells)",
            "pixel_footprint(p, n)",
            "form.appearance.y",
            "form.appearance.z",
            "form.appearance.w",
        ] {
            assert!(shader.contains(token), "missing micro-surface law: {token}");
        }
    }

    #[test]
    fn flat_measured_supports_keep_smooth_panel_microdetail() {
        let shader = room_shader_source();
        assert!(shader.contains(
            "order_active && (form.order_structure.x > 0.0 || order.flat > 0.5)"
        ));
        assert!(shader.contains(
            "terms.order_flat * (1.0 - 0.65 * terms.order_smooth)"
        ));
    }

    #[test]
    fn micro_terms_band_energy_is_irregular_noise_not_a_periodic_sine() {
        let shader = room_shader_source();
        let start = shader.find("fn micro_terms(").expect("micro_terms");
        let end = shader[start..]
            .find("\n}\n")
            .map(|offset| start + offset)
            .expect("micro_terms end");
        let body = &shader[start..end];
        assert!(body.contains("value_noise2("), "band energy must be irregular noise");
        assert!(
            !body.contains("sin(dot(s, dir)"),
            "periodic sine bands read as stripes on large walls"
        );
    }

    #[test]
    fn micro_terms_plate_rivets_and_streaks_are_form_statistic_driven() {
        let shader = room_shader_source();
        let start = shader.find("fn micro_terms(").expect("micro_terms");
        let end = shader[start..]
            .find("\n}\n")
            .map(|offset| start + offset)
            .expect("micro_terms end");
        let body = &shader[start..end];
        for token in [
            "let plate =",
            "let rivet =",
            "var streak =",
            "let plate_mode =",
            "form.stats.x",
            "form.stats.y",
            "form.stats.z",
        ] {
            assert!(body.contains(token), "missing form-driven micro detail: {token}");
        }
        assert!(
            !body.contains("form.form"),
            "plate detail must not branch on material form/role"
        );
        assert!(
            body.contains("vec2<f32>(su / plate_aspect, s.y) * plate_scale"),
            "plate subdivision must align to the panel cell lattice"
        );
        assert!(
            !body.contains("0.37, 0.21"),
            "offset plate grid creates double-grid panel ghosting"
        );
    }

    #[test]
    fn field_chart_gpu_layout_matches_cpu() {
        let module = naga::front::wgsl::parse_str(&room_shader_source()).expect("wgsl");
        let mut found = false;
        for (_, ty) in module.types.iter() {
            let naga::TypeInner::Struct { members, span } = &ty.inner else {
                continue;
            };
            if members.first().and_then(|m| m.name.as_deref()) != Some("min") || members.len() != 11
            {
                continue;
            }
            found = true;
            let offset = |name: &str| {
                members
                    .iter()
                    .find(|m| m.name.as_deref() == Some(name))
                    .map(|m| m.offset)
                    .unwrap_or_else(|| panic!("missing {name}"))
            };
            assert_eq!(offset("min"), 0);
            assert_eq!(offset("max"), 16);
            assert_eq!(offset("sources"), 32);
            assert_eq!(offset("sources_hi"), 48);
            assert_eq!(offset("priority"), 64);
            assert_eq!(offset("gi_r"), 68);
            assert_eq!(offset("gi_g"), 72);
            assert_eq!(offset("medium_extinction"), 76);
            assert_eq!(offset("medium"), 80);
            assert_eq!(offset("medium2"), 96);
            assert_eq!(offset("form"), 112);
            assert_eq!(*span, 128);
        }
        assert!(found, "FieldChart struct not found");
    }

    #[test]
    fn sphere_gpu_layout_matches_the_host_record() {
        let module = naga::front::wgsl::parse_str(&room_shader_source()).expect("wgsl");
        let mut found = false;
        for (_, ty) in module.types.iter() {
            let naga::TypeInner::Struct { members, span } = &ty.inner else {
                continue;
            };
            if members.first().and_then(|m| m.name.as_deref()) != Some("center_radius")
                || members.len() != 6
            {
                continue;
            }
            found = true;
            let offset = |name: &str| {
                members
                    .iter()
                    .find(|member| member.name.as_deref() == Some(name))
                    .map(|member| member.offset)
                    .unwrap_or_else(|| panic!("missing {name}"))
            };
            assert_eq!(offset("center_radius"), 0);
            assert_eq!(offset("albedo_emission"), 16);
            assert_eq!(offset("medium"), 32);
            assert_eq!(offset("absorption"), 48);
            assert_eq!(offset("surface"), 64);
            assert_eq!(offset("surface_axis"), 80);
            assert_eq!(*span, 96);
        }
        assert!(found, "Sphere struct not found");
        // The upload writes six vec4 records per sphere.
        assert_eq!(MAX_SPHERES * 96, 49_152);
    }

    #[test]
    fn sphere_record_packs_the_host_fields() {
        let mut material = material(0.5);
        material.albedo = [5.0, 6.0, 7.0];
        material.emission = 8.0;
        material.transmission = 9.0;
        material.ior = 10.0;
        material.density = 11.0;
        material.metallic = 12.0;
        material.absorption = [13.0, 14.0, 15.0];
        material.roughness = 16.0;
        material.dispersion = 17.0;
        let sphere = Sphere {
            center: [1.0, 2.0, 3.0],
            radius: 4.0,
            material,
            surface: Some(SurfaceDetail {
                axis: [18.0, 19.0, 20.0],
                amplitude: 0.2,
                frequency: 21.0,
                phase: 22.0,
            }),
        };
        let record = sphere_record(&sphere);
        let read = |offset: usize| {
            let mut values = [0.0; 4];
            for (index, value) in values.iter_mut().enumerate() {
                let at = offset + index * 4;
                *value = f32::from_le_bytes(record[at..at + 4].try_into().unwrap());
            }
            values
        };
        assert_eq!(read(0), [1.0, 2.0, 3.0, 4.0]);
        assert_eq!(read(16), [5.0, 6.0, 7.0, 8.0]);
        assert_eq!(read(32), [9.0, 10.0, 11.0, 12.0]);
        assert_eq!(read(48), [13.0, 14.0, 15.0, 16.0]);
        assert_eq!(read(64), [0.2, 21.0, 22.0, 1.0]);
        assert_eq!(read(80), [18.0, 19.0, 20.0, 17.0]);
    }

    #[test]
    fn panel_and_capsule_appearance_is_the_material_record() {
        let panel = Panel::new(
            [0.0; 3],
            [1.0; 3],
            PanelKind::Brick,
            [0.4, 0.2, 0.1],
            [0.6, 0.1, 0.05],
            3.0,
        );
        assert_eq!(panel.material.pattern, 3);
        assert_eq!(panel.material.albedo, [0.4, 0.2, 0.1]);
        assert_eq!(panel.material.accent, [0.6, 0.1, 0.05]);
        let capsule = Capsule::new([0.0; 3], [1.0; 3], 0.1, [0.2, 0.3, 0.4], 2.0);
        assert_eq!(capsule.material.albedo, [0.2, 0.3, 0.4]);
        assert_eq!(capsule.material.emission, 2.0);
        assert_eq!(capsule.material.pattern, 2);
    }

    #[test]
    fn stamp_dynamic_aperture_sub_blocks_opaque_and_skips_emissive_or_glass() {
        let sub_dims = [8usize, 8, 8];
        let mut sub = vec![1.0f32; 8 * 8 * 8];
        let opaque_tri = ObservedTriangle {
            p0: [0.2, 0.2, 0.5, 0.0],
            p1: [0.8, 0.2, 0.5, 0.0],
            p2: [0.5, 0.8, 0.5, -1.0],
            normal: [0.0, 0.0, -1.0, -1.0],
            albedo: [0.4, 0.2, 0.1, 0.0],
            ..Default::default()
        };
        let glass_tri = ObservedTriangle {
            p0: [0.2, 0.2, 0.1, 0.0],
            p1: [0.8, 0.2, 0.1, 0.0],
            p2: [0.5, 0.8, 0.1, -2.1],
            normal: [0.0, 0.0, -1.0, -1.0],
            albedo: [0.4, 0.9, 0.5, 0.0],
            ..Default::default()
        };
        let emissive_tri = ObservedTriangle {
            p0: [0.2, 0.2, 0.9, 0.0],
            p1: [0.8, 0.2, 0.9, 0.0],
            p2: [0.5, 0.8, 0.9, -1.0],
            normal: [0.0, 0.0, -1.0, -1.0],
            albedo: [1.0, 0.8, 0.4, 1.5],
            ..Default::default()
        };
        let piece = crate::field_scene::DynamicPiece {
            body: 1,
            key: 1,
            triangles: vec![opaque_tri, glass_tri, emissive_tri],
            bounds_min: [0.0; 3],
            bounds_max: [1.0; 3],
            generation: 1,
        };
        let solid_cap = Capsule::new([0.1, 0.1, 0.2], [0.1, 0.7, 0.2], 0.1, [0.2; 3], 0.0);
        let glow_cap = Capsule::new([0.9, 0.1, 0.8], [0.9, 0.7, 0.8], 0.1, [1.0; 3], 2.0);
        stamp_dynamic_aperture_sub(&mut sub, sub_dims, [0.0; 3], [1.0; 3], &[piece], &[solid_cap, glow_cap]);
        let at = |x: usize, y: usize, z: usize| sub[(z * 8 + y) * 8 + x];
        assert_eq!(at(4, 3, 4), 0.0, "opaque dynamic triangle should block sub-voxel");
        assert_eq!(at(4, 3, 0), 1.0, "glass triangle must stay open");
        assert_eq!(at(4, 3, 7), 1.0, "emissive triangle must stay open");
        assert_eq!(at(0, 3, 1), 0.0, "solid opaque capsule should block sub-voxel");
        assert_eq!(at(7, 3, 6), 1.0, "emissive capsule must stay open");
    }

    #[test]
    fn material_record_carries_the_form() {
        let section = crate::material::MaterialSection {
            form: crate::material::MaterialForm {
                kind: crate::material::MaterialForm::WOOD,
                depth: 0.6,
                scale: 6.0,
                anisotropy: 0.8,
            },
            dispersion: 0.05,
            ..Default::default()
        };
        let packed = crate::level::SyntheticMaterial::from_section(&section);
        assert_eq!(packed.form, [1.0, 0.6, 6.0, 0.8]);
        assert_eq!(packed.dispersion, 0.05);
        let bytes = material_record_bytes(&packed);
        assert_eq!(bytes.len(), 112);
        for (axis, expected) in packed.form.iter().enumerate() {
            let offset = 80 + axis * 4;
            let value = f32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap());
            assert_eq!(value, *expected);
        }
        let dispersion = f32::from_le_bytes(bytes[96..100].try_into().unwrap());
        assert_eq!(dispersion, 0.05);
    }

    #[test]
    fn aperture_support_records_half_of_a_cell() {
        // A one-metre room in two cells, and a thin aperture plane covering
        // half of the first x cell. The record is the open area fraction; the
        // direct ray and the GI probes read this same number.
        let dims = [2usize, 2, 2];
        let (cells, _, aperture) = build_gi_support(SupportSpec {
            room_min: [0.0; 3],
            room_max: [1.0; 3],
            sectors: &[],
            portals: &[],
            side_room: None,
            legacy_portal: None,
            dims,
            enabled: true,
            aperture: false,
            apertures: &[([0.0, 0.0, 0.24], [0.25, 1.0, 0.26])],
            fractional_apertures: &[],
        });
        let index = |x: usize, y: usize, z: usize| (z * dims[1] + y) * dims[0] + x;
        assert_eq!(cells[index(0, 0, 0)], 2);
        assert!((aperture[index(0, 0, 0)] - 0.5).abs() < 1.0e-6);
        assert_eq!(cells[index(1, 0, 0)], 1);
        assert_eq!(aperture[index(1, 0, 0)], 1.0);
    }

    #[test]
    fn page_scope_is_support_overlap_not_the_sun_bit() {
        let sectors = vec![
            ([0.0, 0.0, 0.0], [8.0, 5.0, 24.0]),
            ([0.0, 0.0, 24.0], [8.0, 5.0, 36.0]),
        ];
        let room = page_chart([2.0, 1.0, 10.0], [3.0, 2.0, 11.0], 0);
        let room_sun = page_chart([2.0, 1.0, 10.0], [3.0, 2.0, 11.0], 0x8000_0000);
        let terrace = page_chart([4.0, 0.0, 29.0], [7.0, 5.0, 32.0], 0);
        let terrace_sun = page_chart([4.0, 0.0, 29.0], [7.0, 5.0, 32.0], 0x8000_0000);
        assert!(!chart_in_page(&sectors, &room));
        assert!(!chart_in_page(&sectors, &room_sun));
        assert!(chart_in_page(&sectors, &terrace));
        assert!(chart_in_page(&sectors, &terrace_sun));
        assert!(chart_in_page(&sectors[..1], &room));
    }

    #[test]
    fn page_filter_drops_unknown_bricks_only() {
        let dims = [8, 4, 8];
        let snapshot = PageSnapshot {
            frame: crate::pages::FieldFrame::default(),
            page_size: 4.0,
            pages: vec![([0, 0, 0], PageState::Resident, PageLod::Near)],
        };
        let table = filter_gi_bricks_by_pages(
            vec![[0, 0, 0], [1, 0, 0]],
            dims,
            [0.0, 0.0, 0.0],
            [8.0, 4.0, 8.0],
            &snapshot,
        );
        assert_eq!(table, vec![[0, 0, 0]]);
    }

    fn valid_scene() -> RoomScene {
        RoomScene {
            residual: None,
            observed: None,
            camera: RoomCamera {
                position: [8.0, 6.0, 7.0],
                yaw: 0.0,
                pitch: 0.0,
                fov_deg: 50.0,
            },
            room_min: [0.0, 0.0, 0.0],
            room_max: [16.0, 12.0, 24.0],
            lights: Vec::new(),
            panels: Vec::new(),
            optics: None,
            scatter: None,
            local_scatter: None,
            field_charts: Vec::new(),
            options: RoomOptions::default(),
            spheres: Vec::new(),
            capsules: Vec::new(),
            side_room: None,
            portal: None,
            sectors: vec![([0.0, 0.0, 0.0], [16.0, 12.0, 24.0])],
            portals: Vec::new(),
            sky: None,
            terrain: None,
            page_snapshot: None,
        }
    }

    #[test]
    fn scene_key_tracks_support_aperture_and_pack_authority() {
        let scene = valid_scene();
        let field = crate::field_scene::FieldScene::new(4.0, 24, crate::pages::FieldFrame::default()).expect("field scene");
        let frame = field.prepare(&scene, [4, 4, 4]);
        let base = RoomRenderer::scene_key(&scene, Some(&frame), true);
        let mut changed_support = frame.clone();
        changed_support.support[0] = if frame.support[0] == 0 { 1 } else { 0 };
        assert_ne!(
            base,
            RoomRenderer::scene_key(&scene, Some(&changed_support), true),
            "a changed support byte must change the scene key"
        );
        let mut changed_aperture = frame.clone();
        changed_aperture.aperture[0] = if (changed_aperture.aperture[0] - 0.5).abs() < 0.01 {
            0.25
        } else {
            0.5
        };
        assert_ne!(
            base,
            RoomRenderer::scene_key(&scene, Some(&changed_aperture), true),
            "a changed aperture must change the scene key"
        );
        let mut with_pack = scene.clone();
        let support = rheo_dzog::holon::HolonSupport::new([8, 8, 8], [0.0; 3], 0.25)
            .expect("support");
        let mut complex = rheo_dzog::holon::HolonComplex::new(support);
        let plane = rheo_dzog::holon::HolonPlane::new([0.0, 0.0, 1.0], 0.0, 1.0, 0.0)
            .expect("plane");
        let region = rheo_dzog::holon::HolonRegion::from_planes(
            &[plane],
            0,
            rheo_dzog::provenance::Origin::Observed,
        )
        .expect("region");
        complex.insert([2, 2, 2], region).expect("insert");
        with_pack.options.holon_pack = Some(std::sync::Arc::new(complex.pack()));
        assert_ne!(
            base,
            RoomRenderer::scene_key(&with_pack, Some(&frame), true),
            "publishing a pack authority must change the scene key"
        );
        let base_without_frame = RoomRenderer::scene_key(&scene, None, false);
        assert_ne!(
            base_without_frame,
            RoomRenderer::scene_key(&with_pack, None, false),
            "the field key must see pack authority changes"
        );
    }

    #[test]
    fn scene_validation_names_the_first_broken_relation() {
        let mut scene = valid_scene();
        assert!(scene.validate().is_ok());
        scene.lights.push(RoomLight {
            position: [f32::NAN, 0.0, 0.0],
            color: [1.0; 3],
            intensity: 1.0,
            radius: 0.1,
            direction: [0.0; 3],
            outer_cos: -1.0,
            inner_cos: -1.0,
            shadows: false,
            caustics: false,
            room: 0,
        });
        assert!(scene.validate().unwrap_err().contains("light 0"));
        scene.lights.clear();
        scene.panels = vec![
            Panel::new(
                [0.0, 0.0, 19.9],
                [1.0, 1.0, 20.1],
                PanelKind::Plain,
                [0.2; 3],
                [0.2; 3],
                0.0
            );
            MAX_PANELS + 1
        ];
        assert!(scene.validate().unwrap_err().contains("panels"));
        scene.panels = vec![Panel::new(
            [-1.0, 0.0, 19.9],
            [1.0, 1.0, 20.1],
            PanelKind::Plain,
            [0.2; 3],
            [0.2; 3],
            0.0,
        )];
        assert!(scene.validate().unwrap_err().contains("outside the room"));
    }

    #[test]
    fn provenance_decode_separates_page_and_lens() {
        for (code, page) in [
            (0, PagePixel::Resident),
            (1, PagePixel::Stale),
            (2, PagePixel::Unknown),
            (3, PagePixel::Outside),
        ] {
            let sample = decode_provenance([1, 0, code, 0], false);
            assert!(sample.field);
            assert_eq!(sample.page, Some(page));
            assert_eq!(sample.lens, None);
        }
        let sample = decode_provenance([1, 1, 200, 17], true);
        assert!(sample.field);
        assert!(sample.stale);
        assert_eq!(sample.page, None);
        assert_eq!(sample.lens, Some((200, 17)));
    }

    #[test]
    fn page_snapshot_labels_resident_stale_unknown() {
        let snapshot = PageSnapshot {
            frame: crate::pages::FieldFrame::default(),
            page_size: 16.0,
            pages: vec![
                ([0, 0, 0], PageState::Resident, PageLod::Near),
                ([1, 0, 0], PageState::Stale, PageLod::Far),
            ],
        };
        assert_eq!(snapshot.state_at([1.0, 1.0, 1.0]), PageState::Resident);
        assert_eq!(snapshot.state_at([17.0, 1.0, 1.0]), PageState::Stale);
        assert_eq!(snapshot.state_at([33.0, 1.0, 1.0]), PageState::Unknown);
    }

    #[test]
    fn sky_time_of_day_is_a_boundary_parameter() {
        let noon = Sky::from_time_of_day(12.0);
        let dusk = Sky::from_time_of_day(18.0);
        let length = (noon.sun_direction[0] * noon.sun_direction[0]
            + noon.sun_direction[1] * noon.sun_direction[1]
            + noon.sun_direction[2] * noon.sun_direction[2])
            .sqrt();
        assert!((length - 1.0).abs() < 1.0e-4);
        assert!(noon.sun_direction[1] > dusk.sun_direction[1]);
        assert!(dusk.horizon_color[0] > noon.horizon_color[0]);
        assert!(noon.sun_intensity > dusk.sun_intensity);
    }

    fn material(transmission: f32) -> PhysicalMaterial {
        PhysicalMaterial {
            albedo: [0.35, 0.55, 0.45],
            emission: 0.0,
            transmission,
            ior: 1.42,
            metallic: 0.0,
            roughness: 0.0,
            absorption: [4.0, 0.2, 0.2],
            density: 1.0,
            ..Default::default()
        }
    }

    #[test]
    fn sphere_cap_admits_beyond_the_old_32_and_still_names_overflow() {
        // Phase 9.5: the cap is a buffer budget (96 B/sphere), not a scene
        // limit worth hitting at demo scale. 512 leaves room for a dense
        // field-grown canopy (49 KiB uniform); the overflow error stays named
        // past it.
        let mut scene = valid_scene();
        for _ in 0..40 {
            scene.spheres.push(sphere(0.0));
        }
        assert!(scene.validate().is_ok(), "40 spheres within the raised cap");
        for _ in 40..(MAX_SPHERES + 1) {
            scene.spheres.push(sphere(0.0));
        }
        let error = scene.validate().expect_err("MAX_SPHERES + 1 must name the cap");
        assert!(error.contains("exceed"), "{error}");
    }

    fn sphere(transmission: f32) -> Sphere {
        Sphere {
            center: [0.0, 1.5, 13.0],
            radius: 0.8,
            material: material(transmission),
            surface: None,
        }
    }

    #[test]
    fn transmissive_sphere_stamps_colored_transport() {
        let mut field =
            OpticalField::new([-1.5, 0.5, 11.5], [1.5, 2.5, 14.5], [24, 12, 24]).unwrap();
        let count = sphere(1.0).stamp_medium(&mut field).unwrap();
        assert!(count > 0);
        let t = field.transmittance([0.0, 1.5, 11.6], [0.0, 1.5, 14.4], 64);
        assert!(t[0] < 0.1, "red channel {t:?}");
        assert!(t[1] > 0.5, "green channel {t:?}");
        assert!(t[2] > 0.5, "blue channel {t:?}");
    }

    #[test]
    fn opaque_sphere_leaves_optics_empty() {
        let mut field =
            OpticalField::new([-1.5, 0.5, 11.5], [1.5, 2.5, 14.5], [24, 12, 24]).unwrap();
        assert_eq!(sphere(0.0).stamp_medium(&mut field).unwrap(), 0);
        assert_eq!(field.energy(), 0.0);
    }

    #[test]
    fn surface_detail_changes_the_stamped_medium() {
        let mut smooth =
            OpticalField::new([-1.5, 0.5, 11.5], [1.5, 2.5, 14.5], [24, 12, 24]).unwrap();
        let mut wavy = smooth.clone();
        sphere(1.0).stamp_medium(&mut smooth).unwrap();
        let mut wavy_sphere = sphere(1.0);
        wavy_sphere.surface = Some(SurfaceDetail {
            axis: [1.7, 1.1, 1.3],
            amplitude: 0.4,
            frequency: 6.0,
            phase: 1.2,
        });
        wavy_sphere.stamp_medium(&mut wavy).unwrap();
        assert_ne!(smooth.sigma, wavy.sigma);
    }

    #[test]
    fn invalid_sphere_inputs_are_refused() {
        let mut bad = sphere(1.0);
        bad.material.transmission = 1.5;
        assert!(bad.validate().is_err());
        bad = sphere(1.0);
        bad.material.ior = 0.5;
        assert!(bad.validate().is_err());
        bad = sphere(1.0);
        bad.material.metallic = 0.5;
        assert!(bad.validate().is_err());
        bad = sphere(0.0);
        bad.material.metallic = 1.5;
        assert!(bad.validate().is_err());
        bad = sphere(1.0);
        bad.material.roughness = 2.0;
        assert!(bad.validate().is_err());
        bad = sphere(1.0);
        bad.surface = Some(SurfaceDetail {
            axis: [1.0, 0.0, 0.0],
            amplitude: 1.0,
            frequency: 1.0,
            phase: 0.0,
        });
        assert!(bad.validate().is_err());
        let mut field = OpticalField::new([-1.0; 3], [1.0; 3], [4, 4, 4]).unwrap();
        assert!(bad.stamp_medium(&mut field).is_err());
    }
