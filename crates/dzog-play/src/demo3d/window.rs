//! Windowed winit + wgpu front end. Uses the same shader/renderer as `--bot`.

use std::sync::Arc;
use std::time::Instant;

use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{DeviceEvent, DeviceId, ElementState, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{CursorGrabMode, Window, WindowId};

use super::scene::{CLOTH_MAX, CLOTH_MIN, PORTAL_MAX, PORTAL_MIN, WATER_MAX, WATER_MIN, Scene};

/// The windowed showcase scene: the certified room plus the scenic
/// waterfall outside the door (hanging sheet + pool, one Shell + flow
/// charts). Deliberately window-only — headless gates build `Scene::new()`
/// directly and stay bit-identical; the showcase adds, never alters, the
/// certified scene. Used at startup and on the R reset alike. Affordable
/// only since the caustic focus cache (ledger 8.61): before it, water cost
/// ~180 ms/frame in prepare, then ~180 ms in upload via chart rebuilds.
fn showcase_scene() -> Result<Scene, String> {
    let mut scene = Scene::new()?;
    scene.enable_showcase();
    Ok(scene)
}
use rheo_dzog_render::room::{PresentationUpload, RoomRenderer};

/// The one clock (v3 P0). The window is a display cadence, not a physics
/// clock: it accumulates wall time and steps the scene at the scene's own
/// fixed dt (1/120, the `SimClock` in `Scene`). Stepping at the display rate
/// (1/60) froze windowed physics outright: `Scene::step` rejects any dt that
/// is not its clock, so every step failed while the camera kept moving.
const DT: f64 = 1.0 / 120.0;
/// Catch-up cap per redraw. At a measured 8.5–15 ms per field step a 60 fps
/// frame owes ~2 steps; 4 absorbs a hitch without spiralling. Time beyond the
/// cap is dropped and counted: under load the sim slows, it never freezes.
const MAX_STEPS: u32 = 4;

/// How many fixed steps an accumulated wall interval owes, capped.
/// Returns (steps to take, remainder carried, steps dropped). Pure, so the
/// one-clock law is testable without a window.
fn owed_steps(accumulator: f64, dt: f64, max_steps: u32) -> (u32, f64, u64) {
    let owed = (accumulator.max(0.0) / dt).floor();
    let steps = owed.min(f64::from(max_steps));
    let remainder = accumulator - steps * dt;
    if steps >= f64::from(max_steps) && remainder >= dt {
        ((max_steps), 0.0, (remainder / dt).floor() as u64)
    } else {
        (steps as u32, remainder, 0)
    }
}

/// Nearest-rank percentile; 0 for no samples.
fn percentile(samples: &[f64], q: f64) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let mut sorted = samples.to_vec();
    sorted.sort_by(f64::total_cmp);
    let rank = (q * samples.len() as f64).ceil() as usize;
    sorted[rank.saturating_sub(1).min(sorted.len() - 1)]
}

pub fn run() -> Result<(), String> {
    let event_loop = EventLoop::new().map_err(|error| format!("event loop: {error}"))?;
    // Wait, then request the next redraw from `about_to_wait`. Poll plus a
    // redraw request is a busy loop that burns a core and can starve the
    // compositor's event queue.
    event_loop.set_control_flow(ControlFlow::Wait);
    let mut app = App {
        started: Instant::now(),
        close_deadline: rheo_env::var("DEMO3D_CLOSE_MS")
            .ok()
            .and_then(|value| value.parse::<u64>().ok())
            .map(std::time::Duration::from_millis),
        ..App::default()
    };
    event_loop
        .run_app(&mut app)
        .map_err(|error| format!("event loop: {error}"))
}

impl Default for App {
    fn default() -> Self {
        Self {
            state: None,
            started: Instant::now(),
            close_deadline: None,
        }
    }
}

struct App {
    state: Option<WindowState>,
    started: Instant,
    close_deadline: Option<std::time::Duration>,
}

struct Keys {
    forward: bool,
    back: bool,
    left: bool,
    right: bool,
}

struct WindowState {
    // Teardown order matters: the surface, renderer, device, and instance must
    // drop before the window they reference. `window` is deliberately last.
    renderer: RoomRenderer,
    queue: wgpu::Queue,
    device: wgpu::Device,
    config: wgpu::SurfaceConfiguration,
    surface: wgpu::Surface<'static>,
    _instance: wgpu::Instance,
    scene: Scene,
    keys: Keys,
    last: Instant,
    accumulator: f64,
    frames: u64,
    steps_in_frame: u32,
    dropped: u64,
    step_ms: f64,
    prepare_ms: f64,
    upload_ms: f64,
    render_ms: f64,
    // Cumulative per-phase samples for the p50/p95 ledger (v3 P0). One f64 per
    // phase per frame; a demo session is not a long-running service.
    step_samples: Vec<f64>,
    prepare_samples: Vec<f64>,
    upload_samples: Vec<f64>,
    render_samples: Vec<f64>,
    /// Opening attract tour (showcase): a slow loop of feature vignettes
    /// (room overview, glass ball + caustic, cloth target, terrace portal,
    /// waterfall + pool) until the first input. Poses derive from scene
    /// constants, one list. Off under DEMO3D_AUTOWALK (that path drives)
    /// or DEMO3D_NO_ATTRACT=1.
    attract: bool,
    attract_started: Instant,
    /// In-engine screenshot: env DEMO3D_SCREENSHOT_MS schedules one capture
    /// (ms after window creation), F9 re-arms it immediately. Captures copy
    /// the presented frame via GPU readback — no OS screenshot involved, so
    /// lock screens / headless sessions cannot corrupt the evidence.
    screenshot_at: Option<Instant>,
    screenshot_done: bool,
    /// Frame-sequence capture for showcase clips: DEMO3D_CAPTURE_DIR +
    /// DEMO3D_CAPTURE_EVERY_MS (+ optional DEMO3D_CAPTURE_START_MS) writes
    /// frame_NNNN.png at an interval via the same readback path; stitch
    /// with ffmpeg into out/ MP4 per the media convention.
    capture_dir: Option<String>,
    capture_every: Option<std::time::Duration>,
    capture_due: Option<Instant>,
    capture_index: u32,
    hud_state_key: Option<u16>,
    fps_window_start: Instant,
    fps_window_frames: u32,
    display_fps: f64,
    display_frame_ms: f64,
    window: Arc<Window>,
}

impl WindowState {
    fn new(event_loop: &ActiveEventLoop) -> Result<Self, String> {
        let window = Arc::new(
            event_loop
                .create_window(
                    Window::default_attributes()
                        .with_title("dzog — Bohm–Hiley active information showcase")
                        .with_inner_size(LogicalSize::new(1920, 1080)),
                )
                .map_err(|error| format!("window: {error}"))?,
        );
        if rheo_env::var("DEMO3D_NO_GRAB").is_err() {
            let _ = window.set_cursor_grab(CursorGrabMode::Locked);
        }
        window.set_cursor_visible(false);
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_with_display_handle(
            Box::new(window.clone()),
        ));
        let surface = instance
            .create_surface(window.clone())
            .map_err(|error| format!("surface: {error}"))?;
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            force_fallback_adapter: false,
            apply_limit_buckets: false,
        }))
        .map_err(|error| format!("no GPU adapter: {error}"))?;
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("demo3d window"),
            required_features: if adapter.features().contains(wgpu::Features::PIPELINE_CACHE) {
                wgpu::Features::PIPELINE_CACHE
            } else {
                wgpu::Features::empty()
            },
            // Match headless: the one field binds every support its sections
            // read at once. The downlevel default caps sampled textures and
            // storage buffers below what the unified field needs.
            required_limits: adapter.limits(),
            experimental_features: wgpu::ExperimentalFeatures::disabled(),
            memory_hints: wgpu::MemoryHints::Performance,
            trace: wgpu::Trace::Off,
        }))
        .map_err(|error| format!("no GPU device: {error}"))?;
        let capabilities = surface.get_capabilities(&adapter);
        let format = capabilities
            .formats
            .iter()
            .copied()
            .find(wgpu::TextureFormat::is_srgb)
            .unwrap_or(capabilities.formats[0]);
        let mut config = surface
            .get_default_config(&adapter, 1920, 1080)
            .ok_or_else(|| "surface has no default config".to_string())?;
        config.format = format;
        // No vsync: the demo's frame time is the GPU's, not two compositor
        // periods. The surface falls back to a supported mode if needed.
        config.present_mode = wgpu::PresentMode::AutoNoVsync;
        surface.configure(&device, &config);
        // Map the window now; the cold pipeline build is not a reason for a
        // minute of blank desktop.
        window.set_title("dzog demo3d — archery range (compiling pipelines)");
        if let Err(error) = rheo_dzog_render::room::present_clear_frame(&device, &queue, &surface) {
            eprintln!("demo3d: window map frame: {error}");
        }
        eprintln!("demo3d: window open; compiling pipelines (first launch is cold)");
        let scene = showcase_scene()?;
        // One clock, checked where the two meet: if the window's fixed step and
        // the scene's SimClock ever disagree, fail at startup — never freeze
        // physics behind a moving camera.
        let scene_dt = f64::from(scene.projections.clock.dt);
        if (DT - scene_dt).abs() > 1.0e-6 {
            return Err(format!(
                "window dt {DT} disagrees with scene clock {scene_dt}: one clock or none"
            ));
        }
        let mut renderer = RoomRenderer::new_reference(
            &device,
            &queue,
            format,
            super::scene::GI_DIMS,
            scene.optics.dims,
            super::scene::SCATTER_DIMS,
            super::scene::LOCAL_SCATTER_DIMS,
        )?;
        // Publish the default display/GI calibration block (arch7/arch8):
        // `holons.params` starts zeroed, so without this the one GI field's
        // flux and relief/dust gains are multiplied by zero in showcase.
        renderer.set_render_calibration(&queue, super::showcase::ShowcaseState::render_calibration());
        window.set_title("dzog — Bohm–Hiley active information showcase (SPACE toggles field)");
        Ok(Self {
            renderer,
            queue,
            device,
            config,
            surface,
            _instance: instance,
            scene,
            keys: Keys {
                forward: false,
                back: false,
                left: false,
                right: false,
            },
            last: Instant::now(),
            accumulator: 0.0,
            frames: 0,
            steps_in_frame: 0,
            dropped: 0,
            step_ms: 0.0,
            prepare_ms: 0.0,
            upload_ms: 0.0,
            render_ms: 0.0,
            step_samples: Vec::new(),
            prepare_samples: Vec::new(),
            upload_samples: Vec::new(),
            render_samples: Vec::new(),
            attract: rheo_env::var_os("DEMO3D_AUTOWALK").is_none()
                && rheo_env::var_os("DEMO3D_NO_ATTRACT").is_none(),
            // DEMO3D_TOUR_OFFSET_MS starts the tour at a later vignette
            // (showcase clips of one feature without the wait).
            attract_started: Instant::now()
                - std::time::Duration::from_millis(
                    rheo_env::var("DEMO3D_TOUR_OFFSET_MS")
                        .ok()
                        .and_then(|v| v.parse::<u64>().ok())
                        .unwrap_or(0),
                ),
            screenshot_at: rheo_env::var("DEMO3D_SCREENSHOT_MS")
                .ok()
                .and_then(|v| v.parse::<u64>().ok())
                .map(|ms| Instant::now() + std::time::Duration::from_millis(ms)),
            screenshot_done: false,
            capture_dir: rheo_env::var("DEMO3D_CAPTURE_DIR").ok(),
            capture_every: rheo_env::var("DEMO3D_CAPTURE_EVERY_MS")
                .ok()
                .and_then(|v| v.parse::<u64>().ok())
                .map(std::time::Duration::from_millis),
            capture_due: rheo_env::var("DEMO3D_CAPTURE_START_MS")
                .ok()
                .and_then(|v| v.parse::<u64>().ok())
                .map(|ms| Instant::now() + std::time::Duration::from_millis(ms)),
            capture_index: 0,
            hud_state_key: None,
            fps_window_start: Instant::now(),
            fps_window_frames: 0,
            display_fps: 0.0,
            display_frame_ms: 0.0,
            window,
        })
    }

    fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        self.config.width = width;
        self.config.height = height;
        self.surface.configure(&self.device, &self.config);
    }

    /// Attract tour: one looped list of (camera, look-at) vignettes, one
    /// per headline feature, targets derived from scene constants (sphere
    /// centre, cloth bounds, portal bounds) so the tour follows the scene
    /// if it moves. Each 9 s segment smoothsteps between vignettes — the
    /// easing dwells at both ends, so each feature holds in frame before
    /// the camera travels on. Any input ends the tour (handlers clear
    /// `attract`), so the handoff is seamless.
    fn attract_camera(&mut self) {
        let mid = |a: [f32; 3], b: [f32; 3]| {
            [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5, (a[2] + b[2]) * 0.5]
        };
        let _cloth = mid(CLOTH_MIN, CLOTH_MAX);
        let _portal = mid(PORTAL_MIN, PORTAL_MAX);
        let _fall = mid(WATER_MIN, WATER_MAX);
        let poses: [([f32; 3], [f32; 3], bool); 4] = [
            ([1.05, 1.98, 8.4], [2.75, 2.55, 19.2], false),  // right-hand cloth target overview
            ([-0.75, 2.25, 12.2], [-2.2, 2.25, 17.4], true),  // spotlight -> emerald lens -> caustic ring
            ([-0.85, 1.95, 11.4], [-2.6, 1.85, 14.0], false), // mirror chrome sphere close-up
            ([2.85, 2.35, 12.8], [2.75, 2.65, 19.2], true),   // cloth target live strain field
        ];
        const SEGMENT_S: f32 = 8.0;
        let t = self.attract_started.elapsed().as_secs_f32();
        let cycle = SEGMENT_S * poses.len() as f32;
        let phase = (t % cycle) / SEGMENT_S;
        let from = (phase.floor() as usize) % poses.len();
        let to = (from + 1) % poses.len();
        let raw = ((phase.fract() - 0.50) / 0.50).clamp(0.0, 1.0);
        let u = raw * raw * (3.0 - 2.0 * raw);
        let lerp = |a: [f32; 3], b: [f32; 3]| {
            [
                a[0] + (b[0] - a[0]) * u,
                a[1] + (b[1] - a[1]) * u,
                a[2] + (b[2] - a[2]) * u,
            ]
        };
        self.scene.set_active_info(poses[from].2);
        self.scene.camera.position = lerp(poses[from].0, poses[to].0);
        self.scene.aim(lerp(poses[from].1, poses[to].1));
    }

    fn update_scene(&mut self) -> Result<(), String> {
        if self.attract {
            self.attract_camera();
        }
        if rheo_env::var("DEMO3D_AUTOWALK").is_ok() {
            self.keys.forward = true;
            self.scene.camera.yaw += 0.0015;
        }
        let now = Instant::now();
        let elapsed = (now - self.last).as_secs_f64().min(0.1);
        self.last = now;
        self.accumulator += elapsed;
        let (steps, remainder, dropped) = owed_steps(self.accumulator, DT, MAX_STEPS);
        self.accumulator = remainder;
        self.dropped += dropped;
        let step_start = Instant::now();
        for _ in 0..steps {
            let forward = f32::from(self.keys.forward) - f32::from(self.keys.back);
            let strafe = f32::from(self.keys.right) - f32::from(self.keys.left);
            super::scene::move_camera(&mut self.scene.camera, forward, strafe, 4.0, DT as f32);
            // A step error is fatal, not a per-frame print: the startup check
            // makes it unreachable, and if it ever fires the demo stops loudly
            // instead of freezing physics behind a moving camera.
            self.scene.step(DT as f32)?;
        }
        self.steps_in_frame = steps;
        self.step_ms = step_start.elapsed().as_secs_f64() * 1000.0;
        self.step_samples.push(self.step_ms);
        self.scene.update_pages();
        Ok(())
    }

    /// Copy the just-rendered surface frame to a PNG via GPU readback.
    /// BGRA surfaces are swizzled to RGBA; padded rows are stripped.
    fn capture_frame(
        &mut self,
        scene: &rheo_dzog_render::room::RoomScene,
        path: &str,
    ) -> Result<(), String> {
        let (width, height) = (self.config.width, self.config.height);
        // Surface textures are RENDER_ATTACHMENT-only (no COPY_SRC), so the
        // capture renders the same frame to a copyable offscreen target.
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("demo3d screenshot target"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.config.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        self.renderer
            .render(&self.device, &self.queue, &view, width, height, scene)?;
        let texture = &texture;
        let padded = (width * 4).div_ceil(256) * 256;
        let staging = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("demo3d screenshot readback"),
            size: (padded * height) as u64,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("demo3d screenshot"),
            });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &staging,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded),
                    rows_per_image: Some(height),
                },
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        self.queue.submit(Some(encoder.finish()));
        staging.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|error| format!("screenshot poll: {error}"))?;
        let bgra = self.config.format == wgpu::TextureFormat::Bgra8UnormSrgb;
        let mut rgba = Vec::with_capacity((width * height * 4) as usize);
        {
            let mapped = staging.slice(..).get_mapped_range().expect("screenshot map");
            for row in mapped.chunks_exact(padded as usize) {
                if bgra {
                    for px in row[..(width * 4) as usize].chunks_exact(4) {
                        rgba.extend_from_slice(&[px[2], px[1], px[0], px[3]]);
                    }
                } else {
                    rgba.extend_from_slice(&row[..(width * 4) as usize]);
                }
            }
        }
        staging.unmap();
        if let Some(parent) = std::path::Path::new(path).parent().filter(|p| !p.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent).map_err(|error| format!("capture dir: {error}"))?;
        }
        image::save_buffer(path, &rgba, width, height, image::ColorType::Rgba8)
            .map_err(|error| format!("screenshot png: {error}"))?;
        eprintln!("demo3d: screenshot -> {path}");
        Ok(())
    }

    /// The timing ledger line: last-frame phase costs, cumulative p50/p95 per
    /// phase, and the scene's own clock state — so a windowed run proves its
    /// time advances, not just its camera.
    fn ledger_line(&self) -> String {
        format!(
            "demo3d frame {}: steps/frame {} dropped {} t {:.2}s clocksteps {} | step {:.2} prepare {:.2} upload {:.2} render {:.2} ms | prep-split mesh {:.2} complex {:.2} obs {:.2} | p50 step {:.2} prep {:.2} up {:.2} ren {:.2} | p95 step {:.2} prep {:.2} up {:.2} ren {:.2} ms | pieces {} pages {}/{}/{} bricks {}/{} gi {} lights {}",
            self.frames,
            self.steps_in_frame,
            self.dropped,
            self.scene.time,
            self.scene.projections.clock.step,
            self.step_ms,
            self.prepare_ms,
            self.upload_ms,
            self.render_ms,
            self.scene.prepare_mesh_ms,
            self.scene.prepare_complex_ms,
            self.scene.prepare_observed_ms,
            percentile(&self.step_samples, 0.50),
            percentile(&self.prepare_samples, 0.50),
            percentile(&self.upload_samples, 0.50),
            percentile(&self.render_samples, 0.50),
            percentile(&self.step_samples, 0.95),
            percentile(&self.prepare_samples, 0.95),
            percentile(&self.upload_samples, 0.95),
            percentile(&self.render_samples, 0.95),
            self.scene.wood_pieces(),
            self.scene.resident_count(),
            self.scene.pending_count(),
            self.scene.stale_count(),
            self.renderer.gi_brick_stats().active_bricks,
            self.renderer.gi_brick_stats().total_bricks,
            self.renderer.gi_support_counts()[0],
            self.renderer.light_count(),
        )
    }

    fn render(&mut self) -> Result<(), String> {
        // Floating origin: if free-walk carried the camera across a page
        // boundary since the last epoch, rebase before preparing so the
        // whole frame is read in the new epoch (world unchanged).
        if self.scene.maybe_rebase_to_camera() {
            eprintln!(
                "demo3d window: rebase epoch {} (camera page drift)",
                self.scene.frame_epoch()
            );
        }
        let prepare_start = Instant::now();
        let (scene, frame) = self.scene.prepare_room()?;
        self.prepare_ms = prepare_start.elapsed().as_secs_f64() * 1000.0;
        self.prepare_samples.push(self.prepare_ms);
        let upload_start = Instant::now();
        self.renderer.set_pulse(self.scene.showcase_pulse());
        self.renderer
            .update_with_frame(&self.queue, &scene, &frame.field)?;
        let fps_elapsed = self.fps_window_start.elapsed().as_secs_f64();
        let fps_due = fps_elapsed >= 0.45 && self.fps_window_frames > 0;
        if fps_due {
            self.display_fps = f64::from(self.fps_window_frames) / fps_elapsed;
            self.display_frame_ms = (fps_elapsed * 1000.0) / f64::from(self.fps_window_frames);
            self.fps_window_start = Instant::now();
            self.fps_window_frames = 0;
            self.window.set_title(&format!(
                "dzog — {:4.1} FPS ({:4.1} ms) | {}x{} | SPACE Optics & Strain · Click Shoot",
                self.display_fps, self.display_frame_ms, self.config.width, self.config.height
            ));
        }
        let overlay_on = self.scene.active_info;
        let ut = self.scene.unfold_telemetry();
        let hud_key = u16::from(overlay_on)
            | ((ut.unfolded.min(15) as u16) << 1)
            | (((ut.refolds & 0x7ff) as u16) << 5);
        if self.hud_state_key != Some(hud_key) || fps_due {
            let layers = super::showcase::hud_screen_layers_with_unfold(
                overlay_on,
                Some((self.display_fps, self.display_frame_ms)),
                Some((ut.unfolded, ut.refolds)),
            )?;
            self.renderer.set_presentation(
                &self.device,
                &self.queue,
                PresentationUpload {
                    billboards: None,
                    screen_layers: Some(&layers),
                    process_metadata: None,
                },
            )?;
            self.hud_state_key = Some(hud_key);
        }
        self.upload_ms = upload_start.elapsed().as_secs_f64() * 1000.0;
        self.upload_samples.push(self.upload_ms);
        let render_start = Instant::now();
        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame) => frame,
            wgpu::CurrentSurfaceTexture::Suboptimal(frame) => {
                self.surface.configure(&self.device, &self.config);
                frame
            }
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                return Ok(());
            }
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                self.surface.configure(&self.device, &self.config);
                match self.surface.get_current_texture() {
                    wgpu::CurrentSurfaceTexture::Success(frame)
                    | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => frame,
                    _ => return Ok(()),
                }
            }
            wgpu::CurrentSurfaceTexture::Validation => {
                return Err("surface validation failed".into());
            }
        };
        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        self.renderer.render(
            &self.device,
            &self.queue,
            &view,
            self.config.width,
            self.config.height,
            &scene,
        )?;
        if self.screenshot_at.is_some_and(|t| Instant::now() >= t) && !self.screenshot_done {
            self.screenshot_done = true;
            self.capture_frame(&scene, "out/demo3d_window_shot.png")?;
        }
        if let (Some(dir), Some(every)) = (&self.capture_dir.clone(), self.capture_every) {
            let due = self.capture_due.is_none_or(|t| Instant::now() >= t);
            if due {
                let path = format!("{dir}/frame_{:04}.png", self.capture_index);
                self.capture_frame(&scene, &path)?;
                self.capture_index += 1;
                self.capture_due = Some(Instant::now() + every);
            }
        }
        self.queue.present(frame);
        self.render_ms = render_start.elapsed().as_secs_f64() * 1000.0;
        self.render_samples.push(self.render_ms);
        self.frames += 1;
        self.fps_window_frames += 1;
        if self.frames == 5 || self.frames % 30 == 0 {
            eprintln!("{} | res {}x{} fps {:.1}", self.ledger_line(), self.config.width, self.config.height, self.display_fps);
        }
        Ok(())
    }
}

impl App {
    fn close(&mut self, _event_loop: &ActiveEventLoop) {
        // Wayland/EGL surface teardown deadlocks inside the driver on this
        // stack (the compositor still holds the surface). A process that is
        // done has nothing left to release: exit without unwinding the GPU
        // objects. This is the one close path; there is no second teardown.
        // `process::exit` runs the driver's atexit handlers, which spin and
        // then segfault on this stack. `_exit` returns to the OS immediately;
        // there is nothing left to flush and the compositor reclaims the seat.
        unsafe { libc::_exit(0) };
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.state.is_none() {
            match WindowState::new(event_loop) {
                Ok(state) => self.state = Some(state),
                Err(error) => {
                    eprintln!("demo3d: {error}");
                    event_loop.exit();
                }
            }
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        if matches!(event, WindowEvent::CloseRequested | WindowEvent::Destroyed) {
            self.close(event_loop);
            return;
        }
        let Some(state) = self.state.as_mut() else {
            return;
        };
        match event {
            WindowEvent::Resized(size) => state.resize(size.width, size.height),
            WindowEvent::RedrawRequested => {
                if let Err(error) = state.update_scene().and_then(|()| state.render()) {
                    eprintln!("demo3d: {error}");
                    event_loop.exit();
                }
            }
            WindowEvent::KeyboardInput { event, .. } => {
                state.attract = false;
                let pressed = event.state == ElementState::Pressed;
                match event.physical_key {
                    PhysicalKey::Code(KeyCode::KeyW) => state.keys.forward = pressed,
                    PhysicalKey::Code(KeyCode::KeyS) => state.keys.back = pressed,
                    PhysicalKey::Code(KeyCode::KeyA) => state.keys.left = pressed,
                    PhysicalKey::Code(KeyCode::KeyD) => state.keys.right = pressed,
                    PhysicalKey::Code(KeyCode::Space) if pressed => state.scene.toggle_active_info(),
                    PhysicalKey::Code(KeyCode::KeyF) if pressed => state.scene.shoot(),
                    PhysicalKey::Code(KeyCode::KeyE) if pressed => state.scene.shoot_heavy(),
                    PhysicalKey::Code(KeyCode::KeyT) if pressed => state.scene.toggle_outdoor(),
                    PhysicalKey::Code(KeyCode::KeyO) if pressed => {
                        state.scene.camera.position = [6.0, 1.7, 22.8];
                        state.scene.camera.yaw = 0.0;
                        state.scene.camera.pitch = 0.0;
                    }
                    PhysicalKey::Code(KeyCode::KeyI) if pressed => {
                        state.scene.camera.position = [0.0, 1.7, 2.0];
                        state.scene.camera.yaw = 0.0;
                        state.scene.camera.pitch = 0.0;
                    }
                    PhysicalKey::Code(KeyCode::KeyR) if pressed => {
                        if let Ok(scene) = showcase_scene() {
                            state.scene = scene;
                            state.hud_state_key = None;
                        }
                    }
                    PhysicalKey::Code(KeyCode::F9) if pressed => {
                        state.screenshot_at = Some(Instant::now());
                        state.screenshot_done = false;
                    }
                    PhysicalKey::Code(KeyCode::Escape) => {
                        // Do not release the cursor grab here: on Wayland that
                        // call can block before the exit is reached. The
                        // process exit releases the seat with everything else.
                        self.close(event_loop);
                        return;
                    }
                    _ => {}
                }
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } => {
                state.attract = false;
                state.scene.shoot()
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Right,
                ..
            } => {
                state.attract = false;
                state.scene.shoot_heavy()
            }
            WindowEvent::Focused(false) => {
                state.keys.forward = false;
                state.keys.back = false;
                state.keys.left = false;
                state.keys.right = false;
            }
            _ => {}
        }
    }

    fn device_event(
        &mut self,
        _event_loop: &ActiveEventLoop,
        _device_id: DeviceId,
        event: DeviceEvent,
    ) {
        let Some(state) = self.state.as_mut() else {
            return;
        };
        if let DeviceEvent::MouseMotion { delta } = event {
            state.attract = false;
            state.scene.camera.yaw += delta.0 as f32 * 0.0025;
            state.scene.camera.pitch =
                (state.scene.camera.pitch - delta.1 as f32 * 0.0025).clamp(-1.3, 1.3);
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        // A headless close probe: run the real window and tear it down after a
        // declared wall time, so the close path is measured rather than
        // awaited by hand.
        if let Some(millis) = self.close_deadline
            && self.started.elapsed() >= millis
        {
            if let Some(state) = self.state.as_ref() {
                eprintln!("{}", state.ledger_line());
            }
            self.close(event_loop);
            return;
        }
        if let Some(state) = self.state.as_ref() {
            state.window.request_redraw();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{DT, MAX_STEPS, owed_steps, percentile};

    #[test]
    fn one_display_frame_owes_two_scene_steps() {
        // The P0 law: a 60 fps frame at the 1/120 scene clock owes exactly 2
        // steps — this is the relation the old 1/60 window step violated.
        let (steps, remainder, dropped) = owed_steps(1.0 / 60.0, DT, MAX_STEPS);
        assert_eq!(steps, 2);
        assert!(remainder.abs() < 1.0e-9, "remainder {remainder}");
        assert_eq!(dropped, 0);
    }

    #[test]
    fn catch_up_is_capped_and_the_drop_is_counted() {
        let (steps, remainder, dropped) = owed_steps(0.1, DT, MAX_STEPS);
        assert_eq!(steps, MAX_STEPS);
        assert_eq!(remainder, 0.0);
        assert_eq!(dropped, 8); // 0.1 s owes 12 steps at 1/120; 4 taken, 8 dropped
    }

    #[test]
    fn sub_step_remainder_is_carried_not_dropped() {
        let acc = f64::from(MAX_STEPS) * DT + 0.4 * DT;
        let (steps, remainder, dropped) = owed_steps(acc, DT, MAX_STEPS);
        assert_eq!(steps, MAX_STEPS);
        assert!((remainder - 0.4 * DT).abs() < 1.0e-9, "remainder {remainder}");
        assert_eq!(dropped, 0);
    }

    #[test]
    fn percentile_is_nearest_rank() {
        assert_eq!(percentile(&[], 0.5), 0.0);
        let samples: Vec<f64> = (1..=100).map(f64::from).collect();
        assert_eq!(percentile(&samples, 0.50), 50.0);
        assert_eq!(percentile(&samples, 0.95), 95.0);
        assert_eq!(percentile(&samples[..1], 0.95), 1.0);
    }
}
