//! Standalone capsule-shadow module vs the CPU shadow reference.
//!
//! `cargo run -p rheo-dzog-render --profile fast --example shadow_gpu_reference`

const W: u32 = 256;
const H: u32 = 256;
const WALL_MIN: [f32; 2] = [-6.0, 0.0];
const WALL_MAX: [f32; 2] = [6.0, 6.0];
const LIGHT: [f32; 3] = [0.0, 5.0, 4.0];
const CAPSULE_A: [f32; 3] = [1.0, 1.0, 2.0];
const CAPSULE_B: [f32; 3] = [1.0, 4.0, 2.0];
const CAPSULE_RADIUS: f32 = 0.25;

const SHADER: &str = r#"
struct Params {
    wall_min: vec4<f32>,
    wall_max: vec4<f32>,
    light: vec4<f32>,
    capsule_a: vec4<f32>,
    capsule_b: vec4<f32>,
    dims: vec4<u32>,
};

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var<storage, read_write> mask: array<u32>;

fn ray_segment(ro: vec3<f32>, rd: vec3<f32>, a: vec3<f32>, b: vec3<f32>) -> vec2<f32> {
    let ba = b - a;
    let pa = ro - a;
    let rba = dot(rd, ba);
    let paba = dot(pa, ba);
    let rdra = dot(rd, rd);
    let denom = rdra * dot(ba, ba) - rba * rba;
    let s = select(0.0, clamp((rdra * paba - rba * dot(pa, rd)) / denom, 0.0, 1.0), abs(denom) > 1.0e-6);
    let q = a + ba * s;
    let t = max(dot(q - ro, rd), 0.0);
    return vec2<f32>(length(ro + rd * t - q), t);
}

@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= params.dims.x || id.y >= params.dims.y) {
        return;
    }
    let u = (f32(id.x) + 0.5) / f32(params.dims.x);
    let v = (f32(id.y) + 0.5) / f32(params.dims.y);
    let p = vec3<f32>(
        params.wall_min.x + u * (params.wall_max.x - params.wall_min.x),
        params.wall_min.y + v * (params.wall_max.y - params.wall_min.y),
        0.0,
    );
    let offset = params.light.xyz - p;
    let distance = length(offset);
    var shadow = 0u;
    if (distance > 1.0e-6) {
        let hit = ray_segment(p, offset / distance, params.capsule_a.xyz, params.capsule_b.xyz);
        if (hit.x < params.capsule_a.w && hit.y < distance) {
            shadow = 1u;
        }
    }
    mask[id.y * params.dims.x + id.x] = shadow;
}
"#;

fn cpu_mask() -> Vec<u32> {
    let mut mask = vec![0u32; (W * H) as usize];
    for y in 0..H {
        for x in 0..W {
            let u = (x as f32 + 0.5) / W as f32;
            let v = (y as f32 + 0.5) / H as f32;
            let p = [
                WALL_MIN[0] + u * (WALL_MAX[0] - WALL_MIN[0]),
                WALL_MIN[1] + v * (WALL_MAX[1] - WALL_MIN[1]),
                0.0,
            ];
            let offset = [LIGHT[0] - p[0], LIGHT[1] - p[1], LIGHT[2] - p[2]];
            let distance =
                (offset[0] * offset[0] + offset[1] * offset[1] + offset[2] * offset[2]).sqrt();
            if distance <= 1.0e-6 {
                continue;
            }
            let dir = [
                offset[0] / distance,
                offset[1] / distance,
                offset[2] / distance,
            ];
            let ba = [
                CAPSULE_B[0] - CAPSULE_A[0],
                CAPSULE_B[1] - CAPSULE_A[1],
                CAPSULE_B[2] - CAPSULE_A[2],
            ];
            let pa = [
                p[0] - CAPSULE_A[0],
                p[1] - CAPSULE_A[1],
                p[2] - CAPSULE_A[2],
            ];
            let rba = dir[0] * ba[0] + dir[1] * ba[1] + dir[2] * ba[2];
            let paba = pa[0] * ba[0] + pa[1] * ba[1] + pa[2] * ba[2];
            let rdra = 1.0;
            let denom = rdra * (ba[0] * ba[0] + ba[1] * ba[1] + ba[2] * ba[2]) - rba * rba;
            let s = if denom.abs() <= 1.0e-6 {
                0.0
            } else {
                ((rdra * paba - rba * (pa[0] * dir[0] + pa[1] * dir[1] + pa[2] * dir[2])) / denom)
                    .clamp(0.0, 1.0)
            };
            let q = [
                CAPSULE_A[0] + ba[0] * s,
                CAPSULE_A[1] + ba[1] * s,
                CAPSULE_A[2] + ba[2] * s,
            ];
            let d = [q[0] - p[0], q[1] - p[1], q[2] - p[2]];
            let t = (d[0] * dir[0] + d[1] * dir[1] + d[2] * dir[2]).max(0.0);
            let closest = [p[0] + dir[0] * t, p[1] + dir[1] * t, p[2] + dir[2] * t];
            let off = [closest[0] - q[0], closest[1] - q[1], closest[2] - q[2]];
            let dist = (off[0] * off[0] + off[1] * off[1] + off[2] * off[2]).sqrt();
            if dist < CAPSULE_RADIUS && t < distance {
                mask[(y * W + x) as usize] = 1;
            }
        }
    }
    mask
}

fn main() -> Result<(), String> {
    let cpu = cpu_mask();
    let (device, queue) = headless_device()?;
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("shadow_gpu_reference"),
        source: wgpu::ShaderSource::Wgsl(SHADER.into()),
    });
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("shadow_gpu_reference layout"),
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
                    ty: wgpu::BufferBindingType::Storage { read_only: false },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
        ],
    });
    let params = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("shadow_gpu_reference params"),
        size: 96,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let output = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("shadow_gpu_reference output"),
        size: u64::from(W * H * 4),
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
        mapped_at_creation: false,
    });
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("shadow_gpu_reference readback"),
        size: u64::from(W * H * 4),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut bytes = [0u8; 96];
    let mut write = |offset: usize, values: [f32; 4]| {
        for (axis, value) in values.iter().enumerate() {
            bytes[offset + axis * 4..offset + axis * 4 + 4].copy_from_slice(&value.to_le_bytes());
        }
    };
    write(0, [WALL_MIN[0], WALL_MIN[1], 0.0, 0.0]);
    write(16, [WALL_MAX[0], WALL_MAX[1], 0.0, 0.0]);
    write(32, [LIGHT[0], LIGHT[1], LIGHT[2], 0.0]);
    write(
        48,
        [CAPSULE_A[0], CAPSULE_A[1], CAPSULE_A[2], CAPSULE_RADIUS],
    );
    write(64, [CAPSULE_B[0], CAPSULE_B[1], CAPSULE_B[2], 0.0]);
    for (axis, value) in [W, H, 0, 0].iter().enumerate() {
        bytes[80 + axis * 4..80 + axis * 4 + 4].copy_from_slice(&value.to_le_bytes());
    }
    queue.write_buffer(&params, 0, &bytes);
    let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("shadow_gpu_reference bind"),
        layout: &layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: params.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: output.as_entire_binding(),
            },
        ],
    });
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("shadow_gpu_reference pipeline layout"),
        bind_group_layouts: &[Some(&layout)],
        immediate_size: 0,
    });
    let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some("shadow_gpu_reference pipeline"),
        layout: Some(&pipeline_layout),
        module: &module,
        entry_point: Some("main"),
        compilation_options: Default::default(),
        cache: None,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("shadow_gpu_reference encoder"),
    });
    {
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("shadow_gpu_reference pass"),
            timestamp_writes: None,
        });
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(0, &bind, &[]);
        pass.dispatch_workgroups(W.div_ceil(8), H.div_ceil(8), 1);
    }
    encoder.copy_buffer_to_buffer(&output, 0, &readback, 0, u64::from(W * H * 4));
    queue.submit(Some(encoder.finish()));
    let slice = readback.slice(..);
    slice.map_async(wgpu::MapMode::Read, |_| {});
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .map_err(|error| format!("GPU poll failed: {error}"))?;
    let mapped = slice
        .get_mapped_range()
        .map_err(|error| format!("GPU map failed: {error}"))?;
    let gpu: Vec<u32> = mapped
        .chunks_exact(4)
        .map(|chunk| u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]))
        .collect();
    let mismatch = gpu.iter().zip(&cpu).filter(|(gpu, cpu)| gpu != cpu).count();
    let shadow = gpu.iter().filter(|value| **value != 0).count();
    println!(
        "shadow_gpu_reference: {W}x{H} gpu shadow {shadow} cpu shadow {} mismatch {mismatch}",
        cpu.iter().filter(|value| **value != 0).count()
    );
    if mismatch != 0 {
        return Err(format!("GPU mask differs in {mismatch} cells"));
    }
    Ok(())
}

fn headless_device() -> Result<(wgpu::Device, wgpu::Queue), String> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        compatible_surface: None,
        force_fallback_adapter: false,
        apply_limit_buckets: false,
    }))
    .map_err(|error| format!("no GPU adapter: {error}"))?;
    pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("shadow_gpu_reference"),
        required_features: wgpu::Features::empty(),
        required_limits: wgpu::Limits::default(),
        experimental_features: wgpu::ExperimentalFeatures::disabled(),
        memory_hints: wgpu::MemoryHints::Performance,
        trace: wgpu::Trace::Off,
    }))
    .map_err(|error| format!("no GPU device: {error}"))
}
