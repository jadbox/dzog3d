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
- **Pavilion ECRS fit** (film-run frame 2): measured family, fitted appearance.
  Captures `out/393_pavilion_ecrs_compare.png`, `out/393_pavilion_ecrs_walk.mp4`,
  `out/pavilion/pavilion_fitted.png`, seed `out/pavilion/fitted.txt`. The 392
  hand-fit preview is superseded; it was a guess, not a gate.
- **Side-view lift:** `out/394_side_lift.mp4`, `out/394_side_lift_compare.png`,
  `out/lift/report.txt`, `out/lift/corpus-ecrs.txt`; no texture sampling.
- **Courtyard hold-out:** `out/395_pavilion_courtyard_compare.png` (meeting
  room, glazing, maple, grasses; `Hypothesized`).
- **Evidence available:** `film-run.mp4` (1920×1080 HEVC, 24.7 s, 741 frames);
  SfM registered **32/32** frames in both **2–10 s** and **10–18 s** windows
  (ledger `../implicatemodel/docs/ledgers/2026-11-09-filmrun-feasibility.md`).
- **Renderer:** one support, one provenance, one clock; `demo3d` p95 **15.02 ms**
  at 0.75; headless reference warm **1.2 s**. Window compile fixed
  (`new_reference`, no diagnostic module).
- **Micro-form worktree** `439f469` is a capability, not merged.

## ECRS ladder

### E0 — Evidence ingest (first) — **done 2026-11-21**
COLMAP (CUDA) on `film-run.mp4` **2.0–18.0 s at 4 fps**: **64/64** frames
registered, **19,854** points, **111,415** observations, median reprojection
**0.466 px**, p95 **1.77 px**. Gauge **0.8369 m/unit** (camera height 1.6 m);
camera **96.19° h / 64.16° v**; **32 fit / 32 hold-out** frames.
Evidence record `crates/dzog-generators/evidence/film-run-ecrs.json` (341 KB:
family, relations, 4,855 structural points, 64 poses, observed albedos);
loader `ecrs::evidence()`; test `evidence_loads_and_names_provenance`.
**Gate:** passed. A known point reprojects inside the 0.466 px residual.
**Falsifier:** not triggered.

### E1 — Relation graph — **done**
Support: ground plane (2,196 fit-only near points). Repetition: four resolved
columns at x=-1.40 (fit), +1.43/-1.29 and the 12.87 pair (hold-out). Symmetry:
left/right rows at **±1.4 m**. Aperture: the covered walk ends at **z≈13.2**.
Observed albedo: wall **147/130/117**, post **138/130/124**, path **206/196/191**
(sRGB; roof points are sky-contaminated → `Unknown`).
**Bay pitch is `Unknown`**: only four columns resolved and the near bays were
never reconstructed; the 2.7 m visual pitch is labelled `Hypothesized`.
No named-object registry. The single global wall plane is **rejected** by
hold-out (0.416 m); the facades are angled/segmented.

### E2 — Parametric family — **done**
`ecrs::Family::measured()` reads: post_half_span **1.45±0.12**, radius
**0.30±0.05**, wall_offset **1.90±0.15**, wall/roof height **3.12±0.10**, path
**2.60±0.20**, bench **0.45±0.06**, camera **1.60±0.03 m**, fov **64.16°**,
yaw **5.5±0.5°**, pitch **-0.3±0.5°**. Entrance half-span **2.0 m** is
`Inferred`; near post z is `Hypothesized`; bay pitch is `Unknown`.
`Family::bounds` is built from these uncertainties, so the proposer cannot
leave the evidence. No hand-set post radius or wall height remains.

### E3 — Fit on 2–10 s — **done**
Analysis-by-synthesis with the one renderer. The self-tuner ran **49**
evaluations at **41.2/s** (**24 ms** each) at 480×270. Relation-class IoU
**0.0358 → 0.0617**; RGB residual **0.4852 → 0.4067**. Fitted: fov **62.66°**,
yaw **5.125°**, pitch **-0.425°**, height **1.72 m**, span **1.488 m**, wall
**1.863 m**, roof **3.095 m**, path **2.750 m**, exposure **0.808**, siding/
post/path gains **1.394 / 1.394 / 1.469** (all inside the evidence bounds).
Still `out/pavilion/pavilion_fitted.png`; walk `out/393_pavilion_ecrs_walk.mp4`;
seed `out/pavilion/fitted.txt`; short walk from the fitted camera. **Caveat:** class IoU is low because the
renderer's materials are not the photograph; the residual is dominated by
appearance, not geometry. Reported, not hidden.

### E4 — Held-out 10–18 s — **done, with one rejected sub-family**
Walk family: ground hold-out median **0.056 m**, p90 **0.197 m** (n 725);
posts max x error **0.160 m**, radius **0.040 m** → pass. Roof: **`Unknown`**
(no hold-out underside points; cannot test). Single global wall plane:
**rejected** (fit x=**1.86**, hold-out median **0.416 m**) — the facades are
angled/segmented. Second family: right facade **x = -0.043 z + 2.003**,
hold-out median **0.146 m**, p90 **0.277 m** (n 155) → pass; left facade
**`Unknown`** (only two fit bins). No per-frame tuning. The rejected wall family
was not hand-tuned; the buildings are separate `Hypothesized` structures.
**Visual hold-out** (`out/395_pavilion_courtyard_compare.png`, pose
`frame_0032.png`, 10.0 s): the walk surfaces (wall, posts, benches, path) and a
left **courtyard/meeting-room** are present. The courtyard facade, glazing,
maple and grasses are `Hypothesized` content built from the held-out frame;
they are not part of the measured walk family. The remaining difference is
stylization, not missing geometry.

### E5 — Interactive generator tuning (automatic) — **done**
`pavilion::tune` is the generator-internal loop: coordinate descent over the
evidence-bounded vector, preview render at 480×270, relation/photo residual,
accept/reject, repeat. No GUI, no sliders.
**Gate:** **41.2 evaluations/s** (≥5), **24 ms** per candidate (≤200), residual
falls every pass, seed `out/pavilion/fitted.txt`, walk rendered from the fitted
parameters. The 10–18 s gate still decides. **Falsifier:** not triggered.

### E6 — Generalize — **done for the permitted evidence**
- **Second family (facade): done.** Right facade linear relation passes
  hold-out (0.146 m median); left facade and roof are `Unknown`. Same loop,
  different relation; no per-image constant.
- **First 2D lift slice: done for a photograph.** Frame 2 + the SfM evidence
  lifts to the 3D pavilion and survives a 10.5 m forward walk
  (`out/393_pavilion_ecrs_walk.mp4`) without a sprite cut or a bitmap surface.
- **Side-view 2D lift: done on a permitted synthetic frame.**
  `crates/dzog-generators/src/lift.rs` infers colour regions (19), support and a
  depth order, then lifts each region along its view rays to a frustum-scaled
  slab. No sprite, tile, texture atlas or per-game branch.
  - source projection **0.000 px** (front face round-trips every bbox),
  - edge recall **0.607** vs flat-plane **0.377**,
  - analytic parallax **24.40 px** vs plane **0.00 px**,
  - **ungraded presentation** parallax **23.50 px** vs plane **0.00 px**,
  - marked debug parallax **23.50 px** vs plane **0.00 px**,
  - 48-frame free-roam clip `out/394_side_lift.mp4`, compare
    `out/394_side_lift_compare.png`.
  The frame is `crates/dzog-generators/evidence/side-view-frame.png`; it is
  synthetic, so no game asset was sampled.
- **`CORPUS-1` on ECRS: run.** `out/lift/corpus-ecrs.txt`:
  - film-run pavilion: **PASS** (ground p90 0.197 m, posts 0.160 m, right
    facade 0.146 m),
  - synthetic side-view: **PASS** (projection 0.000 px, parallax 24.4 vs 0.0),
  - walkway / autumn / bridge / Freedoom: **Unknown**, single images with no
    multi-view evidence,
  - 2D breakout: **Unknown**, packed texture atlas with no permitted evidence
    frame.
  Coverage: **2 evidence-constrained families pass; 5 single-view/packed
  families remain Unknown**. The inherited single-view baselines (walkway
  0.2367, autumn 0.3239, bridge 0.3544, Freedoom 0.2185, 2D breakout 1/49) are
  not ECRS results.
**Gate:** one side-view 2D frame lifts to a 3D scene that beats the flat-plane
baseline and survives free-roam, with no extracted sprite and no per-game
branch. **Passed** on the permitted synthetic frame. Real game frames remain
`Unknown` because no texture-free evidence bundle exists.

## Interactive generator tuning — feasibility summary

- **Yes for preview-scale self-tuning.** The renderer is fast enough at
  480×270; the bottleneck is scene re-observation, not the pixels.
- **Two loops:** an inner proposer→render→residual loop (5–15 candidates/s) and
  an outer full multi-view fit. The generator tunes itself; no GUI.
- **Fast path:** prepared field + dirty-section updates; only the changed
  parameters rebuild; a preview proxy during search.
- **Evidence constraints:** each parameter has a measured range/confidence; a
  proposer may not leave it. Values without evidence are `Unknown` and fixed.
- **Video:** search on a 2–10 s window; fit a few keyframes; hold out 10–18 s.
- **Not a neural free-form generator.** The family is explicit and lawful; the
  interaction is analysis-by-synthesis, not a learned scene generator.

## Standing falsifiers

1. A parameter without evidence → ECRS failed for that part.
2. The 2–10 s fit does not reproject 10–18 s within bounded error → reject the
   family; no hand tuning.
3. Multiple families fit equally well → depth underdetermined; report `Unknown`.
4. A 2D frame requires sprite extraction or per-game branches → not the theory.
5. The interactive loop cannot re-render a parameter edit in ≤200 ms at
   preview resolution → use a proxy or reduce scope.

## Evidence required from the user

These are not unfinished code paths. The ECRS loop cannot produce a number
without the evidence, and inventing one is the failure mode the method exists
to prevent.

1. **Real game 2D frame.** The corpus bundles (`smb3_layers`,
   `pacman_general`) hold texture atlases. Either provide a clean texture-free
   side-view frame, or grant permission to read a display frame **as evidence
   only** (region/support/occlusion inference; never sampled as a surface).
   Then rerun `lift::run_corpus`.
2. **Multi-view evidence for walkway / autumn / bridge / Freedoom.** Each is
   currently one image. ECRS needs a short moving-camera window or an SfM
   export; without it those families stay `Unknown`.
3. Keep the film-run evidence record, frame 2, and the side-view frame
   committed; do not regenerate them per run.
