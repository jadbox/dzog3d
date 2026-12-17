# Tasks

> Fresh active task file started 2026-12-17. All completed work lives in
> [`docs/tasks-archive-2026-12-17.md`](docs/tasks-archive-2026-12-17.md):
> the W1–W8/foundation archive, the Rheo-gen integration plan (I0–I4), and
> the follow-up camera cinematic polish + Q2 wall texture plan (C1–C3).
> Design truth remains [`docs/whitepaper.md`](docs/whitepaper.md).

## Active work

No active tasks remain.

## Latest evidence (2026-12-17)

- Cinematic walk camera: smoothed walkable path, forward look-ahead heading,
  damped rate-limited turning (`<=1.15 rad/s`, Q2 equivalent max 2.74°/frame
  vs ~10°/frame grid whips), exact observed first view with 0.55 s intro blend.
- Q2 polished clip `out/1325_q2_holon_free_6s.mp4` (`3b3b2de2163e...`):
  delta mean 8.49 / p95 14.83 / max 20.89 (was 11.21 / 28.89 / 34.83); luma
  35.31–91.31 mean 64.64, central 44.73, clip 0.0001%; AV1 Main yuv420p
  1280×720 24 fps + AAC-LC 44.1 kHz stereo.
- Wolf polished clip `out/1326_wolf3d_holon_free_6s.mp4` (`beb8234d5aba...`):
  luma 64.35–140.71 mean 95.73, central 87.70, clip 0.0001%, exposure 1.062;
  same media spec.
- Walls: `ArchReflectance` normals + layered procedural panel/masonry/timber
  detail (seams, service bays, plates, paint wear, brick grain/mortar relief)
  with footprint band-limiting, wall-only monochrome de-lit grain, and no
  observed radiance on inferred geometry.
- Tests/gates: `qa.py test` passes all four product crates; `qa.py gates`,
  lawful 33/33 and single-world 9/9 pass.
