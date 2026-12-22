    use super::*;
    use crate::surface_query::{
        SurfaceCarrier, SurfaceCarrierGpu, SurfaceCarrierGpuTable, SurfaceCarrierRecord,
        SurfaceHit, SurfaceRay, SupportKey, SURFACE_CARRIER_GPU_ROW_BYTES,
        SURFACE_CARRIER_KIND_COUNT, SURFACE_CARRIER_ORIGIN_INFERRED,
        SURFACE_CARRIER_ORIGIN_OBSERVED,
    };
    use rheo_dzog::provenance::{Origin, ProducerRelation, ProvenanceRecord};

    fn observed_provenance() -> ProvenanceRecord {
        ProvenanceRecord::new(Origin::Observed, ProducerRelation::ObservedEvidence, 1)
    }

    fn inferred_provenance() -> ProvenanceRecord {
        ProvenanceRecord::inferred_closure(2)
    }

    fn observed_form() -> rheo_dzog::surface_form::SurfaceForm {
        carrier_form_placeholder(observed_provenance(), 0x1111).expect("observed form")
    }

    fn inferred_form() -> rheo_dzog::surface_form::SurfaceForm {
        carrier_form_placeholder(inferred_provenance(), 0x2222).expect("inferred form")
    }

    #[test]
    fn room_surface_dispatch_registers_every_renderer_carrier_kind() {
        let ray = SurfaceRay {
            origin: [0.0; 3],
            direction: [0.0, 0.0, 1.0],
            tmax: 100.0,
        };
        let mut dispatch = RoomSurfaceDispatch::new();
        // Stronger carriers are farther: precedence, not distance, selects.
        dispatch
            .register_implicit_shell_panel(
                1,
                7,
                inferred_form(),
                inferred_provenance(),
                0.20,
                [0.0, 0.0, 1.0],
                [0.0, 0.0, -1.0],
                1.0,
            )
            .unwrap();
        dispatch
            .register_holon_field_dda(
                2,
                6,
                inferred_form(),
                inferred_provenance(),
                0.30,
                [0.0, 0.0, 1.5],
                [0.0, 0.0, -1.0],
                1.5,
            )
            .unwrap();
        dispatch
            .register_exact_architecture_object(
                3,
                5,
                observed_form(),
                observed_provenance(),
                0.40,
                [0.0, 0.0, 2.0],
                [0.0, 0.0, -1.0],
                2.0,
            )
            .unwrap();
        dispatch
            .register_observed_mesh_leaf(
                4,
                4,
                observed_form(),
                observed_provenance(),
                0.75,
                [0.0, 0.0, 5.0],
                [0.0, 0.0, -1.0],
                5.0,
            )
            .unwrap();
        dispatch
            .register_observed_witness_depth(
                5,
                3,
                observed_form(),
                observed_provenance(),
                0.90,
                [0.0, 0.0, 6.0],
                [0.0, 0.0, -1.0],
                6.0,
            )
            .unwrap();
        assert_eq!(dispatch.entries().len(), SURFACE_CARRIER_KIND_COUNT);
        let visibility = dispatch.select_visibility(ray).unwrap().unwrap();
        assert_eq!(visibility.carrier, SurfaceCarrier::ObservedWitnessDepth);
        assert_eq!(dispatch.select_shadow(ray).unwrap().unwrap(), visibility);
        assert_eq!(dispatch.select_gi(ray).unwrap().unwrap(), visibility);
        assert_eq!(dispatch.select_walk(ray).unwrap().unwrap(), visibility);
        assert_eq!(visibility.material, 3);
        assert_eq!(visibility.confidence, 0.90);
        assert_eq!(visibility.support.carrier, SurfaceCarrier::ObservedWitnessDepth);
        assert_eq!(visibility.support, SupportKey {
            carrier: SurfaceCarrier::ObservedWitnessDepth,
            primitive: 5,
            material: 3,
            form: observed_form().form,
            seed: observed_form().seed,
        });
        assert_eq!(visibility.parity, 0);
        // GPU table mirrors all five registered kinds and their metadata.
        let table = dispatch.gpu_table().unwrap();
        table.validate().unwrap();
        assert_eq!(table.bytes().len(), SURFACE_CARRIER_KIND_COUNT * SURFACE_CARRIER_GPU_ROW_BYTES);
        for carrier in SurfaceCarrier::ALL {
            let row = table.row(carrier);
            assert!(row.enabled(), "{carrier:?} row enabled");
            assert_eq!(row.carrier(), Some(carrier));
            assert_eq!(row.is_observed_carrier_class(), carrier.is_observed_carrier());
            let record = dispatch
                .entries()
                .iter()
                .find(|record| record.carrier == carrier)
                .unwrap();
            assert_eq!(row.digest(), record.support_digest());
            assert_eq!(row.provenance(), Some(record.joined_provenance().unwrap()));
            assert_eq!(row.confidence(), record.confidence);
            assert_eq!(row.material(), record.material);
            assert_eq!(row.form_id(), record.form.form);
        }
        // Per-hit parity/digest/provenance propagation from a selected hit.
        let hit: SurfaceHit = visibility;
        let row = SurfaceCarrierGpu::from_hit(&hit, true).unwrap();
        assert_eq!(row.parity(), hit.parity);
        assert_eq!(row.digest(), hit.support_digest);
        assert_eq!(row.provenance(), Some(hit.provenance));
        // Rejection rules: inferred-on-observed, observed carrier with
        // inferred provenance, invalid geometry/confidence, atomic batch.
        let before = dispatch.entries().len();
        let error = dispatch
            .register_holon_field_dda(
                9,
                1,
                observed_form(),
                inferred_provenance(),
                0.5,
                [0.0, 0.0, 1.0],
                [0.0, 0.0, -1.0],
                1.0,
            )
            .unwrap_err();
        assert!(error.contains("inferred-on-observed"), "{error}");
        let error = dispatch
            .register_observed_mesh_leaf(
                9,
                1,
                observed_form(),
                inferred_provenance(),
                0.5,
                [0.0, 0.0, 1.0],
                [0.0, 0.0, -1.0],
                1.0,
            )
            .unwrap_err();
        assert!(error.contains("observed carrier"), "{error}");
        let error = dispatch
            .register_implicit_shell_panel(
                9,
                1,
                inferred_form(),
                inferred_provenance(),
                1.5,
                [0.0, 0.0, 1.0],
                [0.0, 0.0, -1.0],
                1.0,
            )
            .unwrap_err();
        assert!(error.contains("confidence"), "{error}");
        let error = dispatch
            .register_implicit_shell_panel(
                9,
                1,
                inferred_form(),
                inferred_provenance(),
                0.5,
                [f32::NAN, 0.0, 1.0],
                [0.0, 0.0, -1.0],
                1.0,
            )
            .unwrap_err();
        assert!(error.contains("geometry"), "{error}");
        assert_eq!(dispatch.entries().len(), before, "rejected records do not mutate");
        // A raw struct that skipped SurfaceCarrierRecord::new still cannot
        // enter the dispatch or GPU table.
        let bad = SurfaceCarrierRecord {
            carrier: SurfaceCarrier::HolonFieldDda,
            primitive: 9,
            material: 1,
            form: observed_form(),
            carrier_provenance: inferred_provenance(),
            confidence: 0.5,
            point: [0.0, 0.0, 1.0],
            normal: [0.0, 0.0, -1.0],
            t: 1.0,
            field_tile: None,
        };
        let good_shell = SurfaceCarrierRecord::new(
            SurfaceCarrier::ImplicitShell,
            10,
            1,
            inferred_form(),
            inferred_provenance(),
            0.5,
            [0.0, 0.0, 1.0],
            [0.0, 0.0, -1.0],
            1.0,
        )
        .unwrap();
        let error = dispatch
            .register_renderer_carriers(&[good_shell, bad])
            .unwrap_err();
        assert!(error.contains("inferred-on-observed"), "{error}");
        assert_eq!(dispatch.entries().len(), before, "atomic batch leaves no partial set");
    }

    #[test]
    fn legacy_direct_carrier_paths_route_through_registry_table() {
        let make = |origin: Origin, z: f32| ObservedTriangle {
            p0: [0.0, 0.0, z, 0.0],
            p1: [1.0, 0.0, z, 0.0],
            p2: [0.0, 1.0, z, encode_architecture_provenance(origin)],
            normal: [0.0, 0.0, 1.0, -4110.0],
            albedo: [0.42, 0.36, 0.28, 0.0],
            uv0: [0.5, 45.0, 0.55, 0.0],
            ..ObservedTriangle::default()
        };
        let triangles = vec![make(Origin::Observed, 0.0), make(Origin::Inferred, 1.0)];
        let (prepared, _) = prepare_legacy_architecture_carriers(
            &triangles,
            &[17u32, 19u32],
            [0.12, 0.88, 1.0, 0.38],
            true,
        )
        .expect("legacy carriers");
        let records: Vec<SurfaceCarrierRecord> =
            prepared.iter().map(|carrier| carrier.record.clone()).collect();
        let mut dispatch = RoomSurfaceDispatch::new();
        dispatch.register_renderer_carriers(&records).unwrap();
        let table = dispatch.gpu_table().unwrap();
        table.validate().unwrap();
        let row = table.row(SurfaceCarrier::ExactArchitectureObject);
        assert!(row.enabled());
        // The class provenance is the join floor across the registered
        // records: observed + inferred folds to inferred, never observed.
        assert_eq!(row.provenance().unwrap().origin, Origin::Inferred);
        assert_eq!(row.provenance().unwrap().origin.writes_evidence(), false);
        assert_eq!(row.provenance[3], 0);
        // A raw hand-built record still goes through the join law in the GPU
        // table builder; direct carrier paths cannot bypass it.
        let mut raw = records[0].clone();
        raw.carrier_provenance = inferred_provenance();
        raw.form = observed_form();
        assert!(SurfaceCarrierGpuTable::from_records(&[raw]).is_err());
        // Legacy geometry refusal is atomic and leaves the dispatch intact.
        let mut bad = triangles.clone();
        bad[0].p0[0] = f32::NAN;
        assert!(prepare_legacy_architecture_carriers(
            &bad,
            &[17, 19],
            [0.12, 0.88, 1.0, 0.38],
            true
        )
        .is_err());
        assert_eq!(dispatch.entries().len(), records.len());
    }

    #[test]
    fn gpu_carrier_registry_shader_contract_and_bootstrap_rows() {
        let source = room_shader_source();
        naga::front::wgsl::parse_str(&source).expect("room.wgsl parses");
        assert!(source.contains(
            "@group(0) @binding(66) var<storage, read> surface_carriers: array<CarrierRecord, SURFACE_CARRIER_SLOTS>;"
        ));
        for token in [
            "struct CarrierRecord",
            "fn carrier_record_eligible(",
            "fn carrier_hit_origin(",
            "fn carrier_hit_writes_evidence(",
            "fn architecture_origin_code(",
            "carrier_record_eligible(CARRIER_KIND_OBSERVED_WITNESS_DEPTH)",
            "carrier_record_eligible(CARRIER_KIND_OBSERVED_MESH_LEAF)",
            "carrier_record_eligible(CARRIER_KIND_EXACT_ARCHITECTURE_OBJECT)",
            "carrier_record_eligible(CARRIER_KIND_HOLON_FIELD_DDA)",
            "carrier_record_eligible(CARRIER_KIND_IMPLICIT_SHELL)",
            "hit.carrier = CARRIER_KIND_OBSERVED_WITNESS_DEPTH;",
            "hit.carrier = CARRIER_KIND_HOLON_FIELD_DDA;",
            "hit.carrier = CARRIER_KIND_IMPLICIT_SHELL;",
            "hit.carrier = CARRIER_KIND_EXACT_ARCHITECTURE_OBJECT;",
            "(*hit).carrier = select(",
            "CARRIER_KIND_OBSERVED_MESH_LEAF,",
            "CARRIER_KIND_EXACT_ARCHITECTURE_OBJECT,",
            "hit.carrier == CARRIER_KIND_OBSERVED_MESH_LEAF",
        ] {
            assert!(source.contains(token), "missing GPU carrier registry contract: {token}");
        }
        assert!(!source.contains("vec4<u32>(seed, 2u, 2u, 0u)"),
            "fallback form provenance must come from the registry row");
        // The generated CarrierRecord layout matches the 96-byte Rust row.
        let module = naga::front::wgsl::parse_str(&source).unwrap();
        let mut found = false;
        for (_, ty) in module.types.iter() {
            let naga::TypeInner::Struct { members, span } = &ty.inner else {
                continue;
            };
            if members.first().and_then(|m| m.name.as_deref()) != Some("digest_lo")
                || members.len() != 6
            {
                continue;
            }
            found = true;
            let names = [
                "digest_lo", "digest_hi", "identity", "surface", "provenance", "support",
            ];
            for (index, name) in names.iter().enumerate() {
                let member = members
                    .iter()
                    .find(|member| member.name.as_deref() == Some(*name))
                    .unwrap_or_else(|| panic!("missing CarrierRecord.{name}"));
                assert_eq!(member.offset as usize, index * 16);
            }
            assert_eq!(*span as usize, SURFACE_CARRIER_GPU_ROW_BYTES);
        }
        assert!(found, "CarrierRecord parsed");
        assert_eq!(std::mem::size_of::<SurfaceCarrierGpu>(), SURFACE_CARRIER_GPU_ROW_BYTES);
        // Bootstrap rows: all five kinds enabled, observed/inferred provenance
        // and forms agree with the registry law.
        let bootstrap = default_renderer_carrier_table();
        bootstrap.validate().unwrap();
        for carrier in SurfaceCarrier::ALL {
            let row = bootstrap.row(carrier);
            assert!(row.enabled());
            assert_eq!(row.carrier(), Some(carrier));
            assert_eq!(
                row.provenance().unwrap().origin.writes_evidence(),
                carrier.is_observed_carrier()
                    || carrier == SurfaceCarrier::ExactArchitectureObject
            );
        }
        assert_eq!(bootstrap.row(SurfaceCarrier::HolonFieldDda).provenance[0],
            SURFACE_CARRIER_ORIGIN_INFERRED);
        assert_eq!(bootstrap.row(SurfaceCarrier::ImplicitShell).provenance[0],
            SURFACE_CARRIER_ORIGIN_INFERRED);
        assert_eq!(bootstrap.row(SurfaceCarrier::ObservedMeshLeaf).provenance[0],
            SURFACE_CARRIER_ORIGIN_OBSERVED);
    }
