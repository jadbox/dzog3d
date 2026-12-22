# 2026-11-22 — Why our 3-D creatures look like children's drawings: from glued capsules to holographic field bodies

## Context

The unified `HumanoidBuild` generator (P4.26) now drives Wolf3D (`out/355`,
38 sections, p95 30.16 ms), Quake 1 (`out/356`, 51 sections, p95 30.93 ms), and
Doom (`out/352`, 44 sections) through one parent-linked skeleton with zero game
branches. All missions complete cleanly (`713 passed`).

Yet visually, every creature still reads like a **child's drawing** — a
collection of flat-shaded balloon sausages. Inspection of `room.wgsl` exposed
**both** a concrete rendering defect and a deeper representational mistake:

1. **Flat-disc ray-hit bug (`room.wgsl:672–718`).** `implicit_capsule_hit`
   intersects the ray at `tca = dot(oc, rd)` and `segment_distance`'s closest
   approach `result.y` — the **centerline plane**, not the front surface
   `t_front = tca - sqrt(r² - d²)`. Every capsule therefore shades with
   sideways normals (`dot(n, rd) ≈ 0`), flat paper-cutout edges, and broken
   depth ordering between overlapping parts.
2. **Cartesian atomism in geometry.** Even with an exact ray-capsule hit, a
   hard union (`min`) of 45 constant-radius cylinders (`b.w` is hardcoded `0.0`
   at `room.rs:10163`) produces hard intersection seams, zero organic or
   armored taper, zero carved hollows (eye sockets, visor slits, open jaws),
   zero surface relief, zero cavity ambient occlusion, and flat diffuse shading
   (`hit.kind == 6u` ignores `metallic`, `roughness`, and `form`).

## The decision

How do we raise procedural 3-D creature, weapon, and prop quality out of the
"glued sausages" regime without breaking the one-support architecture, adding
game branches, or blowing the frame budget?

**A.** Add more hand-placed rigid capsules (80–120 per creature) and fix only
the ray-capsule hit math.

**B.** Unify implicit dynamic geometry into a **Holographic Field Body**
(`HolonField`) inside the existing `capsules` binding (`64 B × 256 = 16 KB`,
zero new GPU bindings):
1. Fix exact front-surface ray hits for rigid capsules (`blend_k == 0`,
   preserving Breakout and door slats at zero extra cost).
2. Use `b.w` for **taper (`r_a → r_b`)** and add one `vec4<f32>`
   (`blend_k, relief_amp, metallic, roughness`) so contiguous blended elements
   compose into **one continuous implicit scalar field $F(\mathbf{p}) = 0$**
   inside a tight world AABB:
   - polynomial smooth-minimum superposition (`smin`) for continuous anatomy
     and drapery;
   - smooth subtraction (`smax(d, -d_carve)`) for carved eye sockets, visor
     slits, mouth hollows, and armor seams;
   - multi-octave 3-D holographic / Clifford-harmonic micro-relief directly on
     `F(p)` (muscle striation, hammered iron, woven cloth, scales — zero UVs);
   - analytic field gradient normal $\mathbf{n} = \nabla F / |\nabla F|$ +
     3-tap **self-field cavity ambient occlusion** (`F(p + n·δ)/δ`);
   - full PBR `metallic` and `roughness` routed into the existing `room.wgsl`
     specular + GI lighting path.

## Topics to discuss

1. Why do 50 rigid capsules still look amateurish even with exact normals?
2. What makes a continuous implicit field $F(\mathbf{p}) = 0$ genuinely
   **holographic / holomovement** rather than just another primitive?
3. How do smooth organic forms (skin/muscle/cloth) and crisp hard-surface
   forms (helmets, armor plates, rifles, carved visors) coexist inside ONE
   scalar field without branching on `Actor` or `Weapon`?
4. What is the exact GPU cost on RTX 4090 (and mid-range GPUs), and what keeps
   it from regressing `p95`?
5. How does this connect back to `unfold.rs` (video-to-procedural unfolding)?

## The conversation

**Hiley.** Look at why Option A cannot work, no matter how many cylinders you
add. A glued pile of cylinders is Cartesian atomism: each part is a separate
little object that happens to intersect another object in empty space. In the
holomovement, the first explicate level is a **continuous field**, not
particles or atoms. A creature's shoulder is not "ball A intersecting stick B";
it is a continuous envelope of one underlying field $F(\mathbf{p}) = 0$ whose
local curvature, taper, and hollows are organized by global relational
constraints — the skeleton and the style pool. When two anatomical elements
belong to the same stratum (chest and shoulder, neck and skull, thigh and
pelvis), they do not collide; they **superpose** smoothly (`smin`). When a
hollow must appear (an eye socket, a helmet visor, an open screaming jaw), it
is not a black sticker pasted on top — it is a **negative field distinction**
carved out of the mass (`smax`). And when fine structure unfolds (muscle
grain, cloth folds, hammered iron), it is a **harmonic modulation** of the
same field $F(\mathbf{p})$, so the surface normal $\nabla F$ and the cavity
occlusion $F(\mathbf{p} + \delta\mathbf{n})$ are automatically consistent at
every scale.

**Carmack.** I care about two things: first, fixing that `implicit_capsule_hit`
bug immediately — intersecting at the centerline plane `tca` instead of
`tca - sqrt(r² - d²)` meant every single capsule had sideways normals and
paper-flat edges! That alone has been crippling every creature, weapon, and
barrel in the engine. Second, pricing your sphere-traced field `F(p) = 0`:
if you raymarch 50 primitives for every pixel on screen, frame time will
explode. You MUST:
1. Partition the `capsules` array into **rigid hits** (`blend_k == 0`: exact
   analytic tapered-cone/capsule intersection in `O(1)` per capsule, so doors,
   bolts, viewmodels, and Breakout stay fast) vs **field bodies**
   (`blend_k != 0`), bounded by a **tight world AABB** computed on CPU or
   once per group.
2. Any ray that misses the creature's tight AABB pays **one slab test** (~6
   ALU ops) — 85–95% of pixels never enter the sphere-trace loop!
3. Inside the AABB, keep the blended creature field to **~28–42 tapered
   primitives**, use Lipschitz-safe sphere tracing (`28–36` steps max, `eps =
   0.002 m`), and evaluate **4-tap tetrahedron gradient** for `∇F` plus **3-tap
   SDF cavity AO** (`d = 0.04, 0.10, 0.20 m`) ONLY at the single hit point.
At 640×360 with 10% screen coverage, that is ~23k active pixels × 28 steps =
under **0.5 ms** on the RTX 4090. If `p95` grows by more than 10% over the
30 ms Wolf/Quake baseline, we cut the step budget or primitive count.

**Hiley.** Notice how one more detail clicks into place when you compose by
field rather than by object: **colour and material follow the same smooth
superposition**. Polynomial `smin(d1, d2, k)` returns a blend factor `h ∈ [0,1]`
that simultaneously blends distance, albedo, roughness, and metallic across a
muscle/cloth transition — while `k = 0` (or very small `k = 0.015`) gives a
razor-sharp bevel seam between a steel helmet and the face beneath it, or
between a rifle barrel and the hand gripping it. One equation handles flesh,
cloth, hammered metal, carved eye sockets, and glowing recessed eyes.

**Carmack.** And look at the payoff for `unfold.rs` (our video unfolder):
instead of outputting rigid constant-radius tubes, the exact same metric-EDT
unfolder can emit **tapered rounded cones** (`r_a = edt(a)`, `r_b = edt(b)`!)
with `blend_k` proportional to the body's smoothness! That makes video-unfolded
creatures smooth, contoured, and shaded with cavity AO too, with almost zero
extra code.

**Hiley.** One discipline reminder: do not call this "quantum." It is a
classical implicit scalar field inspired by Bohm and Hiley's field-first
ontology (continuous envelope, harmonic modulation, local active form before
discrete parts). Judge it strictly by the image and the frame timer.

## Critique

- **Where Carmack is right:** the centerline-plane bug in `implicit_capsule_hit`
  was silently destroying all 3-D curvature on every dynamic asset; tight AABB
  culling and rigid-vs-field partitioning are mandatory so Breakout, doors, and
  empty corridor pixels pay zero raymarch cost.
- **Where Hiley is right:** fixing the ray-capsule bug alone still leaves a
  Lego snowman; **taper (`r_a → r_b`) + smooth-min superposition + negative
  carving (eye sockets, visors, mouths) + 3-D harmonic surface relief +
  self-field cavity AO + real PBR metallic/roughness** is the exact minimal set
  that turns procedural primitives into sculpted 3-D creatures.
- **What both must watch:**
  1. Smooth subtraction (`smax(d, -d_carve)`) must be evaluated **after** the
     mass it carves (e.g., carve eye sockets out of the skull *before* placing
     the glowing eye spheres inside the sockets, so the subtraction doesn't
     erase the eyes!). Keeping additive field order (`Mass` → `Carve` →
     `Armor/Surface/Marker`) makes this 100% deterministic and data-driven
     with zero species branches.
  2. Every `Capsule` binary (`demo3d`, `rheo-breakout`, `rheo-play`) embeds
     `room.wgsl` — rebuild and test the full workspace after editing the shader.

## What changes

1. **`crates/rheo-dzog-render/src/room.rs`:**
   - Extend `Capsule` with `radius_b: f32` (default = `radius`, backwards
     compatible), `blend: f32` (`0` = rigid analytic hit, `> 0` = smooth-min
     field radius in metres, `< 0` = smooth carving subtraction!), and
     `relief: f32` (3-D harmonic surface relief amplitude). `metallic` and
     `roughness` already live on `capsule.material` (`MaterialSection`)!
   - Pack `Capsule` to 64 bytes (`4 × vec4<f32>`):
     - `a: [ax, ay, az, radius_a]`
     - `b: [bx, by, bz, radius_b]`
     - `color: [r, g, b, emission]`
     - `form: [blend, relief, metallic, roughness]`
2. **`crates/rheo-dzog-render/src/room.wgsl`:**
   - Fix `implicit_capsule_hit` to compute **true front-surface** ray-capsule
     intersection (real 3-D curvature & normals for all rigid capsules, doors,
     Breakout, weapons!).
   - Add `trace_holon_field`: for contiguous runs of field primitives
     (`abs(form.x) > 0.0` — or `form.x != 0.0`), compute their tight world
     AABB, ray-slab cull in 6 ops, sphere-trace `sdRoundCone` with polynomial
     `smin` (additive) and `smax` (carving when `blend < 0`), add 3-D harmonic
     micro-relief (`relief`), compute 4-tap tetrahedron gradient normal + 3-tap
     SDF cavity AO, and pass `metallic` & `roughness` into the existing PBR
     shader (`surface_split_mode`)!
3. **`crates/dzog-play/src/body.rs` & `unfold.rs`:**
   - Add `radius_b`, `blend`, and `relief` (with `#[serde(default)]`) to
     `PlanSegment` so every bone tapers anatomically (broad shoulders → narrow
     waist, thick biceps → tapered wrists, thick thighs → tapered ankles, sharp
     tapered horns/spikes/claws, flared helmet dome, **carved eye sockets &
     open mouth cavity**, metallic helmets/armor/weapons, matte cloth tunics,
     and muscle/iron harmonic relief!).
   - Upgrade `unfold.rs` to emit tapered rounded cones with smooth blending!

## The falsifier

1. **Exact front-surface & cavity test:** Breakout and all 713 workspace tests
   pass with zero regressions; a unit/render check confirms `dot(n, -rd) > 0`
   on capsule centers (no more flat-disc sideways normals).
2. **Visual & performance gate across all three 3-D games:** Re-render
   **Wolf3D guard**, **Quake 1 armored ogre**, and **Doom imp** through the
   **one** `HolonField` renderer and compare before/after close-ups side by
   side (`out/testing/holon_field_before_after.png`).
   - Must visibly eliminate flat balloon-animal seams, show sculpted tapered
     anatomy, carved eye sockets/jaw, cavity AO, and metallic vs cloth
     material contrast.
   - `p95` must stay within **+15%** of baseline (~35 ms Wolf/Quake, ~62 ms Doom).

## Executive overview and insights

The "child's drawing" look had two root causes: a latent centerline-plane hit
bug in `implicit_capsule_hit` that stripped 3-D curvature from every capsule,
and Cartesian atomism (hard-union constant-radius cylinders with flat diffuse
shading). Upgrading the existing `capsules` buffer (`48 B → 64 B`, zero new
bindings) to support exact front-surface hits plus a tight-AABB sphere-traced
**Holographic Field Body** (`sdRoundCone` taper, `smin` organic superposition,
negative cavity carving, 3-D harmonic surface relief, 3-tap field cavity AO,
and full PBR metallic/roughness) transforms Wolf3D, Quake 1, and Doom
creatures simultaneously through one unified field law.
