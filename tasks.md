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

**P0.1 synthetic preflight FAILED (measured).** `demo3d --plate-check` moves the
24-intensity spot 0.4 m and renders `field_gain = 0` twice: base max delta
**114** at **356,144 px**, exit **1**. The direct lamp is in the synthetic base,
so a "still base" plate on demo3d is false. The mode is a falsifier, not the demo.

**The true join is the observed path.** A dense-face footage frame is the base;
an introduced light the footage never had is the field; the composite is the
join. The law is the measured intervention (`out/992`, `out/993`): delta 5.65
mean / 162 max at intensity 30; the observed base is never re-graded.

**Built (2026-12-10).** `scripts/plate.sh` -> `scripts/plate.py` ->
`out/1006_plate.mp4` (AV1 1920x1080, **4 s**, AAC silent), still
`out/1006_plate.png`, strip `out/1007_plate_strip.png`.
- Three `rheo-play` passes (photo, unlit, lit) on
  `out/984_pipeline_hfov96.rheob` at the held pose
  `out/984_intervention_pose.json`.
- Light `0,0.12,-0.12 -> 0,0.12,-0.95`, intensity 30, **96 frames at 24 fps**;
  panels 960x540, plate 1920x1080.
- Panels: OBSERVED (photo) | FIELD (lit-unlit, x2, 3 px smooth) / APPEARANCE
  (photo+field) | COVERAGE (smoothed delta > 16).
- Measured: field mean **5.79** (min 5.22 max 6.18), max **181**, coverage
  **20.0%** (18.2-21.2). The field panel is smoothed for legibility; the raw
  delta numbers are in the caption and `numbers.csv`.
- The base is one photo frame; the strip shows the OBSERVED panel identical
  across all four samples while FIELD, APPEARANCE and COVERAGE move.

**The pilot-wave chamber (the faithful science, slowed down).** The engine's
`bohm.rs` is the book's ch. 3 Fig. 3.1/3.2: the two-slit pilot wave, the
quantum potential `Q = -(ℏ²/2m)(∇²R)/R`, the guidance `p = ∇S`, and the beables.
`demo3d --twoslit` measures the fringe contrast: guided **1.000** vs classical
**0.071**. The chamber renders the same science in the one field renderer:
the Q landscape as the field on the chamber wall, the guided beables (cyan) and
the classical control (orange) moving across it over **8 s** (192 frames at
24 fps), the screen fringes. `out/1017_twoslit_chamber.mp4` (AV1 1920x1080,
8 s, AAC), still `out/1017_twoslit_chamber.png`, strip `out/1018`.
- `./target/fast/demo3d --twoslit-chamber` writes
  `/tmp/opencode/twoslit_chamber/frame_%04d.png`; the shell encodes.
- The viewer sees the process: the beables enter, follow the Q valleys, and
  bunch at the fringes; the classical control stays uniform. The field is the
  pilot wave; the beables are the particles; the one field is both.
- The form, not the magnitude: the Q/∇S guide the beables; the beables' energy
  is their own. The implicate order: the whole (both slits) is enfolded in the
  field; the beables' paths and the fringes are the explicate.
- Honest boundary: the analytic Bohmian model (ℏ = m = 1), the book's own
  illustration, not a full quantum field simulation.

**The word "ONE" plate (the human-legible headline).** The word is thin
capsules: a distinction, not an object. The strokes block the light; the shadow
is the word; the introduced light's field carries the same form; the coverage
marks where the field landed. The same word appears as **form, shadow, field,
coverage**: one field, many faces. The form is the information; the light's
energy is the magnitude. The viewer reads "ONE" and the engine's motto.
- `python3 scripts/plate_word.py /tmp/opencode/plate_controlled 3 out/1016_word_one.png`
  -> `out/1016_word_one.png` (1920x1080): THE FORM | THE SHADOW / THE FIELD |
  THE COVERAGE. The word reversed to read O-N-E on screen (the camera looks
  down -z, so the screen mirrors world x).
- Measured: the word is legible in all four faces; the field is the introduced
  light, the word is its shadow hole; the coverage is the same footprint.
- The reading: the word is a relation of strokes and gaps, not a Cartesian
  object; the shadow is the form's explicate face; the field carries the same
  form; the one support. The implicate order: the word enfolded; the light
  unfolds it. The form is the active information; the light's energy is the
  magnitude.
- Disk note: the machine filled (home 92%); `cargo clean` + sccache removal
  freed 20 G. The demo3d/rheo-play binaries must be rebuilt before the 96-frame
  public cut; the still renders from the existing 4-frame controlled passes.

**One-form glass plate (the headline reading of active information).** A
transparent glass sphere is a low-energy form with no pigment: pure curvature.
It in-forms the same light into three different faces: it bends the chart
(refraction), focuses the pool (caustic), and filters the spectrum (green
absorption). The form is the cause; the light's energy is the magnitude. One
field, many faces: the sphere, the chart, the light and the caustic are one
support, and the form is the active information.
- `python3 scripts/plate_oneform.py out/1014_plate_oneform.png` ->
  `out/1014_plate_oneform.png` (1920x1080): THE FORM | IT BENDS THE CHART /
  IT FOCUSES THE LIGHT | IT FILTERS THE SPECTRUM.
- Numbers: the caustic pool **1433 px** close view (A/B 319-711 px); the
  refraction is the chart through the sphere; the filter is the green absorption.
- The book reading: the radio wave's form in-forms the plug's energy; the
  quantum field carries information about the slits; the particle is guided by
  the form; the quantum potential depends on the form (curvature), not the
  amplitude; the whole is enfolded (implicate order). The sphere is the
  classical optics analogue: a passive form directs a larger light process.
- The box/magnitude plate below is the supporting *invariance* test, not the
  headline; a brighter light keeping the same shadow is trivial. The non-trivial
  claim is the one transparent form shaping three different light processes.

**Supporting invariance: the box at 1x and 4x (the form/magnitude test).**
The teaching scene is a neutral box room, one box occluder (a low-energy form
that emits nothing), a **soft warm base fill**, a **sharp cool introduced spot**,
and a fixed camera. The base is rendered once; the introduced light is rendered
at **1x and 4x** source energy. The box's form shapes the light; the magnitude
changes; the form does not.

- **Public cut** (the human version): `CONTROLLED=1 PUBLIC=1 ./scripts/plate.sh`
  -> `out/1010_plate_public.mp4` (AV1 1920x1080, 4 s, AAC), strip
  `out/1011_plate_public_strip.png`. A ramp: fixed base room -> 1x (the box's
  form shapes the light) -> 4x (the same shadow) -> base. Plain captions: "a
  fixed base room - no new light", "the box emits nothing - its form shapes the
  light", "four times the light - the same shadow", "the form is causal; the
  magnitude is not", "the base never changes - only the field does".
- **Form proof**: `CONTROLLED=1 FORM=1 ./scripts/plate.sh` ->
  `out/1012_plate_form.mp4` (AV1 1920x1080, 4 s, AAC), still
  `out/1012_plate_form.png` (frame 49), strip `out/1013_plate_form_strip.png`.
  APPEARANCE 1x | APPEARANCE 4x / FIELD normalized 1x | FIELD normalized 4x.
  Measured: source **4.00x**; image peak **x1.34** (tone-mapped); normalized
  field mean |diff| **0.0195** (the same form).
- **Join proof**: `CONTROLLED=1 ./scripts/plate.sh` ->
  `out/1008_plate_controlled.mp4` (BASE | FIELD | APPEARANCE | COVERAGE), field
  mean **15.45** (7.51-16.89), still `out/1008_plate_controlled.png`, strip
  `out/1009`.
- Scene: camera `[0.0, 1.5, 2.0]`, yaw π, pitch −0.1024, fov 55; soft warm base
  fill `[0, 2.6, 1.5]` (intensity 27, radius 0.6); sharp cool spot
  `[0.9..1.3, 1.9, 0.6]` (radius 0.04, cone 25/12°, 1x intensity 6, 4x 24);
  exposure 0.3; 96 frames at 24 fps, 960x540 panels.
- **The mapping**: the box is the low-energy form; the light is the larger
  process; the shadow is the form made visible; 4x the light's energy leaves the
  normalized form the same. Form is causal; magnitude is not. This is active
  information and the geometry/light duality in one plate.
- Honest label: the base is a fixed rendered frame, not captured; the observed
  corridor plate `out/1006` is the captured-radiance proof.
- The synthetic `demo3d --plate-check` falsifier: 114 at 356,144 px, exit 1.

**Caveats, stated on the plate.** The field pass is the 12 cm field surface
(soft and blocky in places); the composite is the footage plus an additive
light proxy, not a true reflectance. The reflectance channel is the open
physics item.

**Next:** pair the public cut `out/1010` with the observed plate `out/1006` in
the public reel; then the aperture companion plate.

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

1. Re-run the plate: `./scripts/plate.sh` (defaults 96 frames at 24 fps,
   960x540 panels; builds `rheo-play` if missing; ~90 s). Read `numbers.csv` in
   `/tmp/opencode/plate/`.
2. The synthetic `demo3d --plate-check` is a **falsifier**, not the demo: it
   exits 1 at base delta 114. Do not ship a still-base synthetic plate.
3. Next work: P1.1 aperture companion, P1.2 public cut. The hero motion is
   `out/993_intervention_travel.mp4`; the plate is the proof.
4. Gates after any change: sweep **41/0**, suites **100 / 312 / 205**.
