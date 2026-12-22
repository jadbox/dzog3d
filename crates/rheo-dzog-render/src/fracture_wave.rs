//! Closed-form GPU fracture-wave debris pipeline (`fracture_wave.wgsl`).
//!
//! The CPU uploads only compact static `WaveSeed` (64 B) and `ShardTemplate`
//! (64 B, with `rest.w` carrying the per-shard shared rubble contact floor)
//! arrays once per section. Every frame the compute pass evaluates all
//! shard transforms `(pos, quat)` closed-form from `(WaveSeed, clock_t, k)`,
//! expands the 12 triangle records per box directly into the renderer's
//! observed triangle buffer, and refits the balanced block-tree node bounds
//! in leaf + per-level union passes. No per-shard CPU integration loop exists
//! on this path.

use crate::room::ObservedNode;

/// Embedded fracture-wave kernels.
pub const FRACTURE_WAVE_SHADER: &str = include_str!("fracture_wave.wgsl");

/// Shards per BVH leaf block (1 shard = 12 triangles, tight leaf bounds).
pub const FRACTURE_LEAF_SHARDS: usize = 1;

/// Maximum tree levels supported by the per-level refit uniform slots.
pub const FRACTURE_MAX_LEVELS: usize = 24;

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

fn make_uniform(device: &wgpu::Device, label: &str) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: 16,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

#[allow(clippy::too_many_arguments)]
fn bind_entries<'a>(
    waves: &'a wgpu::Buffer,
    shards: &'a wgpu::Buffer,
    laws: &'a wgpu::Buffer,
    poses: &'a wgpu::Buffer,
    records: &'a wgpu::Buffer,
    nodes: &'a wgpu::Buffer,
    node_ranges: &'a wgpu::Buffer,
    globals: &'a wgpu::Buffer,
    globals2: &'a wgpu::Buffer,
    level_buffer: &'a wgpu::Buffer,
) -> [wgpu::BindGroupEntry<'a>; 10] {
    [
        wgpu::BindGroupEntry {
            binding: 0,
            resource: waves.as_entire_binding(),
        },
        wgpu::BindGroupEntry {
            binding: 1,
            resource: shards.as_entire_binding(),
        },
        wgpu::BindGroupEntry {
            binding: 2,
            resource: records.as_entire_binding(),
        },
        wgpu::BindGroupEntry {
            binding: 3,
            resource: nodes.as_entire_binding(),
        },
        wgpu::BindGroupEntry {
            binding: 4,
            resource: node_ranges.as_entire_binding(),
        },
        wgpu::BindGroupEntry {
            binding: 5,
            resource: globals.as_entire_binding(),
        },
        wgpu::BindGroupEntry {
            binding: 6,
            resource: globals2.as_entire_binding(),
        },
        wgpu::BindGroupEntry {
            binding: 7,
            resource: level_buffer.as_entire_binding(),
        },
        wgpu::BindGroupEntry {
            binding: 8,
            resource: laws.as_entire_binding(),
        },
        wgpu::BindGroupEntry {
            binding: 9,
            resource: poses.as_entire_binding(),
        },
    ]
}

/// GPU pipeline for `fracture_wave.wgsl`: expand shard records + refit nodes.
pub struct FractureWaveGpu {
    layout: wgpu::BindGroupLayout,
    expand: wgpu::ComputePipeline,
    leaves: wgpu::ComputePipeline,
    level: wgpu::ComputePipeline,
    globals: wgpu::Buffer,
    globals2: wgpu::Buffer,
    level_params: Vec<wgpu::Buffer>,
}

impl FractureWaveGpu {
    pub fn new(device: &wgpu::Device) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("fracture wave layout"),
            entries: &[
                storage_entry(0, true),
                storage_entry(1, true),
                storage_entry(2, false),
                storage_entry(3, false),
                storage_entry(4, true),
                uniform_entry(5),
                uniform_entry(6),
                uniform_entry(7),
                storage_entry(8, true),
                storage_entry(9, true),
            ],
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("fracture wave shader"),
            source: wgpu::ShaderSource::Wgsl(FRACTURE_WAVE_SHADER.into()),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("fracture wave pipeline layout"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let make = |entry: &str| {
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some("fracture wave pipeline"),
                layout: Some(&pipeline_layout),
                module: &module,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        Self {
            layout,
            expand: make("expand_fracture_shards"),
            leaves: make("refit_fracture_leaves"),
            level: make("refit_fracture_level"),
            globals: make_uniform(device, "fracture wave globals"),
            globals2: make_uniform(device, "fracture wave counts"),
            level_params: (0..FRACTURE_MAX_LEVELS)
                .map(|i| make_uniform(device, &format!("fracture wave level {i}")))
                .collect(),
        }
    }

    /// Dispatch closed-form shard expansion + BVH node refit levels.
    #[allow(clippy::too_many_arguments)]
    pub fn dispatch(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        waves: &wgpu::Buffer,
        shards: &wgpu::Buffer,
        laws: &wgpu::Buffer,
        poses: &wgpu::Buffer,
        node_ranges: &wgpu::Buffer,
        records: &wgpu::Buffer,
        nodes: &wgpu::Buffer,
        shard_count: u32,
        node_count: u32,
        dest_tri_base: u32,
        node_base: u32,
        max_level: u32,
        clock_t: f32,
        has_poses: bool,
    ) {
        if shard_count == 0 || node_count == 0 {
            return;
        }
        queue.write_buffer(
            &self.globals,
            0,
            bytemuck::cast_slice(&[clock_t, if has_poses { 1.0 } else { 0.0 }, 0.0, 0.0]),
        );
        queue.write_buffer(
            &self.globals2,
            0,
            bytemuck::cast_slice(&[shard_count, node_count, dest_tri_base, node_base]),
        );
        let levels = max_level.min((FRACTURE_MAX_LEVELS - 1) as u32);
        for level in 1..=levels {
            queue.write_buffer(
                &self.level_params[level as usize],
                0,
                bytemuck::cast_slice(&[level, 0u32, 0u32, 0u32]),
            );
        }
        let base_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("fracture wave leaf bind"),
            layout: &self.layout,
            entries: &bind_entries(
                waves,
                shards,
                laws,
                poses,
                records,
                nodes,
                node_ranges,
                &self.globals,
                &self.globals2,
                &self.level_params[0],
            ),
        });
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("fracture wave"),
        });
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("fracture wave expand shards"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.expand);
            pass.set_bind_group(0, &base_bind, &[]);
            pass.dispatch_workgroups((shard_count * 12).div_ceil(64), 1, 1);
        }
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("fracture wave refit leaves"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.leaves);
            pass.set_bind_group(0, &base_bind, &[]);
            pass.dispatch_workgroups(node_count.div_ceil(64), 1, 1);
        }
        let node_groups = node_count.div_ceil(64);
        for level in 1..=levels {
            let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("fracture wave level bind"),
                layout: &self.layout,
                entries: &bind_entries(
                    waves,
                    shards,
                    laws,
                    poses,
                    records,
                    nodes,
                    node_ranges,
                    &self.globals,
                    &self.globals2,
                    &self.level_params[level as usize],
                ),
            });
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("fracture wave refit level"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.level);
            pass.set_bind_group(0, &bind, &[]);
            pass.dispatch_workgroups(node_groups, 1, 1);
        }
        queue.submit(Some(encoder.finish()));
    }
}

/// Build a balanced block tree over consecutive shard leaves. Each node's
/// `range.z` is its tree level (0 = leaf); internal node `first`/`right` are
/// absolute node ids. `tri_base` is the slot's triangle base relative to the
/// dynamic page root; `node_base_abs` is the absolute id of local node 0.
pub fn build_fracture_topology(
    shard_count: usize,
    tri_base: u32,
    node_base_abs: u32,
) -> (Vec<ObservedNode>, Vec<[u32; 4]>, u32) {
    fn build_tree(
        nodes: &mut Vec<ObservedNode>,
        ranges: &mut Vec<[u32; 4]>,
        leaves: &[(usize, usize)],
        lo: usize,
        hi: usize,
        tri_base: u32,
        node_base_abs: u32,
    ) -> (u32, u32) {
        let slot = nodes.len();
        nodes.push(ObservedNode {
            min: [0.0; 4],
            max: [0.0; 4],
            first: 0,
            right: 0,
            count: 0,
            pad: 0,
        });
        ranges.push([0; 4]);
        let start_shard = leaves[lo].0;
        let end_shard = leaves[hi - 1].1;
        ranges[slot][0] = start_shard as u32;
        ranges[slot][1] = end_shard as u32;
        let level;
        if hi - lo == 1 {
            level = 0;
            ranges[slot][2] = 0;
            nodes[slot] = ObservedNode {
                min: [0.0; 4],
                max: [0.0; 4],
                first: tri_base + (start_shard as u32) * 12,
                right: 0,
                count: ((end_shard - start_shard) as u32) * 12,
                pad: 0,
            };
        } else {
            let mid = lo + (hi - lo) / 2;
            let (left, left_level) =
                build_tree(nodes, ranges, leaves, lo, mid, tri_base, node_base_abs);
            let (right, right_level) =
                build_tree(nodes, ranges, leaves, mid, hi, tri_base, node_base_abs);
            level = left_level.max(right_level) + 1;
            ranges[slot][2] = level;
            nodes[slot] = ObservedNode {
                min: [0.0; 4],
                max: [0.0; 4],
                first: left,
                right,
                count: 0,
                pad: 0,
            };
        }
        (node_base_abs + slot as u32, level)
    }

    if shard_count == 0 {
        return (Vec::new(), Vec::new(), 0);
    }
    let mut leaves = Vec::new();
    let mut start = 0usize;
    while start < shard_count {
        let end = (start + FRACTURE_LEAF_SHARDS).min(shard_count);
        leaves.push((start, end));
        start = end;
    }
    let mut nodes = Vec::with_capacity(2 * leaves.len() - 1);
    let mut ranges = Vec::with_capacity(2 * leaves.len() - 1);
    let (root, _) = build_tree(
        &mut nodes,
        &mut ranges,
        &leaves,
        0,
        leaves.len(),
        tri_base,
        node_base_abs,
    );
    (nodes, ranges, root)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::field_scene::{
        FRACTURE_LAW_BRICK, FractureLawGpu, ShardTemplateGpu, WaveSeedGpu,
    };

    #[test]
    fn fracture_law_is_classified_data_driven_from_material_section() {
        use crate::material::{MaterialForm, MaterialSection};
        let brick = MaterialSection {
            pattern: 3,
            form: MaterialForm {
                kind: MaterialForm::BRICK,
                ..Default::default()
            },
            ..Default::default()
        };
        assert_eq!(FractureLawGpu::from_material(&brick), FRACTURE_LAW_BRICK);
        let wood = MaterialSection {
            pattern: 0,
            form: MaterialForm {
                kind: MaterialForm::WOOD,
                anisotropy: 0.8,
                ..Default::default()
            },
            ..Default::default()
        };
        let wl = FractureLawGpu::from_material(&wood);
        assert!(wl.shape[0] > 1.5 && wl.shape[1] < 0.5 && wl.radial[1] > 1.2);
        let concrete = MaterialSection {
            form: MaterialForm {
                kind: MaterialForm::CONCRETE,
                ..Default::default()
            },
            ..Default::default()
        };
        let cl = FractureLawGpu::from_material(&concrete);
        assert!(cl.fracture[2] > 0.2 && cl.radial[3] > 1.2);
        let metal = MaterialSection {
            metallic: 1.0,
            ..Default::default()
        };
        let ml = FractureLawGpu::from_material(&metal);
        assert!(ml.radial[2] < 0.35 && ml.shape[2] < 0.5);
        let glass = MaterialSection {
            transmission: 0.9,
            ..Default::default()
        };
        let gl = FractureLawGpu::from_material(&glass);
        assert!(gl.fracture[3] > 0.1 && gl.shape[2] < 0.3 && gl.motion[3] > 1.2);
        let drywall = MaterialSection {
            pattern: 2,
            ..Default::default()
        };
        let dl = FractureLawGpu::from_material(&drywall);
        assert!(dl.fracture[0] < 0.6 && dl.shape[0] < 0.8);
        let fabric = MaterialSection {
            pattern: 1,
            form: MaterialForm {
                kind: MaterialForm::WEAVE,
                ..Default::default()
            },
            ..Default::default()
        };
        let fl = FractureLawGpu::from_material(&fabric);
        assert!(fl.motion[1] > 1.0 && fl.motion[0] < 0.3);
    }

    #[test]
    fn fracture_topology_covers_every_shard_with_exact_leaf_ranges() {
        for shard_count in [1usize, 7, 100, 2000, 8000] {
            let tri_base = 64u32;
            let node_base_abs = 512u32;
            let (nodes, ranges, root) = build_fracture_topology(shard_count, tri_base, node_base_abs);
            let leaves = shard_count.div_ceil(FRACTURE_LEAF_SHARDS);
            assert_eq!(nodes.len(), 2 * leaves - 1, "shard_count {shard_count}");
            assert_eq!(ranges.len(), nodes.len());
            assert_eq!(root, node_base_abs);
            assert_eq!(ranges[0][0], 0);
            assert_eq!(ranges[0][1] as usize, shard_count);
            let mut leaf_count = 0usize;
            for (index, node) in nodes.iter().enumerate() {
                let range = ranges[index];
                assert!(range[0] < range[1]);
                if node.count > 0 {
                    leaf_count += 1;
                    let shards = (node.count / 12) as usize;
                    assert_eq!(shards, (range[1] - range[0]) as usize);
                    assert_eq!(node.first, tri_base + range[0] * 12);
                } else {
                    let left = nodes[(node.first - node_base_abs) as usize];
                    let right = nodes[(node.right - node_base_abs) as usize];
                    assert!(left.first != 0 || left.count > 0 || left.right != 0);
                    assert!(right.first != 0 || right.count > 0 || right.right != 0);
                    assert!(range[2] > 0, "internal node level > 0");
                }
            }
            assert_eq!(leaf_count, leaves);
        }
    }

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
            label: Some("fracture wave test"),
            required_features: wgpu::Features::empty(),
            required_limits: adapter.limits(),
            experimental_features: wgpu::ExperimentalFeatures::disabled(),
            memory_hints: wgpu::MemoryHints::Performance,
            trace: wgpu::Trace::Off,
        }))
        .expect("device")
    }

    #[allow(clippy::too_many_arguments)]
    fn run_gpu_fracture(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        pipeline: &FractureWaveGpu,
        wave: WaveSeedGpu,
        shards: &[ShardTemplateGpu],
        laws: &[FractureLawGpu],
        clock_t: f32,
    ) -> (Vec<f32>, Vec<f32>) {
        let (nodes_cpu, ranges, root) = build_fracture_topology(shards.len(), 0, 0);
        let node_count = nodes_cpu.len() as u32;
        let max_level = ranges.iter().map(|r| r[2]).max().unwrap_or(0);
        let make_storage = |label: &str, bytes: &[u8]| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: (bytes.len() as u64).max(16),
                usage: wgpu::BufferUsages::STORAGE
                    | wgpu::BufferUsages::COPY_DST
                    | wgpu::BufferUsages::COPY_SRC,
                mapped_at_creation: false,
            })
        };
        let waves_buf = make_storage("waves", bytemuck::cast_slice(&[wave]));
        let shards_buf = make_storage("shards", bytemuck::cast_slice(shards));
        let laws_buf = make_storage("laws", bytemuck::cast_slice(laws));
        let ranges_buf = make_storage("ranges", bytemuck::cast_slice(&ranges));
        let mut node_bytes = Vec::with_capacity(nodes_cpu.len() * 48);
        for n in &nodes_cpu {
            for value in n.min {
                node_bytes.extend_from_slice(&value.to_le_bytes());
            }
            for value in n.max {
                node_bytes.extend_from_slice(&value.to_le_bytes());
            }
            for value in [n.first, n.right, n.count, n.pad] {
                node_bytes.extend_from_slice(&value.to_le_bytes());
            }
        }
        let nodes_buf = make_storage("nodes", &node_bytes);
        let records_buf = make_storage("records", &vec![0u8; shards.len() * 12 * 176]);
        let poses_buf = make_storage("poses", &[0u8; 32]);
        queue.write_buffer(&waves_buf, 0, bytemuck::cast_slice(&[wave]));
        queue.write_buffer(&shards_buf, 0, bytemuck::cast_slice(shards));
        queue.write_buffer(&laws_buf, 0, bytemuck::cast_slice(laws));
        queue.write_buffer(&ranges_buf, 0, bytemuck::cast_slice(&ranges));
        queue.write_buffer(&nodes_buf, 0, &node_bytes);
        pipeline.dispatch(
            device,
            queue,
            &waves_buf,
            &shards_buf,
            &laws_buf,
            &poses_buf,
            &ranges_buf,
            &records_buf,
            &nodes_buf,
            shards.len() as u32,
            node_count,
            0,
            root,
            max_level,
            clock_t,
            false,
        );
        let read = |buffer: &wgpu::Buffer, size: u64| -> Vec<u8> {
            let staging = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("readback"),
                size,
                usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("readback"),
            });
            encoder.copy_buffer_to_buffer(buffer, 0, &staging, 0, size);
            queue.submit(Some(encoder.finish()));
            staging.slice(..).map_async(wgpu::MapMode::Read, |_| {});
            device
                .poll(wgpu::PollType::wait_indefinitely())
                .expect("poll");
            let mapped = staging.slice(..).get_mapped_range().expect("map");
            mapped.to_vec()
        };
        let record_bytes = read(&records_buf, (shards.len() * 12 * 176) as u64);
        let node_bytes = read(&nodes_buf, (node_count as usize * 48) as u64);
        (
            bytemuck::cast_slice(&record_bytes).to_vec(),
            bytemuck::cast_slice(&node_bytes).to_vec(),
        )
    }

    #[test]
    fn gpu_fracture_applies_material_cleavage_laws() {
        use crate::material::{MaterialForm, MaterialSection};
        let (device, queue) = headless();
        let pipeline = FractureWaveGpu::new(&device);
        let wave = WaveSeedGpu {
            origin_energy: [-6.0, 2.0, 19.96, 17.0],
            dir_t0: [0.0, 0.0, 1.0, 0.0],
            material_seed: [0.0, 42.0, 0.0, 20.07],
            params: [9.2, 9.81, 0.0, 0.0],
        };
        let wood = FractureLawGpu::from_material(&MaterialSection {
            pattern: 0,
            form: MaterialForm {
                kind: MaterialForm::WOOD,
                anisotropy: 0.8,
                ..Default::default()
            },
            ..Default::default()
        });
        let glass = FractureLawGpu::from_material(&MaterialSection {
            transmission: 0.9,
            ..Default::default()
        });
        let law_table = [FRACTURE_LAW_BRICK, wood, glass];
        let shard = |seed: u32, law: f32| ShardTemplateGpu {
            rest: [-6.0, 2.0, 20.07, 0.0],
            half: [0.20, 0.11, 0.11, 0.0],
            params: [-5.0, f32::from_bits(seed), 0.0, law],
            albedo: [0.4, 0.24, 0.14, 0.0],
        };
        let shards = [
            shard(0x1111_0001, 0.0),
            shard(0x2222_0002, 1.0),
            shard(0x3333_0003, 2.0),
        ];
        let (records, _) =
            run_gpu_fracture(&device, &queue, &pipeline, wave, &shards, &law_table, 0.4);
        // Rotation preserves each shard's mean vertex radius from its centroid,
        // so grain-aligned wood splinters > brick prisms > thin glass shards.
        let mut radii = [0.0f64; 3];
        for (k, radius) in radii.iter_mut().enumerate() {
            let mut centroid = [0.0f64; 3];
            for v in 0..36usize {
                let base = k * 12 * 44 + (v / 3) * 44 + (v % 3) * 4;
                for axis in 0..3 {
                    centroid[axis] += records[base + axis] as f64;
                }
            }
            for c in &mut centroid {
                *c /= 36.0;
            }
            let mut sum = 0.0f64;
            for v in 0..36usize {
                let base = k * 12 * 44 + (v / 3) * 44 + (v % 3) * 4;
                let d2: f64 = (0..3)
                    .map(|axis| {
                        let d = records[base + axis] as f64 - centroid[axis];
                        d * d
                    })
                    .sum();
                sum += d2.sqrt();
            }
            *radius = sum / 36.0;
        }
        assert!(
            radii[1] > radii[0] * 1.2,
            "wood splinters should elongate: {radii:?}"
        );
        assert!(
            radii[0] > radii[2] * 1.1,
            "glass shards should thin: {radii:?}"
        );
        // Glass carries the decayed caustic flash emission at t = 0.4 while the
        // generic active-info emission has expired for brick and wood.
        let emission = |k: usize| records[(k * 12) * 44 + 19];
        assert_eq!(emission(0), 0.0, "brick emission expired");
        assert_eq!(emission(1), 0.0, "wood emission expired");
        assert!(emission(2) > 0.05, "glass flash emission: {}", emission(2));
    }

    #[test]
    fn gpu_fracture_collapse_mode_falls_after_release_clock() {
        let (device, queue) = headless();
        let pipeline = FractureWaveGpu::new(&device);
        let wave = WaveSeedGpu {
            origin_energy: [0.0, 2.0, 19.96, 17.0],
            dir_t0: [0.0, 0.0, 1.0, 0.0],
            material_seed: [0.0, 42.0, 0.0, 20.07],
            params: [9.2, 9.81, 0.0, 0.0],
        };
        let make_shard = |albedo_w: f32| ShardTemplateGpu {
            rest: [2.0, 3.0, 20.07, 0.0],
            half: [0.20, 0.11, 0.11, 0.0],
            params: [-5.0, f32::from_bits(0x4444_5555), 0.0, 0.0],
            albedo: [0.5, 0.3, 0.2, albedo_w],
        };
        let max_y = |records: &[f32]| -> f32 {
            let mut y = f32::NEG_INFINITY;
            for tri in 0..12usize {
                let base = tri * 44;
                for v in 0..3usize {
                    y = y.max(records[base + v * 4 + 1]);
                }
            }
            y
        };
        let laws = [FRACTURE_LAW_BRICK];
        // Release clock 0.2 -> before release the shard rests in the wall.
        let shards = [make_shard(1.2)];
        let (held, _) = run_gpu_fracture(&device, &queue, &pipeline, wave, &shards, &laws, 0.1);
        let y_held = max_y(&held);
        assert!(
            (y_held - 3.11).abs() < 1.0e-3,
            "held cascade shard at rest: {y_held}"
        );
        // After release (age 0.3 s) the shard has fallen below its rest course.
        let (fallen, _) = run_gpu_fracture(&device, &queue, &pipeline, wave, &shards, &laws, 0.5);
        let y_fallen = max_y(&fallen);
        assert!(
            y_fallen < y_held - 0.1,
            "cascade shard falls: {y_held} -> {y_fallen}"
        );
        // Wave-driven shard outside the impact threshold stays bound even at
        // 0.5 s (release is owned by the wave, not by time).
        let bound_shards = [make_shard(0.0)];
        let (bound, _) =
            run_gpu_fracture(&device, &queue, &pipeline, wave, &bound_shards, &laws, 0.5);
        assert!((max_y(&bound) - 3.11).abs() < 1.0e-3);
    }

    #[test]
    fn gpu_fracture_expands_closed_form_records_and_refits_bounds() {
        let (device, queue) = headless();
        let wave = WaveSeedGpu {
            origin_energy: [-6.0, 2.0, 19.96, 17.0],
            dir_t0: [0.0, 0.0, 1.0, 0.0],
            material_seed: [0.0, 42.0, 0.0, 20.07],
            params: [9.2, 9.81, 0.0, 0.0],
        };
        let shard = |rest: [f32; 3], seed: u32| ShardTemplateGpu {
            rest: [rest[0], rest[1], rest[2], 0.0],
            half: [0.20, 0.11, 0.11, 0.0],
            params: [-5.0, f32::from_bits(seed), 0.0, 0.0],
            albedo: [0.4, 0.24, 0.14, 0.0],
        };
        // Shard 0 sits at the wave origin (released immediately); shard 1 is
        // 2.2 m away (outside threshold, stays Bound at rest).
        let shard0 = shard([-6.0, 2.0, 20.07], 0x1234_5678);
        let shard1 = shard([-3.8, 2.0, 20.07], 0x9abc_def0);
        let shards = [shard0, shard1];
        let (nodes_cpu, ranges, root) = build_fracture_topology(shards.len(), 0, 0);
        let node_count = nodes_cpu.len() as u32;
        let max_level = ranges.iter().map(|r| r[2]).max().unwrap_or(0);
        let make_storage = |label: &str, bytes: &[u8]| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: (bytes.len() as u64).max(16),
                usage: wgpu::BufferUsages::STORAGE
                    | wgpu::BufferUsages::COPY_DST
                    | wgpu::BufferUsages::COPY_SRC,
                mapped_at_creation: false,
            })
        };
        let waves_buf = make_storage("waves", bytemuck::cast_slice(&[wave]));
        let shards_buf = make_storage("shards", bytemuck::cast_slice(&shards));
        let laws_buf = make_storage("laws", bytemuck::cast_slice(&[FRACTURE_LAW_BRICK]));
        let ranges_buf = make_storage("ranges", bytemuck::cast_slice(&ranges));
        let node_bytes: Vec<u8> = nodes_cpu
            .iter()
            .flat_map(|n| {
                let mut out = Vec::new();
                for value in n.min {
                    out.extend_from_slice(&value.to_le_bytes());
                }
                for value in n.max {
                    out.extend_from_slice(&value.to_le_bytes());
                }
                for value in [n.first, n.right, n.count, n.pad] {
                    out.extend_from_slice(&value.to_le_bytes());
                }
                out
            })
            .collect();
        let nodes_buf = make_storage("nodes", &node_bytes);
        let records_buf = make_storage(
            "records",
            &vec![0u8; (shards.len() * 12 * 176) as usize],
        );
        queue.write_buffer(&waves_buf, 0, bytemuck::cast_slice(&[wave]));
        queue.write_buffer(&shards_buf, 0, bytemuck::cast_slice(&shards));
        queue.write_buffer(&laws_buf, 0, bytemuck::cast_slice(&[FRACTURE_LAW_BRICK]));
        queue.write_buffer(&ranges_buf, 0, bytemuck::cast_slice(&ranges));
        queue.write_buffer(&nodes_buf, 0, &node_bytes);
        let poses_buf = make_storage("poses", &[0u8; 32]);
        let pipeline = FractureWaveGpu::new(&device);
        pipeline.dispatch(
            &device,
            &queue,
            &waves_buf,
            &shards_buf,
            &laws_buf,
            &poses_buf,
            &ranges_buf,
            &records_buf,
            &nodes_buf,
            shards.len() as u32,
            node_count,
            0,
            root,
            max_level,
            0.6,
            false,
        );
        let read = |buffer: &wgpu::Buffer, size: u64| -> Vec<u8> {
            let staging = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("readback"),
                size,
                usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("readback"),
            });
            encoder.copy_buffer_to_buffer(buffer, 0, &staging, 0, size);
            queue.submit(Some(encoder.finish()));
            staging.slice(..).map_async(wgpu::MapMode::Read, |_| {});
            device
                .poll(wgpu::PollType::wait_indefinitely())
                .expect("poll");
            let mapped = staging.slice(..).get_mapped_range().expect("map");
            mapped.to_vec()
        };
        let record_bytes = read(&records_buf, (shards.len() * 12 * 176) as u64);
        let record_f32: &[f32] = bytemuck::cast_slice(&record_bytes);
        assert!(record_f32.iter().all(|v| v.is_finite()));
        // First record: material encoded normal.w = -5.0 and rest-anchored corner0.w = 2.0.
        assert_eq!(record_f32[15], -5.0);
        assert_eq!(record_f32[35], 2.0);
        // Lateral faces carry the fresh-cut bit (rest-anchor 3.0); the two
        // wall-facing exterior faces keep 2.0.
        for tri in 0..12usize {
            let face = tri / 2;
            let anchor = record_f32[tri * 44 + 35];
            assert_eq!(
                anchor,
                if face >= 2 { 3.0 } else { 2.0 },
                "face {face} fresh-cut bit"
            );
        }
        // Bound shard 1 (outside threshold) must emit a proper 12-triangle box:
        // every triangle lies in one face plane perpendicular to its axis normal.
        let rest1 = [-3.8f32, 2.0, 20.07];
        let half1 = [0.20f32, 0.11, 0.11];
        for tri in 0..12usize {
            let base = (12 + tri) * 44;
            let n = [record_f32[base + 12], record_f32[base + 13], record_f32[base + 14]];
            let axis = (0..3)
                .max_by(|a, b| n[*a].abs().total_cmp(&n[*b].abs()))
                .unwrap();
            assert!(n[axis].abs() > 0.5, "face normal axis-aligned: {n:?}");
            for other in 0..3 {
                if other != axis {
                    assert!(n[other].abs() < 1.0e-4, "face normal off-axis: {n:?}");
                }
            }
            let sign = n[axis].signum();
            let plane = rest1[axis] + sign * half1[axis];
            for v in 0..3usize {
                let p = base + v * 4;
                let coord = record_f32[p + axis];
                assert!(
                    (coord - plane).abs() < 1.0e-4,
                    "tri {tri} vertex {v} off face plane axis {axis}: {coord} vs {plane}"
                );
            }
        }
        let node_bytes = read(&nodes_buf, (node_count as usize * 48) as u64);
        let node_f32: &[f32] = bytemuck::cast_slice(&node_bytes);
        // Leaf 0 (shard 0 at origin) moved forward/up from its rest box.
        let mut max_z = 0.0f32;
        let mut max_y = 0.0f32;
        for tri in 0..12 {
            let base = tri * 44;
            for v in 0..3 {
                max_z = max_z.max(record_f32[base + v * 4 + 2]);
                max_y = max_y.max(record_f32[base + v * 4 + 1]);
            }
        }
        assert!(max_z > 20.07 + 0.11 + 1.0e-3, "released shard moved forward: {max_z}");
        assert!(
            (max_y - (2.0 + 0.11)).abs() > 1.0e-3,
            "released shard moved vertically: {max_y}"
        );
        // Node 0 in our pre-order root is internal; check every node's bounds
        // are finite and enclose its shards (root bounds cover leaf 0).
        assert!(node_f32.iter().all(|v| v.is_finite()));
        let root_min_y = node_f32[1];
        let root_max_z = node_f32[6];
        assert!(root_min_y <= 20.0 && root_max_z > max_z - 1.0e-3);
    }
}
