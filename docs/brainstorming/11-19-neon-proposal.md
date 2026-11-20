# Dzog Render Review: Mission Purity, the Motto, and What Actually Makes the Engine Magical

**Date:** 2026-11-19.
**Scope:** [`docs/dzogplan.md`](../dzogplan.md), [`tasks.md`](../../tasks.md), `crates/rheo-dzog/src/form.rs`, `crates/rheo-dzog-render/src/{room.rs,room.wgsl,caustic.rs}`, and the engine motto.
**Method:** [`docs/brainstorming.md`](../brainstorming.md) (Carmack / Hiley dialectic, falsifiable claims, priced work, critique of both voices).
**Status:** Design review and proposal; no code changed.

---

## Context, with numbers

What is true on 2026-11-19:

- **Architecture invariants are real, not slogans.** One `FieldFrame`, one `FieldSupport`, one active set, one provenance channel, one clock. 231 engine / 169 renderer / 7 `dzog-play` tests green. `--bot` exits 0 with 18 spheres and `prov mismatch 0`.
- **1080p60 is missed by 2.4× in the close room view.** `--look` at 1920×1080 reads p95 **41.17 ms** (budget ≤16.7 ms); `--look --performance` reads **20.52 ms** at 1440×810; `FrameBudget` holds 16.7 ms only by dropping internal scale to **0.781** (1125×703 presented to 2560×1600). Gust idle spans **16.24–16.79 ms** (at the 16.7 ms wall). Two structural BVH shadow rays per pixel cost **12.5 ms** of the room frame.
- **The harness is absorbing the engine.** `docs/dzogplan.md` §12.9 calls `RoomRenderer` a *harness*, yet `crates/rheo-dzog-render/src/room.rs` is **11,290 lines** and `room.wgsl` is **3,565 lines** — one monolithic fragment shader doing primary BVH tracing, structural shadow rays, scatter marching, GI sampling, caustics, reflections, and refraction per pixel.
- **The active `tasks.md` queue is led by surface polish.** The top two active tracks are (1) fixing the glass sphere caustic (where `form::sample` is degenerate because a sphere's curvature `1/r` is constant, and `RefractiveChart` in `caustic.rs` already has 9 `lens_*` fields bolted onto a planar water-wave struct behind `if lens_radius > 0`), and (2) in-place triangle tessellation + displacement of brick/tile/ceiling walls (which increases triangle count inside an already 41.17 ms BVH shader).
- **The genuinely unmatched capabilities are queued behind them.** F0 (idempotent projection audit), F2 (enfolded relaxation memory: sparse damage/heat/wetness/fuel/stress), F3 (coherence regimes `κ`), F4 (wired `EventGroupoid` transition ledger), Fold 3 (`Occupancy::Aperture(f32)` in direct shadow rays), and the 1080p60 / second-game-family gates sit *below* glass caustics and brick tessellation.
- **The current motto under review:**
  > *"One form operator (A normalized curvature/ gradient of the relation each consumer already has): one FieldFrame, one FieldSupport, one active set, one provenance."*

---

## Topics to discuss

1. **The motto:** Does leading with *"One form operator (A normalized curvature/gradient...)"* fit the ideal direction, or does it mistake a differential measurement probe (`form.rs`, 166 lines) for the engine's generative soul?
2. **The `tasks.md` order:** Are glass sphere caustics and brick-wall displacement the right next steps, or are they *explicate surface polish* that every Cartesian engine already does — while delaying the *implicate* breakthroughs no other engine can do?
3. **Fundamental engine improvements:** What structural changes to the renderer are needed so it is both **pure in its mission** and **hits 1080p60** without hiding behind resolution downscaling?
4. **What makes Dzog3d truly magical:** If you show Dzog3d beside Unreal or idTech, what can Dzog3d do natively from one field that Cartesian engines cannot do without gluing seven separate worlds together?

---

## The conversation

**Carmack.** Start with the numbers, not the poetry. `--look` at 1080p is **41.17 ms** p95. The production gate is **16.7 ms**. We are 2.4× over budget, and two structural shadow BVH rays per pixel eat **12.5 ms** by themselves. Meanwhile `room.rs` has grown to 11,290 lines and `room.wgsl` is a 3,565-line uber-shader that traces primary rays, shadow rays, scatter marches, GI, reflections, and caustics all in one fragment pass. And what is at the very top of `tasks.md`? Tessellating the brick walls and ceiling in place — multiplying BVH triangles inside a 41 ms ray tracer — and spending five sub-tasks trying to make a glass sphere caustic fit a scalar Laplacian (`form::sample`). That is backwards. If you add geometry and dispersion before fixing why a 1080p frame costs 41 ms, you are polishing a harness you cannot ship.

**Hiley.** I agree with your diagnosis of `tasks.md`, though for a deeper reason than milliseconds. Look at *why* the glass sphere caustic broke `form::sample`. A sphere has constant curvature `1/r`, so `-∇²R/R` on the surface alone tells you nothing about where the light focuses. Focusing is not a static scalar curvature of the glass; it is a **relational transport** — the Jacobian compression of a light-ray bundle crossing a refractive boundary from a finite source onto a receiver section. By putting *"One form operator (A normalized curvature/gradient...)"* at the head of the engine's motto, we elevated one useful *measurement* of active information into a Procrustean bed. Now we are bending optical transport to fit a 3-axis finite-difference stencil, and bolting nine `lens_*` fields onto a planar water struct (`if lens_radius > 0`). That is Cartesian patching wearing implicate-order vocabulary.

**Carmack.** Good — then let's name the second problem in `tasks.md`. Even if you ship a pristine brick displacement and a pristine glass sphere caustic tomorrow, ask yourself: **what did you just build that Unreal 5 or a 2010 rasterizer cannot already do?** Nothing. Every engine can tessellate a brick wall and bake a sphere caustic. If the goal is a magical engine that does things *no other game engine can do*, look at what is sitting untouched halfway down `tasks.md`:
- **Fold 3 (Aperture):** `Occupancy::Aperture(f32)` is already in GI, but direct shadow rays still read binary support. One cell is fractional in GI and a hard wall in shadows.
- **F2 (Enfolded relaxation memory):** Sparse damage, heat, wetness, fuel, and stress on the one support, decaying analytically on the one clock.
- **F4 (EventGroupoid):** Wiring the causal transition ledger so `shoot -> impact -> light -> fracture -> breach` is one composed transition that simultaneously moves geometry, shadows, GI, shafts, and acoustics.
- **F3 (Coherence `κ`):** One pattern transitioning smoothly from coherent solid/flame/sheet to debris/smoke/spray without spawning a `BrokenWallPrefab` entity.

None of those are "art polish." They are **cross-domain causal coupling** — the exact thing Cartesian engines fail at because PhysX, Lumen, Niagara, and Wwise are four separate worlds held together with gameplay scripts.

**Hiley.** Precisely. That is the difference between *explicate craft* and *implicate order*. In a Cartesian engine, an object is a dead mesh until a script swaps it for a broken mesh, spawns a decal, triggers a particle emitter, and rebakes a reflection probe. In Dzog3d, the magic is **holomovement made executable**:
1. **One causal fabric:** A single change to `FieldSupport` or `MaterialSection` (a cloth tear, a wall breach, a wet stone, a hot ember) immediately and lawfully reorganizes direct light, indirect GI, volumetric shafts, acoustics, and material stress — because they are projections of *one* evolving process, not synced subsystems.
2. **Enfolded history (Bergson's duration in F2):** The world remembers without object timers. Wetness darkens stone and sharpens reflections until it evaporates; a cloth crease relaxes by its material spectrum; residual stress steers the next crack.
3. **Honest counterfactual unfolding (Provenance):** Because every cell and pixel carries `Observed | Inferred | Hypothesized | Stale | Unknown`, the engine can reconstruct *any* observed game video and then branch reality lawfully from the same present. No other game engine even has a provenance algebra.

Now look back at the motto: *"One form operator (...): one FieldFrame, one FieldSupport, one active set, one provenance."* It lists the **static nouns** of the container and one **scalar stencil**, and completely leaves out **process, time/clock, memory, composition, and multi-projection coupling**!

**Carmack.** Let's price the architectural fix before we declare victory on philosophy. You cannot run F2 memory, F3 coherence, and F4 transitions on a 1080p60 product if the base visibility + shading path is 41.17 ms. Why is `--look` 41.17 ms? Because `room.wgsl` is ray-tracing primary hits *and* tracing full-scene BVH shadow rays per pixel at 1080p in a single monolithic shader. Look at `dzogplan.md` §3.9 — the plan *already* called for a **deferred field-shading pass**, and §14.5 explicitly allows a **field-native visibility stratum** sampled from the same `FieldSupport` and invalidated by the same active set.
Here are the two concrete, measurable renderer upgrades that pay for everything else:
1. **Split primary visibility from field shading (G-buffer / visibility pass + deferred field shade):** Rasterize (or compact-trace at visibility-buffer cost) the observed `FieldComplex` sections once into a slim visibility/surface buffer `(position/depth, normal, material_id, provenance, uv)`, then run field shading, GI, scatter, and F2 memory unfolding in a clean deferred pass. Cost: ~2–3 days. Expected win: cuts primary BVH divergence and unlocks true 1080p60 headroom *before* we ever add tessellated relief triangles.
2. **Field-accelerated hierarchical shadows (using `FieldSupport` + `Aperture(f32)`):** Use the hierarchical `FieldSupport` occupancy/aperture grid to skip empty space and attenuate partial apertures in O(1) coarse steps, dropping to exact triangle BVH intersection *only* in boundary-occupied cells (or for thin dynamic sections). That directly attacks the **12.5 ms** shadow-ray wall *and* lands Fold 3 (`Aperture`) in the same stroke.

**Hiley.** Notice how both of your "performance" fixes are actually **purity** fixes!
- Tracing a brute-force triangle BVH across empty air ignores `FieldSupport` — it treats geometry as isolated Cartesian triangles in a void rather than a projection of the support field. Stepping through `FieldSupport` (with fractional `Aperture(f32)`) and refining only at occupied boundaries makes the support *the* authority for visibility, GI, and matter alike.
- Splitting `room.rs` (11,290 lines) and `room.wgsl` (3,565 lines) into orthogonal projections — **Visibility/Complex**, **Transport (GI + Scatter + Refractive)**, **Memory/Material**, and **Deferred Field Resolve** — stops the harness from becoming a Cartesian monolith where every new feature adds another `if` branch to one giant shader.
- And for `RefractiveChart`: kill the `lens_radius > 0` branch. A refractive caustic is one **boundary-transport operator** (entry/exit normal + IOR/dispersion `n(λ)` + Beer–Lambert + Jacobian focusing of a finite emitter onto a receiver section). Water waves, glass spheres, prisms, and heat shimmer all project through that one operator without a `lens_*` special case.

---

## Critique

### Where Carmack is right
- **The 41.17 ms wall is the #1 real blocker.** Adding brick tessellation and multi-spectral sphere caustics on top of a 41.17 ms shader is optimizing the hood ornament while the engine overheats.
- **Monolith risk is real.** 11,290 lines in `room.rs` and 3,565 lines in `room.wgsl` will make F2/F3/F4 painful and bug-prone if we don't decompose the shader/renderer along the §13 strata boundaries.
- **Surface polish ≠ differentiation.** Brick relief and a glass ball caustic will not convince anyone that Dzog3d can do what Unreal cannot. Coupled breach/aperture + enfolded memory + provenance-honest dynamic worlds will.

### Where Hiley is right
- **The current motto over-indexes on `form::sample`.** Normalized curvature/gradient is a *law of active form* (anti-glow discipline), not the whole engine. Treating it as the headline forced a contortion on constant-curvature glass spheres.
- **Performance and purity align here.** Field-accelerated visibility via `FieldSupport` + `Aperture(f32)` simultaneously solves the 12.5 ms shadow bottleneck and unifies GI/direct-light occupancy.
- **F2 (Enfolded memory) + F4 (EventGroupoid) + F3 (Coherence `κ`) are the true implicate breakthroughs.** They turn the renderer from a pretty static/reactive sandbox into a living, continuous causal medium.

### What BOTH voices missed
1. **The "Hundreds of Games" Generality Gap (`AGENTS.md` + `dzogplan.md` §0).**
   Both Carmack and Hiley stayed inside `demo3d` (the archery range). Remember the core mission: *ingest arbitrary 2D/3D game footage, reconstruct the bundle, and free-roam play with a bot across hundreds of games (Pac-Man, SMB3, Raptor, Doom, Quake, Zelda) with one unified field.* `tasks.md` has pushed `q2 BSP demo` and `Second game family (Doom/Pac-Man)` all the way to P2 backlog. If we build F2 memory and deferred field shading *only* against synthetic `demo3d` rooms, we risk overfitting the renderer to our own test room instead of observed bundles. Every major milestone should be validated on **at least one observed bundle/level** (e.g., Q2 BSP or 2D `d_z = 0` Breakout/Pac-Man slice) alongside `demo3d`.
2. **Frozen reference scene vs. evolving art demo.**
   As noted in `2026-11-19-medium-field-scope-review.md`, editing the demo scene shifts A/B numbers even when the renderer did not change. Before refactoring `room.wgsl` into deferred + field-accelerated visibility, freeze one small reference scene fixture for perf/parity regressions so refactors have an unmoving ground truth.
3. **Zero-cost abandonment of `caustic_transport` (Fold/Cleanup).**
   Retiring the dead `caustic_transport` path (which already reads 0 px under `--bot`) is a 30-minute deletion that shrinks `room.wgsl` immediately — we shouldn't delay *deleting* dead code just because we defer *polishing* the glass sphere.

---

## Verdict on the Motto

### Current motto
> *"One form operator (A normalized curvature/ gradient of the relation each consumer already has): one FieldFrame, one FieldSupport, one active set, one provenance."*

### Diagnosis
- **Keep:** `one FieldFrame, one FieldSupport, one active set, one provenance` — these four are the rock-solid anti-Cartesian invariants.
- **Fix #1:** Add **`one clock`** (already implicitly added in `tasks.md` line 9, essential for F2 relaxation memory and determinism).
- **Fix #2:** Demote *"One form operator (A normalized curvature/gradient...)"* from the headline to a **principle alongside memory and composition**. A scalar Laplacian stencil is too narrow to describe optical transport (caustics/dispersion), material plasticity, or causal composition — and making it the headline caused us to force constant-curvature spheres through a Laplacian.
- **Fix #3:** Name the **generative magic** up front: **one evolving process, many projections** — where light, matter, failure, and acoustics are projections of one field, guided by form, shaped by enfolded memory, and composed by relation.

### Proposed motto
> **"One evolving field, many projections: one FieldFrame, one FieldSupport, one active set, one provenance, one clock — guided by form, shaped by memory, composed by relation."**

*(Short form for headers / `AGENTS.md`)*:
> **"One process, many projections: one FieldFrame, one FieldSupport, one active set, one provenance, one clock — form guides response, memory enfolds history, sections compose by relation."**

Why every clause pays rent (and has a falsifier):
- **One evolving field, many projections:** Light, matter, material failure, optics, and acoustics share one state; a tear or breach changes all of them with zero glue scripts. *(Falsifier: a feature that needs a second world or manual sync hook.)*
- **One FieldFrame / FieldSupport / active set / provenance / clock:** The five anti-Cartesian invariants. *(Falsifier: private grid, private residency, upgraded `Observed`, or per-object timer.)*
- **Guided by form:** Hiley's active information — normalized shape/curvature/Jacobian organizes response, never display gain or fake bloom. *(Falsifier: effect vanishes at gain 1.0 or changes under uniform amplitude ×2.)*
- **Shaped by memory:** Sparse relaxation residuals (damage, heat, wetness, fuel, stress) enfolded on the one support. *(Falsifier: global history buffer or per-object timer.)*
- **Composed by relation:** Groupoid partial composition (partition-of-unity overlaps, `EventGroupoid` causal chains, `Occupancy::Aperture`). *(Falsifier: order-dependent overlap, room-id branch, or scripted event chain.)*

---

## What changes (Fundamental Improvements & `tasks.md` Reordering)

### Four fundamental engine improvements (before more art polish)

| # | Improvement | Why it is fundamental (not a feature) | Price | Gate |
|---|---|---|---|---|
| **E1** | **Split `room.wgsl` into Visibility + Deferred Field Resolve** | Ends the 41.17 ms 1080p bottleneck and decomposes the 11k-line harness toward §3.9 / §12.9 production architecture. | 2–3 days | `--look` 1080p p95 drops from **41.17 ms** toward **≤16.7 ms** at native 1.0 scale; `prov mismatch 0`; pixel parity on frozen reference. |
| **E2** | **Field-accelerated shadow & aperture traversal (`FieldSupport` + `Aperture(f32)`)** | Attacks the 12.5 ms shadow-ray cost *and* closes Fold 3 (`Aperture`) in one stroke: GI and direct rays query the exact same occupancy/aperture field, refining to BVH triangles only in occupied boundary cells. | 1–2 days | Shadow pass ≤4 ms; 50% aperture cell transmits 0.5 ± tol; `--wall` A/B clean; no 1 m rectangle. |
| **E3** | **Enfolded `SectionMemory` (F2) + Wired `EventGroupoid` (F4)** | The true "no other engine does this" breakthrough: sparse damage/heat/wetness/fuel/stress residuals on `FieldSupport` driven by `MaterialSection` relaxation spectra, coupled with associative `shoot -> impact -> light -> fracture -> breach` transitions. | 3–4 days | Analytic rest decay + wake parity; wet/heat/stress/breach A/B; composed transition sequence with zero scripts; p95 inside 16.7 ms. |
| **E4** | **Generalize `RefractiveChart` as one boundary-transport operator** | Deletes the 9-field `lens_*` special case (`if lens_radius > 0`) and dead `caustic_transport`; replaces forced scalar Laplacian on spheres with true reciprocal Jacobian + Beer–Lambert + `n(λ)` dispersion transport shared by water, glass, prisms, and heat shimmer. | 1–2 days | Zero `lens_radius > 0` branch; forward-splat residual gate; one chart array; white light → green body, violet rim, focused caustic. |

### Proposed `tasks.md` order of work

1. **Immediate hygiene (½ day):**
   - Freeze one reference scene fixture for perf/parity gates.
   - Delete dead `caustic_transport` path (currently 0 px under `--bot`).
   - Finish **F0 (Idempotent projection audit)** + **Fold 4 (Body identity minted by section)** + **Fold 5 (Ground terrace as flattening patch of heightfield)**.
2. **Performance & Purity Foundation (E1 + E2 — 3–5 days):**
   - **E1:** Deferred visibility/field-shade split (decompose `room.rs` / `room.wgsl` along §13 strata).
   - **E2:** `FieldSupport`-accelerated shadows with fractional `Occupancy::Aperture(f32)` (closes Fold 3 and Fold 6 Gust margin).
   - **P0 Sustained fire gate:** Verify 1080p native 1/2/4/8 shots with no monotonic p95 growth and p95 ≤16.7 ms without resolution downscaling.
3. **The Magical Core — Implicate Breakthroughs (E3 + F3 — 4–6 days):**
   - **F2 (Enfolded relaxation memory):** Wetness, heat shimmer, residual stress, damage, fuel on the one support.
   - **F4 (Transition ledger):** Wire `EventGroupoid` into demo, diagnostic, and provenance; prove one composed `shoot -> impact -> light -> fracture -> breach` sequence updates shadows, GI, shafts, and acoustics together.
   - **F3 (Coherence regimes `κ`):** Smooth wave/rigid/shell/plume transitions on one `MaterialSection`.
   - **Visual showcase MP4** in `out/` demonstrating coupled breach + aperture + enfolded memory + coherence at 1080p60.
4. **Refractive Transport & True Displacement — done cleanly (E4 + Displacement — 2–3 days):**
   - **E4:** Generalize `RefractiveChart` (kill `lens_*`, Jacobian + dispersion transport, forward-splat gate).
   - **True displacement:** Tessellate observed relief *now* that E1/E2 have recovered 1080p60 headroom, with single-consumer normal/cavity A/B.
5. **Generality Proof — Beyond the Archery Range (P1/P2 promoted):**
   - **q2 BSP demo** and **Second game family** (Doom corridor or 2D `d_z = 0` Pac-Man/Breakout with F2/F4 active) + **F5 (Space-time harmony audit)**.

---

## The falsifier

This proposal is wrong — and we should revert to the current `tasks.md` order — if any of these fail:

1. **Performance falsifier (E1/E2):** Splitting primary visibility from field shading and accelerating shadows through `FieldSupport` fails to bring `--look` at native 1920×1080 below **20 ms** (with a clear path to ≤16.7 ms) while maintaining `prov mismatch 0` and frozen-reference parity.
2. **Purity falsifier (E2/E4):** Field-accelerated aperture shadows or generalized refractive transport requires a second BVH, a second active set, or a shape-specific `if lens_radius > 0` / `if wall` branch.
3. **Magic falsifier (E3):** Wiring `SectionMemory` (F2) and `EventGroupoid` (F4) fails to produce a single unscripted chain (e.g., impact → heat/stress memory → breach → simultaneous shadow/GI/shaft/aperture change) that beats a null control while staying inside the 16.7 ms active-set budget.
4. **Generality falsifier:** The deferred field-shading + memory + transition pipeline cannot run unchanged on a second scene family (Q2 BSP or 2D `d_z = 0` section) without a per-game branch.

---

## Executive overview and insights

- **The problem:** Dzog3d has achieved remarkable architectural discipline (one frame, support, active set, provenance, clock), but `tasks.md` has drifted toward **explicate surface polish** (glass sphere caustic hacks, brick tessellation) inside an **11,290-line harness** that currently runs at **41.17 ms** p95 at 1080p. Meanwhile, the current motto over-weights a single differential stencil (*"One form operator"*), causing us to force optical transport through a degenerate scalar Laplacian while leaving the engine's true differentiators in the backlog.
- **What the conversation changed:**
  1. **Adjusted the motto** from *"One form operator (...)"* to **"One evolving field, many projections: one FieldFrame, one FieldSupport, one active set, one provenance, one clock — guided by form, shaped by memory, composed by relation."** Form remains a strict anti-glow law, but process, multi-projection coupling, memory, and relational composition take their rightful place at the center.
  2. **Demoted glass-sphere caustic polish and brick tessellation** behind two foundational renderer upgrades (**E1** deferred visibility/field-shade split and **E2** `FieldSupport`-accelerated fractional-aperture shadows) that solve the 41.17 ms / 12.5 ms bottleneck *and* eliminate double representations.
  3. **Promoted F2 (Enfolded relaxation memory) + F4 (EventGroupoid) + F3 (Coherence `κ`)** as the centerpiece "magical" milestone — because cross-domain causal coupling and enfolded material history on one provenance-honest field are what no Cartesian game engine can do.
  4. **Pulled generality proof (Q2 BSP / second game family)** forward so the production path is proven on observed game worlds, not just the archery-range harness.
- **What was learned:** Performance and implicate-order purity are not in tension here. Tracing brute-force triangle BVHs across empty air is both slow (41 ms) *and* Cartesian; using `FieldSupport` + `Aperture(f32)` + deferred field resolution is both faster *and* truer to the mission.
- **Recommended order of work:** Hygiene & F0/Folds 4–5 → **E1/E2** (1080p60 deferred + field-aperture shadows) → **E3/F3** (F2 memory + F4 EventGroupoid + F3 coherence) → **E4** (clean general refractive transport + displacement) → **Generality proof** (Q2 BSP / second game family + F5 audit).


---

## Addendum: Critical Response to Review Feedback (2026-11-19)

Two reviews critiqued the proposal above — one on philosophical honesty, status conflation, and showcase scope; the second on verified numbers, the form-operator diagnosis, E1/E2 ordering, E3 bundling, and `caustic_transport` retirement (landing a modified order in `tasks.md` at `d65415a`). Below is what we accept outright, and where we push back with code and mathematical proof.

---

### 1. Counterpoints that are right (accepted)

1. **Drop *"holomovement made executable"* from engineering docs.**
   The first reviewer is right: it breaches the honesty boundary (`dzogplan.md` §3.7, §15.5; `philosophy.md` §2, §6) and blends three different statuses under one present-tense phrase.
   - **Defensible engineering sentence:** *One support change, many lawful projections, with history and provenance.*
   - **Honest status split:** support coupling is **partial** (shadows/GI/scatter; acoustics is offline probe only, not wired to breaches); F2 memory is **not started**; provenance is **landed**, counterfactual branching is **design-only**.
2. **Unbundle E3 and land F2 one channel at a time.**
   Both reviewers are right that bundling F2 (memory), F4 (transition ledger), and F3 (coherence) into one "E3 (3–4 days)" row hides separate state, separate gates, and ungrounded time estimates. And landing five F2 channels at once cannot fail cleanly: F2 must start with **one** channel (decay, wake, A/B, p95 gate) before scaling to the set.
3. **Distinguish close-glass `41.17 ms` from room baseline `35.27 ms`, and gate `caustic_transport` deletion.**
   Verified: `room.wgsl:2157` (direct shading) and `room.wgsl:3195` (volumetric scatter) both still call `caustic_transport` across `spheres[i]` for arbitrary receiver surfaces, while `RefractiveChart` currently covers only the floor receiver plane (`receiver_y`). Deletion must wait for close-view receiver parity (**5,658 px**), not be treated as zero-cost hygiene.
4. **Instrument the pass partition before committing to E1 vs E2 order.**
   Consistent with `docs/brainstorming.md` lesson #3 (*"Instrument before theorising"*). Keeping the *"record the loser and keep one pass"* escape hatch on E1 is the right engineering discipline.
5. **Prove observed-bundle generality on the 2D `d_z = 0` slice before Q2 BSP.**
   Jumping straight from `demo3d` to Q2 skips the cheapest observed-bundle gate (`Breakout` / `Pac-Man`) and contradicts `dzogplan.md` §0 (*"2D first"*).

---

### 2. Where we push back — with code and math proof

#### Pushback A: The form-operator diagnosis is *not* inverted — `tasks.md` still conflates a scalar Laplacian with an exterior Jacobian

The second review argued:
> *"The form-operator diagnosis is inverted. A sphere's constant mean curvature is the wrong relation for a lens; the right one is the ray-bundle Jacobian/focus... the fix is to feed the operator the transport relation — not to demote the operator."*

And updated `tasks.md` Rules (lines 215–218) to say:
> *"The one form operator is the normalized curvature/gradient of the relation the consumer already holds... support concavity, boundary curvature, strain, damage, medium density, and a lens's ray-bundle Jacobian are different relations projected through one normalized operator."*

**Proof that this is a mathematical category error — and is already causing bugs in code:**

1. **Different mathematical operators, same invariance law.**
   Look at `crates/rheo-dzog/src/form.rs:68-95`: `form::sample` is a second-order scalar finite-difference stencil computing $\nabla f$ and $-\nabla^2 f / |f|$.
   - For a refractive lens, caustic focusing is the **inverse Jacobian determinant** of the ray map $\Phi: \Sigma_{\text{lens}} \to \Sigma_{\text{receiver}}$, i.e., $I_{\text{focus}} \propto |\det(D\Phi)|^{-1} = dA_{\text{entry}} / dA_{\text{receiver}}$ (regularized by the finite emitter solid angle). In Grassmann/Clifford algebra, $\det(D\Phi)$ is the **outermorphism** on the 2-blade area element, **not** $-\nabla^2 J / |J|$. Feeding a Jacobian into `form::sample` computes the *spatial curvature of the Jacobian*, which does not measure focusing intensity at all — and near a caustic fold where $J \to 0$, $-\nabla^2 J / |J|$ blows up with the wrong sign and order.
   - The same holds for the GI cascade (`dzogplan.md` §12.2): its scale-invariant form law is the relative spectral contraction $a_{\max}^n < \varepsilon_{\text{rel}}$, not a Laplacian of $L_0$.
2. **Code proof of the forced fit (`caustic.rs:221` and `form.rs:43`).**
   - `crates/rheo-dzog-render/src/caustic.rs:221-228` had to fabricate a fake `FormSample` for the sphere (`gradient: [0.0; 3]`, `laplacian: -2.0 / r`, `curvature: 1.0 / r`) because a sphere lens does not naturally enter `form::sample`.
   - Worse, inspect `crates/rheo-dzog/src/form.rs:41-44`:
     ```rust
     /// A scale-free focus weight in `[0.25, 2.0]`. A flat relation is 1.
     pub fn focus(self) -> f32 {
         1.0 / (1.0 + self.curvature.abs()).clamp(0.25, 2.0)
     }
     ```
     Because `1.0 + curvature.abs() >= 1.0` unconditionally and `.clamp(0.25, 2.0)` binds tighter than `/`, the denominator is always in `[1.0, 2.0]`. That means `focus()` is trapped in **`[0.5, 1.0]`**: it can **never** brighten a focus above `1.0`, `0.25` is unreachable dead code, and higher curvature always *dims* the weight. Forcing focusing physics into a one-size-fits-all scalar curvature helper already broke the semantics silently.

**The clean resolution (preserving anti-glow without forcing the wrong operator):**
- The second reviewer is 100% right that we must **never** weaken the anti-glow discipline (uniform amplitude scaling leaves the structural response invariant; display gain stays presentation-only).
- What is invariant across *every* consumer is the **Active Form Law**: the response operator $\mathcal{F}$ is **homogeneous of degree 0 in amplitude** ($\mathcal{F}(c \cdot A) = \mathcal{F}(A)$). Its concrete projection matches the mathematics of the stratum:
  - scalar fields (GPE envelope, strain, damage, density, height) → `form::sample` ($-\nabla^2 f / |f|$, $\nabla f / |\nabla f|$);
  - refractive transport → inverse ray-bundle Jacobian ($|\det D\Phi|^{-1}$, invariant under emitter intensity);
  - GI cascade → relative contraction ($a_{\max}^n < \varepsilon_{\text{rel}}$, invariant under $L_0$).
- Notably, the second reviewer's own synthesis motto — ***"One evolving field, many projections: one FieldFrame, one FieldSupport, one active set, one provenance, one clock. Form guides response; memory enfolds history; sections compose by relation."*** — expresses this exact law cleanly without misnaming a Jacobian as a normalized Laplacian. We should adopt that wording and update `tasks.md` Rules (lines 215–218) + fix `form.rs:43`.

---

#### Pushback B: E2 alone mathematically cannot close 1080p60 — E1 is a GPU occupancy lever, not just "pass isolation"

The second review wrote:
> *"E1 is not proven to be the first or biggest lever. The measured 12.5 ms is shadows. A deferred split attacks architecture and pass isolation, not necessarily total work."*

**Arithmetic proof that shadows are less than half the problem:**
- Room baseline: **35.27 ms**. Measured two-ray structural shadows: **12.5 ms**. Remaining non-shadow work: **$35.27 - 12.5 = 22.77\text{ ms}$**.
- Close glass view: **41.17 ms**. Remaining non-shadow work: **$41.17 - 12.5 = 28.67\text{ ms}$**.
- Even if E2 reduced shadow rays to **0.0 ms** (target is ≤4 ms, realistic savings ~8.5 ms), the room baseline would still be **~26.8 ms** and close glass **~32.7 ms** — still **10–16 ms over the 16.7 ms budget**.

**Why E1 attacks total GPU time, not just code cleanliness:**
In a 3,565-line monolithic shader (`room.wgsl`) that bundles primary BVH traversal, shadow BVH traversal, volumetric scatter marching, GI probes/charts, glass multi-bounce refraction (`MAX_GLASS_BOUNCES`), and `caustic_transport` in one kernel:
- Hardware VGPR/register allocation is determined by the **worst-case live register footprint of the whole entry point**, not the branch a pixel actually takes. Opaque wall and floor pixels pay the occupancy penalty of glass refraction and caustic loops even when they branch around them.
- Splitting **Primary Visibility** from **Deferred Field Resolve** (and keeping refractive/volumetric work out of the opaque shading wave) directly recovers hardware wavefront occupancy and eliminates shading divergence across material classes.

We agree 100% that the **pass partition** must run first and order E1 vs E2 by measurement — and that E1 must be kept or discarded by its measured delta. But the pass partition should explicitly test **wavefront/register isolation** (timing the same work split vs merged), not assume E1 is neutral on total work.

---

#### Pushback C: Do not replace the 3D coupled showcase with *only* the 2D observed slice

The first review suggested:
> *"Move the showcase onto the 2D observed slice, not `demo3d`."*

**Why both proofs are needed (orthogonal falsifiers):**
- A 2D `d_z = 0` observed slice (`Breakout` or `Pac-Man`) has a dormant global GI stratum (`dzogplan.md` §3.5), no 3D volumetric scatter shafts, and no 3D fractional `Occupancy::Aperture(f32)` wall breach. It **cannot** prove 3D cross-domain optical/material coupling at 1080p60.
- Conversely, `demo3d` alone **cannot** prove observed-bundle generality across games.
- **Correct contract:** Keep **two** distinct showcase gates, in order:
  1. **2D `d_z = 0` observed-slice proof** (`Breakout` or `Pac-Man` with F2 first channel + F4 ledger): proves generality and provenance honesty on observed game law with zero per-game branches.
  2. **3D coupled-breach showcase** (verified first on the frozen 3D reference scene at 1080p60, then repeated on the observed **Q2 BSP** level): proves one unscripted breach/impact reorganizes support, fractional aperture, shadows, GI, volumetric shafts, F2 memory, and provenance inside 16.7 ms.

---

#### Pushback D: Two concrete tightenings still needed in `tasks.md` (`d65415a`)

Even after the `d65415a` reorder, two small gaps remain in `tasks.md`:

1. **Name the first F2 memory channel explicitly.** `tasks.md` lines 89–94 still specify all five channels (`damage, heat, wetness, fuel, stress`) together.
   - **Recommended first channel: `heat` (thermal residual, surface-only v1).**
   - *Why `heat` over `wetness` or `fuel`?* Every target game family — `Breakout` (`d_z = 0` ball/brick impact), `demo3d` (arrow/cannonball impact & torch proximity), and `Q2 BSP` (projectiles/explosions) — produces kinetic/thermal impact energy without requiring a water pool or combustible volume to exist. Unfolding v1 `heat` as a surface thermal residual (emissive cooling / albedo modulation on the one support, analytic exponential decay by `MaterialSection` thermal $\tau$, zero extra raymarch cost; optical heat-shimmer deferred until budget headroom is confirmed) lets the **exact same F2 channel** pass both the 2D observed slice and the 3D showcase.
2. **Fix the two form-operator artifacts:**
   - Update `tasks.md` lines 215–218 so the rule states **degree-0 scale-invariant form** (scalar curvature/gradient via `form::sample`, inverse Jacobian for refractive transport, relative spectral contraction for GI) rather than claiming a Jacobian passes through a curvature/gradient stencil.
   - Fix the unreachable-clamp / inverted-focus bug in `crates/rheo-dzog/src/form.rs:43` (`1.0 / (1.0 + self.curvature.abs()).clamp(0.25, 2.0)`) and add a unit test that concentrating curvature produces weight `> 1.0` while diverging curvature produces `< 1.0`.

---

### 3. Converged position

- **Adopted motto (converged with Reviewer 2's synthesis):**
  > **"One evolving field, many projections: one FieldFrame, one FieldSupport, one active set, one provenance, one clock. Form guides response; memory enfolds history; sections compose by relation."**
- **Engineering claim (converged with Reviewer 1):**
  > *"One support change, many lawful projections, with history and provenance."*
- **Section title for the differentiator:** *"What no Cartesian engine can do"* — explicitly tagged by landing status (support coupling partial; F2 starting with **one** channel: `heat`; provenance landed, branching design-only; acoustics probe-only) and explicitly gated by both the **≤16.7 ms 1080p cost gate** and **observed-bundle proofs** (2D `d_z = 0` slice first, then Q2 BSP).
