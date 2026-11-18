//! Real Quake 2 level fly-through through the observed BSP adapter.
//!
//! `cargo run -p rheo-dzog-render --profile fast --example q2_fly -- [pak] [map] [out.png]`

use rheo_dzog_render::bvh::Bvh;
use rheo_dzog_render::level::LevelAdapter;
use rheo_dzog_render::q2::Q2Level;

const WIDTH: u32 = 640;
const HEIGHT: u32 = 360;

fn main() -> Result<(), String> {
    let pak = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "/mnt/storage/opencode/q2demo/Install/Data/baseq2/pak0.pak".into());
    let map = std::env::args().nth(2).unwrap_or_else(|| "demo1".into());
    let out = std::env::args()
        .nth(3)
        .unwrap_or_else(|| "out/t3_34_q2_demo1.png".into());
    let level = Q2Level::load_pak(&pak, &map)?;
    let adapter = LevelAdapter::new(level)?;
    let mut args = std::env::args().skip(4);
    let origin = [
        args.next().and_then(|v| v.parse().ok()).unwrap_or(128.0),
        args.next().and_then(|v| v.parse().ok()).unwrap_or(32.0),
        args.next().and_then(|v| v.parse().ok()).unwrap_or(320.0),
    ];
    let yaw: f32 = args
        .next()
        .and_then(|v| v.parse::<f32>().ok())
        .unwrap_or(135.0)
        .to_radians();
    let pitch: f32 = args
        .next()
        .and_then(|v| v.parse::<f32>().ok())
        .unwrap_or(0.0)
        .to_radians();
    let forward = [
        yaw.cos() * pitch.cos(),
        pitch.sin(),
        -yaw.sin() * pitch.cos(),
    ];
    let right = [yaw.sin(), 0.0, yaw.cos()];
    let up = [0.0, 1.0, 0.0];
    let fov = 75.0_f32.to_radians();
    let tan = (fov * 0.5).tan();
    let aspect = WIDTH as f32 / HEIGHT as f32;
    let bvh = &adapter.bvh;
    let mut rgba = vec![0u8; (WIDTH * HEIGHT * 4) as usize];
    let started = std::time::Instant::now();
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let ndc_x = (x as f32 + 0.5) / WIDTH as f32 * 2.0 - 1.0;
            let ndc_y = 1.0 - (y as f32 + 0.5) / HEIGHT as f32 * 2.0;
            let dir = normalize([
                forward[0] + right[0] * ndc_x * tan * aspect + up[0] * ndc_y * tan,
                forward[1] + right[1] * ndc_x * tan * aspect + up[1] * ndc_y * tan,
                forward[2] + right[2] * ndc_x * tan * aspect + up[2] * ndc_y * tan,
            ]);
            let color = trace(&adapter, bvh, origin, dir);
            if x == WIDTH / 2 && y == HEIGHT / 2 && std::env::var("Q2_DEBUG").is_ok() {
                if let Some(hit) = bvh.hit(&adapter.level.triangles, origin, dir, 1.0e5) {
                    let tri = adapter.level.triangles[hit.triangle as usize];
                    println!(
                        "center hit t {} mat {} uv {:?} normal {:?}",
                        hit.t,
                        adapter.level.materials[tri.material as usize].texture,
                        tri.uv,
                        tri.normal
                    );
                }
            }
            let index = ((y * WIDTH + x) * 4) as usize;
            let encoded = srgb(color);
            rgba[index] = encoded[0];
            rgba[index + 1] = encoded[1];
            rgba[index + 2] = encoded[2];
            rgba[index + 3] = 255;
        }
    }
    let elapsed = started.elapsed();
    std::fs::create_dir_all("out").map_err(|error| format!("out: {error}"))?;
    image::save_buffer(&out, &rgba, WIDTH, HEIGHT, image::ColorType::Rgba8)
        .map_err(|error| format!("png: {error}"))?;
    println!(
        "q2_fly: {} {}x{} triangles {} surfels {} support {:?} p95 {:.1} ms png {}",
        adapter.level.name,
        WIDTH,
        HEIGHT,
        adapter.level.triangles.len(),
        adapter.surfels.len(),
        adapter.support_counts,
        elapsed.as_secs_f64() * 1000.0,
        out
    );
    Ok(())
}

fn trace(adapter: &LevelAdapter, bvh: &Bvh, origin: [f32; 3], dir: [f32; 3]) -> [f32; 3] {
    let Some(hit) = bvh.hit(&adapter.level.triangles, origin, dir, 1.0e5) else {
        return [0.02, 0.02, 0.03];
    };
    let triangle = adapter.level.triangles[hit.triangle as usize];
    let material = &adapter.level.materials[triangle.material as usize];
    let light = adapter.triangle_lightmap(&triangle);
    let p = add(origin, scale(dir, hit.t));
    let sun = normalize([0.45, 0.75, 0.25]);
    let ndotl = dot(triangle.normal, sun).max(0.0);
    let shadow = if ndotl > 0.0 {
        if bvh.any_hit(
            &adapter.level.triangles,
            add(p, scale(triangle.normal, 0.05)),
            sun,
            1.0e5,
        ) {
            0.0
        } else {
            1.0
        }
    } else {
        0.0
    };
    let albedo = sample_texture(adapter, triangle, hit.u, hit.v).unwrap_or(material.albedo);
    // Q2 lightmaps carry the baked direct term; the dynamic sun adds one
    // observed-support shadowed sample. No path trace.
    let baked = [light[0] * 2.2, light[1] * 2.2, light[2] * 2.2];
    let ambient = [0.03, 0.035, 0.045];
    let mut color = [
        albedo[0] * (baked[0] + ambient[0] + 0.9 * ndotl * shadow),
        albedo[1] * (baked[1] + ambient[1] + 0.9 * ndotl * shadow),
        albedo[2] * (baked[2] + ambient[2] + 0.9 * ndotl * shadow),
    ];
    if material.watery {
        color = [0.04, 0.12, 0.18];
    }
    color
}

fn sample_texture(
    adapter: &LevelAdapter,
    triangle: rheo_dzog_render::q2::LevelTriangle,
    u: f32,
    v: f32,
) -> Option<[f32; 3]> {
    let material = &adapter.level.materials[triangle.material as usize];
    let texture = adapter.level.textures.get(&material.texture)?;
    let w = 1.0 - u - v;
    let uv = [
        w * triangle.uv[0][0] + u * triangle.uv[1][0] + v * triangle.uv[2][0],
        w * triangle.uv[0][1] + u * triangle.uv[1][1] + v * triangle.uv[2][1],
    ];
    let x = (uv[0].floor() as i64).rem_euclid(texture.width as i64) as usize;
    let y = (uv[1].floor() as i64).rem_euclid(texture.height as i64) as usize;
    let y = texture.height - 1 - y;
    let index = (y * texture.width + x) * 4;
    Some([
        texture.rgba[index] as f32 / 255.0,
        texture.rgba[index + 1] as f32 / 255.0,
        texture.rgba[index + 2] as f32 / 255.0,
    ])
}

fn srgb(c: [f32; 3]) -> [u8; 3] {
    let mut out = [0u8; 3];
    for i in 0..3 {
        let v = c[i].max(0.0).min(1.0);
        let s = if v <= 0.003_130_8 {
            v * 12.92
        } else {
            1.055 * v.powf(1.0 / 2.4) - 0.055
        };
        out[i] = (s * 255.0 + 0.5) as u8;
    }
    out
}

fn normalize(v: [f32; 3]) -> [f32; 3] {
    let len = dot(v, v).sqrt().max(1.0e-9);
    scale(v, 1.0 / len)
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn scale(v: [f32; 3], s: f32) -> [f32; 3] {
    [v[0] * s, v[1] * s, v[2] * s]
}

fn add(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
