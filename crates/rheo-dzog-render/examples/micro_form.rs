//! Compile-cost probe for the dedicated micro-form shader.
//!
//! The full resolve shader takes 138–174 s to compile a variant. A dedicated
//! micro-form shader must compile in bounded time to make the normal A/Bs
//! usable. This example creates the small corrugated normal/height pipeline
//! and prints the shader-module + pipeline time.

use std::time::Instant;

const MICRO_FORM: &str = r#"
@group(0) @binding(0) var output: texture_storage_2d<rgba16float, write>;

@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let dims = vec2<f32>(textureDimensions(output));
    let q = f32(id.x) / max(dims.x, 1.0) * 6.2831853;
    let ridge = smoothstep(-0.6, 0.6, sin(q));
    let fine = smoothstep(-0.6, 0.6, sin(q * 4.0));
    let height = 0.55 + 0.40 * ridge + 0.10 * fine;
    textureStore(output, id.xy, vec4<f32>(height, ridge, fine, 1.0));
}
"#;

fn main() -> Result<(), String> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        compatible_surface: None,
        force_fallback_adapter: false,
        apply_limit_buckets: false,
    }))
    .map_err(|error| format!("adapter: {error}"))?;
    let (device, _queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("micro-form compile probe"),
        required_features: wgpu::Features::empty(),
        required_limits: adapter.limits(),
        experimental_features: wgpu::ExperimentalFeatures::disabled(),
        memory_hints: wgpu::MemoryHints::Performance,
        trace: wgpu::Trace::Off,
    }))
    .map_err(|error| format!("device: {error}"))?;
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("micro-form layout"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::StorageTexture {
                access: wgpu::StorageTextureAccess::WriteOnly,
                format: wgpu::TextureFormat::Rgba16Float,
                view_dimension: wgpu::TextureViewDimension::D2,
            },
            count: None,
        }],
    });
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("micro-form pipeline layout"),
        bind_group_layouts: &[Some(&layout)],
        immediate_size: 0,
    });
    let started = Instant::now();
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("micro-form shader"),
        source: wgpu::ShaderSource::Wgsl(MICRO_FORM.into()),
    });
    let _pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some("micro-form pipeline"),
        layout: Some(&pipeline_layout),
        module: &module,
        entry_point: Some("main"),
        compilation_options: Default::default(),
        cache: None,
    });
    let elapsed = started.elapsed();
    println!(
        "micro-form shader + pipeline: {:.3} s",
        elapsed.as_secs_f64()
    );
    Ok(())
}
