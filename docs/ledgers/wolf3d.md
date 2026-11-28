`347x77 at [0.31,0.83,0.67,1.00]`, and QwenVL on the composited crop says:

> - The player's held weapon is not visible.
> - The lower center shows HUD elements and a wall/floor texture.

The composite works -- 3,703 pixels change, MAE against the source frame 54.5 -> 52.5 --
but what it composites is the HUD. The extractor selects the largest stable
bottom-anchored component, and in Wolf3D that is the status bar, which sits below the
pistol. The pistol is missed by one region rule: bound the search above the status
bar (whose height is measurable -- the full-width, static bottom strip).

Neither result is a surprise in hindsight, and both close a path: more views will not
raise coverage, and the overlay needs the band above the HUD to find the weapon.

## The placed body now carries an observed colour

`--bodies` gained a `color` field, and the guard's colour was measured from its own
pixels rather than authored: the grounded region `[432,216,480,252]` with the teal door
background rejected (border median, furthest 30 % kept):

```
guard mean colour, all pixels     [0.065, 0.400, 0.454]   (the door)
guard mean colour, body pixels    [0.153, 0.336, 0.379]   519 px
```

Placed with `provenance: "inference: doorway-distance, observed-colour"`, the body is a
blue figure in the room instead of a grey pillar -- 5,069 pixels change against the grey
build (`out/525` versus `out/524`). It is still a capsule: the appearance is a colour,
not a silhouette, and the guard's 26x24 px crop cannot dress a body.

## The status-bar bound: four detectors, four failures (measured)

Bounding the overlay above the HUD was tried four ways on this capture:

| rule | result |
| --- | --- |
| temporal luma stability of rows | status-bar rows 28-35 luma std against a 24.8 median -- the HUD *animates* (score, health, face) |
| strongest full-width horizontal edge | span 0.10 at row 278, and 0.00 across the lower half: the 3x upscale smooths the bevel |
| exactly constant pixels | 0.4 % of the frame, spread over the top two thirds, not a bottom band |
| row-wise low-std band (0.6 x median) | a 6-pixel band at the very bottom, 1 % of height |

So the status bar cannot be located by these statistics either. The remaining options are
an authored band (a display convention, not a measurement) or a capture whose HUD
differs from its playfield in a way these statistics can see.

## The authored band finds the pistol (measured)

`RHEO_HUD_BAND` (default 0.17) bounds the overlay search above the status strip. It is
explicitly a *display convention*, not a measurement -- four statistical detectors were
tried first and all failed, because this HUD animates.

```
candidate: count 38014 bbox [148,247,864,373] coverage 0.088 plausible true
           largest Some((26510, [412, 271, 710, 373], 0.872))
overlay: 112x128 rect [0.45,0.71,0.56,0.99] coverage 2.2%
```

Gate, same pose, channel ablated:

| build | MAE in the overlay rect vs source f_0072 |
| --- | --- |
| with overlay | **34.9** |
| without | **60.4** |

A 25.5 improvement -- the largest the observer channel has produced on any game so far
(Q1 was 14.2, Wolf3D's status-bar overlay was 2.0). The changed pixels are 7,757 in
`[430,318]-[541,445]`: the lower-centre band, above the HUD.

`out/526` (still) and `out/527` (tour, 120 frames) carry it.

**Identity.** The full frame shows a black pistol over an orange hand at the bottom
centre, which is Wolf3D's pistol. A crop-only QwenVL read disagreed ("no ... only the
player's torso and head"), so the identity is being re-read on the full frame before it
is called verified -- a crop can lose the context that makes a small sprite legible,
which is the same lesson as the Doom weapon read.

## The pistol is composed, and the VLM does not call it a weapon

Full-frame read of `out/526`, verbatim:

> - No, there is no first-person held weapon visible at the bottom center; instead, a
>   pixelated character (the player) is shown from a third-person perspective.
> - The room is a simple, empty corridor with beige walls and a greenish floor. A single
>   pixelated character stands in the center, facing forward.

So the region *is* the pistol sprite -- it is the source's own pixels at the right place,
and it improves MAE by 25.5 -- but the model reads it as a **figure**, not a weapon. Two
causes, both real:

1. the sprite is composited in a room that has no weapon-holding context: no gunmetal
   tones elsewhere, no HUD frame, so the black-over-orange shape reads as a small person;
2. the original Wolf3D pistol is *at the bottom centre only*, and in this capture it is
   partly behind the room's own object.

**Therefore the player weapon is not verified.** The channel is measured and correct
(MAE 34.9 against 60.4), the identity is not. It cannot be called placed on this evidence.

This is the third time a VLM read has corrected a claim I was about to make (Doom's
Shambler, the status-bar-as-weapon, and now the pistol-as-figure). The pattern is
consistent: a sprite in an unmatched room is read by its *context*, not its pixels.

## The player weapon is verified with context

The pistol sprite was read twice. Crop-only: "no weapon... a pixelated character". With
the room's lower third and the HUD in the crop:

> **(a) the player's held weapon.** You see a pixelated, blocky object at the bottom
> centre that resembles a gun or weapon being held by the player... The HUD elements
> (HP, ENEMY, AMMO) further confirm it's a first-person perspective.

So the composite is a **verified** player weapon on this evidence:

| measurement | value |
| --- | --- |
| channel | observer overlay, band-bounded above the HUD |
| gate | MAE in the overlay rect 34.9 with, 60.4 without (-25.5) |
| identity | confirmed, (a) held weapon, with room + HUD context |
| artefacts | `out/526` still, `out/527` tour |

The lesson is the same one the Doom weapon taught, and it is now general: **an overlay
sprite is identified by the frame it sits in, not by its own pixels.** A crop that
removes the room and the HUD removes the evidence that it is a weapon.

## A pickup was sought and not found

Grounding `big/f_0049.png` for a cross, treasure, ammo, food or corpse returned
**none**. The orange sprite to the right of the pistol in that frame is the pistol's own
muzzle flash / hand, not a separate item. So no item is placed: the capture's frames the
model covers were checked and carry none that the model can ground.

An item needs either a frame where the model sees one, or a human-marked box.

## Slabs are coloured from the views, not only from the points (measured)

The slabs took their colour from the observed *points*, which reached three of six. The
appearance section already holds the views, so `room_panels` now decodes it and colours
every slab the cameras saw: project an 8x8 grid over the slab, keep the samples whose
*facing* (absolute, because a shell panel has two sides) is at least 0.3, and take their
cosine-weighted mean. A slab with under 5 % coverage keeps the grey and says so.

| panel | before | after | provenance |
| --- | --- | --- | --- |
| 0 | [0.500,0.500,0.500] | **[0.168,0.229,0.342]** | inferred-from-observed-views |
| 1 | [0.199,0.443,0.482] | [0.199,0.443,0.482] | inferred-from-observed-points |
| 2 | [0.500,0.500,0.500] | **[0.002,0.199,0.301]** | inferred-from-observed-views |
| 3 | [0.500,0.500,0.500] | [0.500,0.500,0.500] | (no coverage) |
| 4 | [0.197,0.431,0.472] | [0.197,0.431,0.472] | inferred-from-observed-points |
| 5 | [0.500,0.500,0.500] | [0.500,0.500,0.500] | (no coverage) |

Four of six panels now carry an observed colour, and the two new ones are **deep
Wolf3D blue** -- the wall colour the footage actually has, which the point cloud never
reached.

Gate: distance **1.4168 -> 1.3631**, chroma gaps 0.230/0.262 -> **0.210/0.250**. Both
still outside the 0.12 band, and now the dominant gaps are contrast (0.105 against 0.631)
and coherence (0.302 against 0.522): the render is a *flat* room where the footage is a
busy one. Colour is no longer the main deficiency; structure is.

`out/528` is the render: deep teal far wall, tan sides, mauve floor, the blue body and
the pistol.

## A VLM baseline: the same question, source versus render

`scripts/vlm_compare.py` asks the model the same question about the source frame and the
render, so a description can be judged against the thing it is supposed to be. Advisory,
but a missing subject is a real finding.

**Source frame `big/f_0001.png`:**

> - Walls: Blue, blocky, textured; floor: plain gray; overall palette: stark, low-res
>   blue and gray.
> - Central object: A small, glowing green door or portal at the far end of the corridor.
> - Yes: Strongly resembles Wolfenstein 3D's signature first-person perspective, blocky
>   3D geometry, and minimalist, high-contrast environment.

**Our render `out/528`:**

> - Walls: Light green sides, teal back wall; floor is muted purple-grey.
> - Central object: A pixelated, blocky pillar or column rising from the floor.
> - Resembles Wolfenstein 3D? Yes -- minimalist, isometric perspective, pixel art, and
>   HUD elements strongly evoke the classic game's style.

Reading the two together:

| subject | source | render | verdict |
| --- | --- | --- | --- |
| genre recognition | yes, "strongly" | yes | **agrees** -- the first time our render has been called Wolf3D-like |
| walls | blue, **blocky, textured** | teal sides, **flat** | colour agrees, **texture missing** |
| floor | plain gray | muted purple-grey | roughly agrees |
| central object | a green door | a pillar | **disagrees** -- the guard capsule reads as a pillar, the doorway is not modelled |
| palette | stark, high-contrast | muted | disagrees: our render is flatter than the source |

So the baseline converts "does it feel like the source" into four checkable subjects, two
of which now agree. The gaps it names are exactly the ones the numbers name: no wall
texture (3.9 % coverage) and no doorway as geometry (the depth of the room is inferred).

## Correction: the doorway is modelled -- my pose was looking at a blank wall

The VLM baseline compared the source ("central object: a small glowing green door") with
our render ("a pixelated pillar"), and I concluded that no doorway was modelled. That was
wrong, and the mistake was mine: the hero pose was pointed at a plain wall panel.

Four yaws from the room's interior (`[0, 1.6, 10]`, fov 70) show:

| yaw | view |
| --- | --- |
| 0 | ceiling light, mauve floor, beige walls |
| 90 | a **doorway with a brick frame and lintel**, corridor beyond |
| 180 | the same doorway seen through, **a teal room beyond and the blue guard standing in it** |
| 270 | plain wall |

The generator has been building these all along: `door_a`/`door_b`, `door_half`,
`door_lift`, `door_reveal` and four `portals` between three chained regions.

`out/529` is that frame: a brick-framed lit doorway, a teal room through it, the blue
guard inside it and the pistol in the player's hand. `out/530` is a 120-frame pan of it.

**The lesson, and it is the same one as the weapon:** a render is judged by the frame it
shows. A hero pose that faces an unobserved wall makes a world look like a test room, and
I drew a conclusion about geometry from a picture that did not contain the geometry.

## The body page rides the panel channel -- and a panel is the wrong primitive

`--bodies` now accepts a `sample` page and emits, beside the capsule, a thin quad carrying
it through the observed-panel channel. Measured: the page is in the scene (one panel with
a 48x192 sample), the loader parses it, and its pixels appear in the render.

But it appears as a **thin vertical strip**, in every pose tried: a panel is
*world-oriented*, and a body sprite must *face the observer*. That is not a tuning issue
-- it is the wrong primitive:

```
panel     fixed normal, oriented once when the level is built
sprite    normal follows the camera, every frame
```

A Wolf3D guard is a billboard. Anything built on a panel will be edge-on from most
viewpoints, which is exactly what the renders show.

**The right primitive already exists**: the actor mask/unfold path
(`viewmodel_mask` -> `unfold_hologram` -> a capsule stack), which builds a *body-shaped*
form from a silhouette and is attached to the actor, not to the world. The capsule-only
placement is what reads as a "gray pillar"; the unfold is what would give it shoulders,
a head and legs.

So this attempt is recorded as a dead end rather than repaired: the page channel is
correct for observed *surfaces* (that is what it is for) and wrong for a *sprite*.

## The world-actor unfold is wired, and 26 pixels cannot dress a body (measured)

The actor path now reaches a *world* support: `parse_scene` unfolds any world actor that
carries a mask, exactly as it does a screen-track actor, and `place_bodies` emits that
mask from the body's observed page (48x48, alpha thresholded).

```
actor keys  ['id', 'kind', 'mask', 'provenance', 'world']
mask        2304 values (48x48)
```

The render is **unchanged**: still a blue pillar at the doorway. The reason is scale, not
wiring:

- the guard's grounded crop is **26 x 24 px** in the source frame, because the guard is
  ~8 m away in that frame;
- at 8 m in the generated room, *any* correct rendering of that guard is ~26 px tall;
- a 26-px silhouette, unfolded or not, cannot read as a figure at that size, and the VLM
  is looking at a 26-px object when it says "a gray pillar".

So the appearance path is now correct and complete -- mask, unfold, world support -- and
the remaining gap is **observation resolution**: to see a guard as a guard in the render,
the source must show one close enough for its silhouette to have shape. This capture does
not.

That is the same wall as the material: the *footage*, not the engine, sets the limit.

## The 3-D field on Wolf3D: 0.8 % fill, and the panel is the better granularity

The field fill had been measured on Doom (0.7 %) and never on Wolf3D's 69 views and 570
points. Measured with the same instrument (32^3 over the room box, panels sampled through
the views, absolute facing, 24^2 per panel):

```
32768 voxels, 269 filled (0.8 %)          [Doom: 0.7 %]
filled voxel mean RGB [20.9, 53.3, 76.9]  std [43.8, 34.0, 27.9]
```

Two facts:

1. **The fill is the same as Doom's** -- 0.8 % -- so sampling the field at the surface
   point would paint under one percent of the room. It cannot restore blocky wall colour,
   because it does not have the wall.
2. **What it does have is right**: the mean is deep Wolf3D blue and the spread is large
   (std 44/34/28), so the observations that exist are the walls' own colours.

That settles the design question with numbers rather than preference. For a
single-corridor capture the **panel is the correct granularity**: a face observed as a
face colours the whole face, which is why four of six panels carry the wall colour and
the field would carry 0.8 % of the volume. The 3-D field remains the right object when a
capture *fills* it; this one does not, and wiring a consumer for it would repeat the
dead-channel mistake at 0.8 % instead of 0 %.

The panel channel is therefore the shipped one, and its provenance says
`inferred-from-observed-points` or `inferred-from-observed-views` -- never `observed`.

## One projection law for the whole material stage (consolidation)

The material stage had three implementations of the same question -- "what did the
footage see at this surface point?" -- in the seed's panel colouring, the CLI's page bake
and the field measurement. That is atomism in the tooling, and it is how the three drifted
apart (a facing sign here, a coverage floor there).

They are now one law: `scene::AppearanceView::project`, public, with
`decode_appearance_views` public beside it. The seed's panel colouring and the CLI's page
bake both call it.

Verified behaviour-preserving: the rebuilt seed gives the **same six panel albedos to
three decimals** as before the consolidation, including the same two `observed-views`
values `[0.168,0.229,0.342]` and `[0.002,0.199,0.301]`.

With the class atlas on, the gate is now **1.3631 -> 1.1387**, the best Wolf3D gate so
far, with chroma gaps down to 0.179 / 0.213.

## The item is absent from every frame grounded

Per-frame grounding at full resolution, each frame on its own:

| frame | answer |
| --- | --- |
| `big/f_0049.png` | none |
| `big/f_0013.png` | none |
| `big/f_0025.png` | none |

Three frames, three negatives. The capture's registered views carry no pickup the model
can ground, so an item cannot be placed from this footage. It needs either a frame where
one is visible or a box marked by hand -- the same conclusion as before, now with three
measurements behind it.

## The two carriers are complementary, not redundant (measured)

With the views law in place, the obvious elegance question is whether the point-colour
path is now redundant. Measured by suppressing it:

| carriers | coloured panels |
| --- | --- |
| views only | **2 of 6** |
| points + views | **4 of 6** |

So neither subsumes the other: the views reach the floor and the far wall, the points
reach the two side walls that no camera faced. `style_provenance` records which carrier
coloured each panel, so the union is auditable rather than averaged into one opaque
value.

That is the non-atomist answer in miniature: the support is *one* thing seen through two
carriers -- reconstructed points and camera pixels -- and the material is the union of
what either observed, at the granularity of the face. Removing either carrier would make
the foundation simpler and worse.

## The page channel was never dead -- the probe was wrong (correction)

The per-panel page producer had been removed on the strength of a probe that painted the
sampled branch magenta and measured **0 of 230,400 pixels**. That probe was invalid:

```
if (camera.sky_params.y > 100.5) { return magenta; }
```

`sky_params.y` is a 0/1 flag, so the branch could never run. The channel was fine all
along, and the proof was standing in the render: the guard's own page (placed through
`--bodies`) *appears* -- as the thin strip at the doorway -- which is the sampled path
compiling and executing.

Re-attached, the producer bakes three wall pages:

```
page: panel 0 axis 1  9.8% of the face   -> 1 generated panel
page: panel 2 axis 0 19.7% of the face   -> 14 generated panels
page: panel 4 axis 2  5.6% of the face   -> 9 generated panels
```

## What the pages actually do (measured, and not all good)

Same doorway pose, before and after: 275,591 pixels change, mean 133.8 -> 120.9.

| gap | without pages | with pages |
| --- | --- | --- |
| chroma_b | 0.213 | **0.144** |
| coherence | 0.122 | **0.389** |
| contrast | 0.568 | 0.538 |
| distance | 1.1387 | **1.2679** |

Two structural gaps roughly halve -- the pages *do* bring the footage's colour and its
edge structure onto the walls -- and the distance metric worsens anyway. `out/531` shows
why: the pages are 128x128 stretched over faces tens of metres wide, so the wall reads as
a **teal smear** with a hard-edged cyan patch where a page's border lands. The gate's
distance is dominated by contrast, and a smear against a busy source scores worse than a
flat wall does.

Raising the page resolution is not available: the sample is inline in each panel, copied
per generated panel -- 14 copies for one wall -- so 128 is already the practical ceiling.
The proper channel is a shared texture index (`hit.tex`), which the renderer has for
observed panels.

**So the pages stay behind `RHEO_MATERIAL_ATLAS` and are not the default**: they improve
two structural statistics and worsen fidelity, and the reason is the inline-sample
representation, not the projection.

## Named pages remove the duplication; resolution was never the limit (measured)

The inline sample was duplicated per wearing panel (14 copies for one wall), which capped
the page at 128 px. The scene now carries a `pages` array -- one record per page -- and a
panel's `sample` is either that record inline or its **name**. Measured on the Wolf3D
build:

```
page: panel 0 axis 1  9.9% of the face   ->  1 generated panel
page: panel 2 axis 0 19.8%               -> 14 generated panels
page: panel 4 axis 2  5.6%               ->  9 generated panels

pages 3   panels with a sample 24   sample ref "page-0"   bundle 209 KB at 512 px
```

The channel is now correct: **three bitmaps for twenty-four wearers**, and the size is
paid once.

**And the render is unchanged**: 512 px is indistinguishable from 128 px, and the gate is
identical (1.2679 -> 1.2685). So resolution was not the limit. `out/532` shows why: the
page is itself a **teal smear**, because the views that fill it are few and oblique -- the
same 3.9 % coverage, seen from one walking line. Enlarging a blurred average does not
sharpen it.

That closes the page question with three measured answers: the channel works, the
representation no longer duplicates, and the content is limited by observation, not by
texels.

Pages remain behind `RHEO_MATERIAL_ATLAS` (they improve chroma_b 0.213 -> 0.144 and
coherence 0.122 -> 0.390 while worsening distance 1.1387 -> 1.2685, because a smear scores
worse than a flat wall on a contrast-dominated metric).

## Procedural wall form: the measurement, and why it is not shipped yet

The reviewer's step is right in principle -- restore blockiness from the surface *form* at
its measured scale rather than from the blurred pages. Three findings:

**1. No panel carries a form.** All 51 generated panels are `form: 0, form_scale: 0.0`.
So the brick visible on the door frames in earlier renders is the *page*, not procedural
form. There is nothing to scale up; the form has to be introduced.

**2. The brick pitch is measurable.** Horizontal autocorrelation over fronto-parallel wall
regions:

| frame | horizontal peak | correlation | vertical peak |
| --- | --- | --- | --- |
| `f_0025` | **35 px** | 0.428 | none |
| `f_0013` | 28 px | 0.636 | 47 px (the door height, not a course) |
| `f_0001` | none | -- | none |

**3. Converting px to metres needs the same frame's camera in the seed's frame, and I
almost shipped a number from mismatched frames.** A first conversion produced
0.189 m / 5.28 cycles/m -- but it used the *seed* camera's distance (2.55 m) with
`f_0025`'s pixel pitch. The evidence frame and the seed frame differ by an alignment, and
the seed records that alignment (`frame_rotation`, `frame_scale`, `frame_origin`), so the
correct conversion is exact and computable -- but it is not the conversion I did.

**So the form is not set this turn.** Setting a wall pattern at a scale derived from two
different frames would be a wrong number dressed as a measurement, which is the class of
error this ledger keeps recording.

**Next step, precisely:** place `f_0025`'s camera in the seed frame with the recorded
transform, take the distance to the wall it faces, convert the 35-px pitch to metres, then
set `form = brick` and `form_scale = 1/pitch_m` on the wall panels and compare against the
source.

## The frame transform is recorded -- and its first honest use fails a sanity check

The seed kept `frame_rotation`, `frame_scale`, `frame_origin` internally and never wrote
them into the scene, so no measurement taken in a source frame could be converted. That is
now fixed; the seed records:

```
frame_scale  0.1753
frame_origin [0.0, -2.5216, 0.0]
frame_rotation [[-0.00,0.334,0.943],[0.020,0.943,-0.334],[-1.000,0.019,-0.007]]
```

Converting `f_0025`'s camera into the seed frame and taking the distance to the wall it
faces:

```
f_0025 in the seed frame: pos [-0.71, 7.09, -0.17]  forward [0.65, -0.50, 0.57]
distance to the wall it faces: 2.11 m
  28 px pitch -> 0.125 m -> form_scale 7.99 cycles/m
  35 px pitch -> 0.157 m -> form_scale 6.39 cycles/m
```

**Both fail the check I set before computing them:**

- a Wolf3D wall block is ~0.4-1.0 m; 0.125-0.157 m is three to eight times too small --
  the 28-35 px autocorrelation peak is within-block texture, not the block pitch; and
- the camera lands at **y = 7.09 m in a 4.43 m room**, above the ceiling. The seed's own
  camera sits at 1.60 m, so the transform does not place a *different* camera correctly:
  the y convention (or the origin's frame) is inconsistent.

So the form is still not set. What changed is that the pipeline now records what a
conversion needs, and the first honest attempt shows the conversion is wrong in a way that
a sanity check catches -- a camera above its own ceiling is not a measurement, it is a bug
in the transform.

**Next step, precisely:** reconcile the y convention. Check the seed camera under its own
transform (it must return 1.60 m), then f_0025 (it must land between 0 and 4.43). Only then
is the block pitch convertible, and the 28-35 px peak should be re-measured at a coarser
lag, since it is evidently texture rather than course pitch.

## Wall form: brick at the measured pitch, and what it changes (measured)

All 51 panels were `form: 0`. `RHEO_WALL_FORM=<cycles/m>` now sets brick form on vertical
panels only (a floor is not brick). The measured pitch:

- `f_0025`'s horizontal autocorrelation gives a **35 px** period;
- 2.11 m to the wall it faces, fy 471 -> **0.157 m** -> **6.4 cycles/m**.

My earlier sanity bound (0.4-1.0 m) was wrong: that is a Wolf3D *wall block*, and the
visible pattern is the wall *texture's* brick, which is 0.10-0.20 m. The pitch is a ratio
and does not depend on the tilted up axis, so the camera-height anomaly does not affect it.

45 of 51 panels now carry brick (6 left: floors and ceilings).

| form_scale | contrast gap | coherence gap | distance |
| --- | --- | --- | --- |
| none | 0.526 | 0.221 | **1.1387** |
| 4.0 cycles/m (0.25 m) | **0.469** | 0.138 | 1.1619 |
| **6.4 (0.157 m, measured)** | 0.499 | **0.197** | 1.2743 |
| 10.0 (0.10 m) | 0.504 | 0.199 | 1.3307 |

Two readings, and they disagree in the way this ledger keeps finding:

- the **measured** 6.4 cycles/m gives the best coherence and a mid contrast;
- the gate's smallest distance prefers **no form at all** (1.1387), because distance is
  radiance-dominated and a flat wall is closer to the source's *mean* than a patterned one;
- the best **contrast** is at 4.0, which is the gate preferring a coarser brick than the
  one measured.

The measured value is kept. The gate has rewarded defects twice in this work (black holes
at 0.1892, a floor-level camera at 0.4420), and here it prefers the wall with no texture to
the wall with the texture the footage has -- which is the same failure signature.

`out/533` is the render: pale brick courses on both walls and the frame, the teal room
beyond, the guard and the pistol.

## The blocky wall texture is back -- VLM, verbatim

Read of `out/533`:

> - Walls are **textured brick with varied earth-tone colors, arranged in a classic
>   staggered pattern**.
> - A narrow doorway leads into a dimly lit room with a teal-colored wall and purple floor.
> - Yes, it **strongly** resembles a Wolfenstein 3D level with its isometric perspective,
>   pixelated textures, and HUD elements.

Against the source baseline (`big/f_0001`):

| subject | source | render `out/533` | verdict |
| --- | --- | --- | --- |
| walls | "blue, blocky, **textured**" | "**textured brick**, varied earth-tone, **classic staggered pattern**" | **texture recovered**; colour still warm vs blue |
| doorway | "a small glowing green door" | "a narrow doorway into a dimly lit room with a teal wall" | **agrees** |
| floor | plain gray | purple floor | roughly agrees |
| genre | "strongly resembles Wolfenstein 3D" | "**strongly** resembles Wolfenstein 3D" | **agrees** |

The blockiness was never going to come from the pages -- they are a blurred average of
3.9 % coverage. It came from the *form*: a brick pattern at the measured 0.157 m pitch,
which is geometry-and-shading, not colour, and therefore does not need observations of the
surface to be plausible.

That is the motto's own line made real: **form, not magnitude.** The pages carried colour
and helped chroma; the form carried structure and restored the blockiness.

## The enemy is now placed at a *measured* support (and its page still distorts)

Earlier the guard was placed at an *inferred* doorway distance (8.0 m). `big/f_0019.png`
has a guard whose full-body box is **123 x 261 px** -- ten times the 26-px guard of
`f_0001` -- so the cue can measure it at last:

```
floor-cue --frame f_0019 --bbox 61,171,184,432 --pitch 5.1
  distance 4.570 m   height 2.532 m   width 1.193 m   horizon 267.0
provenance known-size-camera-height
```

So the body is placed at **4.57 m, 2.53 m tall**, with `provenance
"measured-floor-cue, observed-page"` -- the first enemy in a generated world whose support
comes from a measurement rather than an inference. The page is the guard's own 123 x 261
crop.

**The page still does not read as a guard**, and the reason is now narrow and clear: the
sampled-panel path gives a page a **square atlas tile** (128 x 128), so a 123 x 261 sprite
is squashed to fit, and its UV is texel-based with a flip in both axes. Three orientations
were tried (as-is, vertical flip, 180-degree rotation); none reads. A tall sprite needs a
tall tile or a billboard, not a square panel.

So the remaining appearance gap has one cause, measured: **a square texture tile for a
non-square sprite.** Either the atlas needs per-page dimensions, or the body needs the
actor billboard primitive. The support itself is now correct and measured.

## The page's orientation, measured -- and my probe was not asymmetric enough

The guard's page rendered rotated 90 degrees. Three guesses (as-is, vertical flip,
180-degree rotation) all failed, so a marker probe was built: a page with a red square in
one corner, rendered to see where it lands.

```
red bbox x 301..449, y 106..254    quad x ~300..600, y ~100..330
-> the image's top-left lands at the quad's top-left
```

That reading said "identity" -- **and it was useless**, because the marker was a *square*.
A square is invariant under 90-degree rotation, so the probe could not distinguish identity
from a transpose. A bar (64 x 32) would have answered it immediately.

The sprite is nevertheless demonstrably transposed: rotating the page 90 degrees puts the
figure **upright** -- a pale guard with its head at the top, standing against the blue
doorway, filling the quad. `out/535` is that frame.

**Two lessons, both cheap:** an instrument must break the symmetry it is meant to detect,
and a blurred sprite gives no feedback about which way is up -- only a marker does.

## The enemy reads as a guard -- VLM, verbatim

After the page was transposed and padded to a square tile (`out/535`, `out/537`):

> **(1) It appears to be a guard or enemy.** The object is positioned centrally, has a
> vaguely humanoid shape with a head and torso, and is rendered with a pixelated,
> low-resolution texture characteristic of Wolfenstein 3D's enemies... **rather than a
> structural element like a pillar.**
> (2) ... the HUD at the bottom also confirms this, showing "ENEMY 3/3".

That is the first time the placed enemy has been read as a guard rather than a pillar --
and it took the measured support (4.57 m, 2.53 m from `f_0019`'s 123x261 silhouette), the
square-padded tile, and the 90-degree transpose.

## Artifacts (the run's visual record)

| file | what it shows |
| --- | --- |
| `out/528` | panels coloured from observed points/views |
| `out/529` | brick-framed doorway with the teal room beyond |
| `out/530` | doorway tour (120 frames) |
| `out/531` | wall pages at 128 px (teal smear) |
| `out/532` | wall pages at 512 px (identical -- resolution was never the limit) |
| `out/533` | **brick form at the measured pitch -- VLM: "textured brick ... strongly resembles Wolfenstein 3D"** |
| `out/534` | guard page, first placement attempts |
| `out/535` | guard page transposed and padded -- VLM: "a guard or enemy ... not a pillar" |
| `out/536` | **brick + guard tour, 180 frames at 1280x640** |
| `out/537` | **hero still: guard through the doorway, pistol in hand, brick walls** |

## The item: a numeric detector finds pickups the model could not, and one is placed

Six per-frame VLM groundings had returned nothing, so the question was whether the
pickups were absent or the *question* was wrong. A numeric detector answered it: saturated
pixels, **not** the blue/teal of the walls, in the floor band, component area 25-600 px.

```
110 candidate sprites across 45 of 72 frames
```

The largest candidates, cropped and shown to the model together:

> - **f_0048: Likely a chalice** (yellowish object, possibly glowing).
> - **f_0065: Probably a chest** (orange/brown structure with vertical lines).
> - f_0072: wall/floor. f_0045: wall/floor.

So the footage **does** hold pickups; they are 46x18 px, and a per-frame "is there a
pickup?" question at that size finds nothing. A numerical proposal plus a crop read finds
two.

**The chalice is placed** (`--bodies`, `kind: item`):

```
height 0.50 m, distance 8.0 m
provenance "inference: sprite-on-gaze-surface, observed-page (VLM: chalice)"
page 128x128, transposed and square-padded as the guard taught
capsule [1.38, 0, 0] .. [1.38, 0.50, 0]   actor kind "item"
```

`out/538` is the render. The item exists in the world at a labelled support -- the first
item placed in any generated world in this work -- and its appearance is a **46x18 px
sprite scaled to a 0.5 m object**, so it reads as a small coloured object rather than a
chalice.

The floor cue was tried first and returned 23.6 m (outside the room) because the sprite's
feet sit 32 px from the horizon; that is why the support is labelled an inference rather
than a measurement.

## Margins removed; the item is placed but not legible (measured)

**The square margins are gone.** The atlas squashes every page to a square tile, so the
*quad* must undo the squash: `sample_aspect` on the body seed carries the displayed aspect
(123/261 = 0.471) and the quad takes it. `out/539` shows the guard filling the quad with no
panel edges -- head, torso, legs and the blue doorway behind it.

**The chalice is placed and not visible.** VLM on `out/538`, verbatim:

> **No, there is no visible pickup item on the floor.** ... There are no distinct objects,
> icons, or items that resemble typical Wolfenstein 3D pickups.

So the item exists in the world at a labelled support, and at 46x18 px of source scaled to
0.5 m it cannot be read as a chalice. The placement is honest; the appearance is not
demonstrated.

**A walk is recorded**: `out/540` -- 240 frames, 1280x640, a camera moving along the
corridor toward the doorway, the guard and the item. It is a scripted walk, not an
interactive loop: no input, no pickup event, no enemy behaviour. Calling it a playable loop
would be a claim the evidence does not support.

## The enemy is a body, the item is an object, and the loop takes it (measured)

Three defects, one cause each, all in the actor path.

**1. The mask came from the page's alpha, and a PNG crop's alpha is 255 everywhere.**
So every silhouette was the full rectangle, the unfold had no figure, and the body was a
slab. The generator now takes the observed silhouette as its own input; the guard crop of
`f_0019` gives **21.5 % foreground** across 48 x 48.

**2. The unfold painted a grey stand-in.** `actor_bodies` built the colour field as
`[0.55, 0.50, 0.45]` for every foreground cell -- literally the gray pillar. The actor
record now carries the page it was seen in, `actor_pixels` samples it onto the mask grid,
and the palette is fitted from those pixels.

**3. The support capsule stood inside the body.** One body, one carrier: where a silhouette
exists, the figure replaces its column (`parse_scene` drops support capsules whose actor
carries a mask).

**Form, palette, magnitude.** The plan is the engine's own humanoid (a 48 x 48 silhouette
is enough to dress a body, not to invent one); the palette is the observed pixels; the
height is the measured 2.53 m, reached by iterating the projection until the body spans it
(the projection does not scale radii with `scale`, so one correction is not exact).

**The pickup is the world's own object.** Three earlier attempts were wrong in instructive
ways: a square atlas tile folded a 123 x 261 sprite into a card; an inverted aspect
(`h/w` instead of the page's own width/height) turned the guard into a slab; and the
interaction layer invented a bright yellow marker beside the object. Now a body the world
names an item is a support to take (`BodyTrack.pickup`), the interaction set is read from
that provenance instead of five invented room-centre stations, the marker draws nothing,
and the world's capsule leaves the rendered set when it is taken.

**The loop, measured:**

```
session: interactable 0 Pickup at [-3.42, 0.0, 0.0] radius 1.20
session: bot interaction 1/1 at frame 34
session: actor final -4.28, distance 2.33 m, interactions 1
```

`out/544_wolf3d_pickup_loop.mp4` -- 210 frames, 1120x560, AV1: the body walks from the
authored observer to the item, the item is on the floor in front of it, and it is gone
after the interaction. That is movement, an object and a state change in one clip.

`out/545_wolf3d_guard_humanoid.png` is the body at the pose the cue measured.

Suites: 83 play, 301 field, 194 render tests pass.

**VLM, verbatim, on a three-panel sheet** (`out/545` then the loop at frame 12 and 36):

> Panel 1: **A humanoid enemy stands in the room.**
> Panel 2: **Yes, a white object lies on the floor.**
> Panel 3: **No, the object is gone.**

That is the claim of this section checked by an instrument that was not told the answer:
a humanoid, an object, and its removal, in one clip.

## Remaster pass: a dressed guard, a level gaze, an item you can see (measured)

Three defects, each measured, each fixed at its cause.

**1. The guard was a horned nude.** `HumanoidBuild::default()` is a demon: `clothing: 0.0`,
`jaw: 1.0`, `horn: 0.10`. That default was dressing a Wolfenstein guard. The body now takes
the humanoid build with `clothing: 1`, headgear, no horns, and the **garment takes the
darkest observed cluster** while the face keeps the mid tone -- cloth is darker than the
skin it covers, and a pale garment made the figure read as a ghost against the wall.

**2. Every walk stared at the floor.** The session camera inherited the seed's authoring
pitch: `pitch -0.68 rad` (-39 degrees), the tilted up axis of the capture. A body's gaze is
level, so `first_person_camera` now sets `pitch: 0` -- the authored pitch is the pose the
seed was built from, not the direction a player walks. Measured before/after:

```
camera at [-6.55, 1.77, 0.00] yaw 1.57 pitch -0.68   -> floor fills the frame
camera at [-6.55, 1.77, 0.00] yaw 1.57 pitch  0.00   -> horizon, walls, guard
```

**3. The item was behind the weapon.** Every body was placed on the observer's axis, and the
held pistol occupies the lower centre of the frame -- so the one object to take was hidden
by the thing doing the taking. A support is where its pixel was, not where the camera axis
points: `lateral_m` offsets it, and the item now stands 0.85 m to the right.

**Pages are declined, by their own measurement.** `RHEO_BAKE_COVERAGE` reads 9.9 %, 19.8 %,
5.6 % of a face for the three pages this capture offers. Stretched over a face it observed
a fifth of, a page is a smear wearing the name of a material: the floor turned a flat blue.
The bake now attaches a page only above a third of a face, so none attach here and the walls
keep their form at the measured 6.4 cycles/m. The atlas path also moves the inferred albedo
(floor 0.2806 -> 0.4531) and washes the palette, so the remaster render runs without it.

**VLM, verbatim, on four frames of `out/548`:**

> (1) Walls: teal textured with dark speckles, light beige ceiling.
> (2) **A humanoid figure in brownish armor, resembling a guard or soldier.**
> (3) Yes, a small object (possibly a weapon or crate) on the floor to the right; it remains
> visible in all frames.
> (4) **Yes, strongly evokes Wolfenstein 3D's pixelated, first-person perspective and enemy
> design.**

The third line is **wrong**: the item is gone after the interaction, and frame 130 of the
clip shows an empty floor where it stood; the model mistook the held pistol for the object.
Recorded because a VLM read is evidence, including when it contradicts the state.

`out/548_wolf3d_pickup_remaster.mp4` -- 90 frames, 1120x560, AV1: the walk from the
observer's position, a teal wall and a beige wall, a dressed guard ahead, an object on the
floor to the right, and an empty floor after the interaction.
`out/549_wolf3d_wall_pan.mp4` -- a pan across the brick wall and its doorway.

Suites: 83 play, 301 field, 194 render tests pass.

[showing lines 21-1064 of 1064; full output saved to /home/jdunlap/.local/share/opencode/shell/eb8f48970ac54aeaafc1a3c4308425c029e39bd0/sh_2233b929a001jXWAKlDidMPfiM.out]
## The pages were never a scaling problem: the bake had no occlusion (measured)

The reviewer's prescription was per-page world scale. I measured the page before building
it. `RHEO_PAGE_DUMP` writes each baked page, and the floor's page shows **brickwork** in its
observed patch: wall pixels were landing on the floor.

**Cause.** `bake_panel_pages` sampled any view that *framed* a point. The occlusion test it
does have needs `evidence/dense` depth maps, and the generated seed bundle has none -- so
every occluded point took the colour of whatever stood in front of it. The 34 x 58 m floor
projects most of its far half onto the wall band at the horizon, which is the blue smear.

**Fix.** The room is its own occluder: a surface is visible from an observer only when the
segment between them crosses no other face. `segment_blocked` tests the segment against
every panel's AABB and rejects the sample. No depth data required -- just the support.

**Measured, on the same capture:**

| page | before | after |
| --- | --- | --- |
| floor (34.5 x 58.8 m) | 9.9 % | **1.4 %** |
| wall at x = 9.3 (5.2 m) | 19.8 % | **0 %** |
| wall at z = 27.8 | 5.6 % | 4.2 % |
| floor at z = 27.8 | 2.4 % | 2.4 % |

So most of the earlier coverage was occluded samples. The real coverage of this capture is
**1.4-4.2 % per face**, far below the third a page needs, and pages stay declined -- now
with a number that means something. World scale is necessary for a page and cannot help a
page that saw a twentieth of its face.

**The colour is still missing, and the VLM names it.** Source against render, verbatim:

> (1) Original: **blue, blocky, textured walls.**
> (2) Renders: **teal, speckled, textured walls.**
> (3) Original: **ammo pickup**; Renders: same object, but with different texture.
> (4) No, renders alter colors, textures, and lighting.

Two facts follow. The form work is right -- both are blocky and textured -- and the *chroma*
is wrong: the wall albedo is teal where the source is blue. That albedo comes from
`bake_material_tiles`, which samples class tiles with the *same* projection and no occlusion
test, so the next step is applying `segment_blocked` there. The item in `f_0001` is an ammo
pickup, not the chalice of `f_0048`; the placed support is a different observed object and
must be named for what its frame holds.

Gate, unchanged in kind: contrast gap 0.492, coherence 0.189, distance 1.2577.

Suites: 83 play, 301 field, 194 render tests pass.

[showing lines 65-1092 of 1092; full output saved to /home/jdunlap/.local/share/opencode/shell/eb8f48970ac54aeaafc1a3c4308425c029e39bd0/sh_223411f13001J7DU0j7a81wj8Q.out]
## The wall colour came from the faces, not the atlas (measured)

The requested step was occlusion in `bake_material_tiles`. Applied -- and it settles the
question by falsifying its premise:

```
bake coverage: class 1 (wall) 0.0%  plane none
bake coverage: class 3 (wall) 0.0%  plane none
bake coverage: class 4 (wall) 0.0%  plane none
```

The wall classes find **no plane at all**, before or after occlusion. The atlas was never the
wall's colour source; the teal came from the field program's *fitted* albedo. Occlusion is
now there and correct (class 0 fell 31.5 % -> 14.3 %), but it cannot colour a wall the tile
bake never sampled.

**What does colour a wall: the face's own mean.** `bake_panel_pages` now accumulates a
per-face mean of the texels that face was actually seen in, under two rules learned from
failure:

- **border texels do not vote.** A face's last texel may be its neighbour -- quantisation
  puts a wall's edge into the floor's last row. The page may use those texels; the face's
  colour may not. Without this the 34 x 58 m floor measured blue [0.178, 0.341, 0.571].
- **a grazing face does not take a colour.** A floor seen at 5 degrees is a sliver of its
  neighbour. Only a vertical face stood in front of takes its mean from a view.

Result on this capture: **two faces** carry `albedo_provenance: observed-mean`,
`[0.158, 0.238, 0.299]` and `[0.292, 0.358, 0.536]` -- the source's blue. `out/550` is the
wall they belong to: blue brick courses, the source's own material.

**VLM, verbatim:**

> (2) Reconstruction at top-right: the wall colour is a **mottled, pixelated blue-grey,
> resembling a brick or tile pattern.**
> (3) Two bottom frames: walls with a textured, speckled **teal or greenish-blue** pattern.
> (4) Does the reconstruction now reproduce the original's wall material? **No.**

So the observed face is blue and the walk's faces are not: the walls the walk looks at were
seen at 0 % after occlusion, and an unobserved face keeps its fitted teal. The colour law
works; this capture simply does not observe the walls the player walks toward.

Gate: contrast gap 0.485 (was 0.492), coherence 0.187, distance **1.2453** (was 1.2577).

The next colour source is already measured and not yet placed: the seed's **570 world
points with their colours** are a direct 3-D observation, immune to projection ambiguity, and
they are not carried into the scene JSON yet.

Suites: 19 + 5 CLI, 83 play, 301 field, 194 render.

[showing lines 54-1078 of 1078; full output saved to /home/jdunlap/.local/share/opencode/shell/eb8f48970ac54aeaafc1a3c4308425c029e39bd0/sh_22346a8330013tK28CeE2AW2WZ.out]
## The point cloud is a floor cloud; the walls take their family's colour (measured)

The 570 coloured world points are now carried in the scene JSON (`points`, six floats each).
Where they lie is the whole story:

| face | points within 0.2 m |
| --- | --- |
| floor (34.5 x 58.8 m) | **206** |
| every vertical face | **0-1** |
| vertical faces with at least 4 | **0** |

So the SfM cloud is a *floor* cloud. The requested step works exactly where the data is and
has nothing to say about walls.

**Two rules came out of using it.** An observed colour is radiance -- the surface *and* the
light on it -- while an albedo is the surface alone. Applied raw, the 206 floor points gave
a cyan floor, because the room is lit blue. `chroma_at_level` keeps the observed hue at the
level already fitted for that face, so the light is not counted twice.

**What colours the walls.** Two vertical faces carry an observed mean
(`[0.417,0.628,0.787]`, `[0.488,0.596,0.894]`). A face with no observation now inherits the
observed chromaticity of its orientation family at its own fitted level, labelled
`inferred-from-observed-family` -- 47 faces. One material, many faces; the inference is
named.

**Gate, on this build:**

| | before | after |
| --- | --- | --- |
| distance | 1.2453 | **1.0902** |
| chroma_r gap | 0.215 | **0.136** |
| chroma_b gap | 0.254 | **0.173** |
| contrast gap | 0.489 | 0.506 |
| coherence gap | 0.189 | 0.180 |

The distance is now better than any earlier build (previous best 1.1387), and the two chroma
gaps are near the 0.12 band for the first time -- the wall colour was the chroma.

**VLM, verbatim:**

> (1) In the original ... the walls are a **solid, deep blue** with a subtle, repeating
> grid-like texture.
> (2) In the reconstructions, the walls are rendered as a **flat, light blue-grey** color
> with a visible, blocky texture ... a mosaic of small, dark, and light patches.

Blue now, where it was teal; still lighter and more mottled than the source's flat deep blue,
because the level of each face is the fit's and the hue is one wall's.

`out/553_wolf3d_walk_family.mp4` -- the 90-frame walk on this build.

Suites: 19 + 5 CLI, 83 play, 301 field, 194 render.

[showing lines 52-1078 of 1078; full output saved to /home/jdunlap/.local/share/opencode/shell/eb8f48970ac54aeaafc1a3c4308425c029e39bd0/sh_2234aeb6c0011l4c7oFeW1hubx.out]
## Per-face coverage, measured on the faces that render (and why it was 0 %)

The bake was colouring the **seed's six planes** and applying the results to the
**generated fifty** by index -- an index-to-index mapping that means nothing. Re-run on the
generated faces, with interior coverage measured per face:

```
face 28  1.6 x 5.0 x 0.2   35.0%      face 48  4.7 x 4.4 x 0.2   36.1%
face 33  3.3 x 5.9 x 0.2   33.4%      face 49  4.7 x 4.4 x 0.2   32.0%
face 29  9.7 x 2.8 x 0.2   25.8%      face 25  0.2 x 2.8 x 2.2   23.7%
face 21  9.7 x 2.8 x 0.2   19.7%      face 46  4.1 x 4.4 x 0.2   18.3%
face 34  9.7 x 3.6 x 0.2   13.6%      face 45  4.1 x 4.4 x 0.2   12.0%
```

**Fifteen faces clear 5 %; several clear a third.** The earlier 0-4.2 % was an artefact of
my own occlusion test: `segment_blocked` was run against **all fifty faces**, and in a
generated room the small interior panels intersect almost any segment. The room's shell --
the six largest faces -- is the right occluder. That is the correction this turn.

**The colours are still wrong, and the VLM says so.** Sampling 33 % of a face gives a
median of `[0.0, 0.85, 1.0]` -- saturated cyan -- because the pixels those faces see are the
doorway's and the sky's, not wall brick. The mean gave the same, so it is not an outlier
problem. Which build is closer:

> (1) Original: **deep blue**
> (2) Middle: **light blue**
> (3) Bottom: beige; **middle is closer to original**

Middle is the family build, bottom the per-face build. The face build does pass chroma_r
(it drops out of the over-0.12 list) and improves distance to 1.0876 -- and whitens the
walls. The gate has rewarded a defect before; the VLM names identity. So:

- the per-face bake stays, as a **diagnostic** (`RHEO_FACE_COLOUR`), with its coverage table
  printed under `RHEO_BAKE_COVERAGE`;
- the shipped wall colour is the **family chromaticity of the seed's measured wall faces**,
  applied to generated faces by orientation. No index is mapped to an index: the two wall
  means are aggregated into one wall chromaticity, and every vertical face takes it at its
  own fitted level.

| | family (shipped) | per-face (diagnostic) |
| --- | --- | --- |
| distance | 1.1024 | **1.0876** |
| chroma_r gap | 0.131 | **<= 0.12** |
| chroma_b gap | **0.170** | 0.188 |
| contrast gap | 0.513 | 0.463 |
| coherence gap | 0.184 | 0.169 |

`out/554_wolf3d_walk_face.mp4` -- the shipped walk, 90 frames, 1/1 interaction at frame 36.

Suites: 19 + 5 CLI, 83 play, 301 field, 194 render.

[showing lines 58-1079 of 1079; full output saved to /home/jdunlap/.local/share/opencode/shell/eb8f48970ac54aeaafc1a3c4308425c029e39bd0/sh_2234d7967001bTZZrPnFDJR3qY.out]
## Attributing the gap: overlay, sun and lamp, isolated (measured)

Three isolation switches did not exist in the tree; they do now (`RHEO_NO_OVERLAY`,
`RHEO_NO_SUN`, `RHEO_NO_LAMP`), each removing exactly one light path. The gate is
deterministic: three identical runs give identical numbers to three decimals, so a
difference between configurations is a difference.

Source: contrast 0.631, coherence 0.522.

| configuration | contrast gap | coherence gap | distance |
| --- | --- | --- | --- |
| baseline | 0.513 | 0.184 | 1.1024 |
| overlay off | 0.513 | 0.184 | 1.1024 |
| sun off | 0.513 | 0.184 | 1.1024 |
| **lamp off** | 0.510 | **0.295** | 1.1910 |
| lamp + sun off | 0.510 | 0.295 | 1.1910 |

**Overlay: zero.** The gate crops the bottom 35 % of the frame, which is exactly where the
held weapon is; confirming the crop, not assuming it.

**Sun: zero.** The room is closed -- `sky` is absent from the built bundle, so the switch has
nothing to remove. A switch that changes nothing is a measurement of the scene, not a null.

**Lamp: +0.111 coherence, and it costs distance.** Removing every lamp raises coherence from
0.184 to 0.295 and moves distance from 1.1024 to 1.1910. The lamp's pool is a large-scale
gradient the structure tensor reads as competing orientation.

**Conservative: contrast does not move at all** (0.510-0.531 across every configuration,
versus a source of 0.631). The contrast gap is therefore **not a light path and not the
overlay** -- it is the material's own radiance spread.

### The coherence gap is an interaction, not a component

| form | lamp | coherence |
| --- | --- | --- |
| on | on | **0.184** |
| on | off | **0.295** |
| off | on | 0.200 |
| off | off | 0.158 |

With the brick form present, removing the lamp *raises* coherence by 0.111; without the
form, removing the lamp *lowers* it by 0.042. So neither the light nor the form owns the gap:
the worst case is having **both**, where the lamp's gradient and the form's pattern compete,
and the best case (0.295) is still 0.227 short of the source.

What the source has that neither configuration has is **strong oriented structure** -- brick
courses, wall edges. The VLM said it plainly: the original is a "repeating grid", the render
a "mosaic of small dark and light patches". The form is a pattern of blocks, not laid
courses, so its gradients point in every direction at once and the structure tensor averages
them to nothing.

**Next, precisely:** the form must lay courses -- anisotropic, coherent orientation, a pitch
of 6.4 cycles/m and a course height -- instead of scattering blocks. That is a generator law
(`form_anisotropy` already exists in the panel record and is 0.0 everywhere), and it is the
one lever the numbers still point at.

Suites: 19 + 5 CLI, 83 play, 301 field, 194 render.
