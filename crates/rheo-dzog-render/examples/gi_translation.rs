//! U8 world-translation form invariance, measured through the GPU GI field.
//!
//! The same room, lights, charts, and camera are shifted by an integer world
//! offset. The GI operator is a relation on positions, so a dense readback at
//! matching cells must agree. A delta proves an absolute-frame dependence.

use rheo_dzog_render::level::observe_scene;
use rheo_dzog_render::room::{
    FieldChart, GiReadback, Panel, PanelKind, PhysicalMaterial, RoomCamera, RoomLight, RoomOptions,
    RoomRenderer, RoomScene, Sphere,
};

const GI_DIMS: [usize; 3] = [64, 20, 64];
const OFFSET: [f32; 3] = [256.0, -128.0, 128.0];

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
        label: Some("gi_translation"),
        required_features: wgpu::Features::empty(),
        required_limits: wgpu::Limits::default(),
        experimental_features: wgpu::ExperimentalFeatures::disabled(),
        memory_hints: wgpu::MemoryHints::Performance,
        trace: wgpu::Trace::Off,
    }))
    .map_err(|error| format!("no GPU device: {error}"))
}

fn panels() -> Vec<Panel> {
    let mut panels = Vec::new();
    for (min, max) in [
        ([-8.05, 0.0, -24.0], [-8.0, 6.0, 24.0]),
        ([8.0, 0.0, -24.0], [8.05, 6.0, 24.0]),
        ([-8.0, 0.0, 24.0], [8.0, 6.0, 24.05]),
        ([-8.0, 6.0, -24.0], [8.0, 6.05, 24.0]),
    ] {
        panels.push(Panel {
            min,
            max,
            kind: PanelKind::Brick,
            base: [0.42, 0.22, 0.14],
            accent: [0.58, 0.32, 0.20],
            bullseye: 0.0,
        });
    }
    for z in [-12.0f32, 0.0, 12.0] {
        for x in [-4.0f32, 4.0] {
            panels.push(Panel {
                min: [x - 0.2, 0.0, z - 0.2],
                max: [x + 0.2, 6.0, z + 0.2],
                kind: PanelKind::Brick,
                base: [0.30, 0.28, 0.26],
                accent: [0.44, 0.40, 0.36],
                bullseye: 0.0,
            });
        }
    }
    panels
}

fn scene() -> RoomScene {
    let lights = [(-8.0f32, [1.0, 0.66, 0.32]), (0.0, [0.55, 0.72, 1.0]), (8.0, [1.0, 0.66, 0.32])]
        .into_iter()
        .map(|(z, color)| RoomLight {
            position: [0.0, 4.0, z],
            color,
            intensity: 7.0,
            radius: 0.10,
            direction: [0.0; 3],
            outer_cos: -1.0,
            inner_cos: -1.0,
            shadows: true,
            caustics: false,
            room: 0,
        })
        .collect::<Vec<_>>();
    let spheres = lights
        .iter()
        .map(|light| Sphere {
            center: light.position,
            radius: 0.08,
            material: PhysicalMaterial {
                albedo: light.color,
                emission: 3.0,
                transmission: 0.0,
                ior: 1.0,
                metallic: 0.0,
                roughness: 0.0,
                absorption: [0.0; 3],
                density: 0.0,
                ..Default::default()
            },
            surface: None,
        })
        .collect();
    let charts = lights
        .iter()
        .enumerate()
        .map(|(index, light)| FieldChart {
            min: [light.position[0] - 1.2, 2.6, light.position[2] - 1.2],
            max: [light.position[0] + 1.2, 5.4, light.position[2] + 1.2],
            sources: 1u32 << index,
            priority: 1.0,
            medium_density: 0.08,
            medium_radius: 0.7,
            medium_albedo: [1.0; 3],
            gi_material: rheo_dzog_render::room::ChartMaterial::Record(rheo_dzog_render::level::SyntheticMaterial { base: [0.6; 3], ..Default::default() }),
        })
        .collect();
    RoomScene {
        observed: None,
        camera: RoomCamera {
            position: [0.0, 1.6, -20.0],
            yaw: 0.0,
            pitch: 0.02,
            fov_deg: 68.0,
        },
        room_min: [-32.0, 0.0, -32.0],
        room_max: [32.0, 20.0, 32.0],
        lights,
        panels: panels(),
        optics: None,
        scatter: None,
        local_scatter: None,
        field_charts: charts,
        options: RoomOptions {
            fxaa: false,
            ..RoomOptions::default()
        },
        spheres,
        capsules: Vec::new(),
        side_room: None,
        portal: None,
        sectors: vec![([-8.0, 0.0, -24.0], [8.0, 6.0, 24.0])],
        portals: Vec::new(),
        sky: None,
        terrain: None,
        page_snapshot: None,
    }
}

fn shift(point: &mut [f32; 3], by: [f32; 3]) {
    for axis in 0..3 {
        point[axis] += by[axis];
    }
}

fn translated(scene: &RoomScene, by: [f32; 3]) -> RoomScene {
    let mut moved = scene.clone();
    for panel in &mut moved.panels {
        shift(&mut panel.min, by);
        shift(&mut panel.max, by);
    }
    for light in &mut moved.lights {
        shift(&mut light.position, by);
    }
    for sphere in &mut moved.spheres {
        shift(&mut sphere.center, by);
    }
    for chart in &mut moved.field_charts {
        shift(&mut chart.min, by);
        shift(&mut chart.max, by);
    }
    for sector in &mut moved.sectors {
        shift(&mut sector.0, by);
        shift(&mut sector.1, by);
    }
    shift(&mut moved.camera.position, by);
    shift(&mut moved.room_min, by);
    shift(&mut moved.room_max, by);
    moved
}

fn gi(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    authored: &RoomScene,
) -> Result<GiReadback, String> {
    let (scene, frame) = observe_scene(authored, 16.0, 32, GI_DIMS)?;
    let mut renderer = RoomRenderer::new(
        device,
        queue,
        wgpu::TextureFormat::Rgba8UnormSrgb,
        GI_DIMS,
        [4, 4, 4],
        [4, 4, 4],
        [4, 4, 4],
    )?;
    renderer.update_with_frame(queue, &scene, &frame.field)?;
    // One frame runs the frame pipeline; GI is settled by the static update.
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("gi_translation frame"),
        size: wgpu::Extent3d {
            width: 320,
            height: 180,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: renderer.format(),
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    renderer.render(device, queue, &view, 320, 180, &scene)?;
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .map_err(|error| format!("GPU poll failed: {error}"))?;
    renderer.read_gi(device, queue, scene.room_min, scene.room_max)
}

fn main() -> Result<(), String> {
    let (device, queue) = headless_device()?;
    let base_scene = scene();
    let base = gi(&device, &queue, &base_scene)?;
    let shifted = gi(&device, &queue, &translated(&base_scene, OFFSET))?;
    if base.dims != shifted.dims {
        return Err(format!(
            "GI dims changed under translation: {:?} vs {:?}",
            base.dims, shifted.dims
        ));
    }
    let mut cells = 0usize;
    let mut sampled = 0usize;
    let mut sum = 0.0f64;
    let mut max = 0.0f64;
    let mut saturated = 0usize;
    let mut differing = 0usize;
    let mut large = 0usize;
    let mut worst = [0i32; 3];
    for z in 0..base.dims[2] as i32 {
        for y in 0..base.dims[1] as i32 {
            for x in 0..base.dims[0] as i32 {
                cells += 1;
                let (Some(a), Some(b)) = (base.probe([x, y, z]), shifted.probe([x, y, z])) else {
                    continue;
                };
                if a.iter().chain(b.iter()).any(|value| !value.is_finite()) {
                    continue;
                }
                sampled += 1;
                let mut cell_max = 0.0f64;
                for axis in 0..3 {
                    cell_max = cell_max.max((a[axis] - b[axis]).abs() as f64);
                }
                if a.iter().any(|value| *value >= base.scale * 0.98) {
                    saturated += 1;
                }
                if cell_max > 0.0 {
                    differing += 1;
                }
                if cell_max > 0.01 {
                    large += 1;
                }
                if cell_max > max {
                    worst = [x, y, z];
                }
                sum += cell_max;
                max = max.max(cell_max);
            }
        }
    }
    let mean = if sampled > 0 { sum / sampled as f64 } else { 0.0 };
    println!(
        "gi_translation: cells {cells} sampled {sampled} saturated {saturated} differing {differing} ({:.3}%) large {large} worst {worst:?} mean {mean:.6} max {max:.6} step {:.4} offset {:?}",
        100.0 * differing as f64 / sampled as f64,
        base.scale / 255.0,
        OFFSET,
    );
    if sampled < 1000 {
        return Err("too few GI cells to compare".into());
    }
    // The operator is translation invariant in exact arithmetic. On the GPU,
    // grazing shadow rays on near-dark cells can flip by one or two GI
    // quantization steps from sub-ulp tessellation rounding; a frame-dependent
    // law would move the whole field, not 0.1% of dark cells.
    let step = base.scale as f64 / 255.0;
    if mean > 1.0e-3 || max > 2.0 * step + 1.0e-6 || differing * 200 > sampled {
        return Err(format!(
            "GI readback depends on the world frame: mean {mean:.6} max {max:.6} ({:.1}% of cells)",
            100.0 * differing as f64 / sampled as f64
        ));
    }
    Ok(())
}
