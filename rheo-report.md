# rheo report — dzog3d

Snapshot: `fb77f4b` (detached worktree `/mnt/storage/opencode/tmp/dzog3d-report`, read-only; the tree may move under a live run, so every number below is from that immovable copy).
Tool: `rheo` at `rheo-llm` HEAD, `RHEO_LEXICONS=training/lexicons`.

## Headline

```
simplify (preview over the whole snapshot)
  171 rewrites proposed · 2272 unchanged · 0 no-test · 12 refused · 1 failed
    0 certified · 95 law-witnessed · 76 peephole
  61 files · 171 diff hunks · 5597 insertions / 5867 deletions  (net -270 lines)
```

No rewrite is *certified* on this codebase: the sole certificate law
(`sort_by_key(…).first()` → `min_by_key`) has no production site here. The
law-witnessed class (95) is the real offer: each is a single splice a line law
states exactly, with the crate suite as the oracle. The peephole class (76) is
de-binding/inlining and is the smallest win per site.

## Largest proposal sets

| file | proposals | class |
|---|---:|---|
| `dzog-play/src/play.rs` | 13 | 9 law-witnessed, 4 peephole |
| `dzog-play/src/unfold.rs` | 8 | 5 law-witnessed, 3 peephole |
| `dzog-play/src/bin/dzog_solve.rs` | 7 | 6 law-witnessed, 1 peephole |
| `dzog-play/src/sculpt.rs` | 7 | 5 law-witnessed, 2 peephole |
| `rheo-dzog/src/brick_gpu.rs` | 7 | 3 law-witnessed, 4 peephole |
| `dzog-play/src/nav.rs` | 4 | 3 law-witnessed, 1 peephole |
| `rheo-cli/src/main.rs`, `rheo-cli/src/scene.rs` | 4 each | 2 law-witnessed, 2 peephole |
| `dzog-play/src/body.rs`, `demo3d/diagnostics.rs`, `holon_tree.rs` | 3 each | 0/3 law-witnessed |

The remaining 49 files carry 1–3 proposals each. The full diff is reproducible
with the command below; it is not pasted here (171 hunks).

## Named refusals (12) — each is a real body, not a parser miss

```
world_y                 the signature needs a name, two parameters, and a return
train_and_record        `seed ^ 0x5d_e3_9a_71` is not an expression
field_support           the rewrite would borrow a temporary (`depth`)
record                  the rewrite would borrow a temporary (`dy`)
build_support_for_bundle `match env_floor { … }` is not an expression
hex                     the signature returns `String`, not a collection/Option/Result<Vec<_>>
evaluate_holo_split     a closure-typed body is not a name+parameters+return
sse                     the signature returns `f32`, not `i64`
with_connectivity       the rewrite would borrow a temporary (`cache`)
set_lights              the rewrite would drop a comment
load_pak                the rewrite would borrow a temporary (`entry`)
relation_counts         the body is a sentence, not code
```

One file failed outright (the total reports `1 failed`; the run does not name
it). Re-run that crate alone to see it.

## Duplicate groups (the real structural finding)

`report` finds **9 duplicate groups, 13 redundant bodies**, plus **5
cross-owner groups** and **1 cross-repo copy**:

- `rheo-dzog`: `fnv_u64` appears in `corpus.rs`, `multi_view.rs`, `rom.rs`,
  `teacher.rs` (4 copies); `fnv_f32` in `multi_view.rs` and `teacher.rs`.
  One `fnv` module in the crate removes six bodies.
- `rheo-dzog`: `rom.rs` repeats `approx_bytes`, `check_budget`,
  `relative_error`, `evaluate` across `BalancedMode`/`RationalKrylovMode`/
  `RomMode` and their certificates — candidates for a trait default or a
  shared function parameterized by the mode.
- `rheo-dzog`: `brick.rs:wake` and `brick3.rs:wake` are one operation.
- `rheo-ingest`: `colmap.rs` repeats `write_f64`/`write_i32`/`write_i64`/
  `write_u64`; `dense.rs:path` and `sfm.rs:path` are one function.
- `dzog-play`: `play.rs` defines `patch` twice identically; `rheo_plane.rs`
  `_unused` and `play_window.rs` `_path_type` are one body.
- `rheo-cli`: `theme.rs` `bundle_camera` and `parse_camera_public` are one.
- `rheo-dzog-render`: `bvh_refit.rs:storage_entry` and `topology.rs:entry`
  are one body.
- Cross-repo: a `stmt.let` sequence is copied between `rheo-dzog-render` and
  `rheo-solver` — a fold candidate only if a shared home exists (recorded as
  an accepted refusal in `tasks.md` P7.1).

## Contract and prose findings

- **One doc/body contract pair**: `dzog-play/src/demo3d/scene.rs:2266` (doc)
  vs `:2278` (body), law `guard`. `maybe_rebase_to_camera` documents "rebase by
  exactly that drift"; the body's guard is the page-key subtraction. Review the
  wording — the checker cannot prove the doc's guard equals the body's.
- **Prose**: 17 docs, 472 quantities, **6 findings, 0 contradictions** —
  `docs/whitepaper.md` (1) and five `tasks_backup_*`/`tasks_archive_*` files
  (1 each). These are ambiguous quantity statements, not contradictions.

## Guide vs code

```
172 guide anchors · 0 checked operations · 23 named-non-operations · 115 declared-with-no-body
```

The guide names functions the reader quotes (not operations), and 115 declared
names have no body at all. The next documentation win is mapping the 23 named
non-operations to their bodies' contracts.

## How to run it (one command)

```bash
# preview (writes nothing) — compaction and healing in one pass
rheo ask "simplify ."

# apply: backup, then the covering tests; a red test restores the file
rheo ask "simplify . and overwrite"
# or per crate, so the oracle is bounded to the crate suite
rheo ask "simplify crates/rheo-dzog and overwrite"
```

`ask "simplify ."` is `simplify .` when the working directory holds a manifest
or a code file. The preview is a unified diff; `and overwrite`, `--write`,
`--yes`, `and save` apply. Every applied rewrite is backed up and gated by the
covering tests, and a recorded loser in `law-pack.txt` is refused by name.

## Recommended order

1. `simplify crates/rheo-dzog and overwrite` — 12 proposals plus the `fnv`
   duplicates in one crate; run the crate suite.
2. `simplify crates/dzog-play and overwrite` — 60+ proposals; the covering
   tests are the gate.
3. Deduplicate the `fnv` family and the `rom.rs` mode repeats by hand (the
   tool reports them; a shared body needs a naming decision).
4. Review the `scene.rs` contract pair and the six prose quantity findings.
5. Re-run `rheo ask "report ./crates"` after each landing; the duplicate count
   is the ratchet.

Caution: the 76 peephole rewrites save little per site (the memchr run
measured −9 lines over 24 sites). The 95 law-witnessed rewrites are the class
worth applying; no rewrite is certified on this codebase today.

## Applied in a worktree (measured)

Snapshot `31c1a03` in `/mnt/storage/opencode/tmp/dzog3d-apply`; each crate pass
is gated by its own suite, and the duplicate landing is gated by `rheo-dzog`.

```
rheo-dzog   simplify … and overwrite
  24 rewrites · 15 files · +25 / -53   net -28
  0 no-test · 2 refused · 7 test-reverted
  cargo test -p rheo-dzog   311 + 11 + 1 + 1 passed, 0 failed  (EXIT=0)

dzog-play   simplify … and overwrite
  60 rewrites · 16 files · +89 / -270  net -181
  2 no-test · 5 refused · 1 failed
  cargo test -p dzog-play   99 + 5 + 2 passed, 0 failed  (EXIT=0)
```

No test names the rewritten functions: every accepted rewrite is
**law-witnessed** (the splice is the law's own statement) and the crate suite
is the oracle. The line laws here are de-bindings and small fusions; nothing is
certified, and the duplicate quotient did not move (9 groups / 13 redundant
before and after).

### The duplicate landing (the census's own finding)

The four `fnv_u64` copies and two `fnv_f32` copies now live once, in
`crates/rheo-dzog/src/fnv.rs` (`pub(crate)`, the same FNV-1a bytes):

```
+5 / -32 in the four files, plus a 17-line module   net -10
cargo test -p rheo-dzog   311 + 11 + 1 + 1 passed   (EXIT=0)
report duplicates         9 groups / 13 redundant  ->  7 groups / 9 redundant
report fusion sites       1  ->  0
```

Worktree total: **35 tracked files, +119 / -353 (net -234)** plus the new
17-line module.

Still open from the inventory below: the `rom.rs` mode repeats (5 cross-owner
groups, a trait/free-function decision), `brick`/`brick3::wake`, the `colmap`
`write_*` family, and the cross-repo `stmt` copy.
