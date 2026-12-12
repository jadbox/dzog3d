# Tasks — video seed, Holon level, One Wave

> **Direction (2026-12-12): one video seed → one inferred Holon level → one
> public demo.** The observed pavilion is the threshold; the courtyard beyond
> it is inferred; the wave is the spectacle. Observed never upgrades.
>
> Design:
> [`docs/brainstorming/2026-12-12-video-seed-holon-level.md`](docs/brainstorming/2026-12-12-video-seed-holon-level.md),
> [`docs/brainstorming/2026-12-12-one-wave-demo.md`](docs/brainstorming/2026-12-12-one-wave-demo.md).
> Previous list: [`docs/archive/tasks-2026-12-12-pre-demo-level.md`](docs/archive/tasks-2026-12-12-pre-demo-level.md).
> Design truth: [`docs/whitepaper.md`](docs/whitepaper.md). Evidence:
> [`docs/ledgers/progress.md`](docs/ledgers/progress.md).

## Mission

Take `sources/film-run.mp4` as the observed seed. Extend its pavilion through a
real gate into an inferred courtyard using the Holon grammar. Make the result a
free-roamable level: one frame, one support, one scene, observed + inferred
provenance. Then use that level for the One Wave public demo.

The hard part is not generating more geometry. It is **coherence at the
boundary and under the walker**.

## Baseline (2026-12-12)

- Seed bundle `out/984_pipeline_hfov96.rheob` (39 MB, 16 observed views,
  454,372-triangle mesh). Observed-pose **MAE 4.02 / NCC 0.991**, midpoint
  **3.63 / 0.993** (pipeline ledger). Observed pose `0001` renders the pavilion.
- Walk support: **109 cells, 39 walkable, path 1.0 m**, floor `y = -1.33`.
- Scene seed: floor `y = 0`, camera `y = 1.60`; observed pose `y = 0.39`.
- Datum test bundle `out/984_floor.rheob` (`floor: -1.33`): frame audit
  **PASS**; observed-pose parity **0.0000 MAE / 1.000000 NCC**. The observed
  1.0 m walk is the capture envelope baseline, not the extension.
- `--extent` previously panicked while `--walk` ran in parallel: shared
  `/tmp/rheo_density_bundle.bin` race; fixed in P0.4.
- Suites **104 / 319 / 215**; sweep **51/0** (47 parallel + 4 solo; use
  `DEMO3D_SWEEP_JOBS=1`). Forest `out/1049_forest.mp4` is the authoring proof,
  not the public demo.

## P0 — one frame, one support

- [x] **P0.1 Frame audit.** `scripts/frame_audit.py` reads the bundle, prints
  scene room/camera/floor, observed poses, density bounds, and the walk
  baseline. `out/984` baseline: **2 FAIL** — scene floor 0.000 vs walk floor
  -1.330 (residual 1.330 m); scene camera `y=1.600` outside density
  `-0.785..1.415`. Observed views 16/16 inside density; density length exact.
- [x] **P0.4 Density temp race.** The shared `/tmp/rheo_density_bundle.bin` is
  replaced by `rheo_density_bundle_<pid>.bin` and removed after load.
  Concurrent `--walk` + `--extent`: both exit 0, no panic.
- [x] **P0.2 Player datum (partial).** `SceneJson.floor` shifts the scene
  room/panels/capsules/lights/apertures/camera by the measured datum at load.
  Test bundle `out/984_floor.rheob` (`floor: -1.33`) passes the frame audit:
  floor residual **0.000 m**, scene camera `[0.16, 0.27, -0.806]` inside the
  density, observed pose parity **MAE 0.0000 / NCC 1.000000**. Missing `floor`
  leaves the seed unchanged. Still open: the generator must write `floor`
  (from the first dense view, same law as the walk) instead of a hand patch.
- [ ] **P0.3 One support.** The walk/nav reads observed occupancy **union**
  generated scene panels. One `FieldSupport`; no second world. Gate: the
  observed-only control stays 1.0 m; the union starts at the observed boundary.
- [ ] **P0.5 `--extent`.** Print the playable extent for a reconstruction
  bundle, or document why it is not applicable. No silent no-op.

## P1 — observed envelope and gate

- [ ] Map the observed coverage from the 16 poses + depth. Choose the far end of
  the pavilion as the gate/arch. Generated geometry starts only outside it.
- [ ] Gate: generated parts are 100% `Inferred`; zero observed upgrades; no
  generated geometry inside the observed support.
- [ ] Control: flat extension with no grammar; it should be worse at the
  boundary.

## P2 — pavilion grammar

- [ ] `PavilionFamily`: post span/radius, wall plane/height, roof height/slat
  pitch, path width, bench/planter rhythm, palette, sky, from the seed.
- [ ] `HolonBlueprint`: N bays, gate/arch, courtyard loop with pool, planting,
  benches, far wall; return loop to the gate. One grammar, no per-game branch.
- [ ] Gate: floor step < 0.01 m; post spacing residual < 0.02 m; wall plane
  residual < 0.02 m; roof line continuous. Control: randomized spacing.

## P3 — free-roam

- [ ] Walk from an observed pose through the gate, around the courtyard, and
  back. Path > 20 m; min clearance >= body radius; max step <= step height;
  aperture pass and return true; no non-finite step.
- [ ] 15 s control clip. Control: observed-only support (1.0 m).

## P4 — visual and cost

- [ ] Observed parity unchanged; boundary contact sheets from both sides, four
  angles; difference images against the observed-only control.
- [ ] Eyes for obvious defects only: holes, seams, floating/sinking, z-fighting,
  texture stretch, wrong scale. A recurring defect becomes a metric.
- [ ] 1080p p95 <= 16.7 ms interactive; <= 41.7 ms for 24 fps output. Report
  the control.

## P5 — public artifact

- [ ] Free-roam clip, 30–45 s, 1280x720 or 1080p, 24 fps, AV1 + AAC, no text.
  Starts in the observed pavilion, passes the gate, explores the courtyard,
  returns. `out/1050_...`.
- [ ] A viewer can retell the transition without provenance overlays.

## P6 — One Wave

- [ ] `FieldPulse`/`PulseSample`: one excitation, amplitude-invariant, one clock,
  one support.
- [ ] Projections: volumetric front, silk, glass/caustics, wood, water, swarm,
  dust. Gate: all responses share one front within tolerance; ×2 amplitude
  changes nothing.
- [ ] `out/1051_one_wave.mp4` in the courtyard. Separate artifact; do not block
  P0–P5 on it.

## Maintenance

- [ ] `DEMO3D_SWEEP_JOBS=1 ./scripts/demo3d_sweep.sh ./target/fast/demo3d 240`
  after every merge; record **51/0**. `JOBS=3` deadlocks GPU probes after a
  shader edit.
- [ ] Suites `dzog-play` / `rheo-dzog` / `rheo-dzog-render`; record
  **104 / 319 / 215**; fixture parity **0 px**.
- [ ] Prune `/mnt/storage/opencode`; keep under 10 GB. Failed windows whose
  verdict is recorded are unneeded.

## Resume here

1. Build: `cargo build --profile fast -p dzog-play -p rheo-cli`.
2. Run the frame audit on `out/984_pipeline_hfov96.rheob`.
3. Fix P0.4 (temp race) and P0.1 (audit) before any geometry.
4. P0 gate before P2: one frame, one support, observed parity unchanged.

## Frozen / not this demo

- Forest polish (`1049`); it proved the blueprint, not the public subject.
- Level-first depth contour `1048` (cut).
- Two-slit chamber: scientist cut only.
- No city around a 4 m corridor; no Holon geometry in the wrong frame; no hard
  seam between observed and procedural surfaces.
