//! G7b pinned floor-wall GI band gate.
//!
//! A 6x3x6 room publishes one `HolonPack` whose fine boundary sheets block the
//! outer coarse GI layers (floor/ceiling/side walls). A single light far across
//! the room gives an almost uniform direct field; the camera slides smoothly
//! along the wall (0.03 m/frame, 24 frames) across the floor-wall junction.
//! Before the boundary-flux fill, the wall-base and floor-near-wall samples
//! landed in a blocked perpendicular boundary cell and read zero, leaving a
//! dark band whose GI contribution collapsed at the junction and raising the
//! consecutive-frame difference above the `field_gain = 0` floor.
//!
//! The gate measures both:
//!   * `base_flux_ratio`: GI luma contribution in the wall-base strip divided
//!     by the wall-mid strip (must stay near 1, not collapse to 0);
//!   * `frame_ratio`: max consecutive mean absolute frame difference with GI
//!     divided by the `field_gain = 0` floor (must be <= 1).
//!
//! `cargo run -p rheo-dzog-render --profile fast --example floor_wall_band -- [--json]`

use std::sync::Arc;

use rheo_dzog::holon::{HolonComplex, HolonPack, HolonPlane, HolonRegion, HolonSupport};
use rheo_dzog::provenance::Origin;
use rheo_dzog_render::field_scene::PreparedFrame;
use rheo_dzog_render::level::observe_scene;
use rheo_dzog_render::room::{
    Panel, PanelKind, RoomCamera, RoomLight, RoomOptions, RoomRenderer, RoomScene,
};

const GI_DIMS: [usize; 3] = [24, 12, 24];
const FINE_DIMS: [usize; 3] = [48, 24, 48];
const FINE_CELL: f32 = 0.125;
const ROOM_MIN: [f32; 3] = [0.0, 0.0, 0.0];
const ROOM_MAX: [f32; 3] = [6.0, 3.0, 6.0];
const WIDTH: u32 = 640;
const HEIGHT: u32 = 360;
const FRAMES: u32 = 24;
const WARMUP: u32 = 48;
const STEP_M: f32 = 0.03;
const START: [f32; 3] = [1.2, 0.9, 1.2];
const YAW: f32 = std::f32::consts::FRAC_PI_2;
const PITCH: f32 = -0.05;
const FRAME_RATIO_MAX: f64 = 1.0;
const BASE_FLUX_RATIO_MIN: f64 = 0.75;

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
        label: Some("floor_wall_band"),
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

fn boundary_pack() -> HolonPack {
    let support = HolonSupport::new(FINE_DIMS, [0.0; 3], FINE_CELL).expect("fine support");
    let mut complex = HolonComplex::new(support);
    let mut add_sheet = |normal: [f32; 3], offset: f32, axis: usize, layer: usize| {
        let plane = HolonPlane::new(normal, offset, 1.0, 0.0).expect("boundary plane");
        let region = HolonRegion::from_planes(&[plane], 0, Origin::Observed).expect("region");
        for z in 0..FINE_DIMS[2] {
            for y in 0..FINE_DIMS[1] {
                for x in 0..FINE_DIMS[0] {
                    let coord = match axis {
                        0 => x,
                        1 => y,
                        _ => z,
                    };
                    if coord == layer {
                        let _ = complex.insert([x as i32, y as i32, z as i32], region);
                    }
                }
            }
        }
    };
    add_sheet([0.0, 1.0, 0.0], 0.0, 1, 0);
    add_sheet([0.0, -1.0, 0.0], 3.0, 1, FINE_DIMS[1] - 1);
    add_sheet([0.0, 0.0, 1.0], 0.0, 2, 0);
    add_sheet([0.0, 0.0, -1.0], 6.0, 2, FINE_DIMS[2] - 1);
    add_sheet([1.0, 0.0, 0.0], 0.0, 0, 0);
    add_sheet([-1.0, 0.0, 0.0], 6.0, 0, FINE_DIMS[0] - 1);
    complex.pack()
}

fn authored_scene() -> RoomScene {
    let shell = [0.55, 0.55, 0.55];
    RoomScene {
        residual: None,
        observed: None,
        camera: RoomCamera {
            position: START,
            yaw: YAW,
            pitch: PITCH,
            fov_deg: 60.0,
        },
        room_min: ROOM_MIN,
        room_max: ROOM_MAX,
        lights: vec![RoomLight {
            // Far across the room: nearly uniform direct irradiance over the
            // junction, so any temporal spike is the GI field, not key falloff.
            position: [3.0, 2.85, 5.4],
            color: [1.0, 0.98, 0.94],
            intensity: 18.0,
            radius: 0.12,
            direction: [0.0; 3],
            outer_cos: -1.0,
            inner_cos: -1.0,
            shadows: true,
            caustics: false,
            room: 0,
        }],
        panels: vec![
            panel([0.0, 0.0, 0.0], [6.0, 0.06, 6.0], shell),
            panel([0.0, 2.94, 0.0], [6.0, 3.0, 6.0], shell),
            panel([0.0, 0.0, 0.0], [0.06, 3.0, 6.0], shell),
            panel([5.94, 0.0, 0.0], [6.0, 3.0, 6.0], shell),
            panel([0.0, 0.0, 0.0], [6.0, 3.0, 0.06], shell),
            panel([0.0, 0.0, 5.94], [6.0, 3.0, 6.0], shell),
        ],
        optics: None,
        scatter: None,
        local_scatter: None,
        field_charts: Vec::new(),
        options: RoomOptions {
            fxaa: false,
            bloom: false,
            gi_threshold: 0.002,
            holon_pack: Some(Arc::new(boundary_pack())),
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

fn render_frame(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    renderer: &mut RoomRenderer,
    scene: &RoomScene,
    frame: &PreparedFrame,
) -> Result<Vec<u8>, String> {
    renderer.update_with_frame(queue, scene, frame)?;
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("floor_wall_band output"),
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
    renderer.render(device, queue, &view, WIDTH, HEIGHT, scene)?;
    let padded = (WIDTH * 4).div_ceil(256) * 256;
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("floor_wall_band readback"),
        size: u64::from(padded * HEIGHT),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("floor_wall_band copy"),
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
    drop(mapped);
    readback.unmap();
    Ok(rgba)
}

fn luma(rgba: &[u8]) -> Vec<f32> {
    rgba.chunks_exact(4)
        .map(|px| 0.2126 * px[0] as f32 + 0.7152 * px[1] as f32 + 0.0722 * px[2] as f32)
        .collect()
}

fn pose_at(index: u32) -> RoomCamera {
    RoomCamera {
        position: [START[0], START[1], START[2] - index as f32 * STEP_M],
        yaw: YAW,
        pitch: PITCH,
        fov_deg: 60.0,
    }
}

struct Metrics {
    max_frame_diff: f64,
    max_pixel_diff: f64,
    mean_luma: f64,
    first_luma: Vec<f32>,
}

fn run(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    base_scene: &RoomScene,
    frame: &PreparedFrame,
    sparse: bool,
    field0: bool,
    save_tag: Option<&str>,
) -> Result<Metrics, String> {
    let mut scene = base_scene.clone();
    if field0 {
        scene.options.field_gain = 0.0;
    }
    let mut renderer = if sparse {
        RoomRenderer::new_sparse(
            device,
            queue,
            wgpu::TextureFormat::Rgba8UnormSrgb,
            GI_DIMS,
            [4, 4, 4],
            [4, 4, 4],
            [4, 4, 4],
        )?
    } else {
        RoomRenderer::new_reference(
            device,
            queue,
            wgpu::TextureFormat::Rgba8UnormSrgb,
            GI_DIMS,
            [4, 4, 4],
            [4, 4, 4],
            [4, 4, 4],
        )?
    };
    {
        let mut warm = scene.clone();
        warm.camera = pose_at(0);
        for _ in 0..WARMUP {
            let _ = render_frame(device, queue, &mut renderer, &warm, frame)?;
        }
    }
    let mut prev: Option<Vec<f32>> = None;
    let mut first_luma = Vec::new();
    let mut max_frame_diff = 0.0f64;
    let mut max_pixel_diff = 0.0f64;
    let mut sum_luma = 0.0f64;
    for index in 0..FRAMES {
        let mut posed = scene.clone();
        posed.camera = pose_at(index);
        let rgba = render_frame(device, queue, &mut renderer, &posed, frame)?;
        if let Some(tag) = save_tag {
            let dir = std::path::PathBuf::from(tag);
            let _ = std::fs::create_dir_all(&dir);
            let _ = image::save_buffer(
                dir.join(format!("frame_{index:03}.png")),
                &rgba,
                WIDTH,
                HEIGHT,
                image::ColorType::Rgba8,
            );
        }
        let frame_luma = luma(&rgba);
        if index == 0 {
            first_luma = frame_luma.clone();
        }
        sum_luma += frame_luma.iter().map(|v| *v as f64).sum::<f64>() / frame_luma.len() as f64;
        if let Some(previous) = prev.as_ref() {
            let mut sum = 0.0f64;
            let mut peak = 0.0f64;
            for (a, b) in previous.iter().zip(frame_luma.iter()) {
                let delta = (*a - *b).abs() as f64;
                sum += delta;
                if delta > peak {
                    peak = delta;
                }
            }
            max_frame_diff = max_frame_diff.max(sum / frame_luma.len() as f64);
            max_pixel_diff = max_pixel_diff.max(peak);
        }
        prev = Some(frame_luma);
    }
    Ok(Metrics {
        max_frame_diff,
        max_pixel_diff,
        mean_luma: sum_luma / FRAMES as f64,
        first_luma,
    })
}

fn strip_mean(luma: &[f32], rows: std::ops::Range<usize>, cols: std::ops::Range<usize>) -> f64 {
    let mut total = 0.0f64;
    let mut count = 0usize;
    for y in rows {
        for x in cols.clone() {
            total += luma[y * WIDTH as usize + x] as f64;
            count += 1;
        }
    }
    total / count.max(1) as f64
}

fn analyze(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    scene: &RoomScene,
    frame: &PreparedFrame,
    sparse: bool,
    save_prefix: Option<String>,
) -> Result<serde_json::Value, String> {
    let prefix_on = save_prefix.as_deref().map(|p| format!("{p}/on"));
    let prefix_off = save_prefix.as_deref().map(|p| format!("{p}/off"));
    let on = run(device, queue, scene, frame, sparse, false, prefix_on.as_deref())?;
    let off = run(device, queue, scene, frame, sparse, true, prefix_off.as_deref())?;
    // Locate the floor-wall junction from the field0 geometry edge: strongest
    // vertical luma gradient in a wall column strip.
    let cols = 120..200usize;
    let mut junction_row = 150usize;
    let mut best_gradient = -1.0f64;
    for row in 150..280usize {
        let above = strip_mean(&off.first_luma, row - 1..row, cols.clone());
        let below = strip_mean(&off.first_luma, row..row + 1, cols.clone());
        let gradient = (below - above).abs();
        if gradient > best_gradient {
            best_gradient = gradient;
            junction_row = row;
        }
    }
    let mid_rows = junction_row.saturating_sub(75)..junction_row.saturating_sub(55);
    let base_rows = junction_row.saturating_sub(18)..junction_row.saturating_sub(8);
    let on_mid = strip_mean(&on.first_luma, mid_rows.clone(), cols.clone());
    let off_mid = strip_mean(&off.first_luma, mid_rows, cols.clone());
    let on_base = strip_mean(&on.first_luma, base_rows.clone(), cols.clone());
    let off_base = strip_mean(&off.first_luma, base_rows, cols);
    let gi_mid = on_mid - off_mid;
    let gi_base = on_base - off_base;
    let base_flux_ratio = if gi_mid > 1.0e-6 {
        gi_base / gi_mid
    } else {
        0.0
    };
    let frame_ratio = if off.max_frame_diff > 1.0e-9 {
        on.max_frame_diff / off.max_frame_diff
    } else {
        f64::INFINITY
    };
    let pass = frame_ratio <= FRAME_RATIO_MAX && base_flux_ratio >= BASE_FLUX_RATIO_MIN;
    Ok(serde_json::json!({
        "renderer": if sparse { "sparse" } else { "dense" },
        "junction_row": junction_row,
        "gi_on_max_frame_diff": on.max_frame_diff,
        "field0_max_frame_diff": off.max_frame_diff,
        "frame_ratio": frame_ratio,
        "gi_on_max_pixel_diff": on.max_pixel_diff,
        "field0_max_pixel_diff": off.max_pixel_diff,
        "gi_mid_contribution": gi_mid,
        "gi_base_contribution": gi_base,
        "base_flux_ratio": base_flux_ratio,
        "gi_on_mean_luma": on.mean_luma,
        "field0_mean_luma": off.mean_luma,
        "pass": pass,
    }))
}

fn main() -> Result<(), String> {
    let json_output = std::env::args().any(|arg| arg == "--json");
    let authored = authored_scene();
    let (mut scene, frame) = observe_scene(&authored, 4.0, 24, GI_DIMS)?;
    scene.options.holon_pack = Some(Arc::new(boundary_pack()));
    let (device, queue) = headless_device()?;
    let save_prefix = rheo_env::var("FLOOR_WALL_BAND_SAVE").ok();
    let dense = analyze(
        &device,
        &queue,
        &scene,
        &frame.field,
        false,
        save_prefix.as_deref().map(|p| format!("{p}/dense")),
    )?;
    let sparse = analyze(
        &device,
        &queue,
        &scene,
        &frame.field,
        true,
        save_prefix.as_deref().map(|p| format!("{p}/sparse")),
    )?;
    let pass = dense["pass"].as_bool().unwrap_or(false)
        && sparse["pass"].as_bool().unwrap_or(false);
    let report = serde_json::json!({
        "schema": "rheo.floor_wall_band.g7b.v1",
        "fixture": "pinned_floor_wall_boundary_sheet",
        "room_min": ROOM_MIN,
        "room_max": ROOM_MAX,
        "gi_dims": GI_DIMS,
        "frames": FRAMES,
        "warmup": WARMUP,
        "step_m": STEP_M,
        "thresholds": {
            "frame_ratio_max": FRAME_RATIO_MAX,
            "base_flux_ratio_min": BASE_FLUX_RATIO_MIN,
        },
        "dense": dense,
        "sparse": sparse,
        "pass": pass,
    });
    if json_output {
        println!(
            "{}",
            serde_json::to_string(&report).map_err(|error| error.to_string())?
        );
    } else {
        println!(
            "floor_wall_band: dense frame_ratio {:.4} (on {:.4} / field0 {:.4}) base_flux_ratio {:.4} | sparse frame_ratio {:.4} (on {:.4} / field0 {:.4}) base_flux_ratio {:.4} -> {}",
            report["dense"]["frame_ratio"].as_f64().unwrap_or(f64::NAN),
            report["dense"]["gi_on_max_frame_diff"].as_f64().unwrap_or(f64::NAN),
            report["dense"]["field0_max_frame_diff"].as_f64().unwrap_or(f64::NAN),
            report["dense"]["base_flux_ratio"].as_f64().unwrap_or(f64::NAN),
            report["sparse"]["frame_ratio"].as_f64().unwrap_or(f64::NAN),
            report["sparse"]["gi_on_max_frame_diff"].as_f64().unwrap_or(f64::NAN),
            report["sparse"]["field0_max_frame_diff"].as_f64().unwrap_or(f64::NAN),
            report["sparse"]["base_flux_ratio"].as_f64().unwrap_or(f64::NAN),
            if pass { "PASS" } else { "FAIL" },
        );
    }
    if !pass {
        return Err(format!(
            "floor_wall_band failed: dense {dense} sparse {sparse}"
        ));
    }
    Ok(())
}
