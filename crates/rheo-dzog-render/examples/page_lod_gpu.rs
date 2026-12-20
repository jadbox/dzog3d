//! One-page GPU fixture: fine and coarse page roots must select and hit the
//! expected triangle. This isolates page-root uniform/node-base coupling from
//! the multi-page combined scene.

use rheo_dzog_render::level::LevelAdapter;
use rheo_dzog_render::pages::PageLod;
use rheo_dzog_render::q2::{LevelMaterial, LevelTriangle, Q2Level};
use rheo_dzog_render::room::{RoomCamera, RoomLight, RoomOptions, RoomRenderer, RoomScene};

const SIZE: u32 = 64;

fn main() -> Result<(), String> {
    let pages: usize = rheo_env::var("PAGES")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(1)
        .max(1);
    let material = |albedo: [f32; 3]| LevelMaterial {
        texture: "fixture".into(),
        flags: 0,
        albedo,
        watery: false,
        sky: false,
    };
    let triangle = |offset: f32| LevelTriangle {
        vertices: None,
        p: [
            [-10.0 + offset, -10.0, 10.0],
            [10.0 + offset, -10.0, 10.0],
            [offset, 10.0, 10.0],
        ],
        uv: [[0.0; 2]; 3],
        normal: [0.0, 0.0, 1.0],
        material: 0,
        face: 0,
        lightmap: None,
        page: 0,
    };
    let max_x = 20.0 + (pages.saturating_sub(1) as f32) * 100.0;
    let fine = Q2Level {
        name: "fine".into(),
        triangles: (0..pages)
            .map(|page| triangle(page as f32 * 100.0))
            .collect(),
        materials: vec![material([0.1, 0.9, 0.1])],
        bounds_min: [-10.0, -10.0, 9.0],
        bounds_max: [max_x, 10.0, 11.0],
        lighting: Vec::new(),
        entities: String::new(),
        leafs: Vec::new(),
        textures: std::collections::BTreeMap::new(),
    };
    let coarse_triangle = |offset: f32| LevelTriangle {
        vertices: None,
        p: [
            [-10.0 + offset, -10.0, 10.0],
            [10.0 + offset, -10.0, 10.0],
            [offset, 10.0, 10.0],
        ],
        uv: [[0.0; 2]; 3],
        normal: [0.0, 0.0, 1.0],
        material: 0,
        face: 0,
        lightmap: None,
        page: 0,
    };
    let coarse = Q2Level {
        name: "coarse".into(),
        triangles: (0..pages)
            .map(|page| coarse_triangle(page as f32 * 100.0))
            .collect(),
        materials: vec![material([0.1, 0.9, 0.1])],
        bounds_min: [-10.0, -10.0, 9.0],
        bounds_max: [max_x, 10.0, 11.0],
        lighting: Vec::new(),
        entities: String::new(),
        leafs: Vec::new(),
        textures: std::collections::BTreeMap::new(),
    };
    let mut adapter = LevelAdapter::new_with_lod(fine, Some(coarse), 64.0, pages + 4)?;
    adapter.validate_page_geometry()?;
    adapter.update([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 5000.0);
    adapter.flush();
    let mut frame = adapter.prepare([0.0, 0.0, 0.0]);
    for (_, _, lod) in &mut frame.field.page_snapshot.pages {
        *lod = PageLod::Near;
    }
    let near = adapter.observed_geometry_pages(&frame);
    let near_hit = adapter.observed_hit_cpu(&near, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 100.0);
    let (device, queue) = device()?;
    let near_image = render(&device, &queue, &adapter, &frame, near, [0.0, 0.0, 0.0])?;
    let near_pixel = center_pixel(&near_image);
    for (_, _, lod) in &mut frame.field.page_snapshot.pages {
        *lod = PageLod::Far;
    }
    let far = adapter.observed_geometry_pages(&frame);
    let far_hit = adapter.observed_hit_cpu(&far, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 100.0);
    let far_image = render(&device, &queue, &adapter, &frame, far, [0.0, 0.0, 0.0])?;
    let far_pixel = center_pixel(&far_image);
    let (changed, max_delta, dark) = difference(&near_image, &far_image);
    println!(
        "page_lod_gpu: pages {} near hit {:?} pixel {:?} | far hit {:?} pixel {:?} | seam changed {} max {} dark {:.2}%",
        pages, near_hit, near_pixel, far_hit, far_pixel, changed, max_delta, dark
    );
    if near_hit.is_none() || far_hit.is_none() {
        return Err("selected page root missed the triangle".into());
    }
    if near_pixel[1] < 30 || far_pixel[1] < 30 {
        return Err("GPU page render is black".into());
    }
    // The coarse page is a coincident decimation of the same surface, so the
    // seam measures LOD tessellation, not an artificial offset. Root identity
    // is covered by `page_lod_selects_fine_or_coarse_root_and_hits`.
    let (_, _, near_t) = near_hit.expect("near hit");
    let (_, _, far_t) = far_hit.expect("far hit");
    if (near_t - 10.0).abs() > 1.0e-3 || (far_t - 10.0).abs() > 1.0e-3 {
        return Err(format!(
            "selected root geometry mismatch: near t {near_t}, far t {far_t}"
        ));
    }
    if changed > 64 || dark > 1.0 {
        return Err(format!(
            "LOD seam pop too large: changed {changed}, dark {dark:.2}%"
        ));
    }
    Ok(())
}

fn render(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    adapter: &LevelAdapter,
    frame: &rheo_dzog_render::level::LevelFrame,
    observed: rheo_dzog_render::room::ObservedGeometry,
    camera: [f32; 3],
) -> Result<Vec<u8>, String> {
    let scene = RoomScene {
        residual: None,
        observed: Some(observed),
        camera: RoomCamera {
            position: camera,
            yaw: 0.0,
            pitch: 0.0,
            fov_deg: 70.0,
        },
        room_min: adapter.gi_min,
        room_max: adapter.gi_max,
        lights: vec![RoomLight {
            position: [0.0, 0.0, 5.0],
            color: [1.0, 1.0, 1.0],
            intensity: 1000.0,
            radius: 4.0,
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
        options: RoomOptions {
            fxaa: false,
            ..RoomOptions::default()
        },
        spheres: Vec::new(),
        capsules: Vec::new(),
        side_room: None,
        portal: None,
        sectors: Vec::new(),
        portals: Vec::new(),
        sky: None,
        terrain: None,
        page_snapshot: None,
    };
    let mut renderer = RoomRenderer::new(
        device,
        queue,
        wgpu::TextureFormat::Rgba8UnormSrgb,
        adapter.gi_dims,
        [4, 4, 4],
        [4, 4, 4],
        [4, 4, 4],
    )?;
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("page_lod_gpu output"),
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
    renderer.update_with_frame(queue, &scene, &frame.field)?;
    renderer.render(device, queue, &view, SIZE, SIZE, &scene)?;
    let padded = (SIZE * 4).div_ceil(256) * 256;
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("page_lod_gpu readback"),
        size: u64::from(padded * SIZE),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("page_lod_gpu copy"),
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
    drop(mapped);
    readback.unmap();
    Ok(rgba)
}

fn center_pixel(rgba: &[u8]) -> [u8; 4] {
    let center = ((SIZE / 2 * SIZE + SIZE / 2) * 4) as usize;
    [
        rgba[center],
        rgba[center + 1],
        rgba[center + 2],
        rgba[center + 3],
    ]
}

fn difference(a: &[u8], b: &[u8]) -> (usize, u8, f64) {
    let mut changed = 0usize;
    let mut max = 0u8;
    let mut dark = 0usize;
    for (left, right) in a.as_chunks::<4>().0.iter().zip(b.as_chunks::<4>().0.iter()) {
        let delta = (0..3)
            .map(|c| left[c].abs_diff(right[c]))
            .max()
            .unwrap_or(0);
        if delta > 6 {
            changed += 1;
        }
        max = max.max(delta);
        if left[0].max(left[1]).max(left[2]) < 8 {
            dark += 1;
        }
    }
    (changed, max, dark as f64 / (SIZE * SIZE) as f64 * 100.0)
}

fn device() -> Result<(wgpu::Device, wgpu::Queue), String> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        compatible_surface: None,
        force_fallback_adapter: false,
        apply_limit_buckets: false,
    }))
    .map_err(|error| format!("no GPU adapter: {error}"))?;
    pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("page_lod_gpu"),
        required_features: wgpu::Features::empty(),
        required_limits: wgpu::Limits::default(),
        experimental_features: wgpu::ExperimentalFeatures::disabled(),
        memory_hints: wgpu::MemoryHints::Performance,
        trace: wgpu::Trace::Off,
    }))
    .map_err(|error| format!("no GPU device: {error}"))
}
