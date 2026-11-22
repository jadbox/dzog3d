//! RheoPlay bundle shell: load a procedural seed, show a menu, render with
//! `rheo-dzog-render`, and record frames. Bevy is presentation only; this
//! headless binary owns no scene pixels.

use std::path::{Path, PathBuf};
use std::process::Command;

use rheo_bundle::{read_manifest, read_section};
use rheo_dzog_render::level::FieldComplex;
use rheo_dzog_render::room::{
    Panel, PanelKind, RoomCamera, RoomLight, RoomOptions, RoomRenderer, RoomScene,
};
use serde::Deserialize;

const GI_DIMS: [usize; 3] = [24, 18, 36];
const OPTICS_DIMS: [usize; 3] = [4, 4, 4];
const SCATTER_DIMS: [usize; 3] = [32, 24, 32];
const LOCAL_DIMS: [usize; 3] = [4, 4, 4];

/// Player options.
#[derive(Clone, Debug)]
pub struct PlayOptions {
    pub bundle: PathBuf,
    pub play: bool,
    pub frames: u32,
    pub width: u32,
    pub height: u32,
    pub record: Option<PathBuf>,
    pub record_video: Option<PathBuf>,
    pub fps: f32,
}

impl Default for PlayOptions {
    fn default() -> Self {
        Self {
            bundle: PathBuf::new(),
            play: false,
            frames: 1,
            width: 640,
            height: 360,
            record: None,
            record_video: None,
            fps: 30.0,
        }
    }
}

/// Run the shell: menu only, or play/render.
pub fn run(options: &PlayOptions) -> Result<(), String> {
    if options.bundle.as_os_str().is_empty() {
        return Err("play: --bundle is required".into());
    }
    let bytes = std::fs::read(&options.bundle)
        .map_err(|error| format!("{}: {error}", options.bundle.display()))?;
    let manifest = read_manifest(&bytes)?;
    rheo_bundle::seed::validate(&manifest)?;
    let scene_json = read_section(&bytes, "scene").ok();
    let scene = match &scene_json {
        Some(bytes) => Some(parse_scene(bytes)?),
        None => None,
    };
    if !options.play {
        println!(
            "{}",
            menu_report(&options.bundle, &manifest, scene.as_ref(), &scene_json)
        );
        return Ok(());
    }
    let scene = scene.ok_or(
        "play: bundle has no `scene` section; the shell will not invent geometry. Run --menu to inspect.",
    )?;
    record(&scene, options)
}

fn menu_report(
    path: &Path,
    manifest: &serde_json::Value,
    scene: Option<&RoomScene>,
    scene_json: &Option<Vec<u8>>,
) -> String {
    let sections: Vec<String> = manifest["sections"]
        .as_array()
        .map(|values| {
            values
                .iter()
                .filter_map(|value| value["name"].as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default();
    let mut out = String::new();
    out.push_str("RheoPlay\n");
    out.push_str(&format!("  bundle:   {}\n", path.display()));
    out.push_str(&format!(
        "  schema:   {} ({})\n",
        manifest["schema"].as_str().unwrap_or("?"),
        manifest["fidelity"].as_str().unwrap_or("?")
    ));
    out.push_str(&format!("  sections: {}\n", sections.join(", ")));
    for name in ["family", "relations", "constraints"] {
        if let Ok(bytes) = read_section(&std::fs::read(path).unwrap_or_default(), name) {
            if let Ok(value) = serde_json::from_slice::<serde_json::Value>(&bytes) {
                out.push_str(&format!("  {name}: {}\n", summarize(&value)));
            }
        }
    }
    match scene {
        Some(scene) => out.push_str(&format!(
            "  scene:    {} panels, {} lights, room {:?}..{:?}\n  play:     --play --frames {} --record <dir>\n",
            scene.panels.len(),
            scene.lights.len(),
            scene.room_min,
            scene.room_max,
            scene_json.as_ref().map(|_| 1).unwrap_or(1)
        )),
        None => out.push_str(
            "  scene:    absent — no geometry will be rendered (the shell does not invent a level)\n",
        ),
    }
    out
}

fn summarize(value: &serde_json::Value) -> String {
    match value {
        serde_json::Value::Object(map) => {
            let keys: Vec<&str> = map.keys().map(String::as_str).take(6).collect();
            format!("{} field(s): {}", map.len(), keys.join(", "))
        }
        serde_json::Value::Array(values) => format!("{} entries", values.len()),
        other => other.to_string(),
    }
}

#[derive(Deserialize)]
struct SceneJson {
    room: RoomBox,
    camera: CameraJson,
    #[serde(default)]
    lights: Vec<LightJson>,
    #[serde(default)]
    panels: Vec<PanelJson>,
}

#[derive(Deserialize)]
struct RoomBox {
    min: [f32; 3],
    max: [f32; 3],
}

#[derive(Deserialize)]
struct CameraJson {
    position: [f32; 3],
    #[serde(default = "default_yaw")]
    yaw: f32,
    #[serde(default)]
    pitch: f32,
    #[serde(default = "default_fov")]
    fov_deg: f32,
}

fn default_yaw() -> f32 {
    std::f32::consts::PI
}

fn default_fov() -> f32 {
    60.0
}

#[derive(Deserialize)]
struct LightJson {
    position: [f32; 3],
    #[serde(default = "white")]
    color: [f32; 3],
    #[serde(default = "default_intensity")]
    intensity: f32,
    #[serde(default)]
    radius: f32,
}

fn white() -> [f32; 3] {
    [1.0; 3]
}

fn default_intensity() -> f32 {
    20.0
}

#[derive(Deserialize)]
struct PanelJson {
    min: [f32; 3],
    max: [f32; 3],
    #[serde(default = "grey")]
    albedo: [f32; 3],
}

fn grey() -> [f32; 3] {
    [0.5; 3]
}

/// Parse the bundle `scene` section into the renderer's scene.
pub fn parse_scene(bytes: &[u8]) -> Result<RoomScene, String> {
    let json: SceneJson =
        serde_json::from_slice(bytes).map_err(|error| format!("scene: {error}"))?;
    let mut panels = Vec::new();
    for panel in &json.panels {
        panels.push(Panel::new(
            panel.min,
            panel.max,
            PanelKind::Plain,
            panel.albedo,
            panel.albedo,
            0.0,
        ));
    }
    let lights = json
        .lights
        .iter()
        .map(|light| RoomLight {
            position: light.position,
            color: light.color,
            intensity: light.intensity,
            radius: light.radius,
            shadows: true,
            ..Default::default()
        })
        .collect();
    let scene = RoomScene {
        residual: None,
        observed: None,
        camera: RoomCamera {
            position: json.camera.position,
            yaw: json.camera.yaw,
            pitch: json.camera.pitch,
            fov_deg: json.camera.fov_deg,
        },
        room_min: json.room.min,
        room_max: json.room.max,
        lights,
        panels,
        optics: None,
        scatter: None,
        local_scatter: None,
        field_charts: Vec::new(),
        options: RoomOptions {
            fxaa: true,
            gi_albedo: 0.7,
            gi_threshold: 0.002,
            ..RoomOptions::default()
        },
        spheres: Vec::new(),
        capsules: Vec::new(),
        side_room: None,
        portal: None,
        sectors: vec![(json.room.min, json.room.max)],
        portals: Vec::new(),
        sky: None,
        terrain: None,
        page_snapshot: None,
    };
    scene.validate()?;
    Ok(scene)
}

fn record(authored: &RoomScene, options: &PlayOptions) -> Result<(), String> {
    let (device, queue) = headless_device()?;
    let mut renderer = RoomRenderer::new_sparse(
        &device,
        &queue,
        wgpu::TextureFormat::Rgba8UnormSrgb,
        GI_DIMS,
        OPTICS_DIMS,
        SCATTER_DIMS,
        LOCAL_DIMS,
    )?;
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("rheo-play output"),
        size: wgpu::Extent3d {
            width: options.width,
            height: options.height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    let padded = (options.width * 4).div_ceil(256) * 256;
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("rheo-play readback"),
        size: u64::from(padded * options.height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let record_dir = options.record.clone();
    if let Some(dir) = record_dir.as_ref() {
        std::fs::create_dir_all(dir).map_err(|error| format!("{}: {error}", dir.display()))?;
    }
    let mut complex = FieldComplex::from_scene_sections(authored, 16.0, 24, GI_DIMS)?;
    let base_yaw = authored.camera.yaw;
    for frame in 0..options.frames.max(1) {
        let mut scene = authored.clone();
        scene.camera.yaw = base_yaw + frame as f32 * 0.01;
        complex.update(scene.camera.position, scene.camera.forward(), 64.0);
        complex.flush();
        let level_frame = complex.prepare(scene.camera.position);
        let observed = complex.observed_geometry_pages(&level_frame);
        scene.observed = Some(observed);
        scene.field_charts = complex.field_charts.clone();
        scene.panels.clear();
        scene.spheres.clear();
        scene.capsules.clear();
        renderer.update_with_frame(&queue, &scene, &level_frame.field)?;
        renderer.render(
            &device,
            &queue,
            &view,
            options.width,
            options.height,
            &scene,
        )?;
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("rheo-play copy"),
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
                    rows_per_image: Some(options.height),
                },
            },
            wgpu::Extent3d {
                width: options.width,
                height: options.height,
                depth_or_array_layers: 1,
            },
        );
        queue.submit(Some(encoder.finish()));
        let slice = readback.slice(..);
        let (sender, receiver) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |result| {
            let _ = sender.send(result);
        });
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|error| format!("GPU poll: {error}"))?;
        receiver
            .recv()
            .map_err(|error| format!("map channel: {error}"))?
            .map_err(|error| format!("map: {error}"))?;
        let mapped = slice
            .get_mapped_range()
            .map_err(|error| format!("map range: {error}"))?;
        let mut rgba = Vec::with_capacity((options.width * options.height * 4) as usize);
        for row in 0..options.height {
            let start = (row * padded) as usize;
            rgba.extend_from_slice(&mapped[start..start + (options.width * 4) as usize]);
        }
        drop(mapped);
        readback.unmap();
        if let Some(dir) = record_dir.as_ref() {
            let path = dir.join(format!("frame_{frame:04}.png"));
            image::save_buffer(
                &path,
                &rgba,
                options.width,
                options.height,
                image::ColorType::Rgba8,
            )
            .map_err(|error| format!("{}: {error}", path.display()))?;
        }
        println!(
            "rheo-play: frame {frame} {}x{}",
            options.width, options.height
        );
    }
    if let (Some(dir), Some(video)) = (record_dir.as_ref(), options.record_video.as_ref()) {
        encode_video(dir, video, options.fps)?;
    }
    Ok(())
}

fn encode_video(dir: &Path, video: &Path, fps: f32) -> Result<(), String> {
    if let Some(parent) = video.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let status = Command::new("ffmpeg")
        .args([
            "-y",
            "-loglevel",
            "error",
            "-framerate",
            &fps.to_string(),
            "-i",
            &format!("{}/frame_%04d.png", dir.display()),
            "-f",
            "lavfi",
            "-i",
            "anullsrc=r=44100:cl=stereo",
            "-c:v",
            "libsvtav1",
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "aac",
            "-shortest",
            video.to_str().ok_or("record-video: non-UTF8 path")?,
        ])
        .status()
        .map_err(|error| format!("ffmpeg: {error}"))?;
    if !status.success() {
        return Err(format!("ffmpeg failed with {status}"));
    }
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
        label: Some("rheo-play"),
        required_features: wgpu::Features::empty(),
        required_limits: adapter.limits(),
        experimental_features: wgpu::ExperimentalFeatures::disabled(),
        memory_hints: wgpu::MemoryHints::Performance,
        trace: wgpu::Trace::Off,
    }))
    .map_err(|error| format!("no GPU device: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scene_section_builds_a_room_and_rejects_missing_camera() {
        let json = br#"{
            "room": {"min":[-6,0,-6], "max":[6,3,6]},
            "camera": {"position":[0,1.6,4], "yaw":3.14, "fov_deg":60},
            "lights": [{"position":[0,2.8,0], "intensity":25, "radius":0.2}],
            "panels": [{"min":[-6,0,-6], "max":[6,0.05,6], "albedo":[0.5,0.45,0.4]}]
        }"#;
        let scene = parse_scene(json).unwrap();
        assert_eq!(scene.panels.len(), 1);
        assert_eq!(scene.lights.len(), 1);
        assert!(parse_scene(b"{}").is_err());
    }
}
