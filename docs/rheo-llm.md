# Rheo-LLM: An Algebraic Reasoning Language Model on One Field–Region Complex

**Concept Proposal: `crates/rheo-llm` — Incremental, Zero-Backprop Symbolic–Clifford Reasoning via Hiley's Pre-Space & Coecke's Discourse Circuits**

*Status: Concept Document (2026-11-20). Extends the algebraic foundations of [`docs/whitepaper.md`](./whitepaper.md) and [`crates/rheo-algebra`](../crates/rheo-algebra/src/lib.rs) from real-time world simulation to local, interpretable, CPU-friendly language reasoning.*

> **One undivided pre-space, one generative pair, many lawful projections.**
> One knowledge complex, one contact algebra, one provenance lattice, one clock.
> Facts are distinctions; relations are bivectors and rotors; reasoning is associative groupoid composition; memory compacts by diagram rewriting, not gradient descent.
> Form, not magnitude. Observed never upgrades; inference is labelled; unknown abstains.

---

## Executive Summary

Modern Large Language Models (LLMs) suffer from a deep architectural split analogous to the Cartesian Geometry–Lighting split diagnosed in [`docs/whitepaper.md`](./whitepaper.md): they encode world knowledge inside billions of opaque floating-point weights trained through brute-force backpropagation, then try to simulate logical deduction by predicting the next likely token. That design forces home users onto power-hungry GPUs, makes incremental learning from a single book painfully slow or destructive (catastrophic forgetting), and leaves no causal boundary between **what a text actually stated** and **what the model statistically guessed**.

**`rheo-llm` (`crates/rheo-llm`)** proposes a radical alternative built directly on the Dzog/Rheo Rust workspace: an **algebraic reasoning language model** packaged as a Rust library (`rheo-llm`) and a fast terminal CLI (interactive REPL by default, or single-shot non-interactive via `-p`, matching the `agy` CLI ergonomics).

Instead of training statistical weights by gradient descent, `rheo-llm` separates **surface syntax translation** from **algebraic reasoning**:

1. **Prolog-Inspired Incremental Fact Ingestion:** Text (such as a book, manual, or notes) is translated sentence-by-sentence into structured relational clauses and Discourse Circuit gates—learning immediately on ingestion without epochs, loss functions, or GPU clusters.
2. **Bob Coecke's Symbolic Quantum Logic (DisCoCat / DisCoCirc + ZX/Frobenius Rewriting):** Sentences do not pile up as flat, disconnected Prolog predicates. Entities become persistent **wires** in a **Discourse Circuit (DisCoCirc)** and clauses become **process gates** acting on them. Algebraic rewrite rules from Coecke & Duncan's **ZX-calculus / Frobenius algebras** (*spider fusion*, bialgebra simplification, cup/cap yanking) compact the logic graph on the fly—stripping out "grammatical bureaucracy," fusing redundant phrasing, and wiring coreferences across chapters.
3. **Basil Hiley's Clifford / PGA Field–Region Complex (`rheo-algebra` + `HolonComplex`):** The compacted circuit projects directly into the same algebraic substrate already powering Dzog3d:
   - **Concepts & Entities** are stable **Idempotents** ($\varepsilon^2 = \varepsilon$, reusing [`Idempotent`](../crates/rheo-algebra/src/idempotent.rs)) inside sparse hierarchical regions (`HolonRegion`-style cells).
   - **Logical Relations & Implications** are **Clifford bivectors and rotors** ([`Cl4_0`](../crates/rheo-algebra/src/cl4.rs), [`Pga3`](../crates/rheo-algebra/src/pga.rs)), where unification and implication act via **PGA Meet/Join** and **rotor sandwich products** ($R x \tilde{R}$) rather than ungrounded cosine similarity.
   - **Negation, Scope, & Contradiction** are **two-sided Kauffman/Hiley distinctions** $[A, B]$, preventing opposing truths from bleeding together into an isotropic average.
   - **Multi-Hop Deduction** is **Brandt Event Groupoid composition** ([`FiniteGroupoid`](../crates/rheo-algebra/src/groupoid.rs)), yielding exact, auditable proof chains.
   - **Provenance Discipline** tags every node and derivation step as `Observed` (stated in source), `Inferred` (deduced), `Predicted` (counterfactual branch), or `Unknown` (honest abstention).

**Honesty boundary (explicit):** Just as [`docs/whitepaper.md`](./whitepaper.md) states for Dzog v2, `rheo-llm` is **purely classical algebra**. Borrowing Coecke's categorical string-diagram calculus (DisCoCirc / ZX rewriting) and Hiley's orthogonal Clifford/groupoid formalism does *not* require quantum hardware and does *not* claim quantum speedup. Their value here is strictly mathematical: **compositionality, diagram compaction, grade separation, and zero-backprop incremental inference on a home CPU.**

---

## 1. How a User Turns a Book into a `rheo-llm` Model (End-to-End Workflow)

To turn an entire book into a fast, zero-training-cost reasoning model on a home computer, you start by running a small local language model (or deterministic parser) solely as a lightweight *syntax translator*—reading the book chapter by chapter and emitting clean, structured logic clauses (entity wires, relations, negations, and temporal sequence tags) rather than trying to memorize the book into neural weights. Those emitted clauses stream directly into `rheo-llm ingest`, which compiles them incrementally in a single pass with no backpropagation or epochs: Bob Coecke's DisCoCirc and Frobenius spider-fusion rules immediately collapse repetitive wording, resolve pronouns across sentences, and wire shared concepts together, while Basil Hiley's Clifford/PGA algebra encodes each distinction and causal relation into a compact, memory-mapped `.rheom` file on disk in seconds. Once compiled, the model requires almost zero RAM and no heavy GPU—you can launch `rheo-llm --model book.rheom` for an interactive terminal session to explore multi-hop deductions, trace exact citations, and test "what-if" counterfactual branches, or pass `-p "..."` (`rheo-llm --model book.rheom -p "If X never happened, could Y still occur?"`) for instant single-shot non-interactive answers grounded in auditable proof paths.

```bash
# 1. Translate English book text -> Rheo Logic Syntax (.rhl) via a tiny local translator/parser
cat my_book.txt | local-translator --format rheo-logic > my_book.rhl

# 2. Incrementally compile & compact into a Clifford/PGA + DisCoCirc model (seconds on CPU, no training loop)
rheo-llm ingest my_book.rhl --out my_book.rheom

# 3. Non-interactive single-shot reasoning query (like `agy -p`)
rheo-llm --model my_book.rheom -p "Why did Alice refuse the treaty in Chapter 4?"

# 4. Interactive reasoning REPL (no -p flag)
rheo-llm --model my_book.rheom
```

---

## 2. Diagnosis: Why Neural LLMs Fail Home Reasoning—and Why Raw Prolog Isn't Enough

| Paradigm | How It Learns & Stores | Why It Breaks for Home Pure Reasoning |
|---|---|---|
| **Standard Neural LLM** | Gradient descent over billions of dense `f16`/`q4` weights | Expensive to train; updates risk forgetting; mixes truth with style; cannot guarantee exact multi-hop deduction; hallucinates when facts are missing (`Unknown` disguised as fluent prose). |
| **RAG + Vector DB** | Chunk text into black-box cosine embeddings | Similarity $\neq$ logic (*"A caused B"* and *"B caused A"* have nearly identical vectors); multi-hop chains fail across disconnected chunks; no contradiction algebra. |
| **Classical Prolog** | Flat Horn clauses (`rel(a, b).`) + SLD resolution | Learns incrementally, **but** suffers from brittle string matching, explosive backtracking on noisy natural-language paraphrases, poor native handling of continuous/graded constraints, and no built-in diagram compaction across long discourse. |
| **`rheo-llm` (Proposed)** | Incremental **DisCoCirc + ZX compaction** into a **Clifford/PGA Holon Complex** | Learns in one pass; compacts paraphrases via spider fusion; separates entity/relation/polarity by Clifford grade; answers by deterministic groupoid composition + commutator retrieval; tags every claim with provenance. |

The insight from [`docs/whitepaper.md`](./whitepaper.md) carries over unchanged: **do not glue separate systems together.** Do not bolt a Prolog engine onto an embedding vector store. Build **one algebraic complex** where structural form, logical composition, compaction, and provenance share the same mathematical rules.

---

## 3. Mathematical Synthesis: Coecke Meets Hiley

`rheo-llm` unifies two deep algebraic traditions that fit together naturally because both are **process-first and relation-first** rather than atom-first.

### 3.1 Bob Coecke's Contribution: DisCoCirc & Diagrammatic Compaction

Why invoke Bob Coecke's categorical quantum logic (DisCoCat, DisCoCirc, and the ZX-calculus) in a classical Rust reasoning engine?

1. **From Sentences (DisCoCat) to Whole Books (DisCoCirc):**
   - In **DisCoCat** (*Distributional Compositional Categorical* semantics), a single sentence is a string diagram whose grammatical type reductions (cups and caps from pregroup grammar) wire word meanings together.
   - In **DisCoCirc** (*Discourse Circuits*, Coecke et al., *The Mathematics of Text Structure*), an entire document or book is one continuous **process circuit**:
     - **Nouns / Persistent Entities** (characters, laws, physical objects, theorems) are **wires** running left-to-right across the text.
     - **Sentences / Events / Predicates** are **gates (boxes)** acting on those wires, mutating state, introducing new couplings, or branching entities as the narrative unfolds.
   - **Payoff for book ingestion:** Pronouns (*"she"*, *"the treaty"*, *"that key"*) and chapter-spanning updates no longer spawn thousands of disconnected Prolog rows with synthetic IDs. They connect directly onto the running entity wire.

2. **Compacting and Connecting Logic via Frobenius Spiders & ZX Rewrite Rules:**
   - In the **ZX-calculus** and categorical process theories, **spiders** (commutative special dagger-Frobenius algebras) represent copying, merging, sharing, and phase constraints on wires.
   - Two core laws give `rheo-llm` near-lossless **logical compaction**:
     - **Spider Fusion:** Whenever two compatible spiders (e.g., two statements sharing the same entity-predicate structure, or an alias linking two names) connect by a wire, they **fuse into a single spider**. Ten verbose sentences restating a rule across three chapters collapse into *one* canonical node with an updated provenance list (`[ch1:p12, ch3:p44]`).
     - **Eliminating "Grammatical Bureaucracy":** Diagrammatic rewriting (yanking topological cups/caps, sliding independent boxes past one another, applying bialgebra laws) strips away surface English syntax differences—active vs. passive voice, clause reordering, subordinate phrasing—leaving only the invariant relational topology.
     - **Polarity & Complementarity ($Z$ vs. $X$ Observables):** Compatibility vs. mutual exclusion (two complementary bases in ZX) maps cleanly onto conjunctive binding (must hold together) vs. disjunctive/exclusive alternatives (XOR / branching counterfactuals).

### 3.2 Basil Hiley's Contribution: Clifford / PGA Pre-Space & The One Complex

Once Coecke's DisCoCirc + ZX rewriter produces a compacted relational circuit, how does `rheo-llm` store, index, and compute over it at high speed on a home CPU? By projecting it into **Dzog's Clifford/PGA Field–Region Complex** ([`docs/whitepaper.md`](./whitepaper.md) §2–3):

| `rheo-llm` Semantic Construct | Dzog / Hiley Algebraic Primitive | Existing Workspace Counterpart |
|---|---|---|
| **Concept / Entity / Stable Term** | Primitive **Idempotent** ($\varepsilon^2 = \varepsilon$): a self-consistent pattern, not a Cartesian atom | [`Idempotent`](../crates/rheo-algebra/src/idempotent.rs) |
| **Topic / Chapter / Concept Cluster** | Sparse hierarchical **`HolonRegion`**: coarse aggregate carrying bounded dominant relations | [`HolonRegion` / `HolonPlane`](../crates/rheo-dzog/src/holon.rs) |
| **Logical Relation & Implication** | **Clifford Bivector** ($A \wedge B$) and **Rotor** ($R = \exp(-\frac{\theta}{2} B)$) acting via $R x \tilde{R}$ | [`Cl4_0`, `Bivector4`, `Rotor4`](../crates/rheo-algebra/src/cl4.rs) |
| **Constraint Unification / Composition** | **PGA Meet ($\vee$)** (intersection of constraints) and **Join ($\wedge$)** (spanning subspace) | [`Pga3`, `Line3`](../crates/rheo-algebra/src/pga.rs) |
| **Polarity / Negation / Contradiction** | **Two-Sided Distinction $[A, B]$** (side $+P$: asserted; side $-P$: negated/excluded; $T_{AB}=0$ prevents bleed) | `HolonPlane` two-sided distinction |
| **Knowledge Graph Connectivity** | Sparse **Contact Matrix $C_{ij}$** linking regions across local context and cross-chapter bridges | [`CsrMatrix`](../crates/rheo-algebra/src/sparse.rs) / `Adjacency` |
| **Multi-Hop Proof & Causal Timeline** | **Brandt Event Groupoid**: $[s_a \xrightarrow{a} t_a] \bullet [s_b \xrightarrow{b} t_b] = [s_a \xrightarrow{ab} t_b]$ iff $t_a = s_b$ | [`FiniteGroupoid`, `Arrow`](../crates/rheo-algebra/src/groupoid.rs) |
| **Counterfactual ("What If?") Reasoning** | Copy-on-Write **`ActiveSet` branch** tagged `Predicted`, leaving `Observed` untouched | `whitepaper.md` §3.5 CoW branching |
| **Epistemic Trust & Citations** | **Provenance Join Lattice**: `Observed > Inferred > Predicted > Stale > Unknown` | `Origin` / `Provenance` |

### 3.3 The One Generative Pair in Language Reasoning

Following [`docs/whitepaper.md`](./whitepaper.md) §2.4 and §3.3, `rheo-llm` preserves the **Dirac Commutator / Anticommutator** generative pair on the knowledge density element $\hat{\rho} = \Psi_L \varepsilon \Psi_R$:

1. **Commutator $[H, \hat{\rho}]_-$ (Entailment Flux & Subgraph Activation):**
   - Given a query $Q$ (mapped into a Clifford probe element), the commutator propagates relevance/entailment flux across the sparse contact matrix $C_{ij}$ and hierarchical region mips—surfacing only the active neighborhood of relevant chapters, entities, and rules in sub-millisecond time without scanning the whole book.
2. **Anticommutator $[H, \hat{\rho}]_+$ (Structural Form & Consistency Constraint):**
   - Enforces **Form, Not Magnitude**: logical truth is degree-0 in repetition count. Repeating a false or ungrounded claim 500 times never overrides a single `Observed` contradiction across a two-sided distinction $[A, B]$ ($T_{AB} = 0$).
   - Computes grade-0 consistency energy, prunes impossible branches during groupoid composition, and flags direct contradictions explicitly to the user instead of smoothing them into plausible-sounding nonsense.

---

## 4. The Rheo Logic Syntax (`.rhl`) & Ingestion Pipeline

Why use an explicit intermediate logic syntax (`.rhl`) instead of feeding raw English straight into Clifford blades? Because **separation of surface grammar from algebraic deduction** keeps the core engine tiny, deterministic, and verifiable:

- **Front-End Translator (Pluggable):**
  - *Option A (Fast Deterministic / NLP Parser):* Lightweight dependency/pregroup parser for clean technical manuals, legal/code specs, or structured datasets.
  - *Option B (Tiny Local LLM as Translator Only):* A small 1B–3B local model (running via `llama.cpp` or Ollama) instructed strictly to convert each paragraph into typed `.rhl` clauses—never to answer questions from its own weights! Even if the small LLM knows zero facts about the user's private book, it excels at syntactic translation of one paragraph at a time.
- **What `.rhl` Syntax Looks Like (Prolog + DisCoCirc Wire Semantics):**

```prolog
% Persistent entity wires (DisCoCirc types)
wire(alice : Agent, bob : Agent, treaty : Document, seal : Artifact).

% Sequential discourse gates (events/facts with source provenance)
@src("ch1:p14") state(treaty, unsigned).
@src("ch2:p03") possess(bob, seal).
@src("ch2:p08") rule(sign(Agent, Document) :- possess(Agent, seal), state(Document, unsigned)).
@src("ch4:p19") ~possess(alice, seal).  % Two-sided distinction: -P side (explicit negation)
@src("ch4:p21") refuse(alice, sign(alice, treaty)) because ~possess(alice, seal).
```

When `rheo-llm ingest` reads this stream:
1. **Spider Fusion & Compaction:** `treaty` and `alice` attach directly to their persistent wires; duplicate rules across pages fuse into one canonical gate with appended `@src(...)` provenance citations.
2. **Clifford / PGA Encoding:** Entities map to orthogonal/sparse subspaces; `rule(...)` compiles into a directed **groupoid arrow** + **Clifford implication rotor**; `~possess` sets the `-P` side of the two-sided distinction `[A, B]` for `(alice, seal)`.
3. **Dirty-Region Mipping:** Just like `HolonComplex::build_mip`, only modified topic regions update their coarse parent summaries—allowing a user to append a new chapter or retract a single erroneous sentence in **milliseconds**.

---

## 5. Crate Architecture & CLI Design (`crates/rheo-llm`)

### 5.1 Workspace Placement

```text
crates/rheo-algebra      existing PGA/Cl4_0/Idempotent/FiniteGroupoid/CsrMatrix primitives
crates/rheo-dzog         existing HolonComplex/HolonRegion/Provenance foundations
crates/rheo-dzog-render  GPU renderer (unrelated to text, shares workspace)
crates/dzog-play         Bevy demos
crates/rheo-llm          NEW: algebraic reasoning library + CLI binary (`rheo-llm`)
```

`crates/rheo-llm` depends directly on `rheo-algebra` (and optionally `rheo-dzog`'s `Provenance`/`Origin` contracts, or extracts shared provenance into `rheo-algebra`), keeping zero dependency on `wgpu` or `bevy` for the core CPU engine.

### 5.2 Core Library Modules (`rheo_llm`)

- `syntax` — Parser and AST for `.rhl` (Prolog-inspired Horn clauses, negations, temporal sequence markers, and source provenance tags `@src(...)`).
- `circuit` — Coecke DisCoCirc wire-and-gate graph + ZX/Frobenius algebraic rewriter (`fuse_spiders`, `yank_wires`, `simplify_bureaucracy`).
- `complex` — Sparse Clifford/PGA knowledge complex (`ConceptIdempotent`, `RelationRotor`, two-sided `Distinction`, hierarchical `TopicRegion` mips, `CsrMatrix` contact graph $C_{ij}$).
- `reasoner` — Hybrid query engine: commutator flux retrieval across $C_{ij}$ $\rightarrow$ Brandt `FiniteGroupoid` proof-chain solver + PGA Meet/Join unification $\rightarrow$ anticommutator consistency check.
- `counterfactual` — Copy-on-write `ActiveSet` branching (`model.branch_assume(...)`) for *"what-if"* queries tagged `Predicted` without mutating `Observed` facts.
- `format` — Zero-copy / memory-mapped `.rheom` model serialization with SHA-256 source-manifest provenance (mirroring `.rheob` bundle discipline from [`testingtips.md`](../../implicatemodel/docs/testingtips.md)).

### 5.3 CLI Ergonomics (Interactive + `-p` Non-Interactive)

Modeled directly on the `agy` CLI pattern:

- **Single-shot prompt (`-p`):**
  ```bash
  rheo-llm --model my_book.rheom -p "Can Alice sign the treaty?"
  ```
  Prints the concise answer, its **provenance tier** (`Observed` / `Inferred` / `Unknown`), and the **exact groupoid proof trace** with book citations—then exits cleanly with status code (`0` = resolved, `1` = `Unknown`/insufficient support, `2` = contradiction detected).
- **Interactive REPL (omit `-p`):**
  ```bash
  rheo-llm --model my_book.rheom
  ```
  Starts an instant terminal loop supporting:
  - Plain queries (`> Why couldn't Alice sign?`)
  - `/trace` — inspect the Clifford/groupoid derivation chain and ZX compacted nodes
  - `/assert <clause>` — incrementally ingest a new fact live in milliseconds
  - `/whatif <clause>` — open a CoW `Predicted` counterfactual branch (`--reset` to return)
  - `/conflicts` — list all two-sided distinction clashes (`+P` vs `-P`) found in the text
- **Ingestion & Inspection:**
  - `rheo-llm ingest <input.rhl> --out <model.rheom>` (with `--stats` reporting raw clauses vs. post-ZX-fusion compacted gates, memory size, and ingest ms)
  - `rheo-llm audit <model.rheom>` (checks groupoid closure, orphan wires, and provenance integrity—mirroring `rheo audit`)

---

## 6. Why This Excels on Home Hardware

1. **Zero Backpropagation / Instant Incremental Learning:** Adding a new 400-page book or updating a single rule performs local ZX diagram rewriting + sparse `CsrMatrix`/Clifford insertion, not millions of floating-point matrix gradient updates.
2. **Tiny Memory Footprint:** A compacted `.rheom` model stores topological wires, spider nodes, sparse rotors, and source-citation offsets—typically **1–20 MB** for an entire book instead of multi-gigabyte neural weights.
3. **Sub-Millisecond Pure Reasoning:** Multi-hop deduction traverses sparse contact matrices and associative groupoid arrows in native compiled Rust (`O(active_neighborhood)`), running effortlessly on a laptop CPU or Raspberry Pi.
4. **Zero Silent Hallucination:** Because every inference step must compose lawfully in the Brandt groupoid and respect two-sided distinctions, missing premises return **`Unknown`** (with the exact missing bridge named) instead of fabricating confident prose.
5. **Optional Natural-Language Output Polish:** If a user wants conversational English prose around the answer, `rheo-llm -p ... --json` can pipe its verified, citation-locked proof trace into a tiny local LLM purely as a *verbalizer*—inverting today's fragile LLM+RAG stack so **algebra owns truth and language models only own phrasing**.

---

## 7. Carmack × Hiley Critique & Standing Falsifiers

Per [`docs/brainstorming.md`](./brainstorming.md), an idea only earns workspace code if it survives sharp engineering attack and carries measurable falsifiers.

### Hard Objections

1. **Attack 1 (Carmack — The Parser Bottleneck):** *"You moved the hard problem into `local-translator`! If a tiny local LLM mistranslates subtle English irony, metaphor, or nested conditionals into bad `.rhl`, then garbage in = garbage out, no matter how pure your Clifford algebra is."*
   - **Resolution:** Acknowledge this honestly. `rheo-llm` does **not** pretend English-to-logic parsing is free. However: (a) translating *one sentence at a time* into constrained `.rhl` syntax is vastly easier and less error-prone for a small 1B–3B model (or grammar-constrained decoder) than holding an entire book in context and performing 6-hop deduction inside attention heads; (b) every `.rhl` emission carries `@src` span hashes and can be audited or corrected incrementally without retraining; and (c) ambiguous parses can emit explicit `Inferred` / low-coherence confidence rather than hard `Observed` assertions.
2. **Attack 2 (Carmack — Combinatorial Explosion in Reasoning):** *"Prolog engines choke when a real book has 50,000 rules with cycles and soft qualifiers ('usually', 'most'). Won't your groupoid composition hang or blow up?"*
   - **Resolution:** Two bounds prevent explosion: (a) **ZX/Frobenius compaction** shrinks redundant clauses *before* query time; and (b) **Commutator flux retrieval + hierarchical `TopicRegion` mips** restrict groupoid search to a bounded active neighborhood (`ActiveSet`), exactly like Dzog3d's bounded active brick pool. Graded coherence ($\kappa \in [0, 1]$) handles soft defaults while keeping strict `Observed` facts separate.
3. **Attack 3 (Hiley — Is Clifford Algebra Doing Real Work Here, or Just Decorating a Graph?):** *"If all you do is lookup edges in a graph, why bring in `Cl4_0`, `Pga3`, and rotors? That would violate your own 'Empty Metaphor' falsifier!"*
   - **Resolution:** Clifford/PGA earns its keep only where scalar graphs fail:
     1. **Grade separation** packs entity (vector), relation (bivector), and truth/coherence (scalar) in one algebraic element where geometric products compose multi-hop transformations in fixed-size arithmetic.
     2. **Two-sided distinctions $[A, B]$** enforce hard non-bleeding negation/scope boundaries inside the same spatial/topological cell.
     3. **PGA Meet/Join** handles geometric, spatial, and multi-attribute constraint intersection natively (especially when `rheo-llm` reasons over physical/spatial worlds built by `rheo-dzog`!).
     If a plain graph index beats the Clifford encoding on a benchmark without losing expressiveness, the Clifford layer must justify itself by a measured metric or be simplified.

### Standing Falsifiers (Gates for `crates/rheo-llm` v0.1)

`rheo-llm` must be revised or rejected if any of these gates fail:

1. **Compaction Gate:** ZX/Frobenius spider-fusion rewriting must compress a multi-chapter `.rhl` corpus by a measurable ratio (target $\ge 2\times$ fewer active nodes/edges than raw Prolog clauses) with **0% loss** on ground-truth deductive queries.
2. **Multi-Hop Reasoning vs. Tiny Neural LLM:** On a synthetic and real-book multi-hop logic benchmark (4–10 hop chains with negations and state updates across chapters), `rheo-llm` on CPU must beat a 3B–8B quantized local LLM in both **accuracy** and **latency** (target $< 10\text{ ms}$ per query) while using $< 50\text{ MB}$ RAM.
3. **Zero-Hallucination Abstention Gate:** On queries whose premises were deliberately omitted or masked from the input `.rhl`, `rheo-llm` must return `Unknown` (identifying the missing link) **100% of the time**, never fabricating an `Observed` or `Inferred` proof.
4. **Incremental Update Gate:** Appending or retracting 100 new clauses on a 10,000-clause `.rheom` model must complete in **$< 50\text{ ms}$** and produce the exact same model state as ingesting from scratch.
5. **Empty-Metaphor Gate:** Every Clifford/PGA/DisCoCirc abstraction kept in `crates/rheo-llm` must outperform a naive flat Horn-clause baseline on memory, query latency, contradiction detection, or spatial/relational composition.

---

## 8. References

1. **Dzog3d Engine v2 Whitepaper:** [`docs/whitepaper.md`](./whitepaper.md) — Hiley pre-space, `HolonComplex`, two-sided distinctions $[A,B]$, Dirac generative pair, Brandt `EventGroupoid`, and provenance lattice.
2. **Hiley, B. J. (2012).** *Process, Distinction, Groupoids and Clifford Algebras: an Alternative View of the Quantum Formalism.* `arXiv:1211.2107`.
3. **Coecke, B., Sadrzadeh, M., & Clark, S. (2010).** *Mathematical Foundations for a Compositional Distributional Model of Meaning* (DisCoCat). `arXiv:1003.4394`.
4. **Coecke, B., & Kissinger, A. (2017).** *Picturing Quantum Processes: A First Course in Quantum Theory and Diagrammatic Reasoning.* Cambridge University Press (Process theories, Frobenius spiders, ZX-calculus).
5. **Coecke, B., de Felice, G., Meichanetzidis, K., & Toumi, A. (2020/2021).** *The Mathematics of Text Structure* / **DisCoCirc** (Discourse Circuits and diagrammatic rewriting to remove grammatical bureaucracy).
