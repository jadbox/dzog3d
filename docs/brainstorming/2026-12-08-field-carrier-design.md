# Field-carrier design session — 2026-12-08

> Carmack/Hiley dialogue per `docs/brainstorming.md`; philosophy per
> `implicate_model_philosophy.md`; numbers from tasks.md ledger
> 8.63–8.82 and this session. Advisory voices; gates decide.

## Context (measured)

- Video→bundle works mechanically on 3 of 4 sources (film-run 96/96,
  river 84/84; Doom honestly refuses 2/117, rotation-dominated).
- The fused/evolved field renders at holdout **MAE 38.50, ~65%
  coverage** (dp2_fuse_probe / dp2_field_iterate splat scoring).
- Every bundle projection of that field loses roughly half the
  fidelity: best bundle (48 RANSAC planes) scores **91.3** holdout
  MAE; 6-plane sparse fit 110.2; seeded-coherence segmentation 96.7
  (falsified, recorded loser). Plane tiling cannot hold organic
  curvature (river canyon → 9 slabs).
- Density shading in-renderer is already verdict-proved sound
  (9.1c: 14.6/channel via proxy pieces, identical lighting).
- Bundle schema today: Primitive = Plane | Line | Cylinder only;
  display geometry reaches the renderer as panels (boxes) derived from
  primitives; occupancy is a separate section.

## Decision

**What carries the world in the bundle: panels derived from fitted
primitives (explicate parts), or the field itself (TSDF/density
section the renderer unfolds)?**

## Topics to discuss

- Extraction loss: field 38.5 vs best bundle 91.3 — where exactly is
  the 2.4× spent (geometry, appearance assignment, coverage)?
- Curved/organic support: cylinders exist; boxes from TSDF surface
  voxels; or no extraction at all (density section)?
- Renderer cost of each carrier at 1080p60 (gate 16.7 ms p95).
- Capture density as the bound neither extraction nor evolution fixes.

## The conversation

**Carmack:** "Your field scores 38.5 as a splat in a python script. The
product renders panels at 13ms p50 with the full feature set on. Nobody
ships a splat. The smallest thing that moves the bundle number: greedy
boxes from the TSDF surface — axis-aligned slabs merged along rows,
each carrying its observed sample the way panels already do. Reuses
from-evidence, the BVH, the whole renderer. Claim: box panels from the
evolved TSDF surface beat 91.3 by at least 20% on holdout MAE at the
same p95, because they follow curvature instead of tiling planes.
Price: days, mostly meshing code. If it fails, TSDF was never the
bottleneck and we learn that for days, not weeks."

**Hiley:** "You keep asking which parts to cut from the field. In §15.10
the region integral is primary: a TSDF voxel *is* a p-set — the field
integrated over a region. The bundle should carry those integrals and
let the renderer unfold them, exactly as 9.1c proved density shading
sound. Every extraction you ship — planes, boxes, meshes — is a
projection chosen for the renderer's convenience, and your own numbers
show each one costs half the fidelity. The perfect solution is not a
better extraction; it is no extraction. The field evolves on one
support (§15.7 transformations), observers project it (§15.7
idempotents), and panels remain what they always were in this design:
the classical limit for authored gameplay geometry, not the
reconstruction's native form. Claim: a density-carrying bundle,
marched by the renderer, scores within 20% of the splat field's 38.5 —
near 45, not near 91. If it doesn't, field-carrying is ceremony and I
will say so."

**Carmack:** "Weeks of schema and shader work, with the deferred
G-buffer integration risk on top, to maybe match a splat script. And
your march still needs collision geometry for play — panels again, by
the back door. Two representations is exactly the dual-world regression
your own falsifier #1 bans. What's the incremental version that ships
this week and proves the carrier doesn't need new renderer organs?"

**Hiley:** "The increment is the TSDF section itself in the bundle —
provenance-bearing, evolved by the same loop — rendered first as
occupancy-checked splats *inside* the player for evaluation, panels
demoted to collision proxies. No new renderer organ: the player already
reads sections. But I concede the ordering point: measure the cheap
projection first. If boxes reach the 40s, the field carrier is a
purist's luxury. If they plateau above 70, extraction is the wall and
the carrier is the only honest path. Either way the gate decides —
which is your language, and fine."

**Carmack:** "Then we agree on the experiment and disagree on the
prior. Boxes first. One more condition: capture. Doom died at capture,
river is thin at 6fps. If boxes plateau, check capture density before
blaming extraction — more frames per meter might beat both."

## Critique — what both voices missed

- **Capture work** (the usual blind spot): 96 frames at 6fps walking
  pace bounds every downstream number; neither position priced denser
  capture, which may dominate extraction differences.
- **Process gates**: the bundle gate existed only after debugging
  (warmup indexing, pose conversion) — half this session's budget was
  measurement plumbing, honestly recorded.
- **Appearance assignment**: panel observed-samples vs field vertex
  colors may dominate MAE more than geometry choice; neither priced it.
- Carmack missed: panel-count cost in the *player* BVH at 800+ panels
  is unmeasured (cap raise was storage-trivial, trace cost is not).
- Hiley missed: gameplay needs coarse collision geometry regardless —
  though occupancy already travels as its own section, which covers
  the point if read carefully.

## What changes

1. **Track 1 (now):** greedy box panels from the evolved TSDF surface
   (`Primitive::Box` + from-evidence panel emission), judged by the
   holdout bundle gate vs seg1's 91.3.
2. **Track 2 (gated):** TSDF density section in the bundle + renderer
   unfold (9.1c raymarch consumer), taken only if Track 1 plateaus
   above ~70 MAE — the field-carrier architecture the book demands.
3. **Capture density becomes a named variable** in the generator
   contract (frames-per-meter floor), after Doom's honest refusal.
4. Tasks: 10.9 updated with this order; ledger 8.83.

## The falsifier

Track 1 bundle holdout MAE ≥20% below seg1 (≤73) at p95 ≤ 16.7 ms →
boxes suffice, carrier deferred. Plateau >70 → extraction is the wall;
Track 2 (field carrier) becomes the priority and boxes are recorded
as the measured ceiling of part-based projection.

## Executive overview

The field is converged and good (38.5); every projection of it into
parts loses half its fidelity (91.3 best). Carmack: ship the cheap
projection, measure it, stop polishing. Hiley: the projection *is* the
loss — carry the field. Synthesis: run the cheap projection first
under the existing gate; its plateau (or success) decides whether the
expensive, book-faithful carrier is necessary. Both agreed capture
density is the unpriced variable underneath everything. Order of
work: box panels → gate → (carrier | capture densification) by verdict.
