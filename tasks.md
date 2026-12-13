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

## M5b — source-texture material pass (next)

The generated half must carry the film's material and landmarks, not just its
layout. The shader already honors a page's observed-radiance face
(`observed_light = appearance.a > 0.5`); the missing piece is a per-texel OBSV
page with scene occlusion, not a one-colour mean.

- [ ] **Per-texel OBSV pages.** Bake wall/pavilion pages from the 16 OBSV views
  with panel occlusion; store radiance (alpha 255) and provenance. Gate: a
  novel-pose corridor still shows the film's siding/timber, no white fill.
- [ ] **Landmarks.** Add the lake/terrace, heavy log posts with iron bands,
  string lights, the plaque/blue-sign shapes (no text), and the bench rhythm.
  These are geometry/material from the observed p-sets, not a film-specific
  branch.
- [ ] **Foliage/lighting pass.** Replace blocky tree/hedge silhouettes with
  field-grown clumps and contact shadows; the overcast film light, not flat
  ambient.
- [ ] **New cut.** Observed page → field → generated extension; gate parity,
  walk, audit, suites; then the P5 retell.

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
