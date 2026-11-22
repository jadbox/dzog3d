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
    let mut seg = Vec::new();
    let mass = BodyLayer::Mass;
    let art = BodyLayer::Articulation;
    let surface = BodyLayer::Surface;
    let marker = BodyLayer::Marker;

    // Mass.
    seg.push(PlanSegment::new(
        mass,
        BodyRole::Skin,
        [0.0, 0.55, 0.0],
        [0.0, 1.10, 0.0],
        0.20,
    ));
    seg.push(PlanSegment::new(
        mass,
        BodyRole::Skin,
        [0.0, 1.08, 0.0],
        [0.0, 1.18, 0.0],
        0.08,
    ));
    seg.push(PlanSegment::new(
        mass,
        BodyRole::Skin,
        [0.0, 1.18, 0.0],
        [0.0, 1.34, 0.0],
        0.14,
    ));

    // Articulation: split legs and arms.
    seg.push(PlanSegment::new(
        art,
        BodyRole::Dark,
        [-0.12, 0.55, 0.0],
        [-0.15, 0.30, 0.04],
        0.060,
    ));
    let mut shin = PlanSegment::new(
        art,
        BodyRole::Dark,
        [-0.15, 0.30, 0.04],
        [-0.15, 0.05, 0.10],
        0.050,
    );
    shin.phase = [1.0, 0.0, 0.0];
    seg.push(shin);
    seg.push(PlanSegment::new(
        art,
        BodyRole::Dark,
        [0.12, 0.55, 0.0],
        [0.15, 0.30, 0.04],
        0.060,
    ));
    let mut shin = PlanSegment::new(
        art,
        BodyRole::Dark,
        [0.15, 0.30, 0.04],
        [0.15, 0.05, 0.10],
        0.050,
    );
    shin.phase = [-1.0, 0.0, 0.0];
    seg.push(shin);

    seg.push(PlanSegment::new(
        art,
        BodyRole::Skin,
        [-0.22, 1.02, 0.0],
        [-0.32, 0.88, 0.05],
        0.050,
    ));
    let mut forearm = PlanSegment::new(
        art,
        BodyRole::Skin,
        [-0.32, 0.88, 0.05],
        [-0.38, 0.72, 0.12],
        0.044,
    );
    forearm.phase = [0.0, 0.0, 1.0];
    forearm.attack = [0.0, 1.0, 0.0];
    seg.push(forearm);
    seg.push(PlanSegment::new(
        art,
        BodyRole::Skin,
        [0.22, 1.02, 0.0],
        [0.32, 0.88, 0.05],
        0.050,
    ));
    let mut forearm = PlanSegment::new(
        art,
        BodyRole::Skin,
        [0.32, 0.88, 0.05],
        [0.38, 0.72, 0.12],
        0.044,
    );
    forearm.phase = [0.0, 0.0, -1.0];
    forearm.attack = [0.0, 1.0, 0.0];
    seg.push(forearm);

    // Armor: a data-defined plate layer over the mass. Four sections at
    // close range; the layer is gated by projected size like Surface.
    seg.push(PlanSegment::new(
        BodyLayer::Armor,
        BodyRole::Armor,
        [-0.16, 0.96, 0.16],
        [0.16, 0.96, 0.16],
        0.090,
    ));
    seg.push(PlanSegment::new(
        BodyLayer::Armor,
        BodyRole::Armor,
        [-0.24, 1.04, 0.0],
        [-0.34, 1.08, 0.0],
        0.095,
    ));
    seg.push(PlanSegment::new(
        BodyLayer::Armor,
        BodyRole::Armor,
        [0.24, 1.04, 0.0],
        [0.34, 1.08, 0.0],
        0.095,
    ));
    seg.push(PlanSegment::new(
        BodyLayer::Armor,
        BodyRole::Armor,
        [-0.14, 0.62, 0.10],
        [0.14, 0.62, 0.10],
        0.050,
    ));

    // Surface: horns, jaw, brow, shoulder spikes and claws.
    seg.push(PlanSegment::new(
        surface,
        BodyRole::Bone,
        [-0.08, 1.30, 0.0],
        [-0.16, 1.45, 0.02],
        0.028,
    ));
    seg.push(PlanSegment::new(
        surface,
        BodyRole::Bone,
        [0.08, 1.30, 0.0],
        [0.16, 1.45, 0.02],
        0.028,
    ));
    seg.push(PlanSegment::new(
        surface,
        BodyRole::Dark,
        [0.0, 1.14, 0.10],
        [0.0, 1.08, 0.18],
        0.060,
    ));
    seg.push(PlanSegment::new(
        surface,
        BodyRole::Dark,
        [-0.10, 1.33, 0.10],
        [0.10, 1.33, 0.10],
        0.040,
    ));
    seg.push(PlanSegment::new(
        surface,
        BodyRole::Bone,
        [-0.24, 1.06, 0.0],
        [-0.40, 1.22, -0.02],
        0.032,
    ));
    seg.push(PlanSegment::new(
        surface,
        BodyRole::Bone,
        [0.24, 1.06, 0.0],
        [0.40, 1.22, -0.02],
        0.032,
    ));
    for hand in [-0.38f32, 0.38] {
        for tip in [
            [if hand < 0.0 { -0.42 } else { 0.42 }, 0.64, 0.21],
            [if hand < 0.0 { -0.34 } else { 0.34 }, 0.64, 0.24],
            [if hand < 0.0 { -0.46 } else { 0.46 }, 0.66, 0.17],
        ] {
            seg.push(PlanSegment::new(
                surface,
                BodyRole::Bone,
                [hand, 0.72, 0.12],
                tip,
                0.014,
            ));
        }
    }

    // Detail: teeth and shoulder plates, visible only while they project
    // above one pixel. Same plan, one more data layer.
    for x in [-0.06f32, -0.03, 0.0, 0.03, 0.06] {
        seg.push(PlanSegment::new(
            BodyLayer::Detail,
            BodyRole::Bone,
            [x, 1.10, 0.20],
            [x, 1.08, 0.22],
            0.012,
        ));
    }
    seg.push(PlanSegment::new(
        BodyLayer::Detail,
        BodyRole::Armor,
        [-0.24, 1.10, 0.02],
        [-0.40, 1.12, 0.04],
        0.045,
    ));
    seg.push(PlanSegment::new(
        BodyLayer::Detail,
        BodyRole::Armor,
        [0.24, 1.10, 0.02],
        [0.40, 1.12, 0.04],
        0.045,
    ));

    // Markers: eyes, the only emissive layer.
    seg.push(PlanSegment::new(
        marker,
        BodyRole::Eye,
        [-0.055, 1.27, 0.12],
        [-0.055, 1.29, 0.14],
        0.018,
    ));
    seg.push(PlanSegment::new(
        marker,
        BodyRole::Eye,
        [0.055, 1.27, 0.12],
        [0.055, 1.29, 0.14],
        0.018,
    ));
    BodyPlan { segments: seg }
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
    let mut plan = default_creature_plan();
    plan.segments.retain(|segment| {
        matches!(
            segment.layer,
            BodyLayer::Mass | BodyLayer::Articulation | BodyLayer::Armor | BodyLayer::Marker
        )
    });
    plan.segments.push(PlanSegment::new(
        BodyLayer::Armor,
        BodyRole::Dark,
        [0.0, 1.16, 0.0],
        [0.0, 1.36, 0.0],
        0.16,
    ));
    plan.segments.push(PlanSegment::new(
        BodyLayer::Armor,
        BodyRole::Dark,
        [-0.16, 1.30, 0.10],
        [0.16, 1.30, 0.10],
        0.03,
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
    let mut plan = default_creature_plan();
    for segment in &mut plan.segments {
        match segment.layer {
            BodyLayer::Mass => {
                segment.radius = if segment.radius > 0.15 {
                    0.27
                } else {
                    segment.radius + 0.02
                };
                if segment.a[1] < 0.6 {
                    segment.a[1] = 0.50;
                    segment.b[1] = 1.12;
                }
            }
            BodyLayer::Articulation => {
                segment.radius += 0.02;
                if segment.a[1] < 0.6 {
                    segment.a[0] *= 1.12;
                    segment.b[0] *= 1.12;
                } else {
                    segment.a[0] *= 1.16;
                    segment.b[0] *= 1.12;
                }
            }
            BodyLayer::Armor => {
                segment.radius *= 1.25;
                segment.a[0] *= 1.22;
                segment.b[0] *= 1.22;
            }
            BodyLayer::Detail | BodyLayer::Surface => {
                if segment.radius > 0.05 {
                    segment.radius *= 1.15;
                } else if segment.b[1] > 1.35 {
                    segment.radius *= 0.80;
                } else {
                    // Heavy but thin claws drop below one pixel at 10 m.
                    segment.radius = 0.015;
                }
            }
            BodyLayer::Marker => {
                segment.radius = 0.022;
                segment.a[0] *= 1.10;
                segment.b[0] *= 1.10;
            }
        }
    }
    CreatureSpec {
        skin: [0.42, 0.20, 0.10],
        dark: [0.20, 0.10, 0.05],
        bone: [0.78, 0.68, 0.48],
        armor: [0.20, 0.22, 0.25],
        eye: [1.0, 0.45, 0.10],
        eye_emission: 3.5,
        scale: 1.08,
        plan,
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

    plan.segments
        .iter()
        .filter(|segment| visible(segment))
        .map(|segment| {
            let mut b = segment.b;
            for axis in 0..3 {
                b[axis] += segment.phase[axis] * swing + segment.attack[axis] * arm_lift;
            }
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
            Capsule::new(
                at(segment.a),
                at(b),
                segment.radius * scale,
                color,
                emission,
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
        assert_eq!(full.len(), 36, "the authored plan is 36 capsules");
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
        assert_eq!(full.len(), 36);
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
    fn phase_moves_only_the_articulated_layer() {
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
        assert_eq!(moved, 4, "two shins and two forearms move");
    }
}
