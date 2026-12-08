# Iteration speed design session — 2026-12-08

> Carmack/Hiley dialogue per `docs/brainstorming.md`; philosophy per
> `implicate_model_philosophy.md`; book: Bohm & Hiley, *The Undivided
> Universe* (local `../The_Undivided_universe.md`). Numbers: tasks.md
> ledger 8.63–9.04 and this session's runs. Advisory voices; gates decide.

## Context (measured)

- Generator chain today: cold seed build **1m58s**, cache-hit rebuild
  **21.6s byte-identical** (theme fit 130s and exposure ~90s are
  digest-cached; from-evidence ~12s is not). dzog-gen prints per-stage
  timings. SfM caches by work dir; DP2 depth caches per frame.
- Bundle gate: 6 holdout poses, ~40s per bundle (24 warmup frames +
  6 renders + Python scoring). Three bundles ≈ 2 min.
- Field evolution rounds: ~55s evolve+mesh+pack + ~45s gate ≈ 100s
  per round, and rounds 2–3 *regressed* the renderer gate
  (73.36 → 73.62 → 74.80) while the Python splat proxy improved —
  the proxy is not the product projection.
- Best bundle: depth-TSDF mesh, gain 1.5, prox 0.8, NN colors, flat
  branch — **62.69 MAE** (class-compensated g1.5; g1.0 = 63.34).
  Field fidelity (splat proxy): 37.84.
- Screenshot pain is real: renders read as facet confetti/voids even
  when MAE improves. MAE alone under-reports perceptual failure.

## Decision

**How do we get 5–10× faster iteration without weakening evidence:
(a) keep optimizing stages of the current multi-representation
pipeline, or (b) unify into one persistent solver whose only scorer
is the renderer, with cheap proxy gates for steering?**

## Topics to discuss

- Where wall time actually goes per iteration type (new geometry vs
  appearance-only vs gate-only), measured, not guessed.
- Two-tier gating: fast proxy (splat/low-res) for steering, renderer
  gate for acceptance — when does the proxy mislead (rounds 2–3)?
- Caching discipline: digest identity vs approximate reuse; what must
  never be cached (holdout scoring inputs).
- Representation boundaries as the root cost: every stage boundary
  has produced at least one measured bug (sign flip, scale mixing,
  warmup indexing, section-path sanitization ×3).

## The conversation

**Carmack:** "Profile first, philosophy second. Cold build is 118s:
theme 130s is cached-hit prone, exposure batch ~90s, from-evidence
12s, gate 40s per bundle. The iteration loop people actually run —
change geometry, rebuild, gate — is ~100s a round and the last three
rounds bought nothing. Two moves pay immediately. One: a fast gate
at 320×180 with 3 poses for steering, full gate only for acceptance;
measure the correlation once, then trust it with a stated error bar.
Two: `dzog-gen --fast` skips theme and exposure — geometry-only
bundles for iteration, full dress only at acceptance. Claim: steering
cycle drops under 30s and the fast gate's ranking matches the full
gate on the last four bundles we measured. If it doesn't, it's
ceremony and we delete it."

**Hiley:** "You are optimizing the explicate machinery again. Every
stage boundary in this pipeline has cost a measured bug — offsets
flipped, scales mixed, paths unsanitized three times. The book's
answer is structural: one support, successive transformations of it
(§15.7), observation as projection (§15.7 idempotents). A cache keyed
by digest is the same idea in build clothing — identity of the
transformation, not approximation of it — and I support it. But the
5–10× does not come from caching theme fit; it comes from deleting
representations. The splat proxy and the renderer gate disagree
because they are two different projections of two different records.
Unify the record and the scorer, and iteration cost collapses to
'same process, next transformation' — warm-started, anytime. Until
then every speedup is local anesthesia."

**Carmack:** "Unification is a two-week refactor with four workers'
reach. The proxy already steered evolution to 37.8; the renderer
gate then disagreed by round. Fine — but the fix that ships this
week is making the disagreement cheap to detect: score every round
through the renderer at low res, keep the splat only as a diagnostic.
And cache from-evidence too: 12s is 12s when the loop is 20s.
Claim stands in seconds, yours stands in architecture. Both can be
true; order them by price."

**Hiley:** "Agreed on order, with one condition: the fast path must
never become the acceptance path by drift. Label every score with
its projection — proxy, fast gate, full gate — the way provenance
labels every texel. A number without its observer is magnitude, not
form (§3.2). And the unified FieldState remains the destination in
tasks.md, not a someday-note: it is the only move that removes the
boundary bugs instead of pricing them."

**Carmack:** "Accepted. Fast gate for steering, full gate for
acceptance, labels on every number, from-evidence cached by digest,
--fast geometry-only mode. And the FieldState unification stays the
named next architecture — falsifier below decides when the cheap
path stops being enough."

## Critique — where each voice is right, wrong, or missing

- Carmack right: measured stage costs beat architecture taste; the
  fast gate + skip flags are days, not weeks. Wrong risk: a proxy
  that steers rounds 2–3 in the wrong direction (already measured!).
- Hiley right: boundaries are the measured bug source; digest
  identity is the correct cache semantics. Wrong risk: unification
  first would spend the week re-deriving what the gate already
  measures.
- Both missed, again: **capture** (96 frames bounds everything) and
  **gate plumbing cost** (half of today was gate/debug plumbing —
  warmup indexing, caps, warmup frames; a fast gate must be
  *simpler*, not just smaller).
- Neither priced: bundle pack/unpack churn (~120 MB bundles copied
  per experiment) and /tmp disk pressure (hit 100% once today).

## What changes

1. **Two-tier gating, labelled:** `--fast` gate (320×180, 3 poses,
   warmup 8) for steering; full gate (640×360, 6 poses, warmup 24)
   for acceptance. Every reported MAE carries its tier.
2. **`dzog-gen --fast`:** geometry-only bundles (skip theme fit and
   exposure) for iteration; full dress at acceptance. Profile flag
   `skip_theme`/`skip_exposure` already exist in seed_build.
3. **from-evidence digest cache** keyed by (evidence, primitives,
   frames digest, dense-points) — the last uncached 12s stage.
4. Tasks: 10.9 decision order updated; new speed falsifier below.

## The falsifier

Fast gate (320×180/3 poses) must rank the last four measured bundles
(62.69 class-comp g1.5, 63.34 g1.0, 67.04 gain-1.5 flat, 69.53 gain-1.0
flat) in the same order as the full gate, within ±2 MAE. If it
misranks, the fast tier is deleted and steering returns to the full
gate — recorded, not rationalized.

## Executive overview

The pipeline is no longer slow because computers are slow; it is slow
because five representations each re-derive the world and two scorers
disagree. The measured path to 5–10×: cache by digest identity
(done for theme/exposure; from-evidence next), gate cheaply for
steering and fully for acceptance with labelled tiers, and skip
appearance stages during geometry iteration. The structural fix —
one FieldState scored through the renderer — remains the named
destination (8.94 plan), now with a priced on-ramp: every cheap
tier is a projection of the same record, labelled as such, so the
unification removes boundaries instead of adding a sixth.
