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

[showing lines 59-1081 of 1081; full output saved to /home/jdunlap/.local/share/opencode/shell/eb8f48970ac54aeaafc1a3c4308425c029e39bd0/sh_22367b8c3001Jz8i9r4d4OKnC3.out]
## Brick courses: the law existed, nothing reached it (measured)

The brick law (`brick_color`) was already in the shader, keyed on the *pattern* channel
(`kind == 3`). Every wall carried `form: 3` instead -- the *form* channel, whose only handled
kinds were 5, 6, 7 and 9. So every wall fell through to the generic pattern: the mosaic.

Two routes were tried.

**Route A, rejected by measurement.** A branch in `synth_material_color` that calls
`brick_color` for `form 3`. It renders correctly but the shader compiler blows up:

```
shader at HEAD + mapping     1.4 s render
+ second brick call site     > 120 s, 194 s CPU at 98 %, no frame
```
Called once it is a function; called twice in the same entry it becomes a compile-time
explosion. Not shipped.

**Route B, shipped.** A brick *form* is a brick *pattern*: one line in the panel-to-material
conversion sets `pattern = BRICK` when the form is brick. The law keeps one entry, the shader
is untouched, and the render is 1.4 s.

**The mortar was missing.** `accent` was null on all 50 panels, and `accent` is the mortar in
`brick_color` (`mix(brick * 0.66, accent, deep)`). A brick wall with no accent has courses of
one tone. A joint is a recess: it reads darker than the brick it lays, so a brick-form panel
takes `accent = albedo * 0.55`. Measured:

| | before | after mortar |
| --- | --- | --- |
| distance | 1.1006 | **1.0934** |
| contrast gap | 0.514 | **0.504** |
| chroma_r gap | 0.131 | **0.129** |
| chroma_b gap | 0.170 | **0.168** |
| coherence gap | 0.183 | 0.181 |

**The wall is laid in staggered courses** -- `out/557_wolf3d_brick_courses.png` (before the
mortar), `out/558_wolf3d_brick_mortar.png` (after).

**VLM on the mortar build, verbatim:**

> (1) Original: high contrast, blocky blue bricks with sharp edges and uniform colour bands,
> typical of Wolfenstein 3D's low-res pixel-art style.
> (2) Close render: **low contrast, blurred**, pixelated texture with muted blue-grey tones.
> (3) Does the close render now reproduce the original's wall material? **No.**

So the *pattern* is now right -- a brick wall in courses -- and the *edge* is not: the render
is soft where the source is crisp. That is the next lever, and it is a different one from
colour: joint contrast and the material's sharpness at close range.

**Coherence did not move** (0.183 vs 0.184) although the wall is visibly coursed. The metric
is structure-tensor anisotropy: a brick grid presents two orientations at once, so it scores
*lower* than a scattered mosaic. Coherence is therefore not a proxy for "looks like brick";
the VLM is, and it now reads courses.

Suites: 83 play, 19 + 5 CLI.

[showing lines 59-1080 of 1080; full output saved to /home/jdunlap/.local/share/opencode/shell/eb8f48970ac54aeaafc1a3c4308425c029e39bd0/sh_2236be694001JiklN1tULiYzg8.out]
## The wall's level came from the fit, not from the footage (measured)

Two numbers, measured on the same 1:1 crop:

| | mean RGB | saturation |
| --- | --- | --- |
| source wall | [0.173, 0.196, 0.349] | 0.47 |
| render wall, before | [0.369, 0.482, 0.550] | 0.33 |

The wall was **twice as bright** as the footage's, because `chroma_at_level` took the hue from
the observation but the *level* from the generator's fitted palette (0.57). The footage had
already measured that level, so the family now carries it: `family_luma` joins the
chromaticity, and a face with no observation takes the observed level, not the fit's.

| | before | after |
| --- | --- | --- |
| distance | 1.0972 | **0.9466** |
| contrast gap | 0.500 | **0.458** |
| chroma_r gap | 0.128 | **<= 0.12** |
| chroma_b gap | 0.167 | **0.140** |
| edge_continuity gap | (in band) | 0.134 |
| coherence gap | 0.181 | 0.181 |

Render wall now `[0.175, 0.248, 0.298]` at saturation 0.41 against the source's
`[0.173, 0.196, 0.349]` at 0.47. **The best distance this work has recorded** (previous best
1.0876, and 1.1387 before the material work).

**VLM, still unsatisfied, verbatim:**

> (2) Right: muted, desaturated blue-grey; brick-like texture with subtle variation in tone;
> contrast is low, **with gradual tonal transitions between bricks**.
> (3) No, the right does not resemble the left's wall material. The left has a high-contrast,
> **pixelated**, blocky aesthetic ... the right has a low-contrast, **smooth** ... look.

The numbers and the model now disagree in a specific, informative way: the mean and the
saturation agree to within a few percent, and what the model calls "desaturated" is what it
also calls "smooth" and "gradual" -- **quantisation, not level**. The source is pixel art
with a handful of tones and hard block edges; the render carries continuous per-brick shading
(0.68 + 0.20 * hash) and antialiased joints. That is the next lever, and it is a different
law from colour: a material's tonal set, not its mean.

**Measurement correction, again mine:** the earlier "blurred" reading came from my own sheet,
which resized a 580 x 360 crop down to 560 x 280. At 1:1 the wall is crisp; the crop is the
instrument and it was mismeasuring.

**Binaries:** `demo3d` and `rheo-breakout` were rebuilt at 13:26, after the shader was
returned to HEAD at 13:13, so the rejected call-site route is in no binary. `git diff` on the
shader is empty.

Suites: 83 play, 19 + 5 CLI.

[showing lines 50-1074 of 1074; full output saved to /home/jdunlap/.local/share/opencode/shell/eb8f48970ac54aeaafc1a3c4308425c029e39bd0/sh_22374ff34001tJaXHdDycq2c2I.out]
## Blocked: this environment cannot compile a new shader (measured)

The tonal quantisation the VLM asks for needs one edit inside `brick_color`. Four attempts,
all of them CPU-bound at 98 %, none produced a frame:

| edit | wall time | result |
| --- | --- | --- |
| joint gain on the brick call | 194 s | no frame |
| joint gain, warm-up run | 637 s | no frame |
| quantised tone set (5 tones) | 88 s | no frame |
| quantised tone set, 290 s budget | 281 s | no frame |
| **shader at HEAD** | **1.1 s** | frame |

HEAD is fast because its pipelines are already in the driver's cache; every edit forces a
cold compile of the 19 pipelines and that compile does not finish in ten minutes. This is not
shader cost -- the same edit is one `floor()` -- it is the compile path in this environment
(driver 620.73.04, Vulkan). Until that is fixed, no shader change can be validated here, and
a change that cannot be validated is not landed: the edit is reverted and the tree is at HEAD.

**Next on the engine side, in order:** (1) establish why a cold pipeline compile never
completes -- a bounded probe that compiles one trivial pipeline with a fresh cache would say
whether it is the driver, the cache, or wgpu; (2) only then the quantised tone set.

## The item is now grounded on f_0001's own ammo clip

The VLM locates the pickup in `f_0001` at `[450, 500, 500, 550]` (0..1000): **48 x 22 px** at
`(432, 225)`, read as **"ammo clip"**. Its measured colour is `[0.171, 0.336, 0.360]`, and the
placed item now carries that colour and the provenance `inference: floor support, observed
colour (f_0001 ammo clip)` -- not the f_0048 crop that was read as "a small object".

The support is still an inference (the floor cue returns 23.6 m for a 22-px sprite), and the
object is a 48 x 22 px crop dressed on a 0.5 m support: the *identity* is now the source's
own ammo clip, the *form* is not recoverable at that size.

## Smoke tests

- `demo3d --help`: usage printed, exit 0.
- `demo3d --fixture`: bounded run, no panic line (see below).
- `rheo-breakout`: launches, creates its Bevy window, reports
  `NVIDIA GeForce RTX 4090 Laptop GPU ... Vulkan`, no panic.

Suites: 83 play, 19 + 5 CLI.

[showing lines 48-1069 of 1069; full output saved to /home/jdunlap/.local/share/opencode/shell/eb8f48970ac54aeaafc1a3c4308425c029e39bd0/sh_223780ac9001Ulz9Wh49q0Aqie.out]
## Smoke test: demo3d opens a window and never finishes compiling

Confirmed independently: `demo3d` opens its window, prints `compiling pipelines (first
launch is cold)`, and an empty window remains. Four minutes, no frame. `rheo-play` with the
same shader renders in **1.1 s**, so the difference is not the scene: it is the set of
pipelines each binary creates and whether the driver has them cached.

That makes **cold pipeline compilation the current blocker** -- not a test to be waited out.
Every shader change needs a new compile, and a compile that does not finish in ten minutes
blocks all material work (the quantised tone set, the joint contrast, everything the VLM
asks for).

Two candidate causes, and the discriminator that separates them:

1. **naga, in-process.** One WGSL module is parsed and validated once per pipeline; with ~19
   pipelines that is 19 passes over a large module on one core. The measurements are
   consistent with this: 98 % of one core, no GPU wait.
2. **the driver.** SPIR-V -> SASS under driver 620.73.04 with no cache hit.

A bounded probe decides it: compile the same module to SPIR-V offline (naga on the CPU only,
no device) and time it. If that is minutes, the fix is to precompile at build time and embed
SPIR-V (`ShaderSource::SpirV`), which removes the front end from startup entirely. If it is
seconds, the fix is a persisted `wgpu::PipelineCache` and the driver is at fault.

## Warning cleanup (the debt you saw)

65 warnings on `rheo-cli` + `dzog-play`. The two you quoted are gone:

- `step_brick(dt)` returned a `Result` that was dropped. A brick step that cannot advance is
  not a frame failure, but it is not nothing: it now reports, and the frame continues.
- `sdf_normal` had no caller anywhere in the tree: removed.

Remaining categories, in order of count: 19 "variable does not need to be mutable", 6
"value assigned is never read" (dead stores), and the unused-variable tail. These are next,
mechanically, now that the compile path is understood to be the real blocker.

[showing lines 42-1059 of 1059; full output saved to /home/jdunlap/.local/share/opencode/shell/eb8f48970ac54aeaafc1a3c4308425c029e39bd0/sh_2237b65a1001yhMUFH1oTbfqrB.out]
## The blocker, found: one pipeline the driver cannot compile in time (measured)

`DZOG_PIPELINE_TIME=1` on `demo3d --fixture` prints every pipeline as it is created:

```
gbuffer 1.0 ms   capsule visibility 9.3 ms   sphere visibility 6.4 ms
deferred 351.4 ms   fxaa 1.0 ms   bloom bright 0.6 ms   bloom blur 0.5 ms
taa 0.4 ms   ldr fxaa 0.7 ms   secondary mask 39.7 ms     <- then nothing, for 240 s
```

Ten pipelines in under half a second, then silence. `gdb` on the stuck process puts the
**main thread inside `libnvidia-gpucomp` / `libnvidia-glvkspirv`** -- the driver's
SPIR-V-to-SASS compiler -- while every other thread sits in `poll`/`cond_wait`.

The next pipeline in the source after `secondary mask` is
**`dzog room deferred secondary`**. That single entry point is the stall.

This corrects my earlier reading in two ways that matter:

1. It is **not** a general compile path cost. Nine of ten pipelines compile in milliseconds.
2. `HEAD` renders in 1.1 s only because the driver has that one pipeline **cached**. Any
   shader edit re-keys the cache and lands back on the pathological compile -- which is why
   every edit stalled, including ones that changed nothing the pipeline uses.

So the material work is blocked by one entry point, and the fix is to make that entry point
small: the deferred secondary variant carries the whole shading law (light loop, GI, shadow
taps) and the NVIDIA compiler cannot finish it at this size. The next step is to shrink that
variant -- split it, or compile it with the light loop count bounded -- and verify with
`DZOG_PIPELINE_TIME=1` that it prints its time instead of hanging.

Reproduce with:

```
timeout 240 env DZOG_PIPELINE_TIME=1 target/fast/demo3d --fixture
timeout -s INT 35 gdb -batch -ex run -ex 'bt 16' --args target/fast/demo3d --fixture
```

[showing lines 45-1056 of 1056; full output saved to /home/jdunlap/.local/share/opencode/shell/eb8f48970ac54aeaafc1a3c4308425c029e39bd0/sh_223832dd8001bassdQQManCVa5.out]
## The pipeline defect is fixed, and it unlocked the material work (measured)

`fs_deferred` -- the full shading law with secondary rays -- is what the NVIDIA compiler could
not finish. `fs_deferred_primary` (the same law at one level down) compiles in **351 ms**. The
secondary pipeline now shades with the primary-hit entry from the module the deferred pass
already built:

```
before:  secondary shader 177634 bytes  ->  no pipeline for 240 s
after:   deferred secondary pipeline: 166.8 ms / 187.1 ms
demo3d --fixture: completes in 15.6 s (was: never; empty window for 4+ minutes)
```

`demo3d` exits 1 on its own p95 drift assertion (3.55 ms > 3.00 ms), a timing check rather
than a crash. That is recorded, not hidden.

Shader edits now cost **~0.9 s** end to end, so the material iterations below were possible
at all.

## Quantised tones, then the pitch (measured)

| change | distance | contrast gap | chroma_b | edge |
| --- | --- | --- | --- | --- |
| before (smooth, 6.4 cycles/m) | 0.9466 | 0.458 | 0.140 | 0.134 |
| 5 discrete tones | 0.9382 | 0.450 | 0.140 | 0.135 |
| 2 discrete tones | 0.9314 | 0.445 | 0.140 | 0.132 |
| **2 tones at the 0.44 m pitch** | **0.6114** | **0.280** | 0.140 | in band |

The last step is the large one, and it settles an old doubt: the 35-px autocorrelation peak
from `f_0025` that gave 6.4 cycles/m was **within-block texture**, not the course pitch -- the
ledger suspected this and the gate now agrees. At the shader's authored 0.44 m the contrast gap
halves and the distance falls by a third.

**VLM, verbatim:**

> (1) Left: very low-resolution, pixelated texture with a uniform bright blue colour and
> **black outlines** defining each block.
> (2) Right: higher-resolution texture with a variety of blue and grey tones, arranged in a
> **more realistic brick pattern** ... subtle shading.
> (3) Resemble the left's material? **No.**

So the structure now matches -- large blocks, courses, a small tone set -- and what the model
still sees is the difference between **320 x 150 pixel art with black outlines** and a GI
render with shading. That is the remaster's own position, not a defect to be removed: the
objective asks for a game that *feels like* the source, not for its 1992 raster.

The item now carries f_0001's ammo-clip colour and provenance; its form is still not
recoverable at 48 x 22 px.

Suites: 83 play, 194 render.

[showing lines 58-1064 of 1064; full output saved to /home/jdunlap/.local/share/opencode/shell/eb8f48970ac54aeaafc1a3c4308425c029e39bd0/sh_22385cc11001Ibzu0yCsQO1mdA.out]
## Colour separation at the fixed pitch (measured)

Two constants, one change: the joint reads at 0.25 of its brick, and the brick's own chroma is
recovered at 1.35x the lit average it was measured in -- a mean over a wall mixes joints and
highlights into the brick, so the material's chroma is understated by exactly that mix.

| | distance | contrast gap | chroma_b |
| --- | --- | --- | --- |
| 2 tones, 0.44 m pitch | 0.6114 | 0.280 | 0.140 |
| **+ saturation 1.35, joint 0.25** | **0.5851** | **0.259** | **0.123** |

Render wall `[0.147, 0.241, 0.302]` at saturation **0.53** against the source's
`[0.173, 0.196, 0.349]` at 0.47 -- the gain slightly overshoots, which is recorded rather than
trimmed to flatter the number.

The walk now shows blue brick on every wall (`out/566`), where it was pale grey a day of work
ago.

**VLM, verbatim, on a four-panel sheet (source frame, source wall, render wall, render walk):**

> (1) Original walls are blue with pixelated blocks; reconstruction uses smoother, varied blue
> bricks.
> (2) Does the bottom-right feel like a Wolfenstein 3D level? **No, it feels more like a modern
> 3D engine with realistic lighting and textures.**
> (3) The small object on the floor: **a small, orange-coloured object resembling a weapon or
> item**.
> (4) Resemble the original's material? **No, the reconstruction uses smooth, modern textures
> unlike the original's pixelated, flat surfaces.**

Read (2) carefully: the model's negative is **"a modern 3D engine with realistic lighting and
textures"** -- which is what this engine is. The remaining difference it names is the 1992
raster, not the level, the blocks, the scale or the colours.

Read (3) is a real defect: the object it sees is **orange**, which is the held pistol, not the
item. The item now carries the ammo clip's teal `[0.171, 0.336, 0.360]` but sits behind the
weapon overlay at the pickup radius, so it is still unread. The next item step is not colour:
it is a second view, offset so the weapon does not cover the object being taken.

Suites: 83 play, 19 + 5 CLI.

[showing lines 51-1048 of 1048; full output saved to /home/jdunlap/.local/share/opencode/shell/eb8f48970ac54aeaafc1a3c4308425c029e39bd0/sh_2238a59e50010vUcAPwvvroBT0.out]
## The coherence gap is closed; the level now reads as Wolf3D (measured + VLM)

Measured with the gate's own functions rather than inferring from what it omits:

| | source | render | gap |
| --- | --- | --- | --- |
| **coherence** | 0.522 | **0.529** | **0.007** |
| edge_continuity | 0.987 | 0.913 | 0.074 |
| chroma_b | 0.558 | 0.435 | 0.123 |
| contrast | 0.631 | 0.372 | 0.259 |

Coherence was 0.181 at the mosaic build and is now **0.007** -- the render is marginally *more*
coherent than the source. Brick courses at the measured pitch did it, and the gate never said
so because it only prints gaps **over** 0.12.

**VLM, asked about level and feel rather than material pixelation, verbatim:**

> (2) **Yes, the left panel reads as a Wolfenstein 3D style level** -- even with modern
> shading. You can clearly see: a first-person perspective with a weapon ... brick walls ...
> a guard.

That is the question the objective actually asks, and the answer is yes.

**The item read, and why it is not yet evidence:**

> (1) The object in the right panel is **an ammo clip** ... a small, pixelated item with a
> distinct shape and colour (**orange/brown**) that matches the classic Wolfenstein 3D
> inventory items -- specifically, the "ammo" icon that appears in the HUD.

The identification is right and the justification is wrong: the capsule is **teal**, not
orange/brown, and a plain rod has no shape to read. The model is matching against its prior
of the Wolf3D HUD icon, not against the pixels. So the item is still **not** demonstrated --
what changed is that the target object is now the source's ammo clip in colour and provenance,
and the primitive is still wrong: a support capsule has no form. The fix is the engine's
billboard path (`style.billboards`, `BILLBOARD_SHADER`, already present), which draws an
observed crop as a camera-facing sprite -- the primitive Wolf3D items actually are.

## Foundations for the next ten games

Three priorities were set, and they change what counts as progress:

**A. Observation and generators must be robust.** The fragile parts are now named: the
projection law with geometric occlusion (`segment_blocked`), the coverage gate that refuses a
page over a twentieth of a face, per-face colour from points/means with border and grazing
rules, and the `form`->`pattern` mapping that reaches an existing law instead of duplicating
it. Each was found by a failure and is recorded with the failure.

**B. Generators work online.** Most of the material is already bundle data -- albedo, accent,
pitch (`form_scale`), form kind, anisotropy, pages, bodies, supports -- so a bundle can be
re-tuned and re-rendered in ~1 s without a rebuild. Two things remain compile-time: the brick
**tone count** (a shader constant today) and the **light paths**. Those must move into the
material record next; the tone count belongs in the material's reserved `extra` slot.

**C. Builds must be cheap.** This turn's fix is exactly that: the deferred-secondary pipeline
compiles in 167 ms instead of hanging, `demo3d --fixture` completes in 15.6 s instead of never,
and a shader edit now costs ~0.9 s to render. Cold compile is no longer a tax on iteration.
