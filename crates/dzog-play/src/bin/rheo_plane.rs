//! The 2D plane player: a scrolling world is a camera over a plane.
//!
//! Loads the reconstructed plane (the median accumulation of every observed
//! frame) and renders novel camera positions by sampling it bilinearly. The
//! camera translates; the world does not move. This is the free-roam path for
//! 2D sources whose motion is translation, not parallax.
//!
//! usage: rheo-plane <mosaic.png> [--poses path.json] [--pan]
//!                   [--width W] [--height H] [--frames N] [--record DIR]
//!
//! poses JSON: [[x, y], ...] in world pixels (camera centre).

use std::path::{Path, PathBuf};

use image::{imageops, RgbaImage};

fn main() -> Result<(), String> {
    let mut mosaic: Option<PathBuf> = None;
    let mut poses: Option<PathBuf> = None;
    let mut pan = false;
    let mut width = 1280usize;
    let mut height = 720usize;
    let mut frames = 120usize;
    let mut record: Option<PathBuf> = None;
    let mut zoom = 1.0f32;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--poses" => poses = Some(PathBuf::from(args.next().ok_or("--poses PATH")?)),
            "--pan" => pan = true,
            "--width" => width = args.next().ok_or("--width N")?.parse().map_err(|e| format!("{e}"))?,
            "--height" => height = args.next().ok_or("--height N")?.parse().map_err(|e| format!("{e}"))?,
            "--frames" => frames = args.next().ok_or("--frames N")?.parse().map_err(|e| format!("{e}"))?,
            "--record" => record = Some(PathBuf::from(args.next().ok_or("--record DIR")?)),
            "--zoom" => zoom = args.next().ok_or("--zoom X")?.parse().map_err(|e| format!("{e}"))?,
            other => mosaic = Some(PathBuf::from(other)),
        }
    }
    let mosaic = mosaic.ok_or("usage: rheo-plane <mosaic.png> [--poses path.json | --pan] ...")?;
    let world = image::open(&mosaic)
        .map_err(|error| format!("{}: {error}", mosaic.display()))?
        .to_rgba8();
    let (ww, wh) = (world.width() as f32, world.height() as f32);
    let view_w = (width as f32 / zoom).round().max(8.0) as u32;
    let view_h = (height as f32 / zoom).round().max(8.0) as u32;
    if view_w > world.width() || view_h > world.height() {
        return Err(format!(
            "view {view_w}x{view_h} larger than world {}x{} (lower --zoom)",
            world.width(),
            world.height()
        ));
    }

    // Camera path: explicit poses, or a vertical roam across the world.
    let path: Vec<(f32, f32)> = if let Some(path) = poses {
        let text = std::fs::read_to_string(&path).map_err(|e| format!("{e}"))?;
        let value: serde_json::Value = serde_json::from_str(&text).map_err(|e| format!("{e}"))?;
        value
            .as_array()
            .ok_or("poses must be a JSON array")?
            .iter()
            .filter_map(|p| {
                let a = p.as_array()?;
                Some((a.first()?.as_f64()? as f32, a.get(1)?.as_f64()? as f32))
            })
            .collect()
    } else if pan {
        let cx = ww * 0.5;
        (0..frames)
            .map(|k| {
                let t = k as f32 / (frames.max(2) - 1) as f32;
                (cx, view_h as f32 * 0.5 + t * (wh - view_h as f32))
            })
            .collect()
    } else {
        vec![(ww * 0.5, wh * 0.5)]
    };
    if path.is_empty() {
        return Err("empty camera path".into());
    }

    let out = record.unwrap_or_else(|| PathBuf::from("/tmp/opencode/plane_frames"));
    std::fs::create_dir_all(&out).map_err(|e| format!("{}: {e}", out.display()))?;
    // Clip the camera so the view stays inside the observed world.
    let half_w = view_w as f32 * 0.5;
    let half_h = view_h as f32 * 0.5;
    let mut last = RgbaImage::new(view_w, view_h);
    for (index, (cx, cy)) in path.iter().enumerate() {
        let cx = cx.clamp(half_w, ww - half_w);
        let cy = cy.clamp(half_h, wh - half_h);
        // Bilinear sample of the world at sub-pixel camera positions: novel
        // views are continuous, not integer crops.
        let mut frame = RgbaImage::new(view_w, view_h);
        for y in 0..view_h {
            let wy = cy + y as f32 - half_h;
            for x in 0..view_w {
                let wx = cx + x as f32 - half_w;
                let px = wx.clamp(0.0, ww - 1.001);
                let py = wy.clamp(0.0, wh - 1.001);
                let x0 = px.floor() as u32;
                let y0 = py.floor() as u32;
                let fx = px - x0 as f32;
                let fy = py - y0 as f32;
                let at = |xx: u32, yy: u32| world.get_pixel(xx.min(world.width() - 1), yy.min(world.height() - 1)).0;
                let a = at(x0, y0);
                let b = at(x0 + 1, y0);
                let c = at(x0, y0 + 1);
                let d = at(x0 + 1, y0 + 1);
                let mut pixel = [0u8; 4];
                for k in 0..4 {
                    let top = a[k] as f32 * (1.0 - fx) + b[k] as f32 * fx;
                    let bot = c[k] as f32 * (1.0 - fx) + d[k] as f32 * fx;
                    pixel[k] = (top * (1.0 - fy) + bot * fy).round().clamp(0.0, 255.0) as u8;
                }
                frame.put_pixel(x, y, image::Rgba(pixel));
            }
        }
        if zoom != 1.0 {
            frame = imageops::resize(&frame, width as u32, height as u32, imageops::FilterType::Triangle);
        }
        image::save_buffer(
            out.join(format!("plane_{:04}.png", index)),
            frame.as_raw(),
            width as u32,
            height as u32,
            image::ColorType::Rgba8,
        )
        .map_err(|error| format!("save: {error}"))?;
        last = frame;
    }
    println!(
        "rheo-plane: world {}x{}, view {}x{}, {} poses -> {}",
        world.width(),
        world.height(),
        width,
        height,
        path.len(),
        out.display()
    );
    let _ = last;
    Ok(())
}

#[allow(dead_code)]
fn _unused(_: &Path) {}
