//! The corridor generator: split a long room into bays, ribs, slabs, a sign
//! wall, and window openings; bind materials and sources to those boundaries.
//!
//! The output is an authored `RoomScene` (panels, spheres, lights, sky). The
//! demo tessellates it through `observe_scene`, so the corridor enters the one
//! Dzog Field–Region Complex like any observed world.

use rheo_dzog_render::material::{MaterialForm, MaterialSection};
use rheo_dzog_render::room::{
    Panel, PhysicalMaterial, Portal, PortalAxis, RoomCamera, RoomLight, RoomOptions, RoomScene,
    Sky, Sphere,
};

use crate::seed::CorridorSeed;

const MAX_RIBS: usize = 32;
const MAX_BAYS: usize = 10;
const MAX_SIGN_RIBS: usize = 18;

fn section(albedo: [f32; 3], roughness: f32, metallic: f32, form: MaterialForm) -> MaterialSection {
    MaterialSection {
        albedo,
        // Plain appearance: a section's colour is its albedo, not a room
        // pattern inherited from the demo shell.
        pattern: 2,
        pattern_scale: 0.0,
        roughness,
        metallic,
        form,
        ..Default::default()
    }
}

fn panel(min: [f32; 3], max: [f32; 3], material: MaterialSection) -> Panel {
    Panel { min, max, material }
}

/// The one authored scene for a seed. Every branch is a section relation, not
/// a game object: a bay, a rib, a slab, a sign band, a source.
pub fn build(seed: &CorridorSeed) -> RoomScene {
    let w = seed.width;
    let h = seed.height;
    let l = seed.length;
    let x0 = -w * 0.5;
    let x1 = w * 0.5;
    let z0 = -1.0;
    let z1 = l;

    let concrete = || {
        section(
            // Observed neutral concrete, biased slightly cool so the warm sun
            // lands on the photograph's neutral floor.
            [0.33, 0.34, 0.38],
            0.92,
            0.0,
            MaterialForm {
                kind: MaterialForm::TILE,
                depth: 0.35,
                scale: 1.0,
                anisotropy: 0.0,
            },
        )
    };
    // Painted container steel: matte, low metallic. A mirror wall is not in
    // the reference; the photo's metal is weathered and mostly diffuse.
    let dark_metal = || section([0.135, 0.135, 0.15], 0.62, 0.22, MaterialForm::default());
    let rib_metal = || section([0.23, 0.23, 0.24], 0.58, 0.18, MaterialForm::default());
    let enamel = || {
        let mut color = seed.sign_red;
        for channel in &mut color {
            *channel *= seed.sign_gain;
        }
        color
    };
    let sign = || {
        // Smooth enamel, not a tile form: the wall's relief is its ribs.
        section(enamel(), 0.22, 0.08, MaterialForm::default())
    };
    let sign_rib = || {
        let mut color = enamel();
        for channel in &mut color {
            *channel *= 0.72;
        }
        section(color, 0.16, 0.12, MaterialForm::default())
    };
    let mullion = || section([0.11, 0.11, 0.12], 0.58, 0.25, MaterialForm::default());
    let road = || section([0.27, 0.27, 0.275], 0.9, 0.0, MaterialForm::default());
    let house = |tint: [f32; 3]| section(tint, 0.85, 0.0, MaterialForm::default());
    let exit = || MaterialSection {
        albedo: [0.72, 0.70, 0.63],
        pattern: 2,
        emission: 0.8,
        roughness: 0.8,
        ..Default::default()
    };

    let mut panels = Vec::with_capacity(64);
    // Floor, ceiling, and the far end.
    panels.push(panel([x0, 0.0, z0], [x1, 0.04, z1], concrete()));
    panels.push(panel([x0, h - 0.04, z0], [x1, h, z1], dark_metal()));
    // The far wall sits just inside the shell so no shell brick shows around
    // the exit.
    panels.push(panel([x0, 0.0, z1 - 0.06], [x1, h, z1], dark_metal()));
    panels.push(panel(
        [-0.75, 0.0, z1 - 0.08],
        [0.75, 2.45, z1 - 0.02],
        exit(),
    ));

    // Right wall: gray container steel along the whole length; the enamel
    // sign is a bounded segment, not the whole surface.
    panels.push(panel(
        [x1 - 0.07, 0.0, z0],
        [x1, h, z1],
        // Observed near-wall blue-gray. The warm sun is compensated here,
        // not by a global tint that would also cool the red enamel.
        section([0.33, 0.36, 0.43], 0.66, 0.18, MaterialForm::default()),
    ));
    let sign_start = seed.sign_start.clamp(0.0, (l - 1.0).max(0.0));
    let sign_end = (sign_start + seed.sign_length).min(l);
    // The enamel is the wall's full height: a container skin, not a banner.
    let sign_low = 0.02;
    let sign_high = h - 0.16;
    if sign_end > sign_start + 0.2 {
        panels.push(panel(
            [x1 - 0.09, sign_low, sign_start],
            [x1 - 0.07, sign_high, sign_end],
            sign(),
        ));
        let sign_pitch = (seed.rib_pitch * 1.35).max(0.55);
        let sign_ribs = ((sign_end - sign_start - 0.2) / sign_pitch).floor() as usize;
        for index in 0..sign_ribs.min(MAX_SIGN_RIBS) {
            let z = sign_start + 0.1 + index as f32 * sign_pitch;
            panels.push(panel(
                [x1 - 0.13, sign_low, z],
                [x1 - 0.09, sign_high, z + 0.055],
                sign_rib(),
            ));
        }
    }

    // Near steel segment: vertical corrugation before the enamel starts. The
    // ribs are the wall's own section pitch, and they break window light into
    // stripes instead of one flat patch.
    let near_end = sign_start.max(0.2);
    let steel_pitch = (seed.rib_pitch * 0.9).max(0.35);
    let near_ribs = ((near_end - 0.1) / steel_pitch).floor() as usize;
    for index in 0..near_ribs.min(MAX_SIGN_RIBS) {
        let z = 0.15 + index as f32 * steel_pitch;
        if z + 0.05 > near_end {
            break;
        }
        panels.push(panel(
            [x1 - 0.105, 0.0, z],
            [x1 - 0.07, h, z + 0.05],
            rib_metal(),
        ));
    }

    // Left wall: a low sill and a high header; the openings between the
    // mullions are the sky boundary.
    panels.push(panel([x0, 0.0, z0], [x0 + 0.07, 0.9, z1], concrete()));
    panels.push(panel([x0, 2.4, z0], [x0 + 0.07, h, z1], dark_metal()));
    let bay_pitch = seed.bay_pitch.max(1.2);
    let bays = ((l - 1.0) / bay_pitch).floor() as usize;
    for index in 0..=bays.min(MAX_BAYS) {
        let z = (index as f32 * bay_pitch).min(l - 0.10);
        panels.push(panel([x0, 0.0, z], [x0 + 0.09, h, z + 0.09], mullion()));
    }
    // Metal infill between the windows: the bay carries a bounded opening,
    // not a full-height gap.
    for index in 0..bays.min(MAX_BAYS) {
        let bay_start = index as f32 * bay_pitch;
        let bay_end = (bay_start + bay_pitch).min(l);
        let center = (bay_start + bay_end) * 0.5;
        let half = (seed.bay_width * 0.5).min((bay_end - bay_start) * 0.5 - 0.06);
        if half <= 0.05 {
            continue;
        }
        let opening_start = center - half;
        let opening_end = center + half;
        for (from, to) in [(bay_start + 0.09, opening_start), (opening_end, bay_end)] {
            if to - from > 0.05 {
                panels.push(panel([x0, 0.9, from], [x0 + 0.07, 2.4, to], mullion()));
            }
        }
    }
    // Near-bay muntins: thin vertical bars inside each opening. They break
    // the sun into stripes on the right wall and floor. Far bays keep the
    // coarse mullion rhythm only; detail follows the observer, not a genre.
    for index in 0..bays.min(MAX_BAYS) {
        let bay_start = index as f32 * bay_pitch;
        if bay_start > 10.0 {
            continue;
        }
        let bay_end = (bay_start + bay_pitch).min(l);
        let center = (bay_start + bay_end) * 0.5;
        let half = (seed.bay_width * 0.5).min((bay_end - bay_start) * 0.5 - 0.06);
        if half <= 0.1 {
            continue;
        }
        let opening_start = center - half;
        let opening_end = center + half;
        for slot in 1..4 {
            let t = slot as f32 / 4.0;
            let z = opening_start + (opening_end - opening_start) * t;
            panels.push(panel(
                [x0 + 0.02, 0.9, z - 0.025],
                [x0 + 0.06, 2.4, z + 0.025],
                mullion(),
            ));
        }
    }
    // A mid rail in each opening.
    for index in 0..bays.min(MAX_BAYS) {
        let z = index as f32 * bay_pitch + bay_pitch * 0.5;
        if z < l {
            panels.push(panel(
                [x0, 1.62, z - 0.04],
                [x0 + 0.08, 1.70, z + 0.04],
                mullion(),
            ));
        }
    }

    // Ceiling ribs: the strip shadows on the floor come from these.
    let rib_pitch = seed.rib_pitch.max(0.55);
    let ribs = ((l - 0.8) / rib_pitch).floor() as usize;
    for index in 0..ribs.min(MAX_RIBS) {
        let z = 0.3 + index as f32 * rib_pitch;
        panels.push(panel(
            [x0, h - seed.rib_depth, z],
            [x1, h - 0.04, z + 0.08],
            rib_metal(),
        ));
    }

    // Slab joints on the floor (a section line, not a texture).
    let mut z = 2.4;
    while z < l - 0.5 {
        panels.push(panel(
            [x0, 0.041, z - 0.015],
            [x1, 0.046, z + 0.015],
            dark_metal(),
        ));
        z += 2.4;
    }

    // The street outside the left windows: a ground plane and three simple
    // facades. They are outside the room, reached only by the openings.
    panels.push(panel(
        [-28.0, -0.35, -20.0],
        [x0 - 0.2, 0.0, l + 20.0],
        road(),
    ));
    for (index, z) in [3.0f32, 9.0, 15.0].into_iter().enumerate() {
        let tint = match index % 3 {
            0 => [0.56, 0.55, 0.52],
            1 => [0.46, 0.50, 0.55],
            _ => [0.60, 0.56, 0.50],
        };
        panels.push(panel([-16.0, 0.0, z], [-10.0, 3.8, z + 4.2], house(tint)));
    }

    // One source family: the sun is the sky boundary; the lamps are local
    // emitters on the right wall.
    let mut lights = Vec::with_capacity(seed.lamps as usize + 1);
    let mut spheres = Vec::with_capacity(seed.lamps as usize);
    for index in 0..seed.lamps.min(5) {
        let z = 2.0 + index as f32 * (l - 4.0) / seed.lamps.max(1) as f32;
        let position = [x1 - 0.18, h - 0.30, z];
        let color = [1.0, 0.82, 0.55];
        lights.push(RoomLight {
            position,
            color,
            intensity: 1.8,
            radius: 0.10,
            direction: [0.0; 3],
            outer_cos: -1.0,
            inner_cos: -1.0,
            shadows: true,
            caustics: false,
            room: 0,
        });
        spheres.push(Sphere {
            center: position,
            radius: 0.052,
            material: PhysicalMaterial {
                albedo: color,
                emission: 3.0,
                ..Default::default()
            },
            surface: None,
        });
    }

    let sun_direction = [
        seed.sun_elevation.cos() * seed.sun_azimuth.sin(),
        seed.sun_elevation.sin(),
        seed.sun_elevation.cos() * seed.sun_azimuth.cos(),
    ];
    let sky = Sky {
        sun_direction,
        sun_color: [1.0, 0.92, 0.84],
        sun_intensity: seed.sun_intensity,
        horizon_color: [0.72, 0.76, 0.82],
        zenith_color: [0.32, 0.45, 0.68],
        ground_color: [0.20, 0.18, 0.16],
        haze: 0.0015,
    };

    RoomScene {
        residual: None,
        observed: None,
        camera: RoomCamera {
            position: [seed.camera_x, seed.camera_height, 0.2],
            yaw: seed.camera_yaw,
            pitch: 0.015,
            fov_deg: 70.0,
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
            metal_reflections: true,
            surface_relief: true,
            pixel_lights: 4,
            exposure: seed.exposure,
            ..RoomOptions::default()
        },
        spheres,
        capsules: Vec::new(),
        side_room: None,
        portal: None,
        sectors: vec![([x0, 0.0, z0], [x1, h, z1])],
        // One opening in the base shell: the whole window band on the left.
        // Split/bind: the boundary is cut, then the mullions rebind it as bays.
        portals: vec![Portal {
            min: [x0, 0.95, 0.0],
            max: [x0, 2.35, z1],
            axis: PortalAxis::X,
            openness: 1.0,
        }],
        sky: Some(sky),
        terrain: None,
        page_snapshot: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corridor_is_one_scene_with_a_sky_and_sources() {
        let scene = build(&CorridorSeed::reference());
        assert!(scene.sky.is_some());
        assert!(!scene.panels.is_empty());
        assert!(!scene.lights.is_empty());
        assert!(
            scene.panels.len() < 96,
            "a corridor stays a short section list"
        );
        assert_eq!(scene.sectors.len(), 1);
    }

    #[test]
    fn seed_changes_the_sections() {
        let a = build(&CorridorSeed::neutral());
        let b = build(&CorridorSeed::reference());
        assert_ne!(a.panels.len(), b.panels.len());
        assert_ne!(a.lights.len(), b.lights.len());
    }
}
