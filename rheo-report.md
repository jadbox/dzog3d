# rheo report — dzog3d

Regenerated 2026-12-09 from snapshot **`ff7db63`** in a detached worktree
(`/mnt/storage/opencode/tmp/dzog3d-report2`), read-only. The tree moves under a
live run, so every number below is from that immovable copy.
Tool: `rheo-llm` HEAD `6aacd5fe`, `RHEO_LEXICONS=training/lexicons`.

## Headline

```
simplify (preview, whole snapshot)
  171 rewrites proposed · 2274 unchanged · 0 no-test · 12 refused · 1 failed
    0 certified · 95 law-witnessed · 76 peephole
  61 files · 171 hunks · 5621 insertions / 5891 deletions   net -270 lines

report (census)
  1735 accepted bodies · 5 operations (0.28%) · 1 fusion site
  contracts proven 0 · pairs 1 · refused 0
  duplicates 9 groups / 13 redundant · 5 cross-owner · 1 cross-repo
  prose 18 docs · 479 quantities · 7 findings · 0 contradictions
```

No rewrite is *certified* here: the sole certificate law
(`sort_by_key(…).first()` → `min_by_key`) has no production site. The
law-witnessed class (95) is the safe apply set — a single splice the law states,
the crate suite as oracle. The peephole class (76) is de-binding/inlining, the
smallest win per site (measured −0.4 lines/site elsewhere).

## Correction (reviewed 2026-12-09): the worktree receipts, and what landed

The receipts below were measured in a **detached worktree** (`31c1a03` /
`ff7db63`) and that worktree was deleted. The tree then absorbed what was
worth taking, by hand, at **`0fdc565`**:

| receipt | state in this tree |
|---|---|
| `fnv_u64`×4, `fnv_f32`×2 in `rheo-dzog` | **LANDED at `0fdc565`** — one `src/fnv.rs`, 6 copies → 1, `rheo-dzog` 311+11+1+1 green |
| `dense.rs:path` = `sfm.rs:path` | not applied — `sfm.rs` is on the **T9 delete list** (retire COLMAP) |
| `colmap` four scalar writers | not applied — same T9 delete |
| `theme.rs` `bundle_camera` cut | not applied — **refused by the tool** (public name) |
| `play.rs` `patch` twice | correctly refused (two `impl` methods) |
| `scene.rs` doc/body pair | open finding, not a rewrite |

**This is the first census duplicate that landed in the tree.** It was applied
by hand from the tool's finding; the tool's own `simplify` had already
reproduced it in the worktree, and the visibility law now guards the class.
The lesson is a context fact the census cannot know: **a duplicate is not
redundant when its site is scheduled for deletion** — `sfm.rs`, `colmap.rs`,
and the path pair are on T9, so cutting them is negative value. The engine
sees the text; the operator holds the roadmap. That is a `planned_deletion`
fact a judge must be told, not a law it can derive.

The flaky `gpe` timing test was fixed **at its cause** at the same commit:
best-of-three timing batches plus a 4× superlinearity allowance (18 k cells
fit L2, 147 k do not: 117 → 271 ns/cell), 3/3 runs and `dzog-play` 99 green.
That is better than the tool's retry safety net: the retry keeps a sound
rewrite alive, the cause fix removes the false red.

### Tool defects this review found, fixed

1. **A public name is API, not a copy.** `identical_pairs` now refuses a pair
   when either declaration is a bare `pub` (external); `pub(crate)`/`pub(super)`
   remain crate-internal. The `theme.rs` cut (−4 lines, renames
   `bundle_camera` in `main.rs` and the tests) can no longer be proposed. Test:
   `a_public_name_is_api_and_is_not_renamed`.
2. **A flaky test no longer cancels a sound rewrite.** The write gate names the
   failing tests from the run and re-runs each **alone** once; only a failure
   that reproduces reverts, and the flake is printed
   (`rheo: N failing test(s) passed alone on retry (flaky): …`). Tests:
   a fail-once fixture keeps the write (the test runs exactly twice), an
   always-fail fixture still reverts. The `gpe` timing assertion (137.9 ns/cell
   alone, 550 under load) is exactly the class this handles.

## New: `simplify` now executes a duplicate cut

`identical_pairs` + `dedupe_identical_file` cut a **free function in one file
with an identical signature (name excluded) and body**, rename its call sites
**crate-wide**, and gate the multi-file write by `cargo test`; a new failing
test restores every file. On this snapshot it finds **1 pair in 198 files**:

```
rheo-cli/src/theme.rs: bundle_camera -> parse_camera_public
```

**Refused now (visibility law).** Both are `pub fn`, and the cut renames a
public function used by `main.rs` and three tests for −4 lines: a contract
change, not a duplicate. `identical_pairs` skips an external `pub` declaration;
the census still reports the group with its reason.

Most other duplicate groups are *semantic*, not textual: `colmap write_*`
differ only in the parameter type, `brick::wake`/`brick3::wake` are methods on
different types, `play.rs::patch` is two `impl` methods, and the `rom.rs` mode
repeats need a trait or a shared function the engine will not invent silently.
Those stay a **report** with reasons, not an automatic cut.

## Worktree receipt (NOT in this tree) — `path` pair by the tool (`ff7db63`)

`rheo-ingest` carried one private `path` body in `dense.rs` and `sfm.rs`; the
cross-file law cut it:

```
simplify crates/rheo-ingest/src/dense.rs and overwrite
  identical pair cut (path -> path)
+2 / -4   ·   cargo test -p rheo-ingest 26 passed · duplicates 9/13 -> 8/12
```

The `_unused`/`_path_type` pair is refused: both bodies are empty (`{}`) and the
names differ across files — not a duplicate operation, and a cross-file rename
is outside the guarded cut.

## Worktree receipt (NOT in this tree) — typed-delegate collapse (`ff7db63`)

`colmap.rs`'s four scalar writers (`write_u64`, `write_i32`, `write_i64`,
`write_f64`) are one operation differing only in the parameter type. The tool
now emits one macro:

```
simplify crates/rheo-ingest/src/colmap.rs and overwrite
  scalar writers collapsed (write_u64, write_i32, write_i64, write_f64)

+11 / -13  (net -2)
cargo test -p rheo-ingest   26 passed, 0 failed  (EXIT=0)
report duplicates           9 groups / 13  ->  8 groups / 10
```

`brick::wake` / `brick3::wake` stay refused: methods on different types whose
bodies call `self.activate` — a type-parameterized method the engine will not
invent. The `rom.rs` mode repeats are refused for the same reason: the bodies
are not copies. `RomMode::approx_bytes` carries a `dual` field
(`(self.basis.len() + self.dual.len()) * …`), the packed/regenerate variants
delegate to a payload, and the balanced/rational bodies read different fields.
A shared body would need a trait with per-type accessors, which is a design
decision, not a mechanical cut.

## Worktree receipt (NOT in this tree) — cross-file dedupe (`ff7db63`)

`simplify` now cuts the `fnv` class without a script. The crate scan groups free
functions by normalized signature and body, cuts the same-name copies across
modules, makes the kept body `pub(crate)`, and inserts `crate::<module>::name`
**only in the files whose copy was removed**:

```
simplify crates/rheo-dzog/src/corpus.rs and overwrite
  identical pair cut (fnv_u64, fnv_u64, fnv_u64 -> fnv_u64)
simplify crates/rheo-dzog/src/multi_view.rs and overwrite
  identical pair cut (fnv_f32 -> fnv_f32)

+6 / -23  (net -17) across 4 files
report duplicates  9 groups / 13 redundant  ->  7 groups / 9
cargo test -p rheo-dzog   310 passed, 1 failed
  the failure is the timing assertion gpe::tests::field_step_cost_scales_to_1p5m_cells
  (550 ns/cell under build load; alone it reads 137.9 ns/cell and passes)
```

Guards: examples, tests, and benches are out of scope (separate compilation
units); a name with any other definition is refused so a rename or import
cannot collide; the sweep is scoped to the groups that contain the file being
simplified.

## Worktree receipt (NOT in this tree) — snapshot `31c1a03`, suites green

```
rheo-dzog    24 rewrites · 15 files · +25/-53   net -28   suite 311+11+1+1
dzog-play    60 rewrites · 16 files · +89/-270  net -181  suite 99+5+2
fnv dedupe   6 copies -> 1 module               net -10   duplicates 9/13 -> 7/9
theme cut    bundle_camera removed by simplify  net -4    duplicates 7/9 -> 6/8
worktree total  35 files, +119/-353 (net -234) + the 17-line module + the cut
```

Every accepted rewrite is **law-witnessed**; no test names those functions.
The duplicate moves were: `fnv` by hand from the census, `theme.rs` by the tool.

## Duplicate groups (the real structural finding)

- `rheo-dzog`: `fnv_u64` in `corpus`, `multi_view`, `rom`, `teacher` (4 copies)
  and `fnv_f32` ×2 — **landed** as one `src/fnv.rs`.
- `rheo-dzog`: `rom.rs` repeats `approx_bytes`, `check_budget`,
  `relative_error`, `evaluate` across `BalancedMode`/`RationalKrylovMode`/
  `RomMode` (5 cross-owner groups) — needs a trait/shared-function design.
- `rheo-dzog`: `brick.rs:wake` / `brick3.rs:wake` — methods on different types.
- `rheo-ingest`: `colmap.rs` `write_f64`/`write_i32`/`write_i64`/`write_u64`
  (identical bodies, different parameter types); `dense.rs:path` /
  `sfm.rs:path`.
- `dzog-play`: `play.rs` defines `patch` twice; `_unused`/`_path_type` pair
  across two files (cross-module rename).
- `rheo-cli`: `theme.rs` pair — **cut by the tool**.
- `rheo-dzog-render`: `bvh_refit.rs:storage_entry` / `topology.rs:entry`.
- Cross-repo: a `stmt.let` sequence copied between `rheo-dzog-render` and
  `rheo-solver` (accepted refusal, tasks.md P7.1).

## Contract and prose findings

- **One doc/body contract pair**: `dzog-play/src/demo3d/scene.rs:2266` (doc)
  vs `:2278` (body), law `guard` — `maybe_rebase_to_camera`; the checker cannot
  prove the doc's guard equals the body's.
- **Prose**: 7 quantity findings — `docs/whitepaper.md`, `tasks.md`, and five
  `tasks_backup_*`/`tasks_archive_*` files — all ambiguous quantities,
  **0 contradictions**.

## Guide vs code

```
172 guide anchors · 0 checked operations · 23 named-non-operations · 115 declared-with-no-body
```

## How to run it (one command)

```bash
rheo ask "simplify ."                  # preview: unified diff, writes nothing
rheo ask "simplify . and overwrite"    # compaction + healing, then the tests
rheo ask "simplify crates/rheo-dzog and overwrite"   # bounded oracle
```

`and overwrite` backs up, applies, runs the **covering** tests, and restores on
red; a recorded loser (`law-pack.txt`) is refused by name. The identical-pair
cut runs first on Rust writes. `optimize` is the same pass with write default.

## Recommended order

1. `simplify crates/rheo-cli and overwrite` — the tool cuts `theme.rs` and
   applies the crate's line laws; the `rheo-cli` suite is the gate.
2. `simplify crates/rheo-dzog and overwrite` — 12 proposals; then the `fnv`
   landing if it is not already in your tree.
3. `simplify crates/dzog-play and overwrite` — the 60 proposals.
4. Deduplicate `rom.rs` (a trait/shared function), `colmap write_*` (a generic
   or a `write_bytes` delegate), and `brick`/`brick3::wake` by design.
5. Review the `scene.rs` contract pair and the seven prose quantity findings.

Caution: the preview's 171 is a lower bound — the duplicate cut fires only on a
write, and the law-witnessed class is the class worth applying. Nothing here is
certified, and the peephole class saves little per site.

## Applied receipt — provenance count fusion (worktree, 2026-12-09)

In worktree `/mnt/storage/opencode/tmp/dzog3d-fold` (from `f312d73`, uncommitted —
inspect it there; the main tree is untouched):

`run_bot`'s two filtered counts over `base_bits` were extracted to a pure helper
`provenance_totals(bits: &[[u8; 4]]) -> (usize, usize)` with naming test
`provenance_totals_counts_field_and_stale`, then the count-fusion law's emitted
one-loop form was spliced in (2 passes → 1). Evidence on the worktree:
`cargo test -p dzog-play --lib` — **100 passed, 0 failed**; the doubled-counter
mutant (`stale += 2`) fails the naming test. Diff: `mod.rs` +28/−2 (helper, call
site, test). This is the first generated realization applied to a production
feature (the demo3d provenance guard) with its covering suite green. Landing is
the tree owner's call; the patch is left in the worktree, not the main tree.
Patch verified 2026-12-09: `git apply --check` against main HEAD `f312d73` is clean
(the worktree base). Landing is one command (`git apply` the worktree diff) and the
owner's call; the suite evidence above was taken on identical code.
Re-verified 2026-12-09: the patch still `git apply --check`s clean against current
main HEAD `99eff4e`. Landing remains the owner's call — no commit has been made to
this tree by the rheo session.
