    use super::*;
    use rheo_dzog::provenance::Origin;

    fn material(kind: u32, form: [f32; 4], roughness: f32) -> crate::level::SyntheticMaterial {
        crate::level::SyntheticMaterial {
            base: [0.35, 0.30, 0.25],
            accent: [0.2, 0.2, 0.2],
            kind,
            roughness,
            form,
            ..crate::level::SyntheticMaterial::default()
        }
    }

    fn arch(role: u32, material_form: u32) -> ArchitectureSurfaceInput {
        ArchitectureSurfaceInput {
            role,
            material_form,
            form_scale: 0.5,
            roughness: 0.55,
            metallic: 0.0,
            albedo: [0.42, 0.36, 0.28],
            emission: 0.0,
            origin: Origin::Inferred,
            generation: 0,
            closure: [0.12, 0.88, 1.0, 0.38],
            field_atlas: None,
            spatial: None,
            order: None,
        }
    }

    #[test]
    fn architecture_form_key_is_role_blind_for_measured_forms() {
        let a = arch(10, ARCH_FORM_WALL_PANEL);
        let b = arch(11, ARCH_FORM_WALL_PANEL);
        assert_eq!(architecture_form_key(&a), architecture_form_key(&b));
        let fa = architecture_surface_form(&a).expect("a form");
        let fb = architecture_surface_form(&b).expect("b form");
        let ga = compile_surface_form(&fa).expect("a gpu");
        let gb = compile_surface_form(&fb).expect("b gpu");
        assert_eq!(ga.albedo, gb.albedo);
        assert_eq!(ga.optics, gb.optics);
        assert_eq!(ga.seed, gb.seed);
        assert_eq!(ga.appearance, gb.appearance);
    }

    #[test]
    fn architecture_albedo_preserves_measured_relative_luminance_and_chroma() {
        let neutral = architecture_albedo([0.42, 0.42, 0.42], 0.36, 0.62);
        let bright = architecture_albedo([0.63, 0.63, 0.63], 0.36, 0.62);
        let dark = architecture_albedo([0.21, 0.21, 0.21], 0.36, 0.62);
        let luma = |c: [f32; 3]| 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
        let neutral_luma = luma(neutral);
        assert!((luma(bright) / neutral_luma - 1.5).abs() < 1.0e-3);
        assert!((luma(dark) / neutral_luma - 0.5).abs() < 1.0e-3);
        let red = architecture_albedo([0.6, 0.3, 0.25], 0.36, 0.62);
        assert!(red[0] / red[1] > 1.8, "chroma ratio survives the compile: {red:?}");
    }

    #[test]
    fn architecture_surface_form_preserves_measured_spatial_form() {
        use rheo_dzog::observed_world::SpatialFormStats;
        let measured = SpatialFormStats {
            band_energy: [0.13, 0.21, 0.30, 0.36],
            orientation_anisotropy: 0.03,
            edge_density: 0.024,
            contrast: 0.098,
            periodicity_scale: 0.62,
            component_size_mean: 0.02,
            relief: 0.25,
            roughness: 0.44,
        };
        let mut input = arch(10, ARCH_FORM_WALL_PANEL);
        let prior = architecture_surface_form(&input).expect("prior form");
        input.spatial = Some(measured);
        let form = architecture_surface_form(&input).expect("measured form");
        assert_eq!(form.spatial.orientation_anisotropy, measured.orientation_anisotropy);
        assert_eq!(form.spatial.roughness, measured.roughness);
        assert!(form.spatial != prior.spatial);
        assert!((form.form_scale - prior.form_scale).abs() < 1.0e-6);
        assert_ne!(
            architecture_form_key(&input),
            architecture_form_key(&arch(10, ARCH_FORM_WALL_PANEL))
        );
    }

    #[test]
    fn surface_form_shader_layout_and_constants_match_host() {
        let module = naga::front::wgsl::parse_str(&room_shader_source()).expect("wgsl");
        let mut found = false;
        for (_, ty) in module.types.iter() {
            let naga::TypeInner::Struct { members, span } = &ty.inner else {
                continue;
            };
            if members.first().and_then(|m| m.name.as_deref()) != Some("albedo")
                || members.len() != 17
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
            assert_eq!(offset("albedo"), 0);
            assert_eq!(offset("optics"), 16);
            assert_eq!(offset("bands"), 32);
            assert_eq!(offset("stats"), 48);
            assert_eq!(offset("relief"), 64);
            assert_eq!(offset("seed"), 80);
            assert_eq!(offset("appearance"), 96);
            assert_eq!(offset("uv"), 112);
            assert_eq!(offset("order_palette"), 128);
            assert_eq!(offset("order_field"), 192);
            assert_eq!(offset("order_style"), 256);
            assert_eq!(offset("order_style2"), 272);
            assert_eq!(offset("order_structure"), 288);
            assert_eq!(offset("order_texture"), 304);
            assert_eq!(offset("order_grid"), 320);
            assert_eq!(offset("order_harmonics"), 384);
            assert_eq!(offset("order_grid_meta"), 416);
            assert_eq!(*span, 432);
        }
        assert!(found, "SurfaceForm struct not found");
        assert_eq!(std::mem::size_of::<SurfaceFormGpu>(), SURFACE_FORM_SLOT_BYTES);
        assert_eq!(SURFACE_FORM_SLOT_BYTES, 432);
        let shader = room_shader_source();
        assert!(shader.contains("const SURFACE_FORM_SLOTS: u32 = 4096u;"));
        assert!(shader.contains("const SURFACE_FORM_ARCH_BASE: u32 = 256u;"));
        assert!(shader.contains("const FIELD_ATLAS_TILES: u32 = 5u;"));
        assert!(shader.contains("const FIELD_ATLAS_COLUMNS: u32 = 16u;"));
        assert!(shader.contains("const FIELD_ATLAS_SLOTS: u32 = 256u;"));
        assert!(shader.contains("@binding(64) var field_atlas_tex: texture_2d<f32>;"));
        assert!(shader.contains("@binding(65) var field_atlas_samp: sampler;"));
        assert_eq!(SURFACE_FORM_SLOTS, 4096);
        assert_eq!(SURFACE_FORM_ARCH_BASE, 256);
        assert!(
            SURFACE_FORM_SLOTS - SURFACE_FORM_ARCH_BASE - 1 >= 1216,
            "architecture form capacity must hold large observed-world material tables"
        );
        assert_eq!(FIELD_ATLAS_TILES, 5);
        assert_eq!(FIELD_ATLAS_COLUMNS, 16);
        assert_eq!(FIELD_ATLAS_ROWS, 16);
        assert_eq!(FIELD_ATLAS_SLOTS, 256);
        assert_eq!(FIELD_ATLAS_SIZE, 2048);
        assert_eq!(FIELD_TILE_SIZE, 128);
    }

    #[test]
    fn surface_form_validation_rejects_invalid_and_inferred_pages() {
        let base = SurfaceFormGpu::default();
        assert!(base.validate().is_ok());
        let mut bad = base;
        bad.albedo[0] = f32::NAN;
        assert!(bad.validate().is_err());
        let mut bad = base;
        bad.optics[3] = 2.0;
        assert!(bad.validate().is_err());
        let mut inferred_page = base;
        inferred_page.appearance = [SURFACE_FACE_RADIANCE, SURFACE_ATLAS_NONE, 0, 0];
        assert!(inferred_page.validate().is_err());
        let mut inferred_atlas = base;
        inferred_atlas.appearance = [SURFACE_FACE_REFLECTANCE, 7, 0, 0];
        assert!(inferred_atlas.validate().is_err());
        // Observed supports may carry a confident radiance page or field tile.
        let mut observed = base;
        observed.seed[1] = 0;
        observed.seed[2] = 0;
        observed.appearance = [SURFACE_FACE_RADIANCE, 0, 1, 0];
        assert!(observed.validate().is_ok());
        // An observed origin with an inferred producer relation is unlawful.
        let mut unlawful = observed;
        unlawful.seed[2] = 3;
        assert!(unlawful.validate().is_err());
        // Atlas tile bounds.
        let mut out_of_atlas = observed;
        out_of_atlas.appearance[1] = 256;
        assert!(out_of_atlas.validate().is_err());
    }

    #[test]
    fn pattern_roughness_scale_data_changes_the_compiled_form() {
        let brick = material(3, [3.0, 0.7, 0.52, 0.5], 0.45);
        let form = compile_material_surface_form(0, &brick).expect("form");
        assert_eq!(form.appearance[0], SURFACE_FACE_REFLECTANCE);
        assert_eq!(form.appearance[1], SURFACE_ATLAS_NONE);
        assert_eq!(form.seed[1], 2, "synthetic material form is inferred");
        assert!(form.writes_evidence() == false);
        let sum: f32 = form.bands.iter().sum();
        assert!((sum - 1.0).abs() < 1.0e-4, "bands not normalized: {sum}");
        let again = compile_material_surface_form(0, &brick).expect("form");
        assert_eq!(form, again, "compiler is not deterministic");
        // Pattern data changes the spatial bands.
        let plain = material(2, [0.0, 0.0, 0.0, 0.0], 0.45);
        let plain_form = compile_material_surface_form(0, &plain).expect("form");
        assert!(form.bands != plain_form.bands);
        // Roughness changes the reflective lobe datum.
        let mut rough = brick;
        rough.roughness = 0.9;
        let rough_form = compile_material_surface_form(0, &rough).expect("form");
        assert!(form.albedo[3] != rough_form.albedo[3]);
        assert!(form.relief[2] != rough_form.relief[2]);
        // Scale changes the periodic pitch.
        let mut scaled = brick;
        scaled.form[2] = 1.4;
        let scaled_form = compile_material_surface_form(0, &scaled).expect("form");
        assert!(form.optics[2] != scaled_form.optics[2]);
        // Relief depth changes the relief datum.
        let mut flat = brick;
        flat.form[1] = 0.1;
        let flat_form = compile_material_surface_form(0, &flat).expect("form");
        assert!(form.relief[1] != flat_form.relief[1]);
        // Invalid input is rejected.
        let mut broken = brick;
        broken.base[0] = f32::INFINITY;
        assert!(compile_material_surface_form(0, &broken).is_err());
        assert!(compile_material_surface_form(SYNTH_SURFACE_FORM_SLOTS, &brick).is_err());
    }

    #[test]
    fn architecture_form_compiler_is_data_driven_and_provenance_isolated() {
        let base = arch(10, 34);
        let form = compile_architecture_surface_form(&base).expect("arch form");
        assert_eq!(form.appearance[0], SURFACE_FACE_REFLECTANCE);
        assert_eq!(form.appearance[1], SURFACE_ATLAS_NONE);
        assert!(!form.writes_evidence());
        let mut timber = base;
        timber.material_form = 35;
        let timber_form = compile_architecture_surface_form(&timber).expect("timber");
        assert!(form.bands != timber_form.bands);
        assert!(form.uv != timber_form.uv);
        let mut rough = base;
        rough.roughness = 0.9;
        let rough_form = compile_architecture_surface_form(&rough).expect("rough");
        assert!(form.albedo[3] != rough_form.albedo[3]);
        let mut scaled = base;
        scaled.form_scale = 1.7;
        let scaled_form = compile_architecture_surface_form(&scaled).expect("scale");
        assert!(form.optics[2] != scaled_form.optics[2]);
        let mut broken = base;
        broken.albedo[0] = f32::NAN;
        assert!(compile_architecture_surface_form(&broken).is_err());
        // An observed support may sample its material's own field atlas tile.
        let mut observed = base;
        observed.origin = Origin::Observed;
        observed.field_atlas = Some(37);
        let observed_form = compile_architecture_surface_form(&observed).expect("observed");
        assert!(observed_form.writes_evidence());
        assert_eq!(observed_form.appearance[1], 37);
        assert!(observed_form.validate().is_ok());
        // Inferred supports never receive a field tile, even if one is passed.
        let mut inferred_with_tile = base;
        inferred_with_tile.origin = Origin::Inferred;
        inferred_with_tile.field_atlas = Some(37);
        let inferred_form =
            compile_architecture_surface_form(&inferred_with_tile).expect("inferred");
        assert!(!inferred_form.writes_evidence());
        assert_eq!(inferred_form.appearance[1], SURFACE_ATLAS_NONE);
        assert!(inferred_form.validate().is_ok());
        // An out-of-range field tile is not silently used.
        let mut outside = observed;
        outside.field_atlas = Some(FIELD_ATLAS_SLOTS as u32);
        let outside_form = compile_architecture_surface_form(&outside).expect("observed");
        assert_eq!(outside_form.appearance[1], SURFACE_ATLAS_NONE);
    }

    #[test]
    fn surface_form_table_is_bounded_dedupes_and_preserves_atlas_ownership() {
        let mut table = SurfaceFormTable::new();
        assert_eq!(
            table.bytes().len(),
            SURFACE_FORM_SLOTS * SURFACE_FORM_SLOT_BYTES
        );
        let brick = material(3, [3.0, 0.7, 0.52, 0.5], 0.45);
        let form = compile_material_surface_form(0, &brick).expect("form");
        table.set_synth(0, form).expect("synth slot");
        assert!(table.set_synth(SYNTH_SURFACE_FORM_SLOTS, form).is_err());
        let a = arch(10, 34);
        let form_a = compile_architecture_surface_form(&a).expect("form");
        let first = table.intern_arch(&a, form_a).expect("intern");
        let second = table.intern_arch(&a, form_a).expect("intern");
        assert_eq!(first, second, "identical architecture form is not deduped");
        // A table intern cannot relabel a compiled form's provenance relative
        // to its carrier input (join law).
        let mut relabelled = form_a;
        relabelled.seed[1] = 0;
        relabelled.seed[2] = 0;
        relabelled.validate().expect("observed relabel validates");
        let error = table.intern_arch(&a, relabelled).unwrap_err();
        assert!(error.contains("join law"), "{error}");
        let mut b = a;
        b.form_scale = 0.75;
        let form_b = compile_architecture_surface_form(&b).expect("form");
        let third = table.intern_arch(&b, form_b).expect("intern");
        assert_ne!(first, third);
        assert_eq!(table.arch_count(), 2);
        // Bounded bank: overflow falls back to the neutral arch row and reports
        // the drop instead of writing past the table.
        for index in 0..SURFACE_FORM_SLOTS {
            let mut unique = a;
            unique.form_scale = 0.5 + index as f32 * 0.001;
            let form = compile_architecture_surface_form(&unique).expect("form");
            let _ = table.intern_arch(&unique, form).expect("intern");
        }
        assert!(table.arch_dropped > 0);
        assert!(table.arch_count() <= SURFACE_FORM_SLOTS - SURFACE_FORM_ARCH_BASE - 1);
        table.reset_arch();
        assert_eq!(table.arch_count(), 0);
        assert_eq!(table.arch_dropped, 0);
        // Atlas ownership stays split: material tiles are 5..256; field tiles
        // 0..5 stay reserved and only observed forms can name one.
        assert_eq!(material_tile_candidates().start, FIELD_ATLAS_TILES);
        assert_eq!(table.form(0).unwrap().appearance[1], SURFACE_ATLAS_NONE);
        assert_eq!(table.form(SURFACE_FORM_ARCH_BASE).unwrap().appearance[1], SURFACE_ATLAS_NONE);
    }

    #[test]
    fn measured_order_organic_scale_round_trips_and_zero_is_rectangular_control() {
        use rheo_dzog::observed_world::AppearanceOrder;
        use rheo_dzog::tuning::{AppearanceConfig, AppearanceOrderStyle};
        let order = AppearanceOrder {
            palette: [[0.4, 0.4, 0.4], [0.55, 0.55, 0.55], [0.25, 0.25, 0.25], [0.18, 0.18, 0.18]],
            weights: [0.5, 0.2, 0.05, 0.25],
            field: [[1.0; 4]; 4],
            structure: [1.3, 0.5, 0.12, 0.4],
            texture: [0.2, 0.5, 0.2, 0.72],
            ..AppearanceOrder::default()
        };
        let mut input = arch(10, 0);
        input.order = Some(order);
        let mut cfg = AppearanceConfig::default();
        let gpu = compile_architecture_surface_form(&input).expect("default organic");
        assert_eq!(gpu.order_texture[3], 0.72);
        assert_eq!(gpu.order_style2[3], 1.0);
        cfg.style = AppearanceOrderStyle {
            organic_scale: 0.0,
            ..AppearanceOrderStyle::default()
        };
        let form = architecture_surface_form_with_appearance(&input, &cfg).expect("control form");
        let control = compile_surface_form(&form).expect("control gpu");
        assert_eq!(control.order_style2[3], 0.0);
        assert_eq!(control.order_texture[3], 0.72);
        cfg.style.organic_scale = 1.5;
        let elevated = architecture_surface_form_with_appearance(&input, &cfg).expect("elevated");
        assert_eq!(compile_surface_form(&elevated).expect("gpu").order_style2[3], 1.5);
        let mut bad = cfg.style;
        bad.organic_scale = 4.5;
        assert!(bad.validate().is_err());
        let shader = room_shader_source();
        assert!(shader.contains("form.order_style2.w"));
        assert!(shader.contains("corner_r = organic"));
    }

    #[test]
    fn measured_motif_grid_and_harmonics_pack_validate_and_drive_shader() {
        use rheo_dzog::observed_world::{
            APPEARANCE_ORDER_CLASS_EDGE, APPEARANCE_ORDER_CLASS_FACE,
            APPEARANCE_ORDER_CLASS_MORTAR, AppearanceOrder, appearance_order_grid_cell,
        };
        let mut grid = [[0u8; 8]; 8];
        let cells = [
            appearance_order_grid_cell(APPEARANCE_ORDER_CLASS_MORTAR, 2),
            appearance_order_grid_cell(APPEARANCE_ORDER_CLASS_FACE, 9),
            appearance_order_grid_cell(APPEARANCE_ORDER_CLASS_FACE, 12),
            appearance_order_grid_cell(APPEARANCE_ORDER_CLASS_EDGE, 15),
        ];
        for (index, cell) in cells.iter().enumerate() {
            grid[0][index] = *cell;
        }
        let order = AppearanceOrder {
            palette: [[0.1, 0.1, 0.5], [0.2, 0.2, 0.7], [0.05, 0.05, 0.3], [0.02, 0.02, 0.1]],
            weights: [0.5, 0.25, 0.05, 0.2],
            field: [[1.0; 4]; 4],
            structure: [1.4, 0.5, 0.08, 0.2],
            texture: [0.2, 0.4, 0.1, 0.3],
            harmonics: [0.25, 0.75, 0.6, 0.8, 0.2, 0.15, 0.1, 0.05],
            grid,
            grid_meta: [0.75, 0.8, 0.5, 0.7],
        };
        let mut input = arch(10, 0);
        input.order = Some(order);
        let gpu = compile_architecture_surface_form(&input).expect("motif gpu");
        let expected_word = u32::from(cells[0])
            | (u32::from(cells[1]) << 8)
            | (u32::from(cells[2]) << 16)
            | (u32::from(cells[3]) << 24);
        assert_eq!(gpu.order_grid[0], expected_word);
        assert_eq!(gpu.order_harmonics[0], [0.25, 0.75, 0.6, 0.8]);
        assert_eq!(gpu.order_harmonics[1], [0.2, 0.15, 0.1, 0.05]);
        assert_eq!(gpu.order_grid_meta, [0.75, 0.8, 0.5, 0.7]);
        gpu.validate().expect("valid motif gpu");
        let mut bad_phase = gpu;
        bad_phase.order_harmonics[0][0] = 1.5;
        assert!(bad_phase.validate().is_err());
        let mut bad_meta = gpu;
        bad_meta.order_grid_meta[2] = 2.0;
        assert!(bad_meta.validate().is_err());
        let mut bad_reserved = gpu;
        bad_reserved.order_grid[0] |= 0x10;
        assert!(bad_reserved.validate().is_err());
        let mut bad_void_tone = gpu;
        bad_void_tone.order_grid[0] = 0x01;
        assert!(bad_void_tone.validate().is_err());
        let mut changed = input;
        changed.order.as_mut().unwrap().grid[0][0] =
            appearance_order_grid_cell(APPEARANCE_ORDER_CLASS_FACE, 4);
        assert_ne!(architecture_form_key(&input), architecture_form_key(&changed));
        let shader = room_shader_source();
        for token in [
            "order_grid: array<u32, 16>",
            "order_harmonics: array<vec4<f32>, 2>",
            "order_grid_meta: vec4<f32>",
            "fn measured_grid_active(",
            "fn measured_grid_cell_byte(",
            "fn measured_grid_harmonic(",
            "terms.order_grid",
            "form.order_grid_meta",
            "let grid_regular = motif_grid_present;",
            "stagger * (1.0 - 0.9 * grid_regular)",
            "width_var * mix(1.0, 0.35, grid_regular)",
            "row_var * mix(1.0, 0.35, grid_regular)",
            "mix(1.0, 0.30, grid_regular)",
        ] {
            assert!(shader.contains(token), "missing symbolic motif law: {token}");
        }
    }

    #[test]
    fn door_arch_form_is_distinct_without_hue_and_observed_passes_through() {
        use rheo_dzog::observed_level::{MATERIAL_FORM_DOOR, MATERIAL_FORM_PANEL};
        use rheo_dzog::unfoldment::{
            ARCH_FORM_DOOR, ARCH_FORM_WALL_MASONRY, ARCH_FORM_WALL_PANEL,
        };
        let neutral = [0.42, 0.42, 0.42];
        let make = |form: u32| {
            let mut input = arch(10, form);
            input.albedo = neutral;
            input.origin = Origin::Inferred;
            input.field_atlas = None;
            compile_architecture_surface_form(&input).expect("form")
        };
        let door = make(ARCH_FORM_DOOR);
        let door_raw = make(MATERIAL_FORM_DOOR);
        let panel = make(ARCH_FORM_WALL_PANEL);
        let panel_raw = make(MATERIAL_FORM_PANEL);
        let masonry = make(ARCH_FORM_WALL_MASONRY);
        assert_eq!(door.bands, door_raw.bands);
        assert_eq!(door.stats, door_raw.stats);
        assert_eq!(door.relief, door_raw.relief);
        assert_eq!(door.uv, door_raw.uv);
        assert_eq!(panel.bands, panel_raw.bands);
        // Distinct frame/inset/bevel relief at identical neutral albedo.
        assert_ne!(door.bands, panel.bands);
        assert_ne!(door.bands, masonry.bands);
        assert_ne!(door.uv, panel.uv);
        assert_ne!(door.uv, masonry.uv);
        assert!(door.relief[1] > panel.relief[1]);
        assert!(door.relief[1] > masonry.relief[1]);
        assert!(door.stats[1] > masonry.stats[1]);
        assert!(door.stats[3] > 0.5 && panel.stats[3] > 0.5);
        // Observed door carriers pass provenance, field tile and measured
        // scale/roughness through.
        let mut observed = arch(10, ARCH_FORM_DOOR);
        observed.origin = Origin::Observed;
        observed.field_atlas = Some(23);
        observed.form_scale = 0.37;
        observed.roughness = 0.41;
        observed.albedo = neutral;
        let form = compile_architecture_surface_form(&observed).expect("observed door");
        assert!(form.writes_evidence());
        assert_eq!(form.appearance[0], SURFACE_FACE_REFLECTANCE);
        assert_eq!(form.appearance[1], 23);
        assert_eq!(form.optics[2], 0.37);
        assert_eq!(form.albedo[3], 0.41);
        assert!(form.validate().is_ok());
        // Measured zero roughness is preserved, not replaced by a prior.
        let mut smooth = observed;
        smooth.roughness = 0.0;
        let smooth_form = compile_architecture_surface_form(&smooth).expect("smooth");
        assert_eq!(smooth_form.albedo[3], 0.0);
        // Raw material form 1 (timber) keeps its own form instead of form 0.
        let timber = make(1);
        assert_ne!(timber.bands, make(0).bands);
    }

    #[test]
    fn surface_form_conversion_passes_observed_data_and_strips_inferred_pages() {
        use rheo_dzog::implicate::SeedMaterial;
        use rheo_dzog::observed_world::{
            AppearanceFace, AppearanceRecord, SpatialFormStats,
        };
        use rheo_dzog::provenance::{
            Origin as DzOrigin, ProducerRelation, ProvenanceRecord,
        };
        use rheo_dzog::surface_form::SurfaceForm;
        let spatial = SpatialFormStats {
            band_energy: [0.1, 0.2, 0.3, 0.4],
            orientation_anisotropy: -0.3,
            edge_density: 0.25,
            contrast: 0.35,
            periodicity_scale: 0.56,
            component_size_mean: 0.11,
            relief: 0.66,
            roughness: 0.44,
        };
        let observed = SurfaceForm {
            albedo: [0.11, 0.22, 0.33],
            roughness: 0.44,
            metallic: 0.23,
            emission: 0.12,
            form: 10,
            form_scale: 0.56,
            spatial,
            order: Default::default(),
            order_style: Default::default(),
            appearance: AppearanceRecord {
                face: AppearanceFace::Radiance,
                coverage: 0.65,
                uv_u: [0.8, 0.1, 0.0],
                uv_v: [-0.1, 0.9, 0.0],
                atlas_owner: 2,
                atlas_slot: 7,
                mip_owner: 3,
                sample_before_form: true,
            },
            coverage: 0.65,
            confidence: 0.7,
            seed: 0x1234_5678,
            provenance: ProvenanceRecord::new(
                DzOrigin::Observed,
                ProducerRelation::ObservedEvidence,
                2,
            ),
        };
        observed.validate().unwrap();
        let gpu = compile_surface_form(&observed).expect("convert");
        gpu.validate().unwrap();
        assert_eq!(gpu.albedo, [0.11, 0.22, 0.33, 0.44]);
        assert_eq!(gpu.optics, [0.23, 0.12, 0.56, 0.65]);
        assert_eq!(gpu.bands, [0.1, 0.2, 0.3, 0.4]);
        assert_eq!(
            gpu.stats,
            [-0.3, 0.25, 0.35, 0.56]
        );
        assert_eq!(gpu.relief, [0.11, 0.66, 0.44, 0.0]);
        assert_eq!(gpu.seed, [0x1234_5678, 0, 0, 2]);
        assert_eq!(
            gpu.appearance,
            [
                SURFACE_FACE_RADIANCE,
                7,
                SURFACE_APPEARANCE_SAMPLE_BEFORE_FORM
                    | (2 << SURFACE_APPEARANCE_ATLAS_OWNER_SHIFT),
                3 << SURFACE_APPEARANCE_MIP_OWNER_SHIFT,
            ]
        );
        assert_eq!(gpu.atlas_owner(), 2);
        assert_eq!(gpu.mip_owner(), 3);
        assert!(gpu.sample_before_form());
        let u = 0.8_f32.hypot(0.1);
        let v = 0.1_f32.hypot(0.9);
        assert!((gpu.uv[0] - u).abs() < 1.0e-5);
        assert!((gpu.uv[1] - v).abs() < 1.0e-5);
        assert!(gpu.uv[2].is_finite());
        // Inferred forms never carry an observed radiance face or page.
        let mut inferred = observed;
        inferred.provenance = ProvenanceRecord::inferred_closure(3);
        let error = compile_surface_form(&inferred).unwrap_err();
        assert!(error.contains("radiance face"), "{error}");
        inferred.appearance.face = AppearanceFace::Reflectance;
        inferred.appearance.coverage = 1.0;
        let inferred_gpu = compile_surface_form(&inferred).expect("inferred reflectance");
        assert_eq!(inferred_gpu.appearance[0], SURFACE_FACE_REFLECTANCE);
        assert_eq!(inferred_gpu.appearance[1], SURFACE_ATLAS_NONE);
        assert_eq!(inferred_gpu.seed[1], 2);
        assert_eq!(
            inferred_gpu.seed[2],
            u32::from(ProducerRelation::InferredClosure.code())
        );
        // The seed-material compiler row converts with the same provenance
        // and measured roughness/form scale.
        let seed_material = SeedMaterial {
            albedo: [0.2, 0.2, 0.2],
            roughness: 0.8,
            form: 10,
            weight: 1.0,
        };
        let seed_form = SurfaceForm::from_seed_material(
            3,
            &seed_material,
            ProvenanceRecord::inferred_closure(0),
        );
        let seed_gpu = compile_surface_form(&seed_form).expect("seed convert");
        assert_eq!(seed_gpu.appearance[0], SURFACE_FACE_REFLECTANCE);
        assert_eq!(seed_gpu.appearance[1], SURFACE_ATLAS_NONE);
        assert_eq!(seed_gpu.albedo[3], 0.8);
    }

    #[test]
    fn feature_and_object_carrier_forms_keep_descriptors_and_isolate_inferred_pages() {
        use rheo_dzog::unfoldment::{
            ARCH_FORM_DECAL, ARCH_FORM_DOOR, ARCH_FORM_MACHINE, ARCH_FORM_VENT,
            ARCH_FORM_WALL_PANEL,
        };
        let mut observed = arch(6, ARCH_FORM_DECAL);
        observed.origin = Origin::Observed;
        observed.field_atlas = Some(17);
        let decal = compile_architecture_surface_form(&observed).expect("observed decal");
        assert!(decal.writes_evidence());
        assert_eq!(decal.appearance[0], SURFACE_FACE_REFLECTANCE);
        assert_eq!(decal.appearance[1], 17);
        // Inferred carriers never receive a field atlas even if one is passed.
        let mut inferred = arch(6, ARCH_FORM_DECAL);
        inferred.field_atlas = Some(17);
        let inferred_form =
            compile_architecture_surface_form(&inferred).expect("inferred decal");
        assert!(!inferred_form.writes_evidence());
        assert_eq!(inferred_form.appearance[0], SURFACE_FACE_REFLECTANCE);
        assert_eq!(inferred_form.appearance[1], SURFACE_ATLAS_NONE);
        assert_eq!(
            inferred_form.seed[2],
            u32::from(rheo_dzog::provenance::ProducerRelation::InferredClosure.code())
        );

        let mut observed_door = arch(6, ARCH_FORM_DOOR);
        observed_door.origin = Origin::Observed;
        observed_door.field_atlas = Some(23);
        observed_door.roughness = 0.41;
        let door = compile_architecture_surface_form(&observed_door).expect("observed door");
        assert_eq!(door.appearance[1], 23);
        assert_eq!(door.albedo[3], 0.41);
        let panel = compile_architecture_surface_form(&arch(6, ARCH_FORM_WALL_PANEL))
            .expect("panel");
        assert_ne!(door.bands, panel.bands);
        assert_ne!(door.uv, panel.uv);
        assert!(door.relief[1] > decal.relief[1]);

        // Object-volume descriptors keep distinct compiled forms and stay
        // reflectance-only (no radiance face).
        let machine = compile_architecture_surface_form(&arch(17, ARCH_FORM_MACHINE))
            .expect("machine");
        let vent = compile_architecture_surface_form(&arch(16, ARCH_FORM_VENT))
            .expect("vent");
        assert_eq!(machine.appearance[0], SURFACE_FACE_REFLECTANCE);
        assert_eq!(vent.appearance[0], SURFACE_FACE_REFLECTANCE);
        assert_ne!(machine.albedo, vent.albedo);
    }

    #[test]
    fn shader_has_no_door_form_or_role_branch() {
        let shader = room_shader_source();
        for token in [
            "ARCH_FORM_DOOR",
            "MATERIAL_FORM_DOOR",
            "material_form == 10",
            "door_form",
            "role ==",
            "descriptor ==",
        ] {
            assert!(!shader.contains(token), "shader carries form role branch: {token}");
        }
        assert!(shader.contains("fn surface_form_for_hit(hit: Hit) -> SurfaceForm"));
    }

    fn direct_cpu_form(
        form: u32,
        provenance: rheo_dzog::provenance::ProvenanceRecord,
        face: rheo_dzog::observed_world::AppearanceFace,
        atlas_slot: u16,
        roughness: f32,
        form_scale: f32,
        albedo: [f32; 3],
    ) -> rheo_dzog::surface_form::SurfaceForm {
        use rheo_dzog::observed_world::{
            AppearanceRecord, SpatialFormStats,
        };
        rheo_dzog::surface_form::SurfaceForm {
            albedo,
            roughness,
            metallic: 0.23,
            emission: 0.12,
            form,
            form_scale,
            spatial: SpatialFormStats {
                band_energy: [0.1, 0.2, 0.3, 0.4],
                orientation_anisotropy: -0.31,
                edge_density: 0.27,
                contrast: 0.33,
                periodicity_scale: form_scale,
                component_size_mean: 0.14,
                relief: 0.61,
                roughness,
            },
            order: Default::default(),
            order_style: Default::default(),
            appearance: AppearanceRecord {
                face,
                coverage: 0.8,
                uv_u: [0.8, 0.1, 0.0],
                uv_v: [-0.1, 0.9, 0.0],
                atlas_owner: 2,
                atlas_slot,
                mip_owner: 3,
                sample_before_form: true,
            },
            coverage: 0.8,
            confidence: 0.7,
            seed: 0x1234_5678 ^ form,
            provenance,
        }
    }

    #[test]
    fn direct_cpu_surface_form_rows_preserve_carriers_and_isolate_inferred() {
        use rheo_dzog::observed_world::AppearanceFace;
        use rheo_dzog::provenance::{
            Origin as DzOrigin, ProducerRelation, ProvenanceRecord,
        };
        use rheo_dzog::surface_form::SurfaceForm;
        let observed_provenance = ProvenanceRecord::new(
            DzOrigin::Observed,
            ProducerRelation::ObservedEvidence,
            2,
        );
        let surface = direct_cpu_form(
            9,
            observed_provenance,
            AppearanceFace::Radiance,
            37,
            0.44,
            0.56,
            [0.11, 0.22, 0.33],
        );
        let door = direct_cpu_form(
            10,
            observed_provenance,
            AppearanceFace::Reflectance,
            23,
            0.41,
            0.37,
            [0.31, 0.28, 0.25],
        );
        let machine = direct_cpu_form(
            12,
            observed_provenance,
            AppearanceFace::Reflectance,
            51,
            0.62,
            0.68,
            [0.20, 0.24, 0.19],
        );
        let mut table = SurfaceFormTable::new();
        let rows = table
            .set_observed_forms(&[surface, door, machine])
            .expect("direct observed rows");
        assert_eq!(rows, vec![0, 1, 2]);
        for (row, cpu) in [surface, door, machine].iter().enumerate() {
            let gpu = table.form(row).expect("row");
            let compiled = compile_surface_form(cpu).expect("compiled");
            assert_eq!(*gpu, compiled);
            assert_eq!(gpu.albedo[0..3], cpu.albedo);
            assert_eq!(gpu.albedo[3], cpu.roughness);
            assert_eq!(gpu.optics[0], cpu.metallic);
            assert_eq!(gpu.optics[1], cpu.emission);
            assert_eq!(gpu.optics[2], cpu.form_scale);
            assert_eq!(gpu.optics[3], cpu.coverage);
            assert_eq!(gpu.seed[0], cpu.seed);
            assert_eq!(gpu.appearance[1], cpu.appearance.atlas_slot as u32);
            assert_eq!(gpu.atlas_owner(), 2);
            assert_eq!(gpu.mip_owner(), 3);
            assert!(gpu.sample_before_form());
            assert!(gpu.validate().is_ok());
        }
        assert_eq!(
            table.form(0).unwrap().appearance[0],
            SURFACE_FACE_RADIANCE
        );
        assert_eq!(table.form(1).unwrap().albedo[3], 0.41);
        assert_eq!(table.form(1).unwrap().optics[2], 0.37);
        assert_eq!(table.form(2).unwrap().optics[2], 0.68);
        // Direct architecture rows are compiled without architecture role
        // priors; identical rows share a slot and each row equals the direct
        // CPU compiler output.
        let arch_rows = table
            .set_architecture_surface_forms(&[door, machine, door])
            .expect("direct arch rows");
        assert!(arch_rows[0] >= SURFACE_FORM_ARCH_BASE as u32 + 1);
        assert_eq!(arch_rows[0], arch_rows[2], "identical rows dedupe");
        assert_ne!(arch_rows[0], arch_rows[1]);
        assert_eq!(
            *table.form(arch_rows[0] as usize).unwrap(),
            compile_surface_form(&door).unwrap()
        );
        assert_eq!(
            *table.form(arch_rows[1] as usize).unwrap(),
            compile_surface_form(&machine).unwrap()
        );
        // Setting one observed row preserves its measured fields too.
        assert_eq!(table.set_observed_form(9, &door).unwrap(), 9);
        assert_eq!(*table.form(9).unwrap(), compile_surface_form(&door).unwrap());

        // Inferred forms never carry radiance or observed pages/owners.
        let mut inferred = surface;
        inferred.provenance = ProvenanceRecord::inferred_closure(4);
        inferred.appearance.face = AppearanceFace::Reflectance;
        let inferred_gpu = compile_surface_form(&inferred).expect("inferred row");
        assert_eq!(inferred_gpu.appearance[0], SURFACE_FACE_REFLECTANCE);
        assert_eq!(inferred_gpu.appearance[1], SURFACE_ATLAS_NONE);
        assert_eq!(inferred_gpu.atlas_owner(), 0);
        assert_eq!(inferred_gpu.mip_owner(), 0);
        assert!(!inferred_gpu.sample_before_form());
        assert!(!inferred_gpu.writes_evidence());
        let inferred_rows = table.set_observed_forms(&[inferred]).expect("inferred table");
        assert_eq!(inferred_rows, vec![0]);
        assert_eq!(table.form(0).unwrap().appearance[1], SURFACE_ATLAS_NONE);
        // Inferred radiance face is refused and the table stays unchanged.
        let before = *table.form(0).unwrap();
        let mut bad = inferred;
        bad.appearance.face = AppearanceFace::Radiance;
        let error = table.set_observed_forms(&[bad]).unwrap_err();
        assert!(error.contains("radiance face"), "{error}");
        assert_eq!(*table.form(0).unwrap(), before);
        assert!(compile_surface_form(&bad).is_err());

        // Per-carrier direct upload: provenance join law rejects an inferred
        // carrier claiming an observed form (inferred-on-observed) and an
        // inferred carrier claiming a field tile.
        let carrier_tri = ObservedTriangle {
            p0: [0.0, 0.0, 0.0, 0.0],
            p1: [1.0, 0.0, 0.0, 0.0],
            p2: [0.0, 1.0, 0.0, encode_architecture_provenance(DzOrigin::Observed)],
            normal: [0.0, 0.0, 1.0, -4100.0],
            albedo: [0.5, 0.5, 0.5, 0.0],
            uv0: [0.4, 10.0, 0.41, 0.0],
            ..ObservedTriangle::default()
        };
        let observed_carrier = SurfaceFormCarrierTriangle {
            triangle: carrier_tri,
            form_row: 0,
            provenance: observed_provenance,
            field_tile: Some(17),
        };
        let (prepared, unique) =
            prepare_surface_form_carriers(&[door], &[observed_carrier]).expect("prepare");
        assert_eq!(unique, 1);
        assert_eq!(prepared.len(), 1);
        assert_eq!(prepared[0].gpu.appearance[1], 17);
        assert_eq!(prepared[0].gpu.albedo[3], 0.41);
        assert_eq!(prepared[0].gpu.optics[2], 0.37);
        assert_eq!(
            prepared[0].triangle.p2[3],
            encode_architecture_provenance(DzOrigin::Observed)
        );
        // The prepared carrier is a validated protocol record: support digest,
        // provenance join, material/form identity and confidence propagate.
        let record = &prepared[0].record;
        assert_eq!(record.carrier, crate::surface_query::SurfaceCarrier::ExactArchitectureObject);
        assert_eq!(record.material, door.form);
        assert_eq!(record.form, door);
        assert_eq!(record.confidence, door.confidence);
        assert_eq!(record.support_digest(), record.support_key().digest());
        assert_eq!(record.joined_provenance().unwrap().origin, DzOrigin::Observed);
        let hit = record.to_hit([0.0, 0.0, -1.0]).expect("protocol hit");
        assert_eq!(hit.support_digest, record.support_digest());
        assert_eq!(hit.parity, 0);
        assert_eq!(hit.material, door.form);
        assert_eq!(hit.form, door);
        assert_eq!(hit.confidence, door.confidence);
        let inferred_carrier = SurfaceFormCarrierTriangle {
            provenance: ProvenanceRecord::inferred_closure(0),
            ..observed_carrier
        };
        let error =
            prepare_surface_form_carriers(&[door], &[inferred_carrier]).unwrap_err();
        assert!(error.contains("inferred-on-observed"), "{error}");
        // Observed carrier with an inferred form may not claim a field tile.
        let inferred_form = SurfaceForm {
            provenance: ProvenanceRecord::inferred_closure(0),
            ..door
        };
        let error = prepare_surface_form_carriers(
            &[inferred_form],
            &[SurfaceFormCarrierTriangle {
                field_tile: Some(17),
                ..observed_carrier
            }],
        )
        .unwrap_err();
        assert!(error.contains("field tile"), "{error}");
        // Out-of-range field tile and form row are refused.
        let error = prepare_surface_form_carriers(
            &[door],
            &[SurfaceFormCarrierTriangle {
                field_tile: Some(FIELD_ATLAS_SLOTS as u32),
                ..observed_carrier
            }],
        )
        .unwrap_err();
        assert!(error.contains("out of bounds"), "{error}");
        let error = prepare_surface_form_carriers(
            &[door],
            &[SurfaceFormCarrierTriangle {
                form_row: 9,
                ..observed_carrier
            }],
        )
        .unwrap_err();
        assert!(error.contains("out of bounds"), "{error}");
    }

    #[test]
    fn architecture_light_roles_survive_surface_form_triangle_encoding() {
        use rheo_dzog::observed_world::AppearanceFace;
        use rheo_dzog::provenance::{
            Origin as DzOrigin, ProducerRelation, ProvenanceRecord,
        };
        let observed = ProvenanceRecord::new(
            DzOrigin::Observed,
            ProducerRelation::ObservedEvidence,
            2,
        );
        let wall_form = direct_cpu_form(
            10,
            observed,
            AppearanceFace::Reflectance,
            11,
            0.4,
            0.5,
            [0.8, 0.7, 0.5],
        );
        let screen_form = direct_cpu_form(
            12,
            observed,
            AppearanceFace::Reflectance,
            12,
            0.4,
            0.5,
            [0.3, 0.6, 0.8],
        );
        let carrier = |form_row: u32, role: u32| {
            let x = if role == 8 { 0.0 } else { 3.0 };
            // Compact fixture (area .16 m^2) vs large panel (area .5625 m^2):
            // the lobe law is driven by measured emitter area.
            let extent = if role == 8 { 0.8 } else { 1.5 };
            let mut triangle = ObservedTriangle {
                p0: [x, 1.5, 0.0, 0.0],
                p1: [x + extent, 1.5, 0.0, 0.0],
                p2: [x, 1.5 + extent, 0.0, 0.0],
                normal: [0.0, 0.0, 1.0, -(4100.0 + role as f32)],
                albedo: [0.8, 0.7, 0.5, 0.8],
                ..ObservedTriangle::default()
            };
            triangle.p2[3] = encode_architecture_provenance(DzOrigin::Observed);
            SurfaceFormCarrierTriangle {
                triangle,
                form_row,
                provenance: observed,
                field_tile: None,
            }
        };
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: None,
            force_fallback_adapter: false,
            apply_limit_buckets: false,
        }))
        .expect("adapter");
        let features = if adapter.features().contains(wgpu::Features::PIPELINE_CACHE) {
            wgpu::Features::PIPELINE_CACHE
        } else {
            wgpu::Features::empty()
        };
        let limits = adapter.limits();
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("dzog architecture role test"),
            required_features: features,
            required_limits: limits,
            experimental_features: wgpu::ExperimentalFeatures::disabled(),
            memory_hints: wgpu::MemoryHints::Performance,
            trace: wgpu::Trace::Off,
        }))
        .expect("device");
        let mut renderer = RoomRenderer::new_reference(
            &device,
            &queue,
            wgpu::TextureFormat::Rgba8UnormSrgb,
            [4, 4, 4],
            [4, 4, 4],
            [4, 4, 4],
            [4, 4, 4],
        )
        .expect("renderer");
        renderer
            .set_architecture_triangles_with_surface_forms(
                &queue,
                &[wall_form, screen_form],
                &[carrier(0, 8), carrier(1, 13)],
            )
            .expect("upload");
        let wall = renderer
            .architecture_lights
            .iter()
            .find(|light| light.room == 4096 + 8)
            .expect("role-8 wall lamp light");
        assert!((wall.outer_cos - ARCH_WALL_LAMP_OUTER_COS).abs() < 1.0e-6);
        assert!((wall.inner_cos - ARCH_WALL_LAMP_INNER_COS).abs() < 1.0e-6);
        assert!(wall.direction[2] > 0.99, "wall lamp points along fixture normal");
        if let Some(screen) = renderer
            .architecture_lights
            .iter()
            .find(|light| light.room == 4096 + 13)
        {
            assert!((screen.outer_cos - ARCH_SCREEN_OUTER_COS).abs() < 1.0e-6);
            assert!(screen.direction[2] > 0.99, "screen spills along face normal");
        }
        assert!(
            renderer
                .architecture_lights
                .iter()
                .all(|light| light.room < 4096 + 256),
            "emitters carry media roles, not interned form rows: {:?}",
            renderer
                .architecture_lights
                .iter()
                .map(|light| light.room)
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn observed_detail_carrier_is_band_limited_and_provenance_isolated() {
        let mut energy_full = 0.0f32;
        let mut energy_mid = 0.0f32;
        let mut energy_coarse = 0.0f32;
        for y in 0..16 {
            for x in 0..16 {
                let hi = if (x + y) % 2 == 0 { 0.55 } else { 0.45 };
                let residual_full =
                    observed_detail_residual(true, 0.8, 1.0, 0.8, [hi; 3], [0.50; 3]);
                let residual_mid =
                    observed_detail_residual(true, 0.8, 2.0, 0.8, [hi; 3], [0.50; 3]);
                let residual_coarse =
                    observed_detail_residual(true, 0.8, 3.0, 0.8, [hi; 3], [0.50; 3]);
                energy_full += residual_full[0] * residual_full[0];
                energy_mid += residual_mid[0] * residual_mid[0];
                if residual_coarse[0] != 0.0 {
                    energy_coarse += residual_coarse[0] * residual_coarse[0];
                }
            }
        }
        assert!(energy_full > 0.0, "high-pass band is not retained");
        assert!(
            energy_mid > 0.0 && energy_mid < energy_full,
            "footprint rolloff missing: {energy_full} vs {energy_mid}"
        );
        assert_eq!(energy_coarse, 0.0, "coarse footprint aliases the band");
        assert_eq!(observed_detail_keep(1.0), 1.0);
        assert!((observed_detail_keep(2.0) - 0.5).abs() < 1.0e-6);
        assert_eq!(observed_detail_keep(3.0), 0.0);
        assert_eq!(observed_detail_keep(16.0), 0.0);
        // Provenance gates before the residual: inferred supports never carry
        // observed high-pass detail, and zero coverage carries nothing.
        assert_eq!(
            observed_detail_residual(false, 1.0, 1.0, 0.8, [0.9; 3], [0.1; 3]),
            [0.0; 3]
        );
        assert_eq!(
            observed_detail_residual(true, 0.0, 1.0, 0.8, [0.9; 3], [0.1; 3]),
            [0.0; 3]
        );
        assert_eq!(
            observed_detail_residual(true, 1.0, 1.0, 0.8, [0.9; 3], [0.1; 3]),
            [0.64; 3]
        );
        // The shader implements the same law with the provenance gate before
        // any observed atlas/field sample read and screen-derivative footprint
        // limiting.
        let source = room_shader_source();
        let function = source
            .split("fn observed_detail_band(")
            .nth(1)
            .expect("observed_detail_band");
        let gate = function
            .find("if (!observed_support")
            .expect("observed detail provenance gate");
        let material_sample = function
            .find("textureSampleLevel(observed_textures")
            .expect("observed atlas sample");
        let field_sample = function
            .find("textureSampleLevel(field_atlas_tex")
            .expect("field atlas sample");
        assert!(gate < material_sample, "atlas read before provenance gate");
        assert!(gate < field_sample, "field atlas read before provenance gate");
        assert!(function.contains("fwidth(hit.tex_uv.x)"));
        assert!(function.contains("observed_detail_keep(texel_foot)"));
        assert!(function.contains("observed_detail_keep(texels)"));
        assert!(source.contains("fn observed_detail_keep(texel_foot: f32) -> f32"));
        assert!(source.contains("holon_params.arch8.y"));
        for forbidden in ["role ==", "descriptor ==", "ARCH_FORM_", "hue="] {
            assert!(
                !function.contains(forbidden),
                "observed detail carrier gained role/hue branch: {forbidden}"
            );
        }
    }

    #[test]
    fn room_surface_query_adapter_enforces_precedence_and_join_law() {
        use crate::surface_query::{
            SurfaceCarrier, SurfaceHit, SurfaceRay, SupportKey,
        };
        use rheo_dzog::observed_world::AppearanceFace;
        use rheo_dzog::provenance::{
            Origin as DzOrigin, ProducerRelation, ProvenanceRecord,
        };
        let observed_provenance = ProvenanceRecord::new(
            DzOrigin::Observed,
            ProducerRelation::ObservedEvidence,
            1,
        );
        let observed = direct_cpu_form(
            9,
            observed_provenance,
            AppearanceFace::Reflectance,
            37,
            0.44,
            0.56,
            [0.11, 0.22, 0.33],
        );
        let inferred = direct_cpu_form(
            9,
            ProvenanceRecord::inferred_closure(0),
            AppearanceFace::Reflectance,
            0,
            0.44,
            0.56,
            [0.11, 0.22, 0.33],
        );
        let ray = SurfaceRay {
            origin: [0.0; 3],
            direction: [0.0, 0.0, 1.0],
            tmax: 100.0,
        };
        let make_hit = |carrier: SurfaceCarrier,
                        primitive: u64,
                        t: f32,
                        form: rheo_dzog::surface_form::SurfaceForm,
                        provenance: ProvenanceRecord| {
            SurfaceHit::new(
                carrier,
                t,
                [0.0, 0.0, t],
                [0.0, 0.0, -1.0],
                4,
                form,
                provenance,
                SupportKey {
                    carrier,
                    primitive,
                    material: 4,
                    form: form.form,
                    seed: form.seed,
                },
                0.8,
                ray.direction,
            )
            .expect("valid hit")
        };
        let shell = make_hit(
            SurfaceCarrier::ImplicitShell,
            1,
            1.0,
            inferred,
            ProvenanceRecord::inferred_closure(0),
        );
        let arch = make_hit(
            SurfaceCarrier::ExactArchitectureObject,
            2,
            2.0,
            inferred,
            ProvenanceRecord::inferred_closure(0),
        );
        let mesh = make_hit(
            SurfaceCarrier::ObservedMeshLeaf,
            3,
            5.0,
            observed,
            observed_provenance,
        );
        assert_eq!(
            select_room_surface_carrier(&[shell, arch], ray)
                .unwrap()
                .unwrap()
                .carrier,
            SurfaceCarrier::ExactArchitectureObject
        );
        assert_eq!(
            select_room_surface_carrier(&[shell, arch, mesh], ray)
                .unwrap()
                .unwrap()
                .carrier,
            SurfaceCarrier::ObservedMeshLeaf
        );
        // Inferred carrier borrowing an observed form is refused by the join.
        let error = SurfaceHit::new(
            SurfaceCarrier::HolonFieldDda,
            2.0,
            [0.0, 0.0, 2.0],
            [0.0, 0.0, -1.0],
            4,
            observed,
            ProvenanceRecord::inferred_closure(0),
            SupportKey {
                carrier: SurfaceCarrier::HolonFieldDda,
                primitive: 4,
                material: 4,
                form: observed.form,
                seed: observed.seed,
            },
            0.8,
            ray.direction,
        )
        .unwrap_err();
        assert!(error.contains("inferred-on-observed"), "{error}");
    }

    #[test]
    fn room_surface_dispatch_uses_one_law_for_visibility_shadow_gi_walk() {
        use crate::surface_query::{
            SurfaceCarrier, SurfaceCarrierRecord, SurfaceRay, SurfaceQuery,
        };
        use rheo_dzog::observed_world::AppearanceFace;
        use rheo_dzog::provenance::{
            Origin as DzOrigin, ProducerRelation, ProvenanceRecord,
        };
        let observed_provenance = ProvenanceRecord::new(
            DzOrigin::Observed,
            ProducerRelation::ObservedEvidence,
            1,
        );
        let observed = direct_cpu_form(
            9,
            observed_provenance,
            AppearanceFace::Reflectance,
            37,
            0.44,
            0.56,
            [0.11, 0.22, 0.33],
        );
        let inferred = direct_cpu_form(
            9,
            ProvenanceRecord::inferred_closure(0),
            AppearanceFace::Reflectance,
            0,
            0.44,
            0.56,
            [0.11, 0.22, 0.33],
        );
        let ray = SurfaceRay {
            origin: [0.0; 3],
            direction: [0.0, 0.0, 1.0],
            tmax: 100.0,
        };
        let record = |carrier: SurfaceCarrier,
                      primitive: u64,
                      t: f32,
                      material: u32,
                      form: rheo_dzog::surface_form::SurfaceForm,
                      provenance: ProvenanceRecord,
                      confidence: f32| {
            SurfaceCarrierRecord::new(
                carrier,
                primitive,
                material,
                form,
                provenance,
                confidence,
                [0.0, 0.0, t],
                [0.0, 0.0, -1.0],
                t,
            )
            .expect("valid carrier record")
        };
        // Stronger carriers are farther: precedence, not distance, selects.
        let shell = record(
            SurfaceCarrier::ImplicitShell,
            1,
            1.0,
            7,
            inferred,
            ProvenanceRecord::inferred_closure(0),
            0.20,
        );
        let holon = record(
            SurfaceCarrier::HolonFieldDda,
            2,
            1.5,
            6,
            inferred,
            ProvenanceRecord::inferred_closure(0),
            0.30,
        );
        let arch = record(
            SurfaceCarrier::ExactArchitectureObject,
            3,
            2.0,
            5,
            inferred,
            ProvenanceRecord::inferred_closure(0),
            0.40,
        );
        let mesh = record(
            SurfaceCarrier::ObservedMeshLeaf,
            4,
            5.0,
            4,
            observed,
            observed_provenance,
            0.75,
        );
        let witness = record(
            SurfaceCarrier::ObservedWitnessDepth,
            5,
            6.0,
            3,
            observed,
            observed_provenance,
            0.90,
        );
        for order in [
            vec![shell.clone(), arch.clone(), mesh.clone(), holon.clone(), witness.clone()],
            vec![witness.clone(), holon.clone(), mesh.clone(), arch.clone(), shell.clone()],
        ] {
            let mut dispatch = RoomSurfaceDispatch::new();
            for entry in order {
                dispatch.register(entry).expect("register");
            }
            let visibility = dispatch.select_visibility(ray).unwrap().unwrap();
            let shadow = dispatch.select_shadow(ray).unwrap().unwrap();
            let gi = dispatch.select_gi(ray).unwrap().unwrap();
            let walk = dispatch.select_walk(ray).unwrap().unwrap();
            assert_eq!(visibility, shadow);
            assert_eq!(visibility, gi);
            assert_eq!(visibility, walk);
            assert_eq!(dispatch.query(ray).unwrap(), visibility);
            assert_eq!(visibility.carrier, SurfaceCarrier::ObservedWitnessDepth);
            assert_eq!(visibility.material, 3);
            assert_eq!(visibility.form, observed);
            assert_eq!(visibility.confidence, 0.90);
            assert_eq!(visibility.support.carrier, SurfaceCarrier::ObservedWitnessDepth);
            assert_eq!(visibility.support.primitive, 5);
            assert_eq!(visibility.support.material, 3);
            assert_eq!(visibility.support.form, observed.form);
            assert_eq!(visibility.support.seed, observed.seed);
            assert_eq!(visibility.parity, 0);
            // Digest is deterministic from carrier identity and sensitive.
            let digest = visibility.support_digest;
            assert_eq!(digest, witness.support_digest());
            assert_ne!(digest, mesh.support_digest());
        }
        // Within one carrier class the nearest hit wins deterministically.
        let near = record(
            SurfaceCarrier::ExactArchitectureObject,
            10,
            2.0,
            5,
            inferred,
            ProvenanceRecord::inferred_closure(0),
            0.40,
        );
        let far = record(
            SurfaceCarrier::ExactArchitectureObject,
            11,
            4.0,
            5,
            inferred,
            ProvenanceRecord::inferred_closure(0),
            0.40,
        );
        for order in [vec![far.clone(), near.clone()], vec![near.clone(), far.clone()]] {
            let mut dispatch = RoomSurfaceDispatch::new();
            for entry in order {
                dispatch.register(entry).unwrap();
            }
            assert_eq!(dispatch.select(ray).unwrap().unwrap().t, 2.0);
        }
        // Inferred-on-observed and observed-carrier-with-inferred-provenance
        // are refused at dispatch registration.
        let mut dispatch = RoomSurfaceDispatch::new();
        let error = dispatch
            .register(SurfaceCarrierRecord {
                carrier: SurfaceCarrier::HolonFieldDda,
                primitive: 2,
                material: 4,
                form: observed,
                carrier_provenance: ProvenanceRecord::inferred_closure(0),
                confidence: 0.5,
                point: [0.0, 0.0, 1.0],
                normal: [0.0, 0.0, -1.0],
                t: 1.0,
                field_tile: None,
            })
            .unwrap_err();
        assert!(error.contains("inferred-on-observed"), "{error}");
        let error = dispatch
            .register(SurfaceCarrierRecord {
                carrier: SurfaceCarrier::ObservedMeshLeaf,
                primitive: 3,
                material: 4,
                form: observed,
                carrier_provenance: ProvenanceRecord::inferred_closure(0),
                confidence: 0.5,
                point: [0.0, 0.0, 1.0],
                normal: [0.0, 0.0, -1.0],
                t: 1.0,
                field_tile: None,
            })
            .unwrap_err();
        assert!(error.contains("observed carrier"), "{error}");
        // Parity is ray-relative: the same support from behind flips parity
        // while keeping digest and support identity.
        let back_ray = SurfaceRay {
            direction: [0.0, 0.0, -1.0],
            ..ray
        };
        let back = witness.to_hit(back_ray.direction).unwrap();
        assert_eq!(back.parity, 1);
        assert_eq!(back.support_digest, witness.support_digest());
        let front = witness.to_hit(ray.direction).unwrap();
        assert_eq!(front.parity, 0);
    }

    #[test]
    fn legacy_architecture_carriers_route_through_the_protocol_join_law() {
        use rheo_dzog::provenance::Origin as DzOrigin;
        let make = |origin: DzOrigin, z: f32| ObservedTriangle {
            p0: [0.0, 0.0, z, 0.0],
            p1: [1.0, 0.0, z, 0.0],
            p2: [0.0, 1.0, z, encode_architecture_provenance(origin)],
            normal: [0.0, 0.0, 1.0, -4110.0],
            albedo: [0.42, 0.36, 0.28, 0.0],
            uv0: [0.5, 45.0, 0.55, 0.0],
            ..ObservedTriangle::default()
        };
        let triangles = vec![make(DzOrigin::Observed, 0.0), make(DzOrigin::Inferred, 1.0)];
        let field_tiles = [17u32, 19u32];
        let (prepared, unique) = prepare_legacy_architecture_carriers(
            &triangles,
            &field_tiles,
            [0.12, 0.88, 1.0, 0.38],
            true,
        )
        .expect("legacy prepare");
        assert_eq!(unique, 2);
        assert_eq!(prepared.len(), 2);
        assert_eq!(prepared[0].gpu.appearance[1], 17);
        assert_eq!(prepared[1].gpu.appearance[1], SURFACE_ATLAS_NONE);
        assert_eq!(prepared[0].record.joined_provenance().unwrap().origin, DzOrigin::Observed);
        assert_eq!(prepared[1].record.joined_provenance().unwrap().origin, DzOrigin::Inferred);
        assert_eq!(
            prepared[0].triangle.p2[3],
            encode_architecture_provenance(DzOrigin::Observed)
        );
        assert_eq!(
            prepared[1].triangle.p2[3],
            encode_architecture_provenance(DzOrigin::Inferred)
        );
        // Deterministic repeat and digest sensitivity.
        let (again, _) = prepare_legacy_architecture_carriers(
            &triangles,
            &field_tiles,
            [0.12, 0.88, 1.0, 0.38],
            true,
        )
        .expect("repeat");
        assert_eq!(prepared[0].record.support_digest(), again[0].record.support_digest());
        assert_ne!(prepared[0].record.support_digest(), prepared[1].record.support_digest());
        // Same legacy path with field tiles disabled strips observed pages too.
        let (strip, _) = prepare_legacy_architecture_carriers(
            &triangles,
            &[],
            [0.12, 0.88, 1.0, 0.38],
            false,
        )
        .expect("strip");
        assert_eq!(strip[0].gpu.appearance[1], SURFACE_ATLAS_NONE);
        assert_eq!(strip[1].gpu.appearance[1], SURFACE_ATLAS_NONE);
        // Invalid geometry is refused atomically instead of bypassing the law.
        let mut bad = triangles.clone();
        bad[0].p0[0] = f32::NAN;
        assert!(prepare_legacy_architecture_carriers(
            &bad,
            &field_tiles,
            [0.12, 0.88, 1.0, 0.38],
            true
        )
        .is_err());
    }
