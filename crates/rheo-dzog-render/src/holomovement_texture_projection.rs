//! HM5 GPU display projection over the rendered texture.
//!
//! The renderer writes the carrier texture; this pass computes the core
//! display target's central luma mean/std, applies the luma/contrast transform,
//! initializes or reuses the saturation reference, and writes the projected
//! display carrier into its own texture for readback. No host roundtrip occurs
//! between render and projection.

use bytemuck::{Pod, Zeroable};

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
struct ParamsGpu {
    width: u32,
    height: u32,
    crop_x0: u32,
    crop_y0: u32,
    crop_x1: u32,
    crop_y1: u32,
    wg_count: u32,
    reset_reference: u32,
    target_luma: f32,
    target_contrast: f32,
    strength: f32,
    target_saturation: f32,
    saturation_strength: f32,
    pad0: f32,
    pad1: f32,
    pad2: f32,
}

pub struct HolomovementProjectionGpu {
    width: u32,
    height: u32,
    wg_x: u32,
    wg_y: u32,
    pass_stats: wgpu::ComputePipeline,
    pass_reduce_stats: wgpu::ComputePipeline,
    pass_transform_luma: wgpu::ComputePipeline,
    pass_reduce_sat: wgpu::ComputePipeline,
    pass_saturation: wgpu::ComputePipeline,
    pass_steady: wgpu::ComputePipeline,
    bg_stats: wgpu::BindGroup,
    bg_luma: wgpu::BindGroup,
    bg_saturation: wgpu::BindGroup,
    bg_steady: wgpu::BindGroup,
    uniform: wgpu::Buffer,
    frame: wgpu::Buffer,
    output: wgpu::Texture,
}

impl HolomovementProjectionGpu {
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        source_view: &wgpu::TextureView,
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
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("dzog holomovement texture projection"),
            source: wgpu::ShaderSource::Wgsl(include_str!("holomovement_texture_projection.wgsl").into()),
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("dzog holomovement texture projection layout"),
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
                wgpu::BindGroupLayoutEntry {
                    binding: 5,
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
            label: Some("dzog holomovement texture projection pipeline layout"),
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
        let pass_stats = pipeline("dzog texture projection stats", "stats_partial");
        let pass_reduce_stats = pipeline("dzog texture projection reduce stats", "stats_reduce");
        let pass_transform_luma = pipeline("dzog texture projection transform luma", "transform_luma");
        let pass_reduce_sat = pipeline("dzog texture projection reduce sat", "reduce_sat");
        let pass_saturation = pipeline("dzog texture projection saturation", "apply_saturation");
        let pass_steady = pipeline("dzog texture projection steady", "transform_steady");
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog holomovement texture projection params"),
            size: std::mem::size_of::<ParamsGpu>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mk_storage = |label: &str, size: u64| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::COPY_SRC,
                mapped_at_creation: false,
            })
        };
        let stats_partials = mk_storage(
            "dzog texture projection stats partials",
            u64::from(wg_count.max(1)) * 16,
        );
        let sat_partials = mk_storage(
            "dzog texture projection sat partials",
            u64::from(wg_count.max(1)) * 16,
        );
        let frame = mk_storage("dzog texture projection frame", 16);
        let state = mk_storage("dzog texture projection state", 16);
        queue.write_buffer(&state, 0, &[0u8; 16]);
        let descriptor = |label: &'static str, usage: wgpu::TextureUsages| -> wgpu::TextureDescriptor<'static> {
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
        let luma = device.create_texture(&descriptor(
            "dzog texture projection luma",
            wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
        ));
        let output = device.create_texture(&descriptor(
            "dzog texture projection output",
            wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::COPY_SRC,
        ));
        let luma_view = luma.create_view(&wgpu::TextureViewDescriptor::default());
        let output_view = output.create_view(&wgpu::TextureViewDescriptor::default());
        let make_bg = |label: &str,
                       src: &wgpu::TextureView,
                       dst: &wgpu::TextureView,
                       partials: &wgpu::Buffer| {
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
                        resource: wgpu::BindingResource::TextureView(src),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::TextureView(dst),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: partials.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 4,
                        resource: frame.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 5,
                        resource: state.as_entire_binding(),
                    },
                ],
            })
        };
        let bg_stats = make_bg(
            "dzog texture projection bg stats",
            source_view,
            &luma_view,
            &stats_partials,
        );
        let bg_luma = make_bg(
            "dzog texture projection bg luma",
            source_view,
            &luma_view,
            &sat_partials,
        );
        let bg_saturation = make_bg(
            "dzog texture projection bg saturation",
            &luma_view,
            &output_view,
            &sat_partials,
        );
        let bg_steady = make_bg(
            "dzog texture projection bg steady",
            source_view,
            &output_view,
            &stats_partials,
        );
        Ok(Self {
            width,
            height,
            wg_x,
            wg_y,
            pass_stats,
            pass_reduce_stats,
            pass_transform_luma,
            pass_reduce_sat,
            pass_saturation,
            pass_steady,
            bg_stats,
            bg_luma,
            bg_saturation,
            bg_steady,
            uniform,
            frame,
            output,
        })
    }

    pub fn output_texture(&self) -> &wgpu::Texture {
        &self.output
    }

    /// Buffer holding the projected frame's measured parameters: `[mean,
    /// new_mean, contrast, 0]`. The unprojected central luma mean is available
    /// without an extra sync so the exposure closure sees the carrier before
    /// the display projection.
    pub fn stats_buffer(&self) -> &wgpu::Buffer {
        &self.frame
    }

    #[allow(clippy::too_many_arguments)]
    pub fn apply(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        target_luma: f32,
        target_contrast: f32,
        strength: f32,
        target_saturation: f32,
        saturation_strength: f32,
        reset_reference: bool,
    ) -> Result<(), String> {
        let width = self.width;
        let height = self.height;
        let crop_x0 = (width as f32 * 0.10).floor() as u32;
        let crop_x1 = (width as f32 * 0.90).ceil().min(width as f32) as u32;
        let crop_y0 = (height as f32 * 0.08).floor() as u32;
        let crop_y1 = (height as f32 * 0.70).ceil().min(height as f32) as u32;
        let params = ParamsGpu {
            width,
            height,
            crop_x0,
            crop_y0,
            crop_x1,
            crop_y1,
            wg_count: self.wg_x * self.wg_y,
            reset_reference: u32::from(reset_reference),
            target_luma,
            target_contrast,
            strength,
            target_saturation,
            saturation_strength,
            ..ParamsGpu::default()
        };
        queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&params));
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("dzog holomovement texture projection encode"),
        });
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("dzog texture projection stats pass"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.pass_stats);
            pass.set_bind_group(0, &self.bg_stats, &[]);
            pass.dispatch_workgroups(self.wg_x, self.wg_y, 1);
        }
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("dzog texture projection reduce stats pass"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.pass_reduce_stats);
            pass.set_bind_group(0, &self.bg_stats, &[]);
            pass.dispatch_workgroups(1, 1, 1);
        }
        if reset_reference {
            {
                let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                    label: Some("dzog texture projection luma pass"),
                    timestamp_writes: None,
                });
                pass.set_pipeline(&self.pass_transform_luma);
                pass.set_bind_group(0, &self.bg_luma, &[]);
                pass.dispatch_workgroups(self.wg_x, self.wg_y, 1);
            }
            {
                let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                    label: Some("dzog texture projection reduce sat pass"),
                    timestamp_writes: None,
                });
                pass.set_pipeline(&self.pass_reduce_sat);
                pass.set_bind_group(0, &self.bg_luma, &[]);
                pass.dispatch_workgroups(1, 1, 1);
            }
            {
                let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                    label: Some("dzog texture projection saturation pass"),
                    timestamp_writes: None,
                });
                pass.set_pipeline(&self.pass_saturation);
                pass.set_bind_group(0, &self.bg_saturation, &[]);
                pass.dispatch_workgroups(self.wg_x, self.wg_y, 1);
            }
        } else {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("dzog texture projection steady pass"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.pass_steady);
            pass.set_bind_group(0, &self.bg_steady, &[]);
            pass.dispatch_workgroups(self.wg_x, self.wg_y, 1);
        }
        queue.submit(Some(encoder.finish()));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn texture_projection_shader_parses_and_validates() {
        let module =
            naga::front::wgsl::parse_str(include_str!("holomovement_texture_projection.wgsl"))
                .expect("holomovement texture projection wgsl parses");
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .expect("holomovement texture projection wgsl validates");
    }
}
