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
- [x] **Region granularity.** The wall is now seven bay-sized panels (2.24 m
  each), and `long_walls_are_bay_sized_radiance_regions` fails on the old
  one-wall production. Walk/audit unchanged: 72.5 m, 1867 walkable, PASS.
- [x] **Tool fix.** `scripts/panel_pages.py --no-seed` now packs a full scene
  bundle; the old `--seed` path only worked for seed bundles.
- [x] **Direct coverage finding.** Bay 10 and bay 12 at 128 texels are
  **unseen** by all 16 fit views. Bay-sized regions are necessary but not
  sufficient: direct pages only cover observed bays. Unseen bays must inherit
  a material p-set (M2), not a fake page.
- [ ] **Court test (blocked on M2).** Scale the direct-page path to seen
  panels; unseen panels inherit M2 transfer. Then render the side-by-side.
- [ ] **Gate.** Observed parity unchanged; page coverage logged; the film’s
  timber/concrete/foliage read at novel poses.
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
- [x] **Integration coverage.** `wall_bays >= 12` is asserted at the public API;
  the test was applied through `rheo_write`’s test-only coverage gate.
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
- [ ] **Synthetic page face.** Make the inferred-panel path honour radiance vs
  reflectance (`sample_provenance`/face), or use form+albedo material records
  only. Gate: de-lit page and lap form compose to the form-only brightness, no
  white saturation. This is the real M2 blocker.
- [ ] **Material p-set table.** Build one from observed panels: timber, siding,
  concrete, leaf, stone. The p-set is radiance **and form**, not a page alone.
- [ ] Transfer one extension timber panel and one hedge p-set by material
  identity; keep provenance `inferred-from-p-set`.
- [ ] **Gate.** Visual side-by-side; no “observed” claim on unseen geometry;
  no page shimmer.
- [ ] Only after the table test, scale to the full extension.

## M3 — contact boundary form (small)

Goal: one hedge segment is a contact boundary, not a `Box`.

- [ ] Build a contact matrix over observed hedge p-sets; relax it with the
  gate/floor boundary conditions.
- [ ] Project a surfel/region shell for **one 2.5 m hedge segment**; render it
  from four angles.
- [ ] **Gate.** Gate aperture open, walk unchanged, coverage/edge improves,
  no box silhouette. Then the full hedge, then posts.
- [ ] The support cell is a sampling of the region; the generator works on
  p-sets/contacts, not a voxel noise field.

## M4 — motor repetition

Goal: modules are boundary-condition transforms of the contact matrix,
phase-shifted by the PGA motor.

- [ ] Posts as line p-sets on the motor; siding as plane p-sets with periodic
  contact modulation.
- [ ] Two courts with different phases; no identical copies, no per-object
  art.
- [ ] **Gate.** Walk/audit unchanged; visual comparison of the two courts.

## M5 — public cut

Goal: observed page → no pulse → field-grown world.

- [ ] 20–30 s cut; source parity, extension walk, frame audit, suites,
  AV1/AAC.
- [ ] P5 human retell. This is the only user-blocked gate.

## Standing gates

- [x] Suites **105 / 328 / 222** + integration. The 1080p deferred timing
  test is load-sensitive; run the lib suite alone.
- [x] Demo sweep **51/0** after the wall/lap pass (log
  `/tmp/opencode/demo3d_sweep2.log`). The first run had one transient
  `--debris` failure; the probe passes alone, and the rerun is 51/0.
- [x] Sphere GPU record invariant: naga offsets `0,16,32,48,64,80`, span
  **96**; host `sphere_record` packing test; `MAX_SPHERES * 96`. This was the
  named host task Rheo asked for.
- [x] Boundary sheets regenerated after the siding/lighting pass:
  `out/qa_boundary_final.png`, `_control`, `_diff`; difference MAE
  **69.4..95.1**.
- [x] M2 Rheo image review: open items in `../rheo-lde/feedback.md`, resolved
  notes in `../rheo-lde/feedback-resolved.md`. The image path remains advisory;
  the Sphere layout and write-gate retests are in the resolved file.

## Do not

- No Perlin/WFC/L-system/heightmap generator.
- No new primitive type as the answer; a primitive is an export of an
  unfoldment, not the law.
- No “observed” page on geometry the film never saw.
- No pulse in the public cut unless explicitly requested.
