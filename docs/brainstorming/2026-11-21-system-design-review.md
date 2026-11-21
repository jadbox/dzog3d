# 2026-11-21 — System design review: the reconstruction is not the engine

## Context

**Measured now.**

- Walkway: total **0.2367**, hf **19.8 / 111.0 / 53.6 / 78.7** against
  **19.1 / 126.3 / 45.2 / 111.3**. Gray and floor exceed; red is 15.3 short,
  ceiling 32.6 short. Red p5 is matched (0.077 vs 0.078); red |dx| is 49.9 vs
  76.8.
- The last ten changes are single-photo constants: cage duty 0.68, gap 80%,
  back albedo 0.04, fold pitch 0.164, sheet roughness 0.20, rails 0.010.
- Bridge (`PXL_20261121_133040260.jpg`) through the corridor grammar: **0.3544**.
  The analyzer reads water/grass/trees as `Grain` (honest) but labels the
  bridge girder a **ceiling** at 0.555 m. The fixed region rectangles are the
  failure, not the fit.
- Renderer: one support, one clock, one provenance; product p95 **15.47 ms** at
  0.75. Metal reflection now uses the relief normal; FXAA is off in the
  reference only; relief is a support-wide gain.
- The generator is still a **named-object grammar** (wall, ceiling, cage, sign)
  fitted by a scalar descent. The renderer is field-first; the grammar is not.

## The decision

Which is the engine's next gate?

**A.** Close the last 15/33 hf units on the walkway with more named sections and
constants.
**B.** Freeze the walkway as a family calibration and make the analysis,
support, and grammar general across families, accepting the remaining walkway
gap as a measured family limit.

Topics to decide, not verdicts:

1. Is hf a family diagnostic or an engine gate?
2. Do fixed region rectangles belong in the analyzer at all?
3. Is the support page size a container constant or a projection of observed
   relief scale?
4. Where is the line between a family parameter and an engine law?

## The conversation

**Carmack.** You have ten commits of constants for one photograph. That is a
per-image branch wearing an art label. The product is hundreds of games; the
walkway is one calibration frame. You measured 0.3544 on a bridge and called it
a family mismatch — that is the real signal, and you wrote it down as a corpus
note instead of acting on it. What is load-bearing here? The one support, the
relief reflection, the sharp reference, the relief classes. What is ceremony?
0.68, 0.80, 0.04, 0.164, 0.20. Those are family parameters. Keep them in the
family; stop letting them set engine direction. The next measurement is a
corpus, not another cage pass.

**Hiley.** The grammar is the Cartesian residue. It names objects and fits
their parameters; the renderer merely projects the named list. A girder is not a
ceiling. It is a long horizontal distinction with a seam scale and a support
relation to the piers. The analyzer should report **regions as relations** —
orientation, relief class, pitch, aperture, provenance — not named masks, and
the regions should overlap and compose by a partition of unity. The fixed
rectangles are a container. The support page is a container too: a global 4 m
page merges a 0.082 m fold; a global 2 m page measured worse. The page should
unfold finer where the observed form demands it. That is a projection of the
observed scale, not a new grid constant.

**Carmack.** I will pay for adaptive pages if the falsifier is honest: on the
walkway, the ceiling hf must rise above 85 and total stay ≤0.2367, and the
bridge girder must stop being a ceiling. If it cannot do both without a
per-image constant, it is another tune. And measure the corpus cost, not just
the image: page count, upload, p95.

**Hiley.** The relation must be prior to the region. Let the analyzer propose
overlapping oriented regions from the same structure tensor and color evidence;
let the grammar bind a section when a relation is stable across scales. A
torch and an enemy then differ by **support ownership and policy**, not type:
the torch is an emission residual bound to a fixed support; the enemy is a
process whose support moves and whose transitions come from a policy over its
observations. The renderer never learns either name. That is the one law that
keeps 2D and 3D, level assets and agents, on the same ground.

**Carmack.** Fine. But do not start a nature family before the corpus gate. A
bridge is a lawful projection of the same support — sky aperture, water
boundary, girder sections, piers, embankment — but it is a new family, and a new
family is a product decision, not an afternoon. The corpus gate tells us
whether the region/analysis layer is actually general before we author it.

## Critique

Both are right about different failures. Carmack is right that the hf chase is
overfitting: the project's own lesson says a metric certifies a reconstruction,
not a scene. Hiley is right that the fixed regions and named grammar are the
cause of the bridge mislabel. The synthesis is not "stop measuring"; it is
**move the measurement up one level**: from one photo's hf to a corpus's
classification and reconstruction with no per-image branch.

What both missed: **provenance of the constants.** A family parameter is
legitimate if it is labelled and bounded to the family. It becomes an engine
law only when it survives a second family. The current walkway constants are
not labelled; they look like engine law in the code. That is the process fix.

## What changes

1. **Freeze `CAL-WALK`.** The walkway stays the calibration fixture. Record the
   remaining hf as family limits, not an engine gate. Keep its constants inside
   the corridor family; do not add more of them to the engine.
2. **`CORPUS-1` next.** Walkway, autumn, bridge, Freedoom through one analysis.
   Measure total, relief-class accuracy, and the bridge girder label. No
   per-image branch.
3. **Oriented region proposals.** Replace fixed rectangles with overlapping
   regions from the structure tensor, color, and scale. The bridge girder must
   become a `Seams` beam relation, not a ceiling.
4. **Adaptive support pages.** Page size follows the observed relief scale:
   fine pages only where the image demands a fine distinction. Falsifier:
   walkway ceiling hf >85, total ≤0.2367, bridge girder label correct, p95
   within budget.
5. **Keep the renderer gains.** One support, relief-normal reflection,
   reference without FXAA, sky-miss boundary (if it passes its A/B). These are
   engine laws.
6. **Support ownership.** Torch vs enemy is ownership plus policy; no
   `Actor`/`Cell` branch in the renderer or the grammar.

## The falsifier

The review is wrong if a **general** mechanism — region proposals or adaptive
pages — cannot improve the bridge classification and the walkway ceiling
without per-image constants, while more hand-tuned walkway sections continue to
raise hf. In that case the family tuning is the product, and the engine is not
general.

A second falsifier: if `CORPUS-1` shows the corridor family already generalizes
to autumn and Freedoom with no new constants, then the walkway hf gap is a
resolution limit of the family, not evidence against the method.

## Executive overview

The renderer has become robust; the generator has not. It is a set of hand-fit
families, and the walkway is one of them — now lawful at 0.2367, with a
remaining resolution gap. The bridge is the first honest generalization test,
and it fails at the region naming layer: water is `Grain`, the girder is called
a ceiling. The next engine work is therefore **analysis and support
generalization**, not another cage or ceiling constant. The walkway stays as a
calibration; the corpus decides whether the generator is an engine or a
collection of photographs.
