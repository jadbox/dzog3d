    use super::*;

    #[test]
    fn two_shadow_lights_write_distinct_visibility_slots() {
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
            label: Some("dzog shadow slot test"),
            required_features: wgpu::Features::empty(),
            required_limits: limits,
            experimental_features: wgpu::ExperimentalFeatures::disabled(),
            memory_hints: wgpu::MemoryHints::Performance,
            trace: wgpu::Trace::Off,
        }))
        .expect("device");
        let mut scene = RoomScene {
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
        };
        let light = |x: f32, y: f32, intensity: f32| RoomLight {
            position: [x, y, 12.0],
            color: [1.0; 3],
            intensity,
            radius: 0.2,
            direction: [0.0; 3],
            outer_cos: -1.0,
            inner_cos: -1.0,
            shadows: true,
            caustics: false,
            room: 0,
        };
        scene.lights.push(light(2.0, 6.0, 6.0));
        scene.lights.push(light(14.0, 6.0, 5.0));
        scene.lights.push(light(8.0, 10.0, 4.0));
        scene.capsules.push(Capsule::new(
            [8.0, 6.0, 12.0],
            [8.0, 6.0, 12.0],
            1.5,
            [0.5; 3],
            0.0,
        ));
        // T1: a shadow-only harness. It compiles `shadow_field.wgsl` and
        // creates only the four shadow bindings, not the full room pipeline
        // set. The visibility relation is the same shader the product uses.
        struct ShadowProbe {
            params: wgpu::Buffer,
            capsules: wgpu::Buffer,
            sections: wgpu::Buffer,
            visibility: wgpu::Buffer,
            pipeline: wgpu::ComputePipeline,
            bind: wgpu::BindGroup,
        }
        impl ShadowProbe {
            fn new(device: &wgpu::Device) -> Self {
                let params = device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("shadow probe params"),
                    size: 80,
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                let capsules = device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("shadow probe capsules"),
                    size: (MAX_CAPSULES * 64) as u64,
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                let sections = device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("shadow probe sections"),
                    size: crate::field_scene::SECTION_TABLE_BYTES as u64,
                    usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                let cells = SHADOW_DIMS.iter().product::<u32>() * 4;
                let visibility = device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("shadow probe visibility"),
                    size: (cells * 4) as u64,
                    usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
                    mapped_at_creation: false,
                });
                let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some("shadow probe layout"),
                    entries: &[
                        wgpu::BindGroupLayoutEntry {
                            binding: 0,
                            visibility: wgpu::ShaderStages::COMPUTE,
                            ty: wgpu::BindingType::Buffer {
                                ty: wgpu::BufferBindingType::Uniform,
                                has_dynamic_offset: false,
                                min_binding_size: None,
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 1,
                            visibility: wgpu::ShaderStages::COMPUTE,
                            ty: wgpu::BindingType::Buffer {
                                ty: wgpu::BufferBindingType::Uniform,
                                has_dynamic_offset: false,
                                min_binding_size: None,
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 2,
                            visibility: wgpu::ShaderStages::COMPUTE,
                            ty: wgpu::BindingType::Buffer {
                                ty: wgpu::BufferBindingType::Storage { read_only: true },
                                has_dynamic_offset: false,
                                min_binding_size: None,
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 3,
                            visibility: wgpu::ShaderStages::COMPUTE,
                            ty: wgpu::BindingType::Buffer {
                                ty: wgpu::BufferBindingType::Storage { read_only: false },
                                has_dynamic_offset: false,
                                min_binding_size: None,
                            },
                            count: None,
                        },
                    ],
                });
                let pipeline_layout =
                    device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                        label: Some("shadow probe pipeline layout"),
                        bind_group_layouts: &[Some(&layout)],
                        immediate_size: 0,
                    });
                let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                    label: Some("shadow probe module"),
                    source: wgpu::ShaderSource::Wgsl(SHADOW_WGSL.into()),
                });
                let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                    label: Some("shadow probe pipeline"),
                    layout: Some(&pipeline_layout),
                    module: &module,
                    entry_point: Some("shadow_field"),
                    compilation_options: Default::default(),
                    cache: None,
                });
                let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("shadow probe bind"),
                    layout: &layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: params.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: capsules.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: sections.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 3,
                            resource: visibility.as_entire_binding(),
                        },
                    ],
                });
                Self {
                    params,
                    capsules,
                    sections,
                    visibility,
                    pipeline,
                    bind,
                }
            }

            fn dispatch(
                &self,
                device: &wgpu::Device,
                queue: &wgpu::Queue,
                light: [f32; 3],
                slot: u32,
                capsule: &Capsule,
            ) {
                let mut params = [0u8; 80];
                write_vec4(&mut params[0..16], [0.0, 0.0, 0.0, 0.0]);
                write_vec4(&mut params[16..32], [16.0, 12.0, 24.0, 0.0]);
                write_vec4(&mut params[32..48], [light[0], light[1], light[2], 1.0]);
                write_vec4(&mut params[48..64], [0.0, 0.0, 0.0, 0.0]);
                write_vec4(
                    &mut params[64..80],
                    [
                        SHADOW_DIMS[0] as f32,
                        SHADOW_DIMS[1] as f32,
                        SHADOW_DIMS[2] as f32,
                        slot as f32,
                    ],
                );
                queue.write_buffer(&self.params, 0, &params);
                let mut capsule_bytes = vec![0u8; MAX_CAPSULES * 64];
                let r_b = if capsule.radius_b > 0.0 {
                    capsule.radius_b
                } else {
                    capsule.radius
                };
                write_vec4(
                    &mut capsule_bytes[0..16],
                    [capsule.a[0], capsule.a[1], capsule.a[2], capsule.radius],
                );
                write_vec4(
                    &mut capsule_bytes[16..32],
                    [capsule.b[0], capsule.b[1], capsule.b[2], r_b],
                );
                write_vec4(
                    &mut capsule_bytes[32..48],
                    [
                        capsule.material.albedo[0],
                        capsule.material.albedo[1],
                        capsule.material.albedo[2],
                        capsule.material.emission,
                    ],
                );
                write_vec4(
                    &mut capsule_bytes[48..64],
                    [
                        capsule.blend,
                        capsule.relief,
                        capsule.material.metallic,
                        capsule.material.roughness,
                    ],
                );
                queue.write_buffer(&self.capsules, 0, &capsule_bytes);
                let mut table = SectionTable::default();
                table.push(
                    SectionTemplate {
                        kind: SectionKind::Implicit,
                        flags: 0,
                        material: u32::MAX,
                        provenance: SectionProvenance::Observed,
                        min: [6.0, 4.0, 10.0],
                        max: [10.0, 8.0, 14.0],
                        motion: [0.0; 4],
                    },
                    0,
                    1,
                    0,
                    SectionActivity::default(),
                );
                let sections = table.encode(&[slot, u32::MAX, u32::MAX, u32::MAX], SHADOW_DIMS);
                queue.write_buffer(&self.sections, 0, &sections);
                let mut encoder =
                    device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
                {
                    let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                        label: Some("shadow probe dispatch"),
                        timestamp_writes: None,
                    });
                    pass.set_pipeline(&self.pipeline);
                    pass.set_bind_group(0, &self.bind, &[]);
                    pass.dispatch_workgroups(
                        SHADOW_DIMS[0].div_ceil(4),
                        SHADOW_DIMS[1].div_ceil(4),
                        SHADOW_DIMS[2].div_ceil(4),
                    );
                }
                queue.submit(Some(encoder.finish()));
            }

            fn read(&self, device: &wgpu::Device, queue: &wgpu::Queue) -> Vec<u32> {
                let cells = (SHADOW_DIMS[0] * SHADOW_DIMS[1] * SHADOW_DIMS[2] * 4) as u64;
                let staging = device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("shadow probe readback"),
                    size: cells * 4,
                    usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                let mut encoder =
                    device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
                encoder.copy_buffer_to_buffer(&self.visibility, 0, &staging, 0, cells * 4);
                queue.submit(Some(encoder.finish()));
                let slice = staging.slice(..);
                slice.map_async(wgpu::MapMode::Read, |_| {});
                device
                    .poll(wgpu::PollType::wait_indefinitely())
                    .expect("poll");
                let data = slice.get_mapped_range().expect("mapped");
                let words = data
                    .chunks_exact(4)
                    .map(|word| u32::from_le_bytes([word[0], word[1], word[2], word[3]]))
                    .collect();
                drop(data);
                staging.unmap();
                words
            }
        }

        let capsule = scene.capsules[0];
        let probe = ShadowProbe::new(&device);
        for index in 0..3 {
            probe.dispatch(
                &device,
                &queue,
                scene.lights[index].position,
                index as u32,
                &capsule,
            );
        }
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("poll");
        let words = probe.read(&device, &queue);
        // Three lights, three shadow slots. The CPU selection already put the
        // three shadow casters in slot order 0,1,2.
        let mut selected: Vec<u32> = select_shadow_lights(&scene.lights, true)
            .into_iter()
            .flatten()
            .collect();
        selected.sort_unstable();
        assert_eq!(
            selected,
            vec![0, 1, 2],
            "the three shadow lights were not selected"
        );
        let cells = SHADOW_DIMS[0] as usize * SHADOW_DIMS[1] as usize * SHADOW_DIMS[2] as usize;
        let cell = |p: [f32; 3]| {
            let uv = [p[0] / 16.0, p[1] / 12.0, p[2] / 24.0];
            let mut c = [0usize; 3];
            for axis in 0..3 {
                c[axis] = ((uv[axis] * SHADOW_DIMS[axis] as f32) as usize)
                    .min(SHADOW_DIMS[axis] as usize - 1);
            }
            c[0] + SHADOW_DIMS[0] as usize * (c[1] + SHADOW_DIMS[1] as usize * c[2])
        };
        let hidden_from_a = cell([10.0, 6.0, 12.0]);
        let hidden_from_b = cell([6.0, 6.0, 12.0]);
        let hidden_from_c = cell([8.0, 4.0, 12.0]);
        assert_eq!(words[hidden_from_a], 0, "light A misses the shadow");
        assert_eq!(words[cells + hidden_from_b], 0, "light B misses the shadow");
        assert_eq!(
            words[2 * cells + hidden_from_c],
            0,
            "light C misses the shadow"
        );
        assert_ne!(
            &words[..cells],
            &words[cells..2 * cells],
            "the two shadows must be distinct"
        );
    }
