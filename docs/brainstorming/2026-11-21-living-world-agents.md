# Living worlds: agents as section laws, not meshes

## Context

The generator now has a section IR and a clock. `build()` compiles a
`SectionSet` into one `RoomScene`; `RoomScene.projections.clock` is the one
time; the renderer consumes panels, capsules, spheres, field charts, optics,
sky and portals. The autumn path already emits trunks as capsules and foliage
as 220 leaf panels plus 14 spheres. People exist in the photograph only as
distant figures; nothing in the generator represents them.

The renderer never branches on `Actor`, `Cell`, or `Sprite`. Identity is
provenance. That is the property to preserve as the worlds get complex.

The question: how do trees, people, and other living things enter the same
support without importing meshes, and without turning the generator into an
object registry with a `Tree` class and a `Person` class?

## Topics to discuss

1. What is an "agent" here: a mesh substitute, a generator, or a stable
   pattern of relations?
2. Which parts should be sections (capsules, panels) and which should be
   field charts (density, transmission, wind phase)?
3. How does one photo or a short video seed agents without a manual rig?
4. Where is the line between an animating level asset (wall torch) and a free
   agent (enemy) if the renderer must not know the difference?

## The conversation

**Carmack.** Start with cost. A tree as individual leaves is hundreds of
sections per tree per frame; a crowd is worse. You already hit the sphered
upload cap at 32 and silently lost half the canopy. If the plan is "emit more
sections", it dies on the first forest. The renderer has field charts: a
canopy should be one chart with a leafy boundary and a wind phase, plus a few
capsule branches for silhouette. A person is the opposite: a capsule chain is
cheap and reads at distance. Pick the representation by screen-space evidence,
not by object type.

**Hiley.** The tree is not a mesh with leaves attached; it is a stable pattern
of branching and flux. The agent is the *law* that keeps the pattern stable,
not the geometry. Let the agent carry a small program: branch, repeat, chain,
drift, anchor. A tree is branch composed with a leaf field; a person is chain
composed with a gait phase; a hedge is repeat; a lamp is repeat plus a source.
The renderer receives only the projections. Identity is the agent's provenance
and its law, never a type branch in the shader.

**Carmack.** Fine, but a "law" that is a different Rust function per object is
the same object registry with better words. Make the laws a small closed table
of operators with data parameters, and let an agent be a program over them.
Then a new creature is a new program, not a new renderer path. And keep the
snapshot honest: a still photo gives one phase. The gait and the wind are
*inferred*, so label them. A video gives the phase and period; that is the
only way the motion is observed rather than invented.

**Hiley.** The wind is the perfect active-information example: one global
field organizes every leaf's motion without per-leaf forces or timers. The
agent's state is its phase relative to the one clock and the field; no object
owns time. Memory stays on the one support. A person's gait is the same: a
phase, a rate, a direction, and a small policy; not a per-limb animation
graph. The field chart carries the canopy's density and transmission; the
branches carry the silhouette; the leaves near the rim are sections only where
the silhouette needs them.

**Carmack.** Then the photo-to-world pipeline is an inverse problem over agent
programs. Region proposals from the image become agent hypotheses: this
coherent vertical region is a trunk; this broad high-frequency region is a
canopy; this small vertical pair near the arch is a person. Fit the same way
we fit the seed: render a frame, score, hold out a band. For video, fit the
phase and rate from the temporal residual. Cost it: a still image is one
render per proposal; a video is a short sequence, so the budget is frames,
not objects. Cap the agent count and the chart count, not the leaf count.

**Hiley.** One caution: a field chart can become fog. The canopy must keep a
boundary distinction — a leafy silhouette, not a soft blob. The chart's
transmission and the rim sections are one relation: the chart carries the
interior, the rim carries the distinction. The same rule already exists for
the observed/boundary split. Do not add a second appearance path for foliage.

**Carmack.** And the free-agent boundary: a wall torch is anchored, periodic,
and has no policy; an enemy is unanchored, has a state and a policy that
reacts to the player. Both are agents. The generator emits sections either
way; the renderer stays ignorant. The distinction lives in the agent record
(`anchor`, `policy`), and in provenance (`Simulated` after a tick). That is
the only place it belongs.

## Critique

- The law table is the right shape, but it will rot if each law has bespoke
  shader parameters. Keep the operator set small and the data generic:
  anchors, phases, rates, densities, colors, transmission.
- Field-chart foliage is the biggest visual risk. If it reads as fog, the
  plan fails regardless of cost. The rim-section + chart relation needs its
  own A/B before any forest demo.
- People as capsule chains will read as stick figures up close. That is
  acceptable at the photo's distance; close-up needs an appearance layer
  (material and cloth chart), not a mesh. Say so now, not after the demo.
- Video inversion is research, not a first step. One image with a labelled
  inferred phase is honest; a video gate needs a cadence metric, not a vibe.
- "Agent" must not become a new ontology. It is a record: law program, anchor,
  parameters, phase, provenance. If it grows behavior trees, it has failed.

## What changes

1. **Agent record + one clock (small).** Add `Agent { id, law, anchor,
   params, phase, provenance }` to the generator; `emit(agent, clock) ->
   Sections`. Static `build()` is the `t = 0` projection. Gate: walkway and
   autumn remain bit-identical at `t = 0`.
2. **Foliage as a chart (medium).** Tree = branch capsules + one canopy chart
   with a rim band of leaf sections. Wind = one global phase field. Gate: the
   canopy costs fewer sections than the current 220 leaves and does not read
   as fog; hf/visual A/B at the fixed pose.
3. **People as chains (small).** Person = capsule chain + gait phase + a small
   direction policy. Gate: a 3 s clip at 60 fps with stable silhouettes and no
   per-person timers; phase from the one clock.
4. **Image inversion (medium).** Region → agent hypothesis (trunk, canopy,
   hedge, person, lamp) with measured color and inferred depth/law. Same
   score and hold-out as the seed fit. Gate: autumn improves with agents and
   no per-genre branch.
5. **Video phase fit (research).** A few frames fit gait/wind phase and rate
   from the temporal residual. Gate: cadence within 10% of the source clip;
   otherwise record the loser.

## The falsifier

At the autumn fixed pose, a tree agent (branch capsules + canopy chart + rim
leaves) must render with **fewer sections than the current 220 leaf panels**,
not read as fog in a blind A/B, and keep the fitted total at or below
**0.3239**. A person chain must animate a 3 s clip with a stable silhouette
and a single clock. If either fails, the agent plan is not yet the next fold.

## Executive overview

Represent living things as **agent programs over a small law table**, not as
meshes or classes: branch, chain, repeat, drift, anchor. A tree is branch plus
a canopy field chart with a rim of leaf sections and one wind phase; a person
is a capsule chain with a gait phase and a tiny policy. The renderer stays
ignorant: it receives sections and charts, and identity remains provenance.
The photograph seeds agent hypotheses and a snapshot phase; a short video
seeds the phase and rate. One clock, one wind field, no per-object timers.
The order is agent record (bit-identical at t=0), foliage chart A/B, person
chain clip, then image/video inversion. The falsifier is fewer sections, no
fog, stable silhouettes, and the autumn total not regressing.

## Crate topology

Crates are **consumer boundaries**, not concept labels. Add one only when a
second consumer exists or a heavy dependency must be excluded.

```text
rheo-algebra
  └─ rheo-dzog
      └─ rheo-dzog-render
          ├─ rheo-section        (new: SectionSet, Patch, agent laws, compile)
          │    └─ dzog-generators (inversion, fit, pursuit, scene grammars)
          └─ dzog-play           (demo players, authored levels)
rheo-agent                       (later: policy/perception/state for free agents)
```

Rules:

- The renderer never depends on sections or agents; it consumes `RoomScene`.
- `rheo-section` is CPU-only: no `image`, no `wgpu`, no oracle. It compiles an
  agent program at a clock into sections, and tests can assert the emitted
  lists without a GPU.
- `dzog-generators` owns the oracle and the inverse problem. It builds agent
  hypotheses from images/video and fits their parameters.
- `rheo-agent` is a separate, later crate because it has a different consumer:
  the simulation/gameplay loop. It depends on `rheo-section` and algebra, not
  on the renderer. Anchored periodic assets (torch) live in `rheo-section`;
  free agents with policy live in `rheo-agent`.
- No `tree`, `person`, or per-creature crates. A new creature is a new program
  over the same laws, not a new crate or a renderer branch.

**Decision:** do not create `rheo-agents` now. Extract `rheo-section` from
`dzog-generators` when the agent law table lands; until then the pursuit and
quality work stays in `dzog-generators`. Two new crates at most: `rheo-section`
now-ish, `rheo-agent` when gameplay policy exists.
