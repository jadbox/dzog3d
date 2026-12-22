# 2026-11-22 — Progress without frame parity

## Context

The previous project spent days reproducing games while believing it was making
progress. The tell was in its own record: actor-free demos passed every check;
a 320×180 rail could pass while free walking failed; a query bug produced “no
candidate” for 15% of cases through six knob sweeps; metrics improved while the
product got emptier. The failure was not a lack of effort. It was **goal
substitution**: frame parity and reconstruction metrics stood in for a
coherent, playable world.

The new generator will not match frame by frame. That is deliberate. A frame is
one explicate slice; a level is a relation structure that must survive new
cameras, free movement and actions. If we cannot say what “coherent progress”
is without frame parity, we will repeat the old failure with better algebra.

This note defines the progress contract.

## The decision

Adopt a **multi-resolution progress contract**:

> Progress is an increase in lawful relation fidelity, held-out predictive
> accuracy, free-roam/action coherence and generality — measured against a
> negative control, at a recorded cost. A single still or a single scalar is
> never the gate.

Frame parity remains a diagnostic for the observed window. It is not the
product.

## Topics to discuss

1. What replaces “the frame looks close” as the visual progress signal?
2. What is “coherent gameplay” before there is a game?
3. How do we stop a metric from certifying an empty demo?
4. What is the smallest experiment that can fail this week?

## The conversation

**Carmack.** “You cannot tell me a level is good because a still looks close.
The old project proved that. Pick tasks the world must support: a body walks
through it, contacts the floor, passes an aperture, reaches a second room, and
the same scene survives a new camera. Run a bot. If the bot falls through the
floor or gets stuck on a seam, the render is irrelevant. And put a negative
control next to every gate: a replay, a flat plane, a shuffled relation graph.
If the control scores the same, the metric is dead.”

**Hiley.** “A frame is one projection of the whole. The relations are the
invariant: support, contact, repetition, aperture, connectivity. A new camera is
a conjugate observer; an action is a counterfactual section. Coherence is not
‘same pixels’ but ‘the same relations unfold lawfully.’ Do not let a display
gain or a higher score substitute for the order. Ask what the number is a
number *of*.”

**Carmack.** “Fine, but relations can also be gamed. A generator can label a
support relation and still build a ledge that traps the body. So the relation
gate needs a **behavioural** test: can the body actually traverse, contact,
interact? That is the difference between a diagram and a level.”

**Hiley.** “Then the action is part of the evidence. A torch animates but does
not respond; an enemy turns hostile when the player enters its relation. The
test is intervention: change the action, observe whether the relation response
changes lawfully. That is how a human separates an animating level asset from an
agent. It is also how we avoid encoding a name.”

**Carmack.** “Cost it. Every gate needs a command, a seed, a baseline, a
runtime, and a recorded result. Pre-register it before the run. No moving
goalposts. If a change improves one metric and worsens the playable tasks, it is
not progress; it is a trade we must name.”

**Hiley.** “And record the whole, not one slice. A coherence reel: held-out
camera, free-roam path, action sequence, failure montage, relation overlays. A
human reviews whether it is a coherent world, not whether it is a copy. The
human is a diagnostic, not the gate.”

**Carmack.** “Good. Then the first experiment is not another pavilion. It is a
bot task on the current scene, a held-out camera, and a negative control. If it
cannot pass, we know exactly what to fix.”

## Critique

Both voices are right, and both miss the same two things this project has
missed before: **capture** and **process**.

- Carmack is right that playable tasks are the product, but a bot can also be
  scripted to a rail. The task must be free-roam and the control must be a
  scripted/replay baseline.
- Hiley is right that relations are the invariant, but relations can be
  asserted without being supported. The relation gate needs a behavioural and
  predictive test, not a diagram.
- Both underweight **negative controls**. The old project’s metrics improved
  while the product got emptier because there was no control that could fail.
- Both underweight **pre-registration**. A metric chosen after seeing the result
  is a story, not a measurement.

The old project’s deepest error was not the wrong renderer or the wrong game. It
was **no independent task**. It optimized the reconstruction and called the
optimization progress. The new contract makes the independent task first-class.

## The progress contract

Five gates, each with a positive measurement and a negative control. A phase is
not “done” because it looks better; it is done when its gate and control
separate.

### P0 — Evidence fidelity

- Held-out predictive NLL on images/depth/relations (fit 2–10 s, test 10–18 s
  and reverse).
- Empirical coverage 68/95%, ECE, AUSE, parameter covariance coverage.
- Relation precision/recall/F1 on held-out annotations, never used for fitting.
- **Negative control:** a fixed-family least-squares fit, the frozen pilot, and
  a flat-plane baseline. If they score the same, the inference is not measuring
  the scene.

### P1 — Relational visual coherence

- `must_match` relations (support, repetition, aperture, connectivity, scale)
  pass within tolerance.
- Render from **held-out cameras**; compare relation masks/edges, not just RGB.
- Free-roam lateral/orbit path: no void, float, seam, penetration, or
  billboard collapse; parallax changes lawfully with depth.
- **Negative control:** a replay/textured-plane scene that matches the source
  still but fails the moved camera. If the control passes P1, P1 is invalid.

### P2 — Playable coherence

- A free body, no rail: traverse the level, contact the ground, pass an
  aperture, reach a second region, return.
- Bot tasks defined by relations, not exact frames: reach, avoid, interact,
  trigger, block.
- Metrics: task success, traversal coverage, time, stuck rate, void/penetration
  rate, contact violations.
- **Negative control:** a scripted rail or a static actor-free demo. If it
  passes P2, the task is not testing play.

### P3 — Dynamics and agency

- Movers are modes on one support; no per-object timers or second world.
- Intervention tests: an animating level asset (torch) vs an agent (enemy)
  must separate by response to player action, not by a name.
- Counterfactual prediction: change the action, the relation response changes
  lawfully; `Unknown` where unsupported.
- **Negative control:** a static prop with an animation; it must fail the
  agency test.

### P4 — Generalization and cost

- A new scene/family with the same grammar and no per-game branch.
- Ablations: no uncertainty, fixed family, no GA, no dense evidence.
- Cost: runtime, memory, bundle size, number of fitted knobs.
- **Negative control:** a shuffled relation graph or a deliberately wrong
  family. If it passes, the grammar is not doing work.

### The progress ledger

Every change records, before the run:

```text
date | question | change | pre-registered gate | baseline | command | seed
     | result | verdict | artifact | next
```

No “looks better.” No moving the gate. A rejected hypothesis with a number is a
result; it stops the next session from retrying it.

### The coherence reel

Human review material, not a gate:

```text
source | generated from held-out camera | relation overlay
free-roam 10 s | action/counterfactual sequence | failure montage
```

The reviewer scores **coherence** (support, traversal, occlusion, action
response), not similarity. Blinded A/B against the replay/plane baseline catches
metric blind spots. A human preference cannot overrule a failed P2/P3 gate.

### What “visual progress” means now

Not “closer to the frame.” It means:

1. the must-match relations are present and measured;
2. the scene predicts a held-out view/relation;
3. free-roam does not collapse;
4. a body can act coherently in it;
5. the same mechanism works on a second family;
6. the negative controls lose.

A still is evidence of one projection. A coherence reel is evidence of several.
A bot task is evidence of the world.

### What “gameplay progress” means now

Not “a video that looks like the game.” It means:

- a free body traverses and acts without a rail;
- contact/support and apertures behave;
- actions change the relations lawfully;
- agents and animating assets separate by intervention;
- the bot can complete a relation-defined task;
- no per-game script or named-object branch.

## What changes

1. **`tasks.md` gains P0–P4**; each phase has a positive gate, a negative
   control, a command and a recorded result.
2. **A progress ledger** is mandatory. A task without a falsifier is not a task.
3. **A coherence reel** accompanies milestones, but is not the gate.
4. **Frame parity is demoted** to an observed-window diagnostic. It no longer
   defines success.
5. **A free-roam bot task** is part of the first playable gate, not a late
   demo.
6. **No new family** until P1 and P2 pass on the current one.
7. **No scalar total score.** Report the vector: relations, predictive NLL,
   coverage, playability, generalization, cost.

## Working cadence and statistics

Science is the order of operations, not the vocabulary.

1. **One question.** Write the decision and the gate before the run.
2. **Baseline and control.** Run the current method and the negative control on
   the same seeds, resolution and budget.
3. **One change.** Do not change the family, the metric and the renderer in the
   same step.
4. **Repeat.** At least five seeds/families for stochastic steps; report median
   and IQR, not the best seed. Pre-register the sample size.
5. **Effect and cost.** Report the effect size, the runtime, and the bundle
   size. A gain that costs 10× for 1% is a trade, not progress.
6. **Record.** Ledger the result, including failures. Promote only if the gate
   and control separate; otherwise revert.
7. **Reel.** At a milestone, produce the coherence reel and a blinded review.
   It is a diagnostic, not the gate.

No cherry-picked seed, no post-hoc metric, no “it looks better” promotion.

### Visual progress dashboard

The review signal is a vector, not a still:

```text
P0  held-out NLL / coverage / relation F1
P1  must-match relation coverage; held-out-camera agreement;
    free-roam void/float/penetration rate
P2  bot task success; traversal coverage; stuck/time; contact violations
P3  agency separation accuracy; counterfactual response
P4  second-family result; ablation deltas; runtime; bundle size
```

A milestone dashboard shows the vector plus the negative control beside each
number. The coherence reel explains failures; it does not replace the vector.

## The falsifier

- If a deliberately wrong family/control scores as well as the correct one, the
  gate is invalid.
- If P1 passes but P2 fails, the scene is a picture, not a level.
- If P2 passes only with a rail/script, the gameplay is fake.
- If P3 needs a per-game rule or a name, the representation is wrong.
- If P4 fails on a second family, the generator is tuned, not general.
- If a human prefers the replay/plane baseline, the product has not progressed.
- If a change improves one metric and worsens every independent task, it is a
  trade, not progress.

## Executive overview

The old project confused reconstruction with a world. The new project defines
progress as a vector of independent tasks: evidence fidelity, relational visual
coherence, free-roam playability, dynamics/agency, generalization and cost.
Every gate has a negative control and a pre-registered result. Frame parity is
kept only as a diagnostic for the observed window. A coherence reel and a
blinded human review catch what metrics miss; they do not replace the gates.

The key cultural change is simple: **the bot task is the product**. If the body
cannot walk, contact, pass an aperture and act in the generated level, the
prettiest still is not progress. If the same relation grammar builds a second
family without a new branch, the generator is real. That is how we will know.
