//! Deferred dynamic-light shading (T3.3).
//!
//! Pass 1 marches the active brick set into a first-hit G-buffer (depth,
//! position, normal, provenance). Pass 2 shades that G-buffer from a per-frame
//! light list, quantizes to a palette, and writes the provenance bit. There is
//! no baked or static lighting: the same G-buffer can be re-shaded whenever the
//! lights move.
//!
//! The CPU path is the reference; the headless GPU path runs both passes on the
//! same field and is compared against it.

use bytemuck::cast_slice;
use rheo_dzog::{Brick3Field, Brick3Key, Brick3State};

use crate::shade3d::{BASE_COLOR, GBuffer, ShadeParams};

pub const MAX_LIGHTS: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Light {
    Directional {
        direction: [f32; 3],
        color: [f32; 3],
        intensity: f32,
    },
    Point {
        position: [f32; 3],
        color: [f32; 3],
        intensity: f32,
        range: f32,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DeferredParams {
    pub ambient: [f32; 3],
    pub palette_levels: u32,
    pub provenance: bool,
}

impl Default for DeferredParams {
    fn default() -> Self {
        Self {
            ambient: [0.03, 0.03, 0.035],
            palette_levels: 32,
            provenance: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct DeferredFrame {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<[u8; 4]>,
    pub field_bit: Vec<bool>,
    pub depth: Vec<f32>,
}

fn light_contribution(normal: [f32; 3], position: [f32; 3], light: &Light) -> [f32; 3] {
    match *light {
        Light::Directional {
            direction,
            color,
            intensity,
        } => {
            let length = (direction[0] * direction[0]
                + direction[1] * direction[1]
                + direction[2] * direction[2])
                .sqrt();
            let lambert =
                (-(normal[0] * direction[0] + normal[1] * direction[1] + normal[2] * direction[2])
                    / length.max(1.0e-9))
                .max(0.0);
            [
                color[0] * intensity * lambert,
                color[1] * intensity * lambert,
                color[2] * intensity * lambert,
            ]
        }
        Light::Point {
            position: light_position,
            color,
            intensity,
            range,
        } => {
            let offset = [
                light_position[0] - position[0],
                light_position[1] - position[1],
                light_position[2] - position[2],
            ];
            let distance =
                (offset[0] * offset[0] + offset[1] * offset[1] + offset[2] * offset[2]).sqrt();
            let (l, attenuation) = if distance <= 1.0e-6 {
                ([-normal[0], -normal[1], -normal[2]], 1.0)
            } else {
                let inverse = 1.0 / distance;
                let attenuation = 1.0 / (1.0 + distance * distance / (range * range));
                (
                    [
                        offset[0] * inverse,
                        offset[1] * inverse,
                        offset[2] * inverse,
                    ],
                    attenuation,
                )
            };
            let lambert = (normal[0] * l[0] + normal[1] * l[1] + normal[2] * l[2]).max(0.0);
            let scale = intensity * attenuation * lambert;
            [color[0] * scale, color[1] * scale, color[2] * scale]
        }
    }
}

fn validate_lights(lights: &[Light]) -> Result<(), String> {
    if lights.len() > MAX_LIGHTS {
        return Err(format!(
            "at most {MAX_LIGHTS} dynamic lights, got {}",
            lights.len()
        ));
    }
    for light in lights {
        let (color, intensity) = match light {
            Light::Directional {
                direction,
                color,
                intensity,
            } => {
                if !direction.iter().all(|value| value.is_finite())
                    || direction.iter().all(|value| *value == 0.0)
                {
                    return Err("directional light direction is invalid".into());
                }
                (color, intensity)
            }
            Light::Point {
                position,
                color,
                intensity,
                range,
            } => {
                if !position.iter().all(|value| value.is_finite()) {
                    return Err("point light position is invalid".into());
                }
                if !range.is_finite() || *range <= 0.0 {
                    return Err("point light range must be positive and finite".into());
                }
                (color, intensity)
            }
        };
        if !color.iter().all(|value| value.is_finite() && *value >= 0.0) {
            return Err("light color must be finite and non-negative".into());
        }
        if !intensity.is_finite() || *intensity < 0.0 {
            return Err("light intensity must be finite and non-negative".into());
        }
    }
    Ok(())
}

fn validate_deferred(
    gbuffer: &GBuffer,
    lights: &[Light],
    base: &[[u8; 4]],
    params: &DeferredParams,
) -> Result<(), String> {
    if gbuffer.width == 0 || gbuffer.height == 0 {
        return Err("frame dimensions must be non-zero".into());
    }
    let expected = gbuffer
        .width
        .checked_mul(gbuffer.height)
        .ok_or_else(|| "frame dimensions overflow".to_string())?;
    if gbuffer.depth.len() != expected
        || gbuffer.position.len() != expected
        || gbuffer.normal.len() != expected
        || gbuffer.field_bit.len() != expected
    {
        return Err("G-buffer channel lengths disagree".into());
    }
    if base.len() != expected {
        return Err(format!(
            "base has {} pixels, expected {expected}",
            base.len()
        ));
    }
    validate_lights(lights)?;
    if !(2..=256).contains(&params.palette_levels) {
        return Err("palette levels must be in 2..=256".into());
    }
    if !params
        .ambient
        .iter()
        .all(|value| value.is_finite() && *value >= 0.0)
    {
        return Err("ambient must be finite and non-negative".into());
    }
    Ok(())
}

fn quantize(value: f32, steps: f32) -> f32 {
    ((value.clamp(0.0, 1.0) * steps).round() / steps).clamp(0.0, 1.0)
}

/// CPU deferred pass: shade the G-buffer from dynamic lights.
pub fn deferred_shade_cpu(
    gbuffer: &GBuffer,
    lights: &[Light],
    base: &[[u8; 4]],
    params: &DeferredParams,
) -> Result<DeferredFrame, String> {
    validate_deferred(gbuffer, lights, base, params)?;
    let steps = (params.palette_levels - 1) as f32;
    let mut rgba = Vec::with_capacity(base.len());
    let mut field_bit = Vec::with_capacity(base.len());
    for index in 0..base.len() {
        let source = base[index];
        if !gbuffer.field_bit[index] || gbuffer.depth[index] < 0.0 {
            rgba.push(source);
            field_bit.push(false);
            continue;
        }
        let normal = gbuffer.normal[index];
        let normal_length = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2])
            .sqrt()
            .max(1.0e-9);
        let normal = [
            normal[0] / normal_length,
            normal[1] / normal_length,
            normal[2] / normal_length,
        ];
        let mut color = params.ambient;
        for light in lights {
            let contribution = light_contribution(normal, gbuffer.position[index], light);
            for channel in 0..3 {
                color[channel] += BASE_COLOR[channel] * contribution[channel];
            }
        }
        let mut pixel = [0u8; 4];
        for channel in 0..3 {
            let value = quantize(color[channel], steps);
            pixel[channel] = (value * 255.0).round().clamp(0.0, 255.0) as u8;
        }
        pixel[3] = source[3];
        field_bit.push(params.provenance && pixel != source);
        rgba.push(pixel);
    }
    Ok(DeferredFrame {
        width: gbuffer.width,
        height: gbuffer.height,
        rgba,
        field_bit,
        depth: gbuffer.depth.clone(),
    })
}

const G_BUFFER_SHADER: &str = r#"
struct Params {
    origin: vec4<f32>,
    forward: vec4<f32>,
    right: vec4<f32>,
    up: vec4<f32>,
    march: vec4<f32>,
    size: vec4<u32>,
    dims: vec4<u32>,
    ambient: vec4<f32>,
};

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var field_tex: texture_3d<f32>;
@group(0) @binding(2) var active_tex: texture_3d<u32>;
@group(0) @binding(3) var depth_out: texture_storage_2d<r32float, write>;
@group(0) @binding(4) var normal_out: texture_storage_2d<rgba32float, write>;
@group(0) @binding(5) var mask_out: texture_storage_2d<r32uint, write>;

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
fn gbuffer(@builtin(global_invocation_id) id: vec3<u32>) {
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
    let dims = vec3<i32>(params.dims.xyz);
    var t = step * 0.5;
    var entered = false;
    for (var index = 0u; index < params.size.z; index = index + 1u) {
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
        if (brick_active && value > 0.5) {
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
            textureStore(depth_out, vec2<i32>(id.xy), vec4<f32>(t, 0.0, 0.0, 0.0));
            textureStore(normal_out, vec2<i32>(id.xy), vec4<f32>(normal, 0.0));
            textureStore(mask_out, vec2<i32>(id.xy), vec4<u32>(1u, 0u, 0u, 0u));
            return;
        }
        t = t + step;
    }
    textureStore(depth_out, vec2<i32>(id.xy), vec4<f32>(-1.0, 0.0, 0.0, 0.0));
    textureStore(normal_out, vec2<i32>(id.xy), vec4<f32>(0.0));
    textureStore(mask_out, vec2<i32>(id.xy), vec4<u32>(0u, 0u, 0u, 0u));
}
"#;

const DEFERRED_SHADER: &str = r#"
struct Params {
    origin: vec4<f32>,
    forward: vec4<f32>,
    right: vec4<f32>,
    up: vec4<f32>,
    march: vec4<f32>,
    size: vec4<u32>,
    dims: vec4<u32>,
    ambient: vec4<f32>,
};

struct Light {
    position: vec4<f32>,
    direction: vec4<f32>,
    color: vec4<f32>,
};

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var depth_tex: texture_2d<f32>;
@group(0) @binding(2) var normal_tex: texture_2d<f32>;
@group(0) @binding(3) var gmask_tex: texture_2d<u32>;
@group(0) @binding(4) var base_tex: texture_2d<f32>;
@group(0) @binding(5) var<storage, read> lights: array<Light>;
@group(0) @binding(6) var out_tex: texture_storage_2d<rgba8unorm, write>;
@group(0) @binding(7) var mask_out: texture_storage_2d<r32uint, write>;

@compute @workgroup_size(8, 8)
fn deferred(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= params.size.x || id.y >= params.size.y) {
        return;
    }
    let pixel = vec2<i32>(id.xy);
    let base = textureLoad(base_tex, pixel, 0);
    let depth = textureLoad(depth_tex, pixel, 0).r;
    let covered = textureLoad(gmask_tex, pixel, 0).r != 0u;
    if (!covered || depth < 0.0) {
        textureStore(out_tex, pixel, base);
        textureStore(mask_out, pixel, vec4<u32>(0u, 0u, 0u, 0u));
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
    let position = params.origin.xyz + direction * depth;
    let normal = normalize(textureLoad(normal_tex, pixel, 0).xyz);
    var color = params.ambient.rgb;
    let light_count = params.dims.w;
    for (var index = 0u; index < light_count; index = index + 1u) {
        let light = lights[index];
        var radiance = vec3<f32>(0.0);
        var lambert = 0.0;
        if (light.position.w > 0.5) {
            let l = normalize(-light.direction.xyz);
            lambert = max(dot(normal, l), 0.0);
            radiance = light.color.rgb;
        } else {
            let offset = light.position.xyz - position;
            let distance = length(offset);
            var l = -normal;
            var attenuation = 1.0;
            if (distance > 1.0e-6) {
                l = offset / distance;
                attenuation = 1.0 / (1.0 + distance * distance / (light.direction.w * light.direction.w));
            }
            lambert = max(dot(normal, l), 0.0);
            radiance = light.color.rgb * attenuation;
        }
        color += vec3<f32>(0.85, 0.72, 0.55) * radiance * light.color.w * lambert;
    }
    color = clamp(color, vec3<f32>(0.0), vec3<f32>(1.0));
    let steps = f32(params.size.w - 1u);
    color = floor(color * steps + 0.5) / steps;
    let out_u8 = round(color * 255.0);
    let base_u8 = round(base.rgb * 255.0);
    let changed = any(out_u8 != base_u8);
    let bit = select(0u, 1u, params.ambient.w != 0.0 && changed);
    textureStore(out_tex, pixel, vec4<f32>(color, base.a));
    textureStore(mask_out, pixel, vec4<u32>(bit, 0u, 0u, 0u));
}
"#;

fn write_vec4(target: &mut [u8], values: [f32; 4]) {
    for (index, value) in values.iter().enumerate() {
        target[index * 4..index * 4 + 4].copy_from_slice(&value.to_le_bytes());
    }
}

fn write_u32x4(target: &mut [u8], values: [u32; 4]) {
    for (index, value) in values.iter().enumerate() {
        target[index * 4..index * 4 + 4].copy_from_slice(&value.to_le_bytes());
    }
}

pub struct DeferredGpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
    gbuffer_pipeline: wgpu::ComputePipeline,
    deferred_pipeline: wgpu::ComputePipeline,
    gbuffer_bind: wgpu::BindGroup,
    deferred_bind: wgpu::BindGroup,
    field: wgpu::Texture,
    active: wgpu::Texture,
    depth: wgpu::Texture,
    base: wgpu::Texture,
    output: wgpu::Texture,
    fmask: wgpu::Texture,
    params: wgpu::Buffer,
    lights: wgpu::Buffer,
    readback: wgpu::Buffer,
    mask_readback: wgpu::Buffer,
    depth_readback: wgpu::Buffer,
    adapter_info: wgpu::AdapterInfo,
    dims: [usize; 3],
    bricks: [usize; 3],
    width: u32,
    height: u32,
    padded_row_bytes: u32,
}

impl DeferredGpu {
    pub fn new(width: u32, height: u32, field: &Brick3Field) -> Result<Self, String> {
        if width == 0 || height == 0 {
            return Err("GPU deferred dimensions must be non-zero".into());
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
            label: Some("dzog deferred"),
            required_features: wgpu::Features::empty(),
            required_limits: wgpu::Limits::downlevel_defaults(),
            experimental_features: wgpu::ExperimentalFeatures::disabled(),
            memory_hints: wgpu::MemoryHints::Performance,
            trace: wgpu::Trace::Off,
        }))
        .map_err(|error| format!("no GPU device: {error}"))?;

        let module = |label: &str, source: &str| {
            device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some(label),
                source: wgpu::ShaderSource::Wgsl(std::borrow::Cow::Borrowed(source)),
            })
        };
        let entry = |binding: u32, ty: wgpu::BindingType| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty,
            count: None,
        };
        let storage = |read_only: bool| wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only },
            has_dynamic_offset: false,
            min_binding_size: None,
        };
        let uniform = || wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        };
        let sampled =
            |dimension: wgpu::TextureViewDimension, sample_type| wgpu::BindingType::Texture {
                sample_type,
                view_dimension: dimension,
                multisampled: false,
            };
        let storage_2d = |format: wgpu::TextureFormat| wgpu::BindingType::StorageTexture {
            access: wgpu::StorageTextureAccess::WriteOnly,
            format,
            view_dimension: wgpu::TextureViewDimension::D2,
        };
        let gbuffer_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("dzog deferred gbuffer layout"),
            entries: &[
                entry(0, uniform()),
                entry(
                    1,
                    sampled(
                        wgpu::TextureViewDimension::D3,
                        wgpu::TextureSampleType::Float { filterable: false },
                    ),
                ),
                entry(
                    2,
                    sampled(
                        wgpu::TextureViewDimension::D3,
                        wgpu::TextureSampleType::Uint,
                    ),
                ),
                entry(3, storage_2d(wgpu::TextureFormat::R32Float)),
                entry(4, storage_2d(wgpu::TextureFormat::Rgba32Float)),
                entry(5, storage_2d(wgpu::TextureFormat::R32Uint)),
            ],
        });
        let deferred_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("dzog deferred layout"),
            entries: &[
                entry(0, uniform()),
                entry(
                    1,
                    sampled(
                        wgpu::TextureViewDimension::D2,
                        wgpu::TextureSampleType::Float { filterable: false },
                    ),
                ),
                entry(
                    2,
                    sampled(
                        wgpu::TextureViewDimension::D2,
                        wgpu::TextureSampleType::Float { filterable: false },
                    ),
                ),
                entry(
                    3,
                    sampled(
                        wgpu::TextureViewDimension::D2,
                        wgpu::TextureSampleType::Uint,
                    ),
                ),
                entry(
                    4,
                    sampled(
                        wgpu::TextureViewDimension::D2,
                        wgpu::TextureSampleType::Float { filterable: true },
                    ),
                ),
                entry(5, storage(true)),
                entry(6, storage_2d(wgpu::TextureFormat::Rgba8Unorm)),
                entry(7, storage_2d(wgpu::TextureFormat::R32Uint)),
            ],
        });
        let pipeline =
            |layout: &wgpu::BindGroupLayout, source: &str, module_name: &str, entry_name: &str| {
                let shader = module(module_name, source);
                let pipeline_layout =
                    device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                        label: Some(module_name),
                        bind_group_layouts: &[Some(layout)],
                        immediate_size: 0,
                    });
                device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                    label: Some(module_name),
                    layout: Some(&pipeline_layout),
                    module: &shader,
                    entry_point: Some(entry_name),
                    compilation_options: Default::default(),
                    cache: None,
                })
            };
        let gbuffer_pipeline = pipeline(
            &gbuffer_layout,
            G_BUFFER_SHADER,
            "dzog deferred gbuffer",
            "gbuffer",
        );
        let deferred_pipeline = pipeline(
            &deferred_layout,
            DEFERRED_SHADER,
            "dzog deferred shade",
            "deferred",
        );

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
        let field_texture = volume("dzog deferred field", dims, wgpu::TextureFormat::R32Float);
        let active_texture = volume("dzog deferred active", bricks, wgpu::TextureFormat::R8Uint);
        let size = wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        };
        let frame = |label: &str, format: wgpu::TextureFormat, usage: wgpu::TextureUsages| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage,
                view_formats: &[],
            })
        };
        let depth = frame(
            "dzog deferred depth",
            wgpu::TextureFormat::R32Float,
            wgpu::TextureUsages::STORAGE_BINDING
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC,
        );
        let normal = frame(
            "dzog deferred normal",
            wgpu::TextureFormat::Rgba32Float,
            wgpu::TextureUsages::STORAGE_BINDING
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC,
        );
        let gmask = frame(
            "dzog deferred gmask",
            wgpu::TextureFormat::R32Uint,
            wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
        );
        let base = frame(
            "dzog deferred base",
            wgpu::TextureFormat::Rgba8Unorm,
            wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        );
        let output = frame(
            "dzog deferred output",
            wgpu::TextureFormat::Rgba8Unorm,
            wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::COPY_SRC,
        );
        let fmask = frame(
            "dzog deferred fmask",
            wgpu::TextureFormat::R32Uint,
            wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::COPY_SRC,
        );
        let params = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog deferred params"),
            size: 128,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let lights = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog deferred lights"),
            size: (MAX_LIGHTS * 48) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let padded_row_bytes = (width * 4).div_ceil(256) * 256;
        let readback = |label: &str| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: u64::from(padded_row_bytes * height),
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            })
        };
        let rgba_readback = readback("dzog deferred readback");
        let mask_readback = readback("dzog deferred mask readback");
        let depth_readback = readback("dzog deferred depth readback");

        let field_view = field_texture.create_view(&wgpu::TextureViewDescriptor::default());
        let active_view = active_texture.create_view(&wgpu::TextureViewDescriptor::default());
        let depth_view = depth.create_view(&wgpu::TextureViewDescriptor::default());
        let normal_view = normal.create_view(&wgpu::TextureViewDescriptor::default());
        let gmask_view = gmask.create_view(&wgpu::TextureViewDescriptor::default());
        let base_view = base.create_view(&wgpu::TextureViewDescriptor::default());
        let output_view = output.create_view(&wgpu::TextureViewDescriptor::default());
        let fmask_view = fmask.create_view(&wgpu::TextureViewDescriptor::default());
        let gbuffer_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("dzog deferred gbuffer bind"),
            layout: &gbuffer_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: params.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&field_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&active_view),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&depth_view),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(&normal_view),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::TextureView(&gmask_view),
                },
            ],
        });
        let deferred_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("dzog deferred bind"),
            layout: &deferred_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: params.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&depth_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&normal_view),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&gmask_view),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(&base_view),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: lights.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 6,
                    resource: wgpu::BindingResource::TextureView(&output_view),
                },
                wgpu::BindGroupEntry {
                    binding: 7,
                    resource: wgpu::BindingResource::TextureView(&fmask_view),
                },
            ],
        });
        let mut gpu = Self {
            device,
            queue,
            gbuffer_pipeline,
            deferred_pipeline,
            gbuffer_bind,
            deferred_bind,
            field: field_texture,
            active: active_texture,
            depth,
            base,
            output,
            fmask,
            params,
            lights,
            readback: rgba_readback,
            mask_readback,
            depth_readback,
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

    pub fn upload(&mut self, field: &Brick3Field) -> Result<(), String> {
        if field.table.cell_dims() != self.dims || field.table.bricks() != self.bricks {
            return Err("uploaded field dimensions disagree with the deferred shader".into());
        }
        let expected = self.dims[0] * self.dims[1] * self.dims[2];
        if field.values.len() != expected {
            return Err(format!(
                "field has {} cells, expected {expected}",
                field.values.len()
            ));
        }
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
            wgpu::Extent3d {
                width: self.dims[0] as u32,
                height: self.dims[1] as u32,
                depth_or_array_layers: self.dims[2] as u32,
            },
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
                    if field
                        .table
                        .slot(key)
                        .is_some_and(|slot| slot.state == Brick3State::Active)
                    {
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

    /// Run the G-buffer and deferred passes for one frame.
    pub fn shade(
        &mut self,
        view: &ShadeParams,
        lights: &[Light],
        base: &[[u8; 4]],
        params: &DeferredParams,
    ) -> Result<DeferredFrame, String> {
        if view.width as u32 != self.width || view.height as u32 != self.height {
            return Err("deferred view dimensions disagree with the shader".into());
        }
        if view.width == 0 || view.height == 0 {
            return Err("frame dimensions must be non-zero".into());
        }
        let expected = (self.width * self.height) as usize;
        if base.len() != expected {
            return Err(format!(
                "base has {} pixels, expected {expected}",
                base.len()
            ));
        }
        validate_lights(lights)?;
        if !(2..=256).contains(&params.palette_levels) {
            return Err("palette levels must be in 2..=256".into());
        }
        if !params
            .ambient
            .iter()
            .all(|value| value.is_finite() && *value >= 0.0)
        {
            return Err("ambient must be finite and non-negative".into());
        }
        let forward = crate::shade3d::normalize(view.camera.forward, "camera forward")?;
        let right = crate::shade3d::normalize(view.camera.right, "camera right")?;
        let up = crate::shade3d::normalize(view.camera.up, "camera up")?;
        let mut bytes = [0u8; 128];
        write_vec4(
            &mut bytes[0..16],
            [
                view.camera.origin[0],
                view.camera.origin[1],
                view.camera.origin[2],
                0.0,
            ],
        );
        write_vec4(
            &mut bytes[16..32],
            [forward[0], forward[1], forward[2], view.camera.tan_half_fov],
        );
        write_vec4(&mut bytes[32..48], [right[0], right[1], right[2], 0.0]);
        write_vec4(&mut bytes[48..64], [up[0], up[1], up[2], 0.0]);
        write_vec4(&mut bytes[64..80], [view.step, 0.0, 0.0, 0.0]);
        write_u32x4(
            &mut bytes[80..96],
            [
                self.width,
                self.height,
                view.max_steps,
                params.palette_levels,
            ],
        );
        write_u32x4(
            &mut bytes[96..112],
            [
                self.dims[0] as u32,
                self.dims[1] as u32,
                self.dims[2] as u32,
                lights.len() as u32,
            ],
        );
        write_vec4(
            &mut bytes[112..128],
            [
                params.ambient[0],
                params.ambient[1],
                params.ambient[2],
                if params.provenance { 1.0 } else { 0.0 },
            ],
        );
        self.queue.write_buffer(&self.params, 0, &bytes);

        let mut light_bytes = vec![0u8; MAX_LIGHTS * 48];
        for (index, light) in lights.iter().enumerate() {
            let offset = index * 48;
            match *light {
                Light::Directional {
                    direction,
                    color,
                    intensity,
                } => {
                    write_vec4(&mut light_bytes[offset..offset + 16], [0.0, 0.0, 0.0, 1.0]);
                    write_vec4(
                        &mut light_bytes[offset + 16..offset + 32],
                        [direction[0], direction[1], direction[2], 0.0],
                    );
                    write_vec4(
                        &mut light_bytes[offset + 32..offset + 48],
                        [color[0], color[1], color[2], intensity],
                    );
                }
                Light::Point {
                    position,
                    color,
                    intensity,
                    range,
                } => {
                    write_vec4(
                        &mut light_bytes[offset..offset + 16],
                        [position[0], position[1], position[2], 0.0],
                    );
                    write_vec4(
                        &mut light_bytes[offset + 16..offset + 32],
                        [0.0, 0.0, 0.0, range],
                    );
                    write_vec4(
                        &mut light_bytes[offset + 32..offset + 48],
                        [color[0], color[1], color[2], intensity],
                    );
                }
            }
        }
        self.queue.write_buffer(&self.lights, 0, &light_bytes);

        let size = wgpu::Extent3d {
            width: self.width,
            height: self.height,
            depth_or_array_layers: 1,
        };
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.base,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            cast_slice(base),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(self.width * 4),
                rows_per_image: Some(self.height),
            },
            size,
        );

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("dzog deferred"),
            });
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("dzog deferred gbuffer pass"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.gbuffer_pipeline);
            pass.set_bind_group(0, &self.gbuffer_bind, &[]);
            pass.dispatch_workgroups(self.width.div_ceil(8), self.height.div_ceil(8), 1);
        }
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("dzog deferred shade pass"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.deferred_pipeline);
            pass.set_bind_group(0, &self.deferred_bind, &[]);
            pass.dispatch_workgroups(self.width.div_ceil(8), self.height.div_ceil(8), 1);
        }
        let copy =
            |encoder: &mut wgpu::CommandEncoder, texture: &wgpu::Texture, buffer: &wgpu::Buffer| {
                encoder.copy_texture_to_buffer(
                    wgpu::TexelCopyTextureInfo {
                        texture,
                        mip_level: 0,
                        origin: wgpu::Origin3d::ZERO,
                        aspect: wgpu::TextureAspect::All,
                    },
                    wgpu::TexelCopyBufferInfo {
                        buffer,
                        layout: wgpu::TexelCopyBufferLayout {
                            offset: 0,
                            bytes_per_row: Some(self.padded_row_bytes),
                            rows_per_image: Some(self.height),
                        },
                    },
                    size,
                );
            };
        copy(&mut encoder, &self.output, &self.readback);
        copy(&mut encoder, &self.fmask, &self.mask_readback);
        copy(&mut encoder, &self.depth, &self.depth_readback);
        self.queue.submit(Some(encoder.finish()));
        let rgba_slice = self.readback.slice(..);
        let mask_slice = self.mask_readback.slice(..);
        let depth_slice = self.depth_readback.slice(..);
        rgba_slice.map_async(wgpu::MapMode::Read, |_| {});
        mask_slice.map_async(wgpu::MapMode::Read, |_| {});
        depth_slice.map_async(wgpu::MapMode::Read, |_| {});
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|error| format!("GPU poll failed: {error}"))?;
        let rgba_mapped = rgba_slice
            .get_mapped_range()
            .map_err(|error| format!("GPU map failed: {error}"))?;
        let mask_mapped = mask_slice
            .get_mapped_range()
            .map_err(|error| format!("GPU mask map failed: {error}"))?;
        let depth_mapped = depth_slice
            .get_mapped_range()
            .map_err(|error| format!("GPU depth map failed: {error}"))?;
        let mut rgba = Vec::with_capacity(expected);
        let mut field_bit = Vec::with_capacity(expected);
        let mut depths = Vec::with_capacity(expected);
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
            let depth_row = &depth_mapped[start..start + row_bytes];
            for depth in depth_row.as_chunks::<4>().0 {
                depths.push(f32::from_le_bytes(*depth));
            }
        }
        drop(rgba_mapped);
        drop(mask_mapped);
        drop(depth_mapped);
        self.readback.unmap();
        self.mask_readback.unmap();
        self.depth_readback.unmap();
        Ok(DeferredFrame {
            width: self.width as usize,
            height: self.height as usize,
            rgba,
            field_bit,
            depth: depths,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::{ImpactPatch, SectorCurtain, SheetAxis};
    use crate::shade3d::{ShadeCamera, gbuffer_cpu};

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
        for z in 8..10 {
            for y in 0..dims[1] {
                for x in 0..dims[0] {
                    let doorway = (10..14).contains(&x) && (4..12).contains(&y);
                    if !doorway {
                        values[(z * dims[1] + y) * dims[0] + x] = 1.0;
                    }
                }
            }
        }
        for z in 16..20 {
            for y in 4..12 {
                for x in 8..16 {
                    values[(z * dims[1] + y) * dims[0] + x] = 4.0;
                }
            }
        }
        let mut field = Brick3Field::new(dims, values).unwrap();
        activate_all(&mut field);
        field
    }

    fn view(width: usize, height: usize) -> ShadeParams {
        ShadeParams {
            width,
            height,
            camera: ShadeCamera {
                origin: [12.0, 8.0, -2.0],
                forward: [0.0, 0.0, 1.0],
                right: [1.0, 0.0, 0.0],
                up: [0.0, 1.0, 0.0],
                tan_half_fov: 0.8,
            },
            max_steps: 64,
            step: 0.5,
            density_scale: 1.0,
            light: [-0.4, 0.8, -0.2],
            background: [8, 12, 20, 255],
        }
    }

    fn base(width: usize, height: usize) -> Vec<[u8; 4]> {
        (0..width * height)
            .map(|index| {
                let x = (index % width) as u8;
                let y = (index / width) as u8;
                [16 + x / 8, 24 + y / 4, 40, 255]
            })
            .collect()
    }

    fn lights() -> [Light; 2] {
        [
            Light::Directional {
                direction: [0.3, 0.5, 1.0],
                color: [1.0, 0.95, 0.85],
                intensity: 1.2,
            },
            Light::Point {
                position: [6.0, 10.0, 2.0],
                color: [0.4, 0.6, 1.0],
                intensity: 2.0,
                range: 12.0,
            },
        ]
    }

    #[test]
    fn gbuffer_records_first_hit_depth_and_normal() {
        let field = wall_scene();
        let gbuffer = gbuffer_cpu(&field, &view(160, 90)).unwrap();
        let center = 45 * 160 + 80;
        let edge = 45 * 160 + 40;
        assert!(gbuffer.field_bit[center]);
        assert!(gbuffer.depth[center] > 17.5 && gbuffer.depth[center] < 19.0);
        assert!(gbuffer.normal[center][2] < -0.5);
        assert!(gbuffer.field_bit[edge]);
        assert!(gbuffer.depth[edge] > 11.5 && gbuffer.depth[edge] < 13.0);
        assert!(gbuffer.normal[edge][2] < -0.5);
        assert!(!gbuffer.field_bit[0]);
        assert_eq!(gbuffer.depth[0], -1.0);
    }

    #[test]
    fn deferred_relights_the_same_gbuffer() {
        let field = wall_scene();
        let gbuffer = gbuffer_cpu(&field, &view(160, 90)).unwrap();
        let base = base(160, 90);
        let front =
            deferred_shade_cpu(&gbuffer, &lights(), &base, &DeferredParams::default()).unwrap();
        let back = deferred_shade_cpu(
            &gbuffer,
            &[Light::Directional {
                direction: [0.0, 0.0, -1.0],
                color: [1.0, 0.95, 0.85],
                intensity: 1.2,
            }],
            &base,
            &DeferredParams::default(),
        )
        .unwrap();
        let center = 45 * 160 + 80;
        assert!(front.field_bit[center]);
        assert!(back.field_bit[center]);
        assert_ne!(
            front.rgba[center], back.rgba[center],
            "the same depth/normal must shade differently when the light moves"
        );
        assert!(front.rgba[center][0] > back.rgba[center][0]);
    }

    #[test]
    fn palette_quantizes_and_provenance_tracks_changes() {
        let field = wall_scene();
        let gbuffer = gbuffer_cpu(&field, &view(160, 90)).unwrap();
        let base = base(160, 90);
        let params = DeferredParams {
            palette_levels: 2,
            ..DeferredParams::default()
        };
        let frame = deferred_shade_cpu(&gbuffer, &lights(), &base, &params).unwrap();
        for index in 0..base.len() {
            if gbuffer.field_bit[index] {
                assert!(
                    frame.rgba[index][..3]
                        .iter()
                        .all(|channel| *channel == 0 || *channel == 255),
                    "palette leaked {:?}",
                    &frame.rgba[index][..3]
                );
            } else {
                assert_eq!(frame.rgba[index], base[index]);
            }
            assert_eq!(
                frame.field_bit[index],
                params.provenance && frame.rgba[index] != base[index]
            );
        }
    }

    #[test]
    fn base_vs_field_ab_is_clean() {
        let mut field = wall_scene();
        let bricks = field.table.bricks();
        for z in 0..bricks[2] {
            for y in 0..bricks[1] {
                for x in 0..bricks[0] {
                    field
                        .sleep(Brick3Key {
                            x: x as i32,
                            y: y as i32,
                            z: z as i32,
                        })
                        .unwrap();
                }
            }
        }
        let base = base(96, 54);
        let view = view(96, 54);
        let sleeping = gbuffer_cpu(&field, &view).unwrap();
        assert!(sleeping.field_bit.iter().all(|bit| !bit));
        let frame =
            deferred_shade_cpu(&sleeping, &lights(), &base, &DeferredParams::default()).unwrap();
        assert_eq!(frame.rgba, base);
        assert!(frame.field_bit.iter().all(|bit| !bit));

        activate_all(&mut field);
        let gbuffer = gbuffer_cpu(&field, &view).unwrap();
        let frame =
            deferred_shade_cpu(&gbuffer, &lights(), &base, &DeferredParams::default()).unwrap();
        let changed = frame.rgba.iter().zip(&base).filter(|(a, b)| a != b).count();
        assert!(changed > 0);
        for index in 0..base.len() {
            assert_eq!(frame.field_bit[index], frame.rgba[index] != base[index]);
        }
    }

    #[test]
    fn gpu_matches_cpu_deferred() {
        let _gpu = crate::test_lock::gpu();
        let mut field = wall_scene();
        SectorCurtain {
            axis: SheetAxis::Z,
            plane: 8,
            thickness: 1,
            density: 0.2,
            opening: None,
        }
        .stamp(&mut field)
        .unwrap();
        ImpactPatch {
            center: [4.5, 8.5, 8.5],
            radius: 2.0,
            strength: 3.0,
        }
        .apply(&mut field)
        .unwrap();
        let view = view(160, 90);
        let base = base(160, 90);
        let lights = lights();
        let params = DeferredParams::default();
        let gbuffer = gbuffer_cpu(&field, &view).unwrap();
        let cpu = deferred_shade_cpu(&gbuffer, &lights, &base, &params).unwrap();
        let mut gpu = match DeferredGpu::new(160, 90, &field) {
            Ok(gpu) => gpu,
            Err(error) => {
                eprintln!("GPU deferred shading skipped: {error}");
                return;
            }
        };
        let gpu = gpu.shade(&view, &lights, &base, &params).unwrap();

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
        for index in 0..base.len() {
            if cpu.field_bit[index] != gpu.field_bit[index] {
                continue;
            }
            for channel in 0..4 {
                max_delta =
                    max_delta.max(cpu.rgba[index][channel].abs_diff(gpu.rgba[index][channel]));
            }
        }
        assert!(max_delta <= 1, "deferred parity delta {max_delta}");
        let mut max_depth = 0.0f32;
        for (cpu, gpu) in cpu.depth.iter().zip(&gpu.depth) {
            if *cpu < 0.0 {
                assert!(*gpu < 0.0, "GPU found a surface where CPU did not");
            } else {
                max_depth = max_depth.max((cpu - gpu).abs());
            }
        }
        assert!(max_depth <= 1.0e-3, "depth parity delta {max_depth}");
    }

    #[test]
    fn deferred_budget_holds_at_1080p() {
        let _gpu = crate::test_lock::gpu();
        let dims = [128, 128, 96];
        let mut values = vec![0.0f32; dims[0] * dims[1] * dims[2]];
        for z in 48..52 {
            for y in 0..dims[1] {
                for x in 0..dims[0] {
                    let doorway = (48..80).contains(&x) && (32..96).contains(&y);
                    if !doorway {
                        values[(z * dims[1] + y) * dims[0] + x] = 1.0;
                    }
                }
            }
        }
        let mut field = Brick3Field::new(dims, values).unwrap();
        activate_all(&mut field);
        let mut gpu = match DeferredGpu::new(1920, 1080, &field) {
            Ok(gpu) => gpu,
            Err(error) => {
                eprintln!("1080p deferred budget skipped: {error}");
                return;
            }
        };
        let mut view = view(1920, 1080);
        view.camera.origin = [64.0, 64.0, -8.0];
        view.max_steps = 128;
        view.step = 1.0;
        let base = base(1920, 1080);
        let lights = lights();
        let params = DeferredParams::default();
        for _ in 0..3 {
            gpu.shade(&view, &lights, &base, &params).unwrap();
        }
        let mut samples = Vec::with_capacity(12);
        for _ in 0..12 {
            let start = std::time::Instant::now();
            gpu.shade(&view, &lights, &base, &params).unwrap();
            samples.push(start.elapsed().as_secs_f64() * 1000.0);
        }
        samples.sort_by(f64::total_cmp);
        let p95 = samples[((samples.len() - 1) as f64 * 0.95).round() as usize];
        println!(
            "deferred 1080p [{} / {:?}]: p95 {p95:.3} ms",
            gpu.adapter_info().name,
            gpu.adapter_info().backend
        );
        assert!(p95 <= 16.7, "1080p deferred p95 {p95:.3} ms");
    }

    #[test]
    fn invalid_deferred_inputs_are_refused() {
        let field = wall_scene();
        let view = view(64, 36);
        let gbuffer = gbuffer_cpu(&field, &view).unwrap();
        let base = base(64, 36);
        let params = DeferredParams {
            palette_levels: 1,
            ..DeferredParams::default()
        };
        assert!(deferred_shade_cpu(&gbuffer, &lights(), &base, &params).is_err());
        let params = DeferredParams {
            palette_levels: 257,
            ..DeferredParams::default()
        };
        assert!(deferred_shade_cpu(&gbuffer, &lights(), &base, &params).is_err());
        let params = DeferredParams {
            ambient: [f32::NAN, 0.0, 0.0],
            ..DeferredParams::default()
        };
        assert!(deferred_shade_cpu(&gbuffer, &lights(), &base, &params).is_err());
        let too_many = [lights()[0]; MAX_LIGHTS + 1];
        assert!(
            deferred_shade_cpu(&gbuffer, &too_many, &base, &DeferredParams::default()).is_err()
        );
        assert!(
            deferred_shade_cpu(
                &gbuffer,
                &[Light::Point {
                    position: [0.0; 3],
                    color: [1.0; 3],
                    intensity: 1.0,
                    range: 0.0,
                }],
                &base,
                &DeferredParams::default()
            )
            .is_err()
        );
        assert!(
            deferred_shade_cpu(&gbuffer, &lights(), &base[1..], &DeferredParams::default())
                .is_err()
        );
    }
}
