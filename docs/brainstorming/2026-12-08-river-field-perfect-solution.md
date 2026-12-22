# Perfect-solution session: river field quality vs PatchMatch — 2026-12-08

> Carmack/Hiley dialogue per `docs/brainstorming.md`; philosophy per
> `implicate_model_philosophy.md` (process before objects; form not
> magnitude; the virtual is not a collection of guessed futures).
> Numbers: tasks.md ledger 9.07–9.22. Advisory voices; gates decide.

## Context (measured)

- Film-run density carrier: **39.35 full MAE** packed-verified, upright,
  recognizable (out/650–657). Remaining softness = surfel spacing +
  color averaging in the field itself.
- River: fine density **72.08** (honest packed), coarse density 67.21
  (median-flagged), soup 76.6–95.1. Field proxy 55.55 vs film-run
  39.28 — the gap is in the field, not the carrier.
- Every post-field lever measured neutral/negative: evolution rounds
  (plateau @r3, then coverage collapse), spec lobe (unidentifiable,
  S≈0), normal-aware Laplacian (neutral), recolor (loses), pruning
  (6/1.04M dropped), path erosion (no-op), 12 fps capture (worse:
  proxy 60.06), video-batch DP2 depths (worse: fuse 62.99 vs 56.50).
- PatchMatch stereo (COLMAP, native res, 1600px cap) already ran:
  17.2 min, geometric+photometric maps for all 96 river frames sit in
  `/mnt/storage/opencode/river_pm_ws/stereo/depth_maps/`. Conversion
  to depths was mid-debug when this session was called.

## Decision

**Buy river depth consistency from COLMAP PatchMatch (finish the
conversion, ~1–2 h), or grow it inside dzog-solve with a Clifford-native
term (median-meet update, relation-based smoothing) — which buys river
field quality next, and what settles it?**

## Topics to discuss

- What is the 17 minutes of PatchMatch actually worth now that it is
  spent — sunk cost or free hypothesis test?
- Is multi-view consistency a property of the *depth estimator* or of
  the *field energy*? (PatchMatch enforces it in image space;
  dzog-solve enforces mean consistency at surfel level.)
- The median vs mean question: every solver update today averages
  (votes, EMA colors, Laplacian). Which measured losses were actually
  outlier-driven (water flicker, vegetation) where a form-statistic
  (median) is the principled replacement?
- Capture as a product surface: the spec-lobe failure proved angular
  diversity is the binding constraint, yet dzog-gen emits bundles
  silently regardless. Should capture quality be a measured gate
  (like the Doom 50% registration honesty guard)?

## The conversation

**Carmack:** "Price the test, don't philosophize it. PatchMatch
already ran — 17 minutes of GPU is spent, sunk. Finishing is
mechanical: `stereo_fusion` to a fused point cloud, convert to our
field format, fuse-proxy it. If the proxy doesn't beat 56.50 by 3+
points, the avenue is closed forever and we record it. That's two
hours to a number. The alternative — inventing a new solver term —
has failed four times in a row this week (spec, normal-aware,
recolor, more rounds), each time for a measured reason. My claim:
PM depths are multi-view consistent by construction (geometric
consistency filtering is exactly the outlier rejection our mean-vote
lacks), so the fused proxy lands ≤53. If it doesn't, depth source
was never the lever and I stop proposing solver terms too."

**Hiley:** "You are pricing the explicate again. Notice what your
own ledger says: every large loss sits at a representation boundary
— depth cache naming, focal scaling on downscale, three different
scale anchors, a mirror bug between two camera conventions. PatchMatch
adds a sixth boundary and a new binary format to misparse. The book's
answer is structural: observations are *relations* — a camera motor
composed with a ray line, met with a tangent plane. Our solver already
has that meet; what it lacks is composition discipline. Votes from
many views are averaged, which is magnitude thinking: the mean is
sensitive to exactly the flicker outliers water produces. The form
statistic is the median of the meets. And smoothing: we smooth over
Euclidean neighbors in a container grid — Cartesian atoms. The
relation-first neighborhood is the view graph: surfels that share
frustums smooth together, surfels across an occlusion boundary do
not, no normal-dot heuristic needed. My claim: median-meet updates
alone (no clip constant, no step schedule magic) improve film-run
proxy by ≥1.0 at equal rounds, because the ±0.3 m clip and mean are
magnitude hacks the median replaces for free."

**Carmack:** "The median is a one-line statistic change in the depth
vote — I'll take that bet, it's an afternoon. But your view-graph
smoothing is a research project wearing a hard hat: per-surfel view
sets at 1M surfels is a memory problem before it's a math problem.
And it still doesn't answer the only question that matters for
river: is the *input depth* wrong, or is our *use* of it wrong?
PatchMatch answers that in two hours with a number I already paid
for. Order by price: PM test first (2 h), median-meet second
(half day), view-graph last if both fail. Your turn to price
yours."

**Hiley:** "Agreed on order, with the condition the falsifier is
written down before either runs, so a failure closes the avenue
instead of spawning a variant. That is the discipline your ledger
already learned the hard way — the grey cap, the bg takeover at
occ 0.8: numbers without a pre-registered interpretation become
gaming. One more structural point: both proposals treat river
murk as a computation problem. But the near-bank surfels are
*correct* — the camera genuinely passes within a meter of wet
rock. What is missing is not consistency; it is that single-color
surfels cannot represent grazing-incidence texture. That is a
representation limit, and it is also why film-run stays soft.
Form before magnitude: the field stores averages where the world
has discontinuities. Edge-aware anything is a patch on that."

**Carmack:** "Then we agree on the experiment order and the
interpretation discipline. PM first because it's bought. Median
second because it's cheap and principled. View-graph only if both
fail. And the capture metric — dzog-gen should *refuse or warn*
when angular spread is too narrow, the same honesty guard that
refuses Doom bundles at 2/117 registration. A user hand-held clip
with no parallax diversity should fail loudly at capture time,
not silently at gate time three hours later. That's the cheapest
product win on the table."

**Hiley:** "Accepted — with the label discipline: the capture
metric is an observer projection (what this trajectory *could*
observe), reported as such, never as world quality. Provenance
for trajectories, same as texels."

## Critique — where each voice is right, wrong, or missing

- Carmack right: sunk cost should be harvested; PM test is the
  cheapest decisive measurement available (2 h to a number).
  Wrong risk: "two hours" for a format conversion through an
  unfamiliar binary + new scale anchor — could be four. The
  falsifier must include the timebox.
- Hiley right: boundaries are the measured bug source (three this
  week alone); median is the form-statistic the mean-vote lacks.
  Wrong risk: view-graph smoothing is a refactor priced in days
  with no measured consumer — deferred until median-meet reports.
- Both missed again (the recurring pair): **capture** — neither
  priced telling the user *before* the pipeline spends an hour
  that a clip cannot support angular diversity; and **process
  gates** — dzog-gen currently refuses only on registration
  fraction, not on observability quality.
- Neither priced: PM depth maps are at 1600px cap (matching
  surface), so PM-vs-DP2 comparison confounds resolution with
  algorithm. The falsifier must compare at matched scale anchor
  (DP2-derived 0.8030) and state the cap.

## What changes (order of work)

1. **Finish PatchMatch test (timebox 2 h):** `colmap stereo_fusion`
   (geometric input) → fused points → meter conversion at the
   DP2 anchor (0.8030) → fuse-proxy via existing splat scorer.
   No pipeline rewrites; depth cache swap only if it wins.
2. **Median-meet depth vote in dzog-solve (half day):** replace
   mean-vote + ±0.3 m clip with per-surfel median residual across
   views (bounded small-vector accumulation). A/B proxy on both
   videos at equal rounds.
3. **Capture observability metric in dzog-gen:** per-surfel view
   cone spread reported at bundle time; refuse/warn below a
   measured threshold (labelled observer projection).
4. View-graph smoothing: deferred until 1–2 report.

## The falsifier

- PatchMatch avenue: PM fuse proxy **< 53.0** on river (vs DP2's
  56.50, same anchor/scorer) within the 2 h timebox, else closed
  permanently and recorded.
- Median-meet avenue: film-run proxy improves **≥1.0** at equal
  rounds/smooth vs mean-vote, else closed.
- If both fail: river field quality is capture-bound; effort moves
  to the observability gate (item 3) and stops chasing carrier
  or energy variants.

## Executive overview

The pipeline's measured losses now form a pattern: every stage
boundary has produced at least one bug (naming, focal, anchors,
mirror conventions), and every solver-side term added since the
plateau has measured neutral. The remaining unknowns are input-side:
is the depth wrong (PatchMatch test, already paid for), is the vote
statistic wrong (median-meet, half a day), or is the capture itself
insufficient (angular diversity, measurable at capture time)?
The order above prices them cheapest-first with pre-registered
falsifiers, so each outcome — win or lose — closes an avenue
permanently instead of spawning a variant. The structural lesson,
in the book's terms: consistency is a relation between observations,
not a magnitude averaged over them; and a trajectory that never
observes a surface from diverse angles cannot be repaired
downstream — that limit should be named at capture, as provenance,
not discovered at the gate.
