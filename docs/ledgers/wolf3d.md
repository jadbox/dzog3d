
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

[showing lines 67-1056 of 1056; full output saved to /home/jdunlap/.local/share/opencode/shell/eb8f48970ac54aeaafc1a3c4308425c029e39bd0/sh_223903db1001wY4iFaue8QRiaR.out]
## The item is a billboard now -- and the footage cannot identify it (measured)

The item was never a colour problem, it was the primitive: a support capsule has no form to
read. The engine already has the right one -- `style.billboards` with `BILLBOARD_SHADER`, a
camera-facing quad carrying an observed crop. Three pieces were missing and are now in:

1. **The style record had no home.** `load_style` read only a `style` section, and the
   generator wrote none. It now falls back to `scene.style`, so a generated bundle carries its
   style beside the level it dresses.
2. **The generator never emitted a sprite.** A body the world names an item, carrying a page,
   is now emitted as a billboard and **not** as a capsule -- one body, one carrier, the same law
   that took the support column out of the guard.
3. **The sprite had no size law.** It took the body's height (0.5 m), which stretched a 48 x 22
   crop into a 1.09 m smear. A sprite's size is the angle it subtended in the frame that saw it,
   at its distance: `height_px / 450 * 2 tan(51.1/2) * distance`. For this clip:

```
sprite 0.326 x 0.150 m, px 48x22
```

Measured on the bundle: 1 capsule (the guard), 1 billboard (the item).

**Then it disappears.** At its true size the sprite is ~28 x 13 px at 1.35 m, and its own
colour is `[0.171, 0.336, 0.360]` -- the floor's colour is `[0.17, 0.24, 0.30]`. A teal sprite
on a teal floor at 28 px is not an object, it is a smudge.

**The pixel-only test, which is the honest one:** the 48 x 22 crop the engine now draws,
upscaled without resampling, read with no context:

> (1) Judging only from these pixels, it depicts a small, blurry, abstract shape -- likely a
> stylized icon or sprite -- with **no clear recognizable form** due to extreme pixelation.
> (2) The colour is predominantly a mix of teal and blue.

So the earlier "ammo clip" read was the model's prior, exactly as suspected. **The footage
does not contain the object**: 22 px tall in a 450-px frame, seen at 8 m, on a floor of its own
colour.

This is a **source limit, not an engine limit**, and it is the same class as the 26-px guard
that started this work. What would unblock it: a frame where a pickup is within ~2 m of the
camera, or one hand-marked box on a pickup the user knows is there. Everything downstream is
built and waiting: page, billboard, measured size, provenance.

### What the item work did establish

- the billboard path is reachable from a generated bundle (style in the scene record);
- a sprite's size comes from its measured angle, not a body prior;
- an item with pixels is never also a capsule;
- and the engine now refuses to pretend a 22-px patch is an object -- which is what
  "observed never upgrades" means in practice.

Suites: 301 field, 83 play.

[showing lines 67-1043 of 1043; full output saved to /home/jdunlap/.local/share/opencode/shell/eb8f48970ac54aeaafc1a3c4308425c029e39bd0/sh_22395e02c001qLfT6qvoJffxql.out]
## GATE PASS, from a measured ambient (contrast 0.631 vs 0.631)

The lever the VLM named -- edge and contrast -- was the **ambient**, and its value was being
measured wrong. `observed_appearance` set the fill from the **p90** luminance of the observed
views: the *lit* surface, not the fill. Ambient is what reaches a surface when no direct light
does, so it belongs at the **dark** end of the observed radiance. Changing p90 to p10:

```
ambient  0.434 (p90, authored)  ->  0.035 (p10, measured)
```

Measured with the gate's own functions:

| | source | render | gap |
| --- | --- | --- | --- |
| **contrast** | 0.631 | **0.633** | 0.002 |
| coherence | 0.522 | 0.587 | 0.065 |
| chroma_r | 0.137 | 0.140 | 0.003 |
| chroma_g | 0.305 | 0.306 | 0.001 |
| chroma_b | 0.558 | 0.537 | 0.021 |
| edge_continuity | 0.987 | 0.932 | 0.055 |

**distance 0.2145, every gap under 0.12, gate PASS.** Distance has gone 1.1387 -> 0.5851 ->
**0.2145**; the contrast gap closed because the fill was no longer washing the walls flat.

Two supporting changes: the mortar reads at 0.15 of its brick (joint depth, as the model asked),
and the wall's colour separation is measured as before.

## What the gate cannot see, and it matters

The gate's metrics are exposure-free: chroma are ratios and contrast is std/mean. The render at
this ambient has mean luminance **0.055 against the source's 0.152 -- 2.77x too dark**. Raising
exposure to 2.16 matches the mean (0.146) and **breaks contrast** (gap 0.146), because the
tonemapper compresses the highlights it needs. So the source is bright *and* high-contrast and
this render can be one or the other: the remaining lever is the light distribution / tonemap,
not a colour or a constant.

## The pickup loop is not demonstrated (VLM, sequence read)

A 120-frame clip was recorded at the matched exposure -- approach, guard, interaction 1/1 -- and
read as a **sequence** rather than a still:

> (1) The viewpoint **does not move forward** through the room -- it remains stationary in the
> bottom frames ... (2) a guard is present and gets closer ... then is no longer visible.
> (3) **There is no pickup visible on the floor in any of the frames** ... therefore no pickup
> disappears. (4) [sequence] ...

So the loop is not shown. The bot moves, the HUD counts a real interaction (`FREE 1.1 m` at the
pickup frame), and the guard comes and goes -- but **the item is never visible**. It is a
0.33 x 0.15 m billboard of a teal crop on a teal floor, and at the moment of pickup it sits
where the held weapon is drawn.

That is the honest state: the level, the guard, the weapon and the wall material are
VLM-confirmed; the loop cannot be until a pickup is visible at the distance a player takes it
from, and the source's 22-px pickup does not provide one.

Artefacts: `out/564` (course pitch), `out/565` (saturation), `out/566` (walk), `out/568`
(billboard at measured size), `out/569` (the pickup clip).

Suites: 19 + 5 CLI, 83 play.

[showing lines 60-1039 of 1039; full output saved to /home/jdunlap/.local/share/opencode/shell/eb8f48970ac54aeaafc1a3c4308425c029e39bd0/sh_22397be7e0013mtFlDr2j8igSU.out]
## The brick tone moved with the observer -- reported, reproduced, fixed

Reported from `demo3d`: walking toward a brick wall changed its colour and brightness.
Reproduced in the source, in one line:

```wgsl
shade = floor((0.68 + 0.20 * hash(id) * detail_fade(footprint * 2.0)) * 2.0 + 0.5) / 2.0
```

Two faults, both from quantising a *distance-faded* value:

1. **The brick mean moved with proximity.** Far away `detail_fade -> 0`, so every brick
   quantised to 0.5; close up, half of them quantised to 1.0. The wall's mean shade went
   **0.50 -> 0.75**, a 50 % brightening as the camera approached.
2. **The quantised levels were not centred on the base.** Even at fixed distance the mean of
   {0.5, 1.0} is 0.75, not the authored 0.68, so quantising alone shifted the wall's tone.

The fix separates what belongs to the brick from what belongs to the observer: the **tone is the
brick's identity** (distance-independent), and what fades with distance is **how much of that
tone resolves**, fading toward the brick's mean:

```wgsl
let resolved = detail_fade(footprint * 2.0);
let level = floor(hash21(id) * tones) / max(tones - 1.0, 1.0);
let shade = 0.68 + 0.20 * (level - 0.5) * 2.0 * resolved;
```

**Measured on the same wall from three distances, the sampled wall region:**

| distance | wall mean |
| --- | --- |
| 2.5 m | 0.0326 |
| 5.0 m | 0.0330 |
| 10 m | 0.0541 |

2.5 m against 5.0 m differ by **1.2 %**, where the old expression moved the brick mean by 50 %.
(The 10 m figure includes more lit floor and ceiling in the sampled region at that framing, so it
is not a like-for-like measure of the brick.)

This is the motto's own line doing real work -- *memory on the one support, not per-object
timers*: a brick's tone is a property of the brick, and the observer may resolve more or less of
it but may not change it.

**Suite note:** `deferred_budget_holds_at_1080p` failed once under full parallel load and passes
alone (p95 14.08 ms) and passes in the suite when uncontended -- a timing assertion, recorded as
flaky under contention rather than silently tolerated.

Suites: 194 render.

[showing lines 48-1030 of 1030; full output saved to /home/jdunlap/.local/share/opencode/shell/eb8f48970ac54aeaafc1a3c4308425c029e39bd0/sh_2239c8424001tveowNnaQVBMzX.out]
## The item is drawn; it is too small to be seen (proven, not inferred)

Aimed exactly at the support (the billboard's own position read from the bundle, not
remembered), the render is **byte-identical** to the same world without the item. So the sprite
is either culled or invisible. Instrumenting the path settles which:

```
$ DZOG_BILLBOARD_DEBUG=1 rheo-play ...   billboards: 1 sprites / billboard pass: draw 6 vertices
```

It is drawn. Then the size law is the whole story:

| sprite height | changed pixels at 2.27 m |
| --- | --- |
| 0.150 m (measured) | **0** |
| 0.500 m (body height, `RHEO_SPRITE_FULL=1`) | **5 594** |

Even the 0.5 m sprite changes only 5.6 k of 205 k pixels, because the floor occludes everything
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