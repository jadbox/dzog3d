# tasks_1field — one field, one propagator: prototype plan

**Goal.** Replace the engine's "profiles" (field / plane / layer, and their
players) with **one field, one propagator, one energy**, and prove the
formulation generalises across three sources with nothing source-specific in the
renderer or the solver:

| source | witness | rank of the observation set | expected solution |
|---|---|---|---|
| Diablo II (fixed isometric) | order | **1** | plane (minimal-curvature solution) + localised excitations |
| film-run (moving camera, real) | parallax | many | volume: depth identifiable |
| Quake 2 RTX (fragmented capture) | partial parallax | few, disconnected | volume where constraints agree; honest silence where they do not |

The prototype is also the test of **generalised hyper-evolution**: the same
update law must improve `dzog-gen` (the constraint compiler) and `rheo-solver`
(the propagator) on all three sources without a per-source branch.

## The math

One support `S`, one field `F(x) = (ρ, n, a, p)`:
occupancy, orientation, radiance, provenance. One clock `t`.

An observation `v` is a projective kernel `K_v` (camera + rays) and an image
`I_v`. **Enfoldment** (one observation):

```
F  ←  F + K_vᵀ W_v (I_v − K_v F)          W_v = confidence (provenance-weighted)
```

The world is the minimiser of one energy:

```
E[F] = Σ_v ‖K_v F − I_v‖²_W
     + λ ∫ |∇²ρ|²              minimal curvature (the prior)
     + μ ∫ |∇²n|²              orientation smoothness
     + ν ∫ |∂_t F|²            one clock (temporal coherence)
```

**Unfoldment**: a novel view is `K_t F`.

Three consequences the plan rests on:

1. **A plane is the rank-1 solution.** With one `K_v`, the data term fixes the
   field on the observed rays and leaves depth free; the curvature term selects
   the smoothest surface — a plane. No plane profile, no plane player.
2. **Depth is rank.** Many `K_v` with distinct origins shrink the null space;
   depth becomes identifiable. A 2D world and a 3D world differ in the rank of
   `K`, not in the renderer.
3. **Entities are excitations.** A moving actor is a region where the static
   minimiser cannot absorb the observation: a localised, persistent,
   self-maintaining mode `φ_k` of the same `F`. The distinction from an animated
   world texture (a torch) is the **motion class** of the mode — phase
   translation vs standing oscillation — measured from `∂_t F`, scale-invariant,
   never a type tag. Entities occlude through the same march (first crossing),
   not through a composited layer.

**Provenance.** Each cell carries the set of observations that constrained it;
`observed` (≥2 agreeing), `inferred` (1), `hypothesised` (0). The renderer
branches on geometry, appearance relation and provenance — never on source type.

## Architecture

- **constraint compiler** (was: author/profile): turns a source into `{K_v, I_v, p_v}`.
  The only source-dependent step, and it is data, not engine code.
- **propagator / solver** (was: seed + splats): relaxes `E[F]` on the support.
- **unfoldment** (was: player): march + observed radiance + provenance.
- **one schema**: `F` section + observations + provenance. `plane/mosaic`,
  `scene/plane`, `rheo-plane`, `plane_window` and the plane branch are deleted
  once the falsifier passes.

## Tasks

- **T1 — one-sheet field (Diablo).** Compile the Diablo plate into
  `{one K, one I}`; build the field as a single occupied sheet at the solution
  depth; render novel poses through the *existing field player*. Gate: the pan
  matches the mosaic pan at **NCC ≥ 0.99**, and the virtual translation shifts
  the sheet by projection (not by a screen-space crop).
  *Falsifier for the whole direction.*
- **T2 — rank-n field (film-run).** Compile the 20-view evidence into
  `{K_v, I_v}`; relax the same energy. Gate: the existing ladder is unchanged
  or better (1 cm 15.8, 2 cm 26.9, 10 cm 36.5). No branch added.
  **Result (true metres, inverse=1): 1 cm 3.5, 2 cm 3.5, 21 cm holdout 18.7
  (below the 20 bar), three-view gap 30.6, midpoints mean 21.8 / median 4.2.**
  A confident forward warp still scores 23.9 at the old rung: the floor was
  the second inverse view stealing pixels, not depth accuracy. Walk pops at
  Voronoi switches remain (~43 max frame delta).
- **T3 — partial rank (Q2 RTX).** Same solver on the fragmented capture. Gate:
  it fills only where constraints agree and leaves the rest `hypothesised`;
  agreement with its own evidence consistency (16 %) is stated, not hidden.
  **Result: refused — largest component 10/20, cycles p90 3.93 deg, closure
  8.18 deg. No evidence, no world. The refusal is the correct behaviour.**
- **T4 — excitation channel.** From `∂_t F`, mark moving entities vs animated
  texture by motion class; require the entity to occlude through the march and
  to carry an `inferred` stand-off on rank-1 sources.
- **T5 — provenance field.** Emit `observed/inferred/hypothesised` per cell from
  the count of constraining observations; the renderer must be able to show it.
- **T6 — one clock.** Stream observations into `F` incrementally (advection +
  relaxation) instead of rebuilding; measure rebuild vs incremental on film-run.
- **T7 — delete the profile paths.** DONE: one-sheet compiler writes a minimal
  scene; plane player/window/bundle schema/branches deleted; Diablo and Raptor
  render at NCC 1.000 through the field path. Remove `plane/mosaic`, `scene/plane`,
  `rheo-plane`, `plane_window`, the plane branch; then delete any remaining
  source-type branch. Gate: all three worlds still render.
- **T8 — hyper-evolution gate.** The constraint compiler and the propagator must
  improve on all three sources under the same law: a single change to `E` or to
  the update must move all three in the same direction (or be reported as a
  source-specific defect, not patched per source).

## Gates (in order)

1. T1 **NCC ≥ 0.99** vs the mosaic pan (the immediate experiment).
2. T2 ladder **not worse** than 15.8 / 26.9 / 36.5.
3. T4 occlusion through the march, not compositing.
4. T5 provenance present and correct on all three.
5. T7 one path, all three worlds.

## Risks

- **Over-smoothing.** The curvature term can erase legitimate relief; control it
  by the data weight and by rank (many views pin the field).
- **Rank-1 placement is a prior.** The plane and the excitation stand-off are
  the regulariser's choice under one view; provenance must say `inferred`.
- **Cost.** Relaxation is more expensive than splatting. Measure on film-run;
  the plane case is cheap by construction.
- **Naming discipline.** "Sprite", "layer", "profile" are banned in engine code;
  they are explicate names for a static solution and a mode of one field.
- **T9 — delete the legacy path.** Stage A landed (`dzog-gen` native-only,
  non-native `--solver` refused). Stages B/C (rheo-ingest rot extraction,
  deletion of sfm/colmap/dense/tsdf and the CLI verbs) are in flight. Remove `dzog-gen --solver colmap` and the
  `sfm_run` branch; move `quaternion_rotation` out of `rheo-ingest/colmap.rs`
  where lighting/tsdf still need it; delete `rheo-ingest/{sfm,colmap}.rs`, the
  `rheo ingest evidence` model verb and the CLI sfm command; drop the last
  scripts (`reconstruct_video.sh`, `evidence_colmap.py`, done). Q2 RTX becomes
  a historical artefact (observational; not rebuildable).
- **Density sweep (2026-12-09):** 30 fps/80 views -> own-pose 17.2, 4.3 cm
  holdout 33.5; 12 fps/60 -> own-pose 32.6, holdout 40.2; 20 views/6 fps
  remains best (6.5-8.6, 21 cm holdout 23.1). More views at small baselines
  weaken the chain and accumulate per-view depth drift. Midpoint scores are
  optimistic (scored against a neighbour); only held-out poses are acceptance.
