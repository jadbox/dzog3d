# Tasks

> **Live plan.** Completed Phase 9 and the full measured ledger (8.x–9.42) are
> archived at [`docs/archive/tasks-phase9-2026-12-09.md`](docs/archive/tasks-phase9-2026-12-09.md).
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
1. **Dense-witness radius.** The 30 fps / 80-view film-run build is measured:
   midpoints between ~7.9 cm views **16.4 mean / 12.5 median** (inside the 20
   bar), 3-view gap 41.6. The single holdout reads 33.5, which is *inconsistent*
   with the midpoints and is under diagnosis (frame/pose alignment or a bad
   chain segment) — resolve before quoting the radius.
2. **Continuous walk MP4** through the dense field: 10–20 cm of travel, frame
   jitter measured, no jumps. The first honest free-roam clip.
3. **Hand-play** (user-only): walk `out/874_filmrun_native_clean.rheob` in the
   window; the interactive gate is the last unverified row.

**P1 — the field's signature.**
4. **Excitation channel in the player**: entities as `∂ₜF` (moving residual)
   vs animated world texture (torch) by motion class — dynamics without a layer
   system; demo on film-run (people) and Diablo (monsters).
5. **Provenance view**: tint observed / inferred / hypothesised cells; the
   honesty made visible.
6. **One binary, three projections**: film-run (volume), Raptor (plane),
   Diablo (isometric plane) through the same window and schema.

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

## Current measured state (2026-12-09)

- **Engine v3:** landed against its plan; 1080p p95 12.2–13.8 ms; render/lib
  suites green (205 render, 26 ingest).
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
- **Film-run:** champion full MAE **35.58** (in-renderer density,
  `meshpack/filmrun_density_narrow.rheob`), per-pose 29.1–41.1. Old v2-pick
  champion 33.57; new v2 fuse recipe measured worse (38.07) — kept out.
- **Q2 RTX:** protocol-v2 measurement **26.93**; product all-53-frames
  champion; former coverage-hole pose 121.2 → 21.4.
- **River:** blocked on capture (relIQR 1.173); champions 72.88 honest /
  67.02 median-flagged. Do not substitute.
- **Plateau:** ~25 consecutive carrier/statistic variants measured neutral or
  negative. The remaining loss is capture- and support-side, not solver-side.
- **Appearance (2026-12-09):** the splat warp is retired from the default path;
  the density march's surface crossing is textured by the projected footage
  (gauge **1.690** measured from the field; coverage 64% at gain −0.55, **84%**
  at −0.35; `out/777`). The splat survives only behind `RHEO_WARP_SPLAT=1` as
  the A/B control.
- **Native motor (2026-12-09):** our own Harris+NCC correspondences and the
  normalized 8-point motor recover a pair at **2.79°** rotation error (0.73-unit
  baseline) against COLMAP as oracle; sparse features limit longer baselines.
  Plan and staged gates: `docs/brainstorming/2026-12-09-motor-solver-without-atoms.md`.
  Native chain (`--chain`): consecutive pairs 0.45–2.6°, a **7-view segment at
  3.59° cumulative**; foliage-only pairs are refused by the inlier gate
  (22/162, 16/143, 20/161, 17/148) and start a new segment rather than compose
  a wrong rotor. Classification of the rejected stretch is the next test
  (wind-moved foliage vs. genuine low texture).
  **Dense-flow engine landed** (`crates/rheo-solver`, `rheo-track::flow::
  flow_correspondences`): 8-point/RANSAC/cheirality self-test exact; 20-view
  chain -> **6-view segment 0.67°** with 13 pairs refused; cyberpunk moving
  stretch -> **20/20 pairs admitted, 0.67° cumulative over 20 views (gate <3°
  PASSES)**. The next lever for film-run is a temporal continuity gate or flow
  seeded at corners. Metric translation anchor landed: cyberpunk 21 views
  scale p50 0.87x vs oracle, position RMS 0.33 units; film-run needs its own
  capture factor (1.52x). Loop closure exists but the 1-unit closure edge is
  refused (9% inliers, correction would worsen 0.23 -> 4.75 deg): wide-baseline
  flow is the missing witness. Per-bundle `metric_gauge.json` landed
  (calibrated 0.794 on cyberpunk -> scale p50 0.99x, RMS 0.33); film-run's
  depth witness spreads 0.67-1.73x over 12 pairs, too noisy for a stable
  scalar. Coarse closure reaches 56% support at 160 px but a 3.83 deg residual,
  correctly refused; the chain (0.23 deg) is already more precise.
  Coarse-to-fine flow landed (`flow_correspondences_coarse`): the 1-unit
  closure still yields only 12% inliers at full res, so closure remains
  refused — the edge lacks shared texture at that parallax.
  **GPU window path landed**: offscreen room render + observed colour/depth
  uploads + fixed-point sampling pass; 19.0 fps vs 11.9 fps CPU at 640x360
  (100% GPU-observed). The window now runs the same appearance law as the
  recorded video (`observed_comp.wgsl`). Extended to three witnesses with
  nearest-surface visibility and photometric agreement; 720p: **15.3 fps
  (3 views) / 14.6 (1 view) vs 3.2 CPU** — 4.8x, witnesses nearly free. Near-wall
  stills are field-resolution limited, not witness-limited.
  **Iteration cost cut**: `RHEO_STARTUP_TIMING` exposed 34.3 s of surfel
  voxelisation unused by the appearance path -> lazy (startup 40 s -> ~3 s);
  PNG decode parallel; `RHEO_CONTROL` protocol gives one-process pose/shot
  iteration (`{pose, shot, quit}` -> `.status`). Film-run gauge robust IQR:
  scale p50 1.52x -> 1.00x, position RMS 1.36.

## The plan — the revised route (2026-12-09, Data and the motor of the world)

Sources: [`2026-12-09-intelligence-and-the-order-of-orders.md`](docs/brainstorming/2026-12-09-intelligence-and-the-order-of-orders.md),
[`2026-12-09-procedural-motors-and-the-interactive-solve.md`](docs/brainstorming/2026-12-09-procedural-motors-and-the-interactive-solve.md),
[`2026-12-09-data-and-the-motor-of-the-world.md`](docs/brainstorming/2026-12-09-data-and-the-motor-of-the-world.md).
One sentence: **a video is a path through the world's groupoid of lawful
actions; the world is the motors that generate the groupoid.** A density fit
memorizes one path; it cannot be looked through from another, and it cannot be
played from another state.

| Stage | Change | Gate | Status |
|---|---|---|---|
| **A** | Recipe provenance: champion as a rebuildable artifact. | One command rebuilds byte-identically. | **DONE (record).** Tool found a replay bug (interpreter), fixed. |
| **B1** | One support for look and touch: collision/nav from the same occupancy the density march reads. | Body traverses, contacts, passes an aperture, returns; surfaces agree. | **PASS on film-run** (1429 cells, 462 walkable, 28–47 m, 0.50 m clearance, 4 apertures; rays 3% inside). Q2 datum mismatch recorded. |
| **B2** | **Observation operator / coverage**: one gauge, then the density of observation. | Novel-view MAE on frames the bundle never used; beats the density. | **BOTH WIN (coverage).** Film-run 72-view product (48 + 24 holdout-range, gate picks excluded): gate **16.28**; out-of-capture **23.7 / 16.8 / 45.9** (mean **28.8** vs 37.7 at 48 views and density 33.5); the 0088 tail remains 45.9. Q2 26 views: 9.74; **Q2 47 views (6 gate picks excluded): 13.59, all six novel** (per-pose 13.5/13.2/12.1/18.0/13.5/11.2); the 00058 left-side smear was **density fill** (density-only 21.05 vs full 21.44; left 19.5 vs 20.9) and neighbours reduce it (00058 21.4→**17.95**, left 20.9→16.85). Q2 all-53 product idempotent (00058 1.05). Product 96/53 views: idempotent 3.61/1.05. **Material/light: NEGATIVE** (albedo×shared-light is an identity; mean-colour surfel loses). |
| **B3** | **Action groupoid, minimal**: infer the lawful action set (move/look/open) from support, apertures, observed actions. | From a held-out state, compose an action and predict the next observation; beat no-change. | Not started. First "understands the operation" gate. |
| **D** | **Motor inference**: output an explicit program (PGA motors, planes, apertures, material classes, process laws, variation laws) with provenance; the field is its projection. | Compression (few motors, many views) + held-out re-unfolding; each motor pays rent by ablation. | Not started; the centre of gravity after B2/B3. |
| **E** | Counterfactual and interactive: interventions unfold through the motors; user constraints as potentials. | Predictions beat no-change; every unobserved consequence labelled `Predicted`. | Not started. |

**Measure of progress** (a vector, never a still): compression, re-unfolding,
composition, counterfactual accuracy, provenance honesty. B1 is the first
honest data point: the support composes, the appearance does not.

### Measured so far

1. **A — done.** `scripts/recipe_provenance.py record/rebuild/check`; Q2
   recipe recorded; replay bug fixed.
2. **B1 film-run — pass.** Floor chosen by seed-area × field coverage (2.99,
   seed 2.90–3.00), filled across the observed camera envelope, eroded by the
   body radius. Gate: 1429 support cells, 462 walkable, 28–47 m, 0.50 m
   clearance, 4 apertures, reached. Ray check: 3% inside, 4% near, median
   first-hit 5.71 m.
3. **B1 Q2 — datum resolved: the seed base is a scaffold, the field floor is
   the room.** Bottom-centre DP2 depth at the recorded cameras puts the floor
   at **Y 1.02** (Y-up), eye **0.62**; the seed's largest plane (0.03) is the
   outdoor base, not the corridor floor. Q2 is now packed with aligned views +
   26 depths (`q2_aligned_dense.rheob`, meshpack champion) and gates **9.74**;
   out-of-capture **18.6**. The walk uses the field datum via
   `RHEO_WALK_FLOOR` and the measured eye law (capture median Y − floor). Path
   edges still graze geometry (33% of eye rays <0.25 m); the render face is
   the strong evidence (`out/709–710`).
4. **B1 visuals — negative.** Walk frames 56–68 MAE against nearest source
   even with capture-follow; the density is a reconstruction surface, not a
   view-synthesis carrier. The champion render at a holdout pose remains the
   visual evidence (`out/703`, 33.55).
5. **B2 — film-run walk source-faithfulness and the 0088 tail.** The walk's
   56–69 MAE was a **viewpoint-shift comparison**: the path cell is 0.1–3 m
   from the source view, so the frame is a different view. With
   `RHEO_WALK_CAPTURE=1 RHEO_WALK_SOURCE_POS=1` the walk uses each source
   view's own position and orientation: **3.7 mean MAE (2.6–5.7), 12/12
   matched, distance 0.0** — the product is source-faithful along the capture.
   Free-roam novelty remains the coverage gate. The 0088 tail is partly
   coverage: adding its even neighbours (0082–0094, 0088 itself excluded)
   moves 0088 **45.9 → 41.3** and the out mean **28.8 → 27.3**; the residual is
   a genuine capture hole. Q2 47-view gate 13.59 (all six novel).
6. **B2 — resample fix + the product carries the whole observation.** The
   observed blit was nearest-neighbour (5.68 MAE, jagged stair-steps); it is
   now bilinear (0.08 at native vs the gold frame, 2.65 through the player) —
   `out/708` is the in-capture source resampled correctly. The product bundle
   now carries **all 96 views** (`build_appearance_all.py`) and **96 depths**
   (`dense_section.py`): `filmrun_allviews_dense.rheob` (232 MB) renders any
   registered pose at **3.61** (per-pose 1.5–5.9) — product idempotence. The
   honest novel number stays the 48-view measurement bundle's out-of-capture
   subset (37.7 vs density 33.5). The walk now uses the aligned OBSV directly
   (double pitch-negation removed); its source-MAE is a viewpoint-shift
   comparison, not a novel-view score.
6. **B2 — the gauge fix (real progress).** Two scripts: `dense_section.py`
   packs 48 DP2 depth maps (480×270, metres→world 1.0146); and
   `rewrite_appearance_poses.py` rewrites every observed view's yaw/pitch/roll
   through `pose_of` into the renderer frame. The bundle had stored positions
   in world but orientations in the capture frame — two gauges in one record.
   Result: gate **33.55 → 22.42**; in-capture poses **5.7 / 9.7 / 6.0** (the
   capture's own views are near-idempotent; out/706); out-of-capture
   **31.6 / 36.2 / 45.3** (honest novel mean ≈37.7, still behind the density's
   33.5; out/707). Verdict: the fit face is fixed; the novel face is the
   frontier. A material/light law must beat the density *out of capture*,
   which is the only honest B2 gate.

## Open work

- [x] **10.21a Body free-roam gate — PASS on cyberpunk (2026-12-09).** The
  measured datum (floor 3.10, eye 1.18) plus the obstacle relation (headroom
  blocked mask: holes fill, walls do not) and a 0.8 m support cell gives a
  lawful body route: **12.8 m path, 73 walkable, 4 apertures, reached; 0% of
  eye rays inside geometry, 6% near, median first-hit 12.6 m.** The gaze at
  each supported position follows the nearest capture view (body moves, gaze
  is the footage), giving an eye-level market walk — `out/723_cyber_body_walk.mp4`
  (8 s, AV1 1280x720, AAC), still `out/724`. The 0.5 m cell fragmented the
  street into islands (path 0 m); 0.8 m is the measured body scale for this
  capture. Interactive WASD free-look is the next product step.
  Old note: A 0.4 m
  free-look dolly is **not** a playable world. The gate: a body at the
  measured eye height traverses the field support, stays outside geometry
  (<5% of eye rays inside), passes an aperture and returns; the view at
  unobserved poses is the inferred field, labelled, and remains coherent.
  Cyberpunk measured datum: cameras at Y 1.92, street floor from the
  bottom-centre depth Y 3.34 (field top 3.10), eye 1.18–1.42; the seed's 0.47
  plane is a scaffold. The walk must use the measured datum; `RHEO_WALK_FLOOR`
  is now authoritative (fill across the observed envelope). Video only after
  the gate passes; a negative recording if the one-path capture cannot support
  it.
- [x] **10.21 3D general case — PASS on cyberpunk walk.** `cyberpunk_walk_raw`
  20 s: **relIQR 0.274**, 175 registered views, fuse 1.74M surfels (proxy
  23.84), energy evolution 2 rounds (23.00→18.43), density 0.138 m, 169-view
  product (6 gate picks excluded) **gate 7.59** (per-pose 6.8/7.0/9.2/8.0/7.1/
  7.4), all six truly novel. Best novel result yet and a new modern-game
  family; renders `out/716-717`. Doom 44-54 s control: the 10 s/6 fps window
  failed COLMAP (no initial pair); the audited window needs its original
  extraction (60 frames at 10 fps), recorded as the control re-run.
  Source assessment: `2026-12-09-source-selection.md`.
- [ ] **10.22 Isometric / 2.5D profile (after 10.21).** A different projection,
  not a smaller one: near-orthographic/affine camera, ground-plane prior,
  sprite/actor separation with provenance, 2D navigation, map-coverage gate.
  Candidate Diablo2 desert; Blake Stone is the 2.5D first-person control. Do
  not apply the 3D novel-view gate (category error). Design:
  `2026-12-09-generality-3d-and-isometric.md`.
- [ ] **10.19 B2 — the observation operator (next).** A novel pose must unfold
  observed radiance: carry measured depth (or a surfel radiance warp) in the
  bundle and fit a per-surface material/light law from the views that observe
  it. Gate: novel-view MAE against source frames the fit never used, inside and
  just outside the capture envelope. Falsifier: the law does not beat
  nearest-view reprojection. This is the measured gap B1 exposed
  (`2026-12-09-data-and-the-motor-of-the-world.md`).
- [ ] **10.20 B3 — the action groupoid, minimal.** From support, apertures
  and the player's observed actions, infer the lawful action set
  (move/look/open). Gate: from a held-out state, compose an action and predict
  the next observation; beat a no-change control. First "understanding the
  operation" gate; every motor labelled `Inferred`/`Predicted`.
- [ ] **10.14 One support for look and touch (B).** See the plan table. First
  slice B1 is the kinematic path; the dynamic body and collision on the same
  support follow.
- [ ] **10.15 Level 2 — relations as a live quotient.** Promote
  `rheo-relations` from offline plumbing to a level of the live complex with
  provenance; gate on re-unfolding against a shuffled control.
- [ ] **10.16 Level 3 — process signatures, torch vs enemy.** Per-region
  temporal signature; intervention separates an animating asset from an agent
  with no type label. Uses cached Q2/Doom sequences.
- [ ] **10.17 Level 4 — counterfactual field rollout.** Interventions unfold
  the field; score where observed, label `Predicted` where not.
- [ ] **10.18 Recipe provenance (A).** Pin the champion as a rebuildable
  artifact with a digest. First slice this round.

## Carried backlog (open items from the 12-08 audit)

Audit of `docs/brainstorming/2026-12-07-v3-field-dynamics-plan.md` (§0–§7)
against this file. Verdict: the plan's render-relevant big ideas are
captured — P0 clock, P1 soliton (9.6 interference), P2 ∇S guidance +
wavefront provider, P3 one strike law, P4 GPU expansion/refit default +
density verdict (9.1c), P5 PGA motor/rebase, P6 shared-phase swarm +
escorts (9.4), P7 caps audit (9.5) + scale bench (9.7), probe-gate surgery
(9.8), glass parity (9.9), algebra publish (9.10), falsifiers §5.1–5.6 each
mapped to a landed gate. Three plan ideas were **not** captured anywhere
and are recorded here rather than silently dropped:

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

Also recorded as future consumer, not debt: per-pixel density raymarch
product path (9.1c verdict, whitepaper P4) — partially landed as the
record-path march (9.09–9.35); product-path unification is 10.11 below.

- [ ] **10.14 One support for look and touch (P2 gate; route assessment
  2026-12-09, `docs/brainstorming/2026-12-09-intelligence-and-the-order-of-orders.md`).**
  The density grid is appearance-only; the bot and `NavField` walk
  `scene.panels`, and 9.39 measured those scaffold panels in front of the
  density surface — two candidate surfaces, one to see and one to stand on.
  Derive collision/navigation from the same occupancy the march reads (or
  the TSDF iso-surface of the same evolved field); retire the scaffold from
  the reconstruction path or label it the classical-limit fallback.
  Falsifier: the bot only walks when it walks the scaffold. Gate: free body
  traverses film-run and Q2 bundles, contacts ground, passes the observed
  aperture, returns; visual and collision surfaces agree (no float/clip).
  ~1–2 d on the existing NavField seam.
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
- [ ] **10.18 Recipe provenance (champion as an artifact).** The film-run
  champion's fuse recipe was lost; rebuild under v2 produced 1.26M surfels
  and 38.07 vs the champion's 33.57 at the same picks (9.42). Store the
  recipe (fuse stride/voxel, anchor, density voxel/scale/gain/narrow,
  builder env) with the packed bundle plus a digest; one command rebuilds
  byte-identically. Cheap; prevents a repeat. ~half day.

- [ ] **10.10 Cycle-consistency energy in dzog-solve (groupoid fold).**
  Views compose pairwise as PGA motors; a surfel's position must make
  composed relative transforms around view triangles close (form-only
  invariant, scale-free — the Q analogue for observations). Add as an
  energy term alongside photo/depth (line-search acceptance unchanged).
  Falsifier: film-run proxy improves ≥1.0 at equal rounds vs champion
  law, else closed. Half-day. (All magnitude-statistic variants —
  median, trust, spec, weighted energy — measured neutral 9.19–9.33;
  composition is the structurally different term.)
- [ ] **10.11 Density march product-path unification.**
  In-renderer march vs record-path bypass differ by 6–10 MAE for
  unisolated reasons (step clamp × roll × gamma interplay, 9.29);
  textureLoad in the giant room shader explodes NVIDIA JIT
  (>9 min/35 GiB). Gate first: march-equivalence proof (offline
  Python march vs GPU march same grid/pose, pixel-diff near zero),
  then composite via separate tiny module only (never room.wgsl).
  Deferred-shading of density is future work; merged path first.
- [ ] **10.12 River recapture (BLOCKED on user footage).** New finding: the
  2–18 s window of the existing clip at 6 fps has depth-agreement **relIQR
  0.294** (passes the 0.35 bar; the full-clip 1.173 was misleading), and the
  full chain builds an idempotent 90-view product (in-sample gate 0.54). But
  the honest 84-view novel gate is **102.61**, worse than the old 72.88
  champion: the one-way drone has depth agreement but not angular coverage.
  Capture acceptance must therefore include angular diversity/overlap, not
  only relIQR. The recapture spec stands (sway ±1 m @~0.2 Hz, ≥2 back-and-forth
  passes). `scripts/river_chain.sh`
  is the one-command delivery path: dzog-gen --dense with the relIQR<0.35 guard →
  DP2 depths → fuse → export → energy evolution → field_state → density →
  all-views appearance + depths → gate. Dry-run verified; it refuses the old
  capture (relIQR 1.173). On delivery: `./scripts/river_chain.sh <video>
  <workdir> <out.rheob>`; gate frames under `$RHEO_SCRATCH/gate_<stem>_frames`. Spec +
  acceptance in ledger 9.31: lateral sway ±1 m @~0.2 Hz + ≥2
  back-and-forth passes (heading reversals ≥120°); verified at
  capture by dzog-gen depth-agreement relIQR < 0.35. Chain ready
  (dzog-gen --dense → native DP2 → fuse → energy evolution →
  density grid → full gate). Until then river champions stand:
  coarse density 67.12 (median-flagged) / fine density 71.89 (honest).
- [ ] **10.13 dzog-gen foreign-model ingest regression test.** The
  upright D-conjugation bug (fixed 9.28) distorted re-ingested
  evidence silently (relIQR 1.21 vs 0.17). Add an e2e fixture:
  re-ingest a committed sparse model, assert regenerated-evidence
  relIQR within tolerance of the original. Prevents regression of
  the points-vs-quaternion convention class.

- [ ] **10.9 Holographic field generator (design law, 2026-12-08).**
  Hyper-real reconstruction-from-video must not place parts: the
  generator is one field on one support (pages/density/occupancy as
  projections of a single complex), *evolved* by whole-field updates
  against reprojection error on held-out views — analysis-by-synthesis
  as enfoldment, the renderer as unfoldment (book §15.7: successive
  transformations Tⁿ of one distribution; §15.10: field↔region duality).
  Guardrails: parameters live on the support (texels/pages/cells), never
  per-object placements; the update law is one gradient over the whole
  field; success is measured on holdout poses the generator never saw
  (the empty-wave discipline: inferred never upgrades to observed by
  fitting). Current pipeline (SfM → planes → pages) is the Cartesian
  scaffold: planes are a first projection, not the generator. Scope when
  taken: iterative support refinement loop (surfel/page texels) scored
  by holdout reprojection, seeded from the rebuilt filmrun evidence —
  repeatable per video via `scripts/reconstruct_video.sh`.
  DepthPro2 verdict (8.75): both, asymmetric roles — COLMAP poses/tracks
  (Observed) + DepthPro2 dense metric depth (Inferred initialization,
  replaces-or-A/Bs PatchMatch dense; median ratio to COLMAP depth
  0.53–0.63 with tight IQR = one global scale factor, which DP2 anchors
  absolutely, retiring camera-height gauge guesses). Weights are
  research-licensed: scaffolding for evaluation/distillation, not a
  shipped dependency.
  Solver plan (assessment 2026-12-08, `docs/brainstorming/2026-12-08-generator-field-solver-plan.md`):
  audit verdict — every measured loss sits at a representation
  boundary (sparse points → surfels → TSDF → planes → panels/mesh,
  plus three different scale derivations); the plan removes the
  boundaries: (A) one Rust FieldState (surfel support + PGA motor
  cameras + single gauge), (B) energy-as-loss iteration (form-scale-
  free photometric/depth/smoothness terms, updated by whole-field
  transformations, scored only on holdout observer projections,
  anytime bundle emit), (C) carrier discipline (field record canonical;
  mesh/occupancy/panels are regenerable projections), (D) digest-keyed
  stage caching (theme fit 130 s/build is the top target).
  Perfect-solution session (brainstorming 2026-12-08,
  river-field-perfect-solution): decided order — (1) finish PatchMatch
  test via stereo_fusion (falsifier: river fuse proxy <53.0 within 2h
  else avenue closed), (2) median-meet depth vote in dzog-solve
  (falsifier: film-run proxy ≥1.0 at equal rounds), (3) capture
  observability metric in dzog-gen. View-graph smoothing deferred.
  Speed decision (brainstorming 2026-12-08, iteration-speed): two-tier
  gating with labelled projections (fast steering tier disjoint from
  acceptance poses, τ≥0.80 guard — measured τ=1.0), digest-identity
  caching all stages (repeat build 9.8s), `dzog-gen --fast`
  geometry-only bundles; the unified warm-renderer solver loop is the
  next architecture step (Neon Q3 shape priced 2–3d).
  Decision order (brainstorming 2026-12-08, generator-carrier-speed):
  (1) mesh carrier — TSDF iso-surface triangles as `evidence/mesh`
  section → ObservedGeometry via existing BVH trace (per-triangle
  albedo, normal.w=-1 bypasses material slots); falsifier: holdout
  MAE < 60 vs panels' 72.21. (2) TSDF section recorded in-bundle as
  the evolved field's canonical form; in-shader march gated on (1)
  plateauing. (3) Digest-keyed stage caching (theme/exposure) for
  5–10x iteration. Capture density remains the unpriced variable
  behind all three.

- [ ] **10.8 Tech-demo showcase of the book's insight (assessment
  2026-12-08, ledger 8.73).** Verdict: dzog already embodies the
  Undivided Universe ontology measurably — Madelung ψ=R·e^{iS} on
  bricks, guidance p=∇S (direction_from/wavefront), Q form-not-magnitude
  (degree-0 falsifiers), active information (field carries phase,
  bodies book energy; strike-law reaction split), common-pool wholes
  (shared-phase swarm, capture/fission strike law), double solution
  (soliton + pilot phase, interference measured 9.6), observer as
  idempotent (PGA motor camera), empty-wave discipline (provenance
  labels never upgrade), pre-space regions/contact primary, observed
  BVH as classical limit. What a viewer cannot see is any of it: the
  product render shows a game scene, not the field. Showcase gaps:
  - [x] Two-slit Q landscape + ∇S trajectories (book Fig. 3.1/3.2):
    `--twoslit` probe, out/626 (guided contrast 1.000 vs classical
    0.071; `rheo_dzog::bohm` kernel + tests).
  - [ ] In-product field visualization in the tour (phase/Q/guidance
    overlay on the live scene, swarm carrier made visible).
  - [ ] Amplitude-invariance visual (field ×2, identical paths —
    falsifier #14 as a watchable demo).

Renderer-realism upgrades listed in the whitepaper but not yet tasked
(user-prioritised 2026-12-08 over new features):

- [x] **10.4 TAA default decision — DECIDED AGAINST (8.72).** Still-frame
  probe passes (on 1.683 < off 2.025; whitepaper's 2.233/1.804 predates
  the probe's relief control), but the new motion arm (48-frame dolly vs
  2x reference) measures TAA 2.132 ≈ FXAA 2.113: accumulation keys on
  camera+static key, so live motion/flicker resets it every frame and it
  degenerates to unfiltered renders. Default stays off; TAA remains the
  opt-in still-frame/photo tool. Revisit only with velocity-reprojected
  history (a different accumulation, not a default flip).
- [x] **10.5 relief_reflections default evaluation — DONE (8.74).**
  Bench GPU p50 relief-only 13.05 ms vs base 13.03 ms (cost-neutral);
  default flipped on in RoomOptions; fixture still 0 px. Visual effect
  in demo3d is nil (synth-metallic surfaces only; chrome ball is a
  primitive), so the flip is for corpus/reference parity, not demo look.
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
- **Multi-witness fill (2026-12-09):** debug marker proven with a forced-green
  control (85.5%). Five disocclusion-target poses and a 120-frame lateral window
  walk all show **0% extra-witness fills** on film-run: the 96-view path samples
  every ~0.2 m, so the nearest witness always lands. Unshown on this capture;
  needs a sparser or between-paths capture.
- **GPU witness branch correction (2026-12-09):** debug level 2 shows 61% of hit
  pixels failing at the raw depth sample (arrays 98.3% valid), and level 1
  shows 85% no-witness: the GPU observed pass is mostly falling back to the
  density scene. It is now opt-in (`RHEO_GPU_OBSERVED=1`); the CPU inverse warp
  is the default. The chain reached 80 cyberpunk views at 4.23 deg, scale p50
  1.00x, position RMS 3.23.
- **GPU witness bug (2026-12-09, open):** depth textures verified valid
  (98.3%); debug levels 2/3/4 return identical frames despite Rust confirming
  the uniform value, so the instrumentation is untrustworthy and the 61%
  raw-depth figure is withdrawn. The GPU pass remains opt-in; the CPU inverse
  warp is the product. Next: a single-fragment uniform test and a per-pixel
  su/sv/depth comparison against `project_field_observed`.
- **GPU witness bug CLOSED (2026-12-09):** root cause was the witness uniform
  layout (per-view written, per-field declared) plus a BGRA capture swap. After
  the fix: bounds failures 60.9% -> 30% (genuine out-of-frustum), 3 witnesses
  fill **0.83%** of hit pixels (1-view control 0.77% bounds failures); 17.6 fps
  at 640x360, 13.6 at 720p. The pass is default again; the blue bench was the
  capture swap.
- **Window threshold honoured (2026-12-09):** the window ignored
  `RHEO_DENSITY_GAIN` and rendered at the stored -0.55 (11.1% background at
  720p). Same override as headless now: -0.35 -> 4.16% background; -0.12 ->
  1.62% but inflates the canopy. Layer split at spawn: density misses 4.17%,
  witness failures 0.58%, extra-witness fills 1.07%. Next: depth-field ray
  search for density misses; edge-aware seeding at discontinuities (bench slat
  tearing is the visible case; the bench's flat tan is the source's).
- **Density-miss ray search (2026-12-09):** CPU inverse warp searches the
  nearest depth field along miss rays (scan + bisection): coverage 92.6% ->
  99.2%, MAE 12.86 -> 11.49 at view 0001; pose-34 background 2.2% -> 0.43%.
  GPU port landed (window exact-bg 4.16% -> 1.09% at 14.8 fps). OverWatch2.mp4 scan NEGATIVE (median 0.0 px/s; spikes are
  round-end cuts, out/828): Overwatch still needs a walking capture.
- **Edge guard measured (2026-12-09):** rejecting discontinuity-straddling
  witness samples improves overall MAE (35.59 -> 33.54) but worsens the bench
  gate (mean 41.14 -> 43.69, background 0.97% -> 3.07%, visually more torn).
  Opt-in only (`RHEO_EDGE_GUARD=1`). Next bench law: scan-seeding from the
  first depth-field crossing along the ray.
- **Scan-seeding measured neutral (2026-12-09):** edge suspects are 59% of
  pixels and 99.9% reseed successfully, yet bench MAE is unchanged
  (41.14 -> 41.15) - both seeds converge to the same surface because the
  witness depth ramp (480-wide) is the limiter, not the seed side. Opt-in
  (`RHEO_SCAN_SEED=1`). Next bench lever: 960-wide depth in the bundle.
- **COLMAP retirement plan + first stage (2026-12-09):**
  `docs/brainstorming/2026-12-09-retire-colmap.md`. Stage 1 exporter
  (`motor_chain --write-evidence`) landed and correctly refuses partial chains;
  Q2's native chain fragments (33 segments / 40 views, depth gauge p50 92.7x),
  so no native evidence yet. Falsified: 960-wide depth for the bench (no gain).
  New tool: `rheo bundle set` (single-section replace, 2.2 s).
- **Adaptive flow basin (2026-12-09):** `motor_chain` tries fine flow then
  pyramid (factor 2, 3) per pair, admitting only what clears the support gate.
  Q2's walking segment (frames 55-74, ~0.57 units/frame) still fragments
  (9 segments, 10-view best, 14.24 deg); film-run unchanged. Native evidence
  export remains blocked by matcher quality on repetitive/low-texture
  corridors, not basin width.
- **NCC matcher + cheirality (2026-12-09):** gradient-normalised NCC (flow as
  the guess only) lifts Q2 inlier ratios 11-19% -> 28-46% and admission to
  12/19; cheirality >= 0.60 now required. Coarse-path pyramid bug fixed
  (O(points x image) -> precomputed): runtime 4:10 -> 9.6 s (25x). Still no
  20-view contiguous span (Q2 11 views/13 deg; film-run 9/4.8). Next: 3-frame
  consistency for the step rotation.
- **NCC score bug + certification (2026-12-09):** NCC scores (correlation in
  [0,1]) failed the shared `score > 1.0` filter, so the NCC path was silently
  dead and the chain always fell back to coarse flow. Fixed. Q2 now 12/19
  strong, longest 10 views; certification added (`--certify`) but 0 pairs
  certified where neighbours were not both strong. Drift improved (Q2 13.04 ->
  9.65 deg; film-run 1.78 deg over 9 views). 20-view gap still open: pair
  estimates are bimodal.
- **Joint 3-view rotor + closure gate (2026-12-09):** weak pair := strong
  lead x strong skip-2 composition, with a seeding bug fixed (weak pairs were
  pre-seeded, faking contiguity). Q2: 12 strong, 0 jointly solved, 10-view run,
  closure 8.37 deg -> REFUSE. Film-run: 6-view run, closure 7.03 deg ->
  ACCEPT (too short). Weak pairs are clustered, so composition-based joint
  correction cannot fire; the next step would be true joint estimation of all
  three rotors.
- **True joint estimation (2026-12-09):** geodesic rotation averaging over
  consecutive + skip-2 edges with a connectivity gate and an independent
  endpoint closure. Q2: 15 edges but largest component **10 of 20**; film-run
  **6 of 20**. Averaging refuses to run on disconnected support - the blocker
  is matcher support on the failing pairs, not the estimation scheme.
- **Exposure-normalised fusion FALSIFIED (2026-12-09):** set intersection of
  two matchers is meaningless (agreed 7 of 759/325); same-point support
  filtering drops support (Q2 12 -> 7 strong edges, component 10 -> 7).
  Chain stays on plain NCC; fused path kept as a labelled experiment. The
  disconnected-component limit (Q2 10/20, film-run 6/20) stands.
- **Descriptor matcher family (2026-12-09):** multi-scale Harris + 4x4x8
  gradient-histogram descriptor, ratio 0.8 + mutual NN, unioned with flow/NCC.
  Support improves materially: film-run component 6 -> 13 of 20 views (run
  6 -> 11), Q2 10 -> 11 (21 edges). Still no connected 20-view graph; the
  averaging gate correctly refuses. Next: skip-3/4 edges.
- **Skip-3/4 edges (2026-12-09):** admitted by the same gate; Q2 5 long
  edges (26 total, component 11/20), film-run 7 (29 total, component 14/20,
  was 13). They add support but do not bridge the 6-view gap; no connected
  20-view graph, so native evidence still refuses.
- **Invariant descriptor FALSIFIED (2026-12-09):** 3-octave + orientation +
  rotated grid reduced Q2 support (edges 26 -> 18, component 11 -> 9,
  long edges 5 -> 1). Upright descriptors restored; the invariant matcher is
  in git history and recorded. Invariance costs keypoints on thin texture.
- **Corroboration diagnostic (2026-12-09):** corroboration moved pose-27 bench
  60.95 -> 57.83 but regressed the observed pose 14.01 -> 17.12; the identity
  exemption restored the observed pose (13.93) and removed the gain. The bench
  gain came from rejecting the identity witness, i.e. the inverse warp is not
  pixel-exact at a registered pose. Opt-in (`RHEO_CORROBORATE=1`); fix the
  registered-pose alignment first.
- **Registered-pose alignment (2026-12-09, open):** identity ray map taken for
  99.3% of pixels, half-pixel convention corrected; observed-pose MAE stays
  13.9 vs the blit's 3.69 and the diff is a pure edge map -> sub-pixel shift,
  cause unidentified. Next: dump one pixel's su/sv/colour index beside the
  blit's.
- **Double-roll FIXED (2026-12-09):** single-pixel dump showed projection ==
  blit coordinates; the bug was the sample-side roll applied on top of the
  player's post-warp roll. Removed: observed MAE 13.90 -> 10.35, pose-27 bench
  60.95 -> 50.43, overall 44.13 -> 35.97. Corroboration neutral after the fix,
  stays opt-in.
- **Residual observed-pose gap (2026-12-09, open):** coverage 99.3%, fallback
  0.0%, coordinates and roll ruled out; projection-vs-blit differs by 11.4
  with a left-to-right gradient. Next: per-column index dump at both edges.
- **Observed-pose residual closed as not-a-sampling-error (2026-12-09):** the
  per-column dump shows the warp samples and writes the exact source byte at
  both edges (fx 0.000). The projection-vs-blit difference is a path
  difference (blit vs warp+SSAA/rotation). Future gates should compare
  projections to projections, not to the blit. Roll fix stands (bench 60.95 ->
  50.43, overall 44.13 -> 35.97).
- **Support bridging DECISIVE NEGATIVE (2026-12-09):** skip-5..8 edges admit
  zero on Q2 (component stays 11/20) and lift film-run only to 15/20. The gaps
  are observational; no connected 20-view graph exists on these clips, so
  native evidence export correctly refuses. The remaining path is a capture
  with continuous texture across the gaps.
- **Projection-to-projection gate (2026-12-09):** appearance acceptance now
  compares projection variants and the registered-pose source; the blit is
  retired as control (different pipeline, 11.4 path difference). Under it:
  base bench 50.43 / overall 35.97; corroboration 51.45 / 35.77 (wash, kept
  off); miss-search no effect at a registered pose. Projection-to-projection
  differences 0.9-2.0 counts.
- **Capture triage tool (2026-12-09):** `scripts/triage_capture.sh` reports
  camera motion and the native support span in seconds. Overwatch practice
  range: STATIONARY (0.00 px/s) in 0.6 s. Film-run: INGEST, 24-view span in
  6.5 s. Refuse a clip before ingesting it.
- **Triage scratch on disk (2026-12-09):** the first all-sources batch filled
  `/tmp` (32 GB tmpfs) and failed silently. Workdirs now live under
  `RHEO_SCRATCH` and are removed per clip; 26 GB of stale tmp cleaned.
- **Corpus triage (2026-12-09):** all 47 sources judged. INGEST 3
  (film-run 24 views; raptor_320x240 24; raptor_full 22), FRAGMENTED 14,
  STATIONARY 28 (including both Overwatch clips, Pac-Man, Blake, UT99, Doom,
  Diablo2, Q2 captures). The only new ingestable world is Raptor, a 2D
  scroller needing a flat-plane profile. Table:
  `docs/ledgers/capture_triage_2026-12-09.md`, summary `out/840`.
- **Raptor plane world (2026-12-09):** `scripts/plane_mosaic.py` recovers the
  scroll (4.92 px/frame) and accumulates the plane by median: 346x813 px,
  95.2% coverage, 27 obs/pixel, residual 5.14. Mosaic, novel view and a 4 s
  pan MP4. Sprites are residuals (removed), leaving the terrain. Next: a 2D
  bundle profile so the player can free-roam the plane.
- **Raptor plane free-roam (2026-12-09):** `rheo-plane` renders novel camera
  positions over the plane (bilinear, clamped): `--poses` or `--pan`. Roam MP4
  320x720 4 s; novel views out/843-844. Dedicated 2D player, not yet a bundle
  section of the main player.
- **Raptor as a bundle (2026-12-09):** `plane/mosaic` + `scene/plane` sections;
  `rheo-play` branches before 3D seed validation, free-roams by translation via
  the ordinary `--poses/--record-video` interface. Bundle out/845, MP4 out/846,
  still out/847. `--window` refuses explicitly (not implemented).
- **Full Raptor plane + raptor.mp4 support (2026-12-09):** bounded 24-slot ring
  in `plane_mosaic.py`; 300-frame reconstruction -> **348x2033**, 93.9%
  coverage, 34 obs/pixel, residual 6.21 (bundle out/849, roam out/850).
  `raptor.mp4`: 39/40 connected support (169 edges) after relaxing the
  averaging gate to the largest component, but no direct endpoint estimate, so
  it remains uncertified.
- **Cycle certification (2026-12-09):** independent closure from skip-2
  triangles. film-run **20/20 connected, p90 1.03 deg -> CERTIFIED** at
  480-wide; raptor.mp4 19/20, p90 0.10. The streaming chain still fragments
  (3 segments) so `--write-evidence` refuses; exporting the averaged component
  (rotors + depth translations) is the next build.
- **Certified-component exporter (2026-12-09, pending):** first inline attempt
  landed in the wrong scopes and was reverted (no regression). Certified state
  re-verified: film-run 20/20, p90 1.64. Next: implement as a separate
  function `export_certified(edges, estimates, intrinsics, frame_size,
  depth_root, gauge)` -> JSON, called after the graph build.
- **Native evidence + COLMAP-free bundle (2026-12-09):** `export_certified()`
  writes evidence from the cycle-certified component (spanning tree, averaged
  rotors, metric depth baselines, depth back-projected geometry).
  `dzog-gen --solver native --evidence PATH` skips SfM. Film-run: 20 cameras,
  61,816 points, rotors vs oracle mean 0.58 deg; bundle out/854 in 18 s;
  registered-pose MAE 3.07 vs source; walk out/856. Native gauge stays 1.0
  (measured); the observer-height law is the scale-free fallback.
- **Plane window path (2026-12-09):** `plane_window.rs` presents a plane bundle
  as one texture + one camera; W/A/S/D move the observer, the pose clamps to
  the observed extent. `--window` routes plane bundles there (no refusal).
  Shot path uses an offscreen target, so an occluded window still renders.
  Verified: shot vs mosaic crop correlation 0.999 (out/858-860). Keys are wired;
  hand-play remains user-only.
- **Native field gate: NEGATIVE (2026-12-09).** The 3.07 registered-pose MAE
  was the identity blit. Field-only is 60-71; a 1 cm offset gives ~89; tail
  holdout 103, interior holdout 84. Adjacent views' depth clouds overlap 1-3%,
  so the native relative translations (or depth-to-pose convention) do not
  co-register the measured surfaces. Certified rotors and support graph are
  real; the field geometry is not. Next: recover the relative-translation
  convention against the depth overlap diagnostic.
- **Product field continuity (2026-12-09):** blit-free (`RHEO_FIELD_AT_OBSERVED=1`)
  film-run product 9.6 MAE at observed poses and **9.6 at +1 cm**; Q2 RTX 3.5 at
  observed and 23.6 at +1 cm. The field renderer is validated on both products;
  the native bundle (71 -> 89) is the failure, not the player. Evidence:
  out/867 (Q2), out/868 (film-run).
- **Depth-consistency instrument (2026-12-09):** `scripts/depth_consistency.py`
  compares back-projected depth of view A against view B's own depth. Native
  evidence 84% within 15% (median 3.5%), COLMAP oracle 93% (5.0%), convention B
  worse. The native poses/depth co-register; the earlier 1-3% voxel verdict is
  retracted. The bundle still fails the 1 cm gate, and yaw+pi restores a
  coherent scene, so the fault is the bundle's pose frame (upright quaternion
  composition / seed appearance forward), not the evidence.
- **Native field, geometry poses (2026-12-09):** COLMAP and native camera
  paths agree at scale 1.24, 0.23 m RMS. Carrying the tuned evolved field into
  the native frame and posing from the geometry convention makes the field
  continuous (54.3 -> 54.1 at +1 cm, delta 0.2; seed poses were blur -> 89).
  Faithfulness 54: the appearance views still carry the seed's orientation.
  Conjugating the evidence quaternions is a no-op (same cache digest), so the
  fault is the seed's align/forward, not the exporter.
- **Native film-run FAITHFUL and continuous (2026-12-09):** after carrying the
  tuned field into the native frame, posing from the geometry convention,
  rewriting the appearance poses to it, and adding the missing
  `evidence/dense`: 8-pose field MAE **15.8** at the pose, **14.2** at +1 cm
  (median |delta| 0.30, seven of eight under 0.7). Window opens the bundle (density grid 438x98x223).
  Bundle out/872, gate out/873. The three corrections are post-hoc scripts;
  folding them into the seed/dzog-gen is the next build.
- **Native pipeline self-contained (2026-12-09):** `dzog-gen --solver native`
  now folds the four corrections (geometry appearance poses, `evidence/dense`,
  field carry, density rebuild). One clean command reproduces the gate:
  8-pose field MAE 15.8, +1 cm 14.2, median |delta| 0.30, 15.9 s. Bundle
  out/874. Q2's +1 cm failure is observational: its own evidence+depth
  co-register at 16% (median 51%), i.e. its frames are not a continuous
  observation. Hand-play remains user-only.
- **Novel-excursion radius (2026-12-09):** the clean native world is coherent at
  +0.1 m along the path, but a true 4-frame interior gap (~10 cm) gives MAE 47.1
  / NCC 0.48 and the tail (0.1-0.4 m past the span) gives 46-70. So the field
  interpolates within a few cm of an observation and does not bridge 10 cm. The
  appearance witness radius and the 0.119 m density voxel are the limiter.
  Evidence out/877-879.
- **Gap: field vs witness (2026-12-09):** building the density from the native
  depth fields (not the carried COLMAP field) improves the 10 cm gap from
  47.1 to 37.5 MAE (NCC 0.48 -> 0.64); a 0.06 m voxel gives 37.1/0.65.
  Witness count (2-8) and a new `RHEO_WITNESS_SLACK` (2-8x) are near no-ops;
  depth holes are 0.0-0.4%. The remaining limiter is the radiance fallback
  (voxel colour where no view vouches), not the field resolution.
- **Midpoint interpolation (2026-12-09):** 19 poses between consecutive
  geometry views score mean 29.3 / median 23.2 MAE against the nearer source
  (which is 1-1.5 cm away, so parallax-inclusive). The world interpolates along
  its observed manifold ~20-30 MAE and degrades to voxel colour where coverage
  is absent. The limiter is coverage, not resolution.
- **Coverage-aware warp fallback (2026-12-09):** per-pixel best in-bounds
  projection when no view vouches by depth (`RHEO_NO_WARP_FALLBACK=1` control).
  Fires on 2.0% of the 10 cm-gap pixels; gap 37.1 -> 36.5, midpoints 29.3 ->
  28.1, tail unchanged. Only 10% of gap pixels project into any view, so the
  floor is observation coverage, not fallback or resolution.
- **Dense-coverage free-roam (2026-12-09):** 96-view product, 95 midpoints:
  MAE 30.7 / NCC 0.65 (depth test off 30.6, no change); continuity between
  midpoints 0.2 m apart NCC 0.47; excursions non-monotonic (0.36/0.54/0.37).
  The midpoint score is parallax-inclusive; true fidelity remains the held-out
  pose (1 cm 15.8, 10 cm 36.5). Dense coverage does not cure free-roam: the
  appearance still selects-and-warps rather than synthesising a blend. Next
  structural lever: multi-view depth-warped synthesis with disocclusion.
- **Multi-view blend tested (2026-12-09):** `RHEO_FIELD_SYNTH` adds every
  vouching depth-warped view to the pixel. Midpoints 33.2 MAE / NCC 0.62 vs
  single-witness 30.7 / 0.65: naive averaging ghosts. The single witness stays
  best; true synthesis needs per-view forward warping, hole filling and a
  consistency vote, not a weighted average.
- **Synthesis votes rejected (2026-12-09):** weighted average 33.2, median-range
  vote 38.4, single witness 30.7 MAE on 95 midpoints. No weighting of
  back-projected samples beats selecting the minimum-error view; the next
  attempt must be a separate forward-warp pass with per-view hole filling, and
  the evaluation must use held-out ground truth (the nearest-source metric
  structurally rewards selecting that source).
- **Forward-warp synthesis built and measured (2026-12-09):** `synth.rs` pushes
  each view's depth+radiance into the target (z-buffer, 4 cm agreement blend,
  hole fill); self-warp covers 82.5% at a known pose, so the warp is right. On
  95 midpoints it scores 38.7 MAE vs the single witness's 30.7. Averaging,
  voting and forward warping all lose to selection: the limiter is depth
  precision (0.119 m) relative to the 0.1 m offset, not the compositor.
- **Depth resolution ruled out (2026-12-09):** full-resolution `evidence/dense`
  changes the 10 cm gap by 0.5 (37.1 -> 36.6) and the 95 midpoints by 0.0
  (30.7). Fidelity ladder: 1 cm 15.8, 2 cm holdout 26.9, 10 cm gap 36.5, tail
  46-70. The limiter is depth accuracy (~3.5-5% range) and coverage. Free-roam
  needs refined multi-view depth, a larger build.
- **Per-view depth scale calibration (2026-12-09):** `depth_calibrate.py` solves
  per-view log scales from pairwise range ratios (spread 0.68-1.51, pair
  residual 2.1%). Applied it moves the 10 cm gap 36.6 -> 35.8 but worsens the
  2 cm holdout 26.9 -> 29.1: the scales absorb pose differences, not a true
  bias. Not adopted. Remaining error is per-pixel depth noise + coverage;
  removing it needs PatchMatch/BA depth refinement.
- **MVS depth refinement tested (2026-12-09):** plane-sweep per pixel (7 scales,
  3 neighbour images) updates 2-6% of pixels and does not improve the gates
  (2 cm holdout 28.3 vs 26.9; gap 36.6 vs 36.5). Corrected the per-view
  calibration projection (R vs R^T): scales 0.967-1.073, pair residual 0.2%,
  but the 2 cm holdout is 27.7 - still not better than baseline. Range bias is
  not the limiter; the appearance's spatial fidelity and the 0.119 m field
  against 2 cm of pose change are. Previous turn's calibration figures are
  corrected.
- **Local sub-2 cm field tested (2026-12-09):** 0.03 m voxels cropped to the
  path give the 2 cm holdout 29.5 MAE (vs 26.9 at 0.119 m): the measured
  surfels are too sparse to fill finer cells. Every depth/field lever is now
  measured and exhausted; the appearance needs denser measurement or a
  different synthesis.
- **Dense-surfel field tested (2026-12-09):** 0.06 m with stride-2 surfels
  (10% occupancy) gives the 2 cm holdout 28.4, still worse than the 26.9
  baseline. The 2 cm floor (~27) is the architecture and measurement, not a
  field knob. The depth/field/appearance axis is exhausted.
- **Diablo isometric plane world (2026-12-09):** both clips have zero camera
  shift. `iso_world.py` builds the background plate by temporal median (10.2%
  entity pixels), rectifies by the 2:1 isometric inverse to a top-down plane,
  and pans a virtual camera over the observed patch. Plane bundle out/898
  (960x461), window shot out/899, artefacts out/896. A plane world, not a 3D
  reconstruction; the stationary player survives the median.
- **Diablo depth probe (2026-12-09):** DepthPro2 on 8 frames returns a flat
  ~20 m ground plane (median 20.08, MAD 0.22, 75% within 5%) with no entity
  relief. The model works but yields no volume: a fixed orthographic camera
  has no parallax, so depth is a plane, not a measurement of relief.
  out/900, `scripts/iso_depth_probe.py`.
- **Uniformity direction (2026-12-09):** no profiles/authors. One field, one
  propagator, one energy: observations are constraints of different rank;
  a plane is the minimal-curvature solution of a rank-1 constraint set; layers
  are temporal residuals (excitations). Plan: (1) author the Diablo plane as a
  one-sheet field *through the existing field path* and require NCC >= 0.99
  vs the mosaic; (2) if it passes, delete plane/mosaic, scene/plane,
  rheo-plane, plane_window and the plane branch; (3) then the relaxation
  solver. Note: docs/brainstorming/2026-12-09-one-field-one-propagator.md.
- **One-field T1 PASS (2026-12-09):** the Diablo plate compiled as a one-sheet
  field (density + one observation + constant depth) renders through the normal
  field player at MAE 0.0 / NCC 1.000; a +0.5 unit camera move shifts it exactly
  50 px (MAE 0.73), +0.2 y exactly 20 px (MAE 0.64). The plane is the rank-1
  solution. Evidence out/901-903; plan tasks_1field.md.
- **Native front-end, COLMAP out of the default (2026-12-09):** `dzog-gen`
  defaults to `--solver native`; a bare video runs frames -> DepthPro2 ->
  cycle-certified chain -> evidence -> direct density, one command, 45 s.
  Film-run 6 s window: 20 views, oracle false; field 8.6 at 8 poses, 11.5 at
  +1 cm (better than the carried-field 15.8/14.2). Deleted the carry and
  colmap-only scripts. Remaining: T9, deleting the legacy COLMAP ingest code.
- **One-field T2 (2026-12-09):** native build ladder 1 cm 8.6/11.5, 2 cm holdout
  23.1, 10 cm gap 30.6, midpoints 29.2 — better than the archive (26.9/36.5) on
  every rung, with one law, no oracle, no branch. The 2 cm bar (20) is not met.
  Evidence out/904.
- **One-field T3 (2026-12-09):** the native front-end on `quake_fly_seg`
  refuses: 10/20 connected, cycles p90 3.93 deg, closure 8.18 deg; no evidence
  exported. Q2 is not a world from this footage. The failure now reports the
  refusal, not a missing file. The three-source matrix is complete: Diablo
  rank-1 plane, film-run rank-n ladder, Q2 refused.
- **T9 stage A (2026-12-09):** dzog-gen is native-only; `--solver colmap`, the
  SfM branch, SparseOptions and the HUD-mask extraction are deleted (99 tests
  pass). The legacy rheo-ingest/CLI deletion is being applied by a delegated
  sweep.
- **T9 B/C (2026-12-09):** COLMAP deleted from the code: `rot.rs` extracted;
  `colmap/sfm/dense/tsdf.rs` gone; ingest verbs and
  `evaluate active-views-occluded` removed; `rheo-ingest` dep dropped from
  dzog-play. `grep colmap crates` empty; 12 + 19 + 3 + 99 tests pass;
  +12/-2626.
- **T7 done (2026-12-09):** plane profile deleted (rheo-plane, plane_window,
  plane/mosaic + scene/plane, the play.rs branches, build_plane_bundle). The
  one-sheet compiler writes a minimal scene; Diablo 960x461 and Raptor
  348x2033 both render at MAE 0.0 / NCC 1.000 through the ordinary field
  player, and the pan is the exact projection shift. Evidence out/905-907.
- **2 cm compositor sweep (2026-12-09):** confident forward warp (>=K agreeing
  views; hatching removed) scores 23.9-30.1 at the 2 cm holdout vs 23.1 for
  single-witness selection. The 2 cm floor is depth accuracy (3.5-10 cm error
  against a ~10 px parallax), not the compositor. Evidence out/908.
- **Matrix closed at 2 cm (2026-12-09):** calibrated and MVS-refined depth with
  the confident synthesis score 27.9-30.1, worse than raw-depth synthesis 23.9
  and selection 23.1. No operator/depth combination reaches 20 at 2 cm. The
  whitepaper now states the field's measured interpolation radius.
- **demo3d after T7 (2026-12-09):** `--fixture` exit 0; 1280x720 p95 6.27 ms,
  delta 0.44, noise 3.00; parity/base/stream/leave-return 0 px, chroma 0.
  The tech demo is deterministic and unaffected by the plane-profile deletion
  or the COLMAP purge. out/demo3d_fixture.png.
- **Units correction (2026-12-09):** the world frame is 4.17 m/unit, so earlier
  "1 cm / 2 cm" shifts were 4.2 cm and the "2 cm holdout" was the 21 cm view
  spacing. True-metre test at the held-out pose: 1 cm 6.5, 2 cm 6.7, 4.5 cm 7.1
  MAE (NCC 0.96) - the <=20 bar at 2 cm is met. Degradation begins at the view
  spacing (21 cm: 23.1), not at 2 cm. `geometry_poses --shift-m` converts metres.
