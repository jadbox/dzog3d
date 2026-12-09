//! Plane-world window: a scrolling world is a camera over a plane.
//!
//! One texture (the observed plane), one fullscreen triangle, one camera
//! position. Movement is camera translation, not reprojection: the same
//! relation the reconstruction measured is the one the player obeys. Keys are
//! W/A/S/D or the arrows; Escape quits.
//!
//! Environment:
//! - `RHEO_PLANE_SPEED`  camera speed in world pixels per second (default 90)
//! - `RHEO_WINDOW_AUTO`  drift along the world when no key is held
//! - `RHEO_WINDOW_SHOT`  write one PNG of the window after `RHEO_WINDOW_SHOT_MS`
//! - `RHEO_WINDOW_SHOT_MS`  delay before the shot (default 2500)

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Window, WindowId};

use crate::play::PlayOptions;

const SHADER: &str = r#"
struct Params {
  camera: vec2<f32>,
  view: vec2<f32>,
  pad: vec2<f32>,
};
@group(0) @binding(0) var<uniform> P: Params;
@group(0) @binding(1) var plane: texture_2d<f32>;
@group(0) @binding(2) var plane_sampler: sampler;

@vertex
fn vs(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
  var corners = array<vec2<f32>, 3>(
    vec2<f32>(-1.0, -1.0),
    vec2<f32>( 3.0, -1.0),
    vec2<f32>(-1.0,  3.0),
  );
  return vec4<f32>(corners[index], 0.0, 1.0);
}

@fragment
fn fs(@builtin(position) pixel: vec4<f32>) -> @location(0) vec4<f32> {
  // Pixel coordinates are top-left origin; the world is a plane of pixels.
  let world = P.camera + (pixel.xy - P.view * 0.5);
  let uv = world / vec2<f32>(textureDimensions(plane));
  return textureSample(plane, plane_sampler, uv);
}
"#;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Params {
    camera: [f32; 2],
    view: [f32; 2],
    pad: [f32; 2],
}

pub fn run(
    options: &PlayOptions,
    mosaic: &image::RgbaImage,
    world_w: u32,
    world_h: u32,
) -> Result<(), String> {
    eprintln!("plane window: start {}x{} world {}x{}", options.width, options.height, world_w, world_h);
    let event_loop = EventLoop::new().map_err(|error| format!("event loop: {error}"))?;
    event_loop.set_control_flow(ControlFlow::Poll);
    let mut app = App {
        state: None,
        options: options.clone(),
        mosaic: mosaic.clone(),
        world: (world_w, world_h),
    };
    event_loop
        .run_app(&mut app)
        .map_err(|error| format!("event loop: {error}"))
}

struct App {
    state: Option<State>,
    options: PlayOptions,
    mosaic: image::RgbaImage,
    world: (u32, u32),
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.state.is_none() {
            match State::new(event_loop, &self.options, &self.mosaic, self.world) {
                Ok(state) => self.state = Some(state),
                Err(error) => {
                    eprintln!("rheo-play plane window: {error}");
                    event_loop.exit();
                }
            }
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _id: WindowId,
        event: WindowEvent,
    ) {
        if matches!(event, WindowEvent::CloseRequested | WindowEvent::Destroyed) {
            event_loop.exit();
            return;
        }
        let Some(state) = self.state.as_mut() else {
            return;
        };
        match event {
            WindowEvent::Resized(size) => state.resize(size.width, size.height),
            WindowEvent::RedrawRequested => {
                if let Err(error) = state.render(event_loop) {
                    eprintln!("rheo-play plane window: {error}");
                    event_loop.exit();
                }
            }
            WindowEvent::KeyboardInput { event, .. } => {
                let pressed = event.state == ElementState::Pressed;
                match event.physical_key {
                    PhysicalKey::Code(KeyCode::Escape) if pressed => event_loop.exit(),
                    PhysicalKey::Code(KeyCode::KeyW) | PhysicalKey::Code(KeyCode::ArrowUp) => {
                        state.keys[0] = pressed
                    }
                    PhysicalKey::Code(KeyCode::KeyS) | PhysicalKey::Code(KeyCode::ArrowDown) => {
                        state.keys[1] = pressed
                    }
                    PhysicalKey::Code(KeyCode::KeyA) | PhysicalKey::Code(KeyCode::ArrowLeft) => {
                        state.keys[2] = pressed
                    }
                    PhysicalKey::Code(KeyCode::KeyD) | PhysicalKey::Code(KeyCode::ArrowRight) => {
                        state.keys[3] = pressed
                    }
                    _ => {}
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

struct State {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::RenderPipeline,
    bind_group: wgpu::BindGroup,
    params: wgpu::Buffer,
    texture: wgpu::Texture,
    world: (f32, f32),
    view: (f32, f32),
    camera: [f32; 2],
    keys: [bool; 4],
    speed: f32,
    auto: bool,
    shot: Option<PathBuf>,
    shot_frames: u32,
    frames: u32,
    started: Instant,
    last: Instant,
    readback: Option<wgpu::Buffer>,
    /// Offscreen target for a deterministic shot: an occluded window still
    /// renders the same pipeline into a texture, so the shot never depends on
    /// the compositor presenting a frame.
    offscreen: Option<wgpu::TextureView>,
    offscreen_texture: Option<wgpu::Texture>,
    padded: u32,
    bgra: bool,
}

impl State {
    fn new(
        event_loop: &ActiveEventLoop,
        options: &PlayOptions,
        mosaic: &image::RgbaImage,
        world: (u32, u32),
    ) -> Result<Self, String> {
        let window = Arc::new(
            event_loop
                .create_window(
                    Window::default_attributes()
                        .with_title("RheoPlay — plane world")
                        .with_inner_size(LogicalSize::new(options.width, options.height)),
                )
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
            label: Some("rheo-play plane window"),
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
        config.usage = wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::COPY_SRC
            | wgpu::TextureUsages::COPY_DST;
        config.present_mode = wgpu::PresentMode::AutoVsync;
        surface.configure(&device, &config);

        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("plane mosaic"),
            size: wgpu::Extent3d {
                width: world.0.max(1),
                height: world.1.max(1),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            mosaic.as_raw(),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(world.0 * 4),
                rows_per_image: Some(world.1),
            },
            wgpu::Extent3d {
                width: world.0,
                height: world.1,
                depth_or_array_layers: 1,
            },
        );
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("plane sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        });
        let params = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("plane params"),
            size: std::mem::size_of::<Params>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("plane layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("plane bind"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: params.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("plane shader"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("plane pipeline layout"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("plane pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });

        let view_px = (config.width.max(1) as f32, config.height.max(1) as f32);
        let mut camera = [world.0 as f32 * 0.5, world.1 as f32 * 0.5];
        if let Ok(start) = std::env::var("RHEO_PLANE_START") {
            let parts: Vec<f32> = start.split(',').filter_map(|v| v.trim().parse().ok()).collect();
            if parts.len() == 2 {
                camera = [parts[0], parts[1]];
            }
        }
        let padded = (config.width.max(1) * 4).div_ceil(256) * 256;
        let shot = std::env::var("RHEO_WINDOW_SHOT").ok().map(PathBuf::from);
        let readback = shot.as_ref().map(|_| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("plane readback"),
                size: (padded * config.height.max(1)) as u64,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            })
        });
        let (offscreen_texture, offscreen) = if shot.is_some() {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("plane shot target"),
                size: wgpu::Extent3d {
                    width: config.width.max(1),
                    height: config.height.max(1),
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            });
            let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
            (Some(texture), Some(view))
        } else {
            (None, None)
        };
        Ok(Self {
            window,
            surface,
            config,
            device,
            queue,
            pipeline,
            bind_group,
            params,
            texture,
            world: (world.0 as f32, world.1 as f32),
            view: view_px,
            camera,
            keys: [false; 4],
            speed: std::env::var("RHEO_PLANE_SPEED")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(90.0),
            auto: std::env::var("RHEO_WINDOW_AUTO").is_ok(),
            shot,
            // Frame-based, not wall-clock: a window that is occluded or
            // throttled must still reach the shot deterministically.
            shot_frames: std::env::var("RHEO_WINDOW_SHOT_FRAMES")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(40),
            frames: 0,
            started: Instant::now(),
            last: Instant::now(),
            readback,
            offscreen,
            offscreen_texture,
            padded,
            bgra: format == wgpu::TextureFormat::Bgra8UnormSrgb,
        })
    }

    fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        self.config.width = width;
        self.config.height = height;
        self.view = (width as f32, height as f32);
        self.padded = (width * 4).div_ceil(256) * 256;
        self.surface.configure(&self.device, &self.config);
        if self.shot.is_some() {
            self.readback = Some(self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("plane readback"),
                size: (self.padded * height) as u64,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            }));
        }
    }

    fn render(&mut self, event_loop: &ActiveEventLoop) -> Result<(), String> {
        let now = Instant::now();
        let dt = (now - self.last).as_secs_f32().min(0.1);
        self.last = now;
        let speed = self.speed;
        let step = speed * dt;
        if self.keys[0] {
            self.camera[1] -= step;
        }
        if self.keys[1] {
            self.camera[1] += step;
        }
        if self.keys[2] {
            self.camera[0] -= step;
        }
        if self.keys[3] {
            self.camera[0] += step;
        }
        if self.auto && !self.keys.iter().any(|k| *k) {
            self.camera[1] += step * 0.6;
        }
        // The view must stay inside the observed world: novel positions are
        // samples of the plane, not invention beyond it.
        let half = [self.view.0 * 0.5, self.view.1 * 0.5];
        self.camera[0] = self.camera[0].clamp(half[0].min(self.world.0 * 0.5), (self.world.0 - half[0]).max(half[0].min(self.world.0 * 0.5)));
        self.camera[1] = self.camera[1].clamp(half[1].min(self.world.1 * 0.5), (self.world.1 - half[1]).max(half[1].min(self.world.1 * 0.5)));

        self.queue.write_buffer(
            &self.params,
            0,
            bytemuck_cast(&Params {
                camera: self.camera,
                view: [self.view.0, self.view.1],
                pad: [0.0, 0.0],
            }),
        );
        self.frames += 1;
        let due = self.shot.is_some() && self.frames >= self.shot_frames;
        let surface_frame = if due {
            None
        } else {
            let frame = match self.surface.get_current_texture() {
                wgpu::CurrentSurfaceTexture::Success(frame)
                | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => frame,
                wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                    return Ok(())
                }
                wgpu::CurrentSurfaceTexture::Validation => {
                    return Err("surface validation failed".into())
                }
                wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                    self.surface.configure(&self.device, &self.config);
                    match self.surface.get_current_texture() {
                        wgpu::CurrentSurfaceTexture::Success(frame)
                        | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => frame,
                        _ => return Ok(()),
                    }
                }
            };
            Some(frame)
        };
        let target = match surface_frame.as_ref() {
            Some(frame) => frame
                .texture
                .create_view(&wgpu::TextureViewDescriptor::default()),
            None => self
                .offscreen
                .clone()
                .ok_or("shot: no offscreen target")?,
        };
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("plane pass"),
            });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("plane pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &target,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.bind_group, &[]);
            pass.draw(0..3, 0..1);
        }
        if due {
            if let (Some(readback), Some(texture)) =
                (self.readback.as_ref(), self.offscreen_texture.as_ref())
            {
                encoder.copy_texture_to_buffer(
                    wgpu::TexelCopyTextureInfo {
                        texture,
                        mip_level: 0,
                        origin: wgpu::Origin3d::ZERO,
                        aspect: wgpu::TextureAspect::All,
                    },
                    wgpu::TexelCopyBufferInfo {
                        buffer: readback,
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
            }
        }
        self.queue.submit(Some(encoder.finish()));
        drop(surface_frame);
        if due {
            self.save_shot()?;
            event_loop.exit();
        }
        self.window.set_title(&format!(
            "RheoPlay — plane {:.0}x{:.0} @ ({:.0}, {:.0})",
            self.world.0, self.world.1, self.camera[0], self.camera[1]
        ));
        Ok(())
    }

    fn save_shot(&self) -> Result<(), String> {
        let (Some(path), Some(readback)) = (self.shot.as_ref(), self.readback.as_ref()) else {
            return Ok(());
        };
        let slice = readback.slice(..);
        let (sender, receiver) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |result| {
            let _ = sender.send(result);
        });
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|error| format!("GPU poll: {error}"))?;
        receiver
            .recv()
            .map_err(|error| format!("readback: {error}"))?
            .map_err(|error| format!("readback: {error}"))?;
        let mapped = slice.get_mapped_range().map_err(|error| format!("map: {error}"))?;
        let row = self.config.width as usize * 4;
        let mut rgba = Vec::with_capacity(row * self.config.height as usize);
        for y in 0..self.config.height as usize {
            let start = y * self.padded as usize;
            rgba.extend_from_slice(&mapped[start..start + row]);
        }
        drop(mapped);
        readback.unmap();
        if self.bgra {
            for px in rgba.chunks_exact_mut(4) {
                px.swap(0, 2);
            }
        }
        image::save_buffer(
            path,
            &rgba,
            self.config.width.max(1),
            self.config.height.max(1),
            image::ColorType::Rgba8,
        )
        .map_err(|error| format!("{}: {error}", path.display()))?;
        println!(
            "rheo-play plane window: shot {} at ({:.0}, {:.0})",
            path.display(),
            self.camera[0],
            self.camera[1]
        );
        Ok(())
    }
}

fn bytemuck_cast(params: &Params) -> &[u8] {
    // Params is a plain f32 array; no padding beyond the declared fields.
    unsafe {
        std::slice::from_raw_parts(params as *const Params as *const u8, std::mem::size_of::<Params>())
    }
}
