//! Isolated 3D brick shading reference and headless GPU kernel (T3.2).
//!
//! Rays march the active 8x8x8 brick set of a [`Brick3Field`], accumulate
//! density with a Lambert gradient shade, and write an RGBA frame plus a
//! per-pixel provenance bit. Sleeping bricks contribute nothing, so a doorway
//! or an evicted sector is a genuine aperture rather than invented geometry.
//!
//! The CPU path is the reference. The GPU path reads the same field and active
//! mask as 3D textures; tests compare the two and a 1080p budget test guards
//! the isolated pass.

use bytemuck::cast_slice;
use rheo_dzog::{Brick3Field, Brick3Key, Brick3State};

/// Pinhole camera for the isolated brick view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShadeCamera {
    pub origin: [f32; 3],
    pub forward: [f32; 3],
    pub right: [f32; 3],
    pub up: [f32; 3],
    /// `tan(fov_y / 2)`.
    pub tan_half_fov: f32,
}

/// March controls and output background.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShadeParams {
    pub width: usize,
    pub height: usize,
    pub camera: ShadeCamera,
    pub max_steps: u32,
    pub step: f32,
    pub density_scale: f32,
    pub light: [f32; 3],
    pub background: [u8; 4],
}

#[derive(Clone, Debug, PartialEq)]
pub struct ShadeFrame {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<[u8; 4]>,
    pub field_bit: Vec<bool>,
}

pub(crate) const BASE_COLOR: [f32; 3] = [0.85, 0.72, 0.55];

pub(crate) fn normalize(vector: [f32; 3], label: &str) -> Result<[f32; 3], String> {
    let length = (vector[0] * vector[0] + vector[1] * vector[1] + vector[2] * vector[2]).sqrt();
    if !length.is_finite() || length <= 1.0e-9 {
        return Err(format!("{label} must be finite and non-zero"));
    }
    Ok([vector[0] / length, vector[1] / length, vector[2] / length])
}

fn validate(field: &Brick3Field, params: &ShadeParams) -> Result<(), String> {
    let dims = field.table.cell_dims();
    if dims.contains(&0) {
        return Err("field dimensions must be non-zero".into());
    }
    let expected = dims[0]
        .checked_mul(dims[1])
        .and_then(|value| value.checked_mul(dims[2]))
        .ok_or_else(|| "field dimensions overflow".to_string())?;
    if field.values.len() != expected {
        return Err(format!(
            "field has {} cells, expected {expected}",
            field.values.len()
        ));
    }
    if params.width == 0 || params.height == 0 {
        return Err("frame dimensions must be non-zero".into());
    }
    if !(1..=4096).contains(&params.max_steps) {
        return Err("max_steps must be in 1..=4096".into());
    }
    if !params.step.is_finite() || params.step <= 0.0 {
        return Err("march step must be positive and finite".into());
    }
    if !params.density_scale.is_finite() || params.density_scale < 0.0 {
        return Err("density scale must be finite and non-negative".into());
    }
    if !params.camera.tan_half_fov.is_finite()
        || params.camera.tan_half_fov <= 0.0
        || params.camera.tan_half_fov > 10.0
    {
        return Err("tan_half_fov must be in (0, 10]".into());
    }
    normalize(params.camera.forward, "camera forward")?;
    normalize(params.camera.right, "camera right")?;
    normalize(params.camera.up, "camera up")?;
    normalize(params.light, "light")?;
    Ok(())
}

fn sample(field: &Brick3Field, x: i32, y: i32, z: i32) -> f32 {
    let dims = field.table.cell_dims();
    if x < 0
        || y < 0
        || z < 0
        || x as usize >= dims[0]
        || y as usize >= dims[1]
        || z as usize >= dims[2]
    {
        return 0.0;
    }
    let brick = Brick3Key {
        x: x / 8,
        y: y / 8,
        z: z / 8,
    };
    if field
        .table
        .slot(brick)
        .is_none_or(|slot| slot.state != Brick3State::Active)
    {
        return 0.0;
    }
    field.values[(z as usize * dims[1] + y as usize) * dims[0] + x as usize]
}

/// CPU reference: march every pixel through the active bricks.
pub fn shade_cpu(field: &Brick3Field, params: &ShadeParams) -> Result<ShadeFrame, String> {
    validate(field, params)?;
    let dims = field.table.cell_dims();
    let forward = normalize(params.camera.forward, "camera forward")?;
    let right = normalize(params.camera.right, "camera right")?;
    let up = normalize(params.camera.up, "camera up")?;
    let light = normalize(params.light, "light")?;
    let aspect = params.width as f32 / params.height as f32;
    let tan = params.camera.tan_half_fov;
    let background = [
        f32::from(params.background[0]) / 255.0,
        f32::from(params.background[1]) / 255.0,
        f32::from(params.background[2]) / 255.0,
    ];
    let mut rgba = Vec::with_capacity(params.width * params.height);
    let mut field_bit = Vec::with_capacity(params.width * params.height);
    for py in 0..params.height {
        for px in 0..params.width {
            let ndc_x = (px as f32 + 0.5) / params.width as f32 * 2.0 - 1.0;
            let ndc_y = 1.0 - (py as f32 + 0.5) / params.height as f32 * 2.0;
            let direction = normalize(
                [
                    forward[0] + right[0] * ndc_x * aspect * tan + up[0] * ndc_y * tan,
                    forward[1] + right[1] * ndc_x * aspect * tan + up[1] * ndc_y * tan,
                    forward[2] + right[2] * ndc_x * aspect * tan + up[2] * ndc_y * tan,
                ],
                "ray direction",
            )?;
            let mut t = params.step * 0.5;
            let mut transmittance = 1.0f32;
            let mut color = [0.0f32; 3];
            let mut covered = false;
            let mut entered = false;
            for _ in 0..params.max_steps {
                let point = [
                    params.camera.origin[0] + direction[0] * t,
                    params.camera.origin[1] + direction[1] * t,
                    params.camera.origin[2] + direction[2] * t,
                ];
                let x = point[0].floor() as i32;
                let y = point[1].floor() as i32;
                let z = point[2].floor() as i32;
                if x < 0
                    || y < 0
                    || z < 0
                    || x as usize >= dims[0]
                    || y as usize >= dims[1]
                    || z as usize >= dims[2]
                {
                    if entered {
                        break;
                    }
                    t += params.step;
                    continue;
                }
                entered = true;
                let value = sample(field, x, y, z);
                if value > 0.5 {
                    covered = true;
                }
                if value > 0.0 {
                    let normal = gradient_normal(field, x, y, z, direction);
                    let lambert =
                        (normal[0] * light[0] + normal[1] * light[1] + normal[2] * light[2])
                            .max(0.0);
                    let shade = 0.25 + 0.75 * lambert;
                    let absorb = 1.0 - (-value * params.density_scale * params.step).exp();
                    for channel in 0..3 {
                        color[channel] += transmittance * absorb * BASE_COLOR[channel] * shade;
                    }
                    transmittance *= 1.0 - absorb;
                    if transmittance < 0.01 {
                        break;
                    }
                }
                t += params.step;
            }
            let mut pixel = [0u8; 4];
            for channel in 0..3 {
                let value = color[channel] + background[channel] * transmittance;
                pixel[channel] = (value * 255.0).round().clamp(0.0, 255.0) as u8;
            }
            pixel[3] = params.background[3];
            rgba.push(pixel);
            field_bit.push(covered);
        }
    }
    Ok(ShadeFrame {
        width: params.width,
        height: params.height,
        rgba,
        field_bit,
    })
}

/// First-hit G-buffer for deferred shading.
#[derive(Clone, Debug, PartialEq)]
pub struct GBuffer {
    pub width: usize,
    pub height: usize,
    /// First-hit distance; `-1.0` when the ray hits no surface.
    pub depth: Vec<f32>,
    pub position: Vec<[f32; 3]>,
    pub normal: Vec<[f32; 3]>,
    pub field_bit: Vec<bool>,
}

fn ray_direction(
    forward: [f32; 3],
    right: [f32; 3],
    up: [f32; 3],
    aspect: f32,
    tan: f32,
    ndc_x: f32,
    ndc_y: f32,
) -> Result<[f32; 3], String> {
    normalize(
        [
            forward[0] + right[0] * ndc_x * aspect * tan + up[0] * ndc_y * tan,
            forward[1] + right[1] * ndc_x * aspect * tan + up[1] * ndc_y * tan,
            forward[2] + right[2] * ndc_x * aspect * tan + up[2] * ndc_y * tan,
        ],
        "ray direction",
    )
}

pub(crate) fn gradient_normal(
    field: &Brick3Field,
    x: i32,
    y: i32,
    z: i32,
    direction: [f32; 3],
) -> [f32; 3] {
    let gradient = [
        sample(field, x + 1, y, z) - sample(field, x - 1, y, z),
        sample(field, x, y + 1, z) - sample(field, x, y - 1, z),
        sample(field, x, y, z + 1) - sample(field, x, y, z - 1),
    ];
    let length =
        (gradient[0] * gradient[0] + gradient[1] * gradient[1] + gradient[2] * gradient[2]).sqrt();
    if length > 1.0e-6 {
        [
            -gradient[0] / length,
            -gradient[1] / length,
            -gradient[2] / length,
        ]
    } else {
        [-direction[0], -direction[1], -direction[2]]
    }
}

/// CPU first-hit G-buffer: depth, world position, normal, and provenance.
pub fn gbuffer_cpu(field: &Brick3Field, params: &ShadeParams) -> Result<GBuffer, String> {
    validate(field, params)?;
    let forward = normalize(params.camera.forward, "camera forward")?;
    let right = normalize(params.camera.right, "camera right")?;
    let up = normalize(params.camera.up, "camera up")?;
    let aspect = params.width as f32 / params.height as f32;
    let tan = params.camera.tan_half_fov;
    let mut depth = Vec::with_capacity(params.width * params.height);
    let mut position = Vec::with_capacity(params.width * params.height);
    let mut normal = Vec::with_capacity(params.width * params.height);
    let mut field_bit = Vec::with_capacity(params.width * params.height);
    let dims = field.table.cell_dims();
    for py in 0..params.height {
        for px in 0..params.width {
            let ndc_x = (px as f32 + 0.5) / params.width as f32 * 2.0 - 1.0;
            let ndc_y = 1.0 - (py as f32 + 0.5) / params.height as f32 * 2.0;
            let direction = ray_direction(forward, right, up, aspect, tan, ndc_x, ndc_y)?;
            let mut t = params.step * 0.5;
            let mut hit = false;
            let mut entered = false;
            for _ in 0..params.max_steps {
                let point = [
                    params.camera.origin[0] + direction[0] * t,
                    params.camera.origin[1] + direction[1] * t,
                    params.camera.origin[2] + direction[2] * t,
                ];
                let x = point[0].floor() as i32;
                let y = point[1].floor() as i32;
                let z = point[2].floor() as i32;
                if x < 0
                    || y < 0
                    || z < 0
                    || x as usize >= dims[0]
                    || y as usize >= dims[1]
                    || z as usize >= dims[2]
                {
                    if entered {
                        break;
                    }
                    t += params.step;
                    continue;
                }
                entered = true;
                if sample(field, x, y, z) > 0.5 {
                    depth.push(t);
                    position.push(point);
                    normal.push(gradient_normal(field, x, y, z, direction));
                    field_bit.push(true);
                    hit = true;
                    break;
                }
                t += params.step;
            }
            if !hit {
                depth.push(-1.0);
                position.push([0.0; 3]);
                normal.push([0.0; 3]);
                field_bit.push(false);
            }
        }
    }
    Ok(GBuffer {
        width: params.width,
        height: params.height,
        depth,
        position,
        normal,
        field_bit,
    })
}

const SHADER: &str = r#"
struct Params {
    origin: vec4<f32>,
    forward: vec4<f32>,
    right: vec4<f32>,
    up: vec4<f32>,
    light: vec4<f32>,
    march: vec4<f32>,
    size: vec4<u32>,
    dims: vec4<u32>,
    background: vec4<f32>,
};

@group(0) @binding(0) var field_tex: texture_3d<f32>;
@group(0) @binding(1) var active_tex: texture_3d<u32>;
@group(0) @binding(2) var out_tex: texture_storage_2d<rgba8unorm, write>;
@group(0) @binding(3) var mask_tex: texture_storage_2d<r32uint, write>;
@group(0) @binding(4) var<uniform> params: Params;

fn sample_active(p: vec3<i32>) -> f32 {
    let dims = vec3<i32>(params.dims.xyz);
    if (any(p < vec3<i32>(0)) || any(p >= dims)) {
        return 0.0;
    }
    let brick = p / vec3<i32>(8);
    if (textureLoad(active_tex, brick, 0).r == 0u) {
        return 0.0;
    }
    return textureLoad(field_tex, p, 0).r;
}

@compute @workgroup_size(8, 8)
fn shade(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= params.size.x || id.y >= params.size.y) {
        return;
    }
    let aspect = f32(params.size.x) / f32(params.size.y);
    let tan = params.forward.w;
    let ndc = vec2<f32>(
        (f32(id.x) + 0.5) / f32(params.size.x) * 2.0 - 1.0,
        1.0 - (f32(id.y) + 0.5) / f32(params.size.y) * 2.0,
    );
    let direction = normalize(
        params.forward.xyz
            + params.right.xyz * (ndc.x * aspect * tan)
            + params.up.xyz * (ndc.y * tan),
    );
    let step = params.march.x;
    let density_scale = params.march.y;
    let max_steps = params.size.z;
    var t = step * 0.5;
    var transmittance = 1.0;
    var color = vec3<f32>(0.0);
    var covered = false;
    var entered = false;
    let dims = vec3<i32>(params.dims.xyz);
    for (var index = 0u; index < max_steps; index = index + 1u) {
        let point = params.origin.xyz + direction * t;
        let p = vec3<i32>(floor(point));
        if (any(p < vec3<i32>(0)) || any(p >= dims)) {
            if (entered) {
                break;
            }
            t = t + step;
            continue;
        }
        entered = true;
        let value = textureLoad(field_tex, p, 0).r;
        let brick = p / vec3<i32>(8);
        let brick_active = textureLoad(active_tex, brick, 0).r != 0u;
        if (brick_active && value > 0.0) {
            if (value > 0.5) {
                covered = true;
            }
            let gradient = vec3<f32>(
                sample_active(p + vec3<i32>(1, 0, 0)) - sample_active(p - vec3<i32>(1, 0, 0)),
                sample_active(p + vec3<i32>(0, 1, 0)) - sample_active(p - vec3<i32>(0, 1, 0)),
                sample_active(p + vec3<i32>(0, 0, 1)) - sample_active(p - vec3<i32>(0, 0, 1)),
            );
            let length = length(gradient);
            var normal = -direction;
            if (length > 1.0e-6) {
                normal = -gradient / length;
            }
            let lambert = max(dot(normal, normalize(params.light.xyz)), 0.0);
            let shade = 0.25 + 0.75 * lambert;
            let absorb = 1.0 - exp(-value * density_scale * step);
            color += transmittance * absorb * vec3<f32>(0.85, 0.72, 0.55) * shade;
            transmittance *= 1.0 - absorb;
            if (transmittance < 0.01) {
                break;
            }
        }
        t = t + step;
    }
    let output = color + params.background.rgb * transmittance;
    textureStore(out_tex, vec2<i32>(id.xy), vec4<f32>(output, params.background.a));
    let bit = select(0u, 1u, covered);
    textureStore(mask_tex, vec2<i32>(id.xy), vec4<u32>(bit, 0u, 0u, 0u));
}
"#;

/// Headless GPU brick shader. Owns a field/mask texture sized at construction.
pub struct BrickShadeGpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::ComputePipeline,
    bind_group: wgpu::BindGroup,
    field: wgpu::Texture,
    active: wgpu::Texture,
    output: wgpu::Texture,
    mask: wgpu::Texture,
    params: wgpu::Buffer,
    readback: wgpu::Buffer,
    mask_readback: wgpu::Buffer,
    adapter_info: wgpu::AdapterInfo,
    dims: [usize; 3],
    bricks: [usize; 3],
    width: u32,
    height: u32,
    padded_row_bytes: u32,
}

impl BrickShadeGpu {
    pub fn new(width: u32, height: u32, field: &Brick3Field) -> Result<Self, String> {
        if width == 0 || height == 0 {
            return Err("GPU shader dimensions must be non-zero".into());
        }
        let dims = field.table.cell_dims();
        let bricks = field.table.bricks();
        if dims.contains(&0) {
            return Err("field dimensions must be non-zero".into());
        }
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: None,
            force_fallback_adapter: false,
            apply_limit_buckets: false,
        }))
        .map_err(|error| format!("no GPU adapter: {error}"))?;
        let adapter_info = adapter.get_info();
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("dzog brick shade"),
            required_features: wgpu::Features::empty(),
            required_limits: wgpu::Limits::downlevel_defaults(),
            experimental_features: wgpu::ExperimentalFeatures::disabled(),
            memory_hints: wgpu::MemoryHints::Performance,
            trace: wgpu::Trace::Off,
        }))
        .map_err(|error| format!("no GPU device: {error}"))?;

        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("dzog brick shade"),
            source: wgpu::ShaderSource::Wgsl(std::borrow::Cow::Borrowed(SHADER)),
        });
        let entry = |binding: u32, ty: wgpu::BindingType| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty,
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("dzog brick shade layout"),
            entries: &[
                entry(
                    0,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D3,
                        multisampled: false,
                    },
                ),
                entry(
                    1,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Uint,
                        view_dimension: wgpu::TextureViewDimension::D3,
                        multisampled: false,
                    },
                ),
                entry(
                    2,
                    wgpu::BindingType::StorageTexture {
                        access: wgpu::StorageTextureAccess::WriteOnly,
                        format: wgpu::TextureFormat::Rgba8Unorm,
                        view_dimension: wgpu::TextureViewDimension::D2,
                    },
                ),
                entry(
                    3,
                    wgpu::BindingType::StorageTexture {
                        access: wgpu::StorageTextureAccess::WriteOnly,
                        format: wgpu::TextureFormat::R32Uint,
                        view_dimension: wgpu::TextureViewDimension::D2,
                    },
                ),
                entry(
                    4,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                ),
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("dzog brick shade pipeline layout"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("dzog brick shade pipeline"),
            layout: Some(&pipeline_layout),
            module: &module,
            entry_point: Some("shade"),
            compilation_options: Default::default(),
            cache: None,
        });

        let volume = |label: &str, dims: [usize; 3], format: wgpu::TextureFormat| {
            device.create_texture(&wgpu::TextureDescriptor {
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
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            })
        };
        let field_texture = volume("dzog brick field", dims, wgpu::TextureFormat::R32Float);
        let active_texture = volume("dzog brick active", bricks, wgpu::TextureFormat::R8Uint);
        let size = wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        };
        let frame = |label: &str, format: wgpu::TextureFormat| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            })
        };
        let output = frame("dzog brick shade output", wgpu::TextureFormat::Rgba8Unorm);
        let mask = frame("dzog brick shade mask", wgpu::TextureFormat::R32Uint);
        let params = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog brick shade params"),
            size: 144,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let padded_row_bytes = (width * 4).div_ceil(256) * 256;
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog brick shade readback"),
            size: u64::from(padded_row_bytes * height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mask_readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog brick shade mask readback"),
            size: u64::from(padded_row_bytes * height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let field_view = field_texture.create_view(&wgpu::TextureViewDescriptor::default());
        let active_view = active_texture.create_view(&wgpu::TextureViewDescriptor::default());
        let output_view = output.create_view(&wgpu::TextureViewDescriptor::default());
        let mask_view = mask.create_view(&wgpu::TextureViewDescriptor::default());
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("dzog brick shade bind"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&field_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&active_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&output_view),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&mask_view),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: params.as_entire_binding(),
                },
            ],
        });
        let mut gpu = Self {
            device,
            queue,
            pipeline,
            bind_group,
            field: field_texture,
            active: active_texture,
            output,
            mask,
            params,
            readback,
            mask_readback,
            adapter_info,
            dims,
            bricks,
            width,
            height,
            padded_row_bytes,
        };
        gpu.upload(field)?;
        Ok(gpu)
    }

    pub fn adapter_info(&self) -> &wgpu::AdapterInfo {
        &self.adapter_info
    }

    /// Upload a field whose cell dimensions match this shader.
    pub fn upload(&mut self, field: &Brick3Field) -> Result<(), String> {
        if field.table.cell_dims() != self.dims || field.table.bricks() != self.bricks {
            return Err("uploaded field dimensions disagree with the shader".into());
        }
        let expected = self.dims[0] * self.dims[1] * self.dims[2];
        if field.values.len() != expected {
            return Err(format!(
                "field has {} cells, expected {expected}",
                field.values.len()
            ));
        }
        let extent = wgpu::Extent3d {
            width: self.dims[0] as u32,
            height: self.dims[1] as u32,
            depth_or_array_layers: self.dims[2] as u32,
        };
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.field,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            cast_slice(&field.values),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(self.dims[0] as u32 * 4),
                rows_per_image: Some(self.dims[1] as u32),
            },
            extent,
        );
        let mut active = vec![0u8; self.bricks[0] * self.bricks[1] * self.bricks[2]];
        for z in 0..self.bricks[2] {
            for y in 0..self.bricks[1] {
                for x in 0..self.bricks[0] {
                    let key = Brick3Key {
                        x: x as i32,
                        y: y as i32,
                        z: z as i32,
                    };
                    let is_active = field
                        .table
                        .slot(key)
                        .is_some_and(|slot| slot.state == Brick3State::Active);
                    if is_active {
                        active[(z * self.bricks[1] + y) * self.bricks[0] + x] = 1;
                    }
                }
            }
        }
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.active,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &active,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(self.bricks[0] as u32),
                rows_per_image: Some(self.bricks[1] as u32),
            },
            wgpu::Extent3d {
                width: self.bricks[0] as u32,
                height: self.bricks[1] as u32,
                depth_or_array_layers: self.bricks[2] as u32,
            },
        );
        Ok(())
    }

    /// Shade one frame and read it back.
    pub fn shade(&mut self, params: &ShadeParams) -> Result<ShadeFrame, String> {
        validate_params(params)?;
        if params.width as u32 != self.width || params.height as u32 != self.height {
            return Err("shade dimensions disagree with the shader".into());
        }
        let forward = normalize(params.camera.forward, "camera forward")?;
        let right = normalize(params.camera.right, "camera right")?;
        let up = normalize(params.camera.up, "camera up")?;
        let light = normalize(params.light, "light")?;
        let mut bytes = [0u8; 144];
        write_vec4(
            &mut bytes[0..16],
            [
                params.camera.origin[0],
                params.camera.origin[1],
                params.camera.origin[2],
                0.0,
            ],
        );
        write_vec4(
            &mut bytes[16..32],
            [
                forward[0],
                forward[1],
                forward[2],
                params.camera.tan_half_fov,
            ],
        );
        write_vec4(&mut bytes[32..48], [right[0], right[1], right[2], 0.0]);
        write_vec4(&mut bytes[48..64], [up[0], up[1], up[2], 0.0]);
        write_vec4(&mut bytes[64..80], [light[0], light[1], light[2], 0.0]);
        write_vec4(
            &mut bytes[80..96],
            [params.step, params.density_scale, 0.0, 0.0],
        );
        bytes[96..112].copy_from_slice(
            &[
                (self.width).to_le_bytes(),
                (self.height).to_le_bytes(),
                params.max_steps.to_le_bytes(),
                0u32.to_le_bytes(),
            ]
            .concat(),
        );
        bytes[112..128].copy_from_slice(
            &[
                (self.dims[0] as u32).to_le_bytes(),
                (self.dims[1] as u32).to_le_bytes(),
                (self.dims[2] as u32).to_le_bytes(),
                0u32.to_le_bytes(),
            ]
            .concat(),
        );
        write_vec4(
            &mut bytes[128..144],
            [
                f32::from(params.background[0]) / 255.0,
                f32::from(params.background[1]) / 255.0,
                f32::from(params.background[2]) / 255.0,
                f32::from(params.background[3]) / 255.0,
            ],
        );
        self.queue.write_buffer(&self.params, 0, &bytes);

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("dzog brick shade"),
            });
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("dzog brick shade pass"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.bind_group, &[]);
            pass.dispatch_workgroups(self.width.div_ceil(8), self.height.div_ceil(8), 1);
        }
        let extent = wgpu::Extent3d {
            width: self.width,
            height: self.height,
            depth_or_array_layers: 1,
        };
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &self.output,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &self.readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(self.padded_row_bytes),
                    rows_per_image: Some(self.height),
                },
            },
            extent,
        );
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &self.mask,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &self.mask_readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(self.padded_row_bytes),
                    rows_per_image: Some(self.height),
                },
            },
            extent,
        );
        self.queue.submit(Some(encoder.finish()));
        let rgba_slice = self.readback.slice(..);
        let mask_slice = self.mask_readback.slice(..);
        rgba_slice.map_async(wgpu::MapMode::Read, |_| {});
        mask_slice.map_async(wgpu::MapMode::Read, |_| {});
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|error| format!("GPU poll failed: {error}"))?;
        let rgba_mapped = rgba_slice
            .get_mapped_range()
            .map_err(|error| format!("GPU map failed: {error}"))?;
        let mask_mapped = mask_slice
            .get_mapped_range()
            .map_err(|error| format!("GPU mask map failed: {error}"))?;
        let mut rgba = Vec::with_capacity((self.width * self.height) as usize);
        let mut field_bit = Vec::with_capacity((self.width * self.height) as usize);
        let row_bytes = self.width as usize * 4;
        let padded = self.padded_row_bytes as usize;
        for y in 0..self.height as usize {
            let start = y * padded;
            let row = &rgba_mapped[start..start + row_bytes];
            for pixel in row.as_chunks::<4>().0 {
                rgba.push(*pixel);
            }
            let mask_row = &mask_mapped[start..start + row_bytes];
            for bit in mask_row.as_chunks::<4>().0 {
                field_bit.push(bit[0] != 0);
            }
        }
        drop(rgba_mapped);
        drop(mask_mapped);
        self.readback.unmap();
        self.mask_readback.unmap();
        Ok(ShadeFrame {
            width: self.width as usize,
            height: self.height as usize,
            rgba,
            field_bit,
        })
    }
}

fn validate_params(params: &ShadeParams) -> Result<(), String> {
    if params.width == 0 || params.height == 0 {
        return Err("frame dimensions must be non-zero".into());
    }
    if !(1..=4096).contains(&params.max_steps) {
        return Err("max_steps must be in 1..=4096".into());
    }
    if !params.step.is_finite() || params.step <= 0.0 {
        return Err("march step must be positive and finite".into());
    }
    if !params.density_scale.is_finite() || params.density_scale < 0.0 {
        return Err("density scale must be finite and non-negative".into());
    }
    if !params.camera.tan_half_fov.is_finite()
        || params.camera.tan_half_fov <= 0.0
        || params.camera.tan_half_fov > 10.0
    {
        return Err("tan_half_fov must be in (0, 10]".into());
    }
    Ok(())
}

fn write_vec4(target: &mut [u8], values: [f32; 4]) {
    for (index, value) in values.iter().enumerate() {
        target[index * 4..index * 4 + 4].copy_from_slice(&value.to_le_bytes());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn activate_all(field: &mut Brick3Field) {
        let bricks = field.table.bricks();
        for z in 0..bricks[2] {
            for y in 0..bricks[1] {
                for x in 0..bricks[0] {
                    field
                        .activate(
                            Brick3Key {
                                x: x as i32,
                                y: y as i32,
                                z: z as i32,
                            },
                            1.0,
                        )
                        .unwrap();
                }
            }
        }
    }

    fn wall_scene() -> Brick3Field {
        let dims = [24, 16, 24];
        let mut values = vec![0.0f32; dims[0] * dims[1] * dims[2]];
        let mut set = |x: usize, y: usize, z: usize, value: f32| {
            values[(z * dims[1] + y) * dims[0] + x] = value;
        };
        for z in 8..10 {
            for y in 0..dims[1] {
                for x in 0..dims[0] {
                    let doorway = (10..14).contains(&x) && (4..12).contains(&y);
                    if !doorway {
                        set(x, y, z, 1.0);
                    }
                }
            }
        }
        for z in 16..20 {
            for y in 4..12 {
                for x in 8..16 {
                    set(x, y, z, 4.0);
                }
            }
        }
        let mut field = Brick3Field::new(dims, values).unwrap();
        activate_all(&mut field);
        field
    }

    fn camera() -> ShadeCamera {
        ShadeCamera {
            origin: [12.0, 8.0, -2.0],
            forward: [0.0, 0.0, 1.0],
            right: [1.0, 0.0, 0.0],
            up: [0.0, 1.0, 0.0],
            tan_half_fov: 0.8,
        }
    }

    fn params(width: usize, height: usize) -> ShadeParams {
        ShadeParams {
            width,
            height,
            camera: camera(),
            max_steps: 64,
            step: 0.5,
            density_scale: 1.0,
            light: [-0.4, 0.8, -0.2],
            background: [8, 12, 20, 255],
        }
    }

    #[test]
    fn doorway_lets_the_center_ray_reach_the_room_behind() {
        let field = wall_scene();
        let frame = shade_cpu(&field, &params(160, 90)).unwrap();
        let center = 45 * 160 + 80;
        let edge = 45 * 160 + 40;
        assert!(frame.field_bit[center]);
        assert!(frame.field_bit[edge]);
        assert_ne!(
            frame.rgba[center], frame.rgba[edge],
            "the doorway must reveal different geometry than the wall"
        );
        assert_ne!(frame.rgba[center], [8, 12, 20, 255]);
    }

    #[test]
    fn thin_wall_is_hit_and_sleeping_bricks_open_it() {
        let dims = [16, 16, 16];
        let mut values = vec![0.0f32; dims[0] * dims[1] * dims[2]];
        for y in 0..dims[1] {
            for x in 0..dims[0] {
                values[(8 * dims[1] + y) * dims[0] + x] = 1.0;
            }
        }
        let mut field = Brick3Field::new(dims, values).unwrap();
        activate_all(&mut field);
        let mut params = params(32, 32);
        params.camera.origin = [8.0, 8.0, 2.0];
        params.max_steps = 16;
        params.step = 1.0;
        let frame = shade_cpu(&field, &params).unwrap();
        let center = 16 * 32 + 16;
        assert!(frame.field_bit[center]);
        assert_ne!(frame.rgba[center], params.background);

        for y in 0..2 {
            for x in 0..2 {
                field.sleep(Brick3Key { x, y, z: 1 }).unwrap();
            }
        }
        let frame = shade_cpu(&field, &params).unwrap();
        assert!(!frame.field_bit[center]);
        assert_eq!(frame.rgba[center], params.background);
    }

    fn assert_gpu_parity(field: &Brick3Field, params: &ShadeParams) {
        let _gpu = crate::test_lock::gpu();
        let cpu = shade_cpu(field, params).unwrap();
        let mut gpu = match BrickShadeGpu::new(params.width as u32, params.height as u32, field) {
            Ok(gpu) => gpu,
            Err(error) => {
                eprintln!("GPU brick shading skipped: {error}");
                return;
            }
        };
        let gpu = gpu.shade(params).unwrap();
        let bit_mismatches = cpu
            .field_bit
            .iter()
            .zip(&gpu.field_bit)
            .filter(|(a, b)| a != b)
            .count();
        assert!(
            bit_mismatches <= 4,
            "{bit_mismatches} provenance bits disagree"
        );
        let mut max_delta = 0u8;
        for (index, (cpu_pixel, gpu_pixel)) in cpu.rgba.iter().zip(&gpu.rgba).enumerate() {
            if cpu.field_bit[index] != gpu.field_bit[index] {
                continue;
            }
            for channel in 0..4 {
                max_delta = max_delta.max(cpu_pixel[channel].abs_diff(gpu_pixel[channel]));
            }
        }
        assert!(max_delta <= 1, "brick shading parity delta {max_delta}");
    }

    #[test]
    fn gpu_matches_cpu_on_the_doorway_scene() {
        assert_gpu_parity(&wall_scene(), &params(160, 90));
    }

    #[test]
    fn gpu_matches_cpu_with_curtain_and_impact_patch() {
        let mut field = wall_scene();
        crate::geometry::SectorCurtain {
            axis: crate::geometry::SheetAxis::Z,
            plane: 8,
            thickness: 1,
            density: 0.2,
            opening: None,
        }
        .stamp(&mut field)
        .unwrap();
        crate::geometry::ImpactPatch {
            center: [4.5, 8.5, 8.5],
            radius: 2.0,
            strength: 3.0,
        }
        .apply(&mut field)
        .unwrap();
        assert_gpu_parity(&field, &params(160, 90));
    }

    #[test]
    fn shading_budget_holds_at_1080p() {
        let _gpu = crate::test_lock::gpu();
        let dims = [64, 64, 64];
        let mut values = vec![0.0f32; dims[0] * dims[1] * dims[2]];
        for z in 30..34 {
            for y in 0..dims[1] {
                for x in 0..dims[0] {
                    let doorway = (24..40).contains(&x) && (24..40).contains(&y);
                    if !doorway {
                        values[(z * dims[1] + y) * dims[0] + x] = 1.0;
                    }
                }
            }
        }
        let mut field = Brick3Field::new(dims, values).unwrap();
        activate_all(&mut field);
        let mut gpu = match BrickShadeGpu::new(1920, 1080, &field) {
            Ok(gpu) => gpu,
            Err(error) => {
                eprintln!("1080p brick shading budget skipped: {error}");
                return;
            }
        };
        let mut params = params(1920, 1080);
        params.camera.origin = [32.0, 32.0, -8.0];
        params.max_steps = 96;
        params.step = 1.0;
        for _ in 0..3 {
            gpu.shade(&params).unwrap();
        }
        let mut samples = Vec::with_capacity(16);
        for _ in 0..16 {
            let start = std::time::Instant::now();
            gpu.shade(&params).unwrap();
            samples.push(start.elapsed().as_secs_f64() * 1000.0);
        }
        samples.sort_by(f64::total_cmp);
        let p95 = samples[((samples.len() - 1) as f64 * 0.95).round() as usize];
        println!(
            "brick shading 1080p [{} / {:?}]: p95 {p95:.3} ms",
            gpu.adapter_info().name,
            gpu.adapter_info().backend
        );
        assert!(p95 <= 16.7, "1080p brick shading p95 {p95:.3} ms");
    }

    #[test]
    fn invalid_inputs_are_refused() {
        let field = wall_scene();
        let mut params = params(64, 36);
        params.max_steps = 0;
        assert!(shade_cpu(&field, &params).is_err());
        let mut params = self::params(64, 36);
        params.step = 0.0;
        assert!(shade_cpu(&field, &params).is_err());
        let mut params = self::params(64, 36);
        params.camera.forward = [0.0, 0.0, 0.0];
        assert!(shade_cpu(&field, &params).is_err());
        let mut params = self::params(64, 36);
        params.light = [0.0, 0.0, 0.0];
        assert!(shade_cpu(&field, &params).is_err());
    }
}
