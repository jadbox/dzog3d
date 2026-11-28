//! Windowed winit + wgpu front end. Uses the same shader/renderer as `--bot`.

use std::sync::Arc;
use std::time::Instant;

use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{DeviceEvent, DeviceId, ElementState, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{CursorGrabMode, Window, WindowId};

use super::scene::Scene;
use rheo_dzog_render::room::RoomRenderer;

/// The fixed step. It must be a step the machine can actually take: measured at
/// 8.5-15 ms per field step, a 1/120 s clock (8.33 ms) asks for more CPU than a
/// second contains, so the loop ran 2-3 steps per frame and dropped the rest --
/// 88 dropped frames by frame 2220. One step at 1/60 fits the frame that drives
/// it, and the clock is then the clock the engine can keep.
const DT: f64 = 1.0 / 60.0;

pub fn run() -> Result<(), String> {
    let event_loop = EventLoop::new().map_err(|error| format!("event loop: {error}"))?;
    // Wait, then request the next redraw from `about_to_wait`. Poll plus a
    // redraw request is a busy loop that burns a core and can starve the
    // compositor's event queue.
    event_loop.set_control_flow(ControlFlow::Wait);
    let mut app = App {
        started: Instant::now(),
        close_deadline: std::env::var("DEMO3D_CLOSE_MS")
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
    window: Arc<Window>,
}

impl WindowState {
    fn new(event_loop: &ActiveEventLoop) -> Result<Self, String> {
        let window = Arc::new(
            event_loop
                .create_window(
                    Window::default_attributes()
                        .with_title("dzog demo3d — archery range")
                        .with_inner_size(LogicalSize::new(1280, 720)),
                )
                .map_err(|error| format!("window: {error}"))?,
        );
        if std::env::var("DEMO3D_NO_GRAB").is_err() {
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
            required_features: wgpu::Features::empty(),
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
            .get_default_config(&adapter, 1280, 720)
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
        let scene = Scene::new()?;
        let renderer = RoomRenderer::new_reference(
            &device,
            &queue,
            format,
            super::scene::GI_DIMS,
            scene.optics.dims,
            super::scene::SCATTER_DIMS,
            super::scene::LOCAL_SCATTER_DIMS,
        )?;
        window.set_title("dzog demo3d — archery range");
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

    fn update_scene(&mut self) {
        if std::env::var("DEMO3D_AUTOWALK").is_ok() {
            self.keys.forward = true;
            self.scene.camera.yaw += 0.0015;
        }
        let now = Instant::now();
        let elapsed = (now - self.last).as_secs_f64().min(0.1);
        self.last = now;
        self.accumulator += elapsed;
        // A slow frame must not spiral: cap the catch-up and drop the rest of
        // the accumulated time. The field still advances on the one clock.
        let mut steps = 0u32;
        let step_start = Instant::now();
        while self.accumulator >= DT && steps < 2 {
            let forward = f32::from(self.keys.forward) - f32::from(self.keys.back);
            let strafe = f32::from(self.keys.right) - f32::from(self.keys.left);
            super::scene::move_camera(&mut self.scene.camera, forward, strafe, 4.0, DT as f32);
            if let Err(error) = self.scene.step(DT as f32) {
                eprintln!("demo3d step: {error}");
            }
            self.accumulator -= DT;
            steps += 1;
        }
        if self.accumulator >= DT {
            self.dropped += 1;
            self.accumulator = 0.0;
        }
        self.steps_in_frame = steps;
        self.step_ms = step_start.elapsed().as_secs_f64() * 1000.0;
        self.scene.update_pages();
    }

    fn render(&mut self) -> Result<(), String> {
        let prepare_start = Instant::now();
        let (scene, frame) = self.scene.prepare_room()?;
        self.prepare_ms = prepare_start.elapsed().as_secs_f64() * 1000.0;
        let upload_start = Instant::now();
        self.renderer
            .update_with_frame(&self.queue, &scene, &frame.field)?;
        self.upload_ms = upload_start.elapsed().as_secs_f64() * 1000.0;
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
        self.queue.present(frame);
        self.render_ms = render_start.elapsed().as_secs_f64() * 1000.0;
        self.frames += 1;
        if self.frames % 60 == 0 {
            eprintln!(
                "demo3d frame {}: steps/frame {} dropped {} | step {:.2} prepare {:.2} upload {:.2} render {:.2} ms | pieces {} pages {}/{}/{} bricks {}/{} gi {} lights {}",
                self.frames,
                self.steps_in_frame,
                self.dropped,
                self.step_ms,
                self.prepare_ms,
                self.upload_ms,
                self.render_ms,
                self.scene.wood_pieces(),
                self.scene.resident_count(),
                self.scene.pending_count(),
                self.scene.stale_count(),
                self.renderer.gi_brick_stats().active_bricks,
                self.renderer.gi_brick_stats().total_bricks,
                self.renderer.gi_support_counts()[0],
                self.renderer.light_count(),
            );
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
                state.update_scene();
                if let Err(error) = state.render() {
                    eprintln!("demo3d: {error}");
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
                    PhysicalKey::Code(KeyCode::Space) if pressed => state.scene.shoot(),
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
                        if let Ok(scene) = Scene::new() {
                            state.scene = scene;
                        }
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
            } => state.scene.shoot(),
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Right,
                ..
            } => state.scene.shoot_heavy(),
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
            self.close(event_loop);
            return;
        }
        if let Some(state) = self.state.as_ref() {
            state.window.request_redraw();
        }
    }
}
