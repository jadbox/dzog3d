# Engine review: one field, and the elements as states

2026-11-19. Method: `docs/brainstorming.md`. Context read: `docs/dzogplan.md`
§3.1/§3.9/§12, the Hiley fieldchart review, and the accepted-limits record.

## Context with numbers

- 216 engine, 148 renderer, 6 dzog-play tests; `--bot` and `--breach`
  (wall + ceiling) exit 0; matrix in `tasks_backup_2026-11-19.md`.
- One section policy for wood, cloth, ceiling, projectiles, lights; one
  `contact_capsule` + `UniaxialState`; one `FieldSupport`; four shadow slots;
  charts compose by partition of unity; provenance is labelled.
- Known duplications: `wood_mesh`/`ceiling_mesh`, `release_failed_support`/
  `release_ceiling_support`, and the scene's per-section material registration.
- Known limits: ragged 0.82 m tear (48×40 grid priced at 88.35 ms), rigid
  released fragments, terrain LOD, four shadow slots.

## Topics to discuss

1. Is the engine "perfect" enough to approve, or which duplications are real
   design debt?
2. Can fire, water, and wind be added without a new object type or pass?
3. If not, what single field capability is missing?

## The conversation

**Carmack.** Approve the core: one frame, one support, one active set, one
provenance is real in code, and the recent defects were found by gates rather
than taste. But the wood/ceiling pair just duplicated three things: the mesh
mapper, the support release, and the material registration. That is not a
feature; it is three copies of one policy waiting to drift. The fix is a
`MatterSection` record — frame, layer, extent, material — with **one** mesh
function and **one** `release_support` that derives the layer from the frame.
Cost: one afternoon, no new pass. Do it before a third frame appears.

**Hiley.** Agreed, with a condition: the frame is not a convenience. A wall, a
ceiling, and a cloth are the same boundary relation with different unfolded
normals. If the record carries a frame and a layer derived from it, the copies
disappear *because the relation is now explicit*. If we only factor code, the
next frame duplicates again.

**Carmack.** Elements: today water is a medium plus a refractive boundary plus
caustic charts; fire is an emissive section; wind does not exist. Adding
`Fire`, `Water`, `Wind` types would be the worst outcome. What is actually
missing is a **vector channel in the field**: a per-cell flow with buoyancy and
drag. Fire is an emissive medium with upward buoyancy and a fuel scalar; water
is a medium with a surface shell and absorption; wind is a flow chart. One
chart/medium record with scalar and vector channels, one active set.

**Hiley.** Yes: the orthogonal side gives the flow vector, the symplectic side
gives its evolution. The engine already has the phase (medium density/albedo)
and the structure (charts). What it lacks is **process as a field channel**:
velocity, not as a particle property but as a relation the chart carries. Then
a cloth in wind reads the same chart a projectile does; a flame's buoyancy is
the same vector channel with an upward source; water's surface is a shell whose
drag reads the same velocity. No element types.

**Carmack.** Cost and gates. Flow channel: one vec4 per chart cell, a sampler
in the shell/projectile step, a drag and buoyancy term. Fire: emission in the
medium + the flow's upward bias + a consumption scalar; no new pass. Water:
already 80% there (medium, ior, caustics); add a surface shell with the same
contact. Demo3d: a torch, a pool, and a wind chart near the cloth. Gate: each
element A/B (on/off) and p95; if any needs a new pass or type, stop.

**Hiley.** The falsifier writes itself: if "wind" cannot be expressed as a
chart velocity that the existing sections read, the field is not one field.
The same test for fire: if it needs a `Flame` object, the medium is not a
continuum. And be honest about the visual: a scalar medium with emission is not
a chemically reacting flame; call it a burning volume.

## Critique

- Both voices missed the **budget**: a per-cell vector channel doubles the
  chart payload and adds a sampler per section step. Measure before promising.
- The material registration duplication is partly the demo's authoring, not the
  engine; `FieldComplex::push_synthetic_material` is the right seam.
- "Perfect" is the wrong bar. The engine is coherent and gated; the remaining
  debt is named and small.

## What changes (order)

1. **`MatterSection` record** (frame + layer + extent + material) and one
   `matter_mesh`/`release_support`; delete the wood/ceiling copies.
2. **Flow channel in `FieldChart`/medium** (velocity vec3 + buoyancy + drag),
   sampled by shells, fragments, projectiles. No new pass.
3. **Fire/water/wind as medium + chart states**, demoed as a torch, a pool, and
   a wind chart; A/B each.
4. Then the q2 BSP demo and a second game family.

## Falsifier

- A `Fire`/`Water`/`Wind` object type, or a new renderer pass for an element, is
  a failure of the chart/medium abstraction.
- A third matter frame that duplicates the mesh/support code is a failure of
  the `MatterSection` record.
- The flow channel must fit the existing p95 band at 720p; if it does not, the
  chart payload or step cost is the reason and must be priced before shipping.

## Executive overview

The engine passes review at the system level: one field law, gated evidence,
and the recent work (contact, ceiling frame, shadows, GI bleed) strengthened
rather than bypassed it. Two concrete improvements are worth doing before new
content: collapse the three matter-frame copies into one record, and add the
missing **vector/process channel** to the field so fire, water, and wind are
states of the same continuum, not new objects. The demos can then show a torch,
a pool, and a wind-blown cloth with the same sections and the same active set.
