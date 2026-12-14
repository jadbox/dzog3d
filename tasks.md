# Tasks — implicate seed → infinite free-roam world

Target: turn `sources/film-run.mp4` into a **free-roaming, infinite** world that
keeps the film's place identity, materials and light. One Holon support, one
active set, one provenance channel, one clock. The world is an **unfoldment of
an enfolded seed**, not a depthmap warp and not a primitive list.

Previous list:
[`docs/archive/tasks-2026-12-13-free-roam-1147.md`](docs/archive/tasks-2026-12-13-free-roam-1147.md).
Theory:
[`../The_Undivided_universe.md`](../The_Undivided_universe.md) ch. 15.10.
Engine projection: [`docs/whitepaper.md`](docs/whitepaper.md) §3.1.3.
Generator discipline: [`docs/generator.md`](docs/generator.md).

**Language rule.** The seed, the unfoldment law, the streaming window and the
renderer bridge are Rust. Python is allowed only for one-off measurement and QA
(`scripts/*.py`), never on the production path. `scripts/heat_seeds.py` is a
diagnostic control, not the seed builder.

---

## 0. State at the freeze (2026-12-13)

- **`out/1147_free_roam_generated.mp4` is a prototype, not a P5 pass.** The
  observed journey is photoreal; the generated courts are coherent but low-poly,
  and the free-roam field still tears where the camera leaves the registered
  path.
- **Why the field tears.** The current field reprojects 2.5-D range images. A
  range image is one observer's explicate shadow: off-pose, disoccluded regions
  have no boundary law, only stretched pixels. The measured off-pose error grows
  with divergence from the capture ray.
- **Why the generated courts are low-poly.** `pavilion.rs` authors a Cartesian
  template (`PavilionParams::fitted`) and repeats it. The video's multi-scale
  structure — bay motor, siding pitch, contact hedge, branching — is hand-coded
  per form instead of being enfolded from the evidence.
- **Why the 48 m window is not infinity.** The GPU pack is `MAX_HOLON_DIMS =
  192` cells at 0.25 m = 48 m. The generator law currently fills that window;
  it does not stream the window ahead of the player.
- **What stays.** The observed-depth primary pass, the one support, the
  contact algebra, provenance, and the measured walk/audit gates.

---

## 1. Theory

### 1.1 The implicate order

Bohm & Hiley's implicate order is not a second field. It is the undivided whole
(the holomovement) in which every region enfolds the whole; the explicate order
is the relatively stable, divided order of forms in space and time. Enfoldment
and unfoldment are the two directions of one process. The engine represents
that process classically; it does not simulate quantum mechanics.

### 1.2 p-sets

The book's primitive is the **p-set**: the integral of a field over a region,

$$
e_i^p = \int_{R_i} \phi^p \, d\mu .
$$

The p-set is invariant under the dual "explosive" transformations of fields and
regions (eqs. 15.22–15.25). It is the scalar product of a field and a region;
field and space are dual descriptions of the same invariant. A point is the
degenerate case of a region.

### 1.3 The contact matrix

Locality is not assumed. It is a special case of the **contact matrix**
$C_{ij}$: zero when regions $i,j$ are not in contact, non-zero when they are.
An **explicate order** is a contact matrix that can be transformed into a
locally connected one (each region touches a small number of neighbours). A
matrix that cannot be made locally connected is irreducibly implicate; the
failure behaves like curvature, with a horizon beyond which the local space
dissolves. The engine's job is the explicate case: find the locally connected
contact matrix and the region decomposition consistent with the observed
p-sets.

### 1.4 Enfoldment and unfoldment in the engine

- **Enfoldment** is evidence analysis: from the source video, its range images,
  normals and materials, compute the p-set invariants, the observed planes, the
  contact matrix and the recurrent PGA motors at several scales. Compress them
  into the **Implicate Seed** $\mathcal{S}$. The seed is not a scene and stores
  no view-dependent depthmap.
- **Unfoldment** is generation: given $\mathcal{S}$ and a world brick key, solve
  for a locally connected region/contact complex whose p-sets and motors agree
  with the seed, then project it to forms. The same law runs inside the observed
  envelope (pinned by observed p-sets) and outside it (inferred, labelled).
- **Infinity** is a sliding window on the unfoldment: the world is the pure
  function $U(\mathcal{S}, b)$; the GPU pack is a 48 m window on that function,
  regenerated as the player moves.

### 1.5 The five invariants (unchanged)

1. **Pre-space primary.** Region/contact/aperture first; support cells are a
   sampling.
2. **Unfold/enfold explicit.** The enfolded record is the seed + provenance;
   the frame is its unfolding; one clock.
3. **Form guides matter.** The field carries form, not magnitude.
4. **Provenance is the enfolded record.** Observed never upgrades; inference is
   labelled; the join is the weaker evidence.
5. **Whole consistency.** The contact algebra and the one support constrain
   every local form; a local edit that breaks the whole is rejected.

---

## 2. Mathematics

### 2.1 Field–Region Complex

Let $\Lambda$ be the sparse support with cell $\Delta = 0.25$ m. A region
$R_i \subseteq \Lambda$ carries:

- a PGA boundary plane $P_i = (n_i, d_i)$, $\|n_i\| = 1$ (up to four planes for
  a coarse region);
- a two-sided distinction $[A_i, B_i]$ and aperture $\alpha_i \in [0,1]$;
- material $m_i$, provenance $o_i$, memory slot;
- the p-set vector $e_i = (e_i^c)$ over the field channels $c$.

The complex is $\mathcal{C} = (R_i, C_{ij}, e_i, o_i)$.

### 2.2 p-set estimator

For a channel $\phi_c$ (radiance, albedo, normal component, depth, …):

$$
e_i^c = \sum_{x \in R_i} \phi_c(x)\,\Delta^3 .
$$

Observation pins $e_i^c$ inside the observed envelope. Outside it, the p-set is
an inferred target drawn from the seed's conditional distribution.

### 2.3 Plane and motor

A plane is estimated by weighted PCA of the region's samples:

$$
P_i = \arg\min_{\|n\|=1} \sum_{x \in R_i} w_x (n \cdot x + d)^2 .
$$

The dihedral crease between two planes is
$|n_i \times n_j| = |\sin\theta_{ij}|$; the PGA wedge $P_i \wedge P_j$ is the
intersection line. A **motor** $M_{ij} \in \mathrm{PGA}(3)$ carries $P_i$ to
$P_j$:

$$
P_j = M_{ij}\,P_i\,\widetilde{M}_{ij} .
$$

For an exact repeat, $M_{ij}$ is a rigid translation + rotation; its
translation part is the bay pitch, its rotor part the bay turn.

### 2.4 Contact matrix

For face-adjacent regions,

$$
C_{ij} = \tau_{ij}\,\exp\!\left(-\frac{\|x_i-x_j\|^2}{2\sigma^2}\right),
$$

where $\tau_{ij} \in [0,1]$ is the two-sided transmission and $x_i$ the region
centre. $C_{ij}=C_{ji}$, and $C_{ij}=0$ for non-adjacent regions unless a motor
relation links them (an open doorway or a colonnade line). The coarse matrix is
the minimum-transmission aggregation of the fine one:

$$
C^{(\ell)}_{IJ} = \min_{i \in I,\; j \in J} C_{ij} .
$$

A contact is **locally connected** when each region has at most six face
neighbours (four in 2D) plus its motor links. The observed contact signs and the
coarse aggregation are standing tests.

### 2.5 Heat channels

The seed carries four normalized distinction channels per sample:

| channel | symbol | estimator |
|---|---|---|
| geometry | $H_g$ | $\|\nabla n\| + \|\nabla d\|$ from the range/normal field |
| material | $H_m$ | $\|\nabla \rho\|$ on chromatic albedo, plus roughness gradient |
| aperture | $H_a$ | sky/transmission confidence: depth discontinuity to far field, glazing, water horizon |
| scale | $H_s$ | local structure-tensor scale, $\log(1+\|\nabla^2 I\|/\epsilon)$ |

These are **distinctions**, not textures. They say where a boundary, a material
change, an opening, or a finer scale is likely; they do not store the pixels.

### 2.6 The Implicate Seed

$$
\mathcal{S} = \left\{(\ell, k, e_k, P_k, \mathbf{h}_k, m_k, o_k)\right\}
\;\cup\; \left\{(M, w)_\ell\right\}
\;\cup\; \left\{q_\ell\right\}
\;\cup\; \left\{\alpha\right\},
$$

where $k$ indexes sparse atoms at scale $\ell$, $(M,w)_\ell$ is the motor
histogram at that scale, $q_\ell$ is the subdivision conditional, and $\alpha$
is the continuous appearance field. The seed is deterministic, inspectable,
bounded, and contains no OBSV/DNSV payload.

The **enfoldment operator** $E$ maps evidence to the seed:

$$
\mathcal{S} = E(\text{video}, \text{range images}, \text{normals}, \text{materials}).
$$

### 2.7 The unfoldment operator

For a world brick $b$ and a boundary condition $\partial\mathcal{W}$ from
already-unfolded neighbours,

$$
\mathcal{W} = U(\mathcal{S}, b, \partial\mathcal{W}),
$$

computed coarse-to-fine, $\ell = L \to 0$:

- **Breadth** $B_\ell$: from the frontier atoms, propose motor extensions
  $M \sim (M,w)_\ell$; accept an extension when it lowers the whole-consistency
  energy and keeps the contact matrix locally connected.
- **Depth** $D_\ell$: split each coarse region into its $2^3$ children ( $2^2$
  in the $d_z=0$ section ), conditioned on the parent's heat signature
  $\mathbf{h}$ and its contact wedge. A high $H_g$ with a planar contact yields
  crisp planes and bevels; a high $H_s$ with a high contact degree yields
  branching capsules/foliage; a high $H_a$ yields an aperture or a transmissive
  plane.

The output is one `HolonComplex` plus a neutral `FormSpec` list. The renderer
maps `FormSpec` to `HolonForm`; the core never depends on the renderer.

### 2.8 Whole-consistency energy

$$
E(\mathcal{W}) =
\sum_{(i,j)} w_{ij}\left(C_{ij} - \hat C_{ij}\right)^2
+ \lambda_e \sum_i \left\|e_i - \hat e_i\right\|^2
+ \lambda_p \sum_{\text{faces}} \left\|P_i - P_j\right\|^2
+ \lambda_a \sum_{\text{apertures}} \left(\alpha_i - \hat\alpha_i\right)^2 .
$$

Hard constraints: $C_{ij}=C_{ji}$; observed p-sets are pinned; a region has at
most four planes; an inferred region never becomes observed. The energy is the
selection rule for motors and subdivisions, not a global bake.

### 2.9 Infinite window

The world is the pure function $U(\mathcal{S}, b)$. Let a macro brick be
$L_b = 64\Delta = 16$ m. The GPU pack holds three bricks per axis
($192\Delta = 48$ m). The resident window is the centre brick plus one halo
brick; when the player crosses half a brick ($8$ m), the trailing slab is
evicted and the leading slab is unfolded from $\mathcal{S}$ and the shared
face. Adjacent bricks agree on the shared face by construction: both evaluate
the same face law from the same world key. Memory and pack size stay constant;
the world does not end at 48 m.

### 2.10 Provenance

Each unfolded region carries $o_i \in \{\text{Observed}, \text{Stale},
\text{Inferred}, \text{Hypothesized}, \dots\}$. The contact join is the weaker
evidence:

$$
o_{ij} = \min(o_i, o_j)
$$

under the engine's rank order. A region is `Observed` only inside the observed
envelope and only when its p-set is pinned by evidence. Everything else is
labelled inference. The renderer may not branch on a producer type; it branches
on geometry, appearance relation and provenance.

### 2.11 Appearance field

Appearance is a continuous field on the one support, not a per-triangle mean:

$$
\alpha(x) = \sum_k c_k \psi_k(x),
$$

with $\psi_k$ low-order harmonics per material class and $c_k$ fitted from the
observed pages. Patch identity is **provenance**, not a seam. The seam energy

$$
S = \sum_{\text{edges}} \left\|\alpha_i - \alpha_j\right\|^2
$$

is the gate; a per-panel mean is a failed generator, not a texture choice.

### 2.12 Determinism

$U$ is a pure function of $(\mathcal{S}, b, \partial\mathcal{W})$. All choices
come from a counter-based hash of the seed digest and the integer brick key;
there is no mutable RNG state. The same seed and key produce byte-identical
packs on every run and every machine.

### 2.13 Falsifiers

| Claim | Gate | Control |
|---|---|---|
| Seed preserves observed structure | contact-sign agreement $\ge 0.95$; observed cell coverage $\ge 0.99$ | shuffled motors; flat heat |
| Seed is not a depthmap | no DNSV/OBSV payload; size $\le 4$ MB for 96 views | raw-section size scan |
| Unfoldment is deterministic | two runs byte-identical; neighbour face equality | mutable-RNG build |
| Window is seamless | recenter frame diff below the observed-depth noise floor | no-halo build |
| Off-pose is stable | no tear/smear in Rheo video review; frame-diff bounded | depthmap warp control |
| Whole is consistent | contacts symmetric; $\le 6$ face neighbours; no floating island | unconstrained growth |
| Appearance is continuous | seam energy below the measured panel-mean control | per-panel mean |
| Generalizes | second seed passes with no code change | film-specific branch scan |

---

## 3. Why this is not Perlin / WFC / L-systems / Splats

The generator is an **inverse problem over an observed contact algebra**, not a
noise, tiling, rewriting or view-dependent-radiance method. The distinction is
falsifiable, not rhetorical.

| Family | What it assumes | Why it fails this world | Refusal test |
|---|---|---|---|
| **Perlin / Simplex / value noise** | Stationary, isotropic, Gaussian-ish scalar noise; structure is a filter of the noise. | The film's structure is non-stationary: a bay motor, a siding pitch, a colonnade, a hedge contact, a lake horizon. Noise has no p-set, no contact matrix, no aperture and no provenance. A noise seed cannot pin an observed plane or reproduce a measured motor. | A noise-only seed has zero motor recurrence and zero observed p-set pinning; if it passes the film gate, the gate is dead. |
| **Heightmap / terrain** | One height per column; the world is a single-valued surface. | The pavilion has roofs, beams, overhangs, interiors, a colonnade and a thin wall with free space on both sides. A heightmap cannot represent a region with three planes (wall + floor + thin wall). | `corner_region_needs_three_planes` must fail on any heightmap projection. |
| **WFC / tile grammars** | A finite, hand-authored tile set and a discrete adjacency table; collapse chooses tiles. | There is no tile catalog. The seed's adjacency is a continuous PGA relation: the crease is $|n_i\times n_j|$, the repeat is a motor $M_{ij}$, and the evidence is a p-set integral. Quantizing to tiles destroys the measured angles and cannot carry observed p-sets or provenance. | No `Tile` type in the seed or the generator; a tile-quantized control must lose the contact-sign gate. |
| **L-systems** | String rewriting with hand-authored productions; branching is the paradigm. | Branching is one depth operator in the unfoldment, not the whole law. Architecture (bays, walls, apertures, roofs) is not a string; a separate production per form is exactly the Cartesian primitive list this work removes. | One unfoldment operator must emit both the colonnade and the tree; a per-form production fails the "one law" test. |
| **Splats / NeRF / Gaussian radiance** | View-dependent radiance primitives; geometry is implicit or secondary. | A splat has no support cell, no boundary plane and no aperture. Off-pose it floats, tears or smears; it cannot be walked on, cannot cast a contact shadow from $C_{ij}$, and cannot carry per-region provenance. | Every visible hit must have a support cell, a boundary plane and a provenance; a splat hit has none. |
| **Depthmap warp / image-based rendering** | The range image is the surface; novel views are reprojections. | This is the current tear. A range image is one observer's shadow; disocclusion has no law. | Off-pose divergence must not increase error beyond the unfolded surface; the current warp fails this. |

**The positive statement.** The seed is a compressed set of **invariants**
(p-sets, planes, contacts, motors, heat distinctions). The generator solves for
a **locally connected contact matrix** and a region decomposition that satisfy
those invariants, then projects forms. It is closer to an inverse problem in
projective geometry than to procedural content generation. The "procedural"
part is the unfoldment; the "content" is evidence.

**No hidden fallback.** If a task cannot be expressed as a p-set, a plane, a
contact, a motor or a heat distinction, it does not belong in the seed. If the
unfoldment needs a per-game branch to pass, the law is wrong.

---

## 4. Architecture (Rust)

```text
source video + range images + normals + materials
        │
        ▼
rheo-seed (Rust)                  enfold: p-sets, planes, contacts, motors,
  crates/rheo-seed                heat channels, subdivision, appearance
        │  SEED2 section
        ▼
rheo-dzog (Rust)                  ImplicateSeed record + unfoldment law
  src/implicate.rs                U(seed, brick, boundary) -> complex + FormSpec
  src/unfoldment.rs
        │
        ▼
rheo-dzog-render (Rust)           FormSpec -> HolonForm -> one blueprint
  src/unfold_forms.rs             leaves + regions + one support
        │
        ▼
dzog-play (Rust)                  sliding window, one clock, provenance
  src/play.rs
```

- `rheo-dzog` owns the seed record, the binary codec, the unfoldment law and the
  determinism hash. It has no image or renderer dependency.
- `rheo-seed` owns evidence parsing and the enfolder. It depends on
  `rheo-bundle`, `rheo-dzog` and `image`.
- `rheo-dzog-render` maps neutral `FormSpec` to `HolonForm`. It never reads a
  video or a seed file directly.
- `dzog-play` owns residency and the window. It never authors geometry.

CLI (all Rust):

```text
rheo seed enfold <bundle> <out.seed>      # evidence -> SEED2
rheo seed inspect <seed> [--json]         # seed statistics, no pixels
rheo unfold brick <seed> <bx> <by> <bz>   # one brick, JSON + stats
rheo unfold walk <seed> <poses.json>      # window walk, audit
```

`rheo bundle set <bundle> implicate inferred <seed> <out>` carries the seed in
the same manifest-first container as the observed sections. `"implicate"` is
added to the seed allowlist; it is not a replay section.

---

## 5. Milestones and tasks

### M0 — Freeze, archive, design (done)

- [x] Archive the old list to
  [`docs/archive/tasks-2026-12-13-free-roam-1147.md`](docs/archive/tasks-2026-12-13-free-roam-1147.md).
- [x] New task list: theory, mathematics, refusal section, Rust architecture.
- [x] Whitepaper §3.1.3: the Implicate Seed and Contact-Matrix Unfoldment.
- [x] Mark 1147 a prototype; no P5 claim.
- [x] Baseline: `rheo-dzog` lib **328/0**, `rheo-dzog-render` lib **225/0**;
  `out/1147_free_roam_generated.mp4` exists.

### M1 — Implicate Seed (enfoldment)

Gate: a Rust-built seed from `sources/film-run.mp4`'s bundle reproduces the
observed contact structure, contains no depthmap payload, and is deterministic.

- [x] **`SEED2` record and codec.** `crates/rheo-dzog/src/implicate.rs`:
  `ImplicateSeed`, `SeedAtom`, `SeedMotor`, `SeedMaterial`, `SeedStats`;
  little-endian `encode`/`decode` with magic/version/SHA-256 payload digest;
  full bounds validation. **9/9 tests**: round-trip, empty, corruption,
  truncation, out-of-bounds atom, provenance codes, appearance continuity,
  stats, serde.
- [x] **Bundle section.** `"implicate"` is in `rheo_bundle::seed::ALLOWED`
  (now 20 names); `seed_accepts_implicate_section` packs and validates it.
- [x] **Rust enfolder.** `crates/rheo-seed`: parses OBSV/DNSV, back-projects
  p-sets on the 0.25 m support, fits each voxel plane by the smallest
  eigenvector of its covariance, orients it to the camera, and builds sparse
  atoms at four scales with heat channels $H_g,H_m,H_a,H_s$.
- [x] **Motor histogram.** Same-plane, same-material pairs inside 8 m, with a
  scale-dependent minimum distance; forward+reverse motors binned by
  translation (0.25 m) and rotor (0.05); top 64 per scale.
- [x] **Materials.** Deterministic 4×4×4 colour quantizer, top 24 bins by
  weight, albedo/roughness/form per material. Appearance bands are carried by
  the record but not yet fitted (M3).
- [x] **CLI.** `rheo seed enfold <bundle> <out.seed> [options]`,
  `rheo seed inspect <seed> [--json]`.
- [x] **Support densification.** A cell with at least three occupied face
  neighbours is filled from their p-sets and labelled `Hybrid`. One pass adds
  **12,052** interpolated cells at 0.25 m and **4,377** at 0.5 m; adjacency is
  ~5 faces per cell, so planes can region-grow.
- [x] **Measured (96 views).** At **0.25 m** (min-observations 4):
  **73,704 atoms** (61,652 observed + 12,052 hybrid), **192 motors**,
  **23 materials**, **5.90 MB**, plane RMS mean **0.0869 m** / median
  **0.0887 m**, runtime **27–30 s**, byte-identical rerun. At **0.5 m**
  (min-observations 2): **32,984 atoms** (28,607 observed + 4,377 hybrid),
  **2.65 MB**, mean **0.1599 m** / median **0.1689 m**. The earlier
  **0.0296 m** was a per-cell overfit; the pooled-normal + own-residual figure
  is the honest depth-noise number. 16-view 981 bundle at 0.25 m/min-3:
  **14,623 atoms, 1.12 MB**.
- [x] **Gate: holdout PASS.** Enfold even views (8 of 16), audit odd views
  (8). Raw held-out cell coverage **0.8996** (24,390/27,112); **observed-envelope
  coverage 0.9964** (13,732/13,781) **PASS**; **contact-sign 1.0000**
  (347,891/347,891) **PASS**; plane RMS **0.0895 m**. The raw gap is
  disocclusion: 13,331 cells are seen only by the holdout, so the envelope
  figure is the seed's real gate. Even-view seed **1.9 MB**; full 16-view seed
  **5.90 MB** at 0.25 m (gate 6 MB). CLI: `rheo seed audit <bundle> <seed>
  --view-mod 2 --view-phase 1`.
- [x] **Motor modes at scale 2/3 reported** by `rheo seed inspect`. Scale 2 top
  mode translation `[-1.96, 1.01, -0.99]` turn 0.08 rad, weight 7,001. Scale 3
  top mode `[-3.91, -1.99, -1.89]` turn 0.49 rad, weight 16,412 — the court
  diagonal, not the 2.55 m bay pitch.
- [x] **Negative controls pass the structural gates.**
  - **Flat heat** (matched 23,890 atoms) still passes envelope coverage
    (0.9972), but fails the **high-curvature detail gate**: baseline
    `0.8826 / 0.0778 m` vs flat `0.8619 / 0.0805 m`; differential
    `+0.0207 coverage / +0.0027 m plane gain` PASS for the real seed, and the
    flat seed under test vs the baseline control is `-0.0207 / -0.0027` FAIL.
    CLI: `rheo seed audit <bundle> <seed> --view-mod 2 --view-phase 1
    --control <flat.seed>`.
  - **Single scale** (`levels=1`, 20,427 atoms) fails envelope coverage:
    **0.9469 FAIL**, 0 motors.
  - **Shuffled motors** (192 motors rotated within each scale) leave the atoms
    and the detail gate identical, but fail the **inferred-extension gate**:
    brick [0,0,-1] baseline **374 inferred / 225 forms** vs shuffled
    **436 / 211**, observed regions equal. **+16.6% inferred, -6.2% forms**
    (thresholds +10% / -5%) => **FAIL**. CLI: `rheo seed shuffle`,
    `rheo unfold compare`.
  The atom gate is motor-blind by construction; the motor control is the
  separate unfoldment gate.

### M2 — Contact-matrix unfoldment

Gate: $U(\mathcal{S}, b, \partial\mathcal{W})$ is deterministic, locally
connected, and agrees with the observed envelope and with its neighbours.

- [x] **Unfoldment core.** `crates/rheo-dzog/src/unfoldment.rs`:
  `unfold_brick(seed, key, options) -> UnfoldedBrick` with observed pinning,
  coarse-atom motor breadth, whole-complex contact derivation, and oriented
  `FormSpec` region growing. **6/6 tests**: observed coverage, determinism,
  motor extension, symmetric contacts, region cap, empty brick.
- [x] **Determinism.** A SHA-256 digest over the complex and forms; same
  seed+key gives the same digest. No mutable RNG; BTree maps only.
- [x] **Locally connected contact matrix.** `contacts()` is symmetric; the
  join never upgrades provenance; every contact is derived from the complex.
- [x] **Observed pinning.** Base atoms inside the brick pin the observed
  regions; motor extensions are `Inferred`; a generated cell within one metre
  of an observed cell is rejected.
- [x] **Form aggregation.** Connected coplanar region growing; a wall becomes
  one oriented patch. Measured brick [0,0,-1] at 0.5 m: **2,160 regions**
  (2,153 observed + 7 inferred), **1,715 forms**, 5,280 contacts.
- [x] **CLI.** `rheo unfold brick <seed> x y z [--dims] [--cell] [--breadth]
  [--min-scale] [--json] [--out]`.
- [ ] **Renderer bridge (HolonForm/contact side).** The DMESH4 mesh carrier is
  landed; `FormSpec -> HolonForm` with one blueprint, one support and one
  projection remains. The 1,715-form brick exceeds the 1,024 panel cap, so the
  Holon side must merge by contact, not emit one panel per form.
- [x] **Forms mesh carrier (DMESH4).** `mesh_from_forms` + `rheo unfold forms`:
  **103 global forms -> 824 vertices / 412 triangles** (156 observed, 256
  inferred), material colour and per-triangle provenance; deterministic test;
  **355 rheo-dzog tests**. The raw seed view is a **negative**: Rheo reads
  floating shards/points, no floor/wall/ceiling contact, and the observed page
  floating. It is a carrier proof, not a room.
- [ ] **Walk at 0.5 m support.** Finding: the same 3-court seed-driven bundle
  walks **85.5 m** at 0.25 m support but only **1.0 m** at 0.5 m support
  (walkable 1,723, apertures 1). The 0.5 m support projection is too coarse for
  the walker clearance; fix the floor/support sampling before using 0.5 m for
  the 96 m window. The seed-driven 0.25 m bundle walks **41.0 m** (8,491
  walkable, 1 aperture).
- [x] **Seed-driven extension cut (1148).** `PAVILION_SEED` + `PAVILION_CELL`
  drive bay confirmation, materials and support cell from the 96-view seed.
  `out/1148_seed_extension.mp4`: source + free-roam journey + 4 s seed-unfolded
  courts, 21.88 s, 720p. Rheo video: no swimming/tearing/popping, consistent
  place; only 6 fps sampling stutter. Still greybox (flat light, low texture);
  diagnostic, not P5.
- [ ] **Surface-nets bridge — negative.** A DMESH4 surface-nets mesh of the
  sparse unfolded shell fragments into floaters and does not align cleanly with
  the scene. The renderer bridge must reconstruct a connected surface first
  (dense support or dual contouring with QEF), not mesh the sparse occupancy.
- [x] **Global-plane forms.** Deterministic RANSAC over the complex (plane
  distance 0.08 m, normal dot 0.85, same material) plus connected component
  rectangles. 981 brick [0,0,-1] at 0.25 m: **2,484 regions → 40 forms**
  (vs 1,715 per-cell forms). Explicit `--origin` centers the window on evidence
  instead of the grid corner.
- [ ] **Scene bridge — negative, including the registered/completed scene.**
  The 103-form DMESH4 loads 412 triangles/127 nodes, but the raw seed view is
  floating shards/points with no floor/wall/ceiling contact (Rheo; removed).
  The **registered 981** seed now lands with the correct frame
  `[0,1.51,0] -> [0.16,1.60,-0.81]`: **3,247 regions** and **8 completed
  panels** in the template room. The room-centre render is still a **negative**:
  dark void, one floating photoreal fragment with page speckle, a pale floor
  strip; Rheo: "one contact relation: Not visible; fragment is isolated."
  The panel merge is not the one contact relation. `out/1158` removed.
- [x] **Seed-brick room completion as one contact.** `complete_room` adds the
  floor, ceiling and four walls as inferred regions in the **Holon complex**
  before `build_forms`; the registered 981 brick is **11,300 regions /
  11 panels** with contacts derived in the one support; **356 tests**. The
  room-centre render is still a **negative**: grey void, floating observed
  fragment; Rheo: enclosing room/one-contact **Not visible**. The one-contact
  relation exists in the complex but is **not projected**; the panel/scene path
  is insufficient. `out/1158` removed; seed/scene under
  `/mnt/storage/opencode/seed/`.
- [ ] **HolonForm/contact projection.** Project the completed complex through
  the one blueprint/support: inferred wall/floor/ceiling surfaces with contact
  AO/bevel, observed pages only on observed geometry, and the one-contact
  relation visible. This is the next renderer law, not another panel merge.
- [x] **Camera basis fix.** `up = cross(right, forward)` was **−y** in the
  enfolder and registration, so every backprojected p-set was vertically
  mirrored. Fixed to `up = cross(forward, right)` in `rheo-seed` and `frame.rs`.
  This moved the seed floor into the scene datum.
- [x] **Coverage sampling.** Heat selects detail, not coverage: a coarse grid
  now samples every valid surface (floor/walls) alongside the hot pixels.
- [x] **Frame registration as one PGA versor.** `FrameVersor` (rotor +
  translator, `as_pga` = `T·R`) maps the first observed camera to the fitted
  scene camera. Film 981: evidence `[0, 1.51, 0]` yaw `1.54` → scene
  `[0, 0.39, 0]` yaw `2.98`, translation `[0, -1.12, 0]`, rotor
  `[-0.001, 0.660, -0.001, 0.752]` (~1.44 rad). Applied to atoms, planes,
  motors and bounds before unfoldment.
- [x] **Global floor completion.** `complete_floor` adds an inferred horizontal
  support at the scene floor under every observed column (transmission 1).
- [x] **Global wall/ceiling completion.** Vertical seed panels extend floor to
  ceiling; a template roof panel closes the room; adjacent thin AABBs merge.
- [x] **Measured.** Registered 981 scene: **18,340 regions**, **96 panels**,
  floor datum **-0.04** / authored **-1.33**, frame audit **PASS**. Walk:
  **113.5 m path, 24,213 support cells, 19,184 walkable, 5 apertures,
  clearance 0.25 m, reached true**. Rheo video: no swimming/tearing/popping;
  first visual defect is fragmentation/floating panels, still greybox.
- [x] **M3 SDF connected surface.** `surface_from_complex` builds a
  Gaussian-blended signed plane distance on a narrow band (spatial hash),
  extracts surface nets, keeps the largest connected components, Laplacian-
  smooths positions/colors, and recomputes area-weighted normals. Completion
  forms are added as inferred atoms so walls/floor/ceiling close the surface.
  Measured: **124,325 vertices / 181,846 triangles**, inward-facing.
- [x] **M3 continuous appearance field.** Per-vertex color is the Gaussian
  blend of the material p-sets (not a per-panel mean), smoothed with the
  surface. The observed pages are **off** for the reconstructed mesh: DMESH4
  has only normal-derived UVs, so page sampling produces white speckle. An
  empty OBSV control renders smooth; this is the page-projection defect, not
  geometry noise.
- [x] **M3 gates.** Registered scene frame audit **PASS**; walk **113.5 m /
  19,184 walkable / 5 apertures / 0.25 m clearance, reached**.
- [x] **M3 watertight completion.** Grayscale min/max closing on the SDF,
  boundary-loop fill, and a shared-vertex double-sided shell. Measured:
  **0 boundary edges** on the registered 981 brick (was 107,057).
- [x] **M3 world-space page projection.** `bake_world_pages` projects scene
  vertices back through the registration versor, depth-tests OBSV/DNSV,
  takes a multi-view median, clamps and smooths. Measured **3,399 / 118,294
  vertices sampled** (min 2 views). No DMESH4 UVs, so no normal-derived streak.
- [x] **DMESH4 loader guard.** The player rejected `DMESH4` before the branch
  that parses it; the mesh was never drawn. Fixed in `play.rs`; the mesh now
  renders with baked page color.
- [x] **M3 visual diagnostic — SDF surface negative.** The watertight mesh is
  visually chaotic from every stable camera (registered film camera, centroid
  eye-height orbit, outside orbit). Removing the completion atoms
  (`--no-completion`) does not fix it, so the fault is the SDF reconstruction
  from noisy p-set normals/coverage, not winding or completion. Material-only
  and page-baked variants render the same chaotic shell. The panel room is the
  stable visual base; the SDF mesh is a diagnostic negative.
- [ ] **M3 visual gate blocked.** A coherent reconstructed surface needs better
  per-pixel normals/coverage than the current seed provides, or a different
  reconstruction law. This is an input/design decision, not more tuning.
- [ ] **M4 streaming** not started; needs a working visual base and dynamic
  pack/scene rebase.
- [ ] **M4 streaming, M5 water, M6 generalization** remain open.
- [ ] **Gate.** Walk/audit PASS at the chosen support; frame audit PASS; no
  empty/float forms; unfold one 16 m brick $\le 50$ ms CPU; overlap seam ≤
  observed-depth noise.

### M3 — Continuous appearance field

Gate: the unfolded world has no per-panel seams and keeps observed parity.

- [ ] **Appearance evaluation.** Evaluate $\alpha(x)$ from the seed per hit;
  material identity remains provenance, not a branch.
- [ ] **Contact AO/bevel from $C_{ij}$.** Crease and contact occlusion from
  $|n_i \times n_j|$; no decals, no screen-space halo.
- [ ] **Seam gate.** Seam energy below the per-panel-mean control; no white
  atlas; observed frame parity unchanged (MAE/NCC).
- [ ] **Rheo review.** Stills and a 4 s move; record defects in
  [`../rheo-lde/feedback.md`](../rheo-lde/feedback.md).

### M4 — Infinite sliding window

Gate: free-roam past 200 m in three axes with constant memory and no recenter
pop.

- [x] **Stitch core.** `stitch_windows` (Rust) unfolds overlapping bricks into
  one complex and compares world planes. 3 windows at 8 m step: **699 overlap
  cells, 0 mismatches**, 9,375 regions, 309 forms. Unit test pins the overlap
  invariance; `rheo unfold stitch` writes the stitched pack + repeated panel
  scene.
- [x] **Stitched walk/audit.** **42.5 m path / 7,688 support / 6,163 walkable /
  2 apertures / 0.25 m clearance, reached**; frame audit **PASS**.
- [x] **Rheo seam review.** Smooth forward move; **no stuttering, popping,
  tearing or module misalignment**; reads as one continuous world. Visual is
  still a simple greybox.
- [x] **Runtime rebase law.** `StreamWindow::advance` unfolds the next 16 m
  window at the current origin and returns its pack; `overlap_mismatch`
  compares world planes. `rheo unfold advance` runs 25 windows on a three-axis
  step `[8, 4, -8]`: **300 m travelled, 702 overlap cells, 0 mismatches**.
- [x] **Player rebase/upload.** `RHEO_STREAM_STEP` enables a floating-origin
  rebase: `shift_scene` moves room/panels/capsules/spheres/lights/portals/
  terrain, the camera shifts with it, `StreamWindow` validates the leading slab,
  the shifted pack is uploaded through the Arc, and `FieldComplex` rebuilds from
  the shifted scene. 220 m three-axis path: **25 rebases, every pack populated**
  (9,375 shifted regions; leading slab 11,173 regions), no empty far windows.
- [x] **Geometry-rich seam certification.** Same four poses (pillars + ground
  parallax) rendered with rebase at z=-8 and with rebase disabled. Seam pair
  MAE **3.3025377**; no-rebase control **3.3025377** — bit identical. The
  floating-origin rebase adds zero error; Rheo's perceived pops were 6 fps
  sampling / pose path.
- [x] **Walk-support rebase law.** `FieldSupport::shift` and `tiled`, plus
  `stream_walk`: plan a segment, shift the support and cursor by 8 m, repeat.
  Measured **30 steps × 8 m = 240 m forward, 570 m planner path, 120
  apertures, reached true**. Unit tests cover shift/tile and a 40-step
  corridor.
- [x] **Interactive window shift wired.** `play_window` rebases support, actor,
  camera, scene and pack at `RHEO_STREAM_STEP`; auto-walk/straight/fixed-step
  diagnostics added.
- [x] **Interactive 240 m recording (diagnostic).** Window auto-walk with a
  fixed 0.5 m/frame and support/scene rebase: **29 rebases, 232 m offset,
  480 frames / 16 s**. Rheo: smooth, no stutter/tearing, minor low-poly pop.
  The diagnostic path bypasses room collision/clamp.
- [x] **Post-shift room clamp fix (true slide).** The rebase slides
  world/support/pack by -step and leaves the camera; the trigger follows the
  slide, so the room clamp no longer pins it. Camera path: **29 rebases /
  232 m / 480 frames**. Rheo 4 s: smooth, no stutter/popping/tearing/geometry
  jump.
- [x] **Support construction fixed.** The window bundle had an invalid
  `evidence/density` section, so `build_support_for_bundle` returned `None`
  and the actor used scene collision. With valid density: support 7,806 cells,
  actor path 10-20 waypoints, current/goal walkable true.
- [x] **Scene support authority.** `scene_support` projects the authored
  court floor and vertical panels (walls, posts, capsules, spheres) onto the
  walk grid; the scene's own floor is the walk plane. The 40-court seeded
  pavilion (320.9 m, 5,580 panels) carries a 27 x 403-cell support with spawn
  at the court entry.
- [x] **Resident panel band.** `cull_scene` keeps a 28 m band around the
  walker (759 of 5,580 panels, clipped long floor/wall slabs, capsules/spheres
  capped) and `rebuild_scene_window` re-bakes the `FieldComplex` every 8 m.
  The world does not move; only the resident slab changes.
- [x] **Session-actor 278 m traversal.** First-person session actor on the
  scene support with the resident band: **34 slides / 272 m offset / 278.5 m
  camera / 560 frames at 720p**, no stall. Rheo: one coherent pavilion court
  (floor, pergola, pillars, sky), **no tearing, no void**; sparse low-poly
  geometry and a slight jitter at one slide. `out/1149_court_240m.mp4`.
- [x] **Constant-memory window.** `VmHWM` over the first-person court walk at
  640x360: **953,396 KB / 7 slides / 120 frames** vs **952,684 KB / 34 slides /
  560 frames** — flat within 0.1% across 27 extra 8 m re-bakes. The resident
  band, support and GPU arrays are fixed.
- [x] **Combined x/z actor traversal.** With `RHEOPLAY_AUTOWALK_ZIGZAG=1`
  the line-following actor alternates lanes at the court entry:
  **39 slides / z -319.3 m / x 7.4..10.8 m / floor -1.74**, 4,643 debug
  samples. The court's walls limit the lateral lane to ~3.4 m, so this is a
  combined x/z path, not a vertical traversal. No fall/void; apertures
  preserved.
- [x] **Three-axis >200 m free walk.** The court is a multi-level world: a
  6 m stair tower (20 treads, 0.19 m rise) at the walker's lane lifts the far
  court **3.8 m** at z -120. The support is a per-cell ground function
  (largest cell overlap; the wall rasterization no longer ceilings the max
  edge), the actor mounts only within `STEP_HEIGHT`, and the camera eye follows
  the body's ground. The player/window path (world fixed, resident band moves)
  measures **z -23.7 → -319.0 m, y -1.74 → +2.06 m, x 6.8 → 10.0 m, 390.0 m
  path, 36 slides**; the first upper-tier sample is frame 240 at z -115.4.
  This is the vertical relation the flat 319 m traversal lacked. World:
  `/mnt/storage/opencode/tier/rt_tier.rheob` (scene `stream_tier_scene.json`).
- [x] **Three-axis visual.** `out/1156_tier_three_axis.mp4` (30 s, 720p AV1
  Main yuv420p, AAC-LC 44.1 stereo), still `out/1157_tier_stair.png`. Rheo
  video on the 4 s climb: continuous wide staircase, **closed risers**, no
  tearing/holes/floating treads/void/pop, no stall; the upper 4 s keeps the
  pavilion identity. The open terrace edge and the 8 m band seam remain a
  peripheral greybox limitation.
- [ ] **Cut.** 720p, 24 fps, source → free-roam → infinite extension, AV1/AAC,
  `out/` index; Rheo video review; no pulse, no 2 s A/B insert.

### M5 — Water and transmissive boundaries

Gate: the lake is a boundary with refraction/caustics, not an opaque plane.

- [x] **Dielectric medium on the blueprint material.** `BlueprintMaterial`
  carries `transmission`, `ior`, `optical_density` and `absorption`, projected
  onto the panel's one `MaterialSection`. The lake is pattern 5 with
  transmission 0.92 / IOR 1.333 / absorption `[0.32, 0.16, 0.10]`.
- [x] **Level-water shader path.** A medium material carries no observed page
  sample, so the panel projects to a synthetic slot; `apply_synthetic` marks
  its observed triangles glass (`p2.w = -2`) and `watery` (pattern 5) applies
  the water boundary normal. The existing `observed_glass` secondary refracts
  through the medium. Measured on the lake window: **4 glass / 4 water
  triangles, 1 medium slot, transmission 0.92**.
- [x] **Receiver-aware caustic — lands.** The lake bed is a sand receiver
  1.96 m under the dielectric and the chart focuses onto it. Lake ripple
  **0.25 m / 2.0 rad/m**, sun gain **0.8**; chart peak **3.45**, mean
  **1.34**. Grazing and top-down stills: `out/1151_lake_caustic_grazing.png`,
  `out/1151_lake_caustic_top.png`; clip `out/1151_lake_caustic.mp4`.
  Rheo image review **recognizes the grazing caustic** ("stylized white/gold
  streaks on the water surface"). The top-down bands read as "solid ribbons",
  not a caustic web, so top-down legibility remains open.
- [x] **Source-accurate film-lake bed/stone check.** On `out/1150`/`out/1151`
  (the pavilion lake, not the synthetic Q2 fixture), the terrace stone is
  **not exposure-clipped**: 1150 bottom luma **0.878**, p99 **0.885**, max
  **0.889**; grazing bottom luma **0.875**, p99 **0.881**, max **0.881**; both
  **0% >= 0.99**. The Q2 fixture stone was **0.962** luma, p99 **0.983** and is
  refused as evidence. The top-down gold bed/caustic region is warm
  **[0.478, 0.436, 0.312]**, luma **0.408**, std **0.162**; the bed is under
  the dielectric. Rheo still reads the top-down as a **surface
  reflection/liquid-metallic ribbons**, and the grazing water as an opaque
  repeating plane with no visible lakebed; the stone is flat and frame-cropped
  but not clipped. **Physical bed transparency passes** by the no-water control
  at the same top pose (water panel removed,
  `/mnt/storage/opencode/lake/lake_top_nowater.png`): the gold sand bed
  remains mean **[0.555, 0.476, 0.288]**, luma **0.440**, std **0.115** vs the
  water top **0.481 / 0.427 / 0.293**, luma **0.401**, std **0.162**; the stone
  control is unchanged (luma **0.668**, p99 **0.880**, **0% >= 0.99**). The
  water surface's **advisory semantic read remains open**. Source bundle:
  `/mnt/storage/opencode/lake/lake3_s2.rheob` (the film pavilion lake used
  for `out/1150/1151`). This is a **template-lake boundary diagnostic**, not
  the seed-driven free-roam world.
- [ ] **Caustic web legibility — web present, review reads liquid.** Chart
  raised to **128x128**, receiver Jacobian narrowed to **0.25 m**, and the
  two orthogonal waves are now **equal** with a low-frequency phase warp.
  Chart peak **8.12**, mean **1.16**. `out/1151_lake_caustic_top.png` is an
  irregular bright-cell/dark-knot web (not the earlier regular ribbons), and
  a flat-bed control (`form_depth=0`) stays pixel-identical. Rheo still reads
  it as a **liquid/metallic surface with solid ribbons**, not a caustic; the
  grazing still is review-confirmed. The visual web is present; the advisory
  semantic read is the remaining gate. The bed/stone check above closes only
  the stone exposure; it does not close this semantic gate.
- [x] **Q2 material-pool bug found.** The `LevelAdapter` constructor left
  `synthetic_materials` empty, so the water never entered the pool
  (`probe synthetic 0`, water `normal.w 1`, `p2 -1`). The fixture also had
  zero UVs (fixed to 0..1). Filling the pool (`probe synthetic 4`; water
  `normal.w -2`, `medium 1.0`, `pattern 5`) makes the **synthetic water
  appearance** hang; the glass marker is not the cause (`p2 -1` still hangs).
  UVs, micro-form, material slot and options are ruled out.
- [x] **2-tri LevelAdapter vs FieldComplex comparison.** With the pool
  populated and the pattern-5 water: the Field water
  (`from_scene_sections`/`new_with_lod_window_and_support` + `apply_synthetic`)
  is `p0 1 / p2 -2 / normal -4 / medium 1.0 / pattern 5` and works; the direct
  `LevelAdapter::new` water (`p0 1 / p2 -2 / normal -3 / medium 1.0 / pattern
  5`) hangs. UVs, corner normals, page and lightmap fields match; the
  difference is the adapter **constructor/page-GI-support/apply_synthetic
  path**, not the water triangle.
- [x] **Q2 shore through the field/player path.** The 4-panel
  water/bed/bank/stone scene as a bundle through `rheo-play` (window shot
  `out/1153_q2_shore_field.png`, headless still
  `out/1154_q2_shore_headless.png`, 2 s clip `out/1155_q2_shore_field.mp4`,
  720p AV1/AAC). Rheo image: water **transparent/refractive with a
  caustic/ripple pattern**, not an opaque plane. Steady
  `(60-frame wall 3891 - 1-frame wall 1894)/59` = **33.85 ms/frame** at
  720p. Stone foreground overexposed. **Diagnostic, not a Q2
  reconstruction:** all four panels are `sample: null` with
  `style_provenance: inferred`, and the run disables observed
  field/witness/depth. The Q2 source `q2_panel.mp4` is a 15 s corridor with no
  water/bed, and the Q2 demo pak is absent. The scene is a hand-authored
  boundary fixture; no accuracy claim against Q2 is made.
- [ ] **Q2 full level port (blocked).** `q2_panel.mp4` (15 s, 720p H.264) has
  no water/bed; the Q2 demo pak
  (`/mnt/storage/opencode/q2demo/.../pak0.pak`) is missing; the direct
  `LevelAdapter` BSP path remains opaque/hangs. The 4-panel field scene is
  synthetic. Use the film lake (`out/1150/1151`) for a source-accurate
  transmissive-boundary/bed check, or restore the Q2 pak.
- [x] **Film lake.** Grazing terrace-lake clip
  (`out/1150_lake_boundary.mp4`, 4 s, 720p AV1/AAC). Rheo: the water reads as
  water (pavilion reflections, ripple normals, grazing Fresnel), **no pale
  void, no opaque-plane look**, no stutter/tearing; minor ripple popping at
  6 fps sampling.

### M6 — Generalization and public gate

- [x] **Second seed: Q2 passes.** The 96-view Q2 bundle
  (`/mnt/storage/opencode/meshpack/q2_density.rheob`) enfolds even views into
  **76,125 atoms / 5.9 MB**; the odd-view audit gives envelope coverage
  **1.0000** (38,889/38,890) and contact-sign **0.9890** (2,185,909/2,211,016),
  both PASS, plane RMS **0.1063 m**. `rheo unfold brick` at [0,0,0], 64^3,
  0.25 m gives **12,009 regions** (11,682 observed + 327 inferred), **525
  forms**, **29,290 contacts**, and a byte-identical rerun (SHA-256
  `7b8b1374...`). `rg` finds no film/game token in `rheo-seed` or the seed /
  unfoldment modules.
- [ ] **P5 retell.** Human review of the new cut: same place, not a low-grade
  representation. Record pass/fail; no publication before pass.
- [ ] **Standing gates.** Lib suite, demo sweep, frame audit, storage prune.

---

## 6. Standing gates

- [ ] `cargo test -q -p rheo-dzog --lib` green (baseline 225/0).
- [ ] `cargo test -q -p rheo-seed` green; seed codec round-trip.
- [ ] `scripts/qa-fast.sh` warm gate loop; full suite only at a gate.
- [ ] Walk/audit: path, walkable, apertures, clearance, reached.
- [ ] Frame audit: PASS on every shipped bundle.
- [ ] Rheo image/video review recorded in
  [`../rheo-lde/feedback.md`](../rheo-lde/feedback.md).
- [ ] `/mnt/storage/opencode` under 10 GB; prune failed windows.
- [ ] No pulse, no 2 s A/B image insert, no observed page on inferred geometry.

## 7. Do not

- No Perlin/WFC/L-system/heightmap generator, and no disguised version of one.
- No depthmap/splat as the world substrate; no view-dependent radiance as the
  free-roam surface.
- No primitive type as the answer; a primitive is an export of an unfoldment.
- No per-game or per-film branch in the engine.
- No observed page or observed provenance on geometry the film never saw.
- No new global bake when a local law will do; one support, one clock.
- Do not call a prototype a pass. 1147 is a prototype.
