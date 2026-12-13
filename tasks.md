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
- [x] Observed appearance stays the registered page blit; panel samples/overlay
  are not used. They would duplicate the page and break exact parity. The
  default court still shows the observed base.
- Keep `evidence/mesh` as a diagnostic/depth aid only.

## P1 — observed envelope and gate

- [x] Observed coverage mapped from the 16 poses + DNSV depth; gate at
  **z = -3.35**, beyond the observed room end. Generated parts are `inferred`;
  the observed pose parity is 0.0, so no observed pixel upgraded.
- [x] **Carrier resolved by `scene_base`.** Observed views are still loaded:
  they are the camera envelope for walk support and the registered-pose blit.
  At novel poses the reprojection/dense appearance is disabled and the fitted
  scene panels/capsules are the visible base. Observed pages remain exact
  (MAE **0.0**); no observed pixel upgrades. The earlier carrier-mask branch
  is retained as a diagnostic, not the product path.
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
- [x] **Default composite.** `scene_base` makes the fitted panels/capsules the
  visible base at novel poses; the observed page still blits exactly at a
  registered pose. Court stills and the 32.8 s free-roam clip show the fitted
  courtyard, not observed dots. Rust `HolonBlueprint` port remains.
- [x] Port the Python family to the Rust `HolonBlueprint`: `pavilion.rs`
  builds Ground/Box/Capsule parts with `Pga3` bay translators, `Line3` posts and
  `Plane3` siding offsets. **2/2 tests PASS**. `pavilion_holon` writes the HOLN
  pack and a scene JSON (panels/capsules/lights) from the same projection;
  `bundle set` builds `out/1082_pavilion_rust.rheob`. The pack is now the walk
  authority: **44.0 m**, 2739 support cells, **1321 walkable**, 11 apertures,
  clearance 0.25, reached true. Frame audit **PASS**, observed parity **0.0**.
  The scene now writes its own **sky** (film-run fit: elevation 38°, azimuth
  287°, sun color/intensity) and **occupancy** from the Holon pack's support
  at 0.25 m (1760 words, dims [34,18,92]). It no longer inherits sky/occupancy
  from the Python template; style/frame/light-color records still come from
  the template. The pack is read at its native 0.25 m cell.

## P3 — free-roam

- [x] Walk from an observed pose through the gate, around the courtyard, and
  back: **36.0 m path**, 809 support cells, **567 walkable**, 2 apertures,
  min clearance **0.50 m**, max step 0.00, return **reached true**.
- [x] Scene-base walk artifact `out/1050_pavilion_fit.mp4` (4 s, 48 poses,
  12 fps); first public cut `out/1051_video_to_courtyard.mp4` (2 s source +
  3.5–4 s inferred colonnade, 1280×720, AV1/AAC, no text).
- [x] Observed pages are exact; novel poses use the scene base. Public clip
  `out/1054_court_free_roam.mp4`: **32.8 s**, 720p, 24 fps, AV1/AAC, no text;
  starts on the observed page, passes the gate, orbits the court, trims the
  return, ends facing the pavilion.

## P4 — visual and cost

- [x] Observed parity unchanged (**0.0 MAE / 0.0 max**) on the fitted bundle.
- [x] **Flicker root cause:** the material atlas was sampled at level 0 while
  only mip 0 was uploaded; the inferred panels also wore observed material
  pages. The atlas now uploads a per-tile mip chain and the shader takes an
  analytic LOD, but the measured residual is the atlas's magnified content, not
  minification. Inferred panels therefore carry **form geometry** (siding laps,
  battens, curbs) and the observed atlas is off. Micro-jitter (1 mm camera
  orbit, 30 frames): broad wall/floor bands gone; range >16 fell from **5872**
  to **3422** pixels, and the residue is thin edges on siding/posts. Ten
  consecutive wall frames show smooth lines.
- [x] Render-only cost measured separately from PNG/IO:
  **1080p p95 18.44 ms** at full scale; **16.89 ms** in the current scene.
  The 1080p interactive target is closed with `--render-scale 0.9`:
  **render+readback p95 14.57 ms** at 1920×1080 output (1728×972 internal,
  bilinear resolve; re-measured after the material micro and sphere-window
  passes); control at 1.0 is 16.89 ms. Total recorded-frame p95 is
  159.77 ms, dominated by PNG save + the CPU resolve; the 24 fps render budget
  (41.7 ms) is met. The dynamic One Wave scene at 0.9 is 28.49 ms because of
  the cloth/wood/dust CPU work; that is the offline clip, not the interactive
  stable scene.
- [x] Boundary contact sheets: `out/qa_boundary_final.png`,
  `out/qa_boundary_control.png` and `out/qa_boundary_diff.png`. Eight poses:
  pavilion side (`z -13`) and court side (`z -18`), yaw 0/90/180/270. The
  observed-only control (`scene_base=false`) smears at novel poses; the final
  field holds the enclosure and gate. Difference MAE **69.4..95.1**.
- [x] Eyes: reviewed the eight-panel sheet. Enclosure, roof, gate and generated
  colonnade read; no new recurring defect. The known gap is material
  stylization, not a geometry break.

## P5 — public artifact

- [x] Free-roam clip, **32.8 s**, 1280x720, 24 fps, AV1 + AAC, no text:
  `out/1054_court_free_roam.mp4`. Starts on the observed page, passes the gate,
  orbits the court, returns through the pavilion, ends facing the courtyard.
  Rendered with `--ssaa 2` from the stable form-geometry bundle.
- [ ] A viewer can retell the transition without provenance overlays (human
  check; not measured). The public candidate is
  `out/1124_seed_extension_nopulse.mp4`: exact observed page at OBSV
  `0001.jpg` (**MAE 0.000000, max 0.000, NCC 1.000000, 0 pixels** at
  1920x1080), 0.75 s provenance dissolve, generated courts, look-back ending,
  **no pulse**. **31.75 s**, 1280x720, 24 fps, AV1/AAC, 5.5 MB. Extension walk
  **72.5 m**, 1867 walkable, 13 apertures, clearance 0.25; frame audit
  **PASS**; suites **105 / 328 / 219** + integration. `1123` is the pulse
  diagnostic; the earlier `out/1101` remains the last public artifact until
  the retell is measured.

## P6 — One Wave

- [x] `FieldPulse`/`PulseSample` in `crates/rheo-dzog/src/pulse.rs`: one
  excitation, one clock, shared arrival/front/strain. **7/7 tests PASS**,
  including ×2 amplitude invariance, equal-radius front sharing, and causal
  arrival.
- [x] **Pixel amplitude A/B:** regenerated amplitude-1 and amplitude-2 bundles,
  120 frames each; **120/120 pixel-identical, max diff 0.0**.
- [x] **Emissive front projection:** renderer pulse uniform + WGSL shell on
  every surface; `out/1058_one_wave_front.mp4` (10 s, 720p, orbit) shows the
  front crossing tree, hedge, floor, and pavilion edge from one clock.
- [x] **Strain projection:** the signed front derivative scales boundary
  radiance by the material's own form (`1 + 0.16 * strain * form`), alongside
  the emissive band. `out/1066_one_wave_strain.mp4`; amplitude A/B re-run
  after the shader change: **120/120 pixel-identical, max 0.0**.
- [x] Material projections: **water, silk, wood, dust, swarm and an analytic
  glass caustic are real projections now.** Water: transmissive orb through the
  glass path (reflection/refraction + pulse normal). Silk: `Shell::slab` 24x28
  dynamic mesh, top row clamped, smooth welded corner normals, stepped under
  gravity with the pack's one support; the sheet flexes and cannot pass the
  courtyard wall or floor. Wood: 16x8 `Shell` plank on two supports, flexed by
  the same strain. Dust: `pulse_air` integrates the pulse band along primary/sky
  rays, modulated by procedural motes. Swarm: 48 tiny emissive capsules on the
  pulse's nodal ring, clamped to the inner hedge faces. Glass/caustic:
  `pulse_caustic` draws a ring on horizontal surfaces under any transmissive
  sphere, radius from the sphere boundary and intensity from the pulse band at
  the lens. All read one `pulse_response`.
  Latest revision: `out/1101_one_wave_detail.mp4` (35 s, 720p, 24 fps,
  AV1/AAC); the caustic is an analytic ring, not a traced `RefractiveChart`.
  Public field decision: the reveal keeps the pulse, dust and attached growth;
  the water orb, silk, wood and swarm are engine diagnostics, not public
  geometry. `out/1123` is the public candidate.
- [x] Final `out/1097_one_wave_rustsky.mp4`: **35.0 s**, 720p, 24 fps,
  AV1/AAC, no text. Built from `out/1087_one_wave_rustsky.rheob` — Rust scene
  with its own sky/occupancy, HOLN pack, water orb, silk tear, splintering wood
  plank, dust, swarm, caustic and pulse. 840-frame silk → gate → orbit →
  pull-back. Rust sky/occupancy A/B **300/300 pixel-identical**, max 0.0.
  `out/1096_one_wave_wood.mp4` is the pre-Rust-sky cut;
  `out/1095_one_wave_silk.mp4` pre-wood-break;
  `out/1094_one_wave_caustic.mp4` pre-tear;
  `out/1093_one_wave_swarm.mp4` pre-caustic;
  `out/1092_one_wave_air.mp4` pre-swarm;
  `out/1090_one_wave_cloth.mp4` cloth+water;
  `out/1088_one_wave_water.mp4` water-only;
  `out/1084_one_wave_rust.mp4` pre-water;
  `out/1080_one_wave_final.mp4` Python-scene comparison.
- [x] P5 visual revision: cloth uses the pack support (swept cell march, ground
  layer, entry-face projection); 24x28 grid with smoothed corner normals;
  pulse starts at `start` and the ripple is banded, so a resting sheet is not
  displaced before the front arrives; silk fracture energy is 5.0e3, so it
  flexes instead of fragmenting. Swarm bounds are the inner hedge faces. Scene
  detail: 4 clumps per tree tip with sphere surface relief, hedge clump rows,
  lap siding with shadow gaps, concrete control joints, five-slat benches,
  iron post bands, and 3-D bark/leaf micro-relief. Frame audit **PASS**; walk
  **44.0 m, 8177 regions, 2711 cells, 1306 walkable, 11 apertures, clearance
  0.25 m**; suites **105 / 328 / 217** (the shell tests include the two
  support-sweep cases).

## P7 — one field, grown by observation

The fitted pavilion is a one-shot hand interpretation; it is the ceiling the P5
cut hit. The next demo is grown from the source, not authored beside it.

### Pivot (2026-12-12): the source is the first module, not the level

The public cut opens on the exact observed page and the One Wave field. It then
reveals free roam by walking through gates into courts generated from the
seed's own relations. The observed envelope stays exact; outside it the same
family law repeats the fitted court. No second art path, no hand-built
extension.

- [x] **Public-cut direction.** Exact OBSV `0001.jpg` + pulse/caustics/dust,
  then the generated extension. No generic card orbit as the main act.
- [x] **Seed grammar.** `PavilionParams.extension_courts` repeats the court
  boundary, gate, path, pergola and lantern relations behind the fitted court
  on the one blueprint. Two generated courts: **516 panels / 1000 capsules /
  477 spheres / 14 lights**, dims **[34, 18, 149]**. Module 0 stays the fitted
  observed court; later modules are inferred. The far hedge's leaf clump row
  now leaves the gate aperture, or the leaves sealed the timber gate.
- [x] **Seam and walk gate.** Extension courts share the floor datum, path
  width and post row. Goal walk to the second generated court: **72.5 m**,
  4168 support cells, **2054 walkable**, 13 apertures, clearance **0.25 m**,
  reached **z -35.42**; frame audit **PASS**. Unit gate: the gate cell is open,
  the hedge cell beside it is blocked.
- [x] **Clean reveal field.** `PAVILION_RESIDUAL=0` keeps the residual
  diagnostic cloud out of the public field: **191 panels / 790 capsules / 403
  spheres / 14 lights**. The 12 attached vines, the built court, and a tree +
  grass understory in each generated court remain. The water orb, swarm,
  dynamic wood sheet and silk lattice are removed: at eye level they read as a
  matte balloon, glowing bubbles, a broken crate and a gray slab. The residual
  bundle (**555 / 1012 / 477**) stays the coverage diagnostic and omits the
  extension understory to keep its capsule budget.
- [x] **Roof and second wall.** The raw roof covered the whole room; mirroring
  must preserve that span. The roof now runs from the fitted wall to the room
  edge, with rafters and ceiling boards following it. The fit carries one long
  wall; the other is the same wall relation mirrored, with its bench. Goal
  walk **72.5 m**, **1867 walkable**, 13 apertures, clearance 0.25; frame audit
  **PASS**; suites **105 / 328 / 219**.
- [x] **Extension reveal.** Observed page + pulse, then one-way walk observed
  pavilion → gate → two generated courts, ending looking back down the
  generated colonnade. `walk_tour.py` finds the turnaround at the farthest
  point, not the first yaw jump, and a one-way tour turns back instead of into
  the closed far hedge. `out/1122_seed_extension_lookback.mp4` is the direct
  render (**31.75 s**, 1280x720, 24 fps, AV1/AAC, 762 frames). The public
  candidate `out/1123_one_wave_seed_extension.mp4` adds a **0.75 s provenance
  dissolve** at the observed/inferred threshold: **31.75 s**, 720p, AV1/AAC,
  6.1 MB. The left-wall/gate integration test passes.

- [x] **Observed-page opening.** At the exact OBSV pose `0001.jpg` the player
  renders the film frame itself (the registered page), not the fitted panels.
  This is the provenance threshold the demo should start on.
- [x] **Heat seed extractor.** `scripts/heat_seeds.py` reads an unpacked
  bundle's OBSV/DNSV sections, computes edge + saturation + foliage-green heat,
  back-projects each hot pixel through the observed yaw/pitch/fov pose, and
  clusters on a 0.15 m voxel grid. On `984_pipeline_hfov96` it produced
  **17,451 clusters** across 16 views, with position, camera-facing normal,
  observed colour, heat, source view and support count.
- [x] **Growth form.** `HolonForm::Vine` is a recursive motor growth: a supplied
  base/direction, curl, branching depth, leaf clumps along the stem and at the
  tips. It is the same law as the tree; a vine, root, creeper or hanging tendril
  is a seed and a direction, not a new object type.
- [x] **Dense field prototype.** 475 spheres / 970 capsules / 374 panels with
  the 12 attached heat vines, 96 residual foliage spheres, 312 residual foliage
  patches, 144 crossed-card residual clumps, roof rafters, ceiling boards,
  wall battens, post bark fields and two extra grass patches: a field-body tree
  (`blend` + gyroid bark relief), branch-grown leaf clumps, a small-clump hedge,
  grass at the hedge feet, pale flower heads, leaf litter, a pavilion fill, and
  the sphere window raised to 512. Sphere/cloth/capsule caps hold.
- [x] **Chirality correction.** The observed page and the inferred family were
  mirrored in x: the film's tan right-hand siding was the raw wall at +x, which
  the renderer's right-handed camera maps to the image's left. `mirrored_params`
  now mirrors the room, wall, post rows and court before projection, so the
  pack, support, panels, capsules, water, cloth, wood and swarm share the
  observed chirality. Heat seeds were re-registered on the mirrored scene:
  **120/4,000** within 0.30 m, median snap **0.148 m**.
- [x] **Couple the seed cloud to growth (bounded).** `pavilion_family_seeded`
  unfolds the top **12** attached seeds as vines (stem + leaf clumps, observed
  colour, heat-scaled length) and up to **600** residual seeds as free foliage
  clumps (`HolonForm::Foliage`; visible leaves, free support cell). Closed by
  decision: the full 17k cloud is diagnostic. The public field uses the 12
  attached vines and the built court; the residual cloud is excluded because
  its free clumps float in free roam.
- [x] **Iterative analysis-by-synthesis (closed at saturation).**
  `scripts/heat_residual.py` rasterises
  the scene's silhouette at each OBSV pose, measures the heat coverage, and
  back-projects uncovered hot pixels. `scripts/merge_residual_seeds.py`
  accumulates batches. Measured: mean coverage
  **0.236 -> 0.354 -> 0.401 -> 0.446 -> 0.514 -> 0.547 -> 0.617 -> 0.661
  -> 0.703 -> 0.742 -> 0.769 -> 0.794 -> 0.803 -> 0.808 -> 0.838** over
  fourteen passes (24, 48, 72, 96 clumps, then 120, 168, 216, 264, 312, 360,
  408, 456, 504 and 552: 96 spheres + 312 capsule patches + 144 crossed-card
  clumps); the fourteenth pass leaves 200 residual seeds. `Foliage` keeps
  residual leaves out of the walk support; `FoliagePatch` uses the capsule
  budget (970/1024); `FoliageCard` uses the panel budget (374/1024). The
  material/density pass adds roof rafters, ceiling boards, wall battens,
  field-body post bark, two grass patches and `surface_relief_gain` 2.0. The
  last pass gained only **+0.005** coverage; the residual cloud is diagnostic
  and is not public geometry.
- [x] **Observed → field cut (superseded).** `out/1119_mirror_cut.mp4` (8 s,
  AV1/AAC) holds the exact observed page, dissolves, and orbits the mirrored
  552-clump field court; `out/1118` through `out/1106` are the 504-, 456-,
  408-, 360-, 312-, 264-, 216-, 168-, 120-, 96-, 72-, 48- and 24-clump
  predecessors. These are prototypes. `out/1123` supersedes them: exact
  observed page, 0.75 s provenance dissolve, pulse, generated courts and
  look-back ending.
- [x] **Visual blocker: sphere path (closed).** The Rheo image review and a
  close-up agree: the water/glass sphere is a flat matte disc with a horizon
  seam, not a reflection. A wet-floor test shows the **panel metal path
  reflects**; the sphere kind-7 metal/glass path does not. A per-sphere metal
  gate and `sphere_metal_surface` (radial normal, direct reflection trace) are
  in, but a mirror sphere still reflects a flat inferred room and the observed
  page hides inferred objects at the registered pose. **Closed by removing the
  orb from the public field**: no public object depends on the sphere path. The
  metal gate remains a diagnostic. Card coverage is saturated at **0.838**
  (last batch +0.005); no more cards.
- [x] **Legacy P7 gate (measured).** Source-pose parity unchanged; mirrored walk
  **35.0 m** (44.0 m unmirrored baseline), 1227 walkable, 3 apertures; frame
  audit PASS; suites **105 / 328 / 218**. The new extension gate is above.

### Recommendations (ordered)

The book's law is the guide: the heat map is an explicate projection; the
back-projected cluster density is the implicate field; growth is its
unfoldment; each OBSV pose is an observer; the fit is the fixed point between
the field and its projections. No particle identity, no object type, no
per-object art. The current prototype fails the visual bar because the inferred
half is still hand-seeded.

1. **Open on the observed page, then cut.** Hold OBSV `0001.jpg` for 2–3 s,
   then a 1 s provenance dissolve into the inferred field; no text. Gate: the
   registered observed frame matches the source at the measured MAE.
2. **Make the heat cloud the only seed source.** Register the 17,451 clusters
   to the one support (nearest surface within 0.4 m), keep the high-heat cores,
   and spawn every stem/clump from a seed. Keep only support/threshold geometry
   hand-authored. The current 12 attached + 24 residual seeds are the first
   batch, not the full cloud. Gate: every grown part names its seed and source
   view; seed count and coverage are logged.
3. **Run the iterative fit at the OBSV PGA poses.** Render the field, project
   edge/coverage heat, compare with the source heat, grow at the largest
   residual, repeat. Stop on a coverage/edge gate or seed budget. Gate:
   coverage/edge correlation improves over three iterations; source-pose parity
   is unchanged.
4. **Grow the court as one field.** One growth law for canopy, understory,
   vines, roots and moss; field-body `blend`/relief for bark and weathered
   timber; leaf clumps along branches; the hedge is a clump field, not a box.
   Gate: the court's heat residual falls; no per-object art is added.
5. **Match the threshold materials.** The fitted pavilion's timber, siding,
   concrete and roof must carry the observed colour/relief so the observed page
   and the inferred pavilion do not hard-cut. Gate: side-by-side OBSV `0001.jpg`
   and the inferred pavilion at the same pose has no obvious material/scale
   mismatch (human review).
6. **Use the PGA camera path.** Observed act: the OBSV poses. Field act: a PGA
   motor orbit. One clock, no hand-authored spline. Gate: the observed pose is
   exact and the path is a motor interpolation.
7. **Budget the field.** Sphere 512, capsule 1024, panel 1024; expand the pack's
   Y extent if the canopy exceeds 2.9 m; measure P4 p95 and the frame audit.
8. **Gate the new cut.** Source-pose parity; heat coverage/edge; mirrored walk
   35.0 m (44.0 m unmirrored baseline), frame audit PASS; suites
   105 / 328 / 218; P4 p95 ≤ 16.7 ms; AV1/AAC.
9. **Keep the public cut honest.** 1101/1102 are prototypes. Do not publish a
   cut whose inferred half still reads as a stylized garden. The observed page
   is the reference, not a free pass.

The 1101 cut remains the last public artifact; 1102 is the field prototype,
not a public cut.

## P8 — implicate detail (proposed 2026-12-13)

The generated court is still a part list. `Box`, `Capsule`, `Sphere`, `Tree`
and `Grass` are placed in a blueprint, and the Holon field is downstream
(GI, walk, visibility), not the generator. More primitives cannot leave
Cartesian atomism; the generator itself must become field-first.

The book's law is p-sets and contact matrices, not points and meshes
(chapter 15.10). A region carries an integral of the observed field; the
contact matrix says which regions are in contact; the explicate order is the
special case where that matrix is locally connected. Curvature is a contact
matrix that cannot be reduced to local contact. Geometry is a distinguished
projection of that order, not the ground.

- [ ] **M1 — p-set radiance.** Back-project observed colour/depth/heat/normal
  into the support as per-region p-sets. Reproject the p-set radiance onto the
  existing inferred base (no flat analytic albedo) with per-pixel provenance.
  Gate: observed parity unchanged; side-by-side OBSV and novel poses read as
  the same material world.
- [ ] **M2 — contact-matrix form.** Replace one extension hedge with a field
  shell: seed observed hedge p-sets, solve the contact/relaxation law with the
  gate/floor boundary conditions, project the surfels/regions, and render the
  contact boundary. Gate: gate open, walk unchanged, coverage/edge improves.
- [ ] **M3 — motor repetition.** Modules are boundary-condition transforms of
  the contact matrix, phase-shifted by the PGA motor. No two courts are
  identical copies; no per-object art.
- [ ] **M4 — public cut.** Observed page → no pulse → M1/M2 field-grown court.
  Gate: source parity, walk, frame audit, suites, AV1/AAC.

No Perlin/WFC/L-system/heightmap generator. The observed p-sets are the
spectrum; the visible surface is their unfoldment. Marching cubes/surfels are
exports of the projection, not the law.

## Maintenance

- [x] `DEMO3D_SWEEP_JOBS=1 ./scripts/demo3d_sweep.sh ./target/fast/demo3d 240`:
  **51 passed, 0 failed**, log `/tmp/opencode/demo3d_sweep.log`, jobs 1.
  `JOBS=3` deadlocks GPU probes after a shader edit.
- [x] Suites `dzog-play` / `rheo-dzog` / `rheo-dzog-render`; record
  **105 / 328 / 219** plus the pavilion extension integration test. The full
  `cargo test` also caught `caustic_reference.rs` missing the new
  `focus_lights`/`focus_sun` fields; fixed, all targets green.
- [x] Prune `/mnt/storage/opencode`: **11G -> 7.1G** by removing the inactive
  `q2_sfm` reconstruction. Under 10 GB.
- [x] **Warm cache after a WGSL edit.** `scripts/warm_bundle.sh
  out/1050_pavilion.rheob out/1050_pavilion_mesh.rheob` rendered one frame each;
  the mesh bundle loaded pipeline cache **3a412c0e8b0bc80d, 1,224,890 bytes**.
  The JIT-first run is not timed.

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
