# The section law stops at the cloth and the wall

**Date:** 2026-11-18. **Scope:** the cloth component split, the cannonball
impact, the material pool, and the GI providers, reviewed against `one
FieldFrame, one FieldSupport, one active set, one provenance` and the section
law in `docs/dzogplan.md` §3.9/§14. **Status:** review and design decision; the
changes are sized and gated below.

## Context (what is true now)

- **One structural path holds.** Pages, GI bricks, charts, lights, materials,
  probes, and sections resolve through one `ActiveSet` and one frame; `trace`
  serves camera, shadow, GI, and caustic queries. The section table is a
  storage relation; the material pool is an LRU active set; a chart is a
  logical material index. `demo3d`, breakout, and the combined scene each
  build one `FieldComplex`.
- **The cloth now splits into components.** `Shell::components()` is a
  union-find over non-failed structural links; a clean synthetic cut yields
  two components and the freed rows fall under the one gravity
  (`a_cut_releases_a_piece_under_the_one_gravity`). The banner tear yields six
  components (one large, five torn-edge islands) and 21 fragment faces.
- **But the pieces are not sections.** The renderer receives **one**
  `dynamic_mesh` whose triangles are the disjoint components. Each piece has
  bounds and simulates independently, yet there is one page-root range, one
  generation, and one provenance for all of them.
- **The cannon cannot dent the wall.** The cannon and arrow share
  `ProjectileSection`, the material pair, and the blocked-cell support rule;
  the bot hits the wood. But the wood is only a blocked support cell: it has
  no `UniaxialState`, so the impact embeds and stops. The cloth has a damage
  state; static matter does not.
- **GI is one form volume** fed by mesh triangles, implicit capsule shells,
  charts (logical material indices), and an observed-mean base. The form is
  invariant across mesh and capsule within 0.018 wall `R/B`. Emissive
  capsules/spheres derive lights; an emissive **mesh** has no derivation.
- Measurements: 140 renderer / 208 engine tests (one portal test is flaky
  under parallel load, passes alone); demo3d outdoor 16.7–18.5 ms; banner
  26.97 ms at 1080p.

## The decision

**Does a stable piece of matter become a section instance, or stay a region
inside one mesh?** Today the answer is: the page/light/material strata are one
active set, but a torn cloth piece and a dented wall are not sections at all.
The same seam appears twice — the cloth split and the cannon impact. The
positions below are the two strongest readings.

## The conversation

**Carmack.** Look at what the split actually needs. The sim already has the
components and the pieces fall. What is missing is a **renderer instance per
piece** so the report can say "3 pieces, each with a frame key". That is the
section table you already built: an instance is a template index, a base, a
count, a frame. Publish one instance per cloth component and give each a page
root. Cost: N small meshes, one refit per changed piece, no new traversal. The
alternative — one mesh with disjoint islands — is what we have, and it cannot
label or cull a piece independently.

**Hiley.** Then be precise about what a component is. It is not an object the
tear creates; it is a **stable pattern of the relation**. The failed link is a
severed relation, and a component is an idempotent projection of the remaining
graph. The union-find is the right computation, but it belongs in the section
layer: each component is a template instance of the same material and damage,
with its own frame bounds. If the component list is only a renderer-side mesh
split, the field has two notions of "piece": the shell's and the renderer's.
That is the Cartesian seam.

**Carmack.** Agreed on one owner. The shell computes the graph; the section
table carries the instances. The renderer does not need a second connectivity
rule. But cost the wall: a static block as a matter section with damage state
means every wall cell gets a constitutive state, and a projectile contact must
write strain into it and trigger a geometry update. That is more than a mesh
split. Is it the same UniaxialState the cloth uses? If yes, the code is one
law and the cost is a per-section state and a refit; if no, don't build it.

**Hiley.** It must be the same record. The wood and the cloth are two
boundaries of the same field; `MaterialSection.damage` is already the
constitutive state. A wall impact is a strain into the contacted cell, read by
the same `UniaxialState`; a fracture is the component split of the wall
section, exactly as the cloth tear is the component split of the sheet. The
cannon then "dents" and "breaks" by the law the cloth already uses, not by a
new destruction system. The renderer's part is only the instance range and the
provenance label.

**Carmack.** Then the order is: (1) instance-per-piece for the cloth, because
it is one table and one refit and the shell already has the components;
(2) static matter sections with the same damage state, because the cannon
needs a target that is matter, not a blocked cell; (3) the emissive mesh
derivation, which is an emission scan of the section templates — the same rule
as the capsule, no new light path. (4) Re-measure the quiet p95; the last
numbers are under load and I will not certify them.

**Hiley.** One caution. Do not let "piece" become a new type. A piece is a
component of the intact relation; a torn face is that relation's boundary.
The idempotent is the projection that keeps a connected region; the template
and material stay the whole's. If the code starts branching on "cloth piece"
versus "wall piece", the seam has moved, not closed.

## Critique

- **Carmack is right about the cost and the order.** Per-piece instances are a
  table projection and a refit, not a new renderer. The wall's damage state is
  the expensive item and should follow, not lead.
- **Hiley is right that a component is a projection, not an object.** The
  current `components()` is a shell-side helper; the renderer's one mesh means
  the piece is invisible to the active set and the report. Moving the
  component list into the section layer closes that.
- **Both missed the support/geometry relation for the wall.** A dent is not
  just a state; it must change the boundary geometry that the support and GI
  see. That is the same data-range update as the breakout block removal, and
  it must be one update, not a mesh rebuild.
- **Both missed the report.** A piece's provenance and frame key must appear
  in `RenderReport`/the frame audit, or the split is again only a picture.

## What changes

1. **Per-piece dynamic instances.** The shell publishes its components as
   `SectionInstance`s (template = cloth material, base/count = the piece's
   triangle range, frame = the piece's generation). The renderer draws each
   through the existing page-root/section traversal; the report carries the
   piece count and each piece's bounds. No second connectivity rule.
2. **Static matter sections with damage.** A wall/wood section carries the
   same `MaterialSection.damage`/`UniaxialState` as the cloth. A projectile
   contact writes strain into the contacted cell; the dent updates the
   section's geometry range (refit, not rebuild); a fracture releases debris
   by the same component split. The cannon and arrow keep one contact law.
3. **Emissive mesh derivation.** A mesh section whose material emission × area
   exceeds the floor derives a light with the existing rule; no per-game scan.
4. **Quiet p95.** U14.5 is certified only on a verified idle machine, with the
   load recorded.

## The falsifier

- **Piece instance:** cut a sheet; the report must list **N pieces**, each with
  its own bounds and frame key, and the renderer must draw them through the
  same section traversal. A single `dynamic_mesh` range fails the test even if
  the pixels look right.
- **Wall matter:** fire the cannon at a wall section; a dent must appear as a
  `UniaxialState` strain at the contact cell and a geometry update, and a
  second impact at the same cell must accumulate (or fracture) by the same
  law as a cloth link at the same strain. An embed-only result fails.
- **Emissive mesh:** a tessellated emissive mesh above the power floor must
  tint a neighbouring surface exactly as the equivalent capsule does
  (form invariance across representations, as `gi_form` already shows for
  albedo).

## Executive overview and insights

The engine's active set and section table are now the one method for pages,
lights, materials, charts, and static sections. The two newest features expose
where that method stops: a torn cloth piece and a cannon-hit wall are still
regions of a mesh, not instances of the one relation. The correction is not a
new system; it is to let the shell's components and the wall's damage state be
**section instances** in the table the engine already has.

Hiley's reading gives the rule: a piece is an idempotent projection of the
intact relation, not a new object; the template, material, and damage stay the
whole's. Carmack's gives the order: per-piece instances first (cheap, one
table), static matter damage second (the real cost), emissive mesh third, and
no p95 claim until the machine is quiet.

The immediate work is therefore one table projection and one report field, not
a cloth engine and not a destruction engine.
