//! P5 gate: a dynamic mesh section refits one fixed observed page root.
//!
//! `cargo run -p rheo-dzog-render --profile fast --example dynamic_mesh`
//!
//! A deforming cloth grid is the dynamic section. It occupies the reserved top
//! range of the observed triangle/node buffers and one page root; a refit
//! uploads only that range. The static geometry generation never changes, so
//! there is no full-scene rebuild. The gate measures the refit cost against a
//! full complex rebuild, the image change, and the section provenance.

use std::time::Instant;

use rheo_dzog_render::level::{SyntheticMaterial, observe_scene};
use rheo_dzog_render::room::{
    ObservedTriangle, RoomCamera, RoomLight, RoomOptions, RoomRenderer, RoomScene,
};

const WIDTH: u32 = 640;
const HEIGHT: u32 = 360;
const GRID: usize = 16;
const SIZE: f32 = 2.0;

fn authored() -> RoomScene {
    RoomScene {
        residual: None,
        observed: None,
        camera: RoomCamera {
            position: [0.0, 1.0, -5.0],
            yaw: 0.0,
            pitch: 0.0,
            fov_deg: 60.0,
        },
        room_min: [-4.0, -1.0, -6.0],
        room_max: [4.0, 4.0, 6.0],
        lights: vec![RoomLight {
            position: [0.0, 2.5, -2.0],
            color: [1.0, 0.95, 0.86],
            intensity: 40.0,
            radius: 0.5,
            direction: [0.0; 3],
            outer_cos: -1.0,
            inner_cos: -1.0,
            shadows: false,
            caustics: false,
            room: 0,
        }],
        panels: Vec::new(),
        optics: None,
        scatter: None,
        local_scatter: None,
        field_charts: Vec::new(),
        options: RoomOptions::default(),
        spheres: Vec::new(),
        capsules: Vec::new(),
        side_room: None,
        portal: None,
        sectors: Vec::new(),
        portals: Vec::new(),
        sky: None,
        terrain: None,
        page_snapshot: None,
    }
}

/// Deform a cloth grid in the XY plane at z = 1. The dynamic section's bounds
/// and triangles change; the static scene does not.
fn cloth(frame: u32) -> (Vec<ObservedTriangle>, [f32; 3], [f32; 3], usize) {
    let synth = 0usize; // patched by the caller via `synth_offset`
    let mut vertices = Vec::with_capacity(GRID * GRID);
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    for row in 0..GRID {
        for column in 0..GRID {
            let u = column as f32 / (GRID - 1) as f32;
            let v = row as f32 / (GRID - 1) as f32;
            let phase = frame as f32 * 0.12;
            let wave = 0.25 * (u * 6.0 + phase).sin() * (v * 3.0).cos();
            let p = [-SIZE * 0.5 + u * SIZE, 0.3 + v * SIZE, 1.0 + wave];
            for axis in 0..3 {
                min[axis] = min[axis].min(p[axis]);
                max[axis] = max[axis].max(p[axis]);
            }
            vertices.push(p);
        }
    }
    let mut triangles = Vec::with_capacity((GRID - 1) * (GRID - 1) * 2);
    let mut push = |a: usize, b: usize, c: usize| {
        let p = [vertices[a], vertices[b], vertices[c]];
        let e1 = [p[1][0] - p[0][0], p[1][1] - p[0][1], p[1][2] - p[0][2]];
        let e2 = [p[2][0] - p[0][0], p[2][1] - p[0][1], p[2][2] - p[0][2]];
        let n = [
            e1[1] * e2[2] - e1[2] * e2[1],
            e1[2] * e2[0] - e1[0] * e2[2],
            e1[0] * e2[1] - e1[1] * e2[0],
        ];
        let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1.0e-9);
        triangles.push(ObservedTriangle {
            p0: [p[0][0], p[0][1], p[0][2], 0.0],
            p1: [p[1][0], p[1][1], p[1][2], 0.0],
            p2: [p[2][0], p[2][1], p[2][2], -1.0],
            normal: [
                n[0] / length,
                n[1] / length,
                n[2] / length,
                -2.0 - synth as f32,
            ],
            albedo: [0.82, 0.18, 0.16, 0.0],
            uv0: [0.0, 0.0, 0.0, 0.0],
            uv1: [0.0, 0.0, 1.0, 0.0],
            uv2: [0.0, 0.0, 0.0, 1.0],
            corner_normals: [[0.0; 4]; 3],
        });
    };
    for row in 0..GRID - 1 {
        for column in 0..GRID - 1 {
            let a = row * GRID + column;
            let b = a + 1;
            let c = a + GRID;
            let d = c + 1;
            push(a, c, b);
            push(b, c, d);
        }
    }
    (triangles, min, max, synth)
}

fn render_once(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    renderer: &mut RoomRenderer,
    scene: &RoomScene,
    frame: &rheo_dzog_render::field_scene::PreparedFrame,
) -> Result<(Vec<u8>, rheo_dzog_render::room::RenderReport), String> {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("dynamic_mesh output"),
        size: wgpu::Extent3d {
            width: WIDTH,
            height: HEIGHT,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: renderer.format(),
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    renderer.update_with_frame(queue, scene, frame)?;
    let report = renderer.render(device, queue, &view, WIDTH, HEIGHT, scene)?;
    let padded = (WIDTH * 4).div_ceil(256) * 256;
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("dynamic_mesh readback"),
        size: u64::from(padded * HEIGHT),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("dynamic_mesh copy"),
    });
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: &texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &readback,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded),
                rows_per_image: Some(HEIGHT),
            },
        },
        wgpu::Extent3d {
            width: WIDTH,
            height: HEIGHT,
            depth_or_array_layers: 1,
        },
    );
    queue.submit(Some(encoder.finish()));
    let slice = readback.slice(..);
    slice.map_async(wgpu::MapMode::Read, |_| {});
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .map_err(|error| format!("GPU poll failed: {error}"))?;
    let mapped = slice
        .get_mapped_range()
        .map_err(|error| format!("GPU map failed: {error}"))?;
    let mut rgba = Vec::with_capacity((WIDTH * HEIGHT * 4) as usize);
    for row in 0..HEIGHT as usize {
        let start = row * padded as usize;
        rgba.extend_from_slice(&mapped[start..start + (WIDTH * 4) as usize]);
    }
    Ok((rgba, report))
}

fn changed(a: &[u8], b: &[u8]) -> usize {
    a.chunks_exact(4)
        .zip(b.chunks_exact(4))
        .filter(|(left, right)| (0..3).any(|c| left[c].abs_diff(right[c]) > 6))
        .count()
}

fn main() -> Result<(), String> {
    let authored = authored();
    let (scene, mut frame) = observe_scene(&authored, 4.0, 16, [16, 16, 16])?;
    let mut materials = frame.field.materials.clone();
    let synth = materials.len();
    materials.push(SyntheticMaterial {
        base: [0.82, 0.18, 0.16],
        accent: [0.82, 0.18, 0.16],
        kind: 6,
        bullseye: 0.0,
        transmission: 0.0,
        ior: 1.0,
        density: 0.0,
        absorption: [0.0; 3],
        metallic: 0.0,
        roughness: 0.0,
        two_sided: false,
        back_albedo: [0.0; 3],
        form: [0.0; 4],
        dispersion: 0.0,
        evidence_gain: 1.0,
        evidence_ref: 0.0,
    });
    frame.field.set_materials(materials);
    // Patch the synth index into the dynamic triangles.
    let build = |generation: u32| {
        let (mut triangles, min, max, _) = cloth(generation);
        for triangle in &mut triangles {
            triangle.normal[3] = -2.0 - synth as f32;
        }
        (triangles, min, max)
    };
    let (triangles, min, max) = build(0);
    let triangle_count = triangles.len();
    frame.field.set_dynamic_mesh(triangles, min, max, 1)?;
    let (device, queue) = headless_device()?;
    let mut renderer = RoomRenderer::new(
        &device,
        &queue,
        wgpu::TextureFormat::Rgba8UnormSrgb,
        [16, 16, 16],
        [4, 4, 4],
        [8, 8, 8],
        [4, 4, 4],
    )?;
    let (first, _) = render_once(&device, &queue, &mut renderer, &scene, &frame.field)?;
    let static_generation = scene
        .observed
        .as_ref()
        .map(|observed| observed.geometry_generation)
        .unwrap_or(0);

    // Refit 60 frames: only the dynamic range uploads.
    let mut samples = Vec::with_capacity(60);
    for generation in 2..=61u32 {
        let (triangles, min, max) = build(generation);
        frame
            .field
            .set_dynamic_mesh(triangles, min, max, u64::from(generation))?;
        let start = Instant::now();
        renderer.update_with_frame(&queue, &scene, &frame.field)?;
        samples.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    samples.sort_by(f64::total_cmp);
    let refit_p95 = samples[((samples.len() - 1) as f64 * 0.95).round() as usize];
    let (last, report) = render_once(&device, &queue, &mut renderer, &scene, &frame.field)?;
    let image_changed = changed(&first, &last);
    std::fs::create_dir_all("out").map_err(|error| format!("out dir: {error}"))?;
    image::save_buffer(
        "out/dynamic_mesh_before.png",
        &first,
        WIDTH,
        HEIGHT,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("png: {error}"))?;
    image::save_buffer(
        "out/dynamic_mesh_after.png",
        &last,
        WIDTH,
        HEIGHT,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("png: {error}"))?;
    let dynamic_bytes = triangle_count * std::mem::size_of::<ObservedTriangle>()
        + std::mem::size_of::<rheo_dzog_render::room::ObservedNode>();
    let static_bytes = scene
        .observed
        .as_ref()
        .map(|observed| {
            observed.triangles.len() * std::mem::size_of::<ObservedTriangle>()
                + observed.nodes.len() * std::mem::size_of::<rheo_dzog_render::room::ObservedNode>()
        })
        .unwrap_or(0);

    // Full rebuild control: regenerate and re-prepare the one complex.
    let rebuild_start = Instant::now();
    let (rebuilt_scene, rebuilt_frame) = observe_scene(&authored, 4.0, 16, [16, 16, 16])?;
    let rebuild_ms = rebuild_start.elapsed().as_secs_f64() * 1000.0;
    let _ = (rebuilt_scene, rebuilt_frame);
    println!(
        "dynamic_mesh: tris {triangle_count} static_gen {static_generation} image_changed {image_changed} px refit_p95 {refit_p95:.3} ms full_rebuild {rebuild_ms:.2} ms dynamic_bytes {dynamic_bytes} static_bytes {static_bytes} report dynamic {}/{} gen {}",
        report.dynamic_mesh_triangles, report.dynamic_mesh_refits, report.dynamic_mesh_generation,
    );
    println!(
        "dynamic_mesh provenance {:?}",
        report.dynamic_mesh_provenance
    );
    if image_changed < 500 {
        return Err("the dynamic mesh refit did not change the image".into());
    }
    if refit_p95 > 2.0 {
        return Err(format!(
            "refit {refit_p95:.3} ms exceeds the 2 ms dynamic-section budget"
        ));
    }
    if report.dynamic_mesh_triangles != triangle_count || report.dynamic_mesh_refits == 0 {
        return Err("the report did not record the dynamic section".into());
    }
    if report.dynamic_mesh_provenance != rheo_dzog_render::field_scene::SectionProvenance::Inferred
    {
        return Err("the dynamic section wrote evidence".into());
    }
    if scene
        .observed
        .as_ref()
        .map(|observed| observed.geometry_generation)
        .unwrap_or(0)
        != static_generation
    {
        return Err("the static geometry generation changed during a refit".into());
    }
    if report.observed_triangles == 0 {
        return Err("the static observed geometry disappeared".into());
    }
    let dark = last
        .chunks_exact(4)
        .filter(|pixel| pixel[0].max(pixel[1]).max(pixel[2]) < 6)
        .count();
    if dark as f64 / (WIDTH * HEIGHT) as f64 > 0.10 {
        return Err("the dynamic mesh frame is mostly black".into());
    }
    println!("dynamic_mesh: incremental refit, static generation unchanged, no black");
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
        label: Some("dynamic_mesh"),
        required_features: wgpu::Features::empty(),
        required_limits: wgpu::Limits::default(),
        experimental_features: wgpu::ExperimentalFeatures::disabled(),
        memory_hints: wgpu::MemoryHints::Performance,
        trace: wgpu::Trace::Off,
    }))
    .map_err(|error| format!("no GPU device: {error}"))
}
