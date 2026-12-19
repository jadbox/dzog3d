    use super::*;

    #[test]
    fn bounce_count_is_derived_from_the_energy_threshold() {
        let bounces = gi_bounce_count(0.6, 0.002);
        assert_eq!(bounces, 13);
        assert!(0.6f32.powi(bounces as i32) <= 0.002);
        assert_eq!(gi_bounce_count(0.0, 0.002), 0);
        assert_eq!(gi_bounce_count(0.6, 1.0), 0);
        assert_eq!(gi_bounce_count(0.999, 1.0e-9), GI_MAX_BOUNCES);
    }

    #[test]
    fn shader_uses_the_chart_edge_margin() {
        let declaration = format!("const FIELD_EDGE: f32 = {CHART_EDGE_MARGIN};");
        assert!(
            room_shader_source().contains(&declaration),
            "shader edge constant drifted"
        );
        assert!(
            room_shader_source().contains("smoothstep(0.0, FIELD_EDGE, chart_edge(uv))"),
            "shader blend does not use the edge constant"
        );
    }

    #[test]
    fn gi_brick_table_compacts_the_support() {
        let dims = [16, 8, 16];
        let (support, counts, _) = build_gi_support(SupportSpec {
            room_min: [-8.0, 0.0, -2.0],
            room_max: [8.0, 5.0, 24.0],
            sectors: &[],
            portals: &[],
            side_room: Some(([-8.0, 0.0, 20.0], [8.0, 5.0, 24.0])),
            legacy_portal: Some(([4.8, 0.0, 20.0], [7.2, 2.8, 20.0])),
            dims,
            enabled: true,
            aperture: true,
            apertures: &[],
            fractional_apertures: &[],
        });
        let (table, stats) = build_gi_brick_table(&support, dims);
        assert_eq!(counts.iter().sum::<usize>(), dims.iter().product::<usize>());
        assert!(!table.is_empty());
        assert!(stats.active_bricks <= stats.total_bricks);
        assert!(stats.active_probes <= stats.dense_probes);
        assert_eq!(table.len(), stats.active_bricks);
        for pair in table.windows(2) {
            let left = (pair[0][2], pair[0][1], pair[0][0]);
            let right = (pair[1][2], pair[1][1], pair[1][0]);
            assert!(left < right, "brick table is not compacted in order");
        }
    }

    #[test]
    fn gi_brick_index_maps_active_slots() {
        let dims = [16, 8, 16];
        let (support, _, _) = build_gi_support(SupportSpec {
            room_min: [-8.0, 0.0, -2.0],
            room_max: [8.0, 5.0, 24.0],
            sectors: &[],
            portals: &[],
            side_room: Some(([-8.0, 0.0, 20.0], [8.0, 5.0, 24.0])),
            legacy_portal: Some(([4.8, 0.0, 20.0], [7.2, 2.8, 20.0])),
            dims,
            enabled: true,
            aperture: true,
            apertures: &[],
            fractional_apertures: &[],
        });
        let (table, _) = build_gi_brick_table(&support, dims);
        let (bricks, index) = build_gi_brick_index(&table, dims);
        assert_eq!(index.len(), bricks.iter().product::<usize>());
        for (slot, brick) in table.iter().enumerate() {
            let offset =
                (brick[2] as usize * bricks[1] + brick[1] as usize) * bricks[0] + brick[0] as usize;
            assert_eq!(index[offset], (slot + 1) as u16);
        }
    }

    #[test]
    fn gi_atlas_compaction_preserves_active_bricks() {
        let dims = [16, 8, 16];
        let (support, _, _) = build_gi_support(SupportSpec {
            room_min: [-8.0, 0.0, -2.0],
            room_max: [8.0, 5.0, 24.0],
            sectors: &[],
            portals: &[],
            side_room: Some(([-8.0, 0.0, 20.0], [8.0, 5.0, 24.0])),
            legacy_portal: Some(([4.8, 0.0, 20.0], [7.2, 2.8, 20.0])),
            dims,
            enabled: true,
            aperture: true,
            apertures: &[],
            fractional_apertures: &[],
        });
        let (table, _) = build_gi_brick_table(&support, dims);
        let dense: Vec<u8> = (0..dims.iter().product::<usize>() * 4)
            .map(|index| ((index / 4) % 251) as u8)
            .collect();
        let atlas = compact_gi_albedo(&dense, &table, dims);
        assert_eq!(atlas.len(), GI_ATLAS_DIMS.iter().product::<usize>() * 4);
        for (slot, brick) in table.iter().enumerate() {
            let sx = slot % GI_ATLAS_SLOTS[0];
            let sy = (slot / GI_ATLAS_SLOTS[0]) % GI_ATLAS_SLOTS[1];
            let sz = slot / (GI_ATLAS_SLOTS[0] * GI_ATLAS_SLOTS[1]);
            for z in 0..GI_BRICK_DIMS[2] {
                for y in 0..GI_BRICK_DIMS[1] {
                    for x in 0..GI_BRICK_DIMS[0] {
                        let gx = brick[0] as usize * GI_BRICK_DIMS[0] + x;
                        let gy = brick[1] as usize * GI_BRICK_DIMS[1] + y;
                        let gz = brick[2] as usize * GI_BRICK_DIMS[2] + z;
                        let source = if gx < dims[0] && gy < dims[1] && gz < dims[2] {
                            Some(((gz * dims[1] + gy) * dims[0] + gx) * 4)
                        } else {
                            None
                        };
                        let ax = sx * GI_BRICK_DIMS[0] + x;
                        let ay = sy * GI_BRICK_DIMS[1] + y;
                        let az = sz * GI_BRICK_DIMS[2] + z;
                        let target = ((az * GI_ATLAS_DIMS[1] + ay) * GI_ATLAS_DIMS[0] + ax) * 4;
                        for axis in 0..4 {
                            assert_eq!(
                                atlas[target + axis],
                                source.map_or(0, |index| dense[index + axis]),
                                "brick {brick:?} slot {slot} local {x},{y},{z}"
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn gi_atlas_residency_is_bounded() {
        let dims = [64, 20, 64];
        let support = vec![1u8; dims.iter().product::<usize>()];
        let (table, stats) = build_gi_brick_table(&support, dims);
        assert_eq!(table.len(), stats.total_bricks);
        assert!(table.len() > MAX_GI_BRICKS);
        let resident = &table[..table.len().min(MAX_GI_BRICKS)];
        assert_eq!(resident.len(), MAX_GI_BRICKS);
        let (bricks, index) = build_gi_brick_index(resident, dims);
        assert_eq!(index.len(), bricks.iter().product::<usize>());
        assert_eq!(
            index.iter().filter(|slot| **slot != 0).count(),
            MAX_GI_BRICKS
        );
        assert!(index.iter().all(|slot| *slot as usize <= MAX_GI_BRICKS));
        let dense = vec![1u8; dims.iter().product::<usize>() * 4];
        let atlas = compact_gi_albedo(&dense, resident, dims);
        assert_eq!(atlas.len(), GI_ATLAS_DIMS.iter().product::<usize>() * 4);
    }

    #[test]
    fn gi_brick_table_wins_on_a_level_scale_support() {
        let dims = [64, 20, 64];
        let mut support = vec![0u8; dims[0] * dims[1] * dims[2]];
        for z in 8..24 {
            for y in 0..5 {
                for x in 8..24 {
                    support[(z * dims[1] + y) * dims[0] + x] = 1;
                }
            }
        }
        let (table, stats) = build_gi_brick_table(&support, dims);
        assert!(!table.is_empty());
        assert!(table.len() <= MAX_GI_BRICKS);
        assert!(stats.active_probes < stats.dense_probes);
        assert!(stats.sparse_bytes < stats.dense_bytes);
        // The four-room chain fills every 4³ brick; the dense allocation wins
        // there and is the measured policy for that scene.
    }

    #[test]
    fn internal_flat_panel_marks_one_solid_distinction() {
        let dims = [4, 4, 4];
        let room_min = [0.0; 3];
        let room_max = [4.0; 3];
        let mut cells = vec![1u8; 64];
        let mut aperture = vec![1.0f32; 64];
        let sheet = Panel::new(
            [2.0, 0.0, 0.0],
            [2.0, 4.0, 4.0],
            PanelKind::Plain,
            [0.8; 3],
            [0.8; 3],
            0.0,
        );
        let floor = Panel::new(
            [0.0, 0.0, 0.0],
            [4.0, 0.01, 4.0],
            PanelKind::Plain,
            [0.8; 3],
            [0.8; 3],
            0.0,
        );
        mark_panel_distinctions(
            &mut cells,
            &mut aperture,
            &[sheet, floor],
            room_min,
            room_max,
            dims,
            &[(room_min, room_max)],
        );
        let at = |x: usize, y: usize, z: usize| (z * dims[1] + y) * dims[0] + x;
        assert_eq!(cells[at(2, 1, 1)], 0, "the sheet plane is one solid cell");
        assert_eq!(cells[at(1, 1, 1)], 1, "a free side remains");
        assert_eq!(cells[at(3, 1, 1)], 1, "the other free side remains");
        assert_eq!(cells[at(2, 1, 1)], 0);
        assert_eq!(aperture[at(2, 1, 1)], 0.0);
        assert_eq!(
            cells[at(1, 0, 1)],
            1,
            "the shell floor is not a second layer"
        );
    }

    #[test]
    fn portal_fraction_reads_the_one_aperture() {
        let dims = [4, 4, 4];
        let mut aperture = vec![0.0f32; 64];
        for z in 0..4 {
            for y in 2..4 {
                aperture[(z * 4 + y) * 4 + 2] = 1.0;
            }
        }
        let support = vec![1u8; 64];
        let portal = Portal {
            min: [2.0, 0.0, 0.0],
            max: [2.0, 4.0, 4.0],
            openness: 0.5,
            axis: PortalAxis::X,
        };
        let fractions =
            portal_aperture_fractions(&[portal], &aperture, &support, [0.0; 3], [4.0; 3], dims);
        assert!(
            (fractions[0] - 0.5).abs() < 1.0e-6,
            "field fraction {:?}",
            fractions[0]
        );
    }

    #[test]
    fn fractional_aperture_stamps_a_half_support_cell() {
        let dims = [4, 4, 4];
        let (cells, _, aperture) = build_gi_support(SupportSpec {
            room_min: [0.0, 0.0, 0.0],
            room_max: [4.0, 4.0, 4.0],
            sectors: &[],
            portals: &[],
            side_room: None,
            legacy_portal: None,
            dims,
            enabled: true,
            aperture: true,
            apertures: &[],
            fractional_apertures: &[([0.0, 0.0, 0.0], [4.0, 4.0, 4.0], 0.5)],
        });
        assert!(cells.contains(&2));
        assert!(aperture.iter().any(|value| (value - 0.5).abs() < 1.0e-6));
    }

    #[test]
    fn gi_support_marks_x_y_z_apertures() {
        let dims = [8, 8, 8];
        for axis in [PortalAxis::X, PortalAxis::Y, PortalAxis::Z] {
            let portal = Portal {
                min: [1.0, 1.0, 1.0],
                max: [3.0, 3.0, 3.0],
                openness: 1.0,
                axis,
            };
            let (support, counts, _) = build_gi_support(SupportSpec {
                room_min: [0.0, 0.0, 0.0],
                room_max: [4.0, 4.0, 4.0],
                sectors: &[([0.0, 0.0, 0.0], [4.0, 4.0, 4.0])],
                portals: &[portal],
                side_room: None,
                legacy_portal: None,
                dims,
                enabled: true,
                aperture: true,
                apertures: &[],
                fractional_apertures: &[],
            });
            assert!(counts[1] > 0, "axis {axis:?} has no aperture cells");
            assert!(support.contains(&2));
        }
    }

    #[test]
    fn gi_support_separates_walls_and_portal() {
        let dims = [16, 8, 16];
        let (bytes, counts, _) = build_gi_support(SupportSpec {
            room_min: [-8.0, 0.0, -2.0],
            room_max: [8.0, 5.0, 24.0],
            sectors: &[],
            portals: &[],
            side_room: Some(([-8.0, 0.0, 20.0], [8.0, 5.0, 24.0])),
            legacy_portal: Some(([4.8, 0.0, 20.0], [7.2, 2.8, 20.0])),
            dims,
            enabled: true,
            aperture: true,
            apertures: &[],
            fractional_apertures: &[],
        });
        assert_eq!(counts.iter().sum::<usize>(), dims.iter().product::<usize>());
        assert!(counts[0] > 0, "no free cells");
        assert!(counts[1] > 0, "no aperture cells");
        assert!(counts[2] > 0, "no wall cells");
        assert!(bytes.contains(&0));
        assert!(bytes.contains(&2));
        assert!(bytes.contains(&1));
        let (free, all_free, _) = build_gi_support(SupportSpec {
            room_min: [-8.0, 0.0, -2.0],
            room_max: [8.0, 5.0, 24.0],
            sectors: &[],
            portals: &[],
            side_room: Some(([-8.0, 0.0, 20.0], [8.0, 5.0, 24.0])),
            legacy_portal: Some(([4.8, 0.0, 20.0], [7.2, 2.8, 20.0])),
            dims,
            enabled: false,
            aperture: true,
            apertures: &[],
            fractional_apertures: &[],
        });
        assert!(free.iter().all(|&value| value == 1));
        assert_eq!(all_free[0], dims.iter().product::<usize>());
    }

    #[test]
    fn chart_gi_blend_is_zero_at_the_edge_and_continuous() {
        let global = 0.2;
        let local = 0.9;
        assert!((chart_gi_mix(global, local, 0.0) - global).abs() < 1.0e-6);
        assert!((chart_gi_mix(global, local, CHART_EDGE_MARGIN) - local).abs() < 1.0e-6);
        // Crossing the chart boundary has no jump; the correction rises from
        // zero to the local value over the same margin as the scatter chart.
        let mut previous = chart_gi_mix(global, local, -0.02);
        let mut last = previous;
        for step in 0..=30_000 {
            let edge = -0.02 + step as f32 * 0.000005;
            let value = chart_gi_mix(global, local, edge);
            assert!((value - previous).abs() < 2.0e-4, "jump at edge {edge}");
            assert!(value >= previous - 1.0e-6, "non-monotone at edge {edge}");
            previous = value;
            last = value;
        }
        assert!((last - local).abs() < 1.0e-3);
    }

    #[test]
    fn chart_gi_blend_is_idempotent_outside_the_margin() {
        assert_eq!(chart_gi_weight(-1.0), 0.0);
        assert_eq!(chart_gi_weight(0.0), 0.0);
        assert_eq!(chart_gi_weight(CHART_EDGE_MARGIN), 1.0);
        assert_eq!(chart_gi_weight(1.0), 1.0);
        assert_eq!(chart_gi_mix(0.2, 0.9, 0.0), 0.2);
        assert_eq!(chart_gi_mix(0.2, 0.9, 1.0), 0.9);
    }

    #[test]
    fn chart_overlaps_compose_by_partition_of_unity() {
        let weights = chart_partition_weights(&[0.0, 0.06, 0.2]);
        assert!((weights.iter().sum::<f32>() - 1.0).abs() < 1.0e-6);
        assert_eq!(weights[0], 0.0);
        let left = 1.0 * weights[0] + 0.5 * weights[1] + 0.25 * weights[2];
        let reversed = chart_partition_weights(&[0.2, 0.06, 0.0]);
        let right = 0.25 * reversed[0] + 0.5 * reversed[1] + 1.0 * reversed[2];
        assert!((left - right).abs() < 1.0e-6);
    }

    #[test]
    fn field_index_marks_single_charts_and_overlap_fallback() {
        let chart = |min: [f32; 3], max: [f32; 3]| FieldChart {
            min,
            max,
            sources: 0,
            priority: 1.0,
            medium_density: 0.0,
            medium_radius: 1.0,
            medium_albedo: [1.0; 3],
            medium_extinction: 0.0,
            medium_form: true,
            gi_albedo: [0.6; 3],
        };
        let charts = vec![
            chart([0.0, 0.0, 0.0], [2.0, 2.0, 2.0]),
            chart([3.0, 0.0, 0.0], [5.0, 2.0, 2.0]),
            chart([1.0, 0.0, 0.0], [3.0, 2.0, 2.0]),
        ];
        let index = build_field_index(&charts, &[0, 1, 2], [-2.0, 0.0, -2.0], [6.0, 4.0, 6.0]);
        let dims = FIELD_INDEX_DIMS;
        let cell = |x: usize, y: usize, z: usize| {
            let offset = ((z * dims[1] + y) * dims[0] + x) * 2;
            [index[offset], index[offset + 1]]
        };
        assert_eq!(cell(10, 4, 12), [1, 0]);
        assert_eq!(cell(24, 4, 12), [2, 0]);
        assert_eq!(cell(4, 4, 12), [0, 0]);
        assert_eq!(cell(14, 4, 12), [17, 0]);
        // With chart 2 evicted, a cell covered by it alone falls back to the
        // global field and carries the stale label.
        let index = build_field_index(&charts, &[0, 1], [-2.0, 0.0, -2.0], [6.0, 4.0, 6.0]);
        let dims = FIELD_INDEX_DIMS;
        let cell = |x: usize, y: usize, z: usize| {
            let offset = ((z * dims[1] + y) * dims[0] + x) * 2;
            [index[offset], index[offset + 1]]
        };
        assert_eq!(cell(18, 4, 12), [0, 1]);
        assert_eq!(cell(14, 4, 12), [1, 0]);
    }

    #[test]
    fn two_sided_sheet_uses_the_back_albedo() {
        // One vertical sheet at x = 1.5 in a 3^3 cell room. The centre cell is
        // solid; the +x free cell must take the front red and the -x free cell
        // the back blue, from the one material record.
        let triangle = ObservedTriangle {
            p0: [1.5, 0.0, 0.0, 0.0],
            p1: [1.5, 3.0, 0.0, 0.0],
            p2: [1.5, 0.0, 3.0, 0.0],
            normal: [1.0, 0.0, 0.0, 0.0],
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
        let materials = vec![SyntheticMaterial {
            base: [0.9, 0.05, 0.05],
            accent: [0.9, 0.05, 0.05],
            kind: 2,
            bullseye: 0.0,
            transmission: 0.0,
            ior: 1.0,
            density: 0.0,
            absorption: [0.0; 3],
            metallic: 0.0,
            roughness: 1.0,
            two_sided: true,
            back_albedo: [0.05, 0.1, 0.9],
            form: [0.0; 4],
            dispersion: 0.0,
            evidence_gain: 1.0,
            evidence_ref: 0.0,
        }];
        let dims = [3, 3, 3];
        let mut support = vec![1u8; 27];
        support[(1 * dims[1] + 1) * dims[0] + 1] = 0;
        let volume = build_gi_albedo(
            &[],
            &[],
            Some(&observed),
            Some(&materials),
            Some(&support),
            [0.0; 3],
            [3.0; 3],
            dims,
            0.5,
        );
        let cell = |x: usize, y: usize, z: usize| {
            let i = ((z * dims[1] + y) * dims[0] + x) * 4;
            [volume[i], volume[i + 1], volume[i + 2]]
        };
        let front = cell(2, 1, 1);
        let back = cell(0, 1, 1);
        assert!(front[0] > front[2], "front {front:?}");
        assert!(back[2] > back[0], "back {back:?}");
    }

    #[test]
    fn gi_albedo_is_a_chart_local_form_field() {
        let chart = |min: [f32; 3], max: [f32; 3], albedo: f32| FieldChart {
            min,
            max,
            sources: 0,
            priority: 1.0,
            medium_density: 0.0,
            medium_radius: 1.0,
            medium_albedo: [1.0; 3],
            medium_extinction: 0.0,
            medium_form: true,
            gi_albedo: [albedo; 3],
        };
        let charts = vec![chart([0.0, 0.0, 0.0], [2.0, 2.0, 2.0], 0.9)];
        let bytes = build_gi_albedo(
            &charts,
            &[0],
            None,
            None,
            None,
            [-2.0, 0.0, -2.0],
            [6.0, 4.0, 6.0],
            [4, 4, 4],
            0.3,
        );
        let cell = |x: usize, y: usize, z: usize| bytes[((z * 4 + y) * 4 + x) * 4];
        assert!((f32::from(cell(1, 1, 1)) / 255.0 - 0.9).abs() < 0.01);
        assert!((f32::from(cell(3, 3, 3)) / 255.0 - 0.3).abs() < 0.01);
    }

    #[test]
    fn zero_extent_axis_is_a_section_not_an_empty_box() {
        let chart = FieldChart {
            min: [-1.0, 0.0, 0.0],
            max: [1.0, 2.0, 0.0],
            sources: 0,
            priority: 1.0,
            medium_density: 0.0,
            medium_radius: 1.0,
            medium_albedo: [1.0; 3],
            medium_extinction: 0.0,
            medium_form: true,
            gi_albedo: [0.9; 3],
        };
        assert_eq!(chart_uv(&chart, [0.0, 1.0, 0.0]), [0.5, 0.5, 0.5]);
        assert!(chart_contains(&chart, [0.0, 1.0, 0.0], [0.0; 3]));
        assert!(!chart_contains(&chart, [0.0, 1.0, 0.5], [0.1; 3]));
        let bytes = build_gi_albedo(
            &[chart],
            &[0],
            None,
            None,
            None,
            [-2.0, 0.0, -2.0],
            [2.0, 2.0, 2.0],
            [4, 4, 4],
            0.3,
        );
        let cell = |x: usize, y: usize, z: usize| bytes[((z * 4 + y) * 4 + x) * 4];
        // z cell 2 is centred at +0.5, within half a cell of the section plane.
        assert!((f32::from(cell(2, 2, 2)) / 255.0 - 0.9).abs() < 0.01);
        assert!((f32::from(cell(2, 2, 0)) / 255.0 - 0.3).abs() < 0.01);
    }

    #[test]
    fn chart_selection_is_priority_bounded() {
        let charts: Vec<FieldChart> = (0..20)
            .map(|index| FieldChart {
                min: [0.0; 3],
                max: [1.0; 3],
                sources: 0,
                priority: index as f32,
                medium_density: 0.0,
                medium_radius: 1.0,
                medium_albedo: [1.0; 3],
                medium_extinction: 0.0,
                medium_form: true,
                gi_albedo: [0.6; 3],
            })
            .collect();
        let order = field_chart_order(&charts);
        assert_eq!(order.len(), MAX_FIELD_CHARTS);
        assert_eq!(order[0], 19);
        assert_eq!(order[MAX_FIELD_CHARTS - 1], 4);
    }

    #[test]
    fn gi_residual_is_relative_to_the_direct_field() {
        let bounces = gi_bounce_count(0.6, 0.002);
        for scale in [0.1f32, 1.0, 10.0] {
            let residual = scale * 0.6f32.powi(bounces as i32);
            assert!(residual / scale <= 0.002);
        }
    }

    #[test]
    fn cascade_has_no_fixed_one_bounce_limit() {
        let one = gi_bounce_count(0.6, 0.6);
        let full = gi_bounce_count(0.6, 0.002);
        assert_eq!(one, 1);
        assert!(full > one);
        assert!(0.6f32.powi(full as i32) < 0.6);
    }
