//! Headless GPE WGSL kernel (T1.1).
//!
//! Runs the same RK4 step as [`crate::gpe::GpeIntegrator`] on a 2D periodic
//! grid. The GPU path is feature-gated (`gpu`) so the CPU reference stays
//! dependency-light. This is the kernel parity target for the renderer/field
//! integration, not a frame pipeline.

use crate::gpe::{GpeConfig, GpeField, GpeReduce, LuminescenceConfig};
use bytemuck::cast_slice;

const SHADER: &str = r#"
struct Params {
    width: u32,
    height: u32,
    stage: u32,
    _pad0: u32,
    dx: f32,
    dt: f32,
    g: f32,
    sigma: f32,
    fraction: f32,
    _pad1: f32,
    _pad2: f32,
    _pad3: f32,
};

@group(0) @binding(0) var<storage, read_write> state: array<vec2<f32>>;
@group(0) @binding(1) var<storage, read> k_in: array<vec2<f32>>;
@group(0) @binding(2) var<storage, read_write> k_out: array<vec2<f32>>;
@group(0) @binding(3) var<storage, read_write> acc: array<vec2<f32>>;
@group(0) @binding(4) var<storage, read> potential: array<f32>;
@group(0) @binding(5) var<uniform> params: Params;

@compute @workgroup_size(64)
fn stage(@builtin(global_invocation_id) id: vec3<u32>) {
    let index = id.x;
    if (index >= params.width * params.height) {
        return;
    }
    let x = index % params.width;
    let y = index / params.width;
    let xl = select(x - 1u, params.width - 1u, x == 0u);
    let xr = select(x + 1u, 0u, x + 1u == params.width);
    let yd = select(y - 1u, params.height - 1u, y == 0u);
    let yu = select(y + 1u, 0u, y + 1u == params.height);
    let il = y * params.width + xl;
    let ir = y * params.width + xr;
    let idown = yd * params.width + x;
    let iup = yu * params.width + x;

    let base = state[index] + params.fraction * k_in[index];
    let left = state[il] + params.fraction * k_in[il];
    let right = state[ir] + params.fraction * k_in[ir];
    let down = state[idown] + params.fraction * k_in[idown];
    let up = state[iup] + params.fraction * k_in[iup];
    let lap = (left + right + down + up - 4.0 * base) / (params.dx * params.dx);

    let n = dot(base, base);
    let v = potential[index] - params.g * n / (1.0 + params.sigma * n);
    let k = vec2<f32>(-0.5 * lap.y + v * base.y, 0.5 * lap.x - v * base.x);
    k_out[index] = k;
    if (params.stage == 1u) {
        acc[index] = k;
    } else {
        let weight = select(1.0, 2.0, params.stage == 2u || params.stage == 3u);
        acc[index] = acc[index] + weight * k;
    }
}

@compute @workgroup_size(64)
fn finalize(@builtin(global_invocation_id) id: vec3<u32>) {
    let index = id.x;
    if (index >= params.width * params.height) {
        return;
    }
    state[index] = state[index] + (params.dt / 6.0) * acc[index];
}
"#;

const PROBE_SHADER: &str = r#"
struct ProbeParams {
    width: u32,
    height: u32,
    _pad0: u32,
    _pad1: u32,
    dx: f32,
    dy: f32,
    eps: f32,
    _pad2: f32,
};

@group(0) @binding(0) var<storage, read> state: array<vec2<f32>>;
@group(0) @binding(1) var<storage, read_write> out_q: array<f32>;
@group(0) @binding(2) var<uniform> params: ProbeParams;

fn envelope(index: u32) -> f32 {
    let psi = state[index];
    return sqrt(dot(psi, psi) + params.eps * params.eps);
}

@compute @workgroup_size(64)
fn form_probe(@builtin(global_invocation_id) id: vec3<u32>) {
    let index = id.x;
    if (index >= params.width * params.height) {
        return;
    }
    let x = index % params.width;
    let y = index / params.width;
    let xl = select(x - 1u, params.width - 1u, x == 0u);
    let xr = select(x + 1u, 0u, x + 1u == params.width);
    let yd = select(y - 1u, params.height - 1u, y == 0u);
    let yu = select(y + 1u, 0u, y + 1u == params.height);
    let center = envelope(index);
    if (center <= 1.0e-9) {
        out_q[index] = 0.0;
        return;
    }
    let lap = (envelope(y * params.width + xl) + envelope(y * params.width + xr) - 2.0 * center)
        / (params.dx * params.dx)
        + (envelope(yd * params.width + x) + envelope(yu * params.width + x) - 2.0 * center)
        / (params.dy * params.dy);
    out_q[index] = -lap / center;
}
"#;

const VELOCITY_SHADER: &str = r#"
struct AnalysisParams {
    width: u32,
    height: u32,
    dx: f32,
    dy: f32,
};

@group(0) @binding(0) var<storage, read> state: array<vec2<f32>>;
@group(0) @binding(1) var<storage, read_write> out_v: array<vec2<f32>>;
@group(0) @binding(2) var<uniform> params: AnalysisParams;

@compute @workgroup_size(64)
fn velocity(@builtin(global_invocation_id) id: vec3<u32>) {
    let index = id.x;
    if (index >= params.width * params.height) {
        return;
    }
    let x = index % params.width;
    let y = index / params.width;
    let psi = state[index];
    let n = dot(psi, psi);
    if (n <= 1.0e-12) {
        out_v[index] = vec2<f32>(0.0, 0.0);
        return;
    }
    let xl = select(x - 1u, params.width - 1u, x == 0u);
    let xr = select(x + 1u, 0u, x + 1u == params.width);
    let yd = select(y - 1u, params.height - 1u, y == 0u);
    let yu = select(y + 1u, 0u, y + 1u == params.height);
    let left = state[y * params.width + xl];
    let right = state[y * params.width + xr];
    let down = state[yd * params.width + x];
    let up = state[yu * params.width + x];
    let dre_dx = (right.x - left.x) / (2.0 * params.dx);
    let dim_dx = (right.y - left.y) / (2.0 * params.dx);
    let dre_dy = (up.x - down.x) / (2.0 * params.dy);
    let dim_dy = (up.y - down.y) / (2.0 * params.dy);
    out_v[index] = vec2<f32>(
        (psi.x * dim_dx - psi.y * dre_dx) / n,
        (psi.x * dim_dy - psi.y * dre_dy) / n,
    );
}
"#;

const REDUCE_SHADER: &str = r#"
struct AnalysisParams {
    width: u32,
    height: u32,
    dx: f32,
    dy: f32,
};

@group(0) @binding(0) var<storage, read> state: array<vec2<f32>>;
@group(0) @binding(1) var<storage, read_write> out_r: array<f32>;
@group(0) @binding(2) var<uniform> params: AnalysisParams;

var<workgroup> s_norm: array<f32, 64>;
var<workgroup> s_cx: array<f32, 64>;
var<workgroup> s_cy: array<f32, 64>;
var<workgroup> s_peak: array<f32, 64>;

@compute @workgroup_size(64)
fn reduce(@builtin(local_invocation_index) lid: u32) {
    var norm = 0.0;
    var cx = 0.0;
    var cy = 0.0;
    var peak = 0.0;
    let total = params.width * params.height;
    for (var i = lid; i < total; i = i + 64u) {
        let psi = state[i];
        let n = dot(psi, psi);
        let x = f32(i % params.width) * params.dx;
        let y = f32(i / params.width) * params.dy;
        norm = norm + n;
        cx = cx + n * x;
        cy = cy + n * y;
        peak = max(peak, n);
    }
    s_norm[lid] = norm;
    s_cx[lid] = cx;
    s_cy[lid] = cy;
    s_peak[lid] = peak;
    workgroupBarrier();
    for (var stride = 32u; stride > 0u; stride = stride / 2u) {
        if (lid < stride) {
            s_norm[lid] = s_norm[lid] + s_norm[lid + stride];
            s_cx[lid] = s_cx[lid] + s_cx[lid + stride];
            s_cy[lid] = s_cy[lid] + s_cy[lid + stride];
            s_peak[lid] = max(s_peak[lid], s_peak[lid + stride]);
        }
        workgroupBarrier();
    }
    if (lid == 0u) {
        let volume = params.dx * params.dy;
        out_r[0] = s_norm[0] * volume;
        if (s_norm[0] > 0.0) {
            out_r[1] = s_cx[0] / s_norm[0];
            out_r[2] = s_cy[0] / s_norm[0];
        } else {
            out_r[1] = 0.0;
            out_r[2] = 0.0;
        }
        out_r[3] = s_peak[0];
    }
}
"#;

const LUM_SHADER: &str = r#"
struct LumParams {
    width: u32,
    height: u32,
    _pad0: u32,
    _pad1: u32,
    dx: f32,
    dy: f32,
    dt: f32,
    diffusion: f32,
    damping: f32,
    source: f32,
    _pad2: f32,
    _pad3: f32,
};

@group(0) @binding(0) var<storage, read> lum_in: array<f32>;
@group(0) @binding(1) var<storage, read_write> lum_out: array<f32>;
@group(0) @binding(2) var<storage, read> state: array<vec2<f32>>;
@group(0) @binding(3) var<uniform> params: LumParams;

@compute @workgroup_size(64)
fn luminescence(@builtin(global_invocation_id) id: vec3<u32>) {
    let index = id.x;
    if (index >= params.width * params.height) {
        return;
    }
    let x = index % params.width;
    let y = index / params.width;
    let xl = select(x - 1u, params.width - 1u, x == 0u);
    let xr = select(x + 1u, 0u, x + 1u == params.width);
    let yd = select(y - 1u, params.height - 1u, y == 0u);
    let yu = select(y + 1u, 0u, y + 1u == params.height);
    let center = lum_in[index];
    let lap = (lum_in[y * params.width + xl] + lum_in[y * params.width + xr] - 2.0 * center)
        / (params.dx * params.dx)
        + (lum_in[yd * params.width + x] + lum_in[yu * params.width + x] - 2.0 * center)
        / (params.dy * params.dy);
    let n = dot(state[index], state[index]);
    let next =
        center + params.dt * (params.diffusion * lap - params.damping * center + params.source * n);
    lum_out[index] = max(next, 0.0);
}
"#;

pub struct GpeGpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
    stage_pipeline: wgpu::ComputePipeline,
    finalize_pipeline: wgpu::ComputePipeline,
    bind_groups: [wgpu::BindGroup; 5],
    probe_pipeline: wgpu::ComputePipeline,
    probe_bind_group: wgpu::BindGroup,
    probe_params: wgpu::Buffer,
    probe_out: wgpu::Buffer,
    probe_readback: wgpu::Buffer,
    velocity_pipeline: wgpu::ComputePipeline,
    velocity_bind_group: wgpu::BindGroup,
    velocity_params: wgpu::Buffer,
    velocity_out: wgpu::Buffer,
    velocity_readback: wgpu::Buffer,
    reduce_pipeline: wgpu::ComputePipeline,
    reduce_bind_group: wgpu::BindGroup,
    reduce_params: wgpu::Buffer,
    reduce_out: wgpu::Buffer,
    reduce_readback: wgpu::Buffer,
    lum_pipeline: wgpu::ComputePipeline,
    lum_bind_ab: wgpu::BindGroup,
    lum_bind_ba: wgpu::BindGroup,
    lum_params: wgpu::Buffer,
    lum_a: wgpu::Buffer,
    lum_b: wgpu::Buffer,
    lum_readback: wgpu::Buffer,
    lum_current_a: bool,
    state: wgpu::Buffer,
    readback: wgpu::Buffer,
    config: GpeConfig,
    potential: Vec<f32>,
    len: usize,
    workgroups: u32,
}

impl GpeGpu {
    /// Create a headless device and upload a 2D periodic `GpeField`.
    pub fn new(field: &GpeField) -> Result<Self, String> {
        if field.config.dims[2] != 1 {
            return Err("GpeGpu expects a 2D field (dims[2] == 1)".into());
        }
        if !field.config.periodic {
            return Err("GpeGpu currently requires periodic boundaries".into());
        }
        let width = field.config.dims[0];
        let height = field.config.dims[1];
        let len = width
            .checked_mul(height)
            .ok_or_else(|| "GPE dimensions overflow".to_string())?;
        if field.re.len() != len || field.im.len() != len {
            return Err("GPE state length disagrees with dims".into());
        }
        if field.potential.len() != len {
            return Err("GPE potential length disagrees with dims".into());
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
            label: Some("dzog gpe"),
            required_features: wgpu::Features::empty(),
            required_limits: wgpu::Limits::default(),
            experimental_features: wgpu::ExperimentalFeatures::disabled(),
            memory_hints: wgpu::MemoryHints::Performance,
            trace: wgpu::Trace::Off,
        }))
        .map_err(|error| format!("no GPU device: {error}"))?;

        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("dzog gpe kernel"),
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
            label: Some("dzog gpe layout"),
            entries: &[
                entry(0, storage(false)),
                entry(1, storage(true)),
                entry(2, storage(false)),
                entry(3, storage(false)),
                entry(4, storage(true)),
                entry(
                    5,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                ),
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("dzog gpe pipeline layout"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = |entry_point: &str| {
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(entry_point),
                layout: Some(&pipeline_layout),
                module: &module,
                entry_point: Some(entry_point),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        let stage_pipeline = pipeline("stage");
        let finalize_pipeline = pipeline("finalize");

        let probe_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("dzog gpe probe"),
            source: wgpu::ShaderSource::Wgsl(std::borrow::Cow::Borrowed(PROBE_SHADER)),
        });
        let probe_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("dzog gpe probe layout"),
            entries: &[
                entry(0, storage(true)),
                entry(1, storage(false)),
                entry(
                    2,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                ),
            ],
        });
        let probe_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("dzog gpe probe pipeline layout"),
                bind_group_layouts: &[Some(&probe_layout)],
                immediate_size: 0,
            });
        let probe_pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("dzog gpe probe pipeline"),
            layout: Some(&probe_pipeline_layout),
            module: &probe_module,
            entry_point: Some("form_probe"),
            compilation_options: Default::default(),
            cache: None,
        });
        let analysis_pipeline = |label: &str, source: &str, entry: &str| {
            let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some(label),
                source: wgpu::ShaderSource::Wgsl(std::borrow::Cow::Borrowed(source)),
            });
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(entry),
                layout: Some(&probe_pipeline_layout),
                module: &module,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        let velocity_pipeline = analysis_pipeline("dzog gpe velocity", VELOCITY_SHADER, "velocity");
        let reduce_pipeline = analysis_pipeline("dzog gpe reduce", REDUCE_SHADER, "reduce");

        let lum_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("dzog gpe luminescence"),
            source: wgpu::ShaderSource::Wgsl(std::borrow::Cow::Borrowed(LUM_SHADER)),
        });
        let lum_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("dzog gpe luminescence layout"),
            entries: &[
                entry(0, storage(true)),
                entry(1, storage(false)),
                entry(2, storage(true)),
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
        let lum_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("dzog gpe luminescence pipeline layout"),
            bind_group_layouts: &[Some(&lum_layout)],
            immediate_size: 0,
        });
        let lum_pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("dzog gpe luminescence pipeline"),
            layout: Some(&lum_pipeline_layout),
            module: &lum_module,
            entry_point: Some("luminescence"),
            compilation_options: Default::default(),
            cache: None,
        });

        let complex_bytes = (len * 8) as u64;
        let state = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog gpe state"),
            size: complex_bytes,
            usage: wgpu::BufferUsages::STORAGE
                | wgpu::BufferUsages::COPY_DST
                | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let scratch = |label: &str| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: complex_bytes,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let k_a = scratch("dzog gpe k a");
        let k_b = scratch("dzog gpe k b");
        let acc = scratch("dzog gpe acc");
        let potential = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog gpe potential"),
            size: (len * 4) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog gpe readback"),
            size: complex_bytes,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let probe_params = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog gpe probe params"),
            size: 32,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let probe_out = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog gpe probe out"),
            size: (len * 4) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let probe_readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog gpe probe readback"),
            size: (len * 4) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let analysis_params = |label: &str| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: 16,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let velocity_params = analysis_params("dzog gpe velocity params");
        let velocity_out = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog gpe velocity out"),
            size: complex_bytes,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let velocity_readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog gpe velocity readback"),
            size: complex_bytes,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let reduce_params = analysis_params("dzog gpe reduce params");
        let reduce_out = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog gpe reduce out"),
            size: 16,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let reduce_readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog gpe reduce readback"),
            size: 16,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let lum_params = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog gpe luminescence params"),
            size: 48,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let lum_buffer = |label: &str| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: (len * 4) as u64,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
                mapped_at_creation: false,
            })
        };
        let lum_a = lum_buffer("dzog gpe luminescence a");
        let lum_b = lum_buffer("dzog gpe luminescence b");
        let lum_readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog gpe luminescence readback"),
            size: (len * 4) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });

        let pairs: Vec<[f32; 2]> = field
            .re
            .iter()
            .zip(&field.im)
            .map(|(re, im)| [*re, *im])
            .collect();
        queue.write_buffer(&state, 0, cast_slice(&pairs));
        queue.write_buffer(&potential, 0, cast_slice(&field.potential));

        let params = |stage: u32, fraction: f32| {
            let mut bytes = [0u8; 48];
            bytes[0..4].copy_from_slice(&(width as u32).to_le_bytes());
            bytes[4..8].copy_from_slice(&(height as u32).to_le_bytes());
            bytes[8..12].copy_from_slice(&stage.to_le_bytes());
            bytes[16..20].copy_from_slice(&field.config.dx[0].to_le_bytes());
            bytes[20..24].copy_from_slice(&field.config.dt.to_le_bytes());
            bytes[24..28].copy_from_slice(&field.config.g.to_le_bytes());
            bytes[28..32].copy_from_slice(&field.config.sigma.to_le_bytes());
            bytes[32..36].copy_from_slice(&fraction.to_le_bytes());
            let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("dzog gpe params"),
                size: 48,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            queue.write_buffer(&buffer, 0, &bytes);
            buffer
        };
        let params_stage = [
            params(1, 0.0),
            params(2, field.config.dt * 0.5),
            params(3, field.config.dt * 0.5),
            params(4, field.config.dt),
            params(0, 0.0),
        ];

        let bind = |k_in: &wgpu::Buffer, k_out: &wgpu::Buffer, params: &wgpu::Buffer| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("dzog gpe bind"),
                layout: &layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: state.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: k_in.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: k_out.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: acc.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 4,
                        resource: potential.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 5,
                        resource: params.as_entire_binding(),
                    },
                ],
            })
        };
        let bind_groups = [
            bind(&k_a, &k_b, &params_stage[0]),
            bind(&k_b, &k_a, &params_stage[1]),
            bind(&k_a, &k_b, &params_stage[2]),
            bind(&k_b, &k_a, &params_stage[3]),
            bind(&k_a, &k_b, &params_stage[4]),
        ];
        let probe_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("dzog gpe probe bind"),
            layout: &probe_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: state.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: probe_out.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: probe_params.as_entire_binding(),
                },
            ],
        });
        let velocity_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("dzog gpe velocity bind"),
            layout: &probe_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: state.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: velocity_out.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: velocity_params.as_entire_binding(),
                },
            ],
        });
        let reduce_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("dzog gpe reduce bind"),
            layout: &probe_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: state.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: reduce_out.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: reduce_params.as_entire_binding(),
                },
            ],
        });
        let lum_bind = |lum_in: &wgpu::Buffer, lum_out: &wgpu::Buffer| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("dzog gpe luminescence bind"),
                layout: &lum_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: lum_in.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: lum_out.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: state.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: lum_params.as_entire_binding(),
                    },
                ],
            })
        };
        let lum_bind_ab = lum_bind(&lum_a, &lum_b);
        let lum_bind_ba = lum_bind(&lum_b, &lum_a);

        Ok(Self {
            device,
            queue,
            stage_pipeline,
            finalize_pipeline,
            bind_groups,
            probe_pipeline,
            probe_bind_group,
            probe_params,
            probe_out,
            probe_readback,
            velocity_pipeline,
            velocity_bind_group,
            velocity_params,
            velocity_out,
            velocity_readback,
            reduce_pipeline,
            reduce_bind_group,
            reduce_params,
            reduce_out,
            reduce_readback,
            lum_pipeline,
            lum_bind_ab,
            lum_bind_ba,
            lum_params,
            lum_a,
            lum_b,
            lum_readback,
            lum_current_a: true,
            state,
            readback,
            config: field.config,
            potential: field.potential.clone(),
            len,
            workgroups: (len as u32).div_ceil(64),
        })
    }

    /// Advance `steps` RK4 steps.
    pub fn step(&mut self, steps: usize) -> Result<(), String> {
        if steps == 0 {
            return Ok(());
        }
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("dzog gpe steps"),
            });
        for _ in 0..steps {
            for index in 0..5 {
                let pipeline = if index == 4 {
                    &self.finalize_pipeline
                } else {
                    &self.stage_pipeline
                };
                let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                    label: Some("dzog gpe pass"),
                    timestamp_writes: None,
                });
                pass.set_pipeline(pipeline);
                pass.set_bind_group(0, &self.bind_groups[index], &[]);
                pass.dispatch_workgroups(self.workgroups, 1, 1);
            }
        }
        self.queue.submit(Some(encoder.finish()));
        Ok(())
    }

    /// Read the GPU state back into a CPU field.
    pub fn read(&mut self) -> Result<GpeField, String> {
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("dzog gpe readback"),
            });
        encoder.copy_buffer_to_buffer(&self.state, 0, &self.readback, 0, (self.len * 8) as u64);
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
        let pairs: &[[f32; 2]] = cast_slice(bytes);
        let mut field = GpeField::new(self.config)?;
        field.re = pairs.iter().map(|pair| pair[0]).collect();
        field.im = pairs.iter().map(|pair| pair[1]).collect();
        field.potential = self.potential.clone();
        drop(mapped);
        self.readback.unmap();
        Ok(field)
    }

    /// Run the Madelung velocity pass.
    pub fn velocity(&mut self) -> Result<Vec<[f32; 2]>, String> {
        let mut bytes = [0u8; 16];
        bytes[0..4].copy_from_slice(&(self.config.dims[0] as u32).to_le_bytes());
        bytes[4..8].copy_from_slice(&(self.config.dims[1] as u32).to_le_bytes());
        bytes[8..12].copy_from_slice(&self.config.dx[0].to_le_bytes());
        bytes[12..16].copy_from_slice(&self.config.dx[1].to_le_bytes());
        self.queue.write_buffer(&self.velocity_params, 0, &bytes);
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("dzog gpe velocity"),
            });
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("dzog gpe velocity pass"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.velocity_pipeline);
            pass.set_bind_group(0, &self.velocity_bind_group, &[]);
            pass.dispatch_workgroups(self.workgroups, 1, 1);
        }
        encoder.copy_buffer_to_buffer(
            &self.velocity_out,
            0,
            &self.velocity_readback,
            0,
            (self.len * 8) as u64,
        );
        self.queue.submit(Some(encoder.finish()));
        let slice = self.velocity_readback.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|error| format!("GPU poll failed: {error}"))?;
        let mapped = slice
            .get_mapped_range()
            .map_err(|error| format!("GPU velocity map failed: {error}"))?;
        let bytes: &[u8] = &mapped;
        let values: Vec<[f32; 2]> = cast_slice::<u8, [f32; 2]>(bytes).to_vec();
        drop(mapped);
        self.velocity_readback.unmap();
        Ok(values)
    }

    /// Run the reduce pass (norm, density centroid, peak).
    pub fn reduce(&mut self) -> Result<GpeReduce, String> {
        let mut bytes = [0u8; 16];
        bytes[0..4].copy_from_slice(&(self.config.dims[0] as u32).to_le_bytes());
        bytes[4..8].copy_from_slice(&(self.config.dims[1] as u32).to_le_bytes());
        bytes[8..12].copy_from_slice(&self.config.dx[0].to_le_bytes());
        bytes[12..16].copy_from_slice(&self.config.dx[1].to_le_bytes());
        self.queue.write_buffer(&self.reduce_params, 0, &bytes);
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("dzog gpe reduce"),
            });
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("dzog gpe reduce pass"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.reduce_pipeline);
            pass.set_bind_group(0, &self.reduce_bind_group, &[]);
            pass.dispatch_workgroups(1, 1, 1);
        }
        encoder.copy_buffer_to_buffer(&self.reduce_out, 0, &self.reduce_readback, 0, 16);
        self.queue.submit(Some(encoder.finish()));
        let slice = self.reduce_readback.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|error| format!("GPU poll failed: {error}"))?;
        let mapped = slice
            .get_mapped_range()
            .map_err(|error| format!("GPU reduce map failed: {error}"))?;
        let bytes: &[u8] = &mapped;
        let values: &[f32] = cast_slice::<u8, f32>(bytes);
        let result = GpeReduce {
            norm: values[0],
            centroid: [values[1], values[2]],
            peak: values[3],
        };
        drop(mapped);
        self.reduce_readback.unmap();
        Ok(result)
    }

    /// One luminescence update on the current state.
    pub fn luminescence_step(&mut self, config: LuminescenceConfig) -> Result<(), String> {
        for (name, value) in [
            ("diffusion", config.diffusion),
            ("damping", config.damping),
            ("source", config.source),
        ] {
            if !value.is_finite() || value < 0.0 {
                return Err(format!(
                    "luminescence {name} must be finite and non-negative"
                ));
            }
        }
        let mut bytes = [0u8; 48];
        bytes[0..4].copy_from_slice(&(self.config.dims[0] as u32).to_le_bytes());
        bytes[4..8].copy_from_slice(&(self.config.dims[1] as u32).to_le_bytes());
        bytes[16..20].copy_from_slice(&self.config.dx[0].to_le_bytes());
        bytes[20..24].copy_from_slice(&self.config.dx[1].to_le_bytes());
        bytes[24..28].copy_from_slice(&self.config.dt.to_le_bytes());
        bytes[28..32].copy_from_slice(&config.diffusion.to_le_bytes());
        bytes[32..36].copy_from_slice(&config.damping.to_le_bytes());
        bytes[36..40].copy_from_slice(&config.source.to_le_bytes());
        self.queue.write_buffer(&self.lum_params, 0, &bytes);
        let bind = if self.lum_current_a {
            &self.lum_bind_ab
        } else {
            &self.lum_bind_ba
        };
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("dzog gpe luminescence"),
            });
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("dzog gpe luminescence pass"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.lum_pipeline);
            pass.set_bind_group(0, bind, &[]);
            pass.dispatch_workgroups(self.workgroups, 1, 1);
        }
        self.queue.submit(Some(encoder.finish()));
        self.lum_current_a = !self.lum_current_a;
        Ok(())
    }

    /// Read the current luminescence field.
    pub fn luminescence(&mut self) -> Result<Vec<f32>, String> {
        let source = if self.lum_current_a {
            &self.lum_a
        } else {
            &self.lum_b
        };
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("dzog gpe luminescence readback"),
            });
        encoder.copy_buffer_to_buffer(source, 0, &self.lum_readback, 0, (self.len * 4) as u64);
        self.queue.submit(Some(encoder.finish()));
        let slice = self.lum_readback.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|error| format!("GPU poll failed: {error}"))?;
        let mapped = slice
            .get_mapped_range()
            .map_err(|error| format!("GPU luminescence map failed: {error}"))?;
        let bytes: &[u8] = &mapped;
        let values: Vec<f32> = cast_slice::<u8, f32>(bytes).to_vec();
        drop(mapped);
        self.lum_readback.unmap();
        Ok(values)
    }

    /// Run the form probe `Q = -lap(R)/R` on the current GPU state.
    pub fn form_probe(&mut self, eps: f32) -> Result<Vec<f32>, String> {
        if !eps.is_finite() || eps < 0.0 {
            return Err("probe eps must be finite and non-negative".into());
        }
        let mut bytes = [0u8; 32];
        bytes[0..4].copy_from_slice(&(self.config.dims[0] as u32).to_le_bytes());
        bytes[4..8].copy_from_slice(&(self.config.dims[1] as u32).to_le_bytes());
        bytes[16..20].copy_from_slice(&self.config.dx[0].to_le_bytes());
        bytes[20..24].copy_from_slice(&self.config.dx[1].to_le_bytes());
        bytes[24..28].copy_from_slice(&eps.to_le_bytes());
        self.queue.write_buffer(&self.probe_params, 0, &bytes);

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("dzog gpe probe"),
            });
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("dzog gpe probe pass"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.probe_pipeline);
            pass.set_bind_group(0, &self.probe_bind_group, &[]);
            pass.dispatch_workgroups(self.workgroups, 1, 1);
        }
        encoder.copy_buffer_to_buffer(
            &self.probe_out,
            0,
            &self.probe_readback,
            0,
            (self.len * 4) as u64,
        );
        self.queue.submit(Some(encoder.finish()));
        let slice = self.probe_readback.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|error| format!("GPU poll failed: {error}"))?;
        let mapped = slice
            .get_mapped_range()
            .map_err(|error| format!("GPU probe map failed: {error}"))?;
        let bytes: &[u8] = &mapped;
        let values: Vec<f32> = cast_slice::<u8, f32>(bytes).to_vec();
        drop(mapped);
        self.probe_readback.unmap();
        Ok(values)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gpe::GpeIntegrator;

    #[test]
    fn gpu_gpe_matches_cpu_32_steps() {
        let mut config = GpeConfig::new([32, 32, 1], [0.5, 0.5, 0.5], 0.01, 1.0).unwrap();
        config.sigma = 1.0;
        let mut cpu = GpeField::new(config).unwrap();
        cpu.gaussian([8.0, 8.0, 0.0], 2.0, 0.5);
        let mut gpu = match GpeGpu::new(&cpu) {
            Ok(gpu) => gpu,
            Err(error) => {
                eprintln!("GPU GPE parity skipped: {error}");
                return;
            }
        };
        gpu.step(32).unwrap();
        let gpu_field = gpu.read().unwrap();
        let mut integrator = GpeIntegrator::new(cpu.len());
        for _ in 0..32 {
            integrator.step(&mut cpu).unwrap();
        }
        let mut max_delta = 0.0f32;
        for index in 0..cpu.len() {
            max_delta = max_delta.max((gpu_field.re[index] - cpu.re[index]).abs());
            max_delta = max_delta.max((gpu_field.im[index] - cpu.im[index]).abs());
        }
        assert!(max_delta < 1.0e-4, "32-step parity delta {max_delta}");
        println!("GPU GPE 32-step parity max delta {max_delta:.2e}");
    }

    #[test]
    fn gpu_form_probe_matches_cpu() {
        let mut config = GpeConfig::new([32, 32, 1], [0.5, 0.5, 0.5], 0.01, 1.0).unwrap();
        config.sigma = 1.0;
        let mut initial = GpeField::new(config).unwrap();
        initial.gaussian([8.0, 8.0, 0.0], 2.0, 0.5);
        let mut gpu = match GpeGpu::new(&initial) {
            Ok(gpu) => gpu,
            Err(error) => {
                eprintln!("GPU form-probe parity skipped: {error}");
                return;
            }
        };
        gpu.step(8).unwrap();
        let gpu_q = gpu.form_probe(1.0e-3).unwrap();
        let mut cpu = initial;
        let mut integrator = GpeIntegrator::new(cpu.len());
        for _ in 0..8 {
            integrator.step(&mut cpu).unwrap();
        }
        let mut max_delta = 0.0f32;
        for y in 0..cpu.config.dims[1] {
            for x in 0..cpu.config.dims[0] {
                let q = crate::gpe::form_probe(&cpu, x, y, 1.0e-3);
                max_delta = max_delta.max((gpu_q[cpu.index(x, y, 0)] - q).abs());
            }
        }
        assert!(max_delta < 1.0e-4, "form-probe parity delta {max_delta}");
        println!("GPU form-probe parity max delta {max_delta:.2e}");
    }

    fn boosted_field() -> GpeField {
        let mut config = GpeConfig::new([32, 32, 1], [0.5, 0.5, 0.5], 0.01, 1.0).unwrap();
        config.sigma = 1.0;
        let mut field = GpeField::new(config).unwrap();
        field.gaussian([8.0, 8.0, 0.0], 2.0, 0.5);
        field.boost([0.3, -0.2, 0.0]);
        field
    }

    #[test]
    fn gpu_velocity_matches_cpu() {
        let initial = boosted_field();
        let mut gpu = match GpeGpu::new(&initial) {
            Ok(gpu) => gpu,
            Err(error) => {
                eprintln!("GPU velocity parity skipped: {error}");
                return;
            }
        };
        gpu.step(8).unwrap();
        let gpu_v = gpu.velocity().unwrap();
        let mut cpu = initial;
        let mut integrator = GpeIntegrator::new(cpu.len());
        for _ in 0..8 {
            integrator.step(&mut cpu).unwrap();
        }
        let mut max_delta = 0.0f32;
        for y in 0..cpu.config.dims[1] {
            for x in 0..cpu.config.dims[0] {
                let index = cpu.index(x, y, 0);
                let expected = crate::gpe::velocity(&cpu, x, y);
                max_delta = max_delta.max((gpu_v[index][0] - expected[0]).abs());
                max_delta = max_delta.max((gpu_v[index][1] - expected[1]).abs());
            }
        }
        assert!(max_delta < 1.0e-4, "velocity parity delta {max_delta}");
        println!("GPU velocity parity max delta {max_delta:.2e}");
    }

    #[test]
    fn gpu_reduce_matches_cpu() {
        let initial = boosted_field();
        let mut gpu = match GpeGpu::new(&initial) {
            Ok(gpu) => gpu,
            Err(error) => {
                eprintln!("GPU reduce parity skipped: {error}");
                return;
            }
        };
        gpu.step(8).unwrap();
        let gpu_reduce = gpu.reduce().unwrap();
        let mut cpu = initial;
        let mut integrator = GpeIntegrator::new(cpu.len());
        for _ in 0..8 {
            integrator.step(&mut cpu).unwrap();
        }
        let cpu_reduce = crate::gpe::reduce(&cpu);
        assert!(
            (gpu_reduce.norm - cpu_reduce.norm).abs() < 1.0e-4,
            "norm {} vs {}",
            gpu_reduce.norm,
            cpu_reduce.norm
        );
        assert!((gpu_reduce.centroid[0] - cpu_reduce.centroid[0]).abs() < 1.0e-4);
        assert!((gpu_reduce.centroid[1] - cpu_reduce.centroid[1]).abs() < 1.0e-4);
        assert!((gpu_reduce.peak - cpu_reduce.peak).abs() < 1.0e-5);
        println!(
            "GPU reduce parity norm {:.6} centroid {:?} peak {:.6}",
            gpu_reduce.norm, gpu_reduce.centroid, gpu_reduce.peak
        );
    }

    #[test]
    fn gpu_gpe_long_horizon_matches_cpu() {
        let initial = boosted_field();
        let mut gpu = match GpeGpu::new(&initial) {
            Ok(gpu) => gpu,
            Err(error) => {
                eprintln!("GPU long-horizon parity skipped: {error}");
                return;
            }
        };
        gpu.step(1000).unwrap();
        let gpu_field = gpu.read().unwrap();
        let mut cpu = initial;
        let mut integrator = GpeIntegrator::new(cpu.len());
        for _ in 0..1000 {
            integrator.step(&mut cpu).unwrap();
        }
        let mut max_delta = 0.0f32;
        for index in 0..cpu.len() {
            max_delta = max_delta.max((gpu_field.re[index] - cpu.re[index]).abs());
            max_delta = max_delta.max((gpu_field.im[index] - cpu.im[index]).abs());
        }
        assert!(max_delta < 1.0e-5, "1,000-step parity delta {max_delta}");
        println!("GPU GPE 1,000-step parity max delta {max_delta:.2e}");
    }

    #[test]
    fn gpu_luminescence_matches_cpu() {
        let initial = boosted_field();
        let mut gpu = match GpeGpu::new(&initial) {
            Ok(gpu) => gpu,
            Err(error) => {
                eprintln!("GPU luminescence parity skipped: {error}");
                return;
            }
        };
        gpu.step(4).unwrap();
        let config = LuminescenceConfig {
            diffusion: 0.2,
            damping: 0.3,
            source: 1.0,
        };
        for _ in 0..8 {
            gpu.luminescence_step(config).unwrap();
        }
        let gpu_lum = gpu.luminescence().unwrap();
        let mut cpu = initial;
        let mut integrator = GpeIntegrator::new(cpu.len());
        for _ in 0..4 {
            integrator.step(&mut cpu).unwrap();
        }
        let mut lum = vec![0.0f32; cpu.len()];
        for _ in 0..8 {
            lum = crate::gpe::luminescence_step(&cpu, &lum, config).unwrap();
        }
        let mut max_delta = 0.0f32;
        for (gpu, cpu) in gpu_lum.iter().zip(&lum) {
            max_delta = max_delta.max((gpu - cpu).abs());
        }
        assert!(max_delta < 1.0e-4, "luminescence parity delta {max_delta}");
        println!("GPU luminescence parity max delta {max_delta:.2e}");
    }
}
