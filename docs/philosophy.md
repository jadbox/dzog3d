# The Implicate Order of Moving Images

*Process, appearance, memory, and agency in RheoModel*

<small>by [Jonathan Dunlap](https://www.linkedin.com/in/jonathandunlap/)</small>

What should a visual world model take as fundamental: the things visible in an image, or the processes through which they persist and change?

RheoModel begins with the second question. A recognizable thing need not be a primitive of the model. It can be a relatively stable pattern within an ongoing transformation. Images show aspects of that activity; they do not exhaust the state that makes its continuation possible.

This paper develops the philosophical background behind that choice. It expands the [whitepaper's overview](../../implicatemodel/docs/implicate_model_whitepaper.md#philosophy-process-before-objects) and shares its commitments: one shared field law, no prerequisite entity inventory, persistent evidence, and consistent action comparisons. The whitepaper describes the architecture and its implementation boundaries; this paper explains the questions that motivate it, why they reach beyond computer graphics, and what a technical ontology derived from them offers to other computing domains.

The connections below are interpretations, not equivalences. A philosophical account of reality, a mathematical structure, and an engineering model answer different questions. None becomes proof of the others by sharing a vocabulary. The argument is instead that certain distinctions, taken seriously, change which obligations a model treats as primitive.

## 1. Process before objects

A whirlpool has a recognizable shape, location, and history. Yet it does not persist because the same water stays inside a permanent boundary. Its continuity depends on an organized activity that carries material through it. Calling it a thing is useful; treating thinghood as its complete explanation is not.

Process-oriented thinking reverses a familiar explanatory order. Rather than begin with fully formed individuals and then ask how they interact, it asks which relationships and transformations produce relatively stable individuals in the first place. An object becomes something to explain, not an explanation that can always be assumed.

For a visual model, this changes the starting obligation. A pattern can move, deform, stop, split, or disappear behind another pattern before the model has decided what to call it. Learning those continuities need not wait for a segmentation mask, a character class, or a permanent tracking identity.

**Zero-entity does not mean no structure.** It means no externally maintained entity registry is required by the core law. Boundaries, attachment, coherence, and persistent distinctions can still matter. Conversely, neighboring regions that happen to move together do not automatically constitute a discovered object. Useful structure must earn its role through prediction.

Koestler's term **holon** offers a complementary intuition: something can function as a whole at one scale and a part at another. An arm, a body, and a crowd admit different useful descriptions. RheoModel borrows the sensitivity to relational scale, not a requirement to encode every scene as a hierarchy of named holons.

The whirlpool is likewise an analogy, not a claim that learned image patterns are physical vortices or mathematical solitons. The commitment is to explain persistence through state and transformation, not to rename an unexplained object a wave.

## 2. Bohm: appearance within a wider order

In *Wholeness and the Implicate Order*, David Bohm develops a distinction between **explicate order**, in which things appear as separately located forms, and **implicate order**, in which their relationships are enfolded within a wider organization. His **holomovement** names the undivided movement within which such orders unfold and enfold.

The implication for this project is not that visible appearances are false. It is that an appearance is partial. A photograph of a closed door does not reveal the room behind it, the motion approaching from the other side, or the history that might make the door open next. Different underlying situations can produce the same visible image.

RheoModel translates this distinction into a modeling question: **what must be retained beyond the image so that its transformations remain intelligible?** Motion, remembered surfaces, attachment relationships, and uncertainty are candidates because the current pixels alone may not determine the next observation.

The useful distinction is between retained organization and its observable projection. It is not a claim that a learned internal state is Bohm's implicate order, or that rendering an image literally realizes his physical theory. A compressed representation may also omit precisely the information that prediction needs.

### Rheomode: changing the questions our language asks

Bohm's proposed **rheomode** experiments with language that foregrounds movement and process rather than treating nouns as the inevitable starting point. The name `rheo` reflects this orientation.

For a programmer, the shift is from asking only which object owns a behavior to asking which conditions produce a transformation. Instead of assigning a jump method to a recognized character, investigate how a measured input changes some persistent patterns while leaving others unchanged.

Names remain useful for description and communication. The point is not to ban nouns, but to avoid making a particular vocabulary of nouns a prerequisite for learning the world.

## 3. Hiley: relations, composition, and active information

Basil Hiley's work asks how a mathematical description can begin with process and distinctions rather than assume independently existing points as its only primitives. His [account of process, groupoids, and Clifford algebras](https://arxiv.org/abs/1211.2107) develops this question within quantum theory.

An accessible starting idea is **composition**. A process matters partly through what can follow it, what it can act on, and how it combines with other processes. Order can matter: turn and then move is generally different from move and then turn. This is the everyday meaning behind a noncommutative structure.

Clifford algebra provides one structured language for such transformations. It gives explicit rules for combining transformations and identifying what they preserve. The philosophical attraction is not the complexity of its notation, but the possibility of expressing relationships through operations whose consequences can be inspected.

But an algebra is not a theory of every environment expressed in it. Rotation does not by itself establish movement through a scene, contact, destruction, or selective control. Nor does an algebraic definition of stability automatically identify a character in video. RheoModel's use of algebra must be judged by the representation and predictions it supports, not by association with Hiley's results in physics.

### Form that organizes activity

Bohm and Hiley's **active information** emphasizes the role of form in organizing activity. In their quantum-potential account, the spatial form of a wave matters in a way that is not reducible to its overall magnitude. This is a particular physical proposal, not a general assertion that information acts without energy.

A useful engineering analogy is a weak steering signal that organizes a much larger powered movement. The signal does not supply all the energy of the movement; its structure affects how the available activity proceeds.

The corresponding modeling insight is to distinguish **how much activity there is** from **how activity is organized**. Relative motion, boundaries, and context may be more informative than raw magnitude. Two internal states with the same overall numerical size can represent different configurations and different consequences.

This motivates relational features; it does not assume that a quantum-inspired expression supplies navigation or collision behavior. The philosophical insight is that context can organize a response. The mechanism and its predictive value remain empirical questions.

## 4. Bergson: a present with a history

Henri Bergson's **duration** challenges the reduction of lived time to interchangeable positions along a spatial line. In duration, moments are not simply placed beside one another: the past bears on the present, and change is not exhausted by a catalog of static positions.

The engineering analogy is limited but useful. Two identical images can belong to different histories and demand different predictions. A pattern arriving at a position and a pattern departing from it may look identical at one instant. A single frame does not settle the direction of their continuation.

A model with retained state can preserve that difference. Earlier observations inform the present state; an action changes how that state evolves; a new image expresses the result. What matters is not merely storing an ordered list of pictures, but preserving the information through which the past changes the interpretation of the present. Memory is an active condition of prediction, not only an archive to be replayed.

This is not an argument against discrete computation. A sampled system can model meaningful temporal dependencies; a continuous equation can model them badly. Deleuze's *Cinema 1* also does not simply dismiss cinema as an illusion built from still frames: he develops the idea of the movement-image. Neither thinker provides a shortcut from a preferred temporal metaphor to a winning model architecture.

The practical demand is narrower: test continuity through sustained evolution, and distinguish a remembered world from a sequence of independently plausible images.

## 5. Deleuze: difference, individuation, and shared explanation

Deleuze extends the question of process into an account of **individuation**: how an individual comes to be, rather than how an already constituted individual receives its properties. The connection to RheoModel is strongest when this remains a question about explanation, not an ornamental description of computation.

### Individuation: explain the stable form

In *Difference and Repetition*, identity is not simply discarded; its explanatory priority is challenged. Stable identities arise through differential relations and processes. A familiar form is an outcome whose conditions deserve investigation.

Consider a visible boundary. Calling one side an actor and the other background does not yet explain whether they move together, separate, conceal one another, or change after contact. Their relationships across time may carry more predictive information than the initial classification.

For this project, the lesson is to allow persistent distinctions to arise within a shared representation. It is not a promise that a field automatically discovers every meaningful individual, nor a prohibition against object-based models when those are useful.

### Univocity: one law does not mean one behavior

Deleuze's **univocity** means that being is said in one sense of what differs, rather than arranged into fundamentally different orders of being. The software analogy is that scenery, moving patterns, and screen-attached displays need not receive separate kinds of world law.

Their differences belong in state and relationships. The same input can have different consequences because contexts differ, not because the runtime has secretly switched from a platformer engine to an interface engine.

This does not mean one coordinate frame, identical responses, or the elimination of legitimate numerical distinctions. Perspective scenery and a fixed display can use different attachment relationships within one system. Nor is every conditional branch a metaphysical failure. The relevant question is whether a special case expresses a general numerical contract or smuggles in a particular world's mechanics.

### Intensity: relationships before a finished picture

Deleuze distinguishes extensive properties, such as measured size, from intensive differences involved in the production of form. A temperature difference can drive a flow; the flow then acquires a measurable shape. The philosophical issue is how formed things arise, not merely how to describe their finished dimensions.

For visual modeling, this suggests attending to relationships that organize a transformation rather than only to the final outline it produces. Relative motion, interaction context, and temporal phase can matter even when they are not directly visible as named objects.

A contrast between neighboring pixels is not therefore a Deleuzian intensity, and an internal state is not an intensive substance. The analogy helps frame a question: **which differences make a difference to what happens next?** Experiments must determine the useful variables.

### The virtual is not a collection of guessed futures

For Deleuze, the **virtual** is real without being actual: a structure of differential relations and problems actualized through processes. It is not simply a finished possible world waiting to receive existence. This distinguishes it from the everyday use of virtual to mean simulated or imaginary.

A model's generative relationships offer a loose analogy: reusable dynamics need not resemble any particular image they help produce. But alternative guesses about a hidden room are epistemic possibilities: different accounts of what is already there, not the same concept as Deleuze's virtual.

Keeping those notions separate prevents a confusion between the conditions that generate forms and a model's uncertainty about an existing situation. The [Stanford overview of Deleuze](https://plato.stanford.edu/entries/deleuze/) provides a fuller account of these distinctions.

### Diagram rather than cliché

In *Francis Bacon: The Logic of Sensation*, Deleuze's diagram concerns a practice that disrupts ready-made figurative expectations and opens a way for a new image. It is not simply another name for an equation or a scene graph.

The project borrows a related aspiration: learn the relationships that produce an encounter, rather than reproduce only its familiar appearance. A coherent-looking animation of contact is insufficient if changing the input exposes that no relevant dependency was learned.

This is not a philosophical verdict against diffusion, attention, or statistical learning. Those methods can represent temporal and causal structure. RheoModel is also a learned representation; it does not escape representation by calling its state a field. The distinction concerns what the model is required to preserve and explain.

## 6. Ground and display: a bounded Dzogchen analogy

The surrounding project vocabulary also draws on Dzogchen: **Ground** (*gzhi*) and terms such as *rtsal* and *rol pa*, associated with expressive energy and manifestation. These belong to a contemplative tradition with its own accounts of experience and realization; they are not interchangeable names for stored data, a processing step, and a renderer.

The limited architectural resonance is the refusal to treat appearance as something wholly detached from what makes it appear. A rendered image should express the modeled state and its relationships, rather than conceal a second, unrelated account of what happened.

The limit matters equally. The Ground in Dzogchen should not be reduced to a hidden material substrate or a computer buffer. A GPU lattice does not implement a contemplative teaching, and a shared vocabulary does not establish an equivalence between Dzogchen, Bohmian physics, and Deleuze's philosophy.

Read this lineage as an invitation to examine how distinctions are made, not as permission to erase the distinctions between traditions. Related project essays explore the [Dzog field-first perspective](../../dzoglang2d/philosophy.md), [field-first computing](../../dzoglang2d/docs/field_first_whitepaper.md), and [HolonEngine's process perspective](../../holonengine/docs/holon_philosophy.md). They provide conceptual history, not a specification of RheoModel's mechanics.

## 7. Knowing a world: evidence is not imagination

A process ontology does not grant a model complete knowledge of a process. **What the world is and what the model can infer about it are different questions.** A persistent field is still an estimate built from limited observations.

This makes the origin of information a central discipline:

- **Observed:** supplied by a permitted measurement.
- **Remembered:** retained from earlier evidence and open to correction.
- **Predicted:** inferred from learned relationships.
- **Hypothesized:** one coherent possibility where evidence leaves alternatives.
- **Unsupported:** not established by available evidence or a retained hypothesis.

These roles can coexist in one state without becoming interchangeable. A predicted surface does not become observed because it looks convincing or because the system can render it. Forgetting does not turn uncertainty into evidence of absence. Disappearing from view does not by itself establish destruction.

A closed door makes the distinction concrete. Two different hidden rooms can produce the same observed door. The model may remember a room seen earlier, retain several possibilities, or admit that it does not know. It cannot uniquely recover every unseen room merely by adopting a relational philosophy.

This is why memory and belief must remain distinct. Memory retains evidence; belief organizes what the evidence leaves unresolved. A persistent imagined completion can support coherent reasoning without being promoted to recovered fact.

## 8. Agency: change the action, not the assumed world

A predictive model becomes useful for agency when it can ask what would happen under another intervention. But that question has a hidden requirement: the alternatives must concern the same situation.

Suppose an agent compares opening the door with walking away. If the first branch invents a safe room and the second invents a dangerous one, the comparison measures changing assumptions, not the consequence of the action. Fair alternatives share the sampled present, remembered evidence, hidden circumstances, and a consistent treatment of outside randomness.

The action can then change how that world unfolds. Comparing across several plausible presents reveals whether a decision is robust or depends on one optimistic guess. This is an epistemic discipline, not a claim that generating alternatives changes physical reality.

Action also yields evidence: an observation after an intervention can correct the model. A measured intervention supplies evidence about a dependency that passive resemblance may leave ambiguous. An imagined success cannot independently confirm the very dynamics that imagined it.

Finally, **a consequence is not an objective**. The world model predicts what may occur; a separate policy or supplied goal determines what is desirable. Neither numerical magnitude, novelty, nor visible motion inherently means progress. Agency requires a distinction between dynamics, knowledge, and value.

## 9. Engineering elegance as explanatory economy

The project's data-oriented influence, associated with John Carmack's engineering practice, brings the discussion back to explicit state and inspectable computation. This is an influence, not a quotation or an endorsement of the design.

A philosophical abstraction is useful here when it removes an unnecessary modeling obligation. A field removes the prerequisite of a complete object inventory. Separating transport from innovation distinguishes carrying existing information from predicting changes to it. Separating memory from belief prevents a plausible guess from masquerading as remembered evidence.

The point is not that fewer concepts are always better. Removing a distinction can make a model less intelligible: an available sample is not necessarily a visible surface, one frame is not one world state, and an accurate reconstruction is not an accurate forecast. Elegance means retaining the distinctions that explain failures while avoiding those that only encode a particular scene's vocabulary.

This produces a practical standard for the theory:

1. State the insight in ordinary language.
2. Name the modeling obligation it changes.
3. Specify what the mathematical structure actually guarantees.
4. Test the claimed consequence independently of the metaphor.
5. Revise the representation when the evidence contradicts it.

No philosophical lineage exempts a model from this standard. A conventional object model may be better for a task; a less constrained learned model may outperform a geometric one. A failure of image prediction does not prove that a process field will succeed. The shared law must earn its usefulness through learned persistence, change, and intervention outcomes.

## 10. A technical ontology

The philosophical discussion can be stated as an ontology precise enough to guide software. It does not ask what ultimately exists. It asks which distinctions a computational system must retain so that its state, evidence, and interventions remain intelligible.

| Commitment | Ontological claim | Engineering form | What it refuses |
| --- | --- | --- | --- |
| **Process** | Persistence is an achievement of transformation, not a substance that precedes it. | Persistent state plus one transition law. | An entity registry that must exist before dynamics can be learned. |
| **Field** | Distinctions are relational and distributed before they are gathered into objects. | Shared state over a lattice or dictionary, with local and nonlocal relations. | A privileged table of named things as the only addressable reality. |
| **Event** | Change is a transition conditioned on an intervention, not a scripted animation. | Action and camera operators applied to state. | A catalog of per-genre mechanics. |
| **Relation** | Context is compositional; what a state can do depends on what it is related to. | Geometric attention, algebraic composition, attachment. | Fixed image adjacency or hardcoded input bindings. |
| **Projection** | Appearance is a partial view of retained organization. | A query that maps state to an image, with support and depth. | Identity between what is seen and what is. |
| **Observer** | A viewpoint is a query over one world, not a separate world per view. | Camera transforms over the same state. | A second runtime for each projection. |
| **Evidence** | The origin of a distinction belongs to the state. | Observed, inferred, remembered, and unsupported provenance. | Silent imputation of missing content. |
| **Possibility** | Uncertainty is a retained structure, not an average. | Persistent hypotheses and belief over hidden state. | A single blurry completion treated as fact. |
| **Intervention** | A causal comparison requires a shared present. | Forked rollouts from one state sample. | Changing assumptions between branches. |
| **Value** | A consequence is not an objective. | A separate policy or supplied goal. | A goal inherent in the dynamics. |

Two consequences follow. First, identity becomes a provenance relation rather than a type: a card, a region, or a body may carry an id for selection and debug, but the renderer or simulator must not branch on the category that id names. Second, `unknown` becomes a legitimate state of the system rather than a failure of the interface. A model that cannot represent its own lack of evidence will represent that lack as confidence.

The ontology is minimal in the sense that it removes prerequisite inventories, not in the sense that it removes distinctions. Each row names a distinction the system must keep because losing it would make a failure invisible.

## 11. Beyond the renderer

The ontology is not specific to images. The same commitments recur wherever a computational system must act on partial evidence: a database, a distributed service, a robot, an agent, an interface. The vocabulary changes; the obligations do not.

In databases and distributed systems, the entity registry is the schema, and the process is the log. An event-sourced system already treats identity as a stable pattern across events rather than a row that must be updated in place. Provenance is the lineage of a materialized view. Snapshot isolation is the shared present that makes two transactions comparable. A system that silently fills a missing field is making the same mistake as a renderer that promotes an inferred texel to observed fact: it has hidden the difference between what it knows and what it is pretending to know.

In robotics and autonomous systems, state estimation under occlusion is the ordinary case. A robot that treats the space behind a door as free because it has no evidence is not optimistic; it is unsafe. The discipline described above makes that space `Unknown`, keeps alternatives alive, and requires an intervention or a new observation before committing. The same logic applies to a digital twin, a simulation used for planning, or a control loop that must distinguish a measured state from a predicted one.

In machine learning and AI systems, the distinction between plausible and faithful becomes an evaluation problem. A generative model can produce an image, a plan, or a sentence that no observation supports. An agent can produce a trajectory that looks coherent while depending on the wrong variable. The inverse renderer is one response: propose a state, render it through the same law, and keep it only if it explains the evidence. The wider principle is that resemblance is not identification. A model earns trust by surviving interventions, not by producing convincing samples.

In human-computer interaction, the interface is a projection. A display can show the modeled state, the evidence for it, or an explicit unknown, and those are different claims. An interface that always answers teaches its user to mistake confidence for knowledge. A process-first system can expose provenance, uncertainty, and the effect of an intervention without pretending that the display is the world.

In ethics and politics, the stakes are more direct. A model that must say "unknown" is harder to instrumentalize than one that always answers. Provenance makes accountability possible: a decision can be traced to observation, inference, or unsupported completion. Counterfactual consistency makes comparison fair: alternatives must share a present before their consequences can be compared. These are not political conclusions derived from algebra. They are procedural safeguards that a process-first model makes explicit, and that any institution using such a model would still have to enforce.

The philosophy of science supplies the general form of the argument: observation is selective, and a model answers questions posed at a particular scale. A measurement is not the world; it is evidence under a description. The computational domains supply the test cases. In each, the question is the same: does the system keep the distinctions that let it be wrong in an instructive way?

## Reading and sources

### Philosophical and mathematical background

- **Bohm, David.** *Wholeness and the Implicate Order* (1980). Implicate/explicate order, holomovement, and rheomode.
- **Bohm, David, and Basil J. Hiley.** *The Undivided Universe: An Ontological Interpretation of Quantum Theory* (1993). Quantum-potential theory and active information; not a theory of arbitrary visual environments.
- **Hiley, Basil J.** [*Process, Distinction, Groupoids and Clifford Algebras: An Alternative View of the Quantum Formalism*](https://arxiv.org/abs/1211.2107). Published in 2011; arXiv version, 2012. A process-oriented algebraic account of quantum theory.
- **Bergson, Henri.** *Matter and Memory* (1896) and *Creative Evolution* (1907). Memory, duration, and the limits of static descriptions of change.
- **Deleuze, Gilles.** *Difference and Repetition* (1968), *Francis Bacon: The Logic of Sensation* (1981), and *Cinema 1: The Movement-Image* (1983). Individuation, difference, the virtual, the diagram, and movement-images.
- **Koestler, Arthur.** *The Ghost in the Machine* (1967). The holon as both whole and part.
- **Namkhai Norbu, Chögyal.** *The Crystal and the Way of Light: Sutra, Tantra, and Dzogchen* (1986), compiled and edited by John Shane. Context for the contemplative vocabulary; not a computational model.
- **Hestenes, David, and Garret Sobczyk.** *Clifford Algebra to Geometric Calculus* (1984). Mathematical background for geometric algebra.
- **Stanford Encyclopedia of Philosophy.** [Gilles Deleuze](https://plato.stanford.edu/entries/deleuze/). A secondary overview distinguishing individuation, intensity, virtuality, and univocity.

### Project context

- [README](../../implicatemodel/README.md): the project's purpose and boundaries.
- [Systems whitepaper](../../implicatemodel/docs/implicate_model_whitepaper.md): architectural rationale, component status, and evidence requirements.
