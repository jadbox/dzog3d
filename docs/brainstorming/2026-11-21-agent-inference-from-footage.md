# Agents from footage: infer relations, sample the rest, clone nothing

## Context

The first 3D observed slice fits a BSD Freedoom room frame and a bot walks it.
The frame contains a room, not agents; the question is general: from a Doom
screenshot, how can a procedural generator know what is a monster, how it
moves, attacks, dies, or whether an NPC is friendly?

The answer starts with an honesty boundary:

- **A still frame observes bodies, poses, placement, and level affordances.**
  It does not observe hostility, motion laws, attack laws, or death. Those are
  underdetermined.
- **A short video observes relations:** displacement, approach/retreat,
  projectile spawn, damage flashes, despawn, patrol periodicity. It still does
  not observe intent.
- **A generator that claims to know from one frame is inventing.** The useful
  contract is a *plausible* game with every invented mechanic labelled, not a
  clone of the source.

## The decision

Do not classify agents into game-specific types. Infer **relations and
affordances**, and when the evidence is missing, **sample a policy from a
prior** and mark it `Hypothesized`. The generated game is plausible, not a
reconstruction of the source's exact monster.

An agent hypothesis is a record, not a class:

```text
AgentHypothesis {
  body:      silhouette / capsule chain / field
  anchor:    level-bound or free
  motion:    idle | patrol | approach | retreat | flee   (law + parameters)
  interaction: contact | projectile | area | none        (range, cadence)
  hostility: targets observer? targets others? none       (relation)
  lifecycle: persistent | periodic | dies | despawns
  evidence:  observed tracks/events, or prior + context
  provenance: Observed | Inferred | Hypothesized
}
```

Hostility is a **relation**, not a type: an NPC is an agent whose policy does
not target the observer; a monster is one whose policy does. The renderer never
sees the difference; it sees sections, policies, and provenance.

## What a still frame can and cannot give

Observed from one frame:

- level planes, openings, cover, walkable floor (geometry/affordance);
- agent silhouettes, poses, facing, placement relative to cover and the
  observer;
- the observer's weapon/HUD if present (a prior on the observer's capability).

Not observed from one frame:

- whether the agent is hostile;
- how it moves, attacks, or dies;
- whether it is an actor, a decoration, or a level asset.

Priors can condition a guess: an armed observer, a threatening silhouette, a
narrow corridor, and a cluster of similar bodies make a hostile encounter
plausible. That is a **hypothesis**, not a fact. The generator should say so.

## What a short video adds

Tracks and events turn hypotheses into evidence:

- displacement per frame → speed, path, patrol period, approach/retreat;
- target correlation → does the agent move toward the observer, aim, or attack
  when the observer is in range?
- effects → projectile spawn, muzzle flash, damage, death/despawn;
- interactions → contact damage, line-of-sight, cover use.

Fit a small policy program to those statistics. Unobserved parameters are
sampled from a prior conditioned on the body and affordances. The label moves
from `Hypothesized` to `Observed` only for what the footage actually shows.

## Why this is procedural generation, not cloning

The footage supplies **constraints and statistics**, not assets:

- level geometry → affordances (cover, corridors, doors, hazards);
- bodies → silhouettes and rigs (sections/capsules), not the source mesh;
- motion/interaction → distributions (speed, range, cadence, damage), not the
  exact attack;
- palette/lighting → appearance priors, not textures.

The generator then *synthesizes* a new level and a new agent family consistent
with those constraints. The source monster need not appear; a plausible
hostile/neutral agent does. The evaluation is behavioral and affordance
coherency, not pixel identity.

## The conversation

**Carmack.** A still cannot tell you hostility. Stop trying. The pipeline is:
frame → level sections + body silhouettes; video → tracks/events → policy
statistics; missing parameters → prior sample; label everything. Then measure:
does the generated agent's speed/attack cadence/death rate match the observed
distribution, and can the bot play the result? If not, the generator is
inventing without constraints.

**Hiley.** The agent is a stable pattern of relations, not a type. Hostility is
a targeting relation; death is a lifecycle transition; attack is an interaction
relation. The form of the scene — cover, corridor width, the observer's weapon,
the body's silhouette — is active information that guides the prior. It does
not certify intent, but it organizes a plausible response. Do not call the
prior knowledge.

**Carmack.** And do not clone. The goal is a playable family, not the source's
exact monster. Use the footage to constrain the family; generate the geometry,
the spawns, the patrols, the damage model. The user should feel the same kind of
encounter, not see the same sprite.

**Hiley.** One more relation: a level asset (torch, door) is an anchored
periodic pattern with no policy; a free agent is unanchored with perception and
a policy. Both are section laws; the renderer sees sections. The generator's
job is to choose the binding and the policy, and to label the choice.

## What changes

1. **Agent hypothesis record** with evidence tiers and provenance; no
   `Monster`/`NPC` enum in the renderer.
2. **A prior sampler** conditioned on affordances: observer capability, body
   silhouette, cover, corridor width, cluster context. Every sampled parameter
   is `Hypothesized`.
3. **A video track/event fitter** (later): speed/path/patrol, target
   correlation, attack cadence, damage/death. Only these become `Observed`.
4. **Behavioral gate:** generated agents' motion/interaction statistics match
   the observed clip within tolerance; the bot can play the level; no
   per-game branch. For a still, the gate is playability + all invented
   mechanics labelled.
5. **Counterfactual revision:** when play contradicts a hypothesis (the NPC
   attacks, the monster flees), the label is revised, not overwritten.

## The falsifier

Given a 3–5 s clip of a Doom-like encounter, the generator must infer
speed/approach/attack/death statistics within tolerance, synthesize a playable
encounter with those statistics, and label every unobserved parameter. Given
only a still, it must produce a playable encounter whose hostile/neutral choice
is explicitly `Hypothesized`, not asserted. If it cannot, the agent inference
is not yet the next fold.

## Executive overview

The generator cannot know hostility or behavior from a screenshot, and it
should not pretend to. It can observe bodies and level affordances, infer
motion/interaction relations from video, and sample the rest from a prior
conditioned on the scene's form. The result is a *plausible game* with
provenance labels, not a clone: new geometry, new agent family, same
affordances and encounter statistics. Identity is provenance; hostility is a
targeting relation; death is a lifecycle transition. That is how a procedural
engine can make a living world from minimal footage without pretending to
recognize the source's monsters.
