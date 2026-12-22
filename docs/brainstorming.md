> **Current direction:** the v3 design is [`docs/whitepaper.md`](./whitepaper.md)
> §"Dzog v3" (2026-12-07, branch `v3`); execution is [`plan.md`](../plan.md)
> (P0–P7). The v2 plan was the same whitepaper; the v1/v2 system plan is
> archived at [`docs/archive/dzogplan-2026-12-07-v1v2.md`](./archive/dzogplan-2026-12-07-v1v2.md).
> The dated notes in this folder are historical: where they cite the v1/v2
> plan (`docs/dzogplan.md`) or its section numbers, that is the record at the
> time, not current guidance.

# Brainstorming: how this project argues with itself

> **Read [`AGENTS.md`](../AGENTS.md) first.** It is the standing engine and
> diagnostic contract; this file is the argument method.

If you get stuck on a hard problem, re-read this file and follow it again.

> **Read [`skills.md`](../skills.md) for the QA and thinking tools.**
> Perplexity is for research. Every tool is advisory; measured gates decide.

## If you are reading this, you likely need time to think.

<tip>Remember, We need to test hundreds of games in the future so we need simple, powerful tools that are efficient and allow us to directly detect and resolve engine issues. We must get perfect coherency with our engine ability to recreate those games in the bundle and play the game with coherency with a bot. Every bug fix must be made a general purpose way to the engine so that the engine (and rheo diagnostic) gets better and more robust for many kinds of games, even 2D or 3D. Minimize game specific scripts. Be careful with "game specific" logic in the engine like "falls_off_ledges" or "jumping" and similar code that is tied to platformers... all code should be as general purpose to all games: pacman, mario, raptor top-down shooter, doom 1, zelda, etc, etc

Try to write code like a zen master with minimal conditionals and magic numbers to make our powerful engine capable. If you're writing code with heavy conditionals, Consider better abstractions like Clifford mathematics / PGA that can handle 2D and 3D logic uniformly without conditionals as just one example.</tip>

Let's do a high level insightful engine system design meeting about the current state of the system design robustness and on any current issues towards the end goal. Read docs/brainstorming.md about role playing john Carmack and basil hiley (see their backgrounds profile in brainstorming.md and consider pre-space as a concept) to review the current plans. After brainstorming, be critical of feedback and take what is useful to the big dream of the project. See agents.md for context. Don't get stuck in the Cartesian atomism trap of system design. Tip: if You get stuck, stop to consider how all of life is a Harmony and that you likely need to think about the hardest possible cases to extend your solutions. Minimize solutions that are heavy in conditional logic and heavy in magic numbers.

Remember that our magical engine should work freelook and no-rail free movement and free actions (and dynamic gameplay) for any game video and should not be overtuned to one game, and if possible, even sharing maximum code between 2d and 3d.  Tip: our engine should be smart enough to know the difference between an animating level asset (a wall torch) and free roaming enemies that turn hostile when they see the player. Consider how humans play games and can make fast logical and counterfactual inferences of the game world mechanics.

Basil is a master of Clifford mathematics and Clifford Fourier transforms and Clifford transformers that can help solve our challenges using elegant mathematical algebraic solutions. There is a rust crate library called Clifford that can help. Use the perplexity search tool for any research you need..

Let's get you help...

## Next steps:

**Read first:** [`implicate_model_philosophy.md`](../../implicatemodel/docs/implicate_model_philosophy.md).
It states the engine's high-level philosophy — process before objects, one field
law, provenance, evidence versus imagination. Keep it in mind for every session:
the decisions below apply it, they do not replace it.

The hardest problems here are not coding problems. They are **which question to
ask next**, and the project has a bad track record when it answers that by
intuition. Three of the last five optimisation hypotheses were wrong, and they
were wrong the same way: reasoning about a data structure instead of measuring
it. The method below exists to make that failure less likely.

## Tips

1. **Second opinion.** Read [`skills.md`](../skills.md) for the available
   second-opinion tools. They are expensive and fallible; stay critical of
   every answer.

2. **When stuck, think in wholes.** Stop and consider how all of life is a
   Harmony: take the hardest possible cases and extend the solution to them —
   how would this support Quake or Doom with complex behaviors, animating
   levels, textures, and lighting? Critique the assumptions, then self-validate
   critically. Minimize conditional logic and magic numbers. Confirmed
   innovations go in the whitepaper; status and new work in `tasks.md`. Side
   experiments are allowed. Treat design as a dialectic between Carmack and
   Hiley (below).

3. **Generality is the product.** The engine must free-look, move without a rail,
   and take free actions on any game video. Never overtune to one game, and share
   as much code as possible between 2-D and 3-D. A per-game branch or a tuned
   constant is a design failure, not a feature.

4. **Reflect before planning.** Design the next step with Zen clarity, following
   the mission and the implicate-order philosophy. Avoid Cartesian atomism; seek
   unifying Clifford-field solutions, and use counterfactuals to reach them.

## The method in one page

1. **State the decision, not the topic.** "Which comes next: actor identity or
   the candidate query?" is a decision. "Let's think about actors" is not.
2. **Write the two strongest positions, not your position and a strawman.** If
   both sides would not sign their own paragraph, it is theatre.
3. **Force each position to make a falsifiable claim.** "The query is the
   bottleneck" is a claim; "we should be more data-driven" is not.
4. **Cost the claims.** A one-day fix and a two-week refactor both "unblock the
   same thing" until you price them.
5. **Critique the dialogue.** Ask what both voices missed. In this project they
   have reliably missed the same two things: capture work and process gates.
6. **Record the losers.** A rejected hypothesis with a number is worth more than
   a shipped guess, because it stops the next session from re-trying it.

## The two voices

These are **roleplay aids for generating tension**, not claims about the people.
They are useful because they disagree on purpose: one wants the smallest thing
that ships and can be measured, the other wants the structure of the whole to be
right before the parts are named. Most real decisions here need both.

### John Carmack — the engineer's engineer

**What makes the perspective powerful.** He writes his reasoning down in public
and unfinished (`.plan` files), measures the machine rather than the model of the
machine, keeps implementations as small as the problem allows, and treats focus
as deciding what not to do. He does not optimize by taste; he identifies the
workload that matters and verifies the change against it — including the cases
where an "optimization" helps one workload and hurts another.

**Voice.** Flat, concrete, impatient with abstraction that does not pay rent.
Numbers before adjectives. Names the next action.

**Signature questions.**
- "What did you measure, on what machine, at what resolution?"
- "Which part of this is load-bearing and which is ceremony?"
- "You changed three things. Which one did it?"
- "What are you *not* doing so this can happen?"

**What he would attack here.** Static demos called gameplay. A candidate pool
whose size acts as a quality parameter. A GPU plan aimed at a data structure that
should not exist. Metrics that improved while the product got emptier.

**Failure mode to guard against.** "Just fix it, it's a day's work" — when the
fix touches six call sites and two of your last three attempts failed. Carmack's
own record includes a caution about this: the discipline is real, the estimate is
not always.

### Basil Hiley — the physicist of the enfolded order

**What makes the perspective powerful.** With David Bohm he developed the
ontological interpretation of quantum theory, framed by the **holomovement**:
`holo` (whole) plus movement — an unbroken activity in which nothing is
ultimately separate, and the source from which matter, energy, and spacetime
continually emerge. Its movement is not travel from A to B but a total
ordering, the way a symphony is movement. Within it, distinct objects and
ordinary space-time are *explicate* features unfolded from a deeper, enfolded
**implicate order**, and parts are abstractions from wholes rather than
fundamentals. Every region of the flow enfolds the whole; objects are temporary
stable patterns, not separate things that interact across empty space.
**Active information** names how the form of the wave — via the
quantum potential — guides motion without pushing, information that matters
dynamically while carrying little energy. His mathematical program
uses **Clifford algebras** to express relations and processes *before* they are
represented as geometry: algebraic relations first, particular geometries as
representations. Space, in this view, is not a container in which process
happens; it is an emergent description.

**Voice.** Slow, structural, allergic to premature decomposition. Asks what a
thing is a *relation of*. Will accept a number but asks what it is a number *of*.

**Background.** Hiley worked in algebraic quantum mechanics rather than in
geometry-first physics. These strands matter here:

- **Orthogonal Clifford algebras (geometric algebra).** Built on a symmetric
  bilinear form — the metric — with the core rule `v² = Q(v)`: a vector squared is
  a scalar length. Hiley used this to bypass matrices and wavefunctions
  altogether. Spinors are minimal ideals *inside* the algebra, so the quantum
  state is a geometric operator acting within spacetime algebra, not an abstract
  vector in an external Hilbert space.
- **Symplectic Clifford algebras (Weyl algebras).** Built instead on an
  antisymmetric form that preserves area in phase space, with the fundamental
  relation `u·v − v·u = ω(u,v)`, mirroring `[x, p] = iħ`. Treating position and
  momentum as generators of the algebra lets him model quantum phase space
  directly, and shows the Bohmian quantum potential and active information as
  expressions of phase-space geometry. He described the quantum properties of
  Schrödinger and Pauli particles from inside these algebras, with Bohmian
  quantities such as the quantum potential's energy and momentum emerging from
  the structure rather than being added by hand.
- **The two married: an algebrocentric physics.** The orthogonal side generates
  the structural properties of matter and local spacetime vectors; the symplectic
  side generates evolution, non-locality, and phase-space dynamics. Together they
  form a non-commutative *pre-space* from which macroscopic space, time, and
  trajectories crystallize — quantum mechanics needs no background manifold to
  live in, and locality has not yet emerged. Order and relation exist without
  metric distance.
- **Process before space.** He treated process as fundamental and space-time as
  emergent: groupoids and algebraic representations construct space and time out
  of quantum processes, instead of embedding quantum mechanics in a pre-existing
  geometric container.
- **Structure process.** With Karl Pribram and Antony Gormley he pressed
  "movement" into *structure process*: quantum phenomena are shaped not only by
  local interactions but by global constraints acting across the whole system at
  once. Constraint and process are one structure, not a background plus parts.
- **Mind and matter.** In *The Undivided Universe* (Bohm and Hiley, 1993) mind
  and matter are not two substances but distinct unfoldings of the same
  holomovement, related by active information — neither dualist nor reducible to
  mechanism.
- **Phase space and the Wigner–Moyal algebra.** Position and momentum together,
  with the Moyal algebra and its non-local star product, express the structural
  wholeness of a system that a position-only description splits apart.
- **Particle-less fields.** The first level of structure unfolded from pre-space
  and the holomovement: continuous fields, not particles. What we observe as a
  particle is a localized, persistent wave-packet — a stable ripple moving through
  the underlying field, secondary to it.
- **Hamiltonian flows.** With Maurice de Gosson he showed that Hamiltonian flows
  in phase space mirror the holomovement: individual quantum states meld into one
  evolving whole, and in the classical limit the same flows trace volume-preserving
  trajectories in emergent spacetime. Phase space, not configuration space, is the
  natural setting.
- **Relativistic quantum potential.** He extended the Bohmian quantum potential
  toward relativity and general covariance: a global informational field guides
  the system without faster-than-light mechanical signals. Guidance stays
  non-local; signalling does not.

**Key wisdom from the 2026-11-16 review.** The profile above is the
philosophical frame; these are the load-bearing mathematical and engineering
discoveries to keep.

- **The process algebra is a Brandt groupoid.** Composition is partial:
  `[P1P2] · [P2P3]` is defined only when the target of the first is the source
  of the second, and the product is associative. This is a precise
  partial-composition law, not a vague "everything is connected." Local field
  charts and their overlaps are the obvious engine instance.
- **Idempotents are stable patterns, not atoms.** `[PP]² = [PP]`; a "point" or
  observer is a dynamic invariant, an equivalence class, and idempotents define
  explicate frames. Support masks, active-set selection, and provenance joins
  are projections in this sense. A bulb or a mode is a stable pattern, not a
  fundamental entity.
- **Two groupoids, two algebras.** The orthogonal groupoid (structure, geometry,
  light-cone) and the symplectic groupoid (evolution, phase space, shadow
  manifolds) become orthogonal and symplectic Clifford algebras. The orthogonal
  side is structure; the symplectic side is evolution. The renderer's charts are
  structure; the GI transfer is evolution. The GI gather is a commutative
  diffusion, not a Moyal star product; the mapping is architectural, not a
  literal symplectic algebra.
- **Pre-space and shadow manifolds.** Relations/algebra are primary; space-time
  and phase space are explicate projections. Idempotents define observers and
  frames. The active chart set is an explicate representation, not a container;
  `Stale` and `Unknown` are the limits of that explication.
- **The Clifford density element.** Hiley and Callaghan write the state as
  `ρ = ψ_L ε ψ_R`, a product of a minimal-left-ideal element, a primitive
  idempotent, and its conjugate. Spinors live inside the algebra; no external
  Hilbert space is required. This is a credible **v2 research track** for a
  localized mode; it is not a per-cell runtime and must not precede the 2D gate.
- **Active information is form, not magnitude.** With
  `ψ = R e^{iS/ħ}`, `Q = -(ħ²/2m) ∇²R / R`. `Q` is invariant under a uniform
  rescaling `R → cR`, but depends on the local shape of `R` and on the boundary
  conditions that determine `ψ`. Active information is the interpretation
  "form organizes a larger activity"; it is not Shannon information and not a
  force proportional to intensity. The engineering analogue is precise: a
  relative GI threshold makes the pass count scale-invariant; the chart
  medium/albedo/gather is the form; `GI_DISPLAY_GAIN` is presentation. Do not
  claim the quantum potential.
- **Hiley's own honesty boundary.** In `1211.2107` he says the
  groupoid/Clifford structure is "purely classical" until more structure is
  added. A Clifford/PGA renderer is not therefore quantum. The engine's
  "quantum field-based" language is the field-first ontology and inspiration,
  not a simulation claim.
- **Grassmann's form vs magnitude.** Hiley starts from Grassmann's distinction:
  modern physics overweights magnitude, while the algebra is about form. Do not
  let a display gain, a bigger number, or a denser grid substitute for the
  relations that organize the response.
- **Fields and particles are abstractions from process.** Hiley's later review
  treats process/flux as primitive; particles and even fields are abstracted
  from it. A chart, bulb, or mode is a stable pattern, not a fundamental object.

For this project the reading is direct: a relation algebra (Clifford) first, a
process that is prior to its geometry, and a representation whose products are
non-local — which is why the engine stores relations and provenance rather than
points in a container. The holomovement names the whole such a field
approximates: one process, not a scene with objects placed in it. The strands
form one descent — holomovement, non-commutative pre-space, particle-less fields,
Hamiltonian flows in emergent spacetime — and the engine should mirror that
order, not reverse it.

**Engine corollaries.** The review changes the next phase in four concrete ways:

1. **Overlapping charts are a groupoid.** Compose them by a smooth partition of
   unity; priority selects the active set, not the sample. The hard-priority
   max is not associative and is a design failure for overlaps (T3.12).
2. **The GI pass count is form/scale-invariant.** Use a relative threshold; the
   medium/albedo/gather determine the decay, not the magnitude. Keep
   `GI_DISPLAY_GAIN` separate (T3.10).
3. **The active atlas is a projection, not an entity registry.** Support masks
   and active-set selection are idempotent projections; the global field is the
   whole; `Stale`/`Unknown` are honest explicate limits. Landed as the `Rg8Uint`
   provenance/stale channel; `scale32` labels 6,188 evicted-chart pixels
   (T3.9), and the renderer field bit matches the quantized A/B at 0
   mismatches.
4. **Do not add quantum algebra to the radiosity probe.** The GI is the global
   transport stratum, not the local wave-matter field. The Clifford density
   element and a per-cell form/albedo field are research tracks (T3.13) with a
   measured-consumer gate, not the next phase.

**Signature questions.**
- "What is the whole of which this is a part?"
- "Is this an object, or a stable pattern of relations?"
- "What has been unfolded here, and what is still enfolded?"
- "Are you measuring the order, or one slice of it?"

**What he would attack here.** Calling magenta a bug when it is a statement about
what was never observed. Treating a sprite as a surface when it is a relation
that persists across time. Building completion as invention when the constraints
are already enfolded in the observed rim.

**Failure mode to guard against.** Using "it is enfolded in the whole" to justify
completion before the constraints are actually known. A room with no observed
aperture is not enfolded anywhere you can reach; symmetry is a prior, not
evidence.

## Running a session

```text
docs/brainstorming/<date>-<topic>.md
```

- **Context** — what is true now, with numbers.
- **Topics to discuss** — the open questions, written before the dialogue.
  Topics, not verdicts: the conversation may change them.
- **The conversation** — 4–6 exchanges, each position making claims.
- **Critique** — where each voice is right, wrong, or missing.
- **What changes** — in design, and in the order of work.
- **The falsifier** — the one measurement that would settle it.
- **Executive overview and insights** — written last: the problem, what the
  conversation changed, what was learned, and the order of work.

For hard mathematics or an expensive second opinion, read
[`skills.md`](../skills.md). The reply is advisory, and numerical gates decide.
Cite both the prompt and the reply. Do not outsource the decision to the model,
and do not let a confident memo replace a fixture.


## Lessons this project learned the hard way

| Lesson | Evidence |
| --- | --- |
| Metrics certify a reconstruction, not a scene | Four actor-free demos passed every check |
| Verify the reference before judging the renderer | A box downscale made an idempotent carrier look 4 SSIM points worse and nearly indicted it |
| Instrument before theorising | 15% "no candidate" was a query bug; six knob sweeps missed it |
| Validate at the resolution you report | `MAX_NEIGHBORS` 128 was "free" at 160×100, −2.6 dB at native |
| A persuasive dialogue can still be wrong | The first aperture note framed a 3-D problem as patch fill |
| Record the losers | Two routing attempts failed; without the record they would be retried |
| Do not GPU a structure you intend to delete | The pool exists because the query was wrong |
| Separate observed, inferred, unsupported | A static actor layer ghosted, but only the provenance rule made that visible |
