# 2026-11-21 — Generator v2: the implicate lift

## Context

The renderer is field-first. The generator is not. Today it is a **named-object
grammar** — corridor, room, home — fitted by a scalar descent to one image.
That produced a lawful walkway family (`CAL-WALK`, 0.2367) and a bridge
mismatch (0.3544, girder called a ceiling). The next step is not another family
constant; it is a generator that infers **relations** and lifts them into the
same Field–Region Complex.

The concrete target: **turn a 2D game frame into a 3D world without extracting
sprites, tiles, or a bitmap texture.** The frame is evidence of a projection;
the generator infers the projection and the relational scene, then renders the
3D world back through that camera. Free-roam is the proof that the world is
real, not a textured plane.

## The decision

Do we run `CORPUS-1` on the current named-object grammar, or build the
**generator v2 implicate lift** first?

**A. Corpus first.** Test the current grammar across families. Cheap, but it
tests a family-specific object list; it will confirm the bridge mismatch and
tell us little about a general generator.

**B. Lift first.** Build the inverse-projection platform: evidence graph →
depth order → 3D field/region lift → projection gate. Then `CORPUS-1` tests a
generator that is actually general.

Choose **B**, with a small first slice. `CORPUS-1` stays the gate after the
lift’s first measured pass.

## The conversation

**Carmack.** “No pixel extraction” must mean something measurable, or it is a
slogan. The trivial generator copies the 2D frame onto a plane; it matches the
frame perfectly and collapses the moment you move. So the gate is: beat the
textured-plane baseline on a 2D round-trip **and** survive free-roam. One frame,
one camera, one measured lift. Do not start with an ontology of everything.

**Hiley.** The plane is the Cartesian trap: it treats the image as a surface in
a container. The image is a **projection of relations** — occlusion, support,
contact, aperture, motion — not a heightfield of pixels. The generator should
infer a **depth order** (a partial order of distinctions), not a per-pixel depth
map. Geometry is then an explicate choice constrained by that order and the
camera, exactly as the renderer’s surfaces are explicate projections of the one
field.

**Carmack.** Fine, but the depth order has to be falsifiable. If two different
lifts explain the frame equally well, the evidence does not determine the
depth; label it `Unknown` instead of inventing a corridor. And the 2D frame’s
colors are evidence, not a texture — a pixel may be explained by a field
projection, not by sampling the source.

**Hiley.** That is the provenance rule doing real work. The lift is a
**section** of the one Field–Region Complex, not a second world. A side-scroller
has a ground distinction, platforms, a parallax layer, and movers; a top-down
game has a floor, walls, and a grid; a 3D photo has its own camera and
apertures. The same evidence graph and lift, many lawful projections. No game
name in the code.

**Carmack.** Then name the first slice. One side-view frame, a ground plane, a
few vertical extrusions, a camera. Render it back; compare the region masks and
edges. Move the camera; if the world collapses to a billboard, fail. If it
holds, add one more frame from a different family.

## The architecture

```text
source frame / video
      │  evidence: oriented regions, occlusion/T-junctions, contact,
      │  colour/chroma, motion, shading/shadow, perspective
      ▼
EvidenceGraph  ──  regions + adjacency + occlusion order + support + movers
      │            (observed evidence, confidence, provenance)
      ▼
DepthField     ──  a partial order / depth potential per region, not a pixel map
      │            ambiguous cues stay Unknown
      ▼
Implicate Lift ──  one Field–Region Complex:
      │            distinctions [A,B], apertures, boundary planes,
      │            material forms, sources, provenance; camera class
      ▼
Unfold         ──  render through the inferred camera
      │            compare relations: masks, edges, occlusion, parallax
      ▼
Projection gate ── 2D round-trip + free-roam coherence + provenance audit
```

The generative pair is the generator’s analogue of the renderer’s commutator /
anticommutator:

- **Enfold** (inverse): evidence → relational field, depth order, camera.
- **Unfold** (forward): field → render → projected relations.
- The residual updates **relations**, not pixel colours. A per-pixel photometric
  fit is the Cartesian fallback we are replacing.

## Depth perception without a depth map

Cues, fused into a **per-region depth order** with confidence:

- occlusion and T-junctions (who is in front),
- ground contact and support (what rests on what),
- perspective / vanishing lines (camera class and scale),
- relative scale and texture gradient,
- shading and shadow direction,
- motion parallax (video; the strongest cue when available),
- atmospheric/colour perspective.

The output is a **stratification**, not metres everywhere. Metric depth is
asserted only where the camera/projective constraints fix it. Ambiguity is
`Unknown`, not an invented corridor.

## 2D → 3D without pixel extraction

- The 2D frame is a **projection**, not a texture. The generator infers the
  camera class (orthographic side, top-down, perspective) and the support
  relations.
- The lift builds 3D distinctions — ground, walls, platforms, movers — that
  project back to the frame’s regions.
- The source pixels are **Observed evidence** for the projection; no sprite or
  tile is cut, uploaded, or sampled as the 3D surface.
- **Free-roam is the falsifier.** Move the camera; the scene must show lawful
  parallax, occlusion, and lighting. A textured plane fails immediately.
- The same lift serves 2D and 3D: a side-scroller is a section/lift of the one
  Field–Region Complex; a 3D photo is a different projection of the same kind
  of relations.

## What changes

1. **`GEN-V2` before `CORPUS-1`.** Build one measured lift slice; then the
   corpus tests a general generator.
2. **EvidenceGraph**: extend `propose_regions` with adjacency, occlusion order,
   support/contact, motion, and provenance.
3. **DepthField**: a per-region partial order with confidence; no pixel depth.
4. **Lift**: one side-view 2D frame (breakout first; SMB3/Pac-Man next) into a
   3D Field–Region Complex with a ground, extrusions, movers, and a camera.
5. **Projection gate**: render back from the inferred camera; compare region
   masks, edges, and occlusion; then free-roam. Beat the textured-plane
   baseline and keep provenance clean.
6. **No bitmap assets, no sprite extraction, no per-game branch.** Material
   forms and colours are inferred; observed evidence is labelled.

## The falsifier

- **Plane baseline:** if the lift does not beat a flat textured plane on the
  2D round-trip at equal total, the depth is invented; reject.
- **Free-roam:** if the world collapses or shows billboard parallax when the
  camera moves, the lift is not a field/region complex; reject.
- **Provenance:** if a 2D pixel is explained only by sampling the source image
  as a texture, “no pixel extraction” is false; reject.
- **Generality:** if the second family needs a new branch or a new constant,
  the platform is not v2.

## Executive overview

The renderer already has the one support, one camera, one provenance channel.
The generator v2 is its **inverse**: infer relations from a projection, order
them by depth, and lift them into the same Field–Region Complex. The first
measurable slice is a side-view 2D frame lifted to a 3D room that re-projects
to the frame and survives free-roam, without cutting a single sprite. That is
the path from a corridor fitter to a procedural world generator for anything —
2D or 3D, game or photograph — with Hiley’s order: relations first, geometry as
an explicate projection.
