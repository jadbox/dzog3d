# 2026-11-22 — From an ECRS pilot to a scientific inverse-projection program

## Context

The ECRS pilot did what it was asked to do, and that is the problem.

It took `sources/film-run.mp4`, ran COLMAP, measured a pavilion family, rendered it
through the fitted camera, and checked a held-out window. The numbers are real:

```text
SfM                 64/64 frames, 19,854 points, 0.466 px median
family              span 1.45 m, radius 0.30 m, walls 1.90 m, roof 3.12 m
fit                 41 evals/s, 24 ms/candidate
hold-out            ground p90 0.197 m, posts 0.160 m, right facade 0.146 m
2D lift             projection 0.000 px, edge recall 0.607 vs plane 0.377
                    parallax 24.4 px analytic, 23.5 px rendered vs 0.00
```

But the method is still mostly ours, not the machine's:

- **The family was stipulated.** We chose "posts + walls + roof + aperture"
  after looking at the frames. The post rows, the tan wall cluster, the
  roof band and the facade planes were extracted with hand-set colour and
  x/z bands. That is a guided measurement, not relation inference.
- **The gate is mostly a tautology.** The scene was built from the same points
  that the gate reprojects. Ground and posts pass because they were measured;
  the single wall plane failed and was replaced by a linear facade *after*
  seeing the failure. No posterior over families; no marginal likelihood.
- **The fit is a scalar appearance score.** Class IoU and RGB are not a
  likelihood; there is no noise model, no calibration, no posterior covariance.
- **The 2D lift is a synthetic capability demo.** Colour regions, support and a
  depth order on a frame we drew. It says nothing yet about a real game frame,
  and the user cannot supply one. It is a useful falsifier of the flat-plane
  baseline, not a corpus result.
- **CORPUS-1 is 2 pass / 5 Unknown.** The Unknowns are honest, but they are
  evidence gaps, not solved families. Science cannot close them by assertion.

The pilot therefore becomes a **baseline**, not the program. The program is:
make the inference automatic, probabilistic, calibrated and falsifiable on
video we actually have.

`sources/film-run.mp4` is the one real evidence source. The 2D game permission is
withdrawn, so the program does not depend on it. Synthetic scenes provide the
ground truth needed to debug the inference before the video.

## The decision

Adopt a **scientific inverse-projection program**:

> A scene is a hypothesis in a probabilistic relation grammar. Geometry lives
> in projective/conformal Clifford algebra. Evidence carries covariance.
> Inference returns a posterior over families, relations and parameters. A
> held-out view and a calibration test decide.

Stop adding scene constants. The next deliverable is a benchmark, an automatic
evidence layer, model selection and calibrated predictive likelihood.

## Topics to discuss

1. Is Clifford algebra load-bearing, or is it notation? What does it buy over a
   standard minimal parameterization at equal compute?
2. What is the hypothesis space, and how is its complexity penalised?
3. Which uncertainty is reported, and how is it calibrated?
4. What is the first benchmark that can falsify the method on `film-run`?

## The conversation

**Carmack.** “You have a demo, not a method. The held-out gate passes because
the scene was built from the same points. Nobody would accept a renderer whose
only test is a frame it was fitted to. Show me predictive likelihood on pixels
and depth you never fitted, and show me the baseline it beats. Clifford algebra
is not a result. If PGA makes the plane/line fits better conditioned, show the
condition number and the runtime against a conventional parameterization. If it
does not, drop it for that component. The first two weeks are a benchmark and a
baseline, not another pavilion.”

**Hiley.** “The relation graph is still a list of named relations chosen by
you. The whole is the space of lawful relations; the family must be inferred,
not stipulated. Incidence, contact, repetition, aperture and symmetry are
partial compositions — a groupoid, not a bag of labels. Projective Clifford
algebra is the natural language because it represents the relations before the
coordinates. But do not claim quantum mechanics. The observer is the camera;
the held-out view is a conjugate observer. Active information is form, not
magnitude: a threshold that changes with image gain is not evidence.”

**Carmack.** “Fine. Then make the groupoid pay rent. A relation that cannot be
measured, ablated, or falsified is ceremony. I want a factor graph whose factors
are exactly those relations, with residuals in metres and radians, and I want
the marginal likelihood of two families on the same data. If the posterior is
flat, print `Unknown` and stop.”

**Hiley.** “And measure the **order** before the parts. The current pipeline
segments by colour and then names a wall. The order is: ground support, then
vertical repetition, then aperture, then the facade segmentation. If the
segmentation is chosen first, the wall family is already decided. Model
selection must include the segmentation as a hypothesis.”

**Carmack.** “Cost it. Nested sampling over a full segmentation is expensive.
Use a two-stage posterior: a fast proxy for proposals, the real renderer for the
final evidence. That is what the 24 ms preview already gives us. And keep the
losers: every rejected family with its evidence and number.”

**Hiley.** “One more: the 2D frame is not a failed 3D photo. It is a different
projection. T-junctions, support and occlusion give a partial order; a layered
depth image is one lawful completion, not the truth. Your synthetic slab lift
proves the algebra of the lift, not the inference. The real test is a frame
whose depth order was never handed to the method.”

**Carmack.** “Then the benchmark has both: synthetic scenes with known relations,
and real video with annotated relations that are never used in fitting. The
method must recover the first and predict the second. If it cannot, the
relation grammar is wrong, not the renderer.”

## Critique

Both voices are right about different failures, and both miss the same two
things this project has missed before: **capture** and **process gates**.

- Carmack is right that GA must be measured against a conventional baseline at
  equal compute. The literature agrees: GA is strongest as a representation and
  derivation framework for incidence and mixed point/line/plane constraints; the
  numerical backbone of bundle adjustment remains sparse nonlinear least squares
  with robust losses. A GA solver that is slower and no more accurate is a
  regression, not an innovation.
- Hiley is right that the family and segmentation cannot be stipulated before
  inference. But "the whole is enfolded" cannot justify a completion that the
  evidence does not constrain. Symmetry and repetition are priors with
  likelihoods, not free geometry.
- Both underweight **dynamics**. A pavilion is a static scene. The end goal is
  free-roam gameplay: movers, animating level assets, enemies that react. A
  static relation grammar is necessary but not sufficient. The dynamics layer
  must be designed now as a phase-space extension, not bolted on later.
- Both underweight **capture quality**. Sparse SfM points are not a surface.
  Without dense multi-view geometry and per-point covariance, the "observed"
  label is too generous. The evidence layer needs dense MVS/TSDF or a
  probabilistic surface, with uncertainty.

The pilot's biggest methodological error was **ordering**: it fitted a family,
then measured the evidence that supported it. The scientific order is the
reverse: freeze a benchmark and metrics, extract evidence with uncertainty,
enumerate families, compute marginal likelihoods, then look at the winner.

## What the research says

- **GA for multi-view geometry is a representation layer.** Perwass and Lasenby
  derive fundamental/trifocal tensors in projective GA; Bayro-Corrochano et al.
  formulate point/line correspondences across uncalibrated cameras; Csurka and
  Faugeras use Grassmann–Cayley algebra for projective invariants; Hildenbrand
  et al. develop CGA pose and robotic vision. The practical pattern is: GA for
  incidence/representation, conventional sparse LM for bundle adjustment, and a
  matched baseline. ([Perwass & Lasenby](https://d-nb.info/960934189/04),
  [Bayro-Corrochano et al.](https://lambda.gsfc.nasa.gov/product/websites/AMI/mrao.cam.ac.uk/~clifford/publications/abstracts/icpr96a.html),
  [Hildenbrand et al.](https://dl.acm.org/doi/10.1007/s10851-005-3615-1),
  [Gunn](https://arxiv.org/pdf/1901.05873),
  [Bartoli & Sturm](https://hal.science/hal-00092589v1/document).)
- **Uncertainty needs its own metrics.** Pose covariance in `se(3)`, predictive
  NLL, empirical coverage, AUSE/sparsification, and calibration are separate
  from reprojection error. Low reprojection error does not imply calibrated
  uncertainty. ([Vakhitov et al. CVPR 2021](https://openaccess.thecvf.com/content/CVPR2021/papers/Vakhitov_Uncertainty-Aware_Camera_Pose_Estimation_From_Points_and_Lines_CVPR_2021_paper.pdf),
  [ProBA](http://arxiv.org/pdf/2505.20858),
  [BayesSDF](https://arxiv.org/html/2507.06269).)
- **Bayesian model selection is the missing gate.** Compare families by held-out
  predictive log-likelihood or evidence/BIC, not by a residual on the fitting
  window. Report priors, likelihood assumptions and gauge fixing. A flat
  posterior is `Unknown`, not a tie to break by taste.
- **2D layers have a mature baseline.** T-junction occlusion graphs and
  multi-label graph cuts give an ordinal depth order; layered depth images
  (LDI) complete hidden content and are trained/evaluated by novel-view
  synthesis; Bayesian amodal completion ranks shape hypotheses with a
  simplicity prior. Evaluate ordering accuracy, hidden-region depth, and
  novel-view PSNR/SSIM/LPIPS separately.
  ([Dimiccoli](https://imatge.upc.edu/web/sites/default/files/pub/cDimiccoli09.pdf),
  [Tulsiani et al.](https://www.ecva.net/papers/eccv_2018/papers/ECCV/papers/Shubham_Tulsiani_Layer-structured_3D_Scene_ECCV_2018_paper.pdf),
  [Shih et al.](https://openaccess.thecvf.com/content_CVPR_2020/papers/Shih_3D_Photography_Using_Context-Aware_Layered_Depth_Inpainting_CVPR_2020_paper.pdf),
  [Dhamo et al.](https://openaccess.thecvf.com/content_ICCV_2019/papers/Dhamo_Object-Driven_Multi-Layer_Scene_Decomposition_From_a_Single_Image_ICCV_2019_paper.pdf),
  [amodal completion](https://arxiv.org/html/1511.08418v2).)
- **Do not force the Clifford Fourier transform.** The CFT is a research track
  for rotation-equivariant local modes; a 1D periodogram with a Bayesian period
  posterior is the honest tool for post repetition. Use the algebra where it
  changes conditioning or expressiveness, and measure it.

## The scientific stack

### 1. Benchmark before method

Two strata:

- **Synthetic ground truth.** 20–100 procedurally generated scenes from the same
  relation grammar: pavilions, corridors, rooms, side-view platforms. Known
  planes, lines, posts, apertures, materials, cameras and relations. Render
  multiple views with the dzog renderer, add noise/outliers, and hold out views
  and relations. This is the debugger: every inference stage has a ground truth.
- **Real video.** `sources/film-run.mp4` 2–18 s. Fit on 2–10 s, test on 10–18 s and
  reverse. Annotate held-out structural relations once, and never use the
  annotations in fitting. The annotation is for scoring, not for geometry.

**Pre-register** the metrics and gates before looking at the test results.
Record the losers.

### 2. Evidence layer with covariance

- **Cameras**: COLMAP poses plus covariance from the bundle-adjustment Hessian;
  propagate through the gauge. Report rotation/translation covariance separately.
- **Surfaces**: dense MVS/TSDF or a probabilistic local surface (Gaussian
  process / Laplace-approximated SDF), not sparse points alone. Each surface
  patch carries a normal and a covariance.
- **Primitives**: planes, lines and cylinders fitted by robust model selection
  (sequential RANSAC / J-Linkage / MDL), not colour bands. Each primitive has a
  support set, residual, covariance and provenance.
- **Algebra**: PGA3 for points/planes/lines/motors and incidence; CGA3 for
  spheres/circles/planes and Euclidean distance; Grassmann–Cayley brackets for
  multi-view invariants. Motors parameterize pose; local updates live in
  `se(3)`. Use the algebra for the residual/incidence structure; use sparse LM
  for the numerical solve.
- **Automatic relations**: support from ground contact; repetition from a
  period posterior; symmetry from reflection-plane invariance; aperture from
  free-space carving/ray consistency; scale from the camera gauge. No named
  object registry.

### 3. Hypothesis space and model selection

A probabilistic relation grammar:

```text
Scene   := Family(θ) × Relations(R) × Materials(M)
Family  := parallel-walls | angled-walls | segmented-walls | open-frame | ...
```

Each family is a small probabilistic program. The posterior is
`p(F, θ, R | D) ∝ p(D | F, θ, R) p(θ, R | F) p(F)`. The prior penalizes
relations by description length (MDL). Compare families by marginal likelihood
or held-out predictive likelihood. If the posterior is flat, report `Unknown`
and simplify.

### 4. Inference

- **Likelihood**: robust photometric/depth/edge residuals with a calibrated
  noise model; not a hand-weighted sum. Report NLL in nats/pixel.
- **Posterior**: Laplace approximation around the MAP for a fast covariance;
  nested sampling or MCMC for low-dimensional families; variational inference
  only when the posterior is provably unimodal.
- **Forward model**: the dzog renderer is the simulator. Use the 480×270 proxy
  for proposals and the full render for the final evidence. A differentiable
  rasterizer may be a proposal surrogate, never the final scene.
- **Active views**: choose the next keyframe/view that maximizes expected
  information gain on the family/parameters, not the next frame in time.
- **Calibration**: temperature scaling / conformal prediction on held-out
  residuals; report coverage at 68/95%, ECE and AUSE.

### 5. Dynamics and agency (phase-space extension)

Static relations are structure; motion is evolution. Use the orthogonal algebra
for the scene and a symplectic/phase-space model for movers:

- track entities with optical flow + multi-object tracking; state `(x, p)` and
  covariance;
- fit a Hamiltonian/flow model or a switching state-space model;
- classify **animating level asset vs agent** by intervention/controllability:
  does the entity's state change when the player approaches, attacks, or
  blocks? A wall torch animates but does not respond; an enemy does.
- keep the same relation algebra and provenance; no per-game branch.

This is the Hiley two-groupoid mapping: orthogonal = structure, symplectic =
evolution. It is an engineering analogy, not a quantum claim.

### 6. 2D and 3D share the lift

A 2D frame is a projection with an unknown camera class. The same evidence
graph yields an ordinal depth order from T-junctions, support and occlusion;
the lift builds layered relief sections; the projection gate is a 2D round-trip
plus a novel-view/free-roam test. The synthetic lift is the algebra test; a real
game frame remains deferred until permitted evidence exists. Do not let the
deferral block the video science.

## Phases, gates, falsifiers

### S0 — Benchmark and baseline (week 1)

Build the synthetic scene schema, 20 scenes, film-run annotations, metric
harness, and the **current pilot as baseline**.

**Gate:** a single command produces a report with predictive NLL, geometry
error, relation F1, calibration and runtime for the baseline.

**Falsifier:** if the benchmark cannot distinguish a correct from a deliberately
wrong family, it is not a benchmark.

### S1 — Automatic evidence with covariance (weeks 2–3)

Replace hand bands with robust primitive fitting and covariance. Add PGA/CGA
primitives, motors and incidence residuals. Compare PGA vs conventional
parameterization on identical data.

**Gate:** on synthetic, plane/line/post recovery within tolerance; covariance
coverage 68/95% within 5%; runtime within 1.5× the conventional baseline.

**Falsifier:** if PGA does not improve conditioning/accuracy at equal compute,
keep it only where it simplifies the code; do not add it everywhere.

### S2 — Relation grammar and model selection (weeks 4–5)

Implement the factor graph, relation priors/likelihoods, MDL penalty, and
marginal likelihood for at least three wall families. Run on synthetic and
film-run.

**Gate:** synthetic family recovery >80%; film-run posterior reported with
calibrated uncertainty; no hand-chosen winner.

**Falsifier:** if the posterior is flat on synthetic where ground truth is
known, the factors or priors are wrong; stop and fix them.

### S3 — Calibrated inference and active views (weeks 6–8)

Laplace/MCMC/nested sampling; predicted NLL and coverage; active keyframe
selection. Compare against fixed-family least squares and the pilot.

**Gate:** held-out predictive NLL beats the fixed-family baseline by a
pre-registered margin; ECE <0.05; active selection beats uniform frames at
equal compute.

**Falsifier:** if the posterior predictive is worse than the baseline, the extra
structure is not paying rent. Simplify.

### S4 — Dynamics and agency (weeks 9–12)

Track movers, fit phase-space models, run intervention tests on synthetic
videos and film-run. Classify animating assets vs agents.

**Gate:** entity tracking and agency classification on synthetic >90%; on real
video, reported with uncertainty and failure cases.

**Falsifier:** if agency requires a per-game rule or a named object, the
representation is wrong.

### S5 — Scale and 2D/3D unification (after S4)

Corpus of videos and 2D frames; no per-game branches; 2D and 3D share the
relation grammar and lift. The corpus is a test set, not a source of constants.

## First ten working days

```text
1-2  freeze benchmark schema, 20 synthetic scenes, film-run annotations,
     metrics and pre-registered gates
3-4  run the pilot as baseline; record predictive NLL, geometry, calibration
5-7  PGA/CGA primitives + covariance; unit tests on synthetic
8-10 automatic plane/line/post extraction; compare to hand measurements;
     publish the first honest table: automatic vs hand vs ground truth
```

The first table is the deliverable. If automatic extraction cannot recover the
hand-measured family on synthetic, the rest of the program is premature.

## What changes

1. The ECRS pilot is frozen as a baseline; no more hand-fitted pavilion constants.
2. `sources/film-run.mp4` is the real evidence; synthetic scenes are the controlled
   benchmark. The 2D game permission is deferred, not a blocker.
3. GA is adopted where it is load-bearing: PGA/CGA incidence, motors and
   covariance; Grassmann–Cayley invariants. A conventional sparse-LM baseline
   is mandatory.
4. Uncertainty and model selection are part of the gate, not a report.
5. Dynamics is designed as the symplectic/phase-space extension from the start.
6. The corpus's five `Unknown`s are parked as evidence gaps. The program does
   not pretend to solve them.

## The falsifier

If the automatic pipeline cannot beat the fixed-family pilot on held-out
predictive NLL and calibration, the relation inference is not working. Stop,
simplify the family, and re-run the benchmark. Do not add another algebra or
another hand constant.

Second falsifier: if the posterior over families is flat on synthetic data with
known ground truth, the likelihood/priors are wrong. Fix the inference before
touching the renderer.

Third falsifier: if a 2D frame requires a sprite cut or a per-game branch, the
lift is not the theory. The synthetic lift is only a capability test until a
real frame is permitted.

## Executive overview and insights

The pilot proved the plumbing: SfM, rendering, a held-out window, a free-roam
lift. It did not prove the method, because the family and the measurements were
ours. The fix is not a better pavilion; it is a scientific inverse-projection
program:

- freeze a benchmark and pre-register the gates;
- extract evidence with covariance, using PGA/CGA for incidence and motors;
- enumerate lawful families and compute marginal likelihoods;
- infer a posterior, calibrate it, and predict held-out views;
- extend the same algebra to phase-space dynamics and agency;
- keep 2D and 3D on one relation grammar.

The order is the whole point. Evidence, then families, then likelihood, then
posterior, then validation. Geometry is an explicate projection of the relation
structure, not a container of hand-placed parts. `Unknown` is a result, not a
failure to hide. The next ten days produce one table: automatic inference
versus hand measurement versus ground truth. Everything else waits on that.
