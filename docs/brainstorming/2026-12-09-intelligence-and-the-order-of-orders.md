# Assessment: the order of orders, and where Rheo actually is

*2026-12-09. Sage review of the plan, the ledger, the generator design, and
Bohm & Hiley, `The Undivided Universe`, §§15.10–15.13. No new measurements
here; every claim below cites an existing ledger row or a book passage.*

## 0. Context, in numbers

- Engine v3 is landed against its plan: one clock, field matter (soliton),
  guidance ∇S, one strike law, GPU cloth, PGA camera, swarm; 1080p p95
  12.2–13.8 ms (ledger 8.x, whitepaper v3 Progress).
- Film-run champion: **35.58** full MAE, in-renderer density
  (`filmrun_density_narrow.rheob`), per-pose 29.1–41.1.
- Q2 (protocol v2): measurement **26.93**, product all-53-frames champion;
  former hole pose 121.2 → 21.4.
- River: blocked on capture (relIQR 1.173 vs film-run 0.168); champions
  72.88 honest / 67.02 median-flagged.
- The last ~25 ledger rows are carrier and statistic variants: median vote,
  trust weighting, spec lobe, normal-aware Laplacian, contact smoothing,
  cycle LOO, anisotropic deposits, recolor, prune, erosion, video depths,
  temporal median, PatchMatch hybrid, 12 fps, denser fuse, depth-ordered
  composite. Nearly all neutral or negative. That is not a run of bad luck;
  it is a plateau with a cause.

## 1. What is right

1. **The ontology is the asset.** One field, many lawful projections;
   identity as provenance; observer as idempotent; `Unknown` as an honest
   limit. This is the thing most systems lack, and it is already the
   renderer's law, not a slogan.
2. **The measurement discipline is real.** Fast/acceptance tiers, pre-
   registered falsifiers, losers recorded. Protocol v2 was a genuine
   correction: product fits all footage, holdout is a measurement
   designation. That separation is the right shape for any later
   "reasoning" claim too.
3. **The generator's skeleton is book-shaped.** Energy-as-loss, anytime
   valid iterates, whole-field transformations, scored only through
   observer projections. This is analysis-by-synthesis as enfoldment, which
   is exactly the method the book describes for the implicate order.

## 2. What is drifting

1. **Carrier tuning has hit the observation model.** Density voxel sweeps,
   splat kernels, occ thresholds, color narrow/wide, erosion, aniso: 39.13
   / 39.34 / 39.35 / 40.07 differences are noise around a ceiling set by
   capture (relIQR, surfel spacing, depth edges). The evidence says so
   repeatedly (9.16, 9.17, 9.35, 9.42). More variants will not move it.
2. **Appearance and play live on two different supports.** The density grid
   is look-only; the bot and `NavField` walk `scene.panels`, the scaffold.
   Ledger 9.39 showed those panels sit in front of the density surface.
   So the reconstructed world has *two* candidate surfaces: one to see,
   one to stand on. That is the Cartesian split the engine exists to
   dissolve, reintroduced at the reconstruction boundary.
3. **The product gate is P2/P3, and the current work is P0/P1.** The
   generator design says it plainly: "the bot task is the product";
   P3 is "intervention separates animating asset from agent". The earlier
   panel/body-plan path completed missions (`out/313–346`); the field-native
   lineage has recognizable stills and no free body that walks them. We are
   optimizing the face that is already furthest along.
4. **Process memory is weaker than data memory.** The film-run champion's
   fuse recipe (≈322k surfels) was not stored as an artifact; rebuilding
   under v2 produced 1.26M surfels and 38.07 at the same picks vs the
   champion's 33.57 (9.42). Bytes were cached; *the reason for the recipe
   was not*. That is a reasoning failure, not a rendering one.

## 3. What the book actually says about intelligence

Not "a bigger model". §15.12:

> "the possibility of going beyond any specifiable level of subtlety is
> the essential feature on which the possibility of intelligence is based."

and the metaphor that follows: thought as **"a series of more and more
closely woven nets"** — each finer net catches what the coarser net
implies, and holds a further content the coarser net cannot. Each level is
surveyed by a subtler level, indefinitely; each level is a *physical* side
to the level above and a *mental* side to the level below. §15.11 extends
this to an **order of implicate orders**, with two-way relationships rather
than a one-way hierarchy. §15.12's conclusion is not dualism:

> "there are not two processes. Rather, it is being suggested that both are
> essentially the same."

and the relation between levels is **participation** ("to partake of" and
"to take part in"). §15.13 closes with the mirror: "the universe is making
a mirror to observe itself", and every mirror is limited — "Every thought
is a limited abstraction from the indefinitely great subtlety of the
implicate order as a whole."

Read as architecture, that is a precise specification:

- intelligence = a **tower of lawful projections** of one support;
- each level is a *quotient* of the level below (finer net, not new world);
- each level has **two-way** traffic: it is constrained by what it
  summarizes, and it organises what it summarizes;
- the truth criterion is **re-unfolding**: a level that cannot be unfolded
  back to the level below (within tolerance) has stored, not understood;
- provenance is what keeps the tower honest: `Observed`, `Inferred`,
  `Predicted`, `Unknown`.

This is the engine's own motto applied to abstraction itself: one field,
many lawful projections. It is also the only version of "super
intelligence" that does not reintroduce a homunculus outside the field
(the IGUS/machine reduction the book explicitly rejects at the end of
§15.13).

## 4. The route that converges playability and intelligence

The elegant fact: **the bot task and the intelligence tower are the same
route.** A body that walks the reconstruction needs support, apertures and
contact (level 2); an agent that separates a torch from an enemy needs
process signatures and intervention (level 3); "what happens if…" needs
counterfactual rollout (level 4). None of it is per-game, and all of it is
measurable by re-unfolding.

### 4.1 One support for look and touch (the P2 gate)

Derive collision and navigation from the *same* occupancy the density
march reads (or the TSDF iso-surface of the same evolved field), not from
the scaffold panels. Retire the scaffold from the reconstruction path, or
label it explicitly as the classical-limit fallback.

- **Gate:** a free body traverses the film-run and Q2 bundles, contacts the
  ground, passes the observed aperture, and returns; the visual surface and
  the collision surface are the same surface (no floating, no clipping).
- **Falsifier:** if the bot only walks when it walks the scaffold, the
  field is not yet the world; record it.
- **Cost:** ~1–2 days on the existing `NavField` seam (it already takes
  panels; give it an occupancy provider).

### 4.2 Level 2 — relations as a first-class quotient

`rheo-relations` already computes planes, regions, apertures and support
control; today it is offline evidence plumbing. Promote it to a level of
the live complex: a relation is a distinction over the one support with its
own provenance.

- **Gate (re-unfolding):** every relation predicts observable pairs at
  holdout poses — contact, reachability, same-surface, aperture crossing —
  against a shuffled/control graph. Relation F1 and prediction error, with
  the control beside it.
- **Why it matters:** support, aperture and contact are exactly what the bot
  consumes. This level is the bridge from "looks" to "walks".
- **Cost:** ~1 week, no new data structure.

### 4.3 Level 3 — process signatures (torch vs enemy)

Per region, the temporal signature of the same support: appearance residual,
occupancy change, motion, and support change. Fit a small, general
vocabulary of behaviours — static, periodic, monotone, switching — and a
state attractor with a separatrix for "reacts to the observer".

- **Gate:** an intervention (occlude the region, change the observer's
  position, wait) separates an animating level asset from an agent with no
  type label. This is generator P3, stated as a falsifier.
- **Control:** the same probe on the fixed/static family must not fire.
- **Cost:** ~1 week on cached sequences (Q2/Doom already in `sources/`).

### 4.4 Level 4 — counterfactual rollout

The generator's analysis-by-synthesis applied to an intervention: remove a
support, move a light, strike a surface, and unfold the field forward.
Where observations exist, score the rollout; where they do not, label it
`Predicted`. This is the "powerful reasoning" face: answers come as field
rollouts with provenance, not text.

- **Gate:** on a held-out temporal segment, the rollout beats a static
  (no-change) control on occupancy/appearance prediction, and every
  unobserved consequence carries `Predicted`.
- **Cost:** ~1–2 weeks after 4.1–4.3; it reuses `dzog-solve`'s rollout.

### 4.5 The tower's self-selection (the actual "super" step)

The choice of quotient — what counts as a distinction at level 2/3 — is
itself evolved against re-unfolding error (the book's finer nets; the
generator's existing support refinement). This is where the system stops
being a fixed pipeline and becomes a system that *chooses its own
abstractions*. It is measurable: the depth of the tower that still
re-unfolds to the observations, on held-out data, with the control.

- **Gate:** adding a level must reduce held-out re-unfolding error by a
  pre-registered margin, or it is rejected (the "abstraction pays rent"
  rule already in the rheo-llm review).

## 5. What to stop, what to pin

- **Stop** carrier/statistic variants on the density pipeline. The plateau
  is capture-side and support-side; the ledger already names it.
- **Pin** the champion as a *recipe artifact*: fuse stride/voxel, anchor,
  density voxel/scale/gain/narrow, builder env, and a digest. One command
  rebuilds byte-identically. This is cheap and prevents a repeat of 9.42.
- **Do not** bolt an LLM onto the engine as the "reasoning" layer. The
  `rheo-llm` review already reached the right verdict: flat baseline first,
  every abstraction pays rent, provenance is the product. Keep it as the
  *symbolic projection* of the same tower (facts and relations are both
  quotients), not a second brain and not a homunculus.

## 6. The honest uncertainty

- One-support play (4.1): medium-high. The seam exists; the risk is that
  the evolved field's occupancy is too noisy to walk without the scaffold.
- Level-2 relations paying rent: medium. The relation crate is real; the
  gate (re-unfolding, with controls) has not been run on the field-native
  lineage.
- Torch/enemy separation by intervention: medium. The capture constraint is
  the same one that blocked the sprite track (ledger: aim-locked footage,
  no lateral slide). Q2/Doom may suffice; river does not.
- Counterfactual rollout: medium-low until 4.1–4.3 are green.

The order is chosen so each step de-risks the next and every step is
falsifiable in a week or two. The failure mode to guard against is the one
this project has already paid for twice: a beautiful abstraction that is
never unfolded back to an observation.

## 7. Aphorisms (for the record, not the whitepaper)

- The field is not the world; it is the world's way of being remembered.
- A representation that cannot be unfolded has been stored, not understood.
- Intelligence is not a larger net. It is the willingness to weave a finer
  one and the honesty to say what it failed to catch.
- The measure of the tower is the depth that still returns to the ground.
