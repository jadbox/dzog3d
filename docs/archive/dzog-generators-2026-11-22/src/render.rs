//! The render oracle: a headless Dzog renderer that turns a seed into pixels.
//!
//! The authored corridor is tessellated by `observe_scene` into the one
//! Field–Region Complex; the renderer then sees ordinary observed sections.

use rheo_dzog_render::level::{LevelFrame, observe_scene};
use rheo_dzog_render::room::{PagePixel, RoomCamera, RoomRenderer, RoomScene, decode_provenance};

use crate::seed::CorridorSeed;

pub const GI_DIMS: [usize; 3] = [16, 8, 16];
pub const OPTICS_DIMS: [usize; 3] = [4, 4, 4];
pub const SCATTER_DIMS: [usize; 3] = [8, 8, 8];
pub const LOCAL_DIMS: [usize; 3] = [4, 4, 4];

pub struct Oracle {
    device: wgpu::Device,
    queue: wgpu::Queue,
    renderer: RoomRenderer,
}

/// A static observed level, ready for many camera poses.
pub struct Prepared {
    scene: RoomScene,
    field: LevelFrame,
}

impl Oracle {
    pub fn new() -> Result<Self, String> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: None,
            force_fallback_adapter: false,
            apply_limit_buckets: false,
        }))
        .map_err(|error| format!("no GPU adapter: {error}"))?;
        let limits = adapter.limits();
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("dzog-generators oracle"),
            required_features: wgpu::Features::empty(),
            required_limits: limits,
            experimental_features: wgpu::ExperimentalFeatures::disabled(),
            memory_hints: wgpu::MemoryHints::Performance,
            trace: wgpu::Trace::Off,
        }))
        .map_err(|error| format!("no GPU device: {error}"))?;
        let renderer = RoomRenderer::new_reference(
            &device,
            &queue,
            wgpu::TextureFormat::Rgba8UnormSrgb,
            GI_DIMS,
            OPTICS_DIMS,
            SCATTER_DIMS,
            LOCAL_DIMS,
        )?;
        Ok(Self {
            device,
            queue,
            renderer,
        })
    }

    /// Render one seed at one resolution. The corridor is authored from the
    /// seed, then observed into the one complex; the renderer is the oracle.
    pub fn render(
        &mut self,
        seed: &CorridorSeed,
        width: u32,
        height: u32,
    ) -> Result<Vec<u8>, String> {
        let authored = crate::corridor::build(seed);
        self.render_scene(&authored, width, height)
    }

    /// Prepare a static level once: observe, upload, and keep the authored
    /// scene. Per-frame cameras then render without re-tessellating.
    pub fn prepare(&mut self, authored: &RoomScene) -> Result<Prepared, String> {
        let (scene, field) = observe_scene(authored, 4.0, 64, GI_DIMS)?;
        self.renderer
            .update_with_frame(&self.queue, &scene, &field.field)?;
        Ok(Prepared { scene, field })
    }

    /// Render a prepared level after moving one dynamic section. The static
    /// geometry is re-uploaded from the prepared scene; the observation is not
    /// repeated, so an animated agent does not re-tessellate the level.
    pub fn render_prepared_updated(
        &mut self,
        prepared: &mut Prepared,
        camera: RoomCamera,
        agent: Option<([f32; 3], f32)>,
        width: u32,
        height: u32,
    ) -> Result<Vec<u8>, String> {
        prepared.scene.camera = camera;
        if let Some((center, emission)) = agent {
            if let Some(sphere) = prepared.scene.spheres.first_mut() {
                sphere.center = center;
                sphere.material.emission = emission;
            }
            self.renderer
                .update_with_frame(&self.queue, &prepared.scene, &prepared.field.field)?;
        }
        self.read_frame(&prepared.scene, width, height)
    }

    /// Render a prepared level from one camera pose.
    pub fn render_prepared(
        &mut self,
        prepared: &Prepared,
        camera: RoomCamera,
        width: u32,
        height: u32,
    ) -> Result<Vec<u8>, String> {
        let mut scene = prepared.scene.clone();
        scene.camera = camera;
        self.read_frame(&scene, width, height)
    }

    /// Count the page provenance of the last rendered frame: resident, stale,
    /// unknown, base, outside. The 3D slice gate requires no unknown/stale
    /// pixels in the authored room.
    pub fn page_counts(&self, width: u32, height: u32) -> Result<[usize; 5], String> {
        let texture = self
            .renderer
            .provenance_texture()
            .ok_or_else(|| "provenance target missing".to_string())?;
        let padded = (width * 4).div_ceil(256) * 256;
        let readback = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("generator provenance readback"),
            size: (padded * height) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("generator provenance copy"),
            });
        encoder.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &readback,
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
        let slice = readback.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|error| format!("GPU poll failed: {error}"))?;
        let mapped = slice
            .get_mapped_range()
            .map_err(|error| format!("GPU map failed: {error}"))?;
        let mut counts = [0usize; 5];
        for row in 0..height as usize {
            let start = row * padded as usize;
            for pixel in mapped[start..start + (width * 4) as usize]
                .as_chunks::<4>()
                .0
            {
                let index =
                    match decode_provenance([pixel[0], pixel[1], pixel[2], pixel[3]], false).page {
                        Some(PagePixel::Resident) => 0,
                        Some(PagePixel::Stale) => 1,
                        Some(PagePixel::Unknown) => 2,
                        Some(PagePixel::Base) => 3,
                        Some(PagePixel::Outside) | None => 4,
                    };
                counts[index] += 1;
            }
        }
        drop(mapped);
        readback.unmap();
        Ok(counts)
    }

    /// Render an authored section set. The pursuit adds sections to the set
    /// without changing the seed, so the oracle must accept the scene itself.
    pub fn render_scene(
        &mut self,
        authored: &RoomScene,
        width: u32,
        height: u32,
    ) -> Result<Vec<u8>, String> {
        // The reference is a photograph: measure the frame without a post-AA
        // pass. The interactive walk keeps its own FXAA.
        let mut reference = authored.clone();
        reference.options.fxaa = false;
        let (scene, frame) = observe_scene(&reference, 4.0, 64, GI_DIMS)?;
        if std::env::var("RHEO_GENERATOR_TRACE").is_ok() {
            eprintln!(
                "generator scene: {} authored panels, {} observed tris, {} materials",
                authored.panels.len(),
                scene
                    .observed
                    .as_ref()
                    .map(|observed| observed.triangles.len())
                    .unwrap_or(0),
                scene
                    .observed
                    .as_ref()
                    .map(|observed| observed.synthetic.len())
                    .unwrap_or(0)
            );
            if let Some(observed) = &scene.observed {
                for (index, material) in observed.synthetic.iter().take(8).enumerate() {
                    eprintln!(
                        "  material {index}: kind {} base {:?} form {:?}",
                        material.kind, material.base, material.form
                    );
                }
            }
        }
        self.renderer
            .update_with_frame(&self.queue, &scene, &frame.field)?;
        self.read_frame(&scene, width, height)
    }

    fn read_frame(
        &mut self,
        scene: &RoomScene,
        width: u32,
        height: u32,
    ) -> Result<Vec<u8>, String> {
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("dzog-generators output"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.renderer.format(),
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        self.renderer
            .render(&self.device, &self.queue, &view, width, height, scene)?;
        let padded = (width * 4).div_ceil(256) * 256;
        let readback = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog-generators readback"),
            size: u64::from(padded * height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("dzog-generators copy"),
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
        let slice = readback.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|error| format!("GPU poll failed: {error}"))?;
        let mapped = slice
            .get_mapped_range()
            .map_err(|error| format!("GPU map failed: {error}"))?;
        let mut rgba = Vec::with_capacity((width * height * 4) as usize);
        for row in 0..height as usize {
            let start = row * padded as usize;
            rgba.extend_from_slice(&mapped[start..start + (width * 4) as usize]);
        }
        drop(mapped);
        readback.unmap();
        Ok(rgba)
    }
}
