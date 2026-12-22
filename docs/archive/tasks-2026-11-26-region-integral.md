# Tasks — the field–region unification (generator ↔ render)

> **Read before working:** [`AGENTS.md`](../AGENTS.md) · [`docs/whitepaper.md`](whitepaper.md)
> (source of truth, now carrying §3.3.x "The Region-Integral Resolve Law") ·
> [`docs/brainstorming.md`](brainstorming.md) · [`docs/generator.md`](generator.md) §0/§2c/§4b/§9.
>
> History: the previous ladder (V1–V9, P0–P4, H6/H12/G1/S2D, the flux collapse,
> the gauge, the shimmer fixes) is archived at
> [`docs/archive/tasks-2026-11-25-pre-region-integral.md`](docs/archive/tasks-2026-11-25-pre-region-integral.md).
> This file starts the **unification** program.

## Contract (unchanged)

Progress is a vector, never a scalar: **P0** evidence fidelity, **P1** relational
visual coherence, **P2** playable coherence, **P3** dynamics/agency, **P4**
generalization/cost — each beside its negative control. A metric a control can
match is a dead metric. Losers go in [`docs/ledgers/progress.md`](ledgers/progress.md).
Deferred, measured, falsifiable limits go in [`docs/accepted-limits.md`](accepted-limits.md).

**Visual review is artifact inspection only.** The eye may find tears, seams,
flicker, z-fighting — never certify *quality*. Quality is the measured vector
beside its control; a clip is evidence of what the gate measured, not the gate.

> One undivided pre-space, one generative pair, many lawful projections. One
> frame, one Field–Region Complex, one active set, one provenance channel, one
> clock. Geometry and light are dual explicate faces: a surface is a
> distinction, a field is its flux, a camera is an observer idempotent. Form,
> not magnitude. Memory on the one support, not per-object timers. Composition
> by relation, not per-game branches. Identity is provenance, not type.
> Observed never upgrades; inference is labelled.

## The foundation this program rests on

Two facts, both now measured:

1. **The generator emits an explicate, not a field.** The reconstruction fits a
   *per-triangle mean* albedo. The OW interior is 8 materials on large
   rectangular leaf triangles (`mat 7` albedo 0.450, `mat 3` 0.064, …), each
   constant within its patch and jumping at the seam.
2. **The render samples a point, not a region.** `appearance_albedo` /
   `shade` evaluate at the ray hit; the pixel is one point sample of the
   piecewise-constant explicate. Sub-pixel phase variance (the correct
   instrument, 8 phases, luma variance p99) decomposes the wall artifact:

   | render | walls p99 |
   |---|---:|
   | constant shade (no lighting) | **0.0** |
   | constant albedo 0.5 + lighting | 3.8 |
   | constant albedo 0.1 + lighting | 12.1 |
   | **per-patch albedo + lighting** | **51.6** |

   The physics is clean; the **discontinuity of the explicate representation**
   is the artifact.

The one law that dissolves this is Bohm–Hiley's **p-set** (§15.10, eqs.
15.21–15.25; whitepaper §2.2): an observable is the integral of a field over an
**extended region**, invariant under dual enfoldment of field and region. The
pixel is a region; its value is
`L_pixel = (1/|R|) ∫_R φ = Σ_i cov_i φ_i`, where `cov_i` is the fraction of the
pixel footprint covered by appearance `i`. A boundary is a **partition of
unity**, not a jump. The point sample is the degenerate limit `cov ∈ {0,1}`;
the shimmer is its error.

This is *one* law for every "source" — page minification, procedural micro-form,
patch albedo, specular edge, silhouette — and it is the engine's own **form term
`Q_opt`** (the anticommutator, §2.4) applied at the resolve: a patch seam is a
miniature caustic fold, regularized by coverage exactly as `Q_opt` regularizes
`1/J → ∞`.

**Generator and render are the one generative pair:** generator fits the *field*
(implicate), render projects it onto *regions* (explicate). The seam disappears
when both speak that duality — the generator a continuous appearance field on
the one support, the render a region integral with coverage.

## Closed (do not redo — carried from the archive)

```text
H6 / P0–P4 / H12 / G1 / S2D   — inverse projection, frames, provenance, gauge: closed.
Flux stage 1–2                — lamps+sun+sky+GI are one emitter set; V1 bit-identical.
Sub-pixel shimmer investigation— the artifact is the explicate seam, not page/pattern/specular.
Page mips                     — abandoned: any sub-level sample hangs this driver.
```

---

## Phase 0 — Measure the clock (do first, re-run every phase)

Slow things are caught only if the clock is on before the change. Two clocks,
both cold, both recorded in the progress ledger:

- **T0a — shader cold compile.** Build `diffuse`+`trace` pipelines from cold
  (`room.wgsl` was **283.6–412.7 s** cold; whitepaper §5). Instrument:
  `scripts/timing.sh` / the existing `shader_cost` example. Target: never
  regress; the V2.0 split must cut ≥10×.
- **T0b — frame p95.** `demo3d --fixture` (parity) + `rheo-play` at 960x540
  (reel) + `rheo-breakout` headless p95. Targets: ≤ v1 baseline, fixture 0 px.

| # | task | gate |
|---|---|---|
| T0.1 | record cold compile + p95 baseline for `rheo-play`, `demo3d`, `rheo-breakout` | numbers in ledger, beside the archived baseline |
| T0.2 | add `scripts/shimmer_phase.py`: sub-pixel phase variance probe (8 phases, p99/median by band) on any seed | it reproduces walls 51.6 on the OW seed and ceiling 8.5 |

## Phase 1 — The resolve law: the pixel is a p-set (render side)

Replace the point sample with a **coverage-weighted region integral**, in one
place. Keep `detail_fade` as the scalar within-surface case; promote it to cover
the **explicate boundary**.

| # | task | code | gate |
|---|---|---|---|
| T1.1 | **Coverage primitive.** One function `coverage(p, dpdx, dpdy, region)` returning the pixel-footprint region and the fraction overlap of a surface | `room.wgsl` | unit: two coplanar half-planes → 0.5/0.5 at the seam |
| T1.2 | **Albedo seam resolve.** `appearance_albedo` returns `Σ cov_i · albedo_i` where the footprint straddles two leaf patches / two page tiles | `appearance_albedo`, `observed_intersect` | OW walls p99 **51.6 → ≤ 12** (the per-surface residual) at fixture parity |
| T1.2a | **Law confirmed by SSAA (done 2026-11-26).** `rheo-play --ssaa N` is the brute-force region integral; it is the control that proves the law before the adaptive version. Shipped: `--ssaa` on the reel; `out/434_ow_walk_region.mp4` | `rheo-play --ssaa` | walls p99 **51.2 (1×) → 18.0 (2×²) → 13.2 (3×²)**, ceiling 8.5→5.9, floor flat |
| T1.2b | **First real fix under the law (done 2026-11-26).** The eyes + a settled-per-phase probe isolated the wall "square" to `concrete_surface`'s unfaded sub-pixel grain (33/m, 80/m), hard pit cells (42/m) and 12 mm crack. Faded each by `detail_fade(foot*rate)` + mean | `room.wgsl concrete_surface` | settled walls **48.8 → 1.0**; ceiling/floor unchanged; fixture regenerated |
| T1.2c | **General synth footprint audit** — `corrugated_surface` (ridge fine-rib, q·13, q·31, seams) and the other patterns carry the same unfaded sub-pixel octaves | `room.wgsl` synth patterns | each pattern: unfaded sub-pixel octave removed; a forward wall at the walk distance reads ≤ 2 |
| T1.3 | **Page minification under the same integral** (luminance/texel), removing the separate page fade constant | `appearance_albedo` | no mip, no hang; page seam variance ≤ 1 LSB |
| T1.4 | **Specular lobe edge** resolved by the same footprint (the `roughness * footprint` already inside `boundary_roughness`; route it through T1.1) | `shade`, `specular_ggx` | demo3d `--shimmer` specular tile p99/median ≤ 8 |
| T1.5 | **Silhouette coverage** where the footprint straddles a leaf edge | `fs_base`/`fs_deferred` | silhouette flicker 0 px at 8 phases |

Falsifier: if T1.2 cannot reach ≤12 without an analytic-coverage term (i.e. a
2–4 tap bundle alone is too noisy), the boundary needs the **projective area of
the projected edge** — that is the Clifford `cov = ⟨cell ∧ plane⟩₀` contraction
(whitepaper §2.3, the grade-0 trace). Document which was needed.

## Phase 2 — The generator fits a field (generator side)

The reconstruction must stop emitting a per-triangle mean and instead emit a
**continuous appearance field on the one support**, keeping the patch identity as
**provenance**, never as a shading step.

| # | task | code | gate |
|---|---|---|---|
| T2.1 | **Smooth the fitted albedo across coplanar patches** at reconstruction (mirror `smooth_observed_normals`, keyed by coplanarity, not shared vertices) | reconstruction / `theme.rs`; `room::smooth_observed_*` | the `x=-17.1`/`x=-17.0` wall becomes one field; seam variance ≤ 1 LSB |
| T2.2 | **Provenance, not type:** patch identity stays on the record (contact matrix row) so a later join/relight can address it; shading never branches on it | `Provenance` + `ObservedGeometry` | `prov mismatch 0`; no per-patch shader branch |
| T2.3 | **Contact matrix `C_ij`** for patch adjacency (which patches couple) — the explicate order's relation, derived from geometry, not authored | `level.rs` / `HolonComplex` | adjacency reproduces the leaf seam set; doorways/portals are non-local rows |

## Phase 3 — Unify (one support, two readers)

| # | task | gate |
|---|---|---|
| T3.1 | generator field and render integral read the **same support**; no second appearance buffer | one upload path; geometry digest |
| T3.2 | the flux collapse (§ one emitter set) sits on the stable support | V1 bit-identical; smoke 5/5 |
| T3.3 | the visibility carrier ladder `V(p, ω, carrier)` (ray/lattice/occupancy/uv are one `V`) | shadow-edge parity 0 px |
| T3.4 | shader split (V2.0) **last**, after the law is stable | cold compile ≥10× cut, fixture 0 px |

## Phase 4 — Gates (the vector, beside its control)

| # | gate | control |
|---|---|---|
| T4.1 | OW interior: sub-pixel shimmer walls p99 ≤ 12, ceiling ≤ 9, floor ≤ 2 | constant-shade 0.0 (the physics floor) |
| T4.2 | P0/P1 held-out on the same seeds | wrong-session / identity-pose |
| T4.3 | free-walk clip (no mission enemy) per seed in `out/`, next index | clip is evidence of the gate, not the gate |
| T4.4 | p95 within T0 baseline; cold compile not regressed | archived numbers |

## Cross-cutting rules

- **Provenance first.** `observed` never upgrades; inference is labelled.
- **One path.** Generator field and render integral meet on one support; a
  feature that needs a second pipeline is a design error.
- **Docs follow the code.** A confirmed law lands in the whitepaper **and** the
  ledger in the same work; `accepted-limits.md` holds only measured limits.
- **The clock is on.** Every phase reports cold compile + p95 beside its
  correctness gate, so a slow shader is caught at the change, not at the gate.
- **Falsifiers are first-class.** Each phase names the control that would prove
  it wrong; a phase that cannot be falsified is not done.
