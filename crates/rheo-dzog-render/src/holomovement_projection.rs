//! HM5 GPU holomovement display projection pass.
//!
//! The renderer owns the per-pixel transform in WGSL compute shaders; the
//! caller supplies the core p-set target values and the measured source
//! luma mean/contrast. The GPU pass keeps the stable first-frame saturation
//! reference in a device storage buffer across frames.

use bytemuck::{Pod, Zeroable};

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
struct ProjectionParamsGpu {
    width: u32,
    height: u32,
    crop_x0: u32,
    crop_y0: u32,
    crop_x1: u32,
    crop_y1: u32,
    wg_count: u32,
    reset_reference: u32,
    mean: f32,
    new_mean: f32,
    contrast: f32,
    target_saturation: f32,
    saturation_strength: f32,
    pad0: f32,
    pad1: f32,
    pad2: f32,
}

/// One reusable GPU projection pass for a fixed frame size.
pub struct HolomovementProjectionGpu {
    width: u32,
    height: u32,
    wg_x: u32,
    wg_y: u32,
    padded_row: u32,
    pass_luma: wgpu::ComputePipeline,
    pass_reduce: wgpu::ComputePipeline,
    pass_saturation: wgpu::ComputePipeline,
    bg_luma: wgpu::BindGroup,
    bg_reduce: wgpu::BindGroup,
    bg_saturation: wgpu::BindGroup,
    uniform: wgpu::Buffer,
    source: wgpu::Texture,
    luma: wgpu::Texture,
    luma_view: wgpu::TextureView,
    output: wgpu::Texture,
    readback: wgpu::Buffer,
}

impl HolomovementProjectionGpu {
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        width: u32,
        height: u32,
    ) -> Result<Self, String> {
        if width == 0 || height == 0 {
            return Err("holomovement projection requires nonzero dimensions".into());
        }
        let wg_x = width.div_ceil(8);
        let wg_y = height.div_ceil(8);
        let wg_count = wg_x
            .checked_mul(wg_y)
            .ok_or_else(|| "holomovement projection workgroup count overflow".to_string())?;
        let padded_row = (width * 4).div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)
            * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("dzog holomovement projection"),
            source: wgpu::ShaderSource::Wgsl(
                include_str!("holomovement_projection.wgsl").into(),
            ),
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("dzog holomovement projection layout"),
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
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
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
                        view_dimension: wgpu::TextureViewDimension::D2,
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
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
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
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("dzog holomovement projection pipeline layout"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = |label: &str, entry: &str| {
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(label),
                layout: Some(&pipeline_layout),
                module: &module,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        let pass_luma = pipeline(
            "dzog holomovement projection luma",
            "luma_and_partial",
        );
        let pass_reduce = pipeline(
            "dzog holomovement projection reduce",
            "reduce_saturation",
        );
        let pass_saturation = pipeline(
            "dzog holomovement projection saturation",
            "apply_saturation",
        );
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog holomovement projection params"),
            size: std::mem::size_of::<ProjectionParamsGpu>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let partials = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog holomovement projection partials"),
            size: u64::from(wg_count.max(1) * 4),
            usage: wgpu::BufferUsages::STORAGE,
            mapped_at_creation: false,
        });
        let state = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog holomovement projection state"),
            size: 16,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.write_buffer(&state, 0, &[0u8; 16]);
        let descriptor = |label: &'static str,
                          usage: wgpu::TextureUsages|
         -> wgpu::TextureDescriptor<'static> {
            wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage,
            view_formats: &[],
            }
        };
        let source = device.create_texture(&descriptor(
            "dzog holomovement projection source",
            wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        ));
        let luma = device.create_texture(&descriptor(
            "dzog holomovement projection luma",
            wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
        ));
        let output = device.create_texture(&descriptor(
            "dzog holomovement projection output",
            wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::COPY_SRC,
        ));
        let source_view = source.create_view(&wgpu::TextureViewDescriptor::default());
        let luma_view = luma.create_view(&wgpu::TextureViewDescriptor::default());
        let output_view = output.create_view(&wgpu::TextureViewDescriptor::default());
        let make_bg = |label: &str, texture_view: &wgpu::TextureView, storage_view: &wgpu::TextureView| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(label),
                layout: &layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: uniform.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(texture_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::TextureView(storage_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: partials.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 4,
                        resource: state.as_entire_binding(),
                    },
                ],
            })
        };
        let bg_luma = make_bg("dzog holomovement projection bg luma", &source_view, &luma_view);
        let bg_reduce = make_bg("dzog holomovement projection bg reduce", &source_view, &luma_view);
        let bg_saturation = make_bg(
            "dzog holomovement projection bg saturation",
            &luma_view,
            &output_view,
        );
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog holomovement projection readback"),
            size: u64::from(padded_row) * u64::from(height),
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Ok(Self {
            width,
            height,
            wg_x,
            wg_y,
            padded_row,
            pass_luma,
            pass_reduce,
            pass_saturation,
            bg_luma,
            bg_reduce,
            bg_saturation,
            uniform,
            source,
            luma,
            luma_view,
            output,
            readback,
        })
    }

    pub fn dimensions(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// Apply the GPU projection to one RGBA frame. The caller computes the
    /// luma target level from the core p-set and passes the source mean/std;
    /// saturation measurement/reference/transform all happen on the GPU.
    #[allow(clippy::too_many_arguments)]
    pub fn apply(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        rgba: &[u8],
        mean: f32,
        new_mean: f32,
        contrast: f32,
        target_saturation: f32,
        saturation_strength: f32,
        reset_reference: bool,
    ) -> Result<Vec<u8>, String> {
        let mut out = rgba.to_vec();
        self.apply_in_place(
            device,
            queue,
            &mut out,
            mean,
            new_mean,
            contrast,
            target_saturation,
            saturation_strength,
            reset_reference,
        )?;
        Ok(out)
    }

    /// Apply the GPU projection in place, reusing the frame allocation for the
    /// readback copy. Same pixels as `apply`, one less 8 MB allocation/frame.
    #[allow(clippy::too_many_arguments)]
    pub fn apply_in_place(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        rgba: &mut [u8],
        mean: f32,
        new_mean: f32,
        contrast: f32,
        target_saturation: f32,
        saturation_strength: f32,
        reset_reference: bool,
    ) -> Result<(), String> {
        let width = self.width;
        let height = self.height;
        if rgba.len() != (width as usize) * (height as usize) * 4 {
            return Err("holomovement projection input size mismatch".into());
        }
        let crop_x0 = (width as f32 * 0.10).floor() as u32;
        let crop_x1 = (width as f32 * 0.90).ceil().min(width as f32) as u32;
        let crop_y0 = (height as f32 * 0.08).floor() as u32;
        let crop_y1 = (height as f32 * 0.70).ceil().min(height as f32) as u32;
        let params = ProjectionParamsGpu {
            width,
            height,
            crop_x0,
            crop_y0,
            crop_x1,
            crop_y1,
            wg_count: self.wg_x * self.wg_y,
            reset_reference: u32::from(reset_reference),
            mean,
            new_mean,
            contrast,
            target_saturation,
            saturation_strength,
            ..ProjectionParamsGpu::default()
        };
        queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&params));
        let row_bytes = width * 4;
        if self.padded_row == row_bytes {
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &self.source,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                rgba,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row_bytes),
                    rows_per_image: Some(height),
                },
                wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
            );
        } else {
            let mut upload = vec![0u8; self.padded_row as usize * height as usize];
            for y in 0..height as usize {
                let src = y * row_bytes as usize;
                let dst = y * self.padded_row as usize;
                upload[dst..dst + row_bytes as usize]
                    .copy_from_slice(&rgba[src..src + row_bytes as usize]);
            }
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &self.source,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &upload,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(self.padded_row),
                    rows_per_image: Some(height),
                },
                wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
            );
        }
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("dzog holomovement projection encode"),
        });
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("dzog holomovement projection luma pass"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.pass_luma);
            pass.set_bind_group(0, &self.bg_luma, &[]);
            pass.dispatch_workgroups(self.wg_x, self.wg_y, 1);
        }
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("dzog holomovement projection reduce pass"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.pass_reduce);
            pass.set_bind_group(0, &self.bg_reduce, &[]);
            pass.dispatch_workgroups(1, 1, 1);
        }
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("dzog holomovement projection saturation pass"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.pass_saturation);
            pass.set_bind_group(0, &self.bg_saturation, &[]);
            pass.dispatch_workgroups(self.wg_x, self.wg_y, 1);
        }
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
                    bytes_per_row: Some(self.padded_row),
                    rows_per_image: Some(height),
                },
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        queue.submit(Some(encoder.finish()));
        let slice = self.readback.slice(..);
        let (sender, receiver) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |result| {
            let _ = sender.send(result);
        });
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|error| format!("holomovement projection poll: {error}"))?;
        receiver
            .recv()
            .map_err(|error| format!("holomovement projection map channel: {error}"))?
            .map_err(|error| format!("holomovement projection map: {error}"))?;
        let mapped = slice
            .get_mapped_range()
            .map_err(|error| format!("holomovement projection map range: {error}"))?;
        if self.padded_row == row_bytes {
            rgba.copy_from_slice(&mapped[..rgba.len()]);
        } else {
            for y in 0..height as usize {
                let src = y * self.padded_row as usize;
                let dst = y * row_bytes as usize;
                rgba[dst..dst + row_bytes as usize]
                    .copy_from_slice(&mapped[src..src + row_bytes as usize]);
            }
        }
        drop(mapped);
        self.readback.unmap();
        let _ = &self.luma;
        let _ = &self.luma_view;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn projection_shader_parses_and_validates() {
        let module = naga::front::wgsl::parse_str(include_str!("holomovement_projection.wgsl"))
            .expect("holomovement projection wgsl parses");
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .expect("holomovement projection wgsl validates");
    }
}
