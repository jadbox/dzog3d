# GI colour bleeding: a diagonal form field

**Date:** 2026-11-18. **Scope:** the GI transfer operator in `room.wgsl` and
`gi_cascade.wgsl`, `build_gi_albedo`, `one_bounce_gi_reference`, and the
`combined_gate` comparison. **Status:** design decision, then a measured
consumer. Not a whitepaper claim until the fixture passes.

## Context

The runtime transport is

```text
L_{n+1}(x) = L_0(x) + A(x) * G(L_n)(x)
```

in `gi_cascade.wgsl` (`gi_cascade`, `gi_cascade_sparse`) and the field variant
in `room.wgsl` (`field_gi_cascade`). `L` is RGB. `G` is a normalized 3×3×3
gather (`0.55 * center + 0.45 * mean(neighbours)`), restricted to support
cells. `A` is a **scalar**: `textureLoad(albedo_tex, id, 0).r`, an `R8Unorm`
volume (`gi_albedo_tex`, `gi_tex_dims`). The chart local cascade uses
`chart.medium2.y` (also scalar).

Three facts sit next to each other:

1. **The CPU reference is already chromatic.** `one_bounce_gi_reference`
   gathers the observed BVH and does `sum[axis] += triangle.albedo[axis] *
   hit[axis]`. It multiplies the *hit surface's* albedo per channel.
2. **The runtime is not.** A single scalar scales all three channels
   identically, so a red wall and a grey wall differ only in brightness.
3. **The comparison cannot see it.** `combined_gate` reduces both fields to
   luma before computing mean/max. The gate that certifies the GI operator is
   blind to exactly the relation the operator drops.

Observed per-cell albedo is a single number (0.156 area-weighted) and
`FieldChart.gi_albedo` is `f32` while `FieldChart.medium_albedo` is already
`[f32;3]`. The record is inconsistent before colour bleeding is even raised.

The direct field `L_0` is RGB (`light.color.rgb`), so direct GI already carries
the light's spectrum. Only the *bounce gain* is grey.

Measured scene frames (2026-11-18, `fast`, 1080p): `demo3d --outdoor`
p95 15.64–18.40 ms (noise band), `--bench` 26.47 ms, `combined_gate` caustic
mean 0.3398. The GI albedo volume is 64×32×64 = 131,072 bytes as R8;
4 channels would be 524,288 bytes.

## Topics to discuss

1. Is diffuse transport a **diagonal** operator in RGB (per-channel albedo),
   or does colour bleeding require a channel-mixing 3×3 relation?
2. Is a per-cell volumetric `A(x)` the right carrier for the chromatic form,
   or does bleeding require a normal-aware surface gather in the coarse
   stratum?
3. Where does the chromatic albedo come from for observed geometry: the
   material mean colour, the texture mean, or the boundary's area-weighted
   form?
4. What must the fixture measure so luma cannot hide the absence again?
5. Does the coarse diffusion's isotropy already invalidate the claim, and if
   so is that a gate failure or a declared error bound?

## The conversation

**Carmack.** Start with the operator, not the adjective. The CPU reference
already implements `sum[axis] += albedo[axis] * hit[axis]`; the GPU implements
`albedo * gather` with one scalar. That is a runtime/reference mismatch, not a
feature request. The cheapest correct change is to make `A` three floats:
`A(x).rgb * G(L)`, `gi_albedo_tex` `R8Unorm → Rgba8Unorm` (512 KB), three
multiplies per cell per pass, no new dispatch, no new pass. The pass count must
use the *maximum* channel, or the energy bound is wrong for the red channel.
Prediction: p95 moves less than the noise band; measure it, don't argue it.

**Hiley.** The albedo is a *form*, not a magnitude. A scalar `A` collapses the
boundary's spectral relation into brightness; the channel ratios are the form
that organizes where the energy goes, while the overall level is magnitude. So
yes, per channel. But do not reach for a 3×3 matrix: a diagonal operator is the
correct relation for a boundary that reflects each component into itself.
Channel mixing would be fluorescence or a coloured filter, a different process
with different evidence. The wall and the floor are not two objects exchanging
a number; they are two explicate patterns of one transport, and the chromatic
form is the minimal representation of the boundary relation in the colour
bundle. One caution: the 3×3×3 blur is the *coarse unfolding* of that relation,
not the relation itself. Do not mistake a diffusion for a boundary integral.

**Carmack.** Then let us be precise about what the blur can and cannot do. The
one-bounce reference is directional: it samples the hemisphere and weights by
the hit surface. A 3×3 blur is isotropic; it will tint the whole neighbourhood,
not preferentially the floor beside the wall. Claim: the *ratio* test can pass
while the *distribution* test fails. Cost of the fix: a support-normal-weighted
gather needs normals and albedo in the GI volume and a new kernel — roughly two
days and a wider volume. I will not pay that before the coarse operator fails.
Declare the distribution error in the fixture. If it is inside the bound, the
blur is the coarse stratum and the chart correction owns the geometry.

**Hiley.** Agreed, with one condition: the chromatic form must compose by the
same partition of unity as the scalar did. If `A(x)` is RGB for the charts but
the observed scene falls back to a grey constant, the colour is a second field
with its own seams. The per-cell form should be the area-weighted boundary
albedo of the observed materials, composed with the chart regions by the same
weights — one field, one composition. And note the record's own inconsistency:
the chart medium albedo is already RGB; the surface GI albedo should be too.
That is not a new capability, it is finishing the relation.

**Carmack.** The gate is the other half. Luma comparison is why this lived: the
operator can lose the entire chromatic relation and the number does not move.
The fixture must measure per-channel, and it needs a negative control. Proposal:
one red wall, one white floor, one neutral light, one grey control room with the
same geometry. Report the floor's `R/G` near the wall and far from it; require a
directional shift against the grey control, and require the CPU one-bounce
reference to match per channel inside the existing declared error. Then rebuild
with a scalar `A` on purpose; that build must *fail* the ratio. A gate that a
scalar build passes is not testing colour. Also keep the pass count derived
from `max(A)` so the energy bound is still honest.

**Hiley.** One more whole: do not let the fixture become a red-wall special
case. The same relation must hold for a warm sky on stone, a green forest
canopy, a sodium lamp on a corridor. The parameters are the boundary form, not
a scene name. And keep the display gain separate: `GI_DISPLAY_GAIN` scales
magnitude, never the channel ratio; otherwise the "bleeding" is presentation.

## Critique

Where each voice is right:

- Carmack is right that this is a reference/runtime mismatch and that the
  minimal fix is a vector `A(x)` in the existing operator. The cost estimate is
  credible: one texture format change and three multiplies, no new dispatch.
- Hiley is right that the operator should be diagonal, and that the coarse blur
  is an unfolding, not the boundary integral. He is also right that the
  composition law must be the same for the form as for the scalar.

Where each is incomplete:

- **Neither names the encoding risk.** `L` is `rgba8` with a scale; multiplying
  a dim indirect term by a dim albedo and quantizing to 8 bits can lose the
  ratio in dark cells. The fixture must include a dark receiver, not only a
  bright one, or the gate will pass where humans see banding.
- **Neither names the observed-albedo source.** `triangle.albedo` is the
  material's mean colour; a textured material's *mean* is not its dominant
  colour. The first version should use the material mean (already the observed
  base fallback) and record the texture-mean refinement as a follow-up, not
  silently average the atlas.
- **Carmack's "two days" for a normal-aware gather is optimistic** given this
  project's record with multi-file changes; cost it as a separate ladder item
  if the distribution gate fails.
- **Hiley's groupoid framing is not load-bearing here.** The diagonal operator
  is justified by Lambertian reflection, not by Clifford algebra. Say the
  simple reason.

## What changes

1. **One chromatic form field.** `FieldChart.gi_albedo: [f32; 3]`;
   `build_gi_albedo` writes `Rgba8Unorm`; the observed fallback is the
   area-weighted per-channel material albedo of the boundary triangles, not a
   grey constant. Charts compose with the existing partition of unity.
2. **One diagonal operator.** `gi_cascade.wgsl` (dense and sparse) and
   `room.wgsl` `field_gi_cascade` use `A.rgb * gather`. No 3×3 matrix, no new
   pass. The pass count uses `max(A.r, A.g, A.b)`.
3. **Per-channel reference.** `one_bounce_gi_reference` already is; the gate
   compares per channel, with luma kept only as a secondary summary.
4. **A falsifying fixture** `gi_color_bleed` (red wall, white floor, grey
   control, neutral light, dark receiver), scalar-build negative control.
5. **Measure** p95 and the albedo volume memory on `combined_film` and
   `demo3d --outdoor` before/after; record the values.

Deferred, explicitly: a support-normal-weighted gather in the coarse GI, and a
texture-mean albedo. Both have a measured trigger, not a taste trigger.

## The falsifier

In `gi_color_bleed`, with a red wall (`albedo [0.8, 0.05, 0.05]`) beside a
white floor (`[0.8, 0.8, 0.8]`) under a neutral light, the floor's `R/G`
within one cell of the wall must exceed the grey control room's `R/G` by a
declared margin, the far-floor `R/G` must return toward the control, and the
per-channel one-bounce CPU reference must agree inside the existing GI error
bound. Rebuilding the same fixture with the old scalar `A` must fail the ratio.
If the scalar build passes, the test is measuring luminance, not colour.

## Executive overview and insights

One architectural note outlives this fixture. This project has **one runtime and
one oracle**, not two pipelines: the GPU is the frame loop, `rheo-dzog` is the
simulation runtime, and `one_bounce_gi_reference` is an offline test path. The
bug was not that the oracle exists; it was that the comparison reduced both
sides to luma. Keep the oracle, compare the same algebra (per channel), and
make the oracle consume the same records. Deleting it would remove the only
detector for this class of mismatch.

The problem is not "add a colour feature". The CPU reference already computes
chromatic transport; the runtime transport collapses it to a scalar, and the
gate reduces both to luma, so the mismatch is invisible. The finding is a
consequence of the project's own rule: verify the reference before judging the
renderer, and never let one summary statistic certify a relation it discards.

The conversation changes three things:

- **Representation:** the boundary albedo is a diagonal form field `A(x).rgb`,
  not a scalar and not a mixing matrix. Diagonal is the Lambertian relation;
  mixing would be a different physical process.
- **Gate:** per-channel comparison with a scalar-build negative control. A
  colour gate that a grey build passes is not a gate.
- **Order:** RGB `A(x)` first, in the existing cascade; the normal-aware
  surface gather is a separate item with a measured trigger. The coarse blur is
  allowed to be coarse until its distribution error is measured outside the
  bound.

The Hiley reading contributes one durable constraint: the chromatic form must
compose by the same partition of unity, from the same boundary records, as the
scalar it replaces. Colour is not a second field bolted onto GI; it is the
component form of the one boundary relation. The quantum vocabulary adds
nothing here, and Hiley's own honesty boundary says so: this is classical
radiosity with a vector albedo.
