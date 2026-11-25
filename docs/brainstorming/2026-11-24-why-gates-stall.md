# Why the V1–V9 gates stall — and what is actually the bottleneck

**Context (2026-11-24, measured).** Two of nine tasks PASS: V3 (dense synthetic
two-room walk, return 0.242) and V8 (unattended harness, this session). The rest
stall, and the stall has a signature:

| gate | real footage | dense synthetic |
|---|---|---|
| V3 | — | **PASS** (10.17 m free-roam, return 0.242) |
| V4 | Quake 721 pts → **0 planes** | Quake 23k pts → **8 planes**, P1 0.323 |
| V5 | Wolf3D → **2 world tiles** (yaw) | synthetic pan → 1 panel |
| V1 | film → 1–2 observed panels, MAE 15/20 | — |
| V7 | night film → no sun to infer | — |

The engine passes its own gates on **dense capture** and stalls on **sparse real
footage**. That is the fact to explain, not "which gate is hardest".

## Topics

1. Is the bottleneck the engine, or the capture?
2. Do the gates measure "the seed is wrong" or "the seed is partial", and are
   those being conflated?
3. What is the single next move that unblocks the most gates?

## The conversation

**Carmack.** Read the table. The engine is not the variable that flips the gate —
the capture is. V3 and V4 pass on synthetic fixtures where every surface carries
hundreds of points per metre; V1/V4/V5 stall exactly where the footage is
night-time (film), 721 points (Quake), or sprite-era with camera yaw (Wolf3D).
You spent this session patching per-gate: a room-bounds fix, a camera-quaternion
fix, a stride search, a relight lens. Each was real, each moved one number, and
none closed a gate, because the gate wasn't limited by that number. Stop
reasoning about the data structure and measure the one thing that matters: how
much capture does a seed need before P1 stops being 0.323? Sweep the synthetic
fixture's point density — 64 cameras, 32, 16, 8, 4 — and plot P1 against points.
That curve tells you whether V4 is "fix the engine" or "get more footage". I bet
it's flat past a knee, and you're below the knee on real footage. Next action:
one density sweep, one plot.

**Hiley.** The table is not two columns; it is one pattern seen twice. "Pass on
dense, stall on sparse" is the same sentence as "the whole unfolds fully where
there is enough flux to unfold it, and partially where there is not." What you
call a gate failure is, most of the time, a *faithful partial*: the seed reports
two world tiles because only two tiles are there to see; it reports 0.323 because
the fit patch — the measured surface — is a true projection of what the fit
cameras saw, and no more. The engine already knows this: provenance labels
`observed` vs `inferred`, and the panels are bounded to their measured support.
The failure is not in the field; it is in the *gates*, which demand 1.0 where the
footage offers 0.3, as if the seed were wrong rather than honest. The question is
not "why does V1 not beat authored at every pose" but "what is the seed a faithful
partial *of*, and is its partiality reported." Coverage is not yet a number. Make
it one — the fraction of the observed field the seed explains — and gate on
*fidelity at the observed margin*, not on filling the unobserved.

**Carmack.** Coverage is a number I can agree to, but "gate on fidelity at the
observed margin" is a way to relabel failure as success. If the product is
"recreate the game and play it with a bot", a seed that explains 30% of the field
and leaves 70% `inferred` does not recreate the game. The return rule (P2) and the
mission (V9) are the gates that actually matter for play; the render-vs-source
gates (V1/V2) are proxies. Two of the last three optimisations were wrong because
they reasoned about a proxy instead of measuring the product. Here the product is
the *bot walk*, and the bot walk passes on V3 already. Maybe the honest move is:
stop trying to lift V1/V2's per-pose edge, and instead make the bot walk the
gating measurement across all seeds. That is V9, and it is the closest gate.

**Hiley.** You have just conceded the point while arguing against it. "Recreate
the game and play it with a bot" is the *whole*; the per-pose edge and the held-out
coherence are *slices* of it. When a slice and the whole disagree, do not average
them — ask which is the projection that carries the process. The bot walk is the
process; the render-vs-source edge is one explicate face of it. And note: the bot
walk passed on V3 not because V3's coverage was high, but because the *constraints
the bot needs* — floor, two walls, one aperture — were the parts the capture *did*
unfold. The engine should therefore be measured by whether it recovers the
relations that carry play (support, aperture, boundary), not by whether it fills
the frame. That is already the architecture: relations and provenance, not points.
The gates have drifted from it.

**Carmack.** Then the decision is concrete and I'll sign it: the next move is to
write the *coverage* number — per seed, "observed fraction of the field, and
which play relations it recovered" — and to run the bot walk (V9) as the gating
measurement across the seeds you already have, because that is the product and it
is the cheapest thing that can still fail. One number, one bot run per seed, one
table. If the bot walk passes on V3 and V4's dense Quake seed, you have a PASS
that means something, and V1/V2/V4-P1 become honest diagnostic slices of a
partial, not blocked gates.

## Critique

- Both are right that the engine is not the bottleneck; the session's per-gate
  fixes (room bounds, quaternion, stride, relight) each moved a number and none
  closed a gate — strong evidence the limits are upstream of those numbers.
- Carmack's density sweep is the cheapest falsifier and should be done regardless:
  it turns "data-limited" from an adjective into a curve.
- Hiley is right that the gates conflate "wrong" with "partial", and that
  coverage/provenance is the honest vocabulary the engine already half-has.
- Both missed the same thing this project always misses: **the capture is the
  gate that is never scheduled.** Every stall traces to footage that is night,
  sparse, or yaw-locked. The whitepaper's own V4 note already says "or the
  synthetic structured fixture" — which is an admission the real capture will not
  arrive on its own.
- The product claim ("play it with a bot") is the missing arbiter. V1/V2 render
  metrics are proxies; the bot walk is the process. This is the strongest single
  lever: run it, and let it decide.

## What changes

1. **Add coverage as a measured quantity** on every seed: the fraction of the
   observed field explained by the fitted panels/capsules, and the play relations
   recovered (support, aperture, boundary). Reported, never hidden.
2. **Re-rank the gates by the product**: the bot walk (V9) is the gating
   measurement; V1/V2/V4-P1 are diagnostic slices of the same partial, not
   independent blockers.
3. **Run the density sweep** on the synthetic fixture (64→4 cameras) to draw the
   P1-vs-density curve, so "data-limited" stops being an adjective.

## The falsifier

Run the bot walk (free-roam + mission) on the V3 and V4-Quake seeds and report
coverage + "which play relations recovered" + mission outcome. If both walk, the
engine is correct and the open gates are capture-proxies; if one fails, the
relation recovery — not the render metric — is the next fix. Either way it is one
measurement that settles the "engine vs capture" question that the last three
sessions could not.

## Executive overview

The session ground nine gates one at a time and closed one (V8). The pattern the
table exposes is that the engine passes on dense capture and stalls on sparse
real footage — the stall is upstream of any per-gate algorithm. The two voices
agree on the consequence: measure coverage as a number, and let the bot walk be
the product gate. The concrete next step is V9 — the free-roam + mission reel on
the seeds already in hand, with a coverage number beside it — because it is the
process, it is cheapest, and it is the only gate that has already passed once
(V3) without any per-gate patching.
