# P0 source-frame relation review

Labels were assigned from source-frame overlays before running the relation
predictor. For each point, use the nearest fitted plane within the original
0.05 m fit tolerance to identify the candidate's pixels. For each plane, inspect
the three source views with the most associated observations. This association
identifies the candidate; its normal and the predicted graph do not label edges.
The labels are visual judgements, not surveyed geometry.

| Inventory | Source-frame judgement |
|---|---|
| Film-run | Plane 1 tracks mainly timber uprights (`f_0026`–`f_0028`); plane 2 tracks pavement (`f_0024`, `f_0025`, `f_0035`); plane 3 tracks the near upright (`f_0031`, `f_0033`, `f_0034`). Each upright is judged perpendicular to the pavement. The relation between the upright faces is not labelled. Planes 0, 4 and 5 draw substantial support from vegetation and mixed surfaces. |
| Overwatch | Plane 0 is localized mainly to the window façade (`f_0029`, `f_0030`, `f_0033`). The other candidates mix architectural faces, ornament, foliage or foreground features. There is no second unambiguous surface for this review to pair with plane 0. |

| Inventory | Judged pairs | F1 | TP / FP / FN | Wrong-kind control |
|---|---:|---:|---:|---|
| Film-run | 2/15 | 1.0 | 2 / 0 / 0 | Replace both labels with `parallel`: 0.0 (0 / 2 / 2) |
| Overwatch | 0/28 | Unavailable | 0 / 0 / 0 | Unavailable on the same empty scope |

The film result verifies the two labelled edges, not the whole graph. Unknown
pairs are excluded, not treated as negatives. The wrong-kind control changes
only labels, never the prediction or candidate set.

## Per-plane source audit (2026-11-24)

The earlier review named only plane 0. This pass re-checked every candidate from
its own support, not from the relation graph. Membership is sequential claiming
in fit order at 0.05 m, which reproduces each published support exactly; every
plane's inliers were projected into its three best source views and inspected,
and the 3-D inlier sets were plotted from above. Inventory and hash are the ones
in the table above.

| Plane | Supports | What the marked pixels are | Judgement |
|---|---:|---|---|
| 0 | 115 | Hotel front: sign band, three arch windows, cornice | One surface |
| 1 | 121 | Left foliage and roof, hotel sign, neighbour windows, right awning | Mixed |
| 2 | 95 | Hotel front windows and cornice, plus neighbour face and right awning | Mainly plane 0's façade |
| 3 | 76 | Hotel front, neighbour face, left roof | Mixed |
| 4 | 82 | Hotel ledge/cornice, neighbour face, right awning | Mixed |
| 5 | 79 | Hotel sign, right building windows and awnings | Mixed |
| 6 | 76 | Horizontal cornice, right awning, foliage cluster | Mixed |
| 7 | 65 | Near-horizontal canopy, cornice, foliage | Mixed |

[`audit-overwatch-planes.jpg`](audit-overwatch-planes.jpg) is the contact sheet:
one source view per plane, magenta rings are that plane's inliers after
sequential claiming. Each plane was checked in two further views.

Plane 2 is mainly the same window façade as plane 0, so a 0--2 pair would be a
**duplicate fit of one surface**, not a second surface. The remaining candidates
each mix a shallow architectural fold, ornament or foliage under the nearest-
plane association. `ow2.json` is therefore unchanged and relation F1 stays 0/28.
A label pass needs a capture with two clean, distinct, intersecting static
surfaces with real parallax; a duplicate fit would move the number without
answering that question.

## A rotation-only capture is not a reconstruction (2026-11-24)

A second Overwatch window (`ow2_turn`: 120 frames, 640x360) registers 120/120
with 7,517 points and `sfm-health` planarity 0.366, which the current verdict
calls a usable baseline. At 0.05 m the plain fit yields seven planes with the
dominant one at 2,845 support; its inliers project to a thin band in source
views, and the top view shows plane supports as **1-D strips and arcs**, not
area-filling patches. `stable-primitives` (5 seeds, quorum 3) drops the dominant
fit and keeps five: two car-side strips, a façade strip, the ground, and a
building edge. No clean surface pair exists.

Cause: the camera turned in place. Without translation there is no baseline, so
the same image features triangulate to arcs at arbitrary depth and a plane is
tangent to an arc. Planarity of the cloud is necessary, not sufficient; the
cheap discriminator is the shape of a plane's own inlier set, which this window
shows as strips. Such a window is not usable for relation labels or for a seed.



## Support-separation experiment

Revisiting the incumbent Overwatch inventory with local co-visibility exposed
why a small plane residual is insufficient. Plane 1's largest component is
50 tracks on the arch-side sign (`f_0008`); a separate 17-track component is on
the upper hotel sign (`f_0030`). Plane 6 includes distinct clusters on foliage
(`f_0031`) and a façade ornament (`f_0007`). Nearest-plane membership is an
inferred association, not surface identity.

For the held-out audit, both alternatives use the same planes fitted on
fit-visible tracks. Score only tracks seen exclusively by holdout cameras. The
bounded alternatives require tangent-plane proximity within the incumbent
sampler's cell scale (eight fit tolerances): use all support tracks, or only the
largest component linked by spatial proximity and a common fit observer.

| Corpus | Holdout-only tracks | Infinite planes | Bounded, all support | Bounded, largest component |
|---|---:|---:|---:|---:|
| Overwatch | 1,846 | 19 [19–29] | 1 [1–1] | 1 [0–1] |
| Film-run | 7,173 | 1,624 [1,008–1,856] | 1,208 [830–1,532] | 494 [38–582] |

Counts are median [Q1–Q3] over five deterministic seeds. A match is geometric
coverage, not verified surface correctness. The underlying COLMAP track
coordinates still share a reconstruction; the split is disjoint by track, not a
fresh pose estimation. Largest-component pruning loses coverage on both inputs
without providing new independently judged edges. Do not promote it or loosen
the radius to recover a score. Test better fit/holdout overlap or a better
surface hypothesis before another label pass.

```sh
python3 scripts/plane-support-audit.py E.json --seed 2654435769 --seed 1 \
  --seed 2 --seed 3 --seed 4 --out /tmp/opencode/plane-support.json
```

## Source-patch overlap and interleaved holdout

[`overlap-patches.json`](overlap-patches.json) marks conservative polygons in
source frames, before fitting this split. Membership follows observed image
coordinates, not plane normals; conflicting patch votes abstain. Counts are
whole tracks in those marked patches, not all pixels of each surface.

| Source patch | Original fit-visible / shared / holdout-only | Interleaved fit / reserved test |
|---|---:|---:|
| Overwatch arch-side blue wall | 5 / 5 / 0 | 4 / 1 |
| Overwatch upper hotel sign | 0 / 0 / 137 | 109 / 25 |
| Film-run near timber face | 0 / 0 / 364 | 288 / 73 |
| Film-run corridor pavement | 150 / 113 / 231 | 308 / 71 |

The original temporal split does not test generalization on the hotel sign or
timber face: neither has fit support. For the overlapping split, alternate
registered cameras and reserve a fixed hash-selected fifth of track IDs. A
reserved track does not enter a fit, even if an odd camera sees it. Both
variants use the same tracks, reconstruction and plane hypotheses. This still
does not re-estimate COLMAP poses or points without the holdout.

| Corpus | Test tracks | Incumbent infinite | All-support bound | Largest component |
|---|---:|---:|---:|---:|
| Overwatch | 632 | 60 [57–85] | 43 [38–52] | 24 [22–26] |
| Film-run | 2,428 | 896 [874–956] | 858 [841–905] | 713 [673–725] |

Median [Q1–Q3], same five seeds. On the named patches the all-support bound
retains Overwatch sign **10/25 → 10/25**, film timber **64/73 → 64/73**, and
film pavement **51/71 → 47/71**. The blue wall is **0/1** for both. These
are coverage counts, not precision. The bound did not show enough to ship.

The film timber–pavement orthogonal label maps to distinct planes by majority
of assigned fit-patch tracks in all five runs. Both variants share the same
orientation graph: **F1 1.0 (1/0/0)** in each run on that one pair, versus
**0.0 (0/1/1)** when the reference says parallel. These are repeated fits of
one labelled relation, not five independent edges. Overwatch contributes no
verified relation: overlap on the sign alone does not supply a second surface.

```sh
python3 scripts/plane-support-audit.py E.json --patches docs/ledgers/relation-labels/overlap-patches.json \
  --seed 2654435769 --seed 1 --seed 2 --seed 3 --seed 4 --out /tmp/opencode/overlap.json
```

Inputs and SHA-256 (labels are specific to these primitive indices):

```text
/mnt/storage/opencode/h5_sfm/film_evidence.json  d2c3caff753a3bf63d5cc994dd3d5eede0542cb7ba9fb9e1594caab1fef34266
/mnt/storage/opencode/h5_sfm/ow2_evidence.json   7b76e3369a5e39bd33b92a26d8cf9bb73d17dc0d0ddc54bea1fcd2ab0ff4d2d5
/tmp/opencode/film_prim.json                    f290617c5142710c1c3209aebf1c203394e472f1f96f62a83d7b788b94950ac1
/tmp/opencode/ow2_prim_0.05.json                4c0d07954440d21663dd1eedebec858f79ec38fdee17a8a903de8761c0415515
```

Regenerate an inventory with `rheo evaluate primitives --evidence E.json --tolerance 0.05 --out FIT.json`
and verify its hash before using these labels. Score with
`rheo evaluate relations --evidence E.json --primitives FIT.json --reference LABELS.json`.
