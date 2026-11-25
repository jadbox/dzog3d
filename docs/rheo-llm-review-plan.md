# Rheo-LLM Review: One Complex, Two Projections, One Ledger

**Status:** Review and revised development plan (2026-11-20). Reviews
[`docs/rheo-llm.md`](./rheo-llm.md) against [`docs/whitepaper.md`](./whitepaper.md),
[`crates/rheo-algebra`](../crates/rheo-algebra/src/lib.rs), and the measured-gate
discipline in [`docs/brainstorming.md`](./brainstorming.md).

> A fact is a distinction; a rule is its flux; a query is an observer
> idempotent; a proof is the shadow it casts.

---

## Verdict

The diagnosis is right and the information architecture is right. The
mathematical layer is over-claimed, and in several places unsound or
misapplied. The proposal buys too many borrowed formalisms and does not yet have
the flat baseline that would let each one earn its keep.

| Decision | Content |
|---|---|
| **Keep** | Surface-translation/deduction split; provenance and citations; `Unknown` abstention; one-pass ingest; entity wires; proof traces; copy-on-write branches; CPU-only, no training. |
| **Cut** | Spider fusion on propositions; groupoid composition as entailment; PGA meet/join as unification; literal Dirac commutator/anticommutator; the 3B–8B LLM comparison; unmeasured adjectives. |
| **Add** | A flat Datalog baseline; a canonical state hash; discourse-time validity intervals; machine-checkable proof certificates; a translator contract with its own error budget; a measured R-ladder. |
| **Net** | A smaller and stronger engine that can pass its own falsifiers. The Clifford layer survives as a *projection* of one construction, not as a decorative vocabulary. |

**Uncertainty.** Diagnosis and soundness corrections: high (0.9). Revised core
delivering the thesis: medium-high (0.8). Geometric stratum paying for itself:
medium (0.5). Hodge/spectral retrieval paying for itself at book scale: low-
medium (0.35). The full ZX/DisCoCirc programme beyond the term copy/merge
interface: low (0.2).

---

## 1. Impression

The proposal identifies a real split: a neural model stores *what it guessed*
and *what it was told* in the same weights, so there is no causal boundary
between them. That is the same Cartesian split the renderer diagnosed between
geometry and light, and the answer should be the same: one structure, one
provenance channel, one resolution law.

What is strong:

1. **The translator/reasoner separation is correct.** A small model translating
   one sentence into a constrained fragment is a different and much easier task
   than holding a book in attention. Keep the boundary strict.
2. **Provenance is the product.** The value is not "a better Prolog"; it is
   every answer carrying its spans, its derivation, and its missing link.
3. **One-pass incremental ingest is the right economic claim.** No epochs, no
   GPU, no catastrophic forgetting. It needs a hard rebuild-equality gate.
4. **The CLI shape is right.** `ingest`, `query -p`, `audit`, exit codes that
   distinguish resolved / unknown / contradiction.
5. **Counterfactual branches are a natural fit.** A branch is a delta over one
   complex, not a second model.

What is weak:

1. **The algebra is asked to do work it cannot do.** ZX spiders are linear maps,
   not logical equivalences. A Brandt groupoid has inverses; entailment does
   not. PGA meet is subspace intersection; unification is substitution. Each
   mismatch produces a rule that looks deep and is wrong.
2. **The proposal starts with the unification, not the baseline.** The
   workspace's own history says the opposite: build the flat correct thing,
   measure it, then let the unifying abstraction beat it. Without a baseline,
   the "Empty-Metaphor" gate cannot be applied because there is nothing to beat.
3. **The parser is treated as a plug-in, but it is the actual bottleneck.** The
   hard problem is ontology and predicate normalization, not syntax. The
   proposal acknowledges this in Attack 1 and then proceeds as if it were
   solved.
4. **The numbers are adjectives.** "Sub-millisecond", "1–20 MB", "seconds",
   "zero hallucination". The whitepaper is careful to label every figure a
   planning target with a falsifier; this proposal does not.
5. **The benchmark is the wrong comparison.** A 3B LLM is not the baseline for
   an exact deductive engine. Flat Datalog is. A frontier LLM is an accuracy
   upper bound on paraphrase, not a competitor on closure.
6. **The Prolog critique is a strawman.** Tabling (SLG) handles the cyclic
   backtracking; Datalog's semi-naive evaluation handles the termination;
   CLP(R) handles continuous constraints. The differentiator must be
   provenance-native retraction, canonical compaction, and a checkable proof —
   not "Prolog is brittle".
7. **"Same substrate" is true at the crate level, not the runtime level.** The
   reasoner and the renderer share `rheo-algebra` types and the provenance law;
   they do not share a live `HolonComplex`. Say which one, or the "one complex"
   claim becomes another empty metaphor.

---

## 2. Load-Bearing vs Ceremony

| Claim in `rheo-llm.md` | Status | Why |
|---|---|---|
| Translate surface text into a constrained logic fragment | **Load-bearing** | The only tractable way to keep the core deterministic. |
| Provenance tiers, citations, `Unknown` | **Load-bearing** | The differentiator against both LLMs and Prolog. |
| One-pass incremental ingest | **Load-bearing** | The economic claim; needs hash equality. |
| Persistent entity wires across chapters | **Load-bearing** | Coreference is the discourse problem; implement as union-find + intervals. |
| Proof traces | **Load-bearing** | Auditability is the product; make them certificates. |
| Copy-on-write counterfactual branches | **Load-bearing** | Clean delta semantics; cheap. |
| "Spider fusion" compacts paraphrases | **Ceremony** | What is described is hash-consing + subsumption, not a ZX rewrite. |
| DisCoCirc density-matrix semantics | **Ceremony** | We need the wire interface, not the quantum-like state. |
| PGA meet/join for unification | **Wrong** | Unification is syntactic; PGA is for geometric constraints. |
| Brandt groupoid for entailment | **Wrong** | Entailment is directed; a groupoid is invertible. |
| Dirac commutator/anticommutator | **Ceremony** | The real pair is closure + constraint. |
| "Clifford probe element" / "knowledge density element" | **Ceremony** | No operator is defined; no measured consumer. |
| Sub-millisecond, 1–20 MB, seconds | **Unmeasured** | Convert to targets with gates. |
| Beat a 3B–8B LLM on logic | **Wrong baseline** | Compare to Datalog and BM25; use an LLM only as an accuracy ceiling. |

---

## 3. Eight Corrections

### 3.1 Spiders live on terms, not on truth

ZX diagrams denote linear maps; spider fusion is an equality of those maps. It
is not a logical equivalence. Fusing two propositions because they share a
subject-predicate pattern is either:

- **hash-consing**, if they are the same proposition up to renaming and
  provenance; or
- **a theorem**, if one subsumes the other.

It is never a free rewrite. Applied to distinct propositions it collapses a
distinction and can manufacture a contradiction: "Alice signed the treaty" and
"Alice refused to sign the treaty" share almost all of their structure.

**Correction.** Copy and merge the **entity wire** (a term may appear in many
clauses; the Frobenius law `μ ∘ δ = id` is true on the term sort). Compact
**propositions** by canonical identity, subsumption, and unit propagation, each
with a proof obligation. If the ZX vocabulary is kept, say precisely what it
buys: a diagrammatic surface for term sharing, not a truth-preserving rewrite on
predicates.

**Gate.** The deductive closure hash is unchanged by every compaction step.
Compaction ratios are reported separately for duplicates, subsumption, and
entity merge. A "same entity, opposite predicate" fixture must not fuse.

### 3.2 Entailment is a category, not a groupoid

A groupoid is a category in which every arrow is invertible. Implication is not
invertible. `[P → Q]` does not compose with `[Q → P]` to an identity; it
composes to a cycle. The proposal's composition formula is correct for a
**category** and wrong for a **groupoid**.

The existing `FiniteGroupoid` is also the wrong data structure for a proof
engine: it requires the full composite set to be supplied and validates it with
a quadratic pair scan plus a linear membership check, stores only
`(id, source, target)`, and carries no rule, binding, or provenance. A 10k-clause
model would either fail closure or carry an `O(n²)` composite table no query
reads.

**Correction.** Proofs live in a **proof DAG / free category**: nodes are
ground atoms, hyperedges are rule applications with rule id, bindings, premise
ids, conclusion id, and spans. Composition is path concatenation; partiality is
"the premise exists". Keep the groupoid for the two places where inverses are
real:

- **alias renaming** — every alias is invertible, and composition of aliases is
  an alias; this is the entity-resolution groupoid;
- **the world event ledger** — a state delta and its inverse, as in the
  whitepaper's `EventGroupoid`.

**Gate.** A 10k-clause closure does not materialize an `O(n²)` composite table.
Every answer's proof DAG checks. Retraction on the DAG produces the same
canonical state as a rebuild.

### 3.3 Unification is syntactic; meet/join is geometric

Robinson unification computes a most general substitution in the free term
algebra. PGA meet/join computes intersection/span of subspaces. Replacing the
first with the second loses completeness and has no soundness proof. If
"unification" means geometric constraint satisfaction, keep the word for that
stratum and do not use it for rule matching.

**Correction.** Two sorts, one bridge:

- **Symbolic stratum:** typed terms, Horn rules, syntactic unification, strong
  negation in facts, stratified negation-as-failure in bodies.
- **Geometric stratum:** atoms that are *constraints* over a region or frame.
  Here meet is conjunction (intersection of solution sets), join is disjunction
  (span), and a rotor transports a constraint from one frame to another.
- **Bridge:** a small, closed set of schema predicates (`inside`, `left_of`,
  `before`, `occludes`, `distance`) whose semantics is a geometric query. These
  are the only predicates that touch PGA.

This is where Clifford earns its keep: it reasons about space, not about
"concept vectors". It also gives a genuine differentiator — the reasoner can
query a `HolonComplex` through a small adapter, without pretending every
predicate is geometric.

**Gate.** On a blocks-world and a room fixture, the PGA path matches a numeric
baseline on every answer; transport is associative; no NaN or degenerate case;
the PGA path is at least 2× faster or materially simpler than the numeric one.
If it is not, delete the feature.

### 3.4 State change is not contradiction

The sample `.rhl` contains `state(treaty, unsigned)` and then a later signing.
Without a temporal model, the engine derives a contradiction from a lawful
update. This is the most serious correctness bug in the proposal because it
would fire on every narrative.

**Correction.** Every fact carries a **validity interval over the discourse span
order** `(doc, chapter, block, sentence, char)`. A query is evaluated at a span
(`--as-of`). An update closes the old interval and opens a new one. A
contradiction is the same atom, on the same interval, with both signs.

**Gate.** Before the signing span, `state(treaty, unsigned)` holds; after it,
`state(treaty, signed)` holds; no contradiction is reported. An injected
same-interval conflict is detected and returns both proofs.

### 3.5 Function-free v0.1; reify events

Nested terms make the Herbrand universe infinite and termination undecidable.
The sample's `refuse(alice, sign(alice, treaty))` is a function symbol. That is
Prolog, not Datalog, and it is how engines hang.

**Correction.** v0.1 is **function-free**: constants and variables only. Reify
the event as a node:

```prolog
event(e1, sign, alice, treaty).
refuse(alice, e1).
```

Allow a bounded event sort later only if a measured case needs it.

**Gate.** Every gold rule is range-restricted and function-free; every program
terminates; a cyclic rule set reaches a fixpoint or is rejected by the
stratification check.

### 3.6 Provenance is traceability, not veracity

A misparse is still `Observed`: the text *was* observed, but the clause may not
mean what the text means. "Zero hallucination" is therefore too strong. The
engine can guarantee that every assertion is attributed and every inference is
checkable; it cannot guarantee that the translator parsed correctly.

**Correction.** Every clause carries a span and a parse status. The translator
may return `Clause`, `Ambiguous(options)`, or `Refusal(span, reason)`; it may
never silently guess. The translator's precision/recall is measured separately
from the engine's. The end-to-end accuracy is the product of the two, and both
are reported.

**Gate.** No clause without a span. A tampered span fails `audit`. A hostile or
out-of-fragment sentence is refused, not coerced. Translator F1 is reported on a
sentence-level gold set.

### 3.7 Separate tier, residency, and answer outcome

The proposal's single lattice `Observed > Inferred > Predicted > Stale > Unknown`
conflates three different things: trust, cache state, and query result. The
whitepaper already separates residency from provenance for holons; the reasoner
should copy that law.

**Correction.**

```text
Tier      = Observed | Inferred | Predicted          // join-semilattice
Residency = Active | Stale                           // cache, not truth
Answer    = Proven { tier, certificate, spans }
          | Unknown { missing }
          | Contradiction { left, right }
```

The existing `Origin` remains the detailed label; `Tier` is its three-level
projection for reasoning and display. `Unknown` is an outcome, not a fact label.
A stale observed fact is still observed. The label is the join of supports; the
**support set is the history** and is never discarded.

**Gate.** No API can label a fact `Unknown`. A stale observed fact still reports
`Observed`. A later observation of an inferred fact joins to `Observed` while
retaining the inferred derivation.

### 3.8 Closure and constraint, not commutator and anticommutator

The generative pair is real as an architectural analogy: `lfp(T_P)` generates
the closure; schema, consistency, and geometry constrain it. But there is no
Hamiltonian, no density element, and no anticommutator in the engine. Writing
the Dirac equations over a fact table is the "Empty Metaphor" falsifier applied
to prose.

**Correction.** Name the two operators in code `closure` and `constrain`. Keep
the Hiley reading in the design note: flux and form, generation and constraint.
Do not put the Dirac notation in a type signature.

**Gate.** The only operators in the reasoner are `closure`, `constrain`, and
`project` (geometric). If a Clifford type appears on the default path, the
feature has failed its justification.

---

## 4. The Revised Design

### 4.1 One complex

```text
C = (T, F, R, ∂)

T : terms            0-cells   (typed constants; canonical ids)
F : facts            1-cells   (oriented, signed, interval-labelled)
R : rule applications 2-cells  (premises -> conclusion; rule id, bindings, spans)
∂ : boundary         proof DAG (premises and conclusion of each application)
```

A **fact** is an oriented distinction between terms. Its **negation** is the
same distinction with reversed orientation. A **rule application** is a proof
node (a hyperedge; a 2-cell in the proof category) whose boundary is its
premises and its conclusion. A **proof** is a sub-DAG whose boundary is the
query and the asserted facts. A **contradiction** is a fact and its negation on
the same interval; the two proof DAGs are the certificate.

This is one structure. There is no separate circuit, knowledge graph, and
trace: they are three readings of one `State`. The **discourse circuit** is the
span-ordered sequence of clauses; the **proof DAG** is its dependency closure.
One structure, two readings.

### 4.2 Two projections

```text
Q = 0   symbolic projection   incidence/exterior algebra on the term complex
        negation = orientation; proof = chain; compaction = canonical id
Q = g   geometric projection  Cl(V, g) / PGA over region/frame vectors
        constraint = subspace; meet = ∧; join = ∨; transport = rotor
```

The metric is the projection. The symbolic stratum is the degenerate case
(`v² = 0`), where distinctions are formal and nothing is measured. The geometric
stratum is the case where the scene supplies a metric over region/frame vectors.
Both are Clifford constructions, over different data; neither is a second
ontology, and the reasoner does not need a blade to derive a fact.

The default engine is `Q = 0`. The symbolic projection is implemented as an
incidence complex over integer ids and bitsets, not as a multivector: the
Clifford reading is the justification, not a runtime cost. The geometric
stratum is a **feature**, not the foundation. This makes the Empty-Metaphor gate
structural: if the feature does not beat the numeric baseline, it can be deleted
without touching the reasoner.

### 4.3 One order

The clock is the **discourse span**, not wall time. Every clause carries at
least one span; every fact carries a validity interval over the span order. A
query is an observer idempotent at a span. A branch is an adjacent possible
future from a span. Reading order is the default; diegetic time is a predicate
(`before`, `after`) in the geometric stratum, not a second clock. There is no
per-fact timer and no second temporal system.

### 4.4 One ledger

Every atom carries a **tier** and a **support set**. Every derived atom carries
at least one **rule application** and therefore a certificate. The certificate
is:

```text
Certificate {
  conclusion: AtomId,
  rule: RuleId,
  bindings: [(VarId, TermId)],
  premises: [CertificateId],
  spans: [Span],
  hash: Blake3,
}
```

`rheo-llm check <certificate>` re-runs every step against the rule schema and
the premise set. A tampered certificate fails. An answer without a certificate
is not an answer.

### 4.5 The fragment (v0.1)

```prolog
sort agent. sort document. sort artifact.

pred possess(agent, artifact).
pred unsigned(document).
pred sign(agent, document).

fact @src("ch2:p03") possess(bob, seal).
fact @src("ch4:p19") !possess(alice, seal).

rule @src("ch2:p08") sign(a, d) :- possess(a, seal), unsigned(d).

valid unsigned(treaty) @src("ch1:p14") .. @src("ch4:p21").
```

Rules:

- function-free; range-restricted (every head variable appears in a positive
  body literal);
- strong negation only in facts (`!p`), stratified negation-as-failure in bodies
  (`not p`);
- no negative heads, no equality, no aggregates, no defaults in v0.1;
- every clause has at least one span; spans are hashed against the source
  manifest;
- symmetric predicates are declared; argument order is canonicalized;
- entity aliases are union-find, not equality axioms;
- a derived fact's interval is the intersection of its premises' intervals; an
  empty intersection derives nothing.

Anything outside the fragment is a `Refusal`, not a guess.

### 4.6 Canonical state and rebuild equality

```text
fact_hash  = Blake3(sorted(canonical_atom_bytes) || sorted(canonical_rule_bytes))
proof_hash = Blake3(sorted(canonical_certificate_roots))
state_hash = Blake3(fact_hash || proof_hash)
```

A fact-hash match with a proof-hash mismatch is a bug, not a pass. The model
stores one canonical certificate per atom (the lexicographically smallest, for
determinism); alternative proofs are recomputed on demand (`--all-proofs`), not
stored.

Canonical ids are content hashes, not insertion-order ids:

```text
term_id  = hash(sort, symbol)
atom_id  = hash(pred, sorted_args (if symmetric), sign, interval)
rule_id  = hash(pred, normalized_vars, body_multiset)
```

A retraction over-deletes the affected predicate slice and rederives it. The
gate is not "the answers match"; it is **the state hash matches a from-scratch
rebuild**. If the gate fails on 10k clauses, add DRed or support counting; do not
start there.

### 4.7 Module map

```text
crates/rheo-llm/
  src/
    lib.rs
    syntax/        lex, parse, ast, schema, validate
    canonical/     intern, hash-cons, union-find, symmetric normalization
    complex/       ground graph, predicate index, span intervals
    reason/        semi-naive closure, tabling, proof DAG, retraction
    consistency/   direct conflict, proof pair, minimal core (greedy)
    branch/        CoW delta, tier join, branch hash
    proof/         certificate, checker, JSON
    geometric/     PGA/Cl4 bridge (feature = "geometric")
    format/        versioned .rheom (serde or compact; mmap only if measured)
    bin/rheo-llm.rs
  tests/
    gold/          sentences, clauses, queries, answers, certificates
    gates.rs       measured gates
  benches/
```

The module split is code organization, not ontology: `complex` owns the graph
and index, `reason` owns the closure and proof, and both read the same `State`.
No `circuit` module. No `complex` module that imports Clifford by default. The
geometric feature is the only place `rheo-algebra::pga`/`cl4` is used.

### 4.8 Crate placement and shared contracts

`rheo-llm` depends on `rheo-algebra` only. Move `Origin` and the provenance
contract into `rheo-algebra`; re-export from `rheo-dzog` for compatibility. The
reasoner must not depend on the field crate just to borrow a label.

Do **not** add a generic `trait Complex` yet. The unity is in the law — regions,
contact, provenance, one resolution order — not in a container abstraction. Add
a trait only when two algorithms are literally shared. The renderer's hot path
must not pay for the reasoner's abstraction.

### 4.9 Naming

`rheo-llm` is not a language model: it has no learned parameters and no
next-token distribution. The name invites the wrong comparison and the wrong
expectations. Recommend `rheo-reason` for the crate and binary, with "Rheo-LLM"
kept only as the concept name if desired. Decide before the first commit;
renaming later is cheap but churns docs.

---

## 5. Development Plan

### 5.1 Principles

1. **Baseline first.** R1 is a flat, exact Datalog engine with provenance. It is
   the product unless an abstraction beats it.
2. **Every abstraction pays rent.** Compaction, retrieval, geometric reasoning,
   and certificates each carry a gate against the R1 baseline.
3. **Hash equality, not answer equality.** Incremental state must equal a
   from-scratch rebuild byte for byte.
4. **Two error budgets.** Translator and engine are measured separately and
   multiplied; never report one number for both.
5. **No adjectives.** Every performance claim is a target with a machine, a
   corpus size, a percentile, and a falsifier.
6. **Record the losers.** A failed gate stays in `tasks.md` with its number.
7. **Every gate runs in CI.** A gate that needs a human eye is advisory, not a
   gate. The engine's tests are deterministic and CPU-only.

### 5.2 The ladder

| Phase | Deliverable | Gate | Falsifier | Est. |
|---|---|---|---|---|
| **R0** | Fragment, schema, parser, validator, gold corpus | 100% round-trip; every invalid clause rejected with a diagnostic; every clause has a span | Any silently accepted invalid clause; any clause without a span | 3–5 d |
| **R1** | Flat exact reasoner: semi-naive closure, tabling, proof DAG, certificates, conflict, CLI | Gold closure exact (P=1, R=1); 100% `Unknown` on queries whose only support is masked, with the missing atom named; every certificate checks; 10k clauses ingest <1 s, query p95 <10 ms, RAM <50 MB; two runs byte-identical | Any unsound answer; any `Unknown` on an answerable query; any panic | 2 wk |
| **R2** | Canonical compaction: hash-consing, subsumption, unit propagation, entity merge | ≥2× node reduction on the paraphrased corpus (report the three ratios separately); closure hash unchanged; query p95 ≤ R1 | Any answer change; any merge-order dependence; any fused opposite predicate | 1 wk |
| **R3** | Temporal intervals, retraction, branches | `--as-of` correct; a lawful update is not a contradiction; retract 100 clauses on 10k → state hash equals rebuild, p95 <50 ms; branch hash equals `rebuild(base+delta)`; `Observed` unchanged | Any base mutation; any hash mismatch; any contradiction from a lawful update | 1.5 wk |
| **R4** | Query retrieval and scale: predicate/term index, BM25 expansion | On 10k clauses, Pareto-improves plain backward chaining on (p95, recall) with BM25 and BFS controls; no regression on the other axis; p50/p95/p99, cold/warm, RAM reported | Retrieval worse than a baseline on any reported metric; >50 MB | 1 wk |
| **R5** | Geometric stratum: PGA/Cl4 constraint bridge (`inside`, `left_of`, `before`, `occludes`, `distance`) | Parity with numeric baseline on blocks world + room; associative transport; no NaN; ≥2× faster or materially simpler | Any mismatch; slower; more code; a symbolic rule that needs a blade | 1.5 wk |
| **R6** | Translator contract and end-to-end error budget | Sentence-level translator P/R/F1; refusal rate on out-of-fragment; end-to-end accuracy with oracle clauses vs. translated clauses; 0 clauses without a span | Any silent mistranslation accepted as `Observed` without a parse flag; any unbounded resource use | 1 wk |
| **R7** | `.rheom` format, `audit`, `--json`, `--proof`, `check`, benchmark harness, ledger | Round-trip hash; reproducible benchmark on the reference machine; docs and `tasks.md` updated | Any non-deterministic byte output; a format the same version cannot re-read | 3–5 d |

**Estimated total:** 9–11 weeks for a solid v0.1. R0–R1 is the real decision
point: if the flat reasoner does not pass its gates, stop; the algebraic
superstructure will not save it.

### 5.3 R1 in detail (the phase that matters)

**Ingest.**

1. Parse and validate; reject anything outside the fragment.
2. Intern symbols; canonicalize atoms and rules; hash-cons.
3. Semi-naive closure with a worklist of delta facts; stratify negation.
4. Record every rule application in the proof DAG; assign each derived atom one
   deterministic certificate (the lexicographically smallest, for
   reproducibility). Query evaluation is complete over all supports; the stored
   certificate is the canonical display proof, not the only one.
5. Build the predicate index and the span interval index.

**Query.**

1. Resolve the goal to a predicate/arity; backward chain with tabling.
2. Return the first certificate in canonical order, or `Unknown` with the
   missing atom and the rules that would have used it.
3. If the goal and its negation both prove on the same interval, return
   `Contradiction` with both certificates.

**Retract.**

1. Compute the dirty predicate slice from the removed facts.
2. Over-delete every atom in the slice whose support touches the removed facts.
3. Rederive the slice from the remaining facts and rules.
4. Compare `state_hash` to a from-scratch rebuild.

**Audit.**

1. Re-check every certificate in the model.
2. Report orphan terms, unstratified rules, spans that do not resolve, and
   contradictions with their intervals.
3. Exit codes: `0` resolved, `1` unknown, `2` contradiction, `3` audit failure.

### 5.4 Benchmarks

| Corpus | Size | Purpose |
|---|---|---|
| Synthetic Horn theories with known closure | 1k / 10k / 100k clauses | Scale, closure exactness, retraction, determinism |
| One public-domain book with a hand-built gold set | ~10k clauses, 100 questions | Real spans, multi-hop, citations, abstention |
| Paraphrase corpus | 2k clauses, 3 surface variants each | Compaction ratios and closure equality |
| Temporal narrative | 1k clauses, 50 state changes | `--as-of`, update vs. contradiction |
| Blocks world + room | 200 facts, 50 queries | Geometric parity and transport |

Report per corpus: exact match, citation precision, abstention, p50/p95/p99,
cold/warm, ingest time, retract time, peak RSS, state hash. Name the machine.
No aggregate score that hides a failing partition.

### 5.5 Test ladder

1. `parse_roundtrip` — 100% of gold clauses.
2. `reject_unbound_head` — range restriction.
3. `reject_nested_term` — function-free.
4. `reject_missing_span` — attribution.
5. `closure_exact` — gold closure hash.
6. `unknown_on_mask` — masked premise returns `Unknown` + missing atom.
7. `certificate_check` — every answer verifies; tampered certificate fails.
8. `contradiction_pair` — injected conflict returns both proofs.
9. `retract_rebuild` — state hash equality.
10. `merge_laws` — idempotent, commutative, associative, order-independent.
11. `compaction_closure` — closure hash unchanged; ratios reported.
12. `temporal_state` — unsigned→signed is not a contradiction; `--as-of`.
13. `branch_isolated` — `Observed` unchanged; branch hash equals rebuild.
14. `form_not_magnitude` — repeating a claim 1× vs 500× changes the span list,
    not the tier, answer, or proof shape.
15. `resource_bounds` — malformed/hostile input bounded; no panic.
16. `geometric_parity` — PGA vs. numeric on blocks world + room.
17. `scale_gate` — 10k clauses at the reported percentile and RAM.

### 5.6 What we will not build in v0.1

Full natural-language understanding; defaults and "usually"; aggregates;
function symbols; equality axioms; negative heads; distributed evaluation; GPU;
mmap/zero-copy; a REPL (the CLI is enough); ZX diagrams; Hodge/spectral
retrieval; persistent homology; multi-user; prose generation; a generic
`Complex` trait.

Each is a later feature with a measured consumer. The REPL and the verbaliser
are cheap once the engine is exact; they are not the risk.

---

## 6. What the Revised Plan Buys

| Proposal | Revised | Gain |
|---|---|---|
| Three modules: circuit, complex, reasoner | One complex + proof DAG | One identity, one trace, one hash |
| Spider fusion on propositions | Term copy/merge + canonical compaction | Sound, with a closure-hash gate |
| Groupoid entailment | Proof category + alias/event groupoids | Correct algebra; no `O(n²)` closure |
| PGA unification | Syntactic unification + geometric bridge | Completeness preserved; Clifford does real work |
| Dirac pair | Closure + constraint | Honest; no empty metaphor |
| Global mutable facts | Interval-labelled facts on the span order | State change is not contradiction |
| Single 5-level lattice | Tier + residency + outcome | No conflation of truth, cache, and query |
| "Zero hallucination" | Zero unattributed assertion + parse audit | A guarantee that can be kept |
| Beat a 3B LLM | Compare against flat Datalog; LLM as accuracy ceiling | The right baseline; measurable |
| Unmeasured adjectives | Targets with falsifiers | The project's own discipline |

The engine gets smaller, the claims get stronger, and each remaining algebraic
word has a job.

---

## 7. Risks and Open Questions

| Risk | Likelihood | Mitigation |
|---|---|---|
| Translator quality dominates end-to-end accuracy | High | Fragment + refusal + sentence-level gold set + oracle-clause ablation |
| Closure blow-up on a real book | Medium | Function-free, semi-naive, predicate index, bounded active set |
| Compaction unsoundness | Medium | Closure-hash gate; proof obligation per rewrite; report ratios separately |
| Temporal model grows into full bitemporality | Medium | One span order + intervals + `--as-of`; no validity-time axis in v0.1 |
| Geometric stratum does not pay | Medium-high | Feature-gate it; delete it if the parity/speed gate fails |
| Over-abstraction (a `Complex` trait too early) | Low | No trait until two algorithms are literally shared |
| Naming confusion (`rheo-llm`) | Low | Decide `rheo-reason` before the first commit |

Open questions that need a measurement, not an opinion:

1. At what corpus size does backward chaining need retrieval, and does sparse
   spectral retrieval beat BM25/BFS on that size?
2. Does a proof DAG with one certificate per atom fit in 50 MB at 100k clauses,
   or does it need certificate sharing/compression?
3. Does the geometric bridge need Cl4_0 at all, or is PGA3 sufficient for every
   predicate in the fragment?
4. Does subsumption pay on real text, or does hash-consing alone reach the 2×
   node gate?
5. Is the translator's refusal rate low enough on a real book that the
   end-to-end product is useful, or does it need a human-in-the-loop step?

---

## 8. Changes to Existing Documents

1. **`docs/rheo-llm.md`.** Revise the executive summary to the one-complex
   framing; replace §3's Clifford table with the two-projection design; replace
   §4's sample with the function-free, interval-labelled fragment; replace §5's
   module list; convert §6's numbers to targets; replace §7's gates with the
   R-ladder. Keep the CLI and the workflow; they are right.
2. **`tasks.md`.** Add a separate reasoning track (R0–R7) with the same
   measured-evidence discipline as the renderer ladder. Do not disturb V2.x.
3. **`docs/whitepaper.md`.** Leave this file alone - meant for graphics engine.
4. **`crates/rheo-algebra`.** Move `Origin` and the provenance contract here;
   re-export from `rheo-dzog`. Add `Tier` and the certificate hash type only when
   the reasoner needs them; do not put reasoner semantics in the algebra crate.
5. **`crates/rheo-llm`.** Start at R0 with `default = []` and a `geometric`
   feature. No `wgpu`, no `bevy`; the core has no `rheo-dzog` dependency. An
   optional `world` feature may adapt the holon complex later, behind a small
   trait in `rheo-algebra`.

---

## 9. Decisions Requested

1. **Order:** approve R0–R1 first — the flat exact reasoner is the product until
   an abstraction beats it.
2. **Fragment:** approve function-free Datalog with strong negation in facts,
   stratified NAF in bodies, and span intervals.
3. **Geometry:** approve the geometric stratum as a feature-gated projection,
   not the foundation.
4. **Contracts:** approve moving `Origin`/provenance into `rheo-algebra` and
   re-exporting from `rheo-dzog`.
5. **Name:** decide `rheo-reason` before the first commit, or accept the
   `rheo-llm` mismatch explicitly.

---

## 10. References and Prior Art

The proposal's references are the right starting point; the plan must also cite
the engineering tradition it is actually entering.

1. **Datalog and stratification:** Abiteboul, Hull, Vianu, *Foundations of
   Databases* (1995); semi-naive evaluation; stratified negation.
2. **Tabling:** Chen & Warren, *Tabled Evaluation with Delaying for General
   Logic Programs* (1996); XSB.
3. **Truth maintenance and retraction:** Doyle (1979); de Kleer, *An Assumption-
   Based TMS* (1986); Gupta, Mumick, Subrahmanian, *Maintaining Views
   Incrementally* (1993); DRed.
4. **Signed graphs and balance:** Harary, *On the Notion of Balance of a Signed
   Graph* (1953); Zaslavsky, *Signed Graphs* (1982). This is the honest algebra
   of two-sided consistency if the engine later needs indirect contradictions.
5. **Description logic:** Baader, Horrocks, Lutz, Sattler, *The Description Logic
   Handbook* (2003/2017). The ontology fragment is a DL cousin; cite it.
6. **DisCoCat / DisCoCirc:** Coecke, Sadrzadeh, Clark (2010); Coecke, de Felice,
   Meichanetzidis, Toumi (2020/2021). Adopt the wire interface; do not claim the
   density-matrix semantics.
7. **ZX-calculus:** Coecke & Duncan (2008); Coecke & Kissinger, *Picturing
   Quantum Processes* (2017). Use the copy/merge laws on terms; do not use
   spider fusion as a propositional rewrite.
8. **PGA:** Gunn, *Plane-based Geometric Algebra* course notes; Dorst,
   *Geometric Algebra for Computational Sciences and Engineering* (2016). Use it
   for the geometric stratum only.
9. **Hiley:** arXiv:1211.2107; Bohm & Hiley, *The Undivided Universe* (1993).
   The honesty boundary is the same as the whitepaper's: classical algebra, no
   quantum claim.
10. **Hodge / spectral retrieval (optional):** Lim, *Hodge Laplacians on Graphs*
    (2020). Gate it against BM25 and BFS before it enters the default path.

---

## 11. Bottom Line

The proposal is worth building, but not in the order it proposes. Build the
exact, flat, provenance-native reasoner first. It is small, it is testable, and
it is already useful. Then let compaction, temporal intervals, retrieval, and
the geometric projection each beat it on a measured metric. The result is not a
smaller ambition; it is the same ambition with a foundation that can carry it.

> One complex. Two projections. One order. One ledger. Every answer a
> certificate, every certificate checkable, every missing link named.
