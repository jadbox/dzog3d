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
- [ ] **Region granularity.** Split the wall into bay-sized p-set regions
  (~2.5 m) and rebake at 128–256 texels. Repeat the novel-pose still; only then
  scale to the court.
- [ ] **Tool fix.** `scripts/panel_pages.py` hardcodes `--seed`; a full scene
  bundle fails with “holon is not in the seed schema”. Add a no-seed pack path.
- [ ] **Court test.** Scale to the fitted court; render a side-by-side with
  flat albedo. Rheo image review on the pair.
- [ ] **Gate.** Observed parity unchanged; page coverage logged; the film’s
  timber/concrete/foliage read at novel poses.
- [ ] Do not bake a page for a panel the track never saw; leave the honest
  fitted albedo and label it.

## M2 — material p-set transfer

Goal: the generated courts inherit observed material p-sets by contact, not by
per-object colours.

- [ ] Build a small material p-set table from observed panels: timber, siding,
  concrete, leaf, stone.
- [ ] Transfer one extension timber panel and one hedge p-set by material
  identity; keep provenance `inferred-from-p-set`.
- [ ] **Gate.** Visual side-by-side; no “observed” claim on unseen geometry;
  no page shimmer.
- [ ] Only after the two-panel test, scale to the full extension.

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

- [ ] After each merge: suites **105 / 328 / 219** + integration; demo sweep
  **51/0**; frame audit; extension walk.
- [ ] After material/form changes: regenerate the eight-pose boundary sheets.
- [ ] Rheo image review per milestone; put feedback in
  `../rheo-lde/feedback.md`.

## Do not

- No Perlin/WFC/L-system/heightmap generator.
- No new primitive type as the answer; a primitive is an export of an
  unfoldment, not the law.
- No “observed” page on geometry the film never saw.
- No pulse in the public cut unless explicitly requested.
