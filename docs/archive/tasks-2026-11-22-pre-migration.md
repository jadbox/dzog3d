# Tasks — Scientific ECRS Program

**Active plan, 2026-11-22.** The ECRS pilot is archived at
[`docs/archive/tasks-2026-11-22-ecrs-pilot.md`](docs/archive/tasks-2026-11-22-ecrs-pilot.md).
The generator is now a **probabilistic inverse projection**: evidence with
covariance → relation grammar → posterior over families → held-out predictive
likelihood. Read
[`docs/brainstorming/2026-11-22-scientific-ecrs.md`](docs/brainstorming/2026-11-22-scientific-ecrs.md),
[`docs/brainstorming/2026-11-21-evidence-constrained-generator.md`](docs/brainstorming/2026-11-21-evidence-constrained-generator.md),
and [`migration.md`](migration.md).

The pilot proved the plumbing. It did not prove the inference: the family,
bands and wall planes were hand-measured, the fit was a scalar appearance
score, the wall family was changed after seeing the failure, and the 2D lift
was synthetic. No more hand-fit constants.

## Baseline (pilot, frozen)

- `film-run.mp4` SfM: **64/64** frames, **19,854** points, **0.466 px** median;
  gauge **0.8369 m/unit**, camera 1.6 m.
- Pavilion: hold-out ground p90 **0.197 m**, posts **0.160 m**, right facade
  **0.146 m**; left facade and roof `Unknown`.
- Fit: 41 evals/s, 24 ms/candidate; held-out still/walk.
- Synthetic side-view lift: projection **0.000 px**, edge recall **0.607** vs
  plane **0.377**, parallax **24.4 px** analytic / **23.5 px** rendered vs
  **0.00**.
- `CORPUS-1`: 2 pass, 5 `Unknown` (single-view/packed evidence gaps). Parked.

## M0/M1 — Migrate reusable infrastructure (days 1–8)

Source snapshot: `implicatemodel` `b2a8a652`. Proposal: [`migration.md`](migration.md).

- **M0 audit/freeze:** dependency/license graph, keep/adapt/drop table, tag the
  source, no code moved.
- **M1 `rheo-bundle`:** extract the `.rheob` manifest container (header,
  SHA-256, zstd streaming, section table) with byte-identical round-trip tests;
  add an `ecrs/evidence/1` schema version and evidence section roles.
- **M1 `rheo-metrics`:** extract `frame_parity`, `frame_diff_regions`,
  SSIM/MAE, `MetricTag`/claim audit, and the gate-report shape. Pure functions,
  no game/actor/HUD masks.
- **M1 `rheo-player`:** extract the Bevy menu, `ClientConfig`
  (scale/window/FPS), in-app browser, bundle load, and recording shell; remove
  the Doom/actor/HUD/rails session.
- **Drop:** RRT/learning, `rheo`/`rheo-hd`, actor/shape/matte/HUD, atlases,
  game sessions, Burn/ONNX. Keep the history; do not import the ontology.

**Gate:** old bundle round-trips byte-for-byte; metric tests match old outputs
to 1e-6; the player loads a test bundle and records 60 s; no migrated crate
imports `rheo`/`rheo-session`/Burn.
**Falsifier:** a module pulled the game runtime with it; split again or drop it.

## S0 — Benchmark and baseline (week 1)

Build the synthetic scene schema, 20 scenes from the relation grammar, the
film-run annotations, the metric harness, and the pilot baseline.

**Gate:** one command produces predictive NLL, geometry error, relation F1,
calibration and runtime for the baseline; the benchmark separates a correct
from a deliberately wrong family.
**Falsifier:** if a wrong family scores as well as the generating family, it is
not a benchmark.

## S1 — Evidence and numerical BA (weeks 2–4)

The bridge from video to procedural sections is one evidence record, not a game
record.

- **Ingest:** extract `rheo-session::ingest` COLMAP/SfM/MVS into `rheo-ingest`;
  remove OWDP/game assumptions; deterministic frame names/time.
- **Sparse BA:** points + cameras, robust loss, Schur elimination, explicit
  gauge fix. Reproduce the film-run 64/64 registration and 0.8369 m/unit gauge.
- **Covariance:** reduced camera Hessian → 6×6 pose covariance (rotation and
  translation blocks separately); propagate to points/planes/posts; report
  coverage, not just residuals.
- **Dense MVS/TSDF:** COLMAP PatchMatch/CUDA dense depth with confidence; a
  probabilistic surface (TSDF/GP/Laplace SDF) and normals, not sparse points
  alone.
- **Structural BA:** add line/plane/cylinder factors in metres/radians; robust
  losses; compare against the points-only BA.
- **Primitives:** sequential RANSAC / J-Linkage / MDL for planes, lines and
  posts; each with support set, residual, covariance and provenance. No colour
  bands.
- **GA layer:** PGA3 primitives/motors/incidence, CGA3 spheres/circles/planes,
  Grassmann–Cayley invariants; conventional parameterization is the baseline.
- **Evidence schema:** `ecrs/evidence/1` in `rheo-bundle`; poses, points,
  depth, normals, primitives, covariance, provenance. No OWDP/actors.
- **Procedural bridge:** `rheo-scene` consumes the evidence record and emits
  sections; `dzog-generators` remains the family umbrella.

**Gate:** film-run SfM/scale reproduced; synthetic primitive recovery within
tolerance; covariance coverage 68/95% within 5%; runtime within 1.5× the
conventional BA; no hand colour bands.
**Falsifier:** if GA does not improve conditioning/accuracy at equal compute,
keep it only where it simplifies the code; if dense evidence cannot support the
primitives, stop and fix capture before relations.

## S2 — Relation grammar and model selection (weeks 4–5)

Factor graph for support, repetition, symmetry, aperture, containment. MDL
prior. Marginal/held-out likelihood for at least three wall families. Run on
synthetic and film-run.

**Gate:** synthetic family recovery **>80%**; film-run posterior reported with
uncertainty; no hand-chosen winner.
**Falsifier:** if the posterior is flat on synthetic ground truth, the factors
or priors are wrong; stop and fix them.

## S3 — Calibrated inference and active views (weeks 6–8)

Laplace/MCMC/nested sampling; posterior predictive NLL and coverage; active
keyframe selection. Compare to the fixed-family pilot and fixed-family least
squares.

**Gate:** held-out NLL beats the baseline by a pre-registered margin; **ECE <
0.05**; active views beat uniform frames at equal compute.
**Falsifier:** if the posterior predictive is worse than the baseline, the extra
structure is not paying rent. Simplify.

## S4 — Dynamics and agency (weeks 9–12)

Track movers; fit phase-space/Hamiltonian or switching state-space models.
Intervention/controllability tests: animating level asset vs agent. Synthetic
videos and film-run.

**Gate:** tracking/agency on synthetic **>90%**; real video reported with
uncertainty and failure cases.
**Falsifier:** if agency needs a per-game rule or a named object, the
representation is wrong.

## S5 — Scale and 2D/3D unification (after S4)

Corpus of videos and permitted 2D frames; one relation grammar, one lift, no
per-game branches. The corpus is a test set, not a source of constants.

## First ten working days

```text
1-2  M0 audit/freeze; benchmark schema; pre-registered gates
3-5  M1 rheo-bundle + rheo-metrics; byte-identical round-trip; pilot baseline
6-8  S0 20 synthetic scenes + film-run annotations; baseline NLL/calibration
9-10 S1 extract ingest; reproduce film-run SfM/scale; evidence schema v1
```

The first table is still automatic-vs-hand-vs-ground-truth. The migration is
infrastructure; it does not replace the inference.

## Standing falsifiers

1. **GA must pay rent.** No improvement at equal compute → use it only where it
   simplifies the representation.
2. **Predictive loss is the gate.** If the automatic pipeline cannot beat the
   fixed-family pilot on held-out NLL and calibration, simplify; do not add
   another constant.
3. **Flat posterior on synthetic ground truth** → likelihood/priors wrong.
4. **2D requires sprite extraction or a per-game branch** → not the theory.
5. **A benchmark that cannot reject a wrong family** is not a benchmark.
6. **Bundle round-trip fails** → the migration is unsafe; fix the container.
7. **Ingest does not reproduce film-run SfM/scale** → do not build relations on
   it; fix capture/BA first.
8. **A migrated module imports the game runtime** (`rheo`, `rheo-session`,
   Burn) → it is not isolated; split or drop it.
9. **Old parity metrics become the gate** without predictive likelihood and
   calibration → the pilot's error is back.

## Evidence and scope

- `film-run.mp4` is the one real video evidence source. The real 2D game frame
  is deferred; the user cannot provide it. The synthetic lift is a capability
  test, not a corpus result.
- The corpus `Unknown`s are parked evidence gaps, not unfinished code paths.
  They do not gate S0–S4.
- Migration keeps the bundle/metrics/ingest/player infrastructure and drops the
  RRT/game ontology. No bitmap textures, actor atlases, imported models, sprite
  cuts or per-game branches.
- Synthetic scenes are the debugger, never the product.
