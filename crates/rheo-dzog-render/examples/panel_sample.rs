//! One observed panel, one camera: does the sample reach the pixels?
//!
//! ```text
//! cargo run -q -p rheo-dzog-render --profile fast --example panel_sample
//! ```
//!
//! A four-colour quadrant sample with one bright corner marker must land in its
//! screen positions, with the marker at the panel's top-left. That fixes the
//! texel-uv -> atlas-tile mapping as single-scaled and upright, isolated from
//! any seed, room size or light-field question. A recording convention matters
//! elsewhere: `dzog-play` turntables the camera during warm-up, so a seed still
//! needs `RHEO_WARMUP=0`.

use rheo_dzog_render::room::{
    ObservedSample, Panel, RoomCamera, RoomLight, RoomOptions, RoomRenderer, RoomScene,
};

fn main() -> Result<(), String> {
    let (width, height) = (256u32, 256u32);
    let panel = Panel {
        min: [-1.0, -1.0, -3.0],
        max: [1.0, 1.0, -2.9],
        material: rheo_dzog_render::material::MaterialSection {
            albedo: [0.5; 3],
            pattern: 2,
            evidence: 1.0,
            roughness: 1.0,
            ..Default::default()
        },
        // A single bright corner marker: where it lands on screen tells us the
        // uv basis unambiguously, with no striped-layout aliasing.
        sample: Some(ObservedSample {
            width: 4,
            height: 4,
            rgba: std::sync::Arc::new({
                let mut rgba = vec![10u8; 4 * 4 * 4];
                rgba[0] = 255;
                rgba[1] = 255;
                rgba[2] = 255;
                rgba[3] = 255;
                for alpha in rgba.iter_mut().skip(3).step_by(4) {
                    *alpha = 255;
                }
                rgba
            }),
        }),
        solid: false,
    };
    let scene = RoomScene {
        residual: None,
        observed: None,
        camera: RoomCamera {
            position: [0.0, 0.0, 0.0],
            yaw: std::f32::consts::PI,
            pitch: 0.0,
            fov_deg: 60.0,
        },
        room_min: [-2.0, -2.0, -3.5],
        room_max: [2.0, 2.0, 0.5],
        lights: vec![RoomLight {
            position: [0.0, 0.0, -1.0],
            color: [1.0, 1.0, 1.0],
            intensity: 4.0,
            radius: 6.0,
            direction: [0.0, 0.0, 1.0],
            outer_cos: -1.0,
            inner_cos: -1.0,
            shadows: false,
            caustics: false,
            room: 0,
        }],
        panels: vec![panel],
        optics: None,
        scatter: None,
        local_scatter: None,
        field_charts: Vec::new(),
        options: RoomOptions {
            fxaa: false,
            gi_support: false,
            ..RoomOptions::default()
        },
        spheres: Vec::new(),
        capsules: Vec::new(),
        side_room: None,
        portal: None,
        sectors: vec![([-2.0, -2.0, -3.5], [2.0, 2.0, 0.5])],
        portals: Vec::new(),
        sky: None,
        terrain: None,
        page_snapshot: None,
    };
    let mut complex = rheo_dzog_render::level::FieldComplex::from_scene_sections(
        &scene,
        8.0,
        16,
        [8, 8, 8],
    )?;
    complex.update(scene.camera.position, scene.camera.forward(), 64.0);
    complex.flush();
    let mut frame = complex.prepare(scene.camera.position);
    frame.field.set_lights(&scene.lights, scene.camera.position);
    let observed = complex.observed_geometry_pages(&frame);
    println!(
        "observed: triangles {} textures {} slots {:?}",
        observed.triangles.len(),
        observed.textures.len(),
        observed.material_textures
    );
    let mut scene = scene;
    scene.observed = Some(observed);
    scene.panels.clear();

    let instance = wgpu::Instance::default();
    let adapter =
        pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
            .map_err(|error| format!("adapter: {error}"))?;
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("panel_sample"),
        required_features: wgpu::Features::empty(),
        required_limits: adapter.limits(),
        experimental_features: wgpu::ExperimentalFeatures::disabled(),
        memory_hints: wgpu::MemoryHints::Performance,
        trace: wgpu::Trace::Off,
    }))
    .map_err(|error| format!("device: {error}"))?;
    let mut renderer = RoomRenderer::new_sparse(
        &device,
        &queue,
        wgpu::TextureFormat::Rgba8UnormSrgb,
        [8, 8, 8],
        [8, 8, 8],
        [8, 8, 8],
        [8, 8, 8],
    )?;
    renderer.update_with_frame(&queue, &scene, &frame.field)?;
    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("panel sample output"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = target.create_view(&wgpu::TextureViewDescriptor::default());
    let mut rgba = Vec::new();
    for _ in 0..4 {
        renderer.render(&device, &queue, &view, width, height, &scene)?;
        rgba = read_back(&device, &queue, &target, width, height)?;
    }
    let pixel = |fx: f32, fy: f32| -> [u8; 4] {
        let x = (fx * width as f32) as usize;
        let y = (fy * height as f32) as usize;
        let index = (y * width as usize + x) * 4;
        [rgba[index], rgba[index + 1], rgba[index + 2], rgba[index + 3]]
    };
    let bright = rgba
        .chunks_exact(4)
        .position(|p| p[0] > 160)
        .map(|index| {
            let (x, y) = (index % width as usize, index / width as usize);
            (x as f32 / width as f32, y as f32 / height as f32)
        });
    println!(
        "marker {:?} corners tl {:?} tr {:?} bl {:?} br {:?}",
        bright,
        pixel(0.02, 0.02),
        pixel(0.98, 0.02),
        pixel(0.02, 0.98),
        pixel(0.98, 0.98)
    );
    std::fs::create_dir_all("out/testing").map_err(|error| format!("out: {error}"))?;
    image::save_buffer(
        "out/testing/panel_sample.png",
        &rgba,
        width,
        height,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("png: {error}"))?;
    Ok(())
}

fn read_back(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    width: u32,
    height: u32,
) -> Result<Vec<u8>, String> {
    let bytes_per_row = width * 4;
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("readback"),
        size: u64::from(bytes_per_row * height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(bytes_per_row),
                rows_per_image: Some(height),
            },
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
    queue.submit(Some(encoder.finish()));
    let slice = buffer.slice(..);
    slice.map_async(wgpu::MapMode::Read, |_| {});
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .map_err(|error| format!("poll: {error}"))?;
    let data = slice
        .get_mapped_range()
        .map_err(|error| format!("map: {error}"))?
        .to_vec();
    Ok(data)
}
