//! Walk the generated corridor in the Dzog renderer.
//!
//! The fitted seed is the level. `observe_scene` projects it once into the one
//! Field–Region Complex; this viewer only moves the camera over that support.
//! No second scene, no authored camera path, no game branch.

use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use rheo_dzog_render::level::observe_scene;
use rheo_dzog_render::room::RoomRenderer;
use dzog_generators::corridor;
use dzog_generators::render::{GI_DIMS, LOCAL_DIMS, OPTICS_DIMS, SCATTER_DIMS};
use dzog_generators::seed::CorridorSeed;
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{DeviceEvent, DeviceId, ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{CursorGrabMode, Window, WindowId};

const WIDTH: u32 = 1280;
const HEIGHT: u32 = 720;
const WALK_SPEED: f32 = 3.0;
const START_Z: f32 = 0.25;

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let seed_path = args
        .iter()
        .position(|arg| arg == "--seed")
        .and_then(|index| args.get(index + 1))
        .map(String::as_str)
        .unwrap_or("out/generator/fitted_seed.txt");
    let seed = if Path::new(seed_path).is_file() {
        let text = std::fs::read_to_string(seed_path)
            .map_err(|error| format!("seed {seed_path}: {error}"))?;
        CorridorSeed::from_encoded(&text)?
    } else {
        eprintln!("rheo walk: {seed_path} not found; using the neutral corridor");
        CorridorSeed::neutral()
    };
    println!(
        "rheo walk: {} | WASD move, mouse look, R reset, Esc quit",
        seed_path
    );
    let event_loop = EventLoop::new().map_err(|error| format!("event loop: {error}"))?;
    event_loop.set_control_flow(ControlFlow::Wait);
    let mut app = App {
        seed,
        started: Instant::now(),
        close_deadline: std::env::var("GEN_CLOSE_MS")
            .ok()
            .and_then(|value| value.parse::<u64>().ok())
            .map(std::time::Duration::from_millis),
        state: None,
    };
    event_loop
        .run_app(&mut app)
        .map_err(|error| format!("event loop: {error}"))
}

struct App {
    seed: CorridorSeed,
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
    scene: rheo_dzog_render::room::RoomScene,
    seed: CorridorSeed,
    position: [f32; 3],
    yaw: f32,
    pitch: f32,
    keys: Keys,
    last: Instant,
    window: Arc<Window>,
}

impl WindowState {
    fn new(event_loop: &ActiveEventLoop, seed: CorridorSeed) -> Result<Self, String> {
        let window = Arc::new(
            event_loop
                .create_window(
                    Window::default_attributes()
                        .with_title("rheo generator — picture to level (WASD, mouse, Esc)")
                        .with_inner_size(LogicalSize::new(WIDTH, HEIGHT)),
                )
                .map_err(|error| format!("window: {error}"))?,
        );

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
            label: Some("rheo generator walk"),
            required_features: wgpu::Features::empty(),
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
            .get_default_config(&adapter, WIDTH, HEIGHT)
            .ok_or_else(|| "surface has no default config".to_string())?;
        config.format = format;
        config.present_mode = wgpu::PresentMode::AutoNoVsync;
        surface.configure(&device, &config);
        // Map the window before the cold pipeline build; a Wayland surface is
        // invisible until its first buffer.
        window.set_title("rheo generator — compiling pipelines");
        if let Err(error) = rheo_dzog_render::room::present_clear_frame(&device, &queue, &surface) {
            eprintln!("rheo walk: window map frame: {error}");
        }
        eprintln!("rheo walk: window open; compiling pipelines (first launch is cold)");

        let mut authored = corridor::build(&seed);
        authored.camera.position = [seed.camera_x, seed.camera_height, START_Z];
        authored.camera.yaw = seed.camera_yaw;
        authored.camera.pitch = 0.0;
        let (scene, frame) = observe_scene(&authored, 4.0, 64, GI_DIMS)?;
        let mut renderer = RoomRenderer::new_reference(
            &device,
            &queue,
            format,
            GI_DIMS,
            OPTICS_DIMS,
            SCATTER_DIMS,
            LOCAL_DIMS,
        )?;
        renderer.update_with_frame(&queue, &scene, &frame.field)?;
        let position = authored.camera.position;
        window.set_title("rheo generator — picture to level (WASD, mouse, Esc)");
        // The pointer stays free while the cold pipelines compile.
        if std::env::var("GEN_NO_GRAB").is_err() {
            let _ = window.set_cursor_grab(CursorGrabMode::Locked);
        }
        window.set_cursor_visible(false);
        Ok(Self {
            renderer,
            queue,
            device,
            config,
            surface,
            _instance: instance,
            scene,
            seed,
            position,
            yaw: authored.camera.yaw,
            pitch: authored.camera.pitch,
            keys: Keys {
                forward: false,
                back: false,
                left: false,
                right: false,
            },
            last: Instant::now(),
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

    fn reset(&mut self) {
        self.position = [self.seed.camera_x, self.seed.camera_height, START_Z];
        self.yaw = self.seed.camera_yaw;
        self.pitch = 0.0;
    }

    fn update(&mut self) {
        let now = Instant::now();
        let dt = (now - self.last).as_secs_f32().min(0.05);
        self.last = now;
        let forward = f32::from(self.keys.forward) - f32::from(self.keys.back);
        let strafe = f32::from(self.keys.right) - f32::from(self.keys.left);
        let (sy, cy) = self.yaw.sin_cos();
        let step = WALK_SPEED * dt;
        self.position[0] += (sy * forward + cy * strafe) * step;
        self.position[2] += (cy * forward - sy * strafe) * step;
        // The room boundary is the support; the observer stays inside it.
        self.position[0] =
            self.position[0].clamp(self.scene.room_min[0] + 0.25, self.scene.room_max[0] - 0.25);
        self.position[1] = self.seed.camera_height;
        self.position[2] =
            self.position[2].clamp(self.scene.room_min[2] + 0.25, self.scene.room_max[2] - 0.5);
        self.scene.camera.position = self.position;
        self.scene.camera.yaw = self.yaw;
        self.scene.camera.pitch = self.pitch;
    }

    fn render(&mut self) -> Result<(), String> {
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
            &self.scene,
        )?;
        self.queue.present(frame);
        Ok(())
    }
}

impl App {
    fn close(&mut self, _event_loop: &ActiveEventLoop) {
        // Wayland/EGL teardown deadlocks inside the driver on this stack. The
        // process owns no unsaved state; return to the OS and let the
        // compositor reclaim the seat.
        unsafe { libc::_exit(0) };
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.state.is_none() {
            match WindowState::new(event_loop, self.seed) {
                Ok(state) => self.state = Some(state),
                Err(error) => {
                    eprintln!("rheo walk: {error}");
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
                state.update();
                if let Err(error) = state.render() {
                    eprintln!("rheo walk: {error}");
                    event_loop.exit();
                }
            }
            WindowEvent::KeyboardInput { event, .. } => {
                let pressed = event.state == ElementState::Pressed;
                match event.physical_key {
                    PhysicalKey::Code(KeyCode::KeyW) => state.keys.forward = pressed,
                    PhysicalKey::Code(KeyCode::KeyS) => state.keys.back = pressed,
                    PhysicalKey::Code(KeyCode::KeyA) => state.keys.left = pressed,
                    PhysicalKey::Code(KeyCode::KeyD) => state.keys.right = pressed,
                    PhysicalKey::Code(KeyCode::KeyR) if pressed => state.reset(),
                    PhysicalKey::Code(KeyCode::Escape) => {
                        self.close(event_loop);
                        return;
                    }
                    _ => {}
                }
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
            state.yaw += delta.0 as f32 * 0.0025;
            state.pitch = (state.pitch - delta.1 as f32 * 0.0025).clamp(-1.3, 1.3);
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if let Some(millis) = self.close_deadline
            && self.started.elapsed() >= millis
        {
            self.close(event_loop);
            return;
        }
        if let Some(state) = self.state.as_ref() {
            state.window.request_redraw();
        }
    }
}
