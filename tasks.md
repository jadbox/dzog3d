# Tasks

> **Direction reset (2026-12-10): demo3d is the flagship.** Video→3D is frozen
> at its gate and is not the main line. Design truth:
> [`docs/whitepaper.md`](docs/whitepaper.md); measured evidence:
> [`docs/ledgers/progress.md`](docs/ledgers/progress.md).

> **Current priority: the plate demo.** One frame shown as
> `observed + field = appearance`, with the provenance channel beside it. It is
> the proof of the engine's philosophy; the reel is the hero cut. Do **not**
> build the plate until P0.1 (base invariance) passes.

## Mission

Show, in one plate and one reel, why dzog is not another renderer: **one field**
whose geometry and light are two faces; apertures as relations; matter from the
field; provenance per pixel; 1080p in budget. The plate must let a viewer say,
after one loop: *the observed base is fixed, the field is inferred, the
appearance is their sum, and the image says which is which.*

## Done (2026-12-10)

- **Reel v3** `out/1004_capability_reel.mp4` (AV1 1920×1080, 36.79 s, AAC):
  film → aperture cut → cloth tear → glass/caustic orbit → shared-phase swarm →
  provenance in motion → 1080p budget card. Strip `out/1005_reel_strip.png`.
- **Capability sheet** `out/1003_capability_sheet.png`; caustic A/B
  `out/1002_caustics_fixed.png`; film `out/294_demo3d_outdoor_4km.mp4`.
- **Provenance in motion**: 48-frame overlay, last field 808154 / stale 113446
  of 921600, mismatch 0.
- **Aperture in motion**: `DEMO3D_APERTURE_REEL=96 --outdoor`, door A/B
  **921025 px** at 1280×720.
- **Swarm**: `DEMO3D_SWARM_REEL=96 --swarm`, settled **1.000**, rms
  **0.0433**, intrusions **0**, no per-agent steering.
- **Glass orbit**: `DEMO3D_GLASS_REEL=96 --glass`, caustic A/B **319–711 px**;
  1080p offline p95 41.6 ms (probe scene, not the product).
- **Cloth cannonball tear fixed**: a cut rim is emitted only while both link
  endpoints are one component; a separated cut is an open edge. Heavy cloth rim
  104 → 0, published 3896 → 3792; gate passes. Film re-rendered.
- **Probes fixed**: `--material` cloth sheen (frame table) and glass dispersion
  (frame material record, 18306 px > 1); `--holon` cut is removal, not a
  transparent plane (wall 743062, cut 743067, restored 0).
- **Gates**: sweep **41/0** in ~2:17, suites **100 / 312 / 205**, fixture
  parity **0 px**, p95 **6.5 ms** at 1280×720.

## P0 — The plate demo (built on the observed path)

**P0.1 synthetic preflight FAILED (measured).** `demo3d --plate` moves the
24-intensity spot 0.4 m and renders `field_gain = 0` twice: base max delta
**114** at **356,144 px**. The direct lamp is in the synthetic base, so a
"still base" plate on demo3d is false. The `--plate` mode stays as a falsifier.

**The true join is the observed path.** A dense-face footage frame is the base;
an introduced light the footage never had is the field; the composite is the
join. The law is the measured intervention (`out/992`, `out/993`): delta 5.65
mean / 162 max at intensity 30; the observed base is never re-graded.

**Built (2026-12-10).** `scripts/plate.sh` -> `scripts/plate.py` ->
`out/1006_plate.mp4` (AV1 1920x1080, 2 s, AAC silent), still
`out/1006_plate.png`, strip `out/1007_plate_strip.png`.
- Three `rheo-play` passes (photo, unlit, lit) on
  `out/984_pipeline_hfov96.rheob` at the held pose
  `out/984_intervention_pose.json`.
- Light `0,0.12,-0.12 -> 0,0.12,-0.95`, intensity 30, 24 frames at 960x540 per
  panel (the plate is 1920x1080).
- Panels: OBSERVED (photo) | FIELD (lit-unlit, x2 warm) / APPEARANCE
  (photo+field) | COVERAGE (delta > 16).
- Measured: field mean **6.05** (min 5.90 max 6.18), max **133**, coverage
  **21.6%**. The base is one photo frame, so it is invariant by construction.
- Caption carries the numbers: "a light the footage never had · base not
  re-graded · field mean 6.04 max 133 · coverage 21.6%".

**Caveats, stated on the plate.** The field panel is the 12 cm field surface
(blocky); the composite is the footage plus an additive light proxy, not a true
reflectance. The reflectance channel is the open physics item.

**Next:** the public cut (this plate as the proof, `out/993` motion as the
hero) and the aperture companion plate.

## P1 — Companion plate and public cut

- [ ] **P1.1 Aperture plate.** The door cut, framed as the relation plate:
  the observed interior, the field through the aperture, the join, provenance.
  This one does **not** claim base invariance (cutting the panel changes the
  observed geometry); it claims the aperture is one relation read by light, GI
  and collision. Frames already exist in `/tmp/opencode/aperture_reel`.
- [ ] **P1.2 Public cut.** The plate is the proof; the reel is the hero. Cut the
  plate into the public version after the film, or keep the plate as a separate
  `out/1006` and the reel as `out/1004`. Keep every caption's measured number;
  keep offline probe p95s in the ledger, not on the poster.

## P2 — Maintenance

- [ ] Run `DEMO3D_SWEEP_JOBS=3 ./scripts/demo3d_sweep.sh ./target/fast/demo3d 180`
  after every merge; record `41/0` in the ledger.
- [ ] Run suites `dzog-play` / `rheo-dzog` / `rheo-dzog-render`; record
  `100 / 312 / 205`.
- [ ] One ledger row per plate stage with the measured numbers and the artifact
  path. A failed window whose verdict is recorded is unneeded; prune
  `/mnt/storage/opencode` and `/tmp/opencode` frames after review.

## Frozen

- Video→3D: pipeline + verifier kept, no new work. Bundles out/981/984 remain
  as the assimilation proof if asked for.
- Open reconstruction items (reflectance channel, dynamic body in the observed
  path, cross-view blend) are recorded in the ledger and wait.
- No photorealism chase, no genre features, no new probes for their own sake.

## Resume here (after a power loss)

The plate is **built**: `out/1006_plate.mp4` (1920x1080, 2 s), still
`out/1006_plate.png`, strip `out/1007_plate_strip.png`.

1. Re-run the plate: `FRAMES=24 WIDTH=960 HEIGHT=540 THRESHOLD=16 ./scripts/plate.sh`
   (builds `rheo-play` if missing; ~64 s). Read `numbers.csv` in
   `/tmp/opencode/plate/`.
2. The synthetic `demo3d --plate` is a **falsifier**, not the demo: it fails
   P0.1 by design (base delta 114). Do not ship a still-base synthetic plate.
3. Next work: P1.1 aperture companion, P1.2 public cut. The hero motion is
   `out/993_intervention_travel.mp4`; the plate is the proof.
4. Gates after any change: sweep **41/0**, suites **100 / 312 / 205**.
