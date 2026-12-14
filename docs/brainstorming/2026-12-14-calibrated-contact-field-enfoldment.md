# Calibrated contact-field enfoldment (Option 1)

*Team design review, 2026-12-14. Decision: how should the Q2 video enfold
into one observed 3D support, so the same pipeline stays robust across hundreds
of 3D (and 2D) games?*

## Context (measured)

- Target: `sources/q2_capture_0_20.mp4`, video-only. The current `dzog-seed`
  enfolder parses OBSV/DNSV, voxelizes depth points at 0.25 m, and fits one PCA
  plane per voxel; `unfold_brick` merges those into `HolonComplex` regions and
  `FormSpec` planes; `dzog-gen --unfold-scene` emits `DMESH4` oriented quads.
- Root bugs fixed in commit `01b469c` (tests green: `dzog-seed` 13/13,
  `rheo-dzog` 356/356):
  - DNSV range is in evidence units; `enfold_bundle` / `audit_holdout` now
    scale it by the scene's `frame_scale` (`0.2969` on Q2). Previously depth and
    camera poses mixed units (3.37× mismatch).
  - `pooled_covariance` lacked division by count, so every atom normal was a
    radial artifact, not a surface normal.
  - `build_forms` now seeds candidate planes from p-set normals with
    least-squares refit and tiles planar cell footprints into exact rectangles.
- **Pure FormSpec geometry still fails.** With witness warp and the CPU
  observed-depth projector disabled, the Q2 FormSpec scene is still a pile of
  overlapping pastel slabs: 208–1,079 planes depending on extraction settings,
  902 after per-view depth calibration. Atom scatter shows diagonal ghost
  sheets; global RANSAC over atom positions finds only tilted y-ish smeared
  slabs, not axis-aligned corridor/wall/floor planes.
- **Observed-pose MAE is an illusion.** At the exact source pose,
  `project_field_observed` / witness sampling paints the source frame onto any
  mesh whose depth covers the depth buffer. The 832-triangle FormSpec bundle and
  the 1.06M-triangle TSDF mesh render pixel-identical images (world MAE 1.84)
  with and without the CPU projector. The earlier 16.43 FormSpec MAE was not a
  geometry pass.
- **Depth is per-view biased.** On the Q2 workdir, pairwise multi-view range
  consensus gives per-view depth scales from **0.763 to 1.314** with a jump
  around view 25. Raw monocular DepthPro2 depth also carries smooth shape bias;
  per-view scalar calibration reduces but may not remove it.
- The current TSDF mesh seen on its own is curved/warped too (floor planes fit
  at ~16° tilt against the world up axis). Depth fusion must be paired with
  calibration and validated at novel poses.
- Decision from the preceding review: **Option 1** — calibrated multi-view
  contact-field fusion in Rust as the observed substrate; `FormSpec` planes are
  a derived projection, not the primary geometry. Option 2 (plane-first
  extraction from the fused field) is rejected as the substrate because it is
  architecture-biased and fails curved/organic games.

## Topics to discuss

1. What is the primitive observed support: per-cell PCA atoms, or one fused
   contact field on the one support?
2. Where does per-view depth calibration belong, and what stays evidence?
3. How do `FormSpec` planes sit on the field without becoming the world law?
4. How does fusion preserve `Unknown` and provenance, stay bounded for the
   sliding window, and share one law with 2D games?
5. What gate separates real geometry from observed-pose repainting?

## The conversation

**Carmack.** Start with the measurement that kills the last claim. At the
source pose the CPU projector and witness sampling repaint the source pixels
onto any surface whose depth covers the buffer. The 832-triangle FormSpec bundle
and the 1.06M-triangle TSDF mesh render pixel-identical images — world MAE 1.84
— with the projector on or off. So the 16.43 FormSpec number was projection, not
geometry. Pure FormSpec geometry is a pastel pile of slabs. We fixed three real
bugs (depth units, covariance normalization, rectangle tiling) and it still
fails because atom planes come from multi-view-inconsistent depth points.
DepthPro2 per-view scales run 0.76 to 1.31 on this capture. I am not tuning
RANSAC again.

Proposal: calibrate per-view depth scales from pairwise multi-view range
consensus, fuse calibrated depths into one narrow-band TSDF in Rust
`dzog-seed`, sample p-set atoms from the zero crossing with SDF-gradient
normals, and feed the existing `HolonComplex`/`FormSpec` unfoldment unchanged.
Forecast: 0.5 day calibration, 1–2 days contact-field fusion, 1 day atomization
and seed integration, 1 day `--unfold-scene` wiring and pure-pose gate. Roughly
four days to a pass/fail on Q2. What I am not doing: more RANSAC tuning, panel
hacks, a runtime TSDF marcher, or touching the sliding window before the seed is
clean.

**Hiley.** The primary failure is that we made the per-cell PCA plane the
geometric p-set. A p-set is an invariant of a region of one support, not a vote
among disagreeing view rays. Averaging points from inconsistent views inside a
0.25 m cell creates phantom thickness; covariance then tilts. The contact field
is the whole before the forms: one signed relation between inside and outside
on one support; its zero set is a distinction, not a pile of planes. Planes can
be derived where the field is locally flat. That also settles generality: a
signed field handles corridors, curved props, and terrain without genre
branches; 2D is the same law at `d_z = 0`.

But guard two things. First, a TSDF that fills unobserved voxels with
`+trunc` invents free space; `Unknown` must remain a state, not be promoted to
outside. Second, scale calibration is a relation between views, not a new
object; apply it as a confidence-weighted distinction and expose the residual.
If per-view scalar gain leaves shape warp, say so and add photometric MVS
refinement as an explicit next stage — do not hide it inside a plane fitter.
And the fused grid must not become the runtime world: if we ship a global fine
grid we break the O(1) sliding window and the depthmap prohibition.

**Carmack.** Agreed on runtime: fusion lives only in the enfolder. The seed
keeps compact p-set atoms with SDF-gradient normals, material, heat, and
provenance; no fine grid in the bundle. Concrete contract:

- **Calibration** (`dzog-seed::calibrate`): nearest-neighbor view pairs, project
  view A's scaled depth into view B, take the median range ratio over overlap,
  solve log-scale least squares with a mean-zero gauge, drop pairs whose ratio
  is outside a dimensionless band, and record fit residual. No per-game
  constants. Unit test: synthetic two-view pair with known 1.2× scale recovers
  aligned ranges.
- **Contact field** (`dzog-seed::contact_field`): bricked narrow-band signed
  distance on one support. Fine voxel `max(cell / 4, min_voxel)` with a hard
  cell cap; deterministic order. Each view sample ray-marches ±`trunc = 3`
  fine voxels around its calibrated range, accumulating signed distance with
  weight 1. OBSV alpha `< 128` (observer/weapon/actor masks) is skipped. A voxel
  with weight 0 is `Unknown`; never assigned `+trunc`. Surface normal is the
  normalized central gradient of the field; residual is local gradient
  magnitude / fit spread.
- **Atomization**: one p-set atom per occupied 0.25 m support cell containing a
  zero crossing (position interpolated on the crossing, normal = gradient,
  residual, material from agreeing-view RGB quantizer, four heat channels from
  the existing per-pixel heat maps sampled with visibility, provenance
  `Observed` / `Hybrid`). Existing appearance-band fit and motor extraction stay.
  The old steady-state PCA atomizer stays behind an A/B option only until the
  new path wins.

If the fused surface still comes out as tilted slabs, the cross-view range
residual will say whether calibration failed or the field law failed. We will
know before rendering.

**Hiley.** Then fix the gate so it cannot be fooled again. The identity-pose
image is one slice, not the order. The gate must disable both observed-pose
repainting paths — the CPU observed-depth projector and witness warp — while
keeping only plane-projected pages (`project_form_page`) on observed regions.
Measure at least: source pose, +0.5 m forward and ±45° yaw, plus a +10 cm
parallax check. Score against the masked source where visible and inspect with
Rheo for corridor, doorway, courtyard, zero ghost slabs, zero overlapping
quads. Alongside, check cross-view calibrated range residual, plane coherence
(fraction of observed cells covered by non-overlapping `FormSpec` rectangles),
and a 10 m walk/collision on the same support. Unknown cells stay absent or
labelled, not filled with invented geometry.

One more generality condition: what is the observation relation for a 2D game
with no monocular metric z? The same support and signed field can represent
`d_z = 0` occupancy with depth defined as distance to the screen plane; do not
fork a second enfolder. Keep the field law dimensional, not game-typed.

**Carmack.** Costs and order are clear. Step 1, calibration module plus
cross-view residual measurement on Q2 (0.5 day). Step 2, bricked narrow-band
contact field with tests: plane at known offset, unseen stays unknown, masked
pixels ignored, brick boundaries agree, deterministic digest (1–2 days). Step
3, zero-crossing atomization replacing PCA default, existing holdout audit still
green (1 day). Step 4, wire `dzog-gen --unfold-scene` to the fused seed, center
the brick on robust support bounds, add pure-geometry/page render gate and
measure source + novel poses (1 day). Only after that gate passes do we resume
G1 appearance polish and G2/G3. If it fails, record the measured loser and take
MVS refinement as the next hypothesis instead of stacking more conditionals.

## Critique

- **Right about substrate and provenance.** Point-cloud PCA is the root cause;
  fusing into one contact field before atomizing is the general law. Retaining
  `Unknown` and keeping the grid out of the runtime are both load-bearing.
- **Missed: shape bias beyond scalar scale.** Per-view depth calibration fixes
  multiplicative gain only. The Q2 TSDF mesh still fits floor planes at ~16°
  tilt. The plan must measure the post-calibration residual and treat remaining
  shape warp as an explicit next-stage falsifier (MVS photometric/geometric
  refinement), not assume the TSDF removes it.
- **Missed: the gate must separate geometry from radiance.** With witness and
  projector off, raw vertex colors/harmonics are pastel; the honest geometry
  gate is silhouette/depth/parallax plus plane-projected observed pages at
  novel poses, not the source pose alone. Identity-pose page projection is
  expected to be sharp; it must not be allowed to hide geometry.
- **Missed: 2D observation relation.** The dimensional law (`d_z = 0`) is
  sound, but the input side for 2D video (occupancy/depth from pixels) is a
  separate capture question; keep it as an explicit gate, not an assumed free
  generalization.
- **Missed: implementation duplication.** `scripts/tsdf_mesh.py` and
  `native_density_section.py` already fuse depth in Python (with known frame
  pitfalls, e.g. density-grid vertical-flip risk). The Rust contact field must
  become the single enfoldment law; retire or demote the Python fusions after
  the Rust path passes, not duplicate them silently.
- **Cost honesty.** Four days is optimistic if shape bias remains after scale
  calibration; the 0.5–1 day gate should be staged so calibration residual is
  known before committing to the full atomization swap.

## What changes

1. **Law:** enfoldment has two stages — per-view scale calibration (relations
   between views on one support), then one bricked narrow-band signed contact
   field; p-set atoms are sampled from the field's zero crossing; `FormSpec`
   planes are a derived planar projection, not the substrate.
2. **Representation:** `ImplicateSeed` stays compact (atoms, motors, materials,
   appearance bands). The fine field grid is temporary enfolder state only.
   `Unknown` is explicit; unseen space is not free space.
3. **Order of work:** commit green bug fixes (`01b469c` done) → Rust
   `dzog-seed::calibrate` → `dzog-seed::contact_field` → SDF zero-crossing
   atomization → `dzog-gen --unfold-scene` + pure-pose gate → resume G1/G2/G3.
4. **Rejected hypotheses (recorded):**
   - More RANSAC tuning on raw PCA atoms: failed structurally; planes came from
     inconsistent point clouds, not parameter settings.
   - Plane-first extraction as primary substrate: architecture-biased; fails
     curved/organic games.
   - Runtime TSDF/depthmap marching: breaks O(1) window and "no depthmap warp".
   - Unseen voxels as `+trunc`/free: invents evidence; violates provenance.
   - Observed-pose MAE as geometry gate: projector repaints any depth-covering
     surface.
5. **Files to add/change:** `crates/dzog-seed/src/calibrate.rs` (new),
   `crates/dzog-seed/src/contact_field.rs` (new), `crates/dzog-seed/src/enfold.rs`
   (depth scaling already fixed; integrate calibration + atomization),
   `crates/dzog-play/src/bin/dzog_gen.rs` (`--unfold-scene` brick bounds and
   wiring), tests in `dzog-seed` and `rheo-dzog`, gate script/CLI measurement.

## Falsifier

On the Q2 video bundle, after per-view calibration + Rust contact-field
enfoldment, render the FormSpec/page scene with **both** the CPU observed-depth
projector and witness warp disabled. Pass requires all of:

- calibrated per-view scale residual and cross-view range residual reported and
  small enough that atom planes are not tilted ghost slabs (provisional:
  post-calibration log-ratio spread < 5%; no dominant plane tilted > 10° from
  the support's architectural axes on Q2);
- pure-geometry/page renders at source pose and a novel pose (+0.5 m forward,
  ±45° yaw, +10 cm parallax) show the corridor, doorway, and courtyard with no
  overlapping/gapped quads and no ghost sheets (Rheo inspection + masked-source
  MAE at novel poses);
- plane coherence and 10 m walk/collision gates pass on the same support;
- `dzog-seed` and `rheo-dzog` existing holdout/audit tests stay green and a
  second source (`film-run.mp4`) runs with zero per-game branches.

If the surfaces remain tilted after calibration, the hypothesis fails at the
cross-view residual stage; record it and move to MVS shape-bias refinement.

## Executive overview and insights

The observed-start reconstruction failed not because plane extraction needed
more tuning, but because we made per-voxel PCA atoms from multi-view-inconsistent
monocular depth. Fixing depth units, covariance normalization, and rectangle
tiling (`01b469c`) was necessary but not sufficient: raw atom clouds still form
diagonal ghost sheets from per-view depth scale drift (0.76–1.31 on Q2) and
smooth shape bias. The identity-pose MAE that seemed to validate FormSpec was
actually the observed-depth projector repainting the video onto any
depth-covering surface; pure-geometry renders still fail.

The team decision is **Option 1**: in Rust `dzog-seed`, calibrate per-view depth
scales from pairwise range consensus, fuse calibrated depth fields into one
bricked narrow-band signed contact field on the one support (with masked pixels
skipped and unseen voxels remaining `Unknown`), then sample p-set atoms at the
field zero crossing using SDF-gradient normals. `HolonComplex` and `FormSpec`
unfoldment stay; planes become a derived projection where the field is locally
planar, keeping curved/organic games and 2D (`d_z = 0`) in the same law without
game branches. The fused grid is enfolder-only state; the seed remains compact
and the sliding window stays O(1).

Work starts next with calibration and the contact-field module, then atomization,
then `--unfold-scene` wiring and the pure-pose gate (both witness and projector
disabled). Estimated ~4 days to a measured pass/fail; if shape bias survives
scalar calibration, the next explicit hypothesis is photometric MVS refinement.


## Measured outcome (same session)

- **Capture bug found and fixed.** `dp2_depth_dir.py`/`dp2_depth_all.py` invoked
  `DepthPro2.infer_video` per 8-frame batch, resetting temporal/focal context.
  Q2 median depth jumped 6.3 → 8.7 between frames 8/9 and camera centres broke
  into 3 disconnected jumps. Streaming one `infer_video` session over the whole
  clip (with `--fx` from hfov) gives a smooth trajectory, one calibration
  component (36 views / 68 edges), and median calibrated range log-ratio
  0.0191 → 0.0030.
- **Rust calibration + bricked contact field + zero-crossing atoms landed**
  (`dzog-seed` 24/24): nearest-neighbour multi-view agreement filter rejects
  monocular outliers (contact-field bricks 7,720 → 3,837, surface atoms
  16,564 → 4,276).
- **Pure-FormSpec gate still fails.** With the calibrated streaming bundle,
  contact-field seed, witness warp and CPU depth projector both off, the render
  is still overlapping slabs; Rheo reports no coherent corridor/doorway. The
  global plane fits are tilted ~20–35°, i.e. residual monocular shape bias, not
  scalar scale. The pre-registered fallback triggers: next hypothesis is
  photometric MVS / shape-bias refinement before fusion, then repeat the same
  gate. Scalar calibration alone is recorded as a measured loser.
