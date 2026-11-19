# Review: tenure, apertures, and the wall that became a section

## Context (numbers from this tree)

- The shell face rule is now one policy: a face touching a severed structural
  link is a hole; a component without a held sample is a fragment. The old
  half-cell split is gone, and the engine tests were rewritten to assert the
  cut, not the sliver (`221 + 11 + 1` engine, `148` renderer, `6` play pass).
- Shear and bending links are solved only inside a structural component. That
  is what makes a torn shard free; it also means the cloth no longer shreds
  when the material is tough. Cloth material: `yield_strain 0.05`,
  `fracture_energy 1e6`.
- The back brick wall is a `Shell::slab` in `BRICK_FRAME`, 40×24, kind-3 brick
  synthetic material. A cannonball opens 12 failed links and a four-face hole;
  the ball keeps its coherent mode and continues through, so the hole is not
  plugged (`--wall`: first `(1, (12, 1788, 2, 4))`, second unchanged).
- The wood, ceiling and wall share `contact_capsule` + `breach` +
  `release_matter_support`; the wall is the first brick instance.
- The cloth pieces are now one held piece + one free piece, not one piece per
  crack island (`pieces 4` after four heavy shots, `render p95 27-28 ms` at
  1280×720; `--look` 30.08 ms at 1920×1080 for the clean room).
- The 1080p heavy sequence still grew `42 → 56 ms` before the tough-cloth
  change; after it the 720p sequence is flat `27.4 → 26.6 ms`. The production
  sequence after the change has not been re-measured.
- Through a hole the renderer shows the far side's brick at a smaller scale
  and a dark patch, not a lit room. The hole is physically open; the missing
  relation is the **aperture** (view/GI residency), plus the cut edge has no
  thickness.

## Topics

1. Is the connectivity record truly one truth, or does the release path still
   keep a second tenure?
2. How does a breach become a *relation* the renderer and GI can read, rather
   than a mesh edit that leaves a beige far wall?
3. What is the next minimal set of changes that makes walls, cloth, fire and
   water one policy?
4. Which of the current changes are content, which are optimization, and which
   are hacks?

## The conversation

**Carmack.** Start with what is still split. The solver reads `connectivity`,
the surface reads it, and `piece_tris` reads it — good. But
`release_detached_components` still decides tenure by “does this component
touch the slab's outer grid row?”, and the wood is clamped on every sample
until that scan unclamps it. That is a second truth: the renderer says a shard
is free, the solver's clamped mask says it is held, and a boundary scan
reconciles them. Clamp the wood's frame, not the fill. Then an interior
component has no clamped sample by construction, `held` is the one tenure, and
the release scan and the rigid-fall key disappear.

**Hiley.** Yes. The frame is the boundary relation; the interior is held by
the field, not by a flag on every sample. A section is a region with a
boundary, not a set of atoms each marked “held”. Once you say that, the same
`held` label answers the solver, the mesh, the shard, and the debris. The
groupoid is the components; the frame is the unit of the section.

**Carmack.** The second split is visibility. The wall is open, but the renderer
has no aperture. The observed pages behind the hole are not admitted by the
portal graph; the ray lands on a far wall or a fallback and the user reads
“beige”. A hole in the support is an aperture relation. Mark the opened cells
in `FieldSupport` as apertures, and let the same support drive portal
residency, GI admission and view selection. No `HolePortal` object.

**Hiley.** And the aperture is exactly the partial composition: before the
breach, the wall cells are not arrows between the rooms; after the breach they
are. The same support cell changes its relation. The renderer should not have
a second portal list authored by hand; the authored portal is an observed
aperture, and a breach is an inferred one. One provenance channel, one
occupancy record.

**Carmack.** The cut edge is the third. A 0.12 m brick wall with a paper-thin
hole cannot read as thickness. The section already carries `thickness`; emit
the severed boundary as a rim quad along the normal, with the same material
and a darker interior. One method for brick, wood, cloth and ceiling. For the
cloth the rim is millimetres, but a small fray/backface darkening is the same
datum. The rim also gives the GI a place to put the inner shadow.

**Hiley.** Then do not call the rim a “brick edge”. It is the section's
boundary closing into its own thickness, the same closure the water uses for
its thin volume. If a material needs a different rim, that is a material
record, not a code path.

**Carmack.** Cost the rest. The static wall and the dynamic cloth share one
`set_dynamic_pieces` call. The wall is published only after `brick_hits > 0`,
otherwise the static panel is the proxy; that is a provenance swap, but the
boolean is in the scene. The cleaner design is: every room boundary is a matter
section; the static panel is the observed proxy when the section has no
dynamic state. A breach flips the proxy by provenance, not by a wall-specific
counter. And split the static pieces from the moving cloth in the dynamic
section, or every cloth frame rebakes the wall.

**Hiley.** The active set is the projection. A static wall is an active element
that does not change; it should not be re-projected because the cloth moves.
That is one active set with per-piece validity, not one global generation.
Content-addressed generation is the honest clock for a piece at rest.

**Carmack.** The lighting choices are content, not engine: the clean room is
30 ms at 1080p, and it looks like a checkerboard with lamps. The floor and
ceiling are the same high-contrast checker; the targets blend into the brick;
the lamp globes have no pool or halo; the outdoor portal is a flat gradient.
The hole's far wall is the same brick as the near wall, so its smaller scale is
the only depth cue. Make the side room a different material and light it; the
hole then reads. That is not a hack; that is the scene having a far side.

## Critique

- **The release-path split is real and cheap to remove.** Frame-only clamping
  will change the wood's sag and the spall timing; gate it on `--wood`,
  `--breach`, `--bot` and the engine tests. If the wood needs all-clamped for
  rigidity, that is a material/section property, not a second tenure rule.
- **The aperture is a renderer contract change, not a scene toggle.** Marking
  support cells free today only helps the projectile; the view/GI portal graph
  still has authored rectangles. Do not fake it by widening the authored door
  portal. The gate must show the side room's parallax and light through a hole,
  not a beige plane.
- **The rim can blow the dynamic triangle cap.** The cloth is 4,032 faces and
  the wall 1,794; a bad tear can add hundreds of rim quads. Budget the rim at
  the cut only, and measure the cap. The old half-cell split was removed for
  this reason; do not reintroduce slivers.
- **The tough-cloth constant is a material choice, but it was chosen under a
  demo gate.** Record it with a falsifier: a real fabric of this areal density
  should not shred from one edge shot, but a pre-torn sheet should still run.
  If a game needs a fragile flag, it is a material record, not a code branch.
- **The ball's `cross_section` is a legitimate new field, not a hack.** The
  equal-mass sphere conflated mass and shape. Keep the presentation radius
  separate only if the visual ball must differ; do not add a second hidden
  radius to make a screenshot pass.
- **The `brick_hits` proxy swap is the one temporary hack.** It is acceptable
  for this demo only if it is recorded as a provenance handoff and replaced by
  the support-owned occupancy in the next step.

## What changes

1. **Frame tenure.** `matter_shell` clamps only the section's frame; retire
   `release_detached_components` and `released_components`' boundary scan;
   `connectivity.held` is the one tenure for solver, mesh, shard and wood fall.
2. **Support apertures.** `FieldSupport` gains an aperture occupancy for a
   released cell; the renderer's portal/view/GI residency reads the same
   support. A breach is an inferred aperture with provenance.
3. **Section rim.** Emit the severed boundary as a rim of the section's
   thickness; one method for wall, wood, cloth and ceiling.
4. **Backface shading.** Thin sections flip the normal and darken the back
   face; the cloth's shards and hole edge read as fabric, not paper.
5. **Static/dynamic split.** Per-piece validity and content-addressed
   generation; a moving cloth does not rebake the wall. Gate at 1080p over
   1/2/4/8 shots.
6. **Scene quality, not engine:** break the checker monopoly (floor stone,
   ceiling plaster), add lamp pools/halos, vary brick albedo and mortar, give
   the side room a distinct material and a light, fade the cloth weave with
   distance, and frame the targets against the wall instead of blending them.

## The falsifier

- A brick breach is a **see-through aperture**: the side room behind it is
  resident and lit, with correct parallax; a close capture is not a beige
  plane. The same for a cloth hole, which shows the wall behind at the right
  scale and shadow.
- A section's held body settles while free shards land on the one support;
  no link is solved across a cut (unit test).
- After 8 shots at 1080p, p95 does not grow monotonically, and a static wall's
  generation does not change while the cloth moves.
- A corner wall breaches without a corner branch; a floor hole works with the
  same frame. If any needs `if wall`, `if cloth` or `if ball`, reject.

## Executive overview

The engine is on the right path: the cut, the contact, the breach and the
section are one policy, and the brick wall is the first proof outside the
authored pair. What remains is not more features but the last two truths: a
section's tenure is still partly a filled clamp mask, and a hole is still only
a mesh edit rather than a support aperture the renderer and GI can see. Fix
those, add the section rim and backface, split static from moving pieces, then
polish the room's materials and light. The next demo should show a hole as a
place you can see into — the wall's thickness, the room beyond, its light and
parallax — because that is what "one field" means to the eye.
