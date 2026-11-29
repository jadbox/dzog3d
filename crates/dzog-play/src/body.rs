//! Layered body plans: one plan, data layers, sections out.
//!
//! A creature, a pickup and an anchored torch are plans over the same closed
//! segment set. The renderer receives capsules; it never learns a type name.

use rheo_dzog_render::room::Capsule;
use serde::Deserialize;

/// Ordered detail layers. The plan is primary; a layer is a projection.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, serde::Serialize)]
pub enum BodyLayer {
    Mass,
    Articulation,
    Armor,
    Surface,
    Detail,
    Marker,
}

/// Appearance roles map to the one creature colour pool.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, serde::Serialize)]
pub enum BodyRole {
    Skin,
    Dark,
    Bone,
    Armor,
    /// Woven cloth: the tunic, trousers and sleeves. Optics, not a colour -- a
    /// garment is a garment whether it is dyed grey or blue.
    Cloth,
    Eye,
}

/// One field element in the plan, in body-local coordinates.
#[derive(Clone, Debug, PartialEq, Deserialize, serde::Serialize)]
pub struct PlanSegment {
    pub layer: BodyLayer,
    pub role: BodyRole,
    pub a: [f32; 3],
    pub b: [f32; 3],
    pub radius: f32,
    /// Distal radius at `b`. Zero keeps a uniform capsule (`radius_b == radius`);
    /// distinct values form a tapered rounded cone.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub radius_b: f32,
    /// Smooth-minimum field superposition radius (metres). `0` = rigid hit,
    /// `> 0` = organic/armored smooth blend, `< 0` = smooth cavity carve.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub blend: f32,
    /// 3-D holographic gyroid surface relief amplitude (metres).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub relief: f32,
    /// Per-axis gain applied to `phase.sin() * 0.12`.
    #[serde(default)]
    pub phase: [f32; 3],
    /// Per-axis gain applied to the attack lift.
    #[serde(default)]
    pub attack: [f32; 3],
    /// Proximal segment. The parent's distal motion carries this segment's
    /// proximal joint, so a limb chain stays connected when it swings.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<usize>,
    /// Optics of the part, as data. Negative means "take the role's value", so a
    /// plan written before optics existed still means what it meant: a rifle's
    /// steel and a tunic's cloth are one field with two material records.
    #[serde(default = "unset", skip_serializing_if = "is_negative")]
    pub metallic: f32,
    #[serde(default = "unset", skip_serializing_if = "is_negative")]
    pub roughness: f32,
    /// Self-emission, as data: a muzzle, a lamp, a glowing eye. Negative means
    /// the role decides (only the eye emits by default).
    #[serde(default = "unset", skip_serializing_if = "is_negative")]
    pub emission: f32,
}

fn is_negative(v: &f32) -> bool {
    *v < 0.0
}

/// An omitted optic means "the role decides", not "zero".
fn unset() -> f32 {
    -1.0
}

impl Default for PlanSegment {
    fn default() -> Self {
        Self {
            layer: BodyLayer::Mass,
            role: BodyRole::Skin,
            a: [0.0; 3],
            b: [0.0; 3],
            radius: 0.0,
            radius_b: 0.0,
            blend: 0.0,
            relief: 0.0,
            phase: [0.0; 3],
            attack: [0.0; 3],
            parent: None,
            metallic: -1.0,
            roughness: -1.0,
            emission: -1.0,
        }
    }
}
fn is_zero(v: &f32) -> bool {
    *v == 0.0
}

impl PlanSegment {
    fn new(layer: BodyLayer, role: BodyRole, a: [f32; 3], b: [f32; 3], radius: f32) -> Self {
        Self {
            layer,
            role,
            a,
            b,
            radius,
            radius_b: 0.0,
            blend: 0.0,
            relief: 0.0,
            phase: [0.0; 3],
            attack: [0.0; 3],
            parent: None,
            metallic: -1.0,
            roughness: -1.0,
            emission: -1.0,
        }
    }
}

/// A body plan is an ordered segment set. The operator set is closed:
/// chain, branch, mirror, attach. No per-kind Rust function.
#[derive(Clone, Debug, PartialEq, Deserialize, serde::Serialize)]
pub struct BodyPlan {
    pub segments: Vec<PlanSegment>,
}

impl Default for BodyPlan {
    fn default() -> Self {
        default_creature_plan()
    }
}

/// The authored creature: mass, articulation, surface ornament, markers.
pub fn default_creature_plan() -> BodyPlan {
    humanoid_plan(HumanoidBuild::default())
}

/// Proportions and morphological layers for the humanoid skeleton. Every 3-D
/// humanoid creature across games is this one generator at a different build:
/// uniformed guard, heavy armored knight/ogre, bare-skinned demon. The plan is
/// data; the projector applies the pose; no renderer branch names a family.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize, serde::Serialize)]
#[serde(default)]
pub struct HumanoidBuild {
    pub height: f32,
    pub bulk: f32,
    /// Half shoulder width.
    pub shoulder: f32,
    /// Half hip width.
    pub hip: f32,
    pub head: f32,
    pub horn: f32,
    /// Forward lean of the upper body, 0..1.
    pub hunch: f32,
    /// Armor plate coverage, 0..1.
    pub armor: f32,
    /// Shoulder spike strength, 0..1.
    pub spikes: f32,
    /// Uniform/tunic/boots coverage, 0..1. Above 0.5 the torso, sleeves and
    /// trousers project onto `Armor`, boots onto `Dark`, while face and hands
    /// remain `Skin`.
    pub clothing: f32,
    /// Helmet / visor coverage over the skull, 0..1.
    pub headgear: f32,
    /// Monster snout/teeth prominence, 0..1. Zero keeps a clean human face.
    pub jaw: f32,
    /// Held weapon length attached to the right hand, 0..1. Follows the arm
    /// chain and attack lift automatically.
    pub held_reach: f32,
}

impl Default for HumanoidBuild {
    fn default() -> Self {
        Self {
            height: 1.90,
            bulk: 1.0,
            shoulder: 0.24,
            hip: 0.11,
            head: 0.13,
            horn: 0.10,
            hunch: 0.25,
            armor: 0.5,
            spikes: 0.5,
            clothing: 0.0,
            headgear: 0.0,
            jaw: 1.0,
            held_reach: 0.0,
        }
    }
}

impl HumanoidBuild {
    /// Upright uniformed soldier: tunic, boots, helmet, clean face, rifle.
    pub fn guard() -> Self {
        Self {
            height: 1.82,
            bulk: 0.92,
            shoulder: 0.26,
            hip: 0.10,
            head: 0.115,
            horn: 0.0,
            hunch: 0.0,
            armor: 0.55,
            spikes: 0.0,
            clothing: 1.0,
            headgear: 0.65,
            jaw: 0.0,
            held_reach: 0.70,
        }
    }

    /// Heavy armored ogre / knight: hunched, iron plate, helm/brow, heavy weapon.
    pub fn brute() -> Self {
        Self {
            height: 2.02,
            bulk: 1.24,
            shoulder: 0.30,
            hip: 0.14,
            head: 0.14,
            horn: 0.14,
            hunch: 0.42,
            armor: 1.0,
            spikes: 0.65,
            clothing: 1.0,
            headgear: 0.85,
            jaw: 0.85,
            held_reach: 0.95,
        }
    }

    /// Bare-skinned hunched demon: horned, spiked, clawed, no armor or weapon.
    pub fn imp() -> Self {
        Self {
            height: 1.80,
            bulk: 0.95,
            shoulder: 0.22,
            hip: 0.10,
            head: 0.135,
            horn: 0.12,
            hunch: 0.55,
            armor: 0.0,
            spikes: 1.0,
            clothing: 0.0,
            headgear: 0.0,
            jaw: 1.0,
            held_reach: 0.0,
        }
    }
}


/// What a silhouette fit measured, and whether the anatomy could bend to it.
pub struct SilhouetteFit {
    pub height: f32,
    /// Bands the mask supported, and how many of those demanded more than the
    /// anatomy allows. A majority means the mask is not this body.
    pub bands: usize,
    pub clamped: usize,
}
/// Refine an inferred plan's proportions from one observed silhouette.
///
/// The anatomy is inference: a single view cannot see a body's depth, its far
/// limbs, or what is behind it. The silhouette *can* say how wide the body is at
/// each height, and that is the part of the form the observation actually
/// carries. So the plan keeps its bones and takes the observed widths:
///
/// 1. band the observed mask by height fraction and take each band's half-width;
/// 2. band the plan the same way and take its own half-width;
/// 3. scale each band's radii and lateral offsets by the measured ratio.
///
/// The ratio is clamped, and a band with no observed pixels keeps the plan's
/// width, so a fragment of a figure -- or a crop that is not the actor at all --
/// cannot turn the body into something the observation never showed. Two passes,
/// because scaling a band moves the profile the next band is compared against.
///
/// Returns the measured body height (the plan's own), so the caller can place it.
pub fn fit_to_silhouette(plan: &mut BodyPlan, mask: &[f32], w: usize, h: usize) -> SilhouetteFit {
    const BANDS: usize = 12;
    /// A silhouette bounds a body's width; it does not license a new topology.
    const NARROWEST: f32 = 0.75;
    const WIDEST: f32 = 1.35;
    let mut height = 0.0f32;
    let mut measure = |plan: &BodyPlan| {
        plan.segments
            .iter()
            .map(|segment| segment.a[1].max(segment.b[1]) + segment.radius)
            .fold(0.0f32, f32::max)
    };
    height = measure(plan);
    if height <= 0.05 || w == 0 || h == 0 {
        return SilhouetteFit {
            height: height.max(0.05),
            bands: 0,
            clamped: 0,
        };
    }
    let band = |y: f32| (((y / height) * BANDS as f32) as usize).min(BANDS - 1);

    // The observation's half-width per band, in the plan's own metres. The mask
    // fills the body box: its width maps to `height * w / h`.
    let metres_per_px = height / h as f32;
    let mut observed = [0.0f32; BANDS];
    let mut support = [false; BANDS];
    for y in 0..h {
        let mut lo = usize::MAX;
        let mut hi = 0usize;
        for x in 0..w {
            if mask[y * w + x] >= 0.40 {
                lo = lo.min(x);
                hi = hi.max(x);
            }
        }
        if lo > hi {
            continue;
        }
        // Rows are drawn top-down; the plan's y is up.
        let v = (1.0 - (y as f32 + 0.5) / h as f32) * height;
        let index = band(v);
        observed[index] = observed[index].max(0.5 * (hi - lo + 1) as f32 * metres_per_px);
        support[index] = true;
    }

    // The clamp bounds the TOTAL move, not each pass. A per-pass clamp compounds:
    // two passes of 1.35 inflate a head by 1.82, which is how a figure became a
    // marshmallow. `applied` is the scale the plan has already taken.
    let mut applied = [1.0f32; BANDS];
    let mut clamped = [false; BANDS];
    for _ in 0..2 {
        let mut planned = [0.0f32; BANDS];
        for segment in &plan.segments {
            let y = 0.5 * (segment.a[1] + segment.b[1]);
            let half = segment.a[0].abs().max(segment.b[0].abs()) + segment.radius;
            let index = band(y);
            planned[index] = planned[index].max(half);
        }
        let mut step = [1.0f32; BANDS];
        for index in 0..BANDS {
            if !support[index] || planned[index] <= 1.0e-4 {
                continue;
            }
            let want = applied[index] * observed[index] / planned[index];
            let target = want.clamp(NARROWEST, WIDEST);
            clamped[index] |= (want - target).abs() > 1.0e-4;
            step[index] = target / applied[index];
            applied[index] = target;
        }
        // A band is a slice of one body; its neighbours' ratios are evidence too.
        let smooth: [f32; BANDS] = std::array::from_fn(|index| {
            let lo = step[index.saturating_sub(1)];
            let hi = step[(index + 1).min(BANDS - 1)];
            0.25 * lo + 0.5 * step[index] + 0.25 * hi
        });
        for segment in plan.segments.iter_mut() {
            let y = 0.5 * (segment.a[1] + segment.b[1]);
            let scale = smooth[band(y)];
            for point in [&mut segment.a, &mut segment.b] {
                point[0] *= scale;
                point[2] *= scale;
            }
            segment.radius *= scale;
            if segment.radius_b > 0.0 {
                segment.radius_b *= scale;
            }
        }
    }
    SilhouetteFit {
        height,
        bands: support.iter().filter(|s| **s).count(),
        clamped: (0..BANDS).filter(|index| support[*index] && clamped[*index]).count(),
    }
}

fn push_bone(
    segments: &mut Vec<PlanSegment>,
    layer: BodyLayer,
    role: BodyRole,
    a: [f32; 3],
    b: [f32; 3],
    radius: f32,
    parent: Option<usize>,
    phase: [f32; 3],
    attack: [f32; 3],
) -> usize {
    let mut segment = PlanSegment::new(layer, role, a, b, radius);
    segment.parent = parent;
    segment.phase = phase;
    segment.attack = attack;
    segments.push(segment);
    segments.len() - 1
}

#[allow(clippy::too_many_arguments)]
fn push_sculpted(
    segments: &mut Vec<PlanSegment>,
    layer: BodyLayer,
    role: BodyRole,
    a: [f32; 3],
    b: [f32; 3],
    radius_a: f32,
    radius_b: f32,
    blend: f32,
    relief: f32,
    parent: Option<usize>,
    phase: [f32; 3],
    attack: [f32; 3],
) -> usize {
    let mut segment = PlanSegment::new(layer, role, a, b, radius_a);
    segment.radius_b = radius_b;
    segment.blend = blend;
    segment.relief = relief;
    segment.parent = parent;
    segment.phase = phase;
    segment.attack = attack;
    segments.push(segment);
    segments.len() - 1
}

/// One upright holographic field body: tapered core (`pelvis -> waist -> chest
/// -> deltoids -> neck -> cranium`), carved eye sockets & mouth/visor hollows,
/// smooth-blended articulated limbs, flared headgear/armor, and sharp tapered
/// surface detail. Every 3-D humanoid across games projects from this one field.
pub fn humanoid_plan(build: HumanoidBuild) -> BodyPlan {
    let h = build.height;
    let b = build.bulk;
    let hip = h * 0.47;
    let knee = h * 0.27;
    let ankle = h * 0.065;
    let chest = h * 0.72;
    let shoulder = h * 0.82;
    let neck = h * 0.865;
    let head0 = h * 0.885;
    let head1 = h * 0.99;
    let sx = build.shoulder;
    let hx = build.hip;
    let plate = build.armor.clamp(0.0, 1.0);
    let spike = build.spikes.clamp(0.0, 1.0);
    let clothed = build.clothing >= 0.5;
    let body_role = if clothed {
        BodyRole::Cloth
    } else {
        BodyRole::Skin
    };
    let boot_role = if clothed {
        BodyRole::Dark
    } else {
        BodyRole::Skin
    };
    let body_relief = if clothed { 0.0045 } else { 0.0075 };
    let armor_relief = 0.0055;
    let head_r = build.head * b;
    let chest_r = 0.175 * b;
    let mut segments = Vec::new();

    // 1. Sculpted Mass: tapered pelvis -> narrow waist -> broad pectoral chest
    //    -> deltoids -> tapered neck -> cranium. Smooth `smin` merges them
    //    into one continuous manifold with zero ball-on-stick seams.
    let pelvis = push_sculpted(
        &mut segments,
        BodyLayer::Mass,
        body_role,
        [0.0, hip - 0.08, 0.0],
        [0.0, hip + 0.06, 0.0],
        0.155 * b,
        0.130 * b,
        0.055,
        body_relief,
        None,
        [0.0; 3],
        [0.0; 3],
    );
    let abdomen = push_sculpted(
        &mut segments,
        BodyLayer::Mass,
        body_role,
        [0.0, hip + 0.06, 0.0],
        [0.0, chest, 0.015],
        0.132 * b,
        0.190 * b,
        0.065,
        body_relief,
        Some(pelvis),
        [0.0; 3],
        [0.0; 3],
    );
    let torso = push_sculpted(
        &mut segments,
        BodyLayer::Mass,
        body_role,
        [0.0, chest, 0.015],
        [0.0, shoulder, 0.0],
        0.195 * b,
        0.165 * b,
        0.065,
        body_relief,
        Some(abdomen),
        [0.0; 3],
        [0.0; 3],
    );
    let shoulder_l = push_sculpted(
        &mut segments,
        BodyLayer::Mass,
        body_role,
        [0.0, shoulder - 0.01, 0.02],
        [-sx, shoulder - 0.02, 0.0],
        0.130 * b,
        0.088 * b,
        0.060,
        body_relief,
        Some(torso),
        [0.0; 3],
        [0.0; 3],
    );
    let shoulder_r = push_sculpted(
        &mut segments,
        BodyLayer::Mass,
        body_role,
        [0.0, shoulder - 0.01, 0.02],
        [sx, shoulder - 0.02, 0.0],
        0.130 * b,
        0.088 * b,
        0.060,
        body_relief,
        Some(torso),
        [0.0; 3],
        [0.0; 3],
    );
    let neck_bone = push_sculpted(
        &mut segments,
        BodyLayer::Mass,
        BodyRole::Skin,
        [0.0, shoulder, 0.0],
        [0.0, neck, 0.015],
        0.075 * b,
        0.062 * b,
        0.042,
        0.003,
        Some(torso),
        [0.0, 0.20, 0.0],
        [0.0; 3],
    );
    // A skull is widest across the ears and narrower at the crown and the jaw.
    // The reverse -- narrow at the jaw, widest at the top -- is a cone, and a
    // helmet built over it inherits the cone.
    let head = push_sculpted(
        &mut segments,
        BodyLayer::Mass,
        BodyRole::Skin,
        [0.0, head0, 0.025],
        [0.0, head1, 0.015],
        build.head * 1.02 * b,
        build.head * 0.90 * b,
        0.038,
        0.003,
        Some(neck_bone),
        [0.0, 0.15, 0.0],
        [0.0; 3],
    );
    let face_z = 0.02 + head_r * 0.92;
    let eye_y = head1 - head_r * 0.62;
    let eye_x = head_r * 0.36;
    // The face stands clear of the helmet. A face plate flush with the helmet's
    // radius is a helmet with no face: the shell wins the union, and the figure
    // reads as an egg. The plate is pushed out in front of the shell.
    push_sculpted(
        &mut segments,
        BodyLayer::Surface,
        BodyRole::Skin,
        [
            -head_r * 0.58,
            eye_y + head_r * 0.20,
            face_z + head_r * 0.10,
        ],
        [head_r * 0.58, eye_y + head_r * 0.20, face_z + head_r * 0.10],
        head_r * 0.34,
        head_r * 0.30,
        0.026,
        0.004,
        Some(head),
        [0.0; 3],
        [0.0; 3],
    );
    // A brow ridge above the eyes: one line across the face is what makes a
    // face read at game distance, more than a drawn mouth.
    push_sculpted(
        &mut segments,
        BodyLayer::Surface,
        BodyRole::Skin,
        [
            -head_r * 0.40,
            eye_y + head_r * 0.42,
            face_z + head_r * 0.14,
        ],
        [head_r * 0.40, eye_y + head_r * 0.42, face_z + head_r * 0.14],
        head_r * 0.14,
        head_r * 0.14,
        0.014,
        0.002,
        Some(head),
        [0.0; 3],
        [0.0; 3],
    );

    // A nose is a ridge between the sockets, not a sphere: it is what makes a
    // face read as a face rather than as two goggles on a helmet.
    push_sculpted(
        &mut segments,
        BodyLayer::Surface,
        BodyRole::Skin,
        [0.0, eye_y - head_r * 0.04, face_z + head_r * 0.16],
        [0.0, eye_y - head_r * 0.30, face_z + head_r * 0.26],
        head_r * 0.070,
        head_r * 0.090,
        0.012,
        0.002,
        Some(head),
        [0.0; 3],
        [0.0; 3],
    );
    // 2. Negative Field Carving (`blend < 0`): carve 3-D eye sockets and
    //    mouth hollows proportionally to `head_r` BEFORE placing eyes/fangs.
    for side in [-1.0f32, 1.0] {
        push_sculpted(
            &mut segments,
            BodyLayer::Surface,
            BodyRole::Dark,
            [side * eye_x, eye_y, face_z - head_r * 0.04],
            [side * eye_x, eye_y, face_z + head_r * 0.26],
            head_r * 0.13,
            head_r * 0.15,
            -0.016,
            0.0,
            Some(head),
            [0.0; 3],
            [0.0; 3],
        );
    }
    if build.jaw > 0.0 {
        let j = build.jaw.clamp(0.0, 1.0);
        let jaw_z = face_z - head_r * 0.15 + head_r * 0.22 * j;
        let jaw_idx = push_sculpted(
            &mut segments,
            BodyLayer::Surface,
            BodyRole::Skin,
            [-head_r * 0.48, head0 + 0.01, jaw_z],
            [head_r * 0.48, head0 + 0.01, jaw_z],
            head_r * 0.34,
            head_r * 0.34,
            0.022,
            0.005,
            Some(head),
            [0.0; 3],
            [0.0; 3],
        );
        push_sculpted(
            &mut segments,
            BodyLayer::Surface,
            BodyRole::Dark,
            [-head_r * 0.42, head0 + head_r * 0.22, jaw_z + head_r * 0.14],
            [head_r * 0.42, head0 + head_r * 0.22, jaw_z + head_r * 0.48],
            head_r * 0.20,
            head_r * 0.24,
            -0.014,
            0.0,
            Some(jaw_idx),
            [0.0; 3],
            [0.0; 3],
        );
        for frac in [-0.30f32, -0.10, 0.10, 0.30] {
            push_sculpted(
                &mut segments,
                BodyLayer::Detail,
                BodyRole::Bone,
                [head_r * frac, head0 + head_r * 0.36, jaw_z + head_r * 0.26],
                [head_r * frac, head0 + head_r * 0.14, jaw_z + head_r * 0.30],
                head_r * 0.08,
                head_r * 0.022,
                0.005,
                0.0,
                Some(jaw_idx),
                [0.0; 3],
                [0.0; 3],
            );
        }
    }

    // 3. Articulated Limbs: tapered thighs -> calves -> boots, tapered biceps
    //    -> forearms -> hands, smoothly blended across joints.
    for side in [-1.0f32, 1.0] {
        let thigh = push_sculpted(
            &mut segments,
            BodyLayer::Articulation,
            body_role,
            [side * hx, hip - 0.02, 0.0],
            [side * (hx + 0.03), knee, 0.02],
            0.105 * b,
            0.072 * b,
            0.048,
            body_relief,
            Some(pelvis),
            [0.0, 0.0, side],
            [0.0; 3],
        );
        let shin = push_sculpted(
            &mut segments,
            BodyLayer::Articulation,
            boot_role,
            [side * (hx + 0.03), knee, 0.02],
            [side * 0.14, ankle, 0.03],
            0.076 * b,
            0.050 * b,
            0.032,
            0.003,
            Some(thigh),
            [0.0, 0.0, side * 0.35],
            [0.0; 3],
        );
        push_sculpted(
            &mut segments,
            BodyLayer::Articulation,
            boot_role,
            [side * 0.14, ankle, 0.0],
            [side * 0.14, ankle - 0.025, 0.18],
            0.062 * b,
            0.046 * b,
            0.022,
            0.002,
            Some(shin),
            [0.0; 3],
            [0.0; 3],
        );
    }

    for side in [-1.0f32, 1.0] {
        let shoulder_bone = if side < 0.0 { shoulder_l } else { shoulder_r };
        let aim_forward = if side > 0.0 && build.held_reach > 0.0 {
            0.22
        } else {
            0.06
        };
        let upper = push_sculpted(
            &mut segments,
            BodyLayer::Articulation,
            body_role,
            [side * sx, shoulder - 0.02, 0.0],
            [side * (sx + 0.075), shoulder - 0.29, 0.04],
            0.082 * b,
            0.058 * b,
            0.045,
            body_relief,
            Some(shoulder_bone),
            [0.0, 0.0, -side],
            [0.0, 0.35, 0.0],
        );
        let forearm = push_sculpted(
            &mut segments,
            BodyLayer::Articulation,
            body_role,
            [side * (sx + 0.075), shoulder - 0.29, 0.04],
            [side * (sx + 0.10), shoulder - 0.54, aim_forward],
            0.062 * b,
            0.042 * b,
            0.034,
            body_relief,
            Some(upper),
            [0.0, 0.0, side * 0.35],
            [0.0, 0.85, 0.0],
        );
        let hand = push_sculpted(
            &mut segments,
            BodyLayer::Articulation,
            BodyRole::Skin,
            [side * (sx + 0.10), shoulder - 0.54, aim_forward],
            [side * (sx + 0.11), shoulder - 0.60, aim_forward + 0.06],
            0.048 * b,
            0.036 * b,
            0.018,
            0.002,
            Some(forearm),
            [0.0; 3],
            [0.0, 0.35, 0.0],
        );
        if side > 0.0 && build.held_reach > 0.0 {
            let reach = build.held_reach.clamp(0.2, 1.2);
            let hx_w = sx + 0.10;
            let hy_w = shoulder - 0.56;
            let hz_w = aim_forward + 0.04;
            // A rifle is one field body with five parts, not a baton: a wooden
            // stock, a steel receiver, a long barrel, a magazine and a sight.
            // Each part carries its own optics as data, so the steel catches the
            // lamps and the stock does not -- one surface, two materials.
            let steel = (0.55, 0.52);
            let wood = (0.00, 0.62);
            let parts: [([f32; 3], [f32; 3], f32, f32, BodyRole, (f32, f32)); 6] = [
                (
                    [0.0, -0.010, -0.10 * reach],
                    [0.0, -0.020, 0.02 * reach],
                    (0.030 + 0.014 * reach) * b,
                    (0.026 + 0.010 * reach) * b,
                    BodyRole::Dark,
                    wood,
                ),
                (
                    [0.0, 0.0, 0.02 * reach],
                    [0.0, 0.0, 0.22 * reach],
                    (0.034 + 0.010 * reach) * b,
                    (0.030 + 0.008 * reach) * b,
                    BodyRole::Armor,
                    steel,
                ),
                (
                    [0.0, 0.006, 0.12 * reach],
                    [0.0, 0.006, 0.34 * reach],
                    (0.015 + 0.005 * reach) * b,
                    (0.011 + 0.003 * reach) * b,
                    BodyRole::Armor,
                    steel,
                ),
                (
                    [0.0, 0.006, 0.86 * reach],
                    [0.0, 0.006, 0.39 * reach],
                    0.014 * b,
                    0.012 * b,
                    BodyRole::Eye,
                    (0.0, 0.30),
                ),
                (
                    [0.0, -0.030, 0.12 * reach],
                    [0.0, -0.110 * reach, 0.14 * reach],
                    0.020 * b,
                    0.018 * b,
                    BodyRole::Dark,
                    (0.80, 0.42),
                ),
                (
                    [0.0, 0.040, 0.30 * reach],
                    [0.0, 0.048, 0.34 * reach],
                    0.010 * b,
                    0.009 * b,
                    BodyRole::Armor,
                    steel,
                ),
            ];
            // The rifle is carried across the body, not aimed down the lens: a
            // weapon pointing at the observer foreshortens to a blob. The swing
            // is the pose, the parts are the weapon.
            let swing = 0.62f32;
            let (swing_sin, swing_cos) = swing.sin_cos();
            let turned = |p: [f32; 3]| {
                [
                    p[0] * swing_cos + p[2] * swing_sin,
                    p[1],
                    -p[0] * swing_sin + p[2] * swing_cos,
                ]
            };
            for (a, b, ra, rb, role, (metallic, roughness)) in parts {
                let (a, b) = (turned(a), turned(b));
                let index = push_sculpted(
                    &mut segments,
                    BodyLayer::Surface,
                    role,
                    [hx_w + a[0], hy_w + a[1], hz_w + a[2]],
                    [hx_w + b[0], hy_w + b[1], hz_w + b[2]],
                    ra,
                    rb,
                    0.006,
                    0.0015,
                    Some(hand),
                    [0.0; 3],
                    [0.0, 0.25, 0.0],
                );
                segments[index].metallic = metallic;
                segments[index].roughness = roughness;
                // A part whose role is Eye emits: the muzzle is not a hole, it is
                // the one part of the weapon that is a source.
                if role == BodyRole::Eye {
                    segments[index].emission = 2.0;
                }
            }
        } else {
            for finger in 0..3 {
                let x = side * (sx + 0.105 + finger as f32 * 0.013);
                push_sculpted(
                    &mut segments,
                    BodyLayer::Detail,
                    BodyRole::Bone,
                    [
                        x,
                        shoulder - 0.60,
                        aim_forward + 0.06 + finger as f32 * 0.012,
                    ],
                    [
                        x,
                        shoulder - 0.67,
                        aim_forward + 0.10 + finger as f32 * 0.012,
                    ],
                    0.012 * b,
                    0.003 * b,
                    0.006,
                    0.0,
                    Some(hand),
                    [0.0; 3],
                    [0.0, 0.4, 0.0],
                );
            }
        }
        if plate > 0.0 {
            push_sculpted(
                &mut segments,
                BodyLayer::Armor,
                BodyRole::Armor,
                [side * (sx - 0.02), shoulder + 0.035, 0.0],
                [side * (sx + 0.085), shoulder - 0.035, 0.0],
                0.095 * b * plate,
                0.062 * b * plate,
                0.020,
                armor_relief,
                Some(shoulder_bone),
                [0.0; 3],
                [0.0; 3],
            );
        }
    }

    // 4. Headgear, Armor Plates, Horns, and Spikes (crisp bevel blend).
    if build.headgear > 0.0 {
        let hg = build.headgear.clamp(0.0, 1.0);
        // A helmet is a dome of the uniform's own material, not a dark taper:
        // a 1.24 -> 0.96 taper with a crisp blend reads as a pointed cap, which
        // is a hat, not a helmet. The crown keeps a wide radius and blends wide.
        push_sculpted(
            &mut segments,
            BodyLayer::Armor,
            BodyRole::Armor,
            [0.0, head1 - 0.040, -0.010],
            [0.0, head1 + 0.030 * hg, -0.018],
            build.head * 1.30 * b,
            build.head * 1.16 * b,
            0.030,
            armor_relief,
            Some(head),
            [0.0; 3],
            [0.0; 3],
        );
        // Helmet front brim sits strictly ABOVE eye_y so it shades the sockets
        // without burying the eyes at any scale. It is the dome's material: one
        // garment, one colour.
        push_sculpted(
            &mut segments,
            BodyLayer::Armor,
            BodyRole::Armor,
            [
                -head_r * 0.78,
                eye_y + head_r * 0.44,
                face_z - head_r * 0.05,
            ],
            [head_r * 0.78, eye_y + head_r * 0.44, face_z - head_r * 0.05],
            head_r * (0.10 + 0.06 * hg),
            head_r * (0.10 + 0.06 * hg),
            0.010,
            armor_relief,
            Some(head),
            [0.0; 3],
            [0.0; 3],
        );
        // The rim is a ring, not a front bar: a helmet reads by its edge.
        for side in [-1.0f32, 1.0] {
            push_sculpted(
                &mut segments,
                BodyLayer::Armor,
                BodyRole::Armor,
                [
                    side * head_r * 0.80,
                    eye_y + head_r * 0.44,
                    face_z - head_r * 0.10,
                ],
                [
                    side * head_r * 0.60,
                    eye_y + head_r * 0.44,
                    -head_r * 0.62,
                ],
                head_r * 0.095,
                head_r * 0.085,
                0.010,
                armor_relief,
                Some(head),
                [0.0; 3],
                [0.0; 3],
            );
        }
        push_sculpted(
            &mut segments,
            BodyLayer::Armor,
            BodyRole::Armor,
            [-head_r * 0.60, eye_y + head_r * 0.44, -head_r * 0.62],
            [head_r * 0.60, eye_y + head_r * 0.44, -head_r * 0.62],
            head_r * 0.085,
            head_r * 0.085,
            0.010,
            armor_relief,
            Some(head),
            [0.0; 3],
            [0.0; 3],
        );
        if hg > 0.75 {
            for side in [-1.0f32, 1.0] {
                push_sculpted(
                    &mut segments,
                    BodyLayer::Armor,
                    BodyRole::Dark,
                    [
                        side * head_r * 0.92,
                        eye_y + head_r * 0.20,
                        face_z - head_r * 0.45,
                    ],
                    [side * head_r * 0.78, head0 + 0.01, face_z - head_r * 0.15],
                    head_r * 0.28,
                    head_r * 0.20,
                    0.014,
                    armor_relief,
                    Some(head),
                    [0.0; 3],
                    [0.0; 3],
                );
            }
        }
    }
    if plate > 0.0 {
        // Sculpted cuirass proud of `chest_r` so iron armor reads cleanly over
        // the tunic/body mass at any bulk.
        push_sculpted(
            &mut segments,
            BodyLayer::Armor,
            if clothed {
                BodyRole::Dark
            } else {
                BodyRole::Armor
            },
            [-sx * 0.56, chest + 0.055, chest_r * 0.78],
            [sx * 0.56, chest + 0.055, chest_r * 0.78],
            0.058 * b * plate,
            0.058 * b * plate,
            0.016,
            armor_relief,
            Some(torso),
            [0.0; 3],
            [0.0; 3],
        );
        push_sculpted(
            &mut segments,
            BodyLayer::Armor,
            BodyRole::Dark,
            [-hx * 1.25, hip + 0.02, 0.135 * b],
            [hx * 1.25, hip + 0.02, 0.135 * b],
            0.044 * b * plate,
            0.044 * b * plate,
            0.014,
            0.002,
            Some(pelvis),
            [0.0; 3],
            [0.0; 3],
        );
    }
    // Cloth is volume, not paint. A tunic hangs from the shoulders past the
    // hips, so it is a shell wider than the body with a hem the legs emerge
    // from; sleeves are a second shell over the upper arms, ending at a cuff.
    // Without these the figure is a body-coloured suit -- the VLM reads it as
    // naked, which is exactly what a body-tight uniform is.
    if clothed {
        push_sculpted(
            &mut segments,
            BodyLayer::Armor,
            BodyRole::Cloth,
            [0.0, chest + 0.02, 0.010],
            [0.0, hip - 0.10, 0.020],
            0.190 * b,
            0.205 * b,
            0.030,
            body_relief,
            Some(torso),
            [0.0; 3],
            [0.0; 3],
        );
        for side in [-1.0f32, 1.0] {
            let shoulder_bone = if side < 0.0 { shoulder_l } else { shoulder_r };
            push_sculpted(
                &mut segments,
                BodyLayer::Armor,
                BodyRole::Cloth,
                [side * sx, shoulder - 0.01, 0.010],
                [side * (sx + 0.075), shoulder - 0.25, 0.040],
                0.092 * b,
                0.068 * b,
                0.020,
                body_relief,
                Some(shoulder_bone),
                [0.0; 3],
                [0.0; 3],
            );
        }
    }
    // 4b. Kit. A figure reads by what it carries, not by its silhouette alone: a
    // collar, webbing, a buckle, pouches and boot cuffs are each a distinction --
    // a different identity from the tunic they sit on -- so each is a hard union
    // and reads as equipment rather than as more clay.
    if clothed {
        let web = build.bulk;
        // Stand collar around the neck.
        push_sculpted(
            &mut segments,
            BodyLayer::Armor,
            BodyRole::Dark,
            [-0.125 * b, neck - 0.030, 0.020],
            [0.125 * b, neck - 0.030, 0.020],
            0.042 * web,
            0.042 * web,
            0.010,
            0.0015,
            Some(torso),
            [0.0; 3],
            [0.0; 3],
        );
        // Belt buckle, proud of the belt.
        push_sculpted(
            &mut segments,
            BodyLayer::Surface,
            BodyRole::Bone,
            [0.0, hip + 0.02, 0.135 * b],
            [0.0, hip + 0.02, 0.150 * b],
            0.030 * web,
            0.026 * web,
            0.010,
            0.001,
            Some(pelvis),
            [0.0; 3],
            [0.0; 3],
        );
        for side in [-1.0f32, 1.0] {
            // Webbing strap from the shoulder to the belt.
            push_sculpted(
                &mut segments,
                BodyLayer::Armor,
                BodyRole::Dark,
                [side * sx * 0.54, shoulder - 0.06, chest_r * 0.70],
                [side * sx * 0.54, hip + 0.06, chest_r * 0.58],
                0.013 * web,
                0.012 * web,
                0.008,
                0.001,
                Some(torso),
                [0.0; 3],
                [0.0; 3],
            );
            // Belt pouch on the hip.
            push_sculpted(
                &mut segments,
                BodyLayer::Armor,
                BodyRole::Dark,
                [side * hx * 1.35, hip - 0.02, 0.105 * b],
                [side * hx * 1.35, hip - 0.11, 0.120 * b],
                0.048 * web,
                0.042 * web,
                0.012,
                0.0015,
                Some(pelvis),
                [0.0; 3],
                [0.0; 3],
            );
            // Boot cuff: the boot's top edge, wider than the leg.
            push_sculpted(
                &mut segments,
                BodyLayer::Surface,
                BodyRole::Dark,
                [side * 0.14, ankle + 0.105, 0.020],
                [side * 0.14, ankle + 0.135, 0.025],
                0.058 * web,
                0.056 * web,
                0.008,
                0.001,
                Some(pelvis),
                [0.0; 3],
                [0.0; 3],
            );
        }
    }
    for side in [-1.0f32, 1.0] {
        if build.horn > 0.0 {
            push_sculpted(
                &mut segments,
                BodyLayer::Surface,
                BodyRole::Bone,
                [side * 0.075 * b, head1 - 0.030, 0.0],
                [side * 0.155 * b, head1 + build.horn, -0.035],
                0.030 * b,
                0.005 * b,
                0.016,
                0.003,
                Some(head),
                [0.0; 3],
                [0.0; 3],
            );
        }
        if spike > 0.0 {
            let shoulder_bone = if side < 0.0 { shoulder_l } else { shoulder_r };
            push_sculpted(
                &mut segments,
                BodyLayer::Surface,
                BodyRole::Bone,
                [side * (sx + 0.01), shoulder + 0.03, 0.0],
                [side * (sx + 0.09), shoulder + 0.03 + 0.17 * spike, -0.03],
                0.028 * b,
                0.004 * b,
                0.014,
                0.002,
                Some(shoulder_bone),
                [0.0; 3],
                [0.0; 3],
            );
        }
    }

    // 5. Eyes seated INSIDE the carved eye sockets (emitted after carves,
    //    positioned proportionally to `head_r` so they never sink inside).
    for side in [-1.0f32, 1.0] {
        push_sculpted(
            &mut segments,
            BodyLayer::Marker,
            BodyRole::Eye,
            [side * eye_x * 0.78, eye_y, face_z - head_r * 0.03],
            [side * eye_x * 0.78, eye_y, face_z + head_r * 0.01],
            head_r * 0.070,
            head_r * 0.070,
            0.004,
            0.0,
            Some(head),
            [0.0; 3],
            [0.0; 3],
        );
    }

    // Hunch is a shear of the upper body: hips stay, shoulders and skull lean
    // forward. One law, no per-build coordinates.
    let lean = build.hunch * 0.20;
    if lean != 0.0 {
        for segment in &mut segments {
            for point in [&mut segment.a, &mut segment.b] {
                let t = ((point[1] - hip) / (h - hip)).clamp(0.0, 1.0);
                point[2] += lean * t;
            }
        }
    }
    BodyPlan { segments }
}

/// A floating orb creature: one red mass, one eye, one wide toothy mouth.
/// The source reference is the Doom cacodemon close-up; the plan is data, not
/// a named game family.
pub fn orb_plan() -> BodyPlan {
    let mut segments = Vec::new();
    let body = push_bone(
        &mut segments,
        BodyLayer::Mass,
        BodyRole::Skin,
        [0.0, 0.95, 0.0],
        [0.0, 1.25, 0.0],
        0.48,
        None,
        [0.0, 0.04, 0.0],
        [0.0; 3],
    );
    // A second fat capsule along z rounds the body without a sphere type.
    push_bone(
        &mut segments,
        BodyLayer::Mass,
        BodyRole::Skin,
        [0.0, 1.10, -0.16],
        [0.0, 1.10, 0.16],
        0.44,
        Some(body),
        [0.0, 0.04, 0.0],
        [0.0; 3],
    );
    // One yellow eye in a dark socket on the front surface.
    let socket = push_bone(
        &mut segments,
        BodyLayer::Mass,
        BodyRole::Dark,
        [0.0, 1.28, 0.43],
        [0.0, 1.28, 0.50],
        0.150,
        Some(body),
        [0.0, 0.04, 0.0],
        [0.0; 3],
    );
    push_bone(
        &mut segments,
        BodyLayer::Marker,
        BodyRole::Eye,
        [0.0, 1.28, 0.50],
        [0.0, 1.28, 0.54],
        0.100,
        Some(socket),
        [0.0, 0.04, 0.0],
        [0.0; 3],
    );
    // The mouth: a dark red cavity with a tooth ring, opening on attack.
    let mouth = push_bone(
        &mut segments,
        BodyLayer::Surface,
        BodyRole::Dark,
        [-0.28, 1.03, 0.45],
        [0.28, 1.03, 0.45],
        0.110,
        Some(body),
        [0.0; 3],
        [0.0, -0.07, 0.02],
    );
    push_bone(
        &mut segments,
        BodyLayer::Surface,
        BodyRole::Dark,
        [-0.22, 0.95, 0.43],
        [0.22, 0.95, 0.43],
        0.080,
        Some(mouth),
        [0.0; 3],
        [0.0, 0.07, 0.0],
    );
    for x in [-0.20f32, -0.10, 0.0, 0.10, 0.20] {
        push_bone(
            &mut segments,
            BodyLayer::Surface,
            BodyRole::Bone,
            [x, 1.08, 0.51],
            [x, 1.01, 0.54],
            0.014,
            Some(mouth),
            [0.0; 3],
            [0.0, -0.07, 0.02],
        );
        push_bone(
            &mut segments,
            BodyLayer::Surface,
            BodyRole::Bone,
            [x, 0.97, 0.49],
            [x, 1.01, 0.53],
            0.012,
            Some(mouth),
            [0.0; 3],
            [0.0, 0.07, 0.0],
        );
    }
    // Two horns and side spikes on the same body.
    for side in [-1.0f32, 1.0] {
        push_bone(
            &mut segments,
            BodyLayer::Detail,
            BodyRole::Bone,
            [side * 0.24, 1.36, 0.0],
            [side * 0.36, 1.60, -0.03],
            0.032,
            Some(body),
            [0.0; 3],
            [0.0; 3],
        );
        push_bone(
            &mut segments,
            BodyLayer::Detail,
            BodyRole::Bone,
            [side * 0.38, 1.10, 0.03],
            [side * 0.52, 1.16, 0.03],
            0.020,
            Some(body),
            [0.0; 3],
            [0.0; 3],
        );
    }
    BodyPlan { segments }
}

/// One pickup: a small mass plus a bright marker. No gait.
pub fn pickup_plan() -> BodyPlan {
    BodyPlan {
        segments: vec![
            PlanSegment::new(
                BodyLayer::Mass,
                BodyRole::Bone,
                [0.0, 0.10, 0.0],
                [0.0, 0.32, 0.0],
                0.10,
            ),
            PlanSegment::new(
                BodyLayer::Marker,
                BodyRole::Eye,
                [0.0, 0.34, 0.0],
                [0.0, 0.40, 0.0],
                0.05,
            ),
        ],
    }
}

/// One anchored torch: a shaft plus a flame marker. The periodic phase lives
/// in the caller; the plan only carries the form.
pub fn torch_plan() -> BodyPlan {
    BodyPlan {
        segments: vec![
            PlanSegment::new(
                BodyLayer::Surface,
                BodyRole::Dark,
                [0.0, 0.0, 0.0],
                [0.0, 1.20, 0.0],
                0.045,
            ),
            PlanSegment::new(
                BodyLayer::Marker,
                BodyRole::Eye,
                [0.0, 1.22, 0.0],
                [0.0, 1.42, 0.0],
                0.09,
            ),
        ],
    }
}

/// Creature colour and proportion data. A bundle `style` section may replace
/// the plan, not the renderer.
///
/// `holon_tree` is the optional unified fractal field: when present the
/// renderer meshes it directly and the capsule `plan` is only the far LOD.
#[derive(Clone, Debug, PartialEq, Deserialize, serde::Serialize)]
#[serde(default)]
pub struct CreatureSpec {
    pub skin: [f32; 3],
    pub dark: [f32; 3],
    pub bone: [f32; 3],
    pub armor: [f32; 3],
    pub eye: [f32; 3],
    pub eye_emission: f32,
    pub scale: f32,
    pub plan: BodyPlan,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub holon_tree: Option<crate::holon_tree::HolonTree>,
}

impl Default for CreatureSpec {
    fn default() -> Self {
        Self {
            skin: [0.50, 0.26, 0.14],
            dark: [0.26, 0.13, 0.07],
            bone: [0.80, 0.72, 0.55],
            armor: [0.15, 0.17, 0.21],
            eye: [1.0, 0.35, 0.08],
            eye_emission: 3.5,
            scale: 1.0,
            plan: default_creature_plan(),
            holon_tree: None,
        }
    }
}

/// Test fixture for a second family over the same topology. The shipped
/// family lives in the bundle `style` section; the engine keeps no named
/// family in production.
/// Test fixture for a humanoid guard: mass, limbs, uniform armor and eyes,
/// no horns, claws, teeth or spikes. The shipped plan lives in style JSON.
#[cfg(test)]
pub fn guard_creature() -> CreatureSpec {
    let mut plan = humanoid_plan(HumanoidBuild::guard());
    plan.segments.retain(|segment| {
        matches!(
            segment.layer,
            BodyLayer::Mass | BodyLayer::Articulation | BodyLayer::Armor | BodyLayer::Marker
        )
    });
    // A guard helmet over the same skull.
    plan.segments.push(PlanSegment::new(
        BodyLayer::Armor,
        BodyRole::Dark,
        [-0.115, 1.70, 0.02],
        [0.115, 1.70, 0.02],
        0.020,
    ));
    CreatureSpec {
        skin: [0.58, 0.42, 0.28],
        dark: [0.15, 0.15, 0.15],
        bone: [0.72, 0.68, 0.55],
        armor: [0.34, 0.22, 0.10],
        eye: [0.95, 0.88, 0.70],
        eye_emission: 0.4,
        scale: 1.0,
        plan,
        holon_tree: None,
    }
}

#[cfg(test)]
pub fn brute_creature() -> CreatureSpec {
    CreatureSpec {
        skin: [0.42, 0.20, 0.10],
        dark: [0.20, 0.10, 0.05],
        bone: [0.78, 0.68, 0.48],
        armor: [0.20, 0.22, 0.25],
        eye: [1.0, 0.45, 0.10],
        eye_emission: 3.5,
        scale: 1.08,
        plan: humanoid_plan(HumanoidBuild::brute()),
        holon_tree: None,
    }
}

/// Project a plan to sections. `distance` gates detail layers by projected
/// size; zero means full detail.
pub fn project_plan(
    plan: &BodyPlan,
    position: [f32; 3],
    yaw: f32,
    phase: f32,
    attack: f32,
    death: f32,
    pain: f32,
    creature: &CreatureSpec,
    distance: f32,
) -> Vec<Capsule> {
    let forward = [yaw.sin(), 0.0, yaw.cos()];
    let right = [forward[2], 0.0, -forward[0]];
    let scale = creature.scale.clamp(0.25, 4.0);
    let fall = death.clamp(0.0, 1.0);
    let angle = 1.45 * fall;
    let (fall_sin, fall_cos) = angle.sin_cos();
    let swing = phase.sin() * 0.12;
    let arm_lift = attack * 0.20 * (1.0 - fall);

    let at = |p: [f32; 3]| {
        let x = p[0] * scale;
        let y = p[1] * scale * fall_cos;
        let z = p[2] * scale - p[1] * scale * fall_sin - 0.10 * fall;
        [
            position[0] + right[0] * x + forward[0] * z,
            position[1] + y,
            position[2] + right[2] * x + forward[2] * z,
        ]
    };

    let dim = 1.0 - 0.35 * fall;
    let flash = pain.clamp(0.0, 1.0) * (1.0 - fall);
    let body_flash = flash * 0.35;
    let mix = |c: [f32; 3], hot: [f32; 3]| {
        [
            c[0] * dim * (1.0 - body_flash) + hot[0] * body_flash,
            c[1] * dim * (1.0 - body_flash) + hot[1] * body_flash,
            c[2] * dim * (1.0 - body_flash) + hot[2] * body_flash,
        ]
    };
    let skin = mix(creature.skin, [1.0, 0.22, 0.10]);
    let dark = mix(creature.dark, [0.55, 0.12, 0.06]);
    let bone = mix(creature.bone, [1.0, 0.55, 0.30]);
    let armor = mix(creature.armor, [0.85, 0.45, 0.25]);
    let eye = creature.eye;

    // One pixel at the reference 640 px / ~90° view. Detail thinner than a
    // pixel is not a section; mass and articulation always survive.
    const PIXEL_ANGLE: f32 = 0.0016;
    let visible = |segment: &PlanSegment| match segment.layer {
        BodyLayer::Mass | BodyLayer::Articulation => true,
        BodyLayer::Armor | BodyLayer::Surface | BodyLayer::Detail | BodyLayer::Marker => {
            distance <= 0.0 || segment.radius / distance >= PIXEL_ANGLE
        }
    };

    // The pose is a chain: a segment's distal delta is added to its own and
    // carried to every child's proximal joint. A limb no longer detaches when
    // its parent swings.
    let own: Vec<[f32; 3]> = plan
        .segments
        .iter()
        .map(|segment| {
            [
                segment.phase[0] * swing + segment.attack[0] * arm_lift,
                segment.phase[1] * swing + segment.attack[1] * arm_lift,
                segment.phase[2] * swing + segment.attack[2] * arm_lift,
            ]
        })
        .collect();
    let mut cumulative = own.clone();
    for index in 0..plan.segments.len() {
        if let Some(parent) = plan.segments[index].parent
            && parent < index
        {
            for axis in 0..3 {
                cumulative[index][axis] += cumulative[parent][axis];
            }
        }
    }
    plan.segments
        .iter()
        .enumerate()
        .filter(|(_, segment)| visible(segment))
        .map(|(index, segment)| {
            let base = segment
                .parent
                .filter(|parent| *parent < plan.segments.len())
                .map(|parent| cumulative[parent])
                .unwrap_or([0.0; 3]);
            let a = [
                segment.a[0] + base[0],
                segment.a[1] + base[1],
                segment.a[2] + base[2],
            ];
            let b = [
                segment.b[0] + cumulative[index][0],
                segment.b[1] + cumulative[index][1],
                segment.b[2] + cumulative[index][2],
            ];
            let color = match segment.role {
                BodyRole::Skin => skin,
                BodyRole::Dark => dark,
                BodyRole::Bone => bone,
                BodyRole::Armor => armor,
                BodyRole::Cloth => armor,
                BodyRole::Eye => eye,
            };
            let default_emission = if segment.role == BodyRole::Eye {
                creature.eye_emission * (1.0 - fall) + 2.0 * flash
            } else {
                0.0
            };
            // Data overrides the role here too: a muzzle is a part that emits.
            let emission = if segment.emission >= 0.0 {
                segment.emission
            } else {
                default_emission
            };
            let (default_metallic, default_roughness) = match segment.role {
                BodyRole::Skin => (0.0, 0.72),
                BodyRole::Dark => (0.30, 0.40),
                BodyRole::Armor => (0.45, 0.36),
                BodyRole::Cloth => (0.0, 0.78),
                BodyRole::Bone => (0.15, 0.38),
                BodyRole::Eye => (0.0, 0.15),
            };
            // Data overrides the role; a part may carry its own optics.
            let metallic = if segment.metallic >= 0.0 {
                segment.metallic
            } else {
                default_metallic
            };
            let roughness = if segment.roughness >= 0.0 {
                segment.roughness
            } else {
                default_roughness
            };
            let r_b = if segment.radius_b > 0.0 {
                segment.radius_b
            } else {
                segment.radius
            };
            // A join is a relation of identity, not a magnitude. A part that
            // continues its parent's role is the same mass, so its authored blend
            // rounds the seam. A part whose role differs is a *distinction* -- skin
            // under an armour helmet, a hand out of a sleeve, a boot over a leg --
            // and the union is hard, so the boundary is a crease the eye reads and
            // the material changes exactly there. Identity is provenance, not type.
            let same_identity = segment
                .parent
                .filter(|parent| *parent < plan.segments.len())
                .is_none_or(|parent| plan.segments[parent].role == segment.role);
            let blend = if same_identity { segment.blend * scale } else { 0.0 };
            Capsule::field(
                at(a),
                at(b),
                segment.radius * scale,
                r_b * scale,
                blend,
                segment.relief * scale,
                color,
                emission,
                metallic,
                roughness,
            )
        })
        .collect()
}

/// The full-detail creature body used by the current gameplay path.
pub fn enemy_body(
    position: [f32; 3],
    yaw: f32,
    phase: f32,
    attack: f32,
    death: f32,
    pain: f32,
    creature: &CreatureSpec,
) -> Vec<Capsule> {
    project_plan(
        &creature.plan,
        position,
        yaw,
        phase,
        attack,
        death,
        pain,
        creature,
        0.0,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn silhouette(capsules: &[Capsule], distance: f32) -> Vec<bool> {
        const N: usize = 96;
        let mut pixels = vec![false; N * N];
        let eye_y = 1.0;
        for capsule in capsules {
            for step in 0..=16 {
                let t = step as f32 / 16.0;
                let x = capsule.a[0] + (capsule.b[0] - capsule.a[0]) * t;
                let y = capsule.a[1] + (capsule.b[1] - capsule.a[1]) * t;
                let depth = distance + capsule.a[2] + (capsule.b[2] - capsule.a[2]) * t;
                if depth <= 0.05 {
                    continue;
                }
                let sx = (x / depth * 2.0 + 0.5) * N as f32;
                let sy = ((y - eye_y) / depth * 2.0 + 0.5) * N as f32;
                let radius = (capsule.radius / depth * N as f32).max(0.5);
                for py in 0..N {
                    for px in 0..N {
                        let dx = px as f32 - sx;
                        let dy = py as f32 - sy;
                        if dx * dx + dy * dy <= radius * radius {
                            pixels[py * N + px] = true;
                        }
                    }
                }
            }
        }
        pixels
    }

    fn iou(a: &[bool], b: &[bool]) -> f32 {
        let mut both = 0;
        let mut either = 0;
        for (x, y) in a.iter().zip(b) {
            both += u32::from(*x && *y);
            either += u32::from(*x || *y);
        }
        if either == 0 {
            1.0
        } else {
            both as f32 / either as f32
        }
    }


    /// The plan's own orthographic silhouette as a mask. This is the same
    /// mapping the unfold uses: the grid spans the body's width and height.
    fn plan_mask(plan: &BodyPlan, w: usize, h: usize) -> Vec<f32> {
        let height = plan
            .segments
            .iter()
            .map(|s| s.a[1].max(s.b[1]) + s.radius)
            .fold(0.0f32, f32::max);
        let width = height * w as f32 / h as f32;
        let mut mask = vec![0.0f32; w * h];
        for y in 0..h {
            let wy = (1.0 - (y as f32 + 0.5) / h as f32) * height;
            for x in 0..w {
                let wx = ((x as f32 + 0.5) / w as f32 - 0.5) * width;
                let inside = plan.segments.iter().any(|s| {
                    let (lo, hi) = (s.a[1].min(s.b[1]), s.a[1].max(s.b[1]));
                    wy >= lo - s.radius && wy <= hi + s.radius && wx.abs() <= s.a[0].abs().max(s.b[0].abs()) + s.radius
                });
                if inside {
                    mask[y * w + x] = 1.0;
                }
            }
        }
        mask
    }

    /// The widest half-width of the plan at any height, its silhouette's width.
    fn plan_half_width(plan: &BodyPlan) -> f32 {
        plan.segments
            .iter()
            .map(|s| s.a[0].abs().max(s.b[0].abs()) + s.radius)
            .fold(0.0f32, f32::max)
    }


    #[test]
    fn a_join_is_a_relation_of_identity_not_a_magnitude() {
        // Two capsules, one parent: a same-role child keeps its fillet, a
        // different-role child is a distinction and its union is hard.
        let plan_of = |child_role: BodyRole| {
            // An empty plan, not the default humanoid.
            let mut plan = BodyPlan {
                segments: Vec::new(),
            };
            plan.segments.push(PlanSegment::new(
                BodyLayer::Mass,
                BodyRole::Armor,
                [0.0, 0.0, 0.0],
                [0.0, 0.5, 0.0],
                0.2,
            ));
            let mut child = PlanSegment::new(
                BodyLayer::Articulation,
                child_role,
                [0.0, 0.5, 0.0],
                [0.0, 0.9, 0.0],
                0.08,
            );
            child.blend = 0.05;
            child.parent = Some(0);
            plan.segments.push(child);
            plan
        };
        let spec = |plan: BodyPlan| CreatureSpec {
            plan,
            ..CreatureSpec::default()
        };
        let same = project_plan(
            &spec(plan_of(BodyRole::Armor)).plan,
            [0.0; 3],
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            &spec(plan_of(BodyRole::Armor)),
            0.0,
        );
        let distinct = {
            let creature = spec(plan_of(BodyRole::Skin));
            project_plan(&creature.plan, [0.0; 3], 0.0, 0.0, 0.0, 0.0, 0.0, &creature, 0.0)
        };
        assert!(
            same[1].blend > 0.0,
            "one mass keeps its fillet: same={:?} distinct={:?}",
            same.iter().map(|c| c.blend).collect::<Vec<_>>(),
            distinct.iter().map(|c| c.blend).collect::<Vec<_>>()
        );
        assert!(
            distinct[1].blend == 0.0,
            "a different role is a distinction: {}",
            distinct[1].blend
        );
    }

    #[test]
    fn a_silhouette_sets_the_plan_width_within_its_clamp() {
        let mut plan = humanoid_plan(HumanoidBuild::guard());
        let before = plan_half_width(&plan);
        // A silhouette half the plan's width: the observation says "narrower",
        // and the clamp says "a silhouette bounds width, it does not license a
        // new topology".
        let (w, h) = (48usize, 64usize);
        let mut mask = plan_mask(&plan, w, h);
        // Keep exactly half the plan's own width, in the mask's own pixels.
        let height = plan
            .segments
            .iter()
            .map(|s| s.a[1].max(s.b[1]) + s.radius)
            .fold(0.0f32, f32::max);
        let before_px = before / (height / h as f32);
        let keep = 0.5 * before_px;
        for y in 0..h {
            for x in 0..w {
                let offset = (x as f32 + 0.5) - 0.5 * w as f32;
                if offset.abs() > keep {
                    mask[y * w + x] = 0.0;
                }
            }
        }
        crate::body::fit_to_silhouette(&mut plan, &mask, w, h);
        let after = plan_half_width(&plan);
        assert!(
            after < before * 0.90,
            "the observed width must narrow the plan: {before:.3} -> {after:.3}"
        );
        assert!(
            after > before * 0.60,
            "the clamp must keep the body a body: {before:.3} -> {after:.3}"
        );
    }

    #[test]
    fn an_empty_silhouette_leaves_the_plan_alone() {
        let mut plan = humanoid_plan(HumanoidBuild::guard());
        let radii: Vec<f32> = plan.segments.iter().map(|s| s.radius).collect();
        crate::body::fit_to_silhouette(&mut plan, &[0.0; 48 * 64], 48, 64);
        let after: Vec<f32> = plan.segments.iter().map(|s| s.radius).collect();
        assert_eq!(radii, after, "no observation means no change");
    }

    #[test]
    fn plan_layers_build_the_full_silhouette() {
        let creature = CreatureSpec::default();
        let full = project_plan(
            &creature.plan,
            [0.0; 3],
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            &creature,
            0.0,
        );
        assert_eq!(
            full.len(),
            creature.plan.segments.len(),
            "the full plan projects every authored capsule"
        );
        assert!(full.len() >= 36, "the humanoid plan keeps mass and detail");
        for distance in [2.0, 5.0, 10.0] {
            let lod = project_plan(
                &creature.plan,
                [0.0; 3],
                0.0,
                0.0,
                0.0,
                0.0,
                0.0,
                &creature,
                distance,
            );
            let full_pixels = silhouette(&full, distance);
            let lod_pixels = silhouette(&lod, distance);
            let score = iou(&full_pixels, &lod_pixels);
            assert!(score > 0.90, "{distance} m IoU {score}");
        }
        let far = project_plan(
            &creature.plan,
            [0.0; 3],
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            &creature,
            10.0,
        );
        assert!(far.len() < full.len(), "LOD must drop surface detail");
    }

    #[test]
    fn families_round_trip_through_style_json() {
        for spec in [CreatureSpec::default(), guard_creature(), brute_creature()] {
            let json = serde_json::to_string(&spec).unwrap();
            let back: CreatureSpec = serde_json::from_str(&json).unwrap();
            assert_eq!(back, spec);
            if spec.scale > 1.0 {
                println!("BRUTE_STYLE_JSON={json}");
            } else if spec.plan.segments.len() < default_creature_plan().segments.len() {
                println!("GUARD_STYLE_JSON={json}");
            }
        }
    }

    #[test]
    fn a_second_family_uses_the_same_layers_and_lod_gate() {
        let brute = brute_creature();
        let full = project_plan(&brute.plan, [0.0; 3], 0.0, 0.0, 0.0, 0.0, 0.0, &brute, 0.0);
        assert_eq!(full.len(), brute.plan.segments.len());
        let far = project_plan(&brute.plan, [0.0; 3], 0.0, 0.0, 0.0, 0.0, 0.0, &brute, 10.0);
        assert!(far.len() < full.len());
        for distance in [2.0, 5.0, 10.0] {
            let lod = project_plan(
                &brute.plan,
                [0.0; 3],
                0.0,
                0.0,
                0.0,
                0.0,
                0.0,
                &brute,
                distance,
            );
            let score = iou(&silhouette(&full, distance), &silhouette(&lod, distance));
            assert!(score > 0.90, "{distance} m brute IoU {score}");
        }
        let default = CreatureSpec::default();
        let base = project_plan(
            &default.plan,
            [0.0; 3],
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            &default,
            2.0,
        );
        let brute_near = project_plan(&brute.plan, [0.0; 3], 0.0, 0.0, 0.0, 0.0, 0.0, &brute, 2.0);
        let different = iou(&silhouette(&base, 2.0), &silhouette(&brute_near, 2.0));
        assert!(different < 0.98, "families must differ, IoU {different}");
    }

    #[test]
    fn a_humanoid_plan_is_connected_and_upright() {
        let plan = humanoid_plan(HumanoidBuild::default());
        assert!(
            plan.segments.len() >= 40,
            "{} sections",
            plan.segments.len()
        );
        let mut min_y = f32::INFINITY;
        let mut max_y = f32::NEG_INFINITY;
        for (index, segment) in plan.segments.iter().enumerate() {
            if let Some(parent) = segment.parent {
                assert!(parent < index, "parent {parent} after child {index}");
                // Limb and armor chains meet at joints. Face features attach
                // to the skull surface and are allowed to sit forward of its
                // distal joint.
                if matches!(segment.layer, BodyLayer::Mass | BodyLayer::Articulation) {
                    let joint = plan.segments[parent].b;
                    let gap = ((segment.a[0] - joint[0]).powi(2)
                        + (segment.a[1] - joint[1]).powi(2)
                        + (segment.a[2] - joint[2]).powi(2))
                    .sqrt();
                    assert!(gap < 0.16, "joint {index} gap {gap} from parent {parent}");
                }
            }
            min_y = min_y.min(segment.a[1]).min(segment.b[1]);
            max_y = max_y.max(segment.a[1]).max(segment.b[1]);
        }
        assert!(min_y < 0.15, "feet reach the ground: {min_y}");
        assert!(max_y > 1.80, "head/horns stand upright: {max_y}");
        // A head above a neck above a chest, not a torso with a face glued on.
        let head = plan
            .segments
            .iter()
            .find(|segment| {
                segment.layer == BodyLayer::Mass
                    && segment.a[1] > 1.62
                    && segment.b[1] > segment.a[1] + 0.10
            })
            .expect("a head mass");
        assert!(head.b[1] > head.a[1] + 0.10);
    }

    #[test]
    fn a_child_segment_follows_its_parent_swing() {
        let mut parent = PlanSegment::new(
            BodyLayer::Mass,
            BodyRole::Skin,
            [0.0, 1.0, 0.0],
            [0.0, 1.2, 0.0],
            0.10,
        );
        parent.phase = [0.0, 0.0, 1.0];
        let mut child = PlanSegment::new(
            BodyLayer::Articulation,
            BodyRole::Skin,
            [0.0, 1.2, 0.0],
            [0.0, 0.8, 0.0],
            0.05,
        );
        child.parent = Some(0);
        let creature = CreatureSpec {
            plan: BodyPlan {
                segments: vec![parent, child],
            },
            ..CreatureSpec::default()
        };
        let rest = project_plan(
            &creature.plan,
            [0.0; 3],
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            &creature,
            0.0,
        );
        let swung = project_plan(
            &creature.plan,
            [0.0; 3],
            0.0,
            std::f32::consts::FRAC_PI_2,
            0.0,
            0.0,
            0.0,
            &creature,
            0.0,
        );
        assert!((swung[0].b[2] - rest[0].b[2] - 0.12).abs() < 1.0e-5);
        assert!(
            (swung[1].a[2] - rest[1].a[2] - 0.12).abs() < 1.0e-5,
            "the child proximal joint follows the parent"
        );
        assert!((swung[1].b[2] - rest[1].b[2] - 0.12).abs() < 1.0e-5);
    }

    #[test]
    fn an_orb_plan_has_one_eye_and_a_toothy_mouth() {
        let plan = orb_plan();
        let eyes = plan
            .segments
            .iter()
            .filter(|segment| segment.role == BodyRole::Eye)
            .count();
        assert_eq!(eyes, 1, "one eye");
        let teeth = plan
            .segments
            .iter()
            .filter(|segment| segment.layer == BodyLayer::Surface && segment.role == BodyRole::Bone)
            .count();
        assert!(teeth >= 10, "tooth ring, got {teeth}");
        assert!(
            plan.segments
                .iter()
                .any(|segment| segment.layer == BodyLayer::Mass && segment.radius > 0.4),
            "a large orb mass"
        );
        for (index, segment) in plan.segments.iter().enumerate() {
            if let Some(parent) = segment.parent {
                assert!(parent < index, "parent {parent} after child {index}");
            }
        }
    }

    #[test]
    fn the_same_projector_emits_a_pickup_and_a_torch() {
        let creature = CreatureSpec::default();
        for plan in [pickup_plan(), torch_plan()] {
            let sections = project_plan(
                &plan,
                [2.0, 0.0, 3.0],
                0.0,
                0.4,
                0.0,
                0.0,
                0.0,
                &creature,
                2.0,
            );
            assert!(!sections.is_empty());
            assert!(
                sections
                    .iter()
                    .any(|capsule| capsule.material.emission > 0.0)
            );
        }
    }

    #[test]
    fn phase_moves_the_limb_chain_but_not_the_core() {
        let creature = CreatureSpec::default();
        let a = project_plan(
            &creature.plan,
            [0.0; 3],
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            &creature,
            2.0,
        );
        let b = project_plan(
            &creature.plan,
            [0.0; 3],
            0.0,
            1.0,
            0.0,
            0.0,
            0.0,
            &creature,
            2.0,
        );
        let moved = a
            .iter()
            .zip(&b)
            .filter(|(x, y)| {
                (x.a[0] - y.a[0]).abs() > 1.0e-5
                    || (x.b[0] - y.b[0]).abs() > 1.0e-5
                    || (x.a[2] - y.a[2]).abs() > 1.0e-5
                    || (x.b[2] - y.b[2]).abs() > 1.0e-5
            })
            .count();
        assert!(moved > 8, "the limb chains move, got {moved}");
        assert!(
            (a[0].a[0] - b[0].a[0]).abs() < 1.0e-6 && (a[0].b[1] - b[0].b[1]).abs() < 1.0e-6,
            "the pelvis core does not swing"
        );
    }
}
