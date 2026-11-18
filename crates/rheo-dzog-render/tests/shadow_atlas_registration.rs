//! Cube-face registration fixture: one known wall, one light, one face. The
//! depth layer is read back and checked against the plane depth at known
//! pixels (center, corner, top marker), then the comparison-sampler path is
//! checked lit/occluded in front of and behind the wall.

use rheo_dzog_render::room::ObservedTriangle;

const ATLAS_WGSL: &str = include_str!("../src/shadow_atlas.wgsl");
const SIZE: u32 = 64;
const FAR: f32 = 64.0;

fn device() -> (wgpu::Device, wgpu::Queue) {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        compatible_surface: None,
        force_fallback_adapter: false,
        apply_limit_buckets: false,
    }))
    .expect("adapter");
    pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("shadow atlas fixture"),
        required_features: wgpu::Features::empty(),
        required_limits: wgpu::Limits::downlevel_defaults(),
        experimental_features: wgpu::ExperimentalFeatures::disabled(),
        memory_hints: wgpu::MemoryHints::Performance,
        trace: wgpu::Trace::Off,
    }))
    .expect("device")
}

fn triangle(points: [[f32; 3]; 3]) -> ObservedTriangle {
    ObservedTriangle {
        p0: [points[0][0], points[0][1], points[0][2], 0.0],
        p1: [points[1][0], points[1][1], points[1][2], 0.0],
        p2: [points[2][0], points[2][1], points[2][2], 0.0],
        normal: [0.0, 0.0, 1.0, 0.0],
        albedo: [0.5; 4],
        uv0: [0.0; 4],
        uv1: [0.0; 4],
        uv2: [0.0; 4],
        corner_normals: [[0.0; 4]; 3],
    }
}

#[test]
fn cube_face_depth_and_orientation_register() {
    let (device, queue) = device();
    // Wall at z=2 spanning +-1; a marker plane at z=1.5 on the top half.
    let wall = [
        triangle([[-1.0, -1.0, 2.0], [1.0, -1.0, 2.0], [1.0, 1.0, 2.0]]),
        triangle([[-1.0, -1.0, 2.0], [1.0, 1.0, 2.0], [-1.0, 1.0, 2.0]]),
    ];
    let marker = [triangle([
        [-0.5, 0.5, 1.5],
        [0.5, 0.5, 1.5],
        [0.0, 1.0, 1.5],
    ])];
    let mut triangles: Vec<ObservedTriangle> = Vec::new();
    triangles.extend_from_slice(&wall);
    triangles.extend_from_slice(&marker);
    let bytes: Vec<u8> = triangles
        .iter()
        .flat_map(|triangle| bytemuck::bytes_of(triangle).to_vec())
        .collect();
    let tri_buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("fixture tris"),
        size: bytes.len() as u64,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    queue.write_buffer(&tri_buffer, 0, &bytes);

    // +Z face: right +X, up -Y, forward +Z (image row 0 is +Y).
    let mut uniform = [0u8; 256];
    let view: [[f32; 4]; 4] = [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];
    for (column, values) in view.iter().enumerate() {
        for (row, value) in values.iter().enumerate() {
            let at = column * 16 + row * 4;
            uniform[at..at + 4].copy_from_slice(&(*value).to_le_bytes());
        }
    }
    for axis in 0..3 {
        uniform[64 + axis * 4..64 + axis * 4 + 4].copy_from_slice(&0.0f32.to_le_bytes());
    }
    uniform[80..84].copy_from_slice(&FAR.to_le_bytes());
    let uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("fixture face"),
        size: 256,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    queue.write_buffer(&uniform_buffer, 0, &uniform);

    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("fixture layout"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: true },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: true,
                    min_binding_size: wgpu::BufferSize::new(96),
                },
                count: None,
            },
        ],
    });
    let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("fixture bind"),
        layout: &layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: tri_buffer.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &uniform_buffer,
                    offset: 0,
                    size: wgpu::BufferSize::new(96),
                }),
            },
        ],
    });
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("fixture atlas"),
        source: wgpu::ShaderSource::Wgsl(ATLAS_WGSL.into()),
    });
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("fixture pipeline layout"),
        bind_group_layouts: &[Some(&layout)],
        immediate_size: 0,
    });
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("fixture atlas pipeline"),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some("vs_main"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            cull_mode: None,
            ..wgpu::PrimitiveState::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth32Float,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::Less),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        fragment: None,
        multiview_mask: None,
        cache: None,
    });

    let depth = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("fixture depth"),
        size: wgpu::Extent3d {
            width: SIZE,
            height: SIZE,
            depth_or_array_layers: 6,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Depth32Float,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_SRC
            | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let face_view = depth.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2),
        base_array_layer: 4,
        array_layer_count: Some(1),
        ..wgpu::TextureViewDescriptor::default()
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("fixture encode"),
    });
    {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("fixture face"),
            multiview_mask: None,
            color_attachments: &[],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &face_view,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.0),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(0, &bind, &[0]);
        pass.draw(0..9, 0..1);
    }
    // Read the +Z layer back.
    let row = SIZE * 4;
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("fixture readback"),
        size: u64::from(row * SIZE),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: &depth,
            mip_level: 0,
            origin: wgpu::Origin3d {
                x: 0,
                y: 0,
                z: 4,
            },
            aspect: wgpu::TextureAspect::DepthOnly,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &readback,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: Some(SIZE),
            },
        },
        wgpu::Extent3d {
            width: SIZE,
            height: SIZE,
            depth_or_array_layers: 1,
        },
    );
    queue.submit(Some(encoder.finish()));
    let slice = readback.slice(..);
    slice.map_async(wgpu::MapMode::Read, |_| {});
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("poll");
    let mapped = slice.get_mapped_range().expect("map");
    let depth_at = |x: u32, y: u32| -> f32 {
        let at = (y * SIZE + x) as usize * 4;
        f32::from_le_bytes([mapped[at], mapped[at + 1], mapped[at + 2], mapped[at + 3]])
    };
    let center = depth_at(32, 32);
    let top = depth_at(32, 20);
    let bottom = depth_at(32, 44);
    let right = depth_at(44, 32);
    drop(mapped);
    readback.unmap();
    assert!(
        (center - 2.0 / FAR).abs() < 1.0e-4,
        "center depth {center} != {}",
        2.0 / FAR
    );
    assert!(
        (center - 2.0 / FAR).abs() < 1.0e-4,
        "center depth {center} != {}",
        2.0 / FAR
    );
    assert!(
        (top - 1.5 / FAR).abs() < 1.0e-4,
        "top marker depth {top} != {} (vertical orientation)",
        1.5 / FAR
    );
    assert!(
        (bottom - 2.0 / FAR).abs() < 1.0e-4,
        "bottom depth {bottom} != {}",
        2.0 / FAR
    );
    assert!(
        (right - 2.0 / FAR).abs() < 1.0e-4,
        "right depth {right} != {} (horizontal orientation)",
        2.0 / FAR
    );



    // Comparison path: sample the +Z cube with refs in front of and behind
    // the wall.
    let cube = depth.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::CubeArray),
        base_array_layer: 0,
        array_layer_count: Some(6),
        ..wgpu::TextureViewDescriptor::default()
    });
    let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("fixture compare"),
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::MipmapFilterMode::Nearest,
        compare: Some(wgpu::CompareFunction::LessEqual),
        ..wgpu::SamplerDescriptor::default()
    });
    let plain_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("fixture plain"),
        mag_filter: wgpu::FilterMode::Nearest,
        min_filter: wgpu::FilterMode::Nearest,
        mipmap_filter: wgpu::MipmapFilterMode::Nearest,
        ..wgpu::SamplerDescriptor::default()
    });
    let out = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("fixture compare out"),
        size: 16,
        usage: wgpu::BufferUsages::STORAGE
            | wgpu::BufferUsages::COPY_SRC
            | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let compare_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("fixture compare shader"),
        source: wgpu::ShaderSource::Wgsl(
            r#"
            @group(0) @binding(0) var tex: texture_depth_cube_array;
            @group(0) @binding(1) var samp: sampler_comparison;
            @group(0) @binding(2) var<storage, read_write> out: array<f32>;
            @compute @workgroup_size(3)
            fn main(@builtin(global_invocation_id) id: vec3<u32>) {
                var dir = vec3<f32>(0.0, 0.0, 1.0);
                var reference = 0.01;
                if (id.x == 1u) { reference = 0.05; }
                if (id.x == 2u) {
                    // Upper direction: marker (0.0234) vs wall (0.0313).
                    dir = vec3<f32>(0.0, 0.5, 1.0);
                    reference = 0.027;
                }
                out[id.x] = textureSampleCompareLevel(tex, samp, dir, 0, reference);
            }
            "#
            .into(),
        ),
    });
    let compare_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("fixture compare layout"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Depth,
                    view_dimension: wgpu::TextureViewDimension::CubeArray,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 2,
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
    let compare_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("fixture compare bind"),
        layout: &compare_layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&cube),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(&sampler),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: out.as_entire_binding(),
            },
        ],
    });
    let compare_pipeline_layout =
        device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("fixture compare pipeline layout"),
            bind_group_layouts: &[Some(&compare_layout)],
            immediate_size: 0,
        });
    let compare_pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some("fixture compare pipeline"),
        layout: Some(&compare_pipeline_layout),
        module: &compare_shader,
        entry_point: Some("main"),
        compilation_options: Default::default(),
        cache: None,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("fixture compare encode"),
    });
    {
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("fixture compare"),
            timestamp_writes: None,
        });
        pass.set_pipeline(&compare_pipeline);
        pass.set_bind_group(0, &compare_bind, &[]);
        pass.dispatch_workgroups(1, 1, 1);
    }
    let out_read = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("fixture compare read"),
        size: 16,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    encoder.copy_buffer_to_buffer(&out, 0, &out_read, 0, 12);
    queue.submit(Some(encoder.finish()));
    let slice = out_read.slice(..);
    slice.map_async(wgpu::MapMode::Read, |_| {});
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("poll");
    let mapped = slice.get_mapped_range().expect("map");
    let lit = f32::from_le_bytes([mapped[0], mapped[1], mapped[2], mapped[3]]);
    let occluded = f32::from_le_bytes([mapped[4], mapped[5], mapped[6], mapped[7]]);
    let upper = f32::from_le_bytes([mapped[8], mapped[9], mapped[10], mapped[11]]);
    drop(mapped);
    out_read.unmap();
    println!("compare lit {lit} occluded {occluded} upper {upper}");
    assert_eq!(lit, 1.0, "a point in front of the wall must be lit");
    assert_eq!(occluded, 0.0, "a point behind the wall must be occluded");
    assert_eq!(
        upper, 0.0,
        "the upper direction must sample the marker (face orientation)"
    );
}
