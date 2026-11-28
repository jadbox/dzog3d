# Doom source regions and the state of the Doom testbed (2026-11-28)

## Regions (grounded)

Frame `doom_walk/frames/f_049.png`, 854x480. Qwen3VL-8B boxes in its 0..1000
convention, converted by `scripts/ground_regions.py`. Crops:
`out/503_doom_regions/`, record in `regions.json`.

| region | pixels [x0,y0,x1,y1] | verdict |
| --- | --- | --- |
| player weapon | [335,309,508,415] | accepted: the first-person weapon at the bottom centre, two bright muzzle points |
| enemies | [94,249,203,334] | accepted: a red gory mass on the floor (a corpse or a dead enemy) |
| barrels | [47,209,101,310] | accepted in place, but the crop is wall: the box misses the barrel |
| pickup items | [154,240,321,423] | rejected: the crop is the HUD and the same red mass |

The model also marked "doors" as the whole frame, which is not a region.

## The Doom seed and the generated world (measured)

The 48-frame registered model (`h5_sfm/doom_frames`, 48/48 registered, 4368
points) builds a **metric, upright seed** after the gauge fallback below:

```
seed gauge: y0 -3.7703 y1 2.7436 cam_median 0.2009 observer_h 3.971253 span 6.5140
room [-2.27, 0.00, -2.51] .. [5.45, 2.62, 6.01]   camera [0.30, 1.60, 0.72]
```

`generate field --seed 33` -> room 7.71 x 2.62 x 8.52 m, 5 -> 49 planes,
`provenance inferred-from-field`. Rendered still and tour: `out/504`.

Render gate, both source sets:

| source frames | coherence | contrast | distance | gate |
| --- | --- | --- | --- | --- |
| `h5_sfm/doom_frames` (the reconstruction's own) | 0.540 (src 0.655) | 0.283 (src 0.391) | **0.2700** | PASS |
| `doom_walk/frames` | 0.540 | 0.283 | **0.2127** | PASS |

Every statistic within 0.12 of the source in both runs.

**Material is absent, and the reason is measured.** The generated bundle carries
no `field_texture` / `field_materials` because `bake_material_tiles` reads
`evidence/appearance` (OBSV), and nothing in the tree writes that section any
more: `grep -rn OBSV` finds only readers. The Q1 seed predates that writer. So the
Doom world has correct structure and no source material; its gates are structure
and radiance *distribution*, not texture identity.

## The gauge fallback (why earlier Doom seeds exploded)

`observer_h = cam_median - y0` divides the scale by the distance from the eye to
the lowest observed point. When no floor is observed beneath the path, that lower
bound is the cloud's own bottom, so the difference can be near zero and the scale
explodes: `doom_norm_evidence` built a 2560 m tall room.

    const EYE_ABOVE_ROOM: f32 = 0.5;
    let observer_h = (cam_median - y0).max(EYE_ABOVE_ROOM * (y1 - y0)).max(1e-3);

A room must contain its standing observer, so without a measured floor the eye is
half a room above the bottom of what was observed. Taking the larger value means a
measured floor is never overruled and a floorless cloud never divides by ~0.

| evidence | before | after |
| --- | --- | --- |
| `doom48` (48 frames) | 7.7 x 2.62 x 8.5 m | unchanged |
| `h5_sfm/doom_norm_evidence` | **2560 m tall** | 3.20 m tall |
| `q1long_w30` | 6.6 x 2.25 x 3.74 m | unchanged |

## Verified crop identities

Independent read of the crops (Qwen3VL, crops only):

- **weapon**: "BFG" -- a first-person weapon; the region is measured, the identity
  is the model's claim, and it is recorded as such.
- **barrels**: "a barrel -- the side view of a Doom barrel". The box is tight
  around one barrel's side, which is why it reads as vertical streaks.

## The SfM limit (user's caution, confirmed)

Doom's repeating wall textures give COLMAP almost no unique features. Three
selections of `doom_walk` (every 3rd, first 60 consecutive, courtyard every 2nd)
all returned **No good initial image pair found**. The 48-frame `doom_frames` set
does register 48/48, which is why it is the Doom testbed; a capture with more
unique texture and real parallax would reconstruct better.

## OBSV: the appearance section now has a writer (measured)

Nothing in the tree wrote `evidence/appearance`, so every generated level had
structure and no material. `scene.rs` now packs the registered fit frames into
`OBSV` when `--frames` is given: position in the seed frame, yaw/pitch from the
aligned forward, the vertical fov, and the PNG bytes. The Doom seed gains
`evidence__appearance.bin` (3.5 MB, 33 fit views) and the build now infers a lamp
from a floor pool ("excess 74 luma").

`bake_material_tiles` also searched only a 1 m patch at each plane's *geometric
centre*. For a room whose only camera faces one wall, that patch is behind the
camera, and every tile fell back to flat grey. It now searches a 5x5 lattice over
the panel and bakes the patch the views actually see.

| | before | after |
| --- | --- | --- |
| `field_texture` section | absent | present |
| tiles with footage | 0 / 5 | 1 / 5 (wallC: the green tech wall) |
| panel albedo | default 0.5 | bound to the atlas mean |

**Still not source material for the whole room.** This clip sees one wall
frontally; the floor, ceiling and the other walls have no frontal observation in
33 views, so their tiles stay the fallback. The generated Doom world therefore
still renders as a light grey room. A capture that walks the room (so every face
is frontal at some time) is what fills the atlas; the machinery now exists.

## Multi-view accumulation and material inheritance (measured)

The bake now accumulates **every** frontal view per texel (cosine-weighted), and
the patch covers the panel's short axis instead of a nominal metre, so a tile maps
the observed face. This clip still only faces one wall, so the other four classes
have no texels of their own; they now **inherit** the most-observed tile as the
room's material rather than falling back to grey. Recorded as inherited, never
observed.

| build | tiles with content | render |
| --- | --- | --- |
| 1 m patch, best view | 1 / 5 (wallC) | light grey room |
| full-face patch, multi-view | 1 / 5 | light grey room |
| + inheritance | 5 / 5 (one observed wall) | room wears the wall pixels |

Render gate on the inherited build: **distance 0.4577** (was 0.2700 textureless),
contrast 0.301 and coherence 0.123 over the 0.12 band. Still PASS, but worse:
the material now carries the **HUD strip**, which is baked into the frames, so the
walls wear red bars and the picture washes bright. That is a defect, not a win.

**Next:** the OBSV must mask the screen-locked strip so the bake cannot read the
HUD or the viewmodel. The overlay extractor refused on this clip ("no
screen-locked observer overlay"), so the strip needs its own measured detector
rather than an authored crop.

## The HUD mask is falsified on this capture (measured)

Three detectors, each asked to separate the screen-locked strip from the world
across the 33 fit views:

| detector | HUD | world | result |
| --- | --- | --- | --- |
| temporal luma std | 22.9 | 36.1 | a 0.35 x median threshold masks 10.0 % of the frame, spread uniformly (HUD 10.0 %, world 10.0 %) |
| pose-warped residual (exact rotation homography) | 18.3 | 24.9 | the world's residual is *larger*: translation dominates this clip |
| row-wise luma std | rows 21-25 | median row 26.7 | the bottom band never drops below 0.7 x median, so no band exists |

Both temporal stability and pose-compensated residual need a motion the strip does
not share. This capture pans only slightly and translates a lot, so the world is
*more* variable than the HUD and *more* residual, which inverts both tests.

The masking was therefore reverted: the appearance carries every pixel and alpha
255. Masking 10 % of the frame at random would remove detail and hide nothing.

**What would work:** a capture whose observer *pans* (rotation-dominant) makes the
pose-warped residual separate the strip -- exactly the condition under which the
Q1 weapon overlay was recovered. An authored bottom band would also work but is a
decision, not a measurement, so it is left to the operator.

## Why the same seed got *brighter* when the frames arrived (measured)

The render-gate distance regressed 0.2700 -> 0.6725 as soon as the seed was built
with `--frames`, and neither the atlas nor the lamp is the cause:

| build | atlas | lamp | render mean luma | gate distance |
| --- | --- | --- | --- | --- |
| no frames | off | none | 140.2 | 0.2700 |
| frames, atlas off, lamp off | off | none | **182.7** | 0.6725 |
| frames, atlas inherited | on | inferred | 181.2 | 0.4577 |
| frames, atlas bound to panels | on | inferred | 181.2 | 0.6617 |

Source frame mean luma is **76.0**. The frames-enabled build is *brighter* than
both the source and the frame-less build, so something in the `--frames` path adds
light. The remaining candidate is the sky/sun inference, which runs only when the
frames are given; the lamp is excluded by `RHEO_NO_LAMP=1` and the atlas by
`RHEO_MATERIAL_ATLAS` being off.

That makes the sky inference the next measured suspect, and it is the same class
of error as the HUD: a bright, screen-locked feature (the sky band, a muzzle
flash, the HUD) read as a world light.

Both feature switches are now explicit: `RHEO_MATERIAL_ATLAS=1` for the atlas,
`RHEO_NO_LAMP=1` to skip the lamp. The best-measured Doom world is still the
frame-less seed (0.2700 / 0.2127), and it is what the checked-in loop produces.

## The sun is exonerated; the regression rides with the OBSV section itself

`RHEO_NO_SUN=1` (the same isolation the lamp got) leaves the frame-enabled build
*exactly* unchanged:

| build | render mean luma | gate distance |
| --- | --- | --- |
| frames, sun inferred | 182.7 | 0.6725 |
| frames, `RHEO_NO_SUN=1` | **182.7** | **0.6725** |
| no frames | 140.2 | 0.2700 |

So the added light is not the sun. Diffing the two seed scenes:

| seed | lights | sky | panel albedo |
| --- | --- | --- | --- |
| no frames | 1 | inferred-gaze, 2.4 | 0.5 |
| frames | **2** | identical | 0.5 |

Two differences remain, and they are the OBSV section itself: the seed gains a
second light (the floor-pool lamp) **and** carries `evidence/appearance`, which the
player loads as the observed field. `RHEO_NO_LAMP=1` was measured earlier and left
the render at 182.7, so the lamp alone is not it either -- the observed field is
what the OBSV adds to the render path, independently of the atlas.

That is the next isolation: load the seed with the section present but the observed
field *not* consumed.

## The observed field is exonerated too; the regression is structural (measured)

`RHEO_NO_OBSERVED_FIELD=1` refuses the section at render time (the bake still
reads it). Result: bit-identical, 182.7 mean luma and gate 0.6725. With the lamp
also off (`RHEO_NO_LAMP=1`, one light) and the observed field refused: still
182.7. So no single frames-enabled inference owns the brightening.

The frames build differs from the frame-less one by its **albedo**: the fitted
panels carry 0.0424 instead of 0.0, and the same light then lands brighter
(182.7 against a source frame of 76.0). Calibrating exposure moves the gate but
does not recover it:

| exposure | distance | contrast gap | coherence gap | edge-continuity gap |
| --- | --- | --- | --- | --- |
| 0.78 | 0.6725 | 0.315 | 0.192 | 0.136 |
| 0.50 | 0.6444 | 0.290 | 0.181 | 0.142 |
| 0.35 | 0.6248 | 0.270 | 0.181 | 0.140 |

The residual is **structure**, not radiance: the source frames are busy wall
texture (edge continuity 0.924) and the generated room is smooth. The atlas is the
thing meant to supply that structure, and on this capture it can only supply HUD
pixels. That closes the loop: the material path is correct in mechanism and blocked
by the missing mask, not by the generator.

## The mask cannot be recovered from any Doom source on disk (measured)

The last hope was a rotation-dominant capture, where a pose-warped residual should
separate the screen-locked strip. There *is* one on disk:

| evidence | cams | rotation / frame (median) | translation / frame (median) |
| --- | --- | --- | --- |
| `doom_norm_evidence` | 43 | **4.30 deg** | **0.00** |
| `doom_evidence` | 18 | 7.68 deg | 1.37 |
| `doom2_evidence` | 7 | 11.17 deg | 0.13 |
| `doom48` | 48 | 0.02 deg | 0.00 |
| `doom_rooms2` | 4 | 0.77 deg | 0.32 |

`doom_norm` is rotation-dominant by a factor of 275,000 to one. Its frames live in
`doom_full` (854x480, intrinsics-matched). The pose-warped residual on its 21 fit
views:

```
world (top 78 %)  21.6
bottom band       22.3      <- the strip is NOT more static
residual > 25: 27.3 % of the frame, 24 % of the mass in the bottom band
```

So the strip fails the residual test even under rotation-dominant motion. The
reason is visible in the numbers: the residual is dominated by *photometric*
differences between decoded frames, and Doom's HUD is **animated** (the face,
the counters, the viewmodel's idle cycle), so it is not screen-stable in the way
Q1's held weapon was. The Q1 overlay works because its weapon is static geometry;
Doom's status bar is not.

**Conclusion:** no Doom source on disk can yield the screen-locked mask. Either a
capture with a *non-animated* HUD/viewmodel is needed, or an authored exclusion
band. That is a decision only the operator can take.

## The rotation-dominant seed is the better Doom testbed (measured)

`doom_norm_evidence` + `doom_full` (854x480, intrinsics matched) builds a seed with
**40 cameras**, a working gate, and -- for the first time on Doom -- an extracted
observer overlay:

```
scene: observer overlay 121x72 rect [0.41,0.70,0.55,0.85] coverage 0.3% from f_0006.png
```

That overlay is the measured screen-locked region for this clip (the earlier
`doom48` clip refused it). The generator previously **dropped** it with the
level's own observed appearance; it now carries the observer's face into the
generated level, so the Doom world composites its own viewmodel region.

| build | gate vs `doom_full` | gate vs `doom_walk` |
| --- | --- | --- |
| norm seed, no atlas | 0.2997 | 0.2830 |
| norm seed, atlas | **0.2991** | -- |
| norm seed, atlas + inheritance | 0.2991 | -- |

Two results:

1. The atlas does **not** regress on this seed (0.2997 -> 0.2991), unlike the
   `doom48` seed (0.2700 -> 0.4577). The difference is that this seed's material is
   nearly uniform, so the atlas neither helps nor hurts -- a null result, not a win.
2. The overlay path works: `out/508` (still) and `out/509` (tour) composite the
   measured viewmodel region into the generated world.

The room here is 0.8 x 3.2 x 0.8 m -- the cloud is degenerate horizontally -- so the
atlas has almost nothing to bake. Coverage, not mechanism, is still the limit.

## Correction: the Doom overlay is a HUD region, and it is not composited

Independent read of the extracted overlay (Qwen3VL, crop only):

> "(b) part of the status bar / HUD. The visible shapes include a dark,
> rectangular area with horizontal white lines or bars, which is characteristic of
> the Doom HUD elements like health, armor, or ammo indicators."

So the 121x72 region the extractor found on the norm seed is the **status bar**, not
the player's weapon. The earlier description of `out/508` / `out/509` as a
"viewmodel" is wrong and corrected here.

The weapon gate, run the way Q1's was (same seed, channel ablated):

```
MAE inside the overlay rect, against source frame f_0006
  with overlay   87.75
  without        87.75
  changed pixels 0 of 8568
```

The overlay contributes **nothing**. The composite is guarded by
`if observed.is_none()`, and this seed carries `evidence/appearance`, so the
observed field is present and the observer's face is skipped entirely. The two
channels are mutually exclusive in the current code, which is a defect: the
observed field is the *level's* appearance and the overlay is the *observer's*, and
they should not compete.

## What that means for the weapon

Doom's held weapon has not been recovered. Two measured reasons:

1. the screen-locked detector selects the status bar (large, stable, high-contrast)
   rather than the weapon, which sits partly over the same band;
2. even when an overlay exists, the observed field suppresses it.

Fixing (2) is a small change -- compose both, the overlay after the field. Fixing
(1) needs the weapon to be separable from the status bar, which the current
stability rule does not do.

## The observer channel now composites, and it is gated

Two defects kept the observer's face out of the generated world:

1. the composite was guarded by `if observed.is_none()`, so a seed carrying the
   observed field (every frames-enabled seed) never drew the overlay;
2. `generate field` rebuilt the scene JSON without the `overlay` record, so the
   renderer had a PNG and no rect -- `load_overlay` found nothing to place.

Both are fixed: the overlay composes *on top of* the observed field (one is the
level's appearance, the other the observer's face), and the record travels with the
section.

Gate, measured on the norm seed, same pose, channel ablated:

```
MAE inside the overlay rect against source frame f_0006
  with overlay   73.57
  without        87.75
  changed pixels 1086
```

So the channel contributes 14.2 MAE (16 %). Weak compared with Q1's weapon gate
(1.15 vs 38.66) because the region covers only 0.3 % of the frame and the world
underneath it is a different room.

Identity, independent read: this region is the **status bar**, not the weapon
(Qwen3VL: "part of the status bar / HUD ... health, armor, or ammo indicators").
The mechanism is therefore proven; the weapon itself has not been recovered.

## The white plane in the tour was a pose, not the engine (measured)

`out/509` showed a white plane flickering beside the wall. Cause: the tour reused
the Q1 orbit (radius 4.2 m) around a room that is 2.69 x 4.24 x 6.61 m in the
generated world, so the camera passed *outside* the shell and back-faces/sky popped
in and out.

Re-recorded as a pan from inside (eye at 1.60 m, standing at the room centre):

```
max luma per frame  234 (no pixel above 250)
near-white fraction 0.0000 in every frame
```

No white plane, and the still shows an unbroken wall. The lesson is recorded because
it will recur: a tour pose must be validated against the room bounds.

## The overlay identity, read with context

The crop-only read said "status bar". Given the bottom third of the frame with the
region outlined, the model answers differently:

> (1) the player's held weapon
> (2) centre, above the outline
> (3) yes, [the status bar is] below the outline

With context it places the status bar *below* the outlined region, so the outlined
region is the **held weapon**. The crop-only answer was a context failure. Both
readings are recorded; the contextual one is the one that matches the geometry.

## Item/enemy grounding

Grounded frame `doom_full/f_0010` for enemies, items, barrels and doors: the model
reports **none**. The frames the SfM registered do not contain a grounded object, so
the floor-cue + `--bodies` path has nothing to place from this capture.

## The split material channel is implemented, and it is still null (measured)

The page is now read three mips coarser than the pixel (`lod + 3`), so the atlas
supplies colour while the procedural relief supplies structure -- the reviewer's
split. Gated on the norm seed:

| build | vs `doom_full` | vs `doom_walk` |
| --- | --- | --- |
| no atlas | 0.2997 | 0.2830 |
| atlas, pixel detail | 0.2991 | -- |
| **atlas, split channel** | **0.3029** | **0.2871** |

Still null, and the reason is in the atlas itself: the five tiles are nearly flat
(one carries the wall at std 16, the rest are the 0.5 continuation). The observed
surfaces of this room *are* uniform -- grey tech wall -- so there is no colour for
the atlas to add and no structure for it to compete with. A split channel cannot
invent content the footage does not have.

## Contact-sheet grounding is rejected (measured contradiction)

A 4x4 contact sheet of the first 16 fit frames was offered for object grounding.
The model answered "#5-#8 enemy, #9-#16 barrel". Cell **#6 is `f_0010.png`**, and the
same frame read at full resolution one turn earlier returned **"none"**. Two reads
of the same pixels disagree, and the sheet's answers split exactly along rows
(#5-#8 = row 2, #9-#16 = rows 3-4), which is the signature of a layout prior rather
than image content.

So the sheet result is rejected, and object grounding is done per frame at full
resolution only. Contact sheets are for *candidate finding*, never for evidence.

## No grounded object in the registered frames (two full-resolution reads)

Per-frame grounding at full resolution, asked specifically for a barrel or a floor
pickup:

| frame | answer |
| --- | --- |
| `f_0010.png` | none |
| `f_0016.png` | none |

Both are fit views of the `doom_norm` model, 854x480, read on their own. So the
floor-cue + `--bodies` path -- built, tested and rendered on Q1, where it placed a
2.58 m body at 9.07 m -- has **nothing to place from this capture**. Enemy and item
placement are blocked by the source, not by the engine.

The engine side of placement is ready:

```
rheo generate field --bodies bodies.json
  one capsule + one actor (capsules[].body == actors[].id)
  distance clamped to 0.8 of the region along the gaze
  the observed angular size preserved; the fit recorded
  provenance "inference: known-size-camera-height"
```

## The hard limit of this capture: 6.3 % of the room is frontally observed

Rather than another null render, the coverage was measured directly on the seed's
own panels and its 21 appearance views, with the same projection the bake uses
(in frame, on the front side, cosine >= 0.5):

| panel | size (m) | area (m2) | frontal coverage |
| --- | --- | --- | --- |
| floor (y max) | 0.80 x 0.06 x 0.80 | 0.64 | **0.0 %** |
| wall (x min) | 0.06 x 3.20 x 0.80 | 2.56 | **11.6 %** |
| wall (x max) | 0.06 x 3.20 x 0.80 | 2.56 | **0.0 %** |
| wall (z min) | 0.80 x 3.20 x 0.06 | 2.56 | **15.3 %** |
| ceiling (y min) | 0.80 x 0.06 x 0.80 | 0.64 | **0.0 %** |

**Room: 10.9 m2 of surface, 0.7 m2 frontally observed -- 6.3 %.**

The bake agrees, and now says so itself (`RHEO_BAKE_COVERAGE=1`):

```
bake coverage: class 0   0.0%  plane none
bake coverage: class 1   0.0%  plane none
bake coverage: class 2   0.0%  plane none
bake coverage: class 3   0.0%  plane none
bake coverage: class 4  32.6%  plane found
```

One wall, 32.6 % of one patch. That is why every material experiment measured null:
there is nothing for the atlas to wear. It is not the channel, the bake, the atlas
or the generator -- it is that this capture sees one wall.

This is the recorded limit. A capture must observe more of the room before the
material path can be judged; re-running it on this one will keep producing the same
six numbers.

## doom_walk still refuses SfM, cropped or not (measured)

The reviewer's path needed a model for the clip where the VLM grounded boxes
(barrels `[47,209,101,310]`, enemy `[94,249,203,334]` on `f_049`). Five attempts
now:

| selection | size | result |
| --- | --- | --- |
| every 3rd | 854x480 | no good initial image pair |
| first 60 consecutive | 854x480 | no good initial image pair |
| 60..130 every 2nd (courtyard) | 854x480 | no good initial image pair |
| first 80, HUD cropped | 854x300 | no good initial image pair |
| (working reference) `h5_sfm/doom_frames` | 854x300 | 48/48 registered |

Cropping to 854x300 was chosen because that is the geometry of the set that *does*
register, so the failure is not the frame size. It is Doom's repeating wall texture:
COLMAP finds matches everywhere and no unique pair. The operator flagged this at the
start; it is now five measurements.

So the boxes on `f_049` cannot be lifted to a metric seed. The object placement path
needs a clip that both registers and contains an object -- no such clip is on disk.

## Object placement: the two clips fail on opposite requirements (measured)

A clip must satisfy both: register with COLMAP, and contain a grounded object.

| clip | registers? | contains an object? |
| --- | --- | --- |
| `h5_sfm/doom_frames` (= `doom_full`) | **48/48** | **no** -- three full-resolution reads (`f_0004`, `f_0010`, `f_0016`) all answer "none" |
| `doom_walk` | **no** -- five selections fail with "no good initial image pair" | **yes** -- the VLM grounded barrels `[47,209,101,310]` and an enemy `[94,249,203,334]` on `f_049` |

So the object cannot be placed: the clip with the object has no metric model, and the
clip with the model has no object. Both halves are measured, not assumed.

**What would unblock it:** a Doom capture that registers (unique texture, real
parallax) *and* contains a standing enemy or a floor item for a few seconds. The
engine side is ready and proven on Q1 (`floor-cue` -> `--bodies` -> a capsule and an
actor at the measured support, rendered and recorded at 2.58 m / 9.07 m).

## The atlas tile now maps the whole face (engine-side limit closed)

The bake used a fixed square patch: one metre of observed wall stretched over a
2.56 m2 face, with the rest invented by continuation. That was an engine-side
limit, not a source one. The tile now spans the panel on both axes, so one texel is
`patch_u/128` by `patch_v/128` metres and the observed region lands at its true
position and scale.

| build | class-4 coverage | tile std | vs doom_full | vs doom_walk |
| --- | --- | --- | --- | --- |
| no atlas | -- | -- | 0.2997 | 0.2830 |
| 1 m patch | 32.6 % *of a metre* | 16.4 | 0.2991 | 0.2871 |
| split channel | 32.6 % | 16.4 | 0.3029 | 0.2871 |
| **whole-face tile** | **13.2 % of the face** | **43.7** | 0.3047 | 0.2891 |

The coverage number *falls* because it is now honest: 13.2 % of the wall face is
frontally observed, where before it was 32.6 % of a one-metre patch that was then
stretched over the face. The tile doubles its variance (std 16.4 -> 43.7) because
the observed region now occupies its true fraction of the face instead of filling it.

The gate is neutral-to-slightly-worse, which is the expected result: the render is a
grey box either way, and the gate measures broad radiance statistics that a
partially-observed grey wall does not move. The engine-side limit is closed; the
remaining limit is 6.3 % room coverage from a single-view capture.

## One plate per class discards the second wall (measured)

`RHEO_BAKE_COVERAGE=1` now prints the chosen plate and its facing:

```
bake class 4: chosen plate centre [-0.37, 0.72, 0.0] facing 7.4
bake class 0/1/2/3: 0.0%  plane none
bake coverage: class 4 13.2%
```

The chosen plate is the z-min wall. The panel census says the room has **two**
frontally observed walls:

| panel | frontal coverage |
| --- | --- |
| z-min wall | 15.3 % <- chosen |
| x-min wall | 11.6 % <- **discarded**, same class |

Both walls are class 4 (wall luminance falls in the same third), so only one plate is
baked and the other's 11.6 % of observed surface is thrown away. That is the
"one plane per class" limit the reviewer named, and it is now a number.

**Why it is not a one-line fix.** The shader selects the atlas tile by *class* from
the surface's albedo luminance, so a per-panel tile needs a per-panel index to reach
the surface. The codebase already has that channel -- `Panel.sample`, the observed
appearance sample the level builder threads into `hit.tex` -- so the correct next
step is to bake the per-panel page into `panel.sample` rather than widening the class
atlas. That is a bake-side producer plus the panel JSON, not a shader change.

**Ranked by what it would buy:** the x-min wall's 11.6 % is the whole of the gain
available from this capture, and it would make one wall of the generated Doom room
wear the footage instead of grey. Everything else needs a capture that observes more
than two walls.

## Per-panel pages: the first material change that helps (measured)

`Panel.sample` is the channel that reaches `hit.tex`, and it is per panel. The bake
now produces one 48x48 page per panel the views faced (cosine >= 0.5, alpha kept) and
attaches it to the generated panels on the same plane, matched by each room's own
normalized centre (not the face, whose offset is the shell thickness and scales).

```
page: panel 1 axis 0 12.9% of the face
page: panel 3 axis 2 16.6% of the face
page: source panel 3 -> 2 generated panel(s)
```

| build | vs `doom_full` | vs `doom_walk` |
| --- | --- | --- |
| no atlas | 0.2997 | 0.2830 |
| class atlas, 1 m patch | 0.2991 | 0.2871 |
| class atlas, whole face | 0.3047 | 0.2891 |
| **per-panel pages** | **0.1892** | **0.1737** |

That is a 37 % and 39 % improvement over the frame-less build, and the first time a
material channel has moved the gate downward at all. The reason is visible in
`out/510`: the surfaces now carry the footage's own pixels instead of a grey albedo,
which is what the radiance statistics were asking for.

**The content is still contaminated.** `out/510` shows HUD fragments -- the status
bar's tanks and lettering -- printed onto the floor, because the page is baked from
whole frames and the screen-locked strip could not be masked (three detectors,
falsified). So the gate improves for the right reason (radiance) and the wrong
reason (HUD pixels) at once.

Source panel 1 (12.9 %) still attaches to 0 generated panels: the x-min wall is baked
but not matched. That is the next small fix.

## The blotches are the observer overlay, and the page holes are a second defect

`out/510`/`out/511` showed black blotches in mid-frame. Isolated by the switch:

```
inside the overlay rect [0.41,0.70,0.55,0.85]
  with the overlay    541 pixels darker than 40, min 0
  without             0 pixels darker than 40,   min 150
```

So the blotches are the **observer's overlay** -- the measured screen-locked region,
which reads as the status bar, composited at its rect. Its black UI pixels paint onto
the floor. Withheld by default now (`RHEO_OVERLAY=1` enables it for the A/B gate),
because its identity is still contradictory across VLM reads.

The per-panel page had **its own** defect: unobserved texels were left at RGB 0 and
became black holes in the world. Three fills were measured:

| fill | black pixels | vs `doom_full` | vs `doom_walk` |
| --- | --- | --- | --- |
| none (holes) | 133,823 | 0.2122 | **0.1337** |
| nearest observed texel | 787 | 0.3192 | 0.3042 |
| panel albedo, alpha 255 | 787 | 0.3277 | 0.3121 |
| panel albedo, **alpha 0** (reflectance) | 787 | 0.2999 | 0.2844 |

**Correction to the previous entry.** The 0.1892 / 0.1737 improvement was measured on
a render that still had black holes *and* the overlay blotches. Black holes happen to
match the source's dark statistics, so the gate was partly rewarding the defect. With
both defects fixed (no holes, no overlay) the atlas is **neutral**: 0.2999 / 0.2844
against 0.2997 / 0.2830 without. The per-panel channel is correct and costs nothing,
but it does not yet improve the gate, because the observed content is one wall at
13-17 % and the rest is the fitted albedo.

## The first Doom object found numerically, and why it cannot be placed (measured)

Per-frame VLM grounding said "none" three times, so the frames were searched
numerically instead: saturated colour that is *not* screen-locked. A blue blob sits
at exactly (624, 417) in every view -- screen-locked, a HUD element. A red mass
**moves** between views (x 481 -> 376 -> 366 -> 363 -> 391), so it is world content.
Its largest component in `f_0010` is 1,300 px at `[492,283,583,317]` -- a gory mass on
the floor, saved as `out/512_doom_object_found.png`.

Two metric routes both fail, measured:

| route | result |
| --- | --- |
| `rheo evaluate floor-cue` | horizon **-277.7 px** (off-frame): the capture is pitched **-53.3 deg**, so the standing-body model does not apply; it returns a 0.09 m body at 1.04 m |
| ray to the surface it was seen against | **0.63 m** -- but the seed room is 0.8 m wide, so the object would be 0.9 m wide |

The floor cue needs a near-level camera; a steep downward pan puts the horizon outside
the frame and the standing prior inverts. The gaze-surface rule gives a distance, but
the seed's metric scale is degenerate (0.8 x 3.2 x 0.8 m), so the distance is not
usable either.

**So the object is found and located in the footage, and cannot be placed at a
trustworthy scale from this capture.** That is the honest end of this path: the
missing piece is a capture that is both level (horizon in frame) and metrically
sane.

## The faint dots on the wall are the measured grain (intentional)

Asked whether the light faded dots in `out/511` are intentional: yes. They are the
`grain` option, the footage's high-frequency radiance residual carried onto the
surface as a neutral tonal texture (`value_noise3(p * 22)` on albedo). The Doom seed
measures **0.122** (Q1 measured 0.22).

Measured on a flat wall patch (120x160 px):

| grain | patch mean | local std | 3x3 high-frequency |
| --- | --- | --- | --- |
| 0.122 | 154.0 | **1.55** | 0.30 |
| 0.0 | 153.6 | 0.85 | 0.29 |

So it doubles the wall's local variance (0.85 -> 1.55, about 0.6 % of full scale) with
almost no per-pixel energy: the features are the noise's ~4.5 cm blobs, several pixels
wide at this distance, which is why they read as faded dots rather than speckle.

`RHEO_OPT_grain=<value>` overrides it per run for an A/B, alongside the other
isolation switches.

## Every Doom source on disk, and why none can place an object (final inventory)

A placement needs three things at once: a registered model, a sane camera, and a
world object. Measured across every Doom set:

| set | registered | focal (fy, px) | fov | |pitch| med | room | object |
| --- | --- | --- | --- | --- | --- | --- |
| `doom_norm` + `doom_full` | 48/48, 40-43 cams | **386** (854x480) | 44 deg | **23 deg** (max 72) | 0.8 x 3.2 x 0.8 m | none (3 VLM reads + numeric sweep) |
| `doom_evidence` + `doom_full` | 15-18 cams | **64,321** (854x300) | **0.3 deg** | **1.7 deg** | 24.9 x 3.2 x 21.2 m | only screen-locked (12-frame track at fixed pixels) |
| `doom2_evidence` | 4-7 cams | **51,718** | 0.3 deg | -- | degenerate | none |
| `doom_rooms2` | 4 cams | -- | 145 deg | 28 deg | 1.0 x 2.9 x 3.4 m | none, appearance empty |
| `doom_walk` | **no model** (5 attempts) | -- | -- | -- | -- | barrels + enemy grounded on f_049 |

The two sets disagree on opposite axes, and both are unusable:

- the **correctly calibrated** set (`fy` 386, fov 44) is pitched down 23 deg median / 72
  deg max, so the floor cue's horizon leaves the frame, and its room is 0.8 m wide --
  degenerate horizontally;
- the **level** set (`|pitch|` 1.7 deg, horizon in frame) has `fy` = 64,321 px, a 0.3 deg
  field of view; COLMAP's focal is degenerate, so no projection is trustworthy. Its
  numeric sweep finds only a 12-frame track at fixed pixels -- the status bar digits --
  and its scale gives a 642 m room.

`doom_walk`, the only clip with objects, does not register.

**So the assistant is blocked on source material.** The engine side is ready and proven
(Q1: floor-cue -> `--bodies` -> capsule + actor at 2.58 m / 9.07 m, rendered). What is
needed is one Doom capture that is simultaneously: registered with a sane focal, near
level so the horizon is in frame, and containing a standing enemy or floor item --
ideally with the status bar hidden so the observer channel is unambiguous.

## The degenerate focal is repaired, and the set was fine (measured)

`doom_evidence`'s focal implied a **0.3 deg** vertical field of view on a 300-px
frame (fy 64,321 px). That is a classic focal-length ambiguity: with a near-zero fov
every point is effectively at infinity, so reprojection is trivially satisfied. It is
not bad data:

```
rheo evaluate reprojection --evidence doom_evidence.json
  holdout: 282 observations, median 0.071 px, mean 0.134 px, p90 0.290 px
```

A camera's vertical fov is physical -- 20 to 140 degrees for a game capture -- so the
seed now bounds it and says when the bound was needed:

```
scene: focal degenerate (fy implies 0.298 deg fov); bounded to 20.0 deg
```

The seed is then usable, and sane:

| quantity | value |
| --- | --- |
| room | **24.87 x 3.20 x 21.17 m** (was 642 m with the raw focal) |
| camera | level (|pitch| median 1.7 deg, horizon in frame) |
| generated world | 40.17 x 4.24 x 77.12 m, 5 -> 62 planes |
| gate vs `doom_full` | 0.4420 |

So the earlier "blocked on source" conclusion was wrong for this set: the level,
registered, near-level capture existed all along; only its focal needed the physical
bound. `FOV_BOUND = [20, 140]` is now applied to every seed.

## Focal repaired; the sparse set exposes a second gauge defect (measured)

`--fov` lets the operator state the lens when the calibration is ambiguous (normal
photogrammetry practice). With `--fov 44` -- the fov that both well-calibrated Doom
sets read -- the level seed builds:

```
room [-16.26, 0.00, -19.36] .. [8.61, 3.20, 1.81]     camera [4.36, 0.05, 0.44]
yaw 1.687  pitch -0.022  fov 44.0                      15 cameras, 207 points
generated world 40.17 x 4.24 x 77.12 m
```

**The camera stands 0.05 m above its own floor**, so every render from it is a
floor-level view (mean 151, std 26, a flat wall). The gauge sets
`scale = EYE_HEIGHT / observer_h` with `observer_h = max(cam_median - y0, 0.5 span)`,
and on a 207-point cloud the recovered floor sits 5 cm below the eye *after* scaling —
the cloud is too sparse to put the floor where the observer stands.

So this set is now correctly *calibrated* and correctly *sized* (24.9 x 3.2 x 21.2 m)
but not correctly *grounded*: sparse points, no floor pool, 207 in total. It registers
and is level; it cannot say where the floor is.

That is the honest state of the level set: `fov` repaired, room sane, camera height
wrong by 1.55 m. The next engine step is a floor estimate that does not depend on the
lowest quantile of a sparse cloud -- but with 207 points there may not be a floor in
the data to find.

## The sparse-cloud eye height is repaired, and the gate disagrees with it

On the level set the cloud has nothing below the observer, so the lowest quantile is
the camera itself and the old gauge put the eye at **0.05 m**. The rule now: a room
holds its standing observer, so with no measured floor the eye is half the room and
the *measured ceiling* sets the offset.

```
before   room 24.87 x 3.20 x 21.17   camera y 0.05
after    room 24.87 x 4.74 x 21.17   camera y 1.60
         generated world 43.25 x 6.27 x 78.96 m
```

`out/513` is a proper eye-level room -- a large space, a doorway on the left, a
ceiling light -- not the floor-level slice of a flat wall.

**And the gate gets worse: 0.4420 -> 1.1322.** The floor-level camera scored better
because a grey floor filling the frame resembles the source's dark statistics; the
correct eye-level view does not. This is the second time the gate has rewarded a
defect (the first was black page holes at 0.1892). The gate is a radiance-statistics
gate, not a geometry gate; it cannot certify `-camera height-` and must not be read as
if it could.

Both numbers are recorded. The geometric fix stands on its own evidence: a camera at
5 cm is impossible for a standing observer, and the render shows it.

## Frame pairing matters, and neither set can carry a replica (measured)

The two evidence sets are calibrated for **different frame sizes**, and pairing them
wrong silently invalidates every projection:

| evidence | intrinsics | matching frames |
| --- | --- | --- |
| `doom_norm_evidence` | 854x480 | `h5_sfm/doom_full` |
| `doom_evidence` | 854x300 | `h5_sfm/doom_frames` |

The level seed was rebuilt with its own frames (`--fov 44 --frames doom_frames`):
room 24.87 x 4.74 x 21.17 m, eye 1.60 m, generated world 43.25 x 6.27 x 78.96 m.

Object search on its 18 frames, numeric, non-screen-locked colour:

```
red     total px/frame   0 0 0 0 0 0 222663 4442 ...   (one flood, not a track)
yellow  two blobs in f_0022 only, none afterwards
green/blue  nothing above threshold
```

Plus four full-resolution VLM reads (`f_0004`, `f_0010`, `f_0016`, `f_0028`): **none**.
So the level set contains no coloured world object either.

Surface coverage, measured the same way for both sets:

| set | cameras | room area | frontally observed | coverage |
| --- | --- | --- | --- | --- |
| `doom_norm` (steep) | 21 | 10.9 m2 | 0.7 m2 | **6.3 %** |
| `doom_evidence` (level) | 9 fit | 962.7 m2 | 23.6 m2 | **2.4 %** |

The level set is geometrically right and has *less* coverage (its room is 25 x 21 m of
surface, and one wall gets 20 %). Coverage cannot be raised from the data: it is what
the cameras saw. The two sets are complementary failures -- one has the camera, the
other has a small enough room to cover -- and neither has an object.

**Measured limit, final:** for a Doom replica with enemy, item and material, a capture
is needed that observes several surfaces from differing angles *and* holds a standing
enemy or floor item. Everything else the engine can do with this footage has been done.

## The page reaches the wall; resolution is the remaining engine gap (measured)

The plane matcher now matches by **side** -- axis plus which face -- because the
generator may extend a corridor (same metres, different fraction) or scale a room
(same side, different metres). Neither metres nor fraction is invariant; the side is.

```
page: panel 3 axis 2 24.7% of the face
page: source panel 3 -> 17 generated panel(s)     (was 0)
```

Measured against the same build without the atlas, one eye-level frame:

| threshold | pixels differing | share of frame |
| --- | --- | --- |
| > 8 | 82,187 | **20.0 %** |
| > 16 | 10,517 | 2.6 % |
| > 32 | 1,875 | 0.5 % |

So **20 % of the rendered frame is source-derived** -- the observed wall is on screen
and carries the footage. But the mean only moves 155.0 -> 149.8, because the page is a
**48x48 image stretched over a 117 m2 face: about 6 texels per metre**. The source wall
is low-contrast to begin with, and at 6 texels/m its detail is gone.

That is the remaining engine-side gap, named precisely: **page resolution**. The
`Panel.sample` record is *inline* in the scene JSON, so it is copied once per panel --
17 copies for this wall -- which is why 48 was chosen. Raising it to 256 would multiply
the bundle by ~30. The proper channel is a shared texture index (`hit.tex`), which the
renderer already has for observed panels; the inline sample is what caps resolution.

Gate on this build: 0.9171 against `doom_frames` (the world is a 43 x 6.3 x 79 m
space rendered from a 20 m wall; the gate's radiance statistics are dominated by the
room's scale, not the page).

## The grain is switched off in generated worlds, and a page attribution corrected

The faded spots on every surface are `grain`: `value_noise3(p * 22)` on albedo, driven
by an `options.grain` value measured from the footage. It is a **procedural** noise, not
the observed residual, so painting it on a generated surface dresses an invention as an
observation -- and on a flat wall it reads as spots. Generated worlds now set
`grain = 0`; the material travels through the observed page instead.

```
before  patch local std 2.67   high-frequency 1.17
after   patch local std 2.36   high-frequency 0.29     (-75%)
```

**Correction.** The previous entry credited **20 %** of the frame to the per-panel page.
Separating the two channels (`RHEO_NO_PAGES=1`) gives:

| comparison | pixels differing > 8 |
| --- | --- |
| atlas + pages vs no atlas | 20.0 % |
| atlas + pages vs atlas only | **1.36 %** |

So the class atlas accounts for ~19 % and the per-panel pages for **1.4 %**. The pages
attach (17 panels) but contribute almost nothing, and changing their resolution from
48 to 128 changed nothing at all -- which is what a channel that barely reaches the
surface looks like. The 20 % was the class atlas.

## The page channel is dead, and it is the wrong shape (measured)

A shader probe painted the sampled-page branch magenta and rendered the level seed:
**0 of 230,400 pixels** took it. The per-panel page never reaches the surface. The
1.36 % that appeared when pages were toggled was indirect, and the 48 -> 128
resolution change moving nothing was the same signature.

A page per panel is a Cartesian construction: one bitmap glued to each atom of
geometry, duplicated per panel (17 copies in the scene JSON, which is what capped its
resolution), requiring a source-to-generated panel matching rule. Every one of those
links is a place to fail, and it failed.

The field-based object already exists: **one observed field** over the support, the one
the holdout reprojects. The design decision and its falsifier are recorded in
`docs/brainstorming/2026-11-28-material-is-a-field-not-a-page.md`.
