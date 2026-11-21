//! Sparse active GI brick atlas benchmark.
//!
//! `cargo run -p rheo-dzog-render --profile fast --example gi_sparse`
//!
//! Dense vs sparse 4-room and level-scale GI cascades. The sparse path uses a
//! 4³ brick index, a compacted active-brick list, and a 32×32×16 atlas. This is
//! the cascade/allocation gate; the room-renderer fragment path follows.

use std::time::Instant;

use rheo_dzog_render::room::{
    GI_BRICK_DIMS, GiBrickStats, Portal, SupportSpec, build_gi_brick_index, build_gi_brick_table,
    build_gi_support,
};

const ATLAS_SLOTS: [usize; 3] = [8, 8, 4];
const ATLAS_DIMS: [usize; 3] = [
    ATLAS_SLOTS[0] * GI_BRICK_DIMS[0],
    ATLAS_SLOTS[1] * GI_BRICK_DIMS[1],
    ATLAS_SLOTS[2] * GI_BRICK_DIMS[2],
];
const PASSES: u32 = 13;

const DENSE_SHADER: &str = r#"
struct Params { dims: vec4<f32> };
@group(0) @binding(0) var direct: texture_3d<f32>;
@group(0) @binding(1) var previous: texture_3d<f32>;
@group(0) @binding(2) var output: texture_storage_3d<rgba8unorm, write>;
@group(0) @binding(3) var support: texture_3d<u32>;
@group(0) @binding(4) var<uniform> params: Params;

@compute @workgroup_size(4, 4, 4)
fn cascade(@builtin(global_invocation_id) id: vec3<u32>) {
    let dims = vec3<u32>(params.dims.xyz);
    if (any(id >= dims)) { return; }
    if (textureLoad(support, id, 0).r == 0u) {
        textureStore(output, id, vec4<f32>(0.0));
        return;
    }
    let center = textureLoad(previous, id, 0).rgb;
    let direct_rgb = textureLoad(direct, id, 0).rgb;
    var sum = vec3<f32>(0.0);
    var weight = 0.0;
    for (var dz = -1; dz <= 1; dz = dz + 1) {
        for (var dy = -1; dy <= 1; dy = dy + 1) {
            for (var dx = -1; dx <= 1; dx = dx + 1) {
                let n = vec3<i32>(id) + vec3<i32>(dx, dy, dz);
                if (any(n < vec3<i32>(0)) || any(n >= vec3<i32>(dims))) { continue; }
                let nc = vec3<u32>(n);
                if (textureLoad(support, nc, 0).r == 0u) { continue; }
                sum += textureLoad(previous, nc, 0).rgb;
                weight += 1.0;
            }
        }
    }
    let gather = center * 0.55 + (sum / max(weight, 1.0)) * 0.45;
    textureStore(output, id, vec4<f32>(clamp(direct_rgb + 0.6 * gather, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0));
}
"#;

const SPARSE_SHADER: &str = r#"
struct Params { dims: vec4<f32> };
@group(0) @binding(0) var direct: texture_3d<f32>;
@group(0) @binding(1) var previous: texture_3d<f32>;
@group(0) @binding(2) var output: texture_storage_3d<rgba8unorm, write>;
@group(0) @binding(3) var support: texture_3d<u32>;
@group(0) @binding(4) var brick_index: texture_3d<u32>;
@group(0) @binding(5) var<storage, read> active_bricks: array<vec4<u32>>;
@group(0) @binding(6) var<uniform> params: Params;

fn atlas_coord(slot: u32, local: vec3<u32>) -> vec3<u32> {
    let s = slot - 1u;
    let sx = s % 8u;
    let sy = (s / 8u) % 8u;
    let sz = s / 64u;
    return vec3<u32>(sx, sy, sz) * vec3<u32>(4u) + local;
}

@compute @workgroup_size(4, 4, 4)
fn cascade(
    @builtin(workgroup_id) wg: vec3<u32>,
    @builtin(local_invocation_id) local: vec3<u32>,
) {
    let count = u32(params.dims.w);
    if (wg.x >= count) { return; }
    let brick = active_bricks[wg.x].xyz;
    let cell = brick * vec3<u32>(4u) + local;
    let dims = vec3<u32>(params.dims.xyz);
    if (any(cell >= dims)) { return; }
    if (textureLoad(support, cell, 0).r == 0u) {
        textureStore(output, atlas_coord(wg.x + 1u, local), vec4<f32>(0.0));
        return;
    }
    let slot = wg.x + 1u;
    let center = textureLoad(previous, atlas_coord(slot, local), 0).rgb;
    let direct_rgb = textureLoad(direct, atlas_coord(slot, local), 0).rgb;
    var sum = vec3<f32>(0.0);
    var weight = 0.0;
    for (var dz = -1; dz <= 1; dz = dz + 1) {
        for (var dy = -1; dy <= 1; dy = dy + 1) {
            for (var dx = -1; dx <= 1; dx = dx + 1) {
                let n = vec3<i32>(cell) + vec3<i32>(dx, dy, dz);
                if (any(n < vec3<i32>(0)) || any(n >= vec3<i32>(dims))) { continue; }
                let nc = vec3<u32>(n);
                if (textureLoad(support, nc, 0).r == 0u) { continue; }
                let nb = nc / vec3<u32>(4u);
                let nslot = textureLoad(brick_index, nb, 0).r;
                if (nslot == 0u) { continue; }
                let nlocal = nc % vec3<u32>(4u);
                sum += textureLoad(previous, atlas_coord(nslot, nlocal), 0).rgb;
                weight += 1.0;
            }
        }
    }
    let gather = center * 0.55 + (sum / max(weight, 1.0)) * 0.45;
    textureStore(output, atlas_coord(slot, local), vec4<f32>(clamp(direct_rgb + 0.6 * gather, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0));
}
"#;

fn headless_device() -> Result<(wgpu::Device, wgpu::Queue), String> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        compatible_surface: None,
        force_fallback_adapter: false,
        apply_limit_buckets: false,
    }))
    .map_err(|error| format!("no GPU adapter: {error}"))?;
    pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("gi_sparse"),
        required_features: wgpu::Features::empty(),
        required_limits: wgpu::Limits::default(),
        experimental_features: wgpu::ExperimentalFeatures::disabled(),
        memory_hints: wgpu::MemoryHints::Performance,
        trace: wgpu::Trace::Off,
    }))
    .map_err(|error| format!("no GPU device: {error}"))
}

fn texture_3d(
    device: &wgpu::Device,
    label: &str,
    dims: [usize; 3],
    format: wgpu::TextureFormat,
    usage: wgpu::TextureUsages,
) -> (wgpu::Texture, wgpu::TextureView) {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: dims[0] as u32,
            height: dims[1] as u32,
            depth_or_array_layers: dims[2] as u32,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D3,
        format,
        usage,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    (texture, view)
}

fn browser_copy(
    encoder: &mut wgpu::CommandEncoder,
    source: &wgpu::Texture,
    target: &wgpu::Texture,
    dims: [usize; 3],
) {
    encoder.copy_texture_to_texture(
        wgpu::TexelCopyTextureInfo {
            texture: source,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyTextureInfo {
            texture: target,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::Extent3d {
            width: dims[0] as u32,
            height: dims[1] as u32,
            depth_or_array_layers: dims[2] as u32,
        },
    );
}

fn run_dense(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    dims: [usize; 3],
    support: &[u8],
) -> Result<f64, String> {
    let direct = texture_3d(
        device,
        "dense direct",
        dims,
        wgpu::TextureFormat::Rgba8Unorm,
        wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_DST
            | wgpu::TextureUsages::COPY_SRC,
    );
    let previous = texture_3d(
        device,
        "dense previous",
        dims,
        wgpu::TextureFormat::Rgba8Unorm,
        wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
    );
    let output = texture_3d(
        device,
        "dense output",
        dims,
        wgpu::TextureFormat::Rgba8Unorm,
        wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::COPY_SRC,
    );
    let support_tex = texture_3d(
        device,
        "dense support",
        dims,
        wgpu::TextureFormat::R8Uint,
        wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
    );
    let params = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("dense params"),
        size: 16,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut params_bytes = [0u8; 16];
    for (index, value) in [dims[0] as f32, dims[1] as f32, dims[2] as f32, 0.0]
        .into_iter()
        .enumerate()
    {
        params_bytes[index * 4..index * 4 + 4].copy_from_slice(&value.to_le_bytes());
    }
    queue.write_buffer(&params, 0, &params_bytes);
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &support_tex.0,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        support,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(dims[0] as u32),
            rows_per_image: Some(dims[1] as u32),
        },
        wgpu::Extent3d {
            width: dims[0] as u32,
            height: dims[1] as u32,
            depth_or_array_layers: dims[2] as u32,
        },
    );
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("dense gi shader"),
        source: wgpu::ShaderSource::Wgsl(DENSE_SHADER.into()),
    });
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("dense gi layout"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D3,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D3,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::StorageTexture {
                    access: wgpu::StorageTextureAccess::WriteOnly,
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    view_dimension: wgpu::TextureViewDimension::D3,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 3,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Uint,
                    view_dimension: wgpu::TextureViewDimension::D3,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 4,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
        ],
    });
    let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("dense gi bind"),
        layout: &layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&direct.1),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(&previous.1),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::TextureView(&output.1),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: wgpu::BindingResource::TextureView(&support_tex.1),
            },
            wgpu::BindGroupEntry {
                binding: 4,
                resource: params.as_entire_binding(),
            },
        ],
    });
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("dense gi pipeline layout"),
        bind_group_layouts: &[Some(&layout)],
        immediate_size: 0,
    });
    let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some("dense gi pipeline"),
        layout: Some(&pipeline_layout),
        module: &module,
        entry_point: Some("cascade"),
        compilation_options: Default::default(),
        cache: None,
    });
    let groups = [
        (dims[0] as u32).div_ceil(4),
        (dims[1] as u32).div_ceil(4),
        (dims[2] as u32).div_ceil(4),
    ];
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("dense warm"),
    });
    browser_copy(&mut encoder, &direct.0, &previous.0, dims);
    for _ in 0..PASSES {
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("dense pass"),
            timestamp_writes: None,
        });
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(0, &bind, &[]);
        pass.dispatch_workgroups(groups[0], groups[1], groups[2]);
        drop(pass);
        browser_copy(&mut encoder, &output.0, &previous.0, dims);
    }
    queue.submit(Some(encoder.finish()));
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .map_err(|error| format!("poll: {error}"))?;
    let mut samples = Vec::with_capacity(120);
    for _ in 0..120 {
        let start = Instant::now();
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("dense frame"),
        });
        browser_copy(&mut encoder, &direct.0, &previous.0, dims);
        for _ in 0..PASSES {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("dense pass"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&pipeline);
            pass.set_bind_group(0, &bind, &[]);
            pass.dispatch_workgroups(groups[0], groups[1], groups[2]);
            drop(pass);
            browser_copy(&mut encoder, &output.0, &previous.0, dims);
        }
        queue.submit(Some(encoder.finish()));
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|error| format!("poll: {error}"))?;
        samples.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    samples.sort_by(f64::total_cmp);
    Ok(samples[((samples.len() - 1) as f64 * 0.95).round() as usize])
}

fn run_sparse(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    dims: [usize; 3],
    support: &[u8],
    table: &[[u32; 3]],
    index: &[u16],
    bricks: [usize; 3],
) -> Result<f64, String> {
    let direct = texture_3d(
        device,
        "sparse direct",
        ATLAS_DIMS,
        wgpu::TextureFormat::Rgba8Unorm,
        wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_DST
            | wgpu::TextureUsages::COPY_SRC,
    );
    let previous = texture_3d(
        device,
        "sparse previous",
        ATLAS_DIMS,
        wgpu::TextureFormat::Rgba8Unorm,
        wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_DST
            | wgpu::TextureUsages::COPY_SRC,
    );
    let output = texture_3d(
        device,
        "sparse output",
        ATLAS_DIMS,
        wgpu::TextureFormat::Rgba8Unorm,
        wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::COPY_SRC,
    );
    let support_tex = texture_3d(
        device,
        "sparse support",
        dims,
        wgpu::TextureFormat::R8Uint,
        wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
    );
    let index_tex = texture_3d(
        device,
        "sparse index",
        bricks,
        wgpu::TextureFormat::R16Uint,
        wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
    );
    let active: Vec<[u32; 4]> = table
        .iter()
        .map(|brick| [brick[0], brick[1], brick[2], 0])
        .collect();
    let active_bytes: Vec<u8> = active
        .iter()
        .flat_map(|v| v.iter().flat_map(|x| x.to_le_bytes()))
        .collect();
    let active_buf = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("sparse active"),
        size: (active.len() * 16) as u64,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    queue.write_buffer(&active_buf, 0, &active_bytes);
    let params = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("sparse params"),
        size: 16,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut params_bytes = [0u8; 16];
    for (i, value) in [
        dims[0] as f32,
        dims[1] as f32,
        dims[2] as f32,
        table.len() as f32,
    ]
    .into_iter()
    .enumerate()
    {
        params_bytes[i * 4..i * 4 + 4].copy_from_slice(&value.to_le_bytes());
    }
    queue.write_buffer(&params, 0, &params_bytes);
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &support_tex.0,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        support,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(dims[0] as u32),
            rows_per_image: Some(dims[1] as u32),
        },
        wgpu::Extent3d {
            width: dims[0] as u32,
            height: dims[1] as u32,
            depth_or_array_layers: dims[2] as u32,
        },
    );
    let index_bytes: Vec<u8> = index.iter().flat_map(|x| x.to_le_bytes()).collect();
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &index_tex.0,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        &index_bytes,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(bricks[0] as u32 * 2),
            rows_per_image: Some(bricks[1] as u32),
        },
        wgpu::Extent3d {
            width: bricks[0] as u32,
            height: bricks[1] as u32,
            depth_or_array_layers: bricks[2] as u32,
        },
    );
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("sparse gi shader"),
        source: wgpu::ShaderSource::Wgsl(SPARSE_SHADER.into()),
    });
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("sparse gi layout"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D3,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D3,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::StorageTexture {
                    access: wgpu::StorageTextureAccess::WriteOnly,
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    view_dimension: wgpu::TextureViewDimension::D3,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 3,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Uint,
                    view_dimension: wgpu::TextureViewDimension::D3,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 4,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Uint,
                    view_dimension: wgpu::TextureViewDimension::D3,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 5,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: true },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 6,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
        ],
    });
    let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("sparse gi bind"),
        layout: &layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&direct.1),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(&previous.1),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::TextureView(&output.1),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: wgpu::BindingResource::TextureView(&support_tex.1),
            },
            wgpu::BindGroupEntry {
                binding: 4,
                resource: wgpu::BindingResource::TextureView(&index_tex.1),
            },
            wgpu::BindGroupEntry {
                binding: 5,
                resource: active_buf.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 6,
                resource: params.as_entire_binding(),
            },
        ],
    });
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("sparse gi pipeline layout"),
        bind_group_layouts: &[Some(&layout)],
        immediate_size: 0,
    });
    let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some("sparse gi pipeline"),
        layout: Some(&pipeline_layout),
        module: &module,
        entry_point: Some("cascade"),
        compilation_options: Default::default(),
        cache: None,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("sparse warm"),
    });
    browser_copy(&mut encoder, &direct.0, &previous.0, ATLAS_DIMS);
    for _ in 0..PASSES {
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("sparse pass"),
            timestamp_writes: None,
        });
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(0, &bind, &[]);
        pass.dispatch_workgroups(table.len() as u32, 1, 1);
        drop(pass);
        browser_copy(&mut encoder, &output.0, &previous.0, ATLAS_DIMS);
    }
    queue.submit(Some(encoder.finish()));
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .map_err(|error| format!("poll: {error}"))?;
    let mut samples = Vec::with_capacity(120);
    for _ in 0..120 {
        let start = Instant::now();
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("sparse frame"),
        });
        browser_copy(&mut encoder, &direct.0, &previous.0, ATLAS_DIMS);
        for _ in 0..PASSES {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("sparse pass"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&pipeline);
            pass.set_bind_group(0, &bind, &[]);
            pass.dispatch_workgroups(table.len() as u32, 1, 1);
            drop(pass);
            browser_copy(&mut encoder, &output.0, &previous.0, ATLAS_DIMS);
        }
        queue.submit(Some(encoder.finish()));
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|error| format!("poll: {error}"))?;
        samples.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    samples.sort_by(f64::total_cmp);
    Ok(samples[((samples.len() - 1) as f64 * 0.95).round() as usize])
}

fn memory(dims: [usize; 3], stats: GiBrickStats) -> (usize, usize) {
    let dense = dims.iter().product::<usize>() * 4 * 3;
    let sparse = ATLAS_DIMS.iter().product::<usize>() * 4 * 3 + stats.active_bricks * 16;
    (dense, sparse)
}

fn scene(
    name: &str,
    dims: [usize; 3],
    room_min: [f32; 3],
    room_max: [f32; 3],
    sectors: &[([f32; 3], [f32; 3])],
    portals: &[Portal],
) {
    let (support, _, _) = build_gi_support(SupportSpec {
        room_min,
        room_max,
        sectors,
        portals,
        side_room: None,
        legacy_portal: None,
        dims,
        enabled: true,
        aperture: true,
        apertures: &[],
        fractional_apertures: &[],
    });
    let (table, stats) = build_gi_brick_table(&support, dims);
    let (bricks, index) = build_gi_brick_index(&table, dims);
    let (device, queue) = match headless_device() {
        Ok(device) => device,
        Err(error) => {
            eprintln!("{name}: {error}");
            return;
        }
    };
    let dense = run_dense(&device, &queue, dims, &support).unwrap();
    let sparse = run_sparse(&device, &queue, dims, &support, &table, &index, bricks).unwrap();
    let (dense_bytes, sparse_bytes) = memory(dims, stats);
    let winner = if sparse < dense && sparse_bytes < dense_bytes {
        "sparse"
    } else if dense <= sparse && dense_bytes <= sparse_bytes {
        "dense"
    } else {
        "mixed"
    };
    println!(
        "{name}: dims {:?} bricks {}/{} dense {dense:.2} ms {dense_bytes} B sparse {sparse:.2} ms {sparse_bytes} B winner {winner}",
        dims, stats.active_bricks, stats.total_bricks
    );
}

fn main() {
    let four_sectors = vec![
        ([-8.0, 0.0, -2.0], [8.0, 5.0, 4.0]),
        ([-8.0, 0.0, 4.0], [8.0, 5.0, 8.0]),
        ([-8.0, 0.0, 8.0], [8.0, 5.0, 12.0]),
        ([-8.0, 0.0, 12.0], [8.0, 5.0, 18.0]),
    ];
    let four_portals = [4.0f32, 8.0, 12.0]
        .into_iter()
        .map(|z| Portal {
            min: [-1.2, 0.0, z],
            max: [1.2, 3.0, z],
            openness: 1.0,
            axis: rheo_dzog_render::room::PortalAxis::Z,
        })
        .collect::<Vec<_>>();
    scene(
        "4-room",
        [24, 10, 40],
        [-8.0, 0.0, -2.0],
        [8.0, 5.0, 18.0],
        &four_sectors,
        &four_portals,
    );
    let small = vec![([-8.0, 0.0, -8.0], [8.0, 5.0, 8.0])];
    scene(
        "level-scale",
        [64, 20, 64],
        [-32.0, 0.0, -32.0],
        [32.0, 20.0, 32.0],
        &small,
        &[],
    );
}
