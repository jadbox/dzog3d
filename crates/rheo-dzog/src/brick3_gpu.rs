//! GPU 3D active-brick field kernel (T3.1).
//!
//! 8x8x8 brick-local storage, a global cell map for cross-brick and partial-edge
//! stencils, and indirect dispatch: two 8x8x4 workgroups per active brick.

use bytemuck::cast_slice;

use crate::brick3::Brick3Table;

const SHADER: &str = r#"
struct Params {
    nx: u32,
    ny: u32,
    nz: u32,
    bricks_x: u32,
    bricks_y: u32,
    alpha: f32,
    _pad0: u32,
    _pad1: u32,
};

@group(0) @binding(0) var<storage, read> active_slots: array<u32>;
@group(0) @binding(1) var<storage, read> cell_map: array<u32>;
@group(0) @binding(2) var<storage, read> field_in: array<f32>;
@group(0) @binding(3) var<storage, read_write> field_out: array<f32>;
@group(0) @binding(4) var<uniform> params: Params;

@compute @workgroup_size(8, 8, 4)
fn halo_step(
    @builtin(workgroup_id) wid: vec3<u32>,
    @builtin(local_invocation_id) lid: vec3<u32>,
) {
    let brick = wid.x / 2u;
    let zh = wid.x % 2u;
    let slot = active_slots[brick];
    let bx = slot % params.bricks_x;
    let by = (slot / params.bricks_x) % params.bricks_y;
    let bz = slot / (params.bricks_x * params.bricks_y);
    let x = bx * 8u + lid.x;
    let y = by * 8u + lid.y;
    let z = bz * 8u + zh * 4u + lid.z;
    if (x >= params.nx || y >= params.ny || z >= params.nz) {
        return;
    }
    let index = (z * params.ny + y) * params.nx + x;
    let left = (z * params.ny + y) * params.nx + select(x - 1u, params.nx - 1u, x == 0u);
    let right = (z * params.ny + y) * params.nx + select(x + 1u, 0u, x + 1u == params.nx);
    let down =
        (z * params.ny + select(y - 1u, params.ny - 1u, y == 0u)) * params.nx + x;
    let up = (z * params.ny + select(y + 1u, 0u, y + 1u == params.ny)) * params.nx + x;
    let back = (select(z - 1u, params.nz - 1u, z == 0u) * params.ny + y) * params.nx + x;
    let front = (select(z + 1u, 0u, z + 1u == params.nz) * params.ny + y) * params.nx + x;
    let center = field_in[cell_map[index]];
    let lap = field_in[cell_map[left]]
        + field_in[cell_map[right]]
        + field_in[cell_map[down]]
        + field_in[cell_map[up]]
        + field_in[cell_map[back]]
        + field_in[cell_map[front]]
        - 6.0 * center;
    field_out[cell_map[index]] = center + params.alpha * lap;
}
"#;

pub struct Brick3FieldGpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::ComputePipeline,
    bind_ab: wgpu::BindGroup,
    bind_ba: wgpu::BindGroup,
    field_a: wgpu::Buffer,
    field_b: wgpu::Buffer,
    indirect: wgpu::Buffer,
    params: wgpu::Buffer,
    readback: wgpu::Buffer,
    adapter_info: wgpu::AdapterInfo,
    dims: [usize; 3],
    bricks: [usize; 3],
    slots: usize,
    count: usize,
    current_a: bool,
}

impl Brick3FieldGpu {
    pub fn new(table: &mut Brick3Table, values: &[f32]) -> Result<Self, String> {
        let dims = table.cell_dims();
        let bricks = table.bricks();
        let slots = bricks[0] * bricks[1] * bricks[2];
        let len = dims[0]
            .checked_mul(dims[1])
            .and_then(|value| value.checked_mul(dims[2]))
            .ok_or_else(|| "cell dimensions overflow".to_string())?;
        if values.len() != len {
            return Err(format!("field has {} cells, expected {len}", values.len()));
        }
        let active = table.active_slots().to_vec();
        let count = active.len();
        let mut cell_map = vec![0u32; len];
        for z in 0..dims[2] {
            for y in 0..dims[1] {
                for x in 0..dims[0] {
                    let slot = (z / 8) * bricks[0] * bricks[1] + (y / 8) * bricks[0] + x / 8;
                    let local = ((z % 8) * 8 + y % 8) * 8 + x % 8;
                    cell_map[(z * dims[1] + y) * dims[0] + x] = (slot * 512 + local) as u32;
                }
            }
        }
        let mut brick_values = vec![0.0f32; slots * 512];
        for (index, value) in values.iter().enumerate() {
            let z = index / (dims[0] * dims[1]);
            let y = (index / dims[0]) % dims[1];
            let x = index % dims[0];
            let slot = (z / 8) * bricks[0] * bricks[1] + (y / 8) * bricks[0] + x / 8;
            let local = ((z % 8) * 8 + y % 8) * 8 + x % 8;
            brick_values[slot * 512 + local] = *value;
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
            label: Some("dzog 3d bricks"),
            required_features: wgpu::Features::empty(),
            required_limits: wgpu::Limits::downlevel_defaults(),
            experimental_features: wgpu::ExperimentalFeatures::disabled(),
            memory_hints: wgpu::MemoryHints::Performance,
            trace: wgpu::Trace::Off,
        }))
        .map_err(|error| format!("no GPU device: {error}"))?;

        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("dzog 3d brick field"),
            source: wgpu::ShaderSource::Wgsl(std::borrow::Cow::Borrowed(SHADER)),
        });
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
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("dzog 3d brick field layout"),
            entries: &[
                entry(0, storage(true)),
                entry(1, storage(true)),
                entry(2, storage(true)),
                entry(3, storage(false)),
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
            label: Some("dzog 3d brick field pipeline layout"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("dzog 3d brick field pipeline"),
            layout: Some(&pipeline_layout),
            module: &module,
            entry_point: Some("halo_step"),
            compilation_options: Default::default(),
            cache: None,
        });

        let active_capacity = count.max(1);
        let active_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog 3d active"),
            size: (active_capacity * 4) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let active_u32: Vec<u32> = active.iter().map(|&slot| slot as u32).collect();
        queue.write_buffer(&active_buffer, 0, cast_slice(&active_u32));
        let cell_map_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog 3d cell map"),
            size: (len * 4) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.write_buffer(&cell_map_buffer, 0, cast_slice(&cell_map));
        let field = |label: &str| {
            let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: (slots * 512 * 4) as u64,
                usage: wgpu::BufferUsages::STORAGE
                    | wgpu::BufferUsages::COPY_DST
                    | wgpu::BufferUsages::COPY_SRC,
                mapped_at_creation: false,
            });
            queue.write_buffer(&buffer, 0, cast_slice(&brick_values));
            buffer
        };
        let field_a = field("dzog 3d field a");
        let field_b = field("dzog 3d field b");
        let indirect = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog 3d indirect"),
            size: 12,
            usage: wgpu::BufferUsages::INDIRECT | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let indirect_data = [(count * 2) as u32, 1, 1];
        queue.write_buffer(&indirect, 0, cast_slice(&indirect_data[..]));
        let params = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog 3d params"),
            size: 32,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog 3d readback"),
            size: (slots * 512 * 4) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let bind = |field_in: &wgpu::Buffer, field_out: &wgpu::Buffer| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("dzog 3d brick field bind"),
                layout: &layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: active_buffer.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: cell_map_buffer.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: field_in.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: field_out.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 4,
                        resource: params.as_entire_binding(),
                    },
                ],
            })
        };
        let bind_ab = bind(&field_a, &field_b);
        let bind_ba = bind(&field_b, &field_a);
        Ok(Self {
            device,
            queue,
            pipeline,
            bind_ab,
            bind_ba,
            field_a,
            field_b,
            indirect,
            params,
            readback,
            adapter_info,
            dims,
            bricks,
            slots,
            count,
            current_a: true,
        })
    }

    pub fn adapter_info(&self) -> &wgpu::AdapterInfo {
        &self.adapter_info
    }

    pub fn step(&mut self, alpha: f32) -> Result<(), String> {
        if !alpha.is_finite() || alpha < 0.0 {
            return Err("step alpha must be finite and non-negative".into());
        }
        if self.count == 0 {
            return Ok(());
        }
        let mut bytes = [0u8; 32];
        bytes[0..4].copy_from_slice(&(self.dims[0] as u32).to_le_bytes());
        bytes[4..8].copy_from_slice(&(self.dims[1] as u32).to_le_bytes());
        bytes[8..12].copy_from_slice(&(self.dims[2] as u32).to_le_bytes());
        bytes[12..16].copy_from_slice(&(self.bricks[0] as u32).to_le_bytes());
        bytes[16..20].copy_from_slice(&(self.bricks[1] as u32).to_le_bytes());
        bytes[20..24].copy_from_slice(&alpha.to_le_bytes());
        self.queue.write_buffer(&self.params, 0, &bytes);
        let (current, next, bind) = if self.current_a {
            (&self.field_a, &self.field_b, &self.bind_ab)
        } else {
            (&self.field_b, &self.field_a, &self.bind_ba)
        };
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("dzog 3d brick field"),
            });
        encoder.copy_buffer_to_buffer(current, 0, next, 0, (self.slots * 512 * 4) as u64);
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("dzog 3d brick field pass"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, bind, &[]);
            pass.dispatch_workgroups_indirect(&self.indirect, 0);
        }
        self.queue.submit(Some(encoder.finish()));
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|error| format!("GPU poll failed: {error}"))?;
        self.current_a = !self.current_a;
        Ok(())
    }

    pub fn read_dense(&mut self) -> Result<Vec<f32>, String> {
        let current = if self.current_a {
            &self.field_a
        } else {
            &self.field_b
        };
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("dzog 3d readback"),
            });
        encoder.copy_buffer_to_buffer(current, 0, &self.readback, 0, (self.slots * 512 * 4) as u64);
        self.queue.submit(Some(encoder.finish()));
        let slice = self.readback.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|error| format!("GPU poll failed: {error}"))?;
        let mapped = slice
            .get_mapped_range()
            .map_err(|error| format!("GPU map failed: {error}"))?;
        let bytes: &[u8] = &mapped;
        let brick_values: &[f32] = cast_slice(bytes);
        let mut values = vec![0.0f32; self.dims[0] * self.dims[1] * self.dims[2]];
        for z in 0..self.dims[2] {
            for y in 0..self.dims[1] {
                for x in 0..self.dims[0] {
                    let slot = (z / 8) * self.bricks[0] * self.bricks[1]
                        + (y / 8) * self.bricks[0]
                        + x / 8;
                    let local = ((z % 8) * 8 + y % 8) * 8 + x % 8;
                    values[(z * self.dims[1] + y) * self.dims[0] + x] =
                        brick_values[slot * 512 + local];
                }
            }
        }
        drop(mapped);
        self.readback.unmap();
        Ok(values)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::brick3::{Brick3Field, Brick3Key};

    fn pattern(dims: [usize; 3]) -> Vec<f32> {
        (0..dims[0] * dims[1] * dims[2])
            .map(|index| (index % 7) as f32 * 0.1)
            .collect()
    }

    #[test]
    fn gpu_3d_active_matches_dense() {
        let dims = [16, 16, 16];
        let values = pattern(dims);
        let mut table = Brick3Table::new(dims).unwrap();
        for z in 0..2 {
            for y in 0..2 {
                for x in 0..2 {
                    table.activate(Brick3Key { x, y, z }, 1.0).unwrap();
                }
            }
        }
        let mut cpu = Brick3Field::new(dims, values.clone()).unwrap();
        for z in 0..2 {
            for y in 0..2 {
                for x in 0..2 {
                    cpu.activate(Brick3Key { x, y, z }, 1.0).unwrap();
                }
            }
        }
        let mut gpu = match Brick3FieldGpu::new(&mut table, &values) {
            Ok(gpu) => gpu,
            Err(error) => {
                eprintln!("GPU 3D parity skipped: {error}");
                return;
            }
        };
        for _ in 0..8 {
            gpu.step(0.1).unwrap();
            cpu.step_active(0.1).unwrap();
        }
        let gpu_values = gpu.read_dense().unwrap();
        let mut max_delta = 0.0f32;
        for (gpu, cpu) in gpu_values.iter().zip(&cpu.values) {
            max_delta = max_delta.max((gpu - cpu).abs());
        }
        assert!(max_delta < 1.0e-6, "3D parity delta {max_delta}");
        println!("GPU 3D active-brick parity max delta {max_delta:.2e}");
    }

    #[test]
    fn gpu_3d_partial_edges_match_dense() {
        let dims = [17, 9, 10];
        let values = pattern(dims);
        let mut table = Brick3Table::new(dims).unwrap();
        let bricks = table.bricks();
        for z in 0..bricks[2] {
            for y in 0..bricks[1] {
                for x in 0..bricks[0] {
                    table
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
        let mut cpu = Brick3Field::new(dims, values.clone()).unwrap();
        for z in 0..bricks[2] {
            for y in 0..bricks[1] {
                for x in 0..bricks[0] {
                    cpu.activate(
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
        let mut gpu = match Brick3FieldGpu::new(&mut table, &values) {
            Ok(gpu) => gpu,
            Err(error) => {
                eprintln!("GPU 3D partial-edge parity skipped: {error}");
                return;
            }
        };
        for _ in 0..8 {
            gpu.step(0.1).unwrap();
            cpu.step_active(0.1).unwrap();
        }
        let gpu_values = gpu.read_dense().unwrap();
        let mut max_delta = 0.0f32;
        for (gpu, cpu) in gpu_values.iter().zip(&cpu.values) {
            max_delta = max_delta.max((gpu - cpu).abs());
        }
        assert!(max_delta < 1.0e-6, "3D partial-edge delta {max_delta}");
        println!("GPU 3D partial-edge parity max delta {max_delta:.2e}");
    }
}

/// GPU multi-block prefix-sum compaction of the 3D active slots.
pub struct Brick3CompactGpu {
    inner: crate::slot_compact::SlotCompactGpu,
}

impl Brick3CompactGpu {
    pub fn new(table: &Brick3Table) -> Result<Self, String> {
        Ok(Self {
            inner: crate::slot_compact::SlotCompactGpu::new(&table.slot_flags())?,
        })
    }

    pub fn compact(&mut self) -> Result<Vec<usize>, String> {
        self.inner.compact()
    }
}

#[cfg(test)]
mod compact_tests {
    use super::*;
    use crate::brick3::Brick3Key;

    #[test]
    fn gpu_3d_prefix_compaction_matches_cpu() {
        let mut table = Brick3Table::new([128, 128, 128]).unwrap();
        for key in [(0, 0, 0), (15, 15, 15), (5, 10, 12)] {
            table
                .activate(
                    Brick3Key {
                        x: key.0,
                        y: key.1,
                        z: key.2,
                    },
                    1.0,
                )
                .unwrap();
        }
        let cpu = table.active_slots().to_vec();
        let mut gpu = match Brick3CompactGpu::new(&table) {
            Ok(gpu) => gpu,
            Err(error) => {
                eprintln!("GPU 3D compaction skipped: {error}");
                return;
            }
        };
        assert_eq!(gpu.compact().unwrap(), cpu);
    }

    #[test]
    fn gpu_3d_prefix_compaction_handles_full_and_empty() {
        let empty = Brick3Table::new([16, 16, 16]).unwrap();
        let mut gpu = match Brick3CompactGpu::new(&empty) {
            Ok(gpu) => gpu,
            Err(error) => {
                eprintln!("GPU 3D compaction skipped: {error}");
                return;
            }
        };
        assert!(gpu.compact().unwrap().is_empty());

        let mut full = Brick3Table::new([128, 128, 128]).unwrap();
        for z in 0..16 {
            for y in 0..16 {
                for x in 0..16 {
                    full.activate(Brick3Key { x, y, z }, 1.0).unwrap();
                }
            }
        }
        let cpu = full.active_slots().to_vec();
        let mut gpu = Brick3CompactGpu::new(&full).unwrap();
        assert_eq!(gpu.compact().unwrap(), cpu);
    }
}
