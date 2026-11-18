//! GPU indirect-dispatch path for the active-brick list (T1.2).
//!
//! Uploads the compacted active keys and dispatches one invocation per active
//! brick through an indirect buffer. The shader copies keys to an output buffer
//! so the dispatch can be tested without a full active-brick field kernel.

use bytemuck::cast_slice;

use crate::brick::{BrickKey, BrickTable};

const SHADER: &str = r#"
@group(0) @binding(0) var<storage, read> keys: array<vec2<i32>>;
@group(0) @binding(1) var<storage, read_write> out_keys: array<vec2<i32>>;

@compute @workgroup_size(1)
fn copy_key(@builtin(global_invocation_id) id: vec3<u32>) {
    let index = id.x;
    out_keys[index] = keys[index];
}
"#;

pub struct BrickGpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::ComputePipeline,
    bind_group: wgpu::BindGroup,
    out: wgpu::Buffer,
    indirect: wgpu::Buffer,
    readback: wgpu::Buffer,
    count: usize,
}

impl BrickGpu {
    /// Upload the compacted active list of `table`.
    pub fn new(table: &mut BrickTable) -> Result<Self, String> {
        let keys = table.active_keys();
        let count = keys.len();
        let capacity = count.max(1);
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: None,
            force_fallback_adapter: false,
            apply_limit_buckets: false,
        }))
        .map_err(|error| format!("no GPU adapter: {error}"))?;
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("dzog bricks"),
            required_features: wgpu::Features::empty(),
            required_limits: wgpu::Limits::downlevel_defaults(),
            experimental_features: wgpu::ExperimentalFeatures::disabled(),
            memory_hints: wgpu::MemoryHints::Performance,
            trace: wgpu::Trace::Off,
        }))
        .map_err(|error| format!("no GPU device: {error}"))?;

        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("dzog brick dispatch"),
            source: wgpu::ShaderSource::Wgsl(std::borrow::Cow::Borrowed(SHADER)),
        });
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
            label: Some("dzog brick dispatch layout"),
            entries: &[entry(0, true), entry(1, false)],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("dzog brick dispatch pipeline layout"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("dzog brick dispatch pipeline"),
            layout: Some(&pipeline_layout),
            module: &module,
            entry_point: Some("copy_key"),
            compilation_options: Default::default(),
            cache: None,
        });

        let key_bytes: Vec<[i32; 2]> = keys.iter().map(|key| [key.x, key.y]).collect();
        let keys_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog active keys"),
            size: (capacity * 8) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.write_buffer(&keys_buffer, 0, cast_slice(&key_bytes));
        let out = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog active keys out"),
            size: (capacity * 8) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let indirect = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog brick indirect"),
            size: 12,
            usage: wgpu::BufferUsages::INDIRECT | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let indirect_data = [count as u32, 1, 1];
        queue.write_buffer(&indirect, 0, cast_slice(&indirect_data[..]));
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog brick readback"),
            size: (capacity * 8) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("dzog brick dispatch bind"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: keys_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: out.as_entire_binding(),
                },
            ],
        });
        Ok(Self {
            device,
            queue,
            pipeline,
            bind_group,
            out,
            indirect,
            readback,
            count,
        })
    }

    /// Dispatch the active list indirectly and return the copied keys.
    pub fn dispatch(&mut self) -> Result<Vec<BrickKey>, String> {
        if self.count == 0 {
            return Ok(Vec::new());
        }
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("dzog brick dispatch"),
            });
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("dzog brick dispatch pass"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.bind_group, &[]);
            pass.dispatch_workgroups_indirect(&self.indirect, 0);
        }
        encoder.copy_buffer_to_buffer(&self.out, 0, &self.readback, 0, (self.count * 8) as u64);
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
        let pairs: &[[i32; 2]] = cast_slice(bytes);
        let keys = pairs[..self.count]
            .iter()
            .map(|pair| BrickKey {
                x: pair[0],
                y: pair[1],
            })
            .collect();
        drop(mapped);
        self.readback.unmap();
        Ok(keys)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn indirect_dispatch_matches_the_active_list() {
        let mut table = BrickTable::new([64, 64]).unwrap();
        table.activate(BrickKey { x: 2, y: 1 }, 1.0).unwrap();
        table.activate(BrickKey { x: 0, y: 0 }, 1.0).unwrap();
        let expected = table.active_keys();
        let mut gpu = match BrickGpu::new(&mut table) {
            Ok(gpu) => gpu,
            Err(error) => {
                eprintln!("GPU brick dispatch skipped: {error}");
                return;
            }
        };
        assert_eq!(gpu.dispatch().unwrap(), expected);
    }

    #[test]
    fn zero_active_dispatches_nothing() {
        let mut table = BrickTable::new([16, 16]).unwrap();
        let mut gpu = match BrickGpu::new(&mut table) {
            Ok(gpu) => gpu,
            Err(error) => {
                eprintln!("GPU brick dispatch skipped: {error}");
                return;
            }
        };
        assert!(gpu.dispatch().unwrap().is_empty());
    }
}

const FIELD_SHADER: &str = r#"
struct Params {
    width: u32,
    height: u32,
    alpha: f32,
    _pad: f32,
};

@group(0) @binding(0) var<storage, read> keys: array<vec2<i32>>;
@group(0) @binding(1) var<storage, read> field_in: array<f32>;
@group(0) @binding(2) var<storage, read_write> field_out: array<f32>;
@group(0) @binding(3) var<uniform> params: Params;

@compute @workgroup_size(16, 16)
fn active_step(
    @builtin(workgroup_id) wid: vec3<u32>,
    @builtin(local_invocation_id) lid: vec3<u32>,
) {
    let key = keys[wid.x];
    let x = u32(key.x) * 16u + lid.x;
    let y = u32(key.y) * 16u + lid.y;
    if (x >= params.width || y >= params.height) {
        return;
    }
    let index = y * params.width + x;
    let left = select(x - 1u, params.width - 1u, x == 0u);
    let right = select(x + 1u, 0u, x + 1u == params.width);
    let down = select(y - 1u, params.height - 1u, y == 0u);
    let up = select(y + 1u, 0u, y + 1u == params.height);
    let lap = field_in[y * params.width + left]
        + field_in[y * params.width + right]
        + field_in[down * params.width + x]
        + field_in[up * params.width + x]
        - 4.0 * field_in[index];
    field_out[index] = field_in[index] + params.alpha * lap;
}
"#;

/// GPU active-brick field update (2D, 16x16 bricks).
pub struct BrickFieldGpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::ComputePipeline,
    bind_ab: wgpu::BindGroup,
    bind_ba: wgpu::BindGroup,
    field_a: wgpu::Buffer,
    field_b: wgpu::Buffer,
    indirect: wgpu::Buffer,
    readback: wgpu::Buffer,
    params: wgpu::Buffer,
    width: usize,
    height: usize,
    len: usize,
    count: usize,
    current_a: bool,
}

impl BrickFieldGpu {
    pub fn new(table: &mut BrickTable, values: &[f32]) -> Result<Self, String> {
        let dims = table.cell_dims();
        let len = dims[0]
            .checked_mul(dims[1])
            .ok_or_else(|| "cell dimensions overflow".to_string())?;
        if values.len() != len {
            return Err(format!("field has {} cells, expected {len}", values.len()));
        }
        let keys = table.active_keys();
        let count = keys.len();
        let capacity = count.max(1);
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: None,
            force_fallback_adapter: false,
            apply_limit_buckets: false,
        }))
        .map_err(|error| format!("no GPU adapter: {error}"))?;
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("dzog active bricks"),
            required_features: wgpu::Features::empty(),
            required_limits: wgpu::Limits::downlevel_defaults(),
            experimental_features: wgpu::ExperimentalFeatures::disabled(),
            memory_hints: wgpu::MemoryHints::Performance,
            trace: wgpu::Trace::Off,
        }))
        .map_err(|error| format!("no GPU device: {error}"))?;

        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("dzog active brick field"),
            source: wgpu::ShaderSource::Wgsl(std::borrow::Cow::Borrowed(FIELD_SHADER)),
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
            label: Some("dzog active brick field layout"),
            entries: &[
                entry(0, storage(true)),
                entry(1, storage(true)),
                entry(2, storage(false)),
                entry(
                    3,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                ),
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("dzog active brick field pipeline layout"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("dzog active brick field pipeline"),
            layout: Some(&pipeline_layout),
            module: &module,
            entry_point: Some("active_step"),
            compilation_options: Default::default(),
            cache: None,
        });

        let key_bytes: Vec<[i32; 2]> = keys.iter().map(|key| [key.x, key.y]).collect();
        let keys_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog active brick keys"),
            size: (capacity * 8) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.write_buffer(&keys_buffer, 0, cast_slice(&key_bytes));
        let field = |label: &str| {
            let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: (len * 4) as u64,
                usage: wgpu::BufferUsages::STORAGE
                    | wgpu::BufferUsages::COPY_DST
                    | wgpu::BufferUsages::COPY_SRC,
                mapped_at_creation: false,
            });
            queue.write_buffer(&buffer, 0, cast_slice(values));
            buffer
        };
        let field_a = field("dzog active field a");
        let field_b = field("dzog active field b");
        let indirect = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog active brick indirect"),
            size: 12,
            usage: wgpu::BufferUsages::INDIRECT | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let indirect_data = [count as u32, 1, 1];
        queue.write_buffer(&indirect, 0, cast_slice(&indirect_data[..]));
        let params = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog active brick params"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog active field readback"),
            size: (len * 4) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let bind = |field_in: &wgpu::Buffer, field_out: &wgpu::Buffer| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("dzog active brick bind"),
                layout: &layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: keys_buffer.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: field_in.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: field_out.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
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
            readback,
            params,
            width: dims[0],
            height: dims[1],
            len,
            count,
            current_a: true,
        })
    }

    /// One active-brick diffusion step; sleeping bricks are copied unchanged.
    pub fn step(&mut self, alpha: f32) -> Result<(), String> {
        if !alpha.is_finite() || alpha < 0.0 {
            return Err("step alpha must be finite and non-negative".into());
        }
        if self.count == 0 {
            return Ok(());
        }
        let mut bytes = [0u8; 16];
        bytes[0..4].copy_from_slice(&(self.width as u32).to_le_bytes());
        bytes[4..8].copy_from_slice(&(self.height as u32).to_le_bytes());
        bytes[8..12].copy_from_slice(&alpha.to_le_bytes());
        self.queue.write_buffer(&self.params, 0, &bytes);
        let (current, next, bind) = if self.current_a {
            (&self.field_a, &self.field_b, &self.bind_ab)
        } else {
            (&self.field_b, &self.field_a, &self.bind_ba)
        };
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("dzog active brick field"),
            });
        encoder.copy_buffer_to_buffer(current, 0, next, 0, (self.len * 4) as u64);
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("dzog active brick field pass"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, bind, &[]);
            pass.dispatch_workgroups_indirect(&self.indirect, 0);
        }
        self.queue.submit(Some(encoder.finish()));
        self.current_a = !self.current_a;
        Ok(())
    }

    /// Read the current field.
    pub fn read(&mut self) -> Result<Vec<f32>, String> {
        let current = if self.current_a {
            &self.field_a
        } else {
            &self.field_b
        };
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("dzog active field readback"),
            });
        encoder.copy_buffer_to_buffer(current, 0, &self.readback, 0, (self.len * 4) as u64);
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
        let values: Vec<f32> = cast_slice::<u8, f32>(bytes).to_vec();
        drop(mapped);
        self.readback.unmap();
        Ok(values)
    }
}

#[cfg(test)]
mod field_tests {
    use super::*;
    use crate::brick::BrickField;

    fn pattern(dims: [usize; 2]) -> Vec<f32> {
        (0..dims[0] * dims[1])
            .map(|index| (index % 7) as f32 * 0.1)
            .collect()
    }

    #[test]
    fn active_brick_gpu_matches_cpu_when_all_bricks_are_active() {
        let dims = [32, 32];
        let values = pattern(dims);
        let mut table = BrickTable::new(dims).unwrap();
        for y in 0..2 {
            for x in 0..2 {
                table.activate(BrickKey { x, y }, 1.0).unwrap();
            }
        }
        let mut cpu = BrickField::new(dims, values.clone()).unwrap();
        for y in 0..2 {
            for x in 0..2 {
                cpu.activate(BrickKey { x, y }, 1.0).unwrap();
            }
        }
        let mut gpu = match BrickFieldGpu::new(&mut table, &values) {
            Ok(gpu) => gpu,
            Err(error) => {
                eprintln!("GPU active-brick parity skipped: {error}");
                return;
            }
        };
        for _ in 0..16 {
            gpu.step(0.1).unwrap();
            cpu.step_active(0.1).unwrap();
        }
        let gpu_values = gpu.read().unwrap();
        let mut max_delta = 0.0f32;
        for (gpu, cpu) in gpu_values.iter().zip(&cpu.values) {
            max_delta = max_delta.max((gpu - cpu).abs());
        }
        assert!(max_delta < 1.0e-6, "active-brick parity delta {max_delta}");
        println!("GPU active-brick parity max delta {max_delta:.2e}");
    }

    #[test]
    fn sleeping_brick_matches_cpu() {
        let dims = [32, 16];
        let values = pattern(dims);
        let mut table = BrickTable::new(dims).unwrap();
        table.activate(BrickKey { x: 0, y: 0 }, 1.0).unwrap();
        table.activate(BrickKey { x: 1, y: 0 }, 1.0).unwrap();
        table.sleep(BrickKey { x: 0, y: 0 }).unwrap();
        let mut cpu = BrickField::new(dims, values.clone()).unwrap();
        cpu.activate(BrickKey { x: 0, y: 0 }, 1.0).unwrap();
        cpu.activate(BrickKey { x: 1, y: 0 }, 1.0).unwrap();
        cpu.sleep(BrickKey { x: 0, y: 0 }).unwrap();
        let mut gpu = match BrickFieldGpu::new(&mut table, &values) {
            Ok(gpu) => gpu,
            Err(error) => {
                eprintln!("GPU sleeping-brick parity skipped: {error}");
                return;
            }
        };
        for _ in 0..8 {
            gpu.step(0.1).unwrap();
            cpu.step_active(0.1).unwrap();
        }
        let gpu_values = gpu.read().unwrap();
        let mut max_delta = 0.0f32;
        for (gpu, cpu) in gpu_values.iter().zip(&cpu.values) {
            max_delta = max_delta.max((gpu - cpu).abs());
        }
        assert!(max_delta < 1.0e-6, "sleeping-brick delta {max_delta}");
        println!("GPU sleeping-brick parity max delta {max_delta:.2e}");
    }
}

/// GPU multi-block prefix-sum compaction of the 2D active slots.
pub struct BrickCompactGpu {
    inner: crate::slot_compact::SlotCompactGpu,
}

impl BrickCompactGpu {
    pub fn new(table: &BrickTable) -> Result<Self, String> {
        Ok(Self {
            inner: crate::slot_compact::SlotCompactGpu::new(&table.slot_flags())?,
        })
    }

    /// Dispatch the multi-block prefix-sum compaction and return active slots.
    pub fn compact(&mut self) -> Result<Vec<usize>, String> {
        self.inner.compact()
    }
}

#[cfg(test)]
mod compact_tests {
    use super::*;

    #[test]
    fn gpu_prefix_compaction_matches_cpu() {
        let mut table = BrickTable::new([64, 64]).unwrap();
        table.activate(BrickKey { x: 2, y: 1 }, 1.0).unwrap();
        table.activate(BrickKey { x: 0, y: 0 }, 1.0).unwrap();
        table.activate(BrickKey { x: 1, y: 1 }, 1.0).unwrap();
        let cpu = table.active_slots().to_vec();
        let mut gpu = match BrickCompactGpu::new(&table) {
            Ok(gpu) => gpu,
            Err(error) => {
                eprintln!("GPU prefix compaction skipped: {error}");
                return;
            }
        };
        assert_eq!(gpu.compact().unwrap(), cpu);
    }

    #[test]
    fn multi_block_prefix_compaction_matches_cpu() {
        let mut table = BrickTable::new([272, 272]).unwrap();
        for key in [(0, 0), (16, 16), (5, 10)] {
            table
                .activate(BrickKey { x: key.0, y: key.1 }, 1.0)
                .unwrap();
        }
        let cpu = table.active_slots().to_vec();
        let mut gpu = match BrickCompactGpu::new(&table) {
            Ok(gpu) => gpu,
            Err(error) => {
                eprintln!("GPU multi-block compaction skipped: {error}");
                return;
            }
        };
        assert_eq!(gpu.compact().unwrap(), cpu);

        let mut full = BrickTable::new([272, 272]).unwrap();
        for y in 0..17 {
            for x in 0..17 {
                full.activate(BrickKey { x, y }, 1.0).unwrap();
            }
        }
        let cpu = full.active_slots().to_vec();
        let mut gpu = BrickCompactGpu::new(&full).unwrap();
        assert_eq!(gpu.compact().unwrap(), cpu);
    }

    #[test]
    fn gpu_prefix_compaction_handles_empty_and_full() {
        let empty = BrickTable::new([32, 32]).unwrap();
        let mut gpu = match BrickCompactGpu::new(&empty) {
            Ok(gpu) => gpu,
            Err(error) => {
                eprintln!("GPU prefix compaction skipped: {error}");
                return;
            }
        };
        assert!(gpu.compact().unwrap().is_empty());
        let mut full = BrickTable::new([64, 64]).unwrap();
        for y in 0..4 {
            for x in 0..4 {
                full.activate(BrickKey { x, y }, 1.0).unwrap();
            }
        }
        let cpu = full.active_slots().to_vec();
        let mut gpu = match BrickCompactGpu::new(&full) {
            Ok(gpu) => gpu,
            Err(error) => {
                eprintln!("GPU prefix compaction skipped: {error}");
                return;
            }
        };
        assert_eq!(gpu.compact().unwrap(), cpu);
    }
}

const HALO_SHADER: &str = r#"
struct Params {
    width: u32,
    height: u32,
    alpha: f32,
    _pad: u32,
};

@group(0) @binding(0) var<storage, read> active_slots: array<u32>;
@group(0) @binding(1) var<storage, read> cell_map: array<u32>;
@group(0) @binding(2) var<storage, read> field_in: array<f32>;
@group(0) @binding(3) var<storage, read_write> field_out: array<f32>;
@group(0) @binding(4) var<uniform> params: Params;

@compute @workgroup_size(16, 16)
fn halo_step(
    @builtin(workgroup_id) wid: vec3<u32>,
    @builtin(local_invocation_id) lid: vec3<u32>,
) {
    let slot = active_slots[wid.x];
    let bx = slot % (params.width / 16u + select(0u, 1u, params.width % 16u != 0u));
    let by = slot / (params.width / 16u + select(0u, 1u, params.width % 16u != 0u));
    let x = bx * 16u + lid.x;
    let y = by * 16u + lid.y;
    if (x >= params.width || y >= params.height) {
        return;
    }
    let center_index = cell_map[y * params.width + x];
    let left = cell_map[y * params.width + select(x - 1u, params.width - 1u, x == 0u)];
    let right = cell_map[y * params.width + select(x + 1u, 0u, x + 1u == params.width)];
    let down = cell_map[select(y - 1u, params.height - 1u, y == 0u) * params.width + x];
    let up = cell_map[select(y + 1u, 0u, y + 1u == params.height) * params.width + x];
    let center = field_in[center_index];
    let lap = field_in[left] + field_in[right] + field_in[down] + field_in[up] - 4.0 * center;
    field_out[center_index] = center + params.alpha * lap;
}
"#;

/// Active-brick field kernel with a global cell-map indirection and brick-local
/// (16x16 block) storage. Every stencil read resolves through `cell_map`, so
/// partial right/bottom bricks never read zero padding.
pub struct BrickFieldHaloGpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::ComputePipeline,
    bind_ab: wgpu::BindGroup,
    bind_ba: wgpu::BindGroup,
    field_a: wgpu::Buffer,
    field_b: wgpu::Buffer,
    indirect: wgpu::Buffer,
    readback: wgpu::Buffer,
    params: wgpu::Buffer,
    width: usize,
    height: usize,
    bricks_x: usize,
    slots: usize,
    count: usize,
    current_a: bool,
}

impl BrickFieldHaloGpu {
    pub fn new(table: &mut BrickTable, values: &[f32]) -> Result<Self, String> {
        let dims = table.cell_dims();
        let bricks = table.bricks();
        let slots = bricks[0] * bricks[1];
        let len = dims[0]
            .checked_mul(dims[1])
            .ok_or_else(|| "cell dimensions overflow".to_string())?;
        if values.len() != len {
            return Err(format!("field has {} cells, expected {len}", values.len()));
        }
        let active = table.active_slots().to_vec();
        let count = active.len();

        let mut brick_values = vec![0.0f32; slots * 256];
        for slot in 0..slots {
            let bx = slot % bricks[0];
            let by = slot / bricks[0];
            for ly in 0..16 {
                for lx in 0..16 {
                    let x = bx * 16 + lx;
                    let y = by * 16 + ly;
                    if x < dims[0] && y < dims[1] {
                        brick_values[slot * 256 + ly * 16 + lx] = values[y * dims[0] + x];
                    }
                }
            }
        }
        let mut cell_map = vec![0u32; len];
        for y in 0..dims[1] {
            for x in 0..dims[0] {
                let slot = (y / 16) * bricks[0] + x / 16;
                let local = (y % 16) * 16 + x % 16;
                cell_map[y * dims[0] + x] = (slot * 256 + local) as u32;
            }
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
            label: Some("dzog halo bricks"),
            required_features: wgpu::Features::empty(),
            required_limits: wgpu::Limits::downlevel_defaults(),
            experimental_features: wgpu::ExperimentalFeatures::disabled(),
            memory_hints: wgpu::MemoryHints::Performance,
            trace: wgpu::Trace::Off,
        }))
        .map_err(|error| format!("no GPU device: {error}"))?;

        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("dzog halo bricks"),
            source: wgpu::ShaderSource::Wgsl(std::borrow::Cow::Borrowed(HALO_SHADER)),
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
            label: Some("dzog halo bricks layout"),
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
            label: Some("dzog halo bricks pipeline layout"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("dzog halo bricks pipeline"),
            layout: Some(&pipeline_layout),
            module: &module,
            entry_point: Some("halo_step"),
            compilation_options: Default::default(),
            cache: None,
        });

        let active_capacity = count.max(1);
        let active_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog halo active"),
            size: (active_capacity * 4) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let active_u32: Vec<u32> = active.iter().map(|&slot| slot as u32).collect();
        queue.write_buffer(&active_buffer, 0, cast_slice(&active_u32));
        let cell_map_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog halo cell map"),
            size: (len * 4) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.write_buffer(&cell_map_buffer, 0, cast_slice(&cell_map));
        let field = |label: &str| {
            let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: (slots * 256 * 4) as u64,
                usage: wgpu::BufferUsages::STORAGE
                    | wgpu::BufferUsages::COPY_DST
                    | wgpu::BufferUsages::COPY_SRC,
                mapped_at_creation: false,
            });
            queue.write_buffer(&buffer, 0, cast_slice(&brick_values));
            buffer
        };
        let field_a = field("dzog halo field a");
        let field_b = field("dzog halo field b");
        let indirect = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog halo indirect"),
            size: 12,
            usage: wgpu::BufferUsages::INDIRECT | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let indirect_data = [count as u32, 1, 1];
        queue.write_buffer(&indirect, 0, cast_slice(&indirect_data[..]));
        let params = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog halo params"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog halo readback"),
            size: (slots * 256 * 4) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let bind = |field_in: &wgpu::Buffer, field_out: &wgpu::Buffer| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("dzog halo bind"),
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
            readback,
            params,
            width: dims[0],
            height: dims[1],
            bricks_x: bricks[0],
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
        let mut bytes = [0u8; 16];
        bytes[0..4].copy_from_slice(&(self.width as u32).to_le_bytes());
        bytes[4..8].copy_from_slice(&(self.height as u32).to_le_bytes());
        bytes[8..12].copy_from_slice(&alpha.to_le_bytes());
        self.queue.write_buffer(&self.params, 0, &bytes);
        let (current, next, bind) = if self.current_a {
            (&self.field_a, &self.field_b, &self.bind_ab)
        } else {
            (&self.field_b, &self.field_a, &self.bind_ba)
        };
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("dzog halo step"),
            });
        encoder.copy_buffer_to_buffer(current, 0, next, 0, (self.slots * 256 * 4) as u64);
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("dzog halo step pass"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, bind, &[]);
            pass.dispatch_workgroups_indirect(&self.indirect, 0);
        }
        self.queue.submit(Some(encoder.finish()));
        self.current_a = !self.current_a;
        Ok(())
    }

    /// Read the current field in dense row-major order.
    pub fn read_dense(&mut self) -> Result<Vec<f32>, String> {
        let current = if self.current_a {
            &self.field_a
        } else {
            &self.field_b
        };
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("dzog halo readback"),
            });
        encoder.copy_buffer_to_buffer(current, 0, &self.readback, 0, (self.slots * 256 * 4) as u64);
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
        let mut values = vec![0.0f32; self.width * self.height];
        for slot in 0..self.slots {
            let bx = slot % self.bricks_x;
            let by = slot / self.bricks_x;
            for ly in 0..16 {
                for lx in 0..16 {
                    let x = bx * 16 + lx;
                    let y = by * 16 + ly;
                    if x < self.width && y < self.height {
                        values[y * self.width + x] = brick_values[slot * 256 + ly * 16 + lx];
                    }
                }
            }
        }
        drop(mapped);
        self.readback.unmap();
        Ok(values)
    }
}

#[cfg(test)]
mod halo_tests {
    use super::*;
    use crate::brick::BrickField;

    fn pattern(dims: [usize; 2]) -> Vec<f32> {
        (0..dims[0] * dims[1])
            .map(|index| (index % 7) as f32 * 0.1)
            .collect()
    }

    #[test]
    fn halo_matches_dense_at_brick_boundaries() {
        let dims = [32, 32];
        let values = pattern(dims);
        let mut table = BrickTable::new(dims).unwrap();
        for y in 0..2 {
            for x in 0..2 {
                table.activate(BrickKey { x, y }, 1.0).unwrap();
            }
        }
        let mut cpu = BrickField::new(dims, values.clone()).unwrap();
        for y in 0..2 {
            for x in 0..2 {
                cpu.activate(BrickKey { x, y }, 1.0).unwrap();
            }
        }
        let mut gpu = match BrickFieldHaloGpu::new(&mut table, &values) {
            Ok(gpu) => gpu,
            Err(error) => {
                eprintln!("GPU halo parity skipped: {error}");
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
        assert!(max_delta < 1.0e-6, "halo parity delta {max_delta}");
        println!("GPU halo parity max delta {max_delta:.2e}");
    }

    #[test]
    fn halo_partial_edges_match_dense() {
        let dims = [40, 24];
        let values = pattern(dims);
        let mut table = BrickTable::new(dims).unwrap();
        for y in 0..2 {
            for x in 0..3 {
                table.activate(BrickKey { x, y }, 1.0).unwrap();
            }
        }
        let mut cpu = BrickField::new(dims, values.clone()).unwrap();
        for y in 0..2 {
            for x in 0..3 {
                cpu.activate(BrickKey { x, y }, 1.0).unwrap();
            }
        }
        let mut gpu = match BrickFieldHaloGpu::new(&mut table, &values) {
            Ok(gpu) => gpu,
            Err(error) => {
                eprintln!("GPU partial-edge halo parity skipped: {error}");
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
        assert!(max_delta < 1.0e-6, "partial-edge halo delta {max_delta}");
        println!("GPU partial-edge halo parity max delta {max_delta:.2e}");
    }

    #[test]
    fn halo_sleeping_brick_matches_dense() {
        let dims = [32, 16];
        let values = pattern(dims);
        let mut table = BrickTable::new(dims).unwrap();
        table.activate(BrickKey { x: 0, y: 0 }, 1.0).unwrap();
        table.activate(BrickKey { x: 1, y: 0 }, 1.0).unwrap();
        table.sleep(BrickKey { x: 0, y: 0 }).unwrap();
        let mut cpu = BrickField::new(dims, values.clone()).unwrap();
        cpu.activate(BrickKey { x: 0, y: 0 }, 1.0).unwrap();
        cpu.activate(BrickKey { x: 1, y: 0 }, 1.0).unwrap();
        cpu.sleep(BrickKey { x: 0, y: 0 }).unwrap();
        let mut gpu = match BrickFieldHaloGpu::new(&mut table, &values) {
            Ok(gpu) => gpu,
            Err(error) => {
                eprintln!("GPU halo parity skipped: {error}");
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
        assert!(max_delta < 1.0e-6, "halo sleeping parity delta {max_delta}");
        println!("GPU halo sleeping parity max delta {max_delta:.2e}");
    }
}

const DECAY_SHADER: &str = r#"
struct Params {
    slots: u32,
    gamma_dt: f32,
    _pad0: u32,
    _pad1: u32,
};

@group(0) @binding(0) var<storage, read_write> activity: array<f32>;
@group(0) @binding(1) var<uniform> params: Params;

@compute @workgroup_size(256)
fn decay(@builtin(local_invocation_index) lid: u32) {
    if (lid >= params.slots) {
        return;
    }
    activity[lid] = max(activity[lid] * exp(-params.gamma_dt), 0.0);
}
"#;

/// GPU activity decay for sleeping/active brick slots.
pub struct BrickDecayGpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::ComputePipeline,
    bind_group: wgpu::BindGroup,
    activity: wgpu::Buffer,
    readback: wgpu::Buffer,
    params: wgpu::Buffer,
    slots: usize,
}

impl BrickDecayGpu {
    pub fn new(table: &BrickTable) -> Result<Self, String> {
        let slots = table.slot_count();
        if slots > 256 {
            return Err(format!(
                "GPU decay supports at most 256 brick slots, got {slots}"
            ));
        }
        let activities: Vec<f32> = (0..slots)
            .map(|index| {
                table
                    .slot_at(index)
                    .map(|slot| slot.activity)
                    .unwrap_or(0.0)
            })
            .collect();
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: None,
            force_fallback_adapter: false,
            apply_limit_buckets: false,
        }))
        .map_err(|error| format!("no GPU adapter: {error}"))?;
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("dzog brick decay"),
            required_features: wgpu::Features::empty(),
            required_limits: wgpu::Limits::downlevel_defaults(),
            experimental_features: wgpu::ExperimentalFeatures::disabled(),
            memory_hints: wgpu::MemoryHints::Performance,
            trace: wgpu::Trace::Off,
        }))
        .map_err(|error| format!("no GPU device: {error}"))?;
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("dzog brick decay"),
            source: wgpu::ShaderSource::Wgsl(std::borrow::Cow::Borrowed(DECAY_SHADER)),
        });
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
            label: Some("dzog brick decay layout"),
            entries: &[
                entry(0, false),
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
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
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("dzog brick decay pipeline layout"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("dzog brick decay pipeline"),
            layout: Some(&pipeline_layout),
            module: &module,
            entry_point: Some("decay"),
            compilation_options: Default::default(),
            cache: None,
        });
        let capacity = slots.max(1);
        let activity = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog brick activity"),
            size: (capacity * 4) as u64,
            usage: wgpu::BufferUsages::STORAGE
                | wgpu::BufferUsages::COPY_DST
                | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        queue.write_buffer(&activity, 0, cast_slice(&activities));
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog brick activity readback"),
            size: (capacity * 4) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let params = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog brick decay params"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut bytes = [0u8; 16];
        bytes[0..4].copy_from_slice(&(slots as u32).to_le_bytes());
        queue.write_buffer(&params, 0, &bytes);
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("dzog brick decay bind"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: activity.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: params.as_entire_binding(),
                },
            ],
        });
        Ok(Self {
            device,
            queue,
            pipeline,
            bind_group,
            activity,
            readback,
            params,
            slots,
        })
    }

    pub fn decay(&mut self, gamma: f32, dt: f32) -> Result<Vec<f32>, String> {
        if !gamma.is_finite() || gamma < 0.0 || !dt.is_finite() || dt < 0.0 {
            return Err("decay gamma/dt must be finite and non-negative".into());
        }
        let mut bytes = [0u8; 16];
        bytes[0..4].copy_from_slice(&(self.slots as u32).to_le_bytes());
        bytes[4..8].copy_from_slice(&(gamma * dt).to_le_bytes());
        self.queue.write_buffer(&self.params, 0, &bytes);
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("dzog brick decay"),
            });
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("dzog brick decay pass"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.bind_group, &[]);
            pass.dispatch_workgroups(1, 1, 1);
        }
        encoder.copy_buffer_to_buffer(
            &self.activity,
            0,
            &self.readback,
            0,
            (self.slots.max(1) * 4) as u64,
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
        let bytes: &[u8] = &mapped;
        let values: &[f32] = cast_slice(bytes);
        let result = values[..self.slots].to_vec();
        drop(mapped);
        self.readback.unmap();
        Ok(result)
    }
}

const EVICT_SHADER: &str = r#"
struct Params {
    slots: u32,
    _pad0: u32,
    _pad1: u32,
    _pad2: u32,
};

@group(0) @binding(0) var<storage, read> activity: array<f32>;
@group(0) @binding(1) var<storage, read> state: array<u32>;
@group(0) @binding(2) var<storage, read_write> out: array<u32>;
@group(0) @binding(3) var<uniform> params: Params;

var<workgroup> s_act: array<f32, 256>;
var<workgroup> s_slot: array<u32, 256>;

@compute @workgroup_size(256)
fn coldest(@builtin(local_invocation_index) lid: u32) {
    var act = 1.0e30;
    var slot = 0xffffffffu;
    if (lid < params.slots && state[lid] != 0u) {
        act = activity[lid];
        slot = lid;
    }
    s_act[lid] = act;
    s_slot[lid] = slot;
    workgroupBarrier();
    for (var stride = 128u; stride > 0u; stride = stride / 2u) {
        if (lid < stride) {
            let other_act = s_act[lid + stride];
            let other_slot = s_slot[lid + stride];
            if (other_act < s_act[lid] || (other_act == s_act[lid] && other_slot < s_slot[lid])) {
                s_act[lid] = other_act;
                s_slot[lid] = other_slot;
            }
        }
        workgroupBarrier();
    }
    if (lid == 0u) {
        out[0] = s_slot[0];
    }
}
"#;

/// GPU coldest-active-slot reduction.
pub struct BrickEvictGpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::ComputePipeline,
    bind_group: wgpu::BindGroup,
    out: wgpu::Buffer,
    readback: wgpu::Buffer,
    slots: usize,
}

impl BrickEvictGpu {
    pub fn new(table: &BrickTable) -> Result<Self, String> {
        let slots = table.slot_count();
        if slots > 256 {
            return Err(format!(
                "GPU eviction supports at most 256 brick slots, got {slots}"
            ));
        }
        let activities: Vec<f32> = (0..slots)
            .map(|index| {
                table
                    .slot_at(index)
                    .map(|slot| slot.activity)
                    .unwrap_or(0.0)
            })
            .collect();
        let states: Vec<u32> = (0..slots)
            .map(|index| {
                table
                    .slot_at(index)
                    .map(|slot| u32::from(slot.state == crate::brick::BrickState::Active))
                    .unwrap_or(0)
            })
            .collect();
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: None,
            force_fallback_adapter: false,
            apply_limit_buckets: false,
        }))
        .map_err(|error| format!("no GPU adapter: {error}"))?;
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("dzog brick evict"),
            required_features: wgpu::Features::empty(),
            required_limits: wgpu::Limits::downlevel_defaults(),
            experimental_features: wgpu::ExperimentalFeatures::disabled(),
            memory_hints: wgpu::MemoryHints::Performance,
            trace: wgpu::Trace::Off,
        }))
        .map_err(|error| format!("no GPU device: {error}"))?;
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("dzog brick evict"),
            source: wgpu::ShaderSource::Wgsl(std::borrow::Cow::Borrowed(EVICT_SHADER)),
        });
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
            label: Some("dzog brick evict layout"),
            entries: &[
                entry(0, true),
                entry(1, true),
                entry(2, false),
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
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
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("dzog brick evict pipeline layout"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("dzog brick evict pipeline"),
            layout: Some(&pipeline_layout),
            module: &module,
            entry_point: Some("coldest"),
            compilation_options: Default::default(),
            cache: None,
        });
        let capacity = slots.max(1);
        let activity = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog brick evict activity"),
            size: (capacity * 4) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.write_buffer(&activity, 0, cast_slice(&activities));
        let state = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog brick evict state"),
            size: (capacity * 4) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.write_buffer(&state, 0, cast_slice(&states));
        let out = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog brick evict out"),
            size: 4,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog brick evict readback"),
            size: 4,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let params = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog brick evict params"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut bytes = [0u8; 16];
        bytes[0..4].copy_from_slice(&(slots as u32).to_le_bytes());
        queue.write_buffer(&params, 0, &bytes);
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("dzog brick evict bind"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: activity.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: state.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: out.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: params.as_entire_binding(),
                },
            ],
        });
        Ok(Self {
            device,
            queue,
            pipeline,
            bind_group,
            out,
            readback,
            slots,
        })
    }

    pub fn coldest(&mut self) -> Result<Option<usize>, String> {
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("dzog brick evict"),
            });
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("dzog brick evict pass"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.bind_group, &[]);
            pass.dispatch_workgroups(1, 1, 1);
        }
        encoder.copy_buffer_to_buffer(&self.out, 0, &self.readback, 0, 4);
        self.queue.submit(Some(encoder.finish()));
        let slice = self.readback.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|error| format!("GPU poll failed: {error}"))?;
        let mapped = slice
            .get_mapped_range()
            .map_err(|error| format!("GPU map failed: {error}"))?;
        let slot = u32::from_le_bytes([mapped[0], mapped[1], mapped[2], mapped[3]]);
        drop(mapped);
        self.readback.unmap();
        if slot == u32::MAX || slot as usize >= self.slots {
            Ok(None)
        } else {
            Ok(Some(slot as usize))
        }
    }
}

#[cfg(test)]
mod decay_tests {
    use super::*;

    #[test]
    fn gpu_decay_matches_cpu() {
        let mut table = BrickTable::new([64, 64]).unwrap();
        table.activate(BrickKey { x: 0, y: 0 }, 4.0).unwrap();
        table.activate(BrickKey { x: 1, y: 1 }, 1.0).unwrap();
        let mut cpu = table.clone();
        cpu.decay_activity(0.5, 2.0).unwrap();
        let expected: Vec<f32> = (0..cpu.slot_count())
            .map(|index| cpu.slot_at(index).unwrap().activity)
            .collect();
        let mut gpu = match BrickDecayGpu::new(&table) {
            Ok(gpu) => gpu,
            Err(error) => {
                eprintln!("GPU decay parity skipped: {error}");
                return;
            }
        };
        let got = gpu.decay(0.5, 2.0).unwrap();
        for (got, expected) in got.iter().zip(&expected) {
            assert!((got - expected).abs() < 1.0e-6, "{got} vs {expected}");
        }
    }

    #[test]
    fn gpu_coldest_matches_cpu() {
        let mut table = BrickTable::new([64, 64]).unwrap();
        table.activate(BrickKey { x: 0, y: 0 }, 4.0).unwrap();
        table.activate(BrickKey { x: 1, y: 1 }, 1.0).unwrap();
        table.activate(BrickKey { x: 2, y: 2 }, 2.0).unwrap();
        let cpu_cold = table.coldest_active().map(|(slot, _, _)| slot);
        let mut gpu = match BrickEvictGpu::new(&table) {
            Ok(gpu) => gpu,
            Err(error) => {
                eprintln!("GPU eviction parity skipped: {error}");
                return;
            }
        };
        assert_eq!(gpu.coldest().unwrap(), cpu_cold);
        let key = table.evict_coldest().unwrap();
        assert_eq!(key, Some(BrickKey { x: 1, y: 1 }));
    }
}
