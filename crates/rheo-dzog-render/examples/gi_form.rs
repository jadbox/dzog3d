//! GI form invariance across representations.
//!
//! The same red boundary is a tessellated sphere in one run and an implicit
//! capsule in the other. The white wall behind must receive the same chromatic
//! bounce: the form belongs to the record, not to the sampling choice.

use rheo_dzog_render::level::observe_scene;
use rheo_dzog_render::room::{
    Capsule, GiReadback, Panel, PanelKind, RoomCamera, RoomLight, RoomOptions, RoomRenderer,
    RoomScene, Sphere,
};

const GI_DIMS: [usize; 3] = [32, 16, 32];
const RED: [f32; 3] = [0.85, 0.05, 0.05];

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
        label: Some("gi_form"),
        required_features: wgpu::Features::empty(),
        required_limits: wgpu::Limits::default(),
        experimental_features: wgpu::ExperimentalFeatures::disabled(),
        memory_hints: wgpu::MemoryHints::Performance,
        trace: wgpu::Trace::Off,
    }))
    .map_err(|error| format!("no GPU device: {error}"))
}

fn scene(mesh: bool) -> RoomScene {
    let panels = vec![
        // White receiver wall at z = 0.
        Panel {
            min: [-4.0, 0.0, -0.05],
            max: [4.0, 4.0, 0.05],
            kind: PanelKind::Plain,
            base: [0.8, 0.8, 0.8],
            accent: [0.8, 0.8, 0.8],
            bullseye: 0.0,
        },
        // Grey floor and side walls keep the field enclosed.
        Panel {
            min: [-4.0, 0.0, -3.0],
            max: [4.0, 0.05, 4.0],
            kind: PanelKind::Plain,
            base: [0.55, 0.55, 0.55],
            accent: [0.55, 0.55, 0.55],
            bullseye: 0.0,
        },
        Panel {
            min: [-4.05, 0.0, -3.0],
            max: [-4.0, 4.0, 4.0],
            kind: PanelKind::Plain,
            base: [0.6, 0.6, 0.6],
            accent: [0.6, 0.6, 0.6],
            bullseye: 0.0,
        },
        Panel {
            min: [4.0, 0.0, -3.0],
            max: [4.05, 4.0, 4.0],
            kind: PanelKind::Plain,
            base: [0.6, 0.6, 0.6],
            accent: [0.6, 0.6, 0.6],
            bullseye: 0.0,
        },
        Panel {
            min: [-4.0, 0.0, 4.0],
            max: [4.0, 4.0, 4.05],
            kind: PanelKind::Plain,
            base: [0.6, 0.6, 0.6],
            accent: [0.6, 0.6, 0.6],
            bullseye: 0.0,
        },
    ];
    let spheres = if mesh {
        // One red boundary only: the sphere. A red backing panel would be a
        // second boundary and would inflate the mesh's coverage.
        vec![Sphere {
            center: [0.0, 2.0, 1.2],
            radius: 1.0,
            material: rheo_dzog_render::room::PhysicalMaterial {
                albedo: RED,
                emission: 0.0,
                transmission: 0.0,
                ior: 1.0,
                metallic: 0.0,
                roughness: 0.8,
                absorption: [0.0; 3],
                density: 0.0,
                ..Default::default()
            },
            surface: None,
        }]
    } else {
        Vec::new()
    };
    RoomScene {
        observed: None,
        camera: RoomCamera {
            position: [0.0, 2.0, -1.8],
            yaw: 0.0,
            pitch: 0.0,
            fov_deg: 60.0,
        },
        room_min: [-4.0, 0.0, -3.0],
        room_max: [4.0, 4.0, 4.0],
        lights: vec![RoomLight {
            position: [0.0, 3.2, 2.6],
            color: [1.0; 3],
            intensity: 8.0,
            radius: 0.2,
            direction: [0.0; 3],
            outer_cos: -1.0,
            inner_cos: -1.0,
            shadows: false,
            caustics: false,
            room: 0,
        }],
        panels,
        optics: None,
        scatter: None,
        local_scatter: None,
        field_charts: Vec::new(),
        options: RoomOptions {
            fxaa: false,
            gi_threshold: 0.002,
            ..RoomOptions::default()
        },
        spheres,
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

fn measure(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    mesh: bool,
) -> Result<(GiReadback, [f32; 3], f32, [f32; 3], f32), String> {
    let authored = scene(mesh);
    let (scene, mut frame) = observe_scene(&authored, 16.0, 8, GI_DIMS)?;
    if !mesh {
        frame.field.set_dynamic_capsules(&[Capsule {
            a: [0.0, 2.0, 1.2],
            b: [0.0, 2.0, 1.2],
            radius: 1.0,
            color: RED,
            emission: 0.0,
        }]);
    }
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
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("gi_form frame"),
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
    let readback = renderer.read_gi(device, queue, scene.room_min, scene.room_max)?;
    // Wall cells around the object: x near 0, y 1..3, the z slice at the wall.
    let dims = readback.dims;
    let mut sum = [0.0f64; 3];
    let mut count = 0usize;
    for z in 0..dims[2] as i32 {
        for y in 0..dims[1] as i32 {
            for x in 0..dims[0] as i32 {
                let Some(value) = readback.probe([x, y, z]) else {
                    continue;
                };
                let luma = 0.2126 * value[0] + 0.7152 * value[1] + 0.0722 * value[2];
                if luma <= 0.02 {
                    continue;
                }
                // The white wall band behind the red object: the bounce must
                // arrive here, not at the object's own cells.
                let pz = scene.room_min[2]
                    + (z as f32 + 0.5) / dims[2] as f32 * (scene.room_max[2] - scene.room_min[2]);
                let px = scene.room_min[0]
                    + (x as f32 + 0.5) / dims[0] as f32 * (scene.room_max[0] - scene.room_min[0]);
                let py = scene.room_min[1]
                    + (y as f32 + 0.5) / dims[1] as f32 * (scene.room_max[1] - scene.room_min[1]);
                if pz.abs() > 0.6 || px.abs() > 2.0 || !(0.8..3.2).contains(&py) {
                    continue;
                }
                for axis in 0..3 {
                    sum[axis] += f64::from(value[axis]);
                }
                count += 1;
            }
        }
    }
    let mean = if count > 0 {
        [
            (sum[0] / count as f64) as f32,
            (sum[1] / count as f64) as f32,
            (sum[2] / count as f64) as f32,
        ]
    } else {
        [0.0; 3]
    };
    // The uploaded form itself: the mean colour of red boundary cells. This
    // is the relation the representation must not change.
    let mut form = [0.0f64; 3];
    let mut form_cells = 0usize;
    for z in 0..dims[2] {
        for y in 0..dims[1] {
            for x in 0..dims[0] {
                let Some(value) = renderer.gi_albedo_probe([x, y, z]) else {
                    continue;
                };
                if value[0] > value[1] + 0.15 && value[0] > value[2] + 0.15 {
                    for axis in 0..3 {
                        form[axis] += f64::from(value[axis]);
                    }
                    form_cells += 1;
                }
            }
        }
    }
    let form = if form_cells > 0 {
        [
            (form[0] / form_cells as f64) as f32,
            (form[1] / form_cells as f64) as f32,
            (form[2] / form_cells as f64) as f32,
        ]
    } else {
        [0.0; 3]
    };
    Ok((readback, mean, count as f32, form, form_cells as f32))
}

fn main() -> Result<(), String> {
    let (device, queue) = headless_device()?;
    let (_, mesh, mesh_count, mesh_form, mesh_cells) = measure(&device, &queue, true)?;
    let (_, capsule, capsule_count, capsule_form, capsule_cells) =
        measure(&device, &queue, false)?;
    let mesh_ratio = mesh[0] / mesh[2].max(1.0e-6);
    let capsule_ratio = capsule[0] / capsule[2].max(1.0e-6);
    // The red channel is the injected boundary form. Green/blue can be mixed
    // by a grey neighbour sharing a cell; that is coverage, not the record.
    let form_delta = (mesh_form[0] - capsule_form[0]).abs();
    println!(
        "gi_form: mesh {:?} R/B {mesh_ratio:.4} cells {mesh_count:.0} form {:?} form_cells {mesh_cells:.0} | capsule {:?} R/B {capsule_ratio:.4} cells {capsule_count:.0} form {:?} form_cells {capsule_cells:.0} | wall delta {:.4} form delta {form_delta:.4}",
        mesh,
        mesh_form,
        capsule,
        capsule_form,
        (mesh_ratio - capsule_ratio).abs()
    );
    if mesh_ratio < 1.05 || capsule_ratio < 1.05 {
        return Err("the red boundary did not tint the wall".into());
    }
    if mesh_cells == 0.0 || capsule_cells == 0.0 {
        return Err("a representation wrote no GI form".into());
    }
    // The form's colour is the representation-invariant relation. The wall
    // ratio has a declared coverage residual: the mesh raster and the capsule
    // shell do not cover exactly the same cell count.
    if form_delta > 4.0 / 255.0 + 1.0e-6 {
        return Err(format!(
            "the GI form colour depends on the representation: {mesh_form:?} vs {capsule_form:?}"
        ));
    }
    if (mesh_ratio - capsule_ratio).abs() > 0.05 {
        return Err(format!(
            "the transported GI form depends on the representation: {mesh_ratio:.4} vs {capsule_ratio:.4}"
        ));
    }
    Ok(())
}
