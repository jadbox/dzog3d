//! The pavilion family as one Holon blueprint.
//!
//! This is the Rust port of the fitted Python courtyard. The bay is a `Pga3`
//! translator orbit, the posts are `Line3`s carried by that orbit, and the
//! siding laps are `Plane3` offsets of the fitted wall. The visible panels and
//! the structural complex are projections of the same parts, so there is no
//! second geometry store.

use rheo_dzog::provenance::Origin;
use rheo_dzog::{Line3, Pga3, Plane3};

use crate::blueprint::{
    BlueprintMaterial, BlueprintProjection, HolonBlueprint, HolonForm, HolonPart,
};

/// How far the generated site opens past the quay on the water side.
const WATER_SPAN: f32 = 12.0;
const TERRACE_BAY_DEPTH: f32 = 10.5;

/// Fitted pavilion parameters. Values are metres in the render frame.
#[derive(Clone, Copy, Debug)]
pub struct PavilionParams {
    pub floor: f32,
    pub wall_x: f32,
    pub roof_y: f32,
    pub room_min: [f32; 3],
    pub room_max: [f32; 3],
    pub post_rows: [f32; 2],
    pub bay: f32,
    pub bays: u32,
    pub start_z: f32,
    pub post_radius: f32,
    pub siding_pitch: f32,
    pub siding_count: u32,
    pub court: [f32; 4],
    /// Additional court modules carried beyond the fitted court. Each repeats
    /// the court boundary, gate, path, pergola and lantern relations at the
    /// fitted depth. Zero is the observed family.
    pub extension_courts: u32,
    /// Generated courts carry a tree and grass when the field has the budget
    /// for understory. The residual diagnostic leaves them out so its measured
    /// coverage budget is unchanged.
    pub extension_detail: bool,
    /// Replace one 2.7 m extension hedge run with the contact-field shell.
    pub contact_hedge: bool,
    /// Observed hedge p-set heat in [0, 1]; 0 disables the contact shell.
    pub contact_heat: f32,
    /// Normalized observed hedge p-sets `[u, v, heat, r, g, b]`.
    pub contact_p_sets: [[f32; 6]; 8],
    pub contact_p_set_count: u32,
    /// Append the open lake terrace beyond the generated courts.
    pub terrace_bay: bool,
    /// The site's open side: 0 is the enclosed reference, +1 opens the
    /// generated courts to water on +x, -1 on -x. The water, quay and far
    /// shore are one site relation, not a prop list.
    pub water_side: f32,
    /// Support cell of the generated complex. The seed's own cell is the
    /// default; 0.5 m doubles the 48 m pack window to 96 m.
    pub support_cell: f32,
    /// Observed material p-sets: wood, stone and leaf albedo.
    pub wood_albedo: [f32; 3],
    pub stone_albedo: [f32; 3],
    pub leaf_albedo: [f32; 3],
}

impl PavilionParams {
    /// Move the family to the render datum. The raw fit floor is -1.365; the
    /// observed/walk datum is -1.33, so the public bundle uses +0.035.
    pub fn shifted_y(mut self, shift: f32) -> Self {
        self.floor += shift;
        self.roof_y += shift;
        self.room_min[1] += shift;
        self.room_max[1] += shift;
        self
    }

    /// The 2026-12-12 film-run fit.
    pub fn fitted() -> Self {
        Self {
            floor: -1.365,
            wall_x: 1.475,
            roof_y: 2.288,
            room_min: [-4.4, -1.6, -22.4],
            room_max: [4.0, 2.8, 0.45],
            post_rows: [-1.06, 1.155],
            bay: 2.5,
            bays: 6,
            start_z: -1.9,
            post_radius: 0.13,
            siding_pitch: 0.36,
            siding_count: 10,
            court: [-4.4, -22.4, 4.0, -15.2],
            extension_courts: 0,
            extension_detail: false,
            contact_hedge: false,
            contact_heat: 0.0,
            contact_p_sets: [[0.0; 6]; 8],
            contact_p_set_count: 0,
            water_side: 0.0,
            terrace_bay: false,
            support_cell: 0.25,
            wood_albedo: [0.30, 0.25, 0.20],
            stone_albedo: [0.26, 0.25, 0.23],
            leaf_albedo: [0.07, 0.14, 0.06],
        }
    }

    /// Derive the structural parameters from the video seed. The bay pitch is
    /// the strongest structural motor; materials are the observed warm, neutral
    /// and foliage p-set clusters; the support cell is the seed's own scale.
    pub fn from_seed(seed: &rheo_dzog::implicate::ImplicateSeed) -> Self {
        let mut params = Self::fitted();
        params.support_cell = seed.support_cell.clamp(0.25, 0.5);
        // The fitted bay is the prior. A seed motor may confirm it within half
        // a metre; the raw histogram's strongest 3-D mode is a court diagonal,
        // not the colonnade pitch, so it may not override the fit.
        let prior = params.bay;
        let mut best = f32::INFINITY;
        for motor in &seed.motors {
            if motor.scale < 2 {
                continue;
            }
            let horizontal = motor.translation[0].abs().max(motor.translation[2].abs());
            let delta = (horizontal - prior).abs();
            if horizontal >= 1.5 && delta < 0.5 && delta < best {
                best = delta;
                params.bay = horizontal;
            }
        }
        params.bays =
            (((params.room_max[2] - params.room_min[2]) / params.bay).round() as u32).clamp(2, 12);
        let mut warm = 0.0f32;
        let mut neutral = 0.0f32;
        let mut leaf = 0.0f32;
        for material in &seed.materials {
            let [r, g, b] = material.albedo;
            let foliage = (g - r.max(b)).max(0.0) * material.weight;
            if g > r && g > b && g - r.max(b) > 0.04 && foliage > leaf {
                leaf = foliage;
                params.leaf_albedo = material.albedo;
            }
            let warmth = (r - b).max(0.0) * material.weight;
            if r > g && g > b && r - b > 0.06 && warmth > warm {
                warm = warmth;
                params.wood_albedo = material.albedo;
            }
            let spread = r.max(g).max(b) - r.min(g).min(b);
            let luminance = 0.2126 * r + 0.7152 * g + 0.0722 * b;
            if spread < 0.05
                && (luminance - 0.45).abs() < 0.12
                && material.weight > 0.01
                && material.weight > neutral
            {
                neutral = material.weight;
                params.stone_albedo = material.albedo;
            }
        }
        params
    }

    /// Repeat the fitted court behind its far gate. The observed module is
    /// always module 0; this is the generated level, not a moved copy.
    pub fn extended(mut self, courts: u32) -> Self {
        self.extension_courts = courts;
        self
    }

    /// Give the generated courts their tree and grass understory.
    pub fn detailed(mut self, detail: bool) -> Self {
        self.extension_detail = detail;
        self
    }

    /// Open the generated courts to water on one side. The side is a site
    /// relation: the quay, water and far shore are projections of it.
    pub fn with_water(mut self, side: f32) -> Self {
        self.water_side = side.signum();
        self
    }

    /// Replace one extension hedge run with the contact-field shell.
    pub fn with_contact_hedge(mut self, heat: f32) -> Self {
        self.contact_heat = heat.clamp(0.0, 1.0);
        self.contact_hedge = self.contact_heat > 0.0;
        self
    }

    /// Carry the normalized observed hedge p-sets into the contact field.
    pub fn with_contact_p_sets(mut self, p_sets: [[f32; 6]; 8], count: u32) -> Self {
        self.contact_p_sets = p_sets;
        self.contact_p_set_count = count.min(8);
        self
    }

    /// Append the open lake terrace beyond the generated courts.
    pub fn with_terrace_bay(mut self) -> Self {
        self.terrace_bay = true;
        self
    }
}

fn material(albedo: [f32; 3], roughness: f32, form: u32) -> BlueprintMaterial {
    // Relief depth and feature scale are the material's own form, not a
    // renderer setting: wood grain is finer and deeper than troweled stone.
    let (depth, scale, anisotropy) = match form {
        rheo_dzog::material::MaterialForm::WOOD => (0.055, 3.0, 0.75),
        rheo_dzog::material::MaterialForm::WEAVE => (0.030, 5.0, 0.50),
        rheo_dzog::material::MaterialForm::CONCRETE => (0.070, 2.0, 0.20),
        _ => (0.030, 1.0, 0.30),
    };
    BlueprintMaterial {
        albedo,
        roughness,
        emission: 0.0,
        pattern: match form {
            rheo_dzog::material::MaterialForm::WOOD => 0,
            rheo_dzog::material::MaterialForm::WEAVE => 1,
            rheo_dzog::material::MaterialForm::BRICK => 3,
            rheo_dzog::material::MaterialForm::TILE => 4,
            _ => 2,
        },
        form: rheo_dzog::material::MaterialForm {
            kind: form,
            depth,
            scale,
            anisotropy,
        },
        transmission: 0.0,
        ior: 1.0,
        optical_density: 0.0,
        absorption: [0.0; 3],
    }
}

fn inferred(form: HolonForm, material_id: u32, mat: BlueprintMaterial) -> HolonPart {
    let mut part = HolonPart::new(form, material_id, mat);
    part.provenance = Origin::Inferred;
    part
}

/// One registered heat seed: a point on the one support, its surface normal,
/// the observed colour and the heat that selected it.
#[derive(Clone, Copy, Debug)]
pub struct HeatSeed {
    pub p: [f32; 3],
    pub n: [f32; 3],
    pub color: [f32; 3],
    pub heat: f32,
    /// A residual seed has no registered fitted surface: it grows a free
    /// clump at the observed residual point, with a short stem, instead of a
    /// vine anchored to a fitted panel.
    pub free: bool,
}

fn normalize3(v: [f32; 3]) -> [f32; 3] {
    let length = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if length <= 1.0e-6 {
        [0.0, 1.0, 0.0]
    } else {
        [v[0] / length, v[1] / length, v[2] / length]
    }
}

/// The observed film frame is mirrored in x relative to the raw fitted
/// parameters: the tan siding that appears on the film's right is the raw
/// wall at +x, which the renderer's right-handed camera maps to the image's
/// left. Mirror every x in the family before projection so the inferred
/// pavilion shares the observed chirality. The pack, support, panels and
/// capsules all come from the same mirrored blueprint.
fn mirrored_params(params: &PavilionParams) -> PavilionParams {
    let mut p = *params;
    let (x0, x1) = (p.room_min[0], p.room_max[0]);
    p.room_min[0] = -x1;
    p.room_max[0] = -x0;
    p.wall_x = -p.wall_x;
    p.post_rows = [-p.post_rows[0], -p.post_rows[1]];
    p.court = [-p.court[2], p.court[1], -p.court[0], p.court[3]];
    p.water_side = -p.water_side;
    // The generated courts extend the ground and pack behind the far gate.
    let court_depth = (p.court[3] - p.court[1]).max(0.0);
    p.room_min[2] -= court_depth * p.extension_courts as f32;
    if p.terrace_bay {
        p.room_min[2] -= TERRACE_BAY_DEPTH;
    }
    // The lake is a site beyond the far gate, not a second ground under the
    // fitted pavilion. Open the pack on the water side and below the quay.
    if p.water_side != 0.0 && p.extension_courts > 0 {
        if p.water_side > 0.0 {
            p.room_max[0] += WATER_SPAN;
        } else {
            p.room_min[0] -= WATER_SPAN;
        }
        p.room_min[1] -= 0.5;
    }
    p
}

/// The room bounds the mirrored family actually occupies.
pub fn pavilion_room(params: &PavilionParams) -> ([f32; 3], [f32; 3]) {
    let p = mirrored_params(params);
    (p.room_min, p.room_max)
}

/// A gate is a gap in the hedge relation, framed by the same timber. One
/// frame law serves the fitted court and every generated court.
fn push_gate_frame(
    blueprint: &mut HolonBlueprint,
    params: &PavilionParams,
    z: f32,
    gate_half: f32,
    wood: BlueprintMaterial,
) {
    for x in [-gate_half - 0.18, gate_half] {
        blueprint.push(inferred(
            HolonForm::Box {
                min: [x, params.floor, z - 0.02],
                max: [x + 0.18, params.roof_y + 0.12, z + 0.36],
            },
            3,
            wood,
        ));
    }
    blueprint.push(inferred(
        HolonForm::Box {
            min: [-gate_half - 0.22, params.roof_y + 0.12, z - 0.04],
            max: [gate_half + 0.22, params.roof_y + 0.30, z + 0.38],
        },
        3,
        wood,
    ));
}

/// One generated court module behind the fitted court. The boundary, path,
/// pergola and lantern are the court's relations repeated at its own depth;
/// the module adds to the same blueprint and support, never to a second scene.
#[allow(clippy::too_many_arguments)]
fn push_court_extension(
    blueprint: &mut HolonBlueprint,
    params: &PavilionParams,
    index: u32,
    near_z: f32,
    far_z: f32,
    gate_ahead: bool,
    detail: bool,
    contact_hedge: bool,
    contact_heat: f32,
    iron: BlueprintMaterial,
    leaf: BlueprintMaterial,
    wood: BlueprintMaterial,
    pave: BlueprintMaterial,
    lamp: BlueprintMaterial,
) -> Result<(), String> {
    let gate_half = 1.55;
    let thickness = 0.34;
    let hedge_height = params.floor + 1.55;
    let segment = 0.9;
    // One site relation decides the open side. The hedge yields to the quay;
    // the canopy covers the sheltered side; the shore keeps the view free.
    let shore = params.water_side != 0.0;
    let side = params.water_side;
    let water_x = if side > 0.0 {
        params.court[2]
    } else {
        params.court[0]
    };
    let on_water =
        |center: f32| shore && (center - (water_x - side * thickness * 0.5)).abs() < 0.01;
    let shelter_x = if side > 0.0 {
        params.court[0]
    } else {
        params.court[2] - thickness
    };
    let glazed = shore && index == 0;
    let siding = material([0.42, 0.39, 0.34], 0.90, 1);
    let autumn = material([0.26, 0.09, 0.035], 0.92, 0);
    let amber = material([0.34, 0.18, 0.050], 0.92, 0);

    // One side run is a contact-field shell: relaxed footprint, tapered
    // columns, crown clumps. The rest of the hedge stays a boxed run until the
    // form is proven.
    let contact_end = near_z;
    if contact_hedge && index == 0 && !glazed {
        blueprint.push(inferred(
            HolonForm::ContactHedge {
                min: [params.court[0], far_z],
                max: [params.court[0] + thickness, contact_end],
                y: params.floor,
                height: hedge_height - params.floor,
                cells: [5, 20],
                seed: 700 + index as u64,
                radius: [0.18, 0.08],
                crown: [0.12, 0.08],
                heat: contact_heat,
                p_sets: params.contact_p_sets,
                p_set_count: params.contact_p_set_count,
            },
            5,
            leaf,
        ));
    }
    // Side hedges: clipped volumes with a stepped leaf top, not one extrusion.
    let mut z0 = far_z;
    let mut segment_index = 0u32;
    while z0 < near_z - 0.02 {
        let z1 = (z0 + segment).min(near_z);
        let top = hedge_height + 0.07 * (z0 * 3.1 + index as f32 * 1.7).sin();
        for x in [params.court[0], params.court[2] - thickness] {
            if contact_hedge && index == 0 && x == params.court[0] && z0 < contact_end {
                continue;
            }
            if on_water(x + thickness * 0.5) {
                continue;
            }
            if glazed && (x - shelter_x).abs() < 0.01 {
                continue;
            }
            blueprint.push(inferred(
                HolonForm::Box {
                    min: [x, params.floor, z0],
                    max: [x + thickness, top, z1],
                },
                5,
                leaf,
            ));
        }
        // One clump per segment, alternating sides: the clipped hedge still
        // carries a leaf boundary without a second sphere row on both faces.
        let side = params.court[0]
            + (params.court[2] - params.court[0] - thickness) * (segment_index % 2) as f32;
        let radius = 0.11 + 0.05 * (z0 * 4.7 + index as f32).sin().abs();
        let contact_side =
            contact_hedge && index == 0 && z0 < contact_end && side == params.court[0];
        if !contact_side && !on_water(side + thickness * 0.5) {
            blueprint.push(inferred(
                HolonForm::Sphere {
                    center: [side + thickness * 0.5, top - 0.01, (z0 + z1) * 0.5],
                    radius,
                },
                5,
                leaf,
            ));
        }
        z0 = z1;
        segment_index += 1;
    }

    // The first court's shelter side is the lodge: a glazed band in a timber
    // frame, the film's one built edge against the open shore.
    if glazed {
        let inward = if side > 0.0 { 1.0 } else { -1.0 };
        let (g0, g1) = if inward > 0.0 {
            (shelter_x, shelter_x + 0.14)
        } else {
            (shelter_x + thickness - 0.14, shelter_x + thickness)
        };
        blueprint.push(inferred(
            HolonForm::Box {
                min: [g0, params.floor, far_z],
                max: [g1, params.floor + 0.32, near_z],
            },
            0,
            pave,
        ));
        blueprint.push(inferred(
            HolonForm::Box {
                min: [g0 + 0.02 * inward, params.floor + 0.32, far_z],
                max: [g1 - 0.02 * inward, params.roof_y - 0.18, near_z],
            },
            1,
            siding,
        ));
        // The lodge wall is tan siding with a band of dark windows, not one
        // black sheet. The window face sits on the walk side of the wall.
        let face = if inward > 0.0 { g1 } else { g0 };
        let (w0, w1) = if inward > 0.0 {
            (face - 0.005, face + 0.010)
        } else {
            (face - 0.010, face + 0.005)
        };
        let glass = material([0.10, 0.14, 0.16], 0.18, 0);
        let mut wz = far_z + 0.55;
        while wz < near_z - 0.7 {
            blueprint.push(inferred(
                HolonForm::Box {
                    min: [w0, params.floor + 1.00, wz],
                    max: [w1, params.roof_y - 0.45, wz + 0.62],
                },
                17,
                glass,
            ));
            wz += 1.15;
        }
        blueprint.push(inferred(
            HolonForm::Box {
                min: [g0, params.roof_y - 0.20, far_z],
                max: [g1, params.roof_y, near_z],
            },
            3,
            wood,
        ));
        let mut mz = far_z + 0.35;
        while mz < near_z - 0.2 {
            blueprint.push(inferred(
                HolonForm::Box {
                    min: [g0, params.floor + 0.32, mz],
                    max: [g1, params.roof_y - 0.18, mz + 0.055],
                },
                3,
                wood,
            ));
            mz += 1.15;
        }
        // The lodge corner is a garden, not a wall: a dense autumn shrub in
        // front of the glazing, built from many small leaf boundaries. One
        // hero plant reads at the cut; the rest of the court inherits the law.
        let cx = shelter_x + 1.05;
        let cz = near_z - 1.80;
        for k in 0..16u32 {
            let a = k as f32 * 2.39996;
            let r = 0.52 * ((k as f32 + 0.5) / 16.0).sqrt();
            let px = cx + r * a.cos() * 0.95;
            let pz = cz + r * a.sin() * 0.95;
            let py = params.floor + 0.78 + 0.32 * ((k as f32 * 0.37).sin() * 0.5 + 0.5);
            blueprint.push(inferred(
                HolonForm::Foliage {
                    center: [px, py, pz],
                    radius: 0.09 + 0.04 * ((k as f32 * 1.7).sin() * 0.5 + 0.5),
                },
                5,
                if k % 3 == 0 { amber } else { autumn },
            ));
        }
        blueprint.push(inferred(
            HolonForm::Capsule {
                a: [cx, params.floor, cz],
                b: [cx, params.floor + 0.72, cz],
                radius: 0.045,
                radius_b: 0.035,
                blend: 0.0,
                relief: 0.01,
            },
            3,
            wood,
        ));
        for k in 0..3u32 {
            let t = k as f32;
            blueprint.push(inferred(
                HolonForm::Grass {
                    min: [cx - 0.55 + t * 0.20, cz - 0.75 + t * 0.45],
                    max: [cx + 0.25 + t * 0.20, cz - 0.15 + t * 0.45],
                    y: params.floor,
                    count: 24,
                    seed: 1500 + k as u64,
                    height: [0.28, 0.62],
                    radius: [0.008, 0.013],
                    tip: 0.20,
                    lean: 0.26,
                    color: [0.10, 0.18, 0.05],
                    color_jitter: [0.06, 0.09, 0.02],
                },
                11,
                leaf,
            ));
        }
        // Lap siding above and below the window band, and a cream door with a
        // white notice card: the film's one warm human-scale edge.
        for ly in [0.42, 0.62, 1.96, 2.16] {
            blueprint.push(inferred(
                HolonForm::Box {
                    min: [w0 - 0.004 * inward, params.floor + ly, far_z],
                    max: [w0 + 0.004 * inward, params.floor + ly + 0.035, near_z],
                },
                4,
                BlueprintMaterial {
                    albedo: [
                        siding.albedo[0] * 0.84,
                        siding.albedo[1] * 0.84,
                        siding.albedo[2] * 0.84,
                    ],
                    ..siding
                },
            ));
        }
        let door_z = near_z - 2.35;
        blueprint.push(inferred(
            HolonForm::Box {
                min: [w0, params.floor, door_z],
                max: [w1 + 0.015 * inward, params.floor + 1.98, door_z + 0.90],
            },
            3,
            material([0.56, 0.51, 0.43], 0.85, 1),
        ));
        blueprint.push(inferred(
            HolonForm::Box {
                min: [w0 - 0.004 * inward, params.floor + 1.05, door_z + 0.12],
                max: [w1 + 0.020 * inward, params.floor + 1.78, door_z + 0.74],
            },
            17,
            material([0.10, 0.14, 0.16], 0.18, 0),
        ));
        blueprint.push(inferred(
            HolonForm::Box {
                min: [w0 - 0.008 * inward, params.floor + 1.40, door_z + 0.82],
                max: [w1 + 0.022 * inward, params.floor + 1.62, door_z + 0.88],
            },
            3,
            material([0.76, 0.75, 0.70], 0.90, 4),
        ));
    }

    // Far hedge. A gate ahead is a gap in this hedge, never a new boundary.
    // A water site keeps the sheltered half and lets the lake close the far
    // view, so the loggia ends on water instead of another green wall.
    let top = hedge_height + 0.06 * (far_z * 2.3 + index as f32).sin();
    let shelter_side = |x: f32| !shore || if side > 0.0 { x < 0.0 } else { x > 0.0 };
    if gate_ahead {
        if shelter_side(-gate_half) {
            blueprint.push(inferred(
                HolonForm::Box {
                    min: [params.court[0], params.floor, far_z],
                    max: [-gate_half, top, far_z + thickness],
                },
                5,
                leaf,
            ));
        }
        if shelter_side(gate_half) {
            blueprint.push(inferred(
                HolonForm::Box {
                    min: [gate_half, params.floor, far_z],
                    max: [params.court[2], top, far_z + thickness],
                },
                5,
                leaf,
            ));
        }
        push_gate_frame(blueprint, params, far_z + 0.17, gate_half, wood);
    } else if !shore {
        blueprint.push(inferred(
            HolonForm::Box {
                min: [params.court[0], params.floor, far_z],
                max: [params.court[2], top, far_z + thickness],
            },
            5,
            leaf,
        ));
    }
    // The far hedge gets the same sparse leaf boundary, never inside the
    // aperture the gate frame holds open.
    let mut clump_x = params.court[0] + 0.45;
    while clump_x < params.court[2] - 0.3 {
        let in_aperture = gate_ahead && clump_x > -gate_half - 0.2 && clump_x < gate_half + 0.2;
        if !in_aperture && shelter_side(clump_x) {
            let radius = 0.11 + 0.04 * (clump_x * 2.9 + index as f32).sin().abs();
            blueprint.push(inferred(
                HolonForm::Sphere {
                    center: [clump_x, top - 0.01, far_z + thickness * 0.5],
                    radius,
                },
                5,
                leaf,
            ));
        }
        clump_x += 1.25;
    }

    // The shore is a place, not a backdrop. A stone quay, a rail the eye
    // reads against the water, a solar canopy over the sheltered half and a
    // strand of warm bulbs: one site relation, no film branch.
    if shore {
        let solar = material([0.022, 0.038, 0.060], 0.35, 0);
        let autumn = material([0.26, 0.09, 0.035], 0.92, 0);
        let warm = BlueprintMaterial {
            emission: 1.6,
            ..material([1.0, 0.72, 0.38], 0.5, 0)
        };
        let rail_x = water_x - side * 0.06;
        blueprint.push(inferred(
            HolonForm::Box {
                min: [rail_x - 0.11, params.floor - 0.02, far_z],
                max: [rail_x + 0.11, params.floor + 0.10, near_z],
            },
            0,
            pave,
        ));
        blueprint.push(inferred(
            HolonForm::Capsule {
                a: [rail_x, params.floor + 0.62, near_z],
                b: [rail_x, params.floor + 0.62, far_z],
                radius: 0.045,
                radius_b: 0.045,
                blend: 0.0,
                relief: 0.006,
            },
            3,
            wood,
        ));
        let mut pz = far_z + 0.45;
        while pz < near_z - 0.2 {
            blueprint.push(inferred(
                HolonForm::Capsule {
                    a: [rail_x, params.floor + 0.10, pz],
                    b: [rail_x, params.floor + 0.62, pz],
                    radius: 0.035,
                    radius_b: 0.035,
                    blend: 0.0,
                    relief: 0.004,
                },
                3,
                wood,
            ));
            pz += 1.35;
        }
        if !gate_ahead {
            let end_z = far_z + 0.14;
            blueprint.push(inferred(
                HolonForm::Capsule {
                    a: [params.court[0] + 0.1, params.floor + 0.62, end_z],
                    b: [params.court[2] - 0.1, params.floor + 0.62, end_z],
                    radius: 0.045,
                    radius_b: 0.045,
                    blend: 0.0,
                    relief: 0.006,
                },
                3,
                wood,
            ));
            for x in [params.court[0] + 0.2, 0.0, params.court[2] - 0.2] {
                blueprint.push(inferred(
                    HolonForm::Capsule {
                        a: [x, params.floor + 0.10, end_z],
                        b: [x, params.floor + 0.62, end_z],
                        radius: 0.035,
                        radius_b: 0.035,
                        blend: 0.0,
                        relief: 0.004,
                    },
                    3,
                    wood,
                ));
            }
        }

        // The canopy covers the sheltered half; the lake edge stays open.
        let covered = water_x - side * 1.55;
        let (rx0, rx1) = if side > 0.0 {
            (params.court[0] + 0.15, covered)
        } else {
            (covered, params.court[2] - 0.15)
        };
        blueprint.push(inferred(
            HolonForm::Box {
                min: [covered - side * 0.06, params.roof_y - 0.02, far_z],
                max: [covered + side * 0.02, params.roof_y + 0.12, near_z],
            },
            3,
            wood,
        ));
        let mut rz = near_z - 0.9;
        while rz > far_z + 0.3 {
            blueprint.push(inferred(
                HolonForm::Capsule {
                    a: [rx0, params.roof_y - 0.03, rz],
                    b: [rx1, params.roof_y - 0.03, rz],
                    radius: 0.045,
                    radius_b: 0.045,
                    blend: 0.0,
                    relief: 0.008,
                },
                3,
                wood,
            ));
            rz -= params.bay * 0.5;
        }
        // The film's canopy is a truss, not a flat pergola: crossed diagonals
        // under the panels carry the eye and the load to the posts.
        let mut tz = far_z + 0.55;
        while tz < near_z - 0.4 {
            let z2 = (tz + params.bay * 0.5).min(near_z - 0.15);
            blueprint.push(inferred(
                HolonForm::Capsule {
                    a: [rx0, params.roof_y - 0.34, tz],
                    b: [rx1, params.roof_y - 0.07, z2],
                    radius: 0.032,
                    radius_b: 0.032,
                    blend: 0.0,
                    relief: 0.006,
                },
                3,
                wood,
            ));
            blueprint.push(inferred(
                HolonForm::Capsule {
                    a: [rx1, params.roof_y - 0.34, tz],
                    b: [rx0, params.roof_y - 0.07, z2],
                    radius: 0.032,
                    radius_b: 0.032,
                    blend: 0.0,
                    relief: 0.006,
                },
                3,
                wood,
            ));
            tz += params.bay;
        }
        // Solar cells are the canopy's face: a grid with a shadow gap, not a
        // painted texture. They are dark at grazing angles, which is why the
        // film's roof reads as a low blue band from below.
        let mut px = rx0 + 0.06;
        while px < rx1 - 0.4 {
            let pxe = (px + 1.05).min(rx1 - 0.04);
            blueprint.push(inferred(
                HolonForm::Capsule {
                    a: [px, params.roof_y - 0.005, near_z - 0.2],
                    b: [px, params.roof_y - 0.005, far_z + 0.2],
                    radius: 0.030,
                    radius_b: 0.030,
                    blend: 0.0,
                    relief: 0.0,
                },
                3,
                wood,
            ));
            let mut pz = far_z + 0.15;
            while pz < near_z - 0.2 {
                let pze = (pz + 1.45).min(near_z - 0.08);
                blueprint.push(inferred(
                    HolonForm::Box {
                        min: [px, params.roof_y + 0.02, pz],
                        max: [pxe, params.roof_y + 0.06, pze],
                    },
                    14,
                    solar,
                ));
                pz += 1.52;
            }
            px += 1.12;
        }
        // One strand, warm beads, under the open edge.
        let light_x = covered - side * 0.20;
        let mut lz = far_z + 0.6;
        while lz < near_z - 0.3 {
            blueprint.push(inferred(
                HolonForm::Sphere {
                    center: [light_x, params.roof_y - 0.16, lz],
                    radius: 0.012,
                },
                15,
                warm,
            ));
            lz += 1.20;
        }

        // Autumn on the sheltered bank: the film's shore is rust and amber
        // beside the water, not one green. Free clumps keep the walk open.
        if !glazed {
            for k in 0..6 {
                let t = k as f32;
                let sz = far_z + 0.8 + t * 1.05;
                let sx = params.court[0] + 0.42 + 0.10 * (t * 1.9).sin();
                let sy = params.floor + 1.36 + 0.10 * (t * 2.7).cos().abs();
                blueprint.push(inferred(
                    HolonForm::Foliage {
                        center: [sx, sy, sz],
                        radius: 0.12 + 0.05 * (t * 1.3).sin().abs(),
                    },
                    5,
                    if k % 2 == 0 { autumn } else { amber },
                ));
            }
        }
        for k in 0..14 {
            let t = k as f32;
            let lx = params.court[0] + 0.4 + 2.9 * ((t * 0.618).fract());
            let lz = far_z + 0.5 + (near_z - far_z - 1.0) * ((t * 0.414).fract());
            blueprint.push(inferred(
                HolonForm::Ground {
                    min: [lx, lz],
                    max: [lx + 0.05, lz + 0.07],
                    y: params.floor + 0.074,
                    thickness: 0.002,
                },
                12,
                if k % 3 == 0 { amber } else { autumn },
            ));
        }
    }

    // The terrace is pavers, not one poured sheet: the control joints are
    // ground strips, so the support stays free and every court reads at the
    // slab's own scale.
    let joint = material([0.070, 0.070, 0.065], 0.95, 6);
    let mut jz = far_z + 1.2;
    while jz < near_z - 0.2 {
        blueprint.push(inferred(
            HolonForm::Ground {
                min: [params.court[0], jz - 0.010],
                max: [params.court[2], jz + 0.010],
                y: params.floor + 0.006,
                thickness: 0.002,
            },
            0,
            joint,
        ));
        jz += 1.2;
    }
    let mut jx = params.court[0] + 1.2;
    while jx < params.court[2] - 0.2 {
        blueprint.push(inferred(
            HolonForm::Ground {
                min: [jx - 0.010, far_z],
                max: [jx + 0.010, near_z],
                y: params.floor + 0.006,
                thickness: 0.002,
            },
            0,
            joint,
        ));
        jx += 1.2;
    }

    // The gate carries a lintel plaque and a wayfinding panel: the film's
    // entrance is a place you can name, not an unmarked hole in a hedge.
    if index == 0 {
        let sign_y = params.roof_y + 0.16;
        blueprint.push(inferred(
            HolonForm::Box {
                min: [-1.75, sign_y - 0.12, near_z - 0.03],
                max: [1.75, sign_y + 0.26, near_z + 0.10],
            },
            3,
            wood,
        ));
        blueprint.push(inferred(
            HolonForm::Box {
                min: [-0.92, sign_y - 0.02, near_z - 0.05],
                max: [0.92, sign_y + 0.19, near_z + 0.02],
            },
            3,
            material([0.46, 0.43, 0.37], 0.9, 1),
        ));
        let sign_x = params.court[2] - 0.75;
        blueprint.push(inferred(
            HolonForm::Capsule {
                a: [sign_x, params.floor, near_z - 0.18],
                b: [sign_x, params.floor + 1.55, near_z - 0.18],
                radius: 0.035,
                radius_b: 0.035,
                blend: 0.0,
                relief: 0.0,
            },
            3,
            wood,
        ));
        blueprint.push(inferred(
            HolonForm::Box {
                min: [sign_x - 0.16, params.floor + 1.30, near_z - 0.22],
                max: [sign_x + 0.16, params.floor + 1.50, near_z - 0.19],
            },
            16,
            material([0.04, 0.12, 0.38], 0.55, 4),
        ));
    }

    // The terrace is a working surface, not a polygon: leaves collect along
    // the walk and under the shrubs. Thin ground cards keep the support free.
    for k in 0..48u32 {
        let t = k as f32;
        let lx = params.court[0]
            + 0.30
            + (params.court[2] - params.court[0] - 0.60) * ((t * 0.618).fract());
        let lz = far_z + 0.30 + (near_z - far_z - 0.60) * ((t * 0.414 + 0.07).fract());
        let radius = 0.035 + 0.028 * ((t * 1.7).sin() * 0.5 + 0.5);
        blueprint.push(inferred(
            HolonForm::Ground {
                min: [lx - radius, lz - radius * 0.55],
                max: [lx + radius, lz + radius * 0.55],
                y: params.floor + 0.074,
                thickness: 0.002,
            },
            12,
            if k % 3 == 0 { amber } else { autumn },
        ));
    }

    // The path is the same support inlay; the walk datum never steps.
    blueprint.push(inferred(
        HolonForm::Ground {
            min: [-0.95, far_z + 0.10],
            max: [0.95, near_z + 0.05],
            y: params.floor + 0.045,
            thickness: 0.025,
        },
        0,
        pave,
    ));

    // The pergola is the same bay motor as the pavilion. The second court is
    // phase-shifted half a bay, so the repeated module is not a stamped copy.
    let bay_motor =
        Pga3::translator([0.0, 0.0, -params.bay]).ok_or("court bay translator is invalid")?;
    let phase = (index % 2) as f32 * params.bay * 0.5;
    let first_z = near_z - 1.0 - phase;
    let mut motor = Pga3::translator([0.0, 0.0, first_z]).ok_or("court post motor is invalid")?;
    let mut z = first_z;
    while z > far_z + 0.55 {
        for row in params.post_rows.iter() {
            // A grown post leans a little off the motor's plumb line; the
            // band and the base stay on the same carried line.
            let lean = 0.035 * ((z * 1.7 + index as f32).sin());
            let post = Line3::through(
                [*row, params.floor, 0.0],
                [*row + lean, params.roof_y + 0.02, 0.0],
            )
            .ok_or("court post line is invalid")?;
            let line = motor
                .transform_line(&post)
                .ok_or("court post orbit failed")?;
            push_line_post(
                blueprint,
                line,
                *row,
                z,
                params,
                params.post_radius * 1.05,
                true,
                wood,
                iron,
            );
        }
        blueprint.push(inferred(
            HolonForm::Capsule {
                a: [params.post_rows[0] - 0.18, params.roof_y - 0.12, z],
                b: [params.post_rows[1] + 0.18, params.roof_y - 0.12, z],
                radius: 0.065,
                radius_b: 0.065,
                blend: 0.0,
                relief: 0.008,
            },
            3,
            wood,
        ));
        z -= params.bay;
        motor = motor.geo_mul(&bay_motor);
    }
    for x in params.post_rows {
        blueprint.push(inferred(
            HolonForm::Capsule {
                a: [x, params.roof_y - 0.21, near_z - 0.2],
                b: [x, params.roof_y - 0.21, far_z + 0.3],
                radius: 0.055,
                radius_b: 0.055,
                blend: 0.0,
                relief: 0.008,
            },
            3,
            wood,
        ));
    }

    // One bench per court, on the sheltered side.
    let bx = params.court[0] + 1.05;
    let bz = (near_z + far_z) * 0.5;
    blueprint.push(inferred(
        HolonForm::Box {
            min: [bx - 0.35, params.floor + 0.42, bz - 0.55],
            max: [bx + 0.35, params.floor + 0.48, bz + 0.55],
        },
        3,
        wood,
    ));
    for dx in [-0.20, 0.20] {
        blueprint.push(inferred(
            HolonForm::Capsule {
                a: [bx + dx, params.floor, bz],
                b: [bx + dx, params.floor + 0.42, bz],
                radius: 0.035,
                radius_b: 0.035,
                blend: 0.0,
                relief: 0.0,
            },
            3,
            wood,
        ));
    }

    // A tree anchors each generated court; the same growth law grows its
    // crown. Grass at its feet is free support and does not close the walk.
    if detail && !shore {
        let tree_x = params.court[2] - 1.35;
        let tree_z = bz + 1.4;
        blueprint.push(inferred(
            HolonForm::Tree {
                base: [tree_x, params.floor, tree_z],
                height: [4.2, 4.8],
                radius: [0.16, 0.22],
                depth: 2,
                seed: 300 + index as u64,
                lean: 0.12,
                foliage: [0.22, 0.38],
                clumps: 2,
                foliage_material: leaf,
                foliage_material_id: 5,
                blend: 0.04,
                relief: 0.025,
            },
            3,
            wood,
        ));
        blueprint.push(inferred(
            HolonForm::Grass {
                min: [tree_x - 0.8, tree_z - 0.8],
                max: [tree_x + 0.8, tree_z + 0.8],
                y: params.floor,
                count: 36,
                seed: 400 + index as u64,
                height: [0.20, 0.52],
                radius: [0.008, 0.014],
                tip: 0.15,
                lean: 0.22,
                color: [0.06, 0.15, 0.04],
                color_jitter: [0.04, 0.08, 0.01],
            },
            11,
            leaf,
        ));
    }

    // A water site keeps the canopy bead strand instead of a mast on the quay.
    if !shore {
        // Lanterns alternate sides with the module, so the repeated court still
        // reads as a walk with a near and far edge.
        let side = params.court[0]
            + 0.55
            + (params.court[2] - params.court[0] - 1.10) * (index % 2) as f32;
        let lz = bz + 0.9;
        blueprint.push(inferred(
            HolonForm::Capsule {
                a: [side, params.floor, lz],
                b: [side, params.floor + 1.65, lz],
                radius: 0.055,
                radius_b: 0.055,
                blend: 0.0,
                relief: 0.0,
            },
            7,
            lamp,
        ));
        blueprint.push(inferred(
            HolonForm::Capsule {
                a: [side - 0.12, params.floor + 1.65, lz],
                b: [side + 0.12, params.floor + 1.65, lz],
                radius: 0.10,
                radius_b: 0.10,
                blend: 0.0,
                relief: 0.0,
            },
            7,
            material([1.0, 0.86, 0.62], 0.5, 0),
        ));
        blueprint.push(inferred(
            HolonForm::Light {
                position: [side, params.floor + 1.55, lz],
                color: [1.0, 0.82, 0.58],
                intensity: 2.0,
                radius: 0.16,
                shadows: false,
            },
            7,
            material([1.0, 0.82, 0.58], 0.5, 0),
        ));
    }
    blueprint.push(inferred(
        HolonForm::Light {
            position: [0.0, params.roof_y + 0.7, bz],
            color: [0.72, 0.80, 0.95],
            intensity: 2.0,
            radius: 6.0,
            shadows: false,
        },
        8,
        material([0.72, 0.80, 0.95], 0.5, 0),
    ));
    Ok(())
}

/// Project the fitted family into the one complex, support and visible leaves.
pub fn pavilion_family(params: &PavilionParams) -> Result<BlueprintProjection, String> {
    pavilion_family_seeded(params, &[])
}

/// One post is a line p-set carried by the motor. The same helper binds the
/// fitted pavilion and every generated court, so material and provenance do
/// not drift between modules.
#[allow(clippy::too_many_arguments)]
fn push_line_post(
    blueprint: &mut HolonBlueprint,
    line: Line3,
    x: f32,
    z: f32,
    params: &PavilionParams,
    radius: f32,
    bands: bool,
    wood: BlueprintMaterial,
    iron: BlueprintMaterial,
) {
    let a = line.closest_point([x, params.floor, z]);
    let b = line.closest_point([x, params.roof_y, z]);
    blueprint.push(inferred(
        HolonForm::Capsule {
            a,
            b,
            radius,
            radius_b: radius,
            blend: 0.02,
            relief: 0.02,
        },
        3,
        wood,
    ));
    if bands {
        for band_y in [params.floor + 0.42, params.roof_y - 0.55] {
            blueprint.push(inferred(
                HolonForm::Capsule {
                    a: line.closest_point([x, band_y, z]),
                    b: line.closest_point([x, band_y + 0.045, z]),
                    radius: radius + 0.006,
                    radius_b: radius + 0.006,
                    blend: 0.0,
                    relief: 0.0,
                },
                9,
                iron,
            ));
        }
    }
}

/// One bare winter tree as a recursive breadth/depth growth: a trunk splits
/// into two or three children, each level shorter and thinner, seeded
/// deterministically per tree. One generator, many limbs — the same unfolding
/// law as the leafy `Tree` form, without foliage.
fn push_bare_tree(
    blueprint: &mut HolonBlueprint,
    base: [f32; 3],
    seed: u32,
    wood: BlueprintMaterial,
) {
    struct Node {
        a: [f32; 3],
        dir: [f32; 3],
        len: f32,
        rad: f32,
        depth: u32,
        n: u32,
    }
    let mut stack = vec![Node {
        a: base,
        dir: [0.06, 1.0, 0.02],
        len: 1.55,
        rad: 0.11,
        depth: 0,
        n: seed,
    }];
    while let Some(node) = stack.pop() {
        let dl =
            (node.dir[0] * node.dir[0] + node.dir[1] * node.dir[1] + node.dir[2] * node.dir[2])
                .sqrt()
                .max(1.0e-6);
        let d = [node.dir[0] / dl, node.dir[1] / dl, node.dir[2] / dl];
        let b = [
            node.a[0] + d[0] * node.len,
            node.a[1] + d[1] * node.len,
            node.a[2] + d[2] * node.len,
        ];
        blueprint.push(inferred(
            HolonForm::Capsule {
                a: node.a,
                b,
                radius: node.rad,
                radius_b: node.rad * 0.72,
                blend: 0.01,
                relief: 0.02,
            },
            3,
            wood,
        ));
        if node.depth >= 3 {
            continue;
        }
        let children = 2 + usize::from(node.depth == 0 && node.n % 2 == 0);
        for c in 0..children {
            let h = (seed as f32 * 0.37 + node.n as f32 * 1.7 + c as f32 * 2.9)
                .sin()
                .abs();
            let az = node.n as f32 * 2.399 + c as f32 * 2.094 + seed as f32;
            let (sz, cz) = az.sin_cos();
            let bend = 0.34 + 0.26 * h;
            let dir = [
                d[0] * (1.0 - bend) + cz * bend,
                d[1] * (1.0 - bend) + 0.22 * bend,
                d[2] * (1.0 - bend) + sz * bend,
            ];
            stack.push(Node {
                a: b,
                dir,
                len: node.len * (0.68 + 0.12 * h),
                rad: node.rad * 0.72,
                depth: node.depth + 1,
                n: node.n * 3 + c as u32 + 1,
            });
        }
    }
}

/// The fitted family plus growth at registered observed-heat seeds. Each seed
/// unfolds along the support it landed on: upward from a floor, outward from a
/// wall, downward from a ceiling/beam underside. The seed is inferred; the
/// observed page remains the observed authority.
pub fn pavilion_family_seeded(
    params: &PavilionParams,
    seeds: &[HeatSeed],
) -> Result<BlueprintProjection, String> {
    let mirrored = mirrored_params(params);
    let params = &mirrored;
    if (0..3).any(|axis| params.room_max[axis] <= params.room_min[axis]) {
        return Err("pavilion room bounds are invalid".into());
    }
    let mut blueprint = HolonBlueprint::new(params.room_min, params.room_max, params.support_cell)?;
    let stone = material(params.stone_albedo, 0.9, 6);
    let wood = material(params.wood_albedo, 0.90, 1);
    let siding = material([0.42, 0.39, 0.34], 0.9, 1);
    let leaf = material(params.leaf_albedo, 0.95, 0);
    let vine_leaf = material([0.10, 0.20, 0.06], 0.95, 0);
    let litter = material([0.30, 0.18, 0.08], 0.90, 0);
    let pave = material([0.35, 0.33, 0.29], 0.9, 6);
    let lamp = material([0.10, 0.08, 0.06], 0.8, 0);
    let iron = material([0.055, 0.050, 0.045], 0.45, 0);
    // The site's own materials. Water is a calm, dark boundary that carries
    // the sky at grazing angles; solar is the canopy's cell face; autumn is
    // the observed shore's leaf palette, not one green.
    let mut water_surface = material([0.13, 0.15, 0.16], 0.05, 0);
    // A lake is the site's open boundary: a dielectric surface, not an opaque
    // dark plane. The medium is data on the same material record.
    water_surface.pattern = 5;
    water_surface.transmission = 0.92;
    water_surface.ior = 1.333;
    water_surface.optical_density = 0.35;
    water_surface.absorption = [0.32, 0.16, 0.10];
    // The bed is the caustic's first horizontal receiver; without it the
    // dielectric boundary has no surface to focus onto.
    let lake_bed = material([0.055, 0.075, 0.060], 0.92, 2);
    let amber = material([0.34, 0.18, 0.050], 0.92, 0);

    // One ground plane is the support relation; the court and pavilion share it.
    // A water site adds one terrace patch behind the far gate: the fitted
    // pavilion keeps its full ground, the shore opens on the water side.
    let shore = params.water_side != 0.0 && params.extension_courts > 0;
    let water_edge = if params.water_side > 0.0 {
        params.court[2]
    } else {
        params.court[0]
    };
    // The fitted ground stops at the pavilion's outer wall; the water side is
    // a different support relation, not more slab under the lake.
    let pavilion_max_x = if shore && params.water_side > 0.0 {
        params.court[2] + 0.4
    } else {
        params.room_max[0]
    };
    let (ground_min_x, ground_max_x) = if shore {
        if params.water_side > 0.0 {
            (params.room_min[0], params.court[2] + 0.4)
        } else {
            (params.court[0] - 0.4, params.room_max[0])
        }
    } else {
        (params.room_min[0], params.room_max[0])
    };
    blueprint.push(inferred(
        HolonForm::Ground {
            min: [
                ground_min_x,
                if shore {
                    params.court[1]
                } else {
                    params.room_min[2]
                },
            ],
            max: [ground_max_x, params.room_max[2]],
            y: params.floor,
            thickness: 0.06,
        },
        0,
        stone,
    ));
    if shore {
        blueprint.push(inferred(
            HolonForm::Ground {
                min: [params.court[0], params.room_min[2]],
                max: [params.court[2], params.court[1]],
                y: params.floor,
                thickness: 0.06,
            },
            0,
            stone,
        ));
    }
    // Concrete control joints are the slab's own boundaries: thin ground
    // strips, not a texture. They keep the support free, so the walk is
    // unchanged.
    let joint = material([0.10, 0.10, 0.09], 0.95, 6);
    for x in [-2.8, -1.4, 0.0, 1.4, 2.8] {
        blueprint.push(inferred(
            HolonForm::Ground {
                min: [x - 0.012, params.court[1]],
                max: [x + 0.012, params.court[3]],
                y: params.floor + 0.004,
                thickness: 0.002,
            },
            0,
            joint,
        ));
    }
    for z in [-21.0, -19.5, -18.0, -16.5] {
        blueprint.push(inferred(
            HolonForm::Ground {
                min: [params.court[0], z - 0.012],
                max: [params.court[2], z + 0.012],
                y: params.floor + 0.004,
                thickness: 0.002,
            },
            0,
            joint,
        ));
    }
    // House wall and roof are solid sections of the same fit. The long wall
    // is continuous: bay-sized p-sets live in the material table, not as
    // visible box seams. Splitting the wall into boxes made the corridor
    // patchwork.
    let left_inner = pavilion_max_x - 0.06;
    for (min_x, max_x) in [
        (params.wall_x, params.wall_x + 0.06),
        (left_inner, pavilion_max_x),
    ] {
        blueprint.push(inferred(
            HolonForm::Box {
                min: [min_x, params.floor, params.court[3]],
                max: [max_x, params.roof_y, params.room_max[2]],
            },
            1,
            siding,
        ));
    }
    blueprint.push(inferred(
        HolonForm::Box {
            // The raw roof covered the whole room; mirroring must preserve
            // that span. A wall-to-post span left the veranda's garden side
            // under open sky.
            min: [
                params.wall_x - 0.12,
                params.roof_y,
                params.start_z - params.bay * (params.bays as f32 - 1.0) - 0.4,
            ],
            max: [
                pavilion_max_x - 0.2,
                params.roof_y + 0.09,
                params.room_max[2],
            ],
        },
        2,
        wood,
    ));
    // Lap siding is the wall's own grain at architectural scale: a run of
    // overlapping boards, not a texture image. The wall face is a Plane3
    // relation; the bay motor carries it, and a z-periodic contact phase
    // modulates each board's depth. The visible boxes are the plane leaves.
    let lap_pitch = 0.18;
    let laps = ((params.roof_y - params.floor) / lap_pitch).floor() as usize;
    let bays = (((params.room_max[2] - params.court[3]) / params.bay).ceil() as usize).max(1);
    let bay_span = (params.room_max[2] - params.court[3]) / bays as f32;
    let right_face = Plane3::new([1.0, 0.0, 0.0], -(params.wall_x + 0.06))
        .ok_or("right siding plane is invalid")?;
    let left_face =
        Plane3::new([-1.0, 0.0, 0.0], left_inner).ok_or("left siding plane is invalid")?;
    let right_face_x = -right_face.offset;
    let left_face_x = left_face.offset;
    for lap in 0..laps {
        let y = params.floor + lap as f32 * lap_pitch;
        let tone = if lap % 2 == 0 { 1.0 } else { 0.92 };
        let board = BlueprintMaterial {
            albedo: [
                siding.albedo[0] * tone,
                siding.albedo[1] * tone,
                siding.albedo[2] * tone,
            ],
            ..siding
        };
        for bay in 0..bays {
            let z0 = params.court[3] + bay as f32 * bay_span;
            let z1 = (z0 + bay_span).min(params.room_max[2]);
            let phase = (z0 * 1.3 + lap as f32 * 0.7).sin();
            let depth = 0.012 + 0.004 * phase;
            let height = lap_pitch * 0.92 * (1.0 + 0.02 * phase.cos());
            let right_min = right_face_x + 0.0015 * phase;
            let left_max = left_face_x - 0.0015 * phase;
            blueprint.push(inferred(
                HolonForm::Box {
                    min: [right_min, y, z0],
                    max: [right_min + depth, y + height, z1],
                },
                4,
                board,
            ));
            blueprint.push(inferred(
                HolonForm::Box {
                    min: [left_max - depth, y, z0],
                    max: [left_max, y + height, z1],
                },
                4,
                board,
            ));
        }
    }

    // Roof rafters under the fitted slab: the film's roof has visible
    // framing; the inferred pavilion should not read as a bare plane.
    for index in 0..12 {
        let z = params.start_z - 1.0 - index as f32 * 0.95;
        if z < params.start_z - params.bay * params.bays as f32 {
            break;
        }
        blueprint.push(inferred(
            HolonForm::Capsule {
                a: [params.wall_x - 0.08, params.roof_y - 0.055, z],
                b: [pavilion_max_x - 0.2, params.roof_y - 0.055, z],
                radius: 0.035,
                radius_b: 0.035,
                blend: 0.01,
                relief: 0.010,
            },
            3,
            wood,
        ));
    }

    // Ceiling boards under the rafters and vertical battens on the visible
    // wall: a material/density pass, not another silhouette.
    for index in 0..6 {
        let x = params.wall_x + 0.3 + index as f32 * 0.9;
        blueprint.push(inferred(
            HolonForm::Box {
                min: [
                    x,
                    params.roof_y - 0.035,
                    params.start_z - params.bay * params.bays as f32,
                ],
                max: [x + 0.78, params.roof_y - 0.005, params.room_max[2]],
            },
            3,
            wood,
        ));
    }
    for index in 0..8 {
        let z = params.start_z - 1.2 - index as f32 * 1.45;
        blueprint.push(inferred(
            HolonForm::Box {
                min: [params.wall_x + 0.060, params.floor, z],
                max: [params.wall_x + 0.085, params.roof_y, z + 0.035],
            },
            4,
            siding,
        ));
    }

    // The bay is one motor; the posts are its orbit, not a list of positions.
    let bay =
        Pga3::translator([0.0, 0.0, -params.bay]).ok_or("pavilion bay translator is invalid")?;
    let mut motor = Pga3::translator([0.0, 0.0, 0.0]).ok_or("pavilion identity is invalid")?;
    for bay_index in 0..params.bays {
        let z = params.start_z;
        for row in params.post_rows {
            let post = Line3::through([row, params.floor, z], [row, params.roof_y + 0.02, z])
                .ok_or("pavilion post line is invalid")?;
            let line = motor
                .transform_line(&post)
                .ok_or("pavilion post orbit failed")?;
            push_line_post(
                &mut blueprint,
                line,
                row,
                z,
                params,
                params.post_radius,
                true,
                wood,
                iron,
            );
        }
        motor = motor.geo_mul(&bay);
        let _ = bay_index;
    }

    // Longitudinal beams tie the bays into one frame.
    for row in params.post_rows {
        blueprint.push(inferred(
            HolonForm::Capsule {
                a: [row, params.roof_y - 0.21, params.start_z],
                b: [
                    row,
                    params.roof_y - 0.21,
                    params.start_z - params.bay * params.bays as f32,
                ],
                radius: 0.06,
                radius_b: 0.06,
                blend: 0.0,
                relief: 0.01,
            },
            3,
            wood,
        ));
    }

    // Path inlay, benches and the court tree are the same family, not a second
    // prop list. The tree is a Holon form; the benches are sections.
    // The path is a support surface, not a wall: the Ground form keeps its
    // complex cells free for the walker.
    blueprint.push(inferred(
        HolonForm::Ground {
            min: [-0.95, params.court[1] + 0.3],
            max: [0.95, -15.1],
            y: params.floor + 0.045,
            thickness: 0.025,
        },
        0,
        pave,
    ));
    for z0 in [-4.2, -8.2, -12.2] {
        // Five slats with shadow gaps: a bench top is a set of boards, not a
        // single plank.
        for slat in 0..5 {
            let x0 = params.wall_x - 0.95 + slat as f32 * 0.164;
            blueprint.push(inferred(
                HolonForm::Box {
                    min: [x0, params.floor + 0.42, z0 - 0.55],
                    max: [x0 + 0.144, params.floor + 0.48, z0 + 0.55],
                },
                3,
                wood,
            ));
        }
        blueprint.push(inferred(
            HolonForm::Box {
                min: [params.wall_x - 0.90, params.floor + 0.35, z0 - 0.50],
                max: [params.wall_x - 0.20, params.floor + 0.41, z0 + 0.50],
            },
            3,
            wood,
        ));
        for dx in [-0.75, -0.35] {
            for dz in [-0.4, 0.4] {
                let x = params.wall_x + dx;
                blueprint.push(inferred(
                    HolonForm::Capsule {
                        a: [x, params.floor, z0 + dz],
                        b: [x, params.floor + 0.42, z0 + dz],
                        radius: 0.035,
                        radius_b: 0.035,
                        blend: 0.0,
                        relief: 0.0,
                    },
                    3,
                    wood,
                ));
            }
        }
    }
    blueprint.push(inferred(
        HolonForm::Tree {
            base: [-0.35, params.floor, -18.9],
            height: [5.8, 6.3],
            radius: [0.26, 0.32],
            depth: 3,
            seed: 17,
            lean: 0.14,
            foliage: [0.22, 0.42],
            clumps: 4,
            foliage_material: leaf,
            foliage_material_id: 5,
            blend: 0.06,
            relief: 0.040,
        },
        3,
        wood,
    ));
    // A second tree in the court corner: the film's trees continue beyond the
    // fitted hedge. Its crown is a field of clumps, not a billboard.
    blueprint.push(inferred(
        HolonForm::Tree {
            base: [3.15, params.floor, -21.0],
            height: [5.2, 5.8],
            radius: [0.20, 0.26],
            depth: 2,
            seed: 29,
            lean: 0.18,
            foliage: [0.25, 0.45],
            clumps: 3,
            foliage_material: leaf,
            foliage_material_id: 5,
            blend: 0.05,
            relief: 0.030,
        },
        3,
        wood,
    ));
    // Ferns and grass at the hedge feet. Grass is a free support patch: it
    // fills the ground plane without closing the walkable cells.
    for (index, (cx, cz)) in [
        (-3.85, -16.6),
        (-3.85, -20.2),
        (3.45, -16.6),
        (3.45, -20.2),
        (-2.2, -21.6),
        (1.6, -21.6),
        (-3.85, -18.4),
        (3.45, -18.4),
    ]
    .into_iter()
    .enumerate()
    {
        blueprint.push(inferred(
            HolonForm::Grass {
                min: [cx - 0.55, cz - 0.55],
                max: [cx + 0.55, cz + 0.55],
                y: params.floor,
                count: 60,
                seed: 101 + index as u64,
                height: [0.22, 0.62],
                radius: [0.008, 0.016],
                tip: 0.15,
                lean: 0.24,
                color: [0.06, 0.15, 0.04],
                color_jitter: [0.04, 0.08, 0.01],
            },
            11,
            vine_leaf,
        ));
    }
    // Fallen leaves: thin ground cards on the slab, free support.
    for index in 0..24 {
        let t = index as f32;
        let x = -3.2 + 6.4 * ((t * 0.618).fract());
        let z = -21.8 + 6.4 * ((t * 0.414 + 0.2).fract());
        let y = params.floor + 0.074;
        let tint = 0.55 + 0.35 * ((t * 1.7).sin() * 0.5 + 0.5);
        let color = [
            litter.albedo[0] * tint,
            litter.albedo[1] * tint,
            litter.albedo[2] * tint,
        ];
        blueprint.push(inferred(
            HolonForm::Ground {
                min: [x - 0.030, z - 0.050],
                max: [x + 0.030, z + 0.050],
                y,
                thickness: 0.002,
            },
            12,
            BlueprintMaterial {
                albedo: color,
                ..litter
            },
        ));
    }
    // Broad fill under the pavilion roof: the film's roof is lit by the open
    // sides, not by the court's distant fill.
    blueprint.push(inferred(
        HolonForm::Light {
            position: [0.0, 1.55, -7.5],
            color: [0.75, 0.82, 0.95],
            intensity: 2.0,
            radius: 8.0,
            shadows: false,
        },
        8,
        material([0.75, 0.82, 0.95], 0.5, 0),
    ));

    // Warm lamps under the roof and at the court corners.
    for z0 in [-3.0, -7.0, -11.0] {
        blueprint.push(inferred(
            HolonForm::Light {
                position: [0.0, params.roof_y - 0.30, z0],
                color: [1.0, 0.82, 0.58],
                intensity: 3.0,
                radius: 0.20,
                shadows: false,
            },
            7,
            material([1.0, 0.82, 0.58], 0.5, 0),
        ));
    }

    // The left bench mirrors the right bench relation against the left wall.
    for z0 in [-4.2, -8.2, -12.2] {
        for slat in 0..5 {
            let x0 = left_inner - 0.95 + slat as f32 * 0.164;
            blueprint.push(inferred(
                HolonForm::Box {
                    min: [x0, params.floor + 0.42, z0 - 0.55],
                    max: [x0 + 0.144, params.floor + 0.48, z0 + 0.55],
                },
                3,
                wood,
            ));
        }
        blueprint.push(inferred(
            HolonForm::Box {
                min: [left_inner - 0.90, params.floor + 0.35, z0 - 0.50],
                max: [left_inner - 0.20, params.floor + 0.41, z0 + 0.50],
            },
            3,
            wood,
        ));
        for dx in [-0.75, -0.35] {
            for dz in [-0.4, 0.4] {
                blueprint.push(inferred(
                    HolonForm::Capsule {
                        a: [left_inner + dx, params.floor, z0 + dz],
                        b: [left_inner + dx, params.floor + 0.42, z0 + dz],
                        radius: 0.035,
                        radius_b: 0.035,
                        blend: 0.0,
                        relief: 0.0,
                    },
                    3,
                    wood,
                ));
            }
        }
    }
    for (cx, cz) in [(-2.2, -18.9), (3.0, -18.9)] {
        blueprint.push(inferred(
            HolonForm::Box {
                min: [cx - 0.28, params.floor + 0.42, cz - 0.6],
                max: [cx + 0.28, params.floor + 0.48, cz + 0.6],
            },
            3,
            wood,
        ));
        for dx in [-0.2, 0.2] {
            for dz in [-0.4, 0.4] {
                blueprint.push(inferred(
                    HolonForm::Capsule {
                        a: [cx + dx, params.floor, cz + dz],
                        b: [cx + dx, params.floor + 0.42, cz + dz],
                        radius: 0.035,
                        radius_b: 0.035,
                        blend: 0.0,
                        relief: 0.0,
                    },
                    3,
                    wood,
                ));
            }
        }
    }
    // Four court lanterns and one broad pavilion fill; the court is a place,
    // not a silhouette.
    for (x, z0) in [
        (params.court[0] + 0.55, params.court[3] - 0.55),
        (params.court[2] - 0.55, params.court[3] - 0.55),
        (params.court[0] + 0.55, params.court[1] + 0.55),
        (params.court[2] - 0.55, params.court[1] + 0.55),
    ] {
        blueprint.push(inferred(
            HolonForm::Capsule {
                a: [x, params.floor, z0],
                b: [x, params.floor + 1.65, z0],
                radius: 0.055,
                radius_b: 0.055,
                blend: 0.0,
                relief: 0.0,
            },
            7,
            lamp,
        ));
        blueprint.push(inferred(
            HolonForm::Capsule {
                a: [x - 0.12, params.floor + 1.65, z0],
                b: [x + 0.12, params.floor + 1.65, z0],
                radius: 0.10,
                radius_b: 0.10,
                blend: 0.0,
                relief: 0.0,
            },
            7,
            material([1.0, 0.86, 0.62], 0.5, 0),
        ));
        blueprint.push(inferred(
            HolonForm::Light {
                position: [x, params.floor + 1.55, z0],
                color: [1.0, 0.82, 0.58],
                intensity: 2.2,
                radius: 0.16,
                shadows: false,
            },
            7,
            material([1.0, 0.82, 0.58], 0.5, 0),
        ));
    }
    blueprint.push(inferred(
        HolonForm::Light {
            position: [0.6, params.roof_y - 0.55, -7.5],
            color: [0.82, 0.87, 1.0],
            intensity: 1.6,
            radius: 3.0,
            shadows: false,
        },
        7,
        material([0.82, 0.87, 1.0], 0.5, 0),
    ));

    // The court is under an overcast sky, not a point sun: one broad fill
    // from above makes the silk folds and bark grain read without flattening
    // the pavilion's own lantern pool.
    blueprint.push(inferred(
        HolonForm::Light {
            position: [0.0, params.roof_y + 1.0, -18.5],
            color: [0.72, 0.80, 0.95],
            intensity: 2.4,
            radius: 7.0,
            shadows: false,
        },
        8,
        material([0.72, 0.80, 0.95], 0.5, 0),
    ));

    // Court boundary: four low hedges with a gate the colonnade opens through.
    let hedge_height = params.floor + 1.55;
    let gate_half = 1.55;
    for (min, max) in [
        (
            [params.court[0], params.floor, params.court[1]],
            [params.court[0] + 0.34, hedge_height, params.court[3]],
        ),
        (
            [params.court[2] - 0.34, params.floor, params.court[1]],
            [params.court[2], hedge_height, params.court[3]],
        ),
        (
            [params.court[0], params.floor, params.court[3] - 0.28],
            [-gate_half, hedge_height, params.court[3]],
        ),
        (
            [gate_half, params.floor, params.court[3] - 0.28],
            [params.court[2], hedge_height, params.court[3]],
        ),
    ] {
        blueprint.push(inferred(HolonForm::Box { min, max }, 5, leaf));
    }
    // The far hedge is the observed court's boundary and the generated level's
    // first seam. With an extension it opens into the same framed gate.
    if params.extension_courts == 0 {
        blueprint.push(inferred(
            HolonForm::Box {
                min: [params.court[0], params.floor, params.court[1]],
                max: [params.court[2], hedge_height, params.court[1] + 0.34],
            },
            5,
            leaf,
        ));
    } else {
        for (lo, hi) in [(params.court[0], -gate_half), (gate_half, params.court[2])] {
            blueprint.push(inferred(
                HolonForm::Box {
                    min: [lo, params.floor, params.court[1]],
                    max: [hi, hedge_height, params.court[1] + 0.34],
                },
                5,
                leaf,
            ));
        }
        push_gate_frame(
            &mut blueprint,
            params,
            params.court[1] + 0.17,
            gate_half,
            wood,
        );
    }
    // The hedge is a clipped volume, but its top edge is a leaf boundary: a
    // run of clumps breaks the straight box line into a living silhouette.
    let mut clump = 0u32;
    let mut hedge_clump = |center: [f32; 3], blueprint: &mut HolonBlueprint, clump: &mut u32| {
        let phase = *clump as f32 * 1.7;
        let radius = 0.13 + 0.07 * (phase.sin() * 0.5 + 0.5);
        let tint = 0.80 + 0.30 * (phase.cos() * 0.5 + 0.5);
        let leaf_tint = BlueprintMaterial {
            albedo: [
                leaf.albedo[0] * tint,
                leaf.albedo[1] * tint,
                leaf.albedo[2] * tint,
            ],
            ..leaf
        };
        blueprint.push(inferred(HolonForm::Sphere { center, radius }, 5, leaf_tint));
        *clump += 1;
    };
    let hedge_top = hedge_height - 0.10;
    let hedge_shoulder = params.floor + 1.05;
    let hedge_mid = params.floor + 0.80;
    let mut z = params.court[1] + 0.5;
    while z < params.court[3] - 0.5 {
        for y in [hedge_mid, hedge_shoulder, hedge_top] {
            hedge_clump([params.court[0] + 0.42, y, z], &mut blueprint, &mut clump);
            hedge_clump([params.court[2] - 0.42, y, z], &mut blueprint, &mut clump);
        }
        z += 0.40;
    }
    let mut x = params.court[0] + 0.5;
    while x < params.court[2] - 0.5 {
        for y in [hedge_mid, hedge_shoulder, hedge_top] {
            // The far hedge carries the extension gate; its clump row must
            // leave the same aperture, or the leaves close the gate the
            // timber opened.
            if params.extension_courts == 0 || x < -gate_half || x > gate_half {
                hedge_clump([x, y, params.court[1] + 0.42], &mut blueprint, &mut clump);
            }
            if x < -1.55 || x > 1.55 {
                hedge_clump([x, y, params.court[3] - 0.36], &mut blueprint, &mut clump);
            }
        }
        x += 0.40;
    }

    // A few flower heads on the hedge: a field-grown hedge is not one green.
    let flowers = material([0.72, 0.32, 0.18], 0.85, 0);
    for index in 0..24u32 {
        let t = index as f32;
        let side = if index % 2 == 0 {
            params.court[0] + 0.40
        } else {
            params.court[2] - 0.40
        };
        let z = params.court[1] + 1.2 + 5.6 * ((t * 0.618).fract());
        let y = hedge_height - 0.02 + 0.14 * ((t * 1.3).sin() * 0.5 + 0.5);
        let radius = 0.014 + 0.010 * ((t * 2.1).sin() * 0.5 + 0.5);
        blueprint.push(inferred(
            HolonForm::Sphere {
                center: [side, y, z],
                radius,
            },
            13,
            BlueprintMaterial {
                albedo: [
                    0.72 + 0.18 * ((t * 0.7).sin() * 0.5 + 0.5),
                    0.62 + 0.18 * ((t * 1.1).cos() * 0.5 + 0.5),
                    0.48,
                ],
                ..flowers
            },
        ));
    }

    // The site beyond the far gate: one water plane, one quay, one far shore.
    // The lake is not a prop; it is the open side of the same site relation
    // that removes the hedge and carries the canopy in each generated court.
    if shore {
        let side = params.water_side;
        let (wx0, wx1) = if side > 0.0 {
            (water_edge + 0.10, params.room_max[0] - 1.6)
        } else {
            (params.room_min[0] + 1.6, water_edge - 0.10)
        };
        let wz0 = params.room_min[2];
        let wz1 = params.court[1] + 0.05;
        blueprint.push(inferred(
            HolonForm::Ground {
                min: [wx0, wz0],
                max: [wx1, wz1],
                y: params.floor - 0.40,
                thickness: 0.04,
            },
            12,
            water_surface,
        ));
        blueprint.push(inferred(
            HolonForm::Ground {
                min: [wx0, wz0],
                max: [wx1, wz1],
                y: params.floor - 2.40,
                thickness: 0.08,
            },
            0,
            lake_bed,
        ));
        // The far shore is a low bank, not a wall: a dark band and the tree
        // line that the film sees across the water.
        let bank = if side > 0.0 { wx1 - 1.2 } else { wx0 + 0.2 };
        blueprint.push(inferred(
            HolonForm::Box {
                min: [bank, params.floor - 0.40, params.room_min[2]],
                max: [bank + 1.8, params.floor + 0.18, wz1],
            },
            0,
            pave,
        ));
        blueprint.push(inferred(
            HolonForm::Box {
                min: [bank + 0.10, params.floor + 0.14, params.room_min[2]],
                max: [bank + 1.7, params.floor + 1.05, wz1],
            },
            5,
            leaf,
        ));
        // A pale glare band near the far bank: the water's own sky reflection,
        // not a second light. The band is geometry, so it parallaxes.
        blueprint.push(inferred(
            HolonForm::Ground {
                min: [bank - 2.2, params.room_min[2]],
                max: [bank - 0.25, wz1],
                y: params.floor - 0.39,
                thickness: 0.002,
            },
            12,
            material([0.30, 0.33, 0.35], 0.10, 0),
        ));
        // Reeds at the quay: the water edge is a living boundary.
        blueprint.push(inferred(
            HolonForm::Grass {
                min: [water_edge - side * 0.55, wz0 + 0.4],
                max: [water_edge + side * 0.15, wz1 - 0.4],
                y: params.floor - 0.02,
                count: 64,
                seed: 1200,
                height: [0.35, 0.95],
                radius: [0.008, 0.014],
                tip: 0.30,
                lean: 0.24,
                color: [0.20, 0.20, 0.08],
                color_jitter: [0.12, 0.10, 0.04],
            },
            11,
            leaf,
        ));
    }

    // Generated courts beyond the fitted court. Module 0 is the observed
    // court; each later module repeats its relations on the same blueprint.
    let court_depth = params.court[3] - params.court[1];
    for index in 0..params.extension_courts {
        let near_z = params.court[1] - court_depth * index as f32;
        let far_z = near_z - court_depth;
        push_court_extension(
            &mut blueprint,
            params,
            index,
            near_z,
            far_z,
            index + 1 < params.extension_courts,
            params.extension_detail,
            params.contact_hedge,
            params.contact_heat,
            iron,
            leaf,
            wood,
            pave,
            lamp,
        )?;
    }

    if params.terrace_bay {
        let z_near =
            params.court[1] - (params.court[3] - params.court[1]) * params.extension_courts as f32;
        let z_far = z_near - TERRACE_BAY_DEPTH;
        let glass = material([0.08, 0.12, 0.14], 0.15, 0);
        let stone = material([0.32, 0.30, 0.26], 0.9, 6);
        blueprint.push(inferred(
            HolonForm::Ground {
                min: [params.court[0], z_far],
                max: [4.5, z_near],
                y: params.floor + 0.012,
                thickness: 0.02,
            },
            0,
            pave,
        ));
        blueprint.push(inferred(
            HolonForm::Ground {
                min: [4.5, z_far],
                max: [14.8, z_near],
                y: params.floor - 0.44,
                thickness: 0.04,
            },
            12,
            water_surface,
        ));
        blueprint.push(inferred(
            HolonForm::Ground {
                min: [4.5, z_far],
                max: [14.8, z_near],
                y: params.floor - 2.40,
                thickness: 0.08,
            },
            0,
            lake_bed,
        ));
        blueprint.push(inferred(
            HolonForm::Ground {
                min: [4.0, z_far],
                max: [6.2, z_near],
                y: params.floor - 0.2,
                thickness: 0.02,
            },
            5,
            leaf,
        ));
        blueprint.push(inferred(
            HolonForm::Box {
                min: [13.8, params.floor - 0.4, z_far],
                max: [15.2, params.floor + 1.2, z_near],
            },
            5,
            amber,
        ));
        blueprint.push(inferred(
            HolonForm::Box {
                min: [-3.99, params.floor + 0.32, z_far],
                max: [-3.95, params.floor + 1.98, z_near],
            },
            17,
            glass,
        ));
        let mut mz = z_far + 0.2;
        while mz < z_near - 0.2 {
            blueprint.push(inferred(
                HolonForm::Box {
                    min: [-4.0, params.floor + 0.32, mz],
                    max: [-3.90, params.floor + 1.98, mz + 0.055],
                },
                3,
                siding,
            ));
            mz += 1.2;
        }
        blueprint.push(inferred(
            HolonForm::Box {
                min: [-2.9, params.floor, z_far],
                max: [-2.45, params.floor + 0.45, z_near - 1.0],
            },
            0,
            stone,
        ));
        for z in [z_near - 2.5, z_near - 5.5, z_near - 8.5] {
            blueprint.push(inferred(
                HolonForm::Capsule {
                    a: [-3.45, params.floor + 0.75, z],
                    b: [-2.85, params.floor + 0.75, z],
                    radius: 0.34,
                    radius_b: 0.34,
                    blend: 0.0,
                    relief: 0.0,
                },
                0,
                stone,
            ));
            for x in [-3.35, -2.95] {
                blueprint.push(inferred(
                    HolonForm::Capsule {
                        a: [x, params.floor, z],
                        b: [x, params.floor + 0.72, z],
                        radius: 0.045,
                        radius_b: 0.045,
                        blend: 0.0,
                        relief: 0.0,
                    },
                    3,
                    wood,
                ));
            }
        }
        let mut pz = z_near - 1.2;
        while pz > z_far + 0.4 {
            for x in [-1.06, 1.155] {
                blueprint.push(inferred(
                    HolonForm::Capsule {
                        a: [x, params.floor, pz],
                        b: [x, params.floor + 2.9, pz],
                        radius: 0.14,
                        radius_b: 0.14,
                        blend: 0.02,
                        relief: 0.02,
                    },
                    3,
                    wood,
                ));
                for band_y in [params.floor + 0.42, params.floor + 1.35] {
                    blueprint.push(inferred(
                        HolonForm::Capsule {
                            a: [x, band_y, pz],
                            b: [x, band_y + 0.045, pz],
                            radius: 0.146,
                            radius_b: 0.146,
                            blend: 0.0,
                            relief: 0.0,
                        },
                        9,
                        iron,
                    ));
                }
            }
            pz -= 2.8;
        }
        for (ti, z) in [z_near - 2.0, z_near - 6.0].into_iter().enumerate() {
            push_bare_tree(
                &mut blueprint,
                [4.8, params.floor - 0.22, z],
                4100 + ti as u32,
                wood,
            );
        }
        for ty in [params.floor + 0.90, params.floor + 1.50] {
            blueprint.push(inferred(
                HolonForm::Box {
                    min: [-4.0, ty, z_far],
                    max: [-3.90, ty + 0.05, z_near],
                },
                3,
                siding,
            ));
        }
        for (k, gz) in [z_near - 2.0, z_near - 6.5].into_iter().enumerate() {
            blueprint.push(inferred(
                HolonForm::Grass {
                    min: [4.4, gz - 0.9],
                    max: [5.9, gz + 0.9],
                    y: params.floor - 0.20,
                    count: 28,
                    seed: 2400 + k as u64,
                    height: [0.20, 0.55],
                    radius: [0.007, 0.012],
                    tip: 0.18,
                    lean: 0.24,
                    color: [0.10, 0.18, 0.05],
                    color_jitter: [0.05, 0.08, 0.02],
                },
                11,
                leaf,
            ));
        }
        for k in 0..24u32 {
            let t = k as f32;
            let lx = params.court[0] + 0.5 + 3.2 * ((t * 0.618).fract());
            let lz = z_far + 0.4 + (TERRACE_BAY_DEPTH - 0.8) * ((t * 0.414 + 0.1).fract());
            blueprint.push(inferred(
                HolonForm::Ground {
                    min: [lx, lz],
                    max: [lx + 0.05, lz + 0.07],
                    y: params.floor + 0.035,
                    thickness: 0.002,
                },
                12,
                if k % 3 == 0 { amber } else { leaf },
            ));
        }
    }

    // Observed heat -> growth. The top attached seeds unfold vines on the
    // fitted support; residual seeds grow a free clump at the observed point,
    // so the next measurement can see the heat the fitted scene missed.
    let leaf_material = |seed: &HeatSeed| {
        let c = seed.color;
        BlueprintMaterial {
            albedo: [
                c[0] * c[0] * 0.9 + 0.01,
                c[1] * c[1] * 1.05 + 0.02,
                c[2] * c[2] * 0.7,
            ],
            roughness: 0.95,
            emission: 0.0,
            form: rheo_dzog::material::MaterialForm {
                kind: 0,
                depth: 0.020,
                scale: 5.0,
                anisotropy: 0.5,
            },
            ..Default::default()
        }
    };
    for (index, seed) in seeds.iter().filter(|seed| !seed.free).take(12).enumerate() {
        let heat = seed.heat.clamp(0.0, 1.0);
        let n = normalize3(seed.n);
        let up = [0.0, 1.0, 0.0];
        let ten = up[0] * n[0] + up[1] * n[1] + up[2] * n[2];
        let tangent = normalize3([up[0] - n[0] * ten, up[1] - n[1] * ten, up[2] - n[2] * ten]);
        let direction = if n[1] < -0.55 {
            [0.0, -1.0, 0.0]
        } else if n[1] > 0.55 {
            [0.0, 1.0, 0.0]
        } else {
            tangent
        };
        let base = [
            seed.p[0] + n[0] * 0.02,
            seed.p[1] + n[1] * 0.02,
            seed.p[2] + n[2] * 0.02,
        ];
        blueprint.push(inferred(
            HolonForm::Vine {
                base,
                direction,
                length: 0.45 + 0.55 * heat,
                radius: 0.008,
                depth: 1,
                seed: 900 + index as u64,
                curl: 0.30,
                foliage: [0.030 + 0.020 * heat, 0.060 + 0.030 * heat],
                clumps: 1,
                foliage_material: leaf_material(seed),
                foliage_material_id: 11,
                relief: 0.004,
            },
            11,
            wood,
        ));
    }
    for (index, seed) in seeds.iter().filter(|seed| seed.free).take(600).enumerate() {
        let heat = seed.heat.clamp(0.0, 1.0);
        if index < 96 {
            let radius = 0.10 + 0.10 * heat;
            // A free foliage clump is visible but its support cell stays free:
            // residual leaves on a hedge must not close the walk.
            blueprint.push(inferred(
                HolonForm::Foliage {
                    center: seed.p,
                    radius,
                },
                11,
                leaf_material(seed),
            ));
        } else if index < 408 {
            // Past the sphere window: a short thick capsule is the same leaf
            // clump on the capsule budget. Its support cell is free too.
            let length = 0.12 + 0.10 * heat;
            let angle = seed.heat * std::f32::consts::TAU + seed.p[0] * 1.7 + seed.p[2] * 0.9;
            let tangent = [angle.cos(), 0.0, angle.sin()];
            let radius = 0.075 + 0.055 * heat;
            blueprint.push(inferred(
                HolonForm::FoliagePatch {
                    a: [
                        seed.p[0] - tangent[0] * length * 0.5,
                        seed.p[1],
                        seed.p[2] - tangent[2] * length * 0.5,
                    ],
                    b: [
                        seed.p[0] + tangent[0] * length * 0.5,
                        seed.p[1],
                        seed.p[2] + tangent[2] * length * 0.5,
                    ],
                    radius,
                    radius_b: radius * 0.85,
                },
                11,
                leaf_material(seed),
            ));
        } else {
            // The capsule window is full: a thin free panel card is the next
            // residual leaf patch on the panel budget. Clamp it inside the
            // room; the residual cloud can sit exactly on the observed boundary.
            let radius = 0.10 + 0.08 * heat;
            let lo = [
                params.room_min[0] + 0.02,
                params.room_min[1] + 0.02,
                params.room_min[2] + 0.02,
            ];
            let hi = [
                params.room_max[0] - 0.02,
                params.room_max[1] - 0.02,
                params.room_max[2] - 0.02,
            ];
            let min = [
                (seed.p[0] - radius).max(lo[0]),
                (seed.p[1] - 0.012).max(lo[1]),
                (seed.p[2] - radius).max(lo[2]),
            ];
            let max = [
                (seed.p[0] + radius).min(hi[0]),
                (seed.p[1] + 0.012).min(hi[1]),
                (seed.p[2] + radius).min(hi[2]),
            ];
            if (0..3).any(|axis| max[axis] <= min[axis] + 1.0e-4) {
                continue;
            }
            // Two crossed cards per residual point: a flat leaf would vanish
            // edge-on; the cross gives the clump volume on the panel budget.
            let vmin = [
                (seed.p[0] - radius).max(lo[0]),
                (seed.p[1] - radius * 0.8).max(lo[1]),
                (seed.p[2] - 0.012).max(lo[2]),
            ];
            let vmax = [
                (seed.p[0] + radius).min(hi[0]),
                (seed.p[1] + radius * 0.8).min(hi[1]),
                (seed.p[2] + 0.012).min(hi[2]),
            ];
            if (0..3).any(|axis| vmax[axis] <= vmin[axis] + 1.0e-4) {
                continue;
            }
            let material = leaf_material(seed);
            blueprint.push(inferred(HolonForm::FoliageCard { min, max }, 11, material));
            blueprint.push(inferred(
                HolonForm::FoliageCard {
                    min: vmin,
                    max: vmax,
                },
                11,
                material,
            ));
        }
    }

    blueprint.project()
}

#[cfg(test)]
mod tests {
    use super::*;
    use rheo_dzog::projection::Occupancy;

    #[test]
    fn pavilion_family_is_one_complex_with_a_walkable_floor() {
        let params = PavilionParams::fitted();
        let projection = pavilion_family(&params).expect("pavilion projects");
        assert!(projection.stats.panels >= 3, "{:?}", projection.stats);
        assert!(
            projection.stats.capsules >= params.bays as usize * 3,
            "{:?}",
            projection.stats
        );
        assert!(projection.stats.regions > 0, "{:?}", projection.stats);
        let free = projection
            .support
            .cells
            .iter()
            .filter(|cell| matches!(cell, Occupancy::Free))
            .count();
        assert!(free > 0, "the court must retain walkable support");
        let pack = projection.complex.pack();
        let bytes = pack.to_bytes();
        assert_eq!(
            rheo_dzog::holon::HolonPack::from_bytes(&bytes)
                .expect("pack round trip")
                .region_count,
            pack.region_count
        );
    }

    #[test]
    fn a_registered_heat_seed_unfolds_growth_on_the_support() {
        let params = PavilionParams::fitted().shifted_y(0.035);
        let fitted = pavilion_family(&params).expect("fitted pavilion");
        let seed = HeatSeed {
            p: [0.35, params.floor, -18.0],
            n: [0.0, 1.0, 0.0],
            color: [0.18, 0.38, 0.10],
            heat: 0.9,
            free: false,
        };
        let grown = pavilion_family_seeded(&params, &[seed]).expect("seeded pavilion");
        assert!(
            grown.stats.capsules > fitted.stats.capsules,
            "a seed must add a stem: {} -> {}",
            fitted.stats.capsules,
            grown.stats.capsules
        );
        assert!(
            grown.stats.spheres > fitted.stats.spheres,
            "a seed must add leaf clumps: {} -> {}",
            fitted.stats.spheres,
            grown.stats.spheres
        );
    }

    #[test]
    fn extension_courts_are_phase_shifted_on_the_motor() {
        let params = PavilionParams::fitted().extended(2);
        let projection = pavilion_family(&params).expect("extended pavilion");
        let posts: Vec<f32> = projection
            .capsules
            .iter()
            .filter(|capsule| {
                (capsule.a[0] - capsule.b[0]).abs() < 0.1
                    && (capsule.a[1] - params.floor).abs() < 0.02
                    && (capsule.b[1] - params.roof_y).abs() < 0.02
                    && (capsule.radius - params.post_radius * 1.05).abs() < 0.01
            })
            .map(|capsule| capsule.a[2])
            .collect();
        let first = |lo: f32, hi: f32| {
            posts
                .iter()
                .filter(|z| **z > lo && **z < hi)
                .copied()
                .fold(f32::NEG_INFINITY, f32::max)
        };
        let first_court = first(-29.6, -22.4);
        let second_court = first(-36.8, -29.6);
        let depth = params.court[3] - params.court[1];
        let phase = params.bay * 0.5;
        assert!(
            (first_court - second_court - depth - phase).abs() < 1.0e-3,
            "phase: first {first_court} second {second_court} depth {depth} phase {phase}"
        );
    }

    #[test]
    fn extension_repeats_the_court_and_keeps_the_gate_open() {
        let params = PavilionParams::fitted().extended(2);
        let mirrored = mirrored_params(&params);
        let court_depth = mirrored.court[3] - mirrored.court[1];
        let (room_min, _) = pavilion_room(&params);
        assert!(
            (room_min[2] - (params.room_min[2] - court_depth * 2.0)).abs() < 1.0e-4,
            "the pack must reach both generated courts: {}",
            room_min[2]
        );
        let projection = pavilion_family(&params).expect("extended pavilion");
        let cell = |point: [f32; 3]| {
            let support = &projection.support;
            [
                ((point[0] - support.origin[0]) / support.cell).floor() as i32,
                ((point[1] - support.origin[1]) / support.cell).floor() as i32,
                ((point[2] - support.origin[2]) / support.cell).floor() as i32,
            ]
        };
        // The first generated court's gate is the fitted far hedge's gap: the
        // walker crosses at the same floor and the hedge still bounds it.
        let gate_z = mirrored.court[1];
        let gate = cell([0.0, mirrored.floor + 0.1, gate_z + 0.17]);
        assert!(!projection.support.blocked(gate), "gate cell is sealed");
        let hedge = cell([
            mirrored.court[0] + 0.17,
            mirrored.floor + 0.1,
            gate_z + 0.17,
        ]);
        assert!(projection.support.blocked(hedge), "hedge cell is open");
    }

    #[test]
    fn siding_laps_are_periodic_plane_leaves() {
        let params = PavilionParams::fitted();
        let projection = pavilion_family(&params).expect("fitted pavilion");
        let mirrored = mirrored_params(&params);
        let face = mirrored.wall_x + 0.06;
        let laps: Vec<_> = projection
            .panels
            .iter()
            .filter(|panel| {
                let width = panel.max[0] - panel.min[0];
                let height = panel.max[1] - panel.min[1];
                width > 0.001
                    && width < 0.1
                    && height > 0.05
                    && height < 0.2
                    && (panel.min[0] - face).abs() < 0.03
            })
            .collect();
        assert!(laps.len() >= 4, "lap leaves: {}", laps.len());
        let offsets: std::collections::BTreeSet<i32> = laps
            .iter()
            .map(|panel| (panel.min[0] * 1000.0).round() as i32)
            .collect();
        assert!(
            offsets.len() >= 2,
            "the periodic contact phase must vary lap depth: {offsets:?}"
        );
    }

    #[test]
    fn long_walls_are_continuous() {
        let params = PavilionParams::fitted();
        let projection = pavilion_family(&params).expect("fitted pavilion");
        let wall_x = -params.wall_x;
        let wall_panels = projection
            .panels
            .iter()
            .filter(|panel| {
                (panel.min[0] - wall_x).abs() < 1.0e-3 && (panel.max[0] - panel.min[0]) < 0.1
            })
            .count();
        assert_eq!(
            wall_panels, 1,
            "the right wall is continuous; bay p-sets are table data, got {wall_panels}"
        );
    }

    #[test]
    fn posts_are_a_motor_orbit_not_a_position_table() {
        let params = PavilionParams::fitted();
        let bay = Pga3::translator([0.0, 0.0, -params.bay]).expect("bay");
        let post = Line3::through(
            [params.post_rows[0], params.floor, params.start_z],
            [params.post_rows[0], params.roof_y, params.start_z],
        )
        .expect("post");
        let mut motor = Pga3::translator([0.0, 0.0, 0.0]).expect("identity");
        for _ in 0..params.bays {
            let line = motor.transform_line(&post).expect("orbit");
            let base = line.closest_point([params.post_rows[0], params.floor, 0.0]);
            assert!(base[1] >= params.floor - 1.0e-3);
            assert!(line.unit_direction()[1].abs() > 0.999);
            motor = motor.geo_mul(&bay);
        }
    }
}
