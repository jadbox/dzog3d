//! Headless wgpu harness shared by the play demos: device, renderer, image
//! readback, and the field A/B difference.

use rheo_dzog_render::room::{PagePixel, RenderReport, RoomRenderer, RoomScene, decode_provenance};

pub fn headless_device() -> Result<(wgpu::Device, wgpu::Queue), String> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        compatible_surface: None,
        force_fallback_adapter: false,
        apply_limit_buckets: false,
    }))
    .map_err(|error| format!("no GPU adapter: {error}"))?;
    // The one field binds every support its sections read at once; ask the
    // adapter for the limits it actually reports rather than the downlevel
    // default, which caps a fragment stage at 16 sampled textures.
    let limits = adapter.limits();
    // Timestamp queries where the adapter offers them: bench instruments
    // separate GPU frame cost from CPU poll latency with these.
    let stamp_features =
        wgpu::Features::TIMESTAMP_QUERY | wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS;
    let mut features = if adapter.features().contains(stamp_features) {
        stamp_features
    } else {
        wgpu::Features::empty()
    };
    // The renderer's content-addressed pipeline cache needs this; without it
    // the driver recompiles every pipeline in every process (15 s per probe).
    if adapter.features().contains(wgpu::Features::PIPELINE_CACHE) {
        features |= wgpu::Features::PIPELINE_CACHE;
    }
    pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("dzog headless"),
        required_features: features,
        required_limits: limits,
        experimental_features: wgpu::ExperimentalFeatures::disabled(),
        memory_hints: wgpu::MemoryHints::Performance,
        trace: wgpu::Trace::Off,
    }))
    .map_err(|error| format!("no GPU device: {error}"))
}

/// The one product renderer: the streamed active-set GI path. The dense
/// renderer remains a reference in tests, not a demo mode.
pub fn new_renderer(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    gi_dims: [usize; 3],
    optics_dims: [usize; 3],
    scatter_dims: [usize; 3],
    local_dims: [usize; 3],
) -> Result<RoomRenderer, String> {
    let started = std::time::Instant::now();
    let renderer = RoomRenderer::new_sparse(
        device,
        queue,
        wgpu::TextureFormat::Rgba8UnormSrgb,
        gi_dims,
        optics_dims,
        scatter_dims,
        local_dims,
    )?;
    if std::env::var("DZOG_PIPELINE_TIME").is_ok() {
        eprintln!(
            "pipelines: {:.1} ms",
            started.elapsed().as_secs_f64() * 1000.0
        );
    }
    Ok(renderer)
}

/// The debug renderer: one extra pipeline, built only when a diagnostic needs
/// it. Product renderers keep the smaller cold set.
/// The e1/partition renderer: merged, base, trace, raster and deferred.
pub fn new_renderer_full(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    gi_dims: [usize; 3],
    optics_dims: [usize; 3],
    scatter_dims: [usize; 3],
    local_dims: [usize; 3],
) -> Result<RoomRenderer, String> {
    let started = std::time::Instant::now();
    let renderer = RoomRenderer::new_sparse_full(
        device,
        queue,
        wgpu::TextureFormat::Rgba8UnormSrgb,
        gi_dims,
        optics_dims,
        scatter_dims,
        local_dims,
    )?;
    if std::env::var("DZOG_PIPELINE_TIME").is_ok() {
        eprintln!(
            "full pipelines: {:.1} ms",
            started.elapsed().as_secs_f64() * 1000.0
        );
    }
    Ok(renderer)
}

pub fn new_renderer_debug(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    gi_dims: [usize; 3],
    optics_dims: [usize; 3],
    scatter_dims: [usize; 3],
    local_dims: [usize; 3],
) -> Result<RoomRenderer, String> {
    let started = std::time::Instant::now();
    let renderer = RoomRenderer::new_sparse_debug(
        device,
        queue,
        wgpu::TextureFormat::Rgba8UnormSrgb,
        gi_dims,
        optics_dims,
        scatter_dims,
        local_dims,
    )?;
    if std::env::var("DZOG_PIPELINE_TIME").is_ok() {
        eprintln!(
            "debug pipelines: {:.1} ms",
            started.elapsed().as_secs_f64() * 1000.0
        );
    }
    Ok(renderer)
}

pub fn render_image(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    renderer: &mut RoomRenderer,
    scene: &RoomScene,
    width: u32,
    height: u32,
) -> Result<Vec<u8>, String> {
    Ok(render_frame(device, queue, renderer, scene, width, height)?.0)
}

/// One reusable output target: the texture, its view, the readback buffer and
/// the pixel copy are allocated once. A frame loop then pays no per-frame
/// texture/buffer allocation or map setup, which is a harness cost, not the
/// renderer's. `render_image` keeps the one-shot form for callers that only
/// need a single frame.
pub struct FrameTarget {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    readback: wgpu::Buffer,
    width: u32,
    height: u32,
    padded: u32,
    rgba: Vec<u8>,
}

impl FrameTarget {
    pub fn new(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        width: u32,
        height: u32,
    ) -> Self {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("demo3d output"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let padded = (width * 4).div_ceil(256) * 256;
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("demo3d readback"),
            size: u64::from(padded * height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        Self {
            texture,
            view,
            readback,
            width,
            height,
            padded,
            rgba: Vec::with_capacity((width * height * 4) as usize),
        }
    }

    pub fn render(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        renderer: &mut RoomRenderer,
        scene: &RoomScene,
    ) -> Result<RenderReport, String> {
        let report = renderer.render(device, queue, &self.view, self.width, self.height, scene)?;
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("demo3d copy"),
        });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &self.texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &self.readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(self.padded),
                    rows_per_image: Some(self.height),
                },
            },
            wgpu::Extent3d {
                width: self.width,
                height: self.height,
                depth_or_array_layers: 1,
            },
        );
        queue.submit(Some(encoder.finish()));
        let slice = self.readback.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|error| format!("GPU poll failed: {error}"))?;
        let mapped = slice
            .get_mapped_range()
            .map_err(|error| format!("GPU map failed: {error}"))?;
        // The frame stays in the readback buffer; only the frame the caller
        // actually reads pays the 8 MB row copy. A measured frame loop does not
        // copy every frame into a CPU Vec.
        drop(mapped);
        self.readback.unmap();
        Ok(report)
    }

    /// Copy the last rendered frame out of the readback buffer. Call before the
    /// next `render`, which overwrites it.
    pub fn pixels(&mut self, device: &wgpu::Device) -> Result<&[u8], String> {
        let slice = self.readback.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|error| format!("GPU poll failed: {error}"))?;
        self.rgba.clear();
        let mapped = slice
            .get_mapped_range()
            .map_err(|error| format!("GPU map failed: {error}"))?;
        for row in 0..self.height as usize {
            let start = row * self.padded as usize;
            self.rgba
                .extend_from_slice(&mapped[start..start + (self.width * 4) as usize]);
        }
        drop(mapped);
        self.readback.unmap();
        Ok(&self.rgba)
    }

    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }
}

/// Render one frame and keep the renderer's own report of what it uploaded.
pub fn render_frame(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    renderer: &mut RoomRenderer,
    scene: &RoomScene,
    width: u32,
    height: u32,
) -> Result<(Vec<u8>, RenderReport), String> {
    let format = renderer.format();
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("demo3d output"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    let report = renderer.render(device, queue, &view, width, height, scene)?;

    let padded = (width * 4).div_ceil(256) * 256;
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("demo3d readback"),
        size: u64::from(padded * height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("demo3d copy"),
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
    queue.submit(Some(encoder.finish()));
    let slice = readback.slice(..);
    slice.map_async(wgpu::MapMode::Read, |_| {});
    device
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
    Ok((rgba, report))
}

fn read_rgba8uint(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    label: &str,
    width: u32,
    height: u32,
) -> Result<Vec<[u8; 4]>, String> {
    // The provenance target is Rgba32Uint: four u32 per pixel, 16 bytes.
    // Reading it as 4 bytes per pixel made the row smaller than the texture's
    // own row and wgpu rejected the copy ("bytes per row is less than ..."),
    // which killed `demo3d --film` at the first provenance read.
    const PROV_BYTES_PER_PIXEL: u32 = 16;
    let row_bytes = width * PROV_BYTES_PER_PIXEL;
    let padded = row_bytes.div_ceil(256) * 256;
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: u64::from(padded * height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("demo3d provenance copy"),
    });
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture,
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
    queue.submit(Some(encoder.finish()));
    let slice = readback.slice(..);
    slice.map_async(wgpu::MapMode::Read, |_| {});
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .map_err(|error| format!("GPU poll failed: {error}"))?;
    let mapped = slice
        .get_mapped_range()
        .map_err(|error| format!("GPU map failed: {error}"))?;
    let mut bits = Vec::with_capacity((width * height) as usize);
    for row in 0..height as usize {
        let start = row * padded as usize;
        for pixel in mapped[start..start + row_bytes as usize].as_chunks::<16>().0 {
            // Each channel is a small integer; the low byte carries it.
            let at = |o: usize| {
                u32::from_le_bytes([pixel[o], pixel[o + 1], pixel[o + 2], pixel[o + 3]]) as u8
            };
            bits.push([at(0), at(4), at(8), at(12)]);
        }
    }
    drop(mapped);
    readback.unmap();
    Ok(bits)
}

pub fn read_provenance(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    renderer: &RoomRenderer,
    width: u32,
    height: u32,
) -> Result<Vec<[u8; 4]>, String> {
    let texture = renderer
        .provenance_texture()
        .ok_or_else(|| "provenance target missing".to_string())?;
    read_rgba8uint(
        device,
        queue,
        texture,
        "demo3d provenance readback",
        width,
        height,
    )
}

pub fn page_pixel_counts(bits: &[[u8; 4]]) -> [usize; 5] {
    let mut counts = [0usize; 5];
    for bit in bits {
        let index = match decode_provenance(*bit, false).page {
            Some(PagePixel::Resident) => 0,
            Some(PagePixel::Stale) => 1,
            Some(PagePixel::Unknown) => 2,
            Some(PagePixel::Base) => 3,
            Some(PagePixel::Outside) | None => 4,
        };
        counts[index] += 1;
    }
    counts
}

pub fn optical_difference(a: &[u8], b: &[u8]) -> (usize, usize) {
    let mut changed = 0;
    let mut chroma = 0;
    for (left, right) in a.as_chunks::<4>().0.iter().zip(b.as_chunks::<4>().0.iter()) {
        let delta = [
            i32::from(left[0]) - i32::from(right[0]),
            i32::from(left[1]) - i32::from(right[1]),
            i32::from(left[2]) - i32::from(right[2]),
        ];
        let magnitude = delta[0].abs().max(delta[1].abs()).max(delta[2].abs());
        if magnitude > 6 {
            changed += 1;
        }
        let max = delta[0].max(delta[1]).max(delta[2]);
        let min = delta[0].min(delta[1]).min(delta[2]);
        if max - min > 6 {
            chroma += 1;
        }
    }
    (changed, chroma)
}
