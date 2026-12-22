# 2026-11-22 — Holomovement entity discovery and holographic unfolding

## Context

`scripts/monster_scan.py` (P4.23) mistook a Doom fireball/explosion at 27.25 s
for a cacodemon. The failure was structural, not a bad threshold:

- It segmented single frames by HSV colour (`red` boosted 2.5×), ignoring time.
- A fireball/explosion is compact, saturated red/yellow, and bright — so it
  scored higher than a dark, backlit imp standing in a doorway (32 s) or a
  brown sergeant/imp near a lit pillar (20 s).
- Static items (blue armor bonuses, barrels, medkits, cherries) were invisible
  to a motion-only tracker, while single-frame colour rules confused walls and
  VFX for entities.
- Even after finding a reference frame, creature plans (`humanoid_plan`,
  `orb_plan`) were still authored in Rust rather than unfolded from the
  observed video pattern itself.

Existing workspace foundations:

- `rheo-track` already computes camera-motion-compensated optical flow and
  piecewise-affine warped residuals (`track_dir`, `track_flow_dir`).
- `rheo-motion` already separates `Static`, `Translation`, `Periodic` and gates
  `agent` on intervention evidence.
- `dzog-play::body` already has `BodyPlan` (layers `Mass`, `Articulation`,
  `Armor`, `Surface`, `Detail`, `Marker`, parent-linked chains, projected-size
  LOD, and silhouette IoU verification).
- `rheo-algebra` provides Clifford multivectors, inertia/orientation stats, and
  idempotents.

## The decision

How should the generator discover creatures and items from arbitrary 2-D and
3-D game footage and replicate them procedurally?

**A.** Keep tuning per-frame colour/silhouette Python scripts and hand-author
one Rust preset per monster family.

**B.** Build a two-stage Rust pipeline on the existing crates:
1. **Process-first entity discovery** (`rheo-track::holo`): separate
   screen-locked HUD, static world, transients (explosions/flashes),
   projectiles, animating assets, grounded items, and persistent creatures
   from temporal phase-space invariants — zero HSV game rules.
2. **Holographic coarse-to-fine unfolding** (`dzog-play::unfold`): fold an
   entity's temporally-aligned foreground silhouette and colour field into
   spectral/Clifford form invariants, then unfold it layer by layer (`Mass` →
   `Articulation` → `Surface/Detail` → `Marker`) into a procedural `BodyPlan`
   certified by closed-loop silhouette IoU and colour MAE.

## Topics to discuss

1. What separates an explosion, a projectile, a wall torch, a floor item, and a
   creature without naming a game or tuning colour thresholds?
2. How does screen-locked UI (HUD, first-person weapon, score bar) separate
   from the world across both 2-D and 3-D games?
3. How can one holographic unfolder turn *any* observed silhouette (humanoid,
   floating orb, ghost, barrel, pickup) into an articulated `BodyPlan`?
4. What is the honest provenance boundary between observed 2-D appearance and
   inferred 3-D volume/motion?
5. What is the smallest falsifiable gate that proves the fix?

## The conversation

**Carmack.** Start with the bug. You called a 3-frame fireball a monster
because you looked at one frame and gave red a 2.5× bonus. An explosion lasts
100–250 ms, doubles in area between frames, and saturates luminance. A monster
persists across half a second or more with stable area (modulo smooth camera
scale). Put a synthetic explosion and a synthetic moving body in a unit test:
if the classifier does not reject 100% of expanding transients and keep the
persistent body, nothing downstream matters. Also drop the `y < 0.78` crop —
if a 2-D game puts its HUD at the top, that magic number breaks on day one.

**Hiley.** That is the exact shift from Cartesian objects to process. In the
holomovement, an "explosion", a "torch", an "item", and a "creature" are not
four colour ranges; they are four distinct *temporal stability regimes* of one
activity field:
- A **HUD/observer frame** is invariant in screen coordinates while the
  world-flow is non-zero (zero absolute motion under non-zero camera motion).
- A **transient effect** has high positive area divergence $|\dot{A}|/A$, short
  duration, and an emissive core.
- A **projectile** has high linear residual velocity and small compact support.
- An **animating asset** has zero world translation and periodic internal
  oscillation.
- An **item** is world-anchored (tracks *with* the camera flow, zero residual
  translation) with compact local distinction against its support surface.
- A **creature** is persistent, area-coherent, and carries non-zero world
  residual motion or internal limb oscillation.
None of those definitions mentions Doom, Quake, Pac-Man, or red pixels.

**Carmack.** Fine — that handles detection and classification. Now price the
second half: turning a 40×60 video crop into a `BodyPlan` that actually looks
like the source instead of an abstract stick figure. A neural 3-D generator is
out of scope and violates the bundle/provenance rules. What actually works in
pure Rust in under 50 ms per entity?

**Hiley.** Unfold coarse to fine — literally like a hologram where low spatial
frequencies carry the whole and high frequencies refine the boundary:
1. Build a temporal consensus mask and colour field from the track's aligned
   frames (an idempotent average that kills compression noise and blur).
2. Extract the global form invariants: bilateral symmetry, vertical width
   profile smoothed by its low Fourier harmonics, and the interior Euclidean
   distance field (whose ridges are maximal inscribed disks = capsules).
3. Unfold `Mass` along the central spine ridges, breaking at harmonic
   constrictions (so a humanoid splits into pelvis/torso/neck/head while an
   orb or barrel stays a compact core).
4. Project `Mass` back onto the observer plane and take the **residual mask**
   $R_1 = M \setminus \text{proj}(\text{Mass})$. Every connected component of
   $R_1$ is a branch (arm, leg, horn, fin). Attach each branch to its nearest
   `Mass` parent, trace its medial axis, mirror if bilaterally symmetric, and
   assign gait phase to ground-reaching lower branches and attack lift to
   upper lateral branches.
5. Repeat residual pursuit on $R_2$ for `Surface`/`Detail` capsules until
   projected silhouette IoU crosses the gate (≥ 0.80) or hits the section
   budget.
6. Extract compact high-contrast interior extrema as `Marker` capsules (eyes,
   visors, glowing cores) and cluster foreground colours into the five
   `BodyRole` slots.

**Carmack.** That is concrete, fast, deterministic, and testable. Better: it
gives us a closed-loop metric! For every unfolded entity we measure exact 2-D
silhouette IoU and colour MAE against the observed mask. No guessing whether it
"looks like" the source — if IoU < 0.80, the unfolder has failed its own test.
And keep the provenance honest: 2-D silhouette and colour are `Observed`; 3-D
depth inflation (circular/elliptical cross-section from local radius) and gait
assignment are `Inferred`.

**Hiley.** Agreed. Do not claim 3-D reconstruction from a single silhouette
angle — label the depth inference honestly. And notice one more unity: a floor
item (barrel, armor, medkit, cherry) runs through the *exact same* unfolder
with the same layers — it simply has no lower-limb residual branches, so it
unfolds to a compact 3–10 capsule plan with zero gait and its own emissive
marker.

## Critique

- **Where Carmack is right:** single-frame colour heuristics fail silently and
  confuse VFX for actors; closed-loop silhouette IoU + synthetic negative
  controls (injected explosion, injected HUD, injected moving body) are
  mandatory before trusting real footage.
- **Where Hiley is right:** separating entities by temporal/attachment process
  (screen-locked vs world-anchored vs periodic vs divergent transient vs
  persistent mover) unifies 2-D and 3-D games with zero genre branches, and
  residual coarse-to-fine capsule unfolding replaces hand-authored species
  presets.
- **What both missed initially:**
  1. In dark Doom corridors, a dark backlit monster can have weak internal
     texture for LK flow, so the dynamic residual must combine camera-warped
     intensity/colour change *and* local foreground saliency tracked across
     frames — otherwise a backlit slow imp is missed just as badly as an
     explosion was falsely accepted.
  2. Items that never move relative to the room (barrels, blue armor, cherries)
     need a camera-compensated *static-distinct* tracker (compact high-contrast
     components that move *exactly* with camera flow across $\ge 3$ frames),
     not just a residual-motion tracker.

## What changes

1. **Retire colour-only guessing.** Replace ad-hoc HSV monster scoring with a
   Rust module `rheo-track::holo` implementing:
   - automatic screen-locked HUD/overlay detection (zero absolute flow under
     camera motion);
   - camera-compensated temporal tracking of both residual movers and
     world-anchored compact foreground patterns;
   - process classification (`TransientEffect`, `Projectile`, `AnimatingAsset`,
     `Item`, `Creature`) using persistence, area divergence, luminance core,
     and camera-compensated motion;
   - aligned temporal-consensus foreground mask + colour extraction.
2. **Add holographic `BodyPlan` unfolding** in `dzog-play::unfold`:
   - Clifford/inertia + Fourier-harmonic width envelope + Euclidean distance
     transform;
   - progressive residual unfolding (`Mass` → `Articulation` → `Surface/Detail`
     → `Marker`) with automatic parent links, bilateral symmetry, colour role
     clustering, and closed-loop silhouette IoU / colour MAE reporting.
3. **Expose in `rheo-cli`:**
   - `rheo evaluate entities --frames <dir> ...` runs `rheo-track::holo`, emits
     discovered creatures/items (and rejected transients/HUD stats) plus crops.
   - `dzog-play` example/CLI tool unfolds any discovered entity (or reference
     image) directly into a `CreatureSpec` JSON ready for `rheo-play` bundles!

## The falsifier

1. **Synthetic control gate (unit tests):**
   - An injected expanding bright red/orange burst (explosion) MUST classify as
     `TransientEffect` (0 false `Creature` tracks).
   - An injected screen-locked bottom/top bar during a camera pan MUST be
     masked as HUD (0 false detections).
   - An injected persistent moving humanoid silhouette MUST classify as
     `Creature` and unfold to a `BodyPlan` with **silhouette IoU ≥ 0.80** and
     parent-linked articulated limbs.
   - An injected world-anchored compact item moving with camera pan MUST
     classify as `Item` and unfold with **silhouette IoU ≥ 0.80** and zero gait
     phase.
2. **Multi-game real footage gate:**
   - Run the *exact same* Rust binary (zero game flags) on:
     - **Doom** (`sources/doom_gameplay_raw.webm`): rejects the 27 s fireball
       explosion as `TransientEffect`, discovers real monsters/items, unfolds
       them into procedural `BodyPlan`s, and renders a gated `rheo-play` clip.
     - **Pac-Man** (`sources/pacman_level1_cherry.mp4`) or **Blake Stone**
       (`sources/blake_stone_gameplay.mp4`): proves the exact same analyzer +
       unfolder discovers and unfolds entities in a second game (2-D or 3-D)
       with zero code changes.

## Executive overview and insights

The fireball mistake exposed a Cartesian shortcut: classifying single frames by
colour magnitude instead of classifying temporal processes. Replacing it with
one process-first analyzer (`rheo-track::holo`) and one coarse-to-fine
holographic unfolder (`dzog-play::unfold`) unifies 2-D and 3-D discovery,
separates explosions/HUD/items/creatures by phase-space invariants, and
replaces hand-authored species presets with self-verifying procedural
`BodyPlan`s certified by silhouette IoU.
