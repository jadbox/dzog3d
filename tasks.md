# Tasks

> **Live plan.** Completed Phase 9 and the full measured ledger (8.x–9.42) are
> archived at [`docs/archive/tasks-phase9-2026-12-09.md`](docs/archive/tasks-phase9-2026-12-09.md).
> Measured evidence continues in [`docs/ledgers/progress.md`](docs/ledgers/progress.md);
> new acceptance rows go in that ledger, not here. Design truth stays in
> [`docs/whitepaper.md`](docs/whitepaper.md).

## Mission

Turn a gameplay video into a **playable world**: a field that renders the
footage, a support a body can walk, and a motor that generates lawful
variations of the same world. The renderer is the eye, the body is the bot,
the solver is the breath between them — one loop, not three systems.

## Current measured state (2026-12-09)

- **Engine v3:** landed against its plan; 1080p p95 12.2–13.8 ms; render/lib
  suites green (205 render, 26 ingest).
- **Film-run:** champion full MAE **35.58** (in-renderer density,
  `meshpack/filmrun_density_narrow.rheob`), per-pose 29.1–41.1. Old v2-pick
  champion 33.57; new v2 fuse recipe measured worse (38.07) — kept out.
- **Q2 RTX:** protocol-v2 measurement **26.93**; product all-53-frames
  champion; former coverage-hole pose 121.2 → 21.4.
- **River:** blocked on capture (relIQR 1.173); champions 72.88 honest /
  67.02 median-flagged. Do not substitute.
- **Plateau:** ~25 consecutive carrier/statistic variants measured neutral or
  negative. The remaining loss is capture- and support-side, not solver-side.

## The plan — procedural motors and the interactive solve

Sources: [`2026-12-09-intelligence-and-the-order-of-orders.md`](docs/brainstorming/2026-12-09-intelligence-and-the-order-of-orders.md)
(the route) and [`2026-12-09-procedural-motors-and-the-interactive-solve.md`](docs/brainstorming/2026-12-09-procedural-motors-and-the-interactive-solve.md)
(the mechanism). One sentence: **a world is a motor, not a mesh; the video is
one point of its orbit.**

| Stage | Change | Gate | Falsifier | Cost |
|---|---|---|---|---|
| **A** | Recipe provenance: champion as a rebuildable artifact (fuse, anchor, density, builder env, digest). | One command rebuilds byte-identically. | Any drift from the packed champion. | 0.5 d |
| **B** | One support for look and touch: collision/nav from the same occupancy the density march reads; scaffold labelled fallback. | A body traverses film-run and Q2, contacts ground, passes the observed aperture, returns; visual and collision surfaces agree. | The body only walks when it walks the scaffold. | 1–2 d |
| **C** | Close the loop: `dzog-solve` scores fit cameras through the renderer at the fast tier; step = motor/field move; anytime emit. | Energy decreases monotonically; every iterate renders and walks; determinism at fixed seed. | The in-loop potential does not track the holdout gate. | 1 wk |
| **D** | Motor inference: canonical frame + variation law per family from the relation signature; sample variations. | Variations pass support/relation/novelty gates; the sample passes too. | Variations indistinguishable from the sample (too tight) or violating the signature (too loose). | 1–2 wk |
| **E** | Interactive + play-driven refine: user constraints as potentials; bot coverage as a sampling weight. | Steering one region does not disturb the rest beyond tolerance; play-driven refine improves held-out coverage. | Refinement buys nothing on held-out views. | 1–2 wk |

A–C are the product path. D–E are the "infinite variations" and the
intelligence face. A world A–C produce but D cannot vary is a copy, not a
motor; a variation D produces but B cannot walk is invention.

### First slice (this round) — measured

1. **A — DONE (record).** `scripts/recipe_provenance.py record` writes the
   recipe, commands, env and per-stage digests beside a packed bundle;
   `rebuild --check` replays the chain and compares the packed digest.
   Q2 recipe recorded (`q2_sfm/recipe.json`): fuse 4/0.04, anchor 1.05827,
   density 0.15 m / gain −0.5 / PCT 1.0 / fit-all. Replay found and fixed a
   real bug in the tool (script stages invoked without an interpreter).
2. **B1 — DONE on film-run (kinematic path over the field support).**
   `rheo-play --walk` builds the support from the density section: the seed's
   horizontal panels propose floor planes, the field's coverage chooses one
   (score = seed area × field ground cells), the plane is filled across the
   observed camera envelope (5 m) and eroded by the body radius. Gate line:
   **support 1429 cells, walkable 462, path 47.0 m, max step 0.00 m, min
   clearance 0.50 m, apertures 3, reached true.** Scientific ray check
   through the density: **3% of walk eye points inside geometry, 4% near,
   median first-hit 5.71 m**, walk poses within 1.8 m of recorded views.
   Floor voted at **2.99** (seed 2.90–3.00). Screenshots `out/700–702`.
3. **B1 — Q2 runs but its datum is wrong.** The Q2 walk now builds a 7.0 m
   support (40 walkable, 1 aperture) after fixing the eye-side sign
   (`down_y = −1` puts the eye above the floor; it was below). The scientific
   ray check then reports **60% of eye points inside the density**: the seed's
   base plane (0.03) and the density floor (~1.0/2.0) disagree by ~1 m. That
   is a Q2 bundle datum bug (the v2 product field was built against a
   different gauge than the seed), not a walk bug. Recorded as the next
   convention fix; film-run is unaffected. River remains capture-blocked.
4. **B1 visual limit — measured negative.** The support gate is real, but
   the walk *frames* are not source-faithful: nearest-source MAE 56–68 even
   with capture-follow, and the goal-directed tour shows roof/grazing
   stretches. Cause: the film-run bundle carries no measured depth
   (`evidence/dense` is empty), so novel poses have no observed-radiance
   reprojection; the density alone is a reconstruction surface, not a
   view-synthesis carrier. The champion render at a gate pose remains the
   visual evidence (out/703, 33.55). Recorded; not dressed up.
5. **Next:** carry measured depth (or a surfel radiance warp) in the bundle
   so a walk pose renders observed radiance; then the walk becomes a
   view-synthesis test, and the support gate can be judged beside it. After
   that: dynamic body/collision, Q2 datum fix, stage C.

## Open work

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
- [ ] **10.12 River recapture (BLOCKED on user footage).** Spec +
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
