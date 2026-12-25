//! Minimal interactive ZogCraft viewport: one window, the engine
//! `RoomRenderer`, free camera and one tool binding.
//!
//! Controls:
//! - `W/A/S/D` move, `Q/E` down/up, arrow keys look
//! - `F` strike at the aim point (injects the same `Command` as a script)
//! - `Esc` close

use std::sync::Arc;

use crate::sim::Match;
use crate::view::{PreparedView, aim_reinforce, aim_strike, establishing_camera, prepare_view};
use rheo_dzog_render::room::{RoomCamera, RoomRenderer};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Window, WindowId};

pub fn run_window(game: Match) -> Result<(), String> {
    let event_loop = EventLoop::new().map_err(|e| format!("event loop: {e}"))?;
    event_loop.set_control_flow(ControlFlow::Poll);
    let mut app = App {
        game: Some(game),
        state: None,
    };
    event_loop
        .run_app(&mut app)
        .map_err(|e| format!("event loop: {e}"))
}

struct App {
    game: Option<Match>,
    state: Option<WindowState>,
}

#[derive(Default)]
struct Keys {
    forward: bool,
    back: bool,
    left: bool,
    right: bool,
    up: bool,
    down: bool,
    yaw_left: bool,
    yaw_right: bool,
    pitch_up: bool,
    pitch_down: bool,
}

struct WindowState {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    device: wgpu::Device,
    queue: wgpu::Queue,
    renderer: RoomRenderer,
    game: Match,
    camera: RoomCamera,
    prepared: PreparedView,
    keys: Keys,
    strike_requested: bool,
    mend_requested: bool,
    last_revision: u64,
    last_title: String,
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.state.is_some() {
            return;
        }
        let Some(game) = self.game.take() else {
            event_loop.exit();
            return;
        };
        match WindowState::new(event_loop, game) {
            Ok(state) => self.state = Some(state),
            Err(error) => {
                eprintln!("zogcraft window: {error}");
                event_loop.exit();
            }
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        match event {
            WindowEvent::CloseRequested | WindowEvent::Destroyed => event_loop.exit(),
            WindowEvent::Resized(size) => {
                if let Some(state) = self.state.as_mut() {
                    state.resize(size.width, size.height);
                }
            }
            WindowEvent::RedrawRequested => {
                if let Some(state) = self.state.as_mut() {
                    if let Err(error) = state.render() {
                        eprintln!("zogcraft window: {error}");
                        event_loop.exit();
                    }
                }
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if let Some(state) = self.state.as_mut() {
                    state.key(event.physical_key, event.state);
                    if event.state == ElementState::Pressed
                        && event.physical_key == PhysicalKey::Code(KeyCode::Escape)
                    {
                        event_loop.exit();
                    }
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(state) = self.state.as_ref() {
            state.window.request_redraw();
        }
    }
}

impl WindowState {
    fn new(event_loop: &ActiveEventLoop, game: Match) -> Result<Self, String> {
        let window = Arc::new(
            event_loop
                .create_window(
                    Window::default_attributes()
                        .with_title("ZogCraft — Two Keeps")
                        .with_inner_size(LogicalSize::new(1280.0, 720.0)),
                )
                .map_err(|e| format!("window: {e}"))?,
        );
        let instance = wgpu::Instance::default();
        let surface = instance
            .create_surface(window.clone())
            .map_err(|e| format!("surface: {e}"))?;
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            force_fallback_adapter: false,
            apply_limit_buckets: false,
        }))
        .map_err(|e| format!("no GPU adapter: {e}"))?;
        let mut features = wgpu::Features::empty();
        if adapter.features().contains(wgpu::Features::PIPELINE_CACHE) {
            features |= wgpu::Features::PIPELINE_CACHE;
        }
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("zogcraft window"),
            required_features: features,
            required_limits: adapter.limits(),
            experimental_features: wgpu::ExperimentalFeatures::disabled(),
            memory_hints: wgpu::MemoryHints::Performance,
            trace: wgpu::Trace::Off,
        }))
        .map_err(|e| format!("no GPU device: {e}"))?;
        let capabilities = surface.get_capabilities(&adapter);
        let format = capabilities
            .formats
            .iter()
            .copied()
            .find(wgpu::TextureFormat::is_srgb)
            .unwrap_or(capabilities.formats[0]);
        let mut config = surface
            .get_default_config(&adapter, 1280, 720)
            .ok_or_else(|| "surface has no default config".to_string())?;
        config.format = format;
        config.usage = wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::COPY_SRC
            | wgpu::TextureUsages::COPY_DST;
        config.present_mode = wgpu::PresentMode::AutoVsync;
        surface.configure(&device, &config);
        let renderer = RoomRenderer::new_sparse(
            &device,
            &queue,
            format,
            [24, 10, 30],
            [16, 8, 16],
            [24, 12, 24],
            [32, 32, 32],
        )?;
        let camera = establishing_camera(&game.world);
        let prepared = prepare_view(&game, camera)?;
        let last_revision = game.world_revision;
        Ok(Self {
            window,
            surface,
            config,
            device,
            queue,
            renderer,
            game,
            camera,
            prepared,
            keys: Keys::default(),
            strike_requested: false,
            mend_requested: false,
            last_revision,
            last_title: String::new(),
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

    fn key(&mut self, physical: PhysicalKey, state: ElementState) {
        let pressed = state == ElementState::Pressed;
        if let PhysicalKey::Code(code) = physical {
            match code {
                KeyCode::KeyW => self.keys.forward = pressed,
                KeyCode::KeyS => self.keys.back = pressed,
                KeyCode::KeyA => self.keys.left = pressed,
                KeyCode::KeyD => self.keys.right = pressed,
                KeyCode::KeyQ => self.keys.down = pressed,
                KeyCode::KeyE => self.keys.up = pressed,
                KeyCode::ArrowLeft => self.keys.yaw_left = pressed,
                KeyCode::ArrowRight => self.keys.yaw_right = pressed,
                KeyCode::ArrowUp => self.keys.pitch_up = pressed,
                KeyCode::ArrowDown => self.keys.pitch_down = pressed,
                KeyCode::KeyF if pressed => self.strike_requested = true,
                KeyCode::KeyR if pressed => self.mend_requested = true,
                _ => {}
            }
        }
    }

    fn update_camera(&mut self) {
        let dt = 1.0 / 60.0;
        let f = self.camera.forward();
        let r = self.camera.right();
        let mut delta = [0.0f32; 3];
        let speed = 10.0;
        if self.keys.forward {
            delta[0] += f[0] * speed * dt;
            delta[1] += f[1] * speed * dt;
            delta[2] += f[2] * speed * dt;
        }
        if self.keys.back {
            delta[0] -= f[0] * speed * dt;
            delta[1] -= f[1] * speed * dt;
            delta[2] -= f[2] * speed * dt;
        }
        if self.keys.right {
            delta[0] += r[0] * speed * dt;
            delta[2] += r[2] * speed * dt;
        }
        if self.keys.left {
            delta[0] -= r[0] * speed * dt;
            delta[2] -= r[2] * speed * dt;
        }
        if self.keys.up {
            delta[1] += speed * dt;
        }
        if self.keys.down {
            delta[1] -= speed * dt;
        }
        let bmin = self.game.world.bounds_min;
        let bmax = self.game.world.bounds_max;
        for k in 0..3 {
            self.camera.position[k] = (self.camera.position[k] + delta[k]).clamp(
                bmin[k] + 0.35,
                bmax[k] - 0.35,
            );
        }
        let turn = 1.3 * dt;
        if self.keys.yaw_left {
            self.camera.yaw -= turn;
        }
        if self.keys.yaw_right {
            self.camera.yaw += turn;
        }
        if self.keys.pitch_up {
            self.camera.pitch = (self.camera.pitch + turn).clamp(-1.35, 1.35);
        }
        if self.keys.pitch_down {
            self.camera.pitch = (self.camera.pitch - turn).clamp(-1.35, 1.35);
        }
    }

    fn render(&mut self) -> Result<(), String> {
        self.update_camera();
        let mut commands = Vec::new();
        if self.strike_requested {
            self.strike_requested = false;
            commands.push(aim_strike(&self.game, self.camera));
        }
        if self.mend_requested {
            self.mend_requested = false;
            commands.push(aim_reinforce(&self.game, self.camera));
        }
        self.game.step(&commands);
        if self.game.world_revision != self.last_revision {
            self.last_revision = self.game.world_revision;
            self.prepared = prepare_view(&self.game, self.camera)?;
        }
        self.prepared.scene.camera = self.camera;
        let title = match &self.game.outcome {
            Some(outcome) => match outcome.winner {
                Some(winner) => format!(
                    "ZogCraft — {} wins · Esc quit",
                    winner.as_str()
                ),
                None => "ZogCraft — draw · Esc quit".to_string(),
            },
            None => {
                "ZogCraft — Two Keeps · WASD move · arrows look · F strike · R mend · Esc quit"
                    .to_string()
            }
        };
        if title != self.last_title {
            self.window.set_title(&title);
            self.last_title = title;
        }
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
        let mut level_frame = self.prepared.complex.prepare_at(self.camera.position, None);
        let capsules = crate::view::dynamic_capsules(&self.game);
        self.prepared
            .complex
            .set_dynamic(&mut level_frame, &capsules);
        level_frame.field.gpu_fracture =
            crate::view::fracture_section(&self.game, &self.prepared.material_slots);
        level_frame
            .field
            .set_lights(&self.prepared.scene.lights, self.camera.position);
        self.renderer.update_with_frame(
            &self.queue,
            &self.prepared.scene,
            &level_frame.field,
        )?;
        let (width, height) = (self.config.width, self.config.height);
        self.renderer.render(
            &self.device,
            &self.queue,
            &view,
            width,
            height,
            &self.prepared.scene,
        )?;
        self.queue.present(frame);
        Ok(())
    }
}
