//! One sphere record, two lawful representations: an implicit sphere section
//! and a tessellated observed mesh. The A/B measures the representation error;
//! no object-type branch, the same `trace` serves both.

use rheo_dzog_render::level::FieldComplex;
use rheo_dzog_render::material::MaterialSection;
use rheo_dzog_render::room::{
    RoomCamera, RoomLight, RoomOptions, RoomRenderer, RoomScene, Sphere, SurfaceDetail,
};

const SIZE: u32 = 256;

fn spheres() -> Vec<Sphere> {
    vec![
        Sphere {
            center: [1.4, 0.3, -1.0],
            radius: 0.5,
            material: MaterialSection {
                albedo: [1.0, 0.7, 0.35],
                emission: 2.5,
                ..MaterialSection::default()
            },
            surface: None,
        },
        Sphere {
            center: [-1.5, -0.2, -0.5],
            radius: 0.8,
            material: MaterialSection {
                albedo: [0.18, 0.50, 0.25],
                roughness: 0.4,
                ..MaterialSection::default()
            },
            surface: Some(SurfaceDetail {
                axis: [0.0, 1.0, 0.0],
                amplitude: 0.02,
                frequency: 5.0,
                phase: 0.0,
            }),
        },
        Sphere {
            center: [0.1, 0.1, 1.2],
            radius: 0.9,
            material: MaterialSection {
                albedo: [0.35, 0.55, 0.45],
                transmission: 1.0,
                ior: 1.42,
                absorption: [1.2, 0.2, 0.4],
                density: 1.0,
                ..MaterialSection::default()
            },
            surface: None,
        },
    ]
}

fn scene() -> RoomScene {
    RoomScene {
        residual: None,
        observed: None,
        camera: RoomCamera {
            position: [0.0, 0.0, -5.0],
            yaw: 0.0,
            pitch: 0.0,
            fov_deg: 60.0,
        },
        room_min: [-4.0, -2.0, -6.0],
        room_max: [4.0, 2.0, 6.0],
        lights: vec![RoomLight {
            position: [2.0, 1.5, -2.0],
            color: [1.0, 0.95, 0.86],
            intensity: 240.0,
            radius: 0.4,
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
        spheres: spheres(),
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

fn main() -> Result<(), String> {
    let authored = scene();
    let mut complex = FieldComplex::from_scene_sections(&authored, 4.0, 8, [16, 16, 16])?;
    complex.update(authored.camera.position, authored.camera.forward(), 32.0);
    complex.flush();
    let mut frame = complex.prepare(authored.camera.position);
    frame
        .field
        .set_lights(&authored.lights, authored.camera.position);
    let geometry = complex.observed_geometry_pages(&frame);
    let triangles = geometry.triangles.len();

    let (device, queue) = headless_device()?;
    let mut mesh_scene = authored.clone();
    mesh_scene.observed = Some(geometry.clone());
    mesh_scene.spheres.clear();
    mesh_scene.panels.clear();
    mesh_scene.capsules.clear();
    let mut mesh_renderer = make_renderer(&device, &queue)?;
    let mesh = render_once(
        &device,
        &queue,
        &mut mesh_renderer,
        &mesh_scene,
        &frame.field,
    )?;

    // The same observed complex, with the sphere record as an implicit
    // section. The transmissive sphere is tessellated in both variants; the
    // implicit traversal skips it so glass keeps its material projection.
    let mut implicit_scene = mesh_scene.clone();
    implicit_scene.spheres = authored.spheres.clone();
    let mut implicit_renderer = make_renderer(&device, &queue)?;
    let implicit = render_once(
        &device,
        &queue,
        &mut implicit_renderer,
        &implicit_scene,
        &frame.field,
    )?;

    // A sphere-section-only control: no observed geometry at all, so the lamp
    // and the opaque sphere are the implicit primitive alone. The transmissive
    // sphere stays the material/glass projection and is deliberately not part
    // of this opaque boundary.
    let mut section_only_scene = authored.clone();
    section_only_scene.observed = None;
    section_only_scene.spheres = authored.spheres.clone();
    let mut section_only_renderer = make_renderer(&device, &queue)?;
    let section_only = render_once(
        &device,
        &queue,
        &mut section_only_renderer,
        &section_only_scene,
        &frame.field,
    )?;

    image::save_buffer(
        "out/sphere_section_mesh.png",
        &mesh,
        SIZE,
        SIZE,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("png: {error}"))?;
    image::save_buffer(
        "out/sphere_section_implicit.png",
        &implicit,
        SIZE,
        SIZE,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("png: {error}"))?;
    image::save_buffer(
        "out/sphere_section_only.png",
        &section_only,
        SIZE,
        SIZE,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("png: {error}"))?;

    let (mean, max, changed) = compare(&mesh, &implicit);
    let bright = implicit
        .chunks_exact(4)
        .filter(|pixel| pixel[0].max(pixel[1]).max(pixel[2]) > 200)
        .count();
    let section_bright = section_only
        .chunks_exact(4)
        .filter(|pixel| pixel[0].max(pixel[1]).max(pixel[2]) > 200)
        .count();
    let section_dark = section_only
        .chunks_exact(4)
        .filter(|pixel| pixel[0].max(pixel[1]).max(pixel[2]) < 6)
        .count();
    let pixels = (SIZE * SIZE) as f64;
    println!(
        "sphere_section: tris {triangles} mesh/implicit mean {mean:.3} max {max} changed {changed} px bright {bright} section-only bright {section_bright} dark {:.4}",
        section_dark as f64 / pixels
    );

    // The implicit sphere is the same record; the mesh is a discretisation of
    // it. The declared error is the tessellation tolerance at these radii.
    if mean > 4.0 {
        return Err(format!(
            "implicit sphere vs observed mesh mean {mean:.3} exceeds 4.0/255"
        ));
    }
    if max > 200 {
        return Err(format!("implicit sphere max diff {max} exceeds 200"));
    }
    if bright < 64 {
        return Err(format!(
            "implicit sphere did not draw the emissive lamp ({bright} bright px)"
        ));
    }
    if section_bright < 64 {
        return Err("sphere section alone did not draw the emissive lamp".into());
    }
    if section_only_scene.spheres.is_empty() {
        return Err("fixture authored no spheres".into());
    }
    if section_dark as f64 / pixels > 0.02 {
        return Err("sphere-section-only frame is mostly black".into());
    }
    Ok(())
}

fn compare(left: &[u8], right: &[u8]) -> (f64, u32, usize) {
    let mut sum = 0.0f64;
    let mut max = 0u32;
    let mut changed = 0usize;
    for (a, b) in left.chunks_exact(4).zip(right.chunks_exact(4)) {
        for channel in 0..3 {
            let diff = a[channel].abs_diff(b[channel]);
            sum += f64::from(diff) / 3.0;
            max = max.max(u32::from(diff));
        }
        if (0..3).any(|channel| a[channel].abs_diff(b[channel]) > 6) {
            changed += 1;
        }
    }
    (sum / (left.len() / 4) as f64, max, changed)
}

fn make_renderer(device: &wgpu::Device, queue: &wgpu::Queue) -> Result<RoomRenderer, String> {
    RoomRenderer::new(
        device,
        queue,
        wgpu::TextureFormat::Rgba8UnormSrgb,
        [16, 16, 16],
        [4, 4, 4],
        [8, 8, 8],
        [4, 4, 4],
    )
}

fn render_once(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    renderer: &mut RoomRenderer,
    scene: &RoomScene,
    frame: &rheo_dzog_render::field_scene::PreparedFrame,
) -> Result<Vec<u8>, String> {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("sphere_section output"),
        size: wgpu::Extent3d {
            width: SIZE,
            height: SIZE,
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
    renderer.render(device, queue, &view, SIZE, SIZE, scene)?;
    let padded = (SIZE * 4).div_ceil(256) * 256;
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("sphere_section readback"),
        size: u64::from(padded * SIZE),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("sphere_section copy"),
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
                rows_per_image: Some(SIZE),
            },
        },
        wgpu::Extent3d {
            width: SIZE,
            height: SIZE,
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
    let mut rgba = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    for row in 0..SIZE as usize {
        let start = row * padded as usize;
        rgba.extend_from_slice(&mapped[start..start + (SIZE * 4) as usize]);
    }
    Ok(rgba)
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
        label: Some("sphere_section"),
        required_features: wgpu::Features::empty(),
        required_limits: wgpu::Limits::default(),
        experimental_features: wgpu::ExperimentalFeatures::disabled(),
        memory_hints: wgpu::MemoryHints::Performance,
        trace: wgpu::Trace::Off,
    }))
    .map_err(|error| format!("no GPU device: {error}"))
}
