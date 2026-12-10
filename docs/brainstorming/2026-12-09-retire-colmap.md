# Retiring COLMAP: an honest stage plan (2026-12-09)

## Why

Measured this session: COLMAP aborts or hangs on stationary/soft footage
(Overwatch 31/162 then no model in >10 min; Blake Stone no initial pair;
Quake-family flat walls), takes minutes per clip even when it works, and is the
last stage that cannot be replaced by our own algebra. It is also the only
reason the bundle builder depends on a C++ binary and its database format.

## What COLMAP actually supplies (and what can replace it)

| COLMAP output | Consumer | Native replacement | Status |
|---|---|---|---|
| Camera poses (world→cam) | evidence, gauge, density placement, appearance | `motor_chain` gated groupoid chain (rotation 0.39° over 21 views; 4.23° over 80) + metric translation from the depth fields | **relative rotation proven; absolute poses and translations exist but are not yet exported** |
| Sparse points with track observations | relations/primitives, gauge, seed geometry | **Depth fields are already per-view metric witnesses**: back-project depth at each pixel `p = depth·gauge·[x/z, y/z, 1]`. No triangulation needed, no feature matching needed, provenance `inferred` | not wired into the seed builder |
| Intrinsics | projection everywhere | known capture intrinsics (evidence already carries fx/fy/cx/cy) | trivial |
| Model frame scale | gauge | `metric_gauge.json` calibrated from the depth witness (film-run 1.112, cyberpunk 0.794) | proven |
| Dense depth | appearance | DepthPro2, already native | done |

So COLMAP is **not required by any consumer**; it is only the current producer
of poses and a point cloud that the depth fields can replace.

## Staged, gated route

1. **`motor_chain --write-evidence`** (this step): export the chained cameras
   (quaternion, centre, intrinsics, gauge) as an `evidence.json` with
   provenance `observed` for chained poses and `inferred` for interpolated or
   re-seeded segments. Gate: evidence loads in the native path (`Evidence::from_json`); camera
   count ≥ COLMAP's on Q2/film-run; pose agreement vs the oracle on spans where
   both exist (rotation ≤ 2°, position ≤ 2% of path).
2. **Depth-back-projected points**: generate the evidence `points` section from
   per-view depth (one point per sampled pixel, observation = its pixel),
   downsampled to the seed's needs. Gate: relation primitives recovered from
   native points match COLMAP-derived primitives on Q2 (plane normals/heights
   within 2°). Label `inferred`.
3. **`dzog-gen --solver native`**: swap stage 1 of the builder for the native
   evidence (and stage 2 when it exists); keep `--solver colmap` as the oracle.
   Gate: the full product gate (novel MAE, body walk) within 10% on Q2 and
   film-run.
4. **Retire**: default `--solver native`; COLMAP remains an opt-in oracle for
   regression evidence only.

## Why this order

Each stage produces a bundle-level artefact that a gate can score, so a
regression is caught at the stage that caused it. Stage 1 is pure export; stage
2 replaces the one COLMAP product (points) that is not yet native; stage 3 is a
flag. Nothing is deleted until the gate passes.

## Process efficiency (measured this session)

- Startup 40 s → ~3 s (lazy surfel voxelisation; parallel PNG decode).
- One process, many poses/screenshots via `RHEO_CONTROL` (a frame per shot).
- `rheo bundle set <bundle> <name> <role> <file> <out>` replaces one section
  and repacks: **2.2 s** for film-run's 232 MB bundle (density 1.1 GB, dense
  50 MB) instead of a whole unpack/repack cycle.
- Rust gates: `cargo test` suites ~10 s; the motor chain probe ~6-32 s.

## Falsified hypotheses (recorded so they are not retried)

- Splat/depth energy as a pose loss (wanders metres).
- Edge rejection (guard) and scan-seeding for the film-run bench tearing
  (both neutral or worse; the defect is not seeding).
- **960-wide depth** for the bench tearing: 60.95 → 60.76 bench, 14.01 → 14.11
  observed-pose MAE. Resolution is not the limiter; the limiter is the
  measured depth field's own edge behaviour and the 0.119 m support.
