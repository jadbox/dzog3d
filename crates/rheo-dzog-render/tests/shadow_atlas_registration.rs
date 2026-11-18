//! Cube-face registration fixture: for every face, a known wall at distance 2
//! with an "up" marker and a "right" marker at 1.5. The depth layer is read
//! back and the marker pixels must land top/right at 1.5/far, the wall at
//! 2/far; the comparison sampler must find the up marker from its direction.
//! The bases in `FACES` are the production table under test.

use rheo_dzog_render::room::ObservedTriangle;

const ATLAS_WGSL: &str = include_str!("../src/shadow_atlas.wgsl");
const SIZE: u32 = 64;
const FAR: f32 = 64.0;
type V3 = [f32; 3];

// (right, up, forward) per cube face, in cube-array order +X,-X,+Y,-Y,+Z,-Z.
const FACES: [(V3, V3, V3); 6] = [
    ([0.0, 0.0, -1.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0]),
    ([0.0, 0.0, 1.0], [0.0, 1.0, 0.0], [-1.0, 0.0, 0.0]),
    ([1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]),
    ([1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, -1.0, 0.0]),
    ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]),
    ([-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, -1.0]),
];

fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn scale(a: V3, s: f32) -> V3 {
    [a[0] * s, a[1] * s, a[2] * s]
}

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

fn triangle(points: [V3; 3]) -> ObservedTriangle {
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

/// A quad in the plane at `distance * forward`, spanning `half` along right/up,
/// offset by `center`.
fn quad(right: V3, up: V3, forward: V3, distance: f32, center: V3, half: f32) -> [ObservedTriangle; 2] {
    let base = add(scale(forward, distance), center);
    let r = scale(right, half);
    let u = scale(up, half);
    let p = [
        add(add(base, scale(r, -1.0)), scale(u, -1.0)),
        add(add(base, r), scale(u, -1.0)),
        add(add(base, r), u),
        add(add(base, scale(r, -1.0)), u),
    ];
    [triangle([p[0], p[1], p[2]]), triangle([p[0], p[2], p[3]])]
}

#[test]
fn every_cube_face_registers() {
    let (device, queue) = device();
    let mut triangles: Vec<ObservedTriangle> = Vec::new();
    for (right, up, forward) in FACES {
        triangles.extend(quad(right, up, forward, 2.0, [0.0; 3], 1.0));
        // Up marker at +0.5 up, right marker at +0.5 right.
        triangles.extend(quad(
            right,
            up,
            forward,
            1.5,
            scale(up, 0.5),
            0.3,
        ));
        triangles.extend(quad(
            right,
            up,
            forward,
            1.5,
            scale(right, 0.5),
            0.3,
        ));
    }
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

    let mut uniforms = [0u8; 256 * 6];
    for (face, (right, up, forward)) in FACES.iter().enumerate() {
        let view: [[f32; 4]; 4] = [
            [right[0], up[0], forward[0], 0.0],
            [right[1], up[1], forward[1], 0.0],
            [right[2], up[2], forward[2], 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ];
        let offset = face * 256;
        for (column, values) in view.iter().enumerate() {
            for (row, value) in values.iter().enumerate() {
                let at = offset + column * 16 + row * 4;
                uniforms[at..at + 4].copy_from_slice(&value.to_le_bytes());
            }
        }
        uniforms[offset + 80..offset + 84].copy_from_slice(&FAR.to_le_bytes());
    }
    let uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("fixture faces"),
        size: uniforms.len() as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    queue.write_buffer(&uniform_buffer, 0, &uniforms);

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
            | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let face_views: Vec<wgpu::TextureView> = (0..6)
        .map(|layer| {
            depth.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::D2),
                base_array_layer: layer,
                array_layer_count: Some(1),
                ..wgpu::TextureViewDescriptor::default()
            })
        })
        .collect();
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("fixture encode"),
    });
    for (layer, view) in face_views.iter().enumerate() {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("fixture face"),
            multiview_mask: None,
            color_attachments: &[],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view,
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
        pass.set_bind_group(0, &bind, &[(layer as u32) * 256]);
        pass.draw(0..108, 0..1);
    }
    let row = SIZE * 4;
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("fixture readback"),
        size: u64::from(row * SIZE * 6),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: &depth,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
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
            depth_or_array_layers: 6,
        },
    );
    queue.submit(Some(encoder.finish()));
    let slice = readback.slice(..);
    slice.map_async(wgpu::MapMode::Read, |_| {});
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("poll");
    let mapped = slice.get_mapped_range().expect("map");
    let depth_at = |layer: usize, x: u32, y: u32| -> f32 {
        let at = layer * (SIZE * SIZE * 4) as usize + (y * SIZE + x) as usize * 4;
        f32::from_le_bytes([mapped[at], mapped[at + 1], mapped[at + 2], mapped[at + 3]])
    };
    let mut failures = Vec::new();
    for (layer, name) in ["+X", "-X", "+Y", "-Y", "+Z", "-Z"].iter().enumerate() {
        let center = depth_at(layer, 32, 32);
        let up = depth_at(layer, 32, 20);
        let right = depth_at(layer, 44, 32);
        if (center - 2.0 / FAR).abs() > 1.0e-4 {
            failures.push(format!("{name} center {center}"));
        }
        if (up - 1.5 / FAR).abs() > 1.0e-4 {
            failures.push(format!("{name} up marker {up}"));
        }
        if (right - 1.5 / FAR).abs() > 1.0e-4 {
            failures.push(format!("{name} right marker {right}"));
        }
    }
    drop(mapped);
    readback.unmap();
    assert!(failures.is_empty(), "face registration: {failures:?}");

    // Comparison path per face: the direction toward the up marker must be
    // occluded by it (marker at 1.5, wall at 2).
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
    let mut dirs = [0u8; 12 * 16];
    for (face, (right, up, forward)) in FACES.iter().enumerate() {
        let d = add(scale(*forward, 1.5), scale(*up, 0.5));
        let length = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        let at = face * 16;
        for axis in 0..3 {
            dirs[at + axis * 4..at + axis * 4 + 4]
                .copy_from_slice(&(d[axis] / length).to_le_bytes());
        }
        dirs[at + 12..at + 16].copy_from_slice(&0.026f32.to_le_bytes());
        // Right marker direction.
        let r = add(scale(*forward, 1.5), scale(*right, 0.5));
        let length = (r[0] * r[0] + r[1] * r[1] + r[2] * r[2]).sqrt();
        let at = (face + 6) * 16;
        for axis in 0..3 {
            dirs[at + axis * 4..at + axis * 4 + 4]
                .copy_from_slice(&(r[axis] / length).to_le_bytes());
        }
        dirs[at + 12..at + 16].copy_from_slice(&0.026f32.to_le_bytes());
    }
    let dir_buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("fixture dirs"),
        size: dirs.len() as u64,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    queue.write_buffer(&dir_buffer, 0, &dirs);
    let out = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("fixture compare out"),
        size: 48,
        usage: wgpu::BufferUsages::STORAGE
            | wgpu::BufferUsages::COPY_SRC
            | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("fixture compare"),
        source: wgpu::ShaderSource::Wgsl(
            r#"
            @group(0) @binding(0) var tex: texture_depth_cube_array;
            @group(0) @binding(1) var samp: sampler_comparison;
            @group(0) @binding(2) var<storage, read> dirs: array<vec4<f32>>;
            @group(0) @binding(3) var<storage, read_write> out: array<f32>;
            @compute @workgroup_size(12)
            fn main(@builtin(global_invocation_id) id: vec3<u32>) {
                let dir = dirs[id.x];
                out[id.x] = textureSampleCompareLevel(tex, samp, dir.xyz, 0, dir.w);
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
                resource: dir_buffer.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: out.as_entire_binding(),
            },
        ],
    });
    let compare_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("fixture compare layout"),
        bind_group_layouts: &[Some(&compare_layout)],
        immediate_size: 0,
    });
    let compare_pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some("fixture compare"),
        layout: Some(&compare_pipeline_layout),
        module: &shader,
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
        size: 48,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    encoder.copy_buffer_to_buffer(&out, 0, &out_read, 0, 48);
    queue.submit(Some(encoder.finish()));
    let slice = out_read.slice(..);
    slice.map_async(wgpu::MapMode::Read, |_| {});
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("poll");
    let mapped = slice.get_mapped_range().expect("map");
    let mut compare_failures = Vec::new();
    for marker in 0..2 {
        for (layer, name) in ["+X", "-X", "+Y", "-Y", "+Z", "-Z"].iter().enumerate() {
            let at = (marker * 6 + layer) * 4;
            let value =
                f32::from_le_bytes([mapped[at], mapped[at + 1], mapped[at + 2], mapped[at + 3]]);
            if value != 0.0 {
                compare_failures.push(format!("{name} marker {marker} sample {value}"));
            }
        }
    }
    drop(mapped);
    out_read.unmap();
    assert!(
        compare_failures.is_empty(),
        "face comparison: {compare_failures:?}"
    );
}
