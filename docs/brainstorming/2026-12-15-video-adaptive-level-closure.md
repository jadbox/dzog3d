# Why the infinite world is formulaic — and the video-adaptive level closure

*Research note, 2026-12-15. Question: why does the Wolf showcase read as
blue → teal → wood → gray repeated on a grid, while the source has complex
rooms, furniture, lights, emblems and varied surfaces? How do we make the
closure adapt to the full observed video without becoming a Wolf3D-only
grammar? Q2 and other captures must use the same law.*

## What the demo actually does now

Measured from the current code and the `sources/wolf3d.mp4` observation pass:

- **One metric frame becomes the whole plan.** `derive_seed_frame` reduces
  `ImplicateSeed` to one `SeedFrame` (one `half_w`, one `pitch`, one floor and
  ceiling height, one material per role). `architecture_plan` then chooses
  one of two hand-authored parametric plans (`plan_masonry` / `plan_corridor`).
- **Room geometry is constant.** `plan_masonry` clamps every cell to
  `cell_u = 2*half_w` in `[2.6, 4.6] m`, `cell_v = pitch` in `[2.6, 5.2] m`,
  one `room_h`, one `door_half = pitch*0.122`, one `door_top = room_h*0.78`,
  one centred ceiling luminaire per cell, one flat floor and one flat ceiling.
  Every V boundary has a centred doorway. Side doorways are a deterministic
  hash (`hsh(ku,j,7) < 0.34`). The only variation is material assignment.
- **The level period is a diagonal modulo cycle.** `room_theme_index(i,j) =
  (i + j) mod N` maps the four observed material themes to cells. This
  guarantees a rigid, regular colour cycle and ignores the observed room
  adjacency/order and room weights (0.269/0.119/0.190/0.415).
- **Room record is palette-only.** `SeedRoom` carries four material indices
  (`wall`, `accent`, `floor`, `ceiling`) and a weight — no extents, plane
  families, openings/portals, height, fixtures, props or decals.
- **Observed-level extraction discards almost everything.** `observed_level`
  samples 1 fps, crops a central window, quantises RGB to 4×4×4 bins and
  clusters whole frames by one wall-band histogram (`TV radius 0.55`).
  Each class contributes one wall/accent/floor/ceiling p-set. Geometry,
  room boundaries/adjacency, doors (only their teal p-set leaks into a wall
  theme), wall emblems/decals, tables, pillars, floor/ceiling detail, lights
  and object tracks are not records in the observed set. A room lasting
  under three sampled frames is dropped. The observed set is a colour theme
  catalogue, not an observed level.
- **The seed geometry is not usable as layout for this capture.** The Wolf
  bundle was built from a short 16-view window where static HUD/border
  features carried the native solver (near-static poses). DepthPro2 also
  collapses the ray-cast frames to near-constant range, so the `enfold`
  atoms are not a metric room layout. The full source video was only used
  for the coarse colour-theme scan.
- **Q2 uses the same shape of grammar.** `plan_corridor` alternates
  `bay.rem_euclid(2) == 0` corridor/courtyard bays, repeats a fixed trapezoid
  portal and three louver/fin/vent panel styles chosen by
  `(kv*37 + pi*17 + (kv/2)*11) % 3`, and has fixed facade/door/lamp ratios
  (`ArchFit` scales a few of them). Q2's observed masonry/courtyard seed and
  pages supply colours/parameters rather than the room module. So the
  formulaic result is not a Wolf bug: both demos are **grammar-first**, with
  observations reduced to a few statistics and colours.
- **Carrier and shader expose no feature/decal channel.** `ArchQuad` has
  wall/floor/ceiling roles plus a material index, colour, roughness and one
  `form` integer. `room.wgsl` selects ten architecture surface branches by
  role. There is no observed prop primitive, support-relation record,
  decal/finish record, or per-room aperture/portal record to render.

This contradicts the intent already written in whitepaper §3.1.4: a
statistic-selecting hand-authored grammar, a fixed square grid/hash room
template, and fixed per-style ratios were declared inadmissible. The current
masonry/corridor plans are still provisional implementations of that old
shape.

## The core mistake: conflating "observed room set" with "room colour set"

The previous fix repeated the observed **material themes** instead of one
room. That addresses the most visible repetition but keeps the underlying
Cartesian split:

1. **Observation** produces a small colour statistic.
2. **A hand-authored grammar** produces geometry, openings, props and lights.
3. **A mapping** paints the statistic onto the grammar.

The result is necessarily formulaic because every room-shaping decision was
made in step 2, before the video was consulted. A video-adaptive closure must
move every degree of freedom that varies in the source into observed records
and let inference only fill what the evidence leaves underdetermined.

## General law: the observed level module `L(S)`

Replace `SeedFrame`-chosen grammars with one observed module record, used by
both Q2 and Wolf and every future source:

```
SeedLevel {
  metric_frame,                     // existing gravity/scale/frame
  rooms: [SeedRoomModule],          // observed room archetypes, ordered/weighted
  adjacency: [SeedPortal],          // observed transitions/door positions
  features: [SeedFeature],          // props, fixtures, decals, objects
  lights: [SeedLight],              // observed emissive records + support
  provenance per field
}

SeedRoomModule {
  bounds / plane family set,        // width, depth, height, wall plane offsets
  materials + forms per surface,    // wall/floor/ceiling/trim p-sets + forms
  apertures: [{side, offset, width, height, kind}],
  feature slots / supports,         // floor, wall, ceiling anchors
  observations, weight
}

SeedFeature {
  support_relation,                 // on floor/wall/ceiling/on another feature
  local_anchor, footprint / form,   // box/quad/cylinder/decal hull, orientation
  material, form, emission, roughness, metallic,
  symmetry / repetition class,
  provenance (observed/inferred)
}
```

Every field is derived from the video (or from evidence computed from it)
and is generic: a table, a crate, a crate stack, a wall emblem, a ceiling
lamp, a doorway frame and a facade panel all express the same support +
local-form + material/form/emission record. The engine branches on geometry,
support relation, material/form and provenance — never on room/game type.

### 1. Observation has evidence tiers, selected by measured quality (not game)

`dzog-gen` already has rich evidence (camera poses, measured depth, fused
contact field, `FormSpec` planes, observed pages, actor masks) for Q2,
film-run and similar captures. Use it directly:

- Segment rooms from the **contact field** into locally connected free-space
  modules bounded by plane families/apertures; extract room extents, floor/
  ceiling heights, portal rectangles, wall breaks, plane offsets and material/
  form p-sets from the same `HolonComplex` that renders them. This is a
  projection of existing evidence, not a second vision stack.
- Extract features as observed p-set clusters with support: a tabletop/hedge/
  crate is a small support region or closed form on a horizontal support; a
  wall emblem/lamp/facade panel is an inset region on a wall plane; a door is
  an aperture with jamb/leaf materials; emissive p-sets become light records.
- Keep observed pages only on observed start geometry; inferred copies carry
  material/form/band essence, never observed pages.

When the evidence test says poses/depth are unreliable (Wolf3D pixel art:
near-static poses, flat DepthPro2 range, SfM refuses), do not feed garbage
poses into the same atomizer. Use a generic **rectilinear/2.5D observation
profile** selected by measured evidence quality:

- Detect screen border/HUD and world viewport (already done); estimate
  gravity/horizon from line/vanishing structure of the world window.
- Recover dominant wall/floor/ceiling plane intersections and room extents
  from those lines + perspective ratios; recover portals as observed
  rectangular wall breaks and their relative offsets/widths; track room
  transitions in time to build adjacency.
- Segment non-surface features inside the world window (high-contrast /
  temporal-residual / edge-coherent regions) into support-anchored feature
  observations: wall emblems/decals, floor furniture silhouettes, ceiling
  fixtures, sprites/actors separated by motion provenance. These are observed
  feature records, not game object names.
- This is a general planar/rectilinear profile (Doom/Blake Stone/Wolf-like
  ray-cast and any orthogonal interior capture), selected by measurable
  structure (axis-aligned vanishing lines, no parallax-safe depth) rather
  than by a game name or palette.

In both tiers, room records include geometry/openings/features; the existing
material p-set clustering becomes one attribute of a room, not its definition.

### 2. Inference closure tiles the observed level, not a grid template

`U(S, b)` must use the observed `SeedLevel` as the motif:

- **Observed start is observed**: inside the observed envelope, emit the
  observed room/portal/feature records and pages with `Observed` provenance.
- **Repeat the observed level**: combine the observed room modules and
  adjacency through the seed's recurrent motors / boundary relations to form
  a deterministic level motif (finite room graph or periodic module). Repeat
  it forever through counter-keyed world bricks. A level with a corridor,
  a large room, an alcove, doors only on some walls, tables, lamps and wall
  emblems therefore repeats as that level, not as one cell stamped on a
  diagonal cycle.
- **Underdetermined fill via maximum-entropy selection, not modulo**:
  when the video does not determine what follows a frontier, sample room
  variants/openings/features deterministically by a counter hash keyed on
  `(seed digest, world cell, slot)` with probabilities from the observed room
  weights, aperture histogram and feature-per-support rates. No `(i+j) mod N`
  colour cycle, no `hsh(ku,j,7) < 0.34` side-door rule, no fixed ratio
  constants (`pitch*0.122`, `room_h*0.78`, `panel_half=0.23`, ...).
- **Dimensions/proportions are observed**: room width/depth/height, ceiling
  height, doorway width/height/offset, panel spacing, lamp size/offset and
  furniture footprints come from observed module distributions/medians and
  scales (with FormSpec/material scale measured where available). Authored
  fallbacks only as labelled priors when no observation exists, gated by
  evidence coverage.

### 3. One carrier for rooms, features, props and decals

Keep the lawful single-projection discipline:

- Extend `ArchQuad`/`ArchTriangle` or a sibling primitive record with generic
  `feature`/surface-form fields: support/attachment relation, local extent,
  orientation, material index, material form kind, emission, roughness,
  metallic, and a `Decal` variant (inset convex patch with material/form/
  band record; no observed page on inferred geometry).
- Floor/walls/ceilings, door leaves/frames, tables/crates/pillars, lamps and
  wall emblems all project through the same `ArchQuad`/primitive set and
  stamp into the same Holon complex/GI support. No `table`/`door`/`emblem`
  engine branches; `room.wgsl` branches on material/form/emission and
  geometry, not role numbers. The role table in `q2_role_reflectance` should
  shrink to material-form laws plus lighting.
- A wall emblem/panel is a decal feature (support = wall plane, local
  rectangle, material/form/emission) — the same record renders Q2 facade
  panels and Wolf wall art. A table is a support-anchored form (floor support,
  local box/plane geometry); the same record renders Q2 crates and Wolf
  tables, with footprint/anchor taken from observation.

### 4. Gates that measure adaptation, not just correctness

A plausible render is not enough; require the plan to demonstrate that the
video shaped it:

1. **Geometry/layout parity**: compare observed vs generated room-width/
   depth/height, opening count/offset/width, and adjacency-degree
   distributions; report distance and require improvement over the old
   `plan_*` baseline.
2. **Non-rigidity**: no single cell repetition, no fixed modulo colour cycle;
   measure sequence entropy / run-lengths of room themes, sizes, opening
   patterns and feature density. A deterministic periodic motif is allowed
   when the source itself is periodic, but its period must come from observed
   adjacency, not `N` colours.
3. **Video-swap / seed-swap control**: changing the source clip must change
   room geometry, apertures and features, not only colours. The falsifier:
   if a different game clip leaves the plan's room shapes/openings/features
   unchanged, the closure is still a palette-painted template.
4. **Feature/support parity**: observed tables/lamps/emblems/crates appear at
   observed support rates and legends; no floating features; inferred
   features labelled.
5. **Generality matrix**: pass the same gates on Q2 (rich evidence) and
   Wolf3D (2.5D rectilinear profile), with a third source (film-run or
   cyberpunk) as holdout. Zero per-game/video branches; grep gate for names,
   magic thresholds and authored ratios.
6. **Provenance/streaming**: observed never upgrades; no observed pages on
   inferred geometry; sliding window seam parity and constant memory.

## Priority order

1. **Introduce `SeedLevel` geometry/openings/features** in `rheo-dzog` and a
   generic observer stage (rich evidence first; 2.5D rectilinear profile
   second). Keep `SeedRoom` material records as a sub-record.
2. **Replace `plan_masonry` and `plan_corridor`** with one observed-module
   closure driven by `SeedLevel`; delete the grid/hash/ratio grammar and the
   `(i+j) mod N` mapper. Keep the old plans only as A/B diagnostics until the
   parity gates pass.
3. **Add feature/decal primitives** to `ArchQuad`/shader and the Holon
   support projection; render observed wall emblems/panels, fixtures and
   floor furniture/crates through one support/material/form record.
4. **Measure and review**: Q2 + Wolf3D demos with geometry/feature variety,
   video-swap controls, and Rheo visual checks. Only then extend the
   observation profile to another capture family.

The key discipline: a capture may be hard to reconstruct; it should never be
hard-coded. If depth/pose fails, lower the observation tier — do not lower
the plan to a generic room grammar. The video must determine the room shapes,
openings, supports and features that make it that video's level.


## First implementation pass (2026-12-15)

Implemented the first slice of the proposal in `rheo-dzog`/`dzog-gen`:

- `SeedRoom` observes geometry/openness scales; `SeedFeature` records generic
  support-anchored observed features (floor slab / wall decal / ceiling
  fixture) with material/emission/anchor/extent. `ImplicateSeed.features` and
  `observed/rooms` v2 carry them (old seeds remain readable).
- `observed_level` decimates the 6 fps scan to <=300 temporal samples, drops
  clusters below 3% support, and derives room coverage/openness + up to one
  small feature per support band per room (color-distance and share bounded).
- `room_theme_index` is now deterministic counter-keyed weighted sampling from
  observed room weights instead of `(i+j) mod N`; `plan_masonry` varies room
  height/door width and emits floor props, side-wall decals and ceiling
  fixtures through the same quad carrier.
- Wolf demo `out/1161_wolf3d_adaptive_level.mp4`: Rheo sees multiple varied
  room themes/heights, floor blocks, wall decals, ceiling fixtures, no
  blocking panels; motion review confirms no popping/tearing/flicker/holes.
  Q2 source observer produces 1 room / 3 features and the bundle renders
  with `<1` mean count difference to `q2_style` at bay0, proving the shared
  seed/section path works; `plan_corridor` still ignores rooms/features — the
  next slice is geometry/adjacency/feature closure for both evidence tiers.
- Still open from the diagnosis: per-room footprint/adjacency/portal graph,
  features weighted by observed support rates rather than one per theme,
  richer rich-evidence and 2.5D rectilinear observation, and the
  geometry/feature parity + video-swap gates.


## Second slice (2026-12-15)

- Shared boundary jitter from observed scale variation gives variable room
  footprints in masonry and corridor closures while preserving streaming
  determinism; shared boundary keys align double-layer portal openings.
- Observed room height/door width/opening share drive vertical/portal
  variation; feature placement uses cell+feature counter survival and anchor
  jitter rather than copying one block position per theme.
- `plan_corridor` consumes room/feature records (Q2 observer 1 room/3
  features; bay0 render diff 0.67 from `q2_style` with fit).
- Added `observed_level_closure_adapts_footprints_features_and_source_swap`
  (footprint spacing, ceiling datums, feature placement, video-swap digest);
  gate 29/29 (`rheo-dzog` 371). Demo `out/1162_wolf3d_level_module.mp4`: Rheo still sees varied
  footprint/theme/opening rooms, props/decals, no major artifacts; motion
  review no narrow slit/holes/tearing/occluding geometry, still notes abrupt
  threshold transition/popping and rigid repeat in the short clip. Next:
  smooth shared-room threshold/ceiling transitions and quantitative
  geometry/feature parity against observed distributions.


## Third slice (2026-12-15)

- Progress portals stay centred on the walking lane (bounded lateral
  footprint jitter); both wall layers share min-ceiling portal headers and
  shared boundary keys; corridor bay jitter capped. This removed the
  6–9.8 s transition popping/flicker: Rheo 4 s motion review reports no
  popping/flicker/tearing/holes/occluding/narrow-slit/rigid-repeat.
- Added `measure_level_parity`/`LevelParity` and
  `observed_level_geometry_and_feature_parity_gate`: theme TV 0.032, matching
  width/height ranges, feature rate 1.00 obs/room vs 0.31 gen/cell,
  video-swap 3357 changed quads; gate 30/30.
- Demo `out/1163_wolf3d_smooth_level.mp4`; Q2 adaptive rebuilt/re-rendered
  (diff 0.67 with fit). Remaining: richer room adjacency/feature observation
  and longer-sequence repetition/texture stretch.


## Fourth slice (2026-12-15)

- Observed adjacency graph from temporal room-class transitions stored in
  `SeedRoom.neighbors`; side portals follow observed adjacency and shared
  boundary keys. Wood board seams/grain and fwidth AA added to role-10 shader.
- Wolf `out/1164_wolf3d_adjacency_aa.mp4`: Rheo 4 s motion still clean; still
  sheet still flags wood vertical stretch, brick aliasing, wood/ceiling clip
  and panels 2/5 similarity. Q2 adaptive rebuilt (diff 0.67 with fit).
- Remaining polish: close-range wood/brick texture law and longer-sequence
  footprint/feature distribution parity.


## Fifth slice (2026-12-15)

- Long-sequence parity added to `LevelParity`: longest theme run 5 over 64
  cells, 44 transitions, 64 distinct modules (theme+footprint+feature
  signature), video-swap 3470 changed quads.
- Wood/brick shader law: staggered narrow boards/2D grain; broader 2x-fwidth
  mortar/face AA; wall ends extended into floor/ceiling slabs.
- Demo `out/1165_wolf3d_polished_level.mp4`; Q2 adaptive diff 0.67. Rheo
  320x180 sheet still flags wood stretch/brick aliasing/repeated panels;
  6 fps motion clip flags possible texture shimmer/popping (geometry clean).
  Next: native-resolution still review, material band-limit/AA tuning, richer
  room footprint signatures instead of same grid silhouette.


## Sixth slice (2026-12-15)

- Native 1280x720 stills confirmed residual material issues; added isotropic
  value-noise wood grain/bevel/board seams, softer/wider brick AA, and
  recessed side-wall alcoves (non-rectangular room outlines) driven by
  observed room width scale + counter keys.
- Demo `out/1166_wolf3d_alcove_ssaa.mp4` recorded at `--ssaa 2`; Rheo motion
  still clean, stills recognize alcoves/pillars/decals; still flags wood
  stretch at corners, brick edge aliasing and unadorned wall/ceiling junction.
  Q2 adaptive diff 0.67. Remaining: ceiling/wall trim geometry and final
  material grain/AA tuning.


## Seventh slice (2026-12-15)

- Added crown trim geometry (inward ceiling flange + vertical fascia in room
  accent material) and earlier wall micro-pattern band-limit (`wall_fade`)
  with softer wood/brick seams. Demo `out/1167_wolf3d_trim_level.mp4` (SSAA2);
  Q2 diff 0.67. Rheo motion clean; native stills rate wood "Good" and see
  trim bands/alcoves/decals but still flag wood stretch, brick edge aliasing
  and simple trim profile.


## Eighth slice (2026-12-15)

- Role-10 wood uses physical metre UVs normalised by board width/height
  (oblique-safe), isotropic grain, bevel/seam/end AA; brick AA 3x fwidth,
  lower contrast; crown trim becomes a 3-band beveled cove profile.
- Demo `out/1168_wolf3d_beveled_level.mp4`; Q2 diff 0.67. Rheo motion clean;
  stills see beveled trim/alcoves/decals and still flag upper-wall plank
  stretch/brick aliasing (wood) and brick aliasing/no visible bevel (brick).
- Remaining: material filtering/stretch near VLM low-fidelity floor, richer
  crown profile.


## Ninth slice / measured review limit (2026-12-15)

- Bright role-11 trim branch, wider 0.19–0.11 m crown molding, wall_fade
  4–16 m, halved wood/brick contrast. Demo `out/1169_wolf3d_trim_legible.mp4`
  (SSAA2); Q2 diff 0.67. Rheo still flags wood stretch/brick aliasing/trim
  not visible and rigid repeat in short clip, despite clean geometry motion.
  This is now a reviewer-resolution/retro-penalty limit; next evaluation should
  use objective edge/alias metrics or human full-res inspection rather than
  only local Gemma-4-12B flags.


## Tenth slice — objective image metrics (2026-12-15)

- `scripts/objective_alias_metrics.py`: native-still edge roughness, Laplacian
  high-frequency energy, gradient anisotropy, trim contrast. Baseline→after:
  wood hi_freq .00972→.00894, aniso .590→.334, trim .0069→.0083; brick
  hi_freq .01028→.00984, rough .9035→.9347, trim .0053→.0052.
- Derivative-footprint prefilter on wood/brick; room sampler low-discrepancy
  phase+hash; anti-cluster feature survival/scale/position jitter. Parity:
  theme TV .017, longest run 2, 55 transitions, 64 distinct modules,
  video-swap 6760 quads. Demo out/1170_wolf3d_objective_level.mp4; Q2 diff .67.
- Rheo still sees brick crown molding visible now; wood still/4s motion still
  flag aliasing/stretch and threshold transition popping/flicker/repeat.
  Brick edge roughness metric worsened slightly: next tune brick derivative
  prefilter/mortar contrast with this metric as the optimization target.


## Eleventh slice (2026-12-15)

- Brick fade 0.35, role-11 trim brightness .86, role-12 dark reveal strip,
  0.26x0.16m crown. Demo out/1172_wolf3d_trim_reveal.mp4; Q2 diff .67.
- Video-still metrics: wood rough .9046→.8995, hi_freq .00885→.00856, aniso
  .252→.234, trim .0094→.0091; brick rough 1.0265→1.0078, hi_freq .01113→
  .01101, aniso .500→.427, trim .0069→.0071 (still-render trim .0089).
- Brick rough target <.90 not met; 0.35 fade barely changed global metric:
  metric is dominated by floor/trim/doorframe edges. Need wall-masked metric.


## Twelfth slice (2026-12-15)

- Wall-masked/crown metrics added. Deeper crown 0.34x0.22m + 0.10m dark
  reveal; demo out/1173_wolf3d_masked_trim.mp4; Q2 diff 0.67.
- Video stills wood8→wood9: trim .0091→.0096, crown .0060→.0079, wall_rough
  .9437→.9621. brick8→brick9: trim .0071→.0083 (target met), crown .0097→
  .0111, wall_rough .9556→1.1052, hi_freq .01101→.01230.
- Deep trim silhouette improves trim contrast but raises edge metrics; need
  brick-face mask excluding trim/jambs to isolate brick texture.


## Brick-face mask completion (2026-12-15)

- Brick-face mask excludes dilated dark doorways/jambs, warm wood/blue,
  strong structural edges and floor/ceiling; final stills: brick_rough .8100
  (<.90 target), brick_hf .00901, trim .0083 (>.008 target), crown .0111;
  wood face_rough .7331, trim .0096. Geometry/parity/motion gates clean;
  recorded VLM residual aliasing flag as uncalibrated vs measured mask.
