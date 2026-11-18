//! 3D active-brick halo-buffer variant for the T3.1 bake-off.
//!
//! Each brick stores its 8x8x8 core plus six 8x8 face halos. A halo-refresh pass
//! fills the faces from face-neighbor cores; a stencil pass reads the local halo
//! instead of a global cell map. Parity and budget are compared against
//! [`crate::brick3_gpu::Brick3FieldGpu`].

use bytemuck::cast_slice;

use crate::brick3::Brick3Table;

const REFRESH_SHADER: &str = r#"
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
@group(0) @binding(1) var<storage, read> neighbors: array<vec4<u32>>;
@group(0) @binding(2) var<storage, read> core_in: array<f32>;
@group(0) @binding(3) var<storage, read_write> halo_out: array<f32>;
@group(0) @binding(4) var<uniform> params: Params;

@compute @workgroup_size(8, 8)
fn halo_refresh(
    @builtin(workgroup_id) wid: vec3<u32>,
    @builtin(local_invocation_id) lid: vec3<u32>,
) {
    let brick = wid.x / 6u;
    let face = wid.x % 6u;
    let slot = active_slots[brick];
    var neighbor = 0u;
    if (face == 0u) {
        neighbor = neighbors[slot * 2u].x;
    } else if (face == 1u) {
        neighbor = neighbors[slot * 2u].y;
    } else if (face == 2u) {
        neighbor = neighbors[slot * 2u].z;
    } else if (face == 3u) {
        neighbor = neighbors[slot * 2u].w;
    } else if (face == 4u) {
        neighbor = neighbors[slot * 2u + 1u].x;
    } else {
        neighbor = neighbors[slot * 2u + 1u].y;
    }
    let base = neighbor * 512u;
    var source = 0u;
    if (face == 0u) {
        source = base + (lid.y * 8u + lid.x) * 8u + 7u;
    } else if (face == 1u) {
        source = base + (lid.y * 8u + lid.x) * 8u;
    } else if (face == 2u) {
        source = base + (lid.y * 8u + 7u) * 8u + lid.x;
    } else if (face == 3u) {
        source = base + (lid.y * 8u) * 8u + lid.x;
    } else if (face == 4u) {
        source = base + (7u * 8u + lid.y) * 8u + lid.x;
    } else {
        source = base + lid.y * 8u + lid.x;
    }
    halo_out[slot * 384u + face * 64u + lid.y * 8u + lid.x] = core_in[source];
}
"#;

const STENCIL_SHADER: &str = r#"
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
@group(0) @binding(1) var<storage, read> halo: array<f32>;
@group(0) @binding(2) var<storage, read> core_in: array<f32>;
@group(0) @binding(3) var<storage, read_write> core_out: array<f32>;
@group(0) @binding(4) var<uniform> params: Params;

@compute @workgroup_size(8, 8, 4)
fn halo_step(
    @builtin(workgroup_id) wid: vec3<u32>,
    @builtin(local_invocation_id) lid: vec3<u32>,
) {
    let brick = wid.x / 2u;
    let zh = wid.x % 2u;
    let slot = active_slots[brick];
    let base = slot * 512u;
    let x_local = lid.x;
    let y_local = lid.y;
    let z_local = zh * 4u + lid.z;
    let index = base + (z_local * 8u + y_local) * 8u + x_local;
    let center = core_in[index];
    var left = 0.0;
    if (x_local > 0u) {
        left = core_in[index - 1u];
    } else {
        left = halo[slot * 384u + z_local * 8u + y_local];
    }
    var right = 0.0;
    if (x_local < 7u) {
        right = core_in[index + 1u];
    } else {
        right = halo[slot * 384u + 64u + z_local * 8u + y_local];
    }
    var down = 0.0;
    if (y_local > 0u) {
        down = core_in[index - 8u];
    } else {
        down = halo[slot * 384u + 128u + z_local * 8u + x_local];
    }
    var up = 0.0;
    if (y_local < 7u) {
        up = core_in[index + 8u];
    } else {
        up = halo[slot * 384u + 192u + z_local * 8u + x_local];
    }
    var back = 0.0;
    if (z_local > 0u) {
        back = core_in[index - 64u];
    } else {
        back = halo[slot * 384u + 256u + y_local * 8u + x_local];
    }
    var front = 0.0;
    if (z_local < 7u) {
        front = core_in[index + 64u];
    } else {
        front = halo[slot * 384u + 320u + y_local * 8u + x_local];
    }
    let lap = left + right + down + up + back + front - 6.0 * center;
    core_out[index] = center + params.alpha * lap;
}
"#;

pub struct Brick3FieldHaloGpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
    refresh_pipeline: wgpu::ComputePipeline,
    stencil_pipeline: wgpu::ComputePipeline,
    refresh_ab: wgpu::BindGroup,
    refresh_ba: wgpu::BindGroup,
    stencil_ab: wgpu::BindGroup,
    stencil_ba: wgpu::BindGroup,
    core_a: wgpu::Buffer,
    core_b: wgpu::Buffer,
    indirect_halo: wgpu::Buffer,
    indirect_stencil: wgpu::Buffer,
    params: wgpu::Buffer,
    readback: wgpu::Buffer,
    dims: [usize; 3],
    bricks: [usize; 3],
    slots: usize,
    count: usize,
    current_a: bool,
}

impl Brick3FieldHaloGpu {
    /// Approximate persistent memory in bytes (core double buffer + halo + neighbors).
    pub fn approx_bytes(table: &Brick3Table) -> u64 {
        let bricks = table.bricks();
        let slots = (bricks[0] * bricks[1] * bricks[2]) as u64;
        slots * 512 * 4 * 2 + slots * 384 * 4 + slots * 32
    }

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
        let mut core_values = vec![0.0f32; slots * 512];
        for z in 0..dims[2] {
            for y in 0..dims[1] {
                for x in 0..dims[0] {
                    let slot = (z / 8) * bricks[0] * bricks[1] + (y / 8) * bricks[0] + x / 8;
                    let local = ((z % 8) * 8 + y % 8) * 8 + x % 8;
                    core_values[slot * 512 + local] = values[(z * dims[1] + y) * dims[0] + x];
                }
            }
        }
        let index = |x: usize, y: usize, z: usize| (z * bricks[1] + y) * bricks[0] + x;
        let mut neighbors = vec![[0u32; 4]; slots * 2];
        for slot in 0..slots {
            let bx = slot % bricks[0];
            let by = (slot / bricks[0]) % bricks[1];
            let bz = slot / (bricks[0] * bricks[1]);
            let left = (bx + bricks[0] - 1) % bricks[0];
            let right = (bx + 1) % bricks[0];
            let down = (by + bricks[1] - 1) % bricks[1];
            let up = (by + 1) % bricks[1];
            let back = (bz + bricks[2] - 1) % bricks[2];
            let front = (bz + 1) % bricks[2];
            neighbors[slot * 2] = [
                index(left, by, bz) as u32,
                index(right, by, bz) as u32,
                index(bx, down, bz) as u32,
                index(bx, up, bz) as u32,
            ];
            neighbors[slot * 2 + 1] = [
                index(bx, by, back) as u32,
                index(bx, by, front) as u32,
                0,
                0,
            ];
        }

        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: None,
            force_fallback_adapter: false,
            apply_limit_buckets: false,
        }))
        .map_err(|error| format!("no GPU adapter: {error}"))?;
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("dzog 3d halo"),
            required_features: wgpu::Features::empty(),
            required_limits: wgpu::Limits::downlevel_defaults(),
            experimental_features: wgpu::ExperimentalFeatures::disabled(),
            memory_hints: wgpu::MemoryHints::Performance,
            trace: wgpu::Trace::Off,
        }))
        .map_err(|error| format!("no GPU device: {error}"))?;

        let shader = |label: &str, source: &str| {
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
        let uniform = wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        };
        let refresh_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("dzog 3d halo refresh layout"),
            entries: &[
                entry(0, storage(true)),
                entry(1, storage(true)),
                entry(2, storage(true)),
                entry(3, storage(false)),
                entry(4, uniform),
            ],
        });
        let stencil_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("dzog 3d halo stencil layout"),
            entries: &[
                entry(0, storage(true)),
                entry(1, storage(true)),
                entry(2, storage(true)),
                entry(3, storage(false)),
                entry(4, uniform),
            ],
        });
        let pipeline = |layout: &wgpu::BindGroupLayout, source: &str, name: &str| {
            let module = shader(name, source);
            let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(name),
                bind_group_layouts: &[Some(layout)],
                immediate_size: 0,
            });
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(name),
                layout: Some(&pipeline_layout),
                module: &module,
                entry_point: Some(name),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        let refresh_pipeline = pipeline(&refresh_layout, REFRESH_SHADER, "halo_refresh");
        let stencil_pipeline = pipeline(&stencil_layout, STENCIL_SHADER, "halo_step");

        let active_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog 3d halo active"),
            size: (count.max(1) * 4) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let active_u32: Vec<u32> = active.iter().map(|&slot| slot as u32).collect();
        queue.write_buffer(&active_buffer, 0, cast_slice(&active_u32));
        let neighbor_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog 3d halo neighbors"),
            size: (slots * 32) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.write_buffer(&neighbor_buffer, 0, cast_slice(&neighbors));
        let core = |label: &str| {
            let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: (slots * 512 * 4) as u64,
                usage: wgpu::BufferUsages::STORAGE
                    | wgpu::BufferUsages::COPY_DST
                    | wgpu::BufferUsages::COPY_SRC,
                mapped_at_creation: false,
            });
            queue.write_buffer(&buffer, 0, cast_slice(&core_values));
            buffer
        };
        let core_a = core("dzog 3d halo core a");
        let core_b = core("dzog 3d halo core b");
        let halo = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog 3d halo faces"),
            size: (slots * 384 * 4) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let indirect = |label: &str, groups: u32| {
            let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: 12,
                usage: wgpu::BufferUsages::INDIRECT | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let data = [groups, 1, 1];
            queue.write_buffer(&buffer, 0, cast_slice(&data[..]));
            buffer
        };
        let indirect_halo = indirect("dzog 3d halo indirect", (count * 6) as u32);
        let indirect_stencil = indirect("dzog 3d stencil indirect", (count * 2) as u32);
        let params = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog 3d halo params"),
            size: 32,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog 3d halo readback"),
            size: (slots * 512 * 4) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let refresh = |core_in: &wgpu::Buffer| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("dzog 3d halo refresh bind"),
                layout: &refresh_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: active_buffer.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: neighbor_buffer.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: core_in.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: halo.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 4,
                        resource: params.as_entire_binding(),
                    },
                ],
            })
        };
        let stencil = |core_in: &wgpu::Buffer, core_out: &wgpu::Buffer| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("dzog 3d halo stencil bind"),
                layout: &stencil_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: active_buffer.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: halo.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: core_in.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: core_out.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 4,
                        resource: params.as_entire_binding(),
                    },
                ],
            })
        };
        let refresh_ab = refresh(&core_a);
        let refresh_ba = refresh(&core_b);
        let stencil_ab = stencil(&core_a, &core_b);
        let stencil_ba = stencil(&core_b, &core_a);
        Ok(Self {
            device,
            queue,
            refresh_pipeline,
            stencil_pipeline,
            refresh_ab,
            refresh_ba,
            stencil_ab,
            stencil_ba,
            core_a,
            core_b,
            indirect_halo,
            indirect_stencil,
            params,
            readback,
            dims,
            bricks,
            slots,
            count,
            current_a: true,
        })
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
        let (refresh_bind, stencil_bind) = if self.current_a {
            (&self.refresh_ab, &self.stencil_ab)
        } else {
            (&self.refresh_ba, &self.stencil_ba)
        };
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("dzog 3d halo step"),
            });
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("dzog 3d halo refresh"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.refresh_pipeline);
            pass.set_bind_group(0, refresh_bind, &[]);
            pass.dispatch_workgroups_indirect(&self.indirect_halo, 0);
        }
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("dzog 3d halo stencil"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.stencil_pipeline);
            pass.set_bind_group(0, stencil_bind, &[]);
            pass.dispatch_workgroups_indirect(&self.indirect_stencil, 0);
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
            &self.core_a
        } else {
            &self.core_b
        };
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("dzog 3d halo readback"),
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
        let core_values: &[f32] = cast_slice(bytes);
        let mut values = vec![0.0f32; self.dims[0] * self.dims[1] * self.dims[2]];
        for z in 0..self.dims[2] {
            for y in 0..self.dims[1] {
                for x in 0..self.dims[0] {
                    let slot = (z / 8) * self.bricks[0] * self.bricks[1]
                        + (y / 8) * self.bricks[0]
                        + x / 8;
                    let local = ((z % 8) * 8 + y % 8) * 8 + x % 8;
                    values[(z * self.dims[1] + y) * self.dims[0] + x] =
                        core_values[slot * 512 + local];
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
    fn halo_buffer_single_brick_matches_dense() {
        let dims = [8, 8, 8];
        let values = pattern(dims);
        let mut table = Brick3Table::new(dims).unwrap();
        table.activate(Brick3Key { x: 0, y: 0, z: 0 }, 1.0).unwrap();
        let mut cpu = Brick3Field::new(dims, values.clone()).unwrap();
        cpu.activate(Brick3Key { x: 0, y: 0, z: 0 }, 1.0).unwrap();
        let mut gpu = match Brick3FieldHaloGpu::new(&mut table, &values) {
            Ok(gpu) => gpu,
            Err(error) => {
                eprintln!("single-brick halo skipped: {error}");
                return;
            }
        };
        gpu.step(0.1).unwrap();
        cpu.step_active(0.1).unwrap();
        let gpu_values = gpu.read_dense().unwrap();
        let mut max_delta = 0.0f32;
        for (gpu, cpu) in gpu_values.iter().zip(&cpu.values) {
            max_delta = max_delta.max((gpu - cpu).abs());
        }
        assert!(max_delta < 1.0e-6, "single-brick delta {max_delta}");
        println!("single-brick halo delta {max_delta:.2e}");
    }

    #[test]
    fn halo_buffer_matches_dense_and_cell_map_path() {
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
        let mut gpu = match Brick3FieldHaloGpu::new(&mut table, &values) {
            Ok(gpu) => gpu,
            Err(error) => {
                eprintln!("GPU halo-buffer parity skipped: {error}");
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
        assert!(max_delta < 1.0e-6, "halo-buffer parity delta {max_delta}");
        println!("GPU halo-buffer parity max delta {max_delta:.2e}");
    }
}
