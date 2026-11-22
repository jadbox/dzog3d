//! Windowed RheoPlay front end: winit + wgpu, same relation-derived scene and
//! `RoomRenderer` as the headless shell. Presentation only; no scene pixels are
//! authored here.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use rheo_dzog_render::level::FieldComplex;
use rheo_dzog_render::room::{RoomRenderer, RoomScene};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{DeviceEvent, DeviceId, ElementState, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Window, WindowId};

use crate::overlay::Overlay;
use crate::play::PlayOptions;

const GI_DIMS: [usize; 3] = [24, 18, 36];
const OPTICS_DIMS: [usize; 3] = [4, 4, 4];
const SCATTER_DIMS: [usize; 3] = [32, 24, 32];
const LOCAL_DIMS: [usize; 3] = [4, 4, 4];

pub fn run(options: &PlayOptions, authored: RoomScene) -> Result<(), String> {
    let event_loop = EventLoop::new().map_err(|error| format!("event loop: {error}"))?;
    event_loop.set_control_flow(ControlFlow::Wait);
    let mut app = App {
        state: None,
        options: options.clone(),
        authored,
        started: Instant::now(),
        close_deadline: std::env::var("RHEOPLAY_CLOSE_MS")
            .ok()
            .and_then(|value| value.parse::<u64>().ok())
            .map(std::time::Duration::from_millis),
    };
    event_loop
        .run_app(&mut app)
        .map_err(|error| format!("event loop: {error}"))
}

struct App {
    state: Option<WindowState>,
    options: PlayOptions,
    authored: RoomScene,
    started: Instant,
    close_deadline: Option<std::time::Duration>,
}

impl App {
    fn close(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(state) = self.state.as_mut() {
            state.finish_recording();
        }
        // Wayland surface teardown deadlocks in this driver stack; the
        // compositor reclaims the seat after process exit.
        unsafe { libc::_exit(0) };
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.state.is_none() {
            match WindowState::new(event_loop, &self.options, &self.authored) {
                Ok(state) => self.state = Some(state),
                Err(error) => {
                    eprintln!("rheo-play window: {error}");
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
                if let Err(error) = state.render() {
                    eprintln!("rheo-play window: {error}");
                    event_loop.exit();
                }
            }
            WindowEvent::KeyboardInput { event, .. } => {
                let pressed = event.state == ElementState::Pressed;
                match event.physical_key {
                    PhysicalKey::Code(KeyCode::KeyW) | PhysicalKey::Code(KeyCode::ArrowUp) => {
                        state.keys.forward = pressed
                    }
                    PhysicalKey::Code(KeyCode::KeyS) | PhysicalKey::Code(KeyCode::ArrowDown) => {
                        state.keys.back = pressed
                    }
                    PhysicalKey::Code(KeyCode::KeyA) | PhysicalKey::Code(KeyCode::ArrowLeft) => {
                        state.keys.left = pressed
                    }
                    PhysicalKey::Code(KeyCode::KeyD) | PhysicalKey::Code(KeyCode::ArrowRight) => {
                        state.keys.right = pressed
                    }
                    PhysicalKey::Code(KeyCode::KeyQ) => state.keys.yaw_left = pressed,
                    PhysicalKey::Code(KeyCode::KeyE) => state.keys.yaw_right = pressed,
                    PhysicalKey::Code(KeyCode::Space) if pressed => {
                        state.playing = !state.playing;
                        state.update_title();
                    }
                    PhysicalKey::Code(KeyCode::KeyR) if pressed => {
                        state.toggle_recording();
                    }
                    PhysicalKey::Code(KeyCode::KeyF) if pressed => {
                        state.scene.camera = state.authored.camera.clone();
                        state.scene.camera.position = state.authored.camera.position;
                    }
                    PhysicalKey::Code(KeyCode::Escape) => {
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
                state.playing = !state.playing;
                state.update_title();
            }
            WindowEvent::Focused(false) => state.keys = Keys::default(),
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
        if let Some(millis) = self.close_deadline
            && self.started.elapsed() >= millis
        {
            self.close(event_loop);
            return;
        }
        if let Some(state) = self.state.as_ref() {
            if state.finished {
                self.close(event_loop);
                return;
            }
            state.window.request_redraw();
        }
    }
}

#[derive(Default)]
struct Keys {
    forward: bool,
    back: bool,
    left: bool,
    right: bool,
    yaw_left: bool,
    yaw_right: bool,
}

struct WindowState {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    device: wgpu::Device,
    queue: wgpu::Queue,
    renderer: RoomRenderer,
    overlay: Overlay,
    complex: FieldComplex,
    authored: RoomScene,
    scene: RoomScene,
    keys: Keys,
    playing: bool,
    recording: bool,
    record_dir: Option<PathBuf>,
    record_video: Option<PathBuf>,
    frame_index: u32,
    record_limit: u32,
    finished: bool,
    readback: wgpu::Buffer,
    padded: u32,
    _instance: wgpu::Instance,
}

impl WindowState {
    fn new(
        event_loop: &ActiveEventLoop,
        options: &PlayOptions,
        authored: &RoomScene,
    ) -> Result<Self, String> {
        let attributes = Window::default_attributes()
            .with_title("RheoPlay")
            .with_inner_size(LogicalSize::new(options.width, options.height));
        let window = Arc::new(
            event_loop
                .create_window(attributes)
                .map_err(|error| format!("window: {error}"))?,
        );
        let instance = wgpu::Instance::default();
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
            label: Some("rheo-play window"),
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
            .get_default_config(&adapter, options.width.max(1), options.height.max(1))
            .ok_or_else(|| "surface has no default config".to_string())?;
        config.format = format;
        config.usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC;
        config.present_mode = wgpu::PresentMode::AutoVsync;
        surface.configure(&device, &config);
        let renderer = RoomRenderer::new_sparse(
            &device,
            &queue,
            format,
            GI_DIMS,
            OPTICS_DIMS,
            SCATTER_DIMS,
            LOCAL_DIMS,
        )?;
        let overlay = Overlay::new(&device, format);
        let mut complex = FieldComplex::from_scene_sections(authored, 16.0, 24, GI_DIMS)?;
        complex.update(authored.camera.position, authored.camera.forward(), 64.0);
        complex.flush();
        let mut scene = authored.clone();
        scene.panels.clear();
        scene.spheres.clear();
        scene.capsules.clear();
        // Observed geometry is static. Rebuilding page residency every frame
        // produces temporal flicker on the walls as the camera moves; cache it
        // once, as the breakout reference path does.
        let level_frame = complex.prepare(authored.camera.position);
        scene.observed = Some(complex.observed_geometry_pages(&level_frame));
        scene.field_charts = complex.field_charts.clone();
        let padded = (config.width * 4).div_ceil(256) * 256;
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("rheo-play window readback"),
            size: u64::from(padded * config.height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut state = Self {
            window,
            surface,
            config,
            device,
            queue,
            renderer,
            overlay,
            complex,
            authored: authored.clone(),
            scene,
            keys: Keys::default(),
            playing: false,
            recording: options.record.is_some(),
            record_dir: options.record.clone(),
            record_video: options.record_video.clone(),
            frame_index: 0,
            record_limit: if options.frames > 1 {
                options.frames
            } else {
                120
            },
            finished: false,
            readback,
            padded,
            _instance: instance,
        };
        state.update_title();
        Ok(state)
    }

    fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        self.config.width = width;
        self.config.height = height;
        self.padded = (width * 4).div_ceil(256) * 256;
        self.readback = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("rheo-play window readback"),
            size: u64::from(self.padded * height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        self.surface.configure(&self.device, &self.config);
    }

    fn update_title(&self) {
        let name = self
            .authored
            .panels
            .first()
            .map(|_| "relation room")
            .unwrap_or("empty room");
        self.window.set_title(&format!(
            "RheoPlay — {name} [{}] [{}]",
            if self.playing { "play" } else { "pause" },
            if self.recording { "recording" } else { "idle" }
        ));
    }

    fn toggle_recording(&mut self) {
        self.recording = !self.recording;
        if self.recording {
            if let Some(dir) = self.record_dir.as_ref() {
                if let Err(error) = std::fs::create_dir_all(dir) {
                    eprintln!("rheo-play record: {error}");
                    self.recording = false;
                }
            } else {
                let dir = std::env::temp_dir().join("rheo-play-record");
                let _ = std::fs::create_dir_all(&dir);
                self.record_dir = Some(dir);
            }
            self.frame_index = 0;
        }
        self.update_title();
    }

    fn render(&mut self) -> Result<(), String> {
        let dt = 1.0 / 60.0;
        if self.playing {
            self.scene.camera.yaw += 0.25 * dt;
        }
        if std::env::var("RHEOPLAY_AUTOWALK").is_ok() {
            self.keys.forward = true;
            self.scene.camera.yaw += 0.0008;
        }
        let forward = [
            self.scene.camera.yaw.sin(),
            0.0,
            self.scene.camera.yaw.cos(),
        ];
        let right = [forward[2], 0.0, -forward[0]];
        let speed = 2.0 * dt;
        let move_forward = f32::from(self.keys.forward) - f32::from(self.keys.back);
        let move_right = f32::from(self.keys.right) - f32::from(self.keys.left);
        for axis in 0..3 {
            self.scene.camera.position[axis] +=
                (forward[axis] * move_forward + right[axis] * move_right) * speed;
        }
        self.scene.camera.position[1] = self.scene.camera.position[1]
            .clamp(self.scene.room_min[1] + 0.3, self.scene.room_max[1] - 0.3);
        self.scene.camera.yaw +=
            (f32::from(self.keys.yaw_right) - f32::from(self.keys.yaw_left)) * 1.2 * dt;
        let level_frame = self.complex.prepare(self.scene.camera.position);
        self.renderer
            .update_with_frame(&self.queue, &self.scene, &level_frame.field)?;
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
        let lines = vec![
            "RHEOPLAY  RELATION ROOM".to_string(),
            format!(
                "FRAME {}   {}x{}",
                self.frame_index, self.config.width, self.config.height
            ),
            "WASD/ARROWS MOVE   Q/E YAW".to_string(),
            "SPACE PLAY/PAUSE   R RECORD".to_string(),
            "F RESET   ESC QUIT".to_string(),
            format!(
                "{}   {}",
                if self.playing { "PLAY" } else { "PAUSE" },
                if self.recording { "RECORDING" } else { "IDLE" }
            ),
        ];
        self.overlay
            .update(&self.queue, &lines, self.config.width, self.config.height);
        {
            let mut encoder = self
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("rheo-play overlay"),
                });
            {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("rheo-play overlay pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &view,
                        resolve_target: None,
                        depth_slice: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Load,
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                self.overlay.draw(&mut pass);
            }
            self.queue.submit(Some(encoder.finish()));
        }
        if self.recording {
            if let Some(dir) = self.record_dir.clone() {
                let _ = std::fs::create_dir_all(&dir);
                let mut encoder =
                    self.device
                        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                            label: Some("rheo-play window copy"),
                        });
                encoder.copy_texture_to_buffer(
                    wgpu::TexelCopyTextureInfo {
                        texture: &frame.texture,
                        mip_level: 0,
                        origin: wgpu::Origin3d::ZERO,
                        aspect: wgpu::TextureAspect::All,
                    },
                    wgpu::TexelCopyBufferInfo {
                        buffer: &self.readback,
                        layout: wgpu::TexelCopyBufferLayout {
                            offset: 0,
                            bytes_per_row: Some(self.padded),
                            rows_per_image: Some(self.config.height),
                        },
                    },
                    wgpu::Extent3d {
                        width: self.config.width,
                        height: self.config.height,
                        depth_or_array_layers: 1,
                    },
                );
                self.queue.submit(Some(encoder.finish()));
                let slice = self.readback.slice(..);
                let (sender, receiver) = std::sync::mpsc::channel();
                slice.map_async(wgpu::MapMode::Read, move |result| {
                    let _ = sender.send(result);
                });
                self.device
                    .poll(wgpu::PollType::wait_indefinitely())
                    .map_err(|error| format!("GPU poll: {error}"))?;
                if receiver.recv().is_ok() {
                    let mapped = slice
                        .get_mapped_range()
                        .map_err(|error| format!("map range: {error}"))?;
                    let mut rgba =
                        Vec::with_capacity((self.config.width * self.config.height * 4) as usize);
                    for row in 0..self.config.height {
                        let start = (row * self.padded) as usize;
                        rgba.extend_from_slice(
                            &mapped[start..start + (self.config.width * 4) as usize],
                        );
                    }
                    drop(mapped);
                    self.readback.unmap();
                    let path = dir.join(format!("frame_{:04}.png", self.frame_index));
                    if let Err(error) = image::save_buffer(
                        &path,
                        &rgba,
                        self.config.width,
                        self.config.height,
                        image::ColorType::Rgba8,
                    ) {
                        eprintln!("rheo-play record {}: {error}", path.display());
                    }
                    self.frame_index += 1;
                    if self.frame_index >= self.record_limit {
                        self.recording = false;
                        self.finished = true;
                        self.update_title();
                    }
                }
            }
        }
        self.queue.present(frame);
        Ok(())
    }

    fn finish_recording(&mut self) {
        if let (Some(dir), Some(video)) = (self.record_dir.as_ref(), self.record_video.as_ref())
            && self.frame_index > 0
        {
            if let Err(error) = crate::play::encode_video(dir, video, 30.0) {
                eprintln!("rheo-play video: {error}");
            }
        }
    }
}

fn clamp_to_room(position: &mut [f32; 3], min: [f32; 3], max: [f32; 3]) {
    for axis in 0..3 {
        let low = min[axis] + 0.3;
        let high = max[axis] - 0.3;
        if low <= high {
            position[axis] = position[axis].clamp(low, high);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn camera_is_clamped_inside_the_room() {
        let mut position = [100.0, 100.0, -100.0];
        clamp_to_room(&mut position, [-5.0, 0.0, -4.0], [5.0, 4.0, 4.0]);
        assert_eq!(position, [4.7, 3.7, -3.7]);
    }
}

#[allow(dead_code)]
fn _path_type(_: &Path) {}
