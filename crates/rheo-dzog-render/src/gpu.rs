//! Headless wgpu backend for the Dzog composite law.
//!
//! Uploads a base RGBA texture and a scalar field texture, runs the composite
//! compute shader, and reads the RGBA result back. The pipeline is owned by
//! this crate; no engine or Bevy type is involved.

use rheo_dzog::GpeField;

use crate::{CompositeParams, composite};

/// Which scalar of the complex field is uploaded to the `R32Float` texture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldChannel {
    /// `|psi|^2`.
    Density,
    /// `|psi|`.
    Amplitude,
}

/// Convert a 2D `GpeField` to the scalar values the renderer uploads.
pub fn gpe_field_values(field: &GpeField, channel: FieldChannel) -> Result<Vec<f32>, String> {
    let dims = field.config.dims;
    if dims[2] != 1 {
        return Err("GpuComposite accepts a 2D GPE field (dims[2] == 1)".into());
    }
    let expected = dims[0]
        .checked_mul(dims[1])
        .ok_or_else(|| "GPE dimensions overflow".to_string())?;
    if field.re.len() != expected || field.im.len() != expected {
        return Err(format!(
            "GPE field has {} re/{} im cells, expected {expected}",
            field.re.len(),
            field.im.len()
        ));
    }
    let mut values = Vec::with_capacity(expected);
    for (re, im) in field.re.iter().zip(&field.im) {
        let density = re * re + im * im;
        if !density.is_finite() {
            return Err("GPE field contains a non-finite density".into());
        }
        values.push(match channel {
            FieldChannel::Density => density,
            FieldChannel::Amplitude => density.sqrt(),
        });
    }
    Ok(values)
}

const SHADER: &str = r#"
struct Params {
    gain: f32,
    bias: f32,
    provenance: u32,
    palette: u32,
};

@group(0) @binding(0) var base_tex: texture_2d<f32>;
@group(0) @binding(1) var field_tex: texture_2d<f32>;
@group(0) @binding(2) var out_tex: texture_storage_2d<rgba8unorm, write>;
@group(0) @binding(3) var<uniform> params: Params;
@group(0) @binding(4) var mask_tex: texture_storage_2d<r32uint, write>;

@compute @workgroup_size(8, 8)
fn composite(@builtin(global_invocation_id) id: vec3<u32>) {
    let dims = textureDimensions(out_tex);
    if (id.x >= dims.x || id.y >= dims.y) {
        return;
    }
    let base = textureLoad(base_tex, vec2<i32>(id.xy), 0);
    let field = textureLoad(field_tex, vec2<i32>(id.xy), 0).r;
    let contribution = params.bias + params.gain * field;
    let base_u8 = round(base.rgb * 255.0);
    let shaded = clamp(base_u8 + vec3<f32>(contribution), vec3<f32>(0.0), vec3<f32>(255.0));
    let levels = params.palette;
    let step = 255.0 / max(f32(levels) - 1.0, 1.0);
    let quantized = select(shaded, round(shaded / vec3<f32>(step)) * vec3<f32>(step), levels >= 2u);
    let out = vec4<f32>(floor(quantized) / 255.0, base.a);
    textureStore(out_tex, vec2<i32>(id.xy), out);
    let changed = any(floor(quantized) != base_u8);
    let bit = select(0u, 1u, params.provenance != 0u && changed);
    textureStore(mask_tex, vec2<i32>(id.xy), vec4<u32>(bit, 0u, 0u, 0u));
}
"#;

/// GPU result: RGBA plus the per-pixel field-provenance mask.
#[derive(Clone, Debug, PartialEq)]
pub struct GpuFrame {
    pub rgba: Vec<[u8; 4]>,
    pub field_bit: Vec<bool>,
}

pub struct GpuComposite {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::ComputePipeline,
    bind_group: wgpu::BindGroup,
    base: wgpu::Texture,
    field: wgpu::Texture,
    output: wgpu::Texture,
    mask: wgpu::Texture,
    params: wgpu::Buffer,
    readback: wgpu::Buffer,
    mask_readback: wgpu::Buffer,
    adapter_info: wgpu::AdapterInfo,
    width: u32,
    height: u32,
    padded_row_bytes: u32,
}

impl GpuComposite {
    /// Create a headless adapter/device and the composite pipeline.
    pub fn new(width: u32, height: u32) -> Result<Self, String> {
        if width == 0 || height == 0 {
            return Err("GPU composite dimensions must be non-zero".into());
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
            label: Some("dzog render"),
            required_features: wgpu::Features::empty(),
            required_limits: wgpu::Limits::downlevel_defaults(),
            experimental_features: wgpu::ExperimentalFeatures::disabled(),
            memory_hints: wgpu::MemoryHints::Performance,
            trace: wgpu::Trace::Off,
        }))
        .map_err(|error| format!("no GPU device: {error}"))?;

        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("dzog composite"),
            source: wgpu::ShaderSource::Wgsl(std::borrow::Cow::Borrowed(SHADER)),
        });
        let entry = |binding: u32, ty: wgpu::BindingType| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty,
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("dzog composite layout"),
            entries: &[
                entry(
                    0,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                ),
                entry(
                    1,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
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
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                ),
                entry(
                    4,
                    wgpu::BindingType::StorageTexture {
                        access: wgpu::StorageTextureAccess::WriteOnly,
                        format: wgpu::TextureFormat::R32Uint,
                        view_dimension: wgpu::TextureViewDimension::D2,
                    },
                ),
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("dzog composite pipeline layout"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("dzog composite pipeline"),
            layout: Some(&pipeline_layout),
            module: &module,
            entry_point: Some("composite"),
            compilation_options: Default::default(),
            cache: None,
        });

        let size = wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        };
        let texture = |label: &str, format: wgpu::TextureFormat, usage: wgpu::TextureUsages| {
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
        let base = texture(
            "dzog base",
            wgpu::TextureFormat::Rgba8Unorm,
            wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        );
        let field = texture(
            "dzog field",
            wgpu::TextureFormat::R32Float,
            wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        );
        let output = texture(
            "dzog output",
            wgpu::TextureFormat::Rgba8Unorm,
            wgpu::TextureUsages::STORAGE_BINDING
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC,
        );
        let mask = texture(
            "dzog mask",
            wgpu::TextureFormat::R32Uint,
            wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::COPY_SRC,
        );
        let params = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog composite params"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let padded_row_bytes = (width * 4).div_ceil(256) * 256;
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog readback"),
            size: u64::from(padded_row_bytes * height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mask_readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog mask readback"),
            size: u64::from(padded_row_bytes * height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });

        let base_view = base.create_view(&wgpu::TextureViewDescriptor::default());
        let field_view = field.create_view(&wgpu::TextureViewDescriptor::default());
        let output_view = output.create_view(&wgpu::TextureViewDescriptor::default());
        let mask_view = mask.create_view(&wgpu::TextureViewDescriptor::default());
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("dzog composite bind"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&base_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&field_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&output_view),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: params.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(&mask_view),
                },
            ],
        });

        Ok(Self {
            device,
            queue,
            pipeline,
            bind_group,
            base,
            field,
            output,
            mask,
            params,
            readback,
            mask_readback,
            adapter_info,
            width,
            height,
            padded_row_bytes,
        })
    }

    /// Adapter used by this compositor.
    pub fn adapter_info(&self) -> &wgpu::AdapterInfo {
        &self.adapter_info
    }

    /// Composite one frame and return RGBA pixels.
    pub fn composite(
        &mut self,
        base: &[[u8; 4]],
        field: &[f32],
        params: CompositeParams,
    ) -> Result<Vec<[u8; 4]>, String> {
        Ok(self.run(base, field, params)?.rgba)
    }

    /// Composite one frame and return RGBA plus the per-pixel provenance mask.
    pub fn composite_with_mask(
        &mut self,
        base: &[[u8; 4]],
        field: &[f32],
        params: CompositeParams,
    ) -> Result<GpuFrame, String> {
        self.run(base, field, params)
    }

    fn dispatch(
        &mut self,
        base: &[[u8; 4]],
        field: &[f32],
        params: CompositeParams,
    ) -> Result<(), String> {
        let expected = self.width as usize * self.height as usize;
        if base.len() != expected || field.len() != expected {
            return Err(format!(
                "expected {expected} pixels, got base {} field {}",
                base.len(),
                field.len()
            ));
        }
        if !params.gain.is_finite() || !params.bias.is_finite() {
            return Err("composite gain/bias must be finite".into());
        }
        if params.palette_levels == 1 || params.palette_levels > 256 {
            return Err("palette levels must be 0 or 2..=256".into());
        }
        if field.iter().any(|value| !value.is_finite()) {
            return Err("field contains a non-finite value".into());
        }
        let extent = wgpu::Extent3d {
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
            bytemuck::cast_slice(base),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(self.width * 4),
                rows_per_image: Some(self.height),
            },
            extent,
        );
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.field,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            bytemuck::cast_slice(field),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(self.width * 4),
                rows_per_image: Some(self.height),
            },
            extent,
        );
        let mut uniform = [0u8; 16];
        uniform[0..4].copy_from_slice(&params.gain.to_le_bytes());
        uniform[4..8].copy_from_slice(&params.bias.to_le_bytes());
        uniform[8..12].copy_from_slice(&u32::from(params.provenance).to_le_bytes());
        uniform[12..16].copy_from_slice(&params.palette_levels.to_le_bytes());
        self.queue.write_buffer(&self.params, 0, &uniform);

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("dzog composite"),
            });
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("dzog composite pass"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.bind_group, &[]);
            pass.dispatch_workgroups(self.width.div_ceil(8), self.height.div_ceil(8), 1);
        }
        self.queue.submit(Some(encoder.finish()));
        Ok(())
    }

    fn read_frame(&mut self) -> Result<GpuFrame, String> {
        let expected = self.width as usize * self.height as usize;
        let extent = wgpu::Extent3d {
            width: self.width,
            height: self.height,
            depth_or_array_layers: 1,
        };
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("dzog readback"),
            });
        for (texture, buffer) in [
            (&self.output, &self.readback),
            (&self.mask, &self.mask_readback),
        ] {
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
                extent,
            );
        }
        self.queue.submit(Some(encoder.finish()));
        let output_slice = self.readback.slice(..);
        let mask_slice = self.mask_readback.slice(..);
        output_slice.map_async(wgpu::MapMode::Read, |_| {});
        mask_slice.map_async(wgpu::MapMode::Read, |_| {});
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|error| format!("GPU poll failed: {error}"))?;
        let output_mapped = output_slice
            .get_mapped_range()
            .map_err(|error| format!("GPU map failed: {error}"))?;
        let mask_mapped = mask_slice
            .get_mapped_range()
            .map_err(|error| format!("GPU mask map failed: {error}"))?;
        let row_bytes = self.width as usize * 4;
        let mut rgba = Vec::with_capacity(expected);
        let mut field_bit = Vec::with_capacity(expected);
        for y in 0..self.height as usize {
            let start = y * self.padded_row_bytes as usize;
            let row = &output_mapped[start..start + row_bytes];
            let (pixels, remainder) = row.as_chunks::<4>();
            debug_assert!(remainder.is_empty());
            rgba.extend_from_slice(pixels);
            let mask_row = &mask_mapped[start..start + row_bytes];
            for pixel in 0..self.width as usize {
                let at = pixel * 4;
                let bit = u32::from_le_bytes([
                    mask_row[at],
                    mask_row[at + 1],
                    mask_row[at + 2],
                    mask_row[at + 3],
                ]) != 0;
                field_bit.push(bit);
            }
        }
        drop(output_mapped);
        drop(mask_mapped);
        self.readback.unmap();
        self.mask_readback.unmap();
        Ok(GpuFrame { rgba, field_bit })
    }

    fn run(
        &mut self,
        base: &[[u8; 4]],
        field: &[f32],
        params: CompositeParams,
    ) -> Result<GpuFrame, String> {
        self.dispatch(base, field, params)?;
        self.read_frame()
    }

    /// Composite into the handoff texture without a readback.
    ///
    /// The output is sampleable through [`Self::output_texture`] until the next
    /// dispatch. This is the surface-free present path.
    pub fn render(
        &mut self,
        base: &[[u8; 4]],
        field: &[f32],
        params: CompositeParams,
    ) -> Result<(), String> {
        self.dispatch(base, field, params)
    }

    /// The texture written by the last [`Self::render`] or composite call.
    pub fn output_texture(&self) -> &wgpu::Texture {
        &self.output
    }

    /// Read the current handoff texture without recomputing.
    pub fn read_output(&mut self) -> Result<Vec<[u8; 4]>, String> {
        let expected = self.width as usize * self.height as usize;
        let extent = wgpu::Extent3d {
            width: self.width,
            height: self.height,
            depth_or_array_layers: 1,
        };
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("dzog output readback"),
            });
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
        self.queue.submit(Some(encoder.finish()));
        let slice = self.readback.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|error| format!("GPU poll failed: {error}"))?;
        let mapped = slice
            .get_mapped_range()
            .map_err(|error| format!("GPU map failed: {error}"))?;
        let row_bytes = self.width as usize * 4;
        let mut rgba = Vec::with_capacity(expected);
        for y in 0..self.height as usize {
            let start = y * self.padded_row_bytes as usize;
            let row = &mapped[start..start + row_bytes];
            let (pixels, remainder) = row.as_chunks::<4>();
            debug_assert!(remainder.is_empty());
            rgba.extend_from_slice(pixels);
        }
        drop(mapped);
        self.readback.unmap();
        Ok(rgba)
    }

    /// Composite a live `GpeField` by uploading density or amplitude.
    pub fn composite_gpe(
        &mut self,
        base: &[[u8; 4]],
        field: &GpeField,
        channel: FieldChannel,
        params: CompositeParams,
    ) -> Result<Vec<[u8; 4]>, String> {
        Ok(self
            .composite_gpe_with_mask(base, field, channel, params)?
            .rgba)
    }

    /// Composite a live `GpeField` and return RGBA plus the provenance mask.
    pub fn composite_gpe_with_mask(
        &mut self,
        base: &[[u8; 4]],
        field: &GpeField,
        channel: FieldChannel,
        params: CompositeParams,
    ) -> Result<GpuFrame, String> {
        let dims = field.config.dims;
        if dims[0] != self.width as usize || dims[1] != self.height as usize {
            return Err(format!(
                "GPE is {}x{}, renderer is {}x{}",
                dims[0], dims[1], self.width, self.height
            ));
        }
        let values = gpe_field_values(field, channel)?;
        self.run(base, &values, params)
    }
}

fn pattern_base(expected: usize) -> Vec<[u8; 4]> {
    (0..expected)
        .map(|i| {
            [
                (i * 7 % 256) as u8,
                (i * 13 % 256) as u8,
                (i * 29 % 256) as u8,
                255 - (i % 256) as u8,
            ]
        })
        .collect()
}

/// Compare the GPU composite against the CPU reference. `None` when no adapter
/// is available on this machine.
pub fn self_check(
    width: u32,
    height: u32,
    params: CompositeParams,
) -> Result<Option<usize>, String> {
    let mut gpu = match GpuComposite::new(width, height) {
        Ok(gpu) => gpu,
        Err(error) => {
            eprintln!("GPU composite unavailable: {error}");
            return Ok(None);
        }
    };
    let expected = width as usize * height as usize;
    let base = pattern_base(expected);
    let field: Vec<f32> = (0..expected)
        .map(|i| ((i % 17) as f32 - 8.0) * 0.7)
        .collect();
    let cpu = composite(&base, &field, width as usize, height as usize, params)?;
    let gpu_pixels = gpu.composite(&base, &field, params)?;
    let mut max_delta = 0i32;
    for (gpu, cpu) in gpu_pixels.iter().zip(&cpu.rgba) {
        for channel in 0..4 {
            let delta = (i32::from(gpu[channel]) - i32::from(cpu[channel])).abs();
            max_delta = max_delta.max(delta);
        }
    }
    if max_delta > 1 {
        return Err(format!("GPU/CPU composite delta {max_delta} exceeds 1"));
    }
    Ok(Some(max_delta as usize))
}

#[cfg(test)]
mod tests {
    use super::*;
    use rheo_dzog::{GpeConfig, GpeField, GpeIntegrator};

    fn live_field() -> GpeField {
        let mut config = GpeConfig::new([37, 23, 1], [0.25, 0.25, 0.25], 0.01, 1.0).unwrap();
        config.sigma = 1.0;
        let mut field = GpeField::new(config).unwrap();
        field.gaussian([4.0, 3.0, 0.0], 1.2, 0.6);
        let mut integrator = GpeIntegrator::new(field.len());
        for _ in 0..5 {
            integrator.step(&mut field).unwrap();
        }
        field
    }

    #[test]
    fn gpu_matches_the_cpu_compositor() {
        let _gpu = crate::test_lock::gpu();
        let params = CompositeParams {
            gain: 2.5,
            bias: 3.0,
            provenance: true,
            palette_levels: 0,
        };
        match self_check(37, 23, params) {
            Ok(Some(delta)) => println!("GPU composite matches CPU within {delta} LSB"),
            Ok(None) => eprintln!("GPU composite skipped: no adapter"),
            Err(error) => panic!("GPU composite failed: {error}"),
        }
    }

    #[test]
    fn gpu_palette_matches_cpu_and_preserves_provenance() {
        let _gpu = crate::test_lock::gpu();
        let (width, height) = (17u32, 9u32);
        let expected = width as usize * height as usize;
        let base: Vec<[u8; 4]> = (0..expected)
            .map(|index| {
                let step = (index % 4) as u8 * 85;
                [step, 255 - step, step / 2 * 2, 255]
            })
            .collect();
        let mut field = vec![0.0f32; expected];
        for index in (0..expected).step_by(3) {
            field[index] = 1.0;
        }
        let params = CompositeParams {
            gain: 50.0,
            bias: 0.0,
            provenance: true,
            palette_levels: 4,
        };
        let mut gpu = match GpuComposite::new(width, height) {
            Ok(gpu) => gpu,
            Err(error) => {
                eprintln!("GPU palette parity skipped: {error}");
                return;
            }
        };
        let cpu = composite(&base, &field, width as usize, height as usize, params).unwrap();
        let frame = gpu.composite_with_mask(&base, &field, params).unwrap();
        assert_eq!(frame.rgba, cpu.rgba);
        assert_eq!(frame.field_bit, cpu.field_bit);
        assert!(
            frame
                .rgba
                .iter()
                .all(|pixel| { pixel[..3].iter().all(|channel| channel % 85 == 0) })
        );
        println!("GPU palette matches CPU at {width}x{height}");
    }

    #[test]
    fn gpe_values_convert_density_and_amplitude() {
        let field = live_field();
        let density = gpe_field_values(&field, FieldChannel::Density).unwrap();
        let amplitude = gpe_field_values(&field, FieldChannel::Amplitude).unwrap();
        assert_eq!(density.len(), 37 * 23);
        assert_eq!(amplitude.len(), 37 * 23);
        for (density, amplitude) in density.iter().zip(&amplitude) {
            assert!((amplitude * amplitude - density).abs() < 1.0e-6);
        }
        let config = GpeConfig::new([4, 4, 2], [0.5, 0.5, 0.5], 0.01, 1.0).unwrap();
        let volume = GpeField::new(config).unwrap();
        assert!(gpe_field_values(&volume, FieldChannel::Density).is_err());
    }

    #[test]
    fn render_hands_off_the_output_texture() {
        let _gpu = crate::test_lock::gpu();
        let (width, height) = (37u32, 23u32);
        let expected = width as usize * height as usize;
        let base = pattern_base(expected);
        let field: Vec<f32> = (0..expected)
            .map(|i| ((i % 17) as f32 - 8.0) * 0.7)
            .collect();
        let params = CompositeParams {
            gain: 2.5,
            bias: 3.0,
            provenance: true,
            palette_levels: 0,
        };
        let mut gpu = match GpuComposite::new(width, height) {
            Ok(gpu) => gpu,
            Err(error) => {
                eprintln!("GPU handoff skipped: {error}");
                return;
            }
        };
        gpu.render(&base, &field, params).unwrap();
        {
            let texture = gpu.output_texture();
            assert_eq!(texture.width(), width);
            assert_eq!(texture.height(), height);
            assert_eq!(texture.format(), wgpu::TextureFormat::Rgba8Unorm);
        }
        let first = gpu.read_output().unwrap();
        let cpu = composite(&base, &field, width as usize, height as usize, params).unwrap();
        let mut max_delta = 0i32;
        for (gpu, cpu) in first.iter().zip(&cpu.rgba) {
            for index in 0..4 {
                max_delta = max_delta.max((i32::from(gpu[index]) - i32::from(cpu[index])).abs());
            }
        }
        assert!(max_delta <= 1, "handoff delta {max_delta}");
        gpu.render(&base, &field, params).unwrap();
        assert_eq!(gpu.read_output().unwrap(), first);
        println!("handoff texture {width}x{height} matches CPU within {max_delta} LSB");
    }

    #[test]
    fn gpu_provenance_mask_matches_cpu() {
        let _gpu = crate::test_lock::gpu();
        let (width, height) = (17u32, 9u32);
        let expected = width as usize * height as usize;
        let base = pattern_base(expected);
        let mut field = vec![0.0f32; expected];
        for index in (0..expected).step_by(4) {
            field[index] = 1.0;
        }
        let params = CompositeParams {
            gain: 12.0,
            bias: 0.0,
            provenance: true,
            palette_levels: 0,
        };
        let mut gpu = match GpuComposite::new(width, height) {
            Ok(gpu) => gpu,
            Err(error) => {
                eprintln!("GPU provenance parity skipped: {error}");
                return;
            }
        };
        let cpu = composite(&base, &field, width as usize, height as usize, params).unwrap();
        let frame = gpu.composite_with_mask(&base, &field, params).unwrap();
        assert_eq!(frame.field_bit, cpu.field_bit);
        assert!(frame.field_bit.iter().any(|&bit| bit));
        assert!(frame.field_bit.iter().any(|&bit| !bit));

        let off = CompositeParams {
            provenance: false,
            ..params
        };
        let cpu_off = composite(&base, &field, width as usize, height as usize, off).unwrap();
        let frame_off = gpu.composite_with_mask(&base, &field, off).unwrap();
        assert_eq!(frame_off.field_bit, cpu_off.field_bit);
        assert!(frame_off.field_bit.iter().all(|&bit| !bit));
        println!("GPU provenance mask matches CPU at {width}x{height}");
    }

    #[test]
    fn gpu_matches_cpu_on_a_live_gpe_field() {
        let _gpu = crate::test_lock::gpu();
        let field = live_field();
        let expected = 37 * 23;
        let base = pattern_base(expected);
        let params = CompositeParams {
            gain: 120.0,
            bias: 0.0,
            provenance: true,
            palette_levels: 0,
        };
        let mut gpu = match GpuComposite::new(37, 23) {
            Ok(gpu) => gpu,
            Err(error) => {
                eprintln!("GPU GPE parity skipped: {error}");
                return;
            }
        };
        for channel in [FieldChannel::Density, FieldChannel::Amplitude] {
            let values = gpe_field_values(&field, channel).unwrap();
            let cpu = composite(&base, &values, 37, 23, params).unwrap();
            let gpu_frame = gpu
                .composite_gpe_with_mask(&base, &field, channel, params)
                .unwrap();
            let mut max_delta = 0i32;
            for (gpu, cpu) in gpu_frame.rgba.iter().zip(&cpu.rgba) {
                for index in 0..4 {
                    max_delta =
                        max_delta.max((i32::from(gpu[index]) - i32::from(cpu[index])).abs());
                }
            }
            assert!(max_delta <= 1, "{channel:?} delta {max_delta}");
            assert_eq!(gpu_frame.field_bit, cpu.field_bit, "{channel:?} provenance");
            println!("GPU GPE {channel:?} matches CPU within {max_delta} LSB and provenance mask");
        }
    }
}
