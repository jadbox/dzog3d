# Generator realism through Clifford relations

*2026-11-21. A design session between John Carmack and Basil Hiley, with the
current `dzog-generators` surface pass as context.*

## Context

The generator now binds world-space surface forms to the corridor:
`CORRUGATED` steel with paint wear/rust, `CONCRETE` with aggregate/stains/cracks,
a dense cage in front of the enamel, and a tactile/drain threshold. The photo
fit is **0.2884 → 0.2489** (+13.71%, 15 moves). The walk viewer projects the
fitted seed once through `observe_scene` and moves the camera over the one
complex.

The remaining gaps are measurable, not stylistic:

| Surface | target hf | fitted hf |
|---|---:|---:|
| gray steel wall | 19.1 | 13.7 |
| red enamel + cage | 126.3 | 56.3 |
| concrete floor | 54.1 | 30.9 |
| ribbed ceiling | 111.3 | 32.9 |

The generator still carries hand-set values that should be *relations*: wall
layer offsets (0.07, 0.09, 0.13, 0.175 m), form pitches (0.15/0.18/0.22 m),
anisotropy weights, and a fixed 70° camera. The question is which Clifford
abstraction removes those numbers and raises measured realism.

## Topics

1. Is the surface layer stack a plane complex whose edges are meets, rather
   than a list of offset boxes?
2. Can the camera and sign projection be measured from vanishing geometry
   instead of fitted by coordinate descent?
3. Can the image's oriented texture propose form pitch/orientation directly—
   a Clifford-valued spectrum—rather than hand-tuned frequencies?
4. Is a Clifford orientation field in the material record worth a shader/layout
   change, or is it ceremony?

## The conversation

**Carmack.** The last pass bought real detail: the cage and concrete moved the
metric without a texture. But I count a dozen magic offsets in one wall. An
abstraction pays rent only if it deletes those numbers and prevents a class of
bug. A plane algebra that gives me the same boxes with prettier notation is
ceremony.

**Hiley.** Then state the whole of which those boxes are parts. A wall is not a
set of objects; it is one distinction with a normal and a stack of parallel
sub-distinctions. A PGA plane is a grade-1 element; two planes meet in a line,
three in a point. The sign face, the rib crowns, the cage bars, and the rails
are projections of one layer stack, not independent props. Their gaps are
translations along the same normal, and their edges are meets. The magic offsets
disappear because thickness is one relation, not twelve.

**Carmack.** Good—but the test is whether the visible seams and z-fighting
improve. I will not accept a plane library that only renames the offsets. Give
me a gate: same or fewer nodes, zero coplanar ties, seams derived from the
stack, and a visual A/B that does not regress. If it cannot meet that, it is a
research note, not the next task.

**Hiley.** The camera is the same argument. The corridor is a one-point
projection; the vanishing point is the meet of the wall/floor lines, and the
horizon is the meet of the vertical wall planes at infinity. The observer is an
idempotent; its frame is recovered from incidence, not fitted as three unrelated
Euler angles. The current fixed 70° and 0.015 pitch are assumptions. Measure
them, and the red segment's inverse projection becomes evidence rather than a
guess.

**Carmack.** That one can pay immediately: fewer camera parameters in the
descent, and a structural error term that is not just RGB. But the fit is
already black-box and robust. I want a synthetic camera with a known fov and a
second photo before I believe the vanishing fit generalizes.

**Hiley.** The oriented texture is the third place. A corrugated wall is a
spectrum with a dominant direction and wavelength. A Clifford Fourier transform
keeps the scalar energy and the orientation as a bivector; a local structure
tensor is its cheap spatial cousin. The generator can read the pitch and
orientation from the image and set `MaterialForm.scale` and its axis. The
concrete floor is the isotropic limit: scalar energy, near-zero bivector. That
is one law for walls, ceilings, and floors, not three hand-tuned constants.

**Carmack.** I like it because it replaces numbers the fit is currently guessing
and it is measurable: surface high-frequency energy, orientation error, fit
total, and cost. But do not add a five-parameter Clifford field to the shader
without a consumer. The current world-space normal already derives the axis for
axis-aligned corridor surfaces. Put the orientation in the *proposal* first; a
shader-side bivector is a later track only if a rotated surface fails.

## Critique

Both voices are right about the plane stack and the camera, but they undersell
the cost. The renderer's cold JIT is already approximately ten minutes on this
stack; a new material orientation record would touch the 96-byte synthetic
layout and every pipeline. That is not a same-day change. The spectral proposal
is the cheapest high-value step because it needs no shader change: it only
sets existing `MaterialForm` fields from measured image evidence.

Both voices also missed that the current surface forms are *already*
world-space and general. The next gain is not more noise; it is choosing the
right pitch, orientation, and layer thickness from the evidence. The cage and
concrete pass proves that geometry and world-space tone move the metric more
than extra octaves.

The plane stack should therefore be a **measured refactor**, not a rewrite:
introduce the plane/meet primitive in `rheo-algebra`, use it for the wall layer
stack and the camera vanishing solve, and keep the existing panel projection.
If the refactor does not delete offsets or reduce seam errors, stop.

## What changes

- **GEN-C1 — vanishing-camera fit.** Add PGA/P2 line-meet helpers; recover
  yaw, pitch, and fov from the corridor's vanishing lines; replace the fixed
  70° camera and the independent yaw/pitch descent where the evidence is
  structural. Gate: synthetic camera recovery, second-photo stability, and a
  lower structural edge error.
- **GEN-C2 — Clifford spectral form proposal.** Add an oriented structure
  tensor/Clifford Fourier probe in `rheo-algebra`; for each surface mask return
  scalar energy, bivector orientation, coherence, and peak pitch. Bind those to
  `MaterialForm.scale`/orientation and the generator's corrugation pitch.
  Gate: surface hf and orientation error improve on the photo and on a second
  photo; fewer hand-set form constants; no shader-layout change.
- **GEN-C3 — layered section plane complex.** Add `Plane3`/meet/join to
  `rheo-algebra` and express the right-wall stack (steel, enamel, ribs, cage,
  rails) as one normal stack. Gate: derived seams/edges, zero coplanar ties,
  no increase in panel count, visual A/B non-regression.
- **DZOG-R1 — oriented form record (research, gated).** Only if a rotated
  surface cannot be served by the plane normal: add a material orientation
  bivector/rotor and a measured consumer. Deferred until a fixture fails.
- **Cold-JIT budget.** The surface forms increased the shader compile. Keep the
  5-minute test-cap task ahead of DZOG-R1; a new material record must not land
  before the shader is split or the cache is warmed in-process.

## The falsifier

On two photographs (the container walkway and a second corridor with different
fov and corrugation), the spectral proposal must reduce surface orientation
error and high-frequency residual while the fit total improves or holds. The
vanishing-camera solve must recover a synthetic fov within 2° and reduce
structural edge error. The plane-stack refactor must remove at least half of the
wall layer offsets and produce no new coplanar ties. Any failure rejects that
track; it does not get a second abstraction.

## Executive overview

The generator's next realism gain is **evidence-driven form**, not more
hand-authored detail. Clifford geometry gives one lawful description of a wall
as a plane stack and of the camera as an incidence idempotent; a Clifford
structure tensor gives one lawful description of oriented surface texture. The
cheapest useful step is the spectral form proposal (no shader change), followed
by the vanishing-camera fit; the plane-stack refactor is worth doing only if it
deletes offsets and seam bugs. The oriented material record is deferred until a
fixture proves it is needed. The engine remains one complex, one clock, one
provenance channel; these are projections of the same support, not new object
systems.
