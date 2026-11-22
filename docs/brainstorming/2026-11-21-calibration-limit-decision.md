# 2026-11-21 — The calibration limit: stop tuning the photograph

## Context

**Measured, main tree.**

```text
walkway total   0.2367
hf              19.8 / 111.0 / 53.6 / 78.7
targets         19.1 / 126.3 / 45.2 / 111.3
red |dx|        50.6 / 76.8
```

**What the numbers are now known to mean.**

- **Red is composition, not cage contrast.** Inside a red/dark mask the fitted
  `|dx|` is **93.2** and the target is **78.3**. The target band is 27.8%
  red/dark; the fitted band is 11.8%. The fixed rectangle mixes cage with floor
  and bare gray steel. More bars would be an overfit.
- **Ceiling is support resolution, not material.** Every lever plateaus:
  `0.164 m` folds resolve, `0.082 m` folds do nothing even when 2 mm deep
  (78.7); finer pages drop to 67.6; the analytic band-limited normal reaches
  79.0; the micro-form tile reaches 79.6 but overshoots gray to 23.3. The
  target's ceiling carries ribbing finer than the observed support resolves.
- **The micro-form pass is real but not a walkway fix.** Worktree `439f469`:
  tile target, resolve sampling, warm 1.2 s, cold 3:06. It raises total to
  0.2297–0.2351 but lowers the ceiling and overshoots gray; not merged.
- **Product is stable.** `demo3d` p95 **15.02 ms** at 0.75; the window
  compile freeze is fixed.

## The decision

Do we keep spending sessions on one photograph's hf rows, or do we accept this
family's resolution limit and move the engine gate to generality?

**Position A — keep tuning.** The targets are in `tasks.md`; a row is a row.
Continue folds, normals, sections, and metric regions until the numbers match.

**Position B — accept the calibration limit.** The rows are now measured as a
source-resolution/composition limit. The engine's product is hundreds of games
and free-roam play, not one corridor. Record the limit, keep the constants in
the family, and move to the corpus/agent gate.

## The conversation

**Carmack.** Ten sessions of constants for one photo. You have measured the
same plateau from four directions: folds, pages, analytic normals, tile normals.
The red row is a rectangle artefact; the cage is already sharper in-mask. What
are you *not* doing so the engine can happen? You are not testing the bridge,
not testing a second game, not testing free movement, not closing the agent
support-ownership question. The 0.2367 total is a lawful reconstruction. The
remaining hf is the photograph's resolution, not a scene failure.

**Hiley.** The walkway is one explicate projection. The target's fine ceiling
ribbing is enfolded in the source image at a scale the observed support does not
unfold. Calling that a renderer failure confuses the explicate limit with the
whole. `Stale` and `Unknown` are honest labels; inventing folds and normals to
match one photo's high-frequency detail is inference masquerading as
observation. The provenance rule already tells you what to do: mark the limit,
do not upgrade it.

**Carmack.** Then price the alternative honestly. If the target hf is
mandatory, the only path left is a **support-resolution change** — finer
observed geometry/pages local to the ceiling, or a different capture. That is a
renderer architecture task with no guarantee: the source may not contain a
recoverable scene identity at that scale. It is not another shader constant.

**Hiley.** And price the accepted limit honestly: the red row becomes a
region-aware cage metric, where the fitted already exceeds the target; the
ceiling row becomes a documented family resolution limit. The engine gate moves
to `CORPUS-1`: walkway, autumn, bridge, Freedoom through one analysis with no
per-image branch. A bridge girder is a beam relation, not a ceiling. That is the
proof of generality the project actually needs.

**Carmack.** Agreed, with one condition: record the losers and the exact
numbers so no future session re-runs this loop. The micro-form worktree stays a
capability, not a walkway win. The product stays at the committed state.

## Critique

Both are right, and the project's process failed earlier: the first review
already recommended freezing `CAL-WALK`; the session continued tuning anyway
because the row stayed open and no one accepted the limit. The missing piece
was **acceptance**, not analysis. A metric row with no acceptance criterion
becomes an infinite loop.

What both missed: the **corpus cost**. Accepting the limit is only useful if
the next gate is real. `CORPUS-1` must include a labelled relief check and a
2D frame, otherwise it repeats the single-photo bias in a different form.

## What changes

1. **Close `CAL-WALK` by acceptance** at `0.2367 / 19.8-111.0-53.6-78.7`,
   labelled a family calibration. The red row uses the region-aware cage mask
   (fitted 93.2 vs target 78.3); the ceiling row is a documented resolution
   limit.
2. **Keep the micro-form worktree unmerged** (`439f469`) as a general
   capability. It is not a walkway fix.
3. **Next gate: `CORPUS-1`** — walkway, autumn, bridge, Freedoom; one analysis;
   no per-image branch; girder classified as a horizontal beam, not a ceiling;
   at least one 2D frame.
4. **Only if the hf target is declared mandatory**: authorize the
   support-resolution work, costed as a renderer architecture change, with its
   own falsifier. Do not smuggle it in as another fold or normal.
5. **Agent/level law:** torch vs enemy is support ownership plus policy, not
   type. No `Actor`/`Cell` branch.

## The falsifier

The acceptance is wrong if a **general** support-resolution mechanism lifts the
ceiling above 85 and the bridge/corpus classification without per-image
constants in one bounded change. Then the limit was a renderer gap, not a
source limit, and the work should proceed.

It is also wrong if `CORPUS-1` shows the same hf ceiling on autumn, bridge, and
Freedoom: that would mean the limit is the support, not the walkway family — a
stronger reason for the architecture work.

## Executive overview

The walkway hf rows have become a measurement of the source photograph's
resolution and of a fixed rectangle, not of the engine. The red cage is
already sharper in-mask; the ceiling plateaus at ~79.6 across every material,
fold, page, and normal mechanism. The right thing is to **accept the family
calibration**, record it with its numbers, and move the engine gate to
generality — the corpus and the support-ownership agent law. If the target hf
is mandatory, the honest next step is a support-resolution architecture change,
not another walkway constant.
