# Review: demo3d tears, walls, and the one relation

## Context (numbers from this tree)

- The cloth is a 48×42 shell, one clamped top row, in world coordinates after
  the flow work. Four heavy shots at 1280×720: `failed 333`, `intact 3629`,
  `fragments 151`, `pieces 4`; per-shot p95 `render 28.89 → 24.19 → 24.32 →
  24.77 ms`, `step 6.59 → 2.10 → 2.07 → 6.33 ms`, `prepare ≤ 1.68 ms`,
  `upload ≤ 4.13 ms` (`--stress 4 --heavy`). The 720p sequence does **not**
  reproduce the reported collapse.
- The close-up `out/demo3d_cloth_hole.png` shows the brick behind the fabric
  only in thin gaps; the tear is filled by dark fragment triangles held at the
  hole. The ball severs **structural** links, but the shear and bending links
  across the same cut are still solved, so a patch classified as free is
  physically held taut. Physics and mesh disagree.
- The mesh rule now is: a face touching a failed structural link is a hole; a
  face in a component without a clamped sample is a fragment. That removed the
  half-cell sliver lattice, but the mesh recomputes connectivity while the
  solver silently uses a different relation.
- Brick room walls are static observed panels. Only the wood wall and the
  ceiling are `Shell` matter sections; `Shell::breach` + `release_matter_support`
  have no brick instance.
- `--bot` fails at `bot_settle`: max sample speed **0.0348 m/s** after 600
  steps against a fixed **0.02** threshold, on a cloth with 131 failed links
  and a persistent ~5 cm z bulge. That is a torn flap's micro-motion, not a
  failure to settle; the magic threshold is the wrong instrument.
- The wind gate is measured but uncommitted: cloth |z| **1.889 m** with one
  `FlowChart`, **0.000** without, settling to **0.138 m** with max step
  `0.0103 → 0.0008 m`; p95 21.21 ms at 960×720 close, 17.66 ms wide.

## Topics

1. Is the transparent-hole failure a mesh bug or a relation bug?
2. Can brick walls break without a second wall renderer?
3. Is the reported slowdown real, and what would prove its cause?
4. What is the one method for "torn" — and what is the minimum metric for
   settling a torn section?

## The conversation

**Carmack.** Start with the contradiction. The renderer already drops the
faces; the picture still shows debris in the hole. That means the sim and the
mesh disagree about what is connected. Look at `solve`: shear and bending links
do not check whether their endpoints are still in the same structural
component. A structural cut fails the explicit springs; the diagonal shear
still pulls the "free" patch back. You are drawing a hole the physics does not
have. Fix that first. It is one predicate, not a new system.

**Hiley.** And it is not a predicate to bolt on; it is the definition of the
section. A link is a relation between two samples. When the structural relation
is severed, the composition is undefined, not weak. That is the Brandt
groupoid in the small: `[ab]·[bc]` exists only when `b` is the target of the
first and the source of the second. A shear link across a cut is a composition
with no shared target. It should not be solved. The same label must decide the
surface: the face is a face of the section only when its four relations hold.
Solver, mesh and release should read **one connectivity record**, computed once
per step after damage.

**Carmack.** Cost it. Union-find over ~2,000 samples and ~8,000 links is
microseconds once per step. It replaces the mesh's own union-find and the
release function's boundary scan. Fewer passes, one truth. The cloth then needs
the support it currently refuses: `FieldProjections::step` passes `None` for
shells, so a fallen shard has no floor. Give the cloth the one support. The
shard lands, the hole stays open, and a resting shard can stop updating. That
also gives you a real answer to the slowdown: right now every piece carries the
clock as its generation, so nothing ever proves it is at rest. Make generation
content-addressed — positions, labels, topology — and a settled section stops
rebaking.

**Hiley.** Careful: the floor is not a new relation either. It is the same
`FieldSupport` every projection already reads. The boundary of a torn section
is the support, not a debris rule. The metric follows: `max |v| < 0.02` is a
slice of one state with a number attached. A torn flap is allowed to move; what
must be true is that its motion *decays*. Measure the ratio to the peak sample
speed after the impact, or the held body alone. The whole has a rate; do not
freeze one number.

**Carmack.** The walls are the bigger scope. A brick panel in front of a static
brick wall is theatre: you breach the panel and see the same wall behind. To
see through, the visible wall has to be the section, and the section has to be
what the support says is there. The support already has the cells and the
release path. Build each room wall as a `MatterFrame` slab over those cells; a
released cell is a hole. No wall shader, no projectile branch. The static room
mesh becomes the GI/light proxy, not the visible boundary where a matter wall
covers it. That is one method: wall, ceiling, floor, water are frames.

**Hiley.** Then ask the hardest case now, not later: a hole at a corner, two
holes meeting, a hole beside the door aperture, a wall shared by two rooms.
Those are why the wall must be derived from the support rather than authored
as a quad list. A corner is where two frames meet; the support cell is already
the invariant. If the wall needs a special code path at a corner, the frame is
wrong.

**Carmack.** And do not fix the slowdown before you can see it. The 720p stress
is flat: 28.9 to 24.8 ms p95 over four shots. Run the production path at
1080p, interactive and recorded, one/two/four/eight shots, and count generation
changes and rebakes. If the flat sequence holds, the report is resolution or the
player path, not the tear. My bet is on every-frame generation, but that is a
bet; instrument it.

**Hiley.** One more: the cannonball and the arrow are one coherent mode; the
brick and the cloth are one material record; the shard is a component of the
same shell. Adding a `DebrisBody` or a `WallBreaker` would be the Cartesian
mistake. The only new record this work needs is the connectivity record.

## Critique

- **Both voices are right about the mismatch and too confident about the
  cost.** The stress numbers refute a monotonic 720p collapse, so the user's
  report must be reproduced on the production path before claiming (c). Record
  the failing configuration, or the fix is a guess.
- **The wall change is large.** Replacing the visible room boundary with matter
  sections touches the observed/BVH path, not just `scene.rs`. Budget it as a
  feature, not a bug fix; the first gate is one wall, one hole, one support
  release, one capture.
- **The groupoid language is exact here only in the partial-composition
  sense.** Do not dress the contact or GI in Clifford algebra; the useful
  claim is narrow: relations across a cut are undefined.
- **"Content-addressed generation" needs a quantization rule.** Positions jitter
  at the solver's tolerance; hash at the renderer's geometry resolution or the
  generation will churn anyway. Measure before tuning the quantum.
- **The settle ratio needs a reference that is not the first frame.** The peak
  after impact is the honest denominator; the pre-shot rest state is not.

## What changes

1. **One connectivity record per shell.** After damage, compute `label` and
   `held` once. All structural/shear/bending solves skip links whose endpoints
   differ; the face walk and fragment set read the same record; release reads
   it. Delete the duplicate union-find and the boundary-based held rule.
2. **The cloth reads the one support.** `step_in_field(..., support)` for the
   shell projection, so torn components land instead of falling forever. No
   debris body.
3. **Content-addressed section generation.** A piece's generation is a hash of
   its quantized geometry and label set, not the clock. A resting shard stops
   rebaking. Measure the change on the shot sequence.
4. **Walls become matter frames.** One `MatterFrame` per room wall over the one
   support; a released cell is the hole; the static room mesh is only the GI
   proxy. First gate: one brick wall, one cannonball, see-through capture,
   `--breach` unchanged.
5. **Settle is a decay ratio**, not 0.02. `--bot` records the peak and the
   residual; pass when the residual is a small fraction of the peak.

## The falsifier

- A heavy shot leaves **zero** solved links across the cut (assert in a unit
  test); the close capture shows the brick through the fabric; the shard rests
  on the floor (support), and the cloth's held body comes to rest.
- A cannonball opens a brick wall and the backdrop is visible through it; the
  same `Shell::breach` and support release serve wall, ceiling and wood; no
  wall-specific shader or projectile branch.
- A shot-sequence p95 at 1080p does not grow monotonically, and a resting
  section's generation stops changing.
- If any of these needs an `if cloth`, `if brick` or `if ball`, the design is
  rejected.

## Executive overview

The tear is not a triangle problem; it is a relation problem. The shell
currently has two truths about what is connected: the structural links that
damage severs, and the shear/bending links that keep pulling. One connectivity
record, read by every consumer, is the unifying fix and the reason the hole will
finally be transparent. The same record makes the fragment a genuine component,
lands it on the one support, and lets a resting section stop rebaking. Brick
walls are the next frame of the same policy, not a new breaker: author the
visible wall as a matter section over the support, and a released cell is the
hole. The reported slowdown is not reproduced at 720p; measure it on the
production path before touching it, and prefer the content-addressed generation
as the principled fix. The order is: connectivity, support, walls, then polish;
the falsifiers are a see-through hole, a see-through wall, a flat shot-sequence
p95, and a decaying settle ratio.
