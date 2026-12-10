# Team meeting: how to demonstrate dzog to the world

*2026-12-10 (second sitting). Carmack × Hiley, per
[`../brainstorming.md`](../brainstorming.md). Prompt: step back, re-read
the README and *The Undivided Universe* (ch. 15's mirror passage),
decide how to demonstrate the renderer to the world.*

## Context — what is true now, with numbers

- **One validated 3D world.** Film-run native bundle: 2 cm holdout MAE
  3.5 (bar ≤20), 21 cm 18.7, coherent off-path poses, mesh collision
  verified (exact triangle distance 0.123 at every wedged pose), walk
  MP4 out/959.
- **Two plane worlds, one binary.** Diablo II and Raptor one-sheet
  fields render at NCC 1.000 through the ordinary player; six shots,
  exits 0, sheet out/914. Same code path as the 3D world.
- **One honest refusal.** Q2 RTX capture: 10/20 connected, cycle p90
  3.93°, closure 8.18° — the solver refuses and says why.
- **Triage of all 47 sources:** 3 ingest (film-run 3D, Raptor ×2
  plane), 14 fragmented, 28 stationary, 2 error. The corpus, not the
  engine, is the generality limit today.
- **TSDF contact surface (in flight):** 491k tris, **98.2% of vertices
  witness-vouched** (density-iso: 66%) — the surface sits on measured
  contacts.
- **The killer feature is not yet on the demo path.** Provenance tint
  (observed/inferred/hypothesised) works on the CPU warp and headless
  record path, but the mesh/GPU path is untinted. The one thing no
  splat or NeRF can honestly copy is currently invisible in our best
  artifact.
- **README is stale where the world enters.** It still describes COLMAP
  as the front end; the actual path is one command
  (`dzog-gen <video> <out.rheob> --work DIR --dense`), and the README's
  "any walkthrough video becomes a playable world" overclaims against
  the triage table.

## Topics to discuss (decisions)

1. **D1 — What is the demonstration:** a highlight reel, or a
   reproducible experiment a stranger can run?
2. **D2 — Which single artifact carries the claim?** (sheet, MP4,
   script, README)
3. **D3 — How do we show limits without gutting the demo?**
4. **D4 — What is the demo's falsifier** — the measurement that would
   tell us the demo is empty?

## The conversation

**Carmack:** A demo is a claim plus a reproducer. Right now we have
neither: the README's recipe does not run, and every artifact in `out/`
was produced by commands only we know. Fix the order: one script that
takes a bundle and emits the artifacts deterministically, one README
section that a stranger can follow with no context, numbers printed
beside every image. The MP4 is a by-product of that, not the point.
And put the numbers *on the image* — "held-out 21 cm, MAE 18.7, bar 20"
printed under the frame. If we're not willing to print the number, we
should not show the image.

**Hiley:** Agreed on the reproducer, but the claim you are demonstrating
is still only "it looks right from where the camera was." The book's
mirror passage says every mirror abstracts some features and reflects
them from a limited perspective; a demo that never shows its horizon is
a mirror pretending to be a window. The demonstration must show the
*order*: the same street at a pose no camera took; a pixel that says
"inferred"; a surface that says "unknown here." That is what makes it a
world rather than a photograph. And the refusal is not an embarrassment
to hide in an appendix — it is the most Data-like thing we do: the
engine states what it cannot conclude.

**Carmack:** Then we agree on the artifact list, and I'll take the
ranking: (1) source | world | novel pose | provenance, four panels,
numbers under each — that single sheet carries the whole claim; (2) the
walk MP4 with those panels as chapters; (3) the refusal sheet; (4) the
reproducer script. The provenance panel is the one that can't be
faked, so it leads. Which means we cannot ship the demo until
provenance works on the mesh path — that is a real bug for this goal,
not a nice-to-have.

**Hiley:** One more distinction the demo must make visible: the world is
one field, not a point cloud. A viewer cannot see "one field," but they
can see its consequences — the same street from an unobserved angle
stays coherent *and* its appearance is vouched by contact, not
interpolated guesswork. Put the vouched fraction on the sheet: "98% of
surface points vouched by measured depth." That number is the difference
between us and a splat, stated in one line.

**Carmack:** Fine, but guard the claim: 98% is TSDF's vertex bake rate,
not a per-pixel guarantee, and the holdout error is still 18.7 at 21 cm.
Print both. A demo that prints 98% and hides 18.7 is the kind of
marketing that gets us caught. And add the baseline test: at a novel
pose, we must beat a nearest-frame blit. If a stretched photo beats our
field, the field is ceremony and we should know before the world does.

**Hiley:** That baseline test is the right falsifier — it asks whether
the reconstruction adds order or only copies pixels. One caution: the
baseline must be given the same information (nearest observed frame,
same intrinsics), or we will win by cheating. And the demo must say
plainly: one capture. A single video is an anecdote about the engine's
capability, not proof of generality; the triage table is the honest
statement of that.

## Critique — where both voices missed

- **Distribution (both missed).** A reproducer needs a bundle, a video,
  and a GPU. The honest demo ships a small bundle + the script + the
  numbers, not "clone the repo and find your own video."
- **Capture work (again).** The demo's strongest missing panel is a
  second 3D world. It cannot be made from this corpus; it needs a
  capture from the user. The demo must be labeled "one 3D capture,
  three sources total" until then.
- **Carmack's blind spot:** numbers on images can overwhelm a viewer;
  the sheet needs one headline number per panel, not a table.
- **Hiley's blind spot:** "show the horizon" can become an excuse for
  holes. The horizon must be *labeled*, and the labeled fraction must
  be small on the observed path and honest off it.

## What changes — order of work

1. **Provenance on the mesh path (hours).** Tint observed/inferred/
   unknown in the mesh render (extend `witness_color` to also return a
   provenance class, or route the demo through the CPU warp). Without
   this the demo's lead panel does not exist.
2. **`scripts/demo_world.sh <bundle>` (hours).** Deterministic
   artifacts: `source|world|novel|provenance` sheet with printed MAE/
   NCC/vouched%, walk MP4, refusal sheet; exits non-zero if a gate is
   missed. Same script for 2D and 3D bundles — that *is* the generality
   demo.
3. **README truth-up (hours).** One-command native recipe, triage
   numbers, limits section, link to the demo script. The world enters
   through this file.
4. **Baseline falsifier (hours).** Novel pose: field vs nearest-frame
   blit, same information. Report both numbers on the sheet.
5. **MP4 with chapters (hours).** Source → observed → novel →
   provenance → three projections → refusal.
6. **Second capture (blocked on user).** The only step that turns
   "anecdote" into "capability."

**Recorded losers (do not retry):** manifold clamp (user-rejected);
iso7/smooth3; vertex clustering; GPU warp as free-roam carrier;
stride-3 resampling; density-iso as the final surface (98.2% vs 66%
vouched — pending the full A/B numbers).

## The falsifier

**A stranger, given only the README and `scripts/demo_world.sh`,
reproduces the same sheets and the same printed numbers without asking
us anything — and at a novel pose the field beats a nearest-frame blit
given the same information.** If the first fails, the demo is a private
ritual. If the second fails, the field adds no order and the demo is
theatre.

## Executive overview

**The problem.** The engine has a real, distinctive result — one field,
one support, provenance-labelled, from one video — but no artifact a
stranger can run, and its most distinctive feature (provenance) is
missing from its best render path. "Demonstrate to the world" therefore
means *make the claim reproducible and falsifiable*, not *make a
prettier reel*.

**What the conversation changed.** The demo is redefined as an
experiment: a script + a four-panel sheet + printed numbers + a
baseline control + an honest refusal panel. The MP4 is a by-product.
Provenance on the mesh path is promoted from nice-to-have to blocker,
because it is the one claim competitors cannot copy without rebuilding
their architecture.

**What was learned.** The mirror passage is a demo standard, not just
philosophy: a mirror that hides its horizon is a lie; a mirror that
prints its limits is credible. The engine's refusal behaviour is an
asset to show, not a failure to bury.

**Order of work.** (1) provenance on mesh → (2) demo script → (3)
README truth-up → (4) baseline falsifier → (5) MP4 chapters → (6)
second capture (blocked on user).
