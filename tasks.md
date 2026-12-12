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
- Suites **105 / 319 / 215**; sweep **51/0** (47 parallel + 4 solo; use
  `DEMO3D_SWEEP_JOBS=1`). Forest `out/1049_forest.mp4` is the authoring proof,
  not the public demo.

## P0 — one frame, one support

- [x] **P0.1 Frame audit.** `scripts/frame_audit.py` reads the bundle, prints
  scene room/camera/floor, observed poses, density bounds, and the walk
  baseline. `out/984` baseline: **2 FAIL** — scene floor 0.000 vs walk floor
  -1.330 (residual 1.330 m); scene camera `y=1.600` outside density
  `-0.785..1.415`. Observed views 16/16 inside density; density length exact.
- [x] **P0.2 Datum.** `SceneJson.floor` + `floor_scene` shift the scene
  room/panels/capsules/lights/apertures/camera by the measured datum at load;
  `seed_build.measure_floor` reads the bundle's DNSV dense section and returns
  **-1.335 m** on film-run (walk -1.33). `out/984_floor.rheob` audit **PASS**:
  floor residual **0.000 m**, scene camera `[0.16, 0.27, -0.806]` inside density,
  observed pose parity **MAE 0.0000 / NCC 1.000000**; unit test pins the shift.
  A full seed rebuild is blocked by the missing profile input
  `/tmp/opencode/filmrun_primitives.json`; the floor law itself is tested.
- [x] **P0.3 One support.** `FieldSupport::expand_to` grows the grid to the
  scene/extension rectangle; `add_floor_rect` projects the floor. Unit test
  `a_floor_rect_expands_the_one_support`. Synthetic extended room z -12:
  union **210 cells / 105 walkable / 14.0 m path** vs observed-only
  **160 / 77 / 9.0 m**; goal z -11 via `RHEO_WALK_GOAL`.
- [x] **P0.4 Density temp race.** Per-process
  `rheo_density_bundle_<pid>.bin`, removed after load; concurrent `--walk` +
  `--extent` both exit 0.
- [x] **P0.5 `--extent`.** A reconstruction seed with no mission prints
  `extent: seed room 4.28 x 3.67 (diagonal 5.64), no mission chain;
  observed-only extent`.

## Pivot (2026-12-12): depth-first scene carrier

The observed mesh (`evidence/mesh`) is a depth/appearance proxy, not the
visible base: with the observed field/density/appearance off, the court is
empty sky/ground. Scene panels/capsules are the visible base. Stop composing
the mesh over scene panels.

- [x] DepthPro2 availability verified: `~/.venvs/depthpro` imports
  `depth_pro_2`; film-run depth maps exist for 16 views (1080p, ~1.2–3.8 m).
- [x] **Depth fit:** `scripts/depth_scene_fit.py` backprojects 16 DP2 views
  (wrong evidence scale and Y-down sign found and fixed). Floor **y −1.365,
  normal [0.005, 1, −0.007], rms 0.022**; wall **x 1.475, rms 0.121**; roof
  **y 2.288, rms 0.203**; column seeds at x −1.06/−0.53/−1.42.
- [x] **PGA bay orbit:** `crates/rheo-cli/tests/pavilion_pga.rs` PASS. Floor/
  wall meet is the colonnade line; a post is a `Line3`; one `Pga3::translator`
  makes the bay; four bays + inverse close the courtyard loop.
- [x] **Scene base:** `scripts/pavilion_scene_fit.py` emits 6 panels, 39
  capsules, 4 lights (fit floor/wall/roof, post orbit, beams, benches,
  planting). Frame audit **PASS**; observed parity default **0.0**; scene-base
  observed/court stills show the pavilion and courtyard with no observed
  carrier.
- [ ] Observed appearance as panel samples/overlay on observed pages; the
  default court still shows the observed base.
- Keep `evidence/mesh` as a diagnostic/depth aid only.

## P1 — observed envelope and gate

- [x] Observed coverage mapped from the 16 poses + DNSV depth; gate at
  **z = -3.35**, beyond the observed room end. Generated parts are `inferred`;
  the observed pose parity is 0.0, so no observed pixel upgraded.
- [~] **Carrier mask.** Implemented `observed_hits_with_ids`: the gbuffer
  visibility id (`R32Uint`) is read back with depth, mapped to the DMESH4
  triangle, and an inferred hit (`p2.w = -3`) is made non-finite so
  `project_field_observed` skips it. `DMESH4` flags and the witness skip are in.
  **Still blocked:** the default player draws observed surfels/dense appearance
  outside the observed field; the mesh mask alone does not make the inferred
  mesh the visible carrier. Page state (`RHEO_PROV_MASK`) and an explicit
  carrier id in provenance.w (**1** observed, **2** scene, **4** inferred) both
  keep observed parity **0.0** but leave the court unchanged: the base render
  is still the observed field, so scene panels never become the base. A
  `RHEO_BASE_SCENE` switch beyond the density far end sets `scene.observed=None`,
  but the renderer retains its observed field/page state and the court is still
  observed dots. A scene flag cannot clear the carrier; need a second
  renderer/target for the scene base, then composite the observed overlay only
  on observed pages. Not a post-mask.
- **Performance (measured):** the observed-appearance CPU projector is the
  per-pixel sink: 1280x720 court **~112 s CPU**, 640x360 **~35 s** (98% CPU,
  GPU idle; scales with pixels, not JIT). The 7 min first run was cold JIT plus
  this projector. Iterate with `RHEO_NO_DENSE_APPEARANCE=1` and 640x360; the
  next performance gate is a parallel/GPU projector or a spatial gate that
  runs only on observed pixels. `scripts/warm_bundle.sh` warms the JIT cache.

## P2 — pavilion grammar (prototype)

- [x] `scripts/pavilion_extension.py`: 12 panels, 24 capsules, 3 lights; gate/
  courtyard, same floor/post/roof/palette. `no_shell` opens the pavilion.
- [x] `scripts/mesh_extension.py`: projects the courtyard into `evidence/mesh`
  (`DMESH4`; 454,812 tris, 440 inferred) with baked vertex colour and a
  per-triangle inferred flag. Audit **PASS**; observed parity **0.0**.
  No-appearance control renders the extension posts/benches/roof/floor.
- [ ] **Default composite.** Blocked by the P1 carrier architecture: the
  observed surfel/dense base still covers inferred mesh at novel poses.
  Scene-only extension is solid (posts/benches/roof/floor); observed pose
  parity is 0.0.
- [ ] Port the Python family to the Rust `HolonBlueprint`; connect to `floor`/
  support directly. Gate: floor step < 0.01 m; post spacing / wall residual
  < 0.02 m; roof line continuous.

## P3 — free-roam

- [x] Walk from an observed pose through the gate, around the courtyard, and
  back: **24.0 m path**, 336 support cells, **175 walkable**, 3 apertures,
  min clearance **0.50 m**, max step 0.00, return **reached true**.
- [x] Scene-base walk artifact `out/1050_pavilion_fit.mp4` (4 s, 48 poses,
  12 fps); first public cut `out/1051_video_to_courtyard.mp4` (2 s source +
  3.5–4 s inferred colonnade, 1280×720, AV1/AAC, no text).
- [ ] Observed-overlay on observed pages; the default court still uses the
  observed base.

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
- [ ] **Warm cache after a WGSL edit.** `scripts/warm_bundle.sh
  out/1050_pavilion.rheob out/1050_pavilion_mesh.rheob` once, then iterate in
  one `RHEO_CONTROL` player. The 100% CPU / 0% GPU first run is NVIDIA JIT,
  not scene cost; do not time it. Check `DZOG_PIPELINE_CACHE_LOG=1` for a hit.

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
