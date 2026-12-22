//! Renderer-level 3D shadow-field parity: the renderer's 32x16x32 grid must
//! match the CPU per-cell capsule reference before camera shadows are enabled.

use rheo_dzog_render::level::observe_scene;
use rheo_dzog_render::room::{RoomCamera, RoomLight, RoomOptions, RoomRenderer, RoomScene};

const DIMS: [u32; 3] = [16, 16, 16];
const GRID_MIN: [f32; 3] = [-6.0, 0.0, 0.0];
const GRID_MAX: [f32; 3] = [6.0, 6.0, 8.0];
const LIGHT: [f32; 3] = [0.0, 5.0, 4.0];
const CAPSULE_A: [f32; 3] = [1.0, 1.0, 2.0];
const CAPSULE_B: [f32; 3] = [1.0, 4.0, 2.0];
const CAPSULE_RADIUS: f32 = 0.25;

fn cpu_mask() -> Vec<u32> {
    let count = (DIMS[0] * DIMS[1] * DIMS[2]) as usize;
    let mut mask = vec![0u32; count];
    for z in 0..DIMS[2] {
        for y in 0..DIMS[1] {
            for x in 0..DIMS[0] {
                let p = [
                    GRID_MIN[0] + (x as f32 + 0.5) / DIMS[0] as f32 * (GRID_MAX[0] - GRID_MIN[0]),
                    GRID_MIN[1] + (y as f32 + 0.5) / DIMS[1] as f32 * (GRID_MAX[1] - GRID_MIN[1]),
                    GRID_MIN[2] + (z as f32 + 0.5) / DIMS[2] as f32 * (GRID_MAX[2] - GRID_MIN[2]),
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
                let denom = (ba[0] * ba[0] + ba[1] * ba[1] + ba[2] * ba[2]) - rba * rba;
                let s = if denom.abs() <= 1.0e-6 {
                    0.0
                } else {
                    ((paba - rba * (pa[0] * dir[0] + pa[1] * dir[1] + pa[2] * dir[2])) / denom)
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
                    mask[(z * DIMS[1] + y) as usize * DIMS[0] as usize + x as usize] = 1;
                }
            }
        }
    }
    mask
}

fn scene() -> RoomScene {
    RoomScene {
        residual: None,
        observed: None,
        camera: RoomCamera {
            position: [0.0, 3.0, 7.0],
            yaw: std::f32::consts::PI,
            pitch: 0.0,
            fov_deg: 60.0,
        },
        room_min: GRID_MIN,
        room_max: GRID_MAX,
        lights: vec![RoomLight {
            position: LIGHT,
            color: [1.0; 3],
            intensity: 100.0,
            radius: 0.2,
            direction: [0.0; 3],
            outer_cos: -1.0,
            inner_cos: -1.0,
            shadows: true,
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

fn main() -> Result<(), String> {
    let scene = scene();
    // Keep the observed shell: the field shadow must add the dynamic capsule's
    // occlusion on top of the structural relation, not replace it.
    let (scene, level_frame) = observe_scene(&scene, 4.0, 16, [16, 16, 16])?;
    let mut frame = level_frame.field;
    frame.set_dynamic_capsules(&[rheo_dzog_render::room::Capsule::new(
        CAPSULE_A,
        CAPSULE_B,
        CAPSULE_RADIUS,
        [1.0, 0.5, 0.2],
        0.0,
    )]);
    let (device, queue) = headless_device()?;
    let mut renderer = RoomRenderer::new_sparse(
        &device,
        &queue,
        wgpu::TextureFormat::Rgba8UnormSrgb,
        [16, 16, 16],
        [4, 4, 4],
        [8, 8, 8],
        [4, 4, 4],
    )?;
    renderer.set_shadow_field(true);
    renderer.update_with_frame(&queue, &scene, &frame)?;
    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("shadow_renderer_parity target"),
        size: wgpu::Extent3d {
            width: 64,
            height: 64,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: renderer.format(),
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = target.create_view(&wgpu::TextureViewDescriptor::default());
    renderer.render(&device, &queue, &view, 64, 64, &scene)?;
    let gi_on = renderer.read_gi(&device, &queue, GRID_MIN, GRID_MAX)?;
    let first = read_rgba(&device, &queue, &target)?;
    renderer.set_shadow_field(false);
    renderer.update_with_frame(&queue, &scene, &frame)?;
    renderer.render(&device, &queue, &view, 64, 64, &scene)?;
    let second = read_rgba(&device, &queue, &target)?;
    let gi_off = renderer.read_gi(&device, &queue, GRID_MIN, GRID_MAX)?;

    let mean_first = first.iter().map(|v| *v as f64).sum::<f64>() / first.len() as f64;
    let mean_second = second.iter().map(|v| *v as f64).sum::<f64>() / second.len() as f64;
    let changed = first
        .chunks_exact(4)
        .zip(second.chunks_exact(4))
        .filter(|(a, b)| (0..3).any(|c| i32::from(a[c]).abs_diff(i32::from(b[c])) > 6))
        .count();

    let mut gi_probes = 0usize;
    let mut gi_changed = 0usize;
    for z in 0..gi_on.dims[2] as i32 {
        for y in 0..gi_on.dims[1] as i32 {
            for x in 0..gi_on.dims[0] as i32 {
                let cell = [x, y, z];
                match (gi_on.probe(cell), gi_off.probe(cell)) {
                    (Some(on), Some(off)) => {
                        gi_probes += 1;
                        if (0..3).any(|axis| (on[axis] - off[axis]).abs() > 1.0e-4) {
                            gi_changed += 1;
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    let gi_bytes = gi_on
        .atlas
        .iter()
        .zip(&gi_off.atlas)
        .filter(|(a, b)| a != b)
        .count();

    let gpu = renderer.read_shadow_field(&device, &queue)?;
    let cpu = cpu_mask();
    // Renderer field is `1 = visible`; CPU mask is `1 = shadow`.
    let mismatch = gpu
        .iter()
        .zip(&cpu)
        .filter(|(visible, shadow)| (**visible == 0) != (**shadow != 0))
        .count();
    let shadow = gpu.iter().filter(|value| **value == 0).count();
    println!(
        "shadow_renderer_parity: gpu shadow {shadow} cpu shadow {} mismatch {mismatch} camera_changed {changed} px gi_changed {gi_changed} cells gi_probes {gi_probes} gi_bytes {gi_bytes} gi_updates {} mean {mean_first:.2}/{mean_second:.2}",
        cpu.iter().filter(|value| **value != 0).count(),
        renderer.gi_updates(),
    );
    if mismatch != 0 {
        return Err(format!("renderer shadow grid differs in {mismatch} cells"));
    }
    if changed == 0 {
        return Err("shadow field is not visible in the parity camera".into());
    }
    if gi_probes == 0 || gi_bytes == 0 || gi_changed == 0 {
        return Err("shadow field has no GI A/B effect".into());
    }
    Ok(())
}

fn read_rgba(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
) -> Result<Vec<u8>, String> {
    let size = 64u32;
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("shadow parity readback"),
        size: u64::from(size * size * 4),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("shadow parity copy"),
    });
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &readback,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(size * 4),
                rows_per_image: Some(size),
            },
        },
        wgpu::Extent3d {
            width: size,
            height: size,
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
    Ok(mapped.to_vec())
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
        label: Some("shadow_renderer_parity"),
        required_features: wgpu::Features::empty(),
        required_limits: wgpu::Limits::default(),
        experimental_features: wgpu::ExperimentalFeatures::disabled(),
        memory_hints: wgpu::MemoryHints::Performance,
        trace: wgpu::Trace::Off,
    }))
    .map_err(|error| format!("no GPU device: {error}"))
}
