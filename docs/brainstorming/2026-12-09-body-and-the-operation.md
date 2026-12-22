# The body and the operation (2026-12-09)

The appearance face is now strong: cyberpunk novel 7.59, Q2 13.59, film-run
27.3 (72-view), products idempotent (3.61 / 1.05 / 0.54), source-pose walks
3.7. The body face is not: the cyberpunk body walk still reports 43% of eye
rays inside geometry, even after the measured datum (cameras 1.92, floor 3.10,
eye 1.18) put the camera at the capture's own height. The 0.4 m free-look dolly
is a view, not a world.

That is the right failure. It names the missing level.

## What the body exposes

The field answers *what is seen*. The body asks *what can be done*: where can
I stand, what blocks me, where can I pass, what is a boundary, what is a
threshold. Those are **relations**, not intensities. The current support is a
filled floor plane plus a headroom "blocked" scalar — the first relation, not
the complex. The path is a BFS on a grid, not a composition of lawful actions.

The one-path capture makes this sharper: the street's walkable region is
observed, the shops/stalls are obstacles, and the far side is inferred. A body
walk that ignores that structure walks through stalls; a world that only
memoizes the path cannot answer "can I go there?".

## Data's lesson: the operation is a groupoid

A video is a **path** through a groupoid of lawful actions. The world is the
**generators** of that groupoid: geometry motors (floor, walls, apertures,
obstacles), material motors, process motors, and action motors (move, look,
open, strike). Free roam is *composition* from any reachable state. The field
is the explicate shadow of the generators; the body is the interpreter that
proves the shadow is a world.

Commander Data does not match a pixel to a guard. He reconstructs the
operation — what the holodeck is *for* — and composes the answer with explicit
laws and algebras. For us that means: infer the street's **program** (ground
plane, shop fronts, stalls, kerb, crosswalk, apertures) from the field, label
the unobserved parts `Inferred`, and let the body act inside that program. The
program is small; the density is its projection. That is the compression test
of understanding.

## The book's order of orders

§15.12: intelligence is going beyond any specifiable level of subtlety; thought
is a series of finer nets, each organising the level below. §15.11: an order of
implicate orders with two-way relations. The engineering reading is the tower:
field → relations → processes → actions. We have the field; the blocked mask is
the first relation; the body walk is the first action test. The higher levels
are not optional garnish — they are what makes the world inhabitable.

And the book's honesty boundary applies: completion beyond the capture is
`Inferred`, never `Observed`. A stall not seen from the path may be inferred;
it must never be presented as measured.

## Verdict

Right direction on the field; the centre of gravity was appearance metrics.
The body requirement corrects it. The next big win is not another MAE point —
it is the **relation complex and the world program**:

1. Support as relations: floor region, obstacles, boundaries, apertures,
   derived from the field's occupancy, not a filled plane.
2. World program: the street/room layout as a small explicit structure
   (planes, walls, apertures, obstacle volumes), completed where unobserved and
   labelled.
3. The body acts on the program: route, collide, pass the aperture, return.
4. Action groupoid: move/look/open as composable laws, with counterfactual
   checks.

If the one-path capture cannot support a body walk even with the relations,
that is an honest negative: the capture lacks the lateral volume. The answer is
then procedural completion (inferred program) or a new capture, not a prettier
frame.

## Uncertainty

Support relations on a one-path capture: medium. World-program completion:
medium (the street is regular; the inference is plausible but must stay
labelled). Action groupoid: medium-high once the support is a graph with
relations. The failure mode to guard against is the one just measured: a
beautiful mirror that cannot be entered.
