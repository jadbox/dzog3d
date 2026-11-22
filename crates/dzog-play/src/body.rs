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
    Eye,
}

/// One capsule in the plan, in body-local coordinates.
#[derive(Clone, Debug, PartialEq, Deserialize, serde::Serialize)]
pub struct PlanSegment {
    pub layer: BodyLayer,
    pub role: BodyRole,
    pub a: [f32; 3],
    pub b: [f32; 3],
    pub radius: f32,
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
}

impl PlanSegment {
    fn new(layer: BodyLayer, role: BodyRole, a: [f32; 3], b: [f32; 3], radius: f32) -> Self {
        Self {
            layer,
            role,
            a,
            b,
            radius,
            phase: [0.0; 3],
            attack: [0.0; 3],
            parent: None,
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

/// Proportions for the humanoid skeleton. Every current creature is this one
/// generator at a different build: guard, demon, brute. The plan is data; the
/// projector applies the pose; no renderer branch names a family.
#[derive(Clone, Copy, Debug)]
pub struct HumanoidBuild {
    pub height: f32,
    pub bulk: f32,
    /// Half shoulder width.
    pub shoulder: f32,
    /// Half hip width.
    pub hip: f32,
    pub head: f32,
    pub horn: f32,
}

impl Default for HumanoidBuild {
    fn default() -> Self {
        Self {
            height: 1.90,
            bulk: 1.0,
            shoulder: 0.24,
            hip: 0.11,
            head: 0.13,
            horn: 0.16,
        }
    }
}

impl HumanoidBuild {
    pub fn guard() -> Self {
        Self {
            height: 1.80,
            bulk: 0.90,
            shoulder: 0.23,
            hip: 0.10,
            head: 0.12,
            horn: 0.0,
        }
    }

    pub fn brute() -> Self {
        Self {
            height: 2.05,
            bulk: 1.25,
            shoulder: 0.30,
            hip: 0.14,
            head: 0.14,
            horn: 0.22,
        }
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

/// One upright skeleton: pelvis → abdomen → chest → shoulders → neck → skull,
/// with hip/knee/ankle and shoulder/elbow/wrist chains, feet, hands, jaw, eyes
/// and a small armor layer. Detail is added over the same joints; nothing is
/// authored as an isolated blob.
pub fn humanoid_plan(build: HumanoidBuild) -> BodyPlan {
    let h = build.height;
    let b = build.bulk;
    let hip = h * 0.50;
    let knee = h * 0.28;
    let ankle = h * 0.065;
    let chest = h * 0.72;
    let shoulder = h * 0.82;
    let neck = h * 0.86;
    let head0 = h * 0.875;
    let head1 = h * 0.99;
    let sx = build.shoulder;
    let hx = build.hip;
    let mut segments = Vec::new();

    let pelvis = push_bone(
        &mut segments,
        BodyLayer::Mass,
        BodyRole::Skin,
        [0.0, hip - 0.10, 0.0],
        [0.0, hip + 0.10, 0.0],
        0.155 * b,
        None,
        [0.0; 3],
        [0.0; 3],
    );
    let abdomen = push_bone(
        &mut segments,
        BodyLayer::Mass,
        BodyRole::Skin,
        [0.0, hip + 0.10, 0.0],
        [0.0, chest, 0.0],
        0.175 * b,
        Some(pelvis),
        [0.0; 3],
        [0.0; 3],
    );
    let torso = push_bone(
        &mut segments,
        BodyLayer::Mass,
        BodyRole::Skin,
        [0.0, chest, 0.0],
        [0.0, shoulder, 0.0],
        0.215 * b,
        Some(abdomen),
        [0.0; 3],
        [0.0; 3],
    );
    let shoulder_bar = push_bone(
        &mut segments,
        BodyLayer::Mass,
        BodyRole::Skin,
        [-sx * 0.90, shoulder, 0.0],
        [sx * 0.90, shoulder, 0.0],
        0.095 * b,
        Some(torso),
        [0.0; 3],
        [0.0; 3],
    );
    let neck_bone = push_bone(
        &mut segments,
        BodyLayer::Mass,
        BodyRole::Skin,
        [0.0, shoulder, 0.0],
        [0.0, neck, 0.0],
        0.070 * b,
        Some(torso),
        [0.0, 0.20, 0.0],
        [0.0; 3],
    );
    let head = push_bone(
        &mut segments,
        BodyLayer::Mass,
        BodyRole::Skin,
        [0.0, head0, 0.02],
        [0.0, head1, 0.02],
        build.head * b,
        Some(neck_bone),
        [0.0, 0.15, 0.0],
        [0.0; 3],
    );
    // The skull is wider than the neck: cheekbones and a brow make a face.
    push_bone(
        &mut segments,
        BodyLayer::Mass,
        BodyRole::Skin,
        [-0.10 * b, head1 - 0.055, 0.045],
        [0.10 * b, head1 - 0.055, 0.045],
        0.080 * b,
        Some(head),
        [0.0; 3],
        [0.0; 3],
    );
    let jaw = push_bone(
        &mut segments,
        BodyLayer::Surface,
        BodyRole::Dark,
        [-0.085 * b, head0 + 0.035, 0.105],
        [0.085 * b, head0 + 0.015, 0.145],
        0.055 * b,
        Some(head),
        [0.0; 3],
        [0.0; 3],
    );
    push_bone(
        &mut segments,
        BodyLayer::Surface,
        BodyRole::Bone,
        [-0.095 * b, head1 - 0.085, 0.105],
        [0.095 * b, head1 - 0.085, 0.105],
        0.026 * b,
        Some(head),
        [0.0; 3],
        [0.0; 3],
    );
    for side in [-1.0f32, 1.0] {
        push_bone(
            &mut segments,
            BodyLayer::Marker,
            BodyRole::Eye,
            [side * 0.052 * b, head1 - 0.095, 0.132],
            [side * 0.052 * b, head1 - 0.088, 0.142],
            0.017 * b,
            Some(head),
            [0.0; 3],
            [0.0; 3],
        );
        if build.horn > 0.0 {
            push_bone(
                &mut segments,
                BodyLayer::Surface,
                BodyRole::Bone,
                [side * 0.075 * b, head1 - 0.035, 0.0],
                [side * 0.15 * b, head1 + build.horn, -0.03],
                0.024 * b,
                Some(head),
                [0.0; 3],
                [0.0; 3],
            );
        }
    }
    // Teeth follow the jaw; only Detail, so the far silhouette stays a skull.
    for x in [-0.045f32, -0.015, 0.015, 0.045] {
        push_bone(
            &mut segments,
            BodyLayer::Detail,
            BodyRole::Bone,
            [x * b, head0 + 0.055, 0.142],
            [x * b, head0 + 0.030, 0.150],
            0.011 * b,
            Some(jaw),
            [0.0; 3],
            [0.0; 3],
        );
    }

    // Legs: one chain per side, phase at the distal joint; the shin and foot
    // follow the thigh because their parent is the thigh.
    for side in [-1.0f32, 1.0] {
        let thigh = push_bone(
            &mut segments,
            BodyLayer::Articulation,
            BodyRole::Skin,
            [side * hx, hip - 0.02, 0.0],
            [side * (hx + 0.03), knee, 0.02],
            0.095 * b,
            Some(pelvis),
            [0.0, 0.0, side],
            [0.0; 3],
        );
        let shin = push_bone(
            &mut segments,
            BodyLayer::Articulation,
            BodyRole::Skin,
            [side * (hx + 0.03), knee, 0.02],
            [side * 0.14, ankle, 0.04],
            0.070 * b,
            Some(thigh),
            [0.0, 0.0, side * 0.35],
            [0.0; 3],
        );
        push_bone(
            &mut segments,
            BodyLayer::Articulation,
            BodyRole::Skin,
            [side * 0.14, ankle, 0.0],
            [side * 0.14, ankle - 0.03, 0.18],
            0.060 * b,
            Some(shin),
            [0.0; 3],
            [0.0; 3],
        );
        push_bone(
            &mut segments,
            BodyLayer::Articulation,
            BodyRole::Skin,
            [side * 0.14, knee, 0.02],
            [side * 0.14, knee + 0.01, 0.02],
            0.075 * b,
            Some(thigh),
            [0.0; 3],
            [0.0; 3],
        );
    }
    // Arms: shoulder → elbow → wrist → hand, with the attack lift on the
    // elbow and hand. The pauldron sits on the shoulder bar.
    for side in [-1.0f32, 1.0] {
        let upper = push_bone(
            &mut segments,
            BodyLayer::Articulation,
            BodyRole::Skin,
            [side * sx, shoulder - 0.02, 0.0],
            [side * (sx + 0.08), shoulder - 0.30, 0.02],
            0.075 * b,
            Some(shoulder_bar),
            [0.0, 0.0, -side],
            [0.0, 0.35, 0.0],
        );
        let forearm = push_bone(
            &mut segments,
            BodyLayer::Articulation,
            BodyRole::Skin,
            [side * (sx + 0.08), shoulder - 0.30, 0.02],
            [side * (sx + 0.12), shoulder - 0.56, 0.06],
            0.060 * b,
            Some(upper),
            [0.0, 0.0, side * 0.35],
            [0.0, 1.0, 0.0],
        );
        push_bone(
            &mut segments,
            BodyLayer::Articulation,
            BodyRole::Skin,
            [side * (sx + 0.12), shoulder - 0.56, 0.06],
            [side * (sx + 0.13), shoulder - 0.64, 0.10],
            0.052 * b,
            Some(forearm),
            [0.0; 3],
            [0.0, 0.35, 0.0],
        );
        // Three fingers per hand, following the hand.
        push_bone(
            &mut segments,
            BodyLayer::Surface,
            BodyRole::Bone,
            [side * (sx + 0.147), shoulder - 0.25, 0.095],
            [side * (sx + 0.155), shoulder - 0.33, 0.12],
            0.020 * b,
            Some(upper),
            [0.0; 3],
            [0.0, 0.4, 0.0],
        );
        for finger in 0..3 {
            let x = side * (sx + 0.12 + finger as f32 * 0.012);
            push_bone(
                &mut segments,
                BodyLayer::Detail,
                BodyRole::Bone,
                [x, shoulder - 0.64, 0.10 + finger as f32 * 0.012],
                [x, shoulder - 0.70, 0.13 + finger as f32 * 0.012],
                0.010 * b,
                Some(forearm),
                [0.0; 3],
                [0.0, 0.4, 0.0],
            );
        }
        push_bone(
            &mut segments,
            BodyLayer::Armor,
            BodyRole::Armor,
            [side * sx, shoulder + 0.02, 0.0],
            [side * (sx + 0.06), shoulder - 0.03, 0.0],
            0.090 * b,
            Some(shoulder_bar),
            [0.0; 3],
            [0.0; 3],
        );
    }
    // Torso armor and belt.
    push_bone(
        &mut segments,
        BodyLayer::Armor,
        BodyRole::Armor,
        [-sx * 0.62, chest + 0.055, 0.13],
        [sx * 0.62, chest + 0.055, 0.13],
        0.060 * b,
        Some(torso),
        [0.0; 3],
        [0.0; 3],
    );
    push_bone(
        &mut segments,
        BodyLayer::Armor,
        BodyRole::Armor,
        [-hx * 1.25, hip + 0.02, 0.095],
        [hx * 1.25, hip + 0.02, 0.095],
        0.048 * b,
        Some(pelvis),
        [0.0; 3],
        [0.0; 3],
    );
    // A shoulder spike is Detail, not mass: it can vanish at distance.
    for side in [-1.0f32, 1.0] {
        push_bone(
            &mut segments,
            BodyLayer::Detail,
            BodyRole::Bone,
            [side * (sx + 0.03), shoulder + 0.035, 0.0],
            [side * (sx + 0.10), shoulder + 0.115, -0.02],
            0.020 * b,
            Some(shoulder_bar),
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
                BodyRole::Eye => eye,
            };
            let emission = if segment.role == BodyRole::Eye {
                creature.eye_emission * (1.0 - fall) + 2.0 * flash
            } else {
                0.0
            };
            Capsule::new(at(a), at(b), segment.radius * scale, color, emission)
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
