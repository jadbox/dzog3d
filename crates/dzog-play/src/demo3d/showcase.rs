//! Pure room-native Field Optics & Matter showcase for `demo3d` (`./demo3d.sh`).
//!
//! Zero abstract double-slit overlays, zero floating particles out of nowhere.
//! Every single line shown when **Space** is ON belongs directly to a physical
//! object you can see in the room:
//! - **Pendant spotlight → Emerald crystal lens → Floor caustic pool**:
//!   exact Snell refraction (`n = 1.48`) from the real overhead bulb through
//!   the glass sphere, converging onto the real green caustic dot on the floor.
//! - **Cloth target strain field**: subtle normal needles across the real blue
//!   cloth target (`CLOTH_MIN..CLOTH_MAX`) that flare amber/magenta when shot.

use std::sync::OnceLock;

use ab_glyph::{Font, FontRef, PxScale, ScaleFont, point};
use rheo_dzog::process::CompositionRelation;
use rheo_dzog::provenance::{Origin, ProducerRelation, ProvenanceRecord};
use rheo_dzog_render::presentation_transport::{PresentationRecord, presentation_form_placeholder};
use rheo_dzog_render::room::{Capsule, RoomLight};

use super::scene::{SPHERE_CENTER, SPHERE_RADIUS};

const GLASS_IOR: f32 = 1.48;

/// One real sample read directly from the implicate cloth `Shell` projection.
#[derive(Clone, Copy, Debug)]
pub struct ClothFieldSample {
    pub position: [f32; 3],
    pub displacement: f32,
    pub strain: f32,
    pub failed: bool,
}

fn normalize3(v: [f32; 3]) -> [f32; 3] {
    let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1.0e-6);
    [v[0] / len, v[1] / len, v[2] / len]
}

fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn refract3(inc: [f32; 3], normal: [f32; 3], eta: f32) -> Option<[f32; 3]> {
    let cosi = -dot3(normal, inc).clamp(-1.0, 1.0);
    let k = 1.0 - eta * eta * (1.0 - cosi * cosi);
    if k < 0.0 {
        return None;
    }
    let scale = eta * cosi - k.sqrt();
    Some(normalize3([
        eta * inc[0] + scale * normal[0],
        eta * inc[1] + scale * normal[1],
        eta * inc[2] + scale * normal[2],
    ]))
}

fn intersect_sphere_t(ro: [f32; 3], rd: [f32; 3], c: [f32; 3], r: f32, far: bool) -> Option<f32> {
    let oc = [ro[0] - c[0], ro[1] - c[1], ro[2] - c[2]];
    let b = dot3(oc, rd);
    let cc = dot3(oc, oc) - r * r;
    let disc = b * b - cc;
    if disc < 0.0 {
        return None;
    }
    let s = disc.sqrt();
    let t = if far { -b + s } else { -b - s };
    (t > 1.0e-3).then_some(t)
}

/// Pure room-native showcase state held on `Scene` (only created by
/// `enable_showcase()`, leaving certified `Scene::new()` gates untouched).
pub struct ShowcaseState {
    pub overlay_on: bool,
    pub time: f32,
    pub spot_pos: [f32; 3],
    /// Precomputed Snell-refracted caustic rays `(entry, exit, floor_hit)`.
    pub lens_rays: Vec<([f32; 3], [f32; 3], [f32; 3])>,
    /// Centroid of the refracted rays on the floor (real caustic focus).
    pub caustic_focus: [f32; 3],
}

impl ShowcaseState {
    pub fn new() -> Self {
        let spot_pos = [-2.2, 4.9, 20.0];
        let mut lens_rays = Vec::with_capacity(9);
        let mut targets = vec![SPHERE_CENTER];
        for i in 0..8 {
            let ang = i as f32 * std::f32::consts::TAU / 8.0;
            let ring_r = SPHERE_RADIUS * 0.62;
            targets.push([
                SPHERE_CENTER[0] + ring_r * ang.cos(),
                SPHERE_CENTER[1] + ring_r * 0.35 * ang.sin(),
                SPHERE_CENTER[2] + ring_r * 0.65 * ang.sin(),
            ]);
        }
        let mut focus_sum = [0.0f32; 3];
        for target in targets {
            let rd0 = normalize3([
                target[0] - spot_pos[0],
                target[1] - spot_pos[1],
                target[2] - spot_pos[2],
            ]);
            let Some(t_in) = intersect_sphere_t(spot_pos, rd0, SPHERE_CENTER, SPHERE_RADIUS, false)
            else {
                continue;
            };
            let entry = [
                spot_pos[0] + rd0[0] * t_in,
                spot_pos[1] + rd0[1] * t_in,
                spot_pos[2] + rd0[2] * t_in,
            ];
            let n_in = normalize3([
                entry[0] - SPHERE_CENTER[0],
                entry[1] - SPHERE_CENTER[1],
                entry[2] - SPHERE_CENTER[2],
            ]);
            let Some(rd1) = refract3(rd0, n_in, 1.0 / GLASS_IOR) else {
                continue;
            };
            let Some(t_out) = intersect_sphere_t(entry, rd1, SPHERE_CENTER, SPHERE_RADIUS, true)
            else {
                continue;
            };
            let exit = [
                entry[0] + rd1[0] * t_out,
                entry[1] + rd1[1] * t_out,
                entry[2] + rd1[2] * t_out,
            ];
            let n_out = normalize3([
                SPHERE_CENTER[0] - exit[0],
                SPHERE_CENTER[1] - exit[1],
                SPHERE_CENTER[2] - exit[2],
            ]);
            let Some(rd2) = refract3(rd1, n_out, GLASS_IOR) else {
                continue;
            };
            let end = if rd2[1] < -0.05 {
                let t_floor = ((0.04 - exit[1]) / rd2[1]).clamp(0.2, 16.0);
                [
                    exit[0] + rd2[0] * t_floor,
                    exit[1] + rd2[1] * t_floor,
                    exit[2] + rd2[2] * t_floor,
                ]
            } else {
                [exit[0] + rd2[0] * 3.8, exit[1] + rd2[1] * 3.8, exit[2] + rd2[2] * 3.8]
            };
            focus_sum[0] += end[0];
            focus_sum[1] += end[1];
            focus_sum[2] += end[2];
            lens_rays.push((entry, exit, end));
        }
        let n_rays = lens_rays.len().max(1) as f32;
        let caustic_focus = [focus_sum[0] / n_rays, 0.04, focus_sum[2] / n_rays];

        Self {
            overlay_on: false,
            time: 0.0,
            spot_pos,
            lens_rays,
            caustic_focus,
        }
    }

    pub fn toggle_overlay(&mut self) {
        self.overlay_on = !self.overlay_on;
    }

    pub fn set_overlay(&mut self, on: bool) {
        self.overlay_on = on;
    }

    pub fn step(&mut self, dt: f32) {
        self.time += dt;
    }

    /// Always warm, rich, readable gallery lighting with real field-driven
    /// directional/contact shadow contrast (lower flat ambient floor).
    pub fn room_mood(&self) -> (f32, f32, [f32; 3]) {
        (0.98, 4.10, [0.024, 0.022, 0.028])
    }

    /// Showcase field calibration: enables the one GI field's flux/relief/AO
    /// block (`holon_params.arch7`) at a balanced gain so dynamic aperture
    /// shadows read without washing out the warm hall.
    pub fn render_calibration() -> rheo_dzog_render::room::RenderCalibration {
        rheo_dzog_render::room::RenderCalibration {
            gi_display_gain: 0.085,
            ..rheo_dzog_render::room::RenderCalibration::default()
        }
    }

    /// Clean, self-explanatory physical overlays ONLY when **Space** is ON:
    /// 1. Snell refraction cone from the actual spotlight bulb -> emerald lens
    ///    -> floor caustic focus ring.
    /// 2. Live strain & tear needles anchored directly on the real cloth
    ///    `Shell` sample vertices (riding the wave, flaring amber/magenta on
    ///    real strain and torn links — zero fake animation).
    pub fn capsules(&self, cloth_samples: &[ClothFieldSample]) -> Vec<Capsule> {
        if !self.overlay_on {
            return Vec::new();
        }
        let mut out = Vec::with_capacity(50 + cloth_samples.len());
        let pulse = 0.88 + 0.12 * (self.time * 2.4).sin();

        // 1. Real spotlight -> emerald crystal lens -> floor caustic pool
        for &(entry, exit, floor_hit) in &self.lens_rays {
            out.push(Capsule::new(
                self.spot_pos,
                entry,
                0.006,
                [1.0, 0.82, 0.36],
                1.4 * pulse,
            ));
            out.push(Capsule::new(
                entry,
                exit,
                0.006,
                [0.24, 1.0, 0.78],
                1.7 * pulse,
            ));
            out.push(Capsule::new(
                exit,
                floor_hit,
                0.007,
                [0.14, 1.0, 0.56],
                1.8 * pulse,
            ));
        }
        let ring_segs = 16usize;
        let ring_r = 0.38 + 0.03 * (self.time * 2.4).sin();
        for i in 0..ring_segs {
            let a0 = i as f32 * std::f32::consts::TAU / ring_segs as f32;
            let a1 = (i + 1) as f32 * std::f32::consts::TAU / ring_segs as f32;
            out.push(Capsule::new(
                [
                    self.caustic_focus[0] + ring_r * a0.cos(),
                    0.04,
                    self.caustic_focus[2] + ring_r * a0.sin(),
                ],
                [
                    self.caustic_focus[0] + ring_r * a1.cos(),
                    0.04,
                    self.caustic_focus[2] + ring_r * a1.sin(),
                ],
                0.011,
                [0.18, 1.0, 0.62],
                2.0 * pulse,
            ));
        }

        // 2. Real cloth Shell field needles (displacement + strain + rip state)
        for sample in cloth_samples {
            let act = (sample.strain * 14.0 + sample.displacement * 1.4).clamp(0.0, 1.0);
            let len = if sample.failed {
                0.56
            } else {
                0.14 + 0.48 * act
            };
            let (col, rad, glow) = if sample.failed {
                ([1.0, 0.16, 0.52], 0.015, 2.8)
            } else if act > 0.35 {
                let k = ((act - 0.35) / 0.65).clamp(0.0, 1.0);
                ([1.0, 0.78 - 0.50 * k, 0.22 + 0.50 * k], 0.012, 1.9 + 0.7 * k)
            } else {
                ([0.22, 0.88, 1.0], 0.009, 1.35)
            };
            let p = sample.position;
            out.push(Capsule::new(
                [p[0], p[1], p[2] - 0.03],
                [p[0], p[1], p[2] - 0.03 - len],
                rad,
                col,
                glow,
            ));
        }

        out
    }

    /// Gentle, tight-radius emerald glow right at the caustic floor focus when
    /// overlays are ON (no murky fog wash anywhere in the room).
    pub fn lights(&self) -> Vec<RoomLight> {
        if !self.overlay_on {
            return Vec::new();
        }
        vec![RoomLight {
            position: [self.caustic_focus[0], 0.32, self.caustic_focus[2]],
            color: [0.16, 1.0, 0.60],
            intensity: 3.2,
            radius: 0.26,
            shadows: false,
            caustics: false,
            room: 0,
            ..Default::default()
        }]
    }
}

impl Default for ShowcaseState {
    fn default() -> Self {
        Self::new()
    }
}

/// Draw a sleek translucent HUD badge with crisp anti-aliased typography.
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
    let font_data = {
        static FONT: OnceLock<Option<Vec<u8>>> = OnceLock::new();
        FONT.get_or_init(|| std::fs::read("/usr/share/fonts/TTF/DejaVuSans.ttf").ok())
    };
    let Some(data) = font_data.as_deref() else {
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

/// Build the sleek minimal HUD for the pure room-native optics & matter demo.
pub fn hud_screen_layers(
    overlay_on: bool,
    fps: Option<(f64, f64)>,
) -> Result<Vec<PresentationRecord>, String> {
    hud_screen_layers_with_unfold(overlay_on, fps, None)
}

/// Build the minimal HUD with optional live `Enfolded ⇄ Unfolded` telemetry.
pub fn hud_screen_layers_with_unfold(
    overlay_on: bool,
    fps: Option<(f64, f64)>,
    unfold: Option<(usize, u64)>,
) -> Result<Vec<PresentationRecord>, String> {
    let prov = ProvenanceRecord::new(Origin::Observed, ProducerRelation::ObserverViewport, 0);
    let form = presentation_form_placeholder(prov, 0, 0.0)?;
    let (title_text, accent, top_w, top_x1) = if overlay_on {
        (
            "DZOG  ·  Optics & Cloth Strain  [ON]",
            [40u8, 232, 184],
            344u32,
            0.290,
        )
    } else {
        ("DZOG  ·  Field Optics & Matter", [242u8, 178, 72], 290u32, 0.246)
    };
    let top_rgba = draw_hud_strip(top_w, 36, title_text, 14.5, [242, 248, 255], accent, true);
    let top = PresentationRecord::screen(
        [0.018, 0.022, top_x1, 0.070],
        top_w,
        36,
        top_rgba,
        0.95,
        CompositionRelation::Blend,
        prov,
        form.clone(),
    )?;

    let prompt_text = if overlay_on {
        "SPACE  Hide Field Lines   ·   Click / F  Arrow   ·   E / RMB  Cannon   ·   T  Door   ·   R  Reset"
    } else {
        "SPACE  Lens Rays & Cloth Strain   ·   Click / F  Arrow   ·   E / RMB  Cannon   ·   T  Door   ·   R  Reset"
    };
    let bot_w = 760u32;
    let bot_rgba = draw_hud_strip(
        bot_w,
        30,
        prompt_text,
        12.5,
        if overlay_on { [186, 250, 232] } else { [252, 228, 178] },
        accent,
        false,
    );
    let bottom = PresentationRecord::screen(
        [0.18, 0.930, 0.82, 0.972],
        bot_w,
        30,
        bot_rgba,
        0.92,
        CompositionRelation::Blend,
        prov,
        form.clone(),
    )?;

    let mut layers = vec![top, bottom];
    if let Some((fps_val, ms_val)) = fps {
        let fps_text = format!("{fps_val:4.1} FPS  ·  {ms_val:4.1} ms");
        let fps_accent = if fps_val >= 30.0 {
            [40u8, 232, 150]
        } else if fps_val >= 15.0 {
            [245u8, 190, 60]
        } else {
            [255u8, 95, 85]
        };
        let fps_rgba = draw_hud_strip(200, 36, &fps_text, 14.5, [245, 250, 255], fps_accent, true);
        layers.push(PresentationRecord::screen(
            [0.825, 0.022, 0.982, 0.070],
            200,
            36,
            fps_rgba,
            0.95,
            CompositionRelation::Blend,
            prov,
            form.clone(),
        )?);
    }
    if let Some((unfolded, refolds)) = unfold {
        let state_text = format!("UNFOLDED {unfolded}  ·  REFOLDS {refolds}");
        let state_accent = if unfolded > 0 {
            [40u8, 232, 184]
        } else {
            [242u8, 178, 72]
        };
        let state_y0 = if fps.is_some() { 0.078 } else { 0.022 };
        let state_y1 = state_y0 + 0.042;
        let state_rgba = draw_hud_strip(
            232,
            30,
            &state_text,
            12.0,
            if unfolded > 0 {
                [198, 255, 236]
            } else {
                [240, 232, 212]
            },
            state_accent,
            true,
        );
        layers.push(PresentationRecord::screen(
            [0.800, state_y0, 0.982, state_y1],
            232,
            30,
            state_rgba,
            0.93,
            CompositionRelation::Blend,
            prov,
            form,
        )?);
    }
    Ok(layers)
}

/// Cinematic lower-third HUD for the recorded Phase 2 showcase video:
/// stable title, live Enfolded/Unfolded state, optional optics tag, and beat
/// captions instead of interactive control hints. Strips are rasterized at
/// native video resolution for crisp text at 1080p.
pub fn video_screen_layers(
    overlay_on: bool,
    unfold: Option<(usize, u64)>,
    beat: Option<(usize, &str, &str, [u8; 3])>,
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
                 accent_bar: bool,
                 alpha: f32| {
        let pw = (((rect[2] - rect[0]) * width as f32).round().max(1.0)) as u32;
        let ph = (((rect[3] - rect[1]) * height as f32).round().max(1.0)) as u32;
        let rgba = draw_hud_strip(pw, ph, text, font * scale, text_rgb, accent, accent_bar);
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
        [0.018, 0.022, 0.378, 0.073],
        "DZOG  ·  ONE FIELD  ·  IMPLICATE DESTRUCTION",
        14.0,
        [242, 248, 255],
        [242, 178, 72],
        true,
        0.95,
    )?);
    if overlay_on {
        layers.push(strip(
            [0.018, 0.080, 0.190, 0.120],
            "OPTICS  ·  CLOTH STRAIN  ON",
            11.5,
            [198, 255, 236],
            [40, 232, 184],
            true,
            0.92,
        )?);
    }
    if let Some((unfolded, refolds)) = unfold {
        let state_text = format!("UNFOLDED {unfolded}  ·  REFOLDS {refolds}");
        let state_accent = if unfolded > 0 {
            [40u8, 232, 184]
        } else {
            [242u8, 178, 72]
        };
        layers.push(strip(
            [0.796, 0.022, 0.982, 0.065],
            &state_text,
            12.0,
            if unfolded > 0 {
                [198, 255, 236]
            } else {
                [240, 232, 212]
            },
            state_accent,
            true,
            0.93,
        )?);
    }
    if let Some((index, title, subtitle, accent)) = beat {
        let title_text = format!("{index:02}  ·  {title}");
        layers.push(strip(
            [0.018, 0.800, 0.430, 0.855],
            &title_text,
            17.0,
            [245, 250, 255],
            accent,
            true,
            0.94,
        )?);
        layers.push(strip(
            [0.018, 0.862, 0.400, 0.904],
            subtitle,
            12.5,
            [206, 224, 230],
            accent,
            true,
            0.90,
        )?);
    }
    Ok(layers)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn showcase_traces_real_snell_lens_caustic_rays() {
        let state = ShowcaseState::new();
        assert_eq!(state.lens_rays.len(), 9);
        for &(entry, exit, floor_hit) in &state.lens_rays {
            assert!(exit[1] < entry[1], "ray descends inside glass lens");
            assert!(floor_hit[1] <= 0.1, "refracted ray lands on floor caustic pool");
        }
    }

    #[test]
    fn showcase_off_leaves_room_clean_and_on_shows_only_lens_and_cloth() {
        let mut state = ShowcaseState::new();
        assert!(state.capsules(&[]).is_empty());
        assert!(state.lights().is_empty());
        state.toggle_overlay();
        assert!(state.overlay_on);
        assert_eq!(state.lights().len(), 1);
        let samples = vec![
            ClothFieldSample {
                position: [2.0, 2.5, 19.2],
                displacement: 0.0,
                strain: 0.0,
                failed: false,
            },
            ClothFieldSample {
                position: [2.7, 2.5, 19.6],
                displacement: 0.4,
                strain: 0.08,
                failed: true,
            },
        ];
        // 9*3 lens rays + 16 ring segments + 2 real cloth samples = 45 capsules
        assert_eq!(state.capsules(&samples).len(), 45);
        assert_eq!(hud_screen_layers(false, None).unwrap().len(), 2);
        assert_eq!(hud_screen_layers(true, None).unwrap().len(), 2);
    }
}
