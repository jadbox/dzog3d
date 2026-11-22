//! The park pavilion family: a covered concrete walk with timber posts,
//! tan lap siding, benches, planting and an open autumn background.
//!
//! Sections, not props: every surface is a distinction on the one support.

use std::path::Path;

use rheo_dzog_render::material::{MaterialForm, MaterialSection};
use rheo_dzog_render::room::{
    Capsule, Panel, PhysicalMaterial, RoomCamera, RoomLight, RoomOptions, RoomScene, Sky, Sphere,
};

use crate::render::Oracle;

const WIDTH: u32 = 960;
const HEIGHT: u32 = 540;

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

pub fn build() -> RoomScene {
    let x0 = -3.1f32;
    let x1 = 3.1f32;
    let rx0 = -9.0f32;
    let rx1 = 9.0f32;
    let z0 = -1.0f32;
    let z1 = 22.0f32;
    let h = 3.05f32;

    let concrete = || {
        material(
            [0.50, 0.50, 0.48],
            0.92,
            MaterialForm {
                kind: MaterialForm::CONCRETE,
                depth: 0.35,
                scale: 1.0,
                anisotropy: 0.2,
            },
        )
    };
    let path = || {
        material(
            [0.43, 0.43, 0.41],
            0.90,
            MaterialForm {
                kind: MaterialForm::CONCRETE,
                depth: 0.25,
                scale: 1.4,
                anisotropy: 0.15,
            },
        )
    };
    let siding = || {
        material(
            [0.46, 0.37, 0.25],
            0.86,
            MaterialForm {
                kind: MaterialForm::WOOD,
                depth: 0.30,
                scale: 6.0,
                anisotropy: 0.55,
            },
        )
    };
    let trim = || material([0.38, 0.32, 0.23], 0.88, MaterialForm::default());
    let timber = || {
        material(
            [0.24, 0.17, 0.11],
            0.92,
            MaterialForm {
                kind: MaterialForm::WOOD,
                depth: 0.55,
                scale: 4.0,
                anisotropy: 0.25,
            },
        )
    };
    let roof = || material([0.075, 0.068, 0.060], 0.88, MaterialForm::default());
    let post = || {
        material(
            [0.56, 0.53, 0.46],
            0.95,
            MaterialForm {
                kind: MaterialForm::WOOD,
                depth: 0.60,
                scale: 5.0,
                anisotropy: 0.30,
            },
        )
    };
    let band = || plain([0.035, 0.035, 0.040], 0.42, 0.80);
    let bench = || {
        material(
            [0.46, 0.31, 0.16],
            0.86,
            MaterialForm {
                kind: MaterialForm::WOOD,
                depth: 0.45,
                scale: 7.0,
                anisotropy: 0.35,
            },
        )
    };
    let glass = || plain([0.035, 0.055, 0.075], 0.12, 0.45);
    let leaf_a = || {
        material(
            [0.30, 0.11, 0.045],
            0.94,
            MaterialForm {
                kind: MaterialForm::WEAVE,
                depth: 0.40,
                scale: 8.0,
                anisotropy: 0.0,
            },
        )
    };
    let leaf_b = || {
        material(
            [0.23, 0.20, 0.055],
            0.94,
            MaterialForm {
                kind: MaterialForm::WEAVE,
                depth: 0.40,
                scale: 8.0,
                anisotropy: 0.0,
            },
        )
    };
    let hedge = || {
        material(
            [0.10, 0.14, 0.06],
            0.94,
            MaterialForm {
                kind: MaterialForm::WEAVE,
                depth: 0.45,
                scale: 6.0,
                anisotropy: 0.0,
            },
        )
    };

    let mut panels = Vec::new();
    let mut capsules = Vec::new();
    let mut spheres = Vec::new();

    // Ground and the concrete walk. The walk runs through the covered bay
    // and continues into the open autumn garden.
    panels.push(Panel {
        min: [x0 - 8.0, -0.10, z0 - 6.0],
        max: [x1 + 8.0, 0.0, z1 + 18.0],
        material: concrete(),
    });
    panels.push(Panel {
        min: [-2.25, 0.001, z0],
        max: [2.25, 0.025, 22.0],
        material: path(),
    });
    // Paving joints across the walk.
    for index in 0..8 {
        let z = 1.4 + index as f32 * 2.35;
        panels.push(Panel {
            min: [-2.25, 0.026, z],
            max: [2.25, 0.030, z + 0.020],
            material: plain([0.42, 0.42, 0.40], 0.9, 0.0),
        });
    }
    // Low tan lap-siding walls on both sides of the covered bay, with a dark
    // base course and horizontal board lines.
    for side in [-1.0f32, 1.0] {
        let wx = if side < 0.0 { x0 } else { x1 - 0.16 };
        // Chest-high lap-siding half-walls: the bay is open above to the roof.
        panels.push(Panel {
            min: [wx, 0.0, 0.2],
            max: [wx + 0.16, 1.45, 10.4],
            material: siding(),
        });
        panels.push(Panel {
            min: [wx - 0.03, 1.45, 0.2],
            max: [wx + 0.19, 1.52, 10.4],
            material: trim(),
        });
        panels.push(Panel {
            min: [wx, 0.0, 0.2],
            max: [wx + 0.18, 0.18, 10.4],
            material: trim(),
        });
        for row in 0..5 {
            let y = 0.25 + row as f32 * 0.24;
            panels.push(Panel {
                min: [wx - 0.006, y, 0.2],
                max: [wx + 0.006, y + 0.018, 10.4],
                material: trim(),
            });
        }
    }
    // Timber posts: four bays, two sides, with dark iron bands.
    for side in [-1.0f32, 1.0] {
        let px = side * 2.72;
        for bay in 0..4 {
            let z = 2.55 + bay as f32 * 2.75;
            capsules.push(Capsule {
                a: [px, 0.0, z],
                b: [px, h, z],
                radius: 0.27,
                material: post(),
            });
            for y in [0.55f32, 1.65] {
                capsules.push(Capsule {
                    a: [px, y, z],
                    b: [px, y + 0.06, z],
                    radius: 0.29,
                    material: band(),
                });
            }
        }
    }
    // Roof slab and the dark timber beam grid under it.
    panels.push(Panel {
        min: [x0 - 0.5, h, 0.0],
        max: [x1 + 0.5, h + 0.16, 10.6],
        material: roof(),
    });
    for bay in 0..5 {
        let z = 0.15 + bay as f32 * 2.55;
        panels.push(Panel {
            min: [x0 - 0.35, h - 0.24, z],
            max: [x1 + 0.35, h, z + 0.20],
            material: timber(),
        });
    }
    for x in [-1.25f32, 1.25] {
        panels.push(Panel {
            min: [x - 0.10, h - 0.22, 0.0],
            max: [x + 0.10, h, 10.5],
            material: timber(),
        });
    }
    // The roof underside is dark timber: one ceiling plane below the shell,
    // so the pale room shell never shows between the beams.
    panels.push(Panel {
        min: [x0 - 0.3, h - 0.035, 0.0],
        max: [x1 + 0.3, h, 10.6],
        material: roof(),
    });
    // The entrance beam, sign board and the string of bare bulbs.
    panels.push(Panel {
        min: [x0 - 0.35, h - 0.62, 2.42],
        max: [x1 + 0.35, h - 0.30, 2.62],
        material: timber(),
    });
    panels.push(Panel {
        min: [-1.55, h - 0.58, 2.40],
        max: [1.55, h - 0.34, 2.44],
        material: material(
            [0.58, 0.50, 0.36],
            0.80,
            MaterialForm {
                kind: MaterialForm::WOOD,
                depth: 0.35,
                scale: 6.0,
                anisotropy: 0.2,
            },
        ),
    });
    for (index, z) in [3.5f32, 5.3, 7.1, 8.9].into_iter().enumerate() {
        spheres.push(Sphere {
            center: [0.0, h - 0.32 - 0.05 * (index % 2) as f32, z],
            radius: 0.045,
            material: PhysicalMaterial {
                albedo: [1.0, 0.85, 0.60],
                emission: 4.0,
                roughness: 0.4,
                ..Default::default()
            },
            surface: None,
        });
    }

    // Benches: slatted seats and backs on dark iron legs.
    for (x, z) in [
        (-2.05f32, 1.25f32),
        (2.05, 1.25),
        (-2.05, 4.35),
        (2.05, 4.35),
    ] {
        let inward = if x < 0.0 { 0.62 } else { -0.62 };
        for slot in 0..4 {
            panels.push(Panel {
                min: [x + inward * 0.0, 0.44 + slot as f32 * 0.035, z],
                max: [x + inward, 0.485 + slot as f32 * 0.035, z + 1.65],
                material: bench(),
            });
        }
        for slot in 0..3 {
            panels.push(Panel {
                min: [x + inward * 0.0, 0.62 + slot as f32 * 0.10, z + 1.58],
                max: [x + inward, 0.67 + slot as f32 * 0.10, z + 1.65],
                material: bench(),
            });
        }
        for dz in [0.18f32, 1.30] {
            for dx in [0.20f32, 0.42] {
                panels.push(Panel {
                    min: [x + inward * dx, 0.0, z + dz],
                    max: [x + inward * dx + 0.05, 0.46, z + dz + 0.06],
                    material: band(),
                });
            }
        }
    }

    // Planting: autumn shrubs and low hedges outside the posts.
    for (index, z) in [2.0f32, 5.2, 8.4, 11.6, 15.0, 18.2].into_iter().enumerate() {
        for side in [-1.0f32, 1.0] {
            let x = side * (3.25 + 0.18 * (index % 3) as f32);
            let radius = 0.55 + 0.12 * (index % 3) as f32;
            let material = if index % 3 == 0 {
                leaf_a()
            } else if index % 3 == 1 {
                leaf_b()
            } else {
                hedge()
            };
            spheres.push(Sphere {
                center: [x, 0.45 + radius * 0.5, z],
                radius,
                material: PhysicalMaterial {
                    albedo: material.albedo,
                    roughness: 0.94,
                    ..Default::default()
                },
                surface: None,
            });
        }
    }
    // A low hedge line at the open edge.
    for index in 0..14 {
        let z = 10.8 + index as f32 * 0.85;
        panels.push(Panel {
            min: [-3.55, 0.0, z],
            max: [-2.75, 0.62, z + 0.80],
            material: hedge(),
        });
    }

    // The open section beyond the covered bay: posts, a low planter wall and
    // a hedge. This is the frame's garden edge, not a room shell.
    for side in [-1.0f32, 1.0] {
        let px = side * 2.15;
        for z in [13.7f32, 16.8, 19.9] {
            capsules.push(Capsule {
                a: [px, 0.0, z],
                b: [px, h - 0.2, z],
                radius: 0.16,
                material: timber(),
            });
        }
        let wx = side * 3.05;
        panels.push(Panel {
            min: [wx.min(side * 3.25), 0.0, 10.4],
            max: [wx.max(side * 3.25), 0.55, 21.8],
            material: concrete(),
        });
        panels.push(Panel {
            min: [wx.min(side * 3.20), 0.55, 10.4],
            max: [wx.max(side * 3.20), 1.45, 21.8],
            material: hedge(),
        });
    }
    // The right-hand building beyond the bay: tan siding, a dark window band,
    // and a low pitched roof.
    panels.push(Panel {
        min: [3.5, 0.0, 7.0],
        max: [9.0, 4.2, 20.0],
        material: siding(),
    });
    panels.push(Panel {
        min: [3.44, 1.05, 8.0],
        max: [3.5, 2.25, 18.5],
        material: glass(),
    });
    panels.push(Panel {
        min: [3.40, 1.85, 8.0],
        max: [3.46, 1.92, 18.5],
        material: trim(),
    });
    panels.push(Panel {
        min: [3.4, 4.2, 6.8],
        max: [9.2, 4.45, 20.2],
        material: roof(),
    });

    // The bright open end: the pavilion walk continues into the autumn
    // garden. An emissive boundary reads as the overcast sky, not a wall.
    panels.push(Panel {
        min: [-4.0, 0.0, 21.65],
        max: [-2.2, 4.6, 21.78],
        material: plain([0.55, 0.52, 0.44], 0.9, 0.0),
    });
    panels.push(Panel {
        min: [2.2, 0.0, 21.65],
        max: [4.0, 4.6, 21.78],
        material: plain([0.55, 0.52, 0.44], 0.9, 0.0),
    });
    panels.push(Panel {
        min: [-2.2, 2.9, 21.65],
        max: [2.2, 4.6, 21.78],
        material: plain([0.55, 0.52, 0.44], 0.9, 0.0),
    });
    panels.push(Panel {
        min: [-2.2, 0.0, 21.65],
        max: [2.2, 2.9, 21.70],
        material: MaterialSection {
            albedo: [0.78, 0.80, 0.82],
            emission: 0.55,
            roughness: 0.9,
            ..MaterialSection::default()
        },
    });
    // Fallen leaves on the walk: small sections, not a texture.
    for index in 0..90 {
        let h = index * 37 + 11;
        let x = -1.7 + ((h * 7) % 41) as f32 / 41.0 * 3.4;
        let z = 0.4 + ((h * 11) % 71) as f32 / 71.0 * 15.0;
        let sx = 0.035 + 0.045 * (h % 3) as f32;
        let sz = 0.025 + 0.035 * (h % 4) as f32;
        panels.push(Panel {
            min: [x, 0.030, z],
            max: [x + sx, 0.033, z + sz],
            material: if h % 3 == 0 { leaf_a() } else { leaf_b() },
        });
    }

    // Tall park planting outside the half-walls. The shell is not a garden;
    // this green line is what the open bay actually looks into.
    for side in [-1.0f32, 1.0] {
        for index in 0..8 {
            let z = 1.8 + index as f32 * 2.5;
            panels.push(Panel {
                min: [side * 4.05, 0.0, z],
                max: [side * 4.35, 2.55 + 0.18 * (index % 3) as f32, z + 2.35],
                material: if index % 3 == 0 { hedge() } else { leaf_b() },
            });
            if index % 2 == 0 {
                spheres.push(Sphere {
                    center: [side * 4.5, 3.15, z + 1.1],
                    radius: 1.05,
                    material: PhysicalMaterial {
                        albedo: if index % 4 == 0 {
                            [0.32, 0.15, 0.05]
                        } else {
                            [0.24, 0.24, 0.08]
                        },
                        roughness: 0.94,
                        ..Default::default()
                    },
                    surface: None,
                });
            }
        }
    }
    // Far tree line framing the bright opening.
    for index in 0..7 {
        let x = -7.5 + index as f32 * 2.5;
        if x > -2.2 && x < 2.2 {
            continue;
        }
        panels.push(Panel {
            min: [x, 0.0, 20.9],
            max: [x + 2.2, 5.2, 21.15],
            material: if index % 2 == 0 { leaf_a() } else { hedge() },
        });
    }
    // Park trees beyond the open edge.
    for side in [-1.0f32, 1.0] {
        for (index, z) in [12.5f32, 16.0, 19.5].into_iter().enumerate() {
            let x = side * (5.2 + 0.3 * (index % 2) as f32);
            let height = 4.2 + 0.5 * (index % 3) as f32;
            capsules.push(Capsule {
                a: [x, 0.0, z],
                b: [x + 0.2, height, z + 0.15],
                radius: 0.15,
                material: timber(),
            });
            for k in 0..2 {
                spheres.push(Sphere {
                    center: [
                        x + 0.2 + 0.55 * (k as f32 - 0.5),
                        height - 0.15 + 0.3 * (k % 2) as f32,
                        z + 0.15,
                    ],
                    radius: 1.0 + 0.15 * (k % 2) as f32,
                    material: PhysicalMaterial {
                        albedo: if (index + k) % 2 == 0 {
                            [0.34, 0.16, 0.05]
                        } else {
                            [0.24, 0.22, 0.07]
                        },
                        roughness: 0.94,
                        ..Default::default()
                    },
                    surface: None,
                });
            }
        }
    }
    // Distant trees and the bright autumn sky beyond the open end.
    for (index, x) in [-6.5f32, -4.0, 4.5, 6.5].into_iter().enumerate() {
        let z = 20.0 + 1.6 * (index % 2) as f32;
        let height = 4.5 + 0.8 * (index % 3) as f32;
        capsules.push(Capsule {
            a: [x, 0.0, z],
            b: [x + 0.25, height, z + 0.2],
            radius: 0.16,
            material: timber(),
        });
        for k in 0..3 {
            spheres.push(Sphere {
                center: [
                    x + 0.25 + 0.5 * (k as f32 - 1.0),
                    height - 0.3 + 0.35 * (k % 2) as f32,
                    z + 0.2,
                ],
                radius: 1.15,
                material: PhysicalMaterial {
                    albedo: if k % 2 == 0 {
                        [0.34, 0.16, 0.05]
                    } else {
                        [0.28, 0.24, 0.07]
                    },
                    roughness: 0.94,
                    ..Default::default()
                },
                surface: None,
            });
        }
    }

    let lights = vec![
        RoomLight {
            position: [-5.0, 6.0, 5.0],
            color: [0.88, 0.92, 1.0],
            intensity: 5.2,
            radius: 0.6,
            direction: [0.0; 3],
            outer_cos: -1.0,
            inner_cos: -1.0,
            shadows: true,
            caustics: false,
            room: 0,
        },
        RoomLight {
            position: [0.0, h - 0.35, 4.2],
            color: [1.0, 0.92, 0.78],
            intensity: 0.9,
            radius: 0.25,
            direction: [0.0; 3],
            outer_cos: -1.0,
            inner_cos: -1.0,
            shadows: false,
            caustics: false,
            room: 0,
        },
        RoomLight {
            position: [0.0, h - 0.30, 4.0],
            color: [1.0, 0.90, 0.74],
            intensity: 1.4,
            radius: 0.3,
            direction: [0.0; 3],
            outer_cos: -1.0,
            inner_cos: -1.0,
            shadows: false,
            caustics: false,
            room: 0,
        },
        RoomLight {
            position: [0.0, h - 0.30, 8.0],
            color: [1.0, 0.90, 0.74],
            intensity: 1.4,
            radius: 0.3,
            direction: [0.0; 3],
            outer_cos: -1.0,
            inner_cos: -1.0,
            shadows: false,
            caustics: false,
            room: 0,
        },
        RoomLight {
            position: [1.0, 2.4, 17.5],
            color: [0.86, 0.90, 1.0],
            intensity: 2.2,
            radius: 0.8,
            direction: [0.0; 3],
            outer_cos: -1.0,
            inner_cos: -1.0,
            shadows: false,
            caustics: false,
            room: 0,
        },
    ];
    let sky = Sky {
        sun_direction: normalize([-0.45, 0.55, 0.70]),
        sun_color: [1.0, 0.94, 0.84],
        sun_intensity: 3.6,
        horizon_color: [0.78, 0.80, 0.82],
        zenith_color: [0.36, 0.47, 0.66],
        ground_color: [0.18, 0.17, 0.15],
        haze: 0.0012,
    };

    RoomScene {
        residual: None,
        observed: None,
        camera: RoomCamera {
            position: [0.0, 1.62, 0.15],
            yaw: 0.0,
            pitch: -0.015,
            fov_deg: 88.0,
        },
        room_min: [rx0, 0.0, z0],
        room_max: [rx1, h + 0.4, z1],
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
            relief_reflections: true,
            surface_relief: true,
            pixel_lights: 4,
            exposure: 1.05,
            ..RoomOptions::default()
        },
        spheres,
        capsules,
        side_room: None,
        portal: None,
        sectors: vec![([rx0, 0.0, z0], [rx1, h + 0.4, z1])],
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

pub fn run_demo(out: &Path) -> Result<(), String> {
    std::fs::create_dir_all(out).map_err(|error| format!("pavilion out: {error}"))?;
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
    // A short forward walk: the observer moves under the roof, so the
    // generated level proves it is a 3D place, not a still projection.
    let frames = std::path::PathBuf::from("/tmp/opencode/pavilion_frames");
    std::fs::create_dir_all(&frames).map_err(|error| format!("pavilion frames: {error}"))?;
    for index in 0..72 {
        let mut scene = build();
        let t = index as f32 / 71.0;
        scene.camera.position[2] = 0.05 + t * 7.2;
        scene.camera.position[0] = 0.12 * (t * 2.4).sin();
        scene.camera.yaw = 0.03 * (t * 2.4).sin();
        scene.camera.pitch = -0.015;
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
