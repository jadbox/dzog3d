//! The corridor generator: split a long room into bays, ribs, slabs, a sign
//! wall, and window openings; bind materials and sources to those boundaries.
//!
//! The output is an authored `RoomScene` (panels, spheres, lights, sky). The
//! demo tessellates it through `observe_scene`, so the corridor enters the one
//! Dzog Field–Region Complex like any observed world.

use rheo_algebra::pga::Plane3;
use rheo_dzog_render::material::{MaterialForm, MaterialSection};
use rheo_dzog_render::room::{
    Capsule, Panel, PhysicalMaterial, Portal, PortalAxis, RoomCamera, RoomLight, RoomOptions,
    RoomScene, Sky, Sphere,
};

use crate::seed::CorridorSeed;

const MAX_RIBS: usize = 32;
const MAX_BAYS: usize = 10;
const MAX_SIGN_RIBS: usize = 18;
const MAX_CAGE_BARS: usize = 96;

/// One thickness in the wall stack. `back` is closer to the wall shell;
/// `front` is the visible face deeper into the room.
#[derive(Clone, Copy, Debug)]
struct WallLayer {
    back: f32,
    front: f32,
}

/// The right wall's layers are one plane stack, not independent offsets. The
/// base plane is `x = x1`; every face is a translation along its inward normal.
#[derive(Clone, Copy, Debug)]
struct WallStack {
    base: Plane3,
    steel: WallLayer,
    enamel: WallLayer,
    rib: WallLayer,
    cage: WallLayer,
    rail: WallLayer,
    near_rib: WallLayer,
}

impl WallStack {
    fn new(x1: f32) -> Self {
        Self {
            base: Plane3::new([-1.0, 0.0, 0.0], x1).expect("wall plane normal is valid"),
            steel: WallLayer {
                back: 0.0,
                front: 0.070,
            },
            enamel: WallLayer {
                back: 0.074,
                front: 0.094,
            },
            rib: WallLayer {
                back: 0.098,
                front: 0.138,
            },
            cage: WallLayer {
                back: 0.154,
                front: 0.184,
            },
            rail: WallLayer {
                back: 0.144,
                front: 0.194,
            },
            near_rib: WallLayer {
                back: 0.078,
                front: 0.112,
            },
        }
    }

    /// Depth into the room from the wall plane.
    fn x(&self, depth: f32) -> f32 {
        self.base.translated(depth).offset
    }

    fn faces(&self) -> [f32; 12] {
        [
            self.steel.back,
            self.steel.front,
            self.enamel.back,
            self.enamel.front,
            self.rib.back,
            self.rib.front,
            self.cage.back,
            self.cage.front,
            self.rail.back,
            self.rail.front,
            self.near_rib.back,
            self.near_rib.front,
        ]
    }
}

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

fn section_with_accent(
    albedo: [f32; 3],
    roughness: f32,
    metallic: f32,
    form: MaterialForm,
    accent: [f32; 3],
) -> MaterialSection {
    let mut material = section(albedo, roughness, metallic, form);
    material.accent = accent;
    material
}

fn panel(min: [f32; 3], max: [f32; 3], material: MaterialSection) -> Panel {
    Panel { min, max, material }
}

/// The authored sections of one seed, before they become a `RoomScene`.
/// Compilation is one place: section lists, shell bounds, and the observed
/// side sign meet here. A future pursuit adds sections to this set without
/// touching the renderer or the fit.
struct SectionSet {
    panels: Vec<Panel>,
    capsules: Vec<Capsule>,
    spheres: Vec<Sphere>,
    lights: Vec<RoomLight>,
    portals: Vec<Portal>,
    sectors: Vec<([f32; 3], [f32; 3])>,
    side: f32,
}

impl SectionSet {
    fn compile(self, mut scene: RoomScene) -> RoomScene {
        scene.panels = self.panels;
        scene.capsules = self.capsules;
        scene.spheres = self.spheres;
        scene.lights = self.lights;
        scene.portals = self.portals;
        scene.sectors = self.sectors;
        if self.side < 0.0 {
            mirror_scene(&mut scene);
        }
        scene
    }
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
    // One support, two projections. The stronger field is the explicate
    // family; the level set is where discrete sections meet a continuous
    // aperture, not a genre flag.
    let open = seed.open_side > seed.roof;
    let roofed = !open;

    let concrete = || {
        section_with_accent(
            // Observed neutral concrete, biased slightly cool so the warm sun
            // lands on the photograph's neutral floor.
            [0.33, 0.34, 0.38],
            0.92,
            0.0,
            MaterialForm {
                kind: MaterialForm::CONCRETE,
                depth: 0.55,
                scale: 1.0,
                anisotropy: 0.45,
            },
            [0.115, 0.110, 0.105],
        )
    };
    // One painted-steel relation for every container surface: trapezoidal
    // ribs, paint wear, seams, and rust at the base. The albedo selects the
    // paint; the accent is its weathered tone.
    let steel = |albedo: [f32; 3], roughness: f32, metallic: f32, pitch: f32, wear: f32| {
        section_with_accent(
            albedo,
            roughness,
            metallic,
            MaterialForm {
                kind: MaterialForm::CORRUGATED,
                depth: 0.55,
                scale: pitch,
                anisotropy: wear,
            },
            [0.20, 0.115, 0.075],
        )
    };
    let dark_metal = || steel([0.18, 0.18, 0.195], 0.62, 0.22, seed.surface_pitch, 0.55);
    let rib_metal = || steel([0.26, 0.26, 0.27], 0.58, 0.18, seed.surface_pitch, 0.45);
    let enamel = || {
        let mut color = seed.sign_red;
        for channel in &mut color {
            *channel *= seed.sign_gain;
        }
        color
    };
    let sign = || {
        section_with_accent(
            enamel(),
            0.38,
            0.10,
            MaterialForm {
                kind: MaterialForm::CORRUGATED,
                depth: 0.50,
                scale: seed.surface_pitch,
                anisotropy: 0.75,
            },
            [0.13, 0.05, 0.04],
        )
    };
    let sign_rib = || {
        let mut color = enamel();
        for channel in &mut color {
            *channel *= 0.72;
        }
        section_with_accent(
            color,
            0.30,
            0.12,
            MaterialForm {
                kind: MaterialForm::CORRUGATED,
                depth: 0.45,
                scale: seed.surface_pitch,
                anisotropy: 0.65,
            },
            [0.11, 0.045, 0.035],
        )
    };
    let mullion = || {
        section_with_accent(
            [0.11, 0.11, 0.12],
            0.58,
            0.25,
            MaterialForm {
                kind: MaterialForm::CORRUGATED,
                depth: 0.25,
                scale: 0.12,
                anisotropy: 0.40,
            },
            [0.18, 0.10, 0.06],
        )
    };
    // Metallic cage bars: the red wall's own ribs are behind them, and the
    // bars must catch the window light as highlights.
    let cage = || section([0.46, 0.46, 0.48], 0.16, 0.85, MaterialForm::default());
    let sign_joint = || {
        let mut color = enamel();
        for channel in &mut color {
            *channel *= 0.58;
        }
        section(color, 0.52, 0.10, MaterialForm::default())
    };
    let ceiling_lip = || section([0.52, 0.52, 0.54], 0.30, 0.35, MaterialForm::default());
    let ceiling_purlin = || section([0.36, 0.36, 0.38], 0.40, 0.30, MaterialForm::default());
    let foliage = || {
        section_with_accent(
            seed.foliage,
            0.90,
            0.0,
            MaterialForm {
                kind: MaterialForm::WEAVE,
                depth: 0.45,
                scale: 2.6,
                anisotropy: 0.0,
            },
            [seed.foliage[0] * 0.38, seed.foliage[1] * 0.42, seed.foliage[2] * 0.40],
        )
    };
    let hedge_mat = || {
        section_with_accent(
            seed.hedge,
            0.94,
            0.0,
            MaterialForm {
                kind: MaterialForm::WEAVE,
                depth: 0.30,
                scale: 5.0,
                anisotropy: 0.0,
            },
            [seed.hedge[0] * 0.40, seed.hedge[1] * 0.45, seed.hedge[2] * 0.40],
        )
    };
    let bark = || {
        section(
            [0.17, 0.12, 0.09],
            0.92,
            0.0,
            MaterialForm {
                kind: MaterialForm::WOOD,
                depth: 0.30,
                scale: 0.4,
                anisotropy: 0.60,
            },
        )
    };
    let tactile = || {
        section_with_accent(
            [0.18, 0.15, 0.07],
            0.86,
            0.0,
            MaterialForm {
                kind: MaterialForm::WEAVE,
                depth: 0.45,
                scale: 52.0,
                anisotropy: 0.0,
            },
            [0.10, 0.08, 0.04],
        )
    };
    let grate = || {
        section_with_accent(
            [0.045, 0.045, 0.05],
            0.50,
            0.40,
            MaterialForm {
                kind: MaterialForm::CORRUGATED,
                depth: 0.60,
                scale: 0.055,
                anisotropy: 0.20,
            },
            [0.20, 0.12, 0.07],
        )
    };
    let road = || {
        section_with_accent(
            [0.27, 0.27, 0.275],
            0.9,
            0.0,
            MaterialForm {
                kind: MaterialForm::CONCRETE,
                depth: 0.40,
                scale: 1.0,
                anisotropy: 0.25,
            },
            [0.10, 0.095, 0.09],
        )
    };
    let house = |tint: [f32; 3]| section(tint, 0.85, 0.0, MaterialForm::default());
    let exit = || MaterialSection {
        albedo: [0.72, 0.70, 0.63],
        pattern: 2,
        emission: 0.8,
        roughness: 0.8,
        ..Default::default()
    };

    let mut panels = Vec::with_capacity(96);
    let mut capsules = Vec::new();
    let mut lights = Vec::with_capacity(seed.lamps as usize + 3);
    let mut spheres = Vec::new();
    // Floor, ceiling, and the far end.
    panels.push(panel([x0, 0.0, z0], [x1, 0.04, z1], concrete()));
    // Threshold: a tactile band and a drainage grate. They are sections of the
    // entrance, not decals; the band's weave is the same bump form as cloth.
    panels.push(panel(
        [x0 + 0.05, 0.041, 1.95],
        [x1 - 0.05, 0.055, 2.25],
        tactile(),
    ));
    panels.push(panel(
        [x0 + 0.05, 0.041, 2.40],
        [x0 + 0.95, 0.047, 2.85],
        grate(),
    ));
    // A grate needs a rim and real slats; one dark sheet reads as a hole.
    for slot in 0..8 {
        let z = 2.44 + slot as f32 * 0.052;
        panels.push(panel(
            [x0 + 0.05, 0.048, z],
            [x0 + 0.95, 0.058, z + 0.022],
            rib_metal(),
        ));
    }
    panels.push(panel(
        [x0 + 0.05, 0.041, 2.40],
        [x0 + 0.10, 0.060, 2.85],
        rib_metal(),
    ));
    panels.push(panel(
        [x0 + 0.90, 0.041, 2.40],
        [x0 + 0.95, 0.060, 2.85],
        rib_metal(),
    ));
    if roofed {
        panels.push(panel([x0, h - 0.04, z0], [x1, h, z1], dark_metal()));
    }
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
    let wall = WallStack::new(x1);
    panels.push(panel(
        [wall.x(wall.steel.front), 0.0, z0],
        [wall.x(wall.steel.back), h, z1],
        // Observed near-wall blue-gray. The warm sun is compensated here,
        // not by a global tint that would also cool the red enamel.
        steel([0.33, 0.36, 0.43], 0.66, 0.18, seed.surface_pitch, 0.70),
    ));
    let sign_start = seed.sign_start.clamp(0.0, (l - 1.0).max(0.0));
    let sign_end = (sign_start + seed.sign_length).min(l);
    // The enamel is the wall's full height: a container skin, not a banner.
    let sign_low = 0.02;
    let sign_high = h - 0.16;
    if sign_end > sign_start + 0.2 {
        panels.push(panel(
            [wall.x(wall.enamel.front), sign_low, sign_start],
            [wall.x(wall.enamel.back), sign_high, sign_end],
            sign(),
        ));
        let sign_pitch = (seed.rib_pitch * 1.35).max(0.55);
        let sign_ribs = ((sign_end - sign_start - 0.2) / sign_pitch).floor() as usize;
        for index in 0..sign_ribs.min(MAX_SIGN_RIBS) {
            let z = sign_start + 0.1 + index as f32 * sign_pitch;
            panels.push(panel(
                [wall.x(wall.rib.front), sign_low, z],
                [wall.x(wall.rib.back), sign_high, z + 0.055],
                sign_rib(),
            ));
        }
        // Enamel panel joints: thin dark seams between the measured ribs.
        // They are the sign's own vertical relief, not a texture.
        let joint_pitch = (sign_pitch * 0.5).max(0.20);
        let joints = ((sign_end - sign_start - 0.2) / joint_pitch).floor() as usize;
        for index in 0..joints.min(MAX_SIGN_RIBS * 3) {
            let z = sign_start + 0.10 + index as f32 * joint_pitch;
            panels.push(panel(
                [wall.x(wall.enamel.front + 0.010), sign_low + 0.02, z],
                [wall.x(wall.enamel.front), sign_high - 0.02, z + 0.012],
                sign_joint(),
            ));
        }
        // Security grille: a dense vertical cage in front of the enamel. The
        // bars are a wall section, so they occlude and cast the photograph's
        // fine stripes; the rails are the same relation.
        let cage_pitch = (seed.rib_pitch * 0.18).max(0.10);
        let cage_bars = ((sign_end - sign_start - 0.3) / cage_pitch).floor() as usize;
        for index in 0..cage_bars.min(MAX_CAGE_BARS) {
            let z = sign_start + 0.15 + index as f32 * cage_pitch;
            panels.push(panel(
                [wall.x(wall.cage.front), sign_low + 0.04, z],
                [wall.x(wall.cage.back), sign_high - 0.04, z + 0.032],
                cage(),
            ));
        }
        panels.push(panel(
            [wall.x(wall.rail.front), sign_high - 0.10, sign_start + 0.05],
            [wall.x(wall.rail.back), sign_high - 0.04, sign_end - 0.05],
            cage(),
        ));
        panels.push(panel(
            [wall.x(wall.rail.front), sign_low + 0.02, sign_start + 0.05],
            [wall.x(wall.rail.back), sign_low + 0.08, sign_end - 0.05],
            cage(),
        ));
        // Mid-height cage rails: structural horizontals beyond the frame.
        for y in [sign_low + 0.85, sign_low + 1.55] {
            panels.push(panel(
                [wall.x(wall.cage.front), y, sign_start + 0.05],
                [wall.x(wall.cage.back), y + 0.05, sign_end - 0.05],
                cage(),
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
            [wall.x(wall.near_rib.front), 0.0, z],
            [wall.x(wall.near_rib.back), h, z + 0.05],
            rib_metal(),
        ));
    }

    // Left wall: a low sill and a high header; the openings between the
    // mullions are the sky boundary. Open air replaces it with a hedge.
    if roofed {
    panels.push(panel([x0, 0.0, z0], [x0 + 0.07, 0.9, z1], dark_metal()));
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
    }

    // Ceiling ribs: the strip shadows on the floor come from these.
    if roofed {
    let rib_pitch = seed.rib_pitch.max(0.55);
    let ribs = ((l - 0.8) / rib_pitch).floor() as usize;
    for index in 0..ribs.min(MAX_RIBS) {
        let z = 0.3 + index as f32 * rib_pitch;
        let rib_width = (rib_pitch * 0.42).clamp(0.16, 0.26);
        panels.push(panel(
            [x0, h - seed.rib_depth, z],
            [x1, h - 0.04, z + rib_width],
            rib_metal(),
        ));
        // The measured broad rib carries a bright lower lip: a real
        // silhouette edge, not a brighter whole fin.
        panels.push(panel(
            [x0, h - seed.rib_depth, z],
            [x1, h - seed.rib_depth + 0.018, z + rib_width],
            ceiling_lip(),
        ));
        // Lamella profile: three fins under the measured rib. The stepped
        // underside adds repeated silhouette edges and a finer shadow train.
        for step in 0..4 {
            let inset = rib_width * (0.16 + 0.21 * step as f32);
            panels.push(panel(
                [x0, h - seed.rib_depth - 0.022, z + inset],
                [x1, h - seed.rib_depth + 0.004, z + inset + 0.020],
                ceiling_lip(),
            ));
        }
        // Secondary rib between the measured broad ribs.
        let z2 = z + rib_pitch * 0.5;
        if z2 < l - 0.2 {
            panels.push(panel(
                [x0, h - seed.rib_depth * 0.55, z2],
                [x1, h - 0.04, z2 + rib_width * 0.55],
                rib_metal(),
            ));
        }
    }
    // Longitudinal purlins: the ceiling is a grid, not a single rib train.
    for fraction in [0.22f32, 0.50, 0.78] {
        let x = x0 + w * fraction;
        panels.push(panel(
            [x - 0.05, h - seed.rib_depth * 0.8, z0],
            [x + 0.05, h - 0.04, z1],
            ceiling_purlin(),
        ));
    }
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

    if open {
        // Hedge: the open edge's low boundary, sectioned along z.
        let hedge_pitch = 1.35f32;
        let hedge_count = ((l - 0.4) / hedge_pitch).floor() as usize;
        for index in 0..hedge_count.min(24) {
            let z = 0.4 + index as f32 * hedge_pitch;
            let top = 0.72 + 0.09 * (index % 3) as f32;
            let scale = 0.72 + 0.07 * (index % 4) as f32;
            panels.push(panel(
                [x0 - 0.42, 0.0, z],
                [x0 + 0.06, top, z + hedge_pitch - 0.08],
                section(
                    [
                        seed.hedge[0] * scale,
                        seed.hedge[1] * scale,
                        seed.hedge[2] * scale,
                    ],
                    0.94,
                    0.0,
                    MaterialForm {
                        kind: MaterialForm::WEAVE,
                        depth: 0.30,
                        scale: 5.0,
                        anisotropy: 0.0,
                    },
                ),
            ));
            if index % 2 == 0 {
                panels.push(panel(
                    [x0 - 0.90, 0.0, z + 0.2],
                    [x0 - 0.35, top * 0.82, z + hedge_pitch - 0.2],
                    hedge_mat(),
                ));
            }
        }
        // Trunks behind the hedge, leaning into the canopy.
        for (index, z) in [2.4f32, 6.6, 10.9, 15.1].into_iter().enumerate() {
            let x = x0 - 1.9 - 0.2 * (index % 2) as f32;
            capsules.push(Capsule::new(
                [x, 0.0, z],
                [x - 0.18, 4.8, z + 0.35],
                0.14,
                [0.17, 0.12, 0.09],
                0.0,
            ));
        }
        // Canopy mass: a few large spheres under the 32-sphere cap, then
        // leaf-scale panels around them. The leaves carry the silhouette;
        // the spheres carry the volume.
        let leaf = |index: usize| {
            let shade = 0.88 + 0.05 * (index % 5) as f32;
            section(
                [
                    seed.foliage[0] * shade,
                    seed.foliage[1] * shade,
                    seed.foliage[2] * shade,
                ],
                0.92,
                0.0,
                MaterialForm {
                    kind: MaterialForm::WEAVE,
                    depth: 0.45,
                    scale: 6.0,
                    anisotropy: 0.0,
                },
            )
        };
        for index in 0..8 {
            let z = 1.5 + index as f32 * 2.3;
            let x = x0 - 2.4;
            let y = 3.7 + 0.18 * (index % 3) as f32;
            spheres.push(Sphere {
                center: [x, y, z],
                radius: 1.15 + 0.10 * (index % 3) as f32,
                material: PhysicalMaterial {
                    albedo: seed.foliage,
                    roughness: 0.92,
                    ..Default::default()
                },
                surface: None,
            });
            for slot in 0..20 {
                let at = index * 20 + slot;
                let ox = ((at * 7) % 13) as f32 / 13.0 - 0.5;
                let oy = ((at * 5) % 9) as f32 / 9.0 - 0.5;
                let oz = ((at * 3) % 11) as f32 / 11.0 - 0.5;
                let sx = 0.30 + 0.14 * (at % 3) as f32;
                let sz = 0.34 + 0.16 * (at % 4) as f32;
                let left = x + ox * 2.6;
                let low = y + oy * 1.8;
                let near = z + oz * 2.4;
                panels.push(panel(
                    [left, low, near],
                    [left + sx, low + 0.03, near + sz],
                    leaf(at),
                ));
            }
        }
        // Leaf band across the path, above the walker.
        for index in 0..60 {
            let x = x0 + 0.2 + ((index * 7) % 23) as f32 / 23.0 * (w - 0.4);
            let z = ((index * 11) % 47) as f32 / 47.0 * (l - 2.0) + 0.5;
            let y = 4.10 + ((index * 3) % 5) as f32 * 0.10;
            let sx = 0.34 + 0.12 * (index % 3) as f32;
            let sz = 0.38 + 0.14 * (index % 4) as f32;
            panels.push(panel([x, y, z], [x + sx, y + 0.03, z + sz], leaf(index + 7)));
        }
        // Overhead clusters across the path: the top band is leaves.
        for index in 0..6 {
            let x = x0 + 0.40 + (index as f32 / 5.0) * (w - 0.80);
            let z = 0.6 + index as f32 * 3.0;
            spheres.push(Sphere {
                center: [x, 4.35, z],
                radius: 1.00 + 0.10 * (index % 3) as f32,
                material: PhysicalMaterial {
                    albedo: seed.foliage,
                    roughness: 0.92,
                    ..Default::default()
                },
                surface: None,
            });
        }
    }

    // The street outside the left windows: a ground plane and three simple
    // facades. They are outside the room, reached only by the openings.
    panels.push(panel(
        [-28.0, -0.35, -20.0],
        [x0 - 0.2, 0.0, l + 20.0],
        road(),
    ));
    for (index, z) in [3.0f32, 9.0, 15.0].into_iter().enumerate() {
        if open {
            break;
        }
        let tint = match index % 3 {
            0 => [0.56, 0.55, 0.52],
            1 => [0.46, 0.50, 0.55],
            _ => [0.60, 0.56, 0.50],
        };
        panels.push(panel([-16.0, 0.0, z], [-10.0, 3.8, z + 4.2], house(tint)));
    }

    // One source family: the sun is the sky boundary; the lamps are local
    // emitters on the right wall.
    for index in 0..if open { 0 } else { seed.lamps.min(5) } {
        let z = 2.0 + index as f32 * (l - 4.0) / seed.lamps.max(1) as f32;
        let position = [wall.x(0.18), h - 0.30, z];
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
    if open {
        // Path lamps: posts on the open edge, the photograph's street light.
        for z in [4.5f32, 11.5] {
            let x = x1 - 0.35;
            capsules.push(Capsule::new(
                [x, 0.0, z],
                [x, 3.05, z],
                0.055,
                [0.05, 0.05, 0.06],
                0.0,
            ));
            let color = [1.0, 0.86, 0.66];
            lights.push(RoomLight {
                position: [x, 3.0, z],
                color,
                intensity: 2.4,
                radius: 0.12,
                direction: [0.0; 3],
                outer_cos: -1.0,
                inner_cos: -1.0,
                shadows: true,
                caustics: false,
                room: 0,
            });
            spheres.push(Sphere {
                center: [x, 3.05, z],
                radius: 0.16,
                material: PhysicalMaterial {
                    albedo: color,
                    emission: 4.0,
                    ..Default::default()
                },
                surface: None,
            });
        }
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

    let shell_h = if open { 5.0 } else { h };
    let portals = if open {
        // Full-height side aperture and an open roof: the shell is the
        // boundary, so an open path is a portal relation, not missing panels.
        vec![
            Portal {
                min: [x0, 0.0, z0],
                max: [x0, shell_h, z1],
                axis: PortalAxis::X,
                openness: 1.0,
            },
            Portal {
                min: [x0, shell_h, z0],
                max: [x1, shell_h, z1],
                axis: PortalAxis::Y,
                openness: 1.0,
            },
        ]
    } else {
        // One opening in the base shell: the whole window band on the left.
        // Split/bind: the boundary is cut, then the mullions rebind it as bays.
        vec![Portal {
            min: [x0, 0.95, 0.0],
            max: [x0, 2.35, z1],
            axis: PortalAxis::X,
            openness: 1.0,
        }]
    };
    let sectors = vec![([x0, 0.0, z0], [x1, shell_h, z1])];
    let scene = RoomScene {
        residual: None,
        observed: None,
        camera: RoomCamera {
            position: [seed.camera_x, seed.camera_height, 0.2],
            yaw: seed.camera_yaw,
            pitch: seed.camera_pitch,
            fov_deg: seed.camera_fov,
        },
        room_min: [x0, 0.0, z0],
        room_max: [x1, shell_h, z1],
        lights: Vec::new(),
        panels: Vec::new(),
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
        spheres: Vec::new(),
        capsules: Vec::new(),
        side_room: None,
        portal: None,
        sectors: Vec::new(),
        portals: Vec::new(),
        sky: Some(sky),
        terrain: None,
        page_snapshot: None,
    };
    SectionSet {
        panels,
        capsules,
        spheres,
        lights,
        portals,
        sectors,
        side: seed.side,
    }
    .compile(scene)
}

/// Reflect the complex in x about the corridor centreline: an isometry, not a
/// second grammar. The red region's wall is observed, so the same sections can
/// sit on either side while identity stays provenance.
fn mirror_scene(scene: &mut RoomScene) {
    let centre = (scene.room_min[0] + scene.room_max[0]) * 0.5;
    let flip = |x: f32| 2.0 * centre - x;
    let bounds = |min: &mut [f32; 3], max: &mut [f32; 3]| {
        let a = flip(min[0]);
        let b = flip(max[0]);
        min[0] = a.min(b);
        max[0] = a.max(b);
    };
    for panel in &mut scene.panels {
        bounds(&mut panel.min, &mut panel.max);
    }
    for light in &mut scene.lights {
        light.position[0] = flip(light.position[0]);
        light.direction[0] = -light.direction[0];
    }
    for sphere in &mut scene.spheres {
        sphere.center[0] = flip(sphere.center[0]);
    }
    for capsule in &mut scene.capsules {
        capsule.a[0] = flip(capsule.a[0]);
        capsule.b[0] = flip(capsule.b[0]);
    }
    scene.camera.position[0] = flip(scene.camera.position[0]);
    scene.camera.yaw = -scene.camera.yaw;
    let (mut lo, mut hi) = (scene.room_min, scene.room_max);
    bounds(&mut lo, &mut hi);
    scene.room_min = lo;
    scene.room_max = hi;
    for (min, max) in &mut scene.sectors {
        bounds(min, max);
    }
    for portal in &mut scene.portals {
        bounds(&mut portal.min, &mut portal.max);
    }
    if let Some(sky) = &mut scene.sky {
        sky.sun_direction[0] = -sky.sun_direction[0];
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
            scene.panels.len() < 900,
            "a corridor stays a finite section list with detail"
        );
        assert_eq!(scene.sectors.len(), 1);
        assert!(
            scene
                .panels
                .iter()
                .any(|panel| panel.material.form.kind == MaterialForm::CORRUGATED)
        );
        assert!(
            scene
                .panels
                .iter()
                .any(|panel| panel.material.form.kind == MaterialForm::CONCRETE)
        );
        assert!(
            scene
                .panels
                .iter()
                .any(|panel| panel.material.form.kind == MaterialForm::WEAVE)
        );
    }

    #[test]
    fn wall_stack_faces_are_distinct_and_meet_the_floor() {
        let stack = WallStack::new(1.4);
        let mut faces = stack.faces();
        faces.sort_by(f32::total_cmp);
        for pair in faces.windows(2) {
            assert!(
                (pair[1] - pair[0]).abs() > 1.0e-4,
                "coplanar wall faces: {} and {}",
                pair[0],
                pair[1]
            );
        }
        let floor = Plane3::new([0.0, 1.0, 0.0], 0.0).expect("floor plane");
        let line = stack.base.meet(&floor).expect("wall/floor line");
        let direction = line.unit_direction();
        assert!(direction[2].abs() > 0.999, "line direction {direction:?}");
    }

    #[test]
    fn seed_changes_the_sections() {
        let a = build(&CorridorSeed::neutral());
        let b = build(&CorridorSeed::reference());
        assert_ne!(a.panels.len(), b.panels.len());
        assert_ne!(a.lights.len(), b.lights.len());
    }
}
