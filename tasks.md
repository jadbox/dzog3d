# Tasks

> **Live plan.** Completed Phase 9 and the full measured ledger (8.x–9.42) are
> archived at [`docs/archive/tasks-phase9-2026-12-09.md`](docs/archive/tasks-phase9-2026-12-09.md).
> Completed and superseded pre-one-field material is archived at
> [`docs/archive/tasks-2026-12-09-pre-1field.md`](docs/archive/tasks-2026-12-09-pre-1field.md).
> Measured evidence continues in [`docs/ledgers/progress.md`](docs/ledgers/progress.md);
> new acceptance rows go in that ledger, not here. Design truth stays in
> [`docs/whitepaper.md`](docs/whitepaper.md).

## Priority — Perfect next steps (2026-12-09)

The renderer's nature is settled: one field, observations as constraints,
frames as unfoldings, provenance as the only seen/inferred distinction. What
remains is to make that visible and quantitative, not to add features.

All gates are in **metres** (`geometry_poses --shift-m`); a one-world-unit
shift is 4.17 m in the native bundle.

**P0 — the continuous walk (acceptance artefact).**
1. **Dense-witness radius — resolved, negative.** 30 fps / 80 views: own-pose
   **17.2**, 4.3 cm holdout **33.5**; 12 fps / 60 views: own-pose **32.6**,
   holdout **40.2**; the original 20 views / 6 fps remains best (own-pose
   6.5–8.6, 21 cm holdout 23.1). More views at small baselines weaken the
   chain and accumulate per-view depth drift. Midpoint scores are optimistic
   (scored against a neighbour); only held-out poses are acceptance numbers.
2. **Continuous walk MP4** through the dense field: 10–20 cm of travel, frame
   jitter measured, no jumps. The first honest free-roam clip.
   *Diagnosed: the world's appearance is a nearest-view mosaic. A 0.5 cm push is
   24 frames of sub-grey change and one 37-level pop where the Voronoi cell
   changes (~5-10 cm). Local-plane boundary interpolation improves the 21 cm
   holdout (23.1 -> 22.1, NCC 0.86) but worsens the walk (MAE 24.0 -> 40.8):
   the interpolated surface is worse than the selected witness between views.
   out/909 is the honest cell-boundary demo, not a corrupted clip.*
3. **Hand-play** (user-only): walk `out/874_filmrun_native_clean.rheob` in the
   window; the interactive gate is the last unverified row. Verified around
   it: `RHEO_CONTROL` pose/shot/quit in the window (out/913) and the Keys code
   path via scripted yaw (delta 25.26, out/920). Physical OS keys remain
   unverified (compositor has no virtual-keyboard protocol); the judgement
   of playability is the user's.

**P1 — the field's signature.**
4. **Excitation channel** — build-time section + motion classification
   2026-12-09: `evidence/excitation` (seed schema) authored by
   `onefield_plate.py --excitation`; classification by `excitation_classify.py`
   (temporal MAD + chroma/lum variance + block LK signed flow): Diablo
   monsters entity-dominant, lightning/player flicker-dominant in the player
   tint (out/921, bundle out/922); background wash is the flow noise floor.
   Player-side cross-view variance (out/918) remains the fallback. Ladder
   unchanged (2 cm 6.7, 21 cm 23.1). Film-run warped-stack classification
   authored 2026-12-09 (`excitation_warped.py`, EXC1 multi-view section,
   out/923/924): displays correctly but scores are warp-disagreement dominated
   — validity not established.
5. **Provenance view** — DONE 2026-12-09 (headless/record path; window
   CPU-warp inherits it, GPU path untinted): `RHEO_PROVENANCE_VIEW` tints by
   depth-vouching - observed poses 99.9% observed, midpoint 94.0/3.6/2.4,
   +50 cm novel 79.2/6.7/14.1 (out/917).
6. **One binary, three projections** — DONE 2026-12-09: `rheo-play --window`
   driven by RHEO_CONTROL on film-run volume, Diablo and Raptor one-sheet
   standalones (out/915/916); six shots, exits 0, sheet out/914.

**P2 — witness quality.**
7. Depth accuracy remains the large-offset limiter; document the measured
   radius rather than chasing operators (all compositor/depth variants are
   exhausted).
8. Q2 stays the honest refusal; no new probes outside `sources/`.

## Mission

Turn a gameplay video into a **playable world**: a field that renders the
footage, a support a body can walk, and a motor that generates lawful
variations of the same world. The renderer is the eye, the body is the bot,
the solver is the breath between them — one loop, not three systems.

## Live notes (2026-12-09)

- **Test scope (user directive, 2026-12-09):** test only with **film-run**,
  **Quake 2 RTX**, and the **Overwatch practice range**. Cyberpunk/river/
  Diablo2/Blake Stone results already on record stand as history; no new
  probes or gates on them. Overwatch's bundle/workdir was pruned
  (`/mnt/storage/opencode` at 45 GB); regenerate from
  `sources/overwatch_practice_range_raw.mp4` when its turn comes. Retried
  2026-12-09: COLMAP aborts (31/162 @6fps) or mapper struggles >10 min
  (@10fps); the clip is stationary aiming (median phase shift 0.0 px).
  `motor_chain --no-oracle` ingests its frames in 32 s for 60 pairs
  (segments 27/8/23 views, near-identity motors) - triage PASS, world
  NEGATIVE: needs a walking traversal capture.

- **One-field T2 (2026-12-09, corrected):** native ladder in true metres with
  inverse=1: 1 cm 3.5, 2 cm 3.5, 21 cm holdout 18.7 (below the 20 bar), gap
  30.6, midpoints 21.8/4.2. Earlier "2 cm not met" was the world-unit labelling
  error plus inverse=2 steal. Evidence out/904/926.

- **One-field T3 (2026-12-09):** the native front-end on `quake_fly_seg`
  refuses: 10/20 connected, cycles p90 3.93 deg, closure 8.18 deg; no evidence
  exported. Q2 is not a world from this footage. The failure now reports the
  refusal, not a missing file. The three-source matrix is complete: Diablo
  rank-1 plane, film-run rank-n ladder, Q2 refused.

- **Units correction (2026-12-09):** the world frame is 4.17 m/unit, so earlier
  "1 cm / 2 cm" shifts were 4.2 cm and the "2 cm holdout" was the 21 cm view
  spacing. True-metre test at the held-out pose: 1 cm 6.5, 2 cm 6.7, 4.5 cm 7.1
  MAE (NCC 0.96) - the <=20 bar at 2 cm is met. Degradation begins at the view
  spacing (21 cm: 23.1), not at 2 cm. `geometry_poses --shift-m` converts metres.

## Carried open backlog (pre-one-field, still open)

- [ ] **10.1 Sound as flux projection (§2 global stratum).** "Light and
  sound are two flux projections of the same K" — no audio task exists in
  this file (out/ MP4s carry silent AAC placeholders). Scope when taken:
  one portal-graph/audition probe reading the same support the renderer
  reads, with a falsifier (sound field must not need a second graph).
- [ ] **10.2 Limit-cycle states (§1, states = attractors).** Actor/material
  states as attractors of guided flow with separatrix crossings — mission
  gates pass today without it; no task names it. Scope when taken: one
  state-law prototype (e.g. guard alert cycle) or an explicit rejection
  with measured rationale, in the 9.2 style.
- [ ] **10.3 ECRS → renderer input (§3 P7 second half).** rheo-geometry/
  relations feed the CLI evidence pipeline and dzog-play reconstruction,
  but rheo-dzog-render still consumes bundles, not ECRS output by data
  flow; material-fit feeding is blocked with 9.3's prerequisite. Track
  here so "orphan status ended" is not overstated.

- [ ] **10.15 Level 2 — relations as a live quotient.** Promote
  `rheo-relations` (planes, regions, apertures, support control) from
  offline evidence plumbing to a level of the live complex: a distinction
  over the one support with its own provenance. Gate (re-unfolding): each
  relation predicts observable pairs at holdout poses (contact,
  reachability, same-surface, aperture crossing) against a shuffled/control
  graph; report F1 and prediction error beside the control. ~1 wk.
- [ ] **10.16 Level 3 — process signatures, torch vs enemy (generator P3
  as a falsifier).** Per region, the temporal signature of the same support
  (appearance residual, occupancy change, motion, support change) fitted to
  a small general vocabulary (static, periodic, monotone, switching;
  attractor + separatrix for reacts-to-observer). Gate: an intervention
  (occlude, move observer, wait) separates an animating level asset from an
  agent with no type label; the fixed family must not fire. Uses cached
  Q2/Doom sequences. ~1 wk.
- [ ] **10.17 Level 4 — counterfactual field rollout.** Apply the
  generator's analysis-by-synthesis to interventions: remove a support,
  move a light, strike a surface; unfold the field forward; score where
  observations exist, label `Predicted` where they do not. Gate: on a
  held-out temporal segment the rollout beats a no-change control on
  occupancy/appearance prediction, every unobserved consequence carries
  `Predicted`. Reuses dzog-solve rollout. ~1–2 wk after 10.14–10.16.

- [ ] **10.6 Sky-emitter carrier decision.** Whitepaper leaves two lawful
  carriers (per-receiver uv visibility atlas vs 64³ occupancy field);
  the world-lattice bake measured wrong (V 0.77–0.86 vs 0.15–0.48). Pick
  by measured V error on the film panels, then the emitter gate re-runs.
  Cost evidence added (8.74): naive per-pixel sky march = 65.9 ms GPU
  p50 at 1080p in demo3d (5x budget) — the carrier must be an atlas/
  occupancy lookup, not a march, before this can ever ship on.
- [ ] **10.7 Leaf-scale surface + section activity (GEN-C5/C6 gaps).**
  Flat leaf panels vs full leaf-scale surface; discrete section presence
  vs per-section activity in the level set. Reconstruction-side
  resolution, recorded so the gaps stay named.
- **Exclude-view holdout instrument (2026-12-09):** `RHEO_EXCLUDE_VIEW=name`
  excludes one view from witnessing at render time. Native check 22.9 vs
  rebuild 23.1. Product (96 views) holdout at 0049: 23.0 (fade off), 36.2
  (fade on) - the radius is set by the ~20 cm spacing, not view count.
  Evidence out/925. Hand-play remains the user's gate.
- **Inverse-views=1 adopted (2026-12-09):** only the nearest view inverse-warps
  (`RHEO_INVERSE_VIEWS`, default 1). Native ladder: true 1 cm 3.5, 2 cm 3.5,
  21 cm holdout 18.7 (below the 20 bar), walk MAE 24.0 -> 9.5. Product neutral
  (23.9 vs 23.0). Density gain -0.55/-0.2 neutral (18.6/18.7). Evidence out/926.
- **Appearance sweep at 21 cm (2026-12-09):** with inverse=1 default, no lever
  beats base 18.7 beyond noise: views 1/6 = 19.2/19.1, slack x4 = 18.6, fade
  22.7, corroboration 21.6, edge guard 25.2, scan-seed 18.7 identical. The
  appearance path is at its measured optimum for this capture.
- **Ladder beyond one spacing (2026-12-09):** with inverse=1, 3-view gap
  (~42 cm) 22.5, 5-view gap (~63 cm) 29.4, tail beyond the fit span 45-52.5.
  Film-run warped excitation boxes: wall correctly low, pillar/bench edges
  false-entity from warp disagreement - not validated. Evidence out/927.
- **Window walk containment (2026-12-10):** real clamped dt, walk speed
  1.4 m/s through the bundle frame scale, and a manifold clamp (2x median
  view spacing, tangential slide) for free movement. Scripted-W walk at
  876x471 now progresses cleanly down the corridor and stops at the surveyed
  end instead of melting through the bench (out/931 -> out/934). Physical
  hand-play judgement remains the user's.
- **Mesh carrier + witness warp (2026-12-10):** the density-march/GPU-warp
  window path fits observed views and melts off-path (clean at spawn,
  melted by x=1.0u), and its witness-cell switches pop (fine-step temporal:
  density max/median delta 96x). The window now prefers a fused mesh
  (`evidence/mesh`, DMESH3: marching-tets surface of the density field,
  gradient normals, witness-baked vertex colour) shaded live by the
  witness law on the exact surface point (room.wgsl `witness_color`,
  depth-agreement, baked albedo fallback). Over-cap meshes (>700k tris)
  silently fell back to churning complex pages (the visible snap);
  MAX_OBSERVED_TRIS raised to 1.4M so the stride-2 surface (1.25M tris)
  renders. Mesh temporal: max/median 3.9x (parallax only), static delta
  0.000. Bundle out/953; walk MP4 out/959. Remaining: close-range facet
  size + field holes at grazing range; density-grid collision is sparse
  where the splat is thin (mesh collision is the next lever).
- **Direction reset (2026-12-10):** team-meeting record
  `docs/brainstorming/2026-12-10-coherent-worlds-direction.md`. Order:
  (0) horizontal mesh collision VERIFIED 2026-12-10 (keyboard-free
  W+strafe on out/963: wedges at radius 0.123 exact tri distance, eye
  height constant, exterior headless renders out/965; G-buffer tearing
  at steep pitch is a separate recorded artifact) + user hand-play
  out/963 still pending; (1) TSDF-fused surface A/B vs density-iso at wk3 (sign/
  contact law, loser recorded); (2) Unknown-honest horizon labelling;
  (3) Diablo counterfactual rollout vs no-change control — the
  settling falsifier for the process layer; (4) synthetic moving-camera
  excitation validity; (5) second 3D capture (blocked on user).
  Surface polish and warp variants are demoted; losers recorded in the
  brainstorming note.
- **Mesh appearance gate (2026-12-10):** four defects found by measurement —
  headless record painted the legacy reprojector over the mesh
  (`RHEO_NO_REPROJECT` control added); the witness depth row was not
  256-byte aligned so the live warp had silently never run (0.2% → 73.7%
  agreement at an observed pose); mesh hits were re-lit as reflectance
  (now declared radiance, field term zero: observed-pose MAE 61 → 18.7,
  NCC 0.93); the synthetic HUD ignored `RHEO_NO_OVERLAY` (bottom-band
  MAE 118 → 16). The native density grid also clipped the observer
  envelope (lo x 0.414 with the first camera at x 0) — `bundle_density.py`
  unions contacts with the camera envelope; `tsdf_mesh.py` fuses contacts
  into a signed-distance surface (98.1% vouched vs 66%). Bundle out/976,
  window walk out/977, progress sheet out/978. Open: the display pass's
  filmic curve still brightens observed radiance ~8% (render mean 149 vs
  137), and contact coverage limits novel poses (midpoint 46.7, +21 cm
  82.0) — the next levers, not geometry.
