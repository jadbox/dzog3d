//! GPU sheet-topology derivation (v3 P4): the connectivity record —
//! components, per-sample labels, per-component held and key — derived on
//! the GPU from the link/clamp arrays instead of on the CPU.
//!
//! The union pass runs the CPU union-find sequentially in link order (the
//! parent array is order-dependent state); labelling, held, and key are
//! parallel exact reductions. Proven bit-identical to
//! `rheo_dzog::shell::Shell::connectivity` by the tests below; wiring into
//! `cloth_gpu_inputs` follows the same prototype→wire path as expansion
//! and refit did.

use wgpu::util::DeviceExt;

pub const TOPOLOGY_SHADER: &str = include_str!("topology.wgsl");

/// Encoded link upload: `[a, b, kind disc (structural 0, shear 1, bending
/// 2), failed01]`, in the shell's link order.
pub fn upload_links(device: &wgpu::Device, links: &[[u32; 4]]) -> wgpu::Buffer {
    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("topology links"),
        contents: bytemuck::cast_slice(links),
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
    })
}

/// Upload a u32 array (clamps as 0/1, scratch initialisers).
pub fn upload_u32s(device: &wgpu::Device, values: &[u32], label: &str) -> wgpu::Buffer {
    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some(label),
        contents: bytemuck::cast_slice(values),
        usage: wgpu::BufferUsages::STORAGE
            | wgpu::BufferUsages::COPY_DST
            | wgpu::BufferUsages::COPY_SRC,
    })
}

/// Zero-filled storage for `count` u32s (parent/roots/labels scratch).
pub fn zero_u32s(device: &wgpu::Device, count: usize, label: &str) -> wgpu::Buffer {
    upload_u32s(device, &vec![0u32; count], label)
}

/// `u32::MAX`-filled storage (label_of_root / keys initial state).
pub fn max_u32s(device: &wgpu::Device, count: usize, label: &str) -> wgpu::Buffer {
    upload_u32s(device, &vec![u32::MAX; count], label)
}

fn entry(binding: u32, read_only: bool) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::COMPUTE,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only },
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

/// Connectivity-derivation pipelines over the one topology bind layout.
pub struct ClothTopology {
    layout: wgpu::BindGroupLayout,
    union: wgpu::ComputePipeline,
    roots: wgpu::ComputePipeline,
    root_labels: wgpu::ComputePipeline,
    labels: wgpu::ComputePipeline,
    held_keys: wgpu::ComputePipeline,
    params: wgpu::Buffer,
    params2: wgpu::Buffer,
}

impl ClothTopology {
    pub fn new(device: &wgpu::Device) -> Self {
        let uniform = |binding: u32| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("cloth topology layout"),
            entries: &[
                entry(0, true),
                entry(1, false),
                entry(2, false),
                entry(3, false),
                entry(4, false),
                entry(5, false),
                entry(6, false),
                entry(7, true),
                uniform(8),
                uniform(9),
            ],
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("cloth topology shader"),
            source: wgpu::ShaderSource::Wgsl(TOPOLOGY_SHADER.into()),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("cloth topology pipeline layout"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let make = |name: &str, entry_point: &str| {
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(name),
                layout: Some(&pipeline_layout),
                module: &module,
                entry_point: Some(entry_point),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        let make_uniform = |label: &str| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: 16,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        Self {
            layout,
            union: make("topo union", "topo_union"),
            roots: make("topo roots", "topo_roots"),
            root_labels: make("topo root labels", "topo_root_labels"),
            labels: make("topo labels", "topo_labels"),
            held_keys: make("topo held keys", "topo_held_keys"),
            params: make_uniform("topology params"),
            params2: make_uniform("topology params2"),
        }
    }

    /// Derive labels/held/keys into the supplied buffers (each sized at
    /// least `samples`): `links` is `[a, b, kind, failed]` per link,
    /// `clamped` is 0/1 per sample, `boundary_disc` is 0 rigid / 1 membrane.
    #[allow(clippy::too_many_arguments)]
    pub fn dispatch_connectivity(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        links: &wgpu::Buffer,
        clamped: &wgpu::Buffer,
        parent: &wgpu::Buffer,
        roots: &wgpu::Buffer,
        labels: &wgpu::Buffer,
        label_of_root: &wgpu::Buffer,
        held: &wgpu::Buffer,
        keys: &wgpu::Buffer,
        samples: u32,
        link_count: u32,
        cols: u32,
        rows: u32,
        boundary_disc: u32,
    ) {
        queue.write_buffer(
            &self.params,
            0,
            bytemuck::cast_slice(&[samples, link_count, cols, rows]),
        );
        queue.write_buffer(
            &self.params2,
            0,
            bytemuck::cast_slice(&[boundary_disc, 0u32, 0, 0]),
        );
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("cloth topology bind"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: links.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: parent.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: roots.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: labels.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: label_of_root.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: held.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 6,
                    resource: keys.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 7,
                    resource: clamped.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 8,
                    resource: self.params.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 9,
                    resource: self.params2.as_entire_binding(),
                },
            ],
        });
        let groups = samples.div_ceil(64);
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("cloth topology"),
        });
        for (pipeline, workgroups) in [
            (&self.union, 1),
            (&self.roots, groups),
            (&self.root_labels, groups),
            (&self.labels, groups),
            (&self.held_keys, groups),
        ] {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("cloth topology pass"),
                timestamp_writes: None,
            });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &bind, &[]);
            pass.dispatch_workgroups(workgroups, 1, 1);
        }
        queue.submit(Some(encoder.finish()));
    }
}

pub const DENSITY_SHADER: &str = include_str!("density.wgsl");

/// GPU density-trace prototype (Phase 9.1c): marches a coherence-density
/// grid and emits the coverage mask. Parity vs the CPU splat projection
/// is exact by construction (max reduction); the shell-side silhouette
/// IoU vs triangles is proven in `rheo-dzog`'s density test.
pub struct DensityTrace {
    layout: wgpu::BindGroupLayout,
    pipeline: wgpu::ComputePipeline,
    params: wgpu::Buffer,
}

impl DensityTrace {
    pub fn new(device: &wgpu::Device) -> Self {
        let entry = |binding: u32, read_only: bool| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage { read_only },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("density trace layout"),
            entries: &[
                entry(0, true),
                entry(1, false),
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                entry(3, true),
                entry(4, false),
                entry(5, true),
                entry(6, false),
            ],
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("density trace shader"),
            source: wgpu::ShaderSource::Wgsl(DENSITY_SHADER.into()),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("density trace pipeline layout"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("density trace pipeline"),
            layout: Some(&pipeline_layout),
            module: &module,
            entry_point: Some("density_trace"),
            compilation_options: Default::default(),
            cache: None,
        });
        let params = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("density trace params"),
            size: 32,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            layout,
            pipeline,
            params,
        }
    }

    /// March `grid` (nx*ny*nz f32, x-fastest) into `mask` (nx*ny u32):
    /// 1 where the ray-max density exceeds `thresh`; `normals` (nx*ny
    /// vec4) receives the normalized weighted normal at the densest cell
    /// along the ray (w = that cell's density), zero where uncovered.
    #[allow(clippy::too_many_arguments)]
    pub fn dispatch(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        grid: &wgpu::Buffer,
        mask: &wgpu::Buffer,
        grid_n: &wgpu::Buffer,
        normals: &wgpu::Buffer,
        grid_uv: &wgpu::Buffer,
        uvform: &wgpu::Buffer,
        dims: [u32; 3],
        thresh: f32,
    ) {
        queue.write_buffer(
            &self.params,
            0,
            bytemuck::cast_slice(&[dims[0], dims[1], dims[2], 0u32]),
        );
        queue.write_buffer(
            &self.params,
            16,
            bytemuck::cast_slice(&[thresh, 0.0f32, 0.0, 0.0]),
        );
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("density trace bind"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: grid.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: mask.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: self.params.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: grid_n.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: normals.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: grid_uv.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 6,
                    resource: uvform.as_entire_binding(),
                },
            ],
        });
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("density trace"),
        });
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("density trace"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &bind, &[]);
            pass.dispatch_workgroups(dims[0].div_ceil(8), dims[1].div_ceil(8), 1);
        }
        queue.submit(Some(encoder.finish()));
    }
}

pub const DENSITY_MARCH_SHADER: &str = include_str!("density_march.wgsl");

/// Perspective density march (field-native carrier): front-to-back
/// compositing of a world-space (linear rgb, density) cell grid along
/// camera rays. See density_march.wgsl for the param layout (144 B).
pub struct DensityMarch {
    pipeline: wgpu::ComputePipeline,
    layout: wgpu::BindGroupLayout,
    params: wgpu::Buffer,
}

impl DensityMarch {
    pub fn new(device: &wgpu::Device) -> Self {
        let entry = |binding: u32, read_only: bool| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage { read_only },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("density march layout"),
            entries: &[
                entry(0, true),
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::StorageTexture {
                        access: wgpu::StorageTextureAccess::WriteOnly,
                        format: wgpu::TextureFormat::Rgba16Float,
                        view_dimension: wgpu::TextureViewDimension::D2,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                entry(3, true),
            ],
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("density march shader"),
            source: wgpu::ShaderSource::Wgsl(DENSITY_MARCH_SHADER.into()),
        });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("density march pipeline layout"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("density march pipeline"),
            layout: Some(&pl),
            module: &module,
            entry_point: Some("density_march"),
            compilation_options: Default::default(),
            cache: None,
        });
        let params = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("density march params"),
            size: 144,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            pipeline,
            layout,
            params,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn dispatch(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        cells: &wgpu::Buffer,
        cells_hi: &wgpu::Buffer,
        split_z: u32,
        out_img: &wgpu::TextureView,
        cam_pos: [f32; 3],
        cam_right: [f32; 3],
        cam_up: [f32; 3],
        cam_fwd: [f32; 3],
        grid_lo: [f32; 3],
        grid_dims: [u32; 3],
        voxel: f32,
        gain: f32,
        tan_half_fov: f32,
        aspect: f32,
        bg: [f32; 3],
        img_w: u32,
        img_h: u32,
    ) {
        let mut p = [0.0f32; 36];
        let put3 = |p: &mut [f32; 36], off: usize, v: [f32; 3]| {
            p[off] = v[0];
            p[off + 1] = v[1];
            p[off + 2] = v[2];
        };
        put3(&mut p, 0, cam_pos);
        put3(&mut p, 4, cam_right);
        put3(&mut p, 8, cam_up);
        put3(&mut p, 12, cam_fwd);
        put3(&mut p, 16, grid_lo);
        p[20] = f32::from_bits(grid_dims[0]);
        p[21] = f32::from_bits(grid_dims[1]);
        p[22] = f32::from_bits(grid_dims[2]);
        p[23] = f32::from_bits(split_z);
        p[24] = voxel;
        p[25] = gain;
        p[26] = tan_half_fov;
        p[27] = aspect;
        put3(&mut p, 28, bg);
        p[32] = f32::from_bits(img_w);
        p[33] = f32::from_bits(img_h);
        queue.write_buffer(&self.params, 0, bytemuck::cast_slice(&p));
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("density march bind"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: cells.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(out_img),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: self.params.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: cells_hi.as_entire_binding(),
                },
            ],
        });
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("density march"),
        });
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("density march"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &bind, &[]);
            pass.dispatch_workgroups(img_w.div_ceil(8), img_h.div_ceil(8), 1);
        }
        queue.submit(Some(encoder.finish()));
    }
}

/// Upload a density grid (f32 cells, x-fastest) for `DensityTrace`.
pub fn upload_density_grid(device: &wgpu::Device, grid: &[f32]) -> wgpu::Buffer {
    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("density grid"),
        contents: bytemuck::cast_slice(grid),
        usage: wgpu::BufferUsages::STORAGE
            | wgpu::BufferUsages::COPY_DST
            | wgpu::BufferUsages::COPY_SRC,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use rheo_dzog::shell::{Boundary, Shell};

    fn headless() -> (wgpu::Device, wgpu::Queue) {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: None,
            force_fallback_adapter: false,
            apply_limit_buckets: false,
        }))
        .expect("adapter");
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("topology test"),
            required_features: wgpu::Features::empty(),
            required_limits: adapter.limits(),
            experimental_features: wgpu::ExperimentalFeatures::disabled(),
            memory_hints: wgpu::MemoryHints::Performance,
            trace: wgpu::Trace::Off,
        }))
        .expect("device")
    }

    fn read_u32s(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        buffer: &wgpu::Buffer,
        count: usize,
    ) -> Vec<u32> {
        let staging = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("topology readback"),
            size: (count * 4) as u64,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("topology readback"),
        });
        encoder.copy_buffer_to_buffer(buffer, 0, &staging, 0, (count * 4) as u64);
        queue.submit(Some(encoder.finish()));
        staging.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        device.poll(wgpu::PollType::wait_indefinitely()).expect("poll");
        let out = {
            let mapped = staging.slice(..).get_mapped_range().expect("map");
            bytemuck::cast_slice::<u8, u32>(&mapped).to_vec()
        };
        staging.unmap();
        out
    }

    /// GPU connectivity for `shell` must equal the CPU record field for
    /// field: labels, held, and per-component keys (lowest sample).
    fn assert_matches_cpu(device: &wgpu::Device, queue: &wgpu::Queue, shell: &Shell) {
        let samples = shell.positions.len();
        let links: Vec<[u32; 4]> = shell
            .links
            .iter()
            .map(|link| {
                [
                    link.a as u32,
                    link.b as u32,
                    match link.kind {
                        rheo_dzog::shell::LinkKind::Structural => 0,
                        rheo_dzog::shell::LinkKind::Shear => 1,
                        rheo_dzog::shell::LinkKind::Bending => 2,
                    },
                    link.failed as u32,
                ]
            })
            .collect();
        let clamped: Vec<u32> = shell.clamped.iter().map(|c| *c as u32).collect();
        let topology = ClothTopology::new(device);
        let links_buf = upload_links(device, &links);
        let clamped_buf = upload_u32s(device, &clamped, "topology clamped");
        let parent = zero_u32s(device, samples, "topology parent");
        let roots = zero_u32s(device, samples, "topology roots");
        let labels = zero_u32s(device, samples, "topology labels");
        let label_of_root = max_u32s(device, samples, "topology label_of_root");
        let held = zero_u32s(device, samples, "topology held");
        let keys = max_u32s(device, samples, "topology keys");
        topology.dispatch_connectivity(
            device,
            queue,
            &links_buf,
            &clamped_buf,
            &parent,
            &roots,
            &labels,
            &label_of_root,
            &held,
            &keys,
            samples as u32,
            links.len() as u32,
            shell.cols as u32,
            shell.rows as u32,
            match shell.boundary {
                Boundary::Rigid => 0,
                Boundary::Membrane => 1,
            },
        );
        let cpu = shell.connectivity();
        let components = cpu.components.len();
        let gpu_labels = read_u32s(device, queue, &labels, samples);
        assert_eq!(gpu_labels.len(), cpu.labels.len());
        for (i, (g, c)) in gpu_labels.iter().zip(&cpu.labels).enumerate() {
            assert_eq!(*g as usize, *c, "label of sample {i}");
        }
        let gpu_held = read_u32s(device, queue, &held, components);
        for (i, (g, c)) in gpu_held.iter().zip(&cpu.held).enumerate() {
            assert_eq!(*g, *c as u32, "held[{i}]");
        }
        let gpu_keys = read_u32s(device, queue, &keys, components);
        for (i, (g, component)) in gpu_keys.iter().zip(&cpu.components).enumerate() {
            assert_eq!(
                *g as usize,
                component.iter().copied().min().unwrap_or(0),
                "key[{i}]"
            );
        }
        println!(
            "topology parity: {samples} samples, {components} components, gpu==cpu"
        );
    }

    fn cut_row(shell: &mut Shell, cut_row: usize) {
        let cols = shell.cols;
        for link in &mut shell.links {
            let (low, high) = (link.a.min(link.b), link.a.max(link.b));
            if low / cols < cut_row && high / cols >= cut_row {
                link.failed = true;
            }
        }
    }

    #[test]
    fn gpu_connectivity_matches_cpu_intact_cut_and_released() {
        let _gpu = crate::test_lock::gpu();
        let (device, queue) = headless();
        let mut shell = Shell::hanging_rect(
            rheo_dzog::material::MaterialSection::default(),
            [12, 10],
            [1.0, 0.8],
        );
        // Intact membrane: one held component.
        assert_matches_cpu(&device, &queue, &shell);
        // Cut across: two components, the lower unheld.
        cut_row(&mut shell, 5);
        assert_matches_cpu(&device, &queue, &shell);
        // Released clamps: still two components, none held.
        shell.clamped.fill(false);
        assert_matches_cpu(&device, &queue, &shell);
        // Healed cut with clamps restored returns to one held component.
        for link in &mut shell.links {
            link.failed = false;
        }
        let rows = shell.rows;
        let cols = shell.cols;
        for index in 0..shell.clamped.len() {
            shell.clamped[index] = index / cols + 1 == rows;
        }
        assert_matches_cpu(&device, &queue, &shell);
    }

    #[test]
    fn gpu_connectivity_matches_cpu_rigid_slab() {
        let _gpu = crate::test_lock::gpu();
        let (device, queue) = headless();
        let mut shell = Shell::slab(
            rheo_dzog::material::MaterialSection::default(),
            [9, 7],
            [0.8, 0.6],
            0.02,
        );
        assert_matches_cpu(&device, &queue, &shell);
        // A rigid cut: both halves touch the frame, so both are held.
        cut_row(&mut shell, 3);
        let cpu = shell.connectivity();
        assert_eq!(cpu.components.len(), 2);
        assert!(cpu.held.iter().all(|held| *held));
        assert_matches_cpu(&device, &queue, &shell);
    }

    /// The prepare-wiring question, measured at demo-cloth scale
    /// (48x42 samples): if GPU derivation + synchronous readback +
    /// host regroup does not beat the CPU derivation on a topology
    /// change, the cached CPU read stays the product path — prepare
    /// partitioning is host-side by construction, so labels must come
    /// back across the bus either way.
    #[test]
    fn gpu_connectivity_readback_cost_vs_cpu() {
        let _gpu = crate::test_lock::gpu();
        let (device, queue) = headless();
        let mut shell = Shell::hanging_rect(
            rheo_dzog::material::MaterialSection::default(),
            [48, 42],
            [3.5, 3.0],
        );
        cut_row(&mut shell, 21);
        let samples = shell.positions.len();
        let links: Vec<[u32; 4]> = shell
            .links
            .iter()
            .map(|link| {
                [
                    link.a as u32,
                    link.b as u32,
                    match link.kind {
                        rheo_dzog::shell::LinkKind::Structural => 0,
                        rheo_dzog::shell::LinkKind::Shear => 1,
                        rheo_dzog::shell::LinkKind::Bending => 2,
                    },
                    link.failed as u32,
                ]
            })
            .collect();
        let clamped: Vec<u32> = shell.clamped.iter().map(|c| *c as u32).collect();
        let topology = ClothTopology::new(&device);
        let links_buf = upload_links(&device, &links);
        let clamped_buf = upload_u32s(&device, &clamped, "topology clamped");
        let parent = zero_u32s(&device, samples, "topology parent");
        let roots = zero_u32s(&device, samples, "topology roots");
        let labels = zero_u32s(&device, samples, "topology labels");
        let label_of_root = max_u32s(&device, samples, "topology label_of_root");
        let held = zero_u32s(&device, samples, "topology held");
        let keys = max_u32s(&device, samples, "topology keys");
        let dispatch = |device: &wgpu::Device, queue: &wgpu::Queue| {
            topology.dispatch_connectivity(
                device,
                queue,
                &links_buf,
                &clamped_buf,
                &parent,
                &roots,
                &labels,
                &label_of_root,
                &held,
                &keys,
                samples as u32,
                links.len() as u32,
                shell.cols as u32,
                shell.rows as u32,
                1,
            );
        };
        dispatch(&device, &queue);
        device.poll(wgpu::PollType::wait_indefinitely()).expect("warmup");

        let reps = 200u32;
        // CPU derivation on a cache miss: toggle one link per rep so the
        // topology key changes every time (the prepare topology-change cost).
        let probe = shell
            .links
            .iter()
            .position(|link| link.kind == rheo_dzog::shell::LinkKind::Structural)
            .expect("structural link");
        let cpu_start = std::time::Instant::now();
        for rep in 0..reps {
            shell.links[probe].failed = rep % 2 == 0;
            std::hint::black_box(shell.connectivity());
        }
        let cpu_ms = cpu_start.elapsed().as_secs_f64() * 1000.0 / f64::from(reps);
        // CPU cache hit: same topology, the clone the product path pays.
        let hit_start = std::time::Instant::now();
        for _ in 0..reps {
            std::hint::black_box(shell.connectivity());
        }
        let hit_ms = hit_start.elapsed().as_secs_f64() * 1000.0 / f64::from(reps);
        // GPU dispatch only (queue saturated, one poll at the end).
        for _ in 0..8 {
            dispatch(&device, &queue);
        }
        device.poll(wgpu::PollType::wait_indefinitely()).expect("warmup");
        let gpu_start = std::time::Instant::now();
        for _ in 0..reps {
            dispatch(&device, &queue);
        }
        device.poll(wgpu::PollType::wait_indefinitely()).expect("poll");
        let gpu_ms = gpu_start.elapsed().as_secs_f64() * 1000.0 / f64::from(reps);
        // GPU + synchronous readback of labels (the prepare-relevant cost:
        // partitioning reads labels/held on the host).
        let rb_start = std::time::Instant::now();
        for _ in 0..reps {
            dispatch(&device, &queue);
            std::hint::black_box(read_u32s(&device, &queue, &labels, samples));
        }
        let rb_ms = rb_start.elapsed().as_secs_f64() * 1000.0 / f64::from(reps);
        // Host regroup: components rebuilt from labels (what prepare would
        // pay to turn GPU labels back into the Connectivity record).
        let gpu_labels = read_u32s(&device, &queue, &labels, samples);
        let regroup_start = std::time::Instant::now();
        for _ in 0..reps {
            let mut groups: std::collections::BTreeMap<u32, Vec<usize>> =
                std::collections::BTreeMap::new();
            for (sample, label) in gpu_labels.iter().enumerate() {
                groups.entry(*label).or_default().push(sample);
            }
            std::hint::black_box(groups);
        }
        let regroup_ms = regroup_start.elapsed().as_secs_f64() * 1000.0 / f64::from(reps);
        println!(
            "connectivity cost @48x42 ({samples} samples, {} links): cpu-miss {cpu_ms:.3} ms, cpu-hit {hit_ms:.3} ms, gpu-dispatch {gpu_ms:.3} ms, gpu+readback {rb_ms:.3} ms, regroup {regroup_ms:.3} ms",
            links.len()
        );
    }

    /// Phase 9.1c prototype: GPU density trace over a coherence grid torn
    /// from a cut shell. The mask must equal the CPU splat projection
    /// exactly (max reduction is exact); dispatch cost is printed for the
    /// wiring decision (density trace vs expansion+refit record path).
    #[test]
    fn gpu_density_trace_matches_cpu_splat() {
        let _gpu = crate::test_lock::gpu();
        let (device, queue) = headless();
        let mut shell = Shell::hanging_rect(
            rheo_dzog::material::MaterialSection::default(),
            [24, 20],
            [3.0, 2.5],
        );
        for p in &mut shell.positions {
            p[2] = 0.1 * (p[0] * 2.0).sin();
        }
        let cols = shell.cols;
        for link in &mut shell.links {
            let (low, high) = (link.a.min(link.b), link.a.max(link.b));
            if low / cols < 12 && high / cols >= 12 {
                link.failed = true;
            }
        }
        let rho = shell.coherence(&shell.clamped_anchors());
        let (nx, ny, nz) = (48usize, 40usize, 8usize);
        let (min, cell) = ([0.0f32, 0.0, -0.3], [3.0 / nx as f32, 2.5 / ny as f32, 0.6 / nz as f32]);
        let mut grid = vec![0.0f32; nx * ny * nz];
        let mut grid_n = vec![[0.0f32; 4]; nx * ny * nz];
        let mut grid_uv = vec![[0.0f32; 4]; nx * ny * nz];
        let strain_form = shell.strain_form();
        let rest_lo = [
            shell.rest.iter().map(|q| q[0]).fold(f32::INFINITY, f32::min),
            shell.rest.iter().map(|q| q[1]).fold(f32::INFINITY, f32::min),
        ];
        let rest_span = [
            shell.rest.iter().map(|q| q[0]).fold(f32::NEG_INFINITY, f32::max) - rest_lo[0],
            shell.rest.iter().map(|q| q[1]).fold(f32::NEG_INFINITY, f32::max) - rest_lo[1],
        ];
        let sample_normal = |index: usize| -> [f32; 3] {
            let rows = shell.rows;
            let row = index / cols;
            let col = index % cols;
            let left = shell.positions[row * cols + col.saturating_sub(1)];
            let right = shell.positions[row * cols + (col + 1).min(cols - 1)];
            let down = shell.positions[row.saturating_sub(1) * cols + col];
            let up = shell.positions[(row + 1).min(rows - 1) * cols + col];
            let dx = [right[0] - left[0], right[1] - left[1], right[2] - left[2]];
            let dy = [up[0] - down[0], up[1] - down[1], up[2] - down[2]];
            let n = [
                dy[1] * dx[2] - dy[2] * dx[1],
                dy[2] * dx[0] - dy[0] * dx[2],
                dy[0] * dx[1] - dy[1] * dx[0],
            ];
            let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1.0e-12);
            [n[0] / len, n[1] / len, n[2] / len]
        };
        for (index, value) in rho.iter().enumerate() {
            if *value <= 0.0 {
                continue;
            }
            let p = shell.positions[index];
            let sn = sample_normal(index);
            let cell_of = |axis: usize| ((p[axis] - min[axis]) / cell[axis]).floor() as i32;
            let (cx, cy, cz) = (cell_of(0), cell_of(1), cell_of(2));
            for dz in -1..=1 {
                for dy in -1..=1 {
                    for dx in -1..=1 {
                        let (qx, qy, qz) = (cx + dx, cy + dy, cz + dz);
                        if qx >= 0 && qy >= 0 && qz >= 0 && (qx as usize) < nx && (qy as usize) < ny && (qz as usize) < nz {
                            let idx = qx as usize + nx * (qy as usize + ny * qz as usize);
                            grid[idx] = grid[idx].max(*value);
                            for axis in 0..3 {
                                grid_n[idx][axis] += sn[axis] * value;
                            }
                            grid_n[idx][3] += value;
                            grid_uv[idx][0] += (shell.rest[index][0] - rest_lo[0]) / rest_span[0] * value;
                            grid_uv[idx][1] += (shell.rest[index][1] - rest_lo[1]) / rest_span[1] * value;
                            grid_uv[idx][2] += strain_form[index][0] * value;
                            grid_uv[idx][3] += strain_form[index][1] * value;
                        }
                    }
                }
            }
        }
        let cpu_mask: Vec<u32> = (0..nx * ny)
            .map(|xy| {
                let best = (0..nz).map(|z| grid[xy + nx * ny * z]).fold(0.0f32, f32::max);
                u32::from(best > 0.5)
            })
            .collect();
        let trace = DensityTrace::new(&device);
        let grid_buf = upload_density_grid(&device, &grid);
        let mask_buf = {
            let zeros = vec![0u32; nx * ny];
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("density mask"),
                contents: bytemuck::cast_slice(&zeros),
                usage: wgpu::BufferUsages::STORAGE
                    | wgpu::BufferUsages::COPY_DST
                    | wgpu::BufferUsages::COPY_SRC,
            })
        };
        let grid_n_buf = upload_density_grid(&device, bytemuck::cast_slice(&grid_n));
        let normals_buf = {
            let zeros = vec![[0.0f32; 4]; nx * ny];
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("density normals"),
                contents: bytemuck::cast_slice(&zeros),
                usage: wgpu::BufferUsages::STORAGE
                    | wgpu::BufferUsages::COPY_DST
                    | wgpu::BufferUsages::COPY_SRC,
            })
        };
        let grid_uv_flat: Vec<f32> = grid_uv.iter().flatten().copied().collect();
        let grid_uv_buf = upload_density_grid(&device, &grid_uv_flat);
        let uvform_buf = {
            let zeros = vec![[0.0f32; 4]; nx * ny];
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("density uvform"),
                contents: bytemuck::cast_slice(&zeros),
                usage: wgpu::BufferUsages::STORAGE
                    | wgpu::BufferUsages::COPY_DST
                    | wgpu::BufferUsages::COPY_SRC,
            })
        };
        let dims3 = [nx as u32, ny as u32, nz as u32];
        trace.dispatch(&device, &queue, &grid_buf, &mask_buf, &grid_n_buf, &normals_buf, &grid_uv_buf, &uvform_buf, dims3, 0.5);
        let gpu_mask = read_u32s(&device, &queue, &mask_buf, nx * ny);
        assert_eq!(gpu_mask, cpu_mask, "gpu density mask != cpu splat projection");
        // GPU normals vs CPU splat normals at the densest cell per ray.
        let gpu_normals_bits = read_u32s(&device, &queue, &normals_buf, nx * ny * 4);
        let gpu_normals: Vec<[f32; 4]> = gpu_normals_bits
            .chunks_exact(4)
            .map(|c| [f32::from_bits(c[0]), f32::from_bits(c[1]), f32::from_bits(c[2]), f32::from_bits(c[3])])
            .collect();
        let mut max_normal_diff = 0.0f32;
        let mut compared = 0usize;
        for xy in 0..nx * ny {
            if cpu_mask[xy] == 0 {
                continue;
            }
            let mut best = 0.0f32;
            let mut best_idx = 0usize;
            for z in 0..nz {
                let idx = xy + nx * ny * z;
                if grid[idx] > best {
                    best = grid[idx];
                    best_idx = idx;
                }
            }
            let sum = grid_n[best_idx];
            let len = (sum[0] * sum[0] + sum[1] * sum[1] + sum[2] * sum[2]).sqrt();
            if len <= 1.0e-12 {
                continue;
            }
            compared += 1;
            for axis in 0..3 {
                let expected = sum[axis] / len;
                max_normal_diff = max_normal_diff.max((gpu_normals[xy][axis] - expected).abs());
            }
            assert!((gpu_normals[xy][3] - best).abs() < 1.0e-6, "normal w = best density");
        }
        assert!(compared > 100, "too few compared normals: {compared}");
        assert!(
            max_normal_diff < 1.0e-3,
            "gpu normals diverge from cpu splat: max abs diff {max_normal_diff}"
        );
        // Shading parity vs mesh: mean cos of GPU normals against averaged
        // mesh face normals at covered cells (CPU reference, shell test).
        let tris = shell.surface_tris();
        let inside = |p: [f32; 2], tri: &[[f32; 3]; 3]| -> bool {
            let bary = |a: [f32; 2], b: [f32; 2], c: [f32; 2]| {
                (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1])
            };
            let d = bary([tri[0][0], tri[0][1]], [tri[1][0], tri[1][1]], [tri[2][0], tri[2][1]]);
            if d.abs() < 1.0e-12 {
                return false;
            }
            let u = bary(p, [tri[1][0], tri[1][1]], [tri[2][0], tri[2][1]]) / d;
            let v = bary([tri[0][0], tri[0][1]], p, [tri[2][0], tri[2][1]]) / d;
            u >= 0.0 && v >= 0.0 && u + v <= 1.0
        };
        let (mut dot_sum, mut mesh_compared) = (0.0f64, 0usize);
        for gy_i in 0..ny {
            for gx_i in 0..nx {
                let xy = gy_i * nx + gx_i;
                if cpu_mask[xy] == 0 {
                    continue;
                }
                let center = [
                    (gx_i as f32 + 0.5) / nx as f32 * 3.0,
                    (gy_i as f32 + 0.5) / ny as f32 * 2.5,
                ];
                let mut mesh_n = [0.0f32; 3];
                let mut hits = 0usize;
                for tri in &tris {
                    if inside(center, tri) {
                        let e1 = [tri[1][0] - tri[0][0], tri[1][1] - tri[0][1], tri[1][2] - tri[0][2]];
                        let e2 = [tri[2][0] - tri[0][0], tri[2][1] - tri[0][1], tri[2][2] - tri[0][2]];
                        mesh_n[0] += e1[1] * e2[2] - e1[2] * e2[1];
                        mesh_n[1] += e1[2] * e2[0] - e1[0] * e2[2];
                        mesh_n[2] += e1[0] * e2[1] - e1[1] * e2[0];
                        hits += 1;
                    }
                }
                if hits == 0 {
                    continue;
                }
                let mlen = (mesh_n[0] * mesh_n[0] + mesh_n[1] * mesh_n[1] + mesh_n[2] * mesh_n[2])
                    .sqrt()
                    .max(1.0e-12);
                let dot: f64 = (0..3)
                    .map(|axis| (gpu_normals[xy][axis] * (mesh_n[axis] / mlen)) as f64)
                    .sum();
                dot_sum += dot;
                mesh_compared += 1;
            }
        }
        let mean_cos = dot_sum / mesh_compared.max(1) as f64;
        println!(
            "density normals: gpu-vs-cpu max diff {max_normal_diff:.2e}; mean cos vs mesh {mean_cos:.4} over {mesh_compared} cells"
        );
        // uv/form at the densest cell: exact vs CPU packed/w.
        let gpu_uvform_bits = read_u32s(&device, &queue, &uvform_buf, nx * ny * 4);
        let gpu_uvform: Vec<[f32; 4]> = gpu_uvform_bits
            .chunks_exact(4)
            .map(|c| [f32::from_bits(c[0]), f32::from_bits(c[1]), f32::from_bits(c[2]), f32::from_bits(c[3])])
            .collect();
        let mut max_uvform_diff = 0.0f32;
        for xy in 0..nx * ny {
            if cpu_mask[xy] == 0 {
                continue;
            }
            let mut best = 0.0f32;
            let mut best_idx = 0usize;
            for z in 0..nz {
                let idx = xy + nx * ny * z;
                if grid[idx] > best {
                    best = grid[idx];
                    best_idx = idx;
                }
            }
            let w = grid_n[best_idx][3].max(1.0e-12);
            for axis in 0..3 {
                let expected = grid_uv[best_idx][axis] / w;
                max_uvform_diff = max_uvform_diff.max((gpu_uvform[xy][axis] - expected).abs());
            }
        }
        println!("density uvform: gpu-vs-cpu max diff {max_uvform_diff:.2e}");
        assert!(max_uvform_diff < 1.0e-3, "gpu uvform diverges: {max_uvform_diff}");
        assert!(mesh_compared > 100, "too few mesh-compared cells: {mesh_compared}");
        assert!(mean_cos > 0.85, "gpu density normal mean cos {mean_cos:.4}");
        // Dispatch cost at cloth scale (queue saturated, one poll at end).
        for _ in 0..8 {
            trace.dispatch(&device, &queue, &grid_buf, &mask_buf, &grid_n_buf, &normals_buf, &grid_uv_buf, &uvform_buf, dims3, 0.5);
        }
        device.poll(wgpu::PollType::wait_indefinitely()).expect("warmup");
        let reps = 200u32;
        let started = std::time::Instant::now();
        for _ in 0..reps {
            trace.dispatch(&device, &queue, &grid_buf, &mask_buf, &grid_n_buf, &normals_buf, &grid_uv_buf, &uvform_buf, dims3, 0.5);
        }
        device.poll(wgpu::PollType::wait_indefinitely()).expect("poll");
        let per = started.elapsed().as_secs_f64() * 1000.0 / reps as f64;
        let covered = cpu_mask.iter().filter(|v| **v == 1).count();
        println!(
            "density trace: {nx}x{ny}x{nz} grid, covered {covered} px, gpu dispatch {per:.3} ms"
        );
    }
}
