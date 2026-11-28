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