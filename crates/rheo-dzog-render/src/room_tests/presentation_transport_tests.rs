    use super::*;
    use crate::presentation_transport::{
        composition_code, ProcessMetadataGpu, ProcessPresentationRecord,
        ProcessPrimitiveKind, PROCESS_METADATA_ROW_BYTES,
        PROCESS_METADATA_SLOTS,
    };
    use crate::surface_query::{
        carrier_form_placeholder, SurfaceCarrier, SurfaceCarrierGpu, SurfaceCarrierGpuTable,
        SurfaceCarrierRecord,
    };
    use rheo_dzog::observed_world::AppearanceRecord;
    use rheo_dzog::process::CompositionRelation;
    use rheo_dzog::provenance::{Origin, ProducerRelation, ProvenanceRecord};

    fn observed_provenance() -> ProvenanceRecord {
        ProvenanceRecord::new(Origin::Observed, ProducerRelation::ObservedEvidence, 1)
    }

    fn inferred_provenance() -> ProvenanceRecord {
        ProvenanceRecord::inferred_closure(2)
    }

    fn observed_form_with_page() -> rheo_dzog::surface_form::SurfaceForm {
        let mut form = carrier_form_placeholder(observed_provenance(), 0x1111).unwrap();
        form.appearance = AppearanceRecord::observed_reflectance(0.8, 7);
        form.coverage = 0.8;
        form.confidence = 0.9;
        form
    }

    fn isolated_form(provenance: ProvenanceRecord) -> rheo_dzog::surface_form::SurfaceForm {
        let mut form = carrier_form_placeholder(provenance, 0x2222).unwrap();
        form.appearance = AppearanceRecord::observed_reflectance(0.0, 0);
        form.coverage = 0.0;
        form.confidence = 0.5;
        form
    }

    fn carrier_record(
        carrier: SurfaceCarrier,
        primitive: u64,
        material: u32,
        form: rheo_dzog::surface_form::SurfaceForm,
        provenance: ProvenanceRecord,
        confidence: f32,
    ) -> SurfaceCarrierRecord {
        SurfaceCarrierRecord::new(
            carrier,
            primitive,
            material,
            form,
            provenance,
            confidence,
            [0.0, 0.0, 1.0],
            [0.0, 0.0, -1.0],
            1.0,
        )
        .unwrap()
    }

    #[test]
    fn carrier_table_atomic_updates_tiles_parity_and_enabled_flags() {
        let observed = carrier_record(
            SurfaceCarrier::ObservedMeshLeaf,
            42,
            9,
            observed_form_with_page(),
            observed_provenance(),
            0.8,
        )
        .with_field_tile(17)
        .unwrap();
        assert_eq!(observed.field_tile(), 17);
        let hit = observed.to_hit([0.0, 0.0, -1.0]).unwrap();
        let hit_row = SurfaceCarrierGpu::from_hit(&hit, true).unwrap();
        assert_eq!(hit_row.field_tile(), 7, "hit row derives the form page tile");
        let table = SurfaceCarrierGpuTable::from_records(&[observed.clone()]).unwrap();
        table.validate().unwrap();
        assert_eq!(table.row(SurfaceCarrier::ObservedMeshLeaf).field_tile(), 17);
        assert_eq!(table.upload_bytes().unwrap().len(), SURFACE_CARRIER_KIND_COUNT * SURFACE_CARRIER_GPU_ROW_BYTES);

        // Explicit disable survives a later record update; unmentioned kinds
        // stay as they were.
        let mut updated = SurfaceCarrierGpuTable::new();
        updated
            .update_rows_atomic(&[*table.row(SurfaceCarrier::ObservedMeshLeaf)])
            .unwrap();
        updated.set_enabled(SurfaceCarrier::ObservedMeshLeaf, false);
        let mut next_record = carrier_record(
            SurfaceCarrier::ObservedMeshLeaf,
            43,
            10,
            observed_form_with_page(),
            observed_provenance(),
            0.7,
        )
        .with_field_tile(19)
        .unwrap();
        next_record.point = [0.0, 0.0, 2.0];
        updated.update_records_atomic(&[next_record.clone()]).unwrap();
        updated.validate().unwrap();
        let row = updated.row(SurfaceCarrier::ObservedMeshLeaf);
        assert!(!row.enabled(), "explicit disable must survive update");
        assert_eq!(row.material(), 10);
        assert_eq!(row.field_tile(), 19);
        assert!(!updated.enabled(SurfaceCarrier::ImplicitShell));
        // Old table was not mutated by the clone/update tests above.
        assert!(table.row(SurfaceCarrier::ObservedMeshLeaf).enabled());

        // Inferred records never carry observed tiles and invalid batches are
        // atomic (previous table intact).
        let inferred = carrier_record(
            SurfaceCarrier::HolonFieldDda,
            5,
            4,
            isolated_form(inferred_provenance()),
            inferred_provenance(),
            0.4,
        );
        assert!(inferred.clone().with_field_tile(3).is_err());
        let before = updated.clone();
        let bad = SurfaceCarrierRecord {
            carrier: SurfaceCarrier::HolonFieldDda,
            primitive: 6,
            material: 4,
            form: observed_form_with_page(),
            carrier_provenance: inferred_provenance(),
            confidence: 0.4,
            point: [0.0, 0.0, 1.0],
            normal: [0.0, 0.0, -1.0],
            t: 1.0,
            field_tile: None,
        };
        assert!(updated.update_records_atomic(&[inferred.clone(), bad.clone()]).is_err());
        assert_eq!(updated, before);
        // update_rows_atomic validates every row before any write.
        let mut row = SurfaceCarrierGpu::from_record(&inferred, true).unwrap();
        row.support[2] = 3;
        assert!(row.validate().is_err(), "inferred row cannot carry an observed tile");
        row.support[2] = SURFACE_ATLAS_NONE;
        row.identity[2] = 1;
        let mut bad_row = row;
        bad_row.digest_lo[0] ^= 0xDEAD_BEEF;
        assert!(updated.update_rows_atomic(&[row, bad_row]).is_err());
        assert_eq!(updated, before);
        updated.update_rows_atomic(&[row]).unwrap();
        assert_eq!(updated.row(SurfaceCarrier::HolonFieldDda).parity(), 1);
        assert_eq!(updated.row(SurfaceCarrier::HolonFieldDda).field_tile(), SURFACE_ATLAS_NONE);

        // Dispatch replacement is atomic and projects all kinds to a table.
        let mut dispatch = RoomSurfaceDispatch::new();
        dispatch
            .register(carrier_record(
                SurfaceCarrier::ImplicitShell,
                1,
                1,
                isolated_form(inferred_provenance()),
                inferred_provenance(),
                0.2,
            ))
            .unwrap();
        let before_len = dispatch.entries().len();
        let bad_dispatch = dispatch.replace_atomic(&[observed.clone(), bad.clone()]);
        assert!(bad_dispatch.is_err());
        assert_eq!(dispatch.entries().len(), before_len);
        dispatch.replace_atomic(&[observed.clone(), inferred.clone()]).unwrap();
        assert_eq!(dispatch.entries().len(), 2);
        let projected = dispatch.gpu_table().unwrap();
        assert_eq!(
            projected.row(SurfaceCarrier::ObservedMeshLeaf).field_tile(),
            17
        );
        assert_eq!(
            projected.row(SurfaceCarrier::HolonFieldDda).provenance().unwrap().origin,
            Origin::Inferred
        );
    }

    #[test]
    fn carrier_and_process_tables_upload_byte_exact_to_gpu_buffers() {
        let observed = carrier_record(
            SurfaceCarrier::ObservedMeshLeaf,
            42,
            9,
            observed_form_with_page(),
            observed_provenance(),
            0.8,
        )
        .with_field_tile(17)
        .unwrap();
        let table = SurfaceCarrierGpuTable::from_records(&[observed]).unwrap();
        let inferred = inferred_provenance();
        let process = ProcessPresentationRecord::new(
            5,
            ProcessPrimitiveKind::Capsule,
            2,
            3,
            0.5,
            CompositionRelation::Blend,
            inferred,
            false,
            isolated_form(inferred),
        )
        .unwrap();
        let process_rows = crate::presentation_transport::process_metadata_rows(&[process]).unwrap();

        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: None,
            force_fallback_adapter: false,
            apply_limit_buckets: false,
        }))
        .expect("adapter");
        let limits = adapter.limits();
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("dzog carrier upload test"),
            required_features: wgpu::Features::empty(),
            required_limits: limits,
            experimental_features: wgpu::ExperimentalFeatures::disabled(),
            memory_hints: wgpu::MemoryHints::Performance,
            trace: wgpu::Trace::Off,
        }))
        .expect("device");

        let upload = |bytes: &[u8],
                      write: &dyn Fn(&wgpu::Queue, &wgpu::Buffer) -> Result<(), String>| {
            let size = bytes.len() as u64;
            let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("table upload"),
                size,
                usage: wgpu::BufferUsages::STORAGE
                    | wgpu::BufferUsages::COPY_DST
                    | wgpu::BufferUsages::COPY_SRC,
                mapped_at_creation: false,
            });
            let staging = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("table readback"),
                size,
                usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            write(&queue, &buffer).unwrap();
            let mut encoder = device.create_command_encoder(
                &wgpu::CommandEncoderDescriptor { label: Some("table upload copy") },
            );
            encoder.copy_buffer_to_buffer(&buffer, 0, &staging, 0, size);
            queue.submit(Some(encoder.finish()));
            let slice = staging.slice(..);
            slice.map_async(wgpu::MapMode::Read, |_| {});
            device
                .poll(wgpu::PollType::wait_indefinitely())
                .unwrap();
            {
                let data = slice.get_mapped_range().unwrap();
                assert_eq!(&*data, bytes);
            }
            staging.unmap();
        };
        let carrier_bytes = table.upload_bytes().unwrap();
        assert_eq!(
            carrier_bytes.len(),
            SURFACE_CARRIER_KIND_COUNT * SURFACE_CARRIER_GPU_ROW_BYTES
        );
        upload(&carrier_bytes, &|queue, buffer| {
            upload_surface_carrier_table(queue, buffer, &table)
        });
        let process_bytes = crate::presentation_transport::process_metadata_upload_bytes(&process_rows).unwrap();
        assert_eq!(
            process_bytes.len(),
            PROCESS_METADATA_SLOTS * PROCESS_METADATA_ROW_BYTES
        );
        upload(&process_bytes, &|queue, buffer| {
            upload_process_metadata_table(queue, buffer, &process_rows)
        });
        assert_eq!(std::mem::size_of::<ProcessMetadataGpu>(), PROCESS_METADATA_ROW_BYTES);
        assert_eq!(composition_code(CompositionRelation::Additive), 3);
    }

    #[test]
    fn presentation_shaders_and_process_metadata_layout_parse() {
        let source = room_shader_source();
        let module = naga::front::wgsl::parse_str(&source).expect("room shader parses");
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .expect("room shader validates");
        for token in [
            "@group(0) @binding(67) var<storage, read> process_metadata: array<ProcessMetadata, PROCESS_METADATA_SLOTS>;",
            "struct ProcessMetadata",
            "fn process_metadata_slot(",
            "fn process_metadata_present(",
            "fn process_metadata_observer_attached(",
            "fn process_metadata_writes_world_evidence(",
            "fn process_hit_origin(",
            "hit.process = PROCESS_METADATA_NONE;",
            "candidate.process = process_metadata_slot(PROCESS_PRIMITIVE_CAPSULE, base + i);",
            "hit.process = process_metadata_slot(PROCESS_PRIMITIVE_CAPSULE, base);",
            "hit.process = process_metadata_slot(PROCESS_PRIMITIVE_SPHERE, base + i);",
            "if (process_metadata_observer_attached(process_row)) {",
            "let process_origin = process_hit_origin(hit.process);",
        ] {
            assert!(source.contains(token), "missing process metadata contract: {token}");
        }
        let mut found_process = false;
        for (_, ty) in module.types.iter() {
            let naga::TypeInner::Struct { members, span } = &ty.inner else {
                continue;
            };
            if members.first().and_then(|m| m.name.as_deref()) != Some("identity")
                || members.len() != 3
            {
                continue;
            }
            found_process = true;
            assert_eq!(*span as usize, PROCESS_METADATA_ROW_BYTES);
            for (index, name) in ["identity", "provenance", "surface"].iter().enumerate() {
                let member = members
                    .iter()
                    .find(|member| member.name.as_deref() == Some(*name))
                    .unwrap_or_else(|| panic!("missing ProcessMetadata.{name}"));
                assert_eq!(member.offset as usize, index * 16);
            }
        }
        assert!(found_process, "ProcessMetadata parsed");
        for (name, projected) in [
            ("visibility", visibility_shader_source(&source)),
            ("resolve", resolve_shader_source(&source)),
            ("transport", transport_shader_source(&source)),
            ("diagnostic", diagnostic_shader_source(&source)),
        ] {
            naga::front::wgsl::parse_str(&projected)
                .unwrap_or_else(|error| panic!("{name} projection: {error}"));
        }

        let screen = screen_shader_source();
        naga::front::wgsl::parse_str(&screen).expect("screen shader parses");
        for token in [
            "fn vs_screen",
            "fn fs_screen",
            "COMPOSITION_CUTOUT",
            "COMPOSITION_ADDITIVE",
            "screen_atlas",
        ] {
            assert!(screen.contains(token), "missing screen transport token: {token}");
        }
        for forbidden in [
            "observed_textures",
            "observed_tris",
            "field_atlas_tex",
            "gi_tex",
            "surface_forms",
            "surface_carriers",
        ] {
            assert!(
                !screen.contains(forbidden),
                "screen shader must not bind world radiance/support: {forbidden}"
            );
        }
        let billboard = BILLBOARD_SHADER;
        naga::front::wgsl::parse_str(billboard).expect("billboard shader parses");
        for token in [
            "fs_billboard_cutout",
            "fs_billboard_additive",
            "@location(2) alpha: f32",
        ] {
            assert!(billboard.contains(token), "missing presented billboard token: {token}");
        }
        // Metadata table rows are 48 bytes and slot usage matches the Rust
        // capsulation of capsules, spheres and panels.
        let metadata_rows = crate::presentation_transport::default_process_metadata_rows();
        crate::presentation_transport::validate_process_metadata_rows(&metadata_rows).unwrap();
        assert_eq!(
            metadata_rows.len(),
            MAX_CAPSULES + MAX_SPHERES + MAX_PANELS
        );
    }
