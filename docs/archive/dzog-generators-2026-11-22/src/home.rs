//! The home-interior grammar: one living room from the photograph.
//!
//! The room is sections, not furniture meshes: white walls, dark beams, a
//! painted-brick fireplace, a garden window with curtains, a patterned rug,
//! and the observed furniture as section relations. Identity is provenance.

use std::path::Path;

use rheo_dzog_render::material::MaterialSection;
use rheo_dzog_render::room::{Panel, PhysicalMaterial, RoomCamera, RoomOptions, RoomScene, Sphere};

use crate::render::Oracle;

const WIDTH: u32 = 960;
const HEIGHT: u32 = 540;

pub fn build() -> RoomScene {
    let x0 = -2.6;
    let x1 = 2.6;
    let z0 = 0.0;
    let z1 = 5.5;
    let h = 2.9;
    let sec = |albedo: [f32; 3], roughness: f32| MaterialSection {
        albedo,
        roughness,
        ..MaterialSection::default()
    };
    let glow = |albedo: [f32; 3], emission: f32| MaterialSection {
        albedo,
        emission,
        roughness: 0.6,
        ..MaterialSection::default()
    };
    let plaster = sec([0.78, 0.74, 0.66], 0.94);
    let beam = sec([0.16, 0.09, 0.05], 0.82);
    let oak = sec([0.42, 0.25, 0.12], 0.78);
    let brick = sec([0.82, 0.79, 0.72], 0.86);
    let mantel = sec([0.14, 0.08, 0.04], 0.72);
    let rug_red = sec([0.43, 0.09, 0.07], 0.96);
    let rug_navy = sec([0.07, 0.09, 0.16], 0.94);
    let rug_cream = sec([0.68, 0.57, 0.40], 0.94);
    let rug_blue = sec([0.18, 0.25, 0.33], 0.94);
    let curtain = sec([0.32, 0.17, 0.11], 0.96);
    let sofa = sec([0.11, 0.11, 0.13], 0.92);
    let wicker = sec([0.78, 0.78, 0.74], 0.86);
    let wood = sec([0.48, 0.30, 0.14], 0.78);
    let leaf = sec([0.08, 0.20, 0.07], 0.92);
    let black = sec([0.02, 0.02, 0.025], 0.98);
    let tile = sec([0.72, 0.70, 0.64], 0.88);
    let mut panels = Vec::new();
    // Shell.
    panels.push(Panel {
        min: [x0, 0.0, z0],
        max: [x1, 0.05, z1],
        material: oak,
    });
    panels.push(Panel {
        min: [x0, h - 0.05, z0],
        max: [x1, h, z1],
        material: plaster,
    });
    panels.push(Panel {
        min: [x0, 0.0, z0],
        max: [x0 + 0.08, h, z1],
        material: plaster,
    });
    panels.push(Panel {
        min: [x0, 0.0, z1 - 0.08],
        max: [x1, h, z1],
        material: plaster,
    });
    panels.push(Panel {
        min: [x1 - 0.08, 0.0, z0],
        max: [x1, h, z1],
        material: plaster,
    });
    panels.push(Panel {
        min: [x0, 0.0, z0],
        max: [x1, h, z0 + 0.08],
        material: plaster,
    });
    // Dark ceiling beams.
    for index in 0..6 {
        let z = 0.4 + index as f32 * 0.95;
        panels.push(Panel {
            min: [x0, h - 0.16, z],
            max: [x1, h - 0.05, z + 0.16],
            material: beam,
        });
    }
    // Garden window, bright, with the two brown curtains.
    panels.push(Panel {
        min: [-1.15, 0.75, z1 - 0.10],
        max: [0.65, 2.35, z1 - 0.08],
        material: glow([0.80, 0.88, 0.96], 0.55),
    });
    for (a, b) in [(-1.75f32, -1.10f32), (0.62, 1.05)] {
        panels.push(Panel {
            min: [a, 0.0, z1 - 0.22],
            max: [b, 2.55, z1 - 0.16],
            material: curtain,
        });
    }
    panels.push(Panel {
        min: [-1.9, 2.55, z1 - 0.25],
        max: [1.2, 2.62, z1 - 0.14],
        material: beam,
    });
    // Painted-brick fireplace on the right wall; the firebox is a dark recess
    // in its inward face.
    panels.push(Panel {
        min: [2.05, 0.0, 2.1],
        max: [x1, h, 4.7],
        material: brick,
    });
    panels.push(Panel {
        min: [2.02, 0.25, 3.0],
        max: [2.06, 1.45, 3.9],
        material: black,
    });
    panels.push(Panel {
        min: [1.95, 1.55, 2.0],
        max: [x1, 1.67, 4.8],
        material: mantel,
    });
    panels.push(Panel {
        min: [1.65, 0.05, 2.3],
        max: [x1, 0.08, 4.7],
        material: tile,
    });
    panels.push(Panel {
        min: [2.00, 0.08, 2.9],
        max: [2.03, 1.35, 4.0],
        material: black,
    });
    panels.push(Panel {
        min: [2.00, 0.08, 2.9],
        max: [2.03, 0.12, 4.0],
        material: mantel,
    });
    panels.push(Panel {
        min: [2.00, 1.31, 2.9],
        max: [2.03, 1.35, 4.0],
        material: mantel,
    });
    // TV above the mantel.
    panels.push(Panel {
        min: [2.02, 1.82, 2.25],
        max: [2.06, 2.55, 3.35],
        material: black,
    });
    // Patterned rug: red field, navy border, and a grid of motifs. The pattern
    // is sections and form, not a bitmap.
    panels.push(Panel {
        min: [-2.35, 0.051, 0.55],
        max: [1.25, 0.055, 5.25],
        material: rug_red,
    });
    for (min, max) in [
        ([-2.35, 0.056, 0.55], [1.25, 0.059, 0.70]),
        ([-2.35, 0.056, 5.10], [1.25, 0.059, 5.25]),
        ([-2.35, 0.056, 0.55], [-2.20, 0.059, 5.25]),
        ([1.10, 0.056, 0.55], [1.25, 0.059, 5.25]),
    ] {
        panels.push(Panel {
            min,
            max,
            material: rug_navy,
        });
    }
    for row in 0..9 {
        for col in 0..5 {
            let x = -2.05 + col as f32 * 0.65;
            let z = 0.85 + row as f32 * 0.48;
            let color = if (row + col) % 3 == 0 {
                rug_cream
            } else {
                rug_blue
            };
            panels.push(Panel {
                min: [x, 0.060, z],
                max: [x + 0.22, 0.063, z + 0.18],
                material: color,
            });
        }
    }
    // Sofa at the back-left, dark.
    panels.push(Panel {
        min: [-2.30, 0.25, 3.75],
        max: [-0.25, 0.55, 4.75],
        material: sofa,
    });
    panels.push(Panel {
        min: [-2.30, 0.55, 4.55],
        max: [-0.25, 0.95, 4.80],
        material: sofa,
    });
    for x in [-2.15f32, -0.45] {
        panels.push(Panel {
            min: [x, 0.0, 3.85],
            max: [x + 0.12, 0.28, 4.65],
            material: sofa,
        });
    }
    // White wire chairs: thin sections, not a mesh.
    for (x, z) in [(-1.35f32, 2.65f32), (0.35, 3.25)] {
        panels.push(Panel {
            min: [x, 0.42, z],
            max: [x + 0.55, 0.48, z + 0.55],
            material: wicker,
        });
        panels.push(Panel {
            min: [x, 0.48, z],
            max: [x + 0.05, 1.15, z + 0.55],
            material: wicker,
        });
        panels.push(Panel {
            min: [x + 0.50, 0.48, z],
            max: [x + 0.55, 1.15, z + 0.55],
            material: wicker,
        });
        for (dx, dz) in [(0.03f32, 0.03f32), (0.47, 0.03), (0.03, 0.47), (0.47, 0.47)] {
            panels.push(Panel {
                min: [x + dx, 0.0, z + dz],
                max: [x + dx + 0.04, 0.42, z + dz + 0.04],
                material: wicker,
            });
        }
    }
    // Wood bench in the foreground, X legs.
    panels.push(Panel {
        min: [-0.45, 0.45, 2.15],
        max: [0.85, 0.52, 4.85],
        material: wood,
    });
    for z in [2.4f32, 4.5] {
        panels.push(Panel {
            min: [-0.30, 0.0, z],
            max: [-0.02, 0.45, z + 0.10],
            material: wood,
        });
        panels.push(Panel {
            min: [0.42, 0.0, z],
            max: [0.70, 0.45, z + 0.10],
            material: wood,
        });
        panels.push(Panel {
            min: [-0.30, 0.12, z],
            max: [0.70, 0.17, z + 0.10],
            material: wood,
        });
    }
    // Coffee table at the left, dark, with four legs.
    panels.push(Panel {
        min: [-2.25, 0.34, 0.75],
        max: [-0.90, 0.40, 2.15],
        material: mantel,
    });
    for (x, z) in [
        (-2.15f32, 0.85f32),
        (-1.00, 0.85),
        (-2.15, 2.00),
        (-1.00, 2.00),
    ] {
        panels.push(Panel {
            min: [x, 0.0, z],
            max: [x + 0.06, 0.34, z + 0.06],
            material: mantel,
        });
    }
    // Cat trees on the left: posts and platforms.
    for (x, z, y) in [
        (-2.35f32, 0.75f32, 0.55f32),
        (-2.05, 1.15, 1.15),
        (-2.30, 1.55, 1.85),
    ] {
        panels.push(Panel {
            min: [x, y, z],
            max: [x + 0.55, y + 0.06, z + 0.55],
            material: wicker,
        });
        panels.push(Panel {
            min: [x + 0.22, 0.0, z + 0.22],
            max: [x + 0.30, y, z + 0.30],
            material: wicker,
        });
    }
    // Fig: trunk and leaf sections.
    let trunk = [-1.9f32, 4.85];
    panels.push(Panel {
        min: [trunk[0], 0.0, trunk[1]],
        max: [trunk[0] + 0.10, 1.7, trunk[1] + 0.10],
        material: wood,
    });
    for row in 0..5 {
        for col in 0..4 {
            let x = trunk[0] - 0.35 + col as f32 * 0.22;
            let y = 1.25 + row as f32 * 0.24;
            let z = trunk[1] - 0.15 + ((row + col) % 3) as f32 * 0.16;
            panels.push(Panel {
                min: [x, y, z],
                max: [x + 0.30, y + 0.04, z + 0.24],
                material: leaf,
            });
        }
    }
    // Floor lamp on the left.
    panels.push(Panel {
        min: [-2.35, 0.0, 1.95],
        max: [-2.30, 2.10, 2.00],
        material: mantel,
    });
    panels.push(Panel {
        min: [-2.48, 2.08, 1.82],
        max: [-2.17, 2.30, 2.13],
        material: wicker,
    });
    panels.push(Panel {
        min: [-2.30, 0.0, 1.95],
        max: [-2.05, 0.04, 2.20],
        material: mantel,
    });
    let lights = vec![
        rheo_dzog_render::room::RoomLight {
            position: [0.0, 2.4, 4.9],
            color: [0.86, 0.92, 1.0],
            intensity: 5.0,
            radius: 0.4,
            direction: [0.0; 3],
            outer_cos: -1.0,
            inner_cos: -1.0,
            shadows: true,
            caustics: false,
            room: 0,
        },
        rheo_dzog_render::room::RoomLight {
            position: [-2.30, 2.15, 2.0],
            color: [1.0, 0.78, 0.50],
            intensity: 2.0,
            radius: 0.2,
            direction: [0.0; 3],
            outer_cos: -1.0,
            inner_cos: -1.0,
            shadows: true,
            caustics: false,
            room: 0,
        },
    ];
    let _ = PhysicalMaterial::default();
    RoomScene {
        residual: None,
        observed: None,
        camera: RoomCamera {
            position: [-0.55, 1.55, 0.15],
            yaw: 0.10,
            pitch: -0.02,
            fov_deg: 74.0,
        },
        room_min: [x0, 0.0, z0],
        room_max: [x1, h, z1],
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
            metal_reflections: false,
            surface_relief: true,
            pixel_lights: 2,
            exposure: 1.0,
            ..RoomOptions::default()
        },
        spheres: Vec::<Sphere>::new(),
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

pub fn run_demo(out: &Path) -> Result<(), String> {
    std::fs::create_dir_all(out).map_err(|error| format!("home out: {error}"))?;
    let scene = build();
    let mut oracle = Oracle::new()?;
    let pixels = oracle.render_scene(&scene, WIDTH, HEIGHT)?;
    image::save_buffer(
        out.join("home.png"),
        &pixels,
        WIDTH,
        HEIGHT,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("home png: {error}"))?;
    println!("home image {}/home.png", out.display());
    Ok(())
}
