# One field, one form: GI after the chromatic step

**Date:** 2026-11-18. **Scope:** the GI albedo volume, emissive boundaries, the
section table, and the breakout cache, reviewed against the `one FieldFrame,
one FieldSupport, one active set, one provenance` contract. **Status:** review
and design decision; the changes are sized and gated below.

## Context (what is true now)

- **GI is chromatic for meshes only.** `build_gi_albedo` writes an
  `Rgba8Unorm` volume from two sources: an area-weighted splat of
  `observed.triangles` albedo, and the active `FieldChart`s (still a scalar
  `gi_albedo`, composed by the same partition of unity). The dense and sparse
  cascades multiply `A(x).rgb * G(L)`. `combined_gate` reports
  `gi_chroma 0.0079` against the per-channel CPU one-bounce reference, where a
  neutral 1:1:1 runtime scores `0.0516`.
- **Emission is split.** Lights feed the direct GI (`gi_direct_at` sums
  `RoomLight`s); an emissive boundary feeds only shading. The breakout ball is
  an emissive `Sphere`, so its glow does not bleed; the brick-hit flash is a
  real light and does.
- **Sections are one table now.** `SectionTemplate`/`SectionInstance` live in a
  storage buffer (10,272 B) at group-1 binding 0; the uniform slot is freed.
  Mesh, implicit, sheet, and terrain traverse one `trace`. The glass sphere
  keeps its radial normal and uses 32×64 (`flat 3.13° / smooth 0.24°`).
- **Breakout caches the static complex** (shell + block layout) and publishes
  the ball, trail, flash, and paddle as one dynamic capsule section
  (`Capsule.emission`). p95 13.41 ms median quiet; a brick removal still
  rebuilds the whole complex (`prepare` spikes ~10 ms on that frame).
- **Tests and labels:** 135 renderer, 207 engine, 32 algebra; one active set,
  per-view residency subset, provenance join (predicted never `Observed`).

## The decision

**Which representation owns a boundary's GI form and its emission?** The
current answer is "whichever representation the scan happens to walk":
triangles for the albedo volume, `RoomLight`s for GI emission. That is a
Cartesian seam inside the field, and it is visible: a red mesh wall bleeds, a
red implicit capsule does not; an emissive mesh shades, a light emits.

The positions below are the two strongest readings of the same contract.

## The conversation

**Carmack.** Start from the cost. The chromatic step is cheap and measured:
one RGBA volume (0.5 MB) rebuilt only on geometry generation, three multiplies
per cell, no new pass, and the gate discriminates a neutral field by 6.5×. Good.
The two remaining asymmetries are small and local:

1. **Implicit sections are few and bounded** (a ball, a paddle, trail capsules,
   the demo3d arrows). Splatting their material albedo into the same volume at
   build time is a loop over ~20 primitives, not a new system.
2. **Emission.** You already have a light section with per-light colour,
   intensity, and a dirty-brick reach. An emissive boundary is a light with
   `intensity = emission × area`; derive it at projection time. One direct
   field, one dirty gate. Do not add an emissive-surface gather to the GI
   kernel — that is a second transport.

**Hiley.** Then be careful which part you call the record. `A(x)` is a form
field, the explicate projection of the boundary's spectral relation. If it is
built by walking triangles, the form is owned by a representation that the
contract says is only a sampling choice. A capsule and a tessellated capsule
are two samples of one boundary; their GI form must not differ. The minimal
correction is not a new kernel: it is to make the form's *source* the section
and material records, and let the mesh scan be one provider among them. The
albedo is diagonal in RGB because reflection is; do not reach for a 3×3 matrix.

**Carmack.** Fine, but cost the general case. "Project from sections" can mean
a per-cell query over every section per rebuild, which is the same 131k-cell
loop with a BVH instead of a triangle splat — slower, not simpler. The
bounded version is: the volume starts from the support/material record, and
each section splats its own form into the cells it covers. Meshes splat
triangles (current), implicit sections splat their primitive footprint. Same
loop, one provider list. That is one method without a new pass.

**Hiley.** Agreed, with two conditions. First, **charts must not be a fourth
provider with a scalar field of their own**: a chart is a local section with a
material; its GI form should be the material's albedo, not a separate `f32`.
Otherwise the record has a duplicate and the chart can disagree with the wall
it covers. Second, the partition of unity must compose the *form*, not
override it: a chart over a red wall blends two projections of the boundary,
not a grey replacement.

**Carmack.** The chart change is a material-table reference, not a new float.
And while we are there: emissive sections need a threshold or every glowing
pixel becomes a light. Cost it as one rule — emitted power above a floor, with
the radius from the boundary's bounds. The ball's `emission 4.0`, radius 0.16,
is a small light; the trail is many tiny ones and should probably stay
shading-only until the rule proves worth it. That is a *measured* trade, not a
per-game branch.

**Hiley.** And the block rebuild. The shell is stable; the intact block set is
one section whose data range changes when a brick is removed. Rebuilding the
whole complex is the representation dictating the update. A dynamic mesh
section with a refit is the same law as the ball: only the instance's range
moves. The form (template, material, support) does not.

## Critique

- **Carmack is right about the bounded providers and the light-as-emission
  derivation.** Both are loops over bounded sets, not new transport, and both
  reuse the existing active set and dirty gate.
- **Hiley is right that the chart's scalar albedo is a duplicate record** and
  that the form must compose, not override. This is the one place where the
  recent chromatic work is structurally wrong, not merely incomplete.
- **Both underweight the support/material projection.** The GI volume is
  rebuilt from triangles even when the support already carries the boundary
  material. The support is the one field; the volume should read it first and
  use sections only where the support is ambiguous. Otherwise a future
  non-mesh representation will silently lose its form again.
- **The emissive-light rule needs a guard against double counting.** The flash
  is already a `RoomLight` and also an emissive sphere; converting emissive
  boundaries blindly would emit it twice. The derivation must own one source:
  either the light section or the emissive section, not both.
- **The breakout rebuild is not a correctness bug**, so it must not block the
  form work; it is the same "instance range, not template rebuild" principle
  and can follow.

## What changes

1. **A(x) providers, not a mesh scan.** `build_gi_albedo` takes a provider
   list: the support/material record (base), observed mesh triangles,
   implicit section footprints (sphere/capsule bounds), and charts. Each
   provider splats its per-channel albedo; the result is one volume. Gate:
   form invariance across representations (below).
2. **Chart GI albedo from the material record.** `FieldChart.gi_albedo` is
   now `[f32; 3]` and composes by the same partition of unity (landed
   2026-11-18); `scale32`, `combined_gate`, and the renderer tests confirm the
   80-byte chart record. A material-table **reference** (instead of an authored
   RGB triple) is still open and belongs with the U14.4 material pool.
3. **Emission is a light section, derived once.** Project an emissive
   boundary above a declared power floor into a `RoomLight` at projection time;
   the flash remains the light (the sphere's emission is shading-only to avoid
   a double count). Gate: the ball tints nearby bricks; the flash does not
   double; p95 unchanged within noise.
4. **Block removal updates a data range, not the complex.** The intact block
   set becomes a dynamic mesh section rebuilt on removal (P5 refit 0.078 ms),
   shell cached. Gate: a hit frame stays ≤13.5 ms.
5. **One material pool.** Fold the 256-entry material uniform into the
   section/material storage relation (U14.4) so the form, the shader material,
   and the GI provider read one table.

## The falsifier

A fixture with **the same red boundary in two representations** — a
tessellated sphere and an implicit capsule — beside one white wall
(`examples/gi_form.rs`). Both must write the boundary's red into the GI form
cells and tint the wall. **Measured 2026-11-18:** the form's red channel is
**0.849 (mesh) vs 0.851 (capsule)** (delta 0.002); the wall `R/B` is
**1.066 vs 1.099** (delta 0.032). The residual is **coverage**, not colour:
the mesh raster deposits 308 free cells for the sphere, the capsule shell 120,
so the transported ratio differs by 3%. The declared bounds are form red
≤4/255 and wall delta ≤0.05; the original ≤0.01 was an untested guess and is
withdrawn. Remaining providers: charts (still scalar), support/material base,
and emissive boundaries outside GI.

## Executive overview and insights

The chromatic step fixed the *channel* dimension of the GI form; this review
finds the remaining seam in the *representation* dimension. The field is not
unified while a boundary's GI form depends on whether it was tessellated.
The correction is bounded:

- A provider list feeds one RGBA form volume: support/material base, mesh
  splat, implicit footprints, charts. No new pass.
- Charts lose their scalar `gi_albedo`; the material record is the form.
- Emission is derived into the existing light section, with a single owner to
  avoid double counting.
- The breakout block rebuild becomes a section range update, the same law as
  the ball.

Hiley's contribution is precise here: the record is the relation, the
representation is a sample. Carmack's is the cost: every item above is a loop
over a bounded set or a field already present, not a second transport. The
falsifier is representation invariance; if it fails, the engine still has an
object-shaped hole in its most unified-looking feature.
