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

use crate::section::{Patch, SectionSet, panel};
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

/// A tree: recursive capsule branches, then leaf clusters at every tip. The
/// branch law is the tree's identity; the leaves are its boundary.
fn tree(
    sections: &mut SectionSet,
    base: [f32; 3],
    height: f32,
    radius: f32,
    foliage: [f32; 3],
    index: usize,
) {
    let mut tips = Vec::new();
    grow(
        sections,
        base,
        [base[0] - 0.05, height, base[2] + 0.15],
        radius,
        2,
        &mut tips,
        index,
    );
    let mut at = index * 97;
    for tip in &tips {
        for _ in 0..24 {
            let h = at;
            at += 1;
            let ox = ((h * 7) % 13) as f32 / 13.0 - 0.5;
            let oy = ((h * 5) % 9) as f32 / 9.0 - 0.5;
            let oz = ((h * 3) % 11) as f32 / 11.0 - 0.5;
            let sx = 0.28 + 0.12 * (h % 3) as f32;
            let sz = 0.32 + 0.14 * (h % 4) as f32;
            let x = tip[0] + ox * 1.9;
            let y = tip[1] + oy * 1.3;
            let z = tip[2] + oz * 1.9;
            let warm = 0.92 + 0.04 * (h % 4) as f32;
            let color = if h % 8 == 0 {
                [0.30, 0.34, 0.11]
            } else {
                [
                    (foliage[0] * warm).min(1.0),
                    (foliage[1] * warm).min(1.0),
                    (foliage[2] * warm).min(1.0),
                ]
            };
            sections.panel(panel(
                [x, y, z],
                [x + sx, y + 0.025, z + sz],
                section(
                    color,
                    0.94,
                    0.0,
                    MaterialForm {
                        kind: MaterialForm::WEAVE,
                        depth: 0.48,
                        scale: 7.0,
                        anisotropy: 0.0,
                    },
                ),
            ));
        }
    }
}

fn grow(
    sections: &mut SectionSet,
    base: [f32; 3],
    tip: [f32; 3],
    radius: f32,
    depth: u32,
    tips: &mut Vec<[f32; 3]>,
    index: usize,
) {
    sections.capsule(Capsule::new(base, tip, radius, [0.14, 0.10, 0.07], 0.0));
    if depth == 0 {
        tips.push(tip);
        return;
    }
    let lean = ((index * 3 + depth as usize) % 5) as f32 * 0.06 - 0.12;
    grow(
        sections,
        tip,
        [tip[0] - 0.55 + lean, tip[1] + 0.72, tip[2] - 0.38],
        radius * 0.62,
        depth - 1,
        tips,
        index + 1,
    );
    grow(
        sections,
        tip,
        [tip[0] + 0.52 + lean, tip[1] + 0.80, tip[2] + 0.42],
        radius * 0.58,
        depth - 1,
        tips,
        index + 1,
    );
}

/// Build the seed's sections plus the pursuit's patches. Patches are real
/// boundary sections, not decals: they occlude and cast shadows like any
/// other panel, and carry their inferred provenance in the report.
pub fn build_with_patches(seed: &CorridorSeed, patches: &[Patch]) -> RoomScene {
    let mut scene = build(seed);
    for patch in patches {
        if let Some((a, b, radius)) = patch.stroke {
            scene
                .capsules
                .push(Capsule::new(a, b, radius, patch.albedo, 0.0));
        } else {
            scene.panels.push(Panel {
                min: patch.min,
                max: patch.max,
                material: patch.material.unwrap_or(MaterialSection {
                    albedo: patch.albedo,
                    roughness: 0.90,
                    ..MaterialSection::default()
                }),
            });
        }
    }
    scene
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
    // One support, two projections. Per-section activity is the level set;
    // there is no genre flag.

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
    // The roof is bright galvanised sheet: metallic and glossy enough to carry
    // the window sheen, unlike the matte wall paint.
    let ceiling_sheet = if seed.ceiling_pitch > 0.0 {
        seed.ceiling_pitch
    } else {
        seed.surface_pitch
    };
    let ceiling_skin = || steel([0.52, 0.51, 0.48], 0.20, 0.90, ceiling_sheet, 0.30);
    // The structural ribs are dark steel, not painted panel faces. Only the
    // lower lip is bright.
    let ceiling_rib = || section([0.095, 0.095, 0.105], 0.62, 0.20, MaterialForm::default());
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
    let cage = || section([0.62, 0.62, 0.64], 0.16, 0.85, MaterialForm::default());
    // The gap between bars is the enamel in the bar's shadow. Model it as a
    // dark recess section on the enamel face, not a brighter red gap.
    let cage_gap = || section([0.025, 0.020, 0.020], 0.68, 0.12, MaterialForm::default());
    // Rails are dark drawn steel; only the vertical bars catch the light.
    let cage_rail = || section([0.010, 0.010, 0.012], 0.66, 0.15, MaterialForm::default());
    let cage_back = || section([0.040, 0.040, 0.048], 0.70, 0.10, MaterialForm::default());
    // The bar's leading edge is a polished strip: one sharp highlight, not a
    // brighter whole bar.
    let cage_edge = || section([0.95, 0.95, 0.96], 0.40, 0.20, MaterialForm::default());
    let sign_joint = || {
        let mut color = enamel();
        for channel in &mut color {
            *channel *= 0.58;
        }
        section(color, 0.52, 0.10, MaterialForm::default())
    };
    let ceiling_lip = || section([0.52, 0.52, 0.54], 0.30, 0.35, MaterialForm::default());
    let ceiling_purlin = || section([0.36, 0.36, 0.38], 0.40, 0.30, MaterialForm::default());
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

    let mut sections = SectionSet::new(seed.side);
    // Floor, ceiling, and the far end.
    sections.panel(panel([x0, 0.0, z0], [x1, 0.04, z1], concrete()));
    // Threshold: a tactile band and a drainage grate. They are sections of the
    // entrance, not decals; the band's weave is the same bump form as cloth.
    sections.panel(panel(
        [x0 + 0.05, 0.041, 1.95],
        [x1 - 0.05, 0.055, 2.25],
        tactile(),
    ));
    sections.panel(panel(
        [x0 + 0.05, 0.041, 2.40],
        [x0 + 0.95, 0.047, 2.85],
        grate(),
    ));
    // A grate needs a rim and real slats; one dark sheet reads as a hole.
    for slot in 0..8 {
        let z = 2.44 + slot as f32 * 0.052;
        sections.panel(panel(
            [x0 + 0.05, 0.048, z],
            [x0 + 0.95, 0.058, z + 0.022],
            rib_metal(),
        ));
    }
    sections.panel(panel(
        [x0 + 0.05, 0.041, 2.40],
        [x0 + 0.10, 0.060, 2.85],
        rib_metal(),
    ));
    sections.panel(panel(
        [x0 + 0.90, 0.041, 2.40],
        [x0 + 0.95, 0.060, 2.85],
        rib_metal(),
    ));
    sections.set_activity(seed.roof);
    sections.panel(panel([x0, h - 0.04, z0], [x1, h, z1], ceiling_skin()));
    // The sheet fold at the calibrated pitch: a real dark groove under the
    // bright sheet. At 0.164 m the page projection resolves it; the material
    // form alone sits below the silhouette. Only a Sheen proposal carries the
    // pitch, so a smooth ceiling is not given invented ribs.
    if seed.ceiling_pitch > 0.0 {
        let sheet_step = seed.ceiling_pitch;
        let sheet_ribs = ((z1 - z0 - 0.2) / sheet_step).floor() as usize;
        for index in 0..sheet_ribs.min(160) {
            let z = z0 + 0.1 + index as f32 * sheet_step;
            sections.panel(panel(
                [x0, h - 0.052, z],
                [x1, h - 0.044, z + 0.014],
                ceiling_rib(),
            ));
        }
    }
    sections.set_activity(1.0);
    // The far wall sits just inside the shell so no shell brick shows around
    // the exit.
    sections.panel(panel([x0, 0.0, z1 - 0.06], [x1, h, z1], dark_metal()));
    sections.panel(panel(
        [-0.75, 0.0, z1 - 0.08],
        [0.75, 2.45, z1 - 0.02],
        exit(),
    ));

    // Right wall: gray container steel along the whole length; the enamel
    // sign is a bounded segment, not the whole surface.
    let wall = WallStack::new(x1);
    sections.panel(panel(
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
        sections.panel(panel(
            [wall.x(wall.enamel.front), sign_low, sign_start],
            [wall.x(wall.enamel.back), sign_high, sign_end],
            sign(),
        ));
        let sign_pitch = (seed.rib_pitch * 1.35).max(0.55);
        let sign_ribs = ((sign_end - sign_start - 0.2) / sign_pitch).floor() as usize;
        for index in 0..sign_ribs.min(MAX_SIGN_RIBS) {
            let z = sign_start + 0.1 + index as f32 * sign_pitch;
            sections.panel(panel(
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
            sections.panel(panel(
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
            sections.panel(panel(
                [wall.x(wall.cage.front), sign_low + 0.04, z],
                [wall.x(wall.cage.back), sign_high - 0.04, z + 0.068],
                cage(),
            ));
            sections.panel(panel(
                [wall.x(wall.cage.back) - 0.002, sign_low + 0.04, z],
                [wall.x(wall.cage.back), sign_high - 0.04, z + 0.068],
                cage_back(),
            ));
            sections.panel(panel(
                [wall.x(wall.cage.front) - 0.002, sign_low + 0.04, z + 0.056],
                [wall.x(wall.cage.front), sign_high - 0.04, z + 0.068],
                cage_edge(),
            ));
            // The gap stops below the cage's upper fifth: the top of the
            // red wall keeps bouncing light to the ceiling.
            let gap_high =
                sign_low + 0.04 + (sign_high - sign_low - 0.08) * 0.80f32;
            sections.panel(panel(
                [wall.x(wall.enamel.front + 0.002), sign_low + 0.04, z + 0.068],
                [wall.x(wall.enamel.front + 0.006), gap_high, z + 0.100],
                cage_gap(),
            ));
        }
        sections.panel(panel(
            [wall.x(wall.rail.front), sign_high - 0.10, sign_start + 0.05],
            [wall.x(wall.rail.back), sign_high - 0.04, sign_end - 0.05],
            cage_rail(),
        ));
        sections.panel(panel(
            [wall.x(wall.rail.front), sign_low + 0.02, sign_start + 0.05],
            [wall.x(wall.rail.back), sign_low + 0.08, sign_end - 0.05],
            cage_rail(),
        ));
        // Mid-height cage rails: structural horizontals beyond the frame.
        for y in [sign_low + 0.85, sign_low + 1.55] {
            sections.panel(panel(
                [wall.x(wall.cage.front), y, sign_start + 0.05],
                [wall.x(wall.cage.back), y + 0.05, sign_end - 0.05],
                cage_rail(),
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
        sections.panel(panel(
            [wall.x(wall.near_rib.front), 0.0, z],
            [wall.x(wall.near_rib.back), h, z + 0.05],
            rib_metal(),
        ));
    }

    // Left wall: a low sill and a high header; the openings between the
    // mullions are the sky boundary. Open air replaces it with a hedge.
    sections.set_activity(seed.roof);
    sections.panel(panel([x0, 0.0, z0], [x0 + 0.07, 0.9, z1], dark_metal()));
    sections.panel(panel([x0, 2.4, z0], [x0 + 0.07, h, z1], dark_metal()));
    let bay_pitch = seed.bay_pitch.max(1.2);
    let bays = ((l - 1.0) / bay_pitch).floor() as usize;
    for index in 0..=bays.min(MAX_BAYS) {
        let z = (index as f32 * bay_pitch).min(l - 0.10);
        sections.panel(panel([x0, 0.0, z], [x0 + 0.09, h, z + 0.09], mullion()));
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
                sections.panel(panel([x0, 0.9, from], [x0 + 0.07, 2.4, to], mullion()));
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
            sections.panel(panel(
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
            sections.panel(panel(
                [x0, 1.62, z - 0.04],
                [x0 + 0.08, 1.70, z + 0.04],
                mullion(),
            ));
        }
    }
    sections.set_activity(1.0);

    // Ceiling ribs: the strip shadows on the floor come from these.
    sections.set_activity(seed.roof);
    let rib_pitch = seed.rib_pitch.max(0.55);
    let ribs = ((l - 0.8) / rib_pitch).floor() as usize;
    for index in 0..ribs.min(MAX_RIBS) {
        let z = 0.3 + index as f32 * rib_pitch;
        let rib_width = (rib_pitch * 0.42).clamp(0.16, 0.26);
        sections.panel(panel(
            [x0, h - seed.rib_depth, z],
            [x1, h - 0.04, z + rib_width],
            ceiling_rib(),
        ));
        // The measured broad rib carries a bright lower lip: a real
        // silhouette edge, not a brighter whole fin.
        sections.panel(panel(
            [x0, h - seed.rib_depth, z],
            [x1, h - seed.rib_depth + 0.018, z + rib_width],
            ceiling_lip(),
        ));
        // Lamella profile: three fins under the measured rib. The stepped
        // underside adds repeated silhouette edges and a finer shadow train.
        for step in 0..4 {
            let inset = rib_width * (0.16 + 0.21 * step as f32);
            sections.panel(panel(
                [x0, h - seed.rib_depth - 0.022, z + inset],
                [x1, h - seed.rib_depth + 0.004, z + inset + 0.008],
                ceiling_lip(),
            ));
        }
        // Secondary rib between the measured broad ribs.
        let z2 = z + rib_pitch * 0.5;
        if z2 < l - 0.2 {
            sections.panel(panel(
                [x0, h - seed.rib_depth * 0.55, z2],
                [x1, h - 0.04, z2 + rib_width * 0.55],
                ceiling_rib(),
            ));
        }
    }
    // Longitudinal purlins: the ceiling is a grid, not a single rib train.
    for fraction in [0.22f32, 0.50, 0.78] {
        let x = x0 + w * fraction;
        sections.panel(panel(
            [x - 0.05, h - seed.rib_depth * 0.8, z0],
            [x + 0.05, h - 0.04, z1],
            ceiling_purlin(),
        ));
    }
    sections.set_activity(1.0);

    // Slab joints on the floor (a section line, not a texture).
    let mut z = 2.4;
    while z < l - 0.5 {
        sections.panel(panel(
            [x0, 0.041, z - 0.015],
            [x1, 0.046, z + 0.015],
            dark_metal(),
        ));
        z += 2.4;
    }

    sections.set_activity(seed.open_side);
        // Hedge: the open edge's low boundary, sectioned along z.
        let hedge_pitch = 1.35f32;
        let hedge_count = ((l - 0.4) / hedge_pitch).floor() as usize;
        for index in 0..hedge_count.min(24) {
            let z = 0.4 + index as f32 * hedge_pitch;
            let top = 0.72 + 0.09 * (index % 3) as f32;
            let scale = 0.72 + 0.07 * (index % 4) as f32;
            sections.panel(panel(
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
                sections.panel(panel(
                    [x0 - 0.90, 0.0, z + 0.2],
                    [x0 - 0.35, top * 0.82, z + hedge_pitch - 0.2],
                    hedge_mat(),
                ));
            }
        }
        // People: a capsule chain, not a mesh. Two figures at the path's far
        // end, where the photograph carries walkers. The gait is a phase; the
        // pose is static at t = 0.
        let person = |sections: &mut SectionSet, base: [f32; 3], phase: f32, coat: [f32; 3]| {
            let (sx, _cx) = phase.sin_cos();
            let hip = [base[0], 0.92, base[2]];
            let shoulder = [base[0], 1.48, base[2]];
            sections.capsule(Capsule::new(hip, shoulder, 0.13, coat, 0.0));
            sections.sphere(Sphere {
                center: [base[0], 1.62, base[2]],
                radius: 0.11,
                material: PhysicalMaterial {
                    albedo: [0.32, 0.22, 0.16],
                    roughness: 0.9,
                    ..Default::default()
                },
                surface: None,
            });
            // Legs and arms are the same chain relation, out of phase.
            for side in [-1.0f32, 1.0] {
                let swing = sx * 0.12 * side;
                sections.capsule(Capsule::new(
                    [base[0] + side * 0.07, 0.90, base[2]],
                    [base[0] + side * 0.07 + swing, 0.02, base[2] + swing],
                    0.055,
                    [0.10, 0.10, 0.12],
                    0.0,
                ));
                sections.capsule(Capsule::new(
                    [base[0] + side * 0.16, 1.42, base[2]],
                    [base[0] + side * 0.20 - swing * 0.6, 1.03, base[2] + swing * 0.6],
                    0.045,
                    coat,
                    0.0,
                ));
            }
        };
        person(
            &mut sections,
            [-0.25, 0.0, 16.8],
            0.4,
            [0.10, 0.11, 0.14],
        );
        person(
            &mut sections,
            [0.30, 0.0, 17.3],
            2.1,
            [0.55, 0.16, 0.12],
        );

        // Trees: recursive branch law, leaf clusters at the tips.
        for (index, z) in [2.4f32, 6.6, 10.9, 15.1].into_iter().enumerate() {
            let x = x0 - 2.1 - 0.2 * (index % 2) as f32;
            tree(&mut sections, [x, 0.0, z], 2.45, 0.14, seed.foliage, index);
            sections.sphere(Sphere {
                center: [x - 0.2, 3.55, z + 0.25],
                radius: 0.95,
                material: PhysicalMaterial {
                    albedo: seed.foliage,
                    roughness: 0.92,
                    ..Default::default()
                },
                surface: None,
            });
        }
        // A small leaf band over the path: the photograph's overhang.
        for index in 0..40 {
            let x = x0 + 0.2 + ((index * 7) % 23) as f32 / 23.0 * (w - 0.4);
            let z = ((index * 11) % 47) as f32 / 47.0 * (l - 1.0) + 0.2;
            let y = 4.10 + ((index * 3) % 5) as f32 * 0.09;
            let sx = 0.34 + 0.12 * (index % 3) as f32;
            let sz = 0.38 + 0.14 * (index % 4) as f32;
            let warm = 0.92 + 0.04 * (index % 4) as f32;
            sections.panel(panel(
                [x, y, z],
                [x + sx, y + 0.025, z + sz],
                section(
                    [
                        (seed.foliage[0] * warm).min(1.0),
                        (seed.foliage[1] * warm).min(1.0),
                        (seed.foliage[2] * warm).min(1.0),
                    ],
                    0.94,
                    0.0,
                    MaterialForm {
                        kind: MaterialForm::WEAVE,
                        depth: 0.45,
                        scale: 7.0,
                        anisotropy: 0.0,
                    },
                ),
            ));
        }
    sections.set_activity(1.0);

    // The street outside the left windows: a ground plane and three simple
    // facades. They are outside the room, reached only by the openings.
    sections.panel(panel(
        [-28.0, -0.35, -20.0],
        [x0 - 0.2, 0.0, l + 20.0],
        road(),
    ));
    sections.set_activity(seed.roof);
    for (index, z) in [3.0f32, 9.0, 15.0].into_iter().enumerate() {
        let tint = match index % 3 {
            0 => [0.56, 0.55, 0.52],
            1 => [0.46, 0.50, 0.55],
            _ => [0.60, 0.56, 0.50],
        };
        sections.panel(panel([-16.0, 0.0, z], [-10.0, 3.8, z + 4.2], house(tint)));
    }
    sections.set_activity(1.0);

    // One source family: the sun is the sky boundary; the lamps are local
    // emitters on the right wall.
    sections.set_activity(seed.roof);
    for index in 0..seed.lamps.min(5) {
        let z = 2.0 + index as f32 * (l - 4.0) / seed.lamps.max(1) as f32;
        let position = [wall.x(0.18), h - 0.30, z];
        let color = [1.0, 0.82, 0.55];
        sections.light(RoomLight {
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
        sections.sphere(Sphere {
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
    sections.set_activity(seed.open_side);
        // Path lamps: posts on the open edge, the photograph's street light.
        for z in [4.5f32, 11.5] {
            let x = x1 - 0.35;
            sections.capsule(Capsule::new(
                [x, 0.0, z],
                [x, 3.05, z],
                0.055,
                [0.05, 0.05, 0.06],
                0.0,
            ));
            let color = [1.0, 0.86, 0.66];
            sections.light(RoomLight {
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
            sections.sphere(Sphere {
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
    sections.set_activity(1.0);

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

    let shell_h = h + (5.0 - h) * seed.open_side.clamp(0.0, 1.0);
    let portals = vec![
        // The window band: open only in the roofed projection.
        Portal {
            min: [x0, 0.95, 0.0],
            max: [x0, 2.35, z1],
            axis: PortalAxis::X,
            openness: seed.roof.clamp(0.0, 1.0),
        },
        // The open edge and roof: open only in the outdoor projection.
        Portal {
            min: [x0, 0.0, z0],
            max: [x0, shell_h, z1],
            axis: PortalAxis::X,
            openness: seed.open_side.clamp(0.0, 1.0),
        },
        Portal {
            min: [x0, shell_h, z0],
            max: [x1, shell_h, z1],
            axis: PortalAxis::Y,
            openness: seed.open_side.clamp(0.0, 1.0),
        },
    ];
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
            relief_reflections: true,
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
    sections.relations(portals, sectors);
    sections.compile(scene)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sheen_pitch_adds_sheet_ribs_and_zero_adds_none() {
        let mut seed = CorridorSeed::reference();
        let plain = build(&seed).panels.len();
        seed.ceiling_pitch = 0.164;
        let ribbed = build(&seed).panels.len();
        assert!(
            ribbed >= plain + 100,
            "sheen ribs: plain {plain}, ribbed {ribbed}"
        );
        seed.ceiling_pitch = 0.0;
        assert_eq!(build(&seed).panels.len(), plain);
    }

    #[test]
    fn half_activity_becomes_a_half_aperture_section() {
        let mut seed = CorridorSeed::reference();
        seed.roof = 0.5;
        seed.open_side = 0.0;
        let scene = build(&seed);
        assert!(
            !scene.options.fractional_apertures.is_empty(),
            "a half-present section must leave a fractional support aperture"
        );
        let (_, _, fraction) = scene.options.fractional_apertures[0];
        assert!((fraction - 0.5).abs() < 1.0e-5);
    }

    #[test]
    fn fractional_support_fields_reach_the_portals() {
        let mut seed = CorridorSeed::reference();
        seed.roof = 0.5;
        seed.open_side = 0.5;
        let scene = build(&seed);
        assert!(
            scene
                .portals
                .iter()
                .any(|portal| (portal.openness - 0.5).abs() < 1.0e-5),
            "a 0.5 support field must reach the aperture relation"
        );
    }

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
