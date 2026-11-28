# Tasks — finish the field seam, then the shader clock

> **Read before working:** [`AGENTS.md`](../AGENTS.md) · [`docs/whitepaper.md`](whitepaper.md)
> (§3.3.2 the region-integral law) · [`docs/brainstorming.md`](brainstorming.md).
>
> History: the region-integral ladder is archived at
> [`docs/archive/tasks-2026-11-26-region-integral.md`](docs/archive/tasks-2026-11-26-region-integral.md).
> This file is the **last 5 % + the startup**, nothing speculative.

## Contract (unchanged)

Progress is a vector beside its control. Visual review is artifact inspection
only (and the reviewer's eyes are coarse — trust data for precision). A metric a
control can match is a dead metric. Deferred, measured limits go in
[`docs/accepted-limits.md`](accepted-limits.md); losers in
[`docs/ledgers/progress.md`](ledgers/progress.md).

> One undivided pre-space, one generative pair, many lawful projections. One
> frame, one Field–Region Complex, one active set, one provenance channel, one
> clock. Geometry and light are dual explicate faces: a surface is a
> distinction, a field is its flux, a camera is an observer idempotent. Form,
> not magnitude. Memory on the one support, not per-object timers. Composition
> by relation, not per-game branches. Identity is provenance, not type.
> Observed never upgrades; inference is labelled.

## Closed (do not redo)

```text
Wall shimmer (95 %)   — concrete_surface's unfaded sub-pixel grain/pits/crack.
                        detail_fade(foot*rate) + mean. Settled walls 48.8 -> 1.0;
                        demo3d fixture parity 0 px; committed dd92e8c.
Region-integral law   — measured (SSAA 51.2 -> 13.2); whitepaper §3.3.2.
Instrument            — scripts/shimmer_phase.py; the --poses warmup settles only
                        pose 0, so settle-per-phase is the only true probe.
Startup attribution    — 3 min = cold compile after each shader edit; driver caches
                        across runs (warm 12.7 s). Big-shading pipelines `deferred`
                        and `deferred secondary` each compile the whole `shade`.
Q2 light colour        — generated sources were white; the footage's mid-luma chroma
                        is now measured (rheo_ingest::illuminant) and every source
                        carries it. Seed fit 48.15 -> 39.49 MAE, 0.303 -> 0.320
                        SSIM; holdout 69.65 -> 66.80. Whitepaper §6b.
Q2 body reflectance    — fitted cylinders carried an invented beige 0.45; they now
                        take the space's median fitted albedo, re-applied after
                        exposure. 39.49 -> 35.03 MAE, 0.320 -> 0.340 SSIM; white
                        control with 0.45 props 48.15. Whitepaper §6b.
Q2 cover               — the box was open to a sky the footage never showed; a lit
                        ceiling is read from the upper field under a lobe-free sky.
                        35.03 -> 34.23 MAE, 0.340 -> 0.353 SSIM (calibrated);
                        31.79 at the seed's own exposure. Whitepaper §6b.
```

---

## Task 1 — Finish the GI field seam (the residual rectangle)

**Measured target (do not guess).** The remaining flash is the GI field display:
`field0` drops max frame-diff **13.43 → 1.56** on the seam segment. But
`RHEO_GI_DEBUG` shows the field is **settled** (`table_len 112` stable,
`any_dirty false`), so it is a **static sampling seam**, not convergence.
chart-GI / GI-support / aperture / shadow / bloom change nothing.

| # | task | gate |
|---|---|---|
| 1.1 | **Instrument the sample.** Render `gi_at(q)` (and `q`, and the per-cell `gi_probe` fine/coarse choice) as colour at the glitch frames; name the exact cell/brick where the value steps | the step is localized to one cell transition on one frame; the diagnostic is a script, not an eye |
| 1.2 | **Fix the named seam by redefining the field's boundary — in the field, not a per-pixel offset.** The GI at a surface is its incident free-side flux; today that is a point offset `q = p + n·cell·1.5`, which steps at a floor-wall corner (the two normals sample different points). Move the boundary condition into the field: a **solid cell on the boundary carries the mean of its free neighbours' radiance** (its incident flux), so a surface sample is a *position* (not a normal) and is continuous across the corner. Then sample near the surface (≤ 0.5 cell). | `gi_cascade.wgsl` solid-cell branch; `gi_at_surface` | **DONE 2026-11-26: implemented, measured 13.43 → 11.96 (+5 % luma), reverted.** The boundary condition **cannot** unify the corner (the floor and wall are genuinely different surroundings there); the residual is the corner **edge** itself, accepted-limit with falsifier `docs/accepted-limits.md` |
| 1.3 | **The last 5 % is a field brick/cell step, not edge aliasing — confirmed by the SSAA control.** The floor-wall corner was the hypothesis; SSAA 1/2/3 leaves the seam at **13.43 / 13.41 / 13.81** (unchanged), so it is *not* spatial aliasing (a screen supersample cannot smooth a world-space field discontinuity). The field is settled, so the camera is crossing a **step in the sampled field at a brick/cell boundary** — the fine↔coarse transition (fine 0.24 m, coarse 0.96 m) where a resident brick meets a coarse-fallback neighbour. Fix: blend fine→coarse continuously across the brick boundary in `gi_probe`/`gi_global_at` (a cell-scale transition), which SSAA-level errors cannot hide | `room.wgsl gi_probe`/`gi_global_at` | seam frame-diff **→ `field0` level (~1.5)**; SSAA-invariant (the step is world-space); demo3d fixture 0 px |
| 1.3 | **Prove it on a fair clip.** `out/437_ow_walk_smooth.mp4` (synthetic 0.03 m/step walk, not the jumpy raw cameras) | per-band second-diff SMOOTH; clip is evidence of the gate |

Falsifier: if the step survives the fine↔coarse blend, it is the 1.5-cell
offset — measure and document which.

## Task 2 — The shader clock (3-minute startup)

Cold compile is paid once per shader edit (283–412 s). The lever is the V2.0
modular split: `fs_deferred` inlines the whole `shade` graph; make it resolve a
small context instead. Keep the clock on every step.

| # | task | gate |
|---|---|---|
| 2.1 | **Baseline the cold clock.** Time `demo3d` cold (touch shader) with `DZOG_PIPELINE_TIME`; record the two big pipelines' cold cost | numbers in `docs/ledgers/timing.tsv` beside the warm 102/165 ms |
| 2.2 | **Split `shade` into resolve-only `fs_deferred`** (a compute prepass writes the shade context; the fragment reads it). Keep behavior identical | fixture parity 0 px; warm p95 ≤ baseline |
| 2.3 | **Re-measure cold.** Target ≥10× cut on the per-edit compile | cold compile measured, the 3 min reported against the new number |

Risk: this touches the hot path. Land 2.2 only with fixture 0 px and p95 green.

## Task 3 — General synth footprint audit (uniformity)

`concrete_surface` is fixed; `corrugated_surface` (ridge fine-rib, q·13, q·31,
panel seams) and the other `synth_material_color` patterns carry the same
unfaded sub-pixel octaves.

| # | task | gate |
|---|---|---|
| 3.1 | Fade each unfaded octave/line in `corrugated_surface` by `detail_fade(foot*rate)` | **DONE 2026-11-26: applied** (streak q·4, fine-rib q·4, grain q·13/31, seams 9-10 mm, bevel, scuff). Fixture parity **0 px** (no corrugated scene exercised yet, so a no-op now, correct for games that use it); OW walls still **1.0**; smoke prov 0 / thin-wall gates true / breakout p95 5.24 ms |
| 3.2 | Sweep `tech_panel`, `stone_block`, plank (`kind 0`), board (`kind 8`) the same way | fixture 0 px; each pattern's seam ≤ 2 |

## Task 4 — Panel lightmaps (baked light where the footage has it)

**Status 2026-11-26.** The observed-radiance face is implemented: the page's
alpha names the face (A=1 radiance, A=0 reflectance), `shade` draws a radiance
face unlit, the exposure calibration scales only reflectance pages, and the bake
sets A=255 for the full radiance (`high_pass_radius 0`). Q2 fit 34.23/0.353 ->
**32.96/0.365**, fixture 0 px, floor ratio spread 4.7 -> 3.27. The residual is
the footage's per-pose exposure (2.23x), not the scene. The walls are still
procedural (only the floor is paged).


**Measured limit (do not guess).** On the Q2 seed the same panel needs a
different brightness at every pose: floor source/render ratio **0.46–2.15**,
walls **0.62–1.75**, ceiling **0.46–1.80** over the 25 fit poses. One flat albedo
per panel is one mean and cannot hold a baked gradient that changes with the
view. Exposure, albedo scale, pages, light colour, body colour and light height
are all measured; this is the remaining structural gap.

| # | task | gate |
|---|---|---|
| 4.0 | **REFUTED 2026-11-26.** Split each panel into a coarse `n x n` reflectance field and fit each cell. 3x3 measured **44.27 / 0.299** against 34.23 / 0.353; albedo saturates on over-corrected cells. The room-centre light scale tried to protect the grid is also refused (fit +0.6, holdout +3.2) | measured loser; a spatial albedo cannot carry a view-dependent light |
| 4.1 | Bake a per-panel **lightmap** from the fit frames (the page projector already has the pose and the panel mask); emit it as a lightmap section | floor per-pose ratio spread max/min <= 1.3 (from 4.7) |
| 4.2 | Render `albedo x lightmap`, with the face marked observed-light so the sky is not added twice | fit MAE < 25; no per-pose sign flips |
| 4.3 | **DONE (floor).** The floor's radiance page; fit 32.96/0.365, floor ratio 3.27. The high-pass-as-radiance variant (32.65) is a category error, refused | the face law holds; fixture 0 px |
| 4.4 | **DONE.** All five panels carry the full-radiance page: fit **33.23 / 0.376**, holdout **60.19 / 0.356** | fit not worse than 32.96: +0.27 MAE, +0.011 SSIM; holdout -0.9 MAE |
| 4.6 | **REFUSED 2026-11-26.** The per-panel face was implemented (the baker's `--reflectance`). The floor reflectance + walls radiance measured fit 31.64 / 0.362 per-pose and a floor spread **3.24** against the all-radiance **31.26 / 0.367** and **2.38** | the static specular is not the RTX reflection; the radiance face is the better static pair |
| 4.7 | **NEW (only if the 1.3 gate must be met).** A view-dependent radiance layer: per-pose or per-cluster pages for the reflective floor, with the face chosen by the measured cross-pose consistency | floor spread <= 1.3 without the global fit regressing |
| 4.5 | **DONE (camera face).** The player accepts a per-pose `exposure`; `seed_score --per-pose-exposure` fits it from the whole frame. Q2 fit 33.23/0.376 -> **31.26/0.367**; floor spread 3.27 -> **2.38** (p95/p5 1.58) | the capture's exposure removed from the metric; the gate 1.3 still open on within-frame error |

The engine already carries the right law: `L_out = L_base + L_field_dynamic`
(whitepaper §3.3). A page is the observed *radiance* (base), the dynamic field
is the delta; the current seed has no lightmap page, so its base is a flat albedo
that the direct lights must re-create. Do not revive the old "page x lightmap"
composite — that double-counted the light (V1 lost 10 MAE).

## Task 5 — Register the footage's second half (the game objects)

**Status 2026-11-26.** The model on disk was a 2-image/35-point stub; the
evidence (50 cameras, 3448 points) was written back as a valid COLMAP model
(`scripts/evidence_colmap.py`): `model_analyzer` reports **50 images / 3448
points / mean reproj 0.487 px**, and a round trip recovers the cameras exactly.
Exhaustive matching (3160 pairs) and three register/triangulate passes recovered
**72 of 80** poses (only frames 50–57 missing). The 72-frame *seed* is rejected:
its triangulated far points inflated the room to 218 x 122 x 224 m even after a
4-diagonal support bound (then 24 x 42 x 11.5 m). The **60-frame** model (the
original 3448 points) is the usable one: old-pose gate **33.73 / 0.324 fit,
58.26 / 0.327 holdout** (canonical 34.23 / 0.353, 61.10 / 0.357), with one
observed body lifted (entity #4, 4 samples; a body now needs >=2 registered
floor hits).

| # | task | gate |
|---|---|---|
| 5.1 | **DONE.** Write the evidence back to a COLMAP model (every keypoint, tracks, duplicate claims resolved) | `model_analyzer`: 50 images / 3448 points; round-trip cameras identical |
| 5.2 | **PARTIAL.** Match all 80, register + triangulate. 72/80 registered; 8 frames (50-57) have 0-2 2D-3D matches | registered = 80; the seed's room stays plausible |
| 5.3 | **PARTIAL.** Re-run discovery and lift. 1 body lifts (>=2 samples); the other five have <2 floor hits or a refused ray | >=1 body rendered from its observed track; its mask overlaps the discovery silhouette |
| 5.4 | **DONE (refuted as stated).** A post-hoc <1 degree parallax filter removes **0 of 5628** points (p1 1.70 deg; far points 2.8 deg median). Replaced by triangulation strictness: 1 px reprojection + 4 deg minimum angle -> 3444 points / 0.289 px; the loose 5261-point model and its 12 extra poses do not survive | strict model keeps the support; the 72-frame seed is refused |
| 5.5 | **OPEN.** The registered scale shifts 1.06 -> 1.21 (60 frames) -> 0.866 or 0.499 under a flipped vertical sign. The observer-height gauge is doing its job, but the estimate is not stable across frame subsets | scale stable within 5 % under a frame subset; SSIM not worse than 0.353 |
| 5.6 | **DONE via a fresh mapper.** `colmap mapper` over all 80 frames reconstructs **79/80** (only frame 52, textureless, missing), 6196 points, 0.768 px; frames 50-57 are anchors. The mapper seed scores worse on the original poses (fit 37.20, holdout 76.39) because it is a new gauge, so it is the pose set, not the level seed | 79/80 registered; full-coverage lift re-run |

## Task 6 — Infer the vertical convention from the footage

**Measured 2026-11-26.** Projection proves COLMAP y-down (0.29 px vs 182 px).
The footage rule (dark-high field = world up when the low-high contrast > 0.10)
was implemented and tested: Q2 0.28 decisive -> flip; OW 0.02 ambiguous -> keep.
The flip improved Q2's fit (34.23/0.353 -> 33.47/0.365) and its band error, but
worsened the canonical holdout (61.10 -> 63.84) and the strict seed's holdout
(53.59 -> 59.16), and moved the gauge (1.058 -> 0.866). A forced flip collapsed
OW (55.22 -> 78.14). The code was reverted; the measurements stand.

| # | task | gate |
|---|---|---|
| 6.1 | **DONE.** Measure the vertical field and test the footage-chosen sign on Q2 and OW | the sign choice and its scores are recorded above |
| 6.2 | **OPEN, blocked on the floor fit.** Measured three sign-independent gauges: support scale (Q2 1.91/46.7 % holdout, 3.92/27.1 %; gate 5 %), plane perpendicular distance (Q2 0.654; OW 0.17-4.49), per-camera plane height (Q2 0.486 -> 1.76 m room, implausible). The fitted Q2 floor plane is tilted (~30 deg: normal y 0.863), so "height above the floor" is ambiguous | a horizontal-constrained floor fit (normal = physical up) |
| 6.2a | **REFUSED 2026-11-26.** The constrained fit (normal = physical up) shows Q2's one fitted horizontal plane (support 1032) is **above** the observers — the ceiling. A support-density peak locks onto the walls (49 x 20 x 82 m room); the support-scale holdout is 27-47 %. Q2's floor is not observed; the scale is the 1.6 m prior on a sparse support (~30 %) | the 2 % stability gate fails for a data reason |
| 6.2b | **PARTIAL.** `scripts/floor_photo.py` projects the box's wall-base perimeter and scores the luma step. **Sign invariance: PASS** (physical 0.640, flipped 0.640). **5 % gate: FAIL** — the score is multi-peaked (scales 0.640-0.924 vs the baseline 1.058) | the floor position is not unique from the wall-base step |
| 6.2c | **REFUSED 2026-11-26.** The bright-mask upper boundary is the lit walls, not the floor base (best floor -0.24 units, no peak, monotone toward the camera). The scale band is **0.6-1.1 m/unit** (photometric 0.64-0.92, baseline 1.058); a 5 % decision is not available from luma | stated band accepted; the lightmap is scale-relative |
| 6.2d | **NEW (if the level needs an absolute scale).** Use a capture cue with a known physical size (a door, a weapon model, a texture pitch) to anchor the scale; otherwise keep the band | scale within 5 % or a justified prior |
| 6.3 | **OPEN.** Re-run the strict/registered seeds under the decoupled gauge and pick the canonical | best fit and holdout both better than 34.23 / 61.10 |

## Task 4 — Panel lightmaps (baked light where the footage has it)

**Status 2026-11-26.** The observed-radiance face is implemented: the page's
alpha names the face (A=1 radiance, A=0 reflectance), `shade` draws a radiance
face unlit, the exposure calibration scales only reflectance pages, and the bake
sets A=255 for the full radiance (`high_pass_radius 0`). Q2 fit 34.23/0.353 ->
**32.96/0.365**, fixture 0 px, floor ratio spread 4.7 -> 3.27. The residual is
the footage's per-pose exposure (2.23x), not the scene. The walls are still
procedural (only the floor is paged).


**Measured limit (do not guess).** On the Q2 seed the same panel needs a
different brightness at every pose: floor source/render ratio **0.46–2.15**,
walls **0.62–1.75**, ceiling **0.46–1.80** over the 25 fit poses. One flat albedo
per panel is one mean and cannot hold a baked gradient that changes with the
view. Exposure, albedo scale, pages, light colour, body colour and light height
are all measured; this is the remaining structural gap.

| # | task | gate |
|---|---|---|
| 4.0 | **REFUTED 2026-11-26.** Split each panel into a coarse `n x n` reflectance field and fit each cell. 3x3 measured **44.27 / 0.299** against 34.23 / 0.353; albedo saturates on over-corrected cells. The room-centre light scale tried to protect the grid is also refused (fit +0.6, holdout +3.2) | measured loser; a spatial albedo cannot carry a view-dependent light |
| 4.1 | Bake a per-panel **lightmap** from the fit frames (the page projector already has the pose and the panel mask); emit it as a lightmap section | floor per-pose ratio spread max/min <= 1.3 (from 4.7) |
| 4.2 | Render `albedo x lightmap`, with the face marked observed-light so the sky is not added twice | fit MAE < 25; no per-pose sign flips |
| 4.3 | **DONE (floor).** The floor's radiance page; fit 32.96/0.365, floor ratio 3.27. The high-pass-as-radiance variant (32.65) is a category error, refused | the face law holds; fixture 0 px |
| 4.4 | **DONE.** All five panels carry the full-radiance page: fit **33.23 / 0.376**, holdout **60.19 / 0.356** | fit not worse than 32.96: +0.27 MAE, +0.011 SSIM; holdout -0.9 MAE |
| 4.6 | **REFUSED 2026-11-26.** The per-panel face was implemented (the baker's `--reflectance`). The floor reflectance + walls radiance measured fit 31.64 / 0.362 per-pose and a floor spread **3.24** against the all-radiance **31.26 / 0.367** and **2.38** | the static specular is not the RTX reflection; the radiance face is the better static pair |
| 4.7 | **NEW (only if the 1.3 gate must be met).** A view-dependent radiance layer: per-pose or per-cluster pages for the reflective floor, with the face chosen by the measured cross-pose consistency | floor spread <= 1.3 without the global fit regressing |
| 4.5 | **DONE (camera face).** The player accepts a per-pose `exposure`; `seed_score --per-pose-exposure` fits it from the whole frame. Q2 fit 33.23/0.376 -> **31.26/0.367**; floor spread 3.27 -> **2.38** (p95/p5 1.58) | the capture's exposure removed from the metric; the gate 1.3 still open on within-frame error |

The engine already carries the right law: `L_out = L_base + L_field_dynamic`
(whitepaper §3.3). A page is the observed *radiance* (base), the dynamic field
is the delta; the current seed has no lightmap page, so its base is a flat albedo
that the direct lights must re-create. Do not revive the old "page x lightmap"
composite — that double-counted the light (V1 lost 10 MAE).

## Task 5 — Register the footage's second half (the game objects)

**Status 2026-11-26.** The model on disk was a 2-image/35-point stub; the
evidence (50 cameras, 3448 points) was written back as a valid COLMAP model
(`scripts/evidence_colmap.py`): `model_analyzer` reports **50 images / 3448
points / mean reproj 0.487 px**, and a round trip recovers the cameras exactly.
Exhaustive matching (3160 pairs) and three register/triangulate passes recovered
**72 of 80** poses (only frames 50–57 missing). The 72-frame *seed* is rejected:
its triangulated far points inflated the room to 218 x 122 x 224 m even after a
4-diagonal support bound (then 24 x 42 x 11.5 m). The **60-frame** model (the
original 3448 points) is the usable one: old-pose gate **33.73 / 0.324 fit,
58.26 / 0.327 holdout** (canonical 34.23 / 0.353, 61.10 / 0.357), with one
observed body lifted (entity #4, 4 samples; a body now needs >=2 registered
floor hits).

| # | task | gate |
|---|---|---|
| 5.1 | **DONE.** Write the evidence back to a COLMAP model (every keypoint, tracks, duplicate claims resolved) | `model_analyzer`: 50 images / 3448 points; round-trip cameras identical |
| 5.2 | **PARTIAL.** Match all 80, register + triangulate. 72/80 registered; 8 frames (50-57) have 0-2 2D-3D matches | registered = 80; the seed's room stays plausible |
| 5.3 | **PARTIAL.** Re-run discovery and lift. 1 body lifts (>=2 samples); the other five have <2 floor hits or a refused ray | >=1 body rendered from its observed track; its mask overlaps the discovery silhouette |
| 5.4 | **DONE (refuted as stated).** A post-hoc <1 degree parallax filter removes **0 of 5628** points (p1 1.70 deg; far points 2.8 deg median). Replaced by triangulation strictness: 1 px reprojection + 4 deg minimum angle -> 3444 points / 0.289 px; the loose 5261-point model and its 12 extra poses do not survive | strict model keeps the support; the 72-frame seed is refused |
| 5.5 | **OPEN.** The registered scale shifts 1.06 -> 1.21 (60 frames) -> 0.866 or 0.499 under a flipped vertical sign. The observer-height gauge is doing its job, but the estimate is not stable across frame subsets | scale stable within 5 % under a frame subset; SSIM not worse than 0.353 |
| 5.6 | **DONE via a fresh mapper.** `colmap mapper` over all 80 frames reconstructs **79/80** (only frame 52, textureless, missing), 6196 points, 0.768 px; frames 50-57 are anchors. The mapper seed scores worse on the original poses (fit 37.20, holdout 76.39) because it is a new gauge, so it is the pose set, not the level seed | 79/80 registered; full-coverage lift re-run |

## Task 6 — Infer the vertical convention from the footage

**Measured.** COLMAP's camera frame is y-down: projecting the evidence points
through the written model matches at **0.29 px** with y-down, **182 px** with
y-up. `observer_gravity` uses `R^T(0,+1,0)` (image-down) as up. Flipping the sign
improved Q2's fit (34.23/0.353 -> 33.47/0.365) but broke OW (55.22 -> 78.14) and
changed the gauge (Q2 scale 1.058 -> 0.866) and the lift (0 bodies). The sign is
not the law; the *observed* vertical field is.

| # | task | gate |
|---|---|---|
| 6.1 | Choose the up sign by the footage: the floor is the bright low field (the source's lower third, or the point support below the cameras), the ceiling the dark high field | the chosen sign matches the source's low/high luma on both Q2 and OW |
| 6.2 | Rebuild both seeds under the inferred sign and re-score; keep the gauge/scale as a separate measured quantity | Q2 and OW fit both improve; no seed's holdout regresses by more than 1 MAE |

The remaining body's crop is a wall edge, not a clear enemy/item. The footage's
six "creatures" are parallax texture patches; the engine must not invent a body
from them.

## Task 7 — Source bodies on a capture that has them

**Measured 2026-11-26.** The Q2 loop has no grounded bodies (1 body, 5 fragments
with 79/80 poses). The OW practice-range capture (250 frames, 250 poses) finds
5 creatures; the floor lift gives **2 bodies**: #0 (frames 242-247, 7.9 % area;
world r 1.5 m, h 3.9 m at 6.7 m) and #3 (frames 1-33, 0.2 %; r 0.17 m, h 0.42 m
at 2.9 m). The new camera-ride test (a screen-locked lift rides the camera,
ratio ~1) reads 0.0 for both. #3's crop is a hero-select emblem and that segment
has a static camera, so motion cannot separate it from a static body.

| # | task | gate |
|---|---|---|
| 7.1 | **DONE 2026-11-26.** The OW actor seed (2 capsules) scored **44.44 / 0.444** against **42.10 / 0.455** without them: the bodies are projections and cost fidelity | refused; the OW canonical stands |
| 7.2 | **DONE 2026-11-26.** `entity_appearance.py` + the translation witness: the hit samples' observers are static in both captures, so the floor lifts are projections, not bodies. #0 is a smooth bright projection (edge 1.0, 41 colours), #3 a hero-select UI emblem (edge 7.8, 91 colours) | the earlier body counts are corrected to 0; no animation |
| 7.4 | **DONE 2026-11-26.** The lift intersects the first room surface when the floor does not answer; the two Q2 pickups lift with 9/8 surface samples and camera span 0.49/0.77 m -> **2 bodies** | witness passes; sizes inflated by the support distance |
| 7.5 | **DONE 2026-11-26.** `prune_outlier_observers` (step > 50x median) drops the 5 q2_win outlier cameras; the room is 11.3 x 6.7 x 8.4 m (was 2.8 m) | the window scale/room is plausible |
| 7.9 | **DONE 2026-11-26.** Horizontal-constrained floor instrument (`rheo evaluate floor`): normal = image-up, offset fitted, boundary band and no-air-above rejected. Q2 -> unobserved-floor (percentile gauge stands); OW -> 82-point/1.1 % candidate, below the support gate | a floor must be observed away from the camera band |
| 7.29 | **DONE 2026-11-26.** Discovery keeps the Unknown tracks as candidates (ids 1000+); the lift + audit triage them. Grunt window: the Grunt is #1002 (upper body, VLM creature/robot, support=surface) or #1001 (full body, local plane, trajectory 16.5 px) -> projections, 0 bodies. The candidates expose the enemy the kind ladder dropped | next: the Grunt feet track / a larger baseline |
| 7.28 | **DONE 2026-11-26.** Grunt window 37-43 s: 36/36, 15,050 pts, step 0.90; VLM triage of the 3 candidates = wall / rocket launcher / cannon barrel (the player weapon), 0 bodies. The Grunt (VLM at 39 s) is occluded by the rocket launcher the player aims at it. The discovery tracks the weapon, not the soldier | next: the flow-cluster viewmodel mask in the discovery; the 18-24 s Ogre window |
| 7.95 | **DONE 2026-11-27.** Branch multiplicity and the world's connectivity are drawn and gated. The generator records a `portals` array (`from`, `to`, `kind` = chain/return/branch); `region_count = 2 + pick(4)` and `branch_count = 1 + pick(3)` per seed. `generate verify` computes the region graph: reachability (one component), **cycle rank E - V + C == loop portals exactly**, branching factor >= 3, and no positive-volume region overlap. Seeds 7/12/21/33/44 -> 5/4/5/6/3 regions, 7/7/7/7/5 portals, cycle rank 3/4/3/2/3 == loop portals, branching 4/5/4/3/4, interiors disjoint. Controls: the source's connectivity (same rooms, no portals) and the chain alone (loops removed) both **FAIL as required**. Plane relation 0.0351-0.0376, palette 0.0010-0.0536, composition 0.8400-0.9000; live support 0.0457/0.0000; novelty 0.2927/0.2775; Q2 control 0.1247/0.4915 rejects. Unit test asserts the identity over 24 seeds. `out/483`. 299 + 193 + 83 tests | next: gate the source's observed connectivity, not only isolation |\n| 7.94 | **DONE 2026-11-27.** Branching world: the first chain region opens a side door into a shortcut corridor that rejoins the return corridor, so the world is a complex with **two cycles** (region 1 lies on both). The return corridor's inner wall is split around the branch. Seeds 7/12/21/33/44: 5/4/5/6/3 regions, every region proportions 0.0000; scene relation 0.0337-0.0376, palette 0.0010-0.0536, composition 0.8333-0.9000; live support 0.0457/0.0000; novelty 0.2927/0.2775; Q2 control 0.1247/0.4915 rejects. `out/482`. 298 + 193 tests | next: branch multiplicity drawn per seed |
| 7.93 | **DONE 2026-11-27.** Per-pose fused-position residual (`rheo evaluate residual`): every surfel projected into the views that measured it. **408,811 / 410,159 surfels witnessed**; best-view depth residual median 0.0000 m (circular: the best view is the one that produced it), mean +0.2734 m, p90 |0.2165| m; **texel residual median 0.000 px, p90 12.795 px, sub-texel 76.9%**. The witness snap (the correction) was already measured neutral, so the edge loss is **not** a sub-texel alignment error for the majority; the 23% tail is corrected and still neutral | next: the edge metric itself |
| 7.92 | **NEGATIVE 2026-11-27.** Appearance-side edge attack: the observed source is carried as a full mip chain (level 0 = the source's own high frequency) and the band is chosen per destination pixel from the incidence (face-on = level 0, grazing = coarser). Holdout **18.91/0.191/0.417** median (17.92/0.212/0.448 mean) vs the committed 19.10/0.206/0.411: MAE -0.19 and SSIM +0.006, **edge IoU -0.015**. Reverted; the high-frequency carry sharpens but does not align the edge map, and the aliasing the font-size detail introduces is the residual | edge IoU rewards sharp aliasing; carrying the source's detail face-on is not enough when the fused position is off by a texel | 18.91/0.191/0.417 | `crates/dzog-play/src/play.rs` (reverted) | **NEGATIVE: not kept.** | `scripts/seed_score.py` | next: sub-texel alignment, not more detail |
| 7.91 | **DONE 2026-11-27.** The world's length is drawn from the seed: `region_count = 2 + pick(4)` further regions (3-6 total), each at its own scale, joined through corridors and closed by the return loop. Seeds 7/12/21/33/44 produce 5/4/5/6/3 regions; **every region of every world reads proportions 0.0000**. Scene gates relation 0.0321-0.0373, palette 0.0010-0.0536, composition 0.8140-0.8933. Live support (seed 33) 0.0296/0.0000; novelty 0.2927/0.2775; Q2 control 0.1024/0.4915 rejects. `out/481`. 298 + 193 tests | next: connect loops at both ends / 2-D branching |
| 7.90 | **DONE 2026-11-27.** Five independent looped worlds from one program (seeds 7/12/21/33/44): each has three regions and **every region's proportions read 0.0000**; scene gates relation 0.0321-0.0337, palette 0.0010-0.0536, composition 0.81; region scales differ per seed (magnitude, form invariant — seed 33 is unmirrored, others mirrored). Novelty per seed 0.2745-0.2931, median **0.2927 PASS**, inter-seed IQR **0.2775 PASS**, copy 0.0000. Q2 control 0.1247/0.4915 rejects. `out/480`. 298 + 193 tests | next: scale the loop count from the seed |
| 7.89 | **DONE 2026-11-27.** The chain closes into a loop: the junction corridor behind the main far wall opens on its +x side into a passage, the passage meets a return corridor running +z, and the last region opens its side into it with the same aperture width. The cycle main -> portals -> two regions -> return corridor -> main is closed by construction (axis-aligned joins, flat holonomy). Per-region proportions 0.0000 for all three; scene gate relation 0.0321, proportions 0.0000, palette 0.0043, composition 0.8140; live support 0.0457/0.0000; novelty 0.2927/0.2775; Q2 control 0.1247/0.4915 rejects. `out/479`. 298 + 193 tests | next: multiply loops / vary the loop's scale |
| 7.88 | **DONE 2026-11-27.** Three-region chain: main room + two regions joined through corridors whose aperture is the shared relation; each region is a **uniform** scale of the first (width, depth and ceiling height), so its form is exactly the source's (magnitude changes, form does not). Per-region invariants: region 0/1/2 proportions all **0.0000 PASS**; scene gate relation 0.0280, proportions 0.0000, palette 0.0051, composition 0.7778; live support 0.0457/0.0000; novelty 0.2925/0.3375; Q2 control 0.1247/0.4915 rejects. The union box rises to the tallest region; the main room closes at its own ceiling. `out/478`. 298 + 193 tests | next: a portal chain that loops, multiple chains |
| 7.87 | **DONE 2026-11-27.** Real footage through the whole pipeline: `film-run.mp4` (1080p) -> SfM **96/96 cameras, 20,410 points** -> dense **96 depth maps at 640x360, 6.2 min** -> seed (60 MB) -> engine holdout **72.47 / 0.337 / 0.174** median (3-view 75.10/0.339/0.145; proxy 78.51/0.293/0.151; fusion wins MAE/SSIM, edge just below the 3-view). Live film support: 302,723 surfels, cell 6.9 cm, 24 planes; `generate field` on it: **plane-relation 0.0886 PASS, proportions 0.0000 PASS, novelty 0.3996/0.1609 PASS**, copy 0.0000. `out/477` | the generator is not game-bound: real camera footage reconstructs and generates with no branch | 96/96; 72.47/0.337/0.174; gate 0.0886/0.0000; novelty 0.3996/0.1609 | `profiles/filmrun.json`, `out/477` | **PASS: the pipeline generalizes to real footage.** | `rheo ingest sfm/dense`, `seed_build`, `seed_score`, `generate field` | next: improve the film proxy (it is the weak face) |
| 7.86 | **DONE 2026-11-27.** Facet-bound clip bug fixed: the four half-planes were mapped with `edge % 2` instead of `edge / 2`, so the upper bounds clipped the wrong axis and the lintel became a full-width shelf. The bounded-facet test now asserts every clipped vertex lies inside its in-plane bounds. Corridor view is clean (`out/476`); the second region is visible through the portal. Gate 0.0457/0.0000; novelty 0.2940/0.2487; 298 + 193 tests | next: the film seed when dense completes |
| 7.85 | **PARTIAL 2026-11-27.** Groupoid gluing: a second region of a different size (1.05-1.40x) unfolds beyond the corridor through the shared portal wall; the light relation is carried into it; `regions` records both regions and the gates read region 0. Gate: plane-relation 0.0457 PASS, proportions 0.0000 PASS; novelty 0.2940/0.2487 PASS; live Q2 control 0.1247/0.4915 rejects. The corridor render exposes an unresolved horizontal shelf (a facet clipped to the wrong region) | next: isolate the shelf; then multi-region gating per region |
| 7.84 | **DONE 2026-11-27.** Closed corridor loop: the far wall opens twice (two doorways, two lintels, three flanks); a corridor behind it (back wall + two closed ends) joins the two portals, so room -> corridor -> room is a cycle with flat holonomy by construction (axis-aligned translations). A unit test asserts the two far openings (>=3 full-height flanks, >=5 far segments) and the corridor back wall. Gate: plane-relation 0.0457 PASS, proportions 0.0000; novelty 0.2938/0.2329 PASS; live Q2 cross-family control still rejects (0.1247/0.4915). Render `out/475` shows both openings | next: multiple regions/gluing |
| 7.83 | **DONE 2026-11-27.** The aperture opens: the far wall is split around the doorway (two flanks + a lintel) and a niche behind the opening is the second region (back wall + two sides), so the gap reveals depth rather than a closed face. Door parameters (centre, half, lift, niche, reveal) are shared between the panels and the bounded jamb/lintel facets. Gate: plane-relation **0.0457 PASS**, proportions 0.0000; novelty median **0.2938 PASS**, IQR **0.2329 PASS**, copy 0.0000. Render `out/474` shows the opening and the niche | next: a corridor/loop with groupoid gluing |
| 7.82 | **DONE 2026-11-27.** Q2 dense seed for the live cross-family control: from `t6137_q2fast/sparse/1` (20 cameras, 3,019 points) via `ingest evidence` -> `evaluate primitives` (7 planes) -> `seed_build` with the existing 20 PatchMatch depth maps (seed 3.8 MB, pages 0). Live control: **Q2 support -> Q1 generated fails plane-relation 0.1247 and proportions 0.4915**; in-family Q1 support -> Q1 generated passes 0.0457 / 0.0000. The control now covers the live support, not only the scene panels. Recipe pinned in `profiles/q2fast.json` | next: level fidelity (coverage-limited) |
| 7.81 | **NEUTRAL, REVERTED 2026-11-27.** Witness snap: each low-agreement surfel (agreement < 2) is projected into the fit views, the smallest residual witness chosen, and the point slid along that view's ray to its measured depth (residual <= 4 cells). Holdout **19.10/0.206/0.411** median (18.11/0.222/0.438 mean) — identical to the committed support to the reported precision. The snap either does not trigger (residual > 4 cells) or moves the point below the metric's resolution. Reverted; the simpler support stands. Sixth support refinement measured neutral/negative | the blocks are under-observed, not mis-snapped | 19.10/0.206/0.411 unchanged | `crates/dzog-play/src/play.rs` (reverted) | **NEUTRAL: not kept.** | `scripts/seed_score.py` | next: coverage, not support statistics |
| 7.80 | **DONE 2026-11-27.** Cross-family negative control with the Q2 seed (`q2_win/seed.rheob`): `generate verify` in-family (Q1 -> Q1 seed 7) passes all four (relation 0.0185, proportions 0.0000, palette 0.0044, composition 0.3333); cross-family (Q2 -> Q1 seed 7) **fails proportions 0.6287 and palette 0.8065**, while plane-relation 0.0296 passes — the relation signature does not discriminate box families, so the gate is the conjunction. Q2 carries no dense depth (the surfel dump is empty), so the live-support control cannot run on it. The depth-block refinement is untouched | next: fused-depth refinement; Q2 dense depth for a live control |
| 7.79 | **DONE 2026-11-27.** Bounded jamb facets: the doorway is composed on the generated room's own far wall at the measured pitch (lintel + two jambs), each with local in-plane bounds, so the aperture frames an opening instead of landing on a far source plane. Live gate: plane-relation **0.0457 PASS**, proportions 0.0000; novelty median **0.2854 PASS**, IQR **0.3273 PASS**, copy 0.0000. The render shows the jamb/lintel seams (`out/473`). 298 + 193 tests | cross-family control still needs a second reconstruction |
| 7.78 | **DONE 2026-11-27.** Bounded facets: `FacetPlane { normal, offset, bounds }` with in-plane `[umin,umax,vmin,vmax]`; the level builder clips each facet polygon to those bounds (Sutherland-Hodgman) after the room clip. The generator's lintel is bounded to the door width and wall reveal, so it frames an opening instead of slicing the room; the jambs/rim are removed pending bounds. Live gate: plane-relation **0.0414 PASS**, proportions 0.0000 PASS; novelty median **0.4553 PASS**, IQR **0.4299 PASS**, copy 0.0000. Render shows an architectural shell, no mid-room ledge (`out/472`). 298 + 193 tests | next: bounded jambs; cross-family control |
| 7.77 | **PARTIAL 2026-11-27.** Split hierarchy replaces the 25-facet overlay: the shell is six **orientation-diverse** source distinctions (a candidate must differ by >0.9 in |cos| from every chosen one), one wall admits an aperture (two jamb planes + a lintel) at the pitch derived from parallel shell offsets, plus a rim plane. Generated facets drop 25 -> 10. Live gate: **plane-relation 0.0440 PASS**, proportions 0.0000 PASS. Novelty: median **0.2727 PASS**, IQR **0.2544 PASS**, copy 0.0000. **Render limitation found:** facet planes are unbounded, so the lintel/rim slice the room at full extent (a mid-room ledge) instead of bounding an opening. Bounded facets (u/v extents per facet) or AABB aperture panels are required | next: bounded facets |
| 7.76 | **DONE 2026-11-27.** Chamfer structural novelty across seeds, quotiented by the gravity-preserving symmetries (24 yaw rotations + mirror) and normalized by height: seeds 7/12/21/33/44 read 0.2967/0.2967/0.2815/0.2490/0.2967; median **0.2967 PASS** (limit 0.15), inter-seed IQR **0.3627 PASS** (limit 0.05); the copy control (source vs itself) reads **0.0000, FAIL as required**. Boundary samples come from each plane clipped to the room box, edges sampled at height/40. A cross-family control still needs a second seed schema | next: the split hierarchy |
| 7.75 | **DONE 2026-11-27.** Facets render: `FieldComplex::from_scene_sections_with_facets` clips each program facet to the room (`plane_box_polygon`) and fans it into the one triangle store with an inward normal and a brick material; `rheo-play` parses `program.facets` and builds the complex through it; `generate` conjugates the source facets into the generated room frame with the same element as the light and observer. Rendered artifact `out/471` shows the oblique facets. Live gate re-run: plane-relation **0.0048 PASS**, proportions 0.0000 PASS. 298 rheo-dzog + 193 rheo-dzog-render tests pass. Chamfer/Pin-quotient novelty and the cross-family control remain unmeasured | next: novelty gate + control |
| 7.74 | **PARTIAL 2026-11-27.** Render-path study for the facet complex: panels are not traced directly in `room.wgsl`; the level complex triangulates them into the observed triangle store, and the shader's holon plane table is shadow/GI transmission only. There is no primary-visibility arbitrary-plane path. Foundation laid: `level::plane_box_polygon` (exact plane-box edge clipping, ordered about the centroid) and `level::facet_triangles` (exact fan), with a test (axis 4-gon, diagonal 4-gon, offset diagonal >=4 with n-2 triangles). The generated facets stay metadata until the level builder emits their triangles | next: wire facet_triangles into from_scene_sections with a material |
| 7.73 | **DONE 2026-11-27.** Oblique split in the field program: the source morphology can be rebuilt from the live segmented planes (`evaluate support --planes-out`), loaded into the program (`generate field --facets`), and the unfold adds a plane from the pencil through two intersecting facets at a seeded dihedral fraction (the geodesic split, `t` in 0.3..0.7). The scene carries the facet complex in `program.facets` (provenance inferred-from-field). Real gate: **plane-relation 0.0048 PASS** (was 0.1047 FAIL with the axis-aligned box grammar — the negative control), proportions 0.0000 PASS. The renderable panels remain the AABB proxy; the facets are the generative field until the renderer admits rotated facets | next: render the facet complex, cross-family control |
| 7.72 | **PARTIAL 2026-11-27.** The segmentation is wired to the live field: `RHEO_DUMP_SURFELS` writes the cached support from `rheo-play` (Q1: 410,159 surfels, cell 0.064 m), and `rheo evaluate support` segments it (24 planes after robust 95th-percentile extents, duplicate merge and a 24-plane cap), witnesses each plane's occupancy (SOLID 0.43-1.00), and gates against a generated level. Real gate Q1 support -> seed 7: **plane-relation 0.1047 FAIL** (limit 0.10), **proportions 0.0000 PASS**. The failure is informative: the source has oblique facets (arch walls at ~40 deg) that the generator's axis-aligned box grammar does not produce. The earlier scene-plane gate (0.0185) passed trivially because both sides used the same fitted boxes | next: a split grammar that admits oblique/curved facets |
| 7.71 | **DONE 2026-11-27.** Support segmentation (`rheo_dzog::support_planes`): normal-mode clustering on the canonical hemisphere, 1D weighted offset peaks per mode at the field's derived cell, a plane fit per peak (support, centre, tangent extents). Free-space witness: each plane's tangent grid is tested against every observer's measured depth — a ray stopping at the plane is SOLID, a ray passing to a deeper surface is OPEN, a ray occluded before it is UNKNOWN. Invariants: dihedral-cosine signature, mirror-invariant log-proportions (sorted horizontal pair), class-conditioned palette, composition. `rheo generate verify` gates source vs generated: Q1 -> seed 7 gives relation 0.0185 PASS, proportions 0.0000 PASS, palette 0.0044 PASS, composition 0.3333 PASS; source vs itself fails composition 0.0000 (negative control). 3 module tests (box segmentation, wall-with-hole witness, identical-signature zero) + 298 rheo-dzog tests pass | next: wire the segmentation to the cached surfels; geometric Chamfer novelty |
| 7.70 | **DONE 2026-11-27.** Neon advisory (Cl(3,0,1) field program, support segmentation, 5 gates) read and archived at `docs/brainstorming/2026-11-27-neon-field-program.md`. One finding fixed: the horizontal turn now conjugates **all** of the level (planes, light, observer) by the same element, so the light cannot leave the room; the observer's **gauge** (eye height, pitch, fov) is observed while its position is the generator's choice (stand on the short side, look along the long axis). Unit test asserts light and observer containment. Generated level now shows the bound form (`out/470`). The full PGA program and 5-stage segmentation are the next architecture | next: the Cl(3,0,1) program |
| 7.69 | **DONE 2026-11-27.** The generator now binds the source's fitted surface form by the same plane relation as its material: `form/form_depth/form_scale/form_anisotropy` per plane kind (floor, ceiling, walls). Q1 source forms (kind 6 troweled concrete, depth 0.15, scales 1.0/3.37/2.0) are carried into every generated panel; the generated scene verifies forms [(6,0.15,1.0),(6,0.15,3.37),(6,0.15,2.0)...] and renders with visible relief (`out/469`). Before, the generator discarded the form (flat albedo) | next: the Cl(3,0,1) program and support segmentation (Neon) |
| 7.68 | **PARTIAL 2026-11-27.** The wall split is now composed: the seed chooses which wall carries bays and the bay count comes from that wall's own aspect (`round(length/height)`, min 2); each bay binds the wall material weathered; the light relation may quarter-turn. Q1 seeds 7/12/21: extents 3.74x2.10x6.60, palette 0.0006-0.0009, playable. The variation is lawful but still subtle — the generated level has no surface form (the source's brick is in the observed pages, which a generated level must not borrow) | next: extract a form/pitch from the observed pages and bind it procedurally |
| 7.67 | **DONE 2026-11-27.** Field program: `rheo generate field` extracts the level's generative relations (room proportions, boundary planes + albedos, light relation, observer) and unfolds a new level by the one Split/Bind pair — mirrored horizontal extents, permuted wall materials, one wall split at the golden relation, the light reflected through the room centre. The source's observed pixels (appearance/dense/overlay) are dropped: a generated level must not wear another room's face. Q1 source 6.60x2.10x3.74 -> generated 3.74x2.10x6.60, 7 panels, floor albedo distance 0.0000, palette 0.0000-0.0007, light chroma 0.0000; renders playable (`out/467`). Unit test asserts the containment and palette relations; 295 rheo-dzog tests | next: the Clifford/PGA program and support segmentation (Neon consult) |
| 7.66 | **NEUTRAL, REVERTED 2026-11-27.** Ray-consistent triangulation of the agreeing views (least-squares ray intersection, guarded to 4 cells): **19.11/0.206/0.411** median (18.11/0.222/0.438 mean) vs the agreement-only support 19.10/0.206/0.411. Neutral within 0.01, no visual change; the extra solve buys nothing, so it is not kept. The grazing blocks remain inside the support | next: a measured body's support |
| 7.65 | **DONE 2026-11-27.** The support is camera-independent, so it is fused once at load and carried by the field (`ObservedField.surfels/cell`). Each voxel keeps its samples and chooses the point the other views' own measured depths confirm (cross-view agreement), with the voxel normal from the depth tangent frames. Holdout **19.10/0.206/0.411** median (18.11/0.222/0.438 mean) vs 19.11/0.206/0.409: MAE -0.01, edge equal, SSIM +0.002. The full 30-pose score now runs in 22 s (the field is no longer rebuilt per frame). The grazing blocks remain: agreement does not fix them, they are inside the support | next: a body's measured support |
| 7.64 | **DONE 2026-11-27.** Harmonic field fill: the unobserved pixels are the observed field continued, not a borrowed proxy page. A coarse (1/4) Laplace solve with the observed colours fixed (Dirichlet) and the proxy's own tone as the interior prior, lifted bilinearly. Holdout **19.06/0.206/0.412** median (18.12/0.220/0.439 mean) vs 19.11/0.206/0.409: MAE -0.05, edge equal, SSIM +0.003. Negatives recorded this turn: median+quorum 19.43/0.195/0.405; visibility-validated multi-view flux 20.30/0.141/0.424 (tight) and 20.24/0.169/0.415 (loose) — every gate that removes an observation loses because the proxy fill is worse than a wrong measured texel. The grazing blocks are inside the fused support and remain | next: the grazing blocks are a depth-refinement problem |
| 7.63 | **NEGATIVE 2026-11-27.** Source-resolution-aware footprint: per-destination-pixel mip chosen from the fused surface normal (`ceil(log2(1/cos))`, 1..3) over a 2/4/8 chain gives **18.84/0.171/0.416** median (17.90/0.194/0.452 mean) vs the committed 19.11/0.206/0.409: MAE -0.27, SSIM +0.007, **edge IoU -0.035**. The grazing blocks persist; a proxy-only render at the same pose is blue noise, so the blocks are depth errors on weakly-observed surfaces, not texel magnification. Full-res sampling 20.26/0.049/0.456. Reverted: the edge metric falls with every smoothing step; the 3-view's 0.275 is sharp aliasing | next: depth coherence on weakly-observed surfaces; do not chase edge IoU |
| 7.62 | **DONE 2026-11-27.** wgpu billboard pass in `RoomRenderer`: a new `billboard.wgsl` pipeline draws observed crops as camera-facing, alpha-blended, unlit quads after the FXAA display pass, depth-tested against `gbuffer_depth_view` (load, Less, no write). `set_billboards` builds a padded RGBA8 atlas, a 64-byte view-projection uniform and a vertex buffer; `play.rs` maps the style billboards into it and the CPU composite is removed. Verified at a novel pose (f_0009 + 0.04 rad): the Ogre crop stands on the plinth, feet on the support, `out/465`. Support derived by `scripts/billboard_pack.py` (foot ray x local plane, height = dist*bbox_px/fy): 1.89 m, H 0.48 m, provenance inferred-support. 83 dzog-play + shader-parse tests pass | next: measured enemy body (blocked on the strafe clip) |
| 7.61 | **DONE 2026-11-27.** Coherent fused surface: cell derived from the depth grid (one texel at the median depth, 0.078 m), tangent-ellipse splat with per-pixel plane depth and its own z-buffer, 3x3 depth median, one inverse warp for the whole frame sampling the nearest view at a matched mip, proxy fill. Holdout **19.11/0.206/0.409** median (18.14/0.220/0.437 mean) vs the 3-view 19.22/0.275/0.382: MAE -0.11 and SSIM +0.027 beat, edge -0.069. f_0031 **2.48/0.905/0.968**; fit 0.00/1.000/1.000. Negatives: per-surfel colour grains; warp base 18.75/0.253/0.357; 3.5 cm cell 543k surfels = no fusion; fixed 7 cm 19.06/0.206/0.407. `out/463`, `out/464`; 83 tests | next: the wgpu textured quad for the billboards |
| 7.60 | **DONE 2026-11-26.** Engine light-field fusion: every observed view's measured depth fused into 0.035 m voxels with mean depth-tangent normals, tangent-disk splat foreshortened by incidence, nearest view's radiance; runs after the warp on the whole field. Holdout **18.96/0.292/0.318** median (17.93/0.299/0.352 mean) vs the 3-view 19.22/0.275/0.382: MAE -0.26, edge +0.017 both beat; SSIM -0.064. Negatives: fusion alone 20.00/0.216/0.442, fill-only 19.17/0.256/0.379, quorum 18.33/0.293/0.273. Env `RHEO_WARP_FUSION=1`; 83 tests pass; `out/461` | next: the wgpu textured quad for the billboards; a surface mesh |
| 7.59 | **DONE 2026-11-26.** Two-band surface (fused mean low + nearest high-pass): **19.16/0.254/0.352** median, worse than the surface ellipse's nearest-full 18.14/0.229/0.378. The fused mean's low tone differs from the source; the high-pass lifts the edge 0.229->0.254 but not enough. Gate reading: the **light-field (17.98/0.284) passes the MAE+edge gate**; the ellipse loses the edge; the 3-view loses the MAE | next: the wgpu billboard; a cleaner surface |
| 7.58 | **DONE 2026-11-26.** Tangent-ellipse surface + nearest-view light: **18.14/0.229/0.378** median (**18.05/0.236/0.396** mean) vs the 3-view 19.22/0.275/0.382. MAE and SSIM mean beat; median SSIM 0.004 short; edge 0.046 below (the ellipse smooths the texture). The surface has the low-frequency; the high-frequency texture is lost | next: the two-band surface (fused low-pass + observed high-pass) |
| 7.57 | **DONE 2026-11-26.** Normal field (per-voxel mean normal, anisotropic footprint) **18.14/0.271/0.304**; + nearest-view radiance (geometry fused, light view-dependent) **17.98/0.284/0.333** median / **17.45/0.289/0.372** mean vs the 3-view 19.22/0.275/0.382. MAE/edge beat; SSIM 0.049 below median; still a dense point field (`out/459`). The remaining gap is the surface (mesh/plane), not the radiance | next: the engine surfel/surface pipeline |
| 7.56 | **DONE 2026-11-26.** Surfel fusion (voxel 0.035, mean position/colour, splat once): holdout fill **0.89**, median **18.19 / 0.278 / 0.279** vs the 3-view 19.22/0.275/0.382. Coverage and MAE up; the appearance is a dense point field (no normals, averaged shading), so SSIM is below the 3-view. 3-view stays | next: a normal-oriented surface fusion, or the view-dependent colour |
| 7.55 | **DONE 2026-11-26.** Multi-view densification: fill **0.380 -> 0.707** (3 -> 12 views at f_0038), holdout MAE 19.22 -> 18.52, edge 0.282, but SSIM **0.382 -> 0.319 -> 0.266 -> 0.238** (6/12/30). Coverage-priority identical (12: 18.58/0.284/0.266). The farther views' independent splats are geometrically inconsistent; the proxy is the better hole fill. Keep 3 views | next: view-consistent surfel/patch fill; then the wgpu billboard |
| 7.54 | **DONE 2026-11-26.** Engine billboard pass (`composite_billboards`): observed crops drawn as camera-facing quads at their measured supports, silhouette alpha, depth-tested against the measured-depth warp zbuf; provenance inferred-support; carried in the `style` section. Ogre f_0009 (H 0.53 m, local-plane foot) + ammo box f_0037 (H 0.30 m, wall anchor). `out/456`: at the fit pose f_0012 the Ogre stands on the plinth in the warp room; the holdout f_0038 is warp-sparse. Tests 82 pass | next: denser warp at holdout; a true wgpu quad |
| 7.53 | **DONE 2026-11-26.** Inferred-support billboards (labelled snapshot): the observed Ogre f_0009 and ammo box f_0037 crops placed at their measured supports and reprojected into a neighbouring view (provenance inferred-support). Ogre crop is a 0.53 m fragment, the box crop small/faint, the proxy context a wall corner -> the mechanics show, the scene does not. Per-hole normal fill: the proxy panels are flat, so same-panel = same-normal; 17.12/0.254/0.420 suggests a small gain | next: a textured-quad pass, or a cleaner capture |
| 7.52 | **DONE 2026-11-26.** Ammo-box support fit: 1,048 SfM points near the base rays, peak slab 1.602 (239 inliers), **0/3 base hits** -> the plane is the wall at camera height, not a ledge. The 0.85 px item trajectory is the wall behind the sprite; the support gate fails. **Correction: the ammo box is not a measured 3-D body.** MVS sees the world, not a 2-D billboard | next: an inferred near-body billboard at the support, or the game's actor data |
| 7.51 | **DONE 2026-11-26.** 3-D-guided ammo-box refinement: 3 frames (NCC 0.56/1.00/0.82), 3-D spread **0.008 units**, parallax **50.3 px**, constant 0.57 px, **LOO 0.85 px** - below the 2 px trajectory gate (was 6.16). The support is the wall/ledge surface; the floor|local-plane support is the remaining gate | next: fit the ledge/local support under the box |
| 7.50 | **DONE 2026-11-26.** First coherent 3-D item anchor: the Q1 ammo box, 4-frame track + measured dense depth. z 9.5->7.3; 3-D spread **0.12 units**; constant reprojection **6.16 px** (the template jitter 526->566->599->571, not the depth). Not yet the 2 px gate | next: a denser item track |
| 7.49 | **DONE 2026-11-26.** Geometry-aware (same-panel) observed fill: **17.12 / 0.254 / 0.420** vs proxy-fill **17.33 / 0.282 / 0.402** (MAE -0.21, SSIM +0.018, edge -0.028); nearest-copy 17.14/0.260/0.416. Marginal; the proxy fill stays | next: a per-hole normal patch |
| 7.48 | **DONE 2026-11-26.** Source-frame tracker at 48-50 s: the window has a **6.4 lateral span** (43.9 total / 26.2 forward), but the player is aim-locked: the red peak stays x 445->453, y 233->228, alternating +/-20 px with the muzzle flash. The discovery selects the light/wall (VLM); no clean enemy track. The baseline exists; the tracked silhouette does not | **blocked: request a Q1 clip holding a stationary monster while the player strafes** |
| 7.47 | **DONE 2026-11-26.** 4K walk 15-21 s: 36/36 but only **855 points**; 4 creatures all projections. The source has a red creature; the cloud is too sparse. Use the denser 854x480 capture | next: none for this clip |
| 7.46 | **DONE 2026-11-26.** Wider-baseline Q1: 70 s VLM sweep monsters at 40/48/49/50/56/57 s; 46-52 s window 36/36, **1,588 pts, step p90 5.81**. Lift: **2 geometric bodies** (#0 light effect, trajectory 2.8 px, parallax 234.8; #4 wall, 29.6/219.4) and 1 near-body (torch). **0 creature bodies.** The 2 px gate is met by static walls; the discovery does not isolate the monster | next: source-frame VLM bbox track |
| 7.45 | **DONE 2026-11-26.** The plinth is already the Ogre support (825 inliers, height -2.087); the measured ring reads the background (z 4.7-6.8) and a constant model does not apply (the Ogre walks). The 9.3 px is the walking line track at 12 px parallax / 0.29 span, not a missing support. The 2 px body gate needs a different capture | next: a Q1 capture with a lateral enemy segment |
| 7.44 | **DONE 2026-11-26.** Observed-colour diffusion fill: **17.80 / 0.254 / 0.405** vs the proxy-fill probe **17.33 / 0.282 / 0.402** (MAE +0.47, edge -0.028, SSIM +0.003). The holes are different surfaces; the proxy is the better inferred face | next: a surface patch with the hole depth |
| 7.43 | **DONE 2026-11-26.** Densify: stride-2 depth **19.22 / 0.266 / 0.378** (no gain, +7 MB), 3x3 splat **19.47 / 0.281 / 0.366** (edge +0.006, MAE/SSIM worse). The holes are disocclusion (surfaces no fit view sees), not sampling; the proxy fill is honest. Keep stride 4 + 2x2 | next: surface fill from observed colours |
| 7.42 | **DONE 2026-11-26.** Ogre support from a measured-depth ring (band below the feet, outside the bbox): the ring reads z 4.7-6.8 (lower floor/background, not the plinth); foot 45.6 px, centroid 26.5 px, worse than the local plane 9.3 px. The plinth is unobserved around the sprite; the local plane stands | next: plinth mask from the SfM support |
| 7.41 | **DONE 2026-11-26.** Measured-depth Ogre lift: NEGATIVE. The w30 PatchMatch depth at the Ogre foot (raw/median/band) scatters the 3-D points over ~1.9 units; constant-point reprojection **26.2 px** vs the local-support plane **9.3 px**. A 2-D sprite has no measured surface at its pixels; the support is the surrounding observed plane | next: mask the sprite, fit the platform from the surrounding depth |
| 7.40 | **DONE 2026-11-26.** Seed carries the 30 PatchMatch depth maps (`evidence/dense`, 240x135, 2.5 MB packed) beside the observed views; `rheo-play` forward-splats the nearest 3 measured views with a z-buffer and proxy fill. Holdout **19.22 / 0.275 / 0.382** median (18.93/0.283/0.380 mean) vs proxy **20.38 / 0.052 / 0.457**; MAE -1.16, edge IoU **5.3x**, SSIM -0.075; fit 0.00; f_0031 MAE 2.5. Both required metrics beat the proxy | next: measured-depth Ogre support |
| 7.39 | **DONE 2026-11-26.** Per-view measured dense depth (`rheo ingest dense`, COLMAP PatchMatch, 60 maps, 960x540, 6.1 min; same world to 0.000). Reference forward-warp probe (nearest 3 fit views, measured depth, proxy fill): holdout **17.33 / 0.282 / 0.402** median (17.41 / 0.279 / 0.411 mean) vs proxy **20.38 / 0.052 / 0.457**. MAE -3.05, edge IoU **5.4x**; SSIM -0.055. Both required metrics beat the proxy | next: carry `evidence/dense` in the seed and forward-warp in the engine |
| 7.38 | **DONE 2026-11-26.** Engine novel-pose reprojection (`reproject_observed`): raw fitted panel boxes as depth, nearest observed view as radiance, proxy render as inferred fill; the observed pose stays exact. Holdout **21.24 / 0.081 / 0.405** median (20.79 / 0.108 / 0.428 mean) vs proxy **20.38 / 0.052 / 0.457**; edge IoU +56%, MAE/SSIM flat-to-worse. The reference probe 18.61/0.100/0.435 is not reproduced by the engine | next: per-view measured depth |
| 7.37 | **DONE 2026-11-26.** Novel-pose reprojection reference probe: 30 held-out poses, proxy depth + nearest fit view + proxy fill. Holdout **18.61 / 0.100 / 0.435** vs the proxy **20.38 / 0.052 / 0.457** (MAE -1.8, edge IoU +92%, SSIM -0.022). Next: the engine path with occlusion and a measured depth |
| 7.36 | **DONE 2026-11-26.** 53-panel Q1 level: 98% view coverage at f_0016, gate **27.91 / 0.080 / 0.405** vs the 8-panel **19.91 / 0.060 / 0.469**. Edge IoU +33%, MAE/SSIM regress (unseen panels are inferred). Not promoted; the 8-panel seed stands | next: IBR |
| 7.35 | **DONE 2026-11-26.** Observed-radiance idempotence: `evidence/appearance` carries the 30 fit source frames + cameras; the player reproduces a registered pose exactly (skipping the synthetic overlay/HUD) and never borrows a view for a held-out pose. Fit **0.00 / 1.000 / 1.000**, holdout **20.38 / 0.052 / 0.457**; the blended median is meaningless. Bundle 17.65 MB | next: the novel-pose warp (the holdout) |
| 7.34 | **DONE 2026-11-26.** Q1 player weapon gated: observed overlay (128x110, cannon barrels) vs source f_0049, weapon silhouette **1.15 MAE with vs 38.66 without**, **91 % exact** (the 16.93 full-mask figure is the synthetic HUD painting over the weapon) | next: draw the HUD under the overlay, or exclude its band from the gate |
| 7.33 | **DONE 2026-11-26.** Correction: the recorded "33.23 / 0.374" is **MAE / SSIM**; the Q2 edge IoU is **0.074** fit (25 poses) and **0.062** all (50). Q1 fixed-page edge IoU 0.068 fit / 0.050 holdout. The gate is a three-vector (MAE / edge IoU / SSIM) | next: always label the columns |
| 7.32 | **DONE 2026-11-26.** Page assert floor 0.004 -> **0.0015**: a dead page is exactly constant; a dark observed wall is 0.0033-0.0039. The Q1 high-pass seed then builds (26.86 MAE; the radiance face is better at 19.91) | next: none |
| 7.31 | **DONE 2026-11-26.** Sky policy: an inferred dome that explains none of the unpaneled rays (`explained` ~ 0) is dropped, and the renderer closes the space on its own background. Q1 fit 31.98 / holdout 28.45 -> **18.98** all 60 poses, SSIM 0.445/0.439 -> **0.484** (`out/450`); Q2 unchanged (never sees the dome) | next: re-fit pages/exposure on the enclosed seed |
| 7.30 | **DONE 2026-11-26.** Observed-page camera fixed: `panel_pages.py` used `quat.T`, not `quat @ frame.rotation.T`, so the page sampled the wrong ray. Panel centres in-frame **0/30 -> 25-28/30**; Q1 page seen **0.08-0.42 -> 0.32-1.00**; Q1 edge IoU holdout **0.034 -> 0.050**; render carries the source brick (`out/451`). Q2 neutral (42.36 -> 41.95 MAE) | next: the level surface model (plane box vs arched corridor) |
| 7.27 | **DONE 2026-11-26.** Gait-aware fit: periodic basis (period 0.35-1.6 s) best 10.1 px vs the line 9.2 px -> no gain; the limit is the depth (observer span 0.29, parallax 12 px). VLM sweep of the Q1 longplay: enemies at 3/8/21/24/30/36/39/43 s (Grunt at 39 s); the 36-45/20-30 discovery tracks are walls/UI/cylinder. Artifact out/445 | next: reconstruct the 37-43 s Grunt window |
| 7.26 | **DONE 2026-11-26.** Item snapshot: VLM on the Q1 source frame locates an **Ammo Box** (right/middle; the green crate) — real item, `out/444`; "Rockets" is the HUD pickup message, not a world item. The ammo box is static so the discovery missed it; a source-frame VLM sweep is the item path. Enemy: centroid+local-support-depth reads 9.2 px (feet 9.3), so the Ogre stays a near-body; the 2 px gate is not crossed. Level gauge unchanged | next: gait-aware feet or a stationary enemy |
| 7.25 | **DONE 2026-11-26.** Local support plane (`local_support_plane`): a horizontal plane from the SfM points near the foot rays (>=24 inliers, offset = median). Q1 Ogre plinth: 825 inliers, height -2.087, support 2.64, parallax 12.0 px, trajectory **9.3 px** (was 57.9 on the room floor) -> **near-body** (not a body; the walking feet jitter). Near-body = support floor|local-plane + parallax >=6 + trajectory <=12; only body is placed. Q2 RTX #2 (VLM: UI display) is a geometric near-body caught by the VLM; #3 (parallax 0.6) is a projection | next: a cleaner foot/centroid track for the 2 px body gate |
| 7.24 | **DONE 2026-11-26.** Workflow tools: `window_audit.py` (one-command reconstruction/floor/entities/lift table, `--vlm` crop labels), `vlm_crops.py` (Qwen3VL-8B, vlm-inference), `qa-test.sh` (shader-cache warm-up; 19 tests/12 s). Correction: the Q2 60-70 s "pickups" triage as a **health bar** and a **light effect**; the ~0.5 m item size is withdrawn and the item gate is open. The Q2 RTX full-window top-8 are gun/walls/display/effects; the Berserker is only in the 14-frame window. The Q1 Ogre = creature/monster | next: VLM-triage every entity before claims; local support plane |
| 7.23 | **DONE 2026-11-26.** Quake 1 windows: 0-16 s static (3363 pts, 0 creatures); 30-40 s 60/60, 25,331 pts, step 1.14, 1 creature = a **Quake 1 Ogre on a raised plinth** (out/443); fly 4-14 s 57/60, 21,774 pts, 20 candidates all fragments. The Ogre is refused (support=surface, the plinth is not a fitted room plane; ride 4.03) -> support is a local surface, not the room floor | next: fit the local plinth plane under the foot rays |
| 7.22 | **DONE 2026-11-26.** Quake 1 longplay 20-30 s: 60/60, 8,259 pts, step 1.68; floor unobserved; 2 creature candidates crop to wall/edge details, support=surface, traj None/28.8 px -> 0 bodies. Item gate: Q2 pickup non-edge samples 0.33-0.74 m (track 1 0.47-0.57 m at 2.6-3.3 m) -> items sized ~0.5 m, absolute placement scale-limited | next: a strafing monster encounter |
| 7.21 | **DONE 2026-11-26.** Quake 1 sources: longplay 36-45 s registers 54/54, 18,770 pts, step 0.88 (translating) but all 3 tracks are surface features (traj 17-58 px) -> 0 bodies; longplay 16-26 static; walk5m no SfM. Overlay aspect gate (w/h <= 10) rejects a 707x37 Quake 1 HUD strip and keeps both Q2 overlays (80x64, 473x105) | next: a Quake 1 strafing fight |
| 7.20 | **DONE 2026-11-26.** Per-sample bboxes + floor cue on the Q2 pickups: track 1 **0.47-0.57 m at 2.6-3.3 m**, tracks 3/7 0.33-0.74 m -> the items are ~0.5 m, not the 2.79 m support-distance artifact. They remain fragments as 3-D bodies; their metric size is measured | next: a pickup with a verified floor contact |
| 7.19 | **DONE 2026-11-26.** Diablo II isometric source: COLMAP no initial pair, discovery hud 98.3%, 0 creatures -> unusable. Floor cue per track: the verified Berserker crop reads 2.20 m at 6.28 m; contaminated per-frame bboxes (weapon/effects/wall) read 0.3-3.5 m, so the cue needs a clean full-body silhouette with floor contact | next: a textured perspective 3-D shooter; a clean body track |
| 7.18 | **DONE 2026-11-26.** In-shot known-size cue (`evaluate floor-cue`): eye-height horizon + camera-height prior gives a floor-standing body's metric height/distance. Q2 RTX Berserker measured **2.20 m at 6.28 m**. The pickups' best frames are cut off at the image bottom; a non-edge frame is needed | apply the cue to a pickup frame; the enemy 3-D track |
| 7.17 | **DONE 2026-11-26.** Dense MVS on the canonical Q2 model: 60 images, 58 depth maps, 81,560 points; the horizontal floor is still unobserved (45,072 below-camera points, strongest slab above-ratio 0.92) and the mirror-symmetry scan has no peak (0.29-0.38) -> the RTX floor supplies no support; canonical 33.23/0.374 unchanged. Blake Stone as an enemy source: COLMAP no initial pair (flat walls) -> 15 discovery candidates, 0 liftable | next: a textured 3-D shooter with a floor-standing enemy |
| 7.16 | **DONE 2026-11-26.** Flow-lattice compactness/semantic gate (`flow_block_candidate`: bottom-anchored, ≤ half-frame, fill the block gaps). Q2 RTX overlay found (80x64 px, bottom centre), certified: silhouette MAE **4.36 vs 80.87** (3,072 px); out/442. Non-RTX overlay unchanged (9,037 px). Level gauge: no known-size in-shot cue; canonical re-scored 33.23/0.374 unchanged | next: level gauge / enemy source |
| 7.15 | **PARTIAL 2026-11-26.** Temporal-mode per-block flow (`viewmodel_flow_mask`), unit-tested; Q2 RTX finds 264 blocks/14.7 % but the mask is the blaster plus near-world tiles, not a body -> the RTX overlay stays declined, q2nr overlay preserved. Level: `evaluate floor` unobserved for Q2; the lamp-pool/vanishing-line cue fixes orientation, not scale; canonical re-scored 33.23/0.374 unchanged | compactness/semantic separation; a known-size object or denser floor |
| 7.14 | **PARTIAL 2026-11-26.** Per-block flow viewmodel (`block_motions` + `viewmodel_flow_mask`) with a unit test that recovers a static square's interior. Q2 RTX: 5/57 votes (the animated weapon fails the block SAD), overlay still declined; q2nr flow band 0, global mask preserved. OW 300-1145 s scan: top windows 735-745/825-835/805-815/780-790/980-990/375-410; 735-745 has step med 0.026 (standing) | regularised per-pixel flow; OW 400-410 |
| 7.13 | **DONE 2026-11-26.** Trajectory witness (`trajectory_rms_px`): constant-velocity 3-D track, leave-one-out reprojection in analysis pixels, unit-tested (walk < 0.5 px; camera-riding also fits, documented). Applied to OW 40-50 s (moving, 60/60): all candidates are surface-supported and the one translating track reads 101.7 px -> 0 bodies. OW 65-75 static; Q2 windows standing/degenerate | the source, not the gate, is the blocker |
| 7.12 | **PARTIAL 2026-11-26.** Motion-decomposition viewmodel mask + unit test; measured limit: a global translation warp is inconsistent only on the viewmodel leading edge (RTX mask 0.07 %, overlay declined; q2nr overlay preserved). Alternative windows: Q2 non-RTX 20-30 degenerate (28/60, 90 pts); OW 65-75 static (step 0.000) | a per-pixel flow field; a moving window with an enemy |
| 7.11 | **PARTIAL 2026-11-26.** Per-frame/windowed observer mask + plausibility gate (candidate extraction uses each frame; track test uses the intersection; overlay falls back to the global mask). Q2 non-RTX overlay preserved (9,037 px); Q2 RTX overlay declined (local mask is a wall line). Consensus foot added; the Berserker fight is standing (span 0.054 m, parallax 0.10 px) | a motion-decomposition viewmodel detector; a capture where the player strafes past an enemy |
| 7.10 | **PARTIAL 2026-11-26.** Sprite/billboard path: growing-body Creature rule + observer mask + bbox-bottom support ray. The Q2 RTX Berserker is detected (out/441); the 3-D lift is still blocked by the viewmodel mask over long spans and the flash-jittered foot track (LOO 250-585 px) | per-frame observer mask and a foot-point track |
| 7.8 | **BLOCKED 2026-11-26 (source).** Enemy body: OW 140-150 s and 190-200 s yield four + one candidates, all fragments (a doorway, a screen-locked marker, rotating items); the floor-support rule and the bounded periodic ride reject them. Q2 RTX windows have 0 creatures | a grounded body seen by a translating observer; the next source/timestamp is the gate |
| 7.7 | **DONE 2026-11-26.** The observer's held weapon is carried as an `observed-overlay` section: the slow-capture stability mask, HUD strip and speck removal, the seed's own pixels with silhouette alpha, and the player composite before the HUD. Gate: 0.26 MAE in the weapon silhouette vs 57.36 without (9,037 px) | the weapon is observed, not a world body |
| 7.6 | **REVISED 2026-11-26.** The roll is a real camera face (added: pose field + image rotation). But the earlier 0.00 px was **circular**: each world sample was built from its own ray, so projecting it back through that camera returns the same pixel. Leave-one-out (project sample i through camera j) reads **13.0 / 25.2 px median** (max 44.8) for the two Q2 pickups, and the gauge-free support parallax is **4.70 / 4.34 px** against a 6 px witness: the observer's 0.41 m perpendicular baseline at 10.5 / 11.6 m cannot test the floor. Both are **fragments**; the animation code still runs when a body passes | the body gate needs an observed support, not an absolute metre span |
| 7.3 | **OPEN — acquisition.** No tried segment has both witnesses (Q2 item static/upward; HD2 32/60; Doom SfM fails). The next step is a fast segment scan of the source videos for camera translation + creature density, or a user-supplied timestamp/clip | a segment with both witnesses; then confirm/animate |

## Working rules (short)

- **Measure first, then edit.** One diagnostic render names the target; do not
  blind-iterate a 3-minute compile.
- **Settle the field per phase** on any shimmer probe (`--poses` settles only
  pose 0).
- **Eyes are coarse.** Use them for "ribs gone / ribs present", not for a number.
- **A fix that is not measured is not landed.** Revert unproven edits.
