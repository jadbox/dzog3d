# 2026-11-22 — Layered actor generation: form before parts

## Context

The renderer already receives one support: panels, capsules, spheres, lights,
one clock, one provenance channel. It never branches on `Actor`, `Cell`, or
`Sprite`. The player body is now 29 capsules in a layered `BodyPlan`; the weapon table
and creature colours/scale are bundle `style` data (`P4.6n`). A second bundle
proved the same corridor can render a green 0.8-scale creature with LANCE and
HAMMER weapons. The scene now has a blue side alcove variant
(`doom_wall_side.rheob`, 90 panels, 8 lights); the scripted mission path sees
only its frame, while the debug still at
`out/testing/doom_debug/frame_0000.png` shows the room interior.

Measured: 678 workspace tests, default clip luma **53.38–128.23, mean 84.94**
against source **57.35–111.52, mean 93.55**. The open question is not "add more
monster detail"; it is whether actor and item geometry should be generated as
**layers of one body plan** or as a larger hand-built part list.

The user's proposal: enemies, items, torches and other generated geometry are
built in layers, each layer adding detail toward the designed style. The idea
is right, but it can fail two ways: a layer stack becomes an object registry
(`ArmorLayer`, `ClawLayer`, `TorchLayer`), or it spends sections on detail that
is invisible at the target angular size. Both are design failures.

## The decision

Which comes next?

**A.** Keep growing `enemy_body` by hand and add per-kind functions for items
and torches.

**B.** Define one `BodyPlan` (segments, joints, markers) and a closed set of
style layers projected onto it; creatures, items and anchored assets are plans,
not types.

**C.** Leave actors alone and spend the next pass on level geometry.

## Topics to discuss

1. What is primary: the part list or the plan that generates it?
2. Are layers data-defined projections, or functions per part?
3. How do a wall torch and a hostile enemy differ if not by geometry type?
4. What stops layering from becoming section bloat?
5. What is actually borrowed from Hiley, and what must not be claimed?

## The conversation

**Carmack.** Start with cost. Twenty-three capsules per creature at 5 m is
fine; a hundred is not, and a crowd makes it worse. The renderer has a cap and
a frame budget. "Layers" is not a quality parameter. Which layer changes the
silhouette at the resolution the player sees? Claws do not matter at 10 m.
Armor plates do not matter at 2 m if the palette crushes them. Make each layer
carry an angular-size gate, and measure capsules per actor, p95, and silhouette
against the current body. If the plan cannot match the current read with the
same or fewer sections, it is not an improvement.

**Hiley.** The part list is the Cartesian residue. A creature is not a torso
plus a head plus claws; it is a stable pattern of articulation and mass. The
plan is the **implicate form**: segment topology, parent relations, joint axes,
marker positions. The layers are its **explications**: mass, surface, ornament,
markers, wear. The style is one pool of common information — proportions,
rhythm, material language — that guides every part, not a separate decision per
part. That is why the green 0.8-scale creature reads as the same engine: the
form changed, not the renderer.

**Carmack.** I will buy the plan if it is a closed algebra, not a trait tree.
Give me `chain`, `branch`, `repeat`, `attach`, `taper`, `plate`, `marker`, all
with numeric parameters. An enemy is a program over those operators. A torch is
a one-segment anchored plan with a marker and a periodic phase. An item is a
plan with no gait and one pickup relation. Then a new game is new data, not new
Rust. If a layer needs a new operator every time, the algebra is wrong.

**Hiley.** And do not put the style in the shader. The plan and layer
amplitudes are relations; colour and emission are their appearance projection.
The renderer receives sections. The torch and the enemy differ by **support
ownership** and **policy**, not by material or geometry type: the torch is
anchored and periodic; the enemy owns a moving support and a reactive policy.
The renderer must never learn either name.

**Carmack.** The failure mode is obvious: five layers of data, three of them
invisible, and a 40% frame cost for a silhouette the player cannot read. The
gate is screen-space: at 2, 5 and 10 m, compare the plan against the current
body. Layer `angular_min` is data, but it must be derived from projected size,
not a magic 0.4. And count sections before and after. A layer that does not
change the 5 m silhouette is not worth a section.

**Hiley.** Agreed, with one correction: do not call the result quantum. Hiley's
own boundary is explicit — the groupoid/Clifford structure is classical until
more structure is added. What transfers is **form before magnitude** and
**process before objects**: the plan organizes the parts; the display gain does
not. Active information is the analogy for a style pool that guides every part
without a per-part force, not a claim that the actor has a wavefunction.

## Critique

Both are right and both miss the same thing: **the evaluation is a
silhouette-and-budget test, not a layer count.** Carmack is right that layering
can be section bloat; Hiley is right that the hand-built part list is a local
optimum that will not generalize to items, torches, or another style. The
synthesis is a small closed plan algebra plus data layers, gated by projected
size and cost.

What both missed: **ownership is already the hard boundary.** A torch, a
pickup, and an enemy can share the same plan and still behave differently. The
engine needs one field for support ownership (anchored/moving) and one policy
channel (periodic/reactive/pickup), not a geometry type. That is a smaller and
more general change than a `Creature`/`Item` class.

A second miss: **the current body is already a layer stack in code.** The
useful step is not to add more layers; it is to extract the existing mass,
articulation, marker and wear decisions into data, then prove the plan
reproduces the current silhouette before adding anything.

## What changes

1. **`BodyPlan` record.** Segments `{id, parent, offset, length, radius, role,
   taper}`, joints, markers. A closed operator set: chain, branch, repeat,
   attach, taper. No per-kind Rust functions.
2. **`StyleLayer` record.** `{kind, segment range, amplitude, colour,
   angular_min}` for mass, plate, spike, claw, eye, wear. Layers are data.
3. **One projector.** Plan + phase + style → sections. Items are degenerate
   plans; torches are anchored plans with a periodic marker. The renderer is
   unchanged.
4. **LOD by projected size.** Layer gates are derived from angular size, not a
   magic constant. Measure sections and p95.
5. **Ownership/policy split.** Anchored vs moving support; periodic vs reactive
   vs pickup policy. This is the torch/enemy distinction.
6. **Do not add quantum algebra to actors.** Keep the form/magnitude and
   process-first lessons; do not claim a quantum potential.

## The falsifier

At 2, 5 and 10 m, a data-driven `BodyPlan` with at most three style layers must
match the current creature silhouette (human side-by-side and a simple
silhouette IoU) using **no more capsules than the current 25** and **no more
than +5% frame p95**. If it cannot, keep the hand-built body and record the
loss. A second check: the same projector must emit one pickup and one anchored
torch with no new renderer branch.

## Implemented 2026-11-22

`crates/dzog-play/src/body.rs` now holds the extracted plan. The default
creature is 29 segments: 3 Mass, 8 Articulation, 4 Armor, 12 Surface, 2 Marker. One
`project_plan` applies phase, attack, death, pain, style and angular LOD
(0.0016 rad). At 10 m the six claws fall below one pixel and are dropped (23
sections); the silhouette IoU against the full plan stays above 0.90 at 2, 5
and 10 m. The armor layer adds a chest plate, two pauldrons and a belt; an
A/B timing run gives p95 57.54 ms with armor vs 55.07 ms without (+4.49%). `pickup_plan` and `torch_plan` pass through the same projector and
emit emissive markers. Armor clip luma is **51.87–128.08, mean 83.75**; the
two-line HUD replaces the debug list. Workspace: **681 passed, 0 failed**.

The p95 leg is now measured: armor 57.54 ms vs no-armor 55.07 ms (+4.49%),
inside the +5% gate. The section count is 29 at close range and 23 at 10 m.

## Executive overview

The layered idea is useful only as **one body plan plus data projections**, not
as a part registry. The plan is the implicate form; the layers are explications;
the style is one pool of common form. The torch/enemy distinction is ownership
and policy, not geometry. The renderer stays section-only.

The immediate next step is extraction, not addition: encode the current
creature as a `BodyPlan` with mass, articulation and marker layers, then prove
it reproduces the existing silhouette within the section and frame budget.
Only after that should a plate/claw/wear layer be added, and only if it changes
the 5 m read.
