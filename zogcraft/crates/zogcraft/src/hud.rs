//! Cinematic presenter overlay for ZogCraft video capture.
//!
//! Observer-attached screen layers (title, live field telemetry, beat
//! captions) drawn as RGBA strips and uploaded through the renderer's one
//! `PresentationRecord` carrier. The renderer sees only screen records; no
//! game type enters the engine, and these layers never enter world geometry.

use std::sync::OnceLock;

use ab_glyph::{Font, FontRef, PxScale, ScaleFont, point};
use rheo_dzog::process::CompositionRelation;
use rheo_dzog::provenance::{Origin, ProducerRelation, ProvenanceRecord};
use rheo_dzog_render::presentation_transport::{PresentationRecord, presentation_form_placeholder};

const AMBER: [u8; 3] = [242, 178, 72];
const EMERALD: [u8; 3] = [40, 232, 184];

/// Lower-third beat caption `(index, title, subtitle, accent)` for timeline u.
pub fn caption(u: f32) -> (usize, &'static str, &'static str, [u8; 3]) {
    if u < 0.10 {
        (1, "TWO KEEPS", "One field · one clock · living war", AMBER)
    } else if u < 0.24 {
        (
            2,
            "EARTH · GLASS · IRON · CLOTH",
            "One material law shatters, tears & digs",
            AMBER,
        )
    } else if u < 0.42 {
        (
            3,
            "THRALL · SAPPER · MENDER",
            "Field forms march, cut the hinge & mend",
            EMERALD,
        )
    } else if u < 0.62 {
        (
            4,
            "COBALT KEEP",
            "Glass, gate & banner answer the strike",
            AMBER,
        )
    } else if u < 0.80 {
        (
            5,
            "ACTIVE INFORMATION",
            "Support hinge collapses the keep",
            EMERALD,
        )
    } else {
        (
            6,
            "RE-ENFOLDED",
            "One support · debris settles into residual",
            EMERALD,
        )
    }
}

fn font_bytes() -> Option<&'static [u8]> {
    static FONT: OnceLock<Option<Vec<u8>>> = OnceLock::new();
    FONT.get_or_init(|| std::fs::read("/usr/share/fonts/TTF/DejaVuSans.ttf").ok())
        .as_deref()
}

/// Draw one line of glyphs horizontally centred in `width` at baseline centre.
fn draw_centered_text(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    text: &str,
    font_size: f32,
    center_y: f32,
    rgb: [u8; 3],
    letter_spacing: f32,
) {
    let Some(data) = font_bytes() else {
        return;
    };
    let Ok(font) = FontRef::try_from_slice(data) else {
        return;
    };
    let scale = PxScale::from(font_size);
    let scaled = font.as_scaled(scale);
    let mut total_w = 0.0f32;
    let chars: Vec<char> = text.chars().collect();
    for &ch in &chars {
        total_w += scaled.h_advance(font.glyph_id(ch)) + letter_spacing;
    }
    total_w -= letter_spacing;
    let mut x = ((width as f32 - total_w) * 0.5).max(6.0);
    let y = center_y + scaled.ascent() * 0.5;
    for ch in chars {
        let id = font.glyph_id(ch);
        let glyph = id.with_scale_and_position(scale, point(x, y));
        if let Some(outline) = font.outline_glyph(glyph) {
            let bounds = outline.px_bounds();
            outline.draw(|gx, gy, coverage| {
                if coverage < 0.08 {
                    return;
                }
                let px = bounds.min.x as i32 + gx as i32;
                let py = bounds.min.y as i32 + gy as i32;
                if px < 0 || py < 0 || px >= width as i32 || py >= height as i32 {
                    return;
                }
                let idx = ((py as u32 * width + px as u32) * 4) as usize;
                let a = coverage.clamp(0.0, 1.0);
                for (c, &fg) in rgb.iter().enumerate() {
                    let bg = pixels[idx + c] as f32;
                    pixels[idx + c] = (bg * (1.0 - a) + fg as f32 * a).round() as u8;
                }
            });
        }
        x += scaled.h_advance(id) + letter_spacing;
    }
}

fn draw_title_card(width: u32, height: u32) -> Vec<u8> {
    let mut pixels = vec![0u8; (width * height * 4) as usize];
    let cx = width as f32 * 0.5;
    let cy = height as f32 * 0.56;
    let glow_r = height as f32 * 0.52;
    for y in 0..height {
        let fy = y as f32 / height as f32;
        let base = if fy < 0.55 { fy / 0.55 } else { (1.0 - fy) / 0.45 };
        let r = 6.0 + 7.0 * base;
        let g = 8.0 + 9.0 * base;
        let b = 13.0 + 13.0 * base;
        for x in 0..width {
            let dx = x as f32 - cx;
            let dy = y as f32 - cy;
            let d = (dx * dx + dy * dy).sqrt();
            let glow = (-(d / glow_r).powi(2)).exp();
            let idx = ((y * width + x) * 4) as usize;
            pixels[idx] = (r + 26.0 * glow).min(255.0) as u8;
            pixels[idx + 1] = (g + 15.0 * glow).min(255.0) as u8;
            pixels[idx + 2] = (b + 9.0 * glow).min(255.0) as u8;
            pixels[idx + 3] = 255;
        }
    }
    let scale = (width as f32 / 1920.0).max(0.5);
    draw_centered_text(
        &mut pixels,
        width,
        height,
        "ZOGCRAFT",
        86.0 * scale,
        height as f32 * 0.42,
        [246, 248, 252],
        9.0 * scale,
    );
    // Amber rule under the title.
    let rule_w = (width as f32 * 0.10).round() as i32;
    let rule_y = (height as f32 * 0.52).round() as i32;
    for y in rule_y..(rule_y + (3.0 * scale).round().max(1.0) as i32) {
        if y < 0 || y >= height as i32 {
            continue;
        }
        for x in ((width as i32 - rule_w) / 2)..((width as i32 + rule_w) / 2) {
            if x < 0 || x >= width as i32 {
                continue;
            }
            let idx = ((y as u32 * width + x as u32) * 4) as usize;
            pixels[idx] = AMBER[0];
            pixels[idx + 1] = AMBER[1];
            pixels[idx + 2] = AMBER[2];
        }
    }
    draw_centered_text(
        &mut pixels,
        width,
        height,
        "ONE FIELD  ·  TWO KEEPS",
        22.0 * scale,
        height as f32 * 0.585,
        [232, 212, 178],
        5.0 * scale,
    );
    draw_centered_text(
        &mut pixels,
        width,
        height,
        "implicate destruction  ·  one projected field",
        14.0 * scale,
        height as f32 * 0.645,
        [156, 166, 178],
        1.5 * scale,
    );
    pixels
}

/// Full-frame opening title card as one observer-viewport screen layer.
pub fn title_layers(
    alpha: f32,
    width: u32,
    height: u32,
) -> Result<Vec<PresentationRecord>, String> {
    let prov = ProvenanceRecord::new(Origin::Observed, ProducerRelation::ObserverViewport, 0);
    let form = presentation_form_placeholder(prov, 0, 0.0)?;
    let rgba = draw_title_card(width, height);
    Ok(vec![PresentationRecord::screen(
        [0.0, 0.0, 1.0, 1.0],
        width,
        height,
        rgba,
        alpha.clamp(0.0, 1.0),
        CompositionRelation::Blend,
        prov,
        form,
    )?])
}

/// Draw one translucent HUD badge with anti-aliased text and an accent bar.
fn draw_hud_strip(
    width: u32,
    height: u32,
    text: &str,
    font_size: f32,
    text_rgb: [u8; 3],
    accent_rgb: [u8; 3],
    accent_bar: bool,
) -> Vec<u8> {
    let mut pixels = vec![0u8; (width * height * 4) as usize];
    for y in 0..height {
        for x in 0..width {
            let idx = ((y * width + x) * 4) as usize;
            let border = y == 0 || y + 1 == height || x + 1 == width;
            if accent_bar && x < 3 {
                pixels[idx] = accent_rgb[0];
                pixels[idx + 1] = accent_rgb[1];
                pixels[idx + 2] = accent_rgb[2];
                pixels[idx + 3] = 245;
            } else if border {
                pixels[idx] = accent_rgb[0] / 3 + 28;
                pixels[idx + 1] = accent_rgb[1] / 3 + 32;
                pixels[idx + 2] = accent_rgb[2] / 3 + 40;
                pixels[idx + 3] = 132;
            } else {
                pixels[idx] = 8;
                pixels[idx + 1] = 11;
                pixels[idx + 2] = 18;
                pixels[idx + 3] = 176;
            }
        }
    }
    let Some(data) = font_bytes() else {
        return pixels;
    };
    let Ok(font) = FontRef::try_from_slice(data) else {
        return pixels;
    };
    let scale = PxScale::from(font_size);
    let scaled = font.as_scaled(scale);
    let mut total_w = 0.0f32;
    for ch in text.chars() {
        total_w += scaled.h_advance(font.glyph_id(ch));
    }
    let mut x = if accent_bar {
        14.0
    } else {
        ((width as f32 - total_w) * 0.5).max(10.0)
    };
    let y = height as f32 * 0.68;
    for character in text.chars() {
        let id = font.glyph_id(character);
        let glyph = id.with_scale_and_position(scale, point(x, y));
        if let Some(outline) = font.outline_glyph(glyph) {
            let bounds = outline.px_bounds();
            outline.draw(|gx, gy, coverage| {
                if coverage < 0.12 {
                    return;
                }
                let px = bounds.min.x as i32 + gx as i32;
                let py = bounds.min.y as i32 + gy as i32;
                if px < 0 || py < 0 || px >= width as i32 || py >= height as i32 {
                    return;
                }
                let idx = ((py as u32 * width + px as u32) * 4) as usize;
                let a = coverage.clamp(0.0, 1.0);
                for (c, &fg) in text_rgb.iter().enumerate() {
                    let bg = pixels[idx + c] as f32;
                    pixels[idx + c] = (bg * (1.0 - a) + fg as f32 * a).round() as u8;
                }
                pixels[idx + 3] = 255;
            });
        }
        x += scaled.h_advance(id);
    }
    pixels
}

/// Build the screen-layer set for one video frame: title, live field
/// telemetry, and the active beat caption.
pub fn video_layers(
    beat: (usize, &str, &str, [u8; 3]),
    tick: u64,
    units: usize,
    bodies: usize,
    collapses: usize,
    refolds: usize,
    width: u32,
    height: u32,
) -> Result<Vec<PresentationRecord>, String> {
    let prov = ProvenanceRecord::new(Origin::Observed, ProducerRelation::ObserverViewport, 0);
    let form = presentation_form_placeholder(prov, 0, 0.0)?;
    let scale = (width as f32 / 1280.0).max(0.5);
    let strip = |rect: [f32; 4],
                 text: &str,
                 font: f32,
                 text_rgb: [u8; 3],
                 accent: [u8; 3],
                 alpha: f32| {
        let pw = (((rect[2] - rect[0]) * width as f32).round().max(1.0)) as u32;
        let ph = (((rect[3] - rect[1]) * height as f32).round().max(1.0)) as u32;
        let rgba = draw_hud_strip(pw, ph, text, font * scale, text_rgb, accent, true);
        PresentationRecord::screen(
            rect,
            pw,
            ph,
            rgba,
            alpha,
            CompositionRelation::Blend,
            prov,
            form.clone(),
        )
    };
    let mut layers = Vec::new();
    layers.push(strip(
        [0.018, 0.022, 0.392, 0.073],
        "ZOGCRAFT  ·  ONE FIELD  ·  TWO KEEPS",
        14.0,
        [242, 248, 255],
        AMBER,
        0.95,
    )?);
    let telemetry = format!(
        "TICK {tick}  ·  UNITS {units}  ·  DEBRIS {bodies}  ·  COLLAPSE {collapses}  ·  REFOLD {refolds}"
    );
    layers.push(strip(
        [0.632, 0.022, 0.982, 0.065],
        &telemetry,
        11.0,
        [234, 244, 236],
        if collapses > 0 { EMERALD } else { AMBER },
        0.92,
    )?);
    let (index, title, subtitle, accent) = beat;
    let title_text = format!("{index:02}  ·  {title}");
    layers.push(strip(
        [0.018, 0.800, 0.470, 0.855],
        &title_text,
        16.5,
        [245, 250, 255],
        accent,
        0.94,
    )?);
    layers.push(strip(
        [0.018, 0.862, 0.440, 0.904],
        subtitle,
        12.5,
        [206, 224, 230],
        accent,
        0.90,
    )?);
    Ok(layers)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn captions_cover_the_timeline_monotonically() {
        let mut last = 0usize;
        for i in 0..=100 {
            let (index, title, subtitle, _) = caption(i as f32 / 100.0);
            assert!(index >= last, "beat index must not move backwards");
            last = index;
            assert!(!title.is_empty() && !subtitle.is_empty());
        }
        assert_eq!(last, 6);
    }

    #[test]
    fn video_layers_build_observer_screen_records() {
        let layers =
            video_layers(caption(0.2), 120, 3, 14, 0, 0, 1280, 720).expect("layers build");
        assert_eq!(layers.len(), 4);
        for layer in &layers {
            layer.validate().expect("valid screen record");
            assert!(layer.provenance.origin == Origin::Observed);
            assert_eq!(layer.provenance.producer, ProducerRelation::ObserverViewport);
            assert_eq!(layer.width * layer.height * 4, layer.rgba.len() as u32);
        }
    }

    #[test]
    fn title_card_covers_the_full_frame_and_validates() {
        let layers = title_layers(0.75, 1280, 720).expect("title layer builds");
        assert_eq!(layers.len(), 1);
        let layer = &layers[0];
        layer.validate().expect("valid title record");
        assert_eq!(layer.rect, [0.0, 0.0, 1.0, 1.0]);
        assert_eq!(layer.width, 1280);
        assert_eq!(layer.height, 720);
        assert!((layer.alpha - 0.75).abs() < 1.0e-6);
    }
}
