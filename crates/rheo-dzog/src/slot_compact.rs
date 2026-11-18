//! Shared GPU prefix-sum compaction for brick slot flags.

use bytemuck::cast_slice;

const COMPACT_LOCAL_SHADER: &str = r#"
struct Params {
    slots: u32,
    blocks: u32,
    _pad0: u32,
    _pad1: u32,
};

@group(0) @binding(0) var<storage, read> flags: array<u32>;
@group(0) @binding(1) var<storage, read_write> local_prefix: array<u32>;
@group(0) @binding(2) var<storage, read_write> block_totals: array<u32>;
@group(0) @binding(3) var<uniform> params: Params;

var<workgroup> scan: array<u32, 256>;

@compute @workgroup_size(256)
fn local_scan(@builtin(workgroup_id) wid: vec3<u32>, @builtin(local_invocation_index) lid: u32) {
    let index = wid.x * 256u + lid;
    let flag = select(0u, 1u, index < params.slots && flags[index] != 0u);
    scan[lid] = flag;
    workgroupBarrier();
    for (var offset = 1u; offset < 256u; offset = offset * 2u) {
        var value = 0u;
        if (lid >= offset) {
            value = scan[lid - offset];
        }
        workgroupBarrier();
        if (lid >= offset) {
            scan[lid] = scan[lid] + value;
        }
        workgroupBarrier();
    }
    local_prefix[index] = scan[lid] - flag;
    if (lid == 255u) {
        block_totals[wid.x] = scan[255];
    }
}
"#;

const COMPACT_BLOCK_SHADER: &str = r#"
struct Params {
    slots: u32,
    blocks: u32,
    _pad0: u32,
    _pad1: u32,
};

@group(0) @binding(0) var<storage, read> block_totals: array<u32>;
@group(0) @binding(1) var<storage, read_write> block_offsets: array<u32>;
@group(0) @binding(2) var<storage, read_write> count_out: array<u32>;
@group(0) @binding(3) var<uniform> params: Params;

var<workgroup> scan: array<u32, 256>;

@compute @workgroup_size(256)
fn block_scan(@builtin(local_invocation_index) lid: u32) {
    let value = select(0u, block_totals[lid], lid < params.blocks);
    scan[lid] = value;
    workgroupBarrier();
    for (var offset = 1u; offset < 256u; offset = offset * 2u) {
        var carry = 0u;
        if (lid >= offset) {
            carry = scan[lid - offset];
        }
        workgroupBarrier();
        if (lid >= offset) {
            scan[lid] = scan[lid] + carry;
        }
        workgroupBarrier();
    }
    if (lid < params.blocks) {
        block_offsets[lid] = scan[lid] - value;
    }
    if (lid == 0u) {
        count_out[0] = scan[255];
    }
}
"#;

const COMPACT_SCATTER_SHADER: &str = r#"
struct Params {
    slots: u32,
    blocks: u32,
    _pad0: u32,
    _pad1: u32,
};

@group(0) @binding(0) var<storage, read> flags: array<u32>;
@group(0) @binding(1) var<storage, read> local_prefix: array<u32>;
@group(0) @binding(2) var<storage, read> block_offsets: array<u32>;
@group(0) @binding(3) var<storage, read_write> active_out: array<u32>;
@group(0) @binding(4) var<uniform> params: Params;

@compute @workgroup_size(256)
fn scatter(@builtin(workgroup_id) wid: vec3<u32>, @builtin(local_invocation_index) lid: u32) {
    let index = wid.x * 256u + lid;
    if (index >= params.slots) {
        return;
    }
    if (flags[index] != 0u) {
        active_out[block_offsets[wid.x] + local_prefix[index]] = index;
    }
}
"#;

/// Multi-block GPU prefix-sum compaction of a brick table's active slots.
pub(crate) struct SlotCompactGpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
    local_pipeline: wgpu::ComputePipeline,
    block_pipeline: wgpu::ComputePipeline,
    scatter_pipeline: wgpu::ComputePipeline,
    local_bind: wgpu::BindGroup,
    block_bind: wgpu::BindGroup,
    scatter_bind: wgpu::BindGroup,
    active: wgpu::Buffer,
    count: wgpu::Buffer,
    active_readback: wgpu::Buffer,
    count_readback: wgpu::Buffer,
    slots: usize,
    blocks: usize,
}

impl SlotCompactGpu {
    pub(crate) fn new(flags: &[u32]) -> Result<Self, String> {
        let slots = flags.len();
        if slots == 0 {
            return Err("cannot compact an empty slot table".into());
        }
        let blocks = slots.div_ceil(256);
        if blocks > 256 {
            return Err(format!(
                "GPU prefix compaction supports at most 65,536 brick slots, got {slots}"
            ));
        }
        let padded = blocks * 256;
        let mut padded_flags = vec![0u32; padded];
        padded_flags[..slots].copy_from_slice(flags);
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: None,
            force_fallback_adapter: false,
            apply_limit_buckets: false,
        }))
        .map_err(|error| format!("no GPU adapter: {error}"))?;
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("dzog brick compact"),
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
        let local_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("dzog brick compact local layout"),
            entries: &[entry(0, true), entry(1, false), entry(2, false), uniform(3)],
        });
        let block_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("dzog brick compact block layout"),
            entries: &[entry(0, true), entry(1, false), entry(2, false), uniform(3)],
        });
        let scatter_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("dzog brick compact scatter layout"),
            entries: &[
                entry(0, true),
                entry(1, true),
                entry(2, true),
                entry(3, false),
                uniform(4),
            ],
        });
        let pipeline = |layout: &wgpu::BindGroupLayout, source: &str, name: &str| {
            let shader = module(name, source);
            let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(name),
                bind_group_layouts: &[Some(layout)],
                immediate_size: 0,
            });
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(name),
                layout: Some(&pipeline_layout),
                module: &shader,
                entry_point: Some(name),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        let local_pipeline = pipeline(&local_layout, COMPACT_LOCAL_SHADER, "local_scan");
        let block_pipeline = pipeline(&block_layout, COMPACT_BLOCK_SHADER, "block_scan");
        let scatter_pipeline = pipeline(&scatter_layout, COMPACT_SCATTER_SHADER, "scatter");

        let flags_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog brick flags"),
            size: (padded * 4) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.write_buffer(&flags_buffer, 0, cast_slice(&padded_flags));
        let local_prefix = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog brick local prefix"),
            size: (padded * 4) as u64,
            usage: wgpu::BufferUsages::STORAGE,
            mapped_at_creation: false,
        });
        let block_totals = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog brick block totals"),
            size: (blocks * 4) as u64,
            usage: wgpu::BufferUsages::STORAGE,
            mapped_at_creation: false,
        });
        let block_offsets = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog brick block offsets"),
            size: (blocks * 4) as u64,
            usage: wgpu::BufferUsages::STORAGE,
            mapped_at_creation: false,
        });
        let active = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog brick active"),
            size: (slots * 4) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let count = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog brick count"),
            size: 4,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let params = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog brick compact params"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut params_bytes = [0u8; 16];
        params_bytes[0..4].copy_from_slice(&(slots as u32).to_le_bytes());
        params_bytes[4..8].copy_from_slice(&(blocks as u32).to_le_bytes());
        queue.write_buffer(&params, 0, &params_bytes);
        let active_readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog brick active readback"),
            size: (slots * 4) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let count_readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog brick count readback"),
            size: 4,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let local_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("dzog brick compact local bind"),
            layout: &local_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: flags_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: local_prefix.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: block_totals.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: params.as_entire_binding(),
                },
            ],
        });
        let block_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("dzog brick compact block bind"),
            layout: &block_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: block_totals.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: block_offsets.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: count.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: params.as_entire_binding(),
                },
            ],
        });
        let scatter_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("dzog brick compact scatter bind"),
            layout: &scatter_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: flags_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: local_prefix.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: block_offsets.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: active.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: params.as_entire_binding(),
                },
            ],
        });
        Ok(Self {
            device,
            queue,
            local_pipeline,
            block_pipeline,
            scatter_pipeline,
            local_bind,
            block_bind,
            scatter_bind,
            active,
            count,
            active_readback,
            count_readback,
            slots,
            blocks,
        })
    }

    /// Dispatch the multi-block prefix-sum compaction and return active slots.
    pub(crate) fn compact(&mut self) -> Result<Vec<usize>, String> {
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("dzog brick compact"),
            });
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("dzog brick compact local"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.local_pipeline);
            pass.set_bind_group(0, &self.local_bind, &[]);
            pass.dispatch_workgroups(self.blocks as u32, 1, 1);
        }
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("dzog brick compact block"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.block_pipeline);
            pass.set_bind_group(0, &self.block_bind, &[]);
            pass.dispatch_workgroups(1, 1, 1);
        }
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("dzog brick compact scatter"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.scatter_pipeline);
            pass.set_bind_group(0, &self.scatter_bind, &[]);
            pass.dispatch_workgroups(self.blocks as u32, 1, 1);
        }
        encoder.copy_buffer_to_buffer(
            &self.active,
            0,
            &self.active_readback,
            0,
            (self.slots * 4) as u64,
        );
        encoder.copy_buffer_to_buffer(&self.count, 0, &self.count_readback, 0, 4);
        self.queue.submit(Some(encoder.finish()));
        let active_slice = self.active_readback.slice(..);
        let count_slice = self.count_readback.slice(..);
        active_slice.map_async(wgpu::MapMode::Read, |_| {});
        count_slice.map_async(wgpu::MapMode::Read, |_| {});
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|error| format!("GPU poll failed: {error}"))?;
        let active_mapped = active_slice
            .get_mapped_range()
            .map_err(|error| format!("GPU map failed: {error}"))?;
        let count_mapped = count_slice
            .get_mapped_range()
            .map_err(|error| format!("GPU count map failed: {error}"))?;
        let count = u32::from_le_bytes([
            count_mapped[0],
            count_mapped[1],
            count_mapped[2],
            count_mapped[3],
        ]) as usize;
        let active_bytes: &[u8] = &active_mapped;
        let active_values: &[u32] = cast_slice(active_bytes);
        let result = active_values[..count.min(self.slots)]
            .iter()
            .map(|&index| index as usize)
            .collect();
        drop(active_mapped);
        drop(count_mapped);
        self.active_readback.unmap();
        self.count_readback.unmap();
        Ok(result)
    }
}
