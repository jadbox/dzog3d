# Tasks — video → free-roaming world

Target: turn `sources/film-run.mp4` into a free-roaming, playable world that
preserves the film’s material and feeling. One Holon field, one support, one
provenance. The generator is a **contact-matrix unfoldment**, not a primitive
list.

The book’s law: a region carries a **p-set** (the integral of the observed
field over that region); the **contact matrix** says which regions are in
contact; the explicate order is the special case where that matrix is locally
connected. Geometry is a projection of that order. See
`../The_Undivided_universe.md` chapter 15.10.

## Current

**M2 is closed.** Next is **M3 — contact boundary form**: one 2.5 m hedge
segment as a contact boundary, not a `Box`. M4 and M5 follow.

## Baseline (closed, do not redo)

- [x] `out/1124_seed_extension_nopulse.mp4`: exact observed page, 0.75 s
  provenance dissolve, generated courts, no pulse. **31.75 s**, 720p, 24 fps,
  AV1/AAC. `out/1123` is the pulse diagnostic.
- [x] Source parity **MAE 0.000000 / NCC 1.000000** at 1920×1080; walk
  **72.5 m / 1867 walkable / 13 apertures / 0.25 m**; frame audit **PASS**;
  suites **105 / 328 / 219** + integration; demo sweep **51/0**.
- [x] Boundary QA: `out/qa_boundary_final.png`,
  `out/qa_boundary_control.png`, `out/qa_boundary_diff.png`.
- [x] Prune `/mnt/storage/opencode` to **7.1 GB**; warm cache
  `3a412c0e8b0bc80d` loaded.
- The current `Box`/`Capsule`/`Sphere` generator is the baseline to replace.

## M1 — p-set radiance (start here)

Goal: make the film’s own radiance visible on the inferred pavilion/court
through the existing panel-page path, not flat albedo.

The hook is already in `room.wgsl:appearance_albedo` (Rheo read): `Panel.sample`
→ texture atlas → `observed_textures`; page alpha `255` carries observed
radiance, `0` is reflectance detail. `scripts/panel_pages.py` bakes the pages
from the SfM track.

- [x] **One-panel test (finding).** Panel 10 is the 15.6 m wall. At 64 texels
  it baked 15x64 seen 0.05; at 256 texels it baked 60x256. The page hook works
  (`Panel.sample` → atlas → `appearance_albedo`), but the wall is one region,
  so the page is mostly unseen and reads as a flat tan gradient. No film grain.
- [x] **Region granularity (corrected).** The visible wall is **continuous**
  again; bay-sized p-sets are material-table data, not box seams. The old
  seven-bay split made the corridor patchwork. `long_walls_are_continuous`
  pins one right-wall panel; the public API test pins two walls. Walk/audit:
  72.5 m, 1890 walkable, PASS.
- [x] **Tool fix.** `scripts/panel_pages.py --no-seed` now packs a full scene
  bundle; the old `--seed` path only worked for seed bundles.
- [x] **Direct coverage finding.** Bay 10 and bay 12 at 128 texels are
  **unseen** by all 16 fit views. Bay-sized regions are necessary but not
  sufficient: direct pages only cover observed bays. Unseen bays must inherit
  a material p-set (M2), not a fake page.
- [x] **Court test (form + albedo).** Direct pages are not used on inferred
  panels. The court/extension use the M2 material table; the form remains M3.
- [x] **Gate.** Observed parity unchanged; material p-set values logged; the
  form-only corridor and the table are the honest baseline.
- [x] Unseen panels get no observed page; the transfer path labels
  `inferred-from-p-set`. The honest albedo remains for the rest.

## M2 — material p-set transfer

Goal: the generated courts inherit observed material p-sets by contact, not by
per-object colours.

- [x] **Two-bay wall test.** Bay 10 (unseen) inherited bay 22’s page by
  `--transfer 22`; the page alone was a tan smear. The lap boards and battens
  were on the **exterior** face. Moving them to the corridor face plus the
  transferred page makes the unseen bay read as lap siding.
  `out/qa_wall_transfer.png`; walk **72.5 m / 1890 walkable**, audit **PASS**.
- [x] **Pair review.** Rheo roles forwarded; the model sees the lap siding but
  flags a colour/shadow mismatch between transferred and source bays. Both
  pages are reflectance (alpha 0), so the mismatch is receiver lighting/contact,
  not a page claim. The p-set table must separate radiance from reflectance.
- [x] **Full-corridor test.** Scaling the page transfer to all bays makes the
  corridor white/zebra: the source bay is only **2% seen**, so its page mean is
  dominated by the white fill. `out/qa_corridor_siding.png` compares the
  form-only corridor (lap geometry + siding albedo) with the false page mean.
- [x] **Coverage rule.** A page below a coverage threshold is not an
  observation. Transfer form/albedo only; gate page transfer on source
  coverage. The honest form-only corridor is the baseline.
- [x] **Integration coverage.** The public API test now pins **two continuous
  walls**; the test-only coverage write went through `rheo_write`.
- [x] **Readability pass.** Rheo flagged flat banding. Lap protrusion
  **0.03 -> 0.012**, board gap **0.84 -> 0.92** of pitch, siding albedo
  **[0.30,0.26,0.22] -> [0.38,0.31,0.24]**, pavilion fill **1.2 -> 2.0**.
  The corridor now reads as lit timber, not zebra. `out/qa_corridor_readability.png`.
- [x] **OBSV page baker.** `scripts/observed_pages.py` projects panel samples
  into the 16 render-frame OBSV pages. Coverage is solved: **14 of 15 wall
  bays** are observed (bay 22 unseen, transferred from 20). Floor, path and
  wall means project correctly.
- [x] **De-light attempt (finding).** Closed-loop
  `rho = observed * albedo / form-only-render` at a 0.25 m offset still
  saturates white: the synthetic panel treats `Panel.sample` as albedo, so the
  direct light is added on top; alpha/radiance is not honoured for inferred
  panels. The form-only corridor remains the baseline.
- [x] **Synthetic page face (decision).** Inferred panels stay **form + albedo
  material records**; no page sample, no double light. A synthetic radiance
  page remains a future option, not needed for the public field.
- [x] **Material p-set table.** `observed_pages.py --delight --albedo
  --material-mean` groups by material record (albedo, form, form depth), takes
  a channel median, and keeps the observed median only when its normalized hue
  matches the fitted material. Measured groups:
  - wall `[0.3497, 0.3520, 0.3297]` (observed)
  - wood `[0.3389, 0.2393, 0.1617]` (observed)
  - leaf `[0.0841, 0.1901, 0.1012]` (observed)
  - floor/path low-confidence; keep fitted `[0.26,0.25,0.23]` /
    `[0.30,0.28,0.25]`.
  The grouping is generic: it learns from the bundle’s material records and
  OBSV pages, not a film-specific branch.
- [x] **Extension transfer.** The observed wood and leaf groups apply to every
  extension bench and hedge; court/extension stills rendered. No page claim on
  inferred geometry.
- [x] **Gate.** Visual side-by-side; no false observed page; material values
  logged in `out/*.materials.json`. The simple form remains M3.
- [x] Scale the table to the full extension. The table is one law over all
  matching material records.

## M3 — contact boundary form (small)

Goal: one hedge segment is a contact boundary, not a `Box`.

- [x] **First contact shell.** `HolonForm::ContactHedge` relaxes a 2D
  footprint with clamped neighbors and projects tapered columns + crown
  clumps. Full 7.2 m extension side run: **173 panels / 890 capsules / 499
  spheres**; unit test emits **24 columns / 24 crowns / 0 panels**.
  Support coverage **0.88**; walk **72.5 m / 1894 walkable**, audit **PASS**;
  no box silhouette. `out/qa_contact_hedge.png`, `out/qa_contact_vs_box.png`.
- [x] **Observed heat.** `PAVILION_CONTACT_HEDGE=auto` learns **0.417** from
  the both-side hedge p-sets. Heat shapes density and crown variation, not
  boundary height. The old clump row is skipped over the contact run, so no
  crown floats.
- [x] **Observed positions/colors.** The form takes up to eight normalized
  p-sets `[u, v, heat, r, g, b]`. Both court sides are included (the right set
  is mirrored into the left run): **8 p-sets**, not one. The field uses their
  positions and colours.
- [x] **Scale and overlap.** Full 7.2 m run, every-cell crowns; no box;
  support coverage **0.88**; walk/audit unchanged.
- [x] **Edge coverage measured.** `scripts/hedge_edge.py`: contact **0.860**
  edge coverage, **0.936** mean continuity, **29.6 px** top variation across
  four angles; box control **1.000 / 0.999 / 28.3 px**. The field shell is
  continuous in the body but still has top gaps; this is the measured cost of
  the field top, not a box.
- [x] **Top fill accepted at 0.860.** Capsule patches **0.846**, free leaf
  cards **0.860**, top rail **0.860**, reduced height **0.815**, back ribbon
  **0.858**. The remaining gaps are crown **shading/facets**, not open sky;
  the ribbon does not help. Explicitly accept **0.860** as the field-top
  tradeoff: the body is field-shaped, the top is not better than the box
  (1.000). Do not add more crown/card primitives; a smooth ribbon/surfel
  surface would be a new renderer primitive.
- [x] The support cell is a sampling; the generator is a relaxed contact
  footprint, not a voxel noise field.

## M4 — motor repetition

Goal: modules are boundary-condition transforms of the contact matrix,
phase-shifted by the PGA motor.

- [x] **Posts as line p-sets on the motor.** `push_line_post` is one helper
  for the fitted pavilion and every generated court: a `Line3` carried by a
  `Pga3` translator, material `wood`, provenance `inferred`. The extension
  pergola is no longer a z-loop.
- [x] **Siding plane p-sets.** The wall face is a `Plane3` relation carried
  across bays; a z-periodic contact phase modulates each lap's depth and
  height. `siding_laps_are_periodic_plane_leaves` pins varying offsets. Scene:
  **413 panels / 875 capsules / 499 spheres**.
- [x] **Two phase-shifted courts.** Court 2 starts half a bay
  (`params.bay * 0.5`) later on the same motor; the phase test passes. No two
  courts are stamped copies; no per-object art.
- [x] **Gate.** Walk **72.5 m / 1905 walkable**, clearance 0.25, audit PASS;
  the siding/post scene renders (413 panels / 875 capsules / 499 spheres).

## M5 — public cut

Goal: observed page → no pulse → field-grown world.

- [x] **M5 candidate.** `out/1126_seed_extension_siding.mp4`: **31.75 s**,
  1280x720, 24 fps, AV1/AAC, 5.3 MB. Exact observed page, 0.75 s dissolve, no
  pulse, contact hedge + phase-shifted posts + periodic siding plane leaves.
  Walk **72.5 m / 1905**; audit **PASS**; suites **105 / 328 / 225** +
  integration.
- [ ] **P5 human retell — FAILED on 1126.** The viewer reports an old-game
  look, only loose similarity, and no place recognition. Rheo confirms the
  inferred court lacks the film's log pillars, Thoreau beam, benches, lake and
  signage, with flat foliage/lighting. A source-clip → generated crossfade
  (1127) ghosted the lake into the pergola and was rejected. Do not publish
  1126/1127.

## M5b — source-texture material pass (in progress)

The generated half must carry the film's material and landmarks, not just its
layout. The shader honors a page's observed-radiance face
(`observed_light = appearance.a > 0.5`), but the room texture atlas was empty
for fitted panels: with `textures` on and no panel page the ground sampled the
empty tile and showed white seam grids.

- [x] **Panel reflectance pages.** Every fitted panel now carries a 1x1 page of
  its own albedo (alpha 0, `fitted-albedo-page`) and the generated scene turns
  `textures` on. This removes the empty-atlas seams and activates the
  structural light/shadow path: the canopy, posts and rails cast on the
  terrace. General scene rule, no film branch.
- [ ] **Per-texel OBSV pages — not shipped.** `observed_pages.py` has
  `--texels`, occlusion, transfer, and blur/clamp; the first 16x16/32x32 page
  bake still produced projection streaks, so the scene uses the 1x1 pages
  above. The next attempt needs calibrated panel-local UVs, not a larger page.
- [x] **Landmarks.** The generated courts are a lakeside loggia: water/quay/rail
  on the open side, a far shore band, a glazed tan lodge wall with windows and
  a cream door, a solar canopy with crossed diagonal trusses, a gate plaque,
  a blue wayfinding panel, autumn shrub/grass, leaf litter, benches and string
  beads. All are forms/materials from the observed p-sets.
- [ ] **Foliage/lighting — partial.** Structural sun/shade now reads on the
  terrace; the hedge/tree silhouettes are still low-poly and the water is a
  flat boundary. Do not call this realistic yet.
- [x] **New cut.** `out/1129_lit_loggia.mp4`: **30.04 s**, 1280x720, 24 fps,
  AV1/AAC, film 0–10 s + generated 20 s, source ambience under the generated
  half. Scene **635 panels / 889 capsules / 397 spheres**, 22,028 regions;
  walk **63.5 m / 7,287 walkable**, clearance 0.25 m, audit **PASS**; suites
  **105 / 328 / 225** + integration.
- [ ] **P5 retell on 1129.** Pending. The Rheo video review of the cut still
  says it does not read as the same place: the generated half loses texture,
  lighting and geometry. Treat 1129 as a prototype until the retell.

## M6 — observed field first (active)

The unique engine path is the observed density field with footage radiance
reprojection, not a low-poly inferred room. `out/981_pipeline_filmrun.rheob`
carries the 16 registered film pages; at its registered pose it reproduces the
film frame (Thoreau sign, heavy logs, bench, path), not a reconstruction.

- [x] **Film → field match cut.** The registered field pose corresponds to film
  time **2.067 s** (64x64 frame match: MAE 5.75 vs 11.6 for the next frame).
  `out/1132_observed_world.mp4` cuts from film 0–2.07 s into the field at the
  same pose; the seam pair shows the same sign, posts, bench and path.
- [x] **Observed field is exact on the registered path.** A 12 s move through
  the exact OBSV poses 0–5 (varying x/y/z/yaw/pitch) measures **MAE 0.0064**
  against held-out page 0006 at view 5, with **0.0%** of pixels over 0.10.
  The earlier fixed-height move measured 0.169; the registered pose is the
  calibration standard. Off-path x=1.975 smears at the right edge; x=2.5
  breaks. Novel-pose fill is the next law, not a longer hold.
- [x] **1133 cut.** **26.08 s**, 1280x720, 24 fps, AV1/AAC, 20.6 MB: film
  0–2.07 s, exact observed path 12 s, inferred loggia 12 s. The field→inferred
  seam at 14.07 s is still a hard spatial cut; the inferred half is visibly
  lower quality. `out/1133_exact_field.mp4`.
- [ ] **Novel-pose radiance fill.** Beyond x=1.509 the density/witness
  projection smears. Gate: novel-pose coverage and MAE against a held-out
  registered frame, no stretched wall/bench. Use the depth-field ray search and
  the field's own voxel colour as the labelled fallback.
- [x] **One-support hybrid — diagnostic.** `scripts/hybrid_density.py` parses
  the observed DDENS2, extends the grid, inpaints observed seam holes, clears
  the carrier at the gate, transforms/voxelizes the inferred forms
  (**29,490 cells**), bakes **23,230** from eight 1080p lit views (two-view
  average), and smooths the seam radiance. The rerun is reproducible. A 2 s
  seam move is continuous with no cut or empty gap (Rheo video); the first
  defect is still cell melting/blocking. Diagnostic only.
- [x] **Mesh carrier for the cut.** The headless density carrier ghosted the
  beam text and bench legs at 3 s (1133). `RHEO_NO_DENSITY=1` selects the mesh
  carrier + witness warp; the same pose is clean. `1134_mesh_field.mp4` is the
  corrected cut.
- [x] **Twitch diagnosis.** The smoothed 1135 field move still had periodic
  frame spikes: 96-frame diff mean **4.38**, max **17.05** at frames
  6/26/46/63/84, period ≈ the **0.14 m** observed surface voxel. Witness
  count/coverage controls were identical, so the camera/witness count is not
  the cause. A 5-frame temporal mix cuts it to mean **2.02**, max **4.74**;
  1136 uses it. Root fix is the depth-field primary surface in the headless
  record, not a temporal filter.
- [x] **Provenance-labelled review.** `out/1135_provenance_cut.mp4` labels the
  source film, the observed field, and the inferred extension, with an A/B card
  at the registered pose. This prevents confusing engine output with
  `film-run.mp4`; the observed field is near-identical by design.
- [ ] **Observed materials on inferred geometry — partial.** The panel page
  mapping is validated (2x2 quadrant lands upright; 1x1 pages + `textures`
  remove empty atlas seams). A 32x32 observed wall page transfers to the lodge
  wall but is visually a smooth mean at the viewing angle; the inferred limit
  is geometry, not the page. Ground page is smooth concrete.
- [ ] **Field boundaries for water/glass — both quick paths negative.**
  Panel `transmission=1.0`, `ior=1.333`, absorption and roughness are parsed
  but the lake stays a flat plane: the static panel carries `hit.tex`, not a
  synthetic slot. A 40 m transmissive sphere cap at the lake surface, with a
  dark bed and the far bank restored, still reads as a pale flat void at
  grazing angles. Next: a dedicated water section/level, not a panel or a
  sphere.
- [x] **9 s stutter stabilized.** A 13-frame mix cut the exact-path field to
  max 2.03; the straight-line path cuts the camera bob but leaves a mid-path
  pop (max 3.58 with 17 frames). `RHEO_FADE=1` is not the fix: raw max **9.73**.
- [ ] **Depth-field visibility pass — all existing paths negative.** The
  witness-only path measures mean 5.35/max 15.65; `RHEO_FORWARD_SYNTH=1`
  measures mean **7.66**/max **15.86** — both worse than the CPU projector
  (1.58/4.65). The existing witness and forward-synth passes colour or warp the
  mesh; none replaces the visibility hit. The missing law is a per-pixel
  depth-field intersection in `RoomRenderer` that writes hit/depth/provenance
  before shading. That is a renderer feature, not an env flag.
- [x] **Observed-depth primary pass — the reprojector was the surface.** The
  legacy `reproject_observed` surfel warp ran after the renderer and painted
  over every pixel; all earlier "witness" measurements were that CPU warp
  (5.75/17.73), not the witness pass. `RoomRenderer` now traces the nearest
  views' measured range images on the primary ray (`observed_depth_hit`),
  writes the crossing as hit/t/page-sentinel before shading, and the player
  gates the CPU projector and the surfel warp while it is armed. A fixed
  8-slot radiance pool with Gaussian weights in the capture's own view spacing
  replaces the nearest-set pick (unstructured-lumigraph weight: compact support
  at the next slot's radius, so a view enters at exactly zero weight).
  640x360, no temporal mix: 0–4 s **3.09/5.84**; 4–12 s **2.26/4.06** (the
  final exact-pose frame is the idempotence blit, excluded); fused mesh +
  witness (reprojector off) 3.59/6.80; CPU projector at the density hit
  **5.75/17.73**. The 4–12 s max beats the quoted 4.65; the 1.58 mean is the
  5-frame-mixed figure and no raw path reproduces it. Residual mean is the
  per-view depth bias (the fixed-view control is 3.22/3.46).
- [x] **Dedicated Q2 water level — render timeout fixed.** The dense
  `RoomRenderer::new` hung >5 min at 18 GB RSS; the product `new_sparse`
  renders the level in **368 ms** with a **66.5 ms** 720p frame. The lake
  camera frame is `out/qa_water_level.png`. The water surface is still an
  opaque blue plane: the watery material drives the caustic chart, not a
  transparent lake. Integration into the inferred scene and a transparent
  surface remain open.
- [x] **Remove the 2 s image insert.** 1136's A/B image card and the moving
  observed-field segment were the artifact source: the exact OBSV path bobs
  in y and turns 7°, and the off-path projection smears. `out/1140_source_inferred.mp4`
  removes both: source film 0–10 s + inferred extension 12 s, 720p, 22 s,
  labels only. The observed field remains a QA still, not a moving cut segment.
- [ ] **P5 retell on 1140 — FAILED.** At the 10 s cut the viewer sees the film
  become a low-grade representation with only small similarities to the source;
  it is not the same place. 1140 is not public. Frame comparison confirms the
  inferred lake side is an empty quay/rail/flat water; the film's last frame is
  a lake terrace with a grass bank, curved concrete path, stone retaining wall,
  outdoor tables, wide glazed lodge, bare trees and autumn hills. The next
  block is that terrace/lodge geometry and its observed materials, not another
  loggia or cut variant.
- [x] **Open terrace bay in the Rust family.** `terrace_bay` extends the one
  blueprint/pack 10.5 m beyond the courts (dims 191, under the 192 limit):
  lake/grass left, open paving, glazing right, stone wall, tables, heavy posts,
  bare trees. Scene **650 / 918 / 397**, 28,350 regions; walk **77.5 m / 9,307**,
  audit **PASS**. The paving z-fight is fixed (bay slab +1.2 cm).
- [x] **Film → terrace-bay cut.** `out/1142_film_terrace_bay.mp4`: source film
  0–24.7 s then the open bay 7 s; **31.64 s**, 720p, AV1/AAC, 49 MB, labels
  only. The cut lands on the open terrace layout (lake/grass left, lodge right).
  The bay is still low-poly. P5 retell pending on 1142.
- [x] **Bay detail polish.** Grass tufts on the bank, 24 leaf cards, post iron
  bands, glazing transoms, five bare-tree branches. Scene **676 / 996 / 397**,
  28,420 regions; walk **77.5 / 9,307**, audit **PASS**. At 720p the bay still
  shows broad paving bands and low-poly furniture; the next bay pass is
  material/texture, not more props. 1142 is now stale.
- [x] **Receiver-aware water caustic.** `caustic.rs` now places the receiver on
  the first horizontal surface below the pool, not a fixed 64 m. The Q2 shore
  level renders in 415 ms/p95 64.7 and the caustic lands on its bed. The visible
  surface is still an opaque blue plane; a transmissive water material in the
  level shader is the remaining boundary law.
- [x] **Full-journey observed field (1145).** The 96-view all-views bundle
  (`/mnt/storage/opencode/filmrun_sfm/filmrun_allviews_dense.rheob`, t≈2.07–17.9 s)
  hangs in the current renderer; packing the solvefield mesh into it
  (`filmrun_allviews_mesh.rheob`) renders photoreal via witness warp
  (`RHEO_NO_OBSERVED_DEPTH=1 RHEO_NO_DENSITY=1`; the depth pass breaks this
  bundle's gauge). Journey vs source at 320×180: **MAE 1.68** every 1 s;
  frame-diff mean/max 27.4/57.1 vs source 23.6/50.1 (camera motion dominates).
  A +2.1 m novel continuation past view 96 still reads photoreal.
  `out/1145_full_journey.mp4`: 20.88 s, 720p, source 2.07 s + observed journey
  15.83 s + novel continuation 3 s. P5 retell pending on 1145.
- [x] **Witness layers 32→96.** `WITNESS_LAYERS` raised so bundles with >32
  registered views upload/slot consistently.
- [x] **Free-roam journey 1146.** Journey poses with a continuous ±0.35 m
  lateral sway (off-pose, on-support) render photoreal end-to-end; +2.1 m novel
  continuation holds. `out/1146_free_roam_journey.mp4`: 20.88 s, 720p, source +
  free-roam field + novel continuation. Bay low-poly segment omitted.
- [x] **Recursive bare trees.** `push_bare_tree` (depth 3, breadth 2, golden-angle
  azimuth) replaces hand branches in the bay; scene 676/1015/397 under the
  1024 capsule cap.
- [x] **Seeded infinite extension (window demo).** `PAVILION_BAY=0` + courts=3
  generates 754/937/415, dims 178, walk **85.5 m / 8,599 walkable / 19 apertures,
  reached**, audit PASS. The generator law is the repeat (motor posts, phase,
  materials); the 192-cell pack is a 48 m window on it. Tour visuals break at
  the first generated court (Rheo: smear/clipping frame 2) — streaming the
  window + appearance handoff is the next renderer step, not more courts.
- [x] **Generated-tour polish (1147).** The first-court smear was corridor
  witness texture bleeding into generated geometry (Rheo: wrong heading +
  clipping at capture poses). Rendering generated courts with
  `RHEO_NO_WITNESS_WARP=1` (form+albedo pages) is clean/coherent (Rheo video:
  no smear/swimming/popping). `out/1147_free_roam_generated.mp4`: 27.92 s,
  720p, source + free-roam journey + novel continuation + generated courts.
  P5 retell pending on 1147.
- [ ] Rheo image/video intermittent (mmproj 500s recur); last reads recorded.

## Standing gates

## Standing gates

- [x] Suites **105 / 328 / 225** + integration. The 1080p deferred timing
  test is load-sensitive; run the lib suite alone.
- [x] Demo sweep **51/0** after the wall/lap pass (log
  `/tmp/opencode/demo3d_sweep2.log`). The first run had one transient
  `--debris` failure; the probe passes alone, and the rerun is 51/0.
- [x] Sphere GPU record invariant: naga offsets `0,16,32,48,64,80`, span
  **96**; host `sphere_record` packing test; `MAX_SPHERES * 96`. This was the
  named host task Rheo asked for.
- [x] Boundary sheets regenerated after the continuous-wall/material-table
  pass: `out/qa_boundary_final.png`, `_control`, `_diff`; difference MAE
  **70.6..97.1**.
- [x] M2 Rheo image review: open items in `../rheo-lde/feedback.md`, resolved
  notes in `../rheo-lde/feedback-resolved.md`. The image path remains advisory;
  the Sphere layout and write-gate retests are in the resolved file.

## Do not

- No Perlin/WFC/L-system/heightmap generator.
- No new primitive type as the answer; a primitive is an export of an
  unfoldment, not the law.
- No “observed” page on geometry the film never saw.
- No pulse in the public cut unless explicitly requested.
- [x] **Observed-depth cut 1144.** Re-rendered the 8 s observed field at 720p
  on the verified depth pass, no temporal mixing, plus a 7 s bay: 17.08 s,
  AV1/AAC, 11.5 MB. `out/1144_observed_depth_cut.mp4`. The observed segment is
  clean/photoreal; the bay is still low-poly and the lake still an opaque plane.
  P5 retell pending on 1144.
