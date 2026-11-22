//! Minimal text overlay for the windowed player.
//!
//! Presentation only: rasterizes a few lines with `ab_glyph` into one texture
//! and draws a blended quad after the scene. No scene pixels pass through here.

use ab_glyph::{Font, FontRef, PxScale, ScaleFont, point};

const WIDTH: u32 = 620;
const HEIGHT: u32 = 300;

/// Rasterized overlay image and GPU state.
pub struct Overlay {
    pipeline: wgpu::RenderPipeline,
    bind_group: wgpu::BindGroup,
    texture: wgpu::Texture,
    vertex_buffer: wgpu::Buffer,
    vertices: u32,
}

impl Overlay {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("rheo-play overlay"),
            size: wgpu::Extent3d {
                width: WIDTH,
                height: HEIGHT,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("rheo-play overlay sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("rheo-play overlay layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("rheo-play overlay bind group"),
            layout: &bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("rheo-play overlay shader"),
            source: wgpu::ShaderSource::Wgsl(
                r#"
struct VOut {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs(@location(0) position: vec2<f32>, @location(1) uv: vec2<f32>) -> VOut {
    var out: VOut;
    out.position = vec4<f32>(position, 0.0, 1.0);
    out.uv = uv;
    return out;
}

@group(0) @binding(0) var overlay_texture: texture_2d<f32>;
@group(0) @binding(1) var overlay_sampler: sampler;

@fragment
fn fs(in: VOut) -> @location(0) vec4<f32> {
    return textureSample(overlay_texture, overlay_sampler, in.uv);
}
"#
                .into(),
            ),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("rheo-play overlay pipeline layout"),
            bind_group_layouts: &[Some(&bind_group_layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("rheo-play overlay pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs"),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: 16,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &[
                        wgpu::VertexAttribute {
                            format: wgpu::VertexFormat::Float32x2,
                            offset: 0,
                            shader_location: 0,
                        },
                        wgpu::VertexAttribute {
                            format: wgpu::VertexFormat::Float32x2,
                            offset: 8,
                            shader_location: 1,
                        },
                    ],
                })],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        let vertex_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("rheo-play overlay vertices"),
            size: 6 * 16,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            pipeline,
            bind_group,
            texture,
            vertex_buffer,
            vertices: 6,
        }
    }

    /// Upload new text and place the panel at the top-left of the window.
    pub fn update(&mut self, queue: &wgpu::Queue, lines: &[String], width: u32, height: u32) {
        let image = rasterize(lines);
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &image,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(WIDTH * 4),
                rows_per_image: Some(HEIGHT),
            },
            wgpu::Extent3d {
                width: WIDTH,
                height: HEIGHT,
                depth_or_array_layers: 1,
            },
        );
        let margin = 8.0f32;
        // Fit inside small windows; keep native size on larger ones.
        let available_w = (width as f32 - 2.0 * margin).max(1.0);
        let available_h = (height as f32 - 2.0 * margin).max(1.0);
        let scale = (available_w / WIDTH as f32)
            .min(available_h / HEIGHT as f32)
            .min(1.0);
        let draw_w = WIDTH as f32 * scale;
        let draw_h = HEIGHT as f32 * scale;
        let x0 = -1.0 + 2.0 * margin / width.max(1) as f32;
        let y1 = 1.0 - 2.0 * margin / height.max(1) as f32;
        let x1 = x0 + 2.0 * draw_w / width.max(1) as f32;
        let y0 = y1 - 2.0 * draw_h / height.max(1) as f32;
        let vertices: [[f32; 4]; 6] = [
            [x0, y1, 0.0, 0.0],
            [x1, y1, 1.0, 0.0],
            [x1, y0, 1.0, 1.0],
            [x0, y1, 0.0, 0.0],
            [x1, y0, 1.0, 1.0],
            [x0, y0, 0.0, 1.0],
        ];
        queue.write_buffer(&self.vertex_buffer, 0, bytemuck_cast(&vertices));
        self.vertices = 6;
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.bind_group, &[]);
        pass.set_vertex_buffer(0, self.vertex_buffer.slice(..));
        pass.draw(0..self.vertices, 0..1);
    }
}

fn bytemuck_cast(vertices: &[[f32; 4]; 6]) -> &[u8] {
    // SAFETY: f32 arrays are plain bytes; the buffer layout matches 16-byte
    // vertices. This is a local presentation buffer, not scene data.
    unsafe {
        std::slice::from_raw_parts(
            vertices.as_ptr() as *const u8,
            std::mem::size_of_val(vertices),
        )
    }
}

/// Rasterize the menu text into a translucent panel.
pub fn rasterize(lines: &[String]) -> Vec<u8> {
    let mut pixels = vec![0u8; (WIDTH * HEIGHT * 4) as usize];
    for pixel in pixels.chunks_exact_mut(4) {
        pixel[0] = 10;
        pixel[1] = 12;
        pixel[2] = 16;
        pixel[3] = 170;
    }
    let Ok(data) = std::fs::read("/usr/share/fonts/TTF/DejaVuSans.ttf") else {
        return pixels;
    };
    let Ok(font) = FontRef::try_from_slice(&data) else {
        return pixels;
    };
    let scale = PxScale::from(18.0);
    let scaled = font.as_scaled(scale);
    let mut y = 28.0f32;
    for line in lines {
        let mut x = 12.0f32;
        for character in line.chars() {
            let id = font.glyph_id(character);
            let glyph = id.with_scale_and_position(scale, point(x, y));
            if let Some(outline) = font.outline_glyph(glyph) {
                let bounds = outline.px_bounds();
                outline.draw(|gx, gy, coverage| {
                    let px = bounds.min.x as i32 + gx as i32;
                    let py = bounds.min.y as i32 + gy as i32;
                    if px < 0 || py < 0 || px >= WIDTH as i32 || py >= HEIGHT as i32 {
                        return;
                    }
                    let index = ((py as u32 * WIDTH + px as u32) * 4) as usize;
                    let alpha = coverage.clamp(0.0, 1.0);
                    for channel in 0..3 {
                        let base = pixels[index + channel] as f32;
                        pixels[index + channel] = (235.0 * alpha + base * (1.0 - alpha)) as u8;
                    }
                    pixels[index + 3] = (170.0 + 85.0 * alpha) as u8;
                });
            }
            x += scaled.h_advance(id);
        }
        y += 24.0;
    }
    pixels
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_text_produces_bright_pixels() {
        let image = rasterize(&[
            "RHEOPLAY".to_string(),
            "SPACE PLAY/PAUSE  R RECORD".to_string(),
        ]);
        let bright = image
            .chunks_exact(4)
            .filter(|pixel| pixel[0] > 200 && pixel[1] > 200)
            .count();
        assert!(bright > 100, "{bright}");
    }
}
