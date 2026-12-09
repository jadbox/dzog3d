# The motor solver: ingest without atoms (2026-12-09)

## Where the atomism is now

The renderer is being de-pointed: appearance is the density march's surface
crossing, textured by the footage (§6b.9). Ingest is not. Poses come from
COLMAP, whose instrument is a set of 3-D points selected by SIFT and refined by
bundle adjustment. That point set is not the world either; it is a *shadow* of
the motors that carried the observer. The user's instruction is exact:

> move away from COLMAP to our own feature engine of `rheo-solver` and
> `rheo-algebra`; use COLMAP as an oracle until we do not need it.

## What the ingest problem actually is

One capture is a **groupoid of views**: view *i* and view *j* are related by a
motor `M_ij` in PGA (a rotor and a translator). The world is the field that all
the motors agree on; a track is an invariant of the motors (the same corpuscle
seen through many projections). Nothing in that statement is a point cloud. A
depth map is a *field section*, and a pose is a motor, not a position plus a
point cloud.

So the lawful solver is:

1. **Observe invariants.** Dense/subpixel tracks between neighbouring views
   (`rheo-track` flow already produces residual flow; COLMAP track residuals
   already score a pose to 0.31 px). Tracks are the feature engine; they are
   *correspondences*, not 3-D atoms.
2. **Solve pair motors.** From normalized correspondences, the essential
   relation gives the relative motor: an 8-point solve in the algebra
   (rank-2 projection), RANSAC on the Sampson residual, decomposition by
   cheirality. A first native probe measured **2.79° rotation error** at a
   0.73-unit baseline (`scripts/motor_probe.py`); larger baselines fail on
   sparse Harris features, not on the algebra.
3. **Compose, then close.** Chain the pair motors along the capture (groupoid
   composition). Drift is closed by the tracks that see the same surface twice
   (loop tracks), with the residual energy as the loss; the gauge falls out of
   the same composition (already measured: the appearance gauge is the bundle
   scale × anchor).
4. **Evolve the field, not a point cloud.** The support is the distribution the
   transported depth sections agree on — the density field already in the
   bundles. Triangulated points are never required to build it; the pair motor
   transports a view's depth section into its neighbour, and occupancy
   accumulates where the sections cross. This is the same splatless ontology as
   §6b.9, one level up.
5. **Score only through observer projections.** Every gate is a projection of
   the field through a held-out motor (holdout MAE, novel gate, body rays).
   The solver never scores its own parameter vector.

## Energy as loss, anytime iterates

The field evolution is already an incremental potential: the density
normalisation `mu = (1-exp(-count/cref))/voxel` is the closed form of an
occupancy energy, and the accepted rounds (cyberpunk 23.00 → 18.43 before the
cap) are any-time iterates — every state is renderable, more iterations buy
accuracy, none are invalid. That is the cloth-solver pattern the user points
at, and it is the book's: one field on one support, evolved by whole-field
transformations, scored through observer idempotents.

The solver therefore never needs a globally converged point cloud before it can
show a world. It needs:

- a pair-motor estimate that is lawful at each step (measured, not assumed);
- a residual energy that only has its minimum at the true motor (tracks:
  measured); photometric/depth splat energies were already falsified for pose
  identification, so they stay as appearance energies, never as motor losses;
- a loop-closure pass that composes motors around every cycle.

## Staged gates (each falsifiable)

| Stage | Gate | Status |
|---|---|---|
| Native pair motor | rotation error < 3° at < 1 unit baseline, on ≥ 10 pairs | **consecutive pairs 0.45–2.6°; 2.79° at 0.73-unit baseline; longer baselines fail on sparse features** |
| Native chain | chained poses reproduce the oracle pose to < 3° / < 5% baseline over 10 views | **Dense-flow engine (`rheo-solver`): 20 views -> 6-view segment **0.67°** cumulative, 13 pairs refused (foliage, 7-13% inliers). Sparse NCC engine: 7 views / 3.59°, more pairs admitted. Dense flow is the more precise witness when it admits. **Cyberpunk moving stretch: 20/20 pairs admitted, cumulative 0.67 deg over 20 views — the 20-view gate (<3 deg) PASSES on a moving 3-D capture.** Film-run's foliage is the availability limit.** |
| Metric translation | composed baselines match the oracle within 20% over 20 views | **cyberpunk 21 views: calibrated gauge `metric_gauge.json` 0.794 -> scale p50 0.99x, position RMS 0.33; 41 views 1.72 deg / 0.96x. Film-run's 12-pair witness spreads 0.67-1.73x: too noisy for a stable scalar (foliage)** |
| Loop closure | a closure edge with valid support reduces cumulative drift | **pyramid closure (coarse-to-fine, factor 4) at a 1-unit baseline: 227 matches but only 27 inliers (12%), refused; the 160 px coarse pass reached 56% at a 3.83 deg residual, also refused. The chain's 0.23 deg is already sharper than the closure witness; the 1-unit edge lacks shared texture at that parallax.** |
| Replacement | novel gate and body walk within 10% of the COLMAP product on film-run, Q2, cyberpunk | not started |

## Honest cost

COLMAP wins on SIFT's invariance and incremental BA's global consistency. A
native path needs (a) denser, subpixel tracks than the current 79-match Harris
probe, (b) a robust chain with loop closure, and (c) the field build from
transported sections. That is a multi-stage programme, not a flag. The right
move is to keep COLMAP as the oracle and replace one stage at a time, each with
its measured gate — which is what `scripts/motor_probe.py` begins.

## Fast iteration is a design law (2026-12-09)

Measured: a 40 s startup hid 34 s of **surfel voxelisation** that the
field-surface appearance path never reads. It was built for the fusion warp, a
path no longer on the default. Making it lazy took startup to ~3 s; parallel PNG
decode removed another second. The lesson is the book's: cut what is not on the
path, not what is slow to compute. A control file (`RHEO_CONTROL`) now lets one
running player take poses and screenshots (`{pose, shot, quit}` → `.status`), so
an experiment costs a frame, not a rebuild. The remaining slow tail is the
Python probes (frame scans, FFT mosaics); each one that becomes hot gets a Rust
sibling (`motor_chain` already replaced `motor_probe`'s chain work), and the
Rust tests (99 in ~11 s) are the lossless gate.
