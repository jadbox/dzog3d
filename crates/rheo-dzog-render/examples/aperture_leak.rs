//! G7a valid sub-cell aperture leak gate.
//!
//! A pinned 4x2x4 room has an opaque wall at z = 2.0..2.125 with one fine
//! support-cell hole (x = .625...750, y = .625...750). A near-side light
//! illuminates the wall; the far-side GI sum is measured under three support
//! authorities: closed wall, scalar coarse aperture (uniformly expanded to the
//! 4^3 sub-cells), and the pack's true sub-cell aperture. The scalar coarse
//! projection leaks through the whole coarse face; the sub-cell record keeps
//! the coupling directional, so its excess over the closed wall must shrink.
//!
//! `cargo run -p rheo-dzog-render --profile fast --example aperture_leak -- [--json]`

use std::sync::Arc;

use rheo_dzog::holon::{HolonComplex, HolonPack, HolonPlane, HolonRegion, HolonSupport};
use rheo_dzog::provenance::Origin;
use rheo_dzog_render::field_scene::PreparedFrame;
use rheo_dzog_render::level::observe_scene;
use rheo_dzog_render::room::{
    APERTURE_SUB, Panel, PanelKind, RoomCamera, RoomLight, RoomOptions, RoomRenderer, RoomScene,
    aperture_transmission_between, expand_aperture_sub, gi_support_counts,
};

const GI_DIMS: [usize; 3] = [8, 4, 8];
const ROOM_MIN: [f32; 3] = [0.0, 0.0, 0.0];
const ROOM_MAX: [f32; 3] = [4.0, 2.0, 4.0];
const FINE_DIMS: [usize; 3] = [32, 16, 32];
const FINE_CELL: f32 = 0.125;
const WIDTH: u32 = 160;
const HEIGHT: u32 = 90;
const HOLE_CELL: [usize; 3] = [1, 1, 4];
const RATIO_THRESHOLD: f64 = 0.5;

fn headless_device() -> Result<(wgpu::Device, wgpu::Queue), String> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        compatible_surface: None,
        force_fallback_adapter: false,
        apply_limit_buckets: false,
    }))
    .map_err(|error| format!("no GPU adapter: {error}"))?;
    let features = if adapter.features().contains(wgpu::Features::PIPELINE_CACHE) {
        wgpu::Features::PIPELINE_CACHE
    } else {
        wgpu::Features::empty()
    };
    pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("aperture_leak"),
        required_features: features,
        required_limits: adapter.limits(),
        experimental_features: wgpu::ExperimentalFeatures::disabled(),
        memory_hints: wgpu::MemoryHints::Performance,
        trace: wgpu::Trace::Off,
    }))
    .map_err(|error| format!("no GPU device: {error}"))
}

fn panel(min: [f32; 3], max: [f32; 3], color: [f32; 3]) -> Panel {
    Panel::new(min, max, PanelKind::Plain, color, color, 0.0)
}

fn wall_pack() -> HolonPack {
    let support = HolonSupport::new(FINE_DIMS, [0.0; 3], FINE_CELL).expect("fine support");
    let mut complex = HolonComplex::new(support);
    let plane = HolonPlane::new([0.0, 0.0, 1.0], 0.0, 1.0, 0.0).expect("wall plane");
    let region = HolonRegion::from_planes(&[plane], 0, Origin::Observed).expect("wall region");
    for y in 0..FINE_DIMS[1] {
        for x in 0..FINE_DIMS[0] {
            if x == 5 && y == 5 {
                continue;
            }
            complex
                .insert([x as i32, y as i32, 16], region)
                .expect("wall cell inside support");
        }
    }
    complex.pack()
}

fn authored_scene() -> RoomScene {
    let shell = [0.55, 0.55, 0.55];
    let wall = [0.58, 0.58, 0.58];
    let camera_position = [0.75, 1.2, 3.6];
    let camera_target = [0.75, 0.3, 2.2];
    let direction: [f32; 3] = [
        camera_target[0] - camera_position[0],
        camera_target[1] - camera_position[1],
        camera_target[2] - camera_position[2],
    ];
    let yaw = direction[0].atan2(direction[2]);
    let horizontal = (direction[0] * direction[0] + direction[2] * direction[2]).sqrt();
    let pitch = direction[1].atan2(horizontal);
    RoomScene {
        residual: None,
        observed: None,
        camera: RoomCamera {
            position: camera_position,
            yaw,
            pitch,
            fov_deg: 60.0,
        },
        room_min: ROOM_MIN,
        room_max: ROOM_MAX,
        lights: vec![RoomLight {
            position: [0.6875, 0.9, 0.75],
            color: [1.0, 1.0, 1.0],
            intensity: 25.0,
            radius: 0.1,
            direction: [0.0; 3],
            outer_cos: -1.0,
            inner_cos: -1.0,
            shadows: true,
            caustics: false,
            room: 0,
        }],
        panels: vec![
            // Room shell floor/ceiling/outer walls of thickness .06.
            panel([0.0, 0.0, 0.0], [4.0, 0.06, 4.0], shell),
            panel([0.0, 1.94, 0.0], [4.0, 2.0, 4.0], shell),
            panel([0.0, 0.0, 0.0], [0.06, 2.0, 4.0], shell),
            panel([3.94, 0.0, 0.0], [4.0, 2.0, 4.0], shell),
            panel([0.0, 0.0, 0.0], [4.0, 2.0, 0.06], shell),
            panel([0.0, 0.0, 3.94], [4.0, 2.0, 4.0], shell),
            // Opaque wall around the same fine hole as the pack. The two thin
            // horizontal strips are widened by 1 mm in x so the panel builder
            // keeps z as their thin (sheet-normal) axis instead of tying with
            // x; the hole x = .625...750, y = .625...750 stays exact.
            panel([0.0, 0.0, 2.0], [0.625, 2.0, 2.125], wall),
            panel([0.75, 0.0, 2.0], [4.0, 2.0, 2.125], wall),
            panel([0.624, 0.0, 2.0], [0.751, 0.625, 2.125], wall),
            panel([0.624, 0.75, 2.0], [0.751, 2.0, 2.125], wall),
        ],
        optics: None,
        scatter: None,
        local_scatter: None,
        field_charts: Vec::new(),
        options: RoomOptions {
            fxaa: false,
            gi_threshold: 0.002,
            ..RoomOptions::default()
        },
        spheres: Vec::new(),
        capsules: Vec::new(),
        side_room: None,
        portal: None,
        sectors: vec![(ROOM_MIN, ROOM_MAX)],
        portals: Vec::new(),
        sky: None,
        terrain: None,
        page_snapshot: None,
    }
}

fn render_luma(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    scene: &RoomScene,
    frame: &PreparedFrame,
) -> Result<f64, String> {
    let mut renderer = RoomRenderer::new_reference(
        device,
        queue,
        wgpu::TextureFormat::Rgba8UnormSrgb,
        GI_DIMS,
        [4, 4, 4],
        [4, 4, 4],
        [4, 4, 4],
    )?;
    renderer.update_with_frame(queue, scene, frame)?;
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("aperture_leak output"),
        size: wgpu::Extent3d {
            width: WIDTH,
            height: HEIGHT,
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
    renderer.render(device, queue, &view, WIDTH, HEIGHT, scene)?;
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .map_err(|error| format!("GPU poll failed: {error}"))?;
    let readback = renderer.read_gi(device, queue, scene.room_min, scene.room_max)?;
    let mut luma = 0.0f64;
    for z in 5..GI_DIMS[2] {
        for y in 0..GI_DIMS[1] {
            for x in 0..GI_DIMS[0] {
                let value = readback
                    .probe([x as i32, y as i32, z as i32])
                    .ok_or_else(|| format!("GI missing far-side cell [{x},{y},{z}]"))?;
                luma += 0.2126 * value[0] as f64
                    + 0.7152 * value[1] as f64
                    + 0.0722 * value[2] as f64;
            }
        }
    }
    Ok(luma)
}

fn print_human(report: &serde_json::Value) {
    println!(
        "aperture_leak: fixture {} cpu_pass {} free_to_hole {:.6} hole_to_free {:.6} solid_to_hole {:.6} scalar_product {:.6} subcell_product {:.6} luma closed {:.6} scalar {:.6} subcell {:.6} excess scalar {:.6} subcell {:.6} ratio {:.4} {}",
        report["fixture"].as_str().unwrap_or(""),
        report["cpu_pass"].as_bool().unwrap_or(false),
        report["cpu"]["free_to_hole"].as_f64().unwrap_or(0.0),
        report["cpu"]["hole_to_free"].as_f64().unwrap_or(0.0),
        report["cpu"]["solid_to_hole"].as_f64().unwrap_or(0.0),
        report["cpu"]["scalar_product"].as_f64().unwrap_or(0.0),
        report["cpu"]["subcell_product"].as_f64().unwrap_or(0.0),
        report["closed_luma"].as_f64().unwrap_or(0.0),
        report["scalar_luma"].as_f64().unwrap_or(0.0),
        report["subcell_luma"].as_f64().unwrap_or(0.0),
        report["excess_scalar"].as_f64().unwrap_or(0.0),
        report["excess_subcell"].as_f64().unwrap_or(0.0),
        report["ratio"].as_f64().unwrap_or(f64::NAN),
        if report["pass"].as_bool().unwrap_or(false) {
            "PASS"
        } else {
            "FAIL"
        }
    );
}

fn main() -> Result<(), String> {
    let json_output = std::env::args().any(|arg| arg == "--json");
    let authored = authored_scene();
    let (observed_scene, observed_frame) = observe_scene(&authored, 4.0, 24, GI_DIMS)?;
    let pack = wall_pack();

    let cells = GI_DIMS[0] * GI_DIMS[1] * GI_DIMS[2];
    let sub_cells = cells * APERTURE_SUB * APERTURE_SUB * APERTURE_SUB;
    let mut coarse_support = vec![1u8; cells];
    let mut coarse_aperture = vec![1.0f32; cells];
    let mut fine_aperture = vec![1.0f32; sub_cells];
    pack.project_support_sub(
        GI_DIMS,
        ROOM_MIN,
        ROOM_MAX,
        APERTURE_SUB,
        &mut coarse_support,
        &mut coarse_aperture,
        &mut fine_aperture,
    )?;
    let mut coarse_only_support = vec![1u8; cells];
    let mut coarse_only_aperture = vec![1.0f32; cells];
    pack.project_support(
        GI_DIMS,
        ROOM_MIN,
        ROOM_MAX,
        &mut coarse_only_support,
        &mut coarse_only_aperture,
    )?;

    let hole_index = (HOLE_CELL[2] * GI_DIMS[1] + HOLE_CELL[1]) * GI_DIMS[0] + HOLE_CELL[0];
    let open_counts = gi_support_counts(&coarse_support);
    let mut closed_support = coarse_support.clone();
    let mut closed_aperture = coarse_aperture.clone();
    for index in 0..cells {
        if closed_support[index] == 2 {
            closed_support[index] = 0;
        }
        if closed_support[index] == 0 {
            closed_aperture[index] = 0.0;
        }
    }
    let closed_counts = gi_support_counts(&closed_support);
    // Both public projections agree on the closed wall support; the fine
    // projection carries the hole as one coarse aperture cell.
    let closed_projection_agrees = closed_support == coarse_only_support;

    let free_to_hole = aperture_transmission_between(
        &fine_aperture,
        GI_DIMS,
        APERTURE_SUB,
        [1, 1, 3],
        [0, 0, 1],
    );
    let hole_to_free = aperture_transmission_between(
        &fine_aperture,
        GI_DIMS,
        APERTURE_SUB,
        [1, 1, 4],
        [0, 0, 1],
    );
    let solid_to_hole = aperture_transmission_between(
        &fine_aperture,
        GI_DIMS,
        APERTURE_SUB,
        [0, 0, 3],
        [0, 0, 1],
    );
    let scalar_sub = expand_aperture_sub(
        &coarse_support,
        &coarse_aperture,
        GI_DIMS,
        APERTURE_SUB,
    );
    let scalar_free_to_hole = aperture_transmission_between(
        &scalar_sub,
        GI_DIMS,
        APERTURE_SUB,
        [1, 1, 3],
        [0, 0, 1],
    ) as f64;
    let scalar_hole_to_free = aperture_transmission_between(
        &scalar_sub,
        GI_DIMS,
        APERTURE_SUB,
        [1, 1, 4],
        [0, 0, 1],
    ) as f64;
    let scalar_product = scalar_free_to_hole * scalar_hole_to_free;
    let subcell_product = (free_to_hole * hole_to_free) as f64;
    let scalar_expected = (49.0f64 / 64.0) * (49.0f64 / 64.0);
    let cpu_pass = closed_projection_agrees
        && (free_to_hole - 0.25).abs() <= 1.0e-4
        && (hole_to_free - 1.0).abs() <= 1.0e-4
        && solid_to_hole == 0.0
        && (subcell_product - 0.25).abs() <= 1.0e-4
        && (scalar_product - scalar_expected).abs() <= 1.0e-4;

    let closed_frame = {
        let mut frame = observed_frame.field.clone();
        frame.support = closed_support.clone();
        frame.aperture = closed_aperture.clone();
        frame.support_counts = closed_counts;
        frame
    };
    let scalar_frame = {
        let mut frame = observed_frame.field.clone();
        frame.support = coarse_support.clone();
        frame.aperture = coarse_aperture.clone();
        frame.support_counts = open_counts;
        frame
    };
    let mut closed_scene = observed_scene.clone();
    closed_scene.options.holon_pack = None;
    let mut scalar_scene = observed_scene.clone();
    scalar_scene.options.holon_pack = None;
    let mut subcell_scene = observed_scene.clone();
    subcell_scene.options.holon_pack = Some(Arc::new(pack.clone()));

    let (device, queue) = headless_device()?;
    let closed_luma = render_luma(&device, &queue, &closed_scene, &closed_frame)?;
    let scalar_luma = render_luma(&device, &queue, &scalar_scene, &scalar_frame)?;
    let subcell_luma =
        render_luma(&device, &queue, &subcell_scene, &observed_frame.field)?;

    let excess_scalar = scalar_luma - closed_luma;
    let excess_subcell = subcell_luma - closed_luma;
    let ratio = if excess_scalar > 1.0e-12 {
        excess_subcell / excess_scalar
    } else {
        f64::INFINITY
    };
    let pass = cpu_pass
        && excess_scalar > 0.0
        && excess_subcell > 0.0
        && ratio <= RATIO_THRESHOLD;
    let report = serde_json::json!({
        "schema": "rheo.aperture_leak.g7a.v1",
        "fixture": "subcell_aperture_wall_hole",
        "cpu": {
            "free_to_hole": free_to_hole,
            "hole_to_free": hole_to_free,
            "solid_to_hole": solid_to_hole,
            "scalar_free_to_hole": scalar_free_to_hole,
            "scalar_hole_to_free": scalar_hole_to_free,
            "scalar_product": scalar_product,
            "subcell_product": subcell_product,
            "closed_projection_agrees": closed_projection_agrees,
        },
        "cpu_pass": cpu_pass,
        "support_counts": {
            "open": open_counts,
            "closed": closed_counts,
        },
        "aperture_cell": coarse_aperture[hole_index],
        "aperture_cell_coord": HOLE_CELL,
        "closed_luma": closed_luma,
        "scalar_luma": scalar_luma,
        "subcell_luma": subcell_luma,
        "excess_scalar": excess_scalar,
        "excess_subcell": excess_subcell,
        "ratio": ratio,
        "ratio_threshold": RATIO_THRESHOLD,
        "pass": pass,
    });
    if json_output {
        println!(
            "{}",
            serde_json::to_string(&report).map_err(|error| error.to_string())?
        );
    } else {
        print_human(&report);
    }
    if !pass {
        return Err(format!(
            "aperture_leak failed: cpu_pass {cpu_pass} closed {closed_luma:.6} scalar {scalar_luma:.6} subcell {subcell_luma:.6} ratio {ratio:.4} threshold {RATIO_THRESHOLD:.3}"
        ));
    }
    Ok(())
}
