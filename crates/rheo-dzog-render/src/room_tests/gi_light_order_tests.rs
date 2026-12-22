    use super::*;

    fn headless_device() -> (wgpu::Device, wgpu::Queue) {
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
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("dzog gi light order test"),
            required_features: features,
            required_limits: limits,
            experimental_features: wgpu::ExperimentalFeatures::disabled(),
            memory_hints: wgpu::MemoryHints::Performance,
            trace: wgpu::Trace::Off,
        }))
        .expect("device")
    }

    fn read_target(device: &wgpu::Device, queue: &wgpu::Queue, target: &wgpu::Texture) -> Vec<u8> {
        let bytes_per_row = 64 * 4;
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog gi light order readback"),
            size: (bytes_per_row * 64) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("dzog gi light order copy"),
        });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: target,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(bytes_per_row),
                    rows_per_image: Some(64),
                },
            },
            wgpu::Extent3d {
                width: 64,
                height: 64,
                depth_or_array_layers: 1,
            },
        );
        queue.submit(Some(encoder.finish()));
        let slice = buffer.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        device.poll(wgpu::PollType::wait_indefinitely()).expect("poll");
        let data = slice.get_mapped_range().expect("mapped").to_vec();
        data
    }

    #[test]
    fn changed_light_history_repeats_bit_exact() {
        let (device, queue) = headless_device();
        let mut renderer = RoomRenderer::new_sparse(
            &device,
            &queue,
            wgpu::TextureFormat::Rgba8UnormSrgb,
            [8, 8, 8],
            [4, 4, 4],
            [4, 4, 4],
            [4, 4, 4],
        )
        .expect("renderer");
        let mut scene = RoomScene {
            residual: None,
            observed: None,
            camera: RoomCamera {
                position: [8.0, 6.0, 12.0],
                yaw: 0.0,
                pitch: 0.0,
                fov_deg: 50.0,
            },
            room_min: [0.0, 0.0, 0.0],
            room_max: [16.0, 12.0, 24.0],
            lights: vec![
                RoomLight {
                    position: [8.0, 6.0, 12.0],
                    color: [1.0; 3],
                    intensity: 20.0,
                    radius: 0.2,
                    direction: [0.0; 3],
                    outer_cos: -1.0,
                    inner_cos: -1.0,
                    shadows: true,
                    caustics: false,
                    room: 0,
                },
                RoomLight {
                    position: [8.0, 6.0, 13.0],
                    color: [1.0; 3],
                    intensity: 18.0,
                    radius: 0.2,
                    direction: [0.0; 3],
                    outer_cos: -1.0,
                    inner_cos: -1.0,
                    shadows: true,
                    caustics: false,
                    room: 0,
                },
            ],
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
        let target = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("dzog gi light history target"),
            size: wgpu::Extent3d {
                width: 64,
                height: 64,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = target.create_view(&wgpu::TextureViewDescriptor::default());
        let render = |renderer: &mut RoomRenderer, scene: &RoomScene| {
            renderer.update(&queue, scene).expect("update");
            renderer.render(&device, &queue, &view, 64, 64, scene).expect("render");
        };
        render(&mut renderer, &scene);
        let first = read_target(&device, &queue, &target);
        scene.lights[0].intensity = 35.0;
        render(&mut renderer, &scene);
        scene.lights[0].intensity = 20.0;
        render(&mut renderer, &scene);
        let repeat = read_target(&device, &queue, &target);
        assert_eq!(first, repeat, "restored light history must repeat bit-exact");
    }

    #[test]
    fn reordered_static_lights_do_not_dirty_gi() {
        let (device, queue) = headless_device();
        let mut renderer = RoomRenderer::new_sparse(
            &device,
            &queue,
            wgpu::TextureFormat::Rgba8UnormSrgb,
            [8, 8, 8],
            [4, 4, 4],
            [4, 4, 4],
            [4, 4, 4],
        )
        .expect("renderer");
        let light = |x: f32, z: f32, intensity: f32| RoomLight {
            position: [x, 6.0, z],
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
        let mut scene = RoomScene {
            residual: None,
            observed: None,
            camera: RoomCamera {
                position: [8.0, 6.0, 12.0],
                yaw: 0.0,
                pitch: 0.0,
                fov_deg: 50.0,
            },
            room_min: [0.0, 0.0, 0.0],
            room_max: [16.0, 12.0, 24.0],
            lights: vec![light(8.0, 12.0, 20.0), light(8.0, 13.0, 18.0)],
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
        let target = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("dzog gi light order target"),
            size: wgpu::Extent3d {
                width: 64,
                height: 64,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let view = target.create_view(&wgpu::TextureViewDescriptor::default());
        renderer.update(&queue, &scene).expect("first update");
        renderer.render(&device, &queue, &view, 64, 64, &scene).expect("first render");
        assert!(!renderer.gi_brick_table.is_empty(), "sparse GI bricks exist");
        scene.lights.reverse();
        renderer.update(&queue, &scene).expect("second update");
        renderer.render(&device, &queue, &view, 64, 64, &scene).expect("second render");
        assert!(
            !renderer.field_any_dirty,
            "reordered static lights must not dirty the GI field"
        );
    }
