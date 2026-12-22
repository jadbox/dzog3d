# PGA boundary interpolation and the propagator (2026-12-09)

**Decision.** Express the boundary surface refinement and the solver's update
in projective geometric algebra, where a plane, a ray and a point are one
algebra — so the same code path serves a 2-D plane, a 3-D volume and a
boundary between observations, with no dimensional branch.

## Why this is the right fold of complexity

Our current boundary interpolation (local plane through density hits, ray
re-intersection) is hand-rolled cross/dot/unit arithmetic. It works, but it is
Euclidean bookkeeping around a projective fact: **three points join to a
plane; a ray meets a plane in a point.** In PGA `Cℓ(3,0,1)` both operations are
one product, and — the load-bearing property the crate already documents — the
representation **degenerates to 2-D with no runtime branch**: in the plane
`z = 0` a line is just `(dₓ, d_y, m_z)`. That is the unification the book points
at: pre-space relations first, dimension as a projection, not a case split.

The same holds for the solver. Our update is already a propagator in disguise:
`F ← F + KᵀW(I − KF)` with rotors composed by sandwich. Writing the rotation
composition and the plane meet in PGA makes the propagator one algebra instead
of matrices in the solver, rotors in the upright, and ad-hoc vectors in the
appearance path.

## The concrete step

1. **Boundary plane via join.** Replace the hand cross/dot/unit in the fade
   refinement with `Plane3::through(p_left, p_right, p_up)` — wait, the join
   needs three non-collinear points: centre hit, x-neighbour hit, y-neighbour
   hit. `Plane3::through(a, b, c)` already implements exactly this join.
2. **Ray meet.** Intersect with `Ray3::new(camera, dir)` via the plane's
   signed distance ratio — or equivalently `meet_three` with two planes
   through the ray. Keep the existing degenerate guards (|n·d| small → keep
   the voxel hit).
3. **Gate identically.** The fade stays opt-in (`RHEO_FADE`) and must pass the
   same falsifier as before: holdout improvement without walk regression.
   Measured so far: holdout 23.1 → 22.1, walk MAE 24.0 → 40.8. The PGA form
   must not be adopted on elegance alone — it replaces the arithmetic, not
   the result. If the numbers do not move, the value is uniformity of code,
   and that must be stated as such.

## The larger step this opens (propagator relaxation)

The energy from `tasks_1field.md`:

```
E[F] = Σ_v ‖K_v F − I_v‖²  +  λ∫|∇²ρ|²  +  μ∫|∂ₜF|²
```

Its minimiser is found by relaxation, and relaxation is *local composition*:
each cell updates from its neighbours' observations — a groupoid product, not a
global solve. PGA rotors compose the frames; the plane meet places the
surface; the provenance count (already emitted by the appearance law) weights
each constraint. This is the "work with the flow" form: no per-source solver,
no compositor zoo — one update law whose fixed points are the plane (rank-1),
the volume (rank-n) and the honest silence (rank-0) alike.

## Falsifier

- The PGA boundary refinement reproduces the current fade numbers (holdout
  ≈22, walk not worse than the fade's 40.8) — adopted only if it also does not
  regress; elegance is not evidence.
- The relaxation prototype, seeded from the current density, must not worsen
  the ladder (2 cm 3.5, 21 cm 18.7) on film-run before it replaces anything.

## Risks

- `Plane3::through` normalises internally and returns `None` on degeneracy —
  the guards must map to "keep the voxel hit", never to a default plane.
- PGA in the per-pixel loop costs more than three dots. Measure; if the fade
  path is not in the default render, the cost only applies when opted in.
- Naming discipline still applies: no "sprite/layer/profile" in engine code.
