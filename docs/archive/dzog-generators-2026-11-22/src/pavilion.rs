//! The park pavilion family, fitted by Evidence-Constrained Relational
//! Synthesis (see `ecrs`). Every geometric knob below is read from the
//! committed film-run evidence record; the hypothesized near bays are the only
//! invented placements and are labelled as such.
//!
//! The reference is a covered concrete walk between tan lap-siding buildings:
//! massive pale posts with iron bands, benches in the planting strips, the
//! H. D. Thoreau sign beam, bare bulbs, and a bright opening to the lake.
//!
//! Sections, not props: every surface is a distinction on the one support.

use std::path::Path;
use std::time::Instant;

use rheo_dzog_render::material::{MaterialForm, MaterialSection};
use rheo_dzog_render::room::{
    Capsule, Panel, PhysicalMaterial, RoomCamera, RoomLight, RoomOptions, RoomScene, Sky, Sphere,
};

use crate::ecrs::{self, Family};
use crate::image::Target;
use crate::render::Oracle;

const WIDTH: u32 = 960;
const HEIGHT: u32 = 540;
const TUNE_WIDTH: u32 = 480;
const TUNE_HEIGHT: u32 = 270;

/// The measured family plus the two placements the footage underdetermines.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PavilionParams {
    /// Interior colonnade half-span: SfM posts at x = -1.40 (fit) and
    /// +1.43 / -1.29 (hold-out).
    pub post_half_span: f32,
    /// Entrance corner posts: inferred from the frame framing and the wall
    /// plane. The entrance posts are not reconstructed (too close/at the edge).
    pub entrance_half_span: f32,
    pub post_radius: f32,
    pub wall_offset: f32,
    pub wall_height: f32,
    pub roof_height: f32,
    pub path_width: f32,
    pub bench_top: f32,
    pub camera_height: f32,
    pub yaw_deg: f32,
    pub pitch_deg: f32,
    pub fov_deg: f32,
    /// Appearance gains around the measured albedo. These are not geometry;
    /// they absorb the renderer's lighting response, bounded by the observed
    /// surface tones.
    pub exposure: f32,
    pub siding_gain: f32,
    pub post_gain: f32,
    pub path_gain: f32,
}

impl PavilionParams {
    pub fn measured() -> Self {
        let family = Family::measured();
        Self {
            post_half_span: family.post_half_span,
            entrance_half_span: 2.0,
            post_radius: family.post_radius,
            wall_offset: family.wall_offset,
            wall_height: family.wall_height,
            roof_height: family.roof_height,
            path_width: family.path_width,
            bench_top: family.bench_top,
            camera_height: family.camera_height,
            yaw_deg: family.yaw_deg,
            pitch_deg: family.pitch_deg,
            fov_deg: family.fov_deg,
            exposure: 0.62,
            siding_gain: 1.0,
            post_gain: 1.0,
            path_gain: 1.0,
        }
    }

    pub fn get(&self, name: &str) -> f32 {
        match name {
            "fov_deg" => self.fov_deg,
            "yaw_deg" => self.yaw_deg,
            "pitch_deg" => self.pitch_deg,
            "camera_height" => self.camera_height,
            "post_half_span" => self.post_half_span,
            "wall_offset" => self.wall_offset,
            "roof_height" => self.roof_height,
            "path_width" => self.path_width,
            "exposure" => self.exposure,
            "siding_gain" => self.siding_gain,
            "post_gain" => self.post_gain,
            "path_gain" => self.path_gain,
            _ => 0.0,
        }
    }

    pub fn set(&mut self, name: &str, value: f32) {
        match name {
            "fov_deg" => self.fov_deg = value,
            "yaw_deg" => self.yaw_deg = value,
            "pitch_deg" => self.pitch_deg = value,
            "camera_height" => self.camera_height = value,
            "post_half_span" => self.post_half_span = value,
            "wall_offset" => self.wall_offset = value,
            "roof_height" => {
                self.roof_height = value;
                self.wall_height = value;
            }
            "path_width" => self.path_width = value,
            "exposure" => self.exposure = value,
            "siding_gain" => self.siding_gain = value,
            "post_gain" => self.post_gain = value,
            "path_gain" => self.path_gain = value,
            _ => {}
        }
    }

    pub fn describe(&self) -> String {
        format!(
            "fov={:.2} yaw={:.2} pitch={:.2} camera_height={:.3} post_half_span={:.3} entrance_half_span={:.3} post_radius={:.3} wall_offset={:.3} roof_height={:.3} path_width={:.3} exposure={:.3} siding_gain={:.3} post_gain={:.3} path_gain={:.3}",
            self.fov_deg,
            self.yaw_deg,
            self.pitch_deg,
            self.camera_height,
            self.post_half_span,
            self.entrance_half_span,
            self.post_radius,
            self.wall_offset,
            self.roof_height,
            self.path_width,
            self.exposure,
            self.siding_gain,
            self.post_gain,
            self.path_gain
        )
    }
}

fn material(albedo: [f32; 3], roughness: f32, form: MaterialForm) -> MaterialSection {
    MaterialSection {
        albedo,
        pattern: 2,
        pattern_scale: 0.0,
        roughness,
        form,
        ..MaterialSection::default()
    }
}

fn plain(albedo: [f32; 3], roughness: f32, metallic: f32) -> MaterialSection {
    MaterialSection {
        albedo,
        pattern: 2,
        pattern_scale: 0.0,
        roughness,
        metallic,
        ..MaterialSection::default()
    }
}

fn emissive(albedo: [f32; 3], emission: f32) -> MaterialSection {
    MaterialSection {
        albedo,
        pattern: 2,
        pattern_scale: 0.0,
        roughness: 0.5,
        emission,
        ..MaterialSection::default()
    }
}

fn wood(albedo: [f32; 3], roughness: f32, scale: f32) -> MaterialSection {
    material(
        albedo,
        roughness,
        MaterialForm {
            kind: MaterialForm::WOOD,
            depth: 0.45,
            scale,
            anisotropy: 0.30,
        },
    )
}

fn foliage(albedo: [f32; 3], scale: f32) -> MaterialSection {
    material(
        albedo,
        0.94,
        MaterialForm {
            kind: MaterialForm::WEAVE,
            depth: 0.40,
            scale,
            anisotropy: 0.0,
        },
    )
}

/// A block letter drawn from rectangular sections, so signage stays geometry.
fn letter(
    panels: &mut Vec<Panel>,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    bars: &[(f32, f32, f32, f32)],
    material: MaterialSection,
) {
    for (dx, dy, dw, dh) in bars {
        panels.push(Panel {
            min: [x + dx * width, y + dy * height, 1.852],
            max: [x + (dx + dw) * width, y + (dy + dh) * height, 1.872],
            material,
        });
    }
}

pub fn build() -> RoomScene {
    build_with(&PavilionParams::measured())
}

pub fn build_with(params: &PavilionParams) -> RoomScene {
    let z0 = -2.0f32;
    let z1 = 27.0f32;
    let x0 = -9.0f32;
    let x1 = 9.0f32;
    let roof = params.roof_height;
    let wall = params.wall_height;
    let half_path = params.path_width * 0.5;
    let wall_x = params.wall_offset;
    let post_x = params.post_half_span;
    let outer_x = params.entrance_half_span;
    let post_r = params.post_radius;
    let path_gain = params.path_gain;

    let concrete = || {
        plain(
            [0.175 * path_gain, 0.175 * path_gain, 0.162 * path_gain],
            0.95,
            0.0,
        )
    };
    let path = || {
        plain(
            [0.205 * path_gain, 0.205 * path_gain, 0.190 * path_gain],
            0.94,
            0.0,
        )
    };
    let mulch = || plain([0.115, 0.090, 0.065], 0.97, 0.0);
    let siding = || plain([0.150, 0.122, 0.088], 0.95, 0.0);
    let trim = || plain([0.105, 0.086, 0.062], 0.94, 0.0);
    let post = || {
        material(
            [
                0.190 * params.post_gain,
                0.184 * params.post_gain,
                0.166 * params.post_gain,
            ],
            0.98,
            MaterialForm {
                kind: MaterialForm::WOOD,
                depth: 0.75,
                scale: 3.0,
                anisotropy: 0.45,
            },
        )
    };
    let beam = || wood([0.20, 0.145, 0.10], 0.93, 4.0);
    let roof_mat = || plain([0.045, 0.042, 0.038], 0.90, 0.0);
    let band = || plain([0.035, 0.035, 0.040], 0.40, 0.80);
    let bench = || plain([0.235, 0.145, 0.065], 0.92, 0.0);
    let glass = || plain([0.045, 0.065, 0.080], 0.10, 0.50);
    let lake = || plain([0.42, 0.47, 0.47], 0.22, 0.08);

    let mut panels = Vec::new();
    let mut capsules = Vec::new();
    let mut spheres = Vec::new();

    // Ground, the concrete walk, and the planting strips between the path and
    // the buildings. The strips are where the benches and ferns live.
    panels.push(Panel {
        min: [x0, -0.12, z0],
        max: [x1, 0.0, z1],
        material: concrete(),
    });
    panels.push(Panel {
        min: [-half_path, 0.001, z0],
        max: [half_path, 0.024, 26.0],
        material: path(),
    });
    for side in [-1.0f32, 1.0] {
        panels.push(Panel {
            min: [(side * half_path).min(side * wall_x), 0.001, 1.5],
            max: [(side * half_path).max(side * wall_x), 0.035, 13.3],
            material: mulch(),
        });
    }
    for index in 0..11 {
        let z = 1.0 + index as f32 * 2.3;
        panels.push(Panel {
            min: [-half_path, 0.025, z],
            max: [half_path, 0.029, z + 0.018],
            material: plain([0.40, 0.40, 0.38], 0.92, 0.0),
        });
    }

    // Tan lap-siding walls, full height to the roof, with a dark base course
    // and horizontal board lines. The left wall carries a window to the
    // courtyard meeting room seen in the held-out 10 s view; its content is
    // Hypothesized, not part of the measured walk family.
    let window_z0 = 5.4f32;
    let window_z1 = 8.0f32;
    let window_y0 = 0.65f32;
    let window_y1 = 2.35f32;
    let siding_color = [
        0.150 * params.siding_gain,
        0.121 * params.siding_gain,
        0.088 * params.siding_gain,
    ];
    for side in [-1.0f32, 1.0] {
        let inner = side * wall_x;
        let outer = side * (wall_x + 0.18);
        let base =
            |min: [f32; 3], max: [f32; 3], material: MaterialSection| Panel { min, max, material };
        let board = |y: f32, z0: f32, z1: f32| Panel {
            min: [(inner - side * 0.035), y, z0],
            max: [(inner - side * 0.004), y + 0.196, z1],
            material: plain(siding_color, 0.95, 0.0),
        };
        if side < 0.0 {
            // Recessed base and dark course run past the window.
            panels.push(base(
                [inner.min(outer), 0.0, 2.4],
                [inner.max(outer), window_y0, 13.3],
                plain([0.075, 0.062, 0.045], 0.96, 0.0),
            ));
            panels.push(base(
                [(inner - side * 0.045), 0.0, 2.4],
                [(inner + side * 0.006), 0.14, 13.3],
                trim(),
            ));
            panels.push(base(
                [inner.min(outer), window_y1, 2.4],
                [inner.max(outer), wall, 13.3],
                plain([0.075, 0.062, 0.045], 0.96, 0.0),
            ));
            // Piers either side of the opening.
            panels.push(base(
                [inner.min(outer), window_y0, 2.4],
                [inner.max(outer), window_y1, window_z0],
                plain([0.075, 0.062, 0.045], 0.96, 0.0),
            ));
            panels.push(base(
                [inner.min(outer), window_y0, window_z1],
                [inner.max(outer), window_y1, 13.3],
                plain([0.075, 0.062, 0.045], 0.96, 0.0),
            ));
            // The opening is left open so the courtyard reads directly.
            for row in 0..13 {
                let y = 0.26 + row as f32 * 0.222;
                let top = y + 0.196;
                if top < window_y0 || y > window_y1 {
                    panels.push(board(y, 2.4, 13.3));
                } else {
                    panels.push(board(y, 2.4, window_z0));
                    panels.push(board(y, window_z1, 13.3));
                }
            }
            // Mullions and sill.
            panels.push(base(
                [inner - side * 0.05, window_y0 - 0.04, window_z0],
                [inner + side * 0.02, window_y0, window_z1],
                trim(),
            ));
            panels.push(base(
                [inner - side * 0.05, window_y1, window_z0],
                [inner + side * 0.02, window_y1 + 0.05, window_z1],
                trim(),
            ));
            for z in [6.25f32, 7.15] {
                panels.push(base(
                    [inner - side * 0.04, window_y0, z],
                    [inner + side * 0.01, window_y1, z + 0.05],
                    trim(),
                ));
            }
        } else {
            panels.push(base(
                [inner.min(outer), 0.0, 2.4],
                [inner.max(outer), wall, 13.3],
                plain([0.075, 0.062, 0.045], 0.96, 0.0),
            ));
            panels.push(base(
                [(inner - side * 0.045), 0.0, 2.4],
                [(inner + side * 0.006), 0.14, 13.3],
                trim(),
            ));
            for row in 0..13 {
                let y = 0.26 + row as f32 * 0.222;
                panels.push(board(y, 2.4, 13.3));
            }
        }
    }

    // The courtyard behind the left window: brick paving, a tan meeting-room
    // facade with glass door and window, a red maple and low planting. This is
    // the held-out 10 s content, labelled Hypothesized.
    panels.push(Panel {
        min: [-4.8, 0.0, 4.6],
        max: [-2.0, 0.025, 8.8],
        material: plain([0.30, 0.19, 0.14], 0.95, 0.0),
    });
    panels.push(Panel {
        min: [-5.0, 0.0, 4.4],
        max: [-4.6, 3.4, 9.0],
        material: siding(),
    });
    panels.push(Panel {
        min: [-5.1, 3.4, 4.2],
        max: [-4.5, 3.62, 9.2],
        material: roof_mat(),
    });
    panels.push(Panel {
        min: [-4.60, 0.0, 6.1],
        max: [-4.54, 2.25, 7.3],
        material: glass(),
    });
    panels.push(Panel {
        min: [-4.60, 1.2, 4.9],
        max: [-4.54, 2.1, 5.8],
        material: glass(),
    });
    capsules.push(Capsule {
        a: [-3.55, 0.0, 7.65],
        b: [-3.55, 1.45, 7.65],
        radius: 0.08,
        material: beam(),
    });
    for k in 0..4 {
        spheres.push(Sphere {
            center: [
                -3.55 + 0.30 * (k as f32 - 1.5),
                1.78 + 0.12 * (k % 2) as f32,
                7.65,
            ],
            radius: 0.55,
            material: PhysicalMaterial {
                albedo: [0.32, 0.10, 0.045],
                roughness: 0.95,
                ..Default::default()
            },
            surface: None,
        });
    }
    for (index, z) in [5.2f32, 5.9, 6.6].into_iter().enumerate() {
        for k in 0..3 {
            spheres.push(Sphere {
                center: [
                    -2.35 - 0.14 * k as f32,
                    0.14 + 0.03 * (index % 2) as f32,
                    z + 0.18 * k as f32,
                ],
                radius: 0.17,
                material: PhysicalMaterial {
                    albedo: [0.11, 0.17, 0.05],
                    roughness: 0.96,
                    ..Default::default()
                },
                surface: None,
            });
        }
    }

    // The entrance corner posts frame the first frame; the interior colonnade
    // carries the covered walk. Six pairs in all.
    let mut post_z = vec![4.8f32, 7.6, 10.4];
    for z in [2.0f32, 13.2] {
        for side in [-1.0f32, 1.0] {
            capsules.push(Capsule {
                a: [side * outer_x, 0.0, z],
                b: [side * outer_x, roof, z],
                radius: post_r + 0.02,
                material: post(),
            });
        }
    }
    post_z.extend([13.2]);
    for z in &post_z {
        for side in [-1.0f32, 1.0] {
            let variance = 0.94 + 0.06 * ((*z * 3.0) as i32 % 3) as f32;
            capsules.push(Capsule {
                a: [side * post_x, 0.0, *z],
                b: [side * post_x, roof, *z],
                radius: post_r * variance,
                material: post(),
            });
        }
    }
    // Vertical season cracks: thin dark sections on the post surface.
    for (x, z) in [(outer_x, 2.0f32), (-outer_x, 2.0)]
        .into_iter()
        .chain(post_z.iter().flat_map(|z| [(post_x, *z), (-post_x, *z)]))
    {
        for (index, angle) in [0.3f32, 2.1, 4.4].into_iter().enumerate() {
            let r = post_r * 0.99;
            let dx = angle.cos() * r;
            let dz = angle.sin() * r;
            capsules.push(Capsule {
                a: [x + dx, 0.15 + 0.25 * (index % 2) as f32, z + dz],
                b: [x + dx, 2.85, z + dz],
                radius: 0.012,
                material: plain([0.10, 0.09, 0.075], 0.98, 0.0),
            });
        }
    }
    // Iron bands on every post.
    for (x, z) in [(outer_x, 2.0f32), (-outer_x, 2.0)]
        .into_iter()
        .chain(post_z.iter().flat_map(|z| [(post_x, *z), (-post_x, *z)]))
    {
        for y in [0.55f32, 1.65] {
            capsules.push(Capsule {
                a: [x, y, z],
                b: [x, y + 0.055, z],
                radius: post_r + 0.035,
                material: band(),
            });
        }
    }

    // Roof slab, dark underside, cross beams, and the entrance sign beam.
    panels.push(Panel {
        min: [-outer_x - 0.15, roof, 1.95],
        max: [outer_x + 0.15, roof + 0.18, 13.6],
        material: roof_mat(),
    });
    panels.push(Panel {
        min: [-outer_x - 0.15, roof - 0.03, 1.95],
        max: [outer_x + 0.15, roof, 13.6],
        material: plain([0.055, 0.048, 0.040], 0.94, 0.0),
    });
    for z in [2.0f32, 4.8, 7.6, 10.4, 13.2] {
        panels.push(Panel {
            min: [-outer_x - 0.08, roof - 0.20, z - 0.07],
            max: [outer_x + 0.08, roof - 0.02, z + 0.07],
            material: beam(),
        });
    }
    // The H. D. Thoreau sign beam across the entrance.
    panels.push(Panel {
        min: [-outer_x - 0.10, roof - 0.40, 1.96],
        max: [outer_x + 0.10, roof - 0.30, 2.06],
        material: beam(),
    });
    // The sign is a vertical board facing the walk, not the beam underside:
    // a tan field with a dark recessed plaque (lettering is not a bitmap).
    panels.push(Panel {
        min: [-outer_x + 0.10, roof - 0.62, 1.88],
        max: [outer_x - 0.10, roof - 0.10, 1.93],
        material: plain([0.255, 0.195, 0.130], 0.93, 0.0),
    });
    panels.push(Panel {
        min: [-outer_x + 0.22, roof - 0.58, 1.87],
        max: [outer_x - 0.22, roof - 0.14, 1.885],
        material: plain([0.205, 0.155, 0.100], 0.94, 0.0),
    });
    let ink = plain([0.075, 0.058, 0.040], 0.90, 0.0);
    let glyph_w = 0.145f32;
    let glyph_h = 0.20f32;
    let gap = 0.050f32;
    let word = "THOREAU";
    let total = word.len() as f32 * glyph_w + (word.len() - 1) as f32 * gap;
    let y = roof - 0.50;
    for (index, glyph) in word.chars().enumerate() {
        let x = -total * 0.5 + index as f32 * (glyph_w + gap);
        let bars: &[(f32, f32, f32, f32)] = match glyph {
            'T' => &[(0.0, 0.84, 1.0, 0.16), (0.42, 0.0, 0.16, 0.86)],
            'H' => &[
                (0.0, 0.0, 0.16, 1.0),
                (0.84, 0.0, 0.16, 1.0),
                (0.0, 0.42, 1.0, 0.16),
            ],
            'O' => &[
                (0.0, 0.0, 1.0, 0.16),
                (0.0, 0.84, 1.0, 0.16),
                (0.0, 0.0, 0.16, 1.0),
                (0.84, 0.0, 0.16, 1.0),
            ],
            'R' => &[
                (0.0, 0.0, 0.16, 1.0),
                (0.0, 0.84, 0.80, 0.16),
                (0.70, 0.45, 0.14, 0.55),
                (0.0, 0.42, 0.80, 0.14),
                (0.50, 0.0, 0.16, 0.48),
            ],
            'E' => &[
                (0.0, 0.0, 0.16, 1.0),
                (0.0, 0.84, 0.92, 0.16),
                (0.0, 0.42, 0.82, 0.14),
                (0.0, 0.0, 0.92, 0.16),
            ],
            'A' => &[
                (0.0, 0.0, 0.16, 1.0),
                (0.84, 0.0, 0.16, 1.0),
                (0.0, 0.84, 1.0, 0.16),
                (0.0, 0.42, 1.0, 0.14),
            ],
            'U' => &[
                (0.0, 0.0, 0.16, 1.0),
                (0.84, 0.0, 0.16, 1.0),
                (0.0, 0.0, 1.0, 0.16),
            ],
            _ => &[],
        };
        letter(&mut panels, x, y, glyph_w, glyph_h, bars, ink);
    }

    // Bare bulbs on short drops, one per bay.
    for z in [2.9f32, 5.7, 8.5, 11.3] {
        capsules.push(Capsule {
            a: [0.0, roof - 0.05, z],
            b: [0.0, roof - 0.30, z],
            radius: 0.012,
            material: band(),
        });
        spheres.push(Sphere {
            center: [0.0, roof - 0.34, z],
            radius: 0.055,
            material: PhysicalMaterial {
                albedo: [1.0, 0.86, 0.62],
                emission: 6.0,
                roughness: 0.35,
                ..Default::default()
            },
            surface: None,
        });
    }

    // Slat benches against the walls, in the gaps between the interior posts.
    for side in [-1.0f32, 1.0] {
        for center in [3.4f32, 6.2, 9.0, 11.8] {
            let inner = side * (wall_x - 0.55);
            let outer = side * (wall_x - 0.06);
            for slat in 0..3 {
                let a = inner + side * 0.16 * slat as f32;
                panels.push(Panel {
                    min: [
                        a.min(a + side * 0.13),
                        params.bench_top - 0.025,
                        center - 1.0,
                    ],
                    max: [a.max(a + side * 0.13), params.bench_top, center + 1.0],
                    material: bench(),
                });
            }
            for slat in 0..3 {
                let y = params.bench_top + 0.12 + slat as f32 * 0.13;
                panels.push(Panel {
                    min: [
                        (outer - side * 0.02).min(outer + side * 0.02),
                        y,
                        center - 1.0,
                    ],
                    max: [
                        (outer - side * 0.02).max(outer + side * 0.02),
                        y + 0.09,
                        center + 1.0,
                    ],
                    material: bench(),
                });
            }
            for dz in [-0.75f32, 0.75] {
                panels.push(Panel {
                    min: [(inner).min(outer), 0.0, center + dz - 0.05],
                    max: [
                        (inner).max(outer),
                        params.bench_top - 0.02,
                        center + dz + 0.05,
                    ],
                    material: band(),
                });
            }
        }
    }

    // Ferns in the planting strips.
    for side in [-1.0f32, 1.0] {
        for (index, z) in [2.6f32, 5.4, 8.2, 11.0, 12.7].into_iter().enumerate() {
            panels.push(Panel {
                min: [
                    (side * (half_path + 0.10)).min(side * (wall_x - 0.12)),
                    0.0,
                    z - 0.55,
                ],
                max: [
                    (side * (half_path + 0.10)).max(side * (wall_x - 0.12)),
                    0.22 + 0.04 * (index % 3) as f32,
                    z + 0.55,
                ],
                material: foliage([0.105, 0.150, 0.045], 9.0),
            });
            for k in 0..2 {
                spheres.push(Sphere {
                    center: [
                        side * (half_path + 0.34) + 0.12 * (k as f32 - 0.5),
                        0.20,
                        z + 0.25 * (k as f32 - 0.5),
                    ],
                    radius: 0.13,
                    material: PhysicalMaterial {
                        albedo: [0.115, 0.165, 0.050],
                        roughness: 0.96,
                        ..Default::default()
                    },
                    surface: None,
                });
            }
        }
    }
    // A red maple at the entrance's right, outside the covered bay.
    capsules.push(Capsule {
        a: [2.55, 0.0, 2.30],
        b: [2.55, 1.55, 2.30],
        radius: 0.08,
        material: beam(),
    });
    for k in 0..3 {
        spheres.push(Sphere {
            center: [
                2.55 + 0.32 * (k as f32 - 1.0),
                1.72 + 0.12 * (k % 2) as f32,
                2.30,
            ],
            radius: 0.55,
            material: PhysicalMaterial {
                albedo: [0.34, 0.11, 0.050],
                roughness: 0.95,
                ..Default::default()
            },
            surface: None,
        });
    }

    // The right-hand shingled building beyond the wall: tan siding, a dark
    // window band, and a stepped roof that reads as the gable in frame 2.
    panels.push(Panel {
        min: [3.10, 0.0, -0.8],
        max: [8.2, 4.6, 6.4],
        material: siding(),
    });
    panels.push(Panel {
        min: [3.04, 1.10, 0.2],
        max: [3.12, 2.35, 5.8],
        material: glass(),
    });
    for step in 0..5 {
        let inset = step as f32 * 0.42;
        panels.push(Panel {
            min: [2.92 + inset, 4.60 + step as f32 * 0.22, -1.0 + inset],
            max: [8.4 - inset, 4.82 + step as f32 * 0.22, 6.6 - inset],
            material: roof_mat(),
        });
    }
    // The shingled building beyond the right wall, high enough to break the
    // roof line in the mid-distance (frame 2, far right).
    panels.push(Panel {
        min: [2.45, 0.0, 8.2],
        max: [6.8, 4.7, 13.8],
        material: siding(),
    });
    for step in 0..4 {
        let inset = step as f32 * 0.35;
        panels.push(Panel {
            min: [2.30 + inset, 4.70 + step as f32 * 0.25, 8.0 + inset],
            max: [7.0 - inset, 4.95 + step as f32 * 0.25, 14.0 - inset],
            material: roof_mat(),
        });
    }
    // A low tan outbuilding on the left, mostly screened by planting.
    panels.push(Panel {
        min: [-8.0, 0.0, -0.8],
        max: [-3.1, 3.5, 3.2],
        material: siding(),
    });
    panels.push(Panel {
        min: [-8.2, 3.5, -1.0],
        max: [-2.9, 3.75, 3.4],
        material: roof_mat(),
    });
    for (index, x) in [-7.0f32, -5.2, -3.6].into_iter().enumerate() {
        spheres.push(Sphere {
            center: [x, 2.6 + 0.2 * (index % 2) as f32, 4.0],
            radius: 1.15,
            material: PhysicalMaterial {
                albedo: if index % 2 == 0 {
                    [0.28, 0.13, 0.05]
                } else {
                    [0.20, 0.22, 0.07]
                },
                roughness: 0.95,
                ..Default::default()
            },
            surface: None,
        });
    }

    // The open end: the covered walk stops, the path continues to the lake.
    // A short second shelter, then water, bank and tree line.
    for z in [15.6f32, 18.1] {
        for side in [-1.0f32, 1.0] {
            capsules.push(Capsule {
                a: [side * post_x, 0.0, z],
                b: [side * post_x, 2.85, z],
                radius: 0.17,
                material: post(),
            });
        }
    }
    panels.push(Panel {
        min: [-2.0, 2.85, 14.9],
        max: [2.0, 3.0, 18.8],
        material: roof_mat(),
    });
    panels.push(Panel {
        min: [1.62, 2.05, 19.4],
        max: [1.72, 2.35, 19.45],
        material: plain([0.10, 0.16, 0.38], 0.7, 0.0),
    });
    panels.push(Panel {
        min: [-8.0, 0.0, 25.7],
        max: [8.0, 0.95, 26.2],
        material: lake(),
    });

    panels.push(Panel {
        min: [-9.0, 0.95, 25.8],
        max: [9.0, 1.35, 26.3],
        material: plain([0.22, 0.20, 0.13], 0.95, 0.0),
    });
    for (index, x) in [-8.0f32, -5.5, -3.0, -0.5, 2.0, 4.5, 7.0]
        .into_iter()
        .enumerate()
    {
        panels.push(Panel {
            min: [x, 1.05, 24.9],
            max: [x + 2.0, 4.4 + 0.4 * (index % 3) as f32, 25.2],
            material: if index % 2 == 0 {
                plain([0.105, 0.085, 0.040], 0.96, 0.0)
            } else {
                plain([0.075, 0.095, 0.035], 0.96, 0.0)
            },
        });
    }
    // Bright overcast beyond the tree line.
    panels.push(Panel {
        min: [-9.0, 4.3, 25.3],
        max: [9.0, 9.0, 25.6],
        material: emissive([0.80, 0.82, 0.83], 0.55),
    });

    // Fallen leaves on the walk.
    for index in 0..34 {
        let h = index * 37 + 11;
        let edge = if h % 2 == 0 { -1.0f32 } else { 0.55 };
        let x = edge + ((h * 7) % 41) as f32 / 41.0 * 0.45;
        let z = 0.4 + ((h * 11) % 71) as f32 / 71.0 * 13.0;
        let sx = 0.030 + 0.040 * (h % 3) as f32;
        let sz = 0.022 + 0.030 * (h % 4) as f32;
        panels.push(Panel {
            min: [x, 0.030, z],
            max: [x + sx, 0.033, z + sz],
            material: if h % 3 == 0 {
                foliage([0.35, 0.14, 0.05], 8.0)
            } else {
                foliage([0.26, 0.20, 0.06], 8.0)
            },
        });
    }

    let lights = vec![
        RoomLight {
            position: [-1.2, 2.55, 2.6],
            color: [1.0, 0.88, 0.68],
            intensity: 0.55,
            radius: 0.22,
            direction: [0.0; 3],
            outer_cos: -1.0,
            inner_cos: -1.0,
            shadows: false,
            caustics: false,
            room: 0,
        },
        RoomLight {
            position: [0.0, 2.55, 5.7],
            color: [1.0, 0.88, 0.68],
            intensity: 0.55,
            radius: 0.22,
            direction: [0.0; 3],
            outer_cos: -1.0,
            inner_cos: -1.0,
            shadows: false,
            caustics: false,
            room: 0,
        },
        RoomLight {
            position: [0.0, 2.55, 8.5],
            color: [1.0, 0.88, 0.68],
            intensity: 0.55,
            radius: 0.22,
            direction: [0.0; 3],
            outer_cos: -1.0,
            inner_cos: -1.0,
            shadows: false,
            caustics: false,
            room: 0,
        },
        RoomLight {
            position: [0.0, 2.55, 11.3],
            color: [1.0, 0.88, 0.68],
            intensity: 0.55,
            radius: 0.22,
            direction: [0.0; 3],
            outer_cos: -1.0,
            inner_cos: -1.0,
            shadows: false,
            caustics: false,
            room: 0,
        },
        RoomLight {
            position: [-4.0, 6.0, 9.0],
            color: [0.90, 0.94, 1.0],
            intensity: 1.7,
            radius: 1.0,
            direction: [0.0; 3],
            outer_cos: -1.0,
            inner_cos: -1.0,
            shadows: false,
            caustics: false,
            room: 0,
        },
        RoomLight {
            position: [-3.4, 3.6, 7.0],
            color: [0.92, 0.94, 1.0],
            intensity: 3.0,
            radius: 1.0,
            direction: [0.0; 3],
            outer_cos: -1.0,
            inner_cos: -1.0,
            shadows: false,
            caustics: false,
            room: 0,
        },
        RoomLight {
            position: [4.0, 6.0, 9.0],
            color: [0.90, 0.94, 1.0],
            intensity: 1.7,
            radius: 1.0,
            direction: [0.0; 3],
            outer_cos: -1.0,
            inner_cos: -1.0,
            shadows: false,
            caustics: false,
            room: 0,
        },
    ];
    let sky = Sky {
        sun_direction: normalize([-0.10, 0.52, 0.85]),
        sun_color: [1.0, 0.95, 0.86],
        sun_intensity: 1.15,
        horizon_color: [0.69, 0.71, 0.73],
        zenith_color: [0.37, 0.47, 0.64],
        ground_color: [0.18, 0.17, 0.15],
        haze: 0.0014,
    };

    RoomScene {
        residual: None,
        observed: None,
        camera: RoomCamera {
            position: [0.0, params.camera_height, 0.0],
            yaw: params.yaw_deg.to_radians(),
            pitch: params.pitch_deg.to_radians(),
            fov_deg: params.fov_deg,
        },
        room_min: [x0, 0.0, z0],
        room_max: [x1, roof + 2.0, z1],
        lights,
        panels,
        optics: None,
        scatter: None,
        local_scatter: None,
        field_charts: Vec::new(),
        options: RoomOptions {
            fxaa: true,
            bloom: false,
            taa: false,
            caustics: false,
            volumetric: false,
            metal_reflections: true,
            relief_reflections: false,
            surface_relief: true,
            pixel_lights: 4,
            exposure: params.exposure,
            ..RoomOptions::default()
        },
        spheres,
        capsules,
        side_room: None,
        portal: None,
        sectors: vec![([x0, 0.0, z0], [x1, roof + 2.0, z1])],
        portals: Vec::new(),
        sky: Some(sky),
        terrain: None,
        page_snapshot: None,
    }
}

fn normalize(v: [f32; 3]) -> [f32; 3] {
    let length = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1.0e-4);
    [v[0] / length, v[1] / length, v[2] / length]
}

const TARGET_FRAME: &[u8] = include_bytes!("../evidence/film-run-frame-2.png");

fn target_rgba() -> Result<Vec<u8>, String> {
    let image = image::load_from_memory(TARGET_FRAME)
        .map_err(|error| format!("reference frame: {error}"))?
        .to_rgba8();
    let resized = image::imageops::resize(
        &image,
        TUNE_WIDTH,
        TUNE_HEIGHT,
        image::imageops::FilterType::Lanczos3,
    );
    Ok(resized.into_raw())
}

fn evaluate(
    oracle: &mut Oracle,
    params: &PavilionParams,
    reference: &[u8],
) -> Result<(f32, f64), String> {
    let scene = build_with(params);
    let pixels = oracle.render_scene(&scene, TUNE_WIDTH, TUNE_HEIGHT)?;
    let (iou, _) = ecrs::relation_iou(reference, &pixels, TUNE_WIDTH, TUNE_HEIGHT);
    let score = Target::from_rgba(reference, TUNE_WIDTH, TUNE_HEIGHT).score(
        &pixels,
        TUNE_WIDTH,
        TUNE_HEIGHT,
    );
    Ok((iou, score.total))
}

/// The generator-internal tuning loop. It proposes a measured parameter edit,
/// renders a preview, computes the relation residual, and accepts the move
/// only if the class agreement improves. Evidence bounds are hard limits.
pub fn tune(out: &Path) -> Result<(), String> {
    std::fs::create_dir_all(out).map_err(|error| format!("pavilion out: {error}"))?;
    let reference = target_rgba()?;
    let mut oracle = Oracle::new()?;
    let family = Family::measured();
    let mut bounds = family.bounds();
    bounds.extend([
        ("exposure", 0.45, 0.95),
        ("siding_gain", 0.55, 1.60),
        ("post_gain", 0.55, 1.60),
        ("path_gain", 0.55, 1.80),
    ]);
    let mut params = PavilionParams::measured();
    let started = Instant::now();
    let (mut best_iou, mut best_rgb) = evaluate(&mut oracle, &params, &reference)?;
    let initial = (best_iou, best_rgb);
    let mut evaluations = 1usize;
    let mut accepted = Vec::new();
    for pass in 0..2 {
        let shrink = 0.5f32.powi(pass);
        let mut moves = 0;
        for (name, low, high) in &bounds {
            let base = params.get(name);
            for sign in [-1.0f32, 1.0] {
                let span = (high - low).max(1.0e-4);
                let step = span * 0.25 * shrink;
                let candidate = (base + sign * step).clamp(*low, *high);
                if (candidate - base).abs() < 1.0e-4 {
                    continue;
                }
                let mut proposal = params;
                proposal.set(name, candidate);
                let (iou, rgb) = evaluate(&mut oracle, &proposal, &reference)?;
                evaluations += 1;
                let better =
                    iou > best_iou + 1.0e-4 || ((iou - best_iou).abs() <= 1.0e-4 && rgb < best_rgb);
                if better {
                    best_iou = iou;
                    best_rgb = rgb;
                    params = proposal;
                    moves += 1;
                    accepted.push(format!(
                        "pass {pass} {name}={candidate:.3} iou={iou:.4} rgb={rgb:.4}"
                    ));
                }
            }
        }
        if moves == 0 {
            break;
        }
    }
    let seconds = started.elapsed().as_secs_f32();
    let rate = evaluations as f32 / seconds.max(1.0e-3);
    let text = format!(
        "evidence {}\nwindow {}\nparams {}\ninitial iou {:.4} rgb {:.4}\nfitted iou {:.4} rgb {:.4}\nevaluations {evaluations} in {seconds:.2}s ({rate:.1}/s)\nmoves:\n{}\n",
        ecrs::evidence().source,
        ecrs::evidence().window,
        params.describe(),
        initial.0,
        initial.1,
        best_iou,
        best_rgb,
        accepted.join("\n")
    );
    std::fs::write(out.join("fitted.txt"), &text)
        .map_err(|error| format!("fitted params: {error}"))?;
    println!("{text}");
    // The fitted still at full quality.
    let scene = build_with(&params);
    let pixels = oracle.render_scene(&scene, WIDTH, HEIGHT)?;
    image::save_buffer(
        out.join("pavilion_fitted.png"),
        &pixels,
        WIDTH,
        HEIGHT,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("pavilion png: {error}"))?;
    println!(
        "pavilion fitted image {}/pavilion_fitted.png",
        out.display()
    );
    // The fitted walk uses exactly the fitted parameters, so the clip is the
    // gate's scene, not a second hand-tuned preview.
    let frames = std::path::PathBuf::from("/tmp/opencode/pavilion_fitted_frames");
    std::fs::create_dir_all(&frames).map_err(|error| format!("pavilion frames: {error}"))?;
    for index in 0..72 {
        let mut scene = build_with(&params);
        let t = index as f32 / 71.0;
        scene.camera.position[2] = t * 10.5;
        scene.camera.position[0] = 0.10 * (t * 2.4).sin();
        scene.camera.yaw += 0.02 * (t * 2.4).sin();
        let pixels = oracle.render_scene(&scene, WIDTH, HEIGHT)?;
        image::save_buffer(
            frames.join(format!("frame_{index:03}.png")),
            &pixels,
            WIDTH,
            HEIGHT,
            image::ColorType::Rgba8,
        )
        .map_err(|error| format!("pavilion frame: {error}"))?;
    }
    println!(
        "pavilion fitted frames {}/frame_000..071.png",
        frames.display()
    );
    Ok(())
}

/// Render one held-out SfM pose. This is the visual side of the E4 gate: the
/// walk family can pass on its surfaces while the building interiors remain
/// outside the family and therefore look wrong.
pub fn run_holdout(out: &Path, name: &str) -> Result<(), String> {
    std::fs::create_dir_all(out).map_err(|error| format!("pavilion out: {error}"))?;
    let evidence = ecrs::evidence();
    let pose = evidence
        .poses
        .iter()
        .find(|pose| pose.name == name)
        .ok_or_else(|| format!("no SfM pose named {name}"))?;
    if pose.split != "holdout" {
        return Err(format!(
            "{name} is in the {} split, not holdout",
            pose.split
        ));
    }
    let mut scene = build();
    scene.camera.position = pose.c;
    scene.camera.yaw = pose.yaw_deg.to_radians();
    scene.camera.pitch = pose.pitch_deg.to_radians();
    let mut oracle = Oracle::new()?;
    let pixels = oracle.render_scene(&scene, WIDTH, HEIGHT)?;
    let file = out.join("pavilion_holdout.png");
    image::save_buffer(&file, &pixels, WIDTH, HEIGHT, image::ColorType::Rgba8)
        .map_err(|error| format!("pavilion holdout: {error}"))?;
    println!(
        "pavilion holdout {name} camera {:?} yaw {:.1} pitch {:.1} -> {}",
        pose.c,
        pose.yaw_deg,
        pose.pitch_deg,
        file.display()
    );
    Ok(())
}

pub fn print_gate() {
    let gate = ecrs::holdout_gate();
    println!(
        "ecrs holdout ground {:.3} m (p90 {:.3}, n {}), posts x {:.3} m r {:.3} m, roof {}, wall {} => {}",
        gate.ground_median,
        gate.ground_p90,
        gate.ground_points,
        gate.post_x_error,
        gate.post_radius_error,
        gate.roof,
        gate.wall,
        if gate.passed { "PASS" } else { "FAIL" }
    );
    if let Some(right) = &gate.right_facade {
        println!("ecrs second family: {right}");
    }
    if let Some(left) = &gate.left_facade {
        println!("ecrs second family: {left}");
    }
    println!("ecrs per-relation residual:");
    for relation in ecrs::relation_residuals() {
        match relation.value {
            Some(value) => println!(
                "  {:14} {:7.3} {}  tol {:.2}  {}  ({})",
                relation.relation,
                value,
                relation.unit,
                relation.tolerance,
                relation.verdict,
                relation.provenance
            ),
            None => println!(
                "  {:14} Unknown  tol {:.2}  {}  ({})",
                relation.relation, relation.tolerance, relation.verdict, relation.provenance
            ),
        }
    }
}

pub fn run_still(out: &Path) -> Result<(), String> {
    std::fs::create_dir_all(out).map_err(|error| format!("pavilion out: {error}"))?;
    print_gate();
    let scene = build();
    let mut oracle = Oracle::new()?;
    let pixels = oracle.render_scene(&scene, WIDTH, HEIGHT)?;
    image::save_buffer(
        out.join("pavilion.png"),
        &pixels,
        WIDTH,
        HEIGHT,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("pavilion png: {error}"))?;
    println!("pavilion image {}/pavilion.png", out.display());
    Ok(())
}

pub fn run_demo(out: &Path) -> Result<(), String> {
    std::fs::create_dir_all(out).map_err(|error| format!("pavilion out: {error}"))?;
    run_still(out)?;
    // A short forward walk: the observer moves under the roof, so the
    // generated level proves it is a 3D place, not a still projection.
    let frames = std::path::PathBuf::from("/tmp/opencode/pavilion_frames");
    std::fs::create_dir_all(&frames).map_err(|error| format!("pavilion frames: {error}"))?;
    let mut oracle = Oracle::new()?;
    for index in 0..72 {
        let mut scene = build();
        let t = index as f32 / 71.0;
        scene.camera.position[2] = t * 10.5;
        scene.camera.position[0] = 0.10 * (t * 2.4).sin();
        scene.camera.yaw = scene.camera.yaw + 0.02 * (t * 2.4).sin();
        let pixels = oracle.render_scene(&scene, WIDTH, HEIGHT)?;
        image::save_buffer(
            frames.join(format!("frame_{index:03}.png")),
            &pixels,
            WIDTH,
            HEIGHT,
            image::ColorType::Rgba8,
        )
        .map_err(|error| format!("pavilion frame: {error}"))?;
    }
    println!("pavilion frames {}/frame_000..071.png", frames.display());
    Ok(())
}
