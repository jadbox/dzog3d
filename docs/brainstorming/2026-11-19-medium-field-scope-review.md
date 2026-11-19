# Review: one medium, one scope, one occupancy

**Date:** 2026-11-19. **Scope:** the water/gust page medium, the chart-source
cut, the GI aperture, dynamic body identity, the terrain/terrace ground.
**Method:** [`../brainstorming.md`](../brainstorming.md). Numbers are measured
unless marked otherwise.

## Context, with numbers

- Water page: global medium **on** (density 0.9 chart): p95 **15.40–15.97**
  idle, A/B **0.51**; medium off: p95 **10.72**, A/B **0.41**. Chart density
  0.5/1.8: A/B **0.44**, p95 **17.83** at load 0.28. The full-ray march is not
  stable near the budget: idle water spans **15.4–17.8** with the same mist.
- Gust page: medium off, p95 **16.24** idle-certified, cloth A/B **1.8896**,
  settles 0.0005 m.
- The A/B drop 0.45 → 0.41 was traced to the terrain commit, not the water:
  0085867 reads 0.45, 6e95363 reads 0.41, and the with-water frames are
  pixel-identical. The off frame changed.
- Dynamic body identity: the fall and pool share a shell component key; the
  slot cache dropped one body (mesh delta 0.000). Slots now key on
  `(key, occurrence)`; the mesh delta is 0.216 and the A/B 0.45.
- Structural shadows: two BVH rays per pixel cost **12.5 ms** of the room
  frame; one ray for the strongest light keeps water at 0.11/255 and gust at
  1.6/255 mean.
- GI aperture: `Occupancy::Aperture(f32)` is uploaded as `R32Float`
  (binding 8) and consumed by both GI cascades; the direct/shadow ray still
  reads binary support. `--wall` A/B 0.072, 4,707 px > 3.
- Page scope: `chart_gi_page_only` selects charts by `sources & 0x8000_0000`
  (the sun bit) in both the GI mask and the source-refresh mask.

## Topics to discuss

1. Is the medium one field, or a global switch plus chart exceptions?
2. Is a chart's page scope a source bit or a support relation?
3. Is `Aperture(f32)` one occupancy whose every consumer projects it?
4. Is a body key provenance, or is an array ordinal its identity?
5. Is the terrace a second ground, or a patch of the one heightfield?
6. What is the A/B a number *of*, now that the off frame moved?

## The conversation

**Carmack.** The features work and the frame times are close. The remaining
cost is not in the pixels; it is in the switches. The medium is gated by
`scatter_params.z`: `scatter_at` returns zero before it ever reads a chart.
So the fall's aeration exists only when a scene turns on the terrace haze. We
spent 5 ms to see a chart that is 3 m across, then argued about the veil. That
is a scene flag doing a field's job. Set the medium present when any section
has density, march the union of the medium bounds, and the chart pays for its
own volume. The water keeps its mist; the gust keeps its budget; no
`water_page`/`gust_page` branch in the renderer.

**Hiley.** Yes — and the reason is compositional, not just budgetary. A chart
is a local section of the one medium; the global haze is the base section. Two
sections compose by a normalized weight on their overlap, exactly as the
partition-of-unity sampler already does for chart radiance. Gating one section
on another's existence is not composition; it is a hierarchy of containers,
which is the Cartesian habit. The field is the whole; a chart is an
explication of a region of it. When the mist disappears because a distant haze
is switched off, the representation has replaced the relation.

**Carmack.** Then the page-scope test has the same disease. The code says a
chart belongs to the page if it has the sun bit. The sun bit is a source
relation — the sky is a light — and now it is also a membership token. A chart
without a sun source but inside the page is excluded; a sun chart outside the
page is included. That passes today because one authored chart has both
properties. Split them: page scope is `chart.bounds ∩ page.bounds` (or a scope
provenance on the record); the sun bit stays a source. The falsifier is a
synthetic pair: sun-bit chart outside the page must not feed it; non-sun chart
inside must. The current test fails the second.

**Hiley.** The aperture is the same shape. `Aperture(f32)` is a cell of the
support with a partial transmission. The GI cascade multiplies by it. The
direct ray still sees a binary wall, so the same support cell is a fraction in
one projection and a wall in another. One occupancy, every consumer: the
shadow ray attenuates by the aperture fraction it crosses. Not a portal, not a
second rectangle — the same record, a second projection. That is the sharper
explicate the last review asked for.

**Carmack.** Body identity is the quiet one. The occurrence key is correct and
it saved the pool, but it is a list index wearing a hash. If the fall and pool
swap order, the slot follows the index, not the body. The section knows its
bodies; let `matter_mesh` mint the key from the section and component, and
keep the occurrence as a safety net with a uniqueness test. Identity should
come from provenance, not from enumeration.

**Hiley.** And the ground is two grounds. The room floor is a plane at zero;
the terrain is a heightfield. The relief starts at z = 24 and rises into the
terrace, so the heightfield now passes under the pool at 0.3 m — a second
floor inside the first. The plan already says terrain is support (§3.1.2);
then the terrace is a flattening patch of that support, and the pool is a
medium section above it. One ground relation at two resolutions, not two
meshes that happen to meet.

**Carmack.** Last, the measurement. The A/B fell from 0.45 to 0.41 with the
water image unchanged, because the *off* frame's ground got closer to the
water. We then tuned the chart density to move a global mean over a frame that
is 85% room. That is not a water gate; it is a scene-difference gate. Freeze a
reference region — the chart's screen footprint — and report it beside the
global number. The relation is what we certify; the frame mean is context.

## Critique

**Carmack is right** that every remaining item is a double representation with
a cheap first cut: medium presence, chart scope, aperture consumption, body
identity, ground support. All five can be fixed without new features, and the
first two are in the hot path.

**Hiley is right** that the double representations are not independent bugs:
each one substitutes a container/flag for a relation. The medium is not "the
scene's fog"; it is a density field with local sections. Page scope is not a
bit; it is an overlap. The aperture is not a GI-only texture; it is a support
record. A body key is not an index; it is a provenance. The terrace is not a
plane beside a heightfield; it is a region of the heightfield.

**Both miss** that the scene is being edited while the gates are read. The
A/B moved twice from scene commits, not renderer changes. The harness needs a
fixed reference scene (camera, sections, lights) for relation gates, separate
from the evolving demo scene. Otherwise every art commit re-opens a perf gate
that did not regress.

**Recorded loser.** Tuning `medium_density` 0.9 → 0.5 moved the global A/B
0.51 → 0.44 and did not change the march cost. It is art, not the gate. The
earlier 0.35 test returned 0.41: the chart, not the global haze, is what the
A/B measures.

## What changes

| Change | Where | Gate |
|---|---|---|
| Medium present if any global/chart/local section has density; march the medium's support bounds, not the full ray; delete the page `scatter` switch | `room.wgsl` `scatter_at`/`atmosphere`, `scene.rs` | **Landed `bf71e57`:** water A/B **0.48**, p95 **11.22** with the haze off; gust path unchanged |
| Chart page scope by bounds/provenance; the sun bit is only a source | `room.rs` `chart_gi_mask`/`field_source_mask` | **Landed:** `chart_in_page` support overlap; synthetic pair test passes; water A/B **0.50**, p95 **11.38** |
| Direct shadow ray consumes `Aperture(f32)` along the crossed support cells | `room.wgsl` shadow path | `--wall` A/B; no 1 m rectangle; 50% cell gives 0.5 ± tolerance |
| Body key minted by the section; occurrence stays a fallback | `scene.rs` `matter_mesh`, `room.rs` slot map | Duplicate-key uniqueness test; tear does not move the other body |
| Terrace is a flattening patch of the heightfield; pool is a section above it | `scene.rs` terrain, `room.rs` support | `--outdoor` relief reads; pool not lifted; water A/B holds |
| Relation gates on a frozen reference scene, reported beside the global A/B | `render.rs`/demo harness | Same reference across scene commits |

## Falsifier

The medium is one field only if the fall's mist renders with the global haze
at zero density, and the water A/B (frozen reference) stays ≥0.42 while p95
stays ≤16.7. If the chart still needs the global flag, the composition is
decorative; record the loser and keep the scene switch, named as such.

## Executive overview

The demo is close but not stable: water p95 spans **15.4–17.8** with the mist
on (A/B 0.44–0.51), because the march runs the full camera ray; gust 16.24 idle;
physics and provenance green. The remaining risk is not feature coverage but
five double representations, each with a flag where the field wants a relation:
the medium (global switch vs chart section), page scope (sun bit vs support
overlap), the aperture (GI-only vs every consumer), body identity (ordinal vs
provenance), and the ground (plane vs heightfield). Fix them in that order:
the first two recover the mist without the terrace cost and make the page cut
honest; the third finishes the aperture the last commit started; the fourth
and fifth remove the two scene-level seams that make the gates move when art
moves.

The order of work is: medium field, chart scope, direct aperture, body
identity, ground support, then the frozen reference gate. The first cut should
be measured against the **same** camera with the haze off, so the number is
about the mist and not the terrace.
