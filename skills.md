# Skills and second opinions

## Argon

**Argon is only for the hardest mathematical or algorithmic problems.** Do not
use it for routine design, code review, visual QA, or a general second opinion;
use Hydrogen (below) for those. It is expensive and fallible; numerical gates
decide.

**Always `#high`; never `--thinking`.**

```bash
opencode run --model opencode-go/gemini-4-argon#high --prompt "..."
```

```text
subagent(agent="general", model="opencode-go/gemini-4-argon#high", prompt="...")
```

The variant is the thinking level. `gemini-4-argon` publishes only `low`, `medium`, `high`; `#max`
is unavailable, and a hand-defined `max` sent zero reasoning tokens where `#high` sent thousands.
`--thinking` only prints the reasoning — leave it off and keep reasoning out of replies.

- **No more than three questions per prompt, or 1-2 questions if they are hard. ** Split a wider review into separate sessions.
- Attach the whitepaper and `docs/brainstorming.md`, plus the specific design notes.
- Write the prompt to `../implicatemodel/docs/brainstorming/<date>-<topic>-argon-prompt.md` and the reply to `...-argon-reply.md`.
- The reply is advisory. Numerical gates decide; Argon is not infallible.

## Hydrogen: second opinion / extra eyes

When you need a second opinion or extra eyes to determine results, ask the
Hydrogen AI model. It is expensive, so use it only when the decision warrants it.

```bash
agy -p "Your prompt here" --model gemini-4-hydrogen --mode plan
```

- Give it the measured result, the source/rendered images or the exact artifact,
  and one concrete question.
- It is advisory. Confirm its finding against the source or a measured gate.

## Perplexity

Use the Perplexity MCP tools for current algorithms, techniques, libraries, or
external facts that are not in the repo:

- `perplexity_ask` — quick, cited answer; use `search_recency_filter` for recent
  work and `search_domain_filter` to include or exclude sources.
- `perplexity_reason` — step-by-step analysis for a hard technical choice.
- `perplexity_research` — multi-source literature review; slow, use sparingly.

Rules:

- Search before inventing a citation or a library API.
- Keep queries specific; prefer primary sources (papers, docs, repositories).
- The answer is advisory, like Argon. Reproduce the claim in a local fixture or
  gate before calling it evidence; never paste a search result in as a measured
  result.
- Do not send private source footage or credentials.

**Docs stay in sync:** design changes go here and in
> [`docs/implicate_model_whitepaper.md`](../implicatemodel/docs/implicate_model_whitepaper.md).
> A confirmed innovation belongs in the ledger; a gate belongs here.
>
>
> **Argon:** only the hardest mathematical/algorithmic problems; always `#high`,
> never `--thinking`. Write prompt and reply under
> `../implicatemodel/docs/brainstorming/<date>-<topic>-*.md`; attach the whitepaper and `docs/brainstorming.md`; ≤3
> questions. Advisory only. For a second opinion or extra eyes, use Hydrogen.
>
> **Evidence:** shared PSNR, all-pixel PSNR, and support together; report the
> reject partition; visual review is advisory; no per-clip tuning.
>
> **Video-only:** new features must run on source footage. Engine telemetry is a
> teacher, not a dependency. Synthetic fixtures are allowed.
