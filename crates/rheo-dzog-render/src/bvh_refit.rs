//! GPU BVH bound refit for dynamic triangle sections (v3 P4 prototype).
//!
//! A dynamic sheet (cloth) currently re-emits every triangle on the CPU
//! each step so the renderer's dynamic BVH can be rebuilt. The topology is
//! static between tears, so bounds can be refit on the GPU from an uploaded
//! position buffer instead: leaf bounds per triangle, then a block reduce.
//! Min/max is exact in f32, so refit bounds are bit-identical to CPU bounds
//! from the same positions — the parity gate for wiring this into the
//! product dynamic-mesh path.

use wgpu::util::DeviceExt;

/// Embedded refit kernels (leaf bounds + block reduce).
pub const BVH_REFIT_SHADER: &str = include_str!("bvh_refit.wgsl");

/// Two-level refit pipelines over one bind-group layout:
/// positions (vec4 array), indices (u32 array), tri bounds, block bounds,
/// params (tri_count, block_size, block_count, pad).
pub struct BvhRefit {
    layout: wgpu::BindGroupLayout,
    leaf: wgpu::ComputePipeline,
    block: wgpu::ComputePipeline,
    params: wgpu::Buffer,
    expand_layout: wgpu::BindGroupLayout,
    expand: wgpu::ComputePipeline,
    tri_params: wgpu::Buffer,
    tri_params2: wgpu::Buffer,
    rim_layout: wgpu::BindGroupLayout,
    rim: wgpu::ComputePipeline,
    rim_params: wgpu::Buffer,
}

fn storage_entry(binding: u32, read_only: bool) -> wgpu::BindGroupLayoutEntry {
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

fn uniform_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::COMPUTE,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

impl BvhRefit {
    pub fn new(device: &wgpu::Device) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("bvh refit layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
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
                        ty: wgpu::BufferBindingType::Storage { read_only: false },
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
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("bvh refit shader"),
            source: wgpu::ShaderSource::Wgsl(BVH_REFIT_SHADER.into()),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("bvh refit pipeline layout"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let make = |entry: &str| {
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some("bvh refit pipeline"),
                layout: Some(&pipeline_layout),
                module: &module,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        let params = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("bvh refit params"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        // Expand layout: only the bindings the expand entry point reads
        // (0 positions, 1 indices, 4 counts, 5 rest, 6 forms, 7 records,
        // 8/9 tri params); refit-only bindings 2/3 are stripped there.
        let expand_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("bvh expand layout"),
            entries: &[
                storage_entry(0, true),
                storage_entry(1, true),
                uniform_entry(4),
                storage_entry(5, true),
                storage_entry(6, true),
                storage_entry(7, false),
                uniform_entry(8),
                uniform_entry(9),
            ],
        });
        let expand_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("bvh expand pipeline layout"),
                bind_group_layouts: &[Some(&expand_layout)],
                immediate_size: 0,
            });
        let expand = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("bvh expand pipeline"),
            layout: Some(&expand_pipeline_layout),
            module: &module,
            entry_point: Some("expand_triangles"),
            compilation_options: Default::default(),
            cache: None,
        });
        let tri_params = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("bvh expand tri params"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let tri_params2 = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("bvh expand tri params 2"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        // Rim layout: positions (0), params (4), forms (6), records (7),
        // tri params (8/9), rim params (10), rim links (11).
        let rim_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("bvh rim layout"),
            entries: &[
                storage_entry(0, true),
                uniform_entry(4),
                storage_entry(6, true),
                storage_entry(7, false),
                uniform_entry(8),
                uniform_entry(9),
                uniform_entry(10),
                storage_entry(11, true),
            ],
        });
        let rim_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("bvh rim pipeline layout"),
                bind_group_layouts: &[Some(&rim_layout)],
                immediate_size: 0,
            });
        let rim = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("bvh expand rims pipeline"),
            layout: Some(&rim_pipeline_layout),
            module: &module,
            entry_point: Some("expand_rims"),
            compilation_options: Default::default(),
            cache: None,
        });
        let rim_params = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("bvh rim params"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            layout,
            leaf: make("refit_leaves"),
            block: make("refit_blocks"),
            params,
            expand_layout,
            expand,
            tri_params,
            tri_params2,
            rim_layout,
            rim,
            rim_params,
        }
    }

    /// Expand pulled triangles into `ObservedTri` records on the GPU:
    /// positions/rest/forms/indices in, records out (176 B each) at
    /// `dest_base`, reading from triangle `index_base_tri` in the index
    /// buffer. Mirrors the CPU emission record-for-record (see
    /// `expand_triangles`).
    #[allow(clippy::too_many_arguments)]
    pub fn dispatch_expand(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        positions: &wgpu::Buffer,
        rest_positions: &wgpu::Buffer,
        vertex_forms: &wgpu::Buffer,
        indices: &wgpu::Buffer,
        records: &wgpu::Buffer,
        tri_count: u32,
        dest_base: u32,
        index_base_tri: u32,
        material_index: f32,
        cloth_min_xy: [f32; 2],
        cloth_extent_xy: [f32; 2],
        albedo: [f32; 3],
    ) {
        queue.write_buffer(
            &self.params,
            0,
            bytemuck::cast_slice(&[tri_count, dest_base, index_base_tri, 0u32]),
        );
        queue.write_buffer(
            &self.tri_params,
            0,
            bytemuck::cast_slice(&[
                material_index,
                cloth_min_xy[0],
                cloth_min_xy[1],
                cloth_extent_xy[0],
            ]),
        );
        queue.write_buffer(
            &self.tri_params2,
            0,
            bytemuck::cast_slice(&[
                cloth_extent_xy[1],
                albedo[0],
                albedo[1],
                albedo[2],
            ]),
        );
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("bvh expand bind"),
            layout: &self.expand_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: positions.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: indices.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: self.params.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: rest_positions.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 6,
                    resource: vertex_forms.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 7,
                    resource: records.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 8,
                    resource: self.tri_params.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 9,
                    resource: self.tri_params2.as_entire_binding(),
                },
            ],
        });
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("bvh expand"),
        });
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("bvh expand triangles"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.expand);
            pass.set_bind_group(0, &bind, &[]);
            pass.dispatch_workgroups(tri_count.div_ceil(64), 1, 1);
        }
        queue.submit(Some(encoder.finish()));
    }

    /// Expand cut rims into `ObservedTri` records on the GPU: two records
    /// per rim link (`[a, b]` sample pairs in `rim_links`, in
    /// `rim_tris_keyed` order) at `dest_base`. Mirrors the CPU rim records:
    /// offset corners along `normal * thickness`, world-position uv,
    /// endpoint-sample forms, zero form at offset corners.
    #[allow(clippy::too_many_arguments)]
    pub fn dispatch_expand_rims(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        positions: &wgpu::Buffer,
        vertex_forms: &wgpu::Buffer,
        rim_links: &wgpu::Buffer,
        records: &wgpu::Buffer,
        link_count: u32,
        link_base: u32,
        dest_base: u32,
        material_index: f32,
        cloth_min_xy: [f32; 2],
        cloth_extent_xy: [f32; 2],
        albedo: [f32; 3],
        normal: [f32; 3],
        thickness: f32,
    ) {
        queue.write_buffer(
            &self.params,
            0,
            bytemuck::cast_slice(&[link_count, dest_base, 0u32, 0]),
        );
        queue.write_buffer(
            &self.tri_params,
            0,
            bytemuck::cast_slice(&[
                material_index,
                cloth_min_xy[0],
                cloth_min_xy[1],
                cloth_extent_xy[0],
            ]),
        );
        queue.write_buffer(
            &self.tri_params2,
            0,
            bytemuck::cast_slice(&[
                cloth_extent_xy[1],
                albedo[0],
                albedo[1],
                albedo[2],
            ]),
        );
        queue.write_buffer(
            &self.rim_params,
            0,
            bytemuck::cast_slice(&[normal[0], normal[1], normal[2], thickness]),
        );
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("bvh rim bind"),
            layout: &self.rim_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: positions.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: self.params.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 6,
                    resource: vertex_forms.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 7,
                    resource: records.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 8,
                    resource: self.tri_params.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 9,
                    resource: self.tri_params2.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 10,
                    resource: self.rim_params.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 11,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: rim_links,
                        offset: u64::from(link_base) * 16,
                        size: None,
                    }),
                },
            ],
        });
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("bvh expand rims"),
        });
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("bvh expand rims"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.rim);
            pass.set_bind_group(0, &bind, &[]);
            pass.dispatch_workgroups(link_count.div_ceil(64), 1, 1);
        }
        queue.submit(Some(encoder.finish()));
    }

    /// Refit bounds for `tri_count` triangles in blocks of `block_size`
    /// from the uploaded position/index buffers. Writes tri and block
    /// bounds (32 B per entry, min vec4 then max vec4).
    pub fn dispatch(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        positions: &wgpu::Buffer,
        indices: &wgpu::Buffer,
        tri_bounds: &wgpu::Buffer,
        block_bounds: &wgpu::Buffer,
        tri_count: u32,
        block_size: u32,
    ) {
        let block_count = tri_count.div_ceil(block_size.max(1));
        queue.write_buffer(
            &self.params,
            0,
            bytemuck::cast_slice(&[tri_count, block_size, block_count, 0u32]),
        );
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("bvh refit bind"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: positions.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: indices.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: tri_bounds.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: block_bounds.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: self.params.as_entire_binding(),
                },
            ],
        });
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("bvh refit"),
        });
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("bvh refit leaves"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.leaf);
            pass.set_bind_group(0, &bind, &[]);
            pass.dispatch_workgroups(tri_count.div_ceil(64), 1, 1);
        }
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("bvh refit blocks"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.block);
            pass.set_bind_group(0, &bind, &[]);
            pass.dispatch_workgroups(block_count.div_ceil(64), 1, 1);
        }
        queue.submit(Some(encoder.finish()));
    }
}

/// Allocate a bounds buffer pair for `tri_count` triangles in blocks of
/// `block_size` (32 B per entry).
pub fn bounds_buffers(
    device: &wgpu::Device,
    tri_count: u32,
    block_size: u32,
) -> (wgpu::Buffer, wgpu::Buffer) {
    let make = |count: u32, label: &str| {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size: u64::from(count) * 32,
            usage: wgpu::BufferUsages::STORAGE
                | wgpu::BufferUsages::COPY_SRC
                | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    };
    (
        make(tri_count, "bvh refit tri bounds"),
        make(tri_count.div_ceil(block_size.max(1)), "bvh refit block bounds"),
    )
}

/// Upload positions (xyz per sample, w = 0) padded to vec4.
pub fn upload_positions(
    device: &wgpu::Device,
    positions: &[[f32; 3]],
) -> wgpu::Buffer {
    let mut flat = Vec::with_capacity(positions.len() * 4);
    for p in positions {
        flat.extend_from_slice(&[p[0], p[1], p[2], 0.0]);
    }
    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("bvh refit positions"),
        contents: bytemuck::cast_slice(&flat),
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
    })
}

/// Upload a static triangle index buffer.
pub fn upload_indices(device: &wgpu::Device, indices: &[u32]) -> wgpu::Buffer {
    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("bvh refit indices"),
        contents: bytemuck::cast_slice(indices),
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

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
            label: Some("bvh refit test"),
            required_features: wgpu::Features::empty(),
            required_limits: adapter.limits(),
            experimental_features: wgpu::ExperimentalFeatures::disabled(),
            memory_hints: wgpu::MemoryHints::Performance,
            trace: wgpu::Trace::Off,
        }))
        .expect("device")
    }

    /// A cloth-like grid sheet, deformed by an analytic wave (frame B).
    fn sheet(cols: usize, rows: usize, t: f32) -> (Vec<[f32; 3]>, Vec<u32>) {
        let mut positions = Vec::new();
        for j in 0..rows {
            for i in 0..cols {
                let x = i as f32 * 0.05;
                let z = j as f32 * 0.05;
                let y = 0.3 * (x * 2.1 + t).sin() * (z * 1.7 + t * 0.7).cos();
                positions.push([x, y, z]);
            }
        }
        let mut indices = Vec::new();
        for j in 0..rows - 1 {
            for i in 0..cols - 1 {
                let a = (j * cols + i) as u32;
                let b = a + 1;
                let c = a + cols as u32;
                let d = c + 1;
                indices.extend_from_slice(&[a, b, c, b, d, c]);
            }
        }
        (positions, indices)
    }

    fn cpu_block_bounds(
        positions: &[[f32; 3]],
        indices: &[u32],
        block_size: u32,
    ) -> Vec<([f32; 3], [f32; 3])> {
        let tris = indices.len() / 3;
        let mut blocks = Vec::new();
        for tri in indices.chunks(3 * block_size as usize) {
            let mut lo = [f32::INFINITY; 3];
            let mut hi = [f32::NEG_INFINITY; 3];
            for &idx in tri {
                for axis in 0..3 {
                    lo[axis] = lo[axis].min(positions[idx as usize][axis]);
                    hi[axis] = hi[axis].max(positions[idx as usize][axis]);
                }
            }
            blocks.push((lo, hi));
        }
        let _ = tris;
        blocks
    }

    fn read_blocks(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        buffer: &wgpu::Buffer,
        count: usize,
    ) -> Vec<([f32; 3], [f32; 3])> {
        let staging = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("bvh refit readback"),
            size: (count * 32) as u64,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("bvh refit readback"),
        });
        encoder.copy_buffer_to_buffer(buffer, 0, &staging, 0, (count * 32) as u64);
        queue.submit(Some(encoder.finish()));
        staging.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("poll");
        let mapped = staging.slice(..).get_mapped_range().expect("map");
        let mut out = Vec::with_capacity(count);
        for block in mapped.chunks_exact(32) {
            let f = |offset: usize| {
                [
                    f32::from_le_bytes(block[offset..offset + 4].try_into().unwrap()),
                    f32::from_le_bytes(block[offset + 4..offset + 8].try_into().unwrap()),
                    f32::from_le_bytes(block[offset + 8..offset + 12].try_into().unwrap()),
                ]
            };
            out.push((f(0), f(16)));
        }
        drop(mapped);
        staging.unmap();
        out
    }

    /// CPU reference records mirroring demo3d's cloth `build()` math:
    /// 11 vec4 per triangle (176 B), same field order as `ObservedTri`.
    fn cpu_records(
        positions: &[[f32; 3]],
        rest: &[[f32; 3]],
        forms: &[[f32; 3]],
        indices: &[u32],
        material_index: f32,
        cloth_min: [f32; 2],
        cloth_extent: [f32; 2],
        albedo: [f32; 3],
    ) -> Vec<f32> {
        let mut out = Vec::new();
        for tri in indices.chunks_exact(3) {
            let p: [[f32; 3]; 3] = [positions[tri[0] as usize], positions[tri[1] as usize], positions[tri[2] as usize]];
            let e1 = [p[1][0] - p[0][0], p[1][1] - p[0][1], p[1][2] - p[0][2]];
            let e2 = [p[2][0] - p[0][0], p[2][1] - p[0][1], p[2][2] - p[0][2]];
            let n = [
                e1[1] * e2[2] - e1[2] * e2[1],
                e1[2] * e2[0] - e1[0] * e2[2],
                e1[0] * e2[1] - e1[1] * e2[0],
            ];
            let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1.0e-9);
            let uv = |i: u32| {
                let r = rest[i as usize];
                [
                    (r[0] - cloth_min[0]) / cloth_extent[0].max(1.0e-6),
                    (r[1] - cloth_min[1]) / cloth_extent[1].max(1.0e-6),
                ]
            };
            out.extend_from_slice(&[p[0][0], p[0][1], p[0][2], 0.0]);
            out.extend_from_slice(&[p[1][0], p[1][1], p[1][2], 0.0]);
            out.extend_from_slice(&[p[2][0], p[2][1], p[2][2], -1.0]);
            out.extend_from_slice(&[n[0] / len, n[1] / len, n[2] / len, -2.0 - material_index]);
            out.extend_from_slice(&[albedo[0], albedo[1], albedo[2], 0.0]);
            for (corner, idx) in tri.iter().enumerate() {
                let _ = corner;
                let f = forms[*idx as usize];
                let u = uv(*idx);
                out.extend_from_slice(&[f[0], f[1], u[0], u[1]]);
            }
            out.extend_from_slice(&[0.0; 12]);
        }
        out
    }

    #[test]
    fn gpu_expand_matches_cpu_records() {
        let (device, queue) = headless();
        let (cols, rows) = (17usize, 13usize);
        let (positions, indices) = sheet(cols, rows, 0.7);
        let (rest, _) = sheet(cols, rows, 0.0);
        let forms: Vec<[f32; 3]> = (0..positions.len())
            .map(|i| [(i as f32 * 0.37).sin() * 0.1, (i as f32 * 1.13).cos() * 0.1, 0.0])
            .collect();
        let tri_count = (indices.len() / 3) as u32;
        let material_index = 5.0f32;
        let cloth_min = [0.0f32, 0.0];
        let cloth_extent = [0.05 * (cols - 1) as f32, 0.05 * (rows - 1) as f32];
        let albedo = [0.4f32, 0.3, 0.2];

        let refit = BvhRefit::new(&device);
        let pos_buf = upload_positions(&device, &positions);
        let rest_buf = upload_positions(&device, &rest);
        let form_buf = upload_positions(&device, &forms);
        let idx_buf = upload_indices(&device, &indices);
        let records = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("bvh expand records"),
            size: u64::from(tri_count) * 176,
            usage: wgpu::BufferUsages::STORAGE
                | wgpu::BufferUsages::COPY_SRC
                | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        refit.dispatch_expand(
            &device,
            &queue,
            &pos_buf,
            &rest_buf,
            &form_buf,
            &idx_buf,
            &records,
            tri_count,
            0,
            0,
            material_index,
            cloth_min,
            cloth_extent,
            albedo,
        );
        let staging = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("bvh expand readback"),
            size: u64::from(tri_count) * 176,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("bvh expand readback"),
        });
        encoder.copy_buffer_to_buffer(&records, 0, &staging, 0, u64::from(tri_count) * 176);
        queue.submit(Some(encoder.finish()));
        staging.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        device.poll(wgpu::PollType::wait_indefinitely()).expect("poll");
        let expected = cpu_records(&positions, &rest, &forms, &indices, material_index, cloth_min, cloth_extent, albedo);
        let (diffs, max_abs, by_slot) = {
            let mapped = staging.slice(..).get_mapped_range().expect("map");
            let got: &[f32] = bytemuck::cast_slice(&mapped);
            assert_eq!(got.len(), expected.len(), "record float count");
            let mut diffs = 0usize;
            let mut max_abs = 0.0f32;
            let mut by_slot = [0usize; 44];
            for (i, (g, e)) in got.iter().zip(&expected).enumerate() {
                if g.to_bits() != e.to_bits() {
                    diffs += 1;
                    by_slot[i % 44] += 1;
                    max_abs = max_abs.max((g - e).abs());
                }
            }
            println!("expand diffs by field slot: {by_slot:?}");
            (diffs, max_abs, by_slot)
        };
        staging.unmap();
        println!(
            "expand parity: {tri_count} tris, {diffs} differing f32 fields, max abs {max_abs:.3e}"
        );
        // Measured envelope: GPU length()/division transcribe the CPU math
        // to within 1 ulp, confined to normal xyz (slots 12-14) and uv.y
        // (slots 23/27/31); all other fields are bit-identical.
        assert!(
            max_abs <= 1.5e-7,
            "gpu expansion exceeds 1 ulp envelope: max abs {max_abs:.3e}"
        );
        for (slot, count) in by_slot.iter().enumerate() {
            if *count > 0 {
                assert!(
                    matches!(slot, 12..=14 | 23 | 27 | 31),
                    "diff outside normal/uv.y slots: slot {slot} count {count}"
                );
            }
        }
    }

    /// CPU rim records mirroring demo3d's `cloth_records` over rim tris:
    /// rest corner = world corner, form by exact-position lookup (first
    /// sample wins), as the scene builds them.
    fn cpu_rim_records(
        tris: &[[[f32; 3]; 3]],
        positions: &[[f32; 3]],
        forms: &[[f32; 3]],
        material_index: f32,
        cloth_min: [f32; 2],
        cloth_extent: [f32; 2],
        albedo: [f32; 3],
    ) -> Vec<f32> {
        let bits = |value: f32| if value == 0.0 { 0 } else { value.to_bits() };
        let mut form_at: std::collections::HashMap<[u32; 3], [f32; 3]> =
            std::collections::HashMap::new();
        for (point, value) in positions.iter().zip(forms) {
            form_at
                .entry([bits(point[0]), bits(point[1]), bits(point[2])])
                .or_insert(*value);
        }
        let form_for = |point: [f32; 3]| {
            *form_at
                .get(&[bits(point[0]), bits(point[1]), bits(point[2])])
                .unwrap_or(&[0.0; 3])
        };
        let mut out = Vec::new();
        for p in tris {
            let e1 = [p[1][0] - p[0][0], p[1][1] - p[0][1], p[1][2] - p[0][2]];
            let e2 = [p[2][0] - p[0][0], p[2][1] - p[0][1], p[2][2] - p[0][2]];
            let n = [
                e1[1] * e2[2] - e1[2] * e2[1],
                e1[2] * e2[0] - e1[0] * e2[2],
                e1[0] * e2[1] - e1[1] * e2[0],
            ];
            let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1.0e-9);
            out.extend_from_slice(&[p[0][0], p[0][1], p[0][2], 0.0]);
            out.extend_from_slice(&[p[1][0], p[1][1], p[1][2], 0.0]);
            out.extend_from_slice(&[p[2][0], p[2][1], p[2][2], -1.0]);
            out.extend_from_slice(&[n[0] / len, n[1] / len, n[2] / len, -2.0 - material_index]);
            out.extend_from_slice(&[albedo[0], albedo[1], albedo[2], 0.0]);
            for corner in p.iter() {
                let f = form_for(*corner);
                out.extend_from_slice(&[
                    f[0],
                    f[1],
                    (corner[0] - cloth_min[0]) / cloth_extent[0].max(1.0e-6),
                    (corner[1] - cloth_min[1]) / cloth_extent[1].max(1.0e-6),
                ]);
            }
            out.extend_from_slice(&[0.0; 12]);
        }
        out
    }

    #[test]
    fn gpu_rim_expansion_matches_cpu_records() {
        use rheo_dzog::shell::{LinkKind, Shell};
        let _gpu = crate::test_lock::gpu();
        let (device, queue) = headless();
        let mut shell = Shell::hanging_rect(
            rheo_dzog::material::MaterialSection::default(),
            [10, 8],
            [0.9, 0.7],
        );
        for p in &mut shell.positions {
            p[2] = 0.1 * (p[0] * 3.0).sin() + 0.05 * p[1];
        }
        let cols = shell.cols;
        for link in &mut shell.links {
            let (low, high) = (link.a.min(link.b), link.a.max(link.b));
            let column = low % cols;
            // A slit, not a full cut: columns 1..8 cross the middle row, the
            // edge columns stay intact, so the two sides remain one component
            // and the cut keeps a rim. A fully separated cut is an open edge
            // (rim 0).
            if column >= 1 && column <= 8 && low / cols < 4 && high / cols >= 4 {
                link.failed = true;
            }
        }
        let forms: Vec<[f32; 3]> = (0..shell.positions.len())
            .map(|i| [(i as f32 * 0.41).sin() * 0.2, (i as f32 * 1.7).cos() * 0.2, 0.0])
            .collect();
        let normal = shell.rest_normal();
        let thickness = shell.thickness;
        // Rim link order contract: component key ascending, then link order
        // (the `rim_tris_keyed` grouping), endpoints as supplied pairs.
        let connectivity = shell.connectivity();
        let mut grouped: std::collections::BTreeMap<usize, Vec<[u32; 4]>> =
            std::collections::BTreeMap::new();
        for link in &shell.links {
            if !link.failed || link.kind != LinkKind::Structural {
                continue;
            }
            let label = connectivity.labels[link.a];
            if label == usize::MAX || label != connectivity.labels[link.b] {
                continue;
            }
            let key = connectivity.components[label].iter().copied().min().unwrap();
            grouped
                .entry(key)
                .or_default()
                .push([link.a as u32, link.b as u32, 0, 0]);
        }
        let rim_links: Vec<[u32; 4]> = grouped.into_values().flatten().collect();
        assert!(!rim_links.is_empty(), "the cut must sever structural links");
        let tris: Vec<[[f32; 3]; 3]> = shell
            .rim_tris_keyed(normal, thickness)
            .into_iter()
            .flat_map(|(_, tris)| tris)
            .collect();
        assert_eq!(tris.len(), rim_links.len() * 2);
        let cloth_min = [
            shell.rest.iter().map(|p| p[0]).fold(f32::INFINITY, f32::min),
            shell.rest.iter().map(|p| p[1]).fold(f32::INFINITY, f32::min),
        ];
        let cloth_extent = [
            shell.rest.iter().map(|p| p[0]).fold(f32::NEG_INFINITY, f32::max) - cloth_min[0],
            shell.rest.iter().map(|p| p[1]).fold(f32::NEG_INFINITY, f32::max) - cloth_min[1],
        ];
        let material_index = 3.0f32;
        let albedo = shell.material.albedo;

        let refit = BvhRefit::new(&device);
        let pos_buf = upload_positions(&device, &shell.positions);
        let form_buf = upload_positions(&device, &forms);
        let rim_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("rim links"),
            contents: bytemuck::cast_slice(&rim_links),
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        });
        let tri_count = tris.len() as u32;
        let records = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("bvh rim records"),
            size: u64::from(tri_count) * 176,
            usage: wgpu::BufferUsages::STORAGE
                | wgpu::BufferUsages::COPY_SRC
                | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        refit.dispatch_expand_rims(
            &device,
            &queue,
            &pos_buf,
            &form_buf,
            &rim_buf,
            &records,
            rim_links.len() as u32,
            0,
            0,
            material_index,
            cloth_min,
            cloth_extent,
            albedo,
            normal,
            thickness,
        );
        let staging = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("bvh rim readback"),
            size: u64::from(tri_count) * 176,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("bvh rim readback"),
        });
        encoder.copy_buffer_to_buffer(&records, 0, &staging, 0, u64::from(tri_count) * 176);
        queue.submit(Some(encoder.finish()));
        staging.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        device.poll(wgpu::PollType::wait_indefinitely()).expect("poll");
        let expected = cpu_rim_records(
            &tris,
            &shell.positions,
            &forms,
            material_index,
            cloth_min,
            cloth_extent,
            albedo,
        );
        let (diffs, max_abs, by_slot) = {
            let mapped = staging.slice(..).get_mapped_range().expect("map");
            let got: &[f32] = bytemuck::cast_slice(&mapped);
            assert_eq!(got.len(), expected.len(), "rim record float count");
            let mut diffs = 0usize;
            let mut max_abs = 0.0f32;
            let mut by_slot = [0usize; 44];
            for (i, (g, e)) in got.iter().zip(&expected).enumerate() {
                if g.to_bits() != e.to_bits() {
                    diffs += 1;
                    by_slot[i % 44] += 1;
                    max_abs = max_abs.max((g - e).abs());
                }
            }
            println!("rim diffs by field slot: {by_slot:?}");
            (diffs, max_abs, by_slot)
        };
        staging.unmap();
        println!(
            "rim parity: {tri_count} tris from {} links, {diffs} differing f32 fields, max abs {max_abs:.3e}",
            rim_links.len()
        );
        // Same envelope as surface expansion: 1 ulp confined to normals and
        // uv coordinates; positions, forms, and material fields exact.
        assert!(
            max_abs <= 1.5e-7,
            "gpu rim expansion exceeds 1 ulp envelope: max abs {max_abs:.3e}"
        );
        for (slot, count) in by_slot.iter().enumerate() {
            if *count > 0 {
                assert!(
                    matches!(slot, 12..=14 | 22 | 23 | 26 | 27 | 30 | 31),
                    "diff outside normal/uv slots: slot {slot} count {count}"
                );
            }
        }
    }

    #[test]
    fn gpu_refit_bounds_match_cpu_bitwise_across_frames() {
        let (device, queue) = headless();
        let (cols, rows) = (49usize, 43usize);
        let block_size = 16u32;
        let refit = BvhRefit::new(&device);
        // Two frames: rest sheet, then deformed. Indices never change.
        for t in [0.0f32, 1.3] {
            let (positions, indices) = sheet(cols, rows, t);
            let tri_count = (indices.len() / 3) as u32;
            let pos_buf = upload_positions(&device, &positions);
            let idx_buf = upload_indices(&device, &indices);
            let (tri_buf, block_buf) = bounds_buffers(&device, tri_count, block_size);
            refit.dispatch(
                &device,
                &queue,
                &pos_buf,
                &idx_buf,
                &tri_buf,
                &block_buf,
                tri_count,
                block_size,
            );
            let blocks = tri_count.div_ceil(block_size) as usize;
            let gpu = read_blocks(&device, &queue, &block_buf, blocks);
            let cpu = cpu_block_bounds(&positions, &indices, block_size);
            assert_eq!(gpu.len(), cpu.len());
            for (g, c) in gpu.iter().zip(&cpu) {
                for axis in 0..3 {
                    assert_eq!(
                        g.0[axis].to_bits(),
                        c.0[axis].to_bits(),
                        "min axis {axis}: gpu {} cpu {}",
                        g.0[axis],
                        c.0[axis]
                    );
                    assert_eq!(
                        g.1[axis].to_bits(),
                        c.1[axis].to_bits(),
                        "max axis {axis}: gpu {} cpu {}",
                        g.1[axis],
                        c.1[axis]
                    );
                }
            }
            println!(
                "refit t={t}: {tri_count} tris, {blocks} blocks, gpu==cpu bitwise"
            );
        }
        // Dispatch cost at cloth scale (queue saturated, one poll at end):
        // the refit replaces per-step CPU triangle emission (0.865 ms
        // measured in demo3d prepare) with a positions upload + this kernel.
        let (positions, indices) = sheet(cols, rows, 0.7);
        let tri_count = (indices.len() / 3) as u32;
        let pos_buf = upload_positions(&device, &positions);
        let idx_buf = upload_indices(&device, &indices);
        let (tri_buf, block_buf) = bounds_buffers(&device, tri_count, block_size);
        for _ in 0..8 {
            refit.dispatch(&device, &queue, &pos_buf, &idx_buf, &tri_buf, &block_buf, tri_count, block_size);
        }
        device.poll(wgpu::PollType::wait_indefinitely()).expect("warmup poll");
        let reps = 200u32;
        let start = std::time::Instant::now();
        for _ in 0..reps {
            refit.dispatch(&device, &queue, &pos_buf, &idx_buf, &tri_buf, &block_buf, tri_count, block_size);
        }
        device.poll(wgpu::PollType::wait_indefinitely()).expect("poll");
        let per = start.elapsed().as_secs_f64() * 1000.0 / f64::from(reps);
        let cpu_start = std::time::Instant::now();
        for _ in 0..reps {
            std::hint::black_box(cpu_block_bounds(&positions, &indices, block_size));
        }
        let cpu_per = cpu_start.elapsed().as_secs_f64() * 1000.0 / f64::from(reps);
        println!(
            "refit timing: gpu dispatch {per:.3} ms vs cpu bounds {cpu_per:.3} ms per frame ({tri_count} tris)"
        );
    }
}
