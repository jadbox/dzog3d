# Team meeting: what makes a video a coherent playable world?

*2026-12-10. Carmack (measure first) × Hiley (whole first), per
[`../brainstorming.md`](../brainstorming.md). Prompt: pause, re-read the
book (Bohm & Hiley, *The Undivided Universe*, esp. ch. 15), the README,
and the philosophy paper; decide the direction for coherent worlds.*

## Context — what is true now, with numbers

- **Static fidelity passes its bar.** Native film-run ladder (true metres,
  inverse=1): 2 cm holdout MAE 3.5 (bar ≤20), 21 cm 18.7, 42 cm gap 22.5,
  tail 45–52.5. The remaining error is coverage/depth, not the warp law
  (every compositor variant measured neutral-or-worse).
- **The mesh carrier fixed coherence.** Fused DMESH3 surface + live
  witness warp: coherent at off-path poses (out/954/958), fine-step
  temporal max/median 3.9× vs density warp 96×. The user-visible "snap"
  had three measured causes: witness-cell pops (density), over-cap
  fallback to churning complex pages (mesh >700k tris; cap now 1.4M),
  and facet crawl (baseline, no spikes).
- **Close range is still wrong.** wk3 close pose (out/955/961): field
  holes (dotted see-through), giant facets on near pillars, blue sky
  through holes. Decimated stride-1 surface (edge collapse, 1.34M tris,
  out/963) shrinks facets; holes persist — they are where no view
  established contact.
- **Hand-play is unverified.** Automated window tests are contaminated
  by the user's real cursor (yaw drift 1.05→2.51 in logs). The one gate
  that certifies "playable" has never been run by a human.
- **Generality is single-sample.** 47 sources triaged: 3 ingest
  (film-run 3D, Raptor ×2 plane), 14 fragmented, 28 stationary, 2 error.
  Q2 refused by solver gates (honest). Film-run is the *only* validated
  3D free-roam bundle. No second moving-camera 3D capture exists in
  `sources/`.
- **Dynamics are unproven for moving cameras.** Excitation classification
  validated directionally only for fixed camera (Diablo, corr 0.94).
  Film-run warped-stack excitation is warp-disagreement dominated —
  validity not established. No counterfactual rollout has beaten a
  no-change control anywhere.
- **In flight, uncommitted:** horizontal-only mesh collision
  (`play_window.rs`; built, lib tests pass, window re-verification died
  mid-run when the session paused). Decimation script committed with
  this note.

## Topics to discuss (decisions, not topics)

1. **D1 — Next bottleneck:** static fidelity (holes/facets/collision)
   vs surface law (how the surface is extracted) vs process layer
   (dynamics under action)?
2. **D2 — Holes:** defect to fill, or horizon to label?
3. **D3 — Surface extraction:** iso-surface of the occupancy splat
   (current) vs zero level set of TSDF fused from the depth fields?
4. **D4 — Certification:** what measurement says "playable world" —
   hand-play judgement, bot rollout, or held-out prediction?

## The conversation

**Carmack:** Start with what we measured. Static poses passed their bar
months ago. The mesh stopped the melt and the pops. What remains
unverified costs almost nothing: the collision fix is written, and
hand-play is ten minutes of the user's time. Every hour spent polishing
facets before that gate is speculation. And name the wk3 number:
hole fraction at close pose, A/B against any new surface law. If a
change doesn't move that number, it didn't happen.

**Hiley:** You measure explicate slices and call the sum a world. In
ch. 15 the point is made precisely: a persistent form is a recurrent
pattern *renewed* by enfoldment/unfoldment; when renewal ceases the
form vanishes. A fused mesh is a form with no renewal law — a statue
of the walkthrough. The user asks for playable worlds: worlds that
answer action. Where in dzog does anything unfold under intervention?
Not yet. That absence, not facet size, is the distance between a
renderer of photographs and a world.

**Carmack:** Conceded on dynamics mattering — now price it. Diablo
rollout: fixed camera, excitation already validated, predict t+Δ
against a no-change control. One to two days, falsifier included. If
no-change wins, the excitation-as-mode idea is wrong and we record
the loser. Film-run dynamics need warp-residual validity first; a
synthetic moving pattern injected into a rendered sequence gives
ground truth in a day. Both are cheaper than a TSDF rewrite — but
TSDF is also about a day: marching tets exist, poses and depths are
in hand, `dp2_tsdf_probe` is precedent. Order by falsifier cost:
hand-play (minutes) → TSDF A/B at wk3 (a day) → Diablo rollout →
synthetic validity. Not by philosophical rank.

**Hiley:** On TSDF I agree, but for the principled reason, not the
schedule. §15.10: geometry emerges from contact relations; an
explicate order exists where the contact matrix reduces to local
form. A depth pixel *contacts* the surface at a measured distance —
that is a relation established. The occupancy splat discards exactly
this: it accumulates votes and forgets which side of the surface
each measurement came from. Marching the splat's iso-surface
inherits splat noise as fake geometry; marching a signed-distance
zero set respects the contacts. Holes then mean what they should:
no contact was ever established — a horizon, in the book's sense,
where explicate space dissolves and is differently definite beyond
it. That is D2 and D3 answered together: keep the sign, label the
horizon.

**Carmack:** The sign is a real distinction with a number attached:
hole fraction and facet error at wk3, holdout MAE. If TSDF measures
worse than density-iso, we keep density-iso and record it — the
principle doesn't outrank the measurement. On labelling: agreed,
with mechanism. Carry a vouched flag per triangle (DMESH3 has a
spare channel), tint unvouched/no-agree pixels Unknown in the
window. Sky-through-holes is a false explicate claim; Unknown is
information. Cheap once TSDF or density gives us the flag honestly.

**Hiley:** And D4: hand-play certifies a camera toy if nothing in the
world answers the hands. The certification that matters is
counterfactual: same present, two interventions, different lawful
unfoldings — the philosophy paper's shared-present rule. A bot that
walks, collides, and triggers a mode change predictable from the
excitation law is the gate. Hand-play is necessary evidence, never
sufficient.

**Carmack:** Then we agree on more than the staging suggests: verify
collision + hand-play first because it's minutes and unblocks every
later judgement; TSDF A/B second because it's a day and settles the
surface law with a number; Unknown labelling third, nearly free
after that; process gates fourth, Diablo first. What we do *not* do:
more decimation tuning, more warp variants (all measured dead), or a
second bundle attempt on stationary/fragmented sources.

## Critique — where both voices missed

- **Capture work (both missed, again).** Generality to 3D rests on one
  bundle from one capture. No in-repo work fixes that; it needs a
  second moving-camera capture from the user. Recorded as a blocker,
  not papered over with more film-run tuning.
- **Carmack's blind spot:** "playable" judged by hands alone certifies
  a statue with good collision. The process falsifier must not be
  indefinitely deferred behind surface polish.
- **Hiley's blind spot:** principled distinctions (sign, contact) are
  hypotheses until measured; TSDF may lose to density-iso on this
  capture. The book itself insists the mirror is limited — so is ours.

## What changes — order of work

0. **Verify collision + hand-play (minutes).** Rerun the scripted
   strafe test with the keyboard free; user hand-plays `out/963`.
   Falsifier: any interior-geometry frame, or user still feels snap.
1. **TSDF surface A/B (a day).** Fuse native depth fields into a
   truncated SDF on the bundle grid; marching tets; decimate to
   ≤1.4M; DMESH3. Compare at wk3 (hole fraction, facet error),
   fine-step temporal, 21 cm holdout MAE vs density-iso decimated
   (out/963). Loser recorded either way.
2. **Unknown-honest horizon (hours, after 1).** Vouched flag per
   triangle; window tints no-contact/no-agree regions Unknown
   (provenance), replacing sky-through-holes.
3. **Process gate 1 — Diablo rollout (1–2 days).** Predict held-out
   excitation from mode persistence vs no-change control (MAE +
   entity-mask F1 vs shuffled control). Decides excitation→mode.
4. **Process gate 2 — moving-camera validity (a day).** Synthetic
   moving pattern with known ground truth in a rendered sequence;
   warped-residual detector must recover it before film-run
   excitation is claimed.
5. **Generality (blocked on user).** Second moving-camera 3D capture.
   Until then: one validated 3D bundle + honest refusals.

**Recorded losers (do not retry):** manifold containment clamp
(user-rejected: containment ≠ generation); iso7/smooth3 surface
(witness agreement 66.8→61.9%); vertex-cluster decimation (187k
tris kept of 1.25M — degenerate loss; edge collapse kept 1.34M);
window GPU warp as free-roam carrier (melt + 96× pops measured);
stride-3 resampling (appearance); all appearance-sweep losers
already in the ledger.

## The falsifier

One measurement settles the direction dispute: **the Diablo
counterfactual rollout beats the no-change control on a held-out
segment** (excitation MAE and entity-mask F1, shuffled control
beside it). If it passes, the process layer is real and becomes the
main line. If it fails, excitation-as-mode is wrong, the statue
problem is deeper than surface quality, and the next question is
what law *does* renew the forms — not more rendering polish.

## Executive overview

**The problem.** Dzog can now unfold one static world coherently
(mesh surface + witness appearance, honest refusals elsewhere), but
"coherent playable world" needs three things it lacks: a surface law
that respects measured contact (TSDF, to be A/B'd), an honest horizon
where contact ends (Unknown labelling instead of sky-through-holes),
and a process law under which forms renew when acted on (excitation
→ mode rollout, unproven).

**What the conversation changed.** Surface polish (decimation,
collision radii, warp variants) is demoted from main line to
verification tasks. The book's contribution was concrete, not
decorative: contacts before points (why TSDF carries information
the splat discards), horizons are relative (why holes label as
Unknown), and persistent form = renewal (why the rollout falsifier,
not hand-play alone, certifies a world).

**What was learned.** The snap was three different failures wearing
one name; each had a different cause and a different cure. The
remaining wk3 holes are not noise to erase but statements about
where observation ended — the engine should say so.

**Order of work.** (0) verify collision + hand-play → (1) TSDF A/B
→ (2) Unknown horizon → (3) Diablo rollout falsifier → (4) synthetic
moving-camera validity → (5) second capture (blocked on user).
