//! HM5 core GPU visibility/radiance/material transport pass.

use bytemuck::{Pod, Zeroable};

use crate::holomovement_atlas::CoreAtlasGpu;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
struct TransportParamsGpu {
    region_count: u32,
    channel_count: u32,
    contact_count: u32,
    pad0: u32,
    diffusivity: f32,
    pad1: f32,
    pad2: f32,
    pad3: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CoreTransportGpuResult {
    pub visibility_mass: f32,
    pub luma_mean: f32,
    pub luma_contrast: f32,
    pub saturation: f32,
    pub material_luma: f32,
    pub classical_residual: f32,
    pub regions: Vec<[f32; 5]>,
}

pub struct CoreTransportGpu {
    layout: wgpu::BindGroupLayout,
    pipeline: wgpu::ComputePipeline,
}

impl CoreTransportGpu {
    pub fn new(device: &wgpu::Device) -> Self {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("dzog core surface transport"),
            source: wgpu::ShaderSource::Wgsl(include_str!("core_transport.wgsl").into()),
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("dzog core surface transport layout"),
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
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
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
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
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
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 7,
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
            label: Some("dzog core surface transport pipeline layout"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("dzog core surface transport pipeline"),
            layout: Some(&pipeline_layout),
            module: &module,
            entry_point: Some("transport"),
            compilation_options: Default::default(),
            cache: None,
        });
        Self { layout, pipeline }
    }

    pub fn project(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        atlas: &CoreAtlasGpu,
        diffusivity: f32,
    ) -> Result<CoreTransportGpuResult, String> {
        let region_count = atlas.header.region_count;
        if region_count == 0 || region_count > 64 {
            return Err(format!(
                "core transport supports 1..=64 regions, got {region_count}"
            ));
        }
        let params = TransportParamsGpu {
            region_count,
            channel_count: atlas.header.channel_count,
            contact_count: atlas.header.contact_count,
            diffusivity,
            ..TransportParamsGpu::default()
        };
        let params_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog core transport params"),
            size: std::mem::size_of::<TransportParamsGpu>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.write_buffer(&params_buffer, 0, bytemuck::bytes_of(&params));
        let output_values = 6 + region_count as usize * 5;
        let output_bytes = (output_values * 4) as u64;
        let output = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog core transport output"),
            size: output_bytes,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog core transport readback"),
            size: output_bytes,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("dzog core transport bind group"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: params_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: atlas.region_ids.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: atlas.region_meta.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: atlas.p_sets.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: atlas.contact_from.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: atlas.contact_to.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 6,
                    resource: atlas.contact_weight.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 7,
                    resource: output.as_entire_binding(),
                },
            ],
        });
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("dzog core transport encoder"),
        });
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("dzog core transport pass"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &bind_group, &[]);
            pass.dispatch_workgroups(1, 1, 1);
        }
        encoder.copy_buffer_to_buffer(&output, 0, &readback, 0, output_bytes);
        queue.submit(Some(encoder.finish()));
        let slice = readback.slice(..);
        let (sender, receiver) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |result| {
            let _ = sender.send(result);
        });
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|error| format!("core transport poll: {error}"))?;
        receiver
            .recv()
            .map_err(|error| format!("core transport map channel: {error}"))?
            .map_err(|error| format!("core transport map: {error}"))?;
        let mapped = slice
            .get_mapped_range()
            .map_err(|error| format!("core transport map range: {error}"))?;
        let floats: &[f32] = bytemuck::cast_slice(&mapped);
        if floats.len() < output_values {
            drop(mapped);
            readback.unmap();
            return Err("core transport readback too short".into());
        }
        let mut regions = Vec::with_capacity(region_count as usize);
        for index in 0..region_count as usize {
            let base = 6 + index * 5;
            regions.push([
                floats[base],
                floats[base + 1],
                floats[base + 2],
                floats[base + 3],
                floats[base + 4],
            ]);
        }
        let result = CoreTransportGpuResult {
            visibility_mass: floats[0],
            luma_mean: floats[1],
            luma_contrast: floats[2],
            saturation: floats[3],
            material_luma: floats[4],
            classical_residual: floats[5],
            regions,
        };
        drop(mapped);
        readback.unmap();
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::holomovement_atlas::{CoreAtlas, CoreAtlasGpu};
    use rheo_dzog::holomovement_bridge::{
        Complex, ContactMatrix, CoreSeed, CoreSurfaceTransport, ObservationOperator,
        OrderHierarchy, PSet, PreSpaceComplex, Provenance, RegionChart, RegionId,
        pre_space_display_observer,
    };

    fn headless_device() -> (wgpu::Device, wgpu::Queue) {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: None,
            force_fallback_adapter: false,
            apply_limit_buckets: false,
        }))
        .expect("gpu adapter");
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("core transport test"),
            required_features: wgpu::Features::empty(),
            required_limits: adapter.limits(),
            experimental_features: wgpu::ExperimentalFeatures::disabled(),
            memory_hints: wgpu::MemoryHints::Performance,
            trace: wgpu::Trace::Off,
        }))
        .expect("gpu device")
    }

    fn mini_seed() -> CoreSeed {
        let regions = vec![
            RegionChart {
                id: RegionId(0),
                scale: 0,
                rank: 2,
                measure: 1.0,
                boundary: Vec::new(),
                provenance: Provenance::Observed,
                uncertainty: 0.0,
            },
            RegionChart {
                id: RegionId(1),
                scale: 0,
                rank: 2,
                measure: 2.0,
                boundary: Vec::new(),
                provenance: Provenance::Inferred,
                uncertainty: 0.1,
            },
        ];
        let mut pset = PSet::new(11).unwrap();
        for (region, weight, light, sat) in [(0, 2.0, 0.2, 0.3), (1, 1.0, 0.8, 0.6)] {
            let mut values = vec![Complex::new(1.0, 0.0); 11];
            values[0] = Complex::new(weight, 0.0);
            values[3] = Complex::new(light, 0.0);
            values[4] = Complex::new(0.1, 0.0);
            values[9] = Complex::new(0.5, 0.0);
            values[10] = Complex::new(sat, 0.0);
            pset.set(RegionId(region), values).unwrap();
        }
        let mut contact = ContactMatrix::new();
        contact.set(RegionId(0), RegionId(1), Complex::new(0.4, 0.2)).unwrap();
        contact.set(RegionId(1), RegionId(0), Complex::new(0.4, -0.2)).unwrap();
        let orders = vec![OrderHierarchy::from_samples(&[0.0, 1.0, 2.0], 2).unwrap()];
        let pre = PreSpaceComplex::new(regions, pset, contact, orders).unwrap();
        let observation = ObservationOperator::new(
            1,
            0,
            vec![(RegionId(0), Complex::new(2.0, 0.0)), (RegionId(1), Complex::ONE)],
            1.0,
            Provenance::Observed,
        )
        .unwrap();
        CoreSeed::new(pre, vec![observation], None, None).unwrap()
    }

    #[test]
    fn gpu_core_surface_transport_matches_core_cpu_reference() {
        let seed = mini_seed();
        let atlas = CoreAtlas::from_seed(&seed).unwrap();
        let (device, queue) = headless_device();
        let atlas_gpu = CoreAtlasGpu::upload(&device, &queue, &atlas).unwrap();
        let transport = CoreTransportGpu::new(&device);
        let gpu = transport.project(&device, &queue, &atlas_gpu, 0.35).unwrap();
        let observer = pre_space_display_observer(&seed.pre_space).unwrap();
        let cpu = CoreSurfaceTransport::project(&seed.pre_space, &observer, 0.35).unwrap();
        assert!((gpu.visibility_mass as f64 - cpu.visibility_mass).abs() < 1.0e-4);
        assert!((gpu.luma_mean as f64 - cpu.luma_mean).abs() < 1.0e-4);
        assert!((gpu.luma_contrast as f64 - cpu.luma_contrast).abs() < 1.0e-4);
        assert!((gpu.saturation as f64 - cpu.saturation).abs() < 1.0e-4);
        assert!((gpu.material_luma as f64 - cpu.material_luma).abs() < 1.0e-4);
        assert!((gpu.classical_residual as f64 - cpu.classical_residual).abs() < 1.0e-4);
        assert_eq!(gpu.regions.len(), cpu.regions.len());
        for (g, c) in gpu.regions.iter().zip(&cpu.regions) {
            assert!((g[0] as f64 - c.visibility).abs() < 1.0e-4);
            assert!((g[1] as f64 - c.radiance).abs() < 1.0e-4);
            assert!((g[2] as f64 - c.material_luma).abs() < 1.0e-4);
            assert!((g[3] as f64 - c.saturation).abs() < 1.0e-4);
            assert!((g[4] as f64 - c.contact_support).abs() < 1.0e-4);
        }
    }
}
