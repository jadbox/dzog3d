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
| 4.3 | Holdout with the same pages | holdout MAE improves; a shuffled control loses |

The engine already carries the right law: `L_out = L_base + L_field_dynamic`
(whitepaper §3.3). A page is the observed *radiance* (base), the dynamic field
is the delta; the current seed has no lightmap page, so its base is a flat albedo
that the direct lights must re-create. Do not revive the old "page x lightmap"
composite — that double-counted the light (V1 lost 10 MAE).

## Task 5 — Register the footage's second half (the game objects)

**Measured blocker.** Discovery over the 80 Q2 frames finds **6 creatures, 11
projectiles, 0 items, HUD 0 %**; the crops show the six are texture/parallax
fragments (grass, wall edges, a bright wedge), not clear enemies. Regardless,
**5 of 6 live at frames 54–79**, outside the 50 registered cameras; only entity
#4 (frames 8–13) lifts to a world body. `colmap image_registrator` finds **0
correspondences**, and `sparse/0` analyses as **2 images / 35 points** while
`evidence.json` carries 50 cameras / 3448 points: the model on disk is not the
model the evidence came from.

| # | task | gate |
|---|---|---|
| 5.1 | Write the evidence back to a COLMAP model (cameras, posed images, `points3D` with their tracks) | `model_analyzer` matches evidence: 50 images, 3448 points |
| 5.2 | Match all 80 frames (sequential + loop) and register the remaining 30 into that model | registered = 80; holdout reprojection within the fit's measured error |
| 5.3 | Re-run discovery on the registered clip and lift its objects | at least one game object becomes a world body; its screen track reprojects within 2 px |

Schema lesson: the actor's `motion_class` was written as a serde enum (a map) and
the player reads a string; the scene failed to parse only once actors existed.
A shared section is a schema, not a Rust struct — labels are strings.

## Working rules (short)

- **Measure first, then edit.** One diagnostic render names the target; do not
  blind-iterate a 3-minute compile.
- **Settle the field per phase** on any shimmer probe (`--poses` settles only
  pose 0).
- **Eyes are coarse.** Use them for "ribs gone / ribs present", not for a number.
- **A fix that is not measured is not landed.** Revert unproven edits.
