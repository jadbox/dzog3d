# Generator carrier & speed session — 2026-12-08

> Carmack/Hiley dialogue per `docs/brainstorming.md`; philosophy per
> `implicate_model_philosophy.md` (process before objects, one field
> law, provenance tiers, test consequences independently of metaphor).
> Numbers: tasks.md ledger 8.63–8.86.

## Context (measured)

- Field (fused DP2 surfel support, evolved): holdout splat MAE
  **38.50** @ ~65% coverage (8.76/8.80). Converged plateau.
- Every part-based bundle projection of that field loses ~2x:
  6 planes 110.2 · seg1 RANSAC-48 sparse-trim 80.2 · seg1 dense-trim
  **72.21 (best)** · TSDF planes 82.6 · greedy boxes 102.8 ·
  seeded-coherence seg2 96.7 · observed pages on top-12 panels 72.67
  (no gain). Plane-sign bug (offset convention) cost an unknown
  share of early shard renders; fixed in all segment scripts.
- Iteration cost today: seed_build ~5 min dominated by theme fit
  (~130 s) and per-camera exposure renders (batched: 30 min → 5–6 min
  total); dzog-gen stage ledger now prints per-stage seconds.
  panel_pages bake went from >290 s timeout to ~6 s (dense support
  buffer + skip-box-occlusion).
- Density shading in-renderer already verdict-proved (9.1c: 14.6/ch
  via proxy pieces). Renderer consumes ObservedTriangle BVH
  (ObservedGeometry) as its primary trace since v1.

## Decision

**Does the bundle carry the field (TSDF/density section unfolded by
the renderer), or better parts (mesh/boxes as panels) — and what
changes to the pipeline make iteration 5–10x faster?**

## Topics to discuss

- Where the 38.5 → 72.2 loss actually sits: geometry coverage,
  appearance assignment, or panel trimming/aperture law?
- Carrier options priced against the one renderer we have:
  (a) iso-surface mesh section → ObservedGeometry (existing BVH trace);
  (b) TSDF grid section + in-shader march (new consumer);
  (c) more/better panels (measured ceiling ~72 so far).
- Speed: stage caching across builds (SfM/theme/exposure keyed by
  input digests), batched renders everywhere, subsampled scoring.

## The conversation

**Carmack:** "Three projections lost to plain planes over the field —
boxes 102, seeded regions 96, TSDF planes 82.6. The pattern isn't the
fit, it's the carrier: panels derived from sparse evidence points,
trimmed by rectangles, textured by fitted albedo. Meanwhile the
renderer already traces an arbitrary triangle BVH at full speed —
ObservedGeometry is the product path for observed bundles. Smallest
step that respects that: mesh section. Marching cubes over the evolved
TSDF, triangles with vertex colors into a bundle section, loader builds
ObservedGeometry through the existing BVH builder. No new shader, no
new trace path. Claim: mesh-carried bundle lands under 60 MAE on the
same holdout gate, because coverage stops depending on plane inventory.
Cost: days. If it plateaus with panels, the loss is appearance, not
geometry, and we measure that next instead of guessing."

**Hiley:** "A mesh is still parts — smaller parts. You have replaced
rectangles with triangles and called it the whole. In §15.10 the
region integral is primary: the TSDF voxel is the p-set, the field
integrated over a region; the iso-surface is one explicate unfolding
among many (collision another, guidance another). Carry the TSDF
section itself — bounds, voxel, signed distances, provenance — and let
each consumer unfold it. The renderer marches it (9.1c already proved
density shading sound in-renderer at 14.6). The mesh you propose is a
cache of one view-independent projection; useful, but call it what it
is: another explicate form, not the field. Still — it beats panels,
because it loses less. Sequence matters less than honesty about what
each step preserves."

**Carmack:** "Agreed on honesty, still shipping order matters. The mesh
rides existing trace/BVH/GI/shadow machinery today; the march needs a
new shader consumer plus collision derivation. Mesh first, TSDF
section second, panels demoted to authored-gameplay geometry either
way. And the speed problem is separate and worse: theme fit reruns
130 s on every build, exposure renders per camera, gate renders per
bundle. Cache by input digest — SfM already caches by work dir; theme
and exposure must key on bundle+evidence digests. That's the 5–10x:
most runs change one stage, not all."

**Hiley:** "Caching is memory made mechanical — acceptable, it is the
t³  succession of transformations with the same difference (§15.7):
each stage's output is a function of its input, so reuse is identity,
not approximation. But name the limit honestly: a cache keyed on
digests is provenance machinery, and it must say so in the bundle —
which inputs, which code. That is the empty-wave discipline applied
to builds. On the carrier: I accept mesh-first as the measured
increment, provided the TSDF section lands beside it in the same
bundle as the evolved record the mesh was unfolded from — one support,
two projections, neither pretending to be the other."

**Carmack:** "Done. Mesh section now, TSDF section recorded in the same
bundle, cache keys next. Gate decides."

## Critique — what both voices missed

- **Capture**: 96 frames @6fps still bounds everything; neither priced
  denser capture against extraction again (flagged in both prior
  sessions; still unpriced).
- **Process gates**: the bundle gate itself cost half a day to debug
  (warmup indexing, pose frames, panel caps, bind limits) — gate
  plumbing is now the trusted arbiter and must be kept green/first.
- **Appearance**: pages12 gave nothing (72.67 ~ 72.21) — texture bake
  on the largest panels is not where the loss is; geometry coverage
  and panel assignment dominate. Both voices initially priced
  appearance too high.
- Carmack missed: mesh section still needs a loader + BVH build path
  for arbitrary triangles (expert hours, not minutes).
- Hiley missed: players need collision/navigation from the bundle
  today; panels/occupancy carry that, mesh alone does not.

## What changes

1. **Mesh carrier (track 1, now):** TSDF iso-surface triangles (vertex
   colors from evolved field) as `evidence/mesh` bundle section →
   ObservedGeometry via existing BVH builder; panels remain for
   authored/collision use. Gate: holdout bundle MAE < 60 (vs 72.21).
2. **TSDF section recorded alongside** (bounds/voxel/data/provenance)
   as the evolved field's canonical form; in-shader march consumer
   gated on mesh plateau.
3. **Build caching:** theme-fit and exposure stages keyed by input
   digests (skip when unchanged); seed_build stage timings already
   printed. Target: geometry-only iteration ≤ 60 s.
4. Tasks: 10.9 decision order updated; ledger 8.87.

## The falsifier

Mesh-carried bundle holdout MAE ≥ 65 (no better than panels' 72 by a
margin that matters) → geometry carrier is not the bottleneck;
appearance assignment or capture is, and work moves there. Mesh
< 60 → carrier confirmed; TSDF section + march becomes the next
increment toward field fidelity (38.5).

## Executive overview

The field converged at 38.5; every part projection lands at 72–103.
Two measured losers (boxes, seeded regions) and one neutral (pages)
say the loss lives in the carrier, not the fits. Carmack's mesh
section rides the existing BVH trace this week; Hiley's TSDF section
is the honest record beside it and the march is its gated successor.
Speed comes from digest-keyed stage caching, not bigger machines.
Both missed capture density again — priced into the falsifier's
backup branch. Order: mesh section → gate → (TSDF march | capture |
appearance) by verdict.
