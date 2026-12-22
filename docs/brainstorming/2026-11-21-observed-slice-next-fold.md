# The next fold: an observed playable slice, not more surface polish

## Context

Measured state, 2026-11-21:

- walkway: fitted **0.2388**; hf **13.6 / 69.6 / 36.3 / 54.2** against targets
  19.1 / 126.3 / 45.2 / 111.3;
- autumn: fitted **0.3165** with recursive trees, capsule walkers, width 3.25 m;
- full internal **22.1 ms**; product scale 0.75 **15.39 ms**; shadow term
  **6.5 ms**; light-count A/B 4→22.1, 2→20.38, 1→19.12;
- half-rate shadow A/B **22.22 ms**, rejected; colour-pursuit passes the metric
  (0.2952) and fails the visual gate; crown densification 0.3193/0.3202,
  rejected;
- agent/field-chart plan is design-only; F2 memory, EventGroupoid, and
  field-aperture shadows are not started; `Observed/Inferred` provenance is
  landed;
- GEN-H is unstarted (photo path missing).

The plan's active order is surface detail → renderer perf → GEN-H. The
mission is different: **ingest hundreds of game videos, reconstruct the
bundle, and free-roam/act with a bot across 2D and 3D**, with no per-game
branches. On that mission the engine has one procedural corridor/path demo and
a walking camera — no observed game, no free actions, no hostile agent, no 2D
slice. The last several passes improved proxies, not the mission.

## Topics to discuss

1. Which is the next fold: another hf/perf pass, or the first observed playable
   slice?
2. If a slice: 2D (`d_z = 0`) first, or 3D (Doom/Quake) first?
3. What is the minimal play gate — free movement, free action, one animating
   asset, one hostile agent — that is measurable?
4. Where do memory (heat) and EventGroupoid transitions land relative to play?

## The conversation

**Carmack.** Start with what we have measured. hf has moved 0.1–0.5 per pass
for a dozen passes; the pursuit bought the metric with coloured cards and
failed the visual gate; half-rate shadows were slower than the exact path. The
product frame is 15.39 ms at 0.75 scale; full internal is 22.1. None of that
answers the mission question: can the engine take one observed game and let a
bot play it? Today it cannot. The next fold is a vertical slice on one observed
2D level — one maze, pellets, one ghost, free movement, one action. It is the
cheapest real generality proof we have, and it forces the 2D/3D unity instead
of assuming it.

**Hiley.** I agree, and not because 2D is "smaller." A 2D level is a section of
the same support: `d_z = 0`, one plane, the same provenance and clock. If the
engine needs a second renderer or a `PacMan` branch to draw it, the algebra was
never real. The slice is a test of the whole, not a toy.

**Carmack.** Price it. Capture one clean frame or short clip. Segment the maze
walls, consumables, and one agent. Fit a section set on one plane. Move the
camera freely, bind one action, give the ghost a chase policy. Measure: 60 fps
at 1080p, `prov mismatch 0`, no per-game branch, and the bot clears the level
or survives 60 s. That is a week, not a quarter. If we cannot do that, hf
targets are irrelevant.

**Hiley.** And the animating-asset versus free-agent distinction falls out for
free. A wall torch is a section law with an anchor and a periodic phase; a ghost
is the same section law with a policy and a perception relation. The renderer
sees sections either way. Identity is provenance and binding, not type. That is
the exact distinction the engine currently cannot demonstrate.

**Carmack.** Scope discipline: one mechanic, one hostile, one level. Do not
build the whole game. Do not jump to Quake until the 2D slice is green. The 3D
slice is the next gate, and it must reuse the same camera, sections, and
provenance — a BSP level is a section set, not a second world.

**Hiley.** Then the magical core lands on a playable world, not a test room:
one heat residual on the same support, one `impact -> heat -> light` partial
composition, and a breach/aperture that changes the same sections the bot and
renderer already use. Memory and relation are only meaningful when something
lives there.

## Critique

- The current plan has the neon note's disease in a different place: it polishes
  surfaces and one harness while the mission's play loop is unproven. hf is a
  proxy; the pursuit result proves the metric can be bought without a scene.
- Both voices must price capture. A clean Pac-Man frame is not free: palette,
  HUD, sprite overlap, and the maze grid need real work. One level, one frame,
  manual segmentation is acceptable for the first gate; do not build a general
  video parser yet.
- 2D must not become a parallel renderer. It is a section set at `d_z = 0` with
  the same camera, provenance, and clock. If a `if is_2d` appears in the
  renderer, the gate fails on purity, not just pixels.
- The play gate needs a metric: level cleared / survival time, input trace
  parity, 60 fps, and a null-control bot. "Fun" is not measurable; coherency is.
- Memory and EventGroupoid must wait for the slice gate. Otherwise they are
  another beautiful subsystem with no player.

## What changes

1. **Freeze the walkway and autumn as fixtures.** No more hf micro-passes until
   an observed slice exists. Record the current numbers as the fixture.
2. **2D observed slice (first gate, ~1 week):** one maze frame → sections at
   `d_z = 0`, free camera/movement, one action, one hostile agent, bot. Gate:
   clears/survives, 1080p60, `prov mismatch 0`, no per-game branch.
3. **3D observed slice (next, ~1–2 weeks):** one BSP/level or video frame →
   sections, free-look/move, bot navigation. Same camera/sections/provenance.
   Gate: navigate, no second world, no per-game branch.
4. **Agent law demo (on the slice):** one anchored periodic asset and one free
   hostile agent from the same section law; policy/perception only differ by
   binding. Gate: asset repeats, enemy reacts on sight; renderer unchanged.
5. **Heat memory + one EventGroupoid chain (on the slice):** one residual,
   analytic decay, one impact composition; gate: decay/wake parity, no timers.
6. **Aperture/deferred renderer work only where the slice measures it.** The
   6.5 ms shadow term is real, but the next proof is play, not 1080p native.

## The falsifier

One observed 2D level, rendered by the same Field–Region Complex and section
logic: a bot clears it or survives 60 s, 1080p60, `prov mismatch 0`, and no
`if game`/`if is_2d` branch anywhere. If that fails, the mission is not yet
proven and no hf/perf row should be called closed. If it passes, the 3D slice
and the agent/memory work have a real foundation.

## Executive overview

The engine's next risk is not hf; it is that the mission's play loop has never
been demonstrated on an observed game. The cheapest honest proof is one 2D
level at `d_z = 0`, built from a captured frame with the same sections,
provenance, and clock as the 3D demos. That forces 2D/3D unity, free movement,
one action, one hostile agent, and the asset-versus-agent distinction. The 3D
slice follows on the same machinery; heat memory and one EventGroupoid chain
land on the slice, not in a test room. Freeze the surface proxies, ship the
slice, then resume renderer aperture/deferred work where the slice measures a
need. The magical claim — one support change, many lawful projections, with
history and provenance — needs a player before it needs another octave.

## Addendum (2026-11-21): 2D capture rejected as the first gate

User feedback: masking 2D sprites/characters from video is nearly impossible.
That is a **capture** limit, not a representation limit: `d_z = 0` is still a
lawful section of the same support. The first observed gate therefore moves to
**3D**: a character-free frame or level-only crop, reconstructed as walls/floor/
ceiling/aperture sections, free movement, one action, a bot, 1080p60, provenance
labels, no per-game branch. Agents and memory follow on that slice. 2D remains a
valid projection, not the first capture target.
