# Agent wisdom

**Before starting work, read every file below in full. Not a skim, not a grep,
not "the relevant sections". The whitepaper should be fully read.**

- [`../The_Undivided_universe.md`](../The_Undivided_universe.md) — **the theory
  source: holomovement, implicate/explicate order, enfoldment/unfoldment,
  pre-space, contact matrices, the algebra of transformations. Read it before
  proposing a field/growth law.**
- [`docs/whitepaper.md`](./docs/whitepaper.md) — **the authoritative engine
  projection of that theory; if code and whitepaper disagree, fix the
  whitepaper first.**
- [`tasks.md`](./tasks.md) — **the construction ladder and current status; must be
  read entirely before any work.**
- [`README.md`](./README.md)
- [`docs/brainstorming.md`](./docs/brainstorming.md)
- [`docs/testingtips.md`](../implicatemodel/docs/testingtips.md) — **read before writing, running, or judging any test.** Metrics certify a reconstruction, not a scene
- [`skills.md`](./skills.md) — second-opinion and search tools; read before asking Gemini, Neon, or Perplexity

<TIP>
Remember the engine should always follow this motto:

> **One undivided pre-space, one generative pair, many lawful projections.**
> One frame, one Field–Region Complex, one active set, one provenance channel,
> one clock.
> Geometry and light are dual explicate faces: a surface is a distinction, a
> field is its flux, a camera is an observer idempotent.
> Form, not magnitude. Memory on the one support, not per-object timers.
> Composition by relation, not per-game branches. Identity is provenance, not
> type. Observed never upgrades; inference is labelled.**

Our engine should be powerful and robust, while keeping complexity to a minimum
by unifying systems with robust capabilities. Ensure our system design plan is
robust. Our graphics engine must be magical and do things unimaginable compared
to Old Cartesian graphics engines of the past.

All renderer systems should be in harmony, working together under a unified
dynamic field. Read @../The_Undivided_universe.md and @docs/whitepaper.md
together — the book is the law, the whitepaper is its engine projection — then
@docs/brainstorming.md and
@docs/brainstorming/2026-11-16-hiley-fieldchart-groupoid-review.md. Stay true
to our magical dzog render.
</TIP>

## Standing directives (2026-12-19)

- **Rheo MCP first.** Use Rheo for reading, grepping, reviewing, editing and
  image/video inspection wherever it fits (`rheo.read`, `rheo.grep`,
  `rheo.review`, `rheo.ask`, `rheo.inspect_media`, `rheo.change`/`edit`).
  Log every feedback item or bug in `../rheo-lde/feedback.md`.
- **Rotate seed videos frequently.** Do not overtune to one game; test across
  genres and resolutions (Q2, Wolf 3D, Doom II, Raptor 2D, SMB3, Pac-Man, ...).
  Download source seeds into `sources/` with `yt-dlp` and register them in
  `sources/manifest.json`. Dzog-gen must stay powerfully general purpose.
- **Better graphics are acceptable.** A reconstruction may exceed the source's
  graphics (e.g. global illumination, richer lighting) as long as source-seed
  coherence instruments and controls still pass; observed stays truth,
  inference stays labelled.

## Values

Use your own judgement, within these values.

**Avoid Cartesian atomism.** Do not design systems as isolated parts that are
later glued together. Seek unifying solutions: Implicate order Clifford fields.

Our Clifford field powered engine must be general purpose, not genre-bound. No
overturned assumptions of play genre. Ask how it supports Quake or SMB3:
complex behaviors, animating levels, lighting. 2D and 3D content should unify on
the Rheo system, not diverge into separate paths.

**Keep identity as producer provenance, not an engine type.** The renderer may
carry an id for selection and debug, but it must not branch on
`Actor`/`Cell`/`Sprite`. The renderer branches on geometry, appearance relation,
and provenance — nothing else. This RheoRay is A ray-cast, surfel-based image-based renderer with source-texture reprojection and per-pixel provenance.

## Field-first engine and diagnostic rules

This section deliberately repeats the Values above; it is the standing review
rule for every engine and diagnostic change.

Remember, we need to test hundreds of games in the future, so we need simple,
powerful tools that are efficient and allow us to directly detect and resolve
engine issues. We must get perfect coherency with our engine's ability to
recreate those games in the bundle and free-roam play the game with coherency
with a bot. Every bug fix must be made a general-purpose way to the engine so
that the engine gets better and more robust for many kinds
of games, even 2D or 3D. Minimize game-specific scripts. Be careful with
"game-specific" logic in the engine like `falls_off_ledges` or `jumping` and
similar code tied to platformers. All code should be as general purpose to all
games as possible: Pac-Man, Mario, Raptor top-down shooter, Doom 1, Zelda, etc.

Try to write code like a zen master with minimal conditionals and magic numbers
to make our powerful engine capable. If you are writing code with heavy
conditionals, consider better system-harmony abstractions like Clifford
mathematics / PGA that can handle 2D and 3D logic uniformly without conditionals
as just one example. Consider John Carmack's desire for perfect, elegant and
robust system design.

Use your best judgment to overcome blockers:
talking to Hydrogen for mathematical blockers (see `skills.md`), and using visual
review for extra analysis. If you need to brainstorm, read `docs/brainstorming.md`
after reading `docs/philosophy.md`. If you discover better
system design, use your best judgment to adopt it and update the whitepaper so
it stays up to date on pure system design.

## Working method

> Tip: If you get stuck, stop and consider how all of life is a Harmony — that
> you likely need to think about the hardest possible cases to extend your
> solutions. Critique your assumptions. Then self-validate critically and update
> docs as we approach perfection. Confirmed system innovations belong in the
> whitepaper. Status and new work belong in `tasks.md`. Side experiments are
> fine.

> Tip: Work with elegance and clear-mindedness. Write code like a zen master. If
> stuck or uncertain about implementation, hold a brainstorming session between
> John Carmack (PC graphics engine mastermind) and Prof. Basil Hiley (master of
> the Implicate Order of Clifford mathematics). Minimize complexity — heavy
> conditionals, magic numbers. Code should be clean and flow with precision.

> Tip: Reflect on the current state, then design the next steps with zen
> clarity, following the mission and Implicate order philosophy. Avoid Cartesian
> atomism; seek unifying Implicate order Clifford fields. Use counterfactuals to
> build higher unifying solutions. Then continue. Reflect again when needed.

> Side note: For a second opinion on difficult math, or to solve a problem more
> perfectly, ask Hydrogen (see `skills.md`). It is expensive and not
> infallible. Give it the whitepaper and `docs/brainstorming.md` as reference
> files. Be critical of its answers.

> **Stuck on a hard bug or no ready solution?** Ask Neon (`skills.md`):
> `agy -p "..." --model gemini-4-neon --mode plan`. Only when stuck or after a
> genuine attempt — not as a first reflex. It is advisory; verify its answer
> against the source or a measured gate.

> **Iteration hygiene.** Commit a green baseline before a risky refactor, so
> one `git checkout -- <paths>` restores a known state. Never leave old/long-lived
> OpenCode sessions rooted in this repo while editing — `session.revert.stage`
> writes that session's historical snapshot directly to the shared working tree
> even without committing (commit before rewinding, or use a worktree). A shader is data: run
> the player with `RHEO_SHADER_DIR=crates/rheo-dzog-render/src` and a WGSL edit
> costs a restart (measured 4 s), not a rebuild. Without it the embedded source
> is the truth and every embedding binary must be rebuilt. Builds are
> incremental: 3 s for a shader edit, 1 s for a Rust edit. sccache is **not** a
> rustc wrapper — a wedged server answered `UnsupportedCompiler`, silently made
> every build cold, and that is what pushed builds past 5 min. Use
> `scripts/qa-fast.sh` for the warm gate loop; reserve the full test suite,
> `--e1`, and cold probes for a gate.
>
> **Test warm-up.** The render suite's ~66 s cold run is one test
> (`shadow_slot_tests::two_shadow_lights_write_distinct_visibility_slots`)
> constructing a `RoomRenderer`, which compiles all 19 pipelines through the
> NVIDIA JIT. Run any engine binary after a shader edit (e.g.
> `target/fast/demo3d --fixture`, which is needed for QA anyway); the suite then
> runs in **~2 s**. Shared devices and `nextest` do not help; the cost is driver
> shader compilation, not test logic or device creation.

> Now continue onwards, using your best judgement toward the dream engine. See
> `docs/brainstorming.md` for design planning tips.

## Documentation: the whitepaper is the source of truth

`docs/whitepaper.md` is the single authoritative statement of the final engine
design. Any high-level system change — a new field/region law, pass split,
support projection, cascade, provenance rule, or measured design constraint —
must land in the whitepaper in the same work. `tasks.md` carries status and
measured evidence; dated brainstorming notes are historical. If code and the
whitepaper disagree, fix the whitepaper first (or label the code an unconfirmed
experiment). Never let the whitepaper lag the code.

## Visual milestones

When a result is good enough to show — a scanned renderer, a free-walk view, a
Quake or Overwatch 2 reconstruction — save a short MP4 (or a still) to `out/` as
`<index>_<task-name>.mp4`, continuing the existing numbering; never restart it.
MP4 container, AV1 Main video in
yuv420p, AAC-LC stereo 44.1 kHz audio (silent until a source audio track
exists). MP4 keeps the container audio-ready for future sound.
This is for asynchronous human review of real progress. It is not a substitute
for the measured gate: the demo must show what the gate measured, and a failing
or fragmented render is not uploaded as if it were a success.

**Personal request:** whenever a satisfactory result can be shared visually as
an image or video, put an MP4 recording in `out/` with an index number for
asynchronous review. Test and run careful QA before creating new `out/` media. Prefer
`dzog-play --record-video <file.mp4>`: record straight to MP4 from the
player instead of dumping frames to stitch.

**Showcase proof:** when a working demo is complete — Pac-Man footage turned
into bot gameplay, or a new RRT visual feature — put an MP4 of the engine footage
in `out/` with the next index. A ledger's numbers do not replace the clip.

## Storage

Heavy reconstruction artifacts live under `/mnt/storage/opencode`, never
under `/tmp/opencode`. `/tmp` is tmpfs: a dense workspace there consumes RAM and
has already wedged the machine. `/tmp/opencode` is for throwaway frames, contact
sheets, and one-off probes only.

`/mnt/storage/opencode` is persistent, so it must be pruned, not left to grow:

- Keep the tree **under 10 GB**. Current size: `du -sh /mnt/storage/opencode`.
- Inspect the largest entries with `du -sh /mnt/storage/opencode/* | sort -h`.
- Delete workspaces, records, bundles, and clips that no active task needs and
  no shipped `out/` artifact depends on. A failed window whose verdict is
  already recorded in `tasks.md` is unneeded.
- Keep the active reconstruction, the sources needed for the next gate, and the
  shipped `out/` evidence (which lives in the repo, not here).
- A single dense run may exceed 10 GB transiently; prune it as soon as the
  stance/rail/appearance gate has been read, before starting the next window.

## Delegation

**Always run subagents in the background.** Do not stop work to wait for one;
continue on non-overlapping files and integrate their reports when they arrive.
Launch independent read-only investigations (explore) freely; keep edit
subagents on disjoint files. Foreground only when a subagent's result genuinely
gates the next edit.

btw, You can proactively use the `subagent` tool to launch the `general` subagent (for editing) or 'scout' subagent (for read-only) whenever a task can be handed off or the 'plan' subagent to investigate secondary needs- but be sure to include necessary context and limits of what to touch. When it finishes, you can review the work and connect it with the active task. Delegate tasks in small chunks so that you don't give a subagents work that have overlapping files to modify, but be careful the subagent won't clobber your immediate work or testing. You have have more than one subagent going, but be careful for division of labor.

## Rheo

Rheo MCP can also write code (Rust, WGSL, etc.) and analyze images. Use it to
work smarter: `rheo_ask` to explain or review code, `rheo_inspect_img` for
stills, and `rheo_inspect_video` for motion, glitches, and temporal questions
(slower, so spend it where it earns its cost). See `../rheo-lde/readme.md` for
the MCP tool.

Use rheo mcp to help you write rust and python code and also review screenshots.
Log any rheo feedback, issues, or requests in `../rheo-lde/feedback.md`.



## Visual Insection for debugging
tip: if needed for debugging, note you are able to take a screenshot and read the img file to inspect it.
