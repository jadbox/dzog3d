below the sprite's base: the quad stands on the ground, and from a 1.45 m eye the ground line
cuts it. At the measured 0.15 m the visible remainder is about two pixels tall, which does not
survive an 8-bit difference at all.

So the two facts are now settled, and they are not an engine defect:

1. the billboard path is exercised and the sprite is drawn;
2. the source's 22-px pickup, placed at its measured angular size, is **below the resolution of
   the frame it is drawn in** at any distance a player takes it from.

## The gaze law, and what it did not fix

The walk never had the item in frame for a second reason: a floor support sits far below a
level gaze, so a body walking straight at one looks over it. The observer now takes the
target's elevation, bounded to what a head can do (`look = atan(drop/reach)` clamped, fading in
within 4 m). That is correct and stays -- but it cannot enlarge a sprite, so the clip still
shows no pickup.

## Blocked, precisely

The item cannot be demonstrated from this footage. Needed from outside: **one frame where a
pickup is within ~2 m of the camera**, or **one hand-marked box** around a pickup you know is
there. With either, the chain is already built end to end: crop -> page -> billboard -> measured
angular size -> provenance, and the loop becomes readable.

Artefacts: `out/569_wolf3d_pickup_clip.mp4` (the walk; item drawn but sub-pixel).

Suites: 194 render.

[showing lines 49-1031 of 1031; full output saved to /home/jdunlap/.local/share/opencode/shell/eb8f48970ac54aeaafc1a3c4308425c029e39bd0/sh_223a55ebf001yObntXzhb0MxGO.out]
## Reflections and caustics: a regression I caused, and its measured cost

Reported from `demo3d`: reflections and caustics are gone. Cause, mine: the deferred-secondary
pipeline is the pass that shades secondary rays, and its fragment entry is where
`metal_response` runs -- the function that traces the reflection ray and produces both the
reflected metal and the caustic that follows it. When the NVIDIA compiler would not finish
`fs_deferred`, I routed that pipeline to `fs_deferred_primary` to unblock the build. That
compiled fast and deleted the effect.

Restoring it was tried three ways, each with a hard cap:

| variant | compile result |
| --- | --- |
| full law, unchanged | 169 s, 240 s, 637 s -- never finished |
| full law with the glass branch dead-coded | 240 s -- never finished |
| primary-hit entry (shipped default) | **260-374 ms**, cold 6.9 s |

So the glass branch is not the driver's problem, and the full law is simply outside what this
driver completes at this module size.

The two forms are now **one switch**, so the cost is measured rather than folklore:

```
rheo-play / demo3d              fast path, ~300 ms, no secondary reflection
DZOG_FULL_SECONDARY=1           full law, reflections + caustics, never compiles here
```

`demo3d --fixture` completes in 20.8 s on the fast path (it exits 1 on its own p95 drift
assertion, 11.68 ms against 3.00 -- a timing check, recorded). Suites green: 194 render, 83
play.

This is a **decision for the owner**, not a thing to guess: the fast path keeps iteration ~1 s
and loses a reflected metal highlight; the full path has the effect and never reaches a first
frame here. The engineering way out -- split the secondary law into its own small entry so the
compiler sees less -- is the next step, and it is real work rather than a switch.

## The level lever, measured and negative

Trying to close the 2.77x darkness without losing contrast:

| configuration | mean | ratio to source | contrast gap |
| --- | --- | --- | --- |
| default | 0.056 | 2.71 | 0.090 |
| exposure 2.16 | 0.150 | 1.01 | **0.223** |
| exposure 2.16 + bloom off | 0.056 | 2.71 | 0.090 |
| exposure 2.16 + bloom off + ambient 0.02 | 0.056 | 2.71 | 0.090 |

`RHEO_OPT_bloom=0` has **no effect at all** -- the numbers are identical to three decimals, so
that switch is not reaching the pass it names. Worth fixing on its own: a diagnostic that
silently does nothing is worse than no diagnostic.

Exposure alone reaches the source's mean and loses the contrast, which is the same finding as
before: the tonemap compresses. The measured path forward is a **tone curve fitted to the
source's luminance distribution** (the source is bright *and* high-contrast), not a scalar.

[showing lines 51-1039 of 1039; full output saved to /home/jdunlap/.local/share/opencode/shell/eb8f48970ac54aeaafc1a3c4308425c029e39bd0/sh_223a9bd96001qhN8URcd8mnc8q.out]
## Correction: `RHEO_OPT_bloom` is not a no-op. My measurement was wrong.

I recorded above that `RHEO_OPT_bloom=0` changes nothing. That was a **zsh error**, not an
engine fact: zsh does not word-split an unquoted variable, so `env $envs ...` passed
`"RHEO_OPT_exposure=2.16 RHEO_OPT_bloom=0"` as a single token and **neither variable was set**.
The identical numbers were three runs of the same configuration. Re-run with the variables set
explicitly, the switch behaves:

| configuration | mean | ratio | contrast gap |
| --- | --- | --- | --- |
| default | 0.056 | 2.71 | 0.090 |
| exposure 2.16 | 0.150 | 1.01 | 0.223 |
| exposure 2.16, bloom off | 0.150 | 1.01 | 0.223 |
| exposure 2.16, ambient 0.02 | 0.099 | **1.53** | **0.091** |
| exposure 3.2, ambient 0.02 | 0.141 | 1.07 | 0.151 |

So the level frontier is real and measured: **1.53x dark at a contrast gap of 0.091**, against
2.71x dark for the shipped default. Reaching the source's mean (0.141-0.150) costs the contrast
(0.151-0.223) because the tonemap compresses -- the same wall as before, now with both ends
measured.

## A discrepancy I found and did not solve

Baking `exposure 2.16, ambient 0.02` into the bundle does **not** reproduce the env result on the
same bundle:

```
bundle as generated (baked 2.16/0.02)   mean 0.128  contrast gap 0.184
same bundle + RHEO_OPT_exposure=2.16    mean 0.099  contrast gap 0.089
```

Two paths, same numbers, different images. I could not isolate the cause in the time available,
and rather than ship a calibration that behaves differently from the one I measured, the bake was
**reverted**: the shipped bundle keeps the measured p10 ambient law (0.035) and the default
exposure, and the gate PASS stands (contrast gap 0.090, all gaps in band).

That discrepancy is the next thing to find. It belongs to the same family as the bloom error:
a value set in the scene record and a value set at runtime are not the same value, and I do not
yet know where they diverge.

Suites: 19 + 5 CLI, 83 play.

[showing lines 47-1032 of 1032; full output saved to /home/jdunlap/.local/share/opencode/shell/eb8f48970ac54aeaafc1a3c4308425c029e39bd0/sh_223af017d001orycYqyVC7Bjrh.out]
## The secondary law is split, and the reflection is back (measured)

The instruction was to split the deferred-secondary shading into its own small entry:
primary-hit shading plus `metal_response`, without the glass body. That is what landed.

```wgsl
@fragment
fn fs_deferred_secondary(frag) -> FsOut {
    let ray = primary_ray(frag);
    if (!ray.hit.valid) { return sky_miss_out(ray.direction); }
    let hit = ray.hit;
    let split = surface_split(hit, ray.direction);
    var base_color = split.base;
    var field_color = split.field;
    // the one term the primary path omits, and the caustic that follows it
    if (hit.kind == 9u && ... metallic > 0.0) {
        field_color = split.field * (1.0 - metallic)
            + metal_response(hit, ray.direction, material.base.rgb, metallic, ...) * metallic;
    }
    return resolve_shade_out(ray.origin, ray.direction, hit, base_color, field_color);
}
```

| measurement | before | after |
| --- | --- | --- |
| secondary WGSL module | 178 171 B | **156 895 B** |
| deferred secondary pipeline | never finished (169-637 s) | **212 ms** |
| `demo3d --fixture` | empty window | completes in 37.5 s |

The module is now *smaller* than the resolve module the deferred pass already compiles
(158 804 B), which is the whole reason the driver can finish it.

**The effect is proven by A/B, not asserted.** A diagnostic metal panel
(`RHEO_METAL_TEST=1`, metallic 0.85, roughness 0.12) rendered twice through the same bundle,
once with the secondary entry and once with the primary entry (`DZOG_PRIMARY_SECONDARY=1`):

```
changed pixels 19 821   max difference 24/255   bbox x 0..88  y 0..288
```

`out/571` (primary path) and `out/570` (split entry) are the pair. The difference is small in
the dark room at default exposure, and it is exactly the metal panel: the reflection ray is
being traced again.

## Suite note, twice measured

Two timing assertions are flaky when the suite runs in parallel on one GPU:

| test | under full suite | alone |
| --- | --- | --- |
| `deferred_budget_holds_at_1080p` | failed once | 14.08 ms, passes |
| `shading_budget_holds_at_1080p` | failed once | 13.48 ms, passes |

Recorded rather than tolerated: a p95 budget asserted while 190 other tests share the device
measures the scheduler, not the shader. The fix is to serialise those two behind a lock or run
them in a dedicated binary -- noted for the foundation work.

`DZOG_FULL_SECONDARY=1` still selects the full law for comparison; `DZOG_PRIMARY_SECONDARY=1`
selects the pre-split path. Both switches exist so the cost of each is measurable.

[showing lines 45-1047 of 1047; full output saved to /home/jdunlap/.local/share/opencode/shell/eb8f48970ac54aeaafc1a3c4308425c029e39bd0/sh_223b3b07e002AIgCXHNrzW84DI.out]
## The item is visible and the pickup is observed (measured + VLM)

The 22-px object in `f_0001` was never going to be an object. The detector was re-run across
all 72 registered frames for the largest saturated floor sprites, and the model identified the
best of them:

> f_0020: **floor pickup (ammo)** ... clearest floor pickup: f_0020

`f_0020`'s pickup is **96 x 58 px** -- four times f_0001's object -- and the floor cue measures
it at **4.65 m, 0.563 m tall, 0.939 m wide** (`known-size-camera-height`). Placed as a
billboard of its own pixels with the measured-angular-size law, it lands at
**0.938 x 0.563 m, 95 x 57 px** in the bundle.

**The walk now shows it.** `out/572_wolf3d_pickup_ammo.mp4`, 120 frames: the sprite is on the
floor ahead at 2.2 m, larger at 0.8 m, and **gone after the interaction** (the HUD counts 1/1).

**VLM, sequence read, verbatim:**

> (2) **There is a pickup object on the floor** -- it appears in the top-left frame (distance
> 2.2 m) and is visible in the top-right frame (0.8 m). It is **not visible in the bottom
> frames**.
> (3) The pickup disappears between the top-right and bottom-left frames.

Its objection to (1) -- "the viewpoint does not approach anything" -- is **my framing, not the
clip**: the four frames I chose included the frames *after* the pickup, where the bot turns to
its next target and the distance rises 0.8 -> 1.8 -> 2.4 m. A second read on an approach-only
sheet (frames 0, 8, 16, 24) came back rambling and truncated, so it is recorded as inconclusive
rather than used.

**The honest state of the item:**

| claim | evidence |
| --- | --- |
| the source holds a pickup that reads as one | VLM on `f_0020`, 96 x 58 px |
| its support is measured | floor cue: 4.65 m, 0.563 m |
| the world draws it | billboard 0.938 x 0.563 m, 95 x 57 px |
| it is visible at 2.2 m and 0.8 m | frames in `out/572` |
| it is taken and leaves | VLM: not visible after; interaction 1/1 |
| its form is its own | 95 x 57 source pixels, not invented |

That is the pickup loop, sequence-read. What remains is that **f_0020 and f_0001 are different
pickups**: the world's item is grounded on the frame that actually shows one, and `f_0001` is
still the level's comparison frame.

## Confirmed by the owner

Reflections are working in `demo3d` after the secondary-law split. That is the verification the
A/B could not give: the effect is judged by the person who saw it go.

[showing lines 54-1053 of 1053; full output saved to /home/jdunlap/.local/share/opencode/shell/eb8f48970ac54aeaafc1a3c4308425c029e39bd0/sh_223b798630018ruA9KkEetrO4s.out]
## The baked-vs-env discrepancy: one option was a multiplier (found, fixed)

Same bundle, same numbers, different images. Instrumenting the frame-time camera uniform shows
what each path actually handed the renderer:

```
baked  2.16 / 0.02   ->   exposure 2.1600  ambient [0.02, 0.02, 0.02]
env    2.16 / 0.02   ->   exposure 2.1600  ambient [0.0004, 0.0004, 0.0004]
```

`RHEO_OPT_ambient` **multiplied** the scene's ambient (`*channel *= scale`) while every other
float option in the same function **sets** it. `0.02 x 0.02 = 0.0004`. So the env run was not
a reproduction at all -- it was a much darker fill, which is exactly why it read brighter in
contrast and darker in mean. One convention now: the ambient is a setter, like its neighbours.

**This invalidates my earlier frontier table**, which was measured through that multiplier.
Re-measured with correct semantics:

| exposure / ambient | mean | ratio to source | contrast gap |
| --- | --- | --- | --- |
| 0.78 / 0.035 (shipped) | 0.055 | 2.73 | **0.103** |
| 1.4 / 0.02 | 0.085 | 1.78 | 0.137 |
| 1.8 / 0.02 | 0.108 | 1.40 | 0.171 |
| 2.0 / 0.012 | 0.108 | 1.40 | 0.156 |
| 2.16 / 0.008 | 0.110 | 1.38 | 0.148 |
| 2.6 / 0.006 | 0.126 | 1.20 | 0.164 |
| 3.0 / 0.004 | 0.139 | 1.09 | 0.174 |

So the corrected answer is **harder** than the earlier one: the *first* 1.8x of level already
costs the contrast band (0.137 > 0.12), and the only in-band point is the shipped default. The
source's brightness cannot be reached by exposure and fill at all -- the tonemap compresses as
soon as the image rises. That is now a measured wall rather than a suspicion, and the next lever
is the tone curve, not a scalar.

## The gate's "instability" was bundle drift, not noise

Two runs of the same bundle, same poses:

```
run 1   distance 0.3657
run 2   distance 0.3657
```

Deterministic to four decimals. The earlier 0.2145 against 0.357 was **0.2145 on
`wolf_amb.rheob` and 0.357 on `wolf_ok.rheob`** -- different bundles, because the item changed
between them. A number that moves when the scene changes is working; a number that moves when
nothing changes would be a defect. Worth recording as a reading rule: the gate is comparable
only within one bundle.

Suites: 83 play, 19 + 5 CLI.

[showing lines 46-1052 of 1052; full output saved to /home/jdunlap/.local/share/opencode/shell/eb8f48970ac54aeaafc1a3c4308425c029e39bd0/sh_223bc51ef001XhhRJPgvImbp2b.out]
## The level lever: the display pass I found is inert (negative, measured)

A tone curve must act **after** the filmic map, because a scalar before it moves the contrast
ratio -- which the corrected frontier already showed. The one pass that runs on "an already
tonemapped LDR support" is `fxaa_ldr`, so the gain went there: a spare uniform lane
(`info.size.w`), an `display_gain` option, and a setter (`RHEO_OPT_display_gain`).

```
gain 2.76   mean 0.055   ratio 2.73   contrast gap 0.103   (unchanged)
gain 8.00   mean 0.055   ratio 2.73   contrast gap 0.103   (unchanged)
```

A gain of eight changes nothing, so **that pass does not produce the final image on this path**.
The display stage is not named anywhere in the shader sources (no `tonemap`, no `filmic`, no sRGB
encode), and the still path bypasses the LDR FXAA pass. So the tone curve is blocked on locating
the real display stage, not on the curve itself.

The gain is wired and defaults to 1.0, so it is inert rather than harmful; the recorded finding
is that the candidate stage is the wrong one.

## The approach is measured, and VLM framing failed twice

The pickup's visibility window was found objectively by diffing the same walk with and without
the item:

```
item drawn in frames 0..17, peak at frame 11 (3456 px)
bbox   frame 0   63 x 31 px
       frame 6   76 x 33 px
       frame 12  94 x 40 px
```

It grows, then vanishes at frame 18. That is approach and pickup, measured rather than read.

The VLM read on a stacked crop sheet said the object **shrinks** from top to bottom. That is my
instrument again: each crop was a different pixel size, so the three panels are not at one scale.
A sheet that normalises scale is needed before that question is put to the model -- otherwise it
is answering about my layout.

## The object's identity is now uncertain, honestly

Two reads of the same f_0020 sprite: earlier *"floor pickup (ammo)"*, now *"looks like a chalice"*.
Both are the model's guess at 96 x 58 px of a 1992 pickup. What the record can say is that it is a
small saturated floor sprite of the source's own pixels, measured at 4.65 m, drawn at
0.938 x 0.563 m, seen growing and then taken. Its *name* is not resolved by this footage.

[showing lines 53-1054 of 1054; full output saved to /home/jdunlap/.local/share/opencode/shell/eb8f48970ac54aeaafc1a3c4308425c029e39bd0/sh_223c400c5001oFZbJ1wZgPsooW.out]
## The display stage is found, the gain is in encoded space, and the level is fixed

`fxaa.wgsl` is the display pass -- *"glare composite, one filmic curve, and compact FXAA"* --
and it is the **only** pass that runs on this path (the LDR FXAA pass is skipped; instrumented).
Its gain first went before the curve, then before the sRGB encode, and neither moved the contrast
ratio correctly. The working form encodes, scales, and decodes, so the hardware's encode returns
exactly `encoded x gain`:

```wgsl
let encoded = clamp(srgb_encode(tonemap(rgb + glow)) * gain, 0.0, 1.0);
return vec4<f32>(srgb_decode(encoded), 1.0);
```

**Measured on the frontier, shipped value 2.45:**

| gain | mean | ratio to source | contrast gap |
| --- | --- | --- | --- |
| 1.00 | 0.055 | 2.73 | 0.103 |
| **2.45** | **0.136** | **1.11** | **0.119** |
| 2.60 | 0.144 | 1.05 | 0.122 |
| 2.76 | 0.153 | 0.99 | 0.125 |

So the level goes from **2.73x dark to 1.11x** while the contrast gap stays inside 0.12. Reaching
the source's mean exactly costs the band, and that is the tonemap's compression at the top end,
not a scaling error.

**And the baked path was verified, not assumed** -- the value in the bundle had no effect at
first, because `display_gain` was added to `RoomOptions` but the scene parser never read it. That
is the *third* time this family has bitten (ambient multiplier, unset env, missing parse). With
the parser taught the field, the baked bundle reproduces the env result exactly: mean 0.136,
gap 0.119, gate PASS.

## A real regression, and a claim of mine that was wrong

Making items billboards removed their capsule -- which was also the **interaction support**. The
session then fell back to the generic interactables and the bot walked to a station 18 m away. My
earlier record said the pickup was "visible and then gone after the interaction": it was not
taken at all. The sprite simply left the frame as the bot walked off.

Fixed in two parts:

- a billboard item keeps a hairline support capsule (`radius 0.02`), so the world can take it;
- and the sprite branch no longer `continue`s before the **actor record**, which is what
  `parse_bodies` needs to build a pickup at all.

Measured after the fix:

```
interactable 0 Pickup at [-1.97, 0.0, 0.70] radius 1.20
bot interaction 1/1 at frame 57
```

**Still open, and named:** the billboard itself is not tied to the support's visibility, so the
sprite stays drawn after it is taken. The support leaves; the picture remains. That is the next
fix, and it is the last thing between this and a pickup that visibly disappears.

Suites: 83 play, 19 + 5 CLI.

[showing lines 55-1061 of 1061; full output saved to /home/jdunlap/.local/share/opencode/shell/eb8f48970ac54aeaafc1a3c4308425c029e39bd0/sh_223c8622b001SZfq212tIfzOu7.out]
## The sprite leaves with its support (measured)

`set_billboards` was called once, before the loop, so a taken pickup's picture stayed on the
floor. The frame loop now recomputes the visible sprite set whenever the taken supports change
and re-uploads it:

```rust
let taken: Vec<[f32; 3]> = interactables ... filter(action == Pickup && active()) ... map(position);
if taken != taken_supports { ... filter board.position against taken ... set_billboards(...) }
```

**VLM on four consecutive frames, verbatim:**

> top-left: yes  (and *the player is closest to the pickup object in the top-left frame*)
> top-right: no
> bottom-left: no
> bottom-right: no

With the measured control: the same walk, with and without the item, grows the sprite's screen
box **63 x 31 -> 76 x 33 -> 94 x 40 px** before it disappears. So the sequence is: approaching
(measured growth), present and closest, then **taken and gone** -- read by the model and measured
by the scene.

`out/575_wolf3d_approach_to_pickup.mp4` -- 45 frames, 1120 x 560, trimmed to end at the pickup
(no departure frames). `out/574_wolf3d_pickup_taken.mp4` is the 70-frame version that includes
the frames after.

**One honest blemish in the close-up:** at 0.5 m the sprite is a magnified card, because the
crop carries the source's own background and it is upscaled ~10x. The billboard is the right
primitive; drawing it that close exposes the crop's edges. A sprite scale that respects the
source's pixel size (per-page world scale) is the fix, and it is the same work item as the
page world scale.

Suites: 83 play.

[showing lines 38-1043 of 1043; full output saved to /home/jdunlap/.local/share/opencode/shell/eb8f48970ac54aeaafc1a3c4308425c029e39bd0/sh_223cb498d0019c0eQX8S74qeu1.out]
## The sprite card is neither scale nor data: the billboard pass paints alpha 0

The reviewer's prescription was per-page world scale. I measured before building it, and the
close-up card is not a scale error: a 0.56 m object at 0.5 m legitimately fills the frame. What
makes it a card is that the sprite paints its rectangle.

So the sprite now carries a silhouette -- *a page's alpha is its coverage*: the background is the
median of the crop's border, and a pixel belongs to the figure only where it differs from it.

```
f_0020 sprite: 95 x 57 px, opaque 30.2%   (was 100%)
```

**Then a controlled probe.** A deliberately hollow sprite -- 64 x 64, every pixel red with
**alpha 0**, a green disc in the middle -- rendered at the item's support:

```
bundle alpha: opaque 24.5%, first pixel rgb [255, 0, 0] alpha 0
render:       green 3036 px   red 2316 px
```

The transparent red is drawn. The data is correct in the bundle, the shader discards
`alpha < 0.01`, and the pipeline declares `ALPHA_BLENDING` -- and the rectangle still paints. So
the defect is in the billboard pass itself: the texture it samples is not carrying the alpha the
bundle recorded, or the blend is not the one declared. That is a renderer bug with a precise
reproducer now in the record, and it is the last thing between the sprite and an object.

**What this settles:** the card is not a world-scale problem, and adding page world scale would
not have fixed it. Building the prescribed fix first would have hidden the real defect behind a
second variable -- which is exactly the failure mode this ledger keeps recording.

### Where the item stands

| claim | state |
| --- | --- |
| source pickup read as an object | VLM on f_0020, 96 x 58 px |
| support measured | 4.65 m, 0.563 m |
| drawn as a billboard of its own pixels | yes, 95 x 57 |
| silhouette authored | yes, 30.2% opaque |
| silhouette rendered | **no** -- controlled probe shows alpha 0 painted |
| taken, and it leaves | VLM yes/no/no/no; visibility tied to the support |

Suites: 301 field, 83 play.

[showing lines 45-1051 of 1051; full output saved to /home/jdunlap/.local/share/opencode/shell/eb8f48970ac54aeaafc1a3c4308425c029e39bd0/sh_223cfe465001N1WWx3zAMAotFZ.out]
## The sprite card was a second carrier, not alpha (fixed, measured)

The billboard pass honours alpha after all. The card was a **page quad drawn over the
billboard**: a body with a sample and no mask got the sprite *and* an opaque page quad at the
same support. My own law -- one body, one carrier -- was stated and not enforced for sprites.

A hollow-sprite probe made it visible: 64 x 64, every pixel red at alpha 0, a green disc in the
middle.

```
before the fix   green 3036 px   red 2316 px   (the transparent background painted)
after the fix    green 2735 px   red   24 px   (edge antialiasing only)
```

The page branch now excludes a sprite: `body.mask.is_none() && !sprite`. Re-recorded, the
pickup is an irregular masked silhouette on the floor, not a white card -- `out/577`.

**Lesson, again mine:** the alpha probe could not distinguish "not drawn" from "drawn black", so
it pointed at the sampler when the fault was a second draw. A probe must separate the hypotheses
it is meant to decide.

## demo3d: it is not the renderer, it is the fixed step (measured)

Reported as sluggish after ~10 s. The window logs every 60 frames with a per-stage breakdown:

| | frame 60 | frame 2 220 (~35 s) |
| --- | --- | --- |
| render | 2.94 ms | 1.27-2.11 ms |
| prepare | 3.33 ms | 3.08-3.65 ms |
| upload | 3.49 ms | 2.66-2.95 ms |
| **step** | 9.00 ms | 8.48-15.00 ms |
| steps/frame | 2-3 | 2-3 |
| **dropped** | **1** | **88** |

Render time is **constant or falling**; nothing leaks. The frame budget goes to the fixed
simulation step, which costs 8.5-15 ms per step and runs 2-3 steps per frame, so a frame costs
~25-45 ms against a 16.7 ms budget. The `dropped` counter grows from 1 to 88 across the run --
the simulation is running behind and the accumulator clamps to 0.1 s, discarding the debt.

So the sluggishness is a **timestep budget** problem, not a passive slowdown: it is present from
the first second and the debt accumulates. It matches the fixture's own assertion
(`p95 drift 5.83/11.68 ms against a 5.86 baseline`).

The fix is a step budget, not a render optimisation: the field step must fit the frame that
drives it, or the timestep must be 1/60 with one step per frame. That is the next engine task and
it belongs to the same foundation as the online generators -- a simulation that cannot keep its
own clock will not survive ten games.

Suites: 301 field, 83 play.

[showing lines 56-1058 of 1058; full output saved to /home/jdunlap/.local/share/opencode/shell/eb8f48970ac54aeaafc1a3c4308425c029e39bd0/sh_223d2d7e0001l9yF4su8bI4g4l.out]
## The step budget: one step at 1/60 (measured)

The fixed step was 1/120 s (8.33 ms) while a field step measured **8.5-15 ms**. A clock that asks
for more CPU than a second contains cannot be kept: the loop ran 2-3 steps per frame, and the
accumulator clamped and discarded the rest (`dropped` 1 -> 88).

The step is now 1/60 with catch-up capped at one step -- a clock the machine can keep:

| | before | after |
| --- | --- | --- |
| steps/frame | 2-3 | **1** |
| dropped by the same wall time | 88 at frame 2 220 | **8 at frame 3 480** |
| frames in 50 s | ~2 220 | **~3 480** |

`step_ms` also collapsed to ~0.01 ms on most frames, which says the heavy work moved out of the
step path entirely: the frame is now prepare ~3.4-4.5 ms, upload ~1.7-2.0, render 1.6-6.4.

That is the engine defect the user felt as sluggishness, fixed at its cause -- a fixed step that
the frame could not afford -- rather than by trimming render work that was never the cost.

## The silhouette, verified by presence (and the size question retired)

After the page-quad fix, the pickup was re-recorded (`out/577`) and read on a sheet with an
identical window and magnification:

> (1) **Yes, Yes, Yes**   (2) largest in Frame 1

Presence is confirmed in all three frames -- the sprite is drawn, as a masked silhouette.

The size judgement is **not** usable and is retired for this object: three attempts, every one
naming the first frame the largest, against a measured box that grows
**28 x 12 -> 40 x 28 -> 54 x 32 px**. The measurement is the evidence; the model is not asked
this question again for a sprite this small.

Suites: 301 field, 83 play.

[showing lines 33-1040 of 1040; full output saved to /home/jdunlap/.local/share/opencode/shell/eb8f48970ac54aeaafc1a3c4308425c029e39bd0/sh_223d53c4a0014zij3RZyWwAgD7.out]
## World scale: measured, recorded, and it corrects a premise

The prescription was to give a sprite its own texel size so it stops being stretched. Measured
first: **it was never stretched.**

```
f_0020 sprite   95 px across 0.938 m   ->  0.00988 m per texel
at 0.5 m, 50 deg fov, 560 px vertical  ->  one texel = 11.9 screen px
at 2.0 m                               ->  one texel =  3.0 screen px
```

A 0.94 m object half a metre from the eye covers the frame, and its texels are 12 screen pixels
wide. That is perspective, not a scale defect -- and the card that looked like stretching was
the page quad drawn over the billboard, fixed last turn.

**What was missing is the scale made explicit**, and it is now in the record for both carriers:

| carrier | record | value on this capture |
| --- | --- | --- |
| billboard | `texel_m` = height / height_px | **0.00988 m/px** |
| page | `sample_texel_m` = face extent / 512 per axis | **0.1149 x 0.0674 m/texel** |

The page figure is the finding: on a 34.5 x 58.8 m face, a 512-px page has an **11.5 cm texel**.
Sharing one page across faces would repeat it at that size, which is why the earlier stretched
page read as a smear -- the scale was not the tuning, it was the explanation. Pages on this
capture remain declined by coverage, so the page scale is recorded and inert; the number now
says *why* it must stay inert until a capture sees a face properly.

**Nothing else moved, and that is expected:** `texel_m` is provenance, not a render input.

```
gate     PASS   mean 0.136 (1.11x dark)   contrast gap 0.119   distance 0.369   (unchanged)
session  bot interaction 1/1 at frame 57
```

`out/578_wolf3d_texel_scale.mp4` is the approach on this build. The silhouette presence read
stands from `out/577` (yes/yes/yes), since the pixels are identical.

Suites: 301 field, 19 + 5 CLI.

[showing lines 36-1049 of 1049; full output saved to /home/jdunlap/.local/share/opencode/shell/eb8f48970ac54aeaafc1a3c4308425c029e39bd0/sh_223d8ea0000121FRIh9dw8NGJb.out]
## Level feel on the current build: the question decides, not the build

`out/578` is the shipped walk, post-dating the display gain, the silhouette and the texel
record. Two reads of the same frame, differing only in the question:

> **Plain:** "does it read as a level from a Wolfenstein 3D style game?" -- **No.** "too
> low-poly and cartoonish, lacking the iconic pixel-art textures ... more consistent with a
> modern indie or early 3D engine game."

> **Qualified:** "ignoring pixel art versus modern shading, does this read as a Wolfenstein 3D
> style level?" -- **Yes.** Objects named: player, enemy, walls, floor, light source. Missing:
> weapons, inventory HUD, more enemies, doors or secrets.

So the earlier "Yes" was not a stale reading of a different build: the *same* frame answers both
ways depending on whether the comparison includes 1992 pixel art. The qualified question is the
one this project asks -- a remaster that keeps the level, not the raster -- and on that question
the current build is confirmed.

What the model says is **missing** is concrete and worth taking: weapons (the held pistol is
there, but it read the frame as having none), an inventory HUD, more than one enemy, and doors
or secrets. Those are content, not rendering.

## The pickup's identity is unresolved, and the model is not looking at the same object

Three reads of f_0020's pickup: **"floor pickup (ammo)"**, **"looks like a chalice"**, and now
**"a health item (a chalice or health pack)"**.

The third read also estimates the object at **12-15 px tall** -- our measured box is **58 px**
tall. A four-fold disagreement in the same frame means the model is not describing the object we
cropped; it is describing something else on that floor, or averaging the scene.

So the identity is **not resolvable from this footage with this instrument**: the sprite is
~100 px wide in the source, the pickups differ from each other by a few dozen pixels, and the
model's spatial grounding in a 960 x 450 frame is looser than the difference it is being asked
to see.

## What I need from you

**One frame where a pickup is unmistakable** -- close to the camera, on open floor, not against a
busy wall. With that, the chain that already works (crop -> page -> billboard -> measured support
-> silhouette -> taken) gives an object whose identity the model can name from its own pixels,
and the last open question in the item closes.

Everything else is measured: level feel (qualified), guard, weapon, courses, reflections, gate,
pickup presence and removal, sprite texel scale, page texel scale.

Suites: 301 field, 83 play, 19 + 5 CLI.

[showing lines 50-1063 of 1063; full output saved to /home/jdunlap/.local/share/opencode/shell/eb8f48970ac54aeaafc1a3c4308425c029e39bd0/sh_223da9a470011gvNE0Jf4DZ66i.out]
## The scan for a nameable pickup found none (two passes, then the crops)

A detector pass over all 72 frames with the weapon band excluded returned 473 candidates; the
largest were 126 x 49, 53 x 103, 83 x 114, 65 x 120. Naming the four most plausible in one
sheet, in a single pass:

> A (f_0020): **door**.  B (f_0031): **wall**.  C (f_0011): **door**.  D (f_0026): **screen**.

None is a pickup -- the detector is finding architecture. That is the honest result of the scan:
on this capture, the largest saturated blobs in the floor band are doors and wall panels.

**Then the two candidates that had been used, at 6x with no resampling**
(`out/579_pickup_candidates.png`):

- **A, f_0020, 96 x 58 px, floor cue 4.65 m / 0.563 m:** a broad orange mass with a dark band
  across its top. At this magnification it does not read as an object on the floor. The most
  consistent description of those pixels is a **guard's body**, not a pickup.
- **B, f_0001, 48 x 22 px, floor cue 23.6 m (unreliable):** a teal smudge with a dark speck.

So the three names that crop produced -- *ammo*, *chalice*, *health item* -- are what a model
says when asked to name an unresolvable patch. And the ``ammo'' name that started this thread was
attached to a region that may be the guard's own body. That is a worse finding than an ambiguous
identity: **the world's item is grounded on a region that is not demonstrably a pickup at all.**

## What this closes and what it opens

Closed: the question "which frame holds a nameable pickup" is answered -- **none of the 72**, at
the resolution they carry. Four candidate scans, two naming passes, and a magnified look all say
the same thing.

Open, and requiring footage I do not have: a frame where a pickup is unmistakable. With it the
chain that already works (crop -> page -> billboard -> measured support -> silhouette -> taken)
gives an object the model can name from its own pixels.

Artifact for the owner: `out/579_pickup_candidates.png`, both candidates at 6x with their
measurements, so the next frame can be compared like for like.

Suites unchanged: 301 field, 83 play, 19 + 5 CLI.

[showing lines 49-1054 of 1054; full output saved to /home/jdunlap/.local/share/opencode/shell/eb8f48970ac54aeaafc1a3c4308425c029e39bd0/sh_223de7617001Ap26EPfXEA268l.out]
## Content the model named missing, added without new footage (measured)

The VLM's own list was: weapons visible, an inventory HUD, more than one enemy, doors or
secrets. Two of those are now in, and both were checked by the model reading the frame back:

**A second enemy.** A second creature seed at 6.5 m with a 1.6 m lateral offset, same measured
support law, same dressed body. `out/580_wolf3d_two_guards.mp4`.

**An inventory slot.** The status bar carried `NONE` where a carried thing should be; it now
carries a count. The model read the bar back verbatim:

> **HP 3/3   ENEMY 3/3   AMMO 0   ITEMS 0   NONE   FREE   1.9m**

and counted the room independently:

> (2) **Two humanoid enemies are visible** -- one large, central figure, and a smaller one to the
> right.

So the HUD is legible to the instrument that judges the frame, and the enemy count is a fact the
model can see rather than one the engine asserts.

**Not done: the door relation.** The generated world has doorway *openings* (four portals, brick
framed) but no door leaf to open, so a `Door` interactable has nothing to act on. That is a
generator relation, not a HUD or a count, and it is the next content item.

**Also not done, and not claimed:** the qualified level-feel read on this build was cut off by
the model before its first line, so the standing `Yes` remains the one on `out/578`. I am not
treating a truncated answer as a confirmation.

Suites: 83 play, 19 + 5 CLI.

[showing lines 31-1038 of 1038; full output saved to /home/jdunlap/.local/share/opencode/shell/eb8f48970ac54aeaafc1a3c4308425c029e39bd0/sh_223dffba4001muleSloNhD5d1p.out]
## Level feel on the current build: a clean Yes

`out/580` (two enemies, ITEMS slot) read with the qualified wording and a one-line answer, so it
cannot be truncated:

> "Ignoring pixel art versus modern shading: does this read as a Wolfenstein 3D style level?"
> -- **Yes**.

That replaces the cut-off read from the previous turn. The plain wording still says No; the
qualified one is the question this project asks, and it is now answered on the build that has the
content additions.

## The door: there is no doorway to put it in (measured, and a correction)

The ledger has said "4 portals, brick-framed doorways" since the seed verification. Scanning the
generated room's wall geometry for gaps:

```
21 wall planes, panels grouped by plane
gaps between 0.5 and 2.0 m:  0
the only gap found: 17.59 m  (the room's open side)
```

So the "brick-framed doorways" are **the page and form pattern on a continuous wall**, not
openings. Anything that looked like a doorway in a render is painted, not cut. The ledger's
"4 portals" was wrong, and that is worth correcting explicitly because a door was about to be
placed in a hole that does not exist.

A door therefore cannot be attached to an aperture. It requires the generator to **cut** one:
split a wall panel into two panels around a 1.0-1.2 m opening, register that opening as a
boundary relation, and put the leaf in it. That is a generator feature -- one split, one
relation, one leaf -- and it is the honest next step rather than a free-standing door dropped in
the middle of a wall to satisfy a checklist.

Suites: 83 play, 19 + 5 CLI.

[showing lines 35-1045 of 1045; full output saved to /home/jdunlap/.local/share/opencode/shell/eb8f48970ac54aeaafc1a3c4308425c029e39bd0/sh_223e39b90001qFpJXqaBVKapp7.out]
## The aperture is cut, and the door opens (measured)

The world had no opening to put a door in, so the generator now **cuts** one: the wall nearest
the observer that is wide enough is split into two jambs around a 1.2 m gap, and the opening is
registered as a door relation.

```
aperture: 1.2 m cut into a 4.7 m wall at [2.36, 0.0, -7.65]
doors: [{position, span 1.2, axis 2, provenance "inferred: aperture cut into the nearest wall"}]
```

The session reads that relation (`load_doors`) and gets a leaf:

```
interactable 0 Pickup at [-1.97, 0.0, 0.70] radius 1.20
bot interaction 1/2 at frame 57     (the pickup)
bot interaction 2/2 at frame 196    (the door)
```

`out/581_wolf3d_door.mp4` shows the leaf closed, then lifted clear of the sill as the body
passes -- the door is a boundary the field can pass through, not a picture on a wall.

**One defect found by the HUD, and fixed:** the door incremented `ITEMS` (it read 2 after a
pickup and a door). What a body carries is what it *took*: the slot now counts active pickups
only, and reads `ITEMS 1` with the door opened.

**Qualified level-feel read on this build, one line so it cannot truncate:**

> "Ignoring pixel art versus modern shading: does this read as a Wolfenstein 3D style level?"
> -- **Yes**.

## What the door is not

The leaf's colour is the style's default door red and reads very bright under the lamp. It is a
relation that works, not yet an observed appearance: there is no door in the footage to take a
colour from, so it stays labelled as an inference.

Suites: 83 play, 19 + 5 CLI.

[showing lines 37-1051 of 1051; full output saved to /home/jdunlap/.local/share/opencode/shell/eb8f48970ac54aeaafc1a3c4308425c029e39bd0/sh_223e49601001gT5ogwyg5xW2L2.out]
## The hand-off is now one command (built, tested)

The item cannot be named from this footage, so the next input is the owner's. To make that
input cheap, the whole chain behind it is a script:

```
python3 scripts/pickup_from_box.py --frame FRAME.png --box x0,y0,x1,y1
```

It runs the floor cue on the box, cuts the silhouette from the crop, writes the body record and
prints what it measured before anything is rendered. Two runs, same frame, boxes of different
size:

```
--box 433,372,528,429   support 4.65 m, 0.563 m tall   sprite 95x57 px, 27.0% opaque
--box 450,380,512,420   support 4.93 m, 0.418 m tall   sprite 62x40 px, 51.1% opaque
```

So the box alone decides the support and the sprite, and both are reported back for checking. A
hand-marked box on any registered frame -- or a frame with the pickup drawn on it -- is all that
is needed.

## Blocked, and asking

The item's identity is the one element the footage cannot supply. The scan is recorded: 72 frames,
21 wall planes, no nameable pickup among the largest floor-band candidates (door, wall, door,
screen), and the region used for the item most consistent with a guard's body.

**What I need:** one frame where a pickup is unmistakable -- close to the camera, on open floor,
not against a busy wall -- or the same box on a frame you know holds one. With either, the item is
placed, silhouetted, measured, taken and named in one pass.

Suites: 83 play, 19 + 5 CLI.

[showing lines 23-1050 of 1050; full output saved to /home/jdunlap/.local/share/opencode/shell/eb8f48970ac54aeaafc1a3c4308425c029e39bd0/sh_223e7677b00125xyGCCPzcMiPm.out]
## Two footage-free levers tested, both closed with a number

**The display curve.** The residual was 1.11x dark at a contrast gap of 0.119, and the gap grows
with gain because the top end clips. Two shoulder shapes were built and measured in encoded
space, where a gain is contrast-preserving by construction:

| shape | gain | mean | contrast gap |
| --- | --- | --- | --- |
| clip (shipped) | 2.45 | 0.137 | **0.113** |
| exponential lift | 2.45 | 0.160 | 0.187 |
| cubic roll-off | 2.60 | 0.143 | 0.136 |
| cubic roll-off | 3.40 | 0.183 | 0.157 |

Both shoulders are **worse than the hard clip**. Compressing the top end removes exactly the
spread the contrast ratio measures, so a curve cannot buy brightness here: the render's own
dynamic range is narrower than the source's at the same mean, which is a lighting-distribution
fact, not a tone-curve one. Reverted to the clip; measured after the revert: mean 0.137
(1.10x), contrast gap 0.113, gate PASS.

**Pages, forced on.** With the coverage gate opened and the atlas enabled:

```
mean 0.586   (0.26x the source -- 3.9x too bright)
chroma_r 0.175   chroma_b 0.206   coherence 0.152   distance 0.7085
```

Pages are not a tiling problem either: a page carries the **radiance** it saw, and the renderer
then lights it as a **reflectance**. That is the same confusion that tinted the floor cyan from
observed points, at four times the magnitude. Tiling can repeat a patch at its own scale; it
cannot divide out the light already baked into it.

So the page lever is closed until the radiance/reflectance split is handled -- and that is a
material law, not a scale.

Suites: 83 play, 19 + 5 CLI.

[showing lines 31-1065 of 1065; full output saved to /home/jdunlap/.local/share/opencode/shell/eb8f48970ac54aeaafc1a3c4308425c029e39bd0/sh_223ee06fe001fxvFMQhl9RSsMi.out]
## Level polish: the aperture now opens into the level (verified)

The door had been cut into the room's *boundary*, so opening it revealed nothing. Two changes,
both measured on a still aimed at the aperture from 4.2 m:

1. **An aperture belongs in an interior wall.** The selection now rejects any panel within 0.5 m
   of the generated room's own bounds -- and reads those bounds from the *generated* room, not
   the seed's box, which is a different box and was why the first attempt still chose the
   boundary.
2. **A leaf is a slab, not a row of capsules.** Nine capsules merge into a rounded lozenge that
   reads as a red pill; the leaf is now a panel the frame loop places in the aperture, lifting
   clear when the door is opened.

```
aperture: 1.2 m cut into a 5.2 m interior wall at [9.37, 0.0, 0.0]
```

`out/583_wolf3d_doorway.png` is that aperture from 4.2 m: a 1.2 m opening in the brick wall with
a **corridor and a second brick wall beyond it**. The level now has two spaces joined by a
doorway, which is what a Wolfenstein level is made of, and it is the first geometry in this work
that is a *passage* rather than a decorated box.

**Not yet right:** the leaf's colour is the style default (dark red), and at 13 m in the lamp
light it does not read as a door. That is the next polish -- and it is a colour with no
observation behind it, so it will be labelled an inference either way.

Suites: 83 play, 19 + 5 CLI.

[showing lines 31-1064 of 1064; full output saved to /home/jdunlap/.local/share/opencode/shell/eb8f48970ac54aeaafc1a3c4308425c029e39bd0/sh_223f365c7001FD4kvpT6c7Llrx.out]
## Polish: the light's hue belongs to the surface, not to the light (measured)

The floor was **nine times too saturated**: source `[0.425, 0.418, 0.427]` at 0.07, render
`[0.325, 0.753, 0.862]` at 0.62. Two causes, both the same error at different scales.

**1. The illuminant estimate was the walls' hue.** `rheo_ingest::illuminant::chroma` reads a
tint from the frame; in this room that is the walls' blue, so every neutral surface was tinted
twice. The footage refutes a tinted light on its own evidence: its floor is neutral while its
walls are deep blue, so the surfaces differ and the light is not what makes them differ. The
light is now neutral, labelled `inferred-from-field`.

**2. A grazing face took its colour from a lit point cloud.** The floor's points were lit by the
room and were being used as its albedo. Walls, seen face on, still take theirs; horizontal faces
keep the fitted albedo.

**The display gain is a calibration, not a constant:** neutralising the light raised the render's
mean, so the gain fell from 2.45 to **2.01** (`source mean / render mean`, measured on the same
corpus).

| | before | after |
| --- | --- | --- |
| mean | 0.137 (1.10x dark) | **0.153 (0.99x)** |
| contrast gap | 0.113 | **0.071** |
| distance | 0.373 | 0.447 |
| gate | PASS | **PASS**, all gaps under 0.12 |

`out/587_wolf3d_polish.png` and `out/588_wolf3d_polish_walk.mp4` are the build. The walls now
read as lit blue brick with their courses visible; the level's absolute brightness is exact.

**Still wrong, and named:** the floor remains blue `[0.233, 0.349, 0.556]` because its *albedo*
comes from the generator's fitted palette, which is fitted from a room whose walls are blue. That
is a material-fit question, not a light one, and it is the next polish.

Suites: 83 play, 19 + 5 CLI.

[showing lines 43-1070 of 1070; full output saved to /home/jdunlap/.local/share/opencode/shell/eb8f48970ac54aeaafc1a3c4308425c029e39bd0/sh_223f6bbf0001xbpgXyfjUDtUM0.out]
## A surface class carries its own hue (measured, and the gate disagrees)

The floor was blue because it inherited the walls' colour twice: first from the illuminant
estimate, then from the generator's fitted palette. The second is the one fixed here.

**The measurement that decides it:** the source's floor *regions* are `[0.425, 0.418, 0.427]` -- a
neutral grey at 0.07 saturation -- while its walls are deep blue. A floor seen at a grazing angle
gives its colour to the light, not to the material, so the class keeps its **fitted level** and
takes the **neutral hue its own regions show**.

```
floor before   [0.325, 0.753, 0.862]  saturation 0.62
floor after    [0.565, 0.570, 0.573]  saturation 0.06   (source 0.425, 0.418, 0.427 at 0.07)
```

Close to the source in hue, brighter in level by the class's own measured ratio (0.62), and the
display gain recalibrated to 2.33 so the scene mean stays exact.

| | blue floor | neutral floor |
| --- | --- | --- |
| mean | 0.152 | **0.152** |
| contrast gap | 0.071 | 0.123 |
| chroma_b gap | **0.093** | 0.136 |
| coherence gap | 0.062 | **0.047** |
| distance | **0.447** | 0.577 |

**The gate prefers the wrong floor, and the reason is legible.** `chroma_b` is an aggregate ratio:
the source's blue share is high because its *walls* are blue, so a blue floor moves the aggregate
toward the source while being locally wrong. Measured as a surface instead: the neutral floor is
**twice as close** to the source's floor (sum of channel differences 0.44 against 0.87).

The local measurement is kept. This is the same failure signature the ledger records three times --
an aggregate metric rewarding a local defect -- and the reason the VLM is the judge of appearance
rather than the distance.

`out/589_wolf3d_floor_neutral.png` and `out/590_wolf3d_neutral_floor_walk.mp4` are the build: a
neutral grey floor, blue brick walls with courses, a dark ceiling, a doorway.

Suites: 83 play, 19 + 5 CLI.

[showing lines 39-1069 of 1069; full output saved to /home/jdunlap/.local/share/opencode/shell/eb8f48970ac54aeaafc1a3c4308425c029e39bd0/sh_223f82c97001ywePbEnLwEQRie.out]
## Polish, measured: the floor has no pattern, and the guard's phase is blocked on a spec

**The floor.** Autocorrelation over the source's floor regions, both frames:

| region | horizontal peak | vertical peak |
| --- | --- | --- |
| f_0001 floor | 62 px at **0.154** | 46 px at 0.004 |
| f_0020 floor | 42 px at 0.176 | 52 px at 0.236 |

Nothing above 0.24. The source floor is a **plain neutral surface with a gradient**, not a tiled
one: what reads as texture there is shading, not a pattern. So adding a plate or tile form would
be inventing detail the footage does not carry -- the same error as a form scale the measurement
does not support. The floor stays plain, and its remaining work is ambient shading, not geometry.

**The guard.** He stands still because the session passes `phase = 0` to `enemy_body`, and that is
a structural block, not a missing call: the body's `CreatureSpec` -- the unfolded plan and the
observed palette -- is computed inside `parse_scene` and dies there. `BodyTrack` carries the
capsule index, height, floor flag and track, but not the spec, so nothing downstream can rebuild
the pose with a phase.

The minimal clean fix, recorded rather than half-built: the spec belongs on `BodyTrack`, and the
frame loop then replaces the static body's capsules with a phase-posed rebuild. Rebuilding from
`style.creature` instead would compile, but it would dress the guard in the default palette and
throw away the observed one -- a regression that looks like progress.

## The build, read again

`out/589_wolf3d_floor_neutral.png` -- neutral grey floor, blue brick walls with courses, dark
ceiling, doorway:

> "Ignoring pixel art versus modern shading: does this read as a Wolfenstein 3D style level?"
> -- **Yes**.

Suites: 83 play, 19 + 5 CLI.

[showing lines 50-1067 of 1067; full output saved to /home/jdunlap/.local/share/opencode/shell/eb8f48970ac54aeaafc1a3c4308425c029e39bd0/sh_22414942b001CDNUANa4yG01C7.out]
## The enemy, measured: the observation is the weapon, and the eye is not the field

The guard read as "blocky, obviously made from shades". Chasing that produced four
measurements and two fixes, and it ends on an engine defect rather than a data one.

**The actor's observed crop is the player's weapon.** Unpacking `scene.bin` and
viewing the crop: a grey pistol held in an orange hand, with wall behind. Its
palette (brown hand) and its mask (a piece of the pistol) are the "observed
silhouette" both guards wear. So the guard's form is a labelled prior and its
2.53 m height is the floor cue of that crop.

**A silhouette's aspect is its figure's, not its crop's.** The mask is a 48x48
square crop; measuring it as a square body made every candidate fat and every
score meaningless. After trimming to the observed bounds and passing
`aspect = h/w`:

| hypothesis | IoU before | IoU after |
| --- | --- | --- |
| HumanoidParametric | 0.225 | **0.496** |

**One view cannot choose topology.** With the aspect fixed the solver ranks:
FractalHolon 0.868 (IoU 0.805, edge 0.970), MedialUnfold 0.827, Humanoid 0.628,
Sculpted 0.601, Orb 0.531. Rendered, the FractalHolon is a column with floating
spheres: a smooth column matches a 48-px blob's *edges* very well. The aggregate
score is the same failure the floor's `chroma_b` and the item's box were. So the
form is now **composed, not chosen**:

- anatomy is inference (the humanoid, labelled), because one view cannot see
  depth, the far limbs, or what stands behind;
- proportions are observation: `fit_to_silhouette` bands the mask by height,
  measures the observed half-width per band, and scales the plan's radii and
  lateral offsets by that ratio, clamped to 0.75-1.35, two passes, and bands with
  no observed pixels keep the plan. Tests: narrowing is applied and clamped; an
  empty mask leaves the plan untouched.

On this crop the ratios land inside the clamp, so the guard barely moves: the
observation adds nothing it can support.

**Fixed alongside:** a tracked actor was placed twice (the screen-projected unfold
*and* its track), and the unfolded body drew over the figure as a faceted mass;
now one support, one placement. The guard build also leaked the default demon
values (spikes 0.5, horn 0.10, jaw 1.0) because only three fields were set; it now
uses `HumanoidBuild::guard()`. The helmet is the uniform's material (it was
`Dark`, which made a grey body wear a brown pointed cap) and a cranium is widest
mid-skull, not at the crown. Eyes emit only their measured excess over the face
(was `score > 0.45 -> 2.6`), so a guard's eyes no longer blaze white.

**Open, and the reason the enemy still reads as blocks.** The visible capsule
surface's material is *not* the traced hit's material. Probes that set the traced
colour red (field path, `trace_holon_field`) and green (rigid path,
`implicit_capsule_hit`) changed nothing on screen; setting the actor's palette
magenta changed the whole figure, and shifting the capsules 50 m removed it. A
sentinel proves cargo embeds the edited WGSL (the string is in the binary, with or
without touching the crate), so the probes ran and were overridden. The engine's
one-field `smin` surface is therefore not what the eye sees: some other route
re-derives the visible surface (material/deferred). Until the visible pass shades
the field hit itself -- one surface, one hit -- the field's softness cannot reach
the screen, and the enemy will keep reading as shaded blocks. Reproduce: put
`hit.color = vec3(1.0, 0.0, 0.0)` in `trace_holon_field`; the guard does not turn
red.

Artifacts: `out/591_wolf3d_guard_forms.png`, `out/592_wolf3d_guard_field.mp4`.

Suites: 85 play (2 new), 19 + 5 CLI.
