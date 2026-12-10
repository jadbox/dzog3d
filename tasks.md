# Tasks

> **Live plan.** The archive holds the reconstruction-era ledgers:
> [`docs/archive/tasks-phase9-2026-12-09.md`](docs/archive/tasks-phase9-2026-12-09.md)
> and [`docs/archive/tasks-2026-12-09-pre-1field.md`](docs/archive/tasks-2026-12-09-pre-1field.md).
> Measured evidence lives in [`docs/ledgers/progress.md`](docs/ledgers/progress.md);
> design truth in [`docs/whitepaper.md`](docs/whitepaper.md).

## Mission

Turn a gameplay video into a **playable world**, then prove it is a *world* and
not a reconstruction: one field whose geometry and light are two faces, which
answers an **intervention** — a new light, a body, an opening — with the same
law that lit it before. The video supplies observed support and provenance;
the intervention supplies what no capture can.

The essence is not reconstruction. It is: *one field, many projections.* A
walkthrough shows one projection frozen; an intervention shows the unity.

## Where we are (measured, 2026-12-10)

- **One-command pipeline.** `dzog-gen <video> <out> --work DIR --dense --hfov`
  builds appearance, dense depth, density and the contact surface, and
  `scripts/verify_world.py` gates it. Film-run: observed 4.02, midpoint 3.63,
  provenance 99.6%, 16/16 observers inside the grid, mesh 454k tris.
- **Two faces, one support.** Geometry/collision/shadow from the fused
  surface; appearance from the per-pixel depth fields at that hit. The mesh's
  own 12 cm shading was the detour (43.9 → 3.02).
- **Provenance** is live on the GPU (observed / inferred / unknown tint).
- **Process has its first evidence:** persistence 3.33 MAE vs static 6.34
  (F1 0.52 vs 0.00). Periodicity not established; fixed camera.
- **Honest gaps:** focal is supplied (depth consistency cannot estimate it);
  four view-switch pops in motion; one 3D capture; no human hand-play verdict.

## P0 — The flagship: intervene in an assimilated world

0. **Light plumbing, then reflectance (measured).** The introduced light's
   diffuse contribution does not reach the observed surface (delta 0.08 at a
   light that should read ~0.5; only the specular lobe appeared). Fix (a) the
   plumbing first: residency/occlusion for a light inside a sub-metre world,
   proven with a known lamp and a measured delta. Then (b) `evidence/albedo`
   = radiance / blur(radiance) per view, so a surface has a reflectance to
   light — a general capability shared by authored and assimilated worlds.
   Gate for (b): relighting a reconstructed surface moves it by the expected
   amount and the observed base is not re-graded.
1. **A new light in the observed world — DONE 2026-12-10.** A runtime light
   travels the reconstructed corridor; the footage-derived surface receives it
   with structured shadows. Presentation = observed photo + (lit − unlit),
   which cancels the coarse mesh base and keeps dense-face fidelity. Sheet
   out/992, MP4 out/993, tool `scripts/intervention_sequence.py`. The light is
   additive (a radiance proxy); the reflectance channel (P0.0b) makes it
   physical.
2. **A body in the observed world — blocked, precisely located.** A field
   capsule pushed into the dynamic section changes no pixel in any path
   (observed mesh, plain mesh, density: diff 0.0). The break is renderer-side:
   the dynamic capsule never reaches the section table, so neither the body nor
   its capsule shadow exists. Caller-side attempts were reverted. Next attempt
   instruments the renderer (dynamic generation, capsule count, BVH refit
   trigger), not the caller. Gate unchanged: a moving contact shadow on
   observed geometry, body labelled `predicted`.
3. **The consequence sheet — DONE 2026-12-10.** source | world at that pose
   (MAE 3.81) | world + introduced light | provenance (99.6% measured). Sheet
   out/995, tool `scripts/consequence_sheet.py` (the same command works for any
   bundle and pose). The body panel waits on P0.2's renderer fix.
4. **MP4** of the intervention, `out/` with the next index.

## P1 — One aperture, four consequences (authored)

Open a door once in the authored world: light, GI, collision and sound follow
the same aperture record. Gate: blocking the aperture changes the observed
light, the GI reach and the collision on the same frame, with no per-room or
per-game branch. This is the README's strongest claim and it is fully ours.

## P2 — 2D and 3D as one law

Use a plane world *inside* the 3D field — a screen in the world, or a
side-scroller whose level is a plane support in the same complex. Gate: one
law, one clock, one provenance channel, both contents rendered in the same
frame.

## P3 — The world anticipates

5. **Prediction panel:** the next observation predicted by persistence beside
   the actual, unknown labelled — the engine stating what it knows.
6. **Periodic lag** on a longer window (the v1 search hit its lower bound);
   **moving-camera validity** with a synthetic known pattern.

## P4 — Pipeline maintenance (only what the showcase needs)

7. **Solver-side focal** so `--hfov` stops being required (focal free,
   chosen by cycle closure). Depth consistency is recorded as a negative
   result and must not be retried.
8. **View-switch pops:** a weighted cross-view blend at the Voronoi boundary —
   only if a walking shot shows them.
9. **Second moving-camera capture** — blocked on the user; the one thing that
   turns an anecdote into a capability.

## Not doing

- More holdout-MAE tuning, appearance sweeps, or per-capture variants.
- Per-game scripts, per-genre branches, or containment clamps.
- A prettier walkthrough as the deliverable. The world must *answer* something.
