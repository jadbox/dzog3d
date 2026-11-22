# Tasks — Evidence-Constrained Relational Synthesis (ECRS)

**Active plan, 2026-11-21.** The pre-ECRS history is archived at
[`docs/archive/tasks-2026-11-21-pre-ecrs.md`](docs/archive/tasks-2026-11-21-pre-ecrs.md).
The generator is now an **inverse projection**: multi-view evidence → relation
graph → small measured family → analysis-by-synthesis → held-out view.

Read first: [`docs/whitepaper.md`](docs/whitepaper.md),
[`docs/brainstorming/2026-11-21-evidence-constrained-generator.md`](docs/brainstorming/2026-11-21-evidence-constrained-generator.md),
[`docs/brainstorming/2026-11-21-generator-v2-implicate-lift.md`](docs/brainstorming/2026-11-21-generator-v2-implicate-lift.md),
[`AGENTS.md`](AGENTS.md).

## Baseline (measured, inherited)

- **`CAL-WALK` accepted** as a family calibration: total **0.2367**, hf
  **19.8 / 111.0 / 53.6 / 78.7**; red judged by the region-aware cage mask
  (**93.2** fitted vs **78.3** target); ceiling is a support-resolution limit.
  No further corridor constants.
- **Pavilion preview** (film-run frame 2): hand-fit. Tan lap half-walls, thick
  pale posts, sign beam, bulbs, park edge, bright opening. Captures
  `out/392_pavilion_compare.png`, `out/392_pavilion_walk.mp4`. **Preview only,
  not a gate.**
- **Evidence available:** `film-run.mp4` (1920×1080 HEVC, 24.7 s, 741 frames);
  SfM registered **32/32** frames in both **2–10 s** and **10–18 s** windows
  (ledger `../implicatemodel/docs/ledgers/2026-11-09-filmrun-feasibility.md`).
- **Renderer:** one support, one provenance, one clock; `demo3d` p95 **15.02 ms**
  at 0.75; headless reference warm **1.2 s**. Window compile fixed
  (`new_reference`, no diagnostic module).
- **Micro-form worktree** `439f469` is a capability, not merged.

## ECRS ladder

### E0 — Evidence ingest (first)
Export the film-run SfM record: camera poses for the 2–10 s window, sparse
points, and plane hypotheses; include the 10–18 s window as hold-out.
**Gate:** poses and points load into the generator; a known point reprojects
within the SfM residual; units/scale recorded.
**Falsifier:** no usable pose/point export → the theory cannot start; do not
fall back to hand-fitting.

### E1 — Relation graph
From E0 + `propose_regions`: support (ground/walls/roof/posts), repetition
(bay pitch, board pitch, bench pitch), apertures (open above half-wall, far
opening), symmetry, observed albedo/chroma. Every relation has confidence and
provenance.
**Gate:** the pavilion graph names the measured bay pitch and post positions;
no named-object registry; an ambiguity is labelled `Unknown`.

### E2 — Parametric family
Small measured knobs: bay pitch, post radius, half-wall height, roof height,
span, bench pitch, camera class/pose. Each knob has an evidence source or an
explicit uncertainty bound; no hand constants.
**Gate:** every parameter is measured, bounded, or `Unknown`. The family renders
from measured values alone.

### E3 — Fit on 2–10 s
Analysis-by-synthesis with the one renderer as forward model. Robust loss:
SfM point/plane reprojection, mask/edge agreement, depth/normal consistency,
observed albedo. Coarse-to-fine; keep a parameter posterior.
**Gate:** fit converges; the residual is reported per relation; a still and a
short orbit are saved.

### E4 — Held-out 10–18 s
Render the fitted scene from the held-out SfM poses. **Gate:** bounded
reprojection and mask/edge error; no per-frame tuning. If it fails, reject the
family; do not hand-tune.

### E5 — Interactive tuning loop
A live window: reference frame/video on the left, generated preview on the
right, parameter sliders and a residual overlay. Human supplies the family and
the relational prior; the machine fits the measured knobs. See the interactive
section in the ECRS note.
**Gate:** preview at **480×270 ≥ 15 fps**; a parameter edit re-renders in
**≤ 200 ms**; "fit camera" and "fit family" buttons converge in seconds to
minutes; every slider is evidence-bounded.
**Falsifier:** a parameter edit requiring full re-observation (>200 ms) → the
live loop is not interactive; use a preview proxy or reduce the update scope.

### E6 — Generalize
Repeat E1–E4 on a second family (autumn path, bridge, Freedoom room). Then the
GEN-V2 2D lift (relations, not sprites) and `CORPUS-1`.
**Gate:** no per-image constants; the bridge girder is a beam; one 2D frame
lifts to a 3D scene that survives free-roam.

## Interactive fitting — feasibility summary

- **Yes for preview-scale tuning.** The renderer is fast enough at 480×270;
  the bottleneck is scene re-observation, not the pixels.
- **Two loops:** a live parametric preview (5–30 fps) and an offline
  multi-view fit (seconds–minutes). The human chooses the family/relations;
  the optimizer fits the measured knobs.
- **Fast path:** prepared field + dirty-section updates; only the changed
  parameters rebuild; proxy quality during drag, full render on release.
- **Evidence-bounded sliders:** each parameter has a measured range/confidence;
  values without evidence are greyed `Unknown`.
- **Video:** scrub a 2–10 s window; fit a few keyframes; hold out 10–18 s.
- **Not a neural free-form generator.** The family is explicit and lawful; the
  interaction makes analysis-by-synthesis usable.

## Standing falsifiers

1. A parameter without evidence → ECRS failed for that part.
2. The 2–10 s fit does not reproject 10–18 s within bounded error → reject the
   family; no hand tuning.
3. Multiple families fit equally well → depth underdetermined; report `Unknown`.
4. A 2D frame requires sprite extraction or per-game branches → not the theory.
5. The interactive loop cannot re-render a parameter edit in ≤200 ms at
   preview resolution → use a proxy or reduce scope.

## Open

- Wire the SfM export into the generator (E0).
- Define the robust multi-view loss normalization (no magic weights).
- Choose the preview resolution/quality split.
- Locate the SfM bundle or re-run the existing `rheob sfm` on the 2–10 s window.
