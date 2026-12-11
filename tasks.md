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

## P0 — The plate demo (proof of the philosophy)

**Claim on the plate:** `L_appearance = L_observed + L_field`; the observed base
never upgrades; provenance separates seen from inferred.

**Layout** (1920×1080, four 960×540 panels, same camera/field/clock):

```
+--------------------------+--------------------------+
| OBSERVED  (A)            | FIELD  (B)               |
| field_gain = 0           | A_full - A_base          |
| the authority            | the inferred light       |
+--------------------------+--------------------------+
| APPEARANCE  (A + B)      | PROVENANCE               |
| the join                 | seen / inferred / stale  |
+--------------------------+--------------------------+
```

Caption bar: `one field · A + B = C · observed never upgrades · mismatch 0 ·
1080p p95 15.1 ms`. Panel B is signed, not a brightness copy: negative (shadow)
cool, zero black, positive (GI/caustic) warm.

**Event:** a wall lamp swings 0.4 m over 4 s, then settles. The camera is fixed
(observer idempotent); only the field moves. This is active information: the
lamp's form directs the room's light. Scene: the demo3d range, camera
`[0.0, 1.7, 2.0]`, yaw 0, pitch −0.05, fov 60; lamp near the charts so the
caustic and shadows cross the frame.

### Checklist

- [ ] **P0.1 Base invariance (decisive, do this first).** Render the base
  (`options.field_gain = 0`) twice with the lamp at its two end positions, same
  camera and field, and print the max 8-bit delta. **Pass:** 0 (or a stated
  bound). **If > 0:** stop; the direct lamp is in the base, the join claim is
  false for this event, and the plate must use a purer field event (GI/caustic
  only) or label the base delta as a measured inference.
  - New `crates/dzog-play/src/demo3d/plate.rs`; `--plate` dispatch in `mod.rs`
    next to `--bot`; reuse `read_provenance` / `provenance_totals`.
  - Evidence: `/tmp/opencode/plate/numbers.csv` row `base_delta`.
  - Command: `cargo build --profile fast -p dzog-play --bin demo3d` then
    `./target/fast/demo3d --plate`.
- [ ] **P0.2 Implement the plate.**
  - Per frame: set `scene.lamps[i].light.position` (public), `prepare_room`,
    `renderer.update_with_frame`, render **full** at 960×540 with provenance,
    read the Rgba32Uint bits, set `field_gain = 0`, render **base** at the same
    camera/field, restore.
  - Panels: `full`, `base`, signed `full - base` (clamp/tone-map, print peak),
    provenance class map. Provenance readback is 16 B/px; 960×540 = 2 MB/frame.
  - Compose 2×2 into 1920×1080; save `/tmp/opencode/plate/frame_%04d.png`;
    write `numbers.csv` (frame, lamp_x, field_px, stale_px, mismatch,
    field_peak, base_delta).
  - 144 frames at 24 fps = 6 s: 1 s settle, 4 s swing, 1 s settle.
- [ ] **P0.3 Labels and encode.**
  - ffmpeg `drawtext` for the four panel labels and the caption bar (static;
    final measured numbers on the bar).
  - `-c:v libsvtav1 -preset 6 -crf 26 -pix_fmt yuv420p` + silent AAC;
    `out/1006_plate.mp4`; verify with `ffprobe` (AV1 1920×1080, duration).
- [ ] **P0.4 Gates.**
  - Provenance mismatch **0** (hard).
  - Base invariance (from P0.1).
  - Field share > 0 (field px / stale px printed), field peak at the
    shadow/caustic, not noise.
  - Product p95 at 1080p measured once on the same scene; the plate's four
    960×540 panels are not a 1080p claim.
- [ ] **P0.5 Visual review.**
  - The base panel is still across the whole loop; B and C move; D updates.
  - A first-time viewer can explain the plate after one loop.
  - Save a still `out/1006_plate.png` and a 2-frame strip for review.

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

1. Build: `cargo build --profile fast -p dzog-play --bin demo3d`.
2. Run P0.1: the base-invariance preflight. Read `numbers.csv` / stdout
   `base_delta`.
3. If **0** (or accepted bound): implement P0.2, then P0.3, P0.4, P0.5.
4. If **> 0**: switch the plate event to a pure field change and record the
   measured base delta; do not fake the join.
5. After the plate: P1.1 aperture plate, P1.2 public cut.
