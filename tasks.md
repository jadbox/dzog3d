# Tasks — Scientific ECRS Program

**Active plan, 2026-11-22.** The ECRS pilot is archived at
[`docs/archive/tasks-2026-11-22-ecrs-pilot.md`](docs/archive/tasks-2026-11-22-ecrs-pilot.md).
The generator is now a **probabilistic inverse projection**: evidence with
covariance → relation grammar → posterior over families → held-out predictive
likelihood. Read
[`docs/brainstorming/2026-11-22-scientific-ecrs.md`](docs/brainstorming/2026-11-22-scientific-ecrs.md)
and [`docs/brainstorming/2026-11-21-evidence-constrained-generator.md`](docs/brainstorming/2026-11-21-evidence-constrained-generator.md).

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

## S0 — Benchmark and baseline (week 1)

Build the synthetic scene schema, 20 scenes from the relation grammar, the
film-run annotations, the metric harness, and the pilot baseline.

**Gate:** one command produces predictive NLL, geometry error, relation F1,
calibration and runtime for the baseline; the benchmark separates a correct
from a deliberately wrong family.
**Falsifier:** if a wrong family scores as well as the generating family, it is
not a benchmark.

## S1 — Evidence with covariance (weeks 2–3)

Camera covariance from the BA Hessian; dense/probabilistic surfaces; robust
plane/line/cylinder fitting with support sets. PGA3/CGA3 primitives, motors,
incidence; Grassmann–Cayley invariants. Compare against a conventional
parameterization on identical data.

**Gate:** synthetic primitives recovered within tolerance; covariance coverage
68/95% within 5%; runtime within **1.5×** conventional; no hand colour bands.
**Falsifier:** if Clifford algebra does not improve conditioning/accuracy at
equal compute, keep it only where it simplifies the code.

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
1-2  benchmark schema; 20 synthetic scenes; film-run annotations; gates
3-4  pilot baseline report: predictive NLL, geometry, calibration
5-7  PGA/CGA primitives + covariance; synthetic unit tests
8-10 automatic plane/line/post extraction; automatic vs hand vs ground truth
```

The first table is the deliverable. If automatic extraction cannot recover the
hand-measured family on synthetic, the rest is premature.

## Standing falsifiers

1. **GA must pay rent.** No improvement at equal compute → use it only where it
   simplifies the representation.
2. **Predictive loss is the gate.** If the automatic pipeline cannot beat the
   fixed-family pilot on held-out NLL and calibration, simplify; do not add
   another constant.
3. **Flat posterior on synthetic ground truth** → likelihood/priors wrong.
4. **2D requires sprite extraction or a per-game branch** → not the theory.
5. **A benchmark that cannot reject a wrong family** is not a benchmark.

## Evidence and scope

- `film-run.mp4` is the one real video evidence source. The real 2D game frame
  is deferred; the user cannot provide it. The synthetic lift is a capability
  test, not a corpus result.
- The corpus `Unknown`s are parked evidence gaps, not unfinished code paths.
  They do not gate S0–S4.
- No bitmap textures, imported models, sprite cuts or per-game branches.
- Synthetic scenes are the debugger, never the product.
