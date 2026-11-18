//! Observed dielectric fixture: the same glass sphere through the analytic
//! sphere propagator and through a tessellated observed section.

use rheo_dzog_render::level::FieldComplex;
use rheo_dzog_render::material::MaterialSection;
use rheo_dzog_render::room::{
    Capsule, RoomCamera, RoomLight, RoomOptions, RoomRenderer, RoomScene, Sphere, SurfaceDetail,
};

const SIZE: u32 = 256;

fn main() -> Result<(), String> {
    let glass = Sphere {
        center: [0.0, 0.0, 0.0],
        radius: 1.2,
        material: MaterialSection {
            albedo: [0.35, 0.55, 0.45],
            transmission: 1.0,
            ior: 1.42,
            absorption: [1.6, 0.28, 0.50],
            density: 1.0,
            roughness: 0.0,
            ..MaterialSection::default()
        },
        surface: Some(SurfaceDetail {
            axis: [1.0, 0.0, 0.0],
            amplitude: 0.03,
            frequency: 6.0,
            phase: 0.0,
        }),
    };
    let scene = |observed: bool| RoomScene {
        observed: None,
        camera: RoomCamera {
            position: [0.0, 0.0, -5.0],
            yaw: 0.0,
            pitch: 0.0,
            fov_deg: 60.0,
        },
        room_min: [-4.0, -4.0, -6.0],
        room_max: [4.0, 4.0, 6.0],
        lights: vec![RoomLight {
            position: [2.0, 2.0, -2.0],
            color: [1.0, 0.95, 0.86],
            intensity: 5000.0,
            radius: 1.0,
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
        spheres: if observed {
            Vec::new()
        } else {
            vec![glass.clone()]
        },
        capsules: Vec::new(),
        side_room: None,
        portal: None,
        sectors: Vec::new(),
        portals: Vec::new(),
        sky: None,
        terrain: None,
        page_snapshot: None,
    };
    let (device, queue) = headless_device()?;
    let analytic_scene = scene(false);
    let mut analytic_renderer = make_renderer(&device, &queue)?;
    let analytic = render_once(
        &device,
        &queue,
        &mut analytic_renderer,
        &analytic_scene,
        None,
    )?;

    let authored = scene(false);
    let mut complex = FieldComplex::from_scene_sections(&authored, 4.0, 8, [16, 16, 16])?;
    complex.update(authored.camera.position, authored.camera.forward(), 32.0);
    complex.flush();
    let mut level_frame = complex.prepare(authored.camera.position);
    level_frame
        .field
        .set_lights(&authored.lights, authored.camera.position);
    let mut observed_geometry = complex.observed_geometry_pages(&level_frame);
    if std::env::var("FLAT_NORMALS").is_ok() {
        for triangle in std::sync::Arc::make_mut(&mut observed_geometry.triangles) {
            triangle.corner_normals = [[0.0; 4]; 3];
        }
    }
    level_frame
        .field
        .set_dynamic_capsules(&[Capsule {
            a: [1.2, -0.2, -2.0],
            b: [1.2, 0.6, -2.0],
            radius: 0.14,
            color: [1.0, 0.35, 0.2],
            emission: 0.0,
        }]);
    let total = observed_geometry.triangles.len();
    let smoothed = observed_geometry
        .triangles
        .iter()
        .filter(|triangle| triangle.corner_normals[0][3] != 0.0)
        .count();
    let synthetic = observed_geometry
        .triangles
        .iter()
        .filter(|triangle| triangle.normal[3] <= -2.0)
        .count();
    let non_glass_smooth = observed_geometry
        .triangles
        .iter()
        .filter(|triangle| triangle.normal[3] > -2.0 && triangle.corner_normals[0][3] != 0.0)
        .count();
    println!(
        "glass sections: triangles {total} smoothed {smoothed} synthetic {synthetic} non_glass_smooth {non_glass_smooth}"
    );
    let glass = observed_geometry
        .synthetic
        .iter()
        .position(|material| material.kind == 5);
    let mut flat_error = 0.0f64;
    let mut smooth_error = 0.0f64;
    let mut glass_count = 0usize;
    let mut glass_smooth = 0usize;
    let mut edges: std::collections::HashMap<[i64; 3], Vec<[f32; 3]>> =
        std::collections::HashMap::new();
    if let Some(glass) = glass {
        for triangle in observed_geometry.triangles.iter() {
            if triangle.normal[3] > -2.0 {
                continue;
            }
            let index = (-triangle.normal[3] - 2.0) as usize;
            if index != glass {
                continue;
            }
            let p0 = [
                triangle.p0[0], triangle.p0[1], triangle.p0[2],
            ];
            let p1 = [
                triangle.p1[0], triangle.p1[1], triangle.p1[2],
            ];
            let p2 = [
                triangle.p2[0], triangle.p2[1], triangle.p2[2],
            ];
            let centroid = [
                (p0[0] + p1[0] + p2[0]) / 3.0,
                (p0[1] + p1[1] + p2[1]) / 3.0,
                (p0[2] + p1[2] + p2[2]) / 3.0,
            ];
            let centroid_radial = normalize3(centroid);
            let mut face = normalize3([
                triangle.normal[0],
                triangle.normal[1],
                triangle.normal[2],
            ]);
            if dot3(face, centroid_radial) < 0.0 {
                face = scale3(face, -1.0);
            }
            glass_count += 1;
            if triangle.corner_normals[0][3] != 0.0 {
                glass_smooth += 1;
            }
            for (corner_index, point) in [p0, p1, p2].iter().enumerate() {
                let radial = normalize3(sub3(*point, [0.0; 3]));
                let mut smooth = if triangle.corner_normals[0][3] != 0.0 {
                    [
                        triangle.corner_normals[corner_index][0],
                        triangle.corner_normals[corner_index][1],
                        triangle.corner_normals[corner_index][2],
                    ]
                } else {
                    face
                };
                if dot3(smooth, radial) < 0.0 {
                    smooth = scale3(smooth, -1.0);
                }
                flat_error += angle_deg(face, radial);
                smooth_error += angle_deg(smooth, radial);
                let key = [
                    (point[0] * 1024.0).round() as i64,
                    (point[1] * 1024.0).round() as i64,
                    (point[2] * 1024.0).round() as i64,
                ];
                edges.entry(key).or_default().push(smooth);
            }
        }
    }
    let mut edge_sum = 0.0f64;
    let mut edge_pairs = 0usize;
    let mut worst_edge = 0.0f64;
    for normals in edges.values() {
        for left in 0..normals.len() {
            for right in left + 1..normals.len() {
                let angle = angle_deg(normals[left], normals[right]);
                edge_sum += angle;
                edge_pairs += 1;
                worst_edge = worst_edge.max(angle);
            }
        }
    }
    println!("glass flags: smooth {glass_smooth}/{glass_count} worst edge {worst_edge:.2} deg");
    if glass_count > 0 {
        println!(
            "glass normals: tris {glass_count} flat {:.2} deg smooth {:.2} deg edge_flat {:.2} deg",
            flat_error / (glass_count * 3) as f64,
            smooth_error / (glass_count * 3) as f64,
            if edge_pairs > 0 { edge_sum / edge_pairs as f64 } else { 0.0 },
        );
    }
    let mut observed_scene = scene(true);
    observed_scene.observed = Some(observed_geometry);
    observed_scene.panels.clear();
    observed_scene.capsules.clear();
    let mut observed_renderer = make_renderer(&device, &queue)?;
    let observed = render_once(
        &device,
        &queue,
        &mut observed_renderer,
        &observed_scene,
        Some(&level_frame.field),
    )?;
    let mut mesh_only = level_frame.field.clone();
    mesh_only.dynamic = None;
    let observed_mesh = render_once(
        &device,
        &queue,
        &mut observed_renderer,
        &observed_scene,
        Some(&mesh_only),
    )?;
    let changed = observed
        .chunks_exact(4)
        .zip(observed_mesh.chunks_exact(4))
        .filter(|(a, b)| {
            (0..3).any(|c| i32::from(a[c]).abs_diff(i32::from(b[c])) > 6)
        })
        .count();
    image::save_buffer(
        "out/t3_34_glass_analytic.png",
        &analytic,
        SIZE,
        SIZE,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("png: {error}"))?;
    image::save_buffer(
        "out/t3_34_glass_observed.png",
        &observed,
        SIZE,
        SIZE,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("png: {error}"))?;
    let mut diff = 0.0f64;
    let mut dark_a = 0usize;
    let mut dark_o = 0usize;
    for (a, o) in analytic.chunks_exact(4).zip(observed.chunks_exact(4)) {
        diff += (0..3)
            .map(|c| (a[c] as f64 - o[c] as f64).abs())
            .sum::<f64>()
            / 3.0;
        if a[0].max(a[1]).max(a[2]) < 6 {
            dark_a += 1;
        }
        if o[0].max(o[1]).max(o[2]) < 6 {
            dark_o += 1;
        }
    }
    let pixels = (SIZE * SIZE) as f64;
    println!(
        "glass_section: base dark {:.4} observed dark {:.4} glass contribution {:.2} mixed_sections_changed {changed} px",
        dark_a as f64 / pixels,
        dark_o as f64 / pixels,
        diff / pixels
    );
    if changed == 0 {
        return Err("dynamic implicit section is not visible".into());
    }
    if non_glass_smooth != 0 {
        return Err(format!(
            "{non_glass_smooth} non-glass triangles were smoothed; flat sections must keep the face normal"
        ));
    }
    if dark_o as f64 / pixels > 0.10 {
        return Err("observed glass frame is mostly black".into());
    }
    if std::env::var("FLAT_NORMALS").is_err() && glass_count > 0 {
        let flat = flat_error / (glass_count * 3) as f64;
        let smooth = smooth_error / (glass_count * 3) as f64;
        if smooth >= flat {
            return Err(format!(
                "smooth normals did not reduce facet error ({smooth:.2} vs {flat:.2} deg)"
            ));
        }
    }
    Ok(())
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

fn sub3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}


fn scale3(a: [f32; 3], scale: f32) -> [f32; 3] {
    [a[0] * scale, a[1] * scale, a[2] * scale]
}


fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn normalize3(a: [f32; 3]) -> [f32; 3] {
    let length = dot3(a, a).sqrt().max(1.0e-12);
    scale3(a, 1.0 / length)
}

fn angle_deg(a: [f32; 3], b: [f32; 3]) -> f64 {
    dot3(a, b).clamp(-1.0, 1.0).acos() as f64 * 180.0 / std::f64::consts::PI
}

fn render_once(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    renderer: &mut RoomRenderer,
    scene: &RoomScene,
    frame: Option<&rheo_dzog_render::field_scene::PreparedFrame>,
) -> Result<Vec<u8>, String> {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("glass_section output"),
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
    match frame {
        Some(frame) => renderer.update_with_frame(queue, scene, frame)?,
        None => renderer.update(queue, scene)?,
    }
    renderer.render(device, queue, &view, SIZE, SIZE, scene)?;
    let padded = (SIZE * 4).div_ceil(256) * 256;
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("glass_section readback"),
        size: u64::from(padded * SIZE),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("glass_section copy"),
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
        label: Some("glass_section"),
        required_features: wgpu::Features::empty(),
        required_limits: wgpu::Limits::default(),
        experimental_features: wgpu::ExperimentalFeatures::disabled(),
        memory_hints: wgpu::MemoryHints::Performance,
        trace: wgpu::Trace::Off,
    }))
    .map_err(|error| format!("no GPU device: {error}"))
}
