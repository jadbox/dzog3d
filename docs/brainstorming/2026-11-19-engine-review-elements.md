# Engine review: one field, the elements, and the next stage

## Context (what is true, with numbers)

- One `FieldFrame`, one `FieldSupport`, one active set, one provenance, one
  clock. Sections cover panels, spheres, capsules, terrain, charts, cloth, wood,
  ceiling and released pieces.
- Matter is one policy: `Shell::slab` + `UnifiedState` damage + `Shell::breach`
  (frame push) + `contact_capsule`; the wall (XY), ceiling (XZ) and cloth share
  it. Breach gate: second wall shot hits 1, ceiling hit 1 with 51 failed links.
- Lighting: per-channel GI, two-light/4-slot sampled shadows, emissive mesh and
  capsule derivation; the ball-GI A/B reads 6.82 after emission became section
  activity.
- Tests: 216 engine, 148 renderer, 6 dzog-play; bot and breach exit 0; matrix
  and p95 recorded in `tasks_backup_2026-11-19.md`.
- Accepted limits: ragged 0.82 m tear, rigid fragments, terrain LOD, four
  shadow slots. The last Cartesian island is the released-fragment body.

## Topics

1. Is the engine "perfect enough" to approve, and what are the concrete
   improvements?
2. How do fire, water and wind fit without becoming three new systems?
3. What is the smallest field extension that serves all three and general
   gameplay (conveyors, currents, explosions)?

## The conversation

**Carmack.** The engine is not perfect, but it is honest. The one-field law
holds where it matters; the remaining cost centres are measured. The next
mistake would be to add fire, water and wind as three systems because a demo
wants them. What do they share? A flow field, a surface, and a source. Look at
the actual gaps: `FieldProjections.gravity` is a constant; a shell sample has no
way to ask "what is the air doing here?" Add that and wind, water currents and
explosion impulses are one mechanism.

**Hiley.** Agreed, and be precise: wind is a vector relation, water a boundary
relation with a medium, fire a source relation in the medium. None is an object.
The field already carries a participating medium (`scatter`) and an optical
field; the missing unfolded relation is **flow**: a vector field in the frame,
sampled by every projection. Fire adds a scalar source (fuel/heat) to the same
medium and an emission term to the boundary; water is the shell/optical/medium
composition with that flow. Three elements, one relation algebra: a source, a
boundary, a flow.

**Carmack.** Cost it. A `FlowSection` (per-cell or chart-scoped velocity) sampled
by `Shell::step`, `ProjectileSection`, and the scatter advection is one field,
one sampler, one update. Fire: extend the medium record with `fuel` and
`temperature`; the emissive boundary already exists. Water: a shell with IOR and
the existing optical field; the flow advects it. No new pass, no element types.
The demo cost is a brazier, a fountain and a wind volume — art plus three uses of
one field.

**Hiley.** Then do not call them "elements" in the code. A brazier is an
emissive matter section whose medium cell carries fuel; a fountain is a shell
whose boundary is transmissive with a flow; wind is a chart-scoped flow field.
The engine stays one policy; the demo composes it. If the implementation needs
`if fire` or `if water`, the design has failed.

**Carmack.** Other improvements, in order: (1) the fragment body is still a
second model — either accept it with the falsifier or replace it with a
support-projected component; (2) `wood_mesh`/`ceiling_mesh` duplicate the slab
mesh path — one `slab_mesh(frame)` or the duplication will spread with water and
fire surfaces; (3) the section frame (XY/XZ) is manual rotation in the scene —
a `SectionFrame` would make water/wind orientations one representation; (4) the
GI probe seeding for tiny emitters is a known gap, now measured.

**Hiley.** Add: the frame is the right abstraction because it is what makes
"wall", "ceiling", "water surface" the same section. A frame is a Clifford
rotor + translation; the engine already uses motors in `FieldFrame`. Reuse that
representation for sections instead of ad-hoc axis swaps.

## Critique

- **Both voices agree too easily on flow.** The hard question is resolution:
  a per-cell flow in the GI grid is coarse for wind on cloth; a chart-scoped
  analytic flow (linear + swirl) is cheap but not local. Measure both on a cloth
  in a wind volume before committing.
- **Fire needs a reaction model, not just emission.** A flickering bulb is
  already a stable pattern; fire's identity is the source consuming fuel and
  heating the medium. Without a fuel scalar it is only a glowing sprite.
- **Water is the cheapest of the three** because the optics already exist; do
  not let it drive a new water renderer.
- **The demo could still cheat.** A brazier with a scripted plume is theatre;
  the gate must show the flow moving the cloth or the smoke, not a texture.

## What changes

1. **`FlowSection`** — a vector field (analytic chart flow + optional per-cell
   samples) sampled by every projection; `gravity` becomes the constant part.
   One method for wind, currents, explosions and conveyors.
2. **Medium source** — extend the participating medium with `fuel`/`temperature`
   and let emission + GI read it; fire is a source, not a type.
3. **`SectionFrame`** — reuse the `FieldFrame` motor for section orientation;
   wall/ceiling/water are frames, and `slab_mesh` becomes one function.
4. **Demo3d elements** — a brazier (fire), a fountain/basin (water), a wind
   volume through the cloth; each uses the same flow/medium/frame.
5. **Keep the fragment body** until a falsifier; record it again.

## The falsifier

- A cloth in the wind volume must move with the flow and settle when it stops,
  with no per-element branch in the renderer or physics.
- A fire source must heat the medium enough to change the GI chroma at a
  measured point, not only the emitter pixel.
- A water surface must refract a target seen through it with the existing
  optical path; no water-specific pass.
- If any of the three requires a new `if` in a shared function, the design is
  rejected and the frame/flow abstraction is redesigned.

## Executive overview

The engine is approved for the current stage, not as perfect: the one-field law
holds, the measured gates are green, and the remaining limits are priced. The
next stage should add **one flow relation and one medium source**, with a
**section frame** reused from `FieldFrame`, then demonstrate fire, water and
wind as compositions of those relations in demo3d. That keeps the element
count at zero new systems, exercises the implicate-order reading (source,
boundary, flow as relations before objects), and leaves the rigid-fragment
decision where it belongs: a falsifier, not a feature.
