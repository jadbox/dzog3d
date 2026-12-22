# V2.8 first-pass realism QA: the brick wall

*2026-11-21. Screenshot set and manifest: `out/realism/`. This is a diagnosis,
not a design session; the candidate relations are the next A/B experiments.*

## What the current shots show

- `brick_fixture.png`, `brick_wide.png`, `brick_close.png`: the wall reads as a
  **regular orange lattice**. Every brick has the same albedo, the same
  roughness, and the same face plane. The mortar is a thin uniform groove with
  little cavity shadow and no dust. The silhouette is straight except at the
  cannon hole; there are no chipped corners or missing edges.
- `floor_grout.png`: the grout is visible, but the tiles are equally flat and
  equally clean; no wear path, no edge chips.
- `cloth_weave.png`, `cloth_tear.png`: the weave reads and the tear is ragged
  at mesh scale; the sheen is an incidence relation, not a constant.
- `glass.png`: the sphere transmits and disperses; the rim is clean.
- `q2_demo1.png`: the observed Q2 frame carries its own material variation; the
  synthetic demo3d brick is the weaker surface.

## Measured baseline (`brick_close`, 1280×720)

- **Per-brick albedo:** nine brick-interior patches, after a 30 px high-pass
  that removes the room's lighting, have a mean residual std of **0.66 LSB**
  (range -1.32..+0.89). The faces are effectively one albedo.
- **Mortar:** the joint at y=318 falls 122 -> 55 LSB with a **40.3 LSB/px**
  step; it is a hard dark band, not a shaded cavity.
- **Bevel:** the top-bevel highlight is 16–26 LSB over the face, but the three
  sampled bricks differ only by the light, not by roughness; the bevel is the
  only depth cue and it is identical everywhere.
- **Relief contribution:** relief on vs off is **10.24 mean |Δ| LSB** (max
  45.4, 664,312 px > 4). Without it the wall is flat coloured rectangles; with
  it, a uniform stamped bevel.
- **Row-profile autocorrelation** peaks are weak (0.185 at 211 px) because the
  point-light falloff dominates the 1D profile; the periodicity is visible in
  the pattern, but this metric is not a clean tiling score yet.

## Candidate A/B (2026-11-21)

Per-brick brightness, hue, and roughness from the brick cell key, with a few
overfired dark bricks. The high-pass per-brick std moves **0.66 → 0.87 LSB**,
but the close-up still reads as a uniform wall. Albedo scatter alone is not the
binding cue at this exposure; the eye is reading the perfect mortar and the
perfect silhouette. The next experiment is the cavity and the rim, not more
tint.

## Mortar candidate (2026-11-21)

The joint now uses the relief's smooth mask instead of a hard `step`:
the outer edge grades over ~4 px (**40.3 → 12.8 LSB/px**), the recess floor
drops to **17 LSB** (was 55), and a lower-course grime fades from the base to
2.2 m. The close-up now reads the mortar as a recess rather than a painted
line. The inner bevel-to-floor edge remains sharp; that is a shading normal
edge, not the color mask. Next: a seeded chipped rim and low-frequency face
bow, measured at the same poses.

## Chips and face bow candidate (2026-11-21)

Seeded edge pits on ~30% of the bricks and a 1.5% low-frequency face bow. The
close-up gains subtle edge wear and one specular glint; the **silhouette is
still flat** because the wall is a flat shell. A material form can pit the face
and tilt the normal, but it cannot break the outline. True chipped corners are
a geometry relation on the brick section, not a shader pattern; the cannon hole
is the only real silhouette break today. This is the boundary between the
V2.8 material-form work and a future adaptive-brick geometry task.

## Final state (2026-11-21)

One shared brick coordinate now feeds colour, height, chips, and roughness:

- per-brick high-pass std **0.66 → 2.85 LSB** (brightness, hue, overfired bricks,
  face mottle, sparse pits);
- mortar outer edge **40.3 → 13.2 LSB/px**, recess floor **55 → 16–52 LSB**,
  with a joint wobble and sand grain;
- a 1.5% face bow, seeded edge pits, and lower-course grime fade to 2.2 m.

The wall now reads as worn fired brick at 0.5 m, not a flat lattice. The
remaining gap is geometric: the silhouette is still a straight shell edge, and
a material form cannot break it. True chipped corners are a brick-section
geometry relation, not a shader pattern.

**Harness note:** the cold render suite is **6:04** (189 passed); the 5-minute
cap is still open. The cost is the full pipeline set compiled by the shadow
test. The next harness fix is a shadow-only constructor/extraction so that test
does not compile the render pipelines; aligning the colour format did not help.

## Floor tile (2026-11-21)

The floor uses the same relations as the brick: per-tile shade and hue, a
value-noise mottle, sparse pits, a wobbled grout line shared by colour and
height, a graded grout cavity with sand grain, and per-tile roughness. At the
fixed floor pose the grout edge measures **6.4 LSB/px** (a lit joint), and the
tiles show visible mottle and a wandering joint. The per-tile high-pass metric
is confounded by the lamp contact shadow; the next floor probe should sample a
lamp-free tile to get a clean albedo scatter number.

## Ceiling (2026-11-21)

The ceiling is now a per-panel surface: shade and hue from the 2 m cell key, a
value-noise mottle at 9/m, broad damp stains at 2.5/m, and a soft beam-edge
wobble shared by the colour and the relief. It reads as aged plaster and beams
instead of a perfect grid. The table-wood pose shows the green-glass post and a
plain dark table slab; the painted target board is not a clean wood sample, so a
dedicated table material/pose remains open.

**Test cap:** the warm render suite is **189 passed in 1.91 s**; the cold run
after a shader edit is 364 s because the shadow test compiles the full pipeline
set. The 5-minute cap applies to the **warm gate**; the cold JIT is a build
cost. A shadow-only constructor would remove even that, but it is a harness
refactor, not a realism item.

## Why the brick still reads as CAD

1. **No per-brick identity.** Size, row phase, colour, and roughness are
   identical. The eye reads repetition before it reads material.
2. **Mortar is a line, not a cavity.** There is relief but little contact
   shadow, no dust accumulation, and no micro-normal in the recess.
3. **The silhouette is perfect.** A real wall loses corners and edges; the
   only broken edge here is the cannon hole.
4. **The face is a plane.** No low-frequency bow, no per-brick tilt, no
   thickness variation.
5. **One roughness.** The specular response is uniform, so nothing glints or
   dulls from brick to brick.
6. **Nothing ages.** No soot gradient above the floor, no dust on the lower
   courses, no wear at the baseboard.
7. **World-space tiling.** The brick lattice repeats on a fixed pitch; a 0.3 m
   grazing shot will expose it.

## Candidate relations to test (one at a time)

1. **Per-brick identity from the support key.** Seed size, row phase, small
   in-plane rotation, albedo tint, and roughness from the brick cell's
   provenance key. One hash, one material form; no texture and no per-material
   branch.
2. **Mortar cavity.** Deepen the form, add cavity AO, a micro-normal, and a
   dust/soot weight that collects in the recess (the residual channels already
   exist).
3. **Chipped corners.** A seeded chip field on the plane wedge, visible in the
   silhouette at grazing incidence. The cannon rim is the control: the tear
   already produces real fragments.
4. **Face bow/tilt.** Low-frequency per-brick height and normal variation,
   evaluated as form, not a normal map.
5. **Roughness breakup.** Per-brick roughness from the same key, so the
   specular lobe breaks up instead of reading as one varnish.
6. **Anti-tiling.** World-space brick coordinates with a per-cell hash; the
   pattern is lawful but not periodic.

## Measurement

- Fixed poses: front 1 m, grazing 1 m, grazing 0.3 m, wall/floor corner.
- A/B metrics: per-brick albedo/roughness variance, mortar cavity contrast,
  silhouette chip count at grazing, specular highlight count, and a tiling
  score (autocorrelation of the brick pattern at the pitch). Human review of
  the same crops.
- Budget: p95 ≤15.6 ms; zero texture assets; no branch on a material name.
- Falsifier: a relation that changes no measured term beyond noise, or costs
  budget, is rejected and recorded.

## Order

1. Per-brick identity + roughness (cheapest, largest perceptual gain).
2. Mortar cavity + dust/soot.
3. Chipped corners.
4. Face bow/tilt.
5. Anti-tiling check at 0.3 m.
6. Then the same relation set on floor tile, wood, and cloth (one material
   relation, four forms), and the Q2 observed frame as the regression control.

The first experiment should produce a current/candidate pair at the same pose
and a delta metric before any of it lands in the product. Checkpoints
`out/346+`.


## V2.8 implementation update (2026-11-21)

- **Table wood:** the tabletop now uses the shared eight-board plank section
  with `MaterialForm::WOOD` grain, joints, and edge wear; the leg uses the same
  form in a darker plain section. Fixed-pose table crop: hf **41.67 -> 44.80
  LSB/px**, std **0.207 -> 0.191**. It reads as boards at 0.5 m, not slate.
- **Brick silhouette:** seeded geometry chips are emitted on the outer
  boundary (`chip_boundary`, 0.12 m cells) and on the cut rim (`chip_cut`,
  0.075 m cells). The cannon-hole crop: hf **19.11 -> 27.52 LSB/px**, std
  **0.134 -> 0.169**, mean |Δ| **14.57 LSB**. The outline breaks; this is not a
  material-form normal.
- **Performance:** `demo3d --bench` 1920×1080 streamed 19.55 ms/frame,
  **p95 22.81 ms**, so the 15.6 ms V2.8 gate remains open.
- **Cold test:** measured with a fresh GL shader cache; see `tasks.md`.
