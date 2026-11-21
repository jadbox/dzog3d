# Carmack × Hiley: the gate is part of the engine

*2026-11-21. Context: V3 display response landed; V2.6/V2.7 gates open; the
certification run has become bimodal and unobservable.*

## Context (measured)

- **V3 display response landed.** Transport writes exposed linear radiance into
  the `Rgba16Float` scene target; one display pass owns a quarter-res soft-knee
  glare, the filmic curve, and FXAA. `--display` on the lamp and the fire at
  e0.40/0.75: 4/4 halo checks, 55k–290k glow px, clipped 0.000%→0.000% (lamp),
  0.013%→0.013% (fire e0.40), 0.251%→0.259% (fire e0.75). Checkpoint `out/342`.
- **Q2 local destruction landed.** Page `[-1,0,0]` at hit `[-128,32,64]`:
  160/1228 observed triangles removed within 128 units, 1068 kept, the page
  root rebuilt as one leaf, 4 debris, fire cell `[36,7,36]` heat 0.963 / fuel
  0.041.
- **V2.7** world plate IoU 0.9818 / MAE 1.317 passes; raw aligned start is
  MAE 5.73 / PSNR 20.62 and stays open because the bot is not a replay.
- **V2.6** original V1–V9 recovered. V1 relief, V2 edge/contact AO, V3 display
  response landed. V4 cloth sheen/edge and V5 glass dispersion partial.
  V8 wear, V9 TAA/supersampling open.
- **The "slow gate" was a CLI fallthrough.** `--fixture-reset` alone did not
  match the dispatch (`arg == "--fixture"`), so it opened the windowed demo and
  ran for 40–60 minutes until killed. The fixture itself is **6.4 s**
  (`--fixture-step 60` is **0.8 s**). `--fixture-reset` now dispatches the
  fixture; an unrecognised mode must never open the window.

## Topics to discuss

1. Is the next fold visual (V4/V5/V8/V9) or structural (one `HolonComplex`,
   derived-cache retirement)?
2. What, precisely, distinguishes an animating level asset (a wall torch) from a
   free-roaming agent that turns hostile?
3. What is a trustworthy QA gate: how long may it take, and what must it print
   while it runs?

## The conversation

**Carmack.** Start with the number that is actually broken: a gate that takes an
hour is not a gate, it is a rumor. The step probe does 60 field preparations and
60 renders in 0.8 s, so the simulation is not the cost. The full run's cost is
therefore either pipeline creation or a hidden rebuild, and because the fixture
prints only at the end you cannot tell a cold JIT from a hang. Put a timestamp
and a phase name at every batch boundary, give the whole run a five-minute warm
budget, and make it fail loudly when it exceeds it. Until that exists, every
"green" is expensive and every red is ambiguous. Do not spend the next week on
cloth sheen while the measurement loop costs an hour.

**Hiley.** Agreed on the loop, but do not let the fix become a second system.
The display pass is the right kind of fold: exposure, glare, curve, and AA are
one projection of one HDR state. The error would be a "bloom light" in the
field. Likewise the fixture is one certification of one world: presentation and
transport are two projections of that world, and a display-only change must
re-certify only the presentation face. Splitting the baseline into transport
(exact, cheap, always) and presentation (admitted change, re-certified once) is
not a second gate; it is naming the two faces that were always there.

**Carmack.** Fine, but keep it falsifiable. Transport gets the pixel-exact
leave/return and the prepared-frame parity. Presentation gets the base image and
the `--display` A/B. Both print their own verdict. And V9 comes before the
material details: temporal AA is one observer projection that improves every
surface and every edge in every scene. V4 and V5 are per-material coefficients;
they should be measured as one material-form A/B on two scenes, not four
close-ups that flatter one room.

**Hiley.** V4 and V5 are indeed one relation, not four features: incidence,
roughness, and anisotropy are coefficients of the same `MaterialSection` form.
The right experiment varies the relation, not the object. And a wall torch is
not an `AnimatedAsset` type. A torch is an emission residual bound to a fixed
support with a steady or periodic transition. An enemy is a process whose
support moves and whose transitions are selected by a policy over its
observations. The difference is agency and support ownership, which the
`EventGroupoid` already carries. The renderer must not learn the word "torch"
or "enemy"; it sees geometry, appearance, and provenance.

**Carmack.** Then the renderer keeps branching on the same three things, and the
simulation gains one relation: is the process's support fixed or policy-driven?
A torch knocked loose changes support ownership, not class. That is cheap and
general. But do not build the policy layer now; record it, and keep the next
renderer fold honest.

**Hiley.** One more caution on V2.7: the raw source frame is a capture problem,
not an engine problem. The bot is deliberately not a replay, and the HUD is not
reconstructed. Do not let a number that measures the capture decide the next
renderer law. The world plate already measures the structural claim.

## Critique

- **Both were right about the gate.** The 0.8 s / 40 min spread is not a
  performance property; it is an observability failure. Any gate without phase
  output and a budget is untrustworthy.
- **Both missed the temptation to overfit.** V3's numbers are one scene pair.
  The display law is general, but the constants (threshold 1.0, strength 0.35)
  are one authored response; a second scene (Q2) must confirm the curve does not
  haze the observed base.
- **Carmack's ordering is right for the product.** V9 changes every frame; V4/V5
  change two materials; V8 changes props. Do the projection first.
- **Hiley's distinction is the load-bearing design insight.** Agency is a
  relation over support and policy, not an engine type. It keeps the renderer
  honest for hundreds of games and both 2D and 3D.

## What changes

1. **Gate hygiene first.** Fixture modes dispatch explicitly (no fallthrough to
   the window), the run is **6.4 s**, and `--fixture-step N` is the 0.8 s cost
   probe. Presentation-only changes re-certify the base image and the
   `--display` A/B; transport and presentation parity are reported apart.
2. **V9 was attempted and falsified.** Still-frame supersampling (32 jittered
   samples, FXAA after accumulation) measures edge MAE **2.233** vs FXAA-only
   **1.804** on a 2× linear-downsampled reference. `taa` defaults off; `--taa`
   is the falsifier. Next: V4/V5 as one material-form A/B on demo3d **and** Q2,
   then V8, because wear is a residual projection, not a texture path.
3. **Record the bound/agentive distinction in the whitepaper as design, not
   code.** A torch is an emission residual on a fixed support; an agent is a
   policy-driven process over a moving support. The renderer never branches on
   either name.
4. **Do not chase raw source parity.** The world plate is the engine gate; the
   raw frame measures the capture and the bot.

## The falsifier

Run the fixture warm three times. If the total exceeds **1 minute** on a warm
shader cache, a mode is falling through or rebuilding; fix that before any
further visual gate. If V9 does not cut moving-edge shimmer on the fixture pan
without changing the static fixture parity, it is not a projection improvement
and does not land.

## Executive overview and insights

The engine's next bottleneck is not a missing material coefficient; it is the
cost and opacity of its own certification. The display fold is sound and
measured. The immediate work is to make the gate time-boxed and self-describing,
then land V9 as the one projection that improves every frame, then measure
V4/V5 as one material relation across two scenes, then V8 as a residual
projection. The wall-torch/enemy question resolves without a new type: agency is
support ownership plus policy, carried by the groupoid, invisible to the
renderer. Raw source parity stays a capture metric; the world plate remains the
engine's source-art gate.
