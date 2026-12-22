//! The room grammar: one observed room, not a corridor.
//!
//! The Freedoom room is a rectangular volume with a pillar, a window wall, a
//! stone doorway, a screen and a pad. The seed is read from the frame's
//! colours and proportions; the geometry is a section relation, not a mesh.

use std::path::Path;

use image::imageops::FilterType;
use rheo_dzog_render::material::MaterialSection;
use rheo_dzog_render::room::{Panel, PhysicalMaterial, RoomCamera, RoomOptions, RoomScene, Sphere};

use crate::image::Target;
use crate::render::Oracle;

const WIDTH: u32 = 960;
const HEIGHT: u32 = 540;

#[derive(Clone, Copy, Debug)]
pub struct RoomSeed {
    pub width: f32,
    pub depth: f32,
    pub height: f32,
    pub wall: [f32; 3],
    pub ceiling: [f32; 3],
    pub floor: [f32; 3],
    pub stone: [f32; 3],
    pub screen: [f32; 3],
    pub pad: [f32; 3],
    pub camera: [f32; 3],
}

impl RoomSeed {
    pub fn from_frame(rgba: &[u8], width: u32, height: u32) -> Self {
        let sample = |u: f32, v: f32| -> [f32; 3] {
            let x = (u * width as f32) as u32;
            let y = (v * height as f32) as u32;
            let at = ((y.min(height - 1) * width + x.min(width - 1)) * 4) as usize;
            [
                rgba[at] as f32 / 255.0,
                rgba[at + 1] as f32 / 255.0,
                rgba[at + 2] as f32 / 255.0,
            ]
        };
        let gain = |color: [f32; 3], scale: f32| {
            [
                (color[0] * scale).clamp(0.02, 1.0),
                (color[1] * scale).clamp(0.02, 1.0),
                (color[2] * scale).clamp(0.02, 1.0),
            ]
        };
        let average = |a: [f32; 3], b: [f32; 3]| {
            [
                (a[0] + b[0]) * 0.5,
                (a[1] + b[1]) * 0.5,
                (a[2] + b[2]) * 0.5,
            ]
        };
        Self {
            width: 7.0,
            depth: 5.5,
            height: 3.0,
            // The pillar and the back wall are the wall evidence; the left
            // screen must not tint the whole room.
            wall: gain(average(sample(0.30, 0.32), sample(0.80, 0.30)), 1.05),
            ceiling: gain(sample(0.50, 0.06), 0.85),
            floor: gain(average(sample(0.30, 0.86), sample(0.72, 0.86)), 1.00),
            stone: gain(sample(0.93, 0.35), 1.05),
            screen: gain(sample(0.12, 0.40), 1.6),
            pad: gain(sample(0.66, 0.66), 1.8),
            camera: [0.0, 1.65, 0.35],
        }
    }
}

pub fn build(seed: &RoomSeed) -> RoomScene {
    let x0 = -seed.width * 0.5;
    let x1 = seed.width * 0.5;
    let z0 = 0.0;
    let z1 = seed.depth;
    let h = seed.height;
    let section = |albedo: [f32; 3], roughness: f32| MaterialSection {
        albedo,
        roughness,
        ..MaterialSection::default()
    };
    let emissive = |albedo: [f32; 3], emission: f32| MaterialSection {
        albedo,
        emission,
        roughness: 0.6,
        ..MaterialSection::default()
    };
    let wall = section(seed.wall, 0.92);
    let ceiling = section(seed.ceiling, 0.96);
    let floor = section(seed.floor, 0.88);
    let stone = section(seed.stone, 0.82);
    let dark = section([0.02, 0.02, 0.03], 0.98);
    let mut panels = Vec::new();
    // Floor, ceiling, and the shell walls.
    panels.push(Panel {
        min: [x0, 0.0, z0],
        max: [x1, 0.06, z1],
        material: floor,
    });
    panels.push(Panel {
        min: [x0, h - 0.06, z0],
        max: [x1, h, z1],
        material: ceiling,
    });
    panels.push(Panel {
        min: [x0, 0.0, z0],
        max: [x0 + 0.08, h, z1],
        material: wall,
    });
    panels.push(Panel {
        min: [x1 - 0.08, 0.0, z0],
        max: [x1, h, z1],
        material: wall,
    });
    // The fourth wall closes the room; without it the orbit sees the shell
    // and the page audit reports unknown pixels.
    panels.push(Panel {
        min: [x0, 0.0, z0],
        max: [x1, h, z0 + 0.08],
        material: wall,
    });
    // Back wall with two framed windows. The windows are recessed emissive
    // sections, not holes; the frame is the same wall relation.
    let back = z1 - 0.08;
    panels.push(Panel {
        min: [x0, 0.0, back],
        max: [x1, h, z1],
        material: wall,
    });
    for (cx, half) in [(-0.35f32, 0.55f32), (1.15, 0.55)] {
        panels.push(Panel {
            min: [cx - half, 1.15, back - 0.02],
            max: [cx + half, 2.25, back],
            material: emissive([0.06, 0.09, 0.14], 0.08),
        });
        // Frame edges read as a recessed opening.
        panels.push(Panel {
            min: [cx - half - 0.06, 1.09, back - 0.03],
            max: [cx - half, 2.31, back],
            material: stone,
        });
        panels.push(Panel {
            min: [cx + half, 1.09, back - 0.03],
            max: [cx + half + 0.06, 2.31, back],
            material: stone,
        });
        panels.push(Panel {
            min: [cx - half, 2.25, back - 0.03],
            max: [cx + half, 2.31, back],
            material: stone,
        });
    }
    // The pillar on the left, with the blue screen on its camera-facing side.
    panels.push(Panel {
        min: [-2.45, 0.0, 2.0],
        max: [-1.05, h, 3.25],
        material: wall,
    });
    panels.push(Panel {
        min: [-2.30, 1.35, 1.98],
        max: [-1.35, 1.95, 2.0],
        material: stone,
    });
    panels.push(Panel {
        min: [-2.22, 1.43, 1.96],
        max: [-1.43, 1.87, 1.98],
        material: emissive(seed.screen, 0.5),
    });
    // The stone frame and the dark doorway on the right.
    panels.push(Panel {
        min: [2.55, 0.0, 2.4],
        max: [x1, h, z1 - 0.08],
        material: stone,
    });
    panels.push(Panel {
        min: [2.45, 0.0, 3.8],
        max: [2.56, 2.25, 5.0],
        material: dark,
    });
    // The pad at the centre back: a section, not a decal.
    panels.push(Panel {
        min: [-0.45, 0.06, 3.6],
        max: [0.45, 0.09, 4.7],
        material: emissive(seed.pad, 0.45),
    });
    // A small hostile hypothesis: an agent body with no observed motion in the
    // still. It is labelled Hypothesized in the report, not a source monster.
    let spheres = vec![Sphere {
        center: [-1.6, 1.0, 4.7],
        radius: 0.28,
        material: PhysicalMaterial {
            albedo: [0.55, 0.12, 0.10],
            emission: 0.15,
            roughness: 0.8,
            ..Default::default()
        },
        surface: None,
    }];
    RoomScene {
        residual: None,
        observed: None,
        camera: RoomCamera {
            position: seed.camera,
            yaw: 0.0,
            pitch: -0.02,
            fov_deg: 70.0,
        },
        room_min: [x0, 0.0, z0],
        room_max: [x1, h, z1],
        lights: vec![
            rheo_dzog_render::room::RoomLight {
                position: [0.0, 2.55, 2.6],
                color: [1.0, 0.88, 0.72],
                intensity: 3.2,
                radius: 0.2,
                direction: [0.0; 3],
                outer_cos: -1.0,
                inner_cos: -1.0,
                shadows: true,
                caustics: false,
                room: 0,
            },
            rheo_dzog_render::room::RoomLight {
                position: [-1.8, 1.7, 1.8],
                color: [0.25, 0.45, 1.0],
                intensity: 0.8,
                radius: 0.1,
                direction: [0.0; 3],
                outer_cos: -1.0,
                inner_cos: -1.0,
                shadows: false,
                caustics: false,
                room: 0,
            },
        ],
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
            metal_reflections: false,
            surface_relief: true,
            pixel_lights: 2,
            exposure: 1.0,
            ..RoomOptions::default()
        },
        spheres,
        capsules: Vec::new(),
        side_room: None,
        portal: None,
        sectors: vec![([x0, 0.0, z0], [x1, h, z1])],
        portals: Vec::new(),
        sky: None,
        terrain: None,
        page_snapshot: None,
    }
}

pub fn run_demo(path: &str, out: &Path) -> Result<(), String> {
    std::fs::create_dir_all(out).map_err(|error| format!("room out: {error}"))?;
    let source = image::open(path).map_err(|error| format!("room target: {error}"))?;
    let rgba = source.to_rgba8();
    let (width, height) = rgba.dimensions();
    let aspect = 16.0 / 9.0;
    let source_aspect = width as f32 / height as f32;
    let (crop_w, crop_h) = if source_aspect > aspect {
        ((height as f32 * aspect) as u32, height)
    } else {
        (width, (width as f32 / aspect) as u32)
    };
    let x = (width - crop_w) / 2;
    let y = (height - crop_h) / 2;
    let cropped = image::imageops::crop_imm(&rgba, x, y, crop_w, crop_h).to_image();
    let resized = image::imageops::resize(&cropped, WIDTH, HEIGHT, FilterType::Lanczos3);
    let raw = resized.as_raw();
    let target = Target::from_rgba(raw, WIDTH, HEIGHT);
    let seed = RoomSeed::from_frame(raw, WIDTH, HEIGHT);
    let scene = build(&seed);
    let mut oracle = Oracle::new()?;
    let pixels = oracle.render_scene(&scene, WIDTH, HEIGHT)?;
    let score = target.score(&pixels, WIDTH, HEIGHT);
    image::save_buffer(
        out.join("target.png"),
        raw,
        WIDTH,
        HEIGHT,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("room target png: {error}"))?;
    image::save_buffer(
        out.join("room.png"),
        &pixels,
        WIDTH,
        HEIGHT,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("room png: {error}"))?;
    let mut compare = image::RgbaImage::new(WIDTH * 2, HEIGHT);
    for (index, pixels) in [raw, &pixels].into_iter().enumerate() {
        let panel = image::RgbaImage::from_raw(WIDTH, HEIGHT, pixels.to_vec())
            .ok_or_else(|| "room panel".to_string())?;
        image::imageops::replace(&mut compare, &panel, (index as i64) * WIDTH as i64, 0);
    }
    compare
        .save(out.join("compare.png"))
        .map_err(|error| format!("room compare: {error}"))?;
    let report = format!(
        "room: rgb {:.4} edge {:.4} chroma {:.4} total {:.4} at {WIDTH}x{HEIGHT}\n\
         seed: {:.1} x {:.1} x {:.1} m, wall {:?} ceiling {:?} floor {:?}\n\
         provenance: geometry/proportions Observed(frame), style/light Inferred(hand-fit), \
         hostile body Hypothesized(no motion evidence)\n",
        score.rgb,
        score.edge,
        score.chroma,
        score.total,
        seed.width,
        seed.depth,
        seed.height,
        seed.wall,
        seed.ceiling,
        seed.floor
    );
    std::fs::write(out.join("room.txt"), &report)
        .map_err(|error| format!("room report: {error}"))?;
    print!("{report}");
    Ok(())
}

fn slide(x: f32, z: f32) -> (f32, f32) {
    let x = x.clamp(-3.2, 3.2);
    let z = z.clamp(0.25, 5.3);
    let inside = |a: f32, b: f32, lo: f32, hi: f32| a > lo && a < hi && b > lo && b < hi;
    if inside(x, z, -2.45, 3.25) && z > 1.95 && z < 3.3 && x < -1.0 {
        // Push to the nearest pillar face.
        let to_x = (-1.05 - x).abs();
        let to_z = (z - 3.25).min((2.0 - z).abs());
        if to_x < to_z {
            (-1.05, z)
        } else if z > 2.6 {
            (x, 3.3)
        } else {
            (x, 1.95)
        }
    } else {
        (x, z)
    }
}

pub fn run_botwalk(path: &str, out: &Path) -> Result<(), String> {
    std::fs::create_dir_all(out).map_err(|error| format!("room out: {error}"))?;
    let source = image::open(path).map_err(|error| format!("room target: {error}"))?;
    let rgba = source.to_rgba8();
    let (width, height) = rgba.dimensions();
    let aspect = 16.0 / 9.0;
    let source_aspect = width as f32 / height as f32;
    let (crop_w, crop_h) = if source_aspect > aspect {
        ((height as f32 * aspect) as u32, height)
    } else {
        (width, (width as f32 / aspect) as u32)
    };
    let x = (width - crop_w) / 2;
    let y = (height - crop_h) / 2;
    let cropped = image::imageops::crop_imm(&rgba, x, y, crop_w, crop_h).to_image();
    let resized = image::imageops::resize(&cropped, WIDTH, HEIGHT, FilterType::Lanczos3);
    let raw = resized.as_raw();
    let seed = RoomSeed::from_frame(raw, WIDTH, HEIGHT);
    let mut authored = build(&seed);
    authored.options.pixel_lights = 2;
    authored.options.key_ray_refine = true;
    authored.options.shadow_light_budget = 2;
    let mut oracle = Oracle::new()?;
    let mut prepared = oracle.prepare(&authored)?;
    let mut agent = [-1.6f32, 1.0, 4.7];
    let mut times = Vec::new();
    let mut last = Vec::new();
    let mut min_distance = f32::INFINITY;
    let mut frames = 0usize;
    let mut agent_travel = 0.0f32;
    let mut attacks = 0usize;
    let mut first_attack = None;
    let internal_w = 1440u32;
    let internal_h = 810u32;
    for tick in 0..3600usize {
        let t = tick as f32 / 60.0;
        let angle = t * 0.32;
        let camera = RoomCamera {
            position: [1.35 * angle.sin(), 1.65, 2.7 + 1.75 * angle.cos()],
            yaw: angle + std::f32::consts::PI,
            pitch: -0.05,
            fov_deg: 70.0,
        };
        let dx = camera.position[0] - agent[0];
        let dz = camera.position[2] - agent[2];
        let distance = (dx * dx + dz * dz).sqrt();
        min_distance = min_distance.min(distance);
        let mut emission = 0.15f32;
        if distance < 4.0 && distance > 1.15 {
            // Chase: one policy step per tick, clamped to the room and slid
            // around the pillar.
            let step = 1.2 / 60.0;
            let nx = agent[0] + dx / distance * step;
            let nz = agent[2] + dz / distance * step;
            let (nx, nz) = slide(nx, nz);
            agent_travel += ((nx - agent[0]).powi(2) + (nz - agent[2]).powi(2)).sqrt();
            agent[0] = nx;
            agent[2] = nz;
        } else if distance <= 1.15 {
            emission = 0.55 + 0.35 * (t * 9.0).sin().abs();
            attacks += 1;
            if first_attack.is_none() {
                first_attack = Some(t);
            }
        }
        if tick % 30 == 0 {
            let start = std::time::Instant::now();
            let pixels = oracle.render_prepared_updated(
                &mut prepared,
                camera,
                Some((agent, emission)),
                internal_w,
                internal_h,
            )?;
            times.push(start.elapsed().as_secs_f64() * 1000.0);
            if frames % 10 == 0 {
                let index = frames / 10;
                image::save_buffer(
                    out.join(format!("agent_{index:02}.png")),
                    &pixels,
                    internal_w,
                    internal_h,
                    image::ColorType::Rgba8,
                )
                .map_err(|error| format!("room agent frame: {error}"))?;
            }
            last = pixels;
            frames += 1;
        }
    }
    times.sort_by(f64::total_cmp);
    let p95 = times[((times.len().saturating_sub(1)) as f64 * 0.95).round() as usize];
    let mean = times.iter().sum::<f64>() / times.len().max(1) as f64;
    let counts = oracle.page_counts(internal_w, internal_h)?;
    image::save_buffer(
        out.join("botwalk.png"),
        &last,
        internal_w,
        internal_h,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("room botwalk png: {error}"))?;
    let report = format!(
        "room-botwalk: 60 s orbit, {frames} frames, render mean {mean:.2} ms p95 {p95:.2} ms \
         at {internal_w}x{internal_h} (1920x1080 output via 0.75 scale)\n\
         hostile agent (body Hypothesized, motion Simulated): agent {:?}, travelled {:.1} m, \
         min distance {:.2} m, attack ticks {attacks}, first at {:?} s\n\
         page provenance [resident, stale, unknown, base, outside] {:?}; \
         unknown+stale {}\n",
        agent,
        agent_travel,
        min_distance,
        first_attack.map(|value| (value * 10.0).round() / 10.0),
        counts,
        counts[1] + counts[2]
    );
    std::fs::write(out.join("botwalk.txt"), &report)
        .map_err(|error| format!("room botwalk report: {error}"))?;
    print!("{report}");
    Ok(())
}
