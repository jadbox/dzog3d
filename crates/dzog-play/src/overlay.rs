//! Minimal text overlay for the windowed player.
//!
//! Presentation only: rasterizes a few lines with `ab_glyph` into one texture
//! and draws a blended quad after the scene. No scene pixels pass through here.

use ab_glyph::{Font, FontRef, PxScale, ScaleFont, point};

pub const WIDTH: u32 = 620;
pub const HEIGHT: u32 = 300;

/// Normalized `[x0, y0, x1, y1]` rect (origin top-left) used for the overlay
/// texture at the given output size. The presentation overlay process carries
/// this same rect in its support transform.
pub fn layout_rect(width: u32, height: u32) -> [f32; 4] {
    let margin = 8.0f32;
    let available_w = (width as f32 - 2.0 * margin).max(1.0);
    let available_h = (height as f32 - 2.0 * margin).max(1.0);
    let scale = (available_w / WIDTH as f32)
        .min(available_h / HEIGHT as f32)
        .min(1.0);
    let draw_w = WIDTH as f32 * scale;
    let draw_h = HEIGHT as f32 * scale;
    let w = width.max(1) as f32;
    let h = height.max(1) as f32;
    let x0 = margin / w;
    let y0 = margin / h;
    [x0, y0, x0 + draw_w / w, y0 + draw_h / h]
}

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
            label: Some("dzog-play overlay"),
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
            label: Some("dzog-play overlay sampler"),
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });
        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("dzog-play overlay layout"),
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
            label: Some("dzog-play overlay bind group"),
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
            label: Some("dzog-play overlay shader"),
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
            label: Some("dzog-play overlay pipeline layout"),
            bind_group_layouts: &[Some(&bind_group_layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("dzog-play overlay pipeline"),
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
            label: Some("dzog-play overlay vertices"),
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
        self.update_with_bounds(
            queue,
            lines,
            width,
            height,
            layout_rect(width, height),
            1.0,
        );
    }

    /// Upload text and place the quad at the composed observation rect with
    /// process-derived opacity. `rect` is normalized `[x0, y0, x1, y1]` with
    /// top-left origin.
    pub fn update_with_bounds(
        &mut self,
        queue: &wgpu::Queue,
        lines: &[String],
        width: u32,
        height: u32,
        rect: [f32; 4],
        opacity: f32,
    ) {
        let mut image = rasterize(lines);
        let opacity = opacity.clamp(0.0, 1.0);
        if opacity < 1.0 {
            for pixel in image.chunks_exact_mut(4) {
                pixel[3] = ((pixel[3] as f32) * opacity).round().clamp(0.0, 255.0) as u8;
            }
        }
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
        let _ = (width, height);
        let x0 = -1.0 + 2.0 * rect[0];
        let x1 = -1.0 + 2.0 * rect[2];
        let y_top = 1.0 - 2.0 * rect[1];
        let y_bottom = 1.0 - 2.0 * rect[3];
        let vertices: [[f32; 4]; 6] = [
            [x0, y_top, 0.0, 0.0],
            [x1, y_top, 1.0, 0.0],
            [x1, y_bottom, 1.0, 1.0],
            [x0, y_top, 0.0, 0.0],
            [x1, y_bottom, 1.0, 1.0],
            [x0, y_bottom, 0.0, 1.0],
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

/// Rasterize the menu text with a soft black shadow and a transparent panel,
/// so the scene remains visible behind the HUD.
pub fn rasterize(lines: &[String]) -> Vec<u8> {
    let mut pixels = vec![0u8; (WIDTH * HEIGHT * 4) as usize];
    let Ok(data) = std::fs::read("/usr/share/fonts/TTF/DejaVuSans.ttf") else {
        return pixels;
    };
    let Ok(font) = FontRef::try_from_slice(&data) else {
        return pixels;
    };
    let scale = PxScale::from(15.5);
    let scaled = font.as_scaled(scale);
    let mut y = 24.0f32;
    for line in lines {
        let mut x = 12.0f32;
        for character in line.chars() {
            let id = font.glyph_id(character);
            let glyph = id.with_scale_and_position(scale, point(x, y));
            if let Some(outline) = font.outline_glyph(glyph) {
                let bounds = outline.px_bounds();
                // Hard 1-bit coverage and a one-pixel black shadow keep the
                // HUD crisp at native size instead of a soft grey halo.
                for (dx, dy, value) in [(1i32, 1i32, 0u8), (0, 0, 238)] {
                    outline.draw(|gx, gy, coverage| {
                        if coverage < 0.5 {
                            return;
                        }
                        let px = bounds.min.x as i32 + gx as i32 + dx;
                        let py = bounds.min.y as i32 + gy as i32 + dy;
                        if px < 0 || py < 0 || px >= WIDTH as i32 || py >= HEIGHT as i32 {
                            return;
                        }
                        let index = ((py as u32 * WIDTH + px as u32) * 4) as usize;
                        pixels[index] = value;
                        pixels[index + 1] = value;
                        pixels[index + 2] = value;
                        pixels[index + 3] = 255;
                    });
                }
            }
            x += scaled.h_advance(id);
        }
        y += 20.0;
    }
    pixels
}

/// Bar layout is presentation data: a compact modern strip or a classic
/// status bar. The engine draws either from the same status record.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum HudLayout {
    #[default]
    Compact,
    Classic,
    Full,
}

/// HUD palette: presentation data, like the scene palette but for the bar.
#[derive(Clone, Copy, Debug, serde::Deserialize)]
#[serde(default)]
pub struct HudStyle {
    pub accent: [u8; 3],
    pub background: [u8; 4],
    pub text: [u8; 3],
    pub layout: HudLayout,
    pub bar_height: u32,
    pub health: [u8; 3],
    pub ammo: [u8; 3],
}

impl Default for HudStyle {
    fn default() -> Self {
        Self {
            accent: [190, 150, 40],
            background: [10, 12, 16, 200],
            text: [235, 235, 225],
            layout: HudLayout::Compact,
            bar_height: 52,
            health: [210, 50, 35],
            ammo: [235, 150, 40],
        }
    }
}

/// Compact status-bar data. Presentation only; no scene pixels.
#[derive(Clone, Debug, Default)]
pub struct HudStatus {
    pub hp: i32,
    pub hp_max: i32,
    pub enemy: i32,
    pub enemy_max: i32,
    pub ammo: i32,
    pub weapon: String,
    /// What the body carries: the pickups it has taken. An inventory slot the
    /// frame can read, rather than an absence the eye has to interpret.
    pub items: u32,
    pub mission: String,
    pub distance: f32,
    pub style: HudStyle,
}

fn fill_rect(pixels: &mut [u8], x0: i32, y0: i32, x1: i32, y1: i32, color: [u8; 4]) {
    for y in y0.max(0)..y1.min(HEIGHT as i32) {
        for x in x0.max(0)..x1.min(WIDTH as i32) {
            let index = ((y as u32 * WIDTH + x as u32) * 4) as usize;
            pixels[index..index + 4].copy_from_slice(&color);
        }
    }
}

fn fill_circle(pixels: &mut [u8], cx: i32, cy: i32, radius: i32, color: [u8; 4]) {
    for y in cy - radius..=cy + radius {
        for x in cx - radius..=cx + radius {
            if (x - cx).pow(2) + (y - cy).pow(2) <= radius * radius {
                fill_rect(pixels, x, y, x + 1, y + 1, color);
            }
        }
    }
}

fn fill_line(pixels: &mut [u8], mut x0: i32, mut y0: i32, x1: i32, y1: i32, color: [u8; 4]) {
    let dx = (x1 - x0).abs();
    let dy = -(y1 - y0).abs();
    let sx = if x0 < x1 { 1 } else { -1 };
    let sy = if y0 < y1 { 1 } else { -1 };
    let mut err = dx + dy;
    loop {
        fill_rect(pixels, x0, y0, x0 + 1, y0 + 1, color);
        if x0 == x1 && y0 == y1 {
            break;
        }
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x0 += sx;
        }
        if e2 <= dx {
            err += dx;
            y0 += sy;
        }
    }
}

fn draw_text(
    pixels: &mut [u8],
    font: &FontRef<'_>,
    text: &str,
    x: f32,
    baseline: f32,
    size: f32,
    color: [u8; 3],
) {
    let scale = PxScale::from(size);
    let scaled = font.as_scaled(scale);
    let mut cursor = x;
    for character in text.chars() {
        let id = font.glyph_id(character);
        let glyph = id.with_scale_and_position(scale, point(cursor, baseline));
        if let Some(outline) = font.outline_glyph(glyph) {
            let bounds = outline.px_bounds();
            for (dx, dy, value) in [(1i32, 1i32, [0u8; 3]), (0, 0, color)] {
                outline.draw(|gx, gy, coverage| {
                    if coverage < 0.5 {
                        return;
                    }
                    let px = bounds.min.x as i32 + gx as i32 + dx;
                    let py = bounds.min.y as i32 + gy as i32 + dy;
                    if px < 0 || py < 0 || px >= WIDTH as i32 || py >= HEIGHT as i32 {
                        return;
                    }
                    let index = ((py as u32 * WIDTH + px as u32) * 4) as usize;
                    pixels[index..index + 3].copy_from_slice(&value);
                    pixels[index + 3] = 255;
                });
            }
        }
        cursor += scaled.h_advance(id);
    }
}

/// Rasterize the bottom status bar. The texture stays 620x300; the bar sits at
/// the bottom so the same quad can composite over the frame.
pub fn rasterize_status(status: &HudStatus) -> Vec<u8> {
    match status.style.layout {
        HudLayout::Compact => rasterize_compact(status),
        HudLayout::Classic => rasterize_bar(status, false),
        HudLayout::Full => rasterize_bar(status, true),
    }
}

fn rasterize_compact(status: &HudStatus) -> Vec<u8> {
    let mut pixels = vec![0u8; (WIDTH * HEIGHT * 4) as usize];
    let style = status.style;
    // One 36 px strip: 10% of a 360 px frame, not a panel.
    let bar = HEIGHT as i32 - 36;
    fill_rect(
        &mut pixels,
        0,
        bar,
        WIDTH as i32,
        HEIGHT as i32,
        style.background,
    );
    fill_rect(
        &mut pixels,
        0,
        bar,
        WIDTH as i32,
        bar + 1,
        [style.accent[0], style.accent[1], style.accent[2], 255],
    );
    // A 24 px procedural face.
    fill_rect(
        &mut pixels,
        4,
        bar + 4,
        36,
        HEIGHT as i32 - 4,
        [18, 20, 24, 255],
    );
    let cx = 20;
    let cy = bar + 18;
    fill_circle(&mut pixels, cx, cy, 11, [70, 74, 80, 255]);
    let eye = [style.accent[0], style.accent[1], style.accent[2], 255];
    let ratio = if status.hp_max > 0 {
        (status.hp as f32 / status.hp_max as f32).clamp(0.0, 1.0)
    } else {
        0.0
    };
    if ratio > 0.0 {
        fill_rect(&mut pixels, 14, cy - 2, 17, cy + 1, eye);
        fill_rect(&mut pixels, 23, cy - 2, 26, cy + 1, eye);
    } else {
        fill_line(&mut pixels, 14, cy - 2, 17, cy + 1, eye);
        fill_line(&mut pixels, 17, cy - 2, 14, cy + 1, eye);
        fill_line(&mut pixels, 23, cy - 2, 26, cy + 1, eye);
        fill_line(&mut pixels, 26, cy - 2, 23, cy + 1, eye);
    }
    if ratio > 0.5 {
        fill_line(&mut pixels, 15, cy + 6, 25, cy + 6, [30, 30, 30, 255]);
    } else {
        fill_line(&mut pixels, 15, cy + 8, 25, cy + 4, [30, 30, 30, 255]);
    }
    let Ok(data) = std::fs::read("/usr/share/fonts/TTF/DejaVuSans.ttf") else {
        return pixels;
    };
    let Ok(font) = FontRef::try_from_slice(&data) else {
        return pixels;
    };
    let line = format!(
        "HP {}/{}   ENEMY {}/{}   AMMO {}   ITEMS {}   {}   {}   {:.1}m",
        status.hp,
        status.hp_max,
        status.enemy,
        status.enemy_max,
        status.ammo,
        status.items,
        status.weapon,
        status.mission,
        status.distance
    );
    draw_text(
        &mut pixels,
        &font,
        &line,
        44.0,
        HEIGHT as f32 - 12.0,
        12.5,
        style.text,
    );
    pixels
}

/// 5x7 pixel digits: a palette-era display, not a vector font. Each row is a
/// five-bit mask, so a number is drawn from the same status data as any bar.
const PIXEL_DIGITS: [[u8; 7]; 10] = [
    [
        0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110,
    ],
    [
        0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110,
    ],
    [
        0b01110, 0b10001, 0b00001, 0b00010, 0b00100, 0b01000, 0b11111,
    ],
    [
        0b11110, 0b00001, 0b00001, 0b01110, 0b00001, 0b00001, 0b11110,
    ],
    [
        0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010,
    ],
    [
        0b11111, 0b10000, 0b10000, 0b11110, 0b00001, 0b00001, 0b11110,
    ],
    [
        0b01110, 0b10000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110,
    ],
    [
        0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000,
    ],
    [
        0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110,
    ],
    [
        0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00001, 0b01110,
    ],
];

fn draw_pixel_number(pixels: &mut [u8], value: i32, x: i32, y: i32, scale: i32, color: [u8; 3]) {
    let text = value.max(0).to_string();
    let mut cursor = x;
    for character in text.chars() {
        let Some(digit) = character.to_digit(10) else {
            continue;
        };
        let rows = PIXEL_DIGITS[digit as usize];
        for (row, bits) in rows.iter().enumerate() {
            for column in 0..5 {
                if bits & (1 << (4 - column)) != 0 {
                    fill_rect(
                        pixels,
                        cursor + column * scale,
                        y + row as i32 * scale,
                        cursor + (column + 1) * scale,
                        y + (row as i32 + 1) * scale,
                        [color[0], color[1], color[2], 255],
                    );
                }
            }
        }
        cursor += 6 * scale;
    }
}

/// Classic status bar: big health and ammo, a reacting face, and the mission
/// line. Every element is status data; no game is named.
fn rasterize_bar(status: &HudStatus, full: bool) -> Vec<u8> {
    let mut pixels = vec![0u8; (WIDTH * HEIGHT * 4) as usize];
    let style = status.style;
    let bar_height = (style.bar_height as i32).clamp(40, 88);
    let bar = HEIGHT as i32 - bar_height;
    // Classic keeps the void visible either side; full spans the frame with
    // the face at its centre. Both are one status record and one plaque law.
    let (left, right) = if full {
        (4, WIDTH as i32 - 4)
    } else {
        let plaque = 460;
        let left = (WIDTH as i32 - plaque) / 2;
        (left, left + plaque)
    };
    fill_rect(
        &mut pixels,
        left,
        bar,
        right,
        HEIGHT as i32,
        style.background,
    );
    fill_rect(
        &mut pixels,
        left,
        bar,
        right,
        bar + 2,
        [style.accent[0], style.accent[1], style.accent[2], 255],
    );
    fill_rect(
        &mut pixels,
        left,
        bar + 2,
        right,
        bar + 3,
        [
            style.accent[0] / 3,
            style.accent[1] / 3,
            style.accent[2] / 3,
            255,
        ],
    );
    fill_rect(
        &mut pixels,
        left,
        HEIGHT as i32 - 2,
        right,
        HEIGHT as i32,
        [0, 0, 0, 220],
    );
    fill_rect(
        &mut pixels,
        left,
        bar,
        left + 2,
        HEIGHT as i32,
        [0, 0, 0, 220],
    );
    fill_rect(
        &mut pixels,
        right - 2,
        bar,
        right,
        HEIGHT as i32,
        [0, 0, 0, 220],
    );
    if full {
        // A raised plate: brighter cap, darker base, two end rivets.
        fill_rect(
            &mut pixels,
            left + 2,
            bar + 2,
            right - 2,
            bar + 9,
            [
                style.background[0] + 10,
                style.background[1] + 8,
                style.background[2] + 6,
                style.background[3],
            ],
        );
        fill_rect(
            &mut pixels,
            left + 2,
            HEIGHT as i32 - 9,
            right - 2,
            HEIGHT as i32 - 2,
            [
                style.background[0].saturating_sub(4),
                style.background[1].saturating_sub(3),
                style.background[2].saturating_sub(2),
                style.background[3],
            ],
        );
        for x in [left + 8, right - 10] {
            fill_circle(&mut pixels, x, bar + bar_height / 2, 3, [96, 86, 68, 255]);
        }
    }
    let ratio = if status.hp_max > 0 {
        (status.hp as f32 / status.hp_max as f32).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let face_size = if full { bar_height } else { bar_height - 12 };
    let face_x = if full {
        (left + right - face_size) / 2
    } else {
        left + 10
    };
    let face_y = if full { bar } else { bar + 6 };
    draw_classic_face(&mut pixels, face_x, face_y, face_size, ratio, style);
    let health_x = if full {
        (left + 36) as i32
    } else {
        face_x + face_size + 12
    };
    if full {
        // A palette-era display: hard digits, no vector text, no dither.
        draw_pixel_number(&mut pixels, status.hp, health_x, bar + 8, 5, style.health);
    }
    let Ok(data) = std::fs::read("/usr/share/fonts/TTF/DejaVuSans.ttf") else {
        return pixels;
    };
    let Ok(font) = FontRef::try_from_slice(&data) else {
        return pixels;
    };
    let big = (bar_height as f32 * 0.56).clamp(22.0, 34.0);
    if !full {
        draw_text(
            &mut pixels,
            &font,
            &format!("{}", status.hp),
            health_x as f32,
            (HEIGHT as i32 - 9) as f32,
            big,
            style.health,
        );
    }
    if !full {
        draw_text(
            &mut pixels,
            &font,
            "HEALTH",
            health_x as f32,
            (bar + 14) as f32,
            8.0,
            style.text,
        );
    }
    let center_x = (left + if full { 150 } else { 170 }) as f32;
    draw_text(
        &mut pixels,
        &font,
        &format!(
            "ENEMY {}/{}   AMMO {}   ITEMS {}",
            status.enemy, status.enemy_max, status.ammo, status.items
        ),
        center_x,
        (bar + 20) as f32,
        9.0,
        style.text,
    );
    draw_text(
        &mut pixels,
        &font,
        &format!("{}   {:.1} m", status.mission, status.distance),
        center_x,
        (bar + 37) as f32,
        9.0,
        style.accent,
    );
    let ammo_x = (right - if full { 126 } else { 100 }) as f32;
    if full {
        draw_pixel_number(
            &mut pixels,
            status.ammo,
            ammo_x as i32,
            bar + 8,
            5,
            style.ammo,
        );
    } else {
        draw_text(
            &mut pixels,
            &font,
            &format!("{}", status.ammo),
            ammo_x,
            (HEIGHT as i32 - 9) as f32,
            big,
            style.ammo,
        );
    }
    if !full {
        draw_text(
            &mut pixels,
            &font,
            &status.weapon,
            ammo_x,
            (bar + 14) as f32,
            8.0,
            style.text,
        );
    }
    fill_rect(
        &mut pixels,
        (ammo_x as i32) - 12,
        bar + 8,
        (ammo_x as i32) - 10,
        HEIGHT as i32 - 8,
        [
            style.accent[0] / 2,
            style.accent[1] / 2,
            style.accent[2] / 2,
            255,
        ],
    );
    pixels
}

/// One face from status: alive, hurt, near death. Skin, brow and mouth are
/// the same few shapes for every game; only the palette differs.
fn draw_classic_face(pixels: &mut [u8], x0: i32, y0: i32, size: i32, ratio: f32, style: HudStyle) {
    let skin = [188, 142, 104, 255];
    let dark = [42, 30, 22, 255];
    let white = [232, 226, 210, 255];
    let cx = x0 + size / 2;
    let cy = y0 + size / 2;
    fill_circle(pixels, cx, cy, size / 2, skin);
    // Helmet/hair cap.
    fill_rect(pixels, x0 + 2, y0 + 2, x0 + size - 2, y0 + size / 3, dark);
    let eye_y = cy - size / 8;
    let eye_dx = size / 5;
    fill_rect(
        pixels,
        cx - eye_dx - 3,
        eye_y,
        cx - eye_dx + 3,
        eye_y + 4,
        white,
    );
    fill_rect(
        pixels,
        cx + eye_dx - 3,
        eye_y,
        cx + eye_dx + 3,
        eye_y + 4,
        white,
    );
    fill_rect(
        pixels,
        cx - eye_dx - 1,
        eye_y + 1,
        cx - eye_dx + 1,
        eye_y + 3,
        dark,
    );
    fill_rect(
        pixels,
        cx + eye_dx - 1,
        eye_y + 1,
        cx + eye_dx + 1,
        eye_y + 3,
        dark,
    );
    if ratio < 0.5 {
        fill_line(
            pixels,
            cx - eye_dx - 4,
            eye_y - 4,
            cx - eye_dx + 4,
            eye_y - 2,
            dark,
        );
        fill_line(
            pixels,
            cx + eye_dx - 4,
            eye_y - 2,
            cx + eye_dx + 4,
            eye_y - 4,
            dark,
        );
    }
    let mouth_y = cy + size / 5;
    if ratio > 0.5 {
        fill_line(pixels, cx - size / 6, mouth_y, cx + size / 6, mouth_y, dark);
    } else {
        fill_line(
            pixels,
            cx - size / 6,
            mouth_y + 2,
            cx + size / 6,
            mouth_y - 2,
            dark,
        );
    }
    if ratio < 0.25 {
        let blood = [150, 20, 18, 255];
        fill_line(pixels, cx + 4, cy - 4, cx + 7, cy + 4, blood);
    }
    let _ = style;
}

/// Alpha-composite the rasterized HUD over a finished frame. Used after
/// palette quantisation so dithering never touches text.
pub fn composite(frame: &mut [u8], width: u32, height: u32, hud: &[u8], x0: u32, y0: u32) {
    composite_scaled(frame, width, height, hud, x0, y0, 1.0);
}

/// Alpha-composite the HUD with a process-derived overlay opacity in `[0, 1]`.
pub fn composite_scaled(
    frame: &mut [u8],
    width: u32,
    height: u32,
    hud: &[u8],
    x0: u32,
    y0: u32,
    opacity: f32,
) {
    let opacity = opacity.clamp(0.0, 1.0);
    if opacity <= 0.0 {
        return;
    }
    for y in 0..HEIGHT {
        let fy = y0 + y;
        if fy >= height {
            break;
        }
        for x in 0..WIDTH {
            let fx = x0 + x;
            if fx >= width {
                break;
            }
            let src = ((y * WIDTH + x) * 4) as usize;
            let alpha = ((hud[src + 3] as f32) * opacity).round() as u32;
            if alpha == 0 {
                continue;
            }
            let dst = ((fy * width + fx) * 4) as usize;
            for channel in 0..3 {
                let under = frame[dst + channel] as u32;
                let over = hud[src + channel] as u32;
                frame[dst + channel] = ((over * alpha + under * (255 - alpha)) / 255) as u8;
            }
            frame[dst + 3] = 255;
        }
    }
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
        let transparent = image.chunks_exact(4).filter(|pixel| pixel[3] == 0).count();
        assert!(transparent > 100_000, "{transparent}");
        let mut frame = vec![120u8; 620 * 300 * 4];
        composite(&mut frame, 620, 300, &image, 0, 0);
        let dark = frame
            .chunks_exact(4)
            .filter(|pixel| pixel[0] == 0 && pixel[1] == 0 && pixel[2] == 0)
            .count();
        let white = frame
            .chunks_exact(4)
            .filter(|pixel| pixel[0] > 200 && pixel[1] > 200)
            .count();
        assert!(dark > 50, "{dark}");
        assert!(white > 50, "{white}");
        let untouched = frame
            .chunks_exact(4)
            .filter(|pixel| pixel[0] == 120)
            .count();
        assert!(untouched > 100_000, "{untouched}");
    }

    #[test]
    fn overlay_layout_rect_is_normalized_and_deterministic() {
        let a = layout_rect(640, 360);
        let b = layout_rect(640, 360);
        assert_eq!(a, b);
        assert!(a[0] > 0.0 && a[0] < 0.1);
        assert!(a[1] > 0.0 && a[1] < 0.1);
        assert!(a[2] > a[0] && a[3] > a[1]);
        assert!(a[2] <= 1.0 && a[3] <= 1.0);
        let small = layout_rect(160, 90);
        assert!(small[2] < a[2] || small[3] < a[3]);
    }

    #[test]
    fn hud_style_is_data_with_a_default() {
        let style: HudStyle = serde_json::from_str(
            r#"{"accent":[80,160,255],"background":[8,12,32,210],"text":[235,240,255]}"#,
        )
        .unwrap();
        assert_eq!(style.accent, [80, 160, 255]);
        assert_eq!(style.background, [8, 12, 32, 210]);
        assert_eq!(HudStyle::default().accent, [190, 150, 40]);
    }

    #[test]
    fn a_classic_bar_is_data_and_reacts_to_damage() {
        let style = HudStyle {
            layout: HudLayout::Classic,
            ..HudStyle::default()
        };
        let status = HudStatus {
            hp: 12,
            hp_max: 100,
            enemy: 0,
            enemy_max: 3,
            ammo: 25,
            weapon: "SHOTGUN".into(),
            items: 0,
            mission: "EXIT OPEN".into(),
            distance: 4.2,
            style,
        };
        let image = rasterize_status(&status);
        let alpha = |x: u32, y: u32| image[((y * WIDTH + x) * 4 + 3) as usize];
        assert!(
            alpha(90, 260) >= 200,
            "the classic plaque covers its centre"
        );
        assert_eq!(alpha(10, 260), 0, "the void beside the plaque stays clear");
        assert_eq!(alpha(300, 240), 0, "the sky above the bar stays clear");
        let red = image
            .chunks_exact(4)
            .enumerate()
            .filter(|(index, pixel)| {
                let x = *index as u32 % WIDTH;
                let y = *index as u32 / WIDTH;
                (140..230).contains(&x)
                    && (260..296).contains(&y)
                    && pixel[0] > 150
                    && pixel[1] < 90
            })
            .count();
        assert!(red > 30, "{red} health pixels");
        let skin = image
            .chunks_exact(4)
            .enumerate()
            .filter(|(index, pixel)| {
                let x = *index as u32 % WIDTH;
                let y = *index as u32 / WIDTH;
                (90..132).contains(&x) && (254..294).contains(&y) && pixel[0] > 120
            })
            .count();
        assert!(skin > 200, "{skin} face pixels");
    }

    #[test]
    fn a_full_bar_spans_the_frame_and_centres_the_face() {
        let style = HudStyle {
            layout: HudLayout::Full,
            bar_height: 48,
            ..HudStyle::default()
        };
        let status = HudStatus {
            hp: 100,
            hp_max: 100,
            enemy: 0,
            enemy_max: 3,
            ammo: 50,
            weapon: "PISTOL".into(),
            items: 0,
            mission: "EXIT OPEN".into(),
            distance: 1.2,
            style,
        };
        let image = rasterize_status(&status);
        let alpha = |x: u32, y: u32| image[((y * WIDTH + x) * 4 + 3) as usize];
        assert!(alpha(10, 260) >= 200, "full bar reaches the edge");
        assert!(alpha(615, 260) >= 200, "full bar reaches the other edge");
        assert_eq!(alpha(300, 240), 0, "the sky above the bar stays clear");
        let skin = image
            .chunks_exact(4)
            .enumerate()
            .filter(|(index, pixel)| {
                let x = *index as u32 % WIDTH;
                let y = *index as u32 / WIDTH;
                (286..334).contains(&x) && (252..300).contains(&y) && pixel[0] > 120
            })
            .count();
        assert!(skin > 200, "{skin} centred face pixels");
        let red = image
            .chunks_exact(4)
            .enumerate()
            .filter(|(index, pixel)| {
                let x = *index as u32 % WIDTH;
                let y = *index as u32 / WIDTH;
                (44..130).contains(&x) && (260..296).contains(&y) && pixel[0] > 150 && pixel[1] < 90
            })
            .count();
        assert!(red > 30, "{red} health pixels");
    }

    #[test]
    fn status_bar_has_a_face_health_and_transparent_sky() {
        let status = HudStatus {
            hp: 1,
            hp_max: 3,
            enemy: 0,
            enemy_max: 3,
            ammo: 2,
            weapon: "PULSE".into(),
            items: 0,
            mission: "EXIT OPEN".into(),
            distance: 22.2,
            style: HudStyle::default(),
        };
        let image = rasterize_status(&status);
        let bright = image
            .chunks_exact(4)
            .filter(|pixel| pixel[0] > 200 && pixel[1] > 190)
            .count();
        assert!(bright > 100, "{bright}");
        let face = image
            .chunks_exact(4)
            .enumerate()
            .filter(|(index, pixel)| {
                let x = *index as u32 % WIDTH;
                let y = *index as u32 / WIDTH;
                (10..34).contains(&x) && (270..296).contains(&y) && pixel[0] > 60
            })
            .count();
        assert!(face > 200, "{face}");
        let transparent = image.chunks_exact(4).filter(|pixel| pixel[3] == 0).count();
        assert!(transparent > 100_000, "{transparent}");
    }
}
